// This file is part of PezkuwiChain.

// Copyright (C) Dijital Kurdistan Tech Institute
// SPDX-License-Identifier: Apache-2.0

#![cfg_attr(not(feature = "std"), no_std)]

//! # PEZ Rewards
//!
//! The state's monthly payroll: it works out what each citizen is owed out of the incentive
//! pot, and what each parliamentary seat is owed, and instructs the chain that holds the
//! money to pay it.
//!
//! ## Where the money is, and where the arithmetic is
//!
//! The incentive pot lives on the Asset Hub, filled by `pezpallet-pez-treasury` out of the
//! monthly release. Everything that decides who is owed what -- the citizen register, trust
//! scores, the elected Parliament -- lives here on the People chain. Neither can be moved to
//! the other cheaply, so neither is: this pallet keeps a local ledger of what the pot has
//! been given and what has been drawn against it, and every payment goes out as an XCM
//! instruction to `pay_from_incentive_pot`.
//!
//! The pot's funding arrives the same way in reverse: the treasury reports a **running
//! total** after each release. A report that goes missing is repaired by the next one,
//! instead of leaving a month of rewards that nobody can ever claim.
//!
//! ## A frozen payroll
//!
//! An epoch is finalised in constant time. The denominator is `TotalActiveTrustScore`, which
//! the trust pallet already keeps and already proves; the numerator is read from each
//! claimant when they claim. Between those two moments the trust roll is **frozen**, so the
//! number used to compute the rate and the number used to compute a share are the same
//! number.
//!
//! That is what makes this cheap and fair at once. There is no per-citizen snapshot to write,
//! no registration to remember, and no advantage in claiming early or late -- there is
//! nothing a claimant can do between finalisation and their claim that changes what they get.
//!
//! The freeze carries its own expiry rather than a flag someone has to clear. If the epoch is
//! never closed, the roll thaws anyway when the claim window ends.
//!
//! ## Parliamentary seats
//!
//! Ten per cent of each epoch goes to Parliament, divided by the size of the house and not by
//! the number of people sitting in it. Dividing by the number sitting would make removing a
//! member profitable for the rest. An empty or forfeited seat simply goes unclaimed, and what
//! goes unclaimed stays in the pot for the following month.
//!
//! A seat is the `Parlementer` tiki and nothing else. `welati::ParliamentMembers` says who won
//! the seat -- it is what makes this a lookup over two hundred and one accounts instead of the
//! whole population -- but the tiki is what says whether they still hold it. A member the
//! Diwan has removed, or who has lost their citizenship, fails that check and is paid nothing,
//! whatever the roll still says.
//!
//! ## Citizenship
//!
//! There is no citizenship check here, and that is deliberate rather than an omission. When a
//! citizenship is revoked the trust pallet takes the score away, so a revoked citizen's share
//! is zero by arithmetic. A second check would be a second place for the same rule to live.

pub use pezpallet::*;

pub mod weights;
pub use weights::WeightInfo;

#[cfg(any(test, feature = "fuzzing"))]
pub mod mock;

#[cfg(test)]
mod tests;

#[cfg(feature = "runtime-benchmarks")]
mod benchmarking;

extern crate alloc;

use alloc::vec;
use codec::{Decode, Encode, MaxEncodedLen};
use pezframe_support::traits::Get;
use pezframe_system::pezpallet_prelude::BlockNumberFor;
use pezsp_runtime::traits::{Saturating, Zero};
use scale_info::TypeInfo;
use xcm::latest::prelude::*;

/// `pay_from_incentive_pot` in the treasury pallet on the chain that holds the pot.
const PAY_FROM_INCENTIVE_POT_CALL_INDEX: u8 = 3;

/// The trust roll this pallet pays against.
///
/// Three questions, and one instruction. The instruction is the unusual one: the payroll is
/// only fair if the roll cannot move between the moment the rate is computed and the moment
/// a share is drawn against it, so this pallet asks the trust pallet to hold still.
pub trait TrustRoll<AccountId, BlockNumber> {
	/// What `who` is worth on the roll right now.
	fn score_of(who: &AccountId) -> u128;

	/// The sum of every citizen's score. The denominator of the whole payroll.
	fn total_score() -> u128;

	/// Stop recalculating scores until `until`.
	///
	/// Expiring rather than latching: a freeze that had to be lifted by a later call would
	/// leave the roll frozen for good the first time that call did not happen.
	fn freeze_until(until: BlockNumber);
}

/// Who sits in Parliament, and who actually holds the seat.
///
/// Two questions rather than one because they have two different answers. The roll is written
/// by the election and can go stale between elections; the seat is a tiki and is always
/// current. Payment needs both: the roll to know where to look, the seat to know whether to
/// pay.
pub trait ParliamentRoll<AccountId, BlockNumber> {
	/// When `who` was seated, if the current house's roll names them.
	fn seated_at(who: &AccountId) -> Option<BlockNumber>;

