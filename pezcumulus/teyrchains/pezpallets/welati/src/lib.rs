// This file is part of PezkuwiChain.

// Copyright (C) Dijital Kurdistan Tech Institute
// SPDX-License-Identifier: Apache-2.0

#![cfg_attr(not(feature = "std"), no_std)]

//! # Welati (Governance) Pezpallet
//!
//! A comprehensive governance pezpallet implementing elections, voting, and government structure
//! management.
//!
//! ## Overview
//!
//! The Welati pezpallet provides complete governance infrastructure including:
//! - **Presidential Elections**: Direct democratic election of Serok (President)
//! - **Parliamentary Elections**: District-based representation in parliament
//! - **Cabinet Formation**: Prime Minister selection and ministerial appointments
//! - **Diwan Council**: Advisory council elections
//! - **Proposal System**: Legislative proposals and voting mechanisms
//! - **Official Appointments**: Non-elected government positions
//!
//! ## Government Structure
//!
//! ### Executive Branch
//! - **Serok** (President): Head of state, elected by popular vote
//! - **SerokWeziran** (Prime Minister): Head of government, appointed by President
//! - **Ministers**: Cabinet members appointed by PM, confirmed by Parliament
//!   - Minister of Finance (WezireDarayiye)
//!   - Minister of Defense (WezireParez)
//!   - Minister of Justice (WezireDad)
//!   - Minister of Education (WezireBelaw)
//!   - Minister of Health (WezireTend)
//!   - Minister of Water Resources (WezireAva)
//!   - Minister of Culture (WezireCand)
//!
//! ### Legislative Branch
//! - **Parliament**: Elected representatives (size configurable)
//! - **Parliamentary Speaker** (SerokiMeclise): Elected from parliament members
//! - **District System**: Electoral districts for regional representation
//!
//! ### Advisory Council
//! - **Diwan**: Council of appointed and elected advisors
//! - **Diwan Members** (EndameDiwane): Mixed selection process
//!
//! ## Election System
//!
//! ### Presidential Election
//! - Requires minimum endorsements from citizens
//! - Candidacy period for registration
//! - Campaign period for public engagement
//! - Direct popular vote
//! - Winner takes office immediately
//!
//! ### Parliamentary Election
//! - District-based representation
//! - Multiple seats per district
//! - Trust-score weighted voting
//! - Proportional representation within districts
//!
//! ### Election Phases
//! 1. **Candidacy Period**: Citizens register as candidates
//! 2. **Campaign Period**: Candidates campaign for votes
//! 3. **Voting Period**: Citizens cast votes
//! 4. **Finalization**: Results calculated, winners take office
//!
//! ## Proposal & Voting System
//!
//! ### Proposal Types
//! - Legislative proposals
//! - Constitutional amendments
//! - Budget proposals
//! - Appointments confirmation
//!
//! ### Voting Mechanism
//! - Parliament members vote on proposals
//! - Voting power based on trust scores
//! - Quorum requirements
//! - Multiple voting options (yes/no/abstain)
//!
//! ## Integration with Roles (Tiki)
//!
//! Elections automatically assign Tiki (role NFTs):
//! - Presidential winner gets Serok tiki
//! - Parliament winners get Parlementer tiki
//! - Appointed ministers get respective Wezire tikis
//! - Diwan members get EndameDiwane tiki
//!
//! ## Interface
//!
//! ### Election Extrinsics
//! - `initiate_election(election_type)` - Start new election process
//! - `register_candidate(election_id, district)` - Register as candidate
//! - `cast_vote(election_id, candidate, vote_weight)` - Cast vote in election
//! - `finalize_election(election_id)` - Calculate results and assign positions
//!
//! ### Appointment Extrinsics
//! - `nominate_official(position, nominee)` - Nominate for government position
//! - `approve_appointment(position, nominee)` - Confirm appointment (Parliament)
//!
//! ### Proposal Extrinsics
//! - `submit_proposal(title, description, call)` - Submit legislative proposal
//! - `vote_on_proposal(proposal_id, vote)` - Vote on active proposal
//!
//! ### Storage
//! - `ParliamentMembers` - Active parliament members
//! - `DiwanMembers` - Active Diwan council members
//! - `ActiveElections` - Ongoing election processes
//! - `Proposals` - Legislative proposals and their status
//!
//! ## Security & Requirements
//! - KYC approval required for all participation
//! - Trust score minimums for candidacy
//! - Endorsement requirements prevent spam candidates
//! - Deposit required for candidacy (slashed if withdrawn)
//! - Vote weighting prevents sybil attacks
//!
//! ## Runtime Integration Example
//!
//! ```ignore
//! impl pezpallet_welati::Config for Runtime {
//!     type RuntimeEvent = RuntimeEvent;
//!     type WeightInfo = pezpallet_welati::weights::BizinikiwiWeight<Runtime>;
//!     type Randomness = RandomnessCollectiveFlip;
//!     type RuntimeCall = RuntimeCall;
//!     type TrustScoreSource = Trust;
//!     type TikiSource = Tiki;
//!     type CitizenSource = IdentityKyc;
//!     type KycSource = IdentityKyc;
//!     type ParliamentSize = ConstU32<201>;
//!     type DiwanSize = ConstU32<50>;
//!     type ElectionPeriod = ConstU32<1_728_000>; // ~4 months
//!     type CandidacyPeriod = ConstU32<43_200>; // ~3 days
//!     type CampaignPeriod = ConstU32<144_000>; // ~10 days
//!     type ElectoralDistricts = ConstU32<10>;
//!     type CandidacyDeposit = ConstU128<100_000_000_000_000>; // 100 tokens
//!     type PresidentialEndorsements = ConstU32<1000>;
//!     type ParliamentaryEndorsements = ConstU32<100>;
//! }
//! ```

pub use pezpallet::*;
pub mod migrations;
pub mod types;
pub mod weights; // Storage migrations

// Re-exported so the generated runtime weights can name it.
//
// `pezframe-omni-bencher` writes `impl<T> pezpallet_{name}::WeightInfo for WeightInfo<T>` -- the
// crate root, never the module. Without this line the generated file does not compile and the
// only way to use it was to edit the path by hand after every regeneration, which is a patch
// that silently disappears the next time the weights are taken. Measured 2026-09-21.
pub use weights::WeightInfo;

#[cfg(feature = "runtime-benchmarks")]
mod benchmarking;
#[cfg(any(test, feature = "fuzzing"))]
pub mod mock;
#[cfg(test)]
mod tests;

use crate::types::*;

// The `WeightInfo` trait and its `()` impl live in `weights.rs`, with the numbers the
// benchmarks produce. A second copy of both used to sit here -- eight hand-written figures
// with no storage costs attached at all -- and it was the one the pallet's `Config` named, so
// `weights.rs` was dead and both People runtimes bound `type WeightInfo = ()` to the hand
// figures. Every call on both chains was priced without the reads and writes it makes.
// `check-zero-weights.py` did not see it: the fallback is not zero, it is merely wrong, and
// wrong in the direction where nobody notices.

// Not feature-gated. `return_candidacy_deposits` names `Currency<T::AccountId>::Balance` in
// every configuration, so gating the import to `not(runtime-benchmarks)` did not silence a
// warning -- it removed the trait from scope in the build that check-benches runs.
use pezframe_support::traits::Currency;
use pezframe_support::{
	dispatch::{GetDispatchInfo, PostDispatchInfo},
	pezpallet_prelude::*,
	traits::{EnsureOrigin, Get, OnUnbalanced, Polling, Randomness, ReservableCurrency},
	weights::Weight,
};
use pezframe_system::pezpallet_prelude::*;
#[cfg(not(any(test, feature = "runtime-benchmarks")))]
use pezpallet_identity_kyc::types::KycLevel;
use pezpallet_identity_kyc::types::KycStatus;
use pezpallet_tiki::{Tiki, TikiScoreProvider};
use pezpallet_trust::TrustScoreProvider;
use pezsp_runtime::traits::{Bounded, Dispatchable, Saturating};
// Not feature-gated, for the same reason as `Currency` above: `return_candidacy_deposits`
// calls `saturated_into` in every configuration.
use pezsp_runtime::SaturatedConversion;
use pezsp_std::{vec, vec::Vec};
use xcm::latest::prelude::*;

/// `pezpallet-pez-treasury::activate_distribution`, by call index.
///
/// Kept next to the pallet-index constant it is used with, because the pair is the whole
/// address of a call on another chain and neither half means anything alone.
/// The most per-citizen entries one clearing call removes. Enough that a finished question can
/// be cleared in a few hundred calls, small enough that one of them fits a block with room left.
pub const MAX_CLEARED_PER_CALL: u32 = 1_000;

/// The most proposals one member may have open at once.
///
/// Opening a proposal is free for whoever may open one, and every proposal stays in storage
/// with up to a vote per member until somebody clears it. Free and unbounded meant one member
/// could write as many permanent kilobyte records as they could sign. Ten is more than any
/// member needs in flight -- a proposal closes within one election period whether or not it
/// passes -- and two hundred and one members times ten is a bound the state can carry.
pub const MAX_OPEN_PROPOSALS_PER_PROPOSER: u32 = 10;

/// How many nominations one minister or the President may have open at once. An open
/// nomination is a record nobody else can remove before its deadline, so their number is a
/// limit on what one key can make the state carry.
pub const MAX_OPEN_NOMINATIONS_PER_NOMINATOR: u32 = 10;

const ACTIVATE_DISTRIBUTION_CALL_INDEX: u8 = 0;

/// `pezpallet-pez-treasury::spend_from_government_pot`, by call index.
const SPEND_FROM_GOVERNMENT_POT_CALL_INDEX: u8 = 1;

/// What a benchmark needs true before a pot's spend can leave this chain.
///
/// Both payment calls send an XCM, and on a real People runtime the router refuses one to a
/// sibling with no open channel -- `CouldNotReachTreasury`, which is the pallet reporting the
/// truth. A benchmark starting from a bare genesis has no channel, so without this the two
/// calls cannot be measured at all and their weights stay borrowed from a call that does no
/// such work.
///
/// Benchmark-only. Nothing in production may reach it, because a pallet that could open its
/// own delivery route would be deciding a thing the runtime decides.
#[cfg(feature = "runtime-benchmarks")]
pub trait BenchmarkHelper<AccountId> {
	/// Open whatever the sender needs so a spend addressed to the treasury chain leaves.
	fn ensure_treasury_reachable();

	/// Give `who` the citizen NFT the register needs before it will seat anybody.
	///
	/// Here rather than in the benchmark because the NFT lives in `pezpallet-nfts`, which this
	/// pallet does not depend on and should not start depending on to make a measurement
	/// possible. The runtime has both pallets already.
	fn make_citizen(who: &AccountId);

	/// Open whatever the sender needs so a message addressed to the relay leaves.
	///
	/// `court_whitelists_on_the_relay` sends upward, and a bare genesis has no host
	/// configuration for the router to check the message against -- the same refusal, for
	/// the same reason, as the treasury's.
	fn ensure_relay_reachable();

	/// Give `who` a trust score, which voting, backing and opening an initiative require.
	///
	/// The score is another pallet's, and a benchmark genesis has nobody with one, so the
	/// runtime writes it. Nothing to do where the trust source already answers for anyone.
	fn give_trust(_who: &AccountId) {}
}

#[cfg(feature = "runtime-benchmarks")]
impl<AccountId> BenchmarkHelper<AccountId> for () {
	fn ensure_treasury_reachable() {}
	fn make_citizen(_who: &AccountId) {}
	fn ensure_relay_reachable() {}
}

/// `pezpallet_treasury::spend` on the Asset Hub's airdrop instance, by call index.
///
/// Five, because that is where `spend` sits in the treasury pallet -- the same number for
/// every instance, since instances share the pallet's call enum and differ only by which
/// pallet index carries them. The instance is addressed by `AirdropPotPalletIndex`, not by
/// this.
const TREASURY_SPEND_CALL_INDEX: u8 = 5;

/// `whitelist_call` in the relay's `pezpallet_whitelist`.
///
/// Load-bearing and unchecked by the compiler, like every other index this pallet sends. The
/// relay's `the_whitelist_call_encodes_the_way_people_builds_it` is what holds the two ends
/// together; without it a renumbering upstream would send the court's fast track to whatever
/// call now sits at zero.
const WHITELIST_CALL_INDEX: u8 = 0;

/// `pezpallet-parameters::set_parameter` on the treasury chain, by call index.
const SET_PARAMETER_CALL_INDEX: u8 = 0;

/// The two variant indices that address HEZ's emission rate inside `RuntimeParameters`.
///
/// `RuntimeParameters::Hez(hez::Parameters::InflationRate(key, value))`. The key is a unit
/// struct and encodes to nothing, so the wire form is the two indices followed by the value.
/// `the_emission_call_encodes_the_way_welati_builds_it` on the treasury chain pins the bytes.
const HEZ_PARAMETERS_VARIANT: u8 = 0;
const INFLATION_RATE_VARIANT: u8 = 0;

/// How many seats change hands per block while a handover is being applied.
///
/// A weight ceiling, not a policy: each seat rewrites a citizen NFT's metadata, and two
/// hundred and one of those in the block that counts the votes would be a block nobody else
/// fits into. At ten a block a full replacement takes about forty blocks -- four minutes --
/// during which the election result already stands in `ParliamentMembers`.
const SEATS_PER_BLOCK: u32 = 10;

/// Interface for getting citizenship information from other pallets.
pub trait CitizenInfo {
	/// Returns total approved citizen count.
	fn citizen_count() -> u32;
}

/// How a backed citizens' initiative reaches the ballot.
///
/// The runtime implements this by submitting to the referenda pallet on the proposer's behalf.
/// It is a trait so that this pallet does not have to know what a referendum is made of --
/// it knows who may ask and when enough people have asked with them, and nothing else.
pub trait InitiativeLaunch<AccountId, Hash> {
	/// Put the proposal to the register on the given track.
	///
	/// `track` is the index the runtime's track list gives the origin being asked for; the
	/// runtime maps it back. `hash`/`len` name a preimage that is already stored.
	fn launch(proposer: &AccountId, track: u16, hash: Hash, len: u32) -> DispatchResult;
}

impl<AccountId, Hash> InitiativeLaunch<AccountId, Hash> for () {
	fn launch(_: &AccountId, _: u16, _: Hash, _: u32) -> DispatchResult {
		Err(pezsp_runtime::DispatchError::Other("no ballot to launch onto"))
	}
}

/// The bench, as the body that votes.
///
/// This pallet decides *who* sits on the court -- six the house elects, five the President
/// appoints, both under conditions this pallet enforces. It does not run the court's
/// deliberations; a collective does that, and the runtime hands one in here. Keeping the two
/// apart is what stops the membership from existing twice: this is the only writer, and the
/// collective is only ever told.
pub trait CourtRoster<AccountId> {
	/// Replace the bench's membership with exactly `members`.
	fn set_members(members: Vec<AccountId>);
}

impl<AccountId> CourtRoster<AccountId> for () {
	fn set_members(_members: Vec<AccountId>) {}
}

/// The house, as the body that resolves.
///
/// Same shape and same reason as `CourtRoster`. This pallet decides *who* sits in Parliament;
/// it does not run the house's business, and a collective does. Without this the only origin
/// meaning "Parliament" was one that accepted a single member -- a name promising a body and
/// a check giving one person. An origin standing for the house as a whole has to be seated
/// from the register, and this is the one direction that seating travels.
pub trait HouseRoster<AccountId> {
	/// Replace the house's membership with exactly `members`.
	fn set_members(members: Vec<AccountId>);
}

impl<AccountId> HouseRoster<AccountId> for () {
	fn set_members(_members: Vec<AccountId>) {}
}

/// Move everything one pallet holds about an account onto another account.
///
/// Implemented by every pallet that keys anything on a citizen, and wired as a tuple by the
/// runtime. Defined here rather than in a shared crate because this pallet is the only caller
/// and the register is the only reason the operation exists -- and because the alternative,
/// a dependency edge from six pallets to a seventh, buys nothing the tuple does not.
///
/// Implementations move rather than copy. A reissue that left the retired account holding a
/// copy of anything would be a duplication of standing, which is worse than the loss it is
/// meant to repair.
pub trait RebindAccount<AccountId> {
	fn rebind(from: &AccountId, to: &AccountId) -> DispatchResult;
}

/// A revoked citizen leaves the denominator by leaving the register, so their dormancy has to
/// go with them.
///
/// `active_electorate` is `citizen_count() - DormantCount`, and revocation moves the first
/// term without this. A dormant citizen struck off would be subtracted twice: once by the roll
/// shrinking and once by a dormancy flag nothing clears -- and the electorate would drift a
/// little further below the truth with every revocation, in the direction that makes questions
/// easier to carry.
impl<T: Config> pezpallet_identity_kyc::types::OnCitizenshipRevoked<T::AccountId> for Pezpallet<T> {
	fn on_citizenship_revoked(who: &T::AccountId) {
		Pezpallet::<T>::leave_the_register(who);
	}
}

/// Leaving of one's own accord takes the same seats and the same dormancy flag with it. A
/// judge or member who renounced used to stay on the roll, and with no citizenship left to
/// revoke and no tiki left to take, nothing could remove them.
impl<T: Config> pezpallet_identity_kyc::types::OnCitizenshipRenounced<T::AccountId>
	for Pezpallet<T>
{
	fn on_citizenship_renounced(who: &T::AccountId) {
		Pezpallet::<T>::leave_the_register(who);
	}
}

impl<T: Config> Pezpallet<T> {
	/// Clear what this pallet holds on someone who is no longer a citizen.
	fn leave_the_register(who: &T::AccountId) {
		if Dormant::<T>::take(who).is_some() {
			DormantCount::<T>::mutate(|n| *n = n.saturating_sub(1));
		}
		LastSeenInGovernance::<T>::remove(who);

		// A seat is a citizen's. The tiki pallet strips every role with the citizenship, which
		// stops the salary, but the right to vote in the house and to sit on the court is read
		// from the rolls kept here -- so without this a revoked citizen went on voting in
		// Parliament and judging in the Diwan until the term ran out. The empty seat is then
		// what the vacancy rules are for: an emptied house opens an election, an elected court
		// seat short opens one for that half, an appointed one is the President's to fill.
		Pezpallet::<T>::leave_the_house(who);
		Pezpallet::<T>::leave_the_bench(who);
	}
}

/// A seat the court or the register takes away leaves the roll and the collective with it.
///
/// The house reads its own roll to decide who may propose and vote, and the Parliament
/// collective holds its own copy of the members. Neither followed the tiki: a member whose seat
/// the court revoked went on voting in the house and in the collective's motions, and kept the
/// validator stratum that reads the roll (L-7, 2026-10-21).
impl<T: Config> pezpallet_tiki::OnRoleRevoked<T::AccountId> for Pezpallet<T> {
	fn on_role_revoked(who: &T::AccountId, tiki: Tiki) {
		match tiki {
			Tiki::Parlementer => Self::leave_the_house(who),
			Tiki::EndameDiwane => Self::leave_the_bench(who),
			_ => {},
		}
	}
}

/// Build the `RebindAccount` adapters a runtime needs, one per pallet that keys on a citizen.
///
/// The pallets cannot implement the trait themselves: it is declared here and this pallet
/// already depends on most of them, so an implementation on their side would close a cycle.
/// The runtime is also the only place that knows which pallets it actually has, which is the
/// same reason the tuple is wired there rather than assumed here.
#[macro_export]
macro_rules! impl_rebind_adapters {
	($runtime:ty; $( $adapter:ident => $pallet:ident ),+ $(,)?) => { $(
		pub struct $adapter;
		impl $crate::RebindAccount<<$runtime as pezframe_system::Config>::AccountId>
			for $adapter
		{
			fn rebind(
				from: &<$runtime as pezframe_system::Config>::AccountId,
				to: &<$runtime as pezframe_system::Config>::AccountId,
			) -> pezframe_support::pezpallet_prelude::DispatchResult {
				$pallet::Pezpallet::<$runtime>::rebind_account(from, to)
			}
		}
	)+ };
}

#[impl_trait_for_tuples::impl_for_tuples(8)]
impl<AccountId> RebindAccount<AccountId> for Tuple {
	fn rebind(from: &AccountId, to: &AccountId) -> DispatchResult {
		for_tuples!( #( Tuple::rebind(from, to)?; )* );
		Ok(())
	}
}

#[pezframe_support::pezpallet]
pub mod pezpallet {
	use super::*;

	#[pezpallet::pezpallet]
	#[pezpallet::storage_version(migrations::STORAGE_VERSION)]
	pub struct Pezpallet<T>(_);

	/// What a forfeit produces: value taken out of an account and not yet given to anyone.
	pub type NegativeImbalanceOf<T> = <<T as Config>::NativeCurrency as Currency<
		<T as pezframe_system::Config>::AccountId,
	>>::NegativeImbalance;

	#[pezpallet::config]
	pub trait Config:
		pezframe_system::Config<RuntimeEvent: From<Event<Self>>>
		+ pezpallet_tiki::Config
		+ pezpallet_trust::Config
		+ pezpallet_identity_kyc::Config
		+ pezpallet_referral::Config
		+ core::fmt::Debug
	{
		type WeightInfo: crate::weights::WeightInfo;
		type Randomness: Randomness<Self::Hash, BlockNumberFor<Self>>;
		type RuntimeCall: Parameter
			+ Dispatchable<RuntimeOrigin = Self::RuntimeOrigin, PostInfo = PostDispatchInfo>
			+ GetDispatchInfo
			+ From<pezframe_system::Call<Self>>;

		type TrustScoreSource: TrustScoreProvider<Self::AccountId>;
		type TikiSource: TikiScoreProvider<Self::AccountId>;
		type CitizenSource: CitizenInfo;
		type KycSource: KycStatus<Self::AccountId>;

		#[pezpallet::constant]
		type ParliamentSize: Get<u32>;
		/// Seats on the court, in total. Eleven.
		#[pezpallet::constant]
		type DiwanSize: Get<u32>;

		/// Where the house's membership is mirrored so that Parliament can resolve as a body.
		type HouseRoster: HouseRoster<Self::AccountId>;

		/// Where the bench's membership is mirrored so that the court can vote as a body.
		type CourtRoster: CourtRoster<Self::AccountId>;

		/// How many of those seats the sitting Parliament elects. The remainder is the
		/// President's to appoint, so the two cannot be set inconsistently.
		#[pezpallet::constant]
		type DiwanElectedSeats: Get<u32>;
		#[pezpallet::constant]
		type ElectionPeriod: Get<BlockNumberFor<Self>>;
		/// Notice between a proposal being opened and the house being able to vote on it.
		///
		/// It was a bare `14400` in the body, which is a day only if blocks are six seconds.
		/// This pallet lives on People, whose blocks are twelve, so the house actually waited
		/// two days — and because the number was not a constant, `fast-runtime` could not
		/// compress it either, which put every collective vote out of reach of a rehearsal.
		/// A period the chain is measured against belongs in `Config`, where the runtime that
		/// knows its own block time sets it.
		#[pezpallet::constant]
		type ProposalVotingDelay: Get<BlockNumberFor<Self>>;
		/// How long a nomination stays open for the confirming body to act on.
		///
		/// Same defect as `ProposalVotingDelay`: written `14400 * 7` and commented "7 days",
		/// which on this chain was fourteen.
		#[pezpallet::constant]
		type NominationPeriod: Get<BlockNumberFor<Self>>;
		/// How many Rewsenbîr may ever be appointed rather than earned.
		///
		/// The title is earned through `perwerde`, and that path needs graduated teachers to
		/// ratify courses -- which a new state does not have. Appointment is the bootstrap, and
		/// like the honorary teachers the cap is what keeps a bootstrap from becoming a
		/// standing power to hand out standing. Counted over the chain's life, not per term.
		#[pezpallet::constant]
		type MaxAppointedRewsenbir: Get<u32>;
		#[pezpallet::constant]
		type CandidacyPeriod: Get<BlockNumberFor<Self>>;
		#[pezpallet::constant]
		type CampaignPeriod: Get<BlockNumberFor<Self>>;
		#[pezpallet::constant]
		type ElectoralDistricts: Get<u32>;
		#[pezpallet::constant]
		type CandidacyDeposit: Get<u128>;
		/// Endorsements a presidential candidacy needs **once the roll is mature**.
		///
		/// A ceiling now rather than a flat requirement. Read as a flat number it was written
		/// for a country and applied to a village: a thousand endorsements from a roll of two
		/// thousand is half the population, and every endorser needs standing that mostly comes
		/// from education, which is zero on the day the chain starts. The first election was
		/// unwinnable by anybody outside the circle that could hand out the remaining trust --
		/// the same defect the support curves had, in the one place it decides who may stand.
		#[pezpallet::constant]
		type PresidentialEndorsements: Get<u32>;
		type ParliamentaryEndorsements: Get<u32>;

		/// The roll at which endorsement thresholds reach their full value.
		///
		/// Below it they scale down in proportion, above it nothing changes. Deliberately the
		/// same number as the tally's `MIN_ELECTORATE`: one constant, one story about when this
		/// register is grown up. Two numbers for the same idea is how one of them gets moved
		/// and the other forgotten.
		#[pezpallet::constant]
		type MatureRoll: Get<u32>;

		/// Settled referrals a citizen needs before they may ask for a geographic mark.
		///
		/// The mark opens one stratum of the validator pool, so the thing that qualifies
		/// somebody to ask for it has to cost something a manufactured account does not have.
		/// A referral is another citizen who was admitted and stayed admitted, the vouching
		/// ceiling is finite, and a voucher whose referrals are revoked loses the right to
		/// vouch at all -- so this is a record built out of other people rather than a number
		/// anybody can reach alone.
		#[pezpallet::constant]
		type GeographicMarkReferrals: Get<u32>;

		/// Who may cancel a geographic mark after it has been attested.
		///
		/// The court, and not the notary who wrote it or the office that appointed the notary.
		/// A notary is appointed by the President, so leaving cancellation with the executive
		/// would have made this stratum answer to him in the last analysis, exactly as the
		/// community stratum does -- and two strata answering to one institution are one
		/// stratum. Attestation is administrative and stays where the administration is;
		/// undoing a false one is adjudication, and that is the court's.
		type GeographicRevokeOrigin: EnsureOrigin<Self::RuntimeOrigin>;

		/// The roll, as the state tally measures support against.
		///
		/// Must be the same source the runtime hands `CitizenTally`, or a referendum would be
		/// counted against one roll and decided against another.
		type Electorate: Get<u32> + 'static;

		/// The size the roll is measured against while it is smaller than this.
		///
		/// A hard constant per runtime, deliberately not a `qeyd` parameter: a floor the same
		/// electorate can lower is not a floor. It differs between the two networks on purpose --
		/// mainnet carries the real number, and the test network carries one small enough that
		/// the path can be exercised at all. Mirroring the mainnet value onto Zagros would make
		/// its governance untestable, and sudo's retirement depends on a referendum having
		/// actually decided something there.
		#[pezpallet::constant]
		type MinElectorate: Get<u32> + 'static;

		/// A lower figure for the population gate, if the register decides the specified one
		/// was wrong.
		///
		/// Read as a minimum against `PopulationThreshold`, so it can only ever move the gate
		/// *down*: raising it would push the citizens' first payment further away, and no origin
		/// should be able to do that. There is no counter and none is needed -- the gate latches
		/// the moment it fires, and after that nothing here is read again.
		///
		/// What stops a handful of early citizens lowering it to nothing is not a second floor
		/// here but `CitizenTally`'s: below `MinElectorate` a referendum cannot carry at all.
		type PopulationThresholdOverride: Get<u32>;

		/// The state referenda whose questions this pallet's citizens answer.
		///
		/// Voting lives here rather than beside the ballot box because the question of who may
		/// vote is this pallet's: it holds the roll, and it already answers that question for
		/// elections. Two pallets answering it would be two answers.
		type Polls: Polling<
			crate::types::CitizenTally<Self::Electorate, Self::MinElectorate>,
			Index = u32,
			Votes = u32,
			Class = u16,
			Moment = BlockNumberFor<Self>,
		>;

		/// How a backed initiative becomes a question on the register's ballot.
		///
		/// A trait rather than the pallet itself: what this pallet knows is who may ask and
		/// when enough people have asked with them. Turning that into a referendum is the
		/// ballot box's job, and the runtime is the only place that can see both.
		type Initiatives: InitiativeLaunch<Self::AccountId, Self::Hash>;

		/// Share of the roll whose backing turns a citizen's initiative into a referendum.
		///
		/// A share rather than a count: fifty thousand citizens make a fixed threshold of
		/// twenty per cent impossible and five million make it free. Every real jurisdiction
		/// that runs initiatives sets it between one and five per cent of the electorate.
		#[pezpallet::constant]
		type InitiativeThreshold: Get<pezsp_runtime::Perbill>;

		/// How long backing may be collected before the initiative lapses.
		///
		/// Without it a petition left open long enough eventually crosses any threshold, and
		/// what it would then show is patience rather than support.
		#[pezpallet::constant]
		type InitiativeWindow: Get<BlockNumberFor<Self>>;

		/// What the proposer puts up. Returned when the threshold is reached, forfeit when the
		/// window closes without it -- so a real initiative is free and a frivolous one is not.
		#[pezpallet::constant]
		type InitiativeDeposit: Get<u128>;

		/// How long a proposer waits after one of their initiatives lapses.
		///
		/// Without it, an initiative the register declined can be reopened the next block, and
		/// the window that was supposed to settle the question settles nothing.
		#[pezpallet::constant]
		type InitiativeCooldown: Get<BlockNumberFor<Self>>;

		/// What becomes of a forfeit deposit. Not nothing: deposits here are HEZ, HEZ
		/// inflates, and destroying it would spread the forfeit across everyone holding
		/// some. A penalty has to become something the state can spend.
		///
		/// A handler rather than an account, for the same reason as `SlashDestination` in
		/// staking-score: the treasury this should reach is on another chain, and an address
		/// cannot teleport. Pointed at a bare address it accumulated where nobody could spend.
		type InitiativeSlashTarget: OnUnbalanced<NegativeImbalanceOf<Self>>;

		/// The body that confirms an appointment the executive has proposed.
		///
		/// A presidential system's central check: the executive names, another body says yes
		/// or no, and neither alone suffices. Deliberately not satisfiable by the President --
		/// he nominates, and one person is not both parties to an appointment.
		type ConfirmationOrigin: EnsureOrigin<Self::RuntimeOrigin>;

		/// Who may move a citizenship to a new account after a lost key.
		///
		/// The register authority and nothing weaker. This is the only call in the system that
		/// hands one account's offices to another, so the body that exercises it has to be the
		/// one the constitution already trusts with the register itself.
		type ReissueOrigin: EnsureOrigin<Self::RuntimeOrigin>;

		/// Currency used for candidacy deposits
		type NativeCurrency: ReservableCurrency<Self::AccountId>;

		/// Maximum number of endorsers allowed per candidate registration.
		/// Prevents unbounded Vec from consuming excessive weight before validation.
		#[pezpallet::constant]
		type MaxEndorsers: Get<u32>;

		/// How the chain reaches the chain that holds the money.
		type XcmSender: SendXcm;

		/// Where the PEZ treasury lives -- the Asset Hub, as seen from here.
		#[pezpallet::constant]
		type TreasuryChainLocation: Get<Location>;

		/// Who may ask the relay to whitelist a call.
		///
		/// The court, and nothing else on this chain. The relay refuses the message from any
		/// other body in any case -- its converter matches one plurality -- but the check is
		/// made here too so that the grant is readable on the side that exercises it rather
		/// than only on the side that accepts it.
		type FastTrackOrigin: EnsureOrigin<Self::RuntimeOrigin>;

		/// Where `pezpallet_whitelist` sits in the relay's runtime.
		#[pezpallet::constant]
		type RelayWhitelistPalletIndex: Get<u8>;

		/// The index `pezpallet-pez-treasury` occupies in the treasury chain's runtime.
		///
		/// This chain cannot name the other chain's calls by type, so it addresses them by
		/// index. That makes this constant load-bearing in a way a type would not be: if the
		/// treasury chain ever renumbers its pallets, every message sent from here lands on
		/// whatever now sits at this index. `pez_treasury_call_indices_match_the_asset_hub`
		/// in the emulated tests is what holds the two ends together.
		#[pezpallet::constant]
		type TreasuryPalletIndex: Get<u8>;

		/// Where the airdrop pot sits in the treasury chain's runtime.
		///
		/// A second `pezpallet_treasury` instance, so it has its own pallet index and its own
		/// account while sharing the pallet's code. Named separately from
		/// `TreasuryPalletIndex` because they are two different pallets on that chain and a
		/// message addressed to the wrong one is accepted by whatever happens to sit there.
		#[pezpallet::constant]
		type AirdropPotPalletIndex: Get<u8>;

		/// How long an approved airdrop above the ceiling waits before it can be paid.
		///
		/// Only the large ones wait. Below the ceiling two signatures pay immediately, which
		/// is what a listing needs; above it the third signature buys nothing if the payment
		/// lands in the same block as the last approval, because nobody outside the three can
		/// see it in time to object.
		#[pezpallet::constant]
		type LargeAirdropDelay: Get<BlockNumberFor<Self>>;

		/// What one airdrop may move without the Treasurer's signature.
		///
		/// The Asset Hub enforces its own ceiling on the spend origin as well; this one is
		/// here because the decision to escalate has to be made where the offices are, before
		/// a message is sent that the other chain would refuse.
		#[pezpallet::constant]
		type AirdropCeiling: Get<u128>;

		/// How long it takes for the airdrop's recent spending to be forgotten.
		///
		/// `AirdropCeiling` bounds one payment and nothing bounded the next one. Two
		/// signatures could move the ceiling, and then move it again, and the pot has no
		/// memory: forty payments a hair under the limit empty a forty-million pot without the
		/// Treasurer ever being asked. The office that would notice is the office being
		/// skipped.
		///
		/// So recent spending is remembered and drains away over this period rather than
		/// resetting on a boundary. A window that resets is worth twice its ceiling to anybody
		/// who waits for the reset -- pay the maximum at the end of one period and again at the
		/// start of the next -- and a limit that doubles for whoever reads the clock is not a
		/// limit. Draining continuously has no boundary to wait for.
		/// How long a citizen may take no part in anything before they stop counting towards
		/// the denominator a referendum is measured against.
		///
		/// Support is *ayes over the roll*, and the roll only ever grows. Every lost key, every
		/// death and everybody who registered once and never came back stays in it for good, so
		/// the share a question needs climbs for ever while the people who could supply it do
		/// not. Left alone, a large enough register makes every referendum unpassable -- which
		/// is the same failure as a captured one, arrived at by arithmetic instead of by
		/// anybody deciding it.
		///
		/// `MIN_ELECTORATE` holds the other end of this and the two must not be confused: that
		/// one stops a *small* roll being decided by a handful, this one stops a *large* one
		/// being decided by nobody. Neither substitutes for the other.
		///
		/// A citizen is never struck off for it. Dormancy is a statement about a denominator,
		/// not about a person: they keep the NFT, the standing and the vote, and casting one
		/// puts them straight back in the count.
		#[pezpallet::constant]
		type DormancyPeriod: Get<BlockNumberFor<Self>>;

		#[pezpallet::constant]
		type AirdropWindow: Get<BlockNumberFor<Self>>;

		/// What may be paid across a whole window before the Treasurer has to sign.
		///
		/// Deliberately a small multiple of `AirdropCeiling` rather than a large one: the point
		/// is not to make routine payments awkward but to make a *campaign* of them visible.
		#[pezpallet::constant]
		type AirdropWindowCeiling: Get<u128>;

		/// Where the presale pot sits in the treasury chain's runtime.
		///
		/// A third `pezpallet_treasury` instance. Its own index for the same reason the
		/// airdrop pot has one: the instances share the pallet's code and nothing else, and a
		/// spend addressed to the wrong index is paid out of the wrong pot by a pallet that
		/// has no way to notice.
		#[pezpallet::constant]
		type PresalePotPalletIndex: Get<u8>;

		/// How long one month of a presale lock is, in blocks of this chain.
		///
		/// This chain's blocks, not the treasury chain's. The two count separately and neither
		/// can read the other's height, so a lock expressed in the pot's block numbers would
		/// be a number this chain cannot compute. The wait is therefore held here and the
		/// spend is not sent until it is over -- which also keeps the money in the pot for the
		/// whole term rather than in the buyer's hands behind a lock.
		#[pezpallet::constant]
		type PresaleLockMonth: Get<BlockNumberFor<Self>>;

		/// Opens the delivery route the two payment calls use, for benchmarking only.
		#[cfg(feature = "runtime-benchmarks")]
		type BenchmarkHelper: crate::BenchmarkHelper<Self::AccountId>;

		/// The index `pezpallet-parameters` occupies in the treasury chain's runtime.
		#[pezpallet::constant]
		type ParametersPalletIndex: Get<u8>;

		/// The most the emission rate may move in one step.
		///
		/// A ceiling says how high the rate may ever go; this says how fast it may get there.
		/// Without it the ceiling is the only limit and a single call reaches it, which is the
		/// difference between a mandate and a lever. The ceiling itself is not mirrored here --
		/// it lives on the treasury chain, in the code that applies the rate, so there is one
		/// of it rather than two that can disagree.
		#[pezpallet::constant]
		type MaxEmissionStep: Get<pezsp_runtime::Perbill>;

		/// The least time between two changes to the emission rate.
		#[pezpallet::constant]
		type MinEmissionInterval: Get<BlockNumberFor<Self>>;

		/// How long an elected mandate runs.
		///
		/// Four years, for every office the country votes on -- except the court, below.
		#[pezpallet::constant]
		type TermLength: Get<BlockNumberFor<Self>>;

		/// How long a seat on the Diwan runs.
		///
		/// Longer than the political offices, and deliberately so. The Diwan judges the
		/// President and the government; a court elected on the same cycle as the people it
		/// judges is not a check on them, it is an extension of whoever won that cycle. The
		/// length is what makes it independent.
		#[pezpallet::constant]
		type CourtTermLength: Get<BlockNumberFor<Self>>;

		/// How long a seat may stay silent before anyone may vacate it.
		///
		/// This is not a performance standard and it must not be read as one. A member who
		/// signs but votes against everything is doing the job; the term is the remedy for
		/// that, and dismissal for cause stays impossible on purpose. What this measures is
		/// something else and permanent: a seat that cannot act at all. Death, a lost key and
		/// an abandoned account are indistinguishable from outside and identical in effect --
		/// they subtract from the same two thirds every court decision needs, and four of
		/// eleven put that threshold out of reach for the remaining seventeen years.
		///
		/// Signing is the signal because reachability is what is being measured. The court
		/// votes through a collective this pallet cannot observe per member, and a vote-based
		/// test would in any case answer the wrong question: it would catch a judge who
		/// disagrees and miss one whose key is in a drawer. A key that can sign is a seat that
		/// can be reached, whatever it then decides.
		#[pezpallet::constant]
		type CourtInactivityPeriod: Get<BlockNumberFor<Self>>;

		/// How long the President or the Speaker may go without signing before anyone may
		/// declare the office empty.
		///
		/// The court's rule, applied to the two elected offices one person holds. Without it a
		/// President who died or lost a key held the office until the term ran out -- up to four
		/// years -- and the Speaker never became acting President, because nothing ever read
		/// the office as empty. Its own constant rather than the court's, so that tuning one
		/// cannot quietly move the other.
		#[pezpallet::constant]
		type OfficeInactivityPeriod: Get<BlockNumberFor<Self>>;

		/// The pallets a reissued citizenship has to be carried across.
		///
		/// A tuple rather than a list this pallet knows: what keys itself on a citizen is a
		/// property of the runtime, and a pallet added later has to be added here or its
		/// records are silently left behind. That failure is quiet, so the wiring is made
		/// explicit at the one place that can see all of them.
		type ReissueCarries: super::RebindAccount<Self::AccountId>;

		/// How many consecutive terms one person may serve in the same office.
		///
		/// Zero means no limit. What this exists to prevent is not a long career but a
		/// permanent one: an office that can be won indefinitely stops being an office and
		/// becomes a possession.
		#[pezpallet::constant]
		type MaxConsecutiveTerms: Get<u32>;

		/// How many citizens the register must hold before the treasury starts paying them.
		#[pezpallet::constant]
		type PopulationThreshold: Get<u32>;

		/// How often the population is checked.
		///
		/// Once per era rather than on every citizen, because the answer only matters at the
		/// moment it changes from no to yes, and a state that starts paying one era late has
		/// lost nothing. Checking on every approval would put a read on the hot path of the
		/// one call the whole population makes.
		#[pezpallet::constant]
		type PopulationCheckPeriod: Get<BlockNumberFor<Self>>;

		/// How many citizens the register must hold before the founding government is
		/// replaced by election.
		///
		/// Its own constant rather than `PopulationThreshold`, though both runtimes bind the
		/// two to the same number: the payment gate has `PopulationThresholdOverride` beside
		/// it, and this one deliberately has nothing. There is no lower figure the founding
		/// government could set, and no date that ends the founding period instead.
		#[pezpallet::constant]
		type FoundingPeriodThreshold: Get<u32>;
	}

