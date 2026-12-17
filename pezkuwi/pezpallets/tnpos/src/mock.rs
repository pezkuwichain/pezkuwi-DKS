// This file is part of PezkuwiChain.

// Copyright (C) Dijital Kurdistan Tech Institute
// SPDX-License-Identifier: Apache-2.0

//! Test runtime for pezpallet-tnpos.

use crate as pezpallet_tnpos;
use core::cell::RefCell;
use pezframe_support::{
	construct_runtime, derive_impl, parameter_types, traits::ConstU32, BoundedVec,
};
use pezkuwi_tnpos_primitives::{scores::ScoreSnapshot, StratumConfig, StratumId};
use pezsp_runtime::BuildStorage;
use std::collections::BTreeMap;

pub type AccountId = u64;
pub type BlockNumber = u64;

pub const ALICE: AccountId = 1;
pub const BOB: AccountId = 2;

construct_runtime!(
	pub enum Test {
		System: pezframe_system,
		Tnpos: pezpallet_tnpos,
	}
);

#[derive_impl(pezframe_system::config_preludes::TestDefaultConfig)]
impl pezframe_system::Config for Test {
	type Block = pezframe_system::mocking::MockBlock<Test>;
	type AccountId = AccountId;
	type Lookup = pezsp_runtime::traits::IdentityLookup<AccountId>;
}

parameter_types! {
	pub const TenurePeriod: BlockNumber = 1_000;
	pub const LotteryTrustFloor: u128 = 40;
	pub const InfrastructureSessions: u32 = 12;
	pub const InfrastructureWindow: u32 = 240;
	pub const CoFailureGroup: u32 = 3;
	pub const CoFailureRepeats: u32 = 3;
	pub const MaxScoreAge: BlockNumber = 100;
	pub const EraLength: BlockNumber = 50;
	pub const MaxPoolSize: u32 = 2_000;
	pub const MaxBonded: u32 = 2_000;
}

// Scores are set directly by tests. Nothing here reaches another chain: the real source is
// XCM from the People chain and is M7.1, which is why the runtime still runs on stubs.
thread_local! {
	static SCORES: RefCell<BTreeMap<(AccountId, u8), (u128, BlockNumber)>> =
		RefCell::new(BTreeMap::new());
}

const TRUST: u8 = 0;
const TIKI: u8 = 1;
const PERWERDE: u8 = 2;
const REFERRAL: u8 = 3;
const STAKING: u8 = 4;

fn put_score(who: AccountId, kind: u8, value: u128, at: BlockNumber) {
	SCORES.with(|s| s.borrow_mut().insert((who, kind), (value, at)));
}

pub fn set_perwerde(who: AccountId, v: u128) {
	put_score(who, PERWERDE, v, System::block_number());
}

pub fn set_perwerde_at(who: AccountId, v: u128, at: BlockNumber) {
	put_score(who, PERWERDE, v, at);
}

/// Put `who` in the pool. Contributing to the seed requires membership, so any test that
/// exercises the seed needs this first.
pub fn join_pool(who: AccountId) {
	put_score(who, PERWERDE, 1_000, System::block_number());
	ensure_has_keys(who);
	assert!(Tnpos::join(RuntimeOrigin::signed(who), StratumId::Perwerde).is_ok());
}

pub fn set_tiki(who: AccountId, v: u128) {
	put_score(who, TIKI, v, System::block_number());
}

/// An account holding office tikis and nothing else.
///
/// `tiki_of` excludes office tikis, so it reads zero. That exclusion is what keeps the Tiki
/// stratum independent of Meclis; without it the two gates would collapse into one and the
/// security arithmetic would be describing a chain that does not exist.
pub fn set_office_tiki_only(who: AccountId) {
	put_score(who, TIKI, 0, System::block_number());
	put_score(who, TRUST, 1_000, System::block_number());
}

/// Set this account's trust standing, for the strata that read it.
pub fn set_trust(who: AccountId, v: u128) {
	put_score(who, TRUST, v, System::block_number());
}

/// Advance the block number, running `on_initialize` at every step.
pub fn run_to_block(n: BlockNumber) {
	use pezframe_support::traits::OnInitialize;
	while System::block_number() < n {
		let next = System::block_number() + 1;
		System::set_block_number(next);
		Tnpos::on_initialize(next);
		// What the runtime does in every block's inherent: note the relay's randomness.
		Tnpos::note_relay_entropy(pezsp_io::hashing::blake2_256(&next.to_le_bytes()));
	}
}