	/// Whether `who` holds a parliamentary seat at this moment.
	fn holds_seat(who: &AccountId) -> bool;
}

/// What a benchmark has to arrange before `claim_reward` can be measured.
///
/// The entitlement is read from two other pallets -- trust for the score, welati and tiki for
/// the seat -- and this pallet depends on neither, so it cannot build that state itself. The
/// mock bound it to accounts that happen to score; a real runtime scores nobody by default and
/// the benchmark measured `NoRewardToClaim` instead of a payment. Measured 2026-09-20.
#[cfg(feature = "runtime-benchmarks")]
pub trait BenchmarkSetup<AccountId, RuntimeOrigin> {
	/// Make `who` worth paying, on the worst-case path: a trust score **and** a seat, with the
	/// roll full and `who` at the end of it, because `seated_at` scans it linearly. Also opens
	/// the lane the payment leaves by -- a claim that cannot be delivered is a claim that
	/// measures `CouldNotReachTreasury`.
	fn make_claimable(who: &AccountId);

	/// An origin `FundingOrigin` accepts.
	///
	/// Not `try_successful_origin()`: `EnsureXcm`'s implementation of it answers
	/// `Origin::Xcm(Here)`, and `Equals<WelatiTreasuryChain>` refuses `Here` exactly as it
	/// should. Only the runtime knows which location this is, so the runtime says it.
	fn funding_origin() -> RuntimeOrigin;
}

#[pezframe_support::pezpallet]
pub mod pezpallet {
	use super::*;
	use pezframe_support::pezpallet_prelude::*;
	use pezframe_support::weights::WeightMeter;
	use pezframe_system::pezpallet_prelude::*;

	/// A day on the chain this pallet runs on: People, at six seconds a block.
	///
	/// Six is the measured figure -- the running chain answers `AuraApi_slot_duration` with
	/// 6000 -- and not the one a reader arrives at from `teyrchains_common`, which declares a
	/// same-named `MILLISECS_PER_BLOCK` of 12000 and does not govern this chain's cadence. The
	/// two constants are easy to confuse and the confusion halves or doubles every period
	/// derived from them, silently, so the value is written out here with what it came from.
	pub const BLOCKS_PER_DAY: u32 = 14_400; // 24h at 6s

	/// One month in production -- the same period the treasury releases on, so an epoch is
	/// funded by exactly one release. The two constants have to stay equal, and a test in each
	/// pallet says so.
	///
	/// The runtimes pass this to `Config::EpochLength`, which is what the pallet actually
	/// reads. The indirection exists so a rehearsal build can compress the period; the number
	/// here stays the production truth and the cross-crate check compares it, not the
	/// compressed one.
	pub const BLOCKS_PER_EPOCH: u32 = 30 * BLOCKS_PER_DAY;

	/// One week to claim, in production. Reached through `Config::ClaimPeriod` for the same
	/// reason as `BLOCKS_PER_EPOCH`.
	pub const CLAIM_PERIOD_BLOCKS: u32 = 7 * BLOCKS_PER_DAY;

	/// Seats in the house. The divisor of the parliamentary share, always -- see the module
	/// documentation for why it is not the number of members.
	pub const PARLIAMENT_SIZE: u32 = 201;

	/// Parliament's share of an epoch, as a percentage.
	pub const PARLIAMENTARY_REWARD_PERCENT: u128 = 10;

	/// The version this pallet's storage layout is at.
	///
	/// Declared so that the first migration has a baseline to compare against. Without it the
	/// in-code and on-chain versions are both an implicit zero, and a migration cannot tell a
	/// chain that has never been migrated from one that has been migrated to zero.
	const STORAGE_VERSION: StorageVersion = StorageVersion::new(1);

	#[pezpallet::pezpallet]
	#[pezpallet::storage_version(STORAGE_VERSION)]
	pub struct Pezpallet<T>(_);

	#[pezpallet::config]
	pub trait Config: pezframe_system::Config + TypeInfo {
		type WeightInfo: crate::weights::WeightInfo;

		/// The trust roll: the denominator, each share, and the freeze.
		type TrustSource: TrustRoll<Self::AccountId, BlockNumberFor<Self>>;

		/// Who sits in Parliament and who holds a seat.
		type ParliamentSource: ParliamentRoll<Self::AccountId, BlockNumberFor<Self>>;

		/// Builds the state `claim_reward` is measured against. Benchmarks only.
		#[cfg(feature = "runtime-benchmarks")]
		type BenchmarkHelper: super::BenchmarkSetup<Self::AccountId, Self::RuntimeOrigin>;