	// --- CORE GOVERNANCE STORAGE ---

	/// Storage holding parliament members
	#[pezpallet::storage]
	#[pezpallet::getter(fn parliament_members)]
	pub type ParliamentMembers<T: Config> =
		StorageValue<_, BoundedVec<ParliamentMember<T>, T::ParliamentSize>, ValueQuery>;

	/// Seats waiting to be taken away, and seats waiting to be given, after a handover.
	///
	/// Two hundred and one seats cannot change hands in the block that counts the votes: each
	/// grant and each revocation rewrites the holder's citizen NFT metadata. The result of the
	/// election is final the moment it is recorded in `ParliamentMembers`; the tikis follow
	/// over the next few blocks. Only the difference is queued, so a member returned to their
	/// seat is never briefly unseated.
	#[pezpallet::storage]
	#[pezpallet::getter(fn pending_seat_revokes)]
	pub type PendingSeatRevokes<T: Config> =
		StorageValue<_, BoundedVec<T::AccountId, T::ParliamentSize>, ValueQuery>;

	#[pezpallet::storage]
	#[pezpallet::getter(fn pending_seat_grants)]
	pub type PendingSeatGrants<T: Config> =
		StorageValue<_, BoundedVec<T::AccountId, T::ParliamentSize>, ValueQuery>;

	/// When the seats being handed out run out.
	///
	/// Held here rather than in each queue entry because every seat in one handover ends on
	/// the same day -- the house has one term, not two hundred and one. Absent while the
	/// founding house is seated: its seats have no term.
	#[pezpallet::storage]
	pub type PendingSeatTerm<T: Config> = StorageValue<_, BlockNumberFor<T>, OptionQuery>;

	/// Storage holding Diwan members
	#[pezpallet::storage]
	#[pezpallet::getter(fn diwan_members)]
	pub type DiwanMembers<T: Config> =
		StorageValue<_, BoundedVec<DiwanMember<T>, T::DiwanSize>, ValueQuery>;

	/// A claimed region, waiting for a notary to confirm or ignore it.
	///
	/// The applicant names the region rather than the notary choosing it, so what a notary does
	/// is confirm a specific claim somebody made in public. An attestation that could name any
	/// region would let the notary place people rather than verify them.
	#[pezpallet::storage]
	pub type ClaimedRegion<T: Config> =
		StorageMap<_, Blake2_128Concat, T::AccountId, Region, OptionQuery>;

	/// Where each citizen's residence has been attested.
	#[pezpallet::storage]
	pub type AttestedRegion<T: Config> =
		StorageMap<_, Blake2_128Concat, T::AccountId, Region, OptionQuery>;

	/// When each citizen last took part in anything the register counts as participation.
	///
	/// Absent means they have not, which is not the same as never having been counted: the
	/// reader falls back to the day they were admitted, so somebody who joined yesterday is not
	/// dormant for never having voted in a referendum that has not been held.
	#[pezpallet::storage]
	pub type LastSeenInGovernance<T: Config> =
		StorageMap<_, Blake2_128Concat, T::AccountId, BlockNumberFor<T>, OptionQuery>;

	/// Citizens currently out of the denominator.
	#[pezpallet::storage]
	pub type Dormant<T: Config> = StorageMap<_, Blake2_128Concat, T::AccountId, (), OptionQuery>;

	/// How many of them there are.
	///
	/// Kept rather than counted, for the same reason `CitizenCount` is: the electorate is read
	/// on every tally of every live referendum, and walking a map of forty million to answer it
	/// is a cost that grows with the thing it measures.
	#[pezpallet::storage]
	pub type DormantCount<T: Config> = StorageValue<_, u32, ValueQuery>;

	/// Recent airdrop spending, and when it was last measured.
	///
	/// A draining total rather than a list of payments: a list would be bounded by nothing and
	/// pruning it would cost more the busier the pot got. What is stored is the level of the
	/// bucket at `AirdropSpentAt`; every reader drains it for the time since, so the value on
	/// chain is only ever a starting point and is never read raw.
	#[pezpallet::storage]
	pub type AirdropSpent<T: Config> = StorageValue<_, u128, ValueQuery>;

	/// The block `AirdropSpent` was measured at.
	#[pezpallet::storage]
	pub type AirdropSpentAt<T: Config> = StorageValue<_, BlockNumberFor<T>, ValueQuery>;

	/// When each sitting member last proved their key still signs.
	///
	/// A separate map rather than a field on `DiwanMember`, because activity is an observation
	/// about a seat rather than a term of its appointment -- and because the appointment
	/// already carries the baseline this needs. An absent key is not "never active": it is a
	/// member who has not checked in since they were seated, so the reader falls back to
	/// `appointed_at` and a new member gets a full period before anything is expected of them.
	#[pezpallet::storage]
	pub type CourtLastActive<T: Config> =
		StorageMap<_, Blake2_128Concat, T::AccountId, BlockNumberFor<T>, OptionQuery>;

	/// When the holder of a silence-vacatable office last proved their key signs.
	///
	/// Keyed by office, and the holder is stored beside the block: an entry written for one
	/// holder says nothing about the next, so a reader that finds a different account treats
	/// the entry as absent. Written when the office is filled and on every check-in; with no
	/// usable entry the period runs from the start of the term.
	#[pezpallet::storage]
	pub type OfficeLastActive<T: Config> =
		StorageMap<_, Blake2_128Concat, Tiki, (T::AccountId, BlockNumberFor<T>), OptionQuery>;

	// --- ELECTION SYSTEM STORAGE ---

	/// Storage holding active elections
	#[pezpallet::storage]
	pub type ActiveElections<T: Config> =
		StorageMap<_, Blake2_128Concat, u32, ElectionInfo<T>, OptionQuery>;

	/// Next election ID
	#[pezpallet::storage]
	pub type NextElectionId<T: Config> = StorageValue<_, u32, ValueQuery>;

	/// Storage holding election candidates
	#[pezpallet::storage]
	pub type ElectionCandidates<T: Config> = StorageDoubleMap<
		_,
		Blake2_128Concat,
		u32, // election_id
		Blake2_128Concat,
		T::AccountId,     // candidate
		CandidateInfo<T>, // candidate details
		OptionQuery,
	>;

	/// Storage holding election votes
	#[pezpallet::storage]
	pub type ElectionVotes<T: Config> = StorageDoubleMap<
		_,
		Blake2_128Concat,
		u32, // election_id
		Blake2_128Concat,
		T::AccountId,        // voter
		ElectionVoteInfo<T>, // vote info
		OptionQuery,
	>;

	/// Storage holding election results
	#[pezpallet::storage]
	pub type ElectionResults<T: Config> =
		StorageMap<_, Blake2_128Concat, u32, ElectionResult<T>, OptionQuery>;

	/// Storage holding electoral districts
	#[pezpallet::storage]
	pub type ElectoralDistrictConfig<T: Config> =
		StorageMap<_, Blake2_128Concat, u32, ElectoralDistrict, ValueQuery>;

	// --- APPOINTMENT SYSTEM STORAGE ---

	/// Storage holding pending nominations
	#[pezpallet::storage]
	pub type PendingNominations<T: Config> = StorageDoubleMap<
		_,
		Blake2_128Concat,
		OfficialRole,
		Blake2_128Concat,
		T::AccountId,
		NominationInfo<T>,
		OptionQuery,
	>;

	/// Storage holding appointment processes
	#[pezpallet::storage]
	pub type AppointmentProcesses<T: Config> =
		StorageMap<_, Blake2_128Concat, u32, AppointmentProcess<T>, OptionQuery>;

	/// Airdrop proposals, by id. An entry is removed when it is paid or rejected.
	#[pezpallet::storage]
	pub type AirdropProposals<T: Config> =
		StorageMap<_, Blake2_128Concat, u32, AirdropProposal<T>, OptionQuery>;

	/// The next airdrop proposal's id. Never reused, so an id in an event or a log always
	/// names the same proposal however long afterwards it is read.
	#[pezpallet::storage]
	pub type NextAirdropId<T: Config> = StorageValue<_, u32, ValueQuery>;

	/// Presale releases, by id. An entry is removed when it is paid or withdrawn.
	#[pezpallet::storage]
	pub type PresaleProposals<T: Config> =
		StorageMap<_, Blake2_128Concat, u32, PresaleProposal<T>, OptionQuery>;

	/// The next presale release's id. Never reused.
	#[pezpallet::storage]
	pub type NextPresaleId<T: Config> = StorageValue<_, u32, ValueQuery>;

	/// How much presale HEZ this chain has *sent for payment*, in HEZ.
	///
	/// Sent, not paid, and the name says so because the difference is real and this chain
	/// cannot see it: the spend crosses to the Asset Hub as an XCM, and the pot there can
	/// still refuse it -- the origin may not match, or the balance may not cover it -- with no
	/// reply that reaches here. A counter called `Released` would drift upward every time that
	/// happened and never drift back, and an accounting error that only inflates is the kind
	/// that survives being looked at.
	///
	/// Kept even so, because the pot's balance does not answer the question either: it falls
	/// for payments and rises for anything ever paid back in, so it measures what is left
	/// rather than what has gone out. What was actually paid is answerable on the Asset Hub,
	/// where the payments are.
	#[pezpallet::storage]
	pub type PresaleSentTotal<T: Config> = StorageValue<_, u128, ValueQuery>;

	/// The emission rate this chain last told the treasury chain to apply, and when.
	///
	/// Kept here rather than read back from the treasury chain because a cross-chain read is not
	/// a thing a runtime can do, and because this chain is the only writer: the treasury chain
	/// accepts the change from `EnsureXcm<Equals<PeopleLocation>>` and nothing else, so what was
	/// last sent from here is what is in force there.
	#[pezpallet::storage]
	pub type EmissionRate<T: Config> =
		StorageValue<_, (pezsp_runtime::Perbill, BlockNumberFor<T>), OptionQuery>;

	/// The President's standing nominee for Prime Minister, waiting on the House.
	#[pezpallet::storage]
	pub type PendingPrimeMinister<T: Config> = StorageValue<_, T::AccountId, OptionQuery>;

	/// Which offices need the confirming body's consent, where the legislature has spoken.
	///
	/// Absent an entry the office's founding rule stands (`requires_parliament_approval`), so
	/// this map holds departures from the founding list rather than a copy of it: an empty map
	/// is the constitution as written, not an executive with no checks on it.
	#[pezpallet::storage]
	pub type ConfirmationRequired<T: Config> =
		StorageMap<_, Twox64Concat, OfficialRole, bool, OptionQuery>;

	/// Next appointment process ID
	#[pezpallet::storage]
	pub type NextAppointmentId<T: Config> = StorageValue<_, u32, ValueQuery>;

	/// How many Rewsenbîr have been appointed, against `MaxAppointedRewsenbir`.
	///
	/// Never decremented: a title that is later taken away still spent its place under the
	/// cap, so removing and reappointing cannot turn a fixed number into an unlimited one.
	#[pezpallet::storage]
	pub type AppointedRewsenbirCount<T: Config> = StorageValue<_, u32, ValueQuery>;

	// --- COLLECTIVE DECISION STORAGE ---

	/// Storage holding active proposals
	#[pezpallet::storage]
	pub type ActiveProposals<T: Config> =
		StorageMap<_, Blake2_128Concat, u32, CollectiveProposal<T>, OptionQuery>;

	/// Next proposal ID
	#[pezpallet::storage]
	pub type NextProposalId<T: Config> = StorageValue<_, u32, ValueQuery>;

	/// Storage holding collective votes
	#[pezpallet::storage]
	pub type CollectiveVotes<T: Config> = StorageDoubleMap<
		_,
		Blake2_128Concat,
		u32, // proposal_id
		Blake2_128Concat,
		T::AccountId, // voter
		CollectiveVote<T>,
		OptionQuery,
	>;

	/// How many nominations each nominator has open, against
	/// `MAX_OPEN_NOMINATIONS_PER_NOMINATOR`. Counted up when a name is put forward and down
	/// when the appointment completes or the nomination is closed.
	#[pezpallet::storage]
	pub type OpenNominationsOf<T: Config> =
		StorageMap<_, Blake2_128Concat, T::AccountId, u32, ValueQuery>;

	/// How many proposals each member has open, against `MAX_OPEN_PROPOSALS_PER_PROPOSER`.
	/// Counted up when a proposal opens and down when it is finalized.
	#[pezpallet::storage]
	pub type OpenProposalsOf<T: Config> =
		StorageMap<_, Blake2_128Concat, T::AccountId, u32, ValueQuery>;

	/// The presale release each proposal decides, keyed by the proposal.
	///
	/// A release reads its proposal's status when it is paid or cancelled, so the proposal's
	/// record has to outlive the release. This is what `clear_proposal_records` asks before it
	/// removes one; without it the only way to tell would be walking every release.
	#[pezpallet::storage]
	pub type PresaleOfVote<T: Config> = StorageMap<_, Blake2_128Concat, u32, u32, OptionQuery>;

	/// Storage holding governance metrics
	#[pezpallet::storage]
	pub type GovernanceStats<T: Config> = StorageValue<_, GovernanceMetrics<T>, OptionQuery>;

	// --- BUDGET ---

	/// What Parliament has approved and the finance minister has not yet spent.
	///
	/// A running allowance rather than a per-payment authorisation: Parliament decides how
	/// much may be spent, the minister decides on what. That is the split -- a Parliament that
	/// approved every payment would be governing, and a minister who set his own ceiling would
	/// be unaccountable.
	#[pezpallet::storage]
	#[pezpallet::getter(fn approved_budget)]
	pub type ApprovedBudget<T: Config> = StorageValue<_, u128, ValueQuery>;

	// --- TERMS ---

	/// When each elected office's current mandate ends.
	///
	/// Absent means the office has never been filled by a vote. Present means a clock is
	/// running, and the clock is what opens the next election -- not a person deciding to.
	#[pezpallet::storage]
	#[pezpallet::getter(fn term_ends)]
	pub type TermEnds<T: Config> =
		StorageMap<_, Blake2_128Concat, ElectionType, BlockNumberFor<T>, OptionQuery>;

	/// The election currently open for an office, if there is one.
	///
	/// Keeps the scheduler from opening a second election for an office that is already
	/// voting, which it would otherwise do on every block of the run-up.
	#[pezpallet::storage]
	#[pezpallet::getter(fn scheduled_election)]
	pub type OpenElection<T: Config> =
		StorageMap<_, Blake2_128Concat, ElectionType, u32, OptionQuery>;

	/// Who has endorsed whom, said by the endorser.
	///
	/// A candidate used to hand in a list of accounts and the pallet counted them. Nothing
	/// asked those accounts anything, so the thousand endorsements a presidential candidacy
	/// requires were a thousand names typed by the candidate. An endorsement has to be an act
	/// of the person endorsing or it is not an endorsement.
	#[pezpallet::storage]
	#[pezpallet::getter(fn endorsement)]
	pub type Endorsements<T: Config> = StorageDoubleMap<
		_,
		Blake2_128Concat,
		u32, // election id
		Blake2_128Concat,
		T::AccountId, // the endorser
		T::AccountId, // whom they endorsed
		OptionQuery,
	>;

	/// How many times running the election for this office has failed to reach quorum.
	///
	/// Reset the moment one succeeds. It exists so a re-run can drop the turnout requirement:
	/// a quorum that the country has already failed to meet, applied again unchanged, produces
	/// the same failure forever, and an office that can never be filled is worse than one
	/// filled by a small turnout.
	#[pezpallet::storage]
	#[pezpallet::getter(fn failed_attempts)]
	pub type FailedAttempts<T: Config> =
		StorageMap<_, Blake2_128Concat, ElectionType, u32, ValueQuery>;

	/// How many terms in a row this account has served in this office.
	///
	/// Reset when somebody else wins it, which is what makes the limit about continuity rather
	/// than a lifetime total.
	#[pezpallet::storage]
	#[pezpallet::getter(fn consecutive_terms)]
	pub type ConsecutiveTerms<T: Config> = StorageDoubleMap<
		_,
		Blake2_128Concat,
		ElectionType,
		Blake2_128Concat,
		T::AccountId,
		u32,
		ValueQuery,
	>;

	// --- POPULATION GATE ---

	/// Whether the treasury has been told the population threshold was reached.
	///
	/// One way only, and it records that the message was *sent*, not that it arrived. A
	/// resend would be worse than a lost message: the receiving side latches too, so a second
	/// message changes nothing there, while a loop that keeps sending would put an XCM in
	/// every era forever. If the first one is lost the fix is a governance message, not an
	/// automatic retry that nobody would notice was running.
	#[pezpallet::storage]
	#[pezpallet::getter(fn population_gate_reported)]
	pub type PopulationGateReported<T: Config> = StorageValue<_, bool, ValueQuery>;

	/// Whether the founding period is over.
	///
	/// The founding government -- the President genesis seats and the house that President
	/// seats -- is interim, and one thing ends it: the register reaching
	/// `FoundingPeriodThreshold` citizens. Not a date. A state of a few thousand electing two hundred and one
	/// representatives would be a vote in name only, and a deadline would force exactly that
	/// if the register grew slowly; so the founding government sits for as long as it takes,
	/// and the day the threshold is crossed the first elections open on their own. Latched:
	/// a register that later dips below the threshold does not bring the founding period back.
	#[pezpallet::storage]
	pub type FoundingPeriodEnded<T: Config> = StorageValue<_, bool, ValueQuery>;

	/// The first elections the end of the founding period owes, until each produces a winner.
	///
	/// An election can end without one -- nobody stood, or the count failed -- and the
	/// founding office it was meant to replace is then still sitting. Owed until a winner is
	/// seated, so the next check opens it again rather than leaving the interim government in
	/// place for good.
	#[pezpallet::storage]
	pub type FirstElectionOwed<T: Config> =
		StorageMap<_, Blake2_128Concat, ElectionType, (), OptionQuery>;

	/// Initiatives open for backing, and those that closed but were not yet settled.
	#[pezpallet::storage]
	pub type Initiatives<T: Config> = StorageMap<
		_,
		Twox64Concat,
		u32,
		crate::types::Initiative<T::AccountId, BlockNumberFor<T>, T::Hash>,
		OptionQuery,
	>;

	/// Who has signed which initiative.
	///
	/// Open on purpose: an initiative exists so that citizens can see whether the state has
	/// been captured, and a signature nobody can see says nothing about who is behind it.
	#[pezpallet::storage]
	pub type InitiativeBacking<T: Config> =
		StorageDoubleMap<_, Twox64Concat, u32, Blake2_128Concat, T::AccountId, (), OptionQuery>;

	#[pezpallet::storage]
	pub type NextInitiativeId<T: Config> = StorageValue<_, u32, ValueQuery>;

	/// The block from which a proposer whose initiative lapsed may open another.
	#[pezpallet::storage]
	pub type InitiativeCooldownUntil<T: Config> =
		StorageMap<_, Blake2_128Concat, T::AccountId, BlockNumberFor<T>, OptionQuery>;

	/// How each citizen answered a state referendum.
	///
	/// Kept so that nobody is counted twice and so that a citizen can change their mind while
	/// the question is still open. Nothing is locked -- the count is of heads, not of tokens --
	/// so the only reason this outlives the poll is to be cleared, which anyone may do once the
	/// poll is over.
	#[pezpallet::storage]
	pub type ReferendumVotes<T: Config> =
		StorageDoubleMap<_, Twox64Concat, u32, Blake2_128Concat, T::AccountId, bool, OptionQuery>;

	// --- Events ---
	#[pezpallet::event]
	#[pezpallet::generate_deposit(pub(super) fn deposit_event)]
	pub enum Event<T: Config> {
		// --- CITIZENS' INITIATIVE EVENTS ---
		/// A citizen opened an initiative and put up the deposit for it.
		InitiativeOpened { id: u32, proposer: T::AccountId, track: u16, closes: BlockNumberFor<T> },
		/// A citizen signed one.
		InitiativeBacked { id: u32, who: T::AccountId, backing: u32 },
		/// Enough citizens signed; the question went to the ballot and the deposit came back.
		InitiativeLaunched { id: u32, backing: u32 },
		/// The window closed without the threshold. The deposit did not come back.
		InitiativeLapsed { id: u32, backing: u32 },

		// --- STATE REFERENDUM EVENTS ---
		/// A citizen answered a state referendum. Recasting the other way replaces the answer
		/// rather than adding one.
		ReferendumVoteCast { who: T::AccountId, poll: u32, aye: bool },
		/// Answers to a finished referendum were discarded.
		ReferendumVotesCleared { poll: u32, removed: u32 },

		// --- ELECTION EVENTS ---
		/// Election started
		ElectionStarted {
			election_id: u32,
			election_type: ElectionType,
			start_block: BlockNumberFor<T>,
			end_block: BlockNumberFor<T>,
		},

		/// Candidate registered
		CandidateRegistered { election_id: u32, candidate: T::AccountId, deposit_paid: u128 },

		/// Vote cast
		VoteCast {
			election_id: u32,
			voter: T::AccountId,
			candidates: Vec<T::AccountId>,
			district_id: Option<u32>,
		},

		/// Election finalized
		ElectionFinalized {
			election_id: u32,
			winners: Vec<T::AccountId>,
			total_votes: u32,
			turnout_percentage: u8,
		},

		// --- APPOINTMENT EVENTS ---
		/// The Treasurer moved the emission rate.
		EmissionRateSet { rate: pezsp_runtime::Perbill, by: T::AccountId },

		/// The President put a name forward for Prime Minister.
		PrimeMinisterNominated { nominee: T::AccountId },

		/// The House refused the President's nominee for Prime Minister.
		PrimeMinisterRejected { nominee: T::AccountId },

		/// The legislature moved an office on or off the list that needs confirming.
		ConfirmationRequirementSet { role: OfficialRole, required: bool },

		/// An appointment was confirmed by the body that confirms it.
		AppointmentConfirmedByParliament {
			process_id: u32,
			appointee: T::AccountId,
			role: OfficialRole,
		},

		/// A nomination that seated nobody was closed and its records removed.
		NominationClosed { process_id: u32, nominee: T::AccountId, role: OfficialRole },

		/// Official nominated
		OfficialNominated {
			process_id: u32,
			nominator: T::AccountId,
			nominee: T::AccountId,
			role: OfficialRole,
		},

		/// The President said yes to a name for an office that carries standing; it now waits
		/// on the house.
		AppointmentSentToParliament {
			process_id: u32,
			approver: T::AccountId,
			nominee: T::AccountId,
			role: OfficialRole,
		},

		/// Appointment approved
		AppointmentApproved {
			process_id: u32,
			approver: T::AccountId,
			appointee: T::AccountId,
			role: OfficialRole,
		},

		/// Appointment rejected
		AppointmentRejected {
			process_id: u32,
			rejector: T::AccountId,
			nominee: T::AccountId,
			role: OfficialRole,
			reason: BoundedVec<u8, ConstU32<500>>,
		},

		// --- COLLECTIVE DECISION EVENTS ---
		/// Proposal submitted
		ProposalSubmitted {
			proposal_id: u32,
			proposer: T::AccountId,
			decision_type: CollectiveDecisionType,
			voting_deadline: BlockNumberFor<T>,
		},

		/// Collective vote cast
		CollectiveVoteCast { proposal_id: u32, voter: T::AccountId, vote: VoteChoice },

		/// Proposal finalized
		ProposalFinalized {
			proposal_id: u32,
			result: ProposalStatus,
			aye_votes: u32,
			nay_votes: u32,
			abstain_votes: u32,
		},

		// --- GOVERNANCE EVENTS ---
		/// Parliament updated
		ParliamentUpdated { new_members: Vec<T::AccountId>, term_start: BlockNumberFor<T> },

		/// The founding parliament was seated by the President before the first election.
		FoundingParliamentSeated { members: Vec<T::AccountId> },

		/// Every seat in a handover has changed hands.
		SeatHandoverCompleted,

		/// A seat could not be given to its winner -- most likely because they are no longer
		/// a citizen. The queue moves on rather than stalling; the seat stays empty and its
		/// share of the parliamentary reward stays in the pot.
		SeatCouldNotBeTaken { who: T::AccountId },

		/// Diwan member appointed
		DiwanMemberAppointed { member: T::AccountId, appointed_by: AppointmentAuthority<T> },

		/// A member of the court proved their key still signs.
		CourtMemberCheckedIn { member: T::AccountId, at: BlockNumberFor<T> },

		/// The President or the Speaker proved their key still signs.
		OfficeHolderCheckedIn { office: Tiki, holder: T::AccountId, at: BlockNumberFor<T> },

		/// An elected office was declared empty because nothing had signed for it in a full
		/// inactivity period. The by-election opens on its own; for the presidency the Speaker
		/// acts until it is decided.
		OfficeVacatedForSilence {
			office: Tiki,
			holder: T::AccountId,
			silent_since: BlockNumberFor<T>,
		},

		/// A citizen said where they live. Nothing follows from it until a notary agrees.
		RegionClaimed { who: T::AccountId, region: Region },

		/// A notary confirmed it. The notary is named because an attestation nobody can be
		/// held to is not an attestation.
		RegionAttested { who: T::AccountId, region: Region, notary: T::AccountId },

		/// A citizen took back a region they had volunteered.
		RegionWithdrawn { who: T::AccountId },

		/// The court cancelled an attested region.
		RegionRevoked { who: T::AccountId, region: Region },

		/// A citizen stopped counting towards the denominator. They are still a citizen.
		CitizenIsDormant { who: T::AccountId, since: BlockNumberFor<T> },

		/// A dormant citizen took part in something and is back in the count.
		CitizenIsCountedAgain { who: T::AccountId },

		/// The court asked the relay to add a call hash to its whitelist.
		///
		/// Emitted on the asking, not on the arrival: this chain sends the message and never
		/// hears the answer, exactly as it does not hear whether a vault paid.
		CourtAskedTheRelayToWhitelist { call_hash: T::Hash },

		/// A citizenship, and everything downstream of it, moved to a new account.
		///
		/// The retired account is named because this is the only public notice that an
		/// identity changed hands, and an observer has to be able to follow the person across
		/// the two accounts to read their history at all.
		CitizenshipReissued { from: T::AccountId, to: T::AccountId },

		/// A seat was vacated because nothing had signed for it in a full inactivity period.
		///
		/// Carries who seated it, because that is the authority that has to fill it again and
		/// the event is the only notice they get.
		CourtSeatVacatedForSilence {
			member: T::AccountId,
			silent_since: BlockNumberFor<T>,
			seated_by: AppointmentAuthority<T>,
		},

		/// A citizen endorsed a candidacy.
		CandidateEndorsed { election_id: u32, endorser: T::AccountId, candidate: T::AccountId },

		/// An election was opened because a mandate was running out.
		ElectionScheduled { election_type: ElectionType },

		/// Not enough of the country voted. The election is over and another will be opened;
		/// the next one does not ask for a quorum the country has already failed to meet.
		ElectionFailedForTurnout { election_id: u32, election_type: ElectionType },

		/// The citizen register passed the population threshold, and the treasury was told.
		PopulationThresholdReported { citizen_count: u32 },

		/// The population report could not be sent. It will be attempted again next era.
		PopulationReportFailed,

		/// Parliament raised the government's spending allowance.
		BudgetApproved { amount: u128, total: u128 },
		/// The finance minister spent against the approved budget.
		BudgetSpent { beneficiary: T::AccountId, amount: u128 },
		/// An airdrop was proposed by the Prime Minister.
		AirdropProposed { id: u32, beneficiary: T::AccountId, amount: u128 },
		/// The President signed it.
		AirdropApprovedByPresident { id: u32 },
		/// The Treasurer signed it. Only large airdrops reach this.
		AirdropApprovedByTreasurer { id: u32 },
		/// Fully signed, and payable from the block named. For a small airdrop that is now;
		/// for a large one it is `LargeAirdropDelay` later, and the wait is the point.
		AirdropReady { id: u32, payable_from: BlockNumberFor<T> },
		/// Sent to the airdrop pot's chain. Sent, not paid: the pot checks the amount against
		/// its own ceiling on arrival, and this chain never hears the answer.
		AirdropSent { id: u32, beneficiary: T::AccountId, amount: u128 },
		/// Withdrawn before payment by the Prime Minister who proposed it, or refused by the
		/// President.
		AirdropCancelled { id: u32 },

		/// The Finance Minister opened a presale release for Parliament to vote on.
		PresaleProposed { id: u32, vote_id: u32, beneficiary: T::AccountId, amount: u128 },
		/// Sent to the pot's chain. Sent, not paid: the pot checks the amount against its own
		/// balance and the origin against its own rule, and either can still refuse.
		PresaleSent { id: u32, beneficiary: T::AccountId, amount: u128, sent_total: u128 },
		/// Withdrawn before payment by the Finance Minister who proposed it.
		PresaleCancelled { id: u32 },

		/// The President named a Prime Minister.
		PrimeMinisterAppointed { who: T::AccountId },
		/// The President dismissed the Prime Minister.
		PrimeMinisterDismissed,
		/// The Prime Minister named a minister.
		MinisterAppointed { who: T::AccountId, tiki: Tiki },
		/// The Prime Minister dismissed a minister.
		MinisterDismissed { who: T::AccountId, tiki: Tiki },