/// Jump to block `n` as if an era had just turned there, so the pool is open.
///
/// For tests about something other than the draw that move the clock a long way at once: the
/// pool is closed from a third of the way through an era until it turns, and a bare jump would
/// land inside that.
pub fn jump_to(n: BlockNumber) {
	System::set_block_number(n);
	pezpallet_tnpos::EraStart::<Test>::put(n);
}

/// Register `who`'s keys the way a validator does, straight into the pallet's own register.
///
/// This used to write a thread-local set of its own, and that was a second answer to a
/// question the pallet already holds -- `join` read the pallet's register and the helper wrote
/// somewhere else, so a test could set up an account the pallet would still refuse. Writing
/// here means the mock and the runtime agree by construction rather than by habit.
///
/// Nothing has keys by default, so any test expecting `join` or a draw to succeed calls this.
pub fn ensure_has_keys(who: AccountId) {
	let keys: BoundedVec<u8, ConstU32<512>> =
		mock_keys(who).try_into().expect("mock keys fit the bound");
	pezpallet_tnpos::RelayKeys::<Test>::insert(who, keys);
}

/// Deregister `who`'s keys, as if they had purged them after joining the pool.
pub fn remove_keys(who: AccountId) {
	pezpallet_tnpos::RelayKeys::<Test>::remove(who);
}

thread_local! {
	/// Whether the mock's sender refuses. Default is to succeed, so no existing test changes.
	///
	/// A hidden flag is worse than a second type, and a second type is what I tried first --
	/// but `Config` is singular, so a runtime cannot hold both. The flag is reset by
	/// `ExtBuilder`, so a test that does not set it cannot inherit it from one that did.
	pub static SEND_FAILS: RefCell<bool> = const { RefCell::new(false) };

	/// How many key registrations reached the relay -- each one an unpaid upward message.
	pub static KEYS_SENT: RefCell<u32> = const { RefCell::new(0) };

	/// Every committee handed to the sender, in order. Recorded even when the send fails, so
	/// a test can tell "was not delivered" from "was never offered" -- two very different
	/// faults that look identical from the relay's side.
	pub static EXPORTED: RefCell<Vec<(u32, Vec<AccountId>)>> = const { RefCell::new(Vec::new()) };
}

pub struct MockSender;
impl pezpallet_tnpos::SendCommitteeToRelay<AccountId> for MockSender {
	fn send(era: u32, committee: alloc::vec::Vec<AccountId>) -> Result<(), ()> {
		EXPORTED.with(|e| e.borrow_mut().push((era, committee)));
		if SEND_FAILS.with(|f| *f.borrow()) {
			Err(())
		} else {
			Ok(())
		}
	}
}

impl pezpallet_tnpos::SendKeysToRelay<AccountId> for MockSender {
	fn set_keys(_: &AccountId, _: alloc::vec::Vec<u8>) -> Result<(), ()> {
		if SEND_FAILS.with(|f| *f.borrow()) {
			Err(())
		} else {
			KEYS_SENT.with(|n| *n.borrow_mut() += 1);
			Ok(())
		}
	}
	fn purge_keys(_: &AccountId) -> Result<(), ()> {
		if SEND_FAILS.with(|f| *f.borrow()) {
			Err(())
		} else {
			Ok(())
		}
	}
}

/// Well-formed mock relay keys for `who`, and the proof that goes with them.
///
/// `UintAuthorityId` signs by pairing its own id with the message, so a valid proof is the
/// key's id together with the encoded account it claims. Built the same way the real thing is
/// -- the account is what is signed over -- so a proof made for one account does not verify
/// for another, which is what `the_proof_has_to_belong_to_the_account_offering_it` rests on.
pub fn mock_keys(who: AccountId) -> alloc::vec::Vec<u8> {
	use codec::Encode;
	MockRelayKeys { dummy: pezsp_runtime::testing::UintAuthorityId(who) }.encode()
}

pub fn mock_proof(who: AccountId) -> alloc::vec::Vec<u8> {
	use codec::Encode;
	// The proof decodes as a tuple of one signature per key, and a one-element tuple encodes
	// as the element itself -- so with a single key in the mirror it is one signature over the
	// encoded owner.
	pezsp_runtime::testing::TestSignature(who, who.encode()).encode()
}