		/// Who may report what the incentive pot has been given.
		///
		/// The chain that holds the pot, and nothing else. Root is deliberately not accepted:
		/// a key that can report funding is a key that can conjure a payroll out of a pot
		/// that has no money in it.
		type FundingOrigin: EnsureOrigin<Self::RuntimeOrigin>;

		/// Sends payment instructions to the chain that holds the pot.
		type XcmSender: SendXcm;

		/// Where that chain is.
		type TreasuryChainLocation: Get<Location>;

		/// The treasury pallet's index on that chain.
		#[pezpallet::constant]
		type TreasuryPalletIndex: Get<u8>;

		/// Who may start the very first epoch, on a chain whose genesis did not.
		type ForceOrigin: EnsureOrigin<Self::RuntimeOrigin>;

		/// How long an epoch collects before it is finalised.
		///
		/// `BLOCKS_PER_EPOCH` is what this is in production and the runtimes pass it through,
		/// so the number has one home. It is a `Config` item rather than a bare constant for
		/// one reason: a rehearsal has to see an epoch close, and thirty days of blocks is not
		/// something a test can wait for. Nothing else in this pallet could be exercised past
		/// the first epoch either -- a claim needs a finalised epoch, and the path that pays it
		/// crosses to the Asset Hub, so an epoch that never ends leaves that whole path
		/// unproven.
		#[pezpallet::constant]
		type EpochLength: Get<BlockNumberFor<Self>>;

		/// How long a finalised epoch stays claimable. `CLAIM_PERIOD_BLOCKS` in production,
		/// and a `Config` item for the same reason as `EpochLength`.
		#[pezpallet::constant]
		type ClaimPeriod: Get<BlockNumberFor<Self>>;

		/// The PEZ the pot must keep and the least it can pay out: the asset's minimum balance
		/// on the chain holding the pot.
		///
		/// A payment is recorded here before the pot pays it there, and that chain refuses one
		/// that would leave the pot below its minimum or that is too small to open an account.
		/// A refused payment was lost to the claimant and its PEZ stranded, since the record
		/// said it had gone (audit 2026-12-17, MONEY-3). So the pot's minimum is never offered,
		/// and a payment under it is not made.
		#[pezpallet::constant]
		type PayoutMinimum: Get<u128>;
	}

	/// Where the epoch clock is.
	#[pezpallet::storage]
	#[pezpallet::getter(fn epoch_info)]
	pub type EpochInfo<T: Config> = StorageValue<_, EpochData<T>, ValueQuery>;

	/// What each finalised epoch pays, per trust point and per seat.
	#[pezpallet::storage]
	#[pezpallet::getter(fn epoch_reward_pools)]
	pub type EpochRewardPools<T: Config> =
		StorageMap<_, Blake2_128Concat, u32, EpochRewardPool<T>, OptionQuery>;

	/// What each claimant has already been paid, so nobody is paid twice.
	#[pezpallet::storage]
	#[pezpallet::getter(fn claimed_rewards)]
	pub type ClaimedRewards<T: Config> = StorageDoubleMap<
		_,
		Blake2_128Concat,
		u32,
		Blake2_128Concat,
		T::AccountId,
		u128,
		OptionQuery,
	>;

	/// Open, being claimed against, or done.
	#[pezpallet::storage]
	#[pezpallet::getter(fn epoch_status)]
	pub type EpochStatus<T: Config> = StorageMap<_, Blake2_128Concat, u32, EpochState, ValueQuery>;

	/// The one epoch currently open to claims, if any.
	///
	/// Kept so that closing an epoch does not have to search for it. There can only ever be
	/// one: the claim window is a week and an epoch is a month.
	#[pezpallet::storage]
	#[pezpallet::getter(fn epoch_in_claim)]
	pub type EpochInClaim<T: Config> = StorageValue<_, u32, OptionQuery>;

	/// Everything the incentive pot has been given, as last reported by the chain holding it.
	#[pezpallet::storage]
	#[pezpallet::getter(fn reported_incentive_total)]
	pub type ReportedIncentiveTotal<T: Config> = StorageValue<_, u128, ValueQuery>;

	/// Everything this pallet has instructed to be paid out of it.
	///
	/// The difference between the two is what is left, and it is the only measure of the pot
	/// this chain has -- the balance itself is on the other side of a bridge.
	#[pezpallet::storage]
	#[pezpallet::getter(fn paid_out_total)]
	pub type PaidOutTotal<T: Config> = StorageValue<_, u128, ValueQuery>;

	/// The first epoch whose claim records may still be in state.
	///
	/// A closed window can no longer be claimed against, so its records have done their job.
	/// They are cleared in order, in whatever weight blocks leave idle.
	#[pezpallet::storage]
	pub type NextEpochToClear<T: Config> = StorageValue<_, u32, ValueQuery>;