		/// Veto applied
		VetoApplied {
			proposal_id: u32,
			vetoed_by: T::AccountId,
			reason: BoundedVec<u8, ConstU32<1000>>,
		},

		/// The register reached the population threshold: the founding period is over, and
		/// the elections that replace the founding President and house are opening.
		FoundingPeriodEnded { citizen_count: u32 },

		/// Backing of a finished initiative was discarded.
		InitiativeBackingCleared { id: u32, removed: u32 },

		/// Ballots, endorsements and candidacies of a finished election were discarded.
		ElectionRecordsCleared { election_id: u32, removed: u32 },

		/// Votes of a finished proposal were discarded; `complete` when the proposal's own
		/// record went with them.
		ProposalRecordsCleared { proposal_id: u32, removed: u32, complete: bool },
	}

	#[pezpallet::error]
	pub enum Error<T> {
		// General errors
		InsufficientTrustScore,
		MissingRequiredTiki,
		NotACitizen,

		// Citizens' initiative errors
		/// No initiative under that id.
		NoSuchInitiative,
		/// The window has closed; nothing more may be added.
		InitiativeClosed,
		/// The window is still open, so it is neither backed enough nor lapsed.
		InitiativeStillOpen,
		/// One signature per citizen. A second says nothing the first did not.
		AlreadyBacked,
		/// Not enough of the roll has signed.
		NotEnoughBacking,
		/// This proposer's last initiative lapsed and the wait has not run out.
		InitiativeCooldown,

		// State referendum errors
		/// Trust of zero is technical death, and the dead do not vote.
		NoTrustToVote,
		/// The referendum is not open for answers -- it never existed, or it has finished.
		ReferendumNotOngoing,
		/// The same answer is already recorded. Changing sides is allowed; repeating is not.
		AlreadyAnsweredThatWay,
		/// Answers are only discarded once the question is settled.
		ReferendumStillOngoing,

		// Election errors
		ElectionNotFound,
		ElectionNotActive,
		ElectionAlreadyStarted,
		ElectionAlreadyFinalized,
		CandidacyPeriodExpired,
		CampaignPeriodNotStarted,
		VotingPeriodNotStarted,
		VotingPeriodExpired,
		AlreadyCandidate,
		/// A judge the President appointed cannot stand for a seat the house elects.
		AlreadyOnTheBench,
		AlreadyVoted,
		InvalidDistrict,
		InsufficientEndorsements,
		DepositRequired,
		TooManyCandidates,
		InvalidInitialCandidates,

		// Appointment errors
		NotAuthorizedToNominate,
		/// The caller is not the sitting Prime Minister.
		NotThePrimeMinister,
		/// An elected winner could not be seated in their office.
		CouldNotSeatOffice,
		/// A handover is still being applied; another one cannot be started on top of it.
		SeatingStillInProgress,
		/// The founding parliament cannot be seated once a house already sits.
		ParliamentAlreadySeated,
		/// The nominee holds none of the tikis that qualify somebody for an appointed seat
		/// on the court.
		NotQualifiedForTheCourt,
		/// The President's five seats are all taken.
		AppointedCourtSeatsAreFull,
		/// This account already sits on the court.
		AlreadyOnTheCourt,
		/// This account does not sit on the court.
		NotOnTheCourt,
		/// The seat has signed inside the inactivity period, so it is not vacant.
		CourtMemberIsStillReachable,
		/// Only the presidency and the speakership can be declared empty for silence.
		NotASilenceVacatableOffice,
		/// The office has no holder to check in or to remove.
		OfficeIsEmpty,
		/// The caller does not hold this office.
		NotTheOfficeHolder,
		/// The office has been signed for inside the inactivity period, so it is not vacant.
		OfficeHolderIsStillReachable,
		/// The office has no recorded term, so emptying it would open no by-election.
		OfficeHasNoElectedTerm,
		/// The message to the relay could not be sent.
		CouldNotReachTheRelay,
		/// The account named is not a citizen of this register.
		NotACitizenHere,
		/// The citizen is already out of the denominator.
		AlreadyDormant,
		/// The citizen has taken part inside the dormancy period.
		CitizenIsStillTakingPart,
		/// This citizen already has an attested region.
		RegionAlreadyAttested,
		/// Not enough settled referrals to ask for a geographic mark.
		NotEnoughReferralsForARegion,
		/// Only a notary may attest a region.
		NotANotary,
		/// Nobody attests their own claim.
		CannotAttestYourOwnRegion,
		/// This citizen has claimed no region.
		NoRegionClaimed,
		/// The region attested is not the one that was claimed.
		AttestedADifferentRegion,
		/// This citizen has no attested region.
		NoRegionAttested,
		/// Only the sitting house elects the court's six elected seats.
		NotAParliamentMember,
		/// The caller does not hold the finance portfolio.
		NotTheFinanceMinister,
		/// Only the President approves one.
		NotThePresident,
		/// No proposal under that id.
		AirdropNotFound,
		/// Already signed by this office. Signing twice would look like two approvals.
		AlreadyApproved,
		/// Still missing a signature.
		AirdropNotApproved,
		/// Approved, but the delay has not elapsed. Only large airdrops wait.
		AirdropNotYetPayable,
		/// A reason has to be given, and it has to fit.
		AirdropReasonTooLong,
		/// Only the Finance Minister may open a presale release.
		NotTheFinanceMinisterForPresale,
		/// No presale release with that id.
		PresaleNotFound,
		/// Parliament has not agreed to it -- either the vote is still open, or it failed.
		PresaleNotApproved,
		/// Agreed, but the lock has not run out. Only a `Locked` release waits.
		PresaleStillLocked,
		/// The terms do not fit in the record.
		PresaleTermsTooLong,
		/// A lock of no months is a plain transfer wearing the other verb's name; a lock
		/// longer than ten years outlives every office that agreed to it.
		PresaleLockOutOfRange,
		/// A payment of nothing was requested.
		NothingToSpend,
		/// The payment is more than Parliament has approved.
		BudgetExceeded,
		/// The message to the treasury chain could not be sent.
		CouldNotReachTreasury,
		/// Voting is still open and the threshold has not been reached.
		ProposalStillOpen,
		/// That tiki is not a cabinet post.
		NotACabinetPost,
		NotAuthorizedToApprove,
		AppointmentProcessNotFound,
		NominationNotFound,
		AppointmentAlreadyProcessed,
		RoleAlreadyFilled,
		/// Nobody is both parties to an appointment: the proposer is not the appointee.
		CannotNominateSelf,
		/// There is no nominee for Prime Minister to act on.
		NoNomineeStanding,
		/// Only the Treasurer sets the emission rate.
		NotTheTreasurer,
		/// The step is larger than one change may move the rate.
		EmissionStepTooLarge,
		/// Not enough time has passed since the last change.
		EmissionChangedTooRecently,

		// Collective decision errors
		ProposalNotFound,
		ProposalNotActive,
		NotAuthorizedToPropose,
		NotAuthorizedToVote,
		ProposalAlreadyVoted,
		QuorumNotMet,
		ProposalExecutionFailed,

		// System errors
		ParliamentFull,
		DiwanFull,
		InvalidElectionType,
		CalculationOverflow,
		RunoffElectionFailed,
		/// Candidate cannot afford the required deposit
		InsufficientDeposit,
		/// Too many endorsers provided
		TooManyEndorsers,
		/// This account has already endorsed someone in this election.
		AlreadyEndorsed,
		/// This account has already served the most consecutive terms the office allows.
		TermLimitReached,
		/// The endorsement was not made by the account it names.
		EndorsementNotGiven,
		/// Voting on this proposal has not opened, or has closed.
		OutsideVotingWindow,
		/// Only the Minister of Education nominates a Rewsenbîr.
		OnlyTheEducationMinisterNominatesRewsenbir,
		/// Every Rewsenbîr the cap allows has already been appointed.
		AppointedRewsenbirLimitReached,
		/// The approver nominated this appointee; an appointment has two parties.
		CannotApproveOwnNomination,
		/// An office that carries standing always needs the house's confirmation.
		ConfirmationCannotBeWaived,
		/// The office is held during good behaviour; only the court empties it.
		OfficeHeldDuringGoodBehaviour,
		/// The founding period is over; a house now comes only from an election.
		FoundingPeriodOver,
		/// A ballot names more candidates than it may.
		BallotTooLong,
		/// A ballot names the same candidate more than once.
		CandidateNamedTwice,
		/// An endorsement list names the same endorser more than once.
		EndorserNamedTwice,
		/// A candidate cannot endorse their own candidacy.
		CannotEndorseSelf,
		/// An election's records can be discarded only once it has finished.
		ElectionNotFinished,
		/// This member already has `MAX_OPEN_PROPOSALS_PER_PROPOSER` proposals open.
		TooManyOpenProposals,
		/// This nominator already has `MAX_OPEN_NOMINATIONS_PER_NOMINATOR` nominations open.
		TooManyOpenNominations,
		/// Only whoever put the name forward, or the President, closes a nomination before
		/// its deadline.
		NominationStillOpen,
		/// A proposal's records can be discarded only once it has been finalized.
		ProposalNotFinished,
		/// A presale release still reads this proposal; it is paid or cancelled first.
		ProposalHeldByPresale,
	}

	/// The founding bodies, seated in the first block.
	///
	/// The founding President and cabinet are `tiki`'s genesis (`founding_government`); the
	/// house, its Speaker and the court are here, because a seat in them is a line on this
	/// pallet's roll and a member of a collective as well as a tiki, and only this pallet
	/// writes all three together. Everything here is interim, and each part ends the way the
	/// constitution ends it:
	///
	/// - the house and its Speaker sit until the first parliamentary election, which the
	///   register reaching `FoundingPeriodThreshold` opens (`end_founding_period`);
	/// - the court's elected half sits until the first elected house holds the court's
	///   election (`schedule_due_elections`);
	/// - the President's half of the court sits its ordinary term, as any appointed seat does.
	///
	/// Empty by default, and empty is a valid founding: the President seats the house by call
	/// instead (`seat_founding_parliament`).
	#[pezpallet::genesis_config]
	#[derive(pezframe_support::DefaultNoBound)]
	pub struct GenesisConfig<T: Config> {
		/// The founding house. Seated with no term, as `seat_founding_parliament` seats it.
		pub founding_parliament: Vec<T::AccountId>,
		/// The founding Speaker, who must sit in the founding house.
		pub founding_speaker: Option<T::AccountId>,
		/// The court's elected half for the founding period, up to `DiwanElectedSeats`.
		pub founding_court_elected: Vec<T::AccountId>,
		/// The President's half of the founding court. Needs a founding President, and each
		/// member has to hold a qualifying tiki (`qualifies_for_an_appointed_seat`).
		pub founding_court_appointed: Vec<T::AccountId>,
	}

	#[pezpallet::genesis_build]
	impl<T: Config> BuildGenesisConfig for GenesisConfig<T> {
		fn build(&self) {
			// A chain spec that asks for something the constitution forbids fails here, when
			// the spec is built, rather than as a chain that starts and then breaks its own
			// invariants.
			let citizen = |who: &T::AccountId| {
				if pezpallet_tiki::CitizenNft::<T>::get(who).is_none() {
					pezpallet_tiki::Pezpallet::<T>::mint_citizen_nft_for_user(who)
						.expect("Welati genesis: failed to make a founding member a citizen");
				}
			};

			if !self.founding_parliament.is_empty() {
				let house: BoundedVec<_, T::ParliamentSize> = self
					.founding_parliament
					.iter()
					.map(|who| ParliamentMember {
						account: who.clone(),
						elected_at: Default::default(),
						term_ends_at: BlockNumberFor::<T>::max_value(),
						votes_participated: 0,
						total_votes_eligible: 0,
						participation_rate: 100,
						committees: Default::default(),
					})
					.collect::<Vec<_>>()
					.try_into()
					.expect("Welati genesis: the founding house is larger than the house");
				ParliamentMembers::<T>::put(house);
				T::HouseRoster::set_members(self.founding_parliament.clone());
				// Seated now rather than queued: there is no block before this one for a
				// handover to run in.
				for who in self.founding_parliament.iter() {
					citizen(who);
					Pezpallet::<T>::seat_parliamentarian(who, None)
						.expect("Welati genesis: failed to seat a founding member");
				}
			}

			if let Some(speaker) = self.founding_speaker.as_ref() {
				assert!(
					self.founding_parliament.contains(speaker),
					"Welati genesis: the founding Speaker does not sit in the founding house"
				);
				pezpallet_tiki::Pezpallet::<T>::internal_grant_role(speaker, Tiki::SerokiMeclise)
					.expect("Welati genesis: failed to seat the founding Speaker");
				// Recorded as the kind of office it is, as `tiki`'s genesis records the founding
				// President: the register checks that every holding says how it was given.
				pezpallet_tiki::RoleAssignmentTypeOf::<T>::insert(
					speaker,
					Tiki::SerokiMeclise,
					pezpallet_tiki::Pezpallet::<T>::get_role_assignment_type(&Tiki::SerokiMeclise),
				);
				OfficeLastActive::<T>::insert(
					Tiki::SerokiMeclise,
					(speaker.clone(), BlockNumberFor::<T>::default()),
				);
			}

			assert!(
				self.founding_court_elected.len() as u32 <= T::DiwanElectedSeats::get(),
				"Welati genesis: the court's founding elected half is larger than that half"
			);
			let president = pezpallet_tiki::Pezpallet::<T>::current_holder(&Tiki::Serok);
			assert!(
				self.founding_court_appointed.is_empty() || president.is_some(),
				"Welati genesis: the President's half of the court needs a founding President"
			);
			let interim = BlockNumberFor::<T>::max_value();
			let appointed_term = T::CourtTermLength::get();
			let seats = self
				.founding_court_elected
				.iter()
				.map(|who| (who, AppointmentAuthority::Parliament, interim))
				.chain(self.founding_court_appointed.iter().map(|who| {
					(
						who,
						AppointmentAuthority::President(president.clone().unwrap()),
						appointed_term,
					)
				}));
			for (who, appointed_by, term_ends_at) in seats {
				citizen(who);
				let mut bench = DiwanMembers::<T>::get();
				if matches!(appointed_by, AppointmentAuthority::President(_)) {
					// The President's own door, with its qualification and its five seats.
					Pezpallet::<T>::a_court_seat_is_open_for(who)
						.expect("Welati genesis: an appointed founding judge cannot take a seat");
				} else {
					assert!(
						!bench.iter().any(|member| &member.account == who),
						"Welati genesis: a founding judge is named twice"
					);
				}
				bench
					.try_push(DiwanMember {
						account: who.clone(),
						appointed_at: Default::default(),
						term_ends_at,
						appointed_by,
					})
					.expect("Welati genesis: the founding court is larger than the court");
				DiwanMembers::<T>::put(bench);
				Pezpallet::<T>::seat_on_the_bench(
					who,
					term_ends_at.saturating_add(Pezpallet::<T>::election_cycle_length()),
				)
				.expect("Welati genesis: failed to seat a founding judge");
			}
			if !DiwanMembers::<T>::get().is_empty() {
				Pezpallet::<T>::publish_the_bench();
			}
		}
	}

	#[pezpallet::hooks]
	impl<T: Config> Hooks<BlockNumberFor<T>> for Pezpallet<T> {
		/// Once an era, ask whether the state has enough citizens to start paying them.
		///
		/// The register is here and the money is on the Asset Hub, so nobody over there can
		/// answer this question; they have to be told, once. What is sent is a fact about the
		/// population, not an instruction about the money -- what the treasury does with it
		/// is written into the treasury's own runtime.
		fn on_initialize(n: BlockNumberFor<T>) -> Weight {
			let mut weight = Self::process_seat_handover();
			weight = weight.saturating_add(Self::schedule_due_elections(n));
			weight = weight.saturating_add(Self::check_population_gate(n));
			weight = weight.saturating_add(Self::end_founding_period(n));
			weight
		}

		/// A candidacy the configuration requires must be one the configuration admits.
		///
		/// `get_required_endorsements` asks for up to `PresidentialEndorsements` and
		/// `ParliamentaryEndorsements`, and `register_candidate` refuses a list longer than
		/// `MaxEndorsers`. If either requirement exceeds that bound, nobody can register for
		/// that office once the roll is mature -- and the founding period ends into elections
		/// that can never have a candidate. A hidden third bound (a list of a hundred kept in
		/// each candidate's record) did exactly that to the mainnet presidency, which asks for
		/// a thousand; the rehearsals asked for twenty and never saw it (L-7, 2026-10-21).
		fn integrity_test() {
			assert!(
				T::PresidentialEndorsements::get() <= T::MaxEndorsers::get()
					&& T::ParliamentaryEndorsements::get() <= T::MaxEndorsers::get(),
				"an office requires more endorsements than a candidacy may carry"
			);
		}

		/// What the constitution says must always be true of the government.
		///
		/// These are not bookkeeping checks. Each one, if it broke, would leave the state in a
		/// condition it has no rule for: an office held by someone the register does not name,
		/// a mandate that outlives the office, two elections open for the same seat. The
		/// failures are silent by nature -- everything keeps working, and answers differently
		/// depending on which record is asked.
		#[cfg(feature = "try-runtime")]
		fn try_state(_n: BlockNumberFor<T>) -> Result<(), pezsp_runtime::TryRuntimeError> {
			use pezframe_support::ensure;

			// One election per office, and it has to be an election that exists and is
			// unfinished. A stale entry here would stop the scheduler from ever opening
			// another -- the office would quietly stop being contested.
			for (election_type, election_id) in OpenElection::<T>::iter() {
				let election = ActiveElections::<T>::get(election_id)
					.ok_or("an office is marked as voting on an election that does not exist")?;
				ensure!(
					election.election_type == election_type,
					"an office is marked as voting on another office's election"
				);
				ensure!(
					election.status != ElectionStatus::Completed,
					"an office is marked as voting on an election that has been counted"
				);
			}

			// A mandate with nobody serving it is not an error -- that is a vacancy, and the
			// scheduler is meant to see it. What must not happen is the reverse: somebody
			// seated in an elected office with no mandate recorded at all, which is an
			// officeholder no clock will ever remove.
			//
			// With two exceptions, both founding offices. Genesis seats the founding President
			// with no term, because what replaces them is the register reaching the founding
			// threshold rather than a date, and `end_founding_period` -- not a clock -- is
			// what removes them. That lasts until an election has seated a successor. The
			// founding Speaker is the founding house's, has no term for the same reason, and
			// leaves with that house when the first elected one is counted. This check used
			// to allow no exception at all, which every founded chain contradicted from its
			// first block.
			let founding_president = !FoundingPeriodEnded::<T>::get()
				|| FirstElectionOwed::<T>::contains_key(ElectionType::Presidential);
			let founding_speaker = !FoundingPeriodEnded::<T>::get()
				|| FirstElectionOwed::<T>::contains_key(ElectionType::Parliamentary);
			for (election_type, tiki) in [
				(ElectionType::Presidential, Tiki::Serok),
				(ElectionType::SpeakerElection, Tiki::SerokiMeclise),
			] {
				if pezpallet_tiki::Pezpallet::<T>::current_holder(&tiki).is_some() {
					let founding = match election_type {
						ElectionType::Presidential => founding_president,
						_ => founding_speaker,
					};
					ensure!(
						founding || TermEnds::<T>::contains_key(election_type),
						"an elected office is held under no mandate"
					);
				}
			}

			// The court: eleven seats, six the house elects and five the President appoints,
			// and neither half may grow into the other's. The appointed half additionally
			// has to be qualified -- an unqualified appointee would be a bench that cannot
			// read what it rules on, arrived at by a call that was supposed to prevent it.
			let bench = DiwanMembers::<T>::get();
			ensure!(
				bench.len() as u32 <= T::DiwanSize::get(),
				"the court has more seats filled than it has"
			);
			let elected = bench
				.iter()
				.filter(|m| matches!(m.appointed_by, AppointmentAuthority::Parliament))
				.count() as u32;
			let appointed = bench.len() as u32 - elected;
			ensure!(
				elected <= T::DiwanElectedSeats::get(),
				"the house has taken more of the court than it elects"
			);
			ensure!(
				appointed <= T::DiwanSize::get().saturating_sub(T::DiwanElectedSeats::get()),
				"the President has taken more of the court than they appoint"
			);
			for member in bench.iter() {
				if matches!(member.appointed_by, AppointmentAuthority::President(_)) {
					ensure!(
						Self::qualifies_for_an_appointed_seat(&member.account),
						"an appointed member of the court holds none of the qualifying tikis"
					);
				}
			}

			// The seat and the register of who won it must name the same people.
			//
			// One direction only, and deliberately. A member the Diwan has removed, or who
			// has lost their citizenship, keeps their line in `ParliamentMembers` and loses
			// the tiki -- that gap is the design, and everything that pays or empowers a
			// parliamentarian reads the tiki, so a stale line grants nothing. What must never
			// happen is the reverse: somebody holding the seat whom no election put there.
			// That would be an authority with no mandate behind it, and the rewards pallet
			// would pay it.
			let seated: Vec<T::AccountId> = ParliamentMembers::<T>::get()
				.iter()
				.map(|member| member.account.clone())
				.collect();
			let leaving = PendingSeatRevokes::<T>::get();
			for (account, tikis) in pezpallet_tiki::UserTikis::<T>::iter() {
				if tikis.contains(&Tiki::Parlementer) {
					ensure!(
						seated.contains(&account) || leaving.contains(&account),
						"somebody holds a parliamentary seat that no election gave them"
					);
				}
			}

			// A finished handover must not leave its term behind: a stale term would be given
			// to the next house. The other direction is not an invariant any more -- the
			// founding house is seated with no term at all -- and an elected house cannot be
			// queued without one, because the election's arm is the only caller that passes
			// a term and it always does.
			let handover_running = !PendingSeatGrants::<T>::get().is_empty() || !leaving.is_empty();
			ensure!(
				handover_running || !PendingSeatTerm::<T>::exists(),
				"a finished seat handover left its term behind"
			);

			// The founding period's bookkeeping: a first election is owed only once the
			// period is over.
			ensure!(
				FoundingPeriodEnded::<T>::get()
					|| FirstElectionOwed::<T>::iter_keys().next().is_none(),
				"a first election is owed while the founding period is still running"
			);

			// The founding house sits under no term. A term recorded for it opens a Speaker's
			// election the founding house cannot hold, and the first elected house would
			// inherit it as the end of a previous mandate and be given the wrong calendar.
			ensure!(
				!Self::the_founding_house_sits()
					|| !TermEnds::<T>::contains_key(ElectionType::Parliamentary),
				"the founding house carries a term"
			);

			// Nobody is serving more consecutive terms than the office allows. The limit is
			// checked when a candidacy is filed; this is what catches a path that seats
			// somebody without going through one.
			let limit = T::MaxConsecutiveTerms::get();
			if limit > 0 {
				for (_, _, served) in ConsecutiveTerms::<T>::iter() {
					ensure!(served <= limit, "somebody has served past the term limit");
				}
			}

			Ok(())
		}
	}

	impl<T: Config> Pezpallet<T> {
		/// Open any election whose time has come, without anyone having to ask.
		///
		/// `initiate_election` requires root, and nothing called it. So an office could be
		/// won once and held forever: the term was recorded, nothing read it, and the only
		/// way a second election ever happened was somebody with sudo remembering. A state
		/// whose elections depend on an outside key is not governing itself.
		///
		/// Two things bring an election: a term running down, and an office falling empty.
		fn schedule_due_elections(n: BlockNumberFor<T>) -> Weight {
			let mut opened = 0u32;
			let lead_time = Self::election_cycle_length();

			for election_type in [
				ElectionType::Presidential,
				ElectionType::Parliamentary,
				ElectionType::SpeakerElection,
				ElectionType::ConstitutionalCourt,
			] {
				if OpenElection::<T>::contains_key(election_type) {
					continue;
				}

				let due = if election_type == ElectionType::SpeakerElection {
					// The Speaker has no term of their own: the chair belongs to the house, so
					// it is due whenever an elected house sits without one -- not on a clock.
					// Reading the Speaker's recorded term here meant no term once a new house
					// had cleared it, so an elected house never got a Speaker; and the house's
					// term while one sat, so the chair would have been re-elected in the
					// outgoing house's last weeks (L-7, 2026-10-21). The founding house has no
					// term, so this opens nothing for it -- and it is asked directly as well,
					// because a house seated before the founding term was abolished still
					// carried one, and on Zagros that opened a Speaker's election nobody in
					// the founding house could stand in or vote in (2026-10-24).
					TermEnds::<T>::contains_key(ElectionType::Parliamentary)
						&& !Self::the_founding_house_sits()
						&& Self::office_is_vacant(&election_type)
				} else {
					match TermEnds::<T>::get(election_type) {
						// A term is running: open the election early enough that the count is
						// finished by the time the mandate ends. An office that has fallen empty
						// mid-term does not wait for the clock -- the state cannot go without a
						// President because the calendar says the term has three years left.
						Some(ends_at) => {
							n.saturating_add(lead_time) >= ends_at
								|| Self::office_is_vacant(&election_type)
						},
						// No term recorded means the office has never been filled by a vote. The
						// founding government is seated by genesis without one -- genesis does not
						// write `TermEnds` -- so this also covers a founding office: its first
						// election is opened by `end_founding_period`, not by this scheduler.
						//
						// Except the court. Its elected half is the house's to cast, so its first
						// election belongs to the first elected house, not to the founding period's
						// end: it is due as soon as such a house sits. That replaces a founding
						// half seated by genesis, and fills an empty one.
						None => {
							election_type == ElectionType::ConstitutionalCourt
								&& TermEnds::<T>::contains_key(ElectionType::Parliamentary)
								&& !Self::the_founding_house_sits()
						},
					}
				};

				if due
					&& Self::initiate_election(
						pezframe_system::RawOrigin::Root.into(),
						election_type,
						None,
						None,
					)
					.is_ok()
				{
					opened = opened.saturating_add(1);
					Self::deposit_event(Event::ElectionScheduled { election_type });
				}
			}

			// An election opened here is `initiate_election`, so it is charged as one; two
			// writes was a guess at its storage (L-7, 2026-10-22).
			T::DbWeight::get().reads(8).saturating_add(
				<T as Config>::WeightInfo::initiate_election().saturating_mul(u64::from(opened)),
			)
		}

		/// Whether the house sitting now is the founding one.
		///
		/// The founding house is replaced by the first parliamentary election, and that
		/// election stays owed until it seats somebody, so while it is owed the house in the
		/// chamber is the one the founding President seated. Before the founding period ends
		/// nothing is owed yet and this says no; a founding house seated by today's code has
		/// no term then, so there is nothing for the answer to mislead.
		pub(crate) fn the_founding_house_sits() -> bool {
			FirstElectionOwed::<T>::contains_key(ElectionType::Parliamentary)
		}

		/// Whether a single-holder office that should be filled is empty.
		///
		/// Emptied by death, resignation, the loss of citizenship, an impeachment, or a term
		/// running past its grace. Whichever it was, the answer is the same: hold the
		/// election. For the two bodies the test is narrower: Parliament is vacant only when
		/// its roll is empty, and the Diwan only when its elected half is short of its seats;
		/// losing one member of two hundred is not a vacancy in the office.
		///
		/// The match is exhaustive on purpose. A new kind of election must decide here what
		/// "vacant" means for it, rather than inherit a silent `false` and never be called.
		fn office_is_vacant(election_type: &ElectionType) -> bool {
			match election_type {
				ElectionType::Presidential => {
					pezpallet_tiki::Pezpallet::<T>::current_holder(&Tiki::Serok).is_none()
				},
				ElectionType::SpeakerElection => {
					pezpallet_tiki::Pezpallet::<T>::current_holder(&Tiki::SerokiMeclise).is_none()
				},
				// The two bodies. Both used to fall through to `false`, on the grounds that
				// asking whether a house of two hundred and one is empty meant decoding the whole
				// roll every block. `decode_len` reads the length prefix and decodes none of it,
				// so the cost that justified leaving this open was never the real one.
				ElectionType::Parliamentary => {
					// Empty means empty: every member removed by the Diwan, or stripped of
					// citizenship, inside one term. Rare to the point of never, and the reason it
					// needs an arm at all is that there is no other way out -- an empty house
					// cannot vote itself back, and the clock would leave the country without a
					// legislature until the term it can no longer serve runs out.
					ParliamentMembers::<T>::decode_len().unwrap_or(0) == 0
				},
				ElectionType::ConstitutionalCourt => {
					// The elected half short of its seats. The appointed five are the President's
					// to fill the moment one opens; the elected six have no such route, so without
					// this a seat vacated for silence would stay empty for the rest of a seventeen-year
					// term -- and the vacancy rule in §5.4 would repair the court's ability to
					// decide while quietly shrinking it for a decade.
					//
					// The whole elected half turns over, not just the empty seat. That half is
					// seated as a unit by one house and has always been replaced as one; patching
					// a single seat would give it members on two different clocks, and the
					// derivation that keeps six and five apart is written for a half that moves
					// together.
					let elected = DiwanMembers::<T>::get()
						.iter()
						.filter(|m| matches!(m.appointed_by, AppointmentAuthority::Parliament))
						.count() as u32;
					elected < T::DiwanElectedSeats::get()
				},
			}
		}

		/// Who is acting as President while the office is empty.
		///
		/// The Speaker of Parliament, which is the ordinary rule: the presiding officer of the
		/// elected house, chosen by that house, and already in the country's confidence. There
		/// is no succession here otherwise -- an empty presidency would simply stop every
		/// power that runs through it, including the one that appoints a government.
		///
		/// Acting is not holding. The tiki does not move, so nothing that reads the office
		/// reads the deputy as its holder; what this answers is who may act until the
		/// by-election the scheduler has already opened is counted.
		pub fn acting_president() -> Option<T::AccountId> {
			match pezpallet_tiki::Pezpallet::<T>::current_holder(&Tiki::Serok) {
				Some(serok) => Some(serok),
				None => pezpallet_tiki::Pezpallet::<T>::current_holder(&Tiki::SerokiMeclise),
			}
		}

		/// The population gate, once an era.
		fn check_population_gate(n: BlockNumberFor<T>) -> Weight {
			let period = T::PopulationCheckPeriod::get();
			if period.is_zero() || !(n % period).is_zero() {
				return T::DbWeight::get().reads(0);
			}
			if PopulationGateReported::<T>::get() {
				return T::DbWeight::get().reads(1);
			}
			// The specified gate, or a lower one the register has since decided on. `min` and
			// not `max`: the override exists so a number that proved wrong can be corrected
			// downwards, never so the citizens' first payment can be pushed further away.
			let gate = T::PopulationThreshold::get().min(T::PopulationThresholdOverride::get());
			if T::CitizenSource::citizen_count() < gate {
				return T::DbWeight::get().reads(2);
			}

			match Self::report_population_threshold_reached() {
				Ok(()) => {
					PopulationGateReported::<T>::put(true);
					Self::deposit_event(Event::PopulationThresholdReported {
						citizen_count: T::CitizenSource::citizen_count(),
					});
				},
				// Not latched, so the next era tries again. A send can fail for reasons that
				// pass -- no open channel yet, a full queue -- and the threshold does not
				// stop being true because the first attempt did not get through.
				Err(e) => {
					log::warn!(target: "welati", "population report could not be sent: {e:?}");
					Self::deposit_event(Event::PopulationReportFailed);
				},
			}

			// The report is a message to the treasury chain. `pay_airdrop` sends one there and
			// measured it, with reads of its own besides -- an overcharge, once in the chain's
			// life, rather than a message nothing paid for.
			T::DbWeight::get()
				.reads_writes(3, 1)
				.saturating_add(<T as Config>::WeightInfo::pay_airdrop())
		}

		/// End the founding period once the register is large enough, and open what it owes.
		///
		/// Checked on the population gate's period, against `FoundingPeriodThreshold`, which
		/// has no override: the payment gate's lets the register bring the first payment
		/// forward, and a founding government able to lower the bar for its own replacement
		/// could choose the electorate that replaces it.
		///
		/// The founding offices have no term (`seat_founding_parliament`, and genesis seats
		/// the President without one), so the ordinary scheduler never opens their elections
		/// -- this is the only thing that does. Each first election stays owed until it
		/// seats somebody.
		fn end_founding_period(n: BlockNumberFor<T>) -> Weight {
			let period = T::PopulationCheckPeriod::get();
			if period.is_zero() || !(n % period).is_zero() {
				return Weight::zero();
			}
			let mut weight = T::DbWeight::get().reads(1);

			if !FoundingPeriodEnded::<T>::get() {
				let citizen_count = T::CitizenSource::citizen_count();
				weight = weight.saturating_add(T::DbWeight::get().reads(1));
				if citizen_count < T::FoundingPeriodThreshold::get() {
					return weight;
				}
				FoundingPeriodEnded::<T>::put(true);
				FirstElectionOwed::<T>::insert(ElectionType::Presidential, ());
				FirstElectionOwed::<T>::insert(ElectionType::Parliamentary, ());
				weight = weight.saturating_add(T::DbWeight::get().writes(3));
				Self::deposit_event(Event::FoundingPeriodEnded { citizen_count });
			}

			for election_type in [ElectionType::Presidential, ElectionType::Parliamentary] {
				weight = weight.saturating_add(T::DbWeight::get().reads(2));
				if !FirstElectionOwed::<T>::contains_key(election_type)
					|| OpenElection::<T>::contains_key(election_type)
				{
					continue;
				}
				weight = weight.saturating_add(<T as Config>::WeightInfo::initiate_election());
				if Self::initiate_election(
					pezframe_system::RawOrigin::Root.into(),
					election_type,
					None,
					None,
				)
				.is_ok()
				{
					Self::deposit_event(Event::ElectionScheduled { election_type });
				}
			}
			weight
		}
	}