// `HasSessionKeys` is bound to the pallet itself, here and in the runtime: the register lives
// in the pallet, so anything else answering this question is a second opinion about a fact it
// already holds. The trait stays for the shape, not for a second implementation.

fn read_score(who: &AccountId, kind: u8) -> ScoreSnapshot<BlockNumber> {
	SCORES
		.with(|s| s.borrow().get(&(*who, kind)).copied())
		.map(|(value, last_updated)| ScoreSnapshot { value, last_updated })
		.unwrap_or(ScoreSnapshot { value: 0, last_updated: System::block_number() })
}

pub struct MockScores;
thread_local! {
	/// Who sits in the house, for the stratum that reads it.
	pub static MECLIS: core::cell::RefCell<alloc::vec::Vec<AccountId>> =
		const { core::cell::RefCell::new(alloc::vec::Vec::new()) };
	/// Who sits on the court, for the stratum that reads it.
	pub static DIWAN: core::cell::RefCell<alloc::vec::Vec<AccountId>> =
		const { core::cell::RefCell::new(alloc::vec::Vec::new()) };
	/// Attested regions, for the stratum that rotates across them.
	pub static REGIONS: core::cell::RefCell<alloc::vec::Vec<(AccountId, u8)>> =
		const { core::cell::RefCell::new(alloc::vec::Vec::new()) };
}

impl pezkuwi_tnpos_primitives::scores::ScoreProvider<AccountId, BlockNumber> for MockScores {
	fn is_meclis_member(who: &AccountId) -> bool {
		MECLIS.with(|m| m.borrow().contains(who))
	}

	fn is_diwan_member(who: &AccountId) -> bool {
		DIWAN.with(|d| d.borrow().contains(who))
	}

	fn region_of(who: &AccountId) -> Option<u8> {
		REGIONS.with(|r| r.borrow().iter().find(|(a, _)| a == who).map(|(_, x)| *x))
	}

	fn trust_of(who: &AccountId) -> ScoreSnapshot<BlockNumber> {
		read_score(who, TRUST)
	}
	fn tiki_of(who: &AccountId) -> ScoreSnapshot<BlockNumber> {
		read_score(who, TIKI)
	}
	fn perwerde_of(who: &AccountId) -> ScoreSnapshot<BlockNumber> {
		read_score(who, PERWERDE)
	}
	fn referral_of(who: &AccountId) -> ScoreSnapshot<BlockNumber> {
		read_score(who, REFERRAL)
	}
	fn staking_of(who: &AccountId) -> ScoreSnapshot<BlockNumber> {
		read_score(who, STAKING)
	}
}

pezsp_runtime::impl_opaque_keys! {
	pub struct MockRelayKeys {
		pub dummy: pezsp_runtime::testing::UintAuthorityId,
	}
}

impl pezpallet_tnpos::Config for Test {
	type WeightInfo = ();
	type Sortition = crate::seed::CommitRevealSortition<Test>;
	type Scores = MockScores;
	type TenurePeriod = TenurePeriod;
	type LotteryTrustFloor = LotteryTrustFloor;
	type PerformanceOrigin = pezframe_system::EnsureRoot<AccountId>;
	type InfrastructureSessions = InfrastructureSessions;
	type InfrastructureWindow = InfrastructureWindow;
	type CoFailureGroup = CoFailureGroup;
	type CoFailureRepeats = CoFailureRepeats;
	type HasSessionKeys = Tnpos;
	// A one-field mirror: the tests are about who may join and who gets seated, not about the
	// relay's key layout. The real mirror is checked against the relay's own definition in the
	// runtime tests, which is the only place both are visible.
	type RelaySessionKeys = MockRelayKeys;
	// Succeeds unless `SEND_FAILS` says otherwise; the reverting case has its own test.
	type SendKeysToRelay = MockSender;
	type SendCommitteeToRelay = MockSender;
	type ManagerOrigin = pezframe_system::EnsureRoot<AccountId>;
	type MaxScoreAge = MaxScoreAge;
	type EraLength = EraLength;
	type MaxPoolSize = MaxPoolSize;
	type BondOrigin = pezframe_system::EnsureRoot<AccountId>;
	type MaxBonded = MaxBonded;
	#[cfg(feature = "runtime-benchmarks")]
	type BenchmarkHelper = BenchHelper;
	#[cfg(feature = "runtime-benchmarks")]
	type BondBenchmarkHelper = RootReportsBonds;
}