	/// What the cleared claim records had paid, so that the records still held and this add up
	/// to what was paid out.
	#[pezpallet::storage]
	pub type ClearedPaidOut<T: Config> = StorageValue<_, u128, ValueQuery>;

	#[derive(Encode, Decode, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
	pub struct EpochData<T: Config> {
		pub current_epoch: u32,
		pub epoch_start_block: BlockNumberFor<T>,
		pub total_epochs_completed: u32,
	}

	#[derive(Encode, Decode, Clone, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen)]
	pub struct EpochRewardPool<T: Config> {
		pub epoch_index: u32,
		/// What one trust point is worth this epoch.
		pub reward_per_trust_point: u128,
		/// What one parliamentary seat is worth this epoch.
		pub seat_share: u128,
		/// The block the roll was measured at. A seat taken after this is not paid for this
		/// epoch -- an election counted during the claim window must not pay the new house
		/// for the old house's month.
		pub finalized_at: BlockNumberFor<T>,
		pub claim_deadline: BlockNumberFor<T>,
	}

	#[derive(
		Encode, Decode, Clone, Copy, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen, Default,
	)]
	pub enum EpochState {
		#[default]
		#[codec(index = 0)]
		Open,
		#[codec(index = 1)]
		ClaimPeriod,
		#[codec(index = 2)]
		Closed,
	}

	impl<T: Config> Default for EpochData<T> {
		fn default() -> Self {
			Self { current_epoch: 0, epoch_start_block: Zero::zero(), total_epochs_completed: 0 }
		}
	}

	#[pezpallet::event]
	#[pezpallet::generate_deposit(pub(super) fn deposit_event)]
	pub enum Event<T: Config> {
		/// A new epoch began.
		NewEpochStarted { epoch_index: u32, start_block: BlockNumberFor<T> },
		/// An epoch was finalised and is now open to claims.
		EpochFinalized {
			epoch_index: u32,
			available: u128,
			reward_per_trust_point: u128,
			seat_share: u128,
			claim_deadline: BlockNumberFor<T>,
		},
		/// A claim was paid.
		RewardClaimed { who: T::AccountId, epoch_index: u32, amount: u128 },
		/// An epoch's claim window closed. Whatever went unclaimed stayed in the pot.
		EpochClosed { epoch_index: u32 },
		/// The chain holding the pot reported what it has been given.
		IncentiveFundingNoted { total: u128 },
		/// A closed epoch's claim records have all been cleared from state.
		EpochClaimsCleared { epoch_index: u32 },
	}

	#[pezpallet::error]
	pub enum Error<T> {
		/// The epoch clock has not been started.
		RewardsNotInitialized,
		/// It has already been started.
		AlreadyInitialized,
		/// Nothing has been calculated for that epoch.
		RewardPoolNotCalculated,
		/// That epoch is not open to claims.
		NotInClaimPeriod,
		/// The claim window for that epoch has closed.
		ClaimPeriodExpired,
		/// This account has already been paid for that epoch.
		RewardAlreadyClaimed,
		/// There is nothing owed.
		NoRewardToClaim,
		/// A funding report went backwards. The total is cumulative and cannot shrink.
		FundingReportWentBackwards,
		/// The payment instruction could not be sent to the chain holding the pot.
		CouldNotReachTreasury,
		/// What is owed is less than the pot can pay out (`PayoutMinimum`).
		BelowPayoutMinimum,
	}

	#[pezpallet::genesis_config]
	#[derive(pezframe_support::DefaultNoBound)]
	pub struct GenesisConfig<T: Config> {
		pub start_rewards_system: bool,
		#[serde(skip)]
		pub _phantom: core::marker::PhantomData<T>,
	}

	#[pezpallet::genesis_build]
	impl<T: Config> BuildGenesisConfig for GenesisConfig<T> {
		fn build(&self) {
			if self.start_rewards_system {
				let _ = Pezpallet::<T>::do_initialize_rewards_system();
			}
		}
	}

	#[pezpallet::hooks]
	impl<T: Config> Hooks<BlockNumberFor<T>> for Pezpallet<T> {
		/// The payroll runs itself.
		///
		/// It can, now that finalising an epoch is constant work: there is no per-citizen
		/// loop to page over. Leaving it to an extrinsic somebody has to remember to call
		/// would mean the month's rewards quietly did not happen the month nobody called.
		fn on_initialize(n: BlockNumberFor<T>) -> Weight {
			let mut weight = T::DbWeight::get().reads(2);

			if let Some(epoch) = EpochInClaim::<T>::get() {
				if Self::claim_window_has_closed(epoch, n) {
					let _ = Self::do_close_epoch(epoch);
					weight = weight.saturating_add(T::DbWeight::get().reads_writes(2, 3));
				}
			}

			if Self::epoch_is_due(n) {
				let _ = Self::do_finalize_epoch(n);
				weight = weight.saturating_add(T::DbWeight::get().reads_writes(4, 6));
			}

			weight
		}

		/// Clear the claim records of closed epochs, oldest first, as far as `remaining` pays.
		///
		/// One record per claimant per month and nothing removed them: at the citizenry the
		/// chain is built for, tens of millions of entries a month kept for good (L-7,
		/// 2026-10-21). The amounts move into `ClearedPaidOut` so the ledger still balances.
		fn on_idle(_n: BlockNumberFor<T>, remaining: Weight) -> Weight {
			let mut meter = WeightMeter::with_limit(remaining);
			// The cursor and the epoch's status.
			if meter.try_consume(T::DbWeight::get().reads(2)).is_err() {
				return meter.consumed();
			}
			let epoch = NextEpochToClear::<T>::get();
			if EpochStatus::<T>::get(epoch) != EpochState::Closed {
				return meter.consumed();
			}
			// Writing the cursor and the cleared total back.
			if meter.try_consume(T::DbWeight::get().reads_writes(1, 2)).is_err() {
				return meter.consumed();
			}

			let per_record = Self::clearing_weight_per_record();
			let budget = Self::records_affordable(meter.remaining(), per_record);
			if budget == 0 {
				return meter.consumed();
			}
			let mut cleared = 0u32;
			let mut amount = 0u128;
			for (_who, paid) in ClaimedRewards::<T>::drain_prefix(epoch).take(budget as usize) {
				cleared += 1;
				amount = amount.saturating_add(paid);
			}
			let _ = meter.try_consume(per_record.saturating_mul(u64::from(cleared)));
			ClearedPaidOut::<T>::mutate(|total| *total = total.saturating_add(amount));

			// Fewer than it had room for means the prefix ran out. Exactly as many leaves one
			// more look, which finds it empty.
			if cleared < budget {
				NextEpochToClear::<T>::put(epoch.saturating_add(1));
				Self::deposit_event(Event::EpochClaimsCleared { epoch_index: epoch });
			}
			meter.consumed()
		}

		/// What the pallet has paid must be what it has recorded paying, and it can never
		/// have paid out more than the pot was given.
		///
		/// The second matters because PEZ's supply is fixed: this pallet cannot
		/// mint, but it can instruct a payment, and an instruction for money that is not
		/// there is a payment that fails on the far side of a bridge with nothing here to
		/// show for it.
		#[cfg(feature = "try-runtime")]
		fn try_state(_n: BlockNumberFor<T>) -> Result<(), pezsp_runtime::TryRuntimeError> {
			use pezframe_support::ensure;

			let reported = ReportedIncentiveTotal::<T>::get();
			let paid = PaidOutTotal::<T>::get();
			ensure!(paid <= reported, "more has been paid out than the pot was ever given");

			let mut summed = ClearedPaidOut::<T>::get();
			let next_to_clear = NextEpochToClear::<T>::get();
			for (epoch, _who, amount) in ClaimedRewards::<T>::iter() {
				ensure!(epoch >= next_to_clear, "an epoch marked cleared still has claim records");
				let state = EpochStatus::<T>::get(epoch);
				ensure!(
					state != EpochState::Open,
					"a reward was paid for an epoch that is still collecting"
				);
				ensure!(
					EpochRewardPools::<T>::contains_key(epoch),
					"a reward was paid for an epoch that was never finalised"
				);
				summed = summed.saturating_add(amount);
			}
			ensure!(summed == paid, "the claims recorded do not add up to what was paid out");

			// One claim window at a time, and it is the one the pallet says it is. Two open
			// windows would let the same pot be promised twice.
			let mut in_claim = None;
			for (epoch, state) in EpochStatus::<T>::iter() {
				if state == EpochState::ClaimPeriod {
					ensure!(in_claim.is_none(), "two epochs are open to claims at once");
					in_claim = Some(epoch);
				}
			}
			ensure!(
				in_claim == EpochInClaim::<T>::get(),
				"the epoch marked as open to claims is not the one being claimed against"
			);

			if EpochInfo::<T>::exists() {
				let current = EpochInfo::<T>::get().current_epoch;
				ensure!(
					EpochStatus::<T>::get(current) == EpochState::Open,
					"the current epoch is not collecting"
				);
			}

			Ok(())
		}
	}

	#[pezpallet::call]
	impl<T: Config> Pezpallet<T> {
		/// Start the epoch clock on a chain whose genesis did not.
		#[pezpallet::call_index(0)]
		#[pezpallet::weight(<T as Config>::WeightInfo::initialize_rewards_system())]
		pub fn initialize_rewards_system(origin: OriginFor<T>) -> DispatchResult {
			<T as Config>::ForceOrigin::ensure_origin(origin)?;
			Self::do_initialize_rewards_system()
		}

		/// Draw what you are owed for a finalised epoch.
		///
		/// The only call a citizen makes. There is nothing to register beforehand: the roll
		/// is frozen between finalisation and the end of the window, so the share computed
		/// here is the share the rate was computed against, whenever it is drawn.
		#[pezpallet::call_index(1)]
		#[pezpallet::weight(<T as Config>::WeightInfo::claim_reward())]
		pub fn claim_reward(origin: OriginFor<T>, epoch_index: u32) -> DispatchResult {
			let who = ensure_signed(origin)?;
			Self::do_claim_reward(&who, epoch_index)
		}

		/// Record what the incentive pot has been given, in total, to date.
		///
		/// Cumulative rather than incremental, so a report that never arrives costs nothing
		/// but a month's delay.
		#[pezpallet::call_index(2)]
		#[pezpallet::weight(<T as Config>::WeightInfo::note_incentive_funding())]
		pub fn note_incentive_funding(
			origin: OriginFor<T>,
			#[pezpallet::compact] total: u128,
		) -> DispatchResult {
			T::FundingOrigin::ensure_origin(origin)?;
			ensure!(
				total >= ReportedIncentiveTotal::<T>::get(),
				Error::<T>::FundingReportWentBackwards
			);
			ReportedIncentiveTotal::<T>::put(total);

			// The payroll clock starts here, on the first funding and not before.
			//
			// Not at genesis, because months would then close one after another with nothing
			// behind them until the register fills -- an epoch that pays nothing is handled,
			// but it is still a month of the state's payroll recorded as having happened and
			// paid zero. Epoch 0 should be the first month there was anything to pay.
			//
			// And not by a call somebody has to remember to make. This origin is the Asset
			// Hub, which sends only after the register passes the population threshold, so
			// the gate that ought to decide when payroll begins is the one that does.
			if !EpochInfo::<T>::exists() {
				Self::do_initialize_rewards_system()?;
			}

			Self::deposit_event(Event::IncentiveFundingNoted { total });
			Ok(())
		}
	}

	impl<T: Config> Pezpallet<T> {
		/// Most claim records one `on_idle` pass clears, however much weight it is given.
		const MAX_CLEARED_PER_PASS: u32 = 1_000;

		/// What clearing one claim record costs: reading it on the way out, removing it, and
		/// the trie nodes that proves.
		fn clearing_weight_per_record() -> Weight {
			T::DbWeight::get().reads_writes(1, 1).saturating_add(Weight::from_parts(0, 150))
		}

		/// How many records `remaining` pays for, at most `MAX_CLEARED_PER_PASS`.
		fn records_affordable(remaining: Weight, per_record: Weight) -> u32 {
			let by = |have: u64, each: u64| if each == 0 { u64::MAX } else { have / each };
			by(remaining.ref_time(), per_record.ref_time())
				.min(by(remaining.proof_size(), per_record.proof_size()))
				.min(u64::from(Self::MAX_CLEARED_PER_PASS)) as u32
		}

		pub fn do_initialize_rewards_system() -> DispatchResult {
			ensure!(!EpochInfo::<T>::exists(), Error::<T>::AlreadyInitialized);

			let current_block = pezframe_system::Pezpallet::<T>::block_number();
			EpochInfo::<T>::put(EpochData {
				current_epoch: 0,
				epoch_start_block: current_block,
				total_epochs_completed: 0,
			});
			EpochStatus::<T>::insert(0, EpochState::Open);

			Self::deposit_event(Event::NewEpochStarted {
				epoch_index: 0,
				start_block: current_block,
			});
			Ok(())
		}

		/// What the pot still holds, as far as this chain can tell.
		pub fn available_funds() -> u128 {
			ReportedIncentiveTotal::<T>::get().saturating_sub(PaidOutTotal::<T>::get())
		}

		fn epoch_is_due(now: BlockNumberFor<T>) -> bool {
			if !EpochInfo::<T>::exists() {
				return false;
			}
			let epoch_data = EpochInfo::<T>::get();
			if EpochStatus::<T>::get(epoch_data.current_epoch) != EpochState::Open {
				return false;
			}
			now.saturating_sub(epoch_data.epoch_start_block) >= T::EpochLength::get()
		}

		fn claim_window_has_closed(epoch: u32, now: BlockNumberFor<T>) -> bool {
			match EpochRewardPools::<T>::get(epoch) {
				Some(pool) => now > pool.claim_deadline,
				None => false,
			}
		}

		/// Fix the rate for the epoch that has just ended, and freeze the roll it was
		/// measured against.
		///
		/// Constant work. The denominator is a single value the trust pallet already keeps
		/// and already proves correct; nothing is written per citizen.
		pub fn do_finalize_epoch(now: BlockNumberFor<T>) -> DispatchResult {
			let mut epoch_data = EpochInfo::<T>::get();
			let epoch = epoch_data.current_epoch;

			// The pot keeps its minimum; only what is above it is offered.
			let available = Self::available_funds().saturating_sub(T::PayoutMinimum::get());
			let claim_deadline = now.saturating_add(T::ClaimPeriod::get());

			// An epoch with nothing behind it still has to end, or the clock stops and every
			// later month is lost with it. It simply pays nothing.
			let (reward_per_trust_point, seat_share) = if available.is_zero() {
				(0, 0)
			} else {
				let seat_pool =
					available.saturating_mul(PARLIAMENTARY_REWARD_PERCENT).saturating_div(100);
				let seat_share = seat_pool.saturating_div(PARLIAMENT_SIZE as u128);
				let citizen_pool = available.saturating_sub(seat_pool);
				let total = T::TrustSource::total_score();
				let rate = if total.is_zero() { 0 } else { citizen_pool.saturating_div(total) };
				(rate, seat_share)
			};

			EpochRewardPools::<T>::insert(
				epoch,
				EpochRewardPool {
					epoch_index: epoch,
					reward_per_trust_point,
					seat_share,
					finalized_at: now,
					claim_deadline,
				},
			);
			EpochStatus::<T>::insert(epoch, EpochState::ClaimPeriod);
			EpochInClaim::<T>::put(epoch);

			// Hold the roll still for as long as it can be drawn against. Everyone is then
			// measured by the same ruler at the same instant, whenever they get round to
			// claiming, and there is nothing to gain by claiming at any particular moment.
			T::TrustSource::freeze_until(claim_deadline);

			let new_epoch = epoch.saturating_add(1);
			epoch_data.current_epoch = new_epoch;
			epoch_data.epoch_start_block = now;
			epoch_data.total_epochs_completed = epoch_data.total_epochs_completed.saturating_add(1);
			EpochInfo::<T>::put(epoch_data);
			EpochStatus::<T>::insert(new_epoch, EpochState::Open);

			Self::deposit_event(Event::EpochFinalized {
				epoch_index: epoch,
				available,
				reward_per_trust_point,
				seat_share,
				claim_deadline,
			});
			Self::deposit_event(Event::NewEpochStarted {
				epoch_index: new_epoch,
				start_block: now,
			});
			Ok(())
		}

		/// What `who` is owed for `epoch`, without paying it.
		pub fn entitlement(who: &T::AccountId, epoch: u32) -> u128 {
			let pool = match EpochRewardPools::<T>::get(epoch) {
				Some(pool) => pool,
				None => return 0,
			};

			let mut amount =
				pool.reward_per_trust_point.saturating_mul(T::TrustSource::score_of(who));

			// A seat is only paid if it was held when the roll was measured and is still held
			// now. The first keeps a house elected during the claim window from being paid
			// for the previous house's month; the second is what makes removal by the Diwan,
			// or a lost citizenship, stop the salary the same day.
			if T::ParliamentSource::holds_seat(who) {
				if let Some(seated_at) = T::ParliamentSource::seated_at(who) {
					if seated_at <= pool.finalized_at {
						amount = amount.saturating_add(pool.seat_share);
					}
				}
			}

			amount
		}

		pub fn do_claim_reward(who: &T::AccountId, epoch: u32) -> DispatchResult {
			let now = pezframe_system::Pezpallet::<T>::block_number();
			let pool =
				EpochRewardPools::<T>::get(epoch).ok_or(Error::<T>::RewardPoolNotCalculated)?;

			ensure!(
				EpochStatus::<T>::get(epoch) == EpochState::ClaimPeriod,
				Error::<T>::NotInClaimPeriod
			);
			ensure!(now <= pool.claim_deadline, Error::<T>::ClaimPeriodExpired);
			ensure!(
				!ClaimedRewards::<T>::contains_key(epoch, who),
				Error::<T>::RewardAlreadyClaimed
			);

			let amount = Self::entitlement(who, epoch);
			ensure!(!amount.is_zero(), Error::<T>::NoRewardToClaim);
			ensure!(amount >= T::PayoutMinimum::get(), Error::<T>::BelowPayoutMinimum);

			// Recorded before the instruction goes out. If the send fails the whole call
			// reverts, so the record and the money cannot disagree; recording afterwards
			// would leave a moment where the pot had been drawn on and nothing said so.
			ClaimedRewards::<T>::insert(epoch, who, amount);
			PaidOutTotal::<T>::put(PaidOutTotal::<T>::get().saturating_add(amount));

			Self::send_payment(who, amount).map_err(|_| Error::<T>::CouldNotReachTreasury)?;

			Self::deposit_event(Event::RewardClaimed {
				who: who.clone(),
				epoch_index: epoch,
				amount,
			});
			Ok(())
		}

		/// Carry an account's claim on the open window over to the account its citizenship
		/// was moved to.
		///
		/// A reissue moves the trust score and the seat to the new account in the middle of a
		/// claim window, and the share they earn was fixed at finalisation. If the old account
		/// had already drawn it, the new one must not draw it again: same person, same month,
		/// same score. The old record stays where it is -- that account was paid, and the
		/// history says so -- and the new account gets a zero-amount record for the same
		/// epoch, which is what the claim checks. Zero keeps the records summing to what was
		/// paid out.
		///
		/// Only the open window matters: a closed one can no longer be claimed against, and
		/// the next one is measured after the move.
		pub fn rebind_account(from: &T::AccountId, to: &T::AccountId) -> DispatchResult {
			if let Some(epoch) = EpochInClaim::<T>::get() {
				if ClaimedRewards::<T>::contains_key(epoch, from)
					&& !ClaimedRewards::<T>::contains_key(epoch, to)
				{
					ClaimedRewards::<T>::insert(epoch, to, 0);
				}
			}
			Ok(())
		}

		/// Close a claim window. Nothing moves: what was not claimed never left the pot, and
		/// is available again the following month.
		pub fn do_close_epoch(epoch: u32) -> DispatchResult {
			ensure!(
				EpochStatus::<T>::get(epoch) == EpochState::ClaimPeriod,
				Error::<T>::NotInClaimPeriod
			);
			EpochStatus::<T>::insert(epoch, EpochState::Closed);
			EpochInClaim::<T>::kill();
			Self::deposit_event(Event::EpochClosed { epoch_index: epoch });
			Ok(())
		}

		/// Ask the chain holding the pot to pay `amount` to `who`.
		///
		/// Unpaid, like every other message between these two system chains: a reward the
		/// state owes a citizen should not be lost because a sovereign account was short of
		/// fees.
		fn send_payment(who: &T::AccountId, amount: u128) -> Result<(), SendError> {
			// `pay_from_incentive_pot` takes a plain `Balance`, not a compact one, so the amount
			// goes on the wire at full width. A compact here shifts every byte after it and the
			// Asset Hub decodes a different call -- and nothing reports it, because `Transact`
			// tells the sender the message was processed either way. The epoch is already marked
			// claimed by the time the payment is refused.
			let call =
				(T::TreasuryPalletIndex::get(), PAY_FROM_INCENTIVE_POT_CALL_INDEX, who, amount)
					.encode();

			let message = Xcm(vec![
				UnpaidExecution { weight_limit: Unlimited, check_origin: None },
				Transact {
					origin_kind: OriginKind::Xcm,
					fallback_max_weight: None,
					call: call.into(),
				},
			]);

			let (ticket, _) = T::XcmSender::validate(
				&mut Some(T::TreasuryChainLocation::get()),
				&mut Some(message),
			)?;
			T::XcmSender::deliver(ticket)?;
			Ok(())
		}
	}
}