	// --- Extrinsics ---
	#[pezpallet::call]
	impl<T: Config> Pezpallet<T> {
		/// Tally a proposal and, if it passed, carry it out.
		///
		/// Permissionless, because it decides nothing: the votes are already recorded and the
		/// threshold was fixed when the proposal was made. Anyone may ask for the sum to be
		/// taken. Before this existed, `vote_on_proposal` recorded ayes and nays and no code
		/// path anywhere ever read them -- Parliament could vote and nothing could follow.
		///
		/// A proposal passes the moment its ayes reach the threshold; it fails once voting has
		/// closed without them. Waiting for the deadline even after the votes are in would
		/// hold the state up for no reason.
		///
		/// The ayes are counted here, over the members sitting now. A running count kept the
		/// ayes of members who had since left -- a house replaced at an election, a seat the
		/// court vacated -- and a proposal lives longer than a term has left, so sixty ayes
		/// from an outgoing house and forty-one from the new one carried a budget that no
		/// sitting majority had voted for (audit 2026-12-17, GOV-2).
		#[pezpallet::call_index(22)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::finalize_proposal().saturating_add(
			// The recount: the house's seats and the President's, and a vote looked up for
			// each, with each seat's tiki.
			T::DbWeight::get().reads(3u64.saturating_mul(u64::from(T::ParliamentSize::get()) + 1))
		))]
		pub fn finalize_proposal(origin: OriginFor<T>, proposal_id: u32) -> DispatchResult {
			ensure_signed(origin)?;

			let mut proposal =
				ActiveProposals::<T>::get(proposal_id).ok_or(Error::<T>::ProposalNotFound)?;
			ensure!(proposal.status == ProposalStatus::Active, Error::<T>::ProposalNotActive);

			let now = pezframe_system::Pezpallet::<T>::block_number();
			// Read from the seats, not from the votes: the votes on a long proposal come from
			// more than one house, and only the seats are bounded.
			let sitting_ayes = Self::sitting_voters(&proposal.decision_type)
				.iter()
				.filter(|member| {
					CollectiveVotes::<T>::get(proposal_id, *member)
						.is_some_and(|v| v.vote == VoteChoice::Aye)
				})
				.count() as u32;
			let passed = sitting_ayes >= proposal.threshold;
			let closed = now > proposal.expires_at;
			ensure!(passed || closed, Error::<T>::ProposalStillOpen);

			proposal.status =
				if passed { ProposalStatus::Approved } else { ProposalStatus::Rejected };

			if passed {
				if let Some(amount) = proposal.budget_amount {
					let total = ApprovedBudget::<T>::mutate(|b| {
						*b = b.saturating_add(amount);
						*b
					});
					Self::deposit_event(Event::BudgetApproved { amount, total });
				}
			}

			let status = proposal.status;
			let (aye, nay, abstain) =
				(proposal.aye_votes, proposal.nay_votes, proposal.abstain_votes);
			OpenProposalsOf::<T>::mutate_exists(&proposal.proposer, |n| {
				*n = n.and_then(|n| n.checked_sub(1)).filter(|n| *n > 0);
			});
			ActiveProposals::<T>::insert(proposal_id, proposal);

			Self::deposit_event(Event::ProposalFinalized {
				proposal_id,
				result: status,
				aye_votes: aye,
				nay_votes: nay,
				abstain_votes: abstain,
			});
			Ok(())
		}

		/// Move HEZ's emission rate. The Treasurer's call, and nobody else's.
		///
		/// The office is this state's central bank, and the separation is the reason it exists
		/// separately from the finance minister at all: the one who spends must not be the one
		/// who creates the money. `WezîrêDarayiyê` draws against what Parliament appropriated
		/// and cannot reach this; the Treasurer sets what comes into being and cannot spend a
		/// penny of it.
		///
		/// Three limits, in three different places, and none of them is this officeholder's to
		/// move. The ceiling is `MAX_INFLATION_RATE` in the treasury chain's own code -- raising
		/// it is a runtime upgrade, which on this network is a referendum of the whole register.
		/// The pace is `MaxEmissionStep` and `MinEmissionInterval` here, so a mandate cannot be
		/// spent in a single call. Removal from the office is the court's, not the President's:
		/// a central bank the executive can empty is not independent of the executive.
		///
		/// The rate the treasury chain will *apply* is still clamped there. This call is the
		/// target; the ceiling is the last word.
		#[pezpallet::call_index(14)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::set_emission_rate())]
		pub fn set_emission_rate(
			origin: OriginFor<T>,
			rate: pezsp_runtime::Perbill,
		) -> DispatchResult {
			let who = ensure_signed(origin)?;
			ensure!(
				pezpallet_tiki::Pezpallet::<T>::current_holder(&Tiki::Xezinedar)
					== Some(who.clone()),
				Error::<T>::NotTheTreasurer
			);

			let now = pezframe_system::Pezpallet::<T>::block_number();
			if let Some((last_rate, changed_at)) = EmissionRate::<T>::get() {
				ensure!(
					now.saturating_sub(changed_at) >= T::MinEmissionInterval::get(),
					Error::<T>::EmissionChangedTooRecently
				);
				let step = if rate > last_rate { rate - last_rate } else { last_rate - rate };
				ensure!(step <= T::MaxEmissionStep::get(), Error::<T>::EmissionStepTooLarge);
			}

			// Recorded before sending, and the whole call reverts if the send fails -- so the
			// record cannot claim a change the treasury chain never received.
			EmissionRate::<T>::put((rate, now));
			Self::send_emission_rate(rate).map_err(|_| Error::<T>::CouldNotReachTreasury)?;

			Self::deposit_event(Event::EmissionRateSet { rate, by: who });
			Ok(())
		}

		/// Pay `amount` out of the government pot on the treasury chain.
		///
		/// The finance minister's call, and only within what Parliament approved. Three things
		/// have to be true at once and each is checked by a different body's record: the
		/// caller holds the finance portfolio (the tiki), the allowance covers it (Parliament's
		/// vote), and the pot has the money (the treasury chain's own check, on arrival).
		#[pezpallet::call_index(41)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::spend_budget())]
		pub fn spend_budget(
			origin: OriginFor<T>,
			beneficiary: T::AccountId,
			amount: u128,
		) -> DispatchResult {
			let who = ensure_signed(origin)?;
			ensure!(
				pezpallet_tiki::Pezpallet::<T>::current_holder(&Tiki::WezireDarayiye) == Some(who),
				Error::<T>::NotTheFinanceMinister
			);
			ensure!(amount > 0, Error::<T>::NothingToSpend);

			// Take it out of the allowance before sending. If the send fails the whole call
			// reverts, so the allowance cannot be spent twice; if it were decremented after a
			// successful send there would be a moment where the money is gone and the
			// allowance still says it is available.
			ApprovedBudget::<T>::try_mutate(|budget| -> DispatchResult {
				*budget = budget.checked_sub(amount).ok_or(Error::<T>::BudgetExceeded)?;
				Ok(())
			})?;

			Self::send_government_spend(&beneficiary, amount)
				.map_err(|_| Error::<T>::CouldNotReachTreasury)?;

			Self::deposit_event(Event::BudgetSpent { beneficiary, amount });
			Ok(())
		}

		/// Propose an airdrop out of the pot.
		///
		/// The Prime Minister's call. Nothing moves on this call alone: the President has to
		/// sign, and above `AirdropCeiling` the Treasurer as well, after which a large one
		/// still waits `LargeAirdropDelay` before it can be paid.
		///
		/// Discretionary on purpose, and the reason is a shape the register cannot express: a
		/// listing campaign pays an exchange's customers, and they are that exchange's
		/// customers rather than this chain's citizens. A rule over the register cannot reach
		/// them. What replaces the rule is the signature count, the ceiling, and the fact that
		/// the pot has no key -- so this is the only door.
		#[pezpallet::call_index(56)]
		// Borrowed from `finalize_election` at zero candidates: this pallet's heaviest base,
		// four reads and three writes, without the ballot term that has nothing to do with a
		// pot. Deliberately more than this call does, because a borrowed weight is only
		// defensible while it overcharges. The earlier note here claimed
		// `nominate_official` was "the same shape of work"; measuring the set showed no
		// existing benchmark sends an XCM and two of these calls do, so the shape argument was
		// wrong in the direction that lets a call be repeated cheaply. Benchmarks for all
		// seven are now in `benchmarking.rs` and `.github/weights-request.yml` asks for the
		// numbers; when they land these attributes name their own functions.
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::propose_airdrop())]
		pub fn propose_airdrop(
			origin: OriginFor<T>,
			beneficiary: T::AccountId,
			amount: u128,
			reason: Vec<u8>,
		) -> DispatchResult {
			let who = ensure_signed(origin)?;
			ensure!(
				pezpallet_tiki::Pezpallet::<T>::current_holder(&Tiki::SerokWeziran)
					== Some(who.clone()),
				Error::<T>::NotThePrimeMinister
			);
			ensure!(amount > 0, Error::<T>::NothingToSpend);
			let reason: BoundedVec<u8, ConstU32<256>> =
				reason.try_into().map_err(|_| Error::<T>::AirdropReasonTooLong)?;

			let id = NextAirdropId::<T>::mutate(|n| {
				let id = *n;
				*n = n.saturating_add(1);
				id
			});
			let now = pezframe_system::Pezpallet::<T>::block_number();
			AirdropProposals::<T>::insert(
				id,
				AirdropProposal::<T> {
					beneficiary: beneficiary.clone(),
					amount,
					reason,
					proposer: who,
					approved_by_president: false,
					approved_by_treasurer: false,
					proposed_at: now,
					// Filled in when the last signature lands; until then there is nothing to
					// wait for and a date here would be a promise the proposal has not earned.
					payable_from: now,
				},
			);
			Self::deposit_event(Event::AirdropProposed { id, beneficiary, amount });
			Ok(())
		}

		/// Sign a proposed airdrop.
		///
		/// The same call for the President and the Treasurer, because which signature a caller
		/// supplies is decided by which office they hold rather than by which extrinsic they
		/// reach for -- and an office that holds neither is refused here rather than leaving a
		/// second entry point to keep in step.
		///
		/// The Treasurer's signature is only required above the ceiling. Below it the
		/// President's approval completes the proposal and it becomes payable at once, which
		/// is what a listing needs.
		#[pezpallet::call_index(57)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::approve_airdrop())]
		pub fn approve_airdrop(origin: OriginFor<T>, id: u32) -> DispatchResult {
			let who = ensure_signed(origin)?;
			let holder =
				|t: Tiki| pezpallet_tiki::Pezpallet::<T>::current_holder(&t) == Some(who.clone());

			AirdropProposals::<T>::try_mutate(id, |maybe| -> DispatchResult {
				let p = maybe.as_mut().ok_or(Error::<T>::AirdropNotFound)?;
				// Measured now rather than at proposal time. A payment that was small when it
				// was written can be large by the time it is signed, because what makes it
				// large is partly what other payments have done since.
				let large = Self::airdrop_needs_the_treasurer(p.amount);

				if holder(Tiki::Serok) {
					ensure!(!p.approved_by_president, Error::<T>::AlreadyApproved);
					p.approved_by_president = true;
					Self::deposit_event(Event::AirdropApprovedByPresident { id });
				} else if holder(Tiki::Xezinedar) {
					ensure!(!p.approved_by_treasurer, Error::<T>::AlreadyApproved);
					p.approved_by_treasurer = true;
					Self::deposit_event(Event::AirdropApprovedByTreasurer { id });
				} else {
					return Err(Error::<T>::NotThePresident.into());
				}

				let complete = p.approved_by_president && (!large || p.approved_by_treasurer);
				if complete {
					let now = pezframe_system::Pezpallet::<T>::block_number();
					// The delay starts when the last signature lands, not when the proposal
					// was made -- otherwise a proposal left sitting would be payable the
					// moment it was signed, and the week nobody could object to it would have
					// passed before there was anything to object to.
					p.payable_from =
						if large { now.saturating_add(T::LargeAirdropDelay::get()) } else { now };
					Self::deposit_event(Event::AirdropReady { id, payable_from: p.payable_from });
				}
				Ok(())
			})
		}

		/// Pay a fully signed airdrop.
		///
		/// Anyone may call this: every condition it checks is already recorded on chain, so
		/// requiring an office here would only mean an approved payment waits on somebody
		/// remembering to press the button. What it does is send; whether the pot accepts is
		/// the pot's own check, against its own ceiling, on arrival.
		#[pezpallet::call_index(58)]
		// `vote_on_proposal`'s, which is what `spend_budget` next door uses for the same
		// read-check-send shape.
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::pay_airdrop())]
		pub fn pay_airdrop(origin: OriginFor<T>, id: u32) -> DispatchResult {
			ensure_signed(origin)?;
			let p = AirdropProposals::<T>::get(id).ok_or(Error::<T>::AirdropNotFound)?;
			// Judged here as well as at approval, and against the window as it stands at the
			// moment the money would actually move. Two proposals can each be small when they
			// are signed and only the second one is large -- which one that is depends on the
			// order they are paid in, and nothing before this point knows that order.
			let large = Self::airdrop_needs_the_treasurer(p.amount);
			ensure!(
				p.approved_by_president && (!large || p.approved_by_treasurer),
				Error::<T>::AirdropNotApproved
			);
			ensure!(
				pezframe_system::Pezpallet::<T>::block_number() >= p.payable_from,
				Error::<T>::AirdropNotYetPayable
			);

			// Removed before sending. If the send fails the whole call reverts, so the
			// proposal cannot be paid twice; removing it afterwards would leave a window in
			// which the money is gone and the proposal still says it is owed.
			AirdropProposals::<T>::remove(id);
			Self::send_airdrop_spend(&p.beneficiary, p.amount)
				.map_err(|_| Error::<T>::CouldNotReachTreasury)?;
			// After the send, so a failed send leaves the window untouched along with
			// everything else this call reverts.
			Self::note_airdrop_paid(p.amount);
			Self::deposit_event(Event::AirdropSent {
				id,
				beneficiary: p.beneficiary,
				amount: p.amount,
			});
			Ok(())
		}

		/// Withdraw a proposal before it is paid.
		///
		/// The Prime Minister who proposed it, or the President -- one to think better of it,
		/// the other to refuse it. Kept as its own call rather than letting a proposal expire:
		/// a refusal that leaves a record is worth more than one that looks like forgetting.
		#[pezpallet::call_index(59)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::cancel_airdrop())]
		pub fn cancel_airdrop(origin: OriginFor<T>, id: u32) -> DispatchResult {
			let who = ensure_signed(origin)?;
			let p = AirdropProposals::<T>::get(id).ok_or(Error::<T>::AirdropNotFound)?;
			let is_president =
				pezpallet_tiki::Pezpallet::<T>::current_holder(&Tiki::Serok) == Some(who.clone());
			ensure!(who == p.proposer || is_president, Error::<T>::NotThePresident);
			AirdropProposals::<T>::remove(id);
			Self::deposit_event(Event::AirdropCancelled { id });
			Ok(())
		}

		/// Open a presale release for Parliament to vote on.
		///
		/// The Finance Minister's call, and it moves nothing. What it writes is a release --
		/// what leaves, to whom, on what terms, and whether it waits -- together with the
		/// proposal the house votes on. The money moves in `execute_presale`, and only if the
		/// vote carried.
		///
		/// Parliament rather than this chain's own referenda, and members rather than
		/// holdings: conviction voting weighs how much HEZ a voter has, and letting holdings
		/// decide how much unsold supply is released would hand the question to whoever has
		/// most of the answer already. Parliament counts members.
		///
		/// The Finance Minister rather than the Treasurer, because the office that already
		/// spends against a parliamentary allowance is this one -- `spend_budget` is bound to
		/// the same tiki. A second spending office reached by a different appointment would be
		/// a second door to the same money.
		///
		/// There is no ceiling. How much of the presale goes out is Parliament's to decide in
		/// full, and a ceiling would make the amounts below it free and the ones above it
		/// forbidden -- a rule nobody voted for.
		#[pezpallet::call_index(60)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::propose_presale())]
		pub fn propose_presale(
			origin: OriginFor<T>,
			verb: PresaleVerb,
			beneficiary: T::AccountId,
			amount: u128,
			terms: Vec<u8>,
		) -> DispatchResult {
			let who = ensure_signed(origin)?;
			ensure!(
				pezpallet_tiki::Pezpallet::<T>::current_holder(&Tiki::WezireDarayiye)
					== Some(who.clone()),
				Error::<T>::NotTheFinanceMinisterForPresale
			);
			ensure!(amount > 0, Error::<T>::NothingToSpend);
			let terms: BoundedVec<u8, ConstU32<256>> =
				terms.try_into().map_err(|_| Error::<T>::PresaleTermsTooLong)?;

			let now = pezframe_system::Pezpallet::<T>::block_number();
			// The verb decides the date here, once, and `execute_presale` reads the date. A
			// months field checked at execution time instead would be a second place the same
			// rule is written.
			let payable_from = match verb {
				PresaleVerb::Transfer => now,
				PresaleVerb::Locked { months } => {
					ensure!(months > 0 && months <= 120, Error::<T>::PresaleLockOutOfRange);
					now.saturating_add(T::PresaleLockMonth::get().saturating_mul(months.into()))
				},
			};

			// The house votes on this. `budget_amount` is deliberately `None`: that field
			// tops up the standing allowance `spend_budget` draws on, and a presale release is
			// not an allowance -- counting it there would let the same vote be spent twice,
			// once as this release and once as budget.
			let vote_id = Self::open_proposal(
				who.clone(),
				b"Presale release".to_vec().try_into().unwrap_or_default(),
				terms.clone().into_inner().try_into().unwrap_or_default(),
				CollectiveDecisionType::ParliamentSimpleMajority,
				ProposalPriority::High,
				None,
			)?;

			let id = NextPresaleId::<T>::mutate(|n| {
				let id = *n;
				*n = n.saturating_add(1);
				id
			});
			PresaleProposals::<T>::insert(
				id,
				PresaleProposal::<T> {
					verb,
					beneficiary: beneficiary.clone(),
					amount,
					terms,
					proposer: who,
					vote_id,
					proposed_at: now,
					payable_from,
				},
			);
			PresaleOfVote::<T>::insert(vote_id, id);
			Self::deposit_event(Event::PresaleProposed { id, vote_id, beneficiary, amount });
			Ok(())
		}

		/// Carry out a presale release the house has agreed to.
		///
		/// Permissionless, like `finalize_proposal` and for the same reason: it decides
		/// nothing. The vote is recorded, the lock is a date written when the release was
		/// proposed, and both are checked here rather than taken on trust. Anyone may ask for
		/// an agreed release to be carried out, and nobody can hold one back by declining to.
		///
		/// `finalize_proposal` has to have run first -- that is what turns a tally into a
		/// status, and this reads the status.
		#[pezpallet::call_index(61)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::execute_presale())]
		pub fn execute_presale(origin: OriginFor<T>, id: u32) -> DispatchResult {
			ensure_signed(origin)?;
			let p = PresaleProposals::<T>::get(id).ok_or(Error::<T>::PresaleNotFound)?;

			let vote = ActiveProposals::<T>::get(p.vote_id).ok_or(Error::<T>::ProposalNotFound)?;
			ensure!(vote.status == ProposalStatus::Approved, Error::<T>::PresaleNotApproved);
			ensure!(
				pezframe_system::Pezpallet::<T>::block_number() >= p.payable_from,
				Error::<T>::PresaleStillLocked
			);

			// Removed before sending, so a send that fails reverts the whole call and a
			// release cannot be paid twice. Removing it afterwards would leave a window in
			// which the money is gone and the record still says it is owed.
			PresaleProposals::<T>::remove(id);
			PresaleOfVote::<T>::remove(p.vote_id);
			let sent_total = PresaleSentTotal::<T>::mutate(|r| {
				*r = r.saturating_add(p.amount);
				*r
			});
			Self::send_presale_spend(&p.beneficiary, p.amount)
				.map_err(|_| Error::<T>::CouldNotReachTreasury)?;
			Self::deposit_event(Event::PresaleSent {
				id,
				beneficiary: p.beneficiary,
				amount: p.amount,
				sent_total,
			});
			Ok(())
		}

		/// Withdraw a release, or clear one the house refused.
		///
		/// Two callers, because there are two ways a release ends without being paid and
		/// leaving either one in storage costs the chain a record it will never read again.
		///
		/// Before the vote closes it is the proposer's call and nobody else's: a house that
		/// has changed its mind votes the proposal down, so this is for the minister who finds
		/// the terms were wrong. Once the house has voted it down, anyone may clear it -- the
		/// decision is already made and recorded in the vote, so removing the release decides
		/// nothing, exactly as `finalize_proposal` decides nothing. Leaving it to the proposer
		/// alone would mean a minister who stops caring, or stops holding the office, leaves
		/// the entry behind for good.
		#[pezpallet::call_index(62)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::cancel_presale())]
		pub fn cancel_presale(origin: OriginFor<T>, id: u32) -> DispatchResult {
			let who = ensure_signed(origin)?;
			let p = PresaleProposals::<T>::get(id).ok_or(Error::<T>::PresaleNotFound)?;
			let refused = ActiveProposals::<T>::get(p.vote_id)
				.map(|v| v.status == ProposalStatus::Rejected)
				.unwrap_or(false);
			ensure!(refused || who == p.proposer, Error::<T>::NotTheFinanceMinisterForPresale);
			PresaleProposals::<T>::remove(id);
			PresaleOfVote::<T>::remove(p.vote_id);
			Self::deposit_event(Event::PresaleCancelled { id });
			Ok(())
		}

		/// Prove the seat can still be reached.
		///
		/// The only thing a member has to do to keep a seat, and it decides nothing: a check-in
		/// is not a vote, cannot be counted as one, and says nothing about how the member would
		/// rule. That separation is the whole design. If keeping the seat required agreeing with
		/// anybody, the court would answer to whoever set the test.
		#[pezpallet::call_index(63)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::court_check_in())]
		pub fn court_check_in(origin: OriginFor<T>) -> DispatchResult {
			let who = ensure_signed(origin)?;
			ensure!(Self::is_diwan_member(&who), Error::<T>::NotOnTheCourt);
			let now = pezframe_system::Pezpallet::<T>::block_number();
			CourtLastActive::<T>::insert(&who, now);
			Self::deposit_event(Event::CourtMemberCheckedIn { member: who, at: now });
			Ok(())
		}

		/// Vacate a seat whose key has stopped signing.
		///
		/// Permissionless on purpose. Every body that could be given this power is a body the
		/// court exists to rule on, and handing the president or the house a call that empties
		/// a seat would undo §5.4 whatever the conditions written beside it. So no judgement is
		/// exercised here at all: the caller supplies no reason, the chain checks arithmetic
		/// that anybody can check for themselves, and a member one block short of the period is
		/// refused however obviously absent they look.
		///
		/// A vacated seat is refilled by whichever authority seated it -- the house re-elects
		/// its own, the President re-appoints their own -- so this removes a member and never
		/// shifts the balance between the two halves.
		#[pezpallet::call_index(64)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::vacate_inactive_court_seat())]
		pub fn vacate_inactive_court_seat(
			origin: OriginFor<T>,
			who: T::AccountId,
		) -> DispatchResult {
			ensure_signed(origin)?;
			let bench = DiwanMembers::<T>::get();
			let member = bench
				.iter()
				.find(|member| member.account == who)
				.ok_or(Error::<T>::NotOnTheCourt)?;

			// No entry means the member has not checked in since they were seated, which is
			// not the same as never having been reachable -- they get the period from the day
			// they took the seat.
			let last = CourtLastActive::<T>::get(&who).unwrap_or(member.appointed_at);
			let now = pezframe_system::Pezpallet::<T>::block_number();
			ensure!(
				now.saturating_sub(last) >= T::CourtInactivityPeriod::get(),
				Error::<T>::CourtMemberIsStillReachable
			);
			let seated_by = member.appointed_by.clone();

			let remaining: BoundedVec<DiwanMember<T>, T::DiwanSize> = bench
				.into_iter()
				.filter(|member| member.account != who)
				.collect::<Vec<_>>()
				.try_into()
				.map_err(|_| Error::<T>::DiwanFull)?;
			DiwanMembers::<T>::put(remaining);
			CourtLastActive::<T>::remove(&who);
			let _ = pezpallet_tiki::Pezpallet::<T>::internal_revoke_role(&who, Tiki::EndameDiwane);
			Self::publish_the_bench();

			Self::deposit_event(Event::CourtSeatVacatedForSilence {
				member: who,
				silent_since: last,
				seated_by,
			});
			Ok(())
		}

		/// Prove that the President's or the Speaker's key still signs.
		///
		/// The court's check-in, for the two elected offices one person holds. It decides
		/// nothing and is not a vote; it only keeps the office from being read as empty.
		#[pezpallet::call_index(72)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::office_check_in())]
		pub fn office_check_in(origin: OriginFor<T>, office: Tiki) -> DispatchResult {
			let who = ensure_signed(origin)?;
			ensure!(
				Self::silence_vacatable_office(&office).is_some(),
				Error::<T>::NotASilenceVacatableOffice
			);
			let holder = pezpallet_tiki::Pezpallet::<T>::current_holder(&office)
				.ok_or(Error::<T>::OfficeIsEmpty)?;
			ensure!(holder == who, Error::<T>::NotTheOfficeHolder);
			let now = pezframe_system::Pezpallet::<T>::block_number();
			OfficeLastActive::<T>::insert(office, (who.clone(), now));
			Self::deposit_event(Event::OfficeHolderCheckedIn { office, holder: who, at: now });
			Ok(())
		}

		/// Declare the presidency or the speakership empty because its key has stopped signing.
		///
		/// Permissionless, and for the court's reason: any body given this power is a body with
		/// a stake in who holds the office. The caller supplies no reason and the chain checks
		/// only arithmetic anybody can check. The office then reads as vacant, which opens the
		/// by-election at once and, for the presidency, makes the Speaker acting President --
		/// the rules that already existed for a vacancy and were never reached by a silent one.
		#[pezpallet::call_index(73)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::vacate_silent_office())]
		pub fn vacate_silent_office(origin: OriginFor<T>, office: Tiki) -> DispatchResult {
			ensure_signed(origin)?;
			let election_type = Self::silence_vacatable_office(&office)
				.ok_or(Error::<T>::NotASilenceVacatableOffice)?;
			// Only a mandate the calendar knows. Emptying an office is only a repair if the
			// emptiness opens its by-election, and the scheduler opens one only for an office
			// with a recorded term. A founding office has none -- genesis seats it without one
			// -- so emptying it would leave the state headless with no election coming, which
			// is worse than the silence this rule exists to end.
			ensure!(TermEnds::<T>::contains_key(election_type), Error::<T>::OfficeHasNoElectedTerm);
			let holder = pezpallet_tiki::Pezpallet::<T>::current_holder(&office)
				.ok_or(Error::<T>::OfficeIsEmpty)?;
			let last = Self::office_active_since(&office, &holder, election_type);
			let now = pezframe_system::Pezpallet::<T>::block_number();
			ensure!(
				now.saturating_sub(last) >= T::OfficeInactivityPeriod::get(),
				Error::<T>::OfficeHolderIsStillReachable
			);
			Self::vacate_unique_tiki(office)?;
			OfficeLastActive::<T>::remove(office);
			Self::deposit_event(Event::OfficeVacatedForSilence {
				office,
				holder,
				silent_since: last,
			});
			Ok(())
		}

		/// Move a citizenship, and everything that follows from it, to a new account.
		///
		/// A citizenship NFT cannot be transferred and its identity hash is claimed for good,
		/// so somebody who loses their key cannot register again: the hash they already own
		/// would refuse the second application. Without a way out, a lost key ends a
		/// citizenship, and in a real population that is a certainty rather than an exception.
		///
		/// It is judicial rather than automatic, and deliberately not something the holder can
		/// invoke. A recovery anybody may call is a theft mechanism wearing a helpful name --
		/// there is no signature to check, because the whole premise is that the signature is
		/// gone, so the only thing standing between a citizen and an impostor is a body that
		/// looks at evidence. The register authority is that body.
		///
		/// **Everything moves, offices included.** Standing that was left behind would make the
		/// remedy worthless to the people most likely to need it, and splitting a person across
		/// two accounts is its own defect. The one exception is stake observed on another
		/// chain, which cannot move because the funds cannot -- see `staking-score`.
		///
		/// The old account is retired permanently and can be neither reissued again nor
		/// reissued to, which is what stops a chain of accounts being used to launder standing.
		#[pezpallet::call_index(65)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::reissue_citizenship())]
		pub fn reissue_citizenship(
			origin: OriginFor<T>,
			from: T::AccountId,
			to: T::AccountId,
		) -> DispatchResult {
			T::ReissueOrigin::ensure_origin(origin)?;

			// identity-kyc first, and it is the guard as well as the first move: it decides
			// whether the reissue is legal at all, and nothing below runs if it refuses.
			pezpallet_identity_kyc::Pezpallet::<T>::rebind_account(&from, &to)?;
			<T::ReissueCarries as super::RebindAccount<T::AccountId>>::rebind(&from, &to)?;
			Self::rebind_account(&from, &to)?;

			Self::deposit_event(Event::CitizenshipReissued { from, to });
			Ok(())
		}

		/// Ask for a geographic mark, naming the region you live in.
		///
		/// A claim, not a record: it does nothing until a notary confirms it, and it is public
		/// from the moment it is made so that a false claim is visible before it is attested
		/// rather than after.
		#[pezpallet::call_index(68)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::claim_region())]
		pub fn claim_region(origin: OriginFor<T>, region: Region) -> DispatchResult {
			let who = ensure_signed(origin)?;
			ensure!(
				pezpallet_identity_kyc::Pezpallet::<T>::is_citizen(&who),
				Error::<T>::NotACitizenHere
			);
			ensure!(!AttestedRegion::<T>::contains_key(&who), Error::<T>::RegionAlreadyAttested);
			ensure!(
				pezpallet_referral::ReferralCount::<T>::get(&who)
					>= T::GeographicMarkReferrals::get(),
				Error::<T>::NotEnoughReferralsForARegion
			);
			ClaimedRegion::<T>::insert(&who, region);
			Self::deposit_event(Event::RegionClaimed { who, region });
			Ok(())
		}

		/// Confirm somebody's claimed region.
		///
		/// A notary and nothing else -- the office whose entire worth is that its word about a
		/// fact can be relied on. The region named here has to be the region that was claimed:
		/// a notary confirms an assertion somebody else made in public, and one who could write
		/// any region would be placing citizens rather than verifying them.
		///
		/// Nobody attests their own claim. The check is the same one `grant_tiki` makes for the
		/// same reason: an attestation has two parties and neither is both of them.
		#[pezpallet::call_index(69)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::attest_region())]
		pub fn attest_region(
			origin: OriginFor<T>,
			who: T::AccountId,
			region: Region,
		) -> DispatchResult {
			let notary = ensure_signed(origin)?;
			ensure!(
				pezpallet_tiki::Pezpallet::<T>::has_tiki(&notary, &Tiki::Noter),
				Error::<T>::NotANotary
			);
			ensure!(notary != who, Error::<T>::CannotAttestYourOwnRegion);
			let claimed = ClaimedRegion::<T>::get(&who).ok_or(Error::<T>::NoRegionClaimed)?;
			ensure!(claimed == region, Error::<T>::AttestedADifferentRegion);

			ClaimedRegion::<T>::remove(&who);
			AttestedRegion::<T>::insert(&who, region);
			Self::deposit_event(Event::RegionAttested { who, region, notary });
			Ok(())
		}

		/// Take back a region you volunteered.
		///
		/// The mark is opt-in and this is the other half of that: what a citizen chose to
		/// publish, a citizen can stop publishing. Without it a claim no notary ever looked at
		/// would sit in the register for good -- the exposure of saying where you live, with
		/// none of the standing it was meant to buy.
		///
		/// It clears an attested mark as well as a pending claim, and there is nothing to game
		/// in that: giving it up only removes the citizen from the one stratum it opens.
		///
		/// What it cannot do is unsay it. The claim was an extrinsic and the blocks keep it;
		/// this removes the register's answer, not the record that it was once given. A
		/// document that implied otherwise would be promising something no chain can do.
		#[pezpallet::call_index(71)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::withdraw_region())]
		pub fn withdraw_region(origin: OriginFor<T>) -> DispatchResult {
			let who = ensure_signed(origin)?;
			let claimed = ClaimedRegion::<T>::take(&who);
			let attested = AttestedRegion::<T>::take(&who);
			ensure!(claimed.is_some() || attested.is_some(), Error::<T>::NoRegionClaimed);
			Self::deposit_event(Event::RegionWithdrawn { who });
			Ok(())
		}

		/// Cancel an attested region.
		///
		/// The court's, because this is the half of the arrangement that has to be able to
		/// correct the other half. Notaries are appointed by the President; if he could also
		/// undo their attestations, the whole mark would be his and this stratum would answer
		/// to the same office the community stratum does.
		#[pezpallet::call_index(70)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::revoke_region())]
		pub fn revoke_region(origin: OriginFor<T>, who: T::AccountId) -> DispatchResult {
			T::GeographicRevokeOrigin::ensure_origin(origin)?;
			let region = AttestedRegion::<T>::take(&who).ok_or(Error::<T>::NoRegionAttested)?;
			Self::deposit_event(Event::RegionRevoked { who, region });
			Ok(())
		}

		/// Take a citizen who has stopped taking part out of the denominator.
		///
		/// Permissionless, and it has to be. A body that could choose whose absence counts
		/// could shrink the electorate before a vote it cared about; the condition here is
		/// arithmetic anybody can check, the caller gives no reason, and a citizen one block
		/// short of the period is refused however plainly gone they are.
		///
		/// It takes nothing away. The citizenship, the trust, the offices and the vote all
		/// stay, and using any of them puts the citizen back in the count in the same block --
		/// so the worst a wrongly-timed call can do is be undone by its subject for free.
		#[pezpallet::call_index(67)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::mark_dormant())]
		pub fn mark_dormant(origin: OriginFor<T>, who: T::AccountId) -> DispatchResult {
			ensure_signed(origin)?;
			ensure!(
				pezpallet_identity_kyc::Pezpallet::<T>::is_citizen(&who),
				Error::<T>::NotACitizenHere
			);
			ensure!(!Dormant::<T>::contains_key(&who), Error::<T>::AlreadyDormant);
			let since = Self::last_seen_in_governance(&who);
			let now = pezframe_system::Pezpallet::<T>::block_number();
			ensure!(
				now.saturating_sub(since) >= T::DormancyPeriod::get(),
				Error::<T>::CitizenIsStillTakingPart
			);
			Dormant::<T>::insert(&who, ());
			DormantCount::<T>::mutate(|n| *n = n.saturating_add(1));
			Self::deposit_event(Event::CitizenIsDormant { who, since });
			Ok(())
		}

		/// Ask the relay to whitelist a call, so a defect can be patched in hours.
		///
		/// The relay's root track is twenty-eight days and there is no shorter path to it. That
		/// is the right speed for a constitutional amendment and the wrong one for a defect
		/// somebody is exploiting: a runtime bug does not wait a month, and the call that fixes
		/// it cannot have been whitelisted in advance because nobody knew it would be needed.
		///
		/// So the court holds the first of two keys. It may put a hash on the relay's list; it
		/// may not enact what is on the list, which still goes through `whitelisted_caller` and
		/// is confirmed there. Neither key alone changes anything, and the second one is public
		/// for the whole of its confirmation.
		///
		/// The court and not a ministry, because this is the one authority that has to be
		/// exercised while something is going wrong, and the body that holds it must not be the
		/// body most likely to be the reason. It is the court's narrowest power by some way:
		/// it names a hash, and a hash names a call that this chain never sees.
		#[pezpallet::call_index(66)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::court_whitelists_on_the_relay())]
		pub fn court_whitelists_on_the_relay(
			origin: OriginFor<T>,
			call_hash: T::Hash,
		) -> DispatchResult {
			T::FastTrackOrigin::ensure_origin(origin)?;
			Self::send_whitelist_to_relay(call_hash)
				.map_err(|_| Error::<T>::CouldNotReachTheRelay)?;
			Self::deposit_event(Event::CourtAskedTheRelayToWhitelist { call_hash });
			Ok(())
		}

		/// Open a citizens' initiative.
		///
		/// No state anywhere lets one person put a question to the whole country by themselves,
		/// and neither does this. What a citizen may do alone is *ask*: name a proposal, name
		/// the track whose authority it needs, and put up a deposit. It reaches the ballot only
		/// once enough of the register has asked with them.
		///
		/// The proposal is named by a preimage that is already stored, so what is being asked
		/// is readable before anyone signs it.
		#[pezpallet::call_index(52)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::open_initiative())]
		pub fn open_initiative(
			origin: OriginFor<T>,
			track: u16,
			proposal: T::Hash,
			proposal_len: u32,
		) -> DispatchResult {
			let proposer = ensure_signed(origin)?;

			#[cfg(not(any(test, feature = "runtime-benchmarks")))]
			ensure!(
				<pezpallet_identity_kyc::Pezpallet<T> as KycStatus<T::AccountId>>::get_kyc_status(
					&proposer
				) == KycLevel::Approved,
				Error::<T>::NotACitizen
			);
			ensure!(T::TrustScoreSource::trust_score_of(&proposer) > 0, Error::<T>::NoTrustToVote);

			let now = pezframe_system::Pezpallet::<T>::block_number();
			if let Some(until) = InitiativeCooldownUntil::<T>::get(&proposer) {
				ensure!(now >= until, Error::<T>::InitiativeCooldown);
			}

			let deposit = T::InitiativeDeposit::get();
			T::NativeCurrency::reserve(&proposer, deposit.saturated_into())?;

			let id = NextInitiativeId::<T>::get();
			NextInitiativeId::<T>::put(id.saturating_add(1));
			let closes = now.saturating_add(T::InitiativeWindow::get());

			// The proposer counts as the first signature. Asking is backing.
			Initiatives::<T>::insert(
				id,
				crate::types::Initiative {
					proposer: proposer.clone(),
					track,
					proposal,
					proposal_len,
					closes,
					backing: 1,
					deposit,
				},
			);
			Self::note_governance_activity(&proposer);
			InitiativeBacking::<T>::insert(id, &proposer, ());

			Self::deposit_event(Event::InitiativeOpened { id, proposer, track, closes });
			Ok(())
		}

		/// Sign an open initiative.
		///
		/// Free, and one per citizen. Charging for it would put a price on a constitutional
		/// right, and letting one account sign twice would make the threshold measure balance
		/// rather than people.
		#[pezpallet::call_index(53)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::back_initiative())]
		#[pezpallet::feeless_if(|origin: &OriginFor<T>, id: &u32| -> bool {
			let Ok(who) = pezframe_system::ensure_signed(origin.clone()) else { return false };
			Pezpallet::<T>::may_back_initiative(&who, *id).is_ok()
		})]
		pub fn back_initiative(
			origin: OriginFor<T>,
			#[pezpallet::compact] id: u32,
		) -> DispatchResult {
			let who = ensure_signed(origin)?;
			Self::may_back_initiative(&who, id)?;

			let backing =
				Initiatives::<T>::try_mutate(id, |maybe| -> Result<u32, DispatchError> {
					let init = maybe.as_mut().ok_or(Error::<T>::NoSuchInitiative)?;
					init.backing = init.backing.saturating_add(1);
					Ok(init.backing)
				})?;

			Self::note_governance_activity(&who);
			InitiativeBacking::<T>::insert(id, &who, ());
			Self::deposit_event(Event::InitiativeBacked { id, who, backing });
			Ok(())
		}

		/// Put a sufficiently backed initiative to the register.
		///
		/// Permissionless: the threshold is the decision, and making the proposer come back to
		/// collect it would let an initiative that the register already backed die because one
		/// person went quiet.
		#[pezpallet::call_index(54)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::launch_initiative())]
		pub fn launch_initiative(
			origin: OriginFor<T>,
			#[pezpallet::compact] id: u32,
		) -> DispatchResult {
			ensure_signed(origin)?;

			let init = Initiatives::<T>::get(id).ok_or(Error::<T>::NoSuchInitiative)?;
			ensure!(init.backing >= Self::initiative_threshold(), Error::<T>::NotEnoughBacking);

			T::Initiatives::launch(&init.proposer, init.track, init.proposal, init.proposal_len)?;

			// It did what it was taken for.
			T::NativeCurrency::unreserve(&init.proposer, init.deposit.saturated_into());
			// The backers are left for `clear_initiative_backing`. Clearing them here was every
			// backer in one call at a fixed weight -- four hundred thousand at the mature
			// threshold, a block nobody could validate (L-7, 2026-10-21). With the initiative
			// gone they are inert: backing checks the initiative first.
			Initiatives::<T>::remove(id);

			Self::deposit_event(Event::InitiativeLaunched { id, backing: init.backing });
			Ok(())
		}

		/// Close an initiative whose window ran out without the backing.
		///
		/// The deposit is forfeit to the treasury -- not destroyed. Destroying HEZ would pay
		/// the forfeit out to every other holder instead of to the state.
		#[pezpallet::call_index(55)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::close_lapsed_initiative())]
		pub fn close_lapsed_initiative(
			origin: OriginFor<T>,
			#[pezpallet::compact] id: u32,
		) -> DispatchResult {
			ensure_signed(origin)?;

			let init = Initiatives::<T>::get(id).ok_or(Error::<T>::NoSuchInitiative)?;
			ensure!(
				pezframe_system::Pezpallet::<T>::block_number() > init.closes,
				Error::<T>::InitiativeStillOpen
			);
			ensure!(init.backing < Self::initiative_threshold(), Error::<T>::NotEnoughBacking);

			let deposit: <<T as pezpallet::Config>::NativeCurrency as Currency<
				T::AccountId,
			>>::Balance = init.deposit.saturated_into();
			T::NativeCurrency::unreserve(&init.proposer, deposit);
			let (forfeit, _) = T::NativeCurrency::slash(&init.proposer, deposit);
			T::InitiativeSlashTarget::on_unbalanced(forfeit);

			InitiativeCooldownUntil::<T>::insert(
				&init.proposer,
				pezframe_system::Pezpallet::<T>::block_number()
					.saturating_add(T::InitiativeCooldown::get()),
			);

			// The backers are left for `clear_initiative_backing`, as in `launch_initiative`.
			Initiatives::<T>::remove(id);

			Self::deposit_event(Event::InitiativeLapsed { id, backing: init.backing });
			Ok(())
		}

		/// Discard the backing of an initiative that has been launched or has lapsed.
		///
		/// Permissionless and bounded, like `clear_referendum_answers`: at most
		/// `MAX_CLEARED_PER_CALL` entries, charged for what is asked.
		#[pezpallet::call_index(74)]
		#[pezpallet::weight(Pezpallet::<T>::clearing_weight((*limit).min(MAX_CLEARED_PER_CALL)))]
		pub fn clear_initiative_backing(
			origin: OriginFor<T>,
			#[pezpallet::compact] id: u32,
			limit: u32,
		) -> DispatchResult {
			ensure_signed(origin)?;
			ensure!(!Initiatives::<T>::contains_key(id), Error::<T>::InitiativeStillOpen);
			let removed =
				InitiativeBacking::<T>::clear_prefix(id, limit.min(MAX_CLEARED_PER_CALL), None);
			Self::deposit_event(Event::InitiativeBackingCleared { id, removed: removed.unique });
			Ok(())
		}

		/// Answer a state referendum: one citizen, one voice.
		///
		/// Nothing is staked and nothing is locked. The count is of people, so weight cannot be
		/// bought, and a citizen who owns nothing answers as loudly as one who owns everything
		/// -- which is the whole reason state questions are settled here rather than where the
		/// tokens are.
		///
		/// Two conditions, and both are about standing rather than stake: the caller has to be
		/// an approved citizen, and their trust has to be above zero. Trust of zero is technical
		/// death, and the dead do not vote.
		///
		/// Answering the other way while the question is open replaces the earlier answer. That
		/// is not a second vote -- the tally moves by one either way, never by two.
		#[pezpallet::call_index(50)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::answer_referendum())]
		/// Free the first time, and paid after that.
		///
		/// Voting is the act this whole register exists to carry, and charging for it makes the
		/// franchise cost money -- which is the thing §1 says this chain refuses, written into
		/// the one call where it would actually bite. A citizen with no HEZ has a vote they
		/// cannot cast, and "zero stake is zero trust" already means they are the citizens
		/// least likely to have any.
		///
		/// The predicate is narrow on purpose. Free requires that the vote is real, that this
		/// account may cast it, *and* that it has not already cast one: a repeat is paid for,
		/// so a free call cannot be repeated, and a call the body will refuse was never a
		/// vote. It used to skip the middle condition, so anyone could send a refused answer
		/// for nothing, as often as they liked (L-7 Y4, 2026-10-21).
		#[pezpallet::feeless_if(|origin: &OriginFor<T>, poll: &u32, _aye: &bool| -> bool {
			let Ok(who) = pezframe_system::ensure_signed(origin.clone()) else { return false };
			Pezpallet::<T>::ensure_may_vote_in_the_register(&who).is_ok()
				&& T::Polls::as_ongoing(*poll).is_some()
				&& Pezpallet::<T>::referendum_answer_of(*poll, &who).is_none()
		})]
		pub fn answer_referendum(
			origin: OriginFor<T>,
			#[pezpallet::compact] poll: u32,
			aye: bool,
		) -> DispatchResult {
			let who = ensure_signed(origin)?;
			Self::ensure_may_vote_in_the_register(&who)?;

			T::Polls::try_access_poll(poll, |status| {
				let (tally, _class) =
					status.ensure_ongoing().ok_or(Error::<T>::ReferendumNotOngoing)?;

				// The person's answer, under whichever of their keys gave it.
				let previous = Self::referendum_answer_of(poll, &who);
				match previous {
					Some((_, earlier)) if earlier == aye => {
						return Err(Error::<T>::AlreadyAnsweredThatWay.into())
					},
					// Take the earlier answer back out before putting the new one in, or the
					// citizen would be counted on both sides at once.
					Some((_, true)) => tally.ayes = tally.ayes.saturating_sub(1),
					Some((_, false)) => tally.nays = tally.nays.saturating_sub(1),
					None => {},
				}
				if let Some((by, _)) = previous {
					ReferendumVotes::<T>::remove(poll, &by);
				}

				if aye {
					tally.ayes = tally.ayes.saturating_add(1);
				} else {
					tally.nays = tally.nays.saturating_add(1);
				}
				Self::note_governance_activity(&who);
				ReferendumVotes::<T>::insert(poll, &who, aye);
				Ok(())
			})?;

			Self::deposit_event(Event::ReferendumVoteCast { who, poll, aye });
			Ok(())
		}

		/// Discard the answers to a referendum that has finished.
		///
		/// Permissionless, because nothing here belongs to anyone: no deposit is held against
		/// these entries and no one is disadvantaged by their removal. Without it the map only
		/// ever grows, one entry per citizen per question, forever.
		///
		/// `limit` bounds the work so a long-running question can be cleared across several
		/// calls rather than in one block nobody else fits into -- at most
		/// `MAX_CLEARED_PER_CALL`, and the caller pays for what they ask to clear. It used to be
		/// charged a fixed weight whatever the limit, so `limit = u32::MAX` on a large poll was
		/// a block over the proof limit for one fee (L-7, 2026-10-21).
		#[pezpallet::call_index(51)]
		#[pezpallet::weight(Pezpallet::<T>::clearing_weight((*limit).min(MAX_CLEARED_PER_CALL)))]
		pub fn clear_referendum_answers(
			origin: OriginFor<T>,
			#[pezpallet::compact] poll: u32,
			limit: u32,
		) -> DispatchResult {
			ensure_signed(origin)?;
			ensure!(T::Polls::as_ongoing(poll).is_none(), Error::<T>::ReferendumStillOngoing);

			let removed =
				ReferendumVotes::<T>::clear_prefix(poll, limit.min(MAX_CLEARED_PER_CALL), None);
			Self::deposit_event(Event::ReferendumVotesCleared { poll, removed: removed.unique });
			Ok(())
		}

		/// Discard the ballots, endorsements and candidacies of a finished election.
		///
		/// Permissionless and bounded, like `clear_referendum_answers`: at most
		/// `MAX_CLEARED_PER_CALL` entries across the three, charged for what is asked. Nothing
		/// reads them once the count is in -- the winners are in `ElectionResults`, and every
		/// deposit was returned at the count. Without this they stayed for good, one entry per
		/// voter per election (L-7, 2026-10-21).
		#[pezpallet::call_index(75)]
		#[pezpallet::weight(Pezpallet::<T>::clearing_weight((*limit).min(MAX_CLEARED_PER_CALL)))]
		pub fn clear_election_records(
			origin: OriginFor<T>,
			#[pezpallet::compact] election_id: u32,
			limit: u32,
		) -> DispatchResult {
			ensure_signed(origin)?;
			let election =
				ActiveElections::<T>::get(election_id).ok_or(Error::<T>::ElectionNotFound)?;
			ensure!(
				matches!(
					election.status,
					ElectionStatus::Completed
						| ElectionStatus::FailedForTurnout
						| ElectionStatus::Cancelled
				),
				Error::<T>::ElectionNotFinished
			);

			let mut budget = limit.min(MAX_CLEARED_PER_CALL);
			let mut removed = 0u32;
			if budget > 0 {
				let r = ElectionVotes::<T>::clear_prefix(election_id, budget, None);
				budget = budget.saturating_sub(r.loops);
				removed = removed.saturating_add(r.unique);
			}
			if budget > 0 {
				let r = Endorsements::<T>::clear_prefix(election_id, budget, None);
				budget = budget.saturating_sub(r.loops);
				removed = removed.saturating_add(r.unique);
			}
			if budget > 0 {
				let r = ElectionCandidates::<T>::clear_prefix(election_id, budget, None);
				removed = removed.saturating_add(r.unique);
			}

			Self::deposit_event(Event::ElectionRecordsCleared { election_id, removed });
			Ok(())
		}

		/// Discard the votes of a finalized proposal, and then the proposal itself.
		///
		/// Permissionless and bounded, like `clear_election_records`: at most
		/// `MAX_CLEARED_PER_CALL` votes per call, charged for what is asked. Once a proposal is
		/// finalized its outcome is in the `ProposalFinalized` event and, for a budget, in
		/// `ApprovedBudget`; nothing on chain reads its votes again. The proposal's own record
		/// goes in the call that removes its last vote, so a proposal is never left without
		/// the record its remaining votes belong to.
		///
		/// Refused while a presale release still reads the proposal: `execute_presale` and
		/// `cancel_presale` decide by its status, so it stays until the release is settled.
		#[pezpallet::call_index(76)]
		#[pezpallet::weight(
			Pezpallet::<T>::clearing_weight((*limit).min(MAX_CLEARED_PER_CALL))
				.saturating_add(T::DbWeight::get().writes(1))
		)]
		pub fn clear_proposal_records(
			origin: OriginFor<T>,
			#[pezpallet::compact] proposal_id: u32,
			limit: u32,
		) -> DispatchResult {
			ensure_signed(origin)?;
			let proposal =
				ActiveProposals::<T>::get(proposal_id).ok_or(Error::<T>::ProposalNotFound)?;
			ensure!(proposal.status != ProposalStatus::Active, Error::<T>::ProposalNotFinished);
			ensure!(
				!PresaleOfVote::<T>::contains_key(proposal_id),
				Error::<T>::ProposalHeldByPresale
			);

			let r = CollectiveVotes::<T>::clear_prefix(
				proposal_id,
				limit.min(MAX_CLEARED_PER_CALL),
				None,
			);
			let complete = r.maybe_cursor.is_none();
			if complete {
				ActiveProposals::<T>::remove(proposal_id);
			}

			Self::deposit_event(Event::ProposalRecordsCleared {
				proposal_id,
				removed: r.unique,
				complete,
			});
			Ok(())
		}

		/// Endorse a candidacy.
		///
		/// Signed by the endorser, which is the whole point of it. One endorsement per person
		/// per election: endorsing everybody would say nothing, and a nomination threshold
		/// that can be met by one person supporting every candidate is not a threshold.
		///
		/// Only during the candidacy period, so that support is given before campaigning
		/// rather than gathered from people who have already seen the field.
		#[pezpallet::call_index(4)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::endorse_candidate())]
		/// Free the first time, and paid after that -- see `answer_referendum`.
		///
		/// An endorsement is how a citizen with no money takes part in *choosing who stands*,
		/// which is the half of an election that happens before anybody votes. Charging for it
		/// puts the earlier and more consequential half behind the same wall.
		#[pezpallet::feeless_if(|origin: &OriginFor<T>, election_id: &u32, candidate: &T::AccountId| -> bool {
			let Ok(who) = pezframe_system::ensure_signed(origin.clone()) else { return false };
			Pezpallet::<T>::may_endorse(&who, *election_id, candidate).is_ok()
		})]
		pub fn endorse_candidate(
			origin: OriginFor<T>,
			election_id: u32,
			candidate: T::AccountId,
		) -> DispatchResult {
			let endorser = ensure_signed(origin)?;
			Self::may_endorse(&endorser, election_id, &candidate)?;

			Self::note_governance_activity(&endorser);
			Endorsements::<T>::insert(election_id, &endorser, &candidate);
			Self::deposit_event(Event::CandidateEndorsed { election_id, endorser, candidate });
			Ok(())
		}

		/// Appoint one of the President's five seats on the court. His call alone.
		///
		/// The court is eleven: the house elects six, the President appoints five. That split
		/// *is* the separation -- each half is chosen by a body the other does not control, and
		/// neither can seat a majority. Putting a parliamentary confirmation on top of the
		/// President's five was tried and reverted: it would have let the house reach all
		/// eleven seats while its own six stayed beyond the President's reach, which is not a
		/// stronger separation but a one-sided one. The American analogy does not carry here,
		/// because there the Senate elects no justices at all.
		///
		/// Unlike the elected six, the appointee has to be qualified -- see
		/// `qualifies_for_an_appointed_seat`. There is no matching dismissal call, and that is
		/// the point: a court the President can empty is not a check on the President. A seat
		/// ends when its seventeen years run out, when the Diwan itself removes the holder, or
		/// when the holder stops being a citizen.
		#[pezpallet::call_index(35)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::appoint_diwan_member())]
		pub fn appoint_diwan_member(origin: OriginFor<T>, who: T::AccountId) -> DispatchResult {
			Self::ensure_root_or_serok(origin)?;
			Self::a_court_seat_is_open_for(&who)?;

			let president = pezpallet_tiki::Pezpallet::<T>::current_holder(&Tiki::Serok)
				.unwrap_or_else(|| who.clone());
			let mut bench = DiwanMembers::<T>::get();
			let now = pezframe_system::Pezpallet::<T>::block_number();
			let term_end = now.saturating_add(T::CourtTermLength::get());

			bench
				.try_push(DiwanMember {
					account: who.clone(),
					appointed_at: now,
					term_ends_at: term_end,
					appointed_by: AppointmentAuthority::President(president.clone()),
				})
				.map_err(|_| Error::<T>::DiwanFull)?;
			DiwanMembers::<T>::put(bench);
			Self::publish_the_bench();

			Self::seat_on_the_bench(&who, term_end.saturating_add(Self::election_cycle_length()))?;

			Self::deposit_event(Event::DiwanMemberAppointed {
				member: who,
				appointed_by: AppointmentAuthority::President(president),
			});
			Ok(())
		}

		/// Seat the founding parliament, before the first election has been held.
		///
		/// A state cannot legislate itself into existence: the house that passes the first
		/// budget has to be there before there is anyone to elect it. So the President seats
		/// it, once, and only while no house sits.
		///
		/// It is interim, and what ends it is the register rather than a calendar. The seats
		/// carry no term, and seating the house starts no clock: the first parliamentary
		/// election opens the day the register reaches `FoundingPeriodThreshold` citizens (see
		/// `end_founding_period`), and until then this house sits. When that election is
		/// counted these members are replaced wholesale, through the same queue. It used to
		/// carry half an institutional term instead, which would have put the first vote two
		/// years in whatever the roll's size -- a house of two hundred and one chosen by a few
		/// thousand voters.
		///
		/// Only during the founding period. Once it is over, a house comes from an election
		/// and from nothing else, even an empty one -- `schedule_due_elections` opens the vote
		/// for that.
		///
		/// No minimum size is imposed. `get_voting_threshold` counts against `ParliamentSize`
		/// -- the constant, not the number of people sitting -- so a founding house of twenty
		/// cannot pass anything a house of two hundred and one could not. The arithmetic
		/// already gates this; a second gate here would only repeat it.
		///
		/// Root is accepted as well as the Serok, but mind where that Root has to come from.
		/// On a People chain the register is closed to `Transact`, so it is the Root track of
		/// that chain's own referenda and never the relay's sudo. On the founding day the roll
		/// is far too small for a referendum, which is why this call is the Serok's in
		/// practice: genesis seats the holder of `Tiki::Serok`, and that holder signs this.
		///
		/// Charged by the length of the list it is given. Every name is written into the house,
		/// queued for seating and relayed to the collective, and the list is not checked against
		/// the house's size until after it has been decoded -- so a fixed fee would price two
		/// hundred and one names, or ten thousand, the same as one.
		#[pezpallet::call_index(34)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::seat_founding_parliament(
			members.len() as u32
		))]
		pub fn seat_founding_parliament(
			origin: OriginFor<T>,
			members: Vec<T::AccountId>,
		) -> DispatchResult {
			Self::ensure_root_or_serok(origin)?;
			ensure!(!FoundingPeriodEnded::<T>::get(), Error::<T>::FoundingPeriodOver);
			ensure!(ParliamentMembers::<T>::get().is_empty(), Error::<T>::ParliamentAlreadySeated);
			ensure!(!members.is_empty(), Error::<T>::ParliamentFull);

			let current_block = pezframe_system::Pezpallet::<T>::block_number();
			// No term: the founding house sits until the elected one replaces it. The field
			// is informational -- nothing reads a member's term to decide anything -- and the
			// largest block number says "not by the clock" in the only way the type allows.
			let term_end = BlockNumberFor::<T>::max_value();

			let seated: BoundedVec<_, T::ParliamentSize> = members
				.iter()
				.map(|who| ParliamentMember {
					account: who.clone(),
					elected_at: current_block,
					term_ends_at: term_end,
					votes_participated: 0,
					total_votes_eligible: 0,
					participation_rate: 100,
					committees: Default::default(),
				})
				.collect::<Vec<_>>()
				.try_into()
				.map_err(|_| Error::<T>::ParliamentFull)?;

			ParliamentMembers::<T>::put(seated);
			T::HouseRoster::set_members(members.clone());
			Self::queue_seat_handover(&[], &members, None)?;

			Self::deposit_event(Event::FoundingParliamentSeated { members });
			Ok(())
		}

		/// Nominate the Prime Minister.
		///
		/// The President names the head of government and the House seats him. The comment
		/// that used to stand here said this was the President's call alone, on the grounds
		/// that what limits him is the budget rather than the appointment. That is a check on
		/// what the office can spend, not on who holds it, and a head of government nobody
		/// else agreed to is an executive appointing his own second executive.
		///
		/// Root is accepted for as long as sudo exists. When it goes, this reads as Serok
		/// alone, and the line below is the only thing that has to change.
		#[pezpallet::call_index(30)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::appoint_prime_minister())]
		pub fn appoint_prime_minister(origin: OriginFor<T>, who: T::AccountId) -> DispatchResult {
			Self::ensure_root_or_serok(origin)?;
			PendingPrimeMinister::<T>::put(who.clone());
			Self::deposit_event(Event::PrimeMinisterNominated { nominee: who });
			Ok(())
		}

		/// Confirm the President's nominee for Prime Minister, and seat him.
		#[pezpallet::call_index(38)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::confirm_prime_minister())]
		pub fn confirm_prime_minister(origin: OriginFor<T>) -> DispatchResult {
			T::ConfirmationOrigin::ensure_origin(origin)?;

			let who = PendingPrimeMinister::<T>::take().ok_or(Error::<T>::NoNomineeStanding)?;
			Self::appoint_to_unique_office(&who, Tiki::SerokWeziran)?;
			Self::deposit_event(Event::PrimeMinisterAppointed { who });
			Ok(())
		}

		/// Refuse the President's nominee for Prime Minister.
		///
		/// Saying no out loud, rather than by never saying yes. A nomination left standing
		/// forever is a refusal the record cannot see.
		#[pezpallet::call_index(39)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::reject_prime_minister())]
		pub fn reject_prime_minister(origin: OriginFor<T>) -> DispatchResult {
			T::ConfirmationOrigin::ensure_origin(origin)?;

			let who = PendingPrimeMinister::<T>::take().ok_or(Error::<T>::NoNomineeStanding)?;
			Self::deposit_event(Event::PrimeMinisterRejected { nominee: who });
			Ok(())
		}

		/// Dismiss the Prime Minister, leaving the office empty.
		///
		/// The cabinet he appointed is left standing. Emptying it here would mean a single
		/// call could unseat the whole government, and the offices that keep the state running
		/// -- the finance minister above all -- would go dark at the moment there is nobody to
		/// refill them.
		#[pezpallet::call_index(31)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::dismiss_prime_minister())]
		pub fn dismiss_prime_minister(origin: OriginFor<T>) -> DispatchResult {
			Self::ensure_root_or_serok(origin)?;
			Self::vacate_unique_tiki(Tiki::SerokWeziran)?;
			Self::deposit_event(Event::PrimeMinisterDismissed);
			Ok(())
		}

		/// Appoint a minister. The Prime Minister's call.
		#[pezpallet::call_index(32)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::appoint_minister())]
		pub fn appoint_minister(
			origin: OriginFor<T>,
			who: T::AccountId,
			tiki: Tiki,
		) -> DispatchResult {
			Self::ensure_prime_minister(origin)?;
			ensure!(Self::is_cabinet_tiki(&tiki), Error::<T>::NotACabinetPost);

			if pezpallet_tiki::Pezpallet::<T>::is_unique_role(&tiki) {
				Self::appoint_to_unique_office(&who, tiki)?;
			} else {
				pezpallet_tiki::Pezpallet::<T>::internal_grant_role(&who, tiki)?;
			}

			Self::deposit_event(Event::MinisterAppointed { who, tiki });
			Ok(())
		}

		/// Dismiss a minister. The Prime Minister's call.
		///
		/// Takes the account as well as the post because `Wezir` can be held by several
		/// people at once; naming only the post would be ambiguous for exactly the ministries
		/// the generic tiki exists to cover.
		#[pezpallet::call_index(33)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::dismiss_minister())]
		pub fn dismiss_minister(
			origin: OriginFor<T>,
			who: T::AccountId,
			tiki: Tiki,
		) -> DispatchResult {
			Self::ensure_prime_minister(origin)?;
			ensure!(Self::is_cabinet_tiki(&tiki), Error::<T>::NotACabinetPost);
			pezpallet_tiki::Pezpallet::<T>::internal_revoke_role(&who, tiki)?;
			Self::deposit_event(Event::MinisterDismissed { who, tiki });
			Ok(())
		}

		/// Initiates a new election
		#[pezpallet::call_index(0)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::initiate_election())]
		pub fn initiate_election(
			origin: OriginFor<T>,
			election_type: ElectionType,
			districts: Option<Vec<ElectoralDistrict>>,
			initial_candidates: Option<BoundedVec<T::AccountId, ConstU32<2>>>,
		) -> DispatchResult {
			ensure_root(origin)?;

			let election_id = NextElectionId::<T>::get();
			NextElectionId::<T>::put(election_id.saturating_add(1));

			let current_block = <pezframe_system::Pezpallet<T>>::block_number();

			let candidacy_deadline;
			let campaign_start;
			let voting_start;
			let voting_end;
			let initial_status;
			let candidates_list;

			if let Some(runoff_candidates) = initial_candidates {
				ensure!(
					election_type == ElectionType::Presidential,
					Error::<T>::InvalidElectionType
				);
				ensure!(runoff_candidates.len() == 2, Error::<T>::InvalidInitialCandidates);

				candidacy_deadline = current_block;
				campaign_start = current_block;
				let runoff_campaign_period = T::CampaignPeriod::get() / 3u32.into();
				let campaign_end = campaign_start + runoff_campaign_period;
				voting_start = campaign_end;
				voting_end = voting_start + T::ElectionPeriod::get();
				initial_status = ElectionStatus::CampaignPeriod;
				candidates_list = BoundedVec::try_from(runoff_candidates.to_vec())
					.map_err(|_| Error::<T>::TooManyCandidates)?;

				for candidate in runoff_candidates.iter() {
					let candidate_info = CandidateInfo {
						account: candidate.clone(),
						district_id: None,
						registered_at: current_block,
						endorsement_count: 0,
						vote_count: 0,
						deposit_paid: 0,
						campaign_data: Default::default(),
					};
					ElectionCandidates::<T>::insert(election_id, candidate, candidate_info);
				}
			} else {
				candidacy_deadline = current_block + T::CandidacyPeriod::get();
				campaign_start = candidacy_deadline;
				let campaign_end = campaign_start + T::CampaignPeriod::get();
				voting_start = campaign_end;
				voting_end = voting_start + T::ElectionPeriod::get();
				initial_status = ElectionStatus::CandidacyPeriod;
				candidates_list = Default::default();
			}

			let districts_bounded: BoundedVec<ElectoralDistrict, ConstU32<50>> = districts
				.unwrap_or_default()
				.try_into()
				.map_err(|_| Error::<T>::InvalidDistrict)?;

			let election_info = ElectionInfo {
				election_id,
				election_type,
				start_block: current_block,
				candidacy_deadline,
				campaign_start,
				voting_start,
				end_block: voting_end,
				candidates: candidates_list,
				total_votes: 0,
				status: initial_status,
				districts: districts_bounded,
				minimum_turnout: Self::get_minimum_turnout(&election_type),
			};

			ActiveElections::<T>::insert(election_id, election_info);
			// One election per office at a time. A runoff replaces the round it follows.
			OpenElection::<T>::insert(election_type, election_id);

			Self::deposit_event(Event::ElectionStarted {
				election_id,
				election_type,
				start_block: current_block,
				end_block: voting_end,
			});

			Ok(())
		}

		/// Register as election candidate
		#[pezpallet::call_index(1)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::register_candidate())]
		pub fn register_candidate(
			origin: OriginFor<T>,
			election_id: u32,
			district_id: Option<u32>,
			endorsers: Vec<T::AccountId>,
		) -> DispatchResult {
			let candidate = ensure_signed(origin)?;

			// H7 fix: Validate endorsers count early, before any storage reads,
			// to prevent large Vecs from consuming excessive weight.
			ensure!(endorsers.len() as u32 <= T::MaxEndorsers::get(), Error::<T>::TooManyEndorsers);

			let mut election =
				ActiveElections::<T>::get(election_id).ok_or(Error::<T>::ElectionNotFound)?;

			let current_block = pezframe_system::Pezpallet::<T>::block_number();
			ensure!(
				current_block <= election.candidacy_deadline,
				Error::<T>::CandidacyPeriodExpired
			);

			// KYC check is always active (bypass only in unit tests and benchmarks)
			#[cfg(not(any(test, feature = "runtime-benchmarks")))]
			{
				ensure!(
					<pezpallet_identity_kyc::Pezpallet<T> as KycStatus<T::AccountId>>::get_kyc_status(
						&candidate
					) == KycLevel::Approved,
					Error::<T>::NotACitizen
				);
			}

			#[cfg(not(feature = "runtime-benchmarks"))]
			{
				let trust_score = T::TrustScoreSource::trust_score_of(&candidate);
				let required_score = Self::get_required_trust_score(&election.election_type);
				ensure!(trust_score >= required_score, Error::<T>::InsufficientTrustScore);
			}

			#[cfg(not(feature = "runtime-benchmarks"))]
			{
				// The required role has to be the one that is checked. This used to discard
				// it -- `_required_tiki` -- and ask instead whether the candidate's total
				// tiki score was above zero, which is true of every citizen, because
				// citizenship itself is worth ten points. So the Speaker's election, which
				// exists to be contested among sitting members of Parliament, was open to
				// anybody in the country.
				if let Some(required_tiki) = Self::get_required_tiki(&election.election_type) {
					ensure!(
						pezpallet_tiki::Pezpallet::<T>::has_tiki(&candidate, &required_tiki),
						Error::<T>::MissingRequiredTiki
					);
				}
			}

			// A judge the President appointed does not stand for one of the house's seats.
			// Winning would put the same account on the bench twice: the collective counts
			// people and would have ten while the roll counts eleven seats filled, and when
			// the elected half next turned over both entries would go, the appointed seat
			// with them. A judge the house elected may stand again; that is re-election.
			if election.election_type == ElectionType::ConstitutionalCourt {
				ensure!(!Self::holds_an_appointed_seat(&candidate), Error::<T>::AlreadyOnTheBench);
			}

			// Terms served in a row, if the country has set a limit. An office that can be
			// won indefinitely stops being an office and becomes a possession.
			let limit = T::MaxConsecutiveTerms::get();
			if limit > 0 {
				ensure!(
					ConsecutiveTerms::<T>::get(election.election_type, &candidate) < limit,
					Error::<T>::TermLimitReached
				);
			}

			// Each endorser once, and never the candidate. The count was taken of the list as
			// given, and each name was checked only for having endorsed this candidate -- so one
			// endorsement written a thousand times met the threshold, and a candidate could be
			// their own endorser. A faction of a few hundred could take every candidate slot of
			// an election that is meant to need tens of thousands of endorsers (L-7, 2026-10-21).
			let mut distinct = endorsers.clone();
			distinct.sort();
			distinct.dedup();
			ensure!(distinct.len() == endorsers.len(), Error::<T>::EndorserNamedTwice);
			ensure!(!endorsers.contains(&candidate), Error::<T>::CannotEndorseSelf);

			let required_endorsements = Self::get_required_endorsements(&election.election_type);
			ensure!(
				endorsers.len() as u32 >= required_endorsements,
				Error::<T>::InsufficientEndorsements
			);

			// Every name on the list has to have said so itself, on-chain, for this
			// candidate. Deliberately not behind the test bypass the other checks use: the
			// thing this replaced was a check that did not check, and a fix that only runs
			// outside the tests is the same mistake wearing a different hat.
			for endorser in &endorsers {
				ensure!(
					Endorsements::<T>::get(election_id, endorser).as_ref() == Some(&candidate),
					Error::<T>::EndorsementNotGiven
				);
			}

			#[cfg(not(any(test, feature = "runtime-benchmarks")))]
			{
				for endorser in &endorsers {
					let endorser_trust = T::TrustScoreSource::trust_score_of(endorser);
					ensure!(endorser_trust >= 40u128, Error::<T>::InsufficientTrustScore);
				}
			}

			ensure!(
				!ElectionCandidates::<T>::contains_key(election_id, &candidate),
				Error::<T>::AlreadyCandidate
			);

			// H6 fix: Actually reserve the candidacy deposit from the candidate's balance.
			// Skip in benchmarks where accounts may not be funded.
			#[cfg(not(feature = "runtime-benchmarks"))]
			{
				let deposit_amount: <<T as Config>::NativeCurrency as Currency<
					T::AccountId,
				>>::Balance = T::CandidacyDeposit::get().saturated_into();
				T::NativeCurrency::reserve(&candidate, deposit_amount)
					.map_err(|_| Error::<T>::InsufficientDeposit)?;
			}

			let candidate_info = CandidateInfo {
				account: candidate.clone(),
				district_id,
				registered_at: current_block,
				endorsement_count: endorsers.len() as u32,
				vote_count: 0,
				deposit_paid: T::CandidacyDeposit::get(),
				campaign_data: Default::default(),
			};

			ElectionCandidates::<T>::insert(election_id, &candidate, candidate_info);
			election
				.candidates
				.try_push(candidate.clone())
				.map_err(|_| Error::<T>::ParliamentFull)?;
			ActiveElections::<T>::insert(election_id, election);

			Self::deposit_event(Event::CandidateRegistered {
				election_id,
				candidate,
				deposit_paid: T::CandidacyDeposit::get(),
			});

			Ok(())
		}

		/// Cast vote
		#[pezpallet::call_index(2)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::cast_vote())]
		/// Free the first time, and paid after that.
		///
		/// Voting is the act this whole register exists to carry, and charging for it makes the
		/// franchise cost money -- which is the thing §1 says this chain refuses, written into
		/// the one call where it would actually bite. A citizen with no HEZ has a vote they
		/// cannot cast, and "zero stake is zero trust" already means they are the citizens
		/// least likely to have any.
		///
		/// The predicate is narrow on purpose: it asks everything the body asks, through the
		/// same `ballot_for`. A repeat is refused, so it is not free, and a ballot the body
		/// will refuse was never a vote. It used to ask only that the election existed and
		/// that this account had not voted, so a ballot certain to be refused went through
		/// for nothing, as often as its sender liked (L-7 Y4, 2026-10-21).
		#[pezpallet::feeless_if(|origin: &OriginFor<T>, election_id: &u32, candidates: &Vec<T::AccountId>, _district_id: &Option<u32>| -> bool {
			let Ok(who) = pezframe_system::ensure_signed(origin.clone()) else { return false };
			Pezpallet::<T>::ballot_for(&who, *election_id, candidates.clone()).is_ok()
		})]
		pub fn cast_vote(
			origin: OriginFor<T>,
			election_id: u32,
			candidates: Vec<T::AccountId>,
			district_id: Option<u32>,
		) -> DispatchResult {
			let voter = ensure_signed(origin)?;
			let (candidates, mut election) = Self::ballot_for(&voter, election_id, candidates)?;
			let current_block = pezframe_system::Pezpallet::<T>::block_number();

			let vote_weight = Self::calculate_vote_weight(&voter, &election.election_type);

			let vote_info = ElectionVoteInfo {
				voter: voter.clone(),
				candidates: candidates.clone(),
				vote_block: current_block,
				vote_weight,
				vote_type: VoteType::Citizen,
				district_id,
			};

			Self::note_governance_activity(&voter);
			ElectionVotes::<T>::insert(election_id, &voter, vote_info);

			for candidate in &candidates {
				ElectionCandidates::<T>::mutate(election_id, candidate, |info| {
					if let Some(candidate_info) = info {
						candidate_info.vote_count =
							candidate_info.vote_count.saturating_add(vote_weight);
					}
				});
			}

			election.total_votes = election.total_votes.saturating_add(vote_weight);
			ActiveElections::<T>::insert(election_id, election);

			Self::deposit_event(Event::VoteCast {
				election_id,
				voter,
				candidates: candidates.into_inner(),
				district_id,
			});

			Ok(())
		}

		/// Finalizes election and determines winners
		///
		/// Charged for a full ballot and refunded down to the one it counted. The fee has to
		/// be known before dispatch and the candidate list is only readable after, so the
		/// ceiling is what a caller pays up front -- five hundred candidates, the bound the
		/// type enforces. Returning the actual weight is what keeps a three-candidate election
		/// from paying for four hundred and ninety-seven it never read.
		#[pezpallet::call_index(3)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::finalize_election(
			MAX_ELECTION_CANDIDATES
		))]
		pub fn finalize_election(
			origin: OriginFor<T>,
			election_id: u32,
		) -> DispatchResultWithPostInfo {
			// Permissionless. Counting decides nothing: the votes are cast, the rules were
			// fixed when the election opened, and the result is whatever the arithmetic says.
			// Requiring root here meant the count -- not just the calling of an election, the
			// *count* -- waited on an outside key.
			ensure_signed(origin)?;

			let mut election =
				ActiveElections::<T>::get(election_id).ok_or(Error::<T>::ElectionNotFound)?;
			// What the count will actually walk.
			let counted = election.candidates.len() as u32;

			let current_block = pezframe_system::Pezpallet::<T>::block_number();
			ensure!(current_block > election.end_block, Error::<T>::ElectionNotActive);

			// Counted once, whatever the count said. A turnout failure is an ending too, and it
			// used to be countable again: the second count found `FailedAttempts` already at one,
			// skipped the quorum the first had just failed, and seated whoever led -- a President
			// on one vote -- while refunding every deposit a second time out of whatever else
			// the candidates had reserved (L-7, 2026-10-21).
			ensure!(
				!matches!(
					election.status,
					ElectionStatus::Completed
						| ElectionStatus::FailedForTurnout
						| ElectionStatus::Cancelled
				),
				Error::<T>::ElectionAlreadyFinalized
			);

			let outcome = match Self::calculate_election_winners(election_id, &election) {
				Ok(outcome) => outcome,
				// An election the country did not turn out for used to stay `Active` for
				// ever: the error left the record untouched, so it could never be counted
				// again and nothing would open a replacement. The office simply stopped
				// existing. A failed election has to end in a definite state.
				Err(Error::<T>::QuorumNotMet) => {
					election.status = ElectionStatus::FailedForTurnout;
					ActiveElections::<T>::insert(election_id, election.clone());
					OpenElection::<T>::remove(election.election_type);
					FailedAttempts::<T>::mutate(election.election_type, |n| {
						*n = n.saturating_add(1)
					});
					Self::return_candidacy_deposits(election_id, &election);
					Self::deposit_event(Event::ElectionFailedForTurnout {
						election_id,
						election_type: election.election_type,
					});
					return Ok(
						Some(<T as pezpallet::Config>::WeightInfo::finalize_election(0)).into()
					);
				},
				Err(e) => return Err(e.into()),
			};

			match outcome {
				ElectionOutcome::Winners(winners) => {
					Self::assign_election_winners(&election.election_type, &winners)?;

					let electorate = Self::electorate_of(&election.election_type);
					let turnout_percentage = if electorate > 0 {
						((election.total_votes as u64).saturating_mul(100) / electorate as u64)
							.min(100) as u8
					} else {
						0
					};

					let result = ElectionResult {
						election_id,
						winners: winners.clone(),
						total_votes: election.total_votes,
						turnout_percentage,
						finalized_at: current_block,
					};

					ElectionResults::<T>::insert(election_id, result);
					election.status = ElectionStatus::Completed;
					ActiveElections::<T>::insert(election_id, election.clone());
					OpenElection::<T>::remove(election.election_type);
					FailedAttempts::<T>::remove(election.election_type);
					Self::return_candidacy_deposits(election_id, &election);

					Self::deposit_event(Event::ElectionFinalized {
						election_id,
						winners: winners.into_inner(),
						total_votes: election.total_votes,
						turnout_percentage,
					});
				},
				ElectionOutcome::RunoffRequired(candidates) => {
					Self::initiate_election(
						pezframe_system::RawOrigin::Root.into(),
						ElectionType::Presidential,
						None,
						Some(candidates),
					)?;

					election.status = ElectionStatus::Completed;
					// The first round is over like any other, so its deposits come back. This
					// arm used to return none, and every first-round candidate's deposit stayed
					// reserved for good (L-7, 2026-10-21).
					Self::return_candidacy_deposits(election_id, &election);
					ActiveElections::<T>::insert(election_id, election);
				},
			}

			Ok(Some(<T as pezpallet::Config>::WeightInfo::finalize_election(counted)).into())
		}

		#[pezpallet::call_index(10)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::nominate_official())]
		#[pezpallet::feeless_if(|origin: &OriginFor<T>, nominee: &T::AccountId, role: &OfficialRole, _justification: &BoundedVec<u8, ConstU32<1000>>| -> bool {
            // Fee exemption must mirror the in-body authorization check exactly
            // (Serok or a Minister) -- NOT the broader is_governance_member set,
            // otherwise unauthorized governance-adjacent accounts (Parliament/Diwan
            // members) could spam this call for free and always fail authorization.
            //
            // And it is the office's work that is free, not the attempt: a nomination that
            // is about to be refused for its nominee, for being a repeat or for the
            // nominator's open count pays like any other call that fails.
            match ensure_signed(origin.clone()) {
                Ok(who) => {
                    (Pezpallet::<T>::is_serok(&who) || Pezpallet::<T>::is_minister(&who))
                        && Pezpallet::<T>::nomination_is_admissible(&who, nominee, role)
                },
                Err(_) => false,
            }
        })]
		pub fn nominate_official(
			origin: OriginFor<T>,
			nominee: T::AccountId,
			role: OfficialRole,
			justification: BoundedVec<u8, ConstU32<1000>>,
		) -> DispatchResult {
			let nominator = ensure_signed(origin)?;

			// Verify nominator is authorized (must be a minister or Serok)
			// For simplicity, we'll require Serok or any minister can nominate
			let is_serok = pezpallet_tiki::Pezpallet::<T>::current_holder(&Tiki::Serok)
				== Some(nominator.clone());
			let is_minister = Self::is_minister(&nominator);

			ensure!(is_serok || is_minister, Error::<T>::NotAuthorizedToNominate);

			// An appointment has two parties and nobody is both of them. Without this the
			// President -- who may nominate and, below, approve -- appoints himself to any
			// office in the civil service in two calls of his own.
			ensure!(nominator != nominee, Error::<T>::CannotNominateSelf);
			// Rewsenbîr is a title the education system confers. Appointing one is the
			// bootstrap for the years before it has graduated anybody, so it is the education
			// minister who proposes the name -- not any minister, and not the President, who
			// approves it below and so would otherwise be both parties.
			if role == OfficialRole::Rewsenbîr {
				ensure!(
					pezpallet_tiki::Pezpallet::<T>::has_tiki(&nominator, &Tiki::WezireBelaw),
					Error::<T>::OnlyTheEducationMinisterNominatesRewsenbir
				);
				ensure!(
					AppointedRewsenbirCount::<T>::get() < T::MaxAppointedRewsenbir::get(),
					Error::<T>::AppointedRewsenbirLimitReached
				);
			}

			// A filled office is not refused. Nominating a successor is how an appointee is
			// replaced: when the appointment completes, the office moves and the one it is
			// taken from retires (`seat_appointed_official`) -- except an office held during
			// good behaviour, which only the court empties. A successor there would be a
			// removal by another name.
			ensure!(
				!Self::held_during_good_behaviour(&Self::tiki_for_role(&role)),
				Error::<T>::OfficeHeldDuringGoodBehaviour
			);

			// An office is held by a citizen. Without this a nomination could name any
			// account at all, and each one is a record the state then carries.
			#[cfg(not(feature = "runtime-benchmarks"))]
			ensure!(
				pezpallet_tiki::Pezpallet::<T>::citizen_nft(&nominee).is_some(),
				Error::<T>::NotACitizen
			);

			// Check if this specific nominee already has a pending nomination for this role
			ensure!(
				!PendingNominations::<T>::contains_key(role, &nominee),
				Error::<T>::RoleAlreadyFilled
			);

			OpenNominationsOf::<T>::try_mutate(&nominator, |n| -> DispatchResult {
				ensure!(
					*n < MAX_OPEN_NOMINATIONS_PER_NOMINATOR,
					Error::<T>::TooManyOpenNominations
				);
				*n = n.saturating_add(1);
				Ok(())
			})?;

			// Create new appointment process
			let process_id = NextAppointmentId::<T>::get();
			NextAppointmentId::<T>::mutate(|id| *id = id.saturating_add(1));

			let current_block = pezframe_system::Pezpallet::<T>::block_number();
			let deadline = current_block + T::NominationPeriod::get();

			// Create nomination info
			let nomination = NominationInfo {
				nominator: nominator.clone(),
				nominee: nominee.clone(),
				nominated_at: current_block,
				approved: false,
				approver: None,
				approved_at: None,
				status: NominationStatus::Pending,
			};

			// Store nomination
			PendingNominations::<T>::insert(role, &nominee, nomination);

			// Create appointment process
			let documents: BoundedVec<BoundedVec<u8, ConstU32<1000>>, ConstU32<10>> =
				vec![justification].try_into().map_err(|_| Error::<T>::CalculationOverflow)?;

			let appointment_process = AppointmentProcess {
				process_id,
				position: role,
				nominating_minister: nominator.clone(),
				nominee: nominee.clone(),
				initiated_at: current_block,
				deadline,
				// Who confirms depends on the office, and the office says so. `OfficialRole`
				// has carried `requires_parliament_approval` since it was written and nothing
				// ever asked it: every appointment went to the President, including the ones
				// the type says a parliament must confirm.
				//
				// This is the shape of a presidential system. The executive proposes and
				// another body disposes, and which offices need the second body is drawn by
				// law rather than by the executive -- the same line the American constitution
				// draws between principal and inferior officers. `confirmation_is_required`
				// asks the legislature's list first and the founding one only where the
				// legislature has not spoken.
				//
				// An office that adds to its holder's standing needs both parties, the
				// President and the house (Serok, 2026-10-21). When a minister names, the
				// President has not yet said yes, so it goes to him first and he sends it on
				// (`approve_appointment`); when he names it himself, that is his yes.
				status: if !Self::confirmation_is_required(&role) {
					AppointmentStatus::WaitingPresidentialApproval
				} else if is_serok || !Self::counts_toward_standing(&role) {
					AppointmentStatus::WaitingParliamentaryApproval
				} else {
					AppointmentStatus::WaitingPresidentialApproval
				},
				documents,
				confirmed_by: None,
				confirmed_at: None,
			};

			AppointmentProcesses::<T>::insert(process_id, appointment_process);

			Self::deposit_event(Event::OfficialNominated { process_id, nominator, nominee, role });

			Ok(())
		}

		#[pezpallet::call_index(11)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::approve_appointment())]
		#[pezpallet::feeless_if(|origin: &OriginFor<T>, _process_id: &u32| -> bool {
            // Serok (President) is exempt from fees when approving appointments
            match ensure_signed(origin.clone()) {
                Ok(who) => Pezpallet::<T>::is_serok(&who),
                Err(_) => false,
            }
        })]
		pub fn approve_appointment(origin: OriginFor<T>, process_id: u32) -> DispatchResult {
			let approver = ensure_signed(origin)?;

			// Verify approver is authorized (typically Serok)
			let is_serok = pezpallet_tiki::Pezpallet::<T>::current_holder(&Tiki::Serok)
				== Some(approver.clone());
			ensure!(is_serok, Error::<T>::NotAuthorizedToApprove);

			// Get appointment process
			let mut process = AppointmentProcesses::<T>::get(process_id)
				.ok_or(Error::<T>::AppointmentProcessNotFound)?;

			// Check status
			ensure!(
				process.status == AppointmentStatus::WaitingPresidentialApproval,
				Error::<T>::AppointmentAlreadyProcessed
			);

			// A President who also held the education portfolio would otherwise propose and
			// approve the same title alone.
			if process.position == OfficialRole::Rewsenbîr {
				ensure!(
					approver != process.nominating_minister,
					Error::<T>::CannotApproveOwnNomination
				);
			}

			let tiki = Self::tiki_for_role(&process.position);

			// Get nomination
			let mut nomination = PendingNominations::<T>::get(process.position, &process.nominee)
				.ok_or(Error::<T>::NominationNotFound)?;

			let current_block = pezframe_system::Pezpallet::<T>::block_number();

			// An office that carries standing is the President's yes and then the house's.
			// His yes sends it on; it seats nobody. Decided by the office, which the
			// legislature cannot move, so an appointment in flight keeps the rule it began
			// under.
			if Self::counts_toward_standing(&process.position) {
				nomination.approver = Some(approver.clone());
				process.status = AppointmentStatus::WaitingParliamentaryApproval;
				PendingNominations::<T>::insert(process.position, &process.nominee, nomination);
				AppointmentProcesses::<T>::insert(process_id, process.clone());
				Self::deposit_event(Event::AppointmentSentToParliament {
					process_id,
					approver,
					nominee: process.nominee,
					role: process.position,
				});
				return Ok(());
			}

			// Update process status
			process.status = AppointmentStatus::Approved;
			process.confirmed_by = Some(ConfirmedBy::Appointer(approver.clone()));
			process.confirmed_at = Some(current_block);

			// The appointment is the record from here; the nomination is no longer pending.
			Self::nomination_is_settled(&process);
			AppointmentProcesses::<T>::insert(process_id, process.clone());
			Self::count_an_appointed_rewsenbir(&process.position)?;

			// Seat them in the register everything else reads. Writing only to a map of
			// this pallet's own left an appointed official holding no tiki at all: every
			// authority check in the state asks the register, and the register had never
			// heard of them.
			Self::seat_appointed_official(&process.nominee, tiki)?;

			Self::deposit_event(Event::AppointmentApproved {
				process_id,
				approver,
				appointee: process.nominee,
				role: process.position,
			});

			Ok(())
		}

		/// Confirm an appointment the executive proposed.
		///
		/// Takes a process number and nothing else, and that is the design rather than an
		/// economy. A confirming body that could name an account would be choosing the
		/// officeholder, which is a parliamentary system; here it answers yes or no to a name
		/// it did not pick. In the American arrangement this repository borrows the shape from,
		/// the Senate has never been able to nominate -- roughly nine cabinet nominees have
		/// ever been rejected outright, and the check works anyway, because a President does
		/// not send a name that will be refused.
		#[pezpallet::call_index(12)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::confirm_appointment())]
		pub fn confirm_appointment(origin: OriginFor<T>, process_id: u32) -> DispatchResult {
			T::ConfirmationOrigin::ensure_origin(origin)?;

			let mut process = AppointmentProcesses::<T>::get(process_id)
				.ok_or(Error::<T>::AppointmentProcessNotFound)?;
			ensure!(
				process.status == AppointmentStatus::WaitingParliamentaryApproval,
				Error::<T>::AppointmentAlreadyProcessed
			);

			let tiki = Self::tiki_for_role(&process.position);

			ensure!(
				PendingNominations::<T>::contains_key(process.position, &process.nominee),
				Error::<T>::NominationNotFound
			);
			process.status = AppointmentStatus::Approved;
			process.confirmed_by = Some(ConfirmedBy::Parliament);
			process.confirmed_at = Some(pezframe_system::Pezpallet::<T>::block_number());

			// The appointment is the record from here; the nomination is no longer pending.
			Self::nomination_is_settled(&process);
			AppointmentProcesses::<T>::insert(process_id, process.clone());
			Self::count_an_appointed_rewsenbir(&process.position)?;
			Self::seat_appointed_official(&process.nominee, tiki)?;

			Self::deposit_event(Event::AppointmentConfirmedByParliament {
				process_id,
				appointee: process.nominee,
				role: process.position,
			});

			Ok(())
		}

		/// Close a nomination that seated nobody, and remove what it left behind.
		///
		/// A name put forward and never approved stayed in the state for good: there was a
		/// deadline on the record and nothing that read it. Whoever put the name forward may
		/// withdraw it, and the President may turn it down, at any time. One the President
		/// has not answered by its deadline anybody may clear. One that has gone to the house
		/// is not a stranger's to clear, whatever the date: the house's vote runs as long as
		/// the deadline does, and a name could otherwise be struck while it was being voted
		/// on. A completed appointment is not a nomination and is not closed here.
		#[pezpallet::call_index(77)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::approve_appointment())]
		pub fn close_nomination(origin: OriginFor<T>, process_id: u32) -> DispatchResult {
			let who = ensure_signed(origin)?;
			let process = AppointmentProcesses::<T>::get(process_id)
				.ok_or(Error::<T>::AppointmentProcessNotFound)?;
			ensure!(
				process.status != AppointmentStatus::Approved,
				Error::<T>::AppointmentAlreadyProcessed
			);
			let now = pezframe_system::Pezpallet::<T>::block_number();
			ensure!(
				who == process.nominating_minister
					|| Self::is_serok(&who)
					|| (now > process.deadline
						&& process.status == AppointmentStatus::WaitingPresidentialApproval),
				Error::<T>::NominationStillOpen
			);

			Self::nomination_is_settled(&process);
			AppointmentProcesses::<T>::remove(process_id);
			Self::deposit_event(Event::NominationClosed {
				process_id,
				nominee: process.nominee,
				role: process.position,
			});
			Ok(())
		}

		/// Move an office on or off the list that needs confirming.
		///
		/// The legislature draws this line, and it is the same body that does the confirming --
		/// so it can hand a power away but cannot hand itself one the executive did not offer.
		/// Deliberately not reachable by the President: an executive able to decide which of
		/// his own appointments need consent has no check on him at all.
		///
		/// It binds appointments started after it, not ones already in flight: a process that
		/// is already waiting on a body keeps waiting on that body, because moving the
		/// goalposts under a pending nomination is how a confirmation requirement gets erased
		/// one nomination at a time.
		#[pezpallet::call_index(13)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::set_confirmation_requirement())]
		pub fn set_confirmation_requirement(
			origin: OriginFor<T>,
			role: OfficialRole,
			required: bool,
		) -> DispatchResult {
			T::ConfirmationOrigin::ensure_origin(origin)?;

			// An office that carries standing always needs the house: the President alone
			// filling an ally's share is the thing the requirement exists to stop, and a
			// majority of the day should not be able to switch it off for one office.
			ensure!(
				required || !Self::counts_toward_standing(&role),
				Error::<T>::ConfirmationCannotBeWaived
			);

			if required == role.requires_parliament_approval() {
				// Back to the founding rule: drop the entry rather than store a copy of it, so
				// the map keeps meaning "where the legislature departed from the constitution".
				ConfirmationRequired::<T>::remove(role);
			} else {
				ConfirmationRequired::<T>::insert(role, required);
			}

			Self::deposit_event(Event::ConfirmationRequirementSet { role, required });

			Ok(())
		}

		#[pezpallet::call_index(20)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::submit_proposal())]
		#[pezpallet::feeless_if(|origin: &OriginFor<T>, _title: &BoundedVec<u8, ConstU32<100>>, _description: &BoundedVec<u8, ConstU32<1000>>, decision_type: &CollectiveDecisionType, _priority: &ProposalPriority, _budget_amount: &Option<u128>| -> bool {
            // Fee exemption must mirror can_propose() exactly (Serok, or Parliament
            // member/Serok for everything else) -- NOT the broader is_governance_member
            // set, otherwise Diwan members/Ministers could spam this call for free and
            // always fail authorization.
            match ensure_signed(origin.clone()) {
                Ok(who) => Pezpallet::<T>::can_propose(&who, decision_type).unwrap_or(false),
                Err(_) => false,
            }
        })]
		pub fn submit_proposal(
			origin: OriginFor<T>,
			title: BoundedVec<u8, ConstU32<100>>,
			description: BoundedVec<u8, ConstU32<1000>>,
			decision_type: CollectiveDecisionType,
			priority: ProposalPriority,
			budget_amount: Option<u128>,
		) -> DispatchResult {
			let proposer = ensure_signed(origin)?;
			ensure!(
				Self::can_propose(&proposer, &decision_type)?,
				Error::<T>::NotAuthorizedToPropose
			);

			Self::open_proposal(
				proposer,
				title,
				description,
				decision_type,
				priority,
				budget_amount,
			)?;
			Ok(())
		}

		#[pezpallet::call_index(21)]
		#[pezpallet::weight(<T as pezpallet::Config>::WeightInfo::vote_on_proposal())]
		#[pezpallet::feeless_if(|origin: &OriginFor<T>, proposal_id: &u32, _vote: &VoteChoice, _rationale: &Option<BoundedVec<u8, ConstU32<500>>>| -> bool {
            // Fee exemption must mirror the in-body per-decision-type authorization
            // check exactly -- NOT the broader is_governance_member set, otherwise
            // accounts unauthorized for this specific proposal's decision type
            // (e.g. Ministers, who are never authorized to vote) could spam this
            // call for free and always fail authorization.
            // It asks everything the body asks, through the same `may_vote_on_proposal`: a
            // member's second vote, or one outside the window, used to be free as well
            // (L-7 Y4, 2026-10-21).
            match ensure_signed(origin.clone()) {
                Ok(who) => Pezpallet::<T>::may_vote_on_proposal(&who, *proposal_id).is_ok(),
                Err(_) => false,
            }
        })]
		pub fn vote_on_proposal(
			origin: OriginFor<T>,
			proposal_id: u32,
			vote: VoteChoice,
			rationale: Option<BoundedVec<u8, ConstU32<500>>>,
		) -> DispatchResult {
			let voter = ensure_signed(origin)?;
			Self::may_vote_on_proposal(&voter, proposal_id)?;

			// Record the vote
			let vote_info = CollectiveVote {
				voter: voter.clone(),
				proposal_id,
				vote,
				voted_at: pezframe_system::Pezpallet::<T>::block_number(),
				rationale,
			};

			Self::note_governance_activity(&voter);
			CollectiveVotes::<T>::insert(proposal_id, &voter, vote_info);

			// Update proposal vote counts
			ActiveProposals::<T>::mutate(proposal_id, |proposal_opt| {
				if let Some(proposal) = proposal_opt {
					match vote {
						VoteChoice::Aye => {
							proposal.aye_votes = proposal.aye_votes.saturating_add(1)
						},
						VoteChoice::Nay => {
							proposal.nay_votes = proposal.nay_votes.saturating_add(1)
						},
						VoteChoice::Abstain => {
							proposal.abstain_votes = proposal.abstain_votes.saturating_add(1)
						},
					}
					proposal.votes_cast = proposal.votes_cast.saturating_add(1);
				}
			});

			Ok(())
		}
	}

	// ====== PUBLIC GETTERS FOR TESTS ======
	impl<T: Config> Pezpallet<T> {
		pub fn active_elections(election_id: u32) -> Option<ElectionInfo<T>> {
			ActiveElections::<T>::get(election_id)
		}

		pub fn next_election_id() -> u32 {
			NextElectionId::<T>::get()
		}

		pub fn election_candidates(
			election_id: u32,
			candidate: T::AccountId,
		) -> Option<CandidateInfo<T>> {
			ElectionCandidates::<T>::get(election_id, candidate)
		}

		pub fn election_votes(
			election_id: u32,
			voter: T::AccountId,
		) -> Option<ElectionVoteInfo<T>> {
			ElectionVotes::<T>::get(election_id, voter)
		}

		pub fn election_results(election_id: u32) -> Option<ElectionResult<T>> {
			ElectionResults::<T>::get(election_id)
		}

		pub fn next_appointment_id() -> u32 {
			NextAppointmentId::<T>::get()
		}

		pub fn appointment_processes(process_id: u32) -> Option<AppointmentProcess<T>> {
			AppointmentProcesses::<T>::get(process_id)
		}

		pub fn next_proposal_id() -> u32 {
			NextProposalId::<T>::get()
		}

		pub fn active_proposals(proposal_id: u32) -> Option<CollectiveProposal<T>> {
			ActiveProposals::<T>::get(proposal_id)
		}

		pub fn collective_votes(
			proposal_id: u32,
			voter: T::AccountId,
		) -> Option<CollectiveVote<T>> {
			CollectiveVotes::<T>::get(proposal_id, voter)
		}
	}

	// ====== HELPER FUNCTIONS ======
	impl<T: Config> Pezpallet<T> {
		/// Serok origin check
		pub fn ensure_serok(origin: OriginFor<T>) -> Result<T::AccountId, DispatchError> {
			let who = ensure_signed(origin)?;
			let current_serok = pezpallet_tiki::Pezpallet::<T>::current_holder(&Tiki::Serok)
				.ok_or(DispatchError::BadOrigin)?;
			ensure!(who == current_serok, DispatchError::BadOrigin);
			Ok(who)
		}

		/// Checks if caller is a Parliament member
		pub fn ensure_parliament_member(
			origin: OriginFor<T>,
		) -> Result<T::AccountId, DispatchError> {
			let who = ensure_signed(origin)?;
			let is_member = ParliamentMembers::<T>::get().iter().any(|m| m.account == who);
			ensure!(is_member, DispatchError::BadOrigin);
			Ok(who)
		}

		/// Minimum Trust Score by election type
		pub fn get_required_trust_score(election_type: &ElectionType) -> u128 {
			match election_type {
				ElectionType::Presidential => 250,
				ElectionType::Parliamentary => 100,
				ElectionType::SpeakerElection => 200,
				ElectionType::ConstitutionalCourt => 275,
			}
		}

		/// Required Tiki by election type
		pub fn get_required_tiki(election_type: &ElectionType) -> Option<Tiki> {
			match election_type {
				ElectionType::Presidential | ElectionType::Parliamentary => Some(Tiki::Welati),
				ElectionType::SpeakerElection => Some(Tiki::Parlementer),
				ElectionType::ConstitutionalCourt => Some(Tiki::Welati),
			}
		}

		/// Required number of endorsers, in proportion to how large the register is.
		///
		/// `ceiling * roll / MatureRoll`, held between a floor and the ceiling. At the mature
		/// roll it is the ceiling and this changes nothing; below it the requirement is the
		/// same *share* of a smaller country rather than the same number out of it.
		///
		/// The floor is what stops the other failure. A share of a roll of forty is nothing,
		/// and a candidacy that needs nothing is not a candidacy -- the endorsement exists so
		/// that standing costs somebody else's reputation as well as your own.
		///
		/// Measured against the active electorate, the same number the tally divides by. Two
		/// definitions of "the register" would eventually disagree, and the disagreement would
		/// surface as a threshold nobody could explain.
		pub fn get_required_endorsements(election_type: &ElectionType) -> u32 {
			let ceiling = match election_type {
				ElectionType::Presidential => T::PresidentialEndorsements::get(),
				ElectionType::Parliamentary => T::ParliamentaryEndorsements::get(),
				_ => return 0,
			};
			let mature = T::MatureRoll::get().max(1);
			let roll = Self::active_electorate().min(mature);
			let scaled =
				(u64::from(ceiling).saturating_mul(u64::from(roll)) / u64::from(mature)) as u32;
			// A twentieth of the mature requirement, and never fewer than ten.
			let floor = ceiling.saturating_div(20).max(10);
			scaled.max(floor).min(ceiling)
		}

		/// Minimum turnout rate
		pub fn get_minimum_turnout(election_type: &ElectionType) -> u8 {
			match election_type {
				ElectionType::Presidential => 50,
				ElectionType::Parliamentary => 40,
				_ => 30,
			}
		}

		/// What one citizen's vote counts for: one, in every election.
		///
		/// A constitutional rule, not a parameter. Standing decides who may *stand* -- trust
		/// gates candidacy, and stake feeds trust -- but it must not decide how much a vote
		/// weighs. The moment it does, the state is one where the well-placed outvote the
		/// many, which is the thing a chain-based state is supposed not to be.
		///
		/// This used to return `trust_score / 100`, clamped to ten, for the Diwan and the
		/// Speaker. Two things were wrong with it. The first is the rule above. The second
		/// was arithmetic: `total_votes` accumulated the *weights* while turnout divided by
		/// the citizen *count*, so a hundred voters at weight ten read as a thousand -- a
		/// quorum could be cleared with a fiftieth of the participation it asked for.
		///
		/// Do not reintroduce weighting here. If a vote ever needs to count for more than
		/// one, turnout has to stop being measured in the same units as the tally.
		pub fn calculate_vote_weight(_voter: &T::AccountId, _election_type: &ElectionType) -> u32 {
			1
		}

		/// Whether only the house votes in this election.
		///
		/// The Speaker is the presiding officer of the house, chosen by that house; six of the
		/// court's eleven seats belong to the house, so the house casts them, and the other
		/// five are the President's and not voted for at all. Every citizen used to be able to
		/// vote for the Speaker (L-7, 2026-10-21).
		pub fn elected_by_the_house(election_type: &ElectionType) -> bool {
			matches!(
				election_type,
				ElectionType::SpeakerElection | ElectionType::ConstitutionalCourt
			)
		}

		/// How many may vote in this election, which is what its turnout is measured against.
		///
		/// The house for its own elections, the register for the rest. Both house elections
		/// used to be measured against the register, which a house of 201 can never reach: the
		/// first round always failed, and the re-run asks for no quorum at all.
		fn electorate_of(election_type: &ElectionType) -> u32 {
			if Self::elected_by_the_house(election_type) {
				ParliamentMembers::<T>::get().len() as u32
			} else {
				T::CitizenSource::citizen_count()
			}
		}

		/// Calculates election winners or determines if runoff is needed
		fn calculate_election_winners(
			election_id: u32,
			election: &ElectionInfo<T>,
		) -> Result<ElectionOutcome<T::AccountId>, Error<T>> {
			// Enforce the minimum turnout quorum recorded on the election at initiation
			// time. Without this check, elections could be finalized (and officeholders
			// seated) with arbitrarily low citizen participation.
			let electorate = Self::electorate_of(&election.election_type);
			if electorate > 0 && FailedAttempts::<T>::get(election.election_type) == 0 {
				let turnout_percentage = ((election.total_votes as u64).saturating_mul(100)
					/ electorate as u64)
					.min(100) as u8;
				ensure!(turnout_percentage >= election.minimum_turnout, Error::<T>::QuorumNotMet);
			}

			// Only a citizen can be seated: every office is a tiki, and a tiki needs the citizen
			// NFT. A candidate who left the register after standing used to win anyway, and the
			// seating failed, reverted the whole count and left the election open for ever --
			// the office never elected again, and in the founding period the genesis holder
			// kept it (audit 2026-12-17, GOV-1). The next citizen in the count wins instead --
			// but a majority is still a majority of every valid vote, the leaver's included, so
			// the remaining candidates do not win outright on a smaller denominator.
			let all_valid_votes: u32 = election
				.candidates
				.iter()
				.filter_map(|candidate| ElectionCandidates::<T>::get(election_id, candidate))
				.map(|info| info.vote_count)
				.fold(0u32, |total, v| total.saturating_add(v));
			let mut candidates_with_votes: Vec<(T::AccountId, u32)> = election
				.candidates
				.iter()
				.filter(|candidate| {
					pezpallet_tiki::Pezpallet::<T>::citizen_nft(*candidate).is_some()
				})
				.filter_map(|candidate| {
					ElectionCandidates::<T>::get(election_id, candidate)
						.map(|info| (candidate.clone(), info.vote_count))
				})
				.collect();

			candidates_with_votes.sort_by_key(|(_, votes)| core::cmp::Reverse(*votes));

			match election.election_type {
				ElectionType::Presidential => {
					if candidates_with_votes.is_empty() {
						return Ok(ElectionOutcome::Winners(Default::default()));
					}
					let total_valid_votes = all_valid_votes.max(1);
					let (top_winner, top_vote_count) = candidates_with_votes[0].clone();

					// More than half, counted in votes: an even split is nobody's majority
					// and goes to the runoff.
					if (top_vote_count as u64).saturating_mul(2) > (total_valid_votes as u64) {
						let winners_vec: BoundedVec<_, _> = vec![top_winner]
							.try_into()
							.map_err(|_| Error::<T>::CalculationOverflow)?;
						Ok(ElectionOutcome::Winners(winners_vec))
					} else if candidates_with_votes.len() < 2 {
						// One candidate left standing and short of a majority, because the
						// other left the register after the votes were cast. A runoff needs
						// two, so asking for one of a single name failed the count every time
						// it was tried and held the office's election open for ever (audit
						// 2026-12-22, GOV-1). Unopposed, the one who remains is elected.
						let winners_vec: BoundedVec<_, _> = vec![top_winner]
							.try_into()
							.map_err(|_| Error::<T>::CalculationOverflow)?;
						Ok(ElectionOutcome::Winners(winners_vec))
					} else {
						let runoff_candidates: BoundedVec<_, _> = candidates_with_votes
							.into_iter()
							.take(2)
							.map(|(acc, _)| acc)
							.collect::<Vec<_>>()
							.try_into()
							.map_err(|_| Error::<T>::CalculationOverflow)?;
						Ok(ElectionOutcome::RunoffRequired(runoff_candidates))
					}
				},
				ElectionType::Parliamentary => {
					let winner_count = T::ParliamentSize::get() as usize;
					let winners: BoundedVec<_, _> = candidates_with_votes
						.into_iter()
						.take(winner_count)
						.map(|(account, _)| account)
						.collect::<Vec<_>>()
						.try_into()
						.map_err(|_| Error::<T>::ParliamentFull)?;
					Ok(ElectionOutcome::Winners(winners))
				},
				ElectionType::SpeakerElection => {
					let winners: BoundedVec<_, _> = candidates_with_votes
						.into_iter()
						.take(1)
						.map(|(account, _)| account)
						.collect::<Vec<_>>()
						.try_into()
						.map_err(|_| Error::<T>::CalculationOverflow)?;
					Ok(ElectionOutcome::Winners(winners))
				},
				ElectionType::ConstitutionalCourt => {
					// A candidate the President appointed after they registered is passed
					// over, and the seat goes to the next in the count. The check at
					// registration cannot see an appointment that comes later, and this is
					// where the seats are written.
					let winners: BoundedVec<_, _> = candidates_with_votes
						.into_iter()
						.filter(|(account, _)| !Self::holds_an_appointed_seat(account))
						.take(T::DiwanElectedSeats::get() as usize)
						.map(|(account, _)| account)
						.collect::<Vec<_>>()
						.try_into()
						.map_err(|_| Error::<T>::DiwanFull)?;
					Ok(ElectionOutcome::Winners(winners))
				},
			}
		}

		/// Assign winners to positions
		fn assign_election_winners(
			election_type: &ElectionType,
			winners: &[T::AccountId],
		) -> Result<(), Error<T>> {
			match election_type {
				ElectionType::Presidential => {
					if let Some(winner) = winners.first() {
						// The ballot moves the tiki. Before this, an election recorded a
						// winner here and the Serok tiki stayed with whoever an admin had
						// last granted it to -- so "the President" meant two different
						// people depending on which pallet was asked.
						let ends_at = Self::begin_term(election_type);
						Self::seat_elected_tiki(winner, Tiki::Serok, ends_at)?;
						Self::record_consecutive_term(election_type, winner);
						FirstElectionOwed::<T>::remove(election_type);
					}
				},
				ElectionType::Parliamentary => {
					// Guard against wiping the sitting Parliament when an election produces
					// no winners (e.g. zero candidates registered). Leave the previous
					// Parliament untouched in that case, mirroring the Presidential and
					// SpeakerElection arms below.
					if !winners.is_empty() {
						let current_block = pezframe_system::Pezpallet::<T>::block_number();
						let term_end = Self::begin_term(election_type);

						// The Speaker's mandate came from the house that has just been
						// replaced, so it ends with it. The empty chair under an elected house
						// is what makes the scheduler open a Speaker election for the new one.
						let _ = Self::vacate_unique_tiki(Tiki::SerokiMeclise);
						TermEnds::<T>::remove(ElectionType::SpeakerElection);

						let parliament_members: Result<BoundedVec<_, _>, _> = winners
							.iter()
							.map(|winner| ParliamentMember {
								account: winner.clone(),
								elected_at: current_block,
								term_ends_at: term_end,
								votes_participated: 0,
								total_votes_eligible: 0,
								participation_rate: 100,
								committees: Default::default(),
							})
							.collect::<Vec<_>>()
							.try_into();

						let outgoing: Vec<T::AccountId> = ParliamentMembers::<T>::get()
							.iter()
							.map(|member| member.account.clone())
							.collect();

						ParliamentMembers::<T>::put(
							parliament_members.map_err(|_| Error::<T>::ParliamentFull)?,
						);
						T::HouseRoster::set_members(winners.to_vec());
						Self::queue_seat_handover(&outgoing, winners, Some(term_end))?;
						FirstElectionOwed::<T>::remove(election_type);

						Self::deposit_event(Event::ParliamentUpdated {
							new_members: winners.to_vec(),
							term_start: current_block,
						});
					}
				},
				ElectionType::SpeakerElection => {
					if let Some(winner) = winners.first() {
						// The Speaker is chosen from the sitting Parliament, so the mandate
						// is Parliament's remaining one rather than a fresh term of its own.
						// A Speaker elected by the previous Parliament presiding over the
						// next one would be an officeholder nobody in the room had chosen.
						let ends_at = TermEnds::<T>::get(ElectionType::Parliamentary)
							.unwrap_or_else(|| Self::begin_term(election_type));
						TermEnds::<T>::insert(election_type, ends_at);
						Self::seat_elected_tiki(winner, Tiki::SerokiMeclise, ends_at)?;
						Self::record_consecutive_term(election_type, winner);
					}
				},
				ElectionType::ConstitutionalCourt => {
					// Same non-destructive guard as Parliamentary: an empty winners list
					// leaves the sitting Diwan untouched instead of wiping it.
					if !winners.is_empty() {
						let current_block = pezframe_system::Pezpallet::<T>::block_number();
						let term_end = Self::begin_term(election_type);

						// Only the elected half turns over. The President's five sit out
						// their own seventeen years -- a court that emptied every time the house
						// voted would be a committee of the house, which is the one thing a
						// constitutional court must not be.
						let mut bench: BoundedVec<DiwanMember<T>, T::DiwanSize> =
							DiwanMembers::<T>::get()
								.into_iter()
								.filter(|member| {
									!matches!(member.appointed_by, AppointmentAuthority::Parliament)
								})
								.collect::<Vec<_>>()
								.try_into()
								.map_err(|_| Error::<T>::DiwanFull)?;

						let outgoing: Vec<T::AccountId> = DiwanMembers::<T>::get()
							.iter()
							.filter(|member| {
								matches!(member.appointed_by, AppointmentAuthority::Parliament)
							})
							.map(|member| member.account.clone())
							.collect();

						for winner in winners {
							bench
								.try_push(DiwanMember {
									account: winner.clone(),
									appointed_at: current_block,
									term_ends_at: term_end,
									appointed_by: AppointmentAuthority::Parliament,
								})
								.map_err(|_| Error::<T>::DiwanFull)?;
						}

						DiwanMembers::<T>::put(bench);
						Self::hand_over_bench_seats(&outgoing, winners, term_end)?;
						Self::publish_the_bench();

						for winner in winners {
							Self::deposit_event(Event::DiwanMemberAppointed {
								member: winner.clone(),
								appointed_by: AppointmentAuthority::Parliament,
							});
						}
					}
				},
			}
			Ok(())
		}

		/// Check proposal authority
		fn can_propose(
			proposer: &T::AccountId,
			decision_type: &CollectiveDecisionType,
		) -> Result<bool, Error<T>> {
			match decision_type {
				CollectiveDecisionType::ExecutiveDecision => {
					Ok(pezpallet_tiki::Pezpallet::<T>::current_holder(&Tiki::Serok)
						== Some(proposer.clone()))
				},
				_ => {
					let is_parliamentarian = Self::is_parliament_member(proposer);
					let is_president = pezpallet_tiki::Pezpallet::<T>::current_holder(&Tiki::Serok)
						== Some(proposer.clone());

					Ok(is_parliamentarian || is_president)
				},
			}
		}

		/// Check voting authority for a given decision type. Shared by
		/// `vote_on_proposal`'s in-body enforcement and its `feeless_if` fee
		/// exemption gate so the two checks can never drift apart.
		pub fn is_authorized_to_vote(
			decision_type: &CollectiveDecisionType,
			voter: &T::AccountId,
		) -> bool {
			match decision_type {
				CollectiveDecisionType::ParliamentSimpleMajority
				| CollectiveDecisionType::ParliamentSuperMajority
				| CollectiveDecisionType::ParliamentAbsoluteMajority
				| CollectiveDecisionType::VetoOverride => Self::is_parliament_member(voter),
				CollectiveDecisionType::ExecutiveDecision => Self::is_serok(voter),
				CollectiveDecisionType::HybridDecision => {
					Self::is_parliament_member(voter) || Self::is_serok(voter)
				},
			}
		}

		/// Whether `who` may take part in the register's own votes: an approved citizen whose
		/// trust is above zero. Trust of zero is technical death, and the dead do not vote.
		pub fn ensure_may_vote_in_the_register(who: &T::AccountId) -> DispatchResult {
			#[cfg(not(any(test, feature = "runtime-benchmarks")))]
			ensure!(
				<pezpallet_identity_kyc::Pezpallet<T> as KycStatus<T::AccountId>>::get_kyc_status(
					who
				) == KycLevel::Approved,
				Error::<T>::NotACitizen
			);
			ensure!(T::TrustScoreSource::trust_score_of(who) > 0, Error::<T>::NoTrustToVote);
			Ok(())
		}

		/// Whether `check` holds for `who` or for any key a reissue retired in its favour.
		///
		/// What a person did under an earlier key is recorded under that key, so asking only
		/// the current one let a reissue vote a second time (L-7, 2026-10-22).
		pub fn the_person_has(who: &T::AccountId, check: impl Fn(&T::AccountId) -> bool) -> bool {
			check(who)
				|| pezpallet_identity_kyc::Pezpallet::<T>::earlier_accounts(who).iter().any(check)
		}

		/// The person's answer to `poll` and the key it was given under, if any.
		pub fn referendum_answer_of(poll: u32, who: &T::AccountId) -> Option<(T::AccountId, bool)> {
			core::iter::once(who.clone())
				.chain(pezpallet_identity_kyc::Pezpallet::<T>::earlier_accounts(who))
				.find_map(|a| ReferendumVotes::<T>::get(poll, &a).map(|aye| (a, aye)))
		}

		/// Everything `back_initiative` checks before it writes.
		///
		/// The call's fee exemption asks the same thing, so a free signature is one that will
		/// be counted. Every `may_*` and `ballot_for` below exists for the same reason: an
		/// exemption that asks less than the body lets a call the body refuses through for
		/// nothing, as often as its sender likes (L-7 Y4, 2026-10-21).
		pub fn may_back_initiative(who: &T::AccountId, id: u32) -> DispatchResult {
			Self::ensure_may_vote_in_the_register(who)?;
			ensure!(
				!Self::the_person_has(who, |a| InitiativeBacking::<T>::contains_key(id, a)),
				Error::<T>::AlreadyBacked
			);
			let init = Initiatives::<T>::get(id).ok_or(Error::<T>::NoSuchInitiative)?;
			ensure!(
				pezframe_system::Pezpallet::<T>::block_number() <= init.closes,
				Error::<T>::InitiativeClosed
			);
			Ok(())
		}

		/// Everything `endorse_candidate` checks before it writes.
		pub fn may_endorse(
			endorser: &T::AccountId,
			election_id: u32,
			candidate: &T::AccountId,
		) -> DispatchResult {
			ensure!(endorser != candidate, Error::<T>::CannotEndorseSelf);

			let election =
				ActiveElections::<T>::get(election_id).ok_or(Error::<T>::ElectionNotFound)?;
			let now = pezframe_system::Pezpallet::<T>::block_number();
			ensure!(now <= election.candidacy_deadline, Error::<T>::CandidacyPeriodExpired);

			#[cfg(not(any(test, feature = "runtime-benchmarks")))]
			ensure!(
				<pezpallet_identity_kyc::Pezpallet<T> as KycStatus<T::AccountId>>::get_kyc_status(
					endorser
				) == KycLevel::Approved,
				Error::<T>::NotACitizen
			);

			ensure!(
				!Self::the_person_has(endorser, |a| Endorsements::<T>::contains_key(
					election_id,
					a
				)),
				Error::<T>::AlreadyEndorsed
			);
			Ok(())
		}

		/// Everything `cast_vote` checks before it writes, returning the ballot as it will be
		/// counted and the election it is cast in.
		pub fn ballot_for(
			voter: &T::AccountId,
			election_id: u32,
			candidates: Vec<T::AccountId>,
		) -> Result<(BoundedVec<T::AccountId, ConstU32<10>>, ElectionInfo<T>), DispatchError> {
			// Bounded before anything walks it, and every name on it once. The list used to be
			// walked before the bound of ten was applied -- a hundred thousand names cost one
			// fixed fee -- and a name written ten times was counted ten times, so one ballot was
			// worth ten for any candidate (L-7, 2026-10-21).
			let candidates: BoundedVec<T::AccountId, ConstU32<10>> =
				candidates.try_into().map_err(|_| Error::<T>::BallotTooLong)?;
			let mut distinct = candidates.clone().into_inner();
			distinct.sort();
			distinct.dedup();
			ensure!(distinct.len() == candidates.len(), Error::<T>::CandidateNamedTwice);

			let election =
				ActiveElections::<T>::get(election_id).ok_or(Error::<T>::ElectionNotFound)?;

			let current_block = pezframe_system::Pezpallet::<T>::block_number();
			ensure!(
				current_block >= election.voting_start && current_block <= election.end_block,
				Error::<T>::VotingPeriodNotStarted
			);

			// BYPASS KYC CHECK FOR TESTS AND BENCHMARKS
			#[cfg(not(any(test, feature = "runtime-benchmarks")))]
			{
				ensure!(
					<pezpallet_identity_kyc::Pezpallet<T> as KycStatus<T::AccountId>>::get_kyc_status(
						voter
					) == KycLevel::Approved,
					Error::<T>::NotACitizen
				);
			}

			// The house's own elections are the house's -- see `elected_by_the_house`.
			if Self::elected_by_the_house(&election.election_type) {
				ensure!(Self::is_parliament_member(voter), Error::<T>::NotAParliamentMember);
			}

			ensure!(
				!Self::the_person_has(voter, |a| ElectionVotes::<T>::contains_key(election_id, a)),
				Error::<T>::AlreadyVoted
			);

			for candidate in &candidates {
				ensure!(
					ElectionCandidates::<T>::contains_key(election_id, candidate),
					Error::<T>::ElectionNotFound
				);
			}

			Ok((candidates, election))
		}

		/// Everything `vote_on_proposal` checks before it writes.
		pub fn may_vote_on_proposal(voter: &T::AccountId, proposal_id: u32) -> DispatchResult {
			ensure!(ActiveProposals::<T>::contains_key(proposal_id), Error::<T>::ProposalNotFound);

			// Check if voter has already voted on this proposal
			ensure!(
				!Self::the_person_has(voter, |a| CollectiveVotes::<T>::contains_key(
					proposal_id,
					a
				)),
				Error::<T>::ProposalAlreadyVoted
			);

			// Authorised for this proposal's decision type.
			let proposal =
				ActiveProposals::<T>::get(proposal_id).ok_or(Error::<T>::ProposalNotFound)?;
			ensure!(
				Self::is_authorized_to_vote(&proposal.decision_type, voter),
				Error::<T>::NotAuthorizedToVote
			);

			// The window was written onto the proposal and never read, so a member could vote
			// before debate opened or long after it closed -- and since a proposal passes the
			// moment its ayes reach the threshold, a late vote could carry something the
			// house had already let lapse.
			let now = pezframe_system::Pezpallet::<T>::block_number();
			ensure!(
				now >= proposal.voting_starts_at && now <= proposal.expires_at,
				Error::<T>::OutsideVotingWindow
			);

			Ok(())
		}

		/// Accept Root or the sitting President, and nobody else.
		///
		/// Root is here because sudo still exists. Removing sudo later is not a change to this
		/// pallet: it is dropping this arm, after which the President is the only way in.
		fn ensure_root_or_serok(origin: OriginFor<T>) -> DispatchResult {
			match pezframe_system::ensure_signed_or_root(origin)? {
				None => Ok(()),
				Some(who) => {
					ensure!(Self::is_serok(&who), Error::<T>::NotAuthorizedToNominate);
					Ok(())
				},
			}
		}

		/// Accept the account currently holding the `SerokWeziran` tiki.
		///
		/// Read from the tiki rather than from a separate register, because the tiki is what
		/// every other pallet reads. An office recorded in two places is an office that can be
		/// held by two different people depending on who is asking.
		/// How many signatures an initiative needs, as a count of the roll today.
		///
		/// Recomputed rather than stored: the register grows, and a threshold fixed when an
		/// initiative opened would be the share of a country that no longer exists. At least
		/// one, so an empty register cannot let a proposal through unasked.
		pub fn initiative_threshold() -> u32 {
			T::InitiativeThreshold::get().mul_ceil(T::CitizenSource::citizen_count()).max(1)
		}

		fn ensure_prime_minister(origin: OriginFor<T>) -> DispatchResult {
			let who = ensure_signed(origin)?;
			ensure!(
				pezpallet_tiki::Pezpallet::<T>::current_holder(&Tiki::SerokWeziran) == Some(who),
				Error::<T>::NotThePrimeMinister
			);
			Ok(())
		}

		/// Give every candidate their deposit back.
		///
		/// It was taken to make a candidacy cost something, and once the election is over it
		/// has done its work. Nothing released these before: `reserve` was called at
		/// registration and `unreserve` appeared nowhere in the pallet, so standing for
		/// office locked part of a citizen's balance permanently -- for the winner as much as
		/// for everyone else.
		///
		/// Called on both endings, because a candidate is no more responsible for the
		/// country's turnout than for the result.
		fn return_candidacy_deposits(election_id: u32, election: &ElectionInfo<T>) {
			for candidate in election.candidates.iter() {
				if let Some(info) = ElectionCandidates::<T>::get(election_id, candidate) {
					if info.deposit_paid > 0 {
						let amount: <<T as Config>::NativeCurrency as Currency<
							T::AccountId,
						>>::Balance = info.deposit_paid.saturated_into();
						T::NativeCurrency::unreserve(candidate, amount);
					}
				}
			}
		}

		/// How long a mandate for this office runs.
		fn term_length_of(election_type: &ElectionType) -> BlockNumberFor<T> {
			match election_type {
				ElectionType::ConstitutionalCourt => T::CourtTermLength::get(),
				_ => T::TermLength::get(),
			}
		}

		/// How long an office's *first* term runs.
		///
		/// The same as every later one, except for Parliament, which gets half. That single
		/// shortened term is what staggers the calendar: from then on the house is elected at
		/// the midpoint of a presidency and every one after it, so no single vote hands one
		/// side both the government and the legislature on the same day. It is the same
		/// reasoning that gave the Diwan seventeen years against the President's four -- an
		/// institution that arrives and leaves with a President has trouble checking one.
		///
		/// Derived from `TermLength` rather than configured separately: whatever the term
		/// becomes, Parliament sits at its midpoint, and the two cannot drift apart by
		/// somebody editing one constant and not the other.
		fn first_term_length_of(election_type: &ElectionType) -> BlockNumberFor<T> {
			match election_type {
				ElectionType::Parliamentary => T::TermLength::get() / 2u32.into(),
				other => Self::term_length_of(other),
			}
		}

		/// How long it takes to run an election from opening to result.
		///
		/// The scheduler subtracts this from the end of a term to decide when to open the
		/// next one, so that the winner is ready on the day the mandate runs out rather than
		/// months afterwards.
		fn election_cycle_length() -> BlockNumberFor<T> {
			T::CandidacyPeriod::get()
				.saturating_add(T::CampaignPeriod::get())
				.saturating_add(T::ElectionPeriod::get())
		}

		/// Record the mandate that starts now, and return when it ends.
		///
		/// Measured from the end of the previous term, not from the moment of counting. A
		/// mandate that started when the votes happened to be finalised would push the next
		/// one back by however late the count was, and the whole calendar would drift a
		/// little further every cycle until elections landed wherever the last delay left
		/// them. Anchoring to the previous term keeps the cycle fixed.
		///
		/// A by-election does not start a term. It fills the one that is running.
		pub(crate) fn begin_term(election_type: &ElectionType) -> BlockNumberFor<T> {
			let now = pezframe_system::Pezpallet::<T>::block_number();
			let length = Self::term_length_of(election_type);
			let previous = TermEnds::<T>::get(election_type);

			// Anchored to the previous term, and if that one has already run out, to the one
			// after it, and so on until the end lands in the future. Starting from the moment
			// of counting instead would be simpler and would drift: a count that came in
			// late by a month would push every subsequent election back by that month, for
			// good. Stepping whole terms keeps the calendar where it was, however late the
			// arithmetic arrived.
			let mut ends_at = match previous {
				// The term still has more than an election's length to run, so this vote was
				// not the one its calendar called: the office fell empty and was filled early.
				// Whoever fills it serves out what is left. Adding a whole term here gave a
				// President elected in the first year of a vacated mandate until the eighth,
				// and four more for every vacancy after that.
				Some(prev) if prev > now.saturating_add(Self::election_cycle_length()) => prev,
				Some(prev) => prev.saturating_add(length),
				// Nobody has held this office by a vote before, so this is where its calendar
				// is set. See `first_term_length_of` for why Parliament's is not a full term.
				None => now.saturating_add(Self::first_term_length_of(election_type)),
			};
			while ends_at <= now {
				ends_at = ends_at.saturating_add(length);
			}
			TermEnds::<T>::insert(election_type, ends_at);
			ends_at
		}

		/// Seat an election winner, with the mandate running until `ends_at`.
		///
		/// The tiki's own expiry is set past the end of the term by one full election cycle.
		/// That gap is deliberate. Expiring exactly at the end of the term would empty the
		/// office the instant the clock ran out, even though the election to replace the
		/// holder may still be counting -- a state with no President for a few weeks because
		/// the arithmetic was tidy. Expiring never would mean a broken election leaves someone
		/// in office indefinitely, which is the failure a term exists to prevent. One cycle of
		/// grace is the smallest window that covers a normal handover and nothing more: if a
		/// successor has not been seated by then, the office empties and the vacancy rules
		/// take over.
		/// Whether `who` may take one of the President's five seats.
		///
		/// The elected six need only citizenship -- the house's choice is a political one and
		/// the vote is its justification. The appointed five are the other half of the
		/// bargain: they are not voted for, so they have to be qualified.
		///
		/// What qualifies somebody is deliberately wider than law. This court rules on
		/// whether a runtime upgrade is constitutional, whether a slash was just, whether an
		/// election counted and whether a citizenship was rightly taken. A bench of lawyers
		/// could not read the first of those. So the pool spans the competences the caseload
		/// actually needs: law, the chain itself, the economy, elections, and the society the
		/// rights belong to.
		pub fn qualifies_for_an_appointed_seat(who: &T::AccountId) -> bool {
			const QUALIFYING: [Tiki; 14] = [
				// Law
				Tiki::Hiquqnas,
				Tiki::Dadger,
				Tiki::Dozger,
				// The chain itself
				Tiki::Bernamenivîs,
				Tiki::PisporêEwlehiyaSîber,
				Tiki::OperatorêTorê,
				// The economy
				Tiki::Aborînas,
				Tiki::Hesabdar,
				Tiki::Plansaz,
				// Elections
				Tiki::Hilbijartinkar,
				Tiki::Statîstîknas,
				Tiki::Piştrastkar,
				// Society
				Tiki::Rewsenbîr,
				Tiki::ParêzvaneÇandî,
			];

			QUALIFYING
				.iter()
				.any(|tiki| pezpallet_tiki::Pezpallet::<T>::has_tiki(who, tiki))
		}

		/// Move the `EndameDiwane` tiki from the outgoing elected members to the incoming.
		///
		/// Only the difference, as with parliamentary seats: a member the house returns keeps
		/// their tiki untouched. Eleven is small enough to do in one block.
		fn hand_over_bench_seats(
			outgoing: &[T::AccountId],
			incoming: &[T::AccountId],
			term_ends_at: BlockNumberFor<T>,
		) -> Result<(), Error<T>> {
			let ends_at = term_ends_at.saturating_add(Self::election_cycle_length());

			for who in outgoing.iter().filter(|who| !incoming.contains(who)) {
				let _ =
					pezpallet_tiki::Pezpallet::<T>::internal_revoke_role(who, Tiki::EndameDiwane);
			}
			for who in incoming {
				Self::seat_on_the_bench(who, ends_at)?;
			}
			Ok(())
		}

		/// Move this pallet's own record of one account onto another.
		///
		/// Seats move and ballots do not. Who sits on the bench or in the house is live state
		/// and has to follow the person, or an office moves in `tiki` while the register still
		/// lists the retired account as its holder. A vote already cast is the opposite: it is
		/// a public act by an account at a moment, the chain's answer to *who decided this*,
		/// and rewriting it to name a different account would falsify the record the ballot
		/// exists to keep. Endorsements, backings and referendum votes stay where they were
		/// cast. A candidacy in flight is not moved either -- it is re-made, and it costs one
		/// call rather than a scan of every election ever held. `OpenProposalsOf` stays too:
		/// `finalize_proposal` counts down the proposer of record, which is the old account.
		pub fn rebind_account(from: &T::AccountId, to: &T::AccountId) -> DispatchResult {
			DiwanMembers::<T>::mutate(|bench| {
				for member in bench.iter_mut() {
					if &member.account == from {
						member.account = to.clone();
					}
				}
			});
			ParliamentMembers::<T>::mutate(|house| {
				for member in house.iter_mut() {
					if &member.account == from {
						member.account = to.clone();
					}
				}
			});
			if let Some(at) = CourtLastActive::<T>::take(from) {
				CourtLastActive::<T>::insert(to, at);
			}
			// The office moves with the citizenship, so its last check-in has to move too: left
			// under the old account, the reader would fall back to the start of the term and a
			// reissued President could be declared silent the day after the court restored them.
			for office in [Tiki::Serok, Tiki::SerokiMeclise] {
				OfficeLastActive::<T>::mutate(office, |entry| {
					if let Some((holder, _)) = entry {
						if holder == from {
							*holder = to.clone();
						}
					}
				});
			}
			if let Some(until) = InitiativeCooldownUntil::<T>::take(from) {
				InitiativeCooldownUntil::<T>::insert(to, until);
			}
			// Participation follows the person. Left behind, a citizen who voted last week
			// would be dormant from the day they were admitted, and a reissue would quietly
			// shrink the electorate by one.
			if let Some(seen) = LastSeenInGovernance::<T>::take(from) {
				LastSeenInGovernance::<T>::insert(to, seen);
			}
			if Dormant::<T>::take(from).is_some() {
				Dormant::<T>::insert(to, ());
			}
			// Where somebody lives does not change because their key did. Left behind, a
			// reissued citizen would lose a mark a notary has already checked and would have
			// to find one again.
			if let Some(region) = AttestedRegion::<T>::take(from) {
				AttestedRegion::<T>::insert(to, region);
			}
			if let Some(region) = ClaimedRegion::<T>::take(from) {
				ClaimedRegion::<T>::insert(to, region);
			}
			PendingPrimeMinister::<T>::mutate(|pending| {
				if pending.as_ref() == Some(from) {
					*pending = Some(to.clone());
				}
			});
			// Term limits follow the person, or losing a key resets a career. Four election
			// types, so this is a fixed four reads whatever the register grows to.
			for election in [
				ElectionType::Presidential,
				ElectionType::Parliamentary,
				ElectionType::SpeakerElection,
				ElectionType::ConstitutionalCourt,
			] {
				let served = ConsecutiveTerms::<T>::take(election.clone(), from);
				if served != 0 {
					ConsecutiveTerms::<T>::insert(election, to, served);
				}
			}
			// Both collectives are told, for the same reason `publish_the_bench` exists: the
			// roster and the register may disagree for the length of one call and no longer.
			Self::publish_the_bench();
			T::HouseRoster::set_members(
				ParliamentMembers::<T>::get().iter().map(|m| m.account.clone()).collect(),
			);
			Ok(())
		}

		/// Tell the collective who sits on the court.
		///
		/// Called after every change to the bench and nowhere else, so the two can only
		/// disagree for the length of one call. `try_state` holds them to it.
		/// What clearing `n` per-citizen entries costs: a read and a write each, and the proof of
		/// the key and value it removes (a double-map key of 4+8 and 16+32 bytes, a one-byte
		/// value, the trie nodes above it -- a hundred and fifty bytes, rounded up).
		pub(crate) fn clearing_weight(n: u32) -> Weight {
			<T as pezpallet::Config>::WeightInfo::vote_on_proposal()
				.saturating_add(T::DbWeight::get().reads_writes(u64::from(n), u64::from(n)))
				.saturating_add(Weight::from_parts(0, 150u64.saturating_mul(u64::from(n))))
		}

		/// Take `who` off the house's roll, out of any pending grant, and out of the collective.
		///
		/// The collective is told only when the roll changed: a seat handover revokes the
		/// outgoing members after the new roll is already in place, and republishing a house of
		/// two hundred and one for each of them would cost the collective's rewrite each time.
		pub(crate) fn leave_the_house(who: &T::AccountId) {
			let mut changed = false;
			ParliamentMembers::<T>::mutate(|house| {
				let before = house.len();
				house.retain(|member| &member.account != who);
				changed = house.len() != before;
			});
			// A seat still waiting to be handed over would be granted to somebody who can no
			// longer hold a role; the grant would be refused and leave the handover stuck.
			PendingSeatGrants::<T>::mutate(|grants| grants.retain(|grant| grant != who));
			if changed {
				T::HouseRoster::set_members(
					ParliamentMembers::<T>::get().iter().map(|m| m.account.clone()).collect(),
				);
			}
		}

		/// Take `who` off the bench, and out of the court's collective if they were on it.
		pub(crate) fn leave_the_bench(who: &T::AccountId) {
			let mut changed = false;
			DiwanMembers::<T>::mutate(|bench| {
				let before = bench.len();
				bench.retain(|member| &member.account != who);
				changed = bench.len() != before;
			});
			if changed {
				Self::publish_the_bench();
			}
		}

		fn publish_the_bench() {
			T::CourtRoster::set_members(
				DiwanMembers::<T>::get().iter().map(|member| member.account.clone()).collect(),
			);
		}

		/// Give one seat on the court, with its term.
		fn seat_on_the_bench(
			who: &T::AccountId,
			ends_at: BlockNumberFor<T>,
		) -> Result<(), Error<T>> {
			if !pezpallet_tiki::UserTikis::<T>::get(who).contains(&Tiki::EndameDiwane) {
				pezpallet_tiki::Pezpallet::<T>::internal_grant_role_until(
					who,
					Tiki::EndameDiwane,
					ends_at,
				)
				.map_err(|_| Error::<T>::CouldNotSeatOffice)?;
			} else {
				pezpallet_tiki::TikiExpiry::<T>::insert(who, Tiki::EndameDiwane, ends_at);
			}
			pezpallet_tiki::RoleAssignmentTypeOf::<T>::insert(
				who,
				Tiki::EndameDiwane,
				pezpallet_tiki::RoleAssignmentType::Elected,
			);
			Ok(())
		}

		/// Work out which seats change hands, and queue the difference.
		///
		/// Only the difference: a member returned to their seat keeps their tiki untouched,
		/// so the trust score behind it never dips and the NFT is not rewritten for nothing.
		/// `term_ends_at` is `None` for the founding house, whose seats have no term.
		pub(crate) fn queue_seat_handover(
			outgoing: &[T::AccountId],
			incoming: &[T::AccountId],
			term_ends_at: Option<BlockNumberFor<T>>,
		) -> Result<(), Error<T>> {
			ensure!(
				PendingSeatRevokes::<T>::get().is_empty()
					&& PendingSeatGrants::<T>::get().is_empty(),
				Error::<T>::SeatingStillInProgress
			);

			let revokes: Vec<T::AccountId> =
				outgoing.iter().filter(|who| !incoming.contains(who)).cloned().collect();
			let grants: Vec<T::AccountId> =
				incoming.iter().filter(|who| !outgoing.contains(who)).cloned().collect();

			let revokes: BoundedVec<_, T::ParliamentSize> =
				revokes.try_into().map_err(|_| Error::<T>::ParliamentFull)?;
			let grants: BoundedVec<_, T::ParliamentSize> =
				grants.try_into().map_err(|_| Error::<T>::ParliamentFull)?;

			// Everyone who kept their seat keeps it under the new term, and that is a
			// bounded rewrite of the expiry alone -- no grant, no metadata, no queue.
			for member in incoming.iter().filter(|who| outgoing.contains(who)) {
				match term_ends_at {
					Some(end) => pezpallet_tiki::TikiExpiry::<T>::insert(
						member,
						Tiki::Parlementer,
						Self::seat_expiry(end),
					),
					None => pezpallet_tiki::TikiExpiry::<T>::remove(member, Tiki::Parlementer),
				}
			}

			PendingSeatRevokes::<T>::put(revokes);
			PendingSeatGrants::<T>::put(grants);
			PendingSeatTerm::<T>::set(term_ends_at);
			Ok(())
		}

		/// When `who` was seated, if the current house's roll names them.
		///
		/// The roll, not the seat. Whether they still hold it is a question for the tiki --
		/// see the note on `ParliamentRoll` in the rewards pallet for why those are two
		/// different questions with two different answers.
		pub fn seat_taken_at(who: &T::AccountId) -> Option<BlockNumberFor<T>> {
			ParliamentMembers::<T>::get()
				.iter()
				.find(|member| &member.account == who)
				.map(|member| member.elected_at)
		}

		/// When a seat granted for a term ending at `term_ends_at` stops counting.
		///
		/// One election cycle past the end of the term, the same grace every other elected
		/// office gets: the count for the next house has to finish before the last one stops
		/// being Parliament, or there would be a stretch with no legislature at all.
		fn seat_expiry(term_ends_at: BlockNumberFor<T>) -> BlockNumberFor<T> {
			term_ends_at.saturating_add(Self::election_cycle_length())
		}

		/// Apply up to `SEATS_PER_BLOCK` queued seat changes.
		///
		/// Revocations run before grants so that a handover never has more than the house's
		/// size holding the seat at once.
		fn process_seat_handover() -> Weight {
			let mut revokes = PendingSeatRevokes::<T>::get();
			let mut grants = PendingSeatGrants::<T>::get();
			if revokes.is_empty() && grants.is_empty() {
				return T::DbWeight::get().reads(2);
			}

			let term = PendingSeatTerm::<T>::get();
			let mut revoked = 0u32;
			let mut granted = 0u32;

			while revoked < SEATS_PER_BLOCK && !revokes.is_empty() {
				let who = revokes.remove(0);
				// A seat already gone -- the holder lost their citizenship, or the Diwan
				// removed them -- is not an error, it is the outcome we wanted.
				let _ =
					pezpallet_tiki::Pezpallet::<T>::internal_revoke_role(&who, Tiki::Parlementer);
				revoked = revoked.saturating_add(1);
			}

			while revoked.saturating_add(granted) < SEATS_PER_BLOCK && !grants.is_empty() {
				let who = grants.remove(0);
				if Self::seat_parliamentarian(&who, term).is_err() {
					Self::deposit_event(Event::SeatCouldNotBeTaken { who });
				}
				granted = granted.saturating_add(1);
			}

			let finished = revokes.is_empty() && grants.is_empty();
			PendingSeatRevokes::<T>::put(revokes);
			PendingSeatGrants::<T>::put(grants);
			if finished {
				PendingSeatTerm::<T>::kill();
				Self::deposit_event(Event::SeatHandoverCompleted);
			}

			// Each seat is a tiki taken or given, which is what the tiki pallet measured for
			// those calls -- the role, its expiry, and the trust score it moves. Four writes a
			// seat was the storage alone (L-7, 2026-10-22).
			use pezpallet_tiki::weights::WeightInfo as _;
			T::DbWeight::get()
				.reads_writes(3, 3)
				.saturating_add(
					<T as pezpallet_tiki::Config>::WeightInfo::revoke_tiki()
						.saturating_mul(u64::from(revoked)),
				)
				.saturating_add(
					<T as pezpallet_tiki::Config>::WeightInfo::grant_elected_role()
						.saturating_add(T::DbWeight::get().writes(2))
						.saturating_mul(u64::from(granted)),
				)
		}

		/// Give one seat, with its term.
		///
		/// Deliberately not `seat_elected_tiki`: that one moves a single-holder office and
		/// begins by reading `TikiHolder`, which the tiki pallet keeps for unique roles only
		/// and whose `try_state` forbids a role with many holders from appearing in. A seat
		/// in a house of two hundred and one is not that kind of office.
		fn seat_parliamentarian(
			who: &T::AccountId,
			term_ends_at: Option<BlockNumberFor<T>>,
		) -> Result<(), Error<T>> {
			let ends_at = term_ends_at.map(Self::seat_expiry);

			if !pezpallet_tiki::UserTikis::<T>::get(who).contains(&Tiki::Parlementer) {
				match ends_at {
					Some(end) => pezpallet_tiki::Pezpallet::<T>::internal_grant_role_until(
						who,
						Tiki::Parlementer,
						end,
					),
					None => {
						pezpallet_tiki::Pezpallet::<T>::internal_grant_role(who, Tiki::Parlementer)
					},
				}
				.map_err(|_| Error::<T>::CouldNotSeatOffice)?;
			} else if let Some(end) = ends_at {
				pezpallet_tiki::TikiExpiry::<T>::insert(who, Tiki::Parlementer, end);
			}

			pezpallet_tiki::RoleAssignmentTypeOf::<T>::insert(
				who,
				Tiki::Parlementer,
				pezpallet_tiki::RoleAssignmentType::Elected,
			);
			Ok(())
		}

		fn seat_elected_tiki(
			who: &T::AccountId,
			tiki: Tiki,
			ends_at: BlockNumberFor<T>,
		) -> Result<(), Error<T>> {
			let grace = ends_at.saturating_add(Self::election_cycle_length());

			// The raw map on purpose, unlike every authority check in this pallet. Seating and
			// vacating have to act on whoever the register physically holds, expired or not:
			// `current_holder` would report a lapsed officeholder as absent and their tiki
			// would be left behind, still in the map, for the next reader to find.
			if let Some(current) = pezpallet_tiki::TikiHolder::<T>::get(tiki) {
				if current != *who {
					pezpallet_tiki::Pezpallet::<T>::internal_revoke_role(&current, tiki)
						.map_err(|_| Error::<T>::CouldNotSeatOffice)?;
				}
			}
			if !pezpallet_tiki::UserTikis::<T>::get(who).contains(&tiki) {
				pezpallet_tiki::Pezpallet::<T>::internal_grant_role(who, tiki)
					.map_err(|_| Error::<T>::CouldNotSeatOffice)?;
			}
			pezpallet_tiki::TikiExpiry::<T>::insert(who, tiki, grace);
			pezpallet_tiki::RoleAssignmentTypeOf::<T>::insert(
				who,
				tiki,
				pezpallet_tiki::RoleAssignmentType::Elected,
			);
			// A winner gets a full period from the day they are seated, as an appointee does in
			// `seat_unique_tiki`. Without the record the silence was measured from the start of
			// the term -- and the Speaker's term is the house's, which began before any Speaker
			// was elected, so a Speaker was 'silent' the moment they took the chair and anyone
			// could vacate it, and every by-election's winner after them (L-7, 2026-10-21).
			if Self::silence_vacatable_office(&tiki).is_some() {
				let now = pezframe_system::Pezpallet::<T>::block_number();
				OfficeLastActive::<T>::insert(tiki, (who.clone(), now));
			}
			Ok(())
		}

		/// Count this term against the winner, or start their count if the office changed hands.
		fn record_consecutive_term(election_type: &ElectionType, winner: &T::AccountId) {
			let served = ConsecutiveTerms::<T>::get(election_type, winner);
			// Anyone who is not the winner has broken their run, so the map is cleared and
			// only the winner's count survives. Without this a former officeholder's tally
			// would still be standing when they ran again years later.
			let _ = ConsecutiveTerms::<T>::clear_prefix(election_type, u32::MAX, None);
			ConsecutiveTerms::<T>::insert(election_type, winner, served.saturating_add(1));
		}

		/// Move a single-holder office to `to`, removing whoever held it, in one step.
		///
		/// `internal_grant_role` refuses a unique tiki that someone else already holds, so a
		/// handover is necessarily remove-then-grant. Doing both inside one call is what makes
		/// it a handover rather than two events that might not both happen: a ballot that
		/// unseated the incumbent and then failed to seat the winner would leave the office
		/// empty and everything gated on it dead, with nothing to say why.
		/// The office an appointed role *is*. They are the same office under two names, and
		/// the register keeps only one of them.
		pub fn tiki_for_role(role: &OfficialRole) -> Tiki {
			match role {
				OfficialRole::Dadger => Tiki::Dadger,
				OfficialRole::Dozger => Tiki::Dozger,
				OfficialRole::Hiquqnas => Tiki::Hiquqnas,
				OfficialRole::Noter => Tiki::Noter,
				OfficialRole::Xezinedar => Tiki::Xezinedar,
				OfficialRole::Bacgir => Tiki::Bacgir,
				OfficialRole::GerinendeyeCavkaniye => Tiki::GerinendeyeCavkaniye,
				OfficialRole::OperatorêTorê => Tiki::OperatorêTorê,
				OfficialRole::PisporêEwlehiyaSîber => Tiki::PisporêEwlehiyaSîber,
				OfficialRole::GerinendeyeDaneye => Tiki::GerinendeyeDaneye,
				OfficialRole::Berdevk => Tiki::Berdevk,
				OfficialRole::Qeydkar => Tiki::Qeydkar,
				OfficialRole::Balyoz => Tiki::Balyoz,
				OfficialRole::Navbeynkar => Tiki::Navbeynkar,
				OfficialRole::ParêzvaneÇandî => Tiki::ParêzvaneÇandî,
				OfficialRole::Mufetîs => Tiki::Mufetîs,
				OfficialRole::KalîteKontrolker => Tiki::KalîteKontrolker,
				OfficialRole::Bazargan => Tiki::Bazargan,
				OfficialRole::RêveberêProjeyê => Tiki::RêveberêProjeyê,
				OfficialRole::Feqî => Tiki::Feqî,
				OfficialRole::Perwerdekar => Tiki::Perwerdekar,
				OfficialRole::Rewsenbîr => Tiki::Rewsenbîr,
				OfficialRole::Mamoste => Tiki::Mamoste,
				OfficialRole::Mela => Tiki::Mela,
			}
		}

		/// Whether a tiki is one of the appointed civil-service offices, as opposed to an
		/// elected seat or a badge somebody earns.
		pub fn is_appointed_office(tiki: &Tiki) -> bool {
			OfficialRole::iter_all().any(|r| Self::tiki_for_role(&r) == *tiki)
		}

		pub fn seat_unique_tiki(to: &T::AccountId, tiki: Tiki) -> DispatchResult {
			// The raw map on purpose, unlike every authority check in this pallet. Seating and
			// vacating have to act on whoever the register physically holds, expired or not:
			// `current_holder` would report a lapsed officeholder as absent and their tiki
			// would be left behind, still in the map, for the next reader to find.
			if let Some(current) = pezpallet_tiki::TikiHolder::<T>::get(tiki) {
				if current == *to {
					return Ok(());
				}
				pezpallet_tiki::Pezpallet::<T>::internal_revoke_role(&current, tiki)?;
			}
			pezpallet_tiki::Pezpallet::<T>::internal_grant_role(to, tiki)?;
			// A new holder gets a full period from the day they are seated, whatever the last
			// one did.
			if Self::silence_vacatable_office(&tiki).is_some() {
				let now = pezframe_system::Pezpallet::<T>::block_number();
				OfficeLastActive::<T>::insert(tiki, (to.clone(), now));
			}
			Ok(())
		}

		/// Appoint `to` to a single-holder office, retiring whoever the appointment replaces.
		///
		/// An appointee leaves when a successor is appointed, and leaves retired: the office
		/// moves and the one it was taken from is given `Xanenişîn`. Only an appointment does
		/// this. A dismissal empties the office without a successor and records nothing, and an
		/// elected officeholder is replaced through `seat_elected_tiki`, where a term ends.
		pub fn appoint_to_unique_office(to: &T::AccountId, tiki: Tiki) -> DispatchResult {
			// Read before the seat moves: afterwards the register no longer says who held it.
			// The raw map on purpose, as in `seat_unique_tiki`: it is that holder the seat is
			// taken from, so it is that holder who retires.
			let replaced = pezpallet_tiki::TikiHolder::<T>::get(tiki).filter(|held| held != to);
			let replaced_an_appointee = replaced.as_ref().is_some_and(|held| {
				pezpallet_tiki::RoleAssignmentTypeOf::<T>::get(held, tiki)
					!= Some(pezpallet_tiki::RoleAssignmentType::Elected)
			});

			Self::seat_unique_tiki(to, tiki)?;

			if let Some(held) = replaced.filter(|_| replaced_an_appointee) {
				pezpallet_tiki::Pezpallet::<T>::retire(&held, tiki)?;
			}
			Ok(())
		}

		/// Seat a civil-service appointee, by the rule that fits the office.
		///
		/// A single-holder office -- the Treasurer, the Ambassador -- is taken from whoever
		/// holds it, and they retire. This used to refuse instead (`RoleAlreadyFilled`), so
		/// that a second process for the same post could not overwrite the first appointee
		/// without trace. A successor is now how an appointee leaves, and the trace is the
		/// retirement and its event. An office with many holders gains one more.
		fn seat_appointed_official(to: &T::AccountId, tiki: Tiki) -> DispatchResult {
			// Checked again here for a nomination made while the office was empty and
			// completed after someone else was seated in it.
			ensure!(
				!Self::held_during_good_behaviour(&tiki)
					|| pezpallet_tiki::Pezpallet::<T>::current_holder(&tiki).as_ref() == Some(to),
				Error::<T>::OfficeHeldDuringGoodBehaviour
			);
			if pezpallet_tiki::Pezpallet::<T>::is_unique_role(&tiki) {
				Self::appoint_to_unique_office(to, tiki)
			} else {
				pezpallet_tiki::Pezpallet::<T>::internal_grant_role(to, tiki)
			}
		}

		/// The offices that can be declared empty for silence, and the election that refills
		/// each. Deliberately two: an appointed office is refilled by whoever appointed it, and
		/// the court has its own rule.
		pub fn silence_vacatable_office(office: &Tiki) -> Option<ElectionType> {
			match office {
				Tiki::Serok => Some(ElectionType::Presidential),
				Tiki::SerokiMeclise => Some(ElectionType::SpeakerElection),
				_ => None,
			}
		}

		/// The block from which an office's silence is counted.
		///
		/// The last check-in by this holder, or -- when there is none, or it belongs to someone
		/// who held the office before -- the start of the current term. A holder is never
		/// expected to have signed before they were seated.
		pub fn office_active_since(
			office: &Tiki,
			holder: &T::AccountId,
			election_type: ElectionType,
		) -> BlockNumberFor<T> {
			match OfficeLastActive::<T>::get(office) {
				Some((recorded, at)) if &recorded == holder => at,
				_ => TermEnds::<T>::get(election_type)
					.map(|ends| ends.saturating_sub(T::TermLength::get()))
					.unwrap_or_default(),
			}
		}

		/// Remove a single-holder office from whoever holds it. Empty is not an error.
		pub fn vacate_unique_tiki(tiki: Tiki) -> DispatchResult {
			// The raw map on purpose, unlike every authority check in this pallet. Seating and
			// vacating have to act on whoever the register physically holds, expired or not:
			// `current_holder` would report a lapsed officeholder as absent and their tiki
			// would be left behind, still in the map, for the next reader to find.
			match pezpallet_tiki::TikiHolder::<T>::get(tiki) {
				Some(current) => {
					pezpallet_tiki::Pezpallet::<T>::internal_revoke_role(&current, tiki)
				},
				None => Ok(()),
			}
		}

		/// Whether `tiki` is a cabinet post that `SerokWeziran` may fill.
		///
		/// The list itself belongs to `tiki`: that pallet is the register these offices are
		/// written into, and it reads the same list to refuse its own admin call for them.
		/// Two copies would be free to drift, and the drift would show up as an office the
		/// Prime Minister may fill but the register will not accept -- or worse, the reverse.
		pub fn is_cabinet_tiki(tiki: &Tiki) -> bool {
			pezpallet_tiki::Pezpallet::<T>::is_cabinet_tiki(tiki)
		}

		/// Ask the treasury chain to pay `amount` to `beneficiary` from the government pot.
		///
		/// Sent unpaid for the same reason as the population report: this is a sibling system
		/// chain, and a payment Parliament has approved should not fail because a sovereign
		/// account was short of fees.
		/// Tell the airdrop pot's chain to pay.
		///
		/// `pezpallet_treasury::spend` on the pot's instance. Four arguments and each one is
		/// load-bearing in a way the compiler cannot see from here:
		///
		/// - `asset_kind` is `()` -- the pot holds the native token and nothing else.
		/// - `amount` is **compact**, unlike `spend_from_government_pot` next door. That is
		///   not a style difference: the treasury's `spend` declares `#[pezpallet::compact]`,
		///   and sending it at full width decodes as a different value on the other side.
		/// - `beneficiary` is a lookup, and this chain's runtime uses `IdentityLookup`, so the
		///   account id goes on the wire as itself.
		/// - `valid_from` is `None`: the wait already happened here, and asking the other
		///   chain to wait again would put the same delay in two places where only one of them
		///   is the one anybody reads.
		///
		/// `OriginKind::Xcm` so the pot sees this chain speaking as itself, which is what its
		/// `EnsureXcm<Equals<PeopleLocation>>` accepts.
		fn send_airdrop_spend(beneficiary: &T::AccountId, amount: u128) -> Result<(), SendError> {
			let call = (
				T::AirdropPotPalletIndex::get(),
				TREASURY_SPEND_CALL_INDEX,
				(),
				codec::Compact(amount),
				beneficiary,
				Option::<BlockNumberFor<T>>::None,
			)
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
			T::XcmSender::deliver(ticket).map(|_| ())
		}

		/// Note that this citizen is still here.
		///
		/// Called from every path the register counts as participation, and it does two things
		/// at once on purpose: it records the moment, and it undoes dormancy. A citizen who
		/// votes is in the electorate again from that vote, without anybody having to notice
		/// them or call anything.
		pub fn note_governance_activity(who: &T::AccountId) {
			LastSeenInGovernance::<T>::insert(who, pezframe_system::Pezpallet::<T>::block_number());
			if Dormant::<T>::take(who).is_some() {
				DormantCount::<T>::mutate(|n| *n = n.saturating_sub(1));
				Self::deposit_event(Event::CitizenIsCountedAgain { who: who.clone() });
			}
		}

		/// The last block this citizen was seen taking part, or the day they were admitted.
		pub fn last_seen_in_governance(who: &T::AccountId) -> BlockNumberFor<T> {
			LastSeenInGovernance::<T>::get(who).unwrap_or_else(|| {
				pezpallet_identity_kyc::CitizenSince::<T>::get(who).unwrap_or_default()
			})
		}

		/// The electorate a referendum is measured against: the roll, less the dormant.
		///
		/// Dormancy subtracts from the denominator and from nothing else. A dormant citizen
		/// keeps the NFT, the standing, the offices and the vote; what they stop doing is
		/// making everybody else's question harder to carry.
		pub fn active_electorate() -> u32 {
			pezpallet_identity_kyc::Pezpallet::<T>::citizen_count()
				.saturating_sub(DormantCount::<T>::get())
		}

		/// What the airdrop has spent recently, with the drain applied.
		///
		/// Never reads `AirdropSpent` raw. The stored number is the level at the moment it was
		/// written; what matters is the level now, and between the two is however long nobody
		/// has spent anything.
		pub fn airdrop_spent_recently() -> u128 {
			use pezsp_runtime::SaturatedConversion;
			let window: u128 = T::AirdropWindow::get().saturated_into::<u128>();
			if window == 0 {
				return 0;
			}
			let elapsed: u128 = pezframe_system::Pezpallet::<T>::block_number()
				.saturating_sub(AirdropSpentAt::<T>::get())
				.saturated_into::<u128>();
			if elapsed >= window {
				return 0;
			}
			// Drains to nothing over one window. Multiply before dividing, or a small elapsed
			// fraction rounds to zero drain and the bucket never empties.
			AirdropSpent::<T>::get()
				.saturating_mul(window.saturating_sub(elapsed))
				.checked_div(window)
				.unwrap_or(0)
		}

		/// Does this payment need the Treasurer's signature and the wait?
		///
		/// Two ways to be large and either is enough: the payment on its own, or the payment on
		/// top of what has been paid lately. The second is the one that had no answer.
		pub fn airdrop_needs_the_treasurer(amount: u128) -> bool {
			amount > T::AirdropCeiling::get()
				|| Self::airdrop_spent_recently().saturating_add(amount)
					> T::AirdropWindowCeiling::get()
		}

		/// Record a payment against the window.
		fn note_airdrop_paid(amount: u128) {
			let level = Self::airdrop_spent_recently().saturating_add(amount);
			AirdropSpent::<T>::put(level);
			AirdropSpentAt::<T>::put(pezframe_system::Pezpallet::<T>::block_number());
		}

		/// Ask the relay to put a call hash on its whitelist.
		///
		/// `DescendOrigin` is the whole message. Without it the relay sees this chain speaking
		/// as itself, which is the origin its register-as-root converter answers, and the court
		/// would be asking for the relay's constitution rather than for its whitelist. With it
		/// the origin is the judicial body of this chain, which the relay converts for this one
		/// pallet and nothing else.
		///
		/// It comes *after* `UnpaidExecution` and that order is load-bearing. The relay's
		/// barrier computes the origin from any leading `DescendOrigin` before it checks
		/// whether the sender may skip the fee, so descending first would present it with
		/// a plurality where it expects a bare system teyrchain, and the message would be
		/// refused before the origin was ever judged.
		fn send_whitelist_to_relay(call_hash: T::Hash) -> Result<(), SendError> {
			let call =
				(T::RelayWhitelistPalletIndex::get(), WHITELIST_CALL_INDEX, call_hash).encode();

			let message = Xcm(vec![
				UnpaidExecution { weight_limit: Unlimited, check_origin: None },
				DescendOrigin([Plurality { id: BodyId::Judicial, part: BodyPart::Voice }].into()),
				Transact {
					origin_kind: OriginKind::Xcm,
					fallback_max_weight: None,
					call: call.into(),
				},
			]);

			let (ticket, _) =
				T::XcmSender::validate(&mut Some(Location::parent()), &mut Some(message))?;
			T::XcmSender::deliver(ticket).map(|_| ())
		}

		/// Ask the presale pot to pay.
		///
		/// The same treasury call as the airdrop's, addressed to a different pallet index --
		/// the instances share the pallet's call enum, so the call index is the same for both
		/// and only `PresalePotPalletIndex` distinguishes them. Get that wrong and the spend
		/// is paid out of whichever pot sits at the number.
		///
		/// `valid_from` is `None`: the wait already happened here. It cannot be used for the
		/// lock because it is the other chain's block height and this chain cannot read it.
		fn send_presale_spend(beneficiary: &T::AccountId, amount: u128) -> Result<(), SendError> {
			let call = (
				T::PresalePotPalletIndex::get(),
				TREASURY_SPEND_CALL_INDEX,
				(),
				codec::Compact(amount),
				beneficiary,
				Option::<BlockNumberFor<T>>::None,
			)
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
			T::XcmSender::deliver(ticket).map(|_| ())
		}

		fn send_government_spend(
			beneficiary: &T::AccountId,
			amount: u128,
		) -> Result<(), SendError> {
			// `spend_from_government_pot` takes a plain `Balance`, not a compact one, so the
			// amount goes on the wire at full width. A compact here decodes as a different
			// call on the other side -- and nothing reports it, because the budget below is
			// already docked by the time the message is refused.
			let call = (
				T::TreasuryPalletIndex::get(),
				SPEND_FROM_GOVERNMENT_POT_CALL_INDEX,
				beneficiary,
				amount,
			)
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

		/// Put the new emission rate on the wire.
		///
		/// `RuntimeParameters::Hez(hez::Parameters::InflationRate(key, Some(rate)))`, addressed
		/// by index because this chain cannot name the other chain's types. The key is a unit
		/// struct and contributes no bytes. `the_emission_call_encodes_the_way_welati_builds_it`
		/// on the treasury chain pins this, for the same reason the treasury call has a pin:
		/// nothing here fails if the encoding drifts -- the `Transact` simply does not decode,
		/// while this chain has already recorded the change.
		fn send_emission_rate(rate: pezsp_runtime::Perbill) -> Result<(), SendError> {
			let call = (
				T::ParametersPalletIndex::get(),
				SET_PARAMETER_CALL_INDEX,
				HEZ_PARAMETERS_VARIANT,
				INFLATION_RATE_VARIANT,
				Some(rate),
			)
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

		/// Tell the treasury chain that the population threshold has been reached.
		///
		/// The message is an unpaid `Transact`: this chain is a sibling system chain, so the
		/// Asset Hub's barrier lets its instructions through without buying execution. Sending
		/// it as a paid message instead would mean the state's own report could be lost
		/// because a sovereign account somewhere ran short.
		fn report_population_threshold_reached() -> Result<(), SendError> {
			let call = (T::TreasuryPalletIndex::get(), ACTIVATE_DISTRIBUTION_CALL_INDEX).encode();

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

		/// Calculate voting threshold
		/// Open a proposal for the house to vote on, and return its id.
		///
		/// Shared by `submit_proposal` and `propose_presale`, which differ only in who may
		/// call them: one asks `can_propose`, the other asks whether the caller holds the
		/// finance portfolio. What follows the authority check is the same proposal, counted
		/// by the same tally, closed by the same `finalize_proposal` -- and it has to be, or
		/// the chain would hold two records of one vote and eventually disagree with itself.
		///
		/// Authorisation is the caller's to establish. This writes the record.
		fn open_proposal(
			proposer: T::AccountId,
			title: BoundedVec<u8, ConstU32<100>>,
			description: BoundedVec<u8, ConstU32<1000>>,
			decision_type: CollectiveDecisionType,
			priority: ProposalPriority,
			budget_amount: Option<u128>,
		) -> Result<u32, DispatchError> {
			OpenProposalsOf::<T>::try_mutate(&proposer, |n| -> DispatchResult {
				ensure!(*n < MAX_OPEN_PROPOSALS_PER_PROPOSER, Error::<T>::TooManyOpenProposals);
				*n = n.saturating_add(1);
				Ok(())
			})?;

			let proposal_id = NextProposalId::<T>::get();
			NextProposalId::<T>::put(proposal_id.saturating_add(1));

			let current_block = <pezframe_system::Pezpallet<T>>::block_number();
			let voting_starts_at = current_block + T::ProposalVotingDelay::get();
			let expires_at = voting_starts_at + T::ElectionPeriod::get();

			ActiveProposals::<T>::insert(
				proposal_id,
				CollectiveProposal {
					proposal_id,
					proposer: proposer.clone(),
					title,
					description,
					proposed_at: current_block,
					voting_starts_at,
					expires_at,
					decision_type,
					status: ProposalStatus::Active,
					aye_votes: 0,
					nay_votes: 0,
					abstain_votes: 0,
					threshold: Self::get_voting_threshold(&decision_type),
					votes_cast: 0,
					priority,
					budget_amount,
				},
			);

			Self::deposit_event(Event::ProposalSubmitted {
				proposal_id,
				proposer,
				decision_type,
				voting_deadline: expires_at,
			});

			Ok(proposal_id)
		}

		fn get_voting_threshold(decision_type: &CollectiveDecisionType) -> u32 {
			match decision_type {
				CollectiveDecisionType::ParliamentSimpleMajority => {
					(T::ParliamentSize::get() / 2) + 1
				},
				CollectiveDecisionType::ParliamentSuperMajority => {
					(T::ParliamentSize::get() * 2) / 3
				},
				CollectiveDecisionType::ParliamentAbsoluteMajority => {
					(T::ParliamentSize::get() * 3) / 4
				},
				_ => T::ParliamentSize::get() / 2 + 1,
			}
		}
	}
}

// ====== ORIGIN IMPLEMENTATIONS ======

/// For Serok origin check
pub struct EnsureSerok<T>(pezsp_std::marker::PhantomData<T>);

impl<T: pezpallet::Config> EnsureOrigin<<T as pezframe_system::Config>::RuntimeOrigin>
	for EnsureSerok<T>
{
	type Success = T::AccountId;

	fn try_origin(
		o: <T as pezframe_system::Config>::RuntimeOrigin,
	) -> Result<Self::Success, <T as pezframe_system::Config>::RuntimeOrigin> {
		match o.clone().into() {
			Ok(pezframe_system::RawOrigin::Signed(who)) => {
				if let Some(current_serok) =
					pezpallet_tiki::Pezpallet::<T>::current_holder(&Tiki::Serok)
				{
					if who == current_serok {
						return Ok(who);
					}
				}
				Err(o)
			},
			_ => Err(o),
		}
	}

	#[cfg(feature = "runtime-benchmarks")]
	fn try_successful_origin() -> Result<<T as pezframe_system::Config>::RuntimeOrigin, ()> {
		let serok_account: T::AccountId = pezframe_benchmarking::account("serok", 0, 0);
		Ok(pezframe_system::RawOrigin::Signed(serok_account).into())
	}
}

// ====== HELPER FUNCTIONS FOR FEE EXEMPTION ======

impl<T: Config> Pezpallet<T> {
	/// Check if an account is any type of governance member
	/// Used for fee exemption in governance-related transactions
	pub fn is_governance_member(who: &T::AccountId) -> bool {
		Self::is_serok(who)
			|| Self::is_parliament_member(who)
			|| Self::is_diwan_member(who)
			|| Self::is_minister(who)
	}

	/// Check if account is Serok (President)
	pub fn is_serok(who: &T::AccountId) -> bool {
		pezpallet_tiki::Pezpallet::<T>::current_holder(&Tiki::Serok)
			.map(|serok| &serok == who)
			.unwrap_or(false)
	}

	/// Check if account is a Parliament member
	/// Is there a seat for this person on the President's side of the bench?
	fn a_court_seat_is_open_for(who: &T::AccountId) -> DispatchResult {
		let bench = DiwanMembers::<T>::get();
		ensure!(!bench.iter().any(|member| &member.account == who), Error::<T>::AlreadyOnTheCourt);

		let appointed = bench
			.iter()
			.filter(|member| matches!(member.appointed_by, AppointmentAuthority::President(_)))
			.count() as u32;
		ensure!(
			appointed < T::DiwanSize::get().saturating_sub(T::DiwanElectedSeats::get()),
			Error::<T>::AppointedCourtSeatsAreFull
		);

		ensure!(Self::qualifies_for_an_appointed_seat(who), Error::<T>::NotQualifiedForTheCourt);
		Ok(())
	}

	/// Does this office need the confirming body's consent?
	///
	/// The legislature's answer where it has given one, the founding rule otherwise.
	pub fn confirmation_is_required(role: &OfficialRole) -> bool {
		Self::counts_toward_standing(role)
			|| ConfirmationRequired::<T>::get(role)
				.unwrap_or_else(|| role.requires_parliament_approval())
	}

	/// A single-holder office that only the court removes, and somebody is in it.
	pub fn held_during_good_behaviour(tiki: &Tiki) -> bool {
		pezpallet_tiki::Pezpallet::<T>::is_unique_role(tiki)
			&& pezpallet_tiki::Pezpallet::<T>::removal_of(tiki)
				== pezpallet_tiki::Removal::ByTheCourt
			&& pezpallet_tiki::Pezpallet::<T>::current_holder(tiki).is_some()
	}

	/// Whether the office adds to its holder's standing -- the tiki register's own answer.
	pub fn counts_toward_standing(role: &OfficialRole) -> bool {
		pezpallet_tiki::Pezpallet::<T>::counts_toward_standing(&Self::tiki_for_role(role))
	}

	/// Spend one place under `MaxAppointedRewsenbir`, at the moment the title is granted.
	///
	/// Checked here as well as at nomination because both bodies that can complete an
	/// appointment end up here, and nominations can outnumber the places left.
	fn count_an_appointed_rewsenbir(role: &OfficialRole) -> Result<(), Error<T>> {
		if *role != OfficialRole::Rewsenbîr {
			return Ok(());
		}
		let appointed = AppointedRewsenbirCount::<T>::get();
		ensure!(
			appointed < T::MaxAppointedRewsenbir::get(),
			Error::<T>::AppointedRewsenbirLimitReached
		);
		AppointedRewsenbirCount::<T>::put(appointed.saturating_add(1));
		Ok(())
	}

	/// Everyone who may vote now on a proposal of `decision_type`: at most the house and the
	/// President.
	pub fn sitting_voters(decision_type: &CollectiveDecisionType) -> Vec<T::AccountId> {
		let house = || {
			ParliamentMembers::<T>::get()
				.into_iter()
				.map(|member| member.account)
				.filter(|who| pezpallet_tiki::Pezpallet::<T>::has_tiki(who, &Tiki::Parlementer))
		};
		let serok = || pezpallet_tiki::Pezpallet::<T>::current_holder(&Tiki::Serok).into_iter();
		match decision_type {
			CollectiveDecisionType::ParliamentSimpleMajority
			| CollectiveDecisionType::ParliamentSuperMajority
			| CollectiveDecisionType::ParliamentAbsoluteMajority
			| CollectiveDecisionType::VetoOverride => house().collect(),
			CollectiveDecisionType::ExecutiveDecision => serok().collect(),
			CollectiveDecisionType::HybridDecision => {
				let mut all: Vec<T::AccountId> = house().collect();
				for s in serok() {
					if !all.contains(&s) {
						all.push(s);
					}
				}
				all
			},
		}
	}

	/// On the roll and still holding the seat. The roll alone used to answer, and a seat whose
	/// term had run out, or that a path other than the court's took away, left its holder voting.
	pub fn is_parliament_member(who: &T::AccountId) -> bool {
		ParliamentMembers::<T>::get().iter().any(|member| &member.account == who)
			&& pezpallet_tiki::Pezpallet::<T>::has_tiki(who, &Tiki::Parlementer)
	}

	/// Does this account sit on the court in one of the President's seats?
	pub fn holds_an_appointed_seat(who: &T::AccountId) -> bool {
		DiwanMembers::<T>::get().iter().any(|member| {
			&member.account == who
				&& !matches!(member.appointed_by, AppointmentAuthority::Parliament)
		})
	}

	/// Check if account is a Diwan member
	pub fn is_diwan_member(who: &T::AccountId) -> bool {
		DiwanMembers::<T>::get().iter().any(|member| &member.account == who)
	}

	/// Whether `nominate_official` will take this name from this nominator: the nominee is
	/// somebody else and a citizen, the office is one that is filled by nomination and by
	/// this nominator, the name is not already put forward for it, and the nominator has
	/// room for another open nomination. The fee exemption asks this, so a nomination that
	/// is about to be refused pays.
	pub fn nomination_is_admissible(
		nominator: &T::AccountId,
		nominee: &T::AccountId,
		role: &OfficialRole,
	) -> bool {
		// Every refusal the call can make for the name it was given is listed here. One
		// left out is a call that fails for free, as often as its sender likes.
		let title_is_open = *role != OfficialRole::Rewsenbîr
			|| (pezpallet_tiki::Pezpallet::<T>::has_tiki(nominator, &Tiki::WezireBelaw)
				&& AppointedRewsenbirCount::<T>::get() < T::MaxAppointedRewsenbir::get());
		nominator != nominee
			&& title_is_open
			&& !Self::held_during_good_behaviour(&Self::tiki_for_role(role))
			&& pezpallet_tiki::Pezpallet::<T>::citizen_nft(nominee).is_some()
			&& !PendingNominations::<T>::contains_key(role, nominee)
			&& OpenNominationsOf::<T>::get(nominator) < MAX_OPEN_NOMINATIONS_PER_NOMINATOR
	}

	/// A nomination has run its course, into an appointment or into nothing: it is pending
	/// no longer and its nominator has the room back.
	fn nomination_is_settled(process: &AppointmentProcess<T>) {
		PendingNominations::<T>::remove(process.position, &process.nominee);
		OpenNominationsOf::<T>::mutate_exists(&process.nominating_minister, |n| {
			*n = n.unwrap_or(0).checked_sub(1).filter(|left| *left > 0);
		});
	}

	/// Check if account is a Minister.
	///
	/// Reads the tiki, which is the only record of who holds a portfolio. There used to be a
	/// separate map here as well; nothing ever wrote to it, so this answered false for
	/// everyone and quietly disabled every authority check built on it. The map is gone --
	/// do not reintroduce one. An office recorded in two places is an office whose holder
	/// depends on who is asking.
	pub fn is_minister(who: &T::AccountId) -> bool {
		pezpallet_tiki::UserTikis::<T>::get(who)
			.iter()
			.any(Pezpallet::<T>::is_cabinet_tiki)
	}

	/// Check if account is an Official (non-minister appointed position)
	pub fn is_official(who: &T::AccountId) -> bool {
		pezpallet_tiki::UserTikis::<T>::get(who)
			.iter()
			.any(|t| Self::is_appointed_office(t))
	}
}