#[cfg(feature = "runtime-benchmarks")]
pub struct RootReportsBonds;
#[cfg(feature = "runtime-benchmarks")]
impl pezpallet_tnpos::BondBenchmarkSetup<RuntimeOrigin> for RootReportsBonds {
	fn bond_origin() -> RuntimeOrigin {
		RuntimeOrigin::root()
	}
}

#[cfg(feature = "runtime-benchmarks")]
pub struct BenchHelper;
#[cfg(feature = "runtime-benchmarks")]
impl pezpallet_tnpos::BenchmarkHelper<AccountId> for BenchHelper {
	/// Pass `stratum`'s own gate, as the runtime's helper does. It used to give trust and
	/// nothing else, which passes no gate the benchmarks join -- they join Meclis, a seat --
	/// so six of the pallet's benchmark tests failed and no one ran them to see it.
	fn make_eligible(who: &AccountId, stratum: StratumId) {
		let now = System::block_number();
		put_score(*who, TRUST, 1_000, now);
		match stratum {
			StratumId::Stake => put_score(*who, STAKING, 1_000, now),
			StratumId::Perwerde => put_score(*who, PERWERDE, 1_000, now),
			StratumId::Tiki => put_score(*who, TIKI, 1_000, now),
			StratumId::Meclis => seat_in_meclis(*who),
			StratumId::Divan => seat_on_the_diwan(*who),
			// Spread across all six, as the rotation needs.
			StratumId::Geography => attest_region(*who, (*who % 6) as u8),
			StratumId::Infrastructure => credit_sessions(*who, u32::MAX),
			StratumId::Tenure | StratumId::WelatiLottery => {},
		}
		// `do_join` also requires session keys; arrange them here so this mirrors what
		// the runtime's own `BenchmarkHelper` guarantees.
		ensure_has_keys(*who);
	}

	/// A key id of its own, so the keys differ from the ones `make_eligible` registered.
	fn relay_keys(who: &AccountId) -> (Vec<u8>, Vec<u8>) {
		use codec::Encode;
		let id = who.saturating_add(1_000_000);
		(
			MockRelayKeys { dummy: pezsp_runtime::testing::UintAuthorityId(id) }.encode(),
			pezsp_runtime::testing::TestSignature(id, who.encode()).encode(),
		)
	}

	fn ensure_relay_reachable() {}
}

/// The nine strata at their specified sizes, at the design's floor. `FloorTooLow` refuses
/// anything under `MIN_ELIGIBLE_PER_STRATUM`, so tests populate with `fill_every_stratum`
/// rather than lowering the floor to make small pools convenient.
pub fn nine_strata() -> Vec<StratumConfig> {
	StratumId::ALL
		.iter()
		.map(|&id| StratumConfig {
			id,
			seats: 3,
			// Per stratum, exactly as the runtime genesis builds it. A flat floor here made
			// the mock disagree with every real chain about the court, whose floor is its
			// seat count.
			min_eligible: pezkuwi_tnpos_primitives::invariant::min_eligible_for(id),
		})
		.collect()
}

pub fn new_test_ext() -> pezsp_io::TestExternalities {
	new_test_ext_with_strata(9)
}

/// Build genesis with the first `n` strata. Fewer than five must panic in `build`.
pub fn new_test_ext_with_strata(n: usize) -> pezsp_io::TestExternalities {
	// Reset the thread-locals: these outlive a single test in the same thread, and a flag left
	// on by one test is a failure that appears in another.
	SEND_FAILS.with(|f| *f.borrow_mut() = false);
	EXPORTED.with(|e| e.borrow_mut().clear());
	let mut t = pezframe_system::GenesisConfig::<Test>::default().build_storage().unwrap();
	pezpallet_tnpos::GenesisConfig::<Test> {
		strata: nine_strata().into_iter().take(n).collect(),
		members: Vec::new(),
	}
	.assimilate_storage(&mut t)
	.unwrap();
	let mut ext = pezsp_io::TestExternalities::new(t);
	ext.execute_with(|| System::set_block_number(1));
	ext
}