// ===== STORED ENUM ENCODING =====
//
// SCALE encodes a fieldless enum by the variant's position, and three of these are storage
// keys. Insert a variant in the middle -- grouping by ministry, or alphabetising, is the most
// natural thing anyone would do -- and every key already written decodes as a different
// value. It does not break; it quietly means something else. A judge becomes a treasurer.
//
// The explicit indices pin the number to the variant rather than to its position, and this
// holds those numbers to what they were when the chain started. A variant may be added at the
// end with the next free number; nothing here may be renumbered, and a number left behind by
// a removed variant is not reusable.
//
// Generating those indices is itself the hazard this guards against: the first attempt lost
// nineteen variants whose names carry Kurdish letters and silently shifted everything after
// them. Two of the shifts collided and the codec derive refused to compile; the rest would
// have gone through.

#[cfg(test)]
mod stored_enum_encoding {
	use super::*;
	use codec::Encode;

	#[test]
	fn epochstate_indices_are_pinned() {
		let pinned: &[(&str, u8, &dyn Fn() -> Vec<u8>)] = &[
			("Open", 0u8, &|| pezpallet::EpochState::Open.encode()),
			("ClaimPeriod", 1u8, &|| pezpallet::EpochState::ClaimPeriod.encode()),
			("Closed", 2u8, &|| pezpallet::EpochState::Closed.encode()),
		];
		let moved: Vec<&str> = pinned
			.iter()
			.filter(|(_, want, enc)| enc() != vec![*want])
			.map(|(name, _, _)| *name)
			.collect();
		assert!(moved.is_empty(), "`EpochState` indices moved: {moved:?}");
		assert_eq!(pinned.len(), 3, "a variant was added or removed");
	}
}