/// Seat this account in the house, for the stratum that reads it.
pub fn seat_in_meclis(who: AccountId) {
	MECLIS.with(|m| {
		let mut m = m.borrow_mut();
		if !m.contains(&who) {
			m.push(who);
		}
	});
}

/// Seat this account on the court, for the stratum that reads it.
pub fn seat_on_the_diwan(who: AccountId) {
	DIWAN.with(|d| {
		let mut d = d.borrow_mut();
		if !d.contains(&who) {
			d.push(who);
		}
	});
}

/// Attest this account's region, for the stratum that reads it.
pub fn attest_region(who: AccountId, region: u8) {
	REGIONS.with(|r| {
		let mut r = r.borrow_mut();
		r.retain(|(a, _)| *a != who);
		r.push((who, region));
	});
}

/// Give this account a clean operating record of `n` seated sessions.
pub fn credit_sessions(who: AccountId, n: u32) {
	pezpallet_tnpos::SeatedSessions::<Test>::insert(who, n);
}

/// Take this account off the court, as a vacancy for silence would.
pub fn unseat_from_the_diwan(who: AccountId) {
	DIWAN.with(|d| d.borrow_mut().retain(|a| *a != who));
}

/// Put `per` eligible members into every stratum.
pub fn fill_every_stratum(per: u32) {
	let mut who: AccountId = 100;
	for &s in StratumId::ALL.iter() {
		for _ in 0..per {
			for kind in [TRUST, TIKI, PERWERDE, STAKING] {
				put_score(who, kind, 1_000, System::block_number());
			}
			// Two strata read a membership rather than a score, so a fixture that only sets
			// scores cannot reach them. Seating is what "eligible" means for those two, the
			// same as a full trust score is for the rest.
			match s {
				StratumId::Meclis => seat_in_meclis(who),
				StratumId::Divan => seat_on_the_diwan(who),
				// Spread across all six so the stratum has the regions its rotation needs.
				StratumId::Geography => attest_region(who, (who % 6) as u8),
				// A clean operating record. Three strata read a state rather than a score, so
				// a fixture that only sets scores reaches none of them.
				StratumId::Infrastructure => credit_sessions(who, InfrastructureSessions::get()),
				_ => {},
			}
			ensure_has_keys(who);
			assert!(Tnpos::join(RuntimeOrigin::signed(who), s).is_ok());
			who += 1;
		}
	}
	seed_the_era();
}

/// Move directly to the reveal half of the current round, without triggering
/// `on_initialize` -- so this can set up a round without also seating one.
pub fn advance_to_reveal_window() {
	let commit_end = pezpallet_tnpos::EraStart::<Test>::get() + EraLength::get() / 3;
	while System::block_number() < commit_end {
		System::set_block_number(System::block_number() + 1);
	}
}

/// Run one commit-reveal round: commit inside the era's first half, then advance past the
/// midpoint and reveal.
pub fn seed_the_era() {
	let who = pezpallet_tnpos::PoolMembers::<Test>::iter()
		.next()
		.map(|(w, _)| w)
		.unwrap_or(ALICE);
	let pre = [42u8; 32];
	assert!(
		Tnpos::commit_seed(RuntimeOrigin::signed(who), pezsp_io::hashing::blake2_256(&pre)).is_ok()
	);
	advance_to_reveal_window();
	assert!(Tnpos::reveal_seed(RuntimeOrigin::signed(who), pre).is_ok());
	// And the relay value this block's inherent would have noted, so a draw can follow.
	Tnpos::note_relay_entropy([0x5e; 32]);
}

pub fn clear_seed() {
	pezpallet_tnpos::NextSeed::<Test>::kill();
}

pub fn advance_eras(n: u32) {
	pezpallet_tnpos::CurrentEra::<Test>::mutate(|e| *e = e.saturating_add(n));
}

pub fn empty_stratum(s: StratumId) {
	let members: Vec<AccountId> = pezpallet_tnpos::PoolMembers::<Test>::iter()
		.filter_map(|(w, st)| (st == s).then_some(w))
		.collect();
	// Directly rather than through `leave`: fixtures seed the era first, and the pool is closed
	// while a seed is being revealed. These tests are about a short stratum, not about leaving.
	for w in members {
		assert!(Tnpos::do_leave(w).is_ok());
	}
}
