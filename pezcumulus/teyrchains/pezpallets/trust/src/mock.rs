// This file is part of PezkuwiChain.

// Copyright (C) Dijital Kurdistan Tech Institute
// SPDX-License-Identifier: Apache-2.0

use crate as pezpallet_trust;
use pezframe_support::{
	derive_impl, parameter_types,
	traits::{ConstU16, ConstU64},
};
use pezframe_system as system;
use pezsp_core::H256;
use pezsp_runtime::{
	traits::{BlakeTwo256, IdentityLookup},
	BuildStorage,
};

type Block = pezframe_system::mocking::MockBlock<Test>;

pezframe_support::construct_runtime!(
	pub enum Test
	{
		System: pezframe_system,
		Balances: pezpallet_balances,
		IdentityKyc: pezpallet_identity_kyc,
		TrustPallet: pezpallet_trust,
	}
);

#[derive_impl(pezframe_system::config_preludes::TestDefaultConfig as pezframe_system::DefaultConfig)]
impl system::Config for Test {
	type BaseCallFilter = pezframe_support::traits::Everything;
	type BlockWeights = ();
	type BlockLength = ();
	type DbWeight = ();
	type RuntimeOrigin = RuntimeOrigin;
	type RuntimeCall = RuntimeCall;
	type Nonce = u64;
	type Hash = H256;
	type Hashing = BlakeTwo256;
	type AccountId = u64;
	type Lookup = IdentityLookup<Self::AccountId>;
	type Block = Block;
	type RuntimeEvent = RuntimeEvent;
	type BlockHashCount = ConstU64<250>;
	type Version = ();
	type PalletInfo = PalletInfo;
	type AccountData = pezpallet_balances::AccountData<u128>;
	type OnNewAccount = ();
	type OnKilledAccount = ();
	type SystemWeightInfo = ();
	type SS58Prefix = ConstU16<42>;
	type OnSetCode = ();
	type MaxConsumers = pezframe_support::traits::ConstU32<16>;
}

impl pezpallet_balances::Config for Test {
	type RuntimeEvent = RuntimeEvent;
	type WeightInfo = ();
	type Balance = u128;
	type DustRemoval = ();
	type ExistentialDeposit = pezframe_support::traits::ConstU128<1>;
	type AccountStore = System;
	type ReserveIdentifier = [u8; 8];
	type RuntimeHoldReason = ();
	type RuntimeFreezeReason = ();
	type FreezeIdentifier = ();
	type MaxLocks = pezframe_support::traits::ConstU32<10>;
	type MaxReserves = pezframe_support::traits::ConstU32<10>;
	type MaxFreezes = pezframe_support::traits::ConstU32<10>;
	type DoneSlashHandler = ();
}

pub struct NoOpOnKycApproved;
impl pezpallet_identity_kyc::types::OnKycApproved<u64> for NoOpOnKycApproved {
	fn on_kyc_approved(_who: &u64, _referrer: &u64, _inviter: Option<&u64>) {}
}

pub struct NoOpOnCitizenshipRevoked;
impl pezpallet_identity_kyc::types::OnCitizenshipRevoked<u64> for NoOpOnCitizenshipRevoked {
	fn on_citizenship_revoked(_who: &u64) {}
}

pub struct NoOpCitizenNftProvider;
impl pezpallet_identity_kyc::types::CitizenNftProvider<u64> for NoOpCitizenNftProvider {
	fn mint_citizen_nft(_who: &u64) -> Result<(), pezsp_runtime::DispatchError> {
		Ok(())
	}

	fn mint_citizen_nft_confirmed(_who: &u64) -> Result<(), pezsp_runtime::DispatchError> {
		Ok(())
	}

	fn burn_citizen_nft(_who: &u64) -> Result<(), pezsp_runtime::DispatchError> {
		Ok(())
	}
}

pub struct DefaultReferrerAccount;
impl pezframe_support::traits::Get<u64> for DefaultReferrerAccount {
	fn get() -> u64 {
		100 // Founder account for tests
	}
}

parameter_types! {
	/// The register's own tests exercise vouching; here it only has to compile.
	pub const VouchingWaitingPeriod: u64 = 0;
}

impl pezpallet_identity_kyc::Config for Test {
	type OnCitizenshipRenounced = ();
	type OnCitizenshipRestored = ();
	type OnCitizenshipGranted = TrustPallet;
	type VouchingWaitingPeriod = VouchingWaitingPeriod;
	type VouchingStanding = ();
	type Currency = Balances;
	type GovernanceOrigin = pezframe_system::EnsureRoot<u64>;
	type WeightInfo = ();
	type OnKycApproved = NoOpOnKycApproved;
	type OnCitizenshipRevoked = NoOpOnCitizenshipRevoked;
	type CitizenNftProvider = NoOpCitizenNftProvider;
	type DefaultReferrer = DefaultReferrerAccount;
	type KycApplicationDeposit = pezframe_support::traits::ConstU128<100>;
	type MaxStringLength = pezframe_support::traits::ConstU32<128>;
	type MaxCidLength = pezframe_support::traits::ConstU32<64>;
	type ReferralFallbackPeriod = pezframe_support::traits::ConstU64<100>;
}

parameter_types! {
	/// A perfect record. Chosen to match the real chains so the arithmetic in the tests is
	/// the arithmetic the state does.
	pub const TrustScoreScale: u32 = 1_000;
	pub const StakingWeight: u32 = 20;
	pub const ReferralWeight: u32 = 25;
	pub const PerwerdeWeight: u32 = 30;
	pub const TikiWeight: u32 = 25;
	pub const TrustUpdateInterval: u64 = 100; // Short interval for tests
	pub const MaxBatchSizeValue: u32 = 100; // Max users per batch
}

/// The maxima the mock components report, matching the real chains' shape: education runs
/// far higher than the rest, which is exactly why normalising matters.
pub const REFERRAL_MAX: u32 = 500;
pub const PERWERDE_MAX: u32 = 50_000;
pub const TIKI_MAX: u32 = 1_000;

pub struct MockStakingScoreProvider;
impl pezpallet_trust::StakingScoreProvider<u64, u64> for MockStakingScoreProvider {
	fn max_score() -> u32 {
		100
	}
	fn get_staking_score(who: &u64) -> (u32, u64) {
		(STAKING.with(|s| s.borrow().get(who).copied().unwrap_or(100)), 0)
	}
}

thread_local! {
	/// Per-account component scores, so a test can build a profile rather than only ever
	/// seeing one. Anything not set here takes the default, which is what the old fixed
	/// providers always returned.
	pub static STAKING: core::cell::RefCell<std::collections::BTreeMap<u64, u32>> =
		core::cell::RefCell::new(Default::default());
	pub static REFERRAL: core::cell::RefCell<std::collections::BTreeMap<u64, u32>> =
		core::cell::RefCell::new(Default::default());
	pub static PERWERDE: core::cell::RefCell<std::collections::BTreeMap<u64, u32>> =
		core::cell::RefCell::new(Default::default());
	pub static TIKI: core::cell::RefCell<std::collections::BTreeMap<u64, u32>> =
		core::cell::RefCell::new(Default::default());
}

/// Give one account a full set of component scores.
pub fn set_profile(who: u64, staking: u32, referral: u32, perwerde: u32, tiki: u32) {
	STAKING.with(|m| m.borrow_mut().insert(who, staking));
	REFERRAL.with(|m| m.borrow_mut().insert(who, referral));
	PERWERDE.with(|m| m.borrow_mut().insert(who, perwerde));
	TIKI.with(|m| m.borrow_mut().insert(who, tiki));
}

/// Forget every profile, so one test's setup is not another's starting point.
pub fn clear_profiles() {
	STAKING.with(|m| m.borrow_mut().clear());
	REFERRAL.with(|m| m.borrow_mut().clear());
	PERWERDE.with(|m| m.borrow_mut().clear());
	TIKI.with(|m| m.borrow_mut().clear());
}

pub struct MockReferralScoreProvider;
impl pezpallet_trust::ReferralScoreProvider<u64> for MockReferralScoreProvider {
	fn max_score() -> u32 {
		REFERRAL_MAX
	}
	fn get_referral_score(who: &u64) -> u32 {
		REFERRAL.with(|s| s.borrow().get(who).copied().unwrap_or(50))
	}
}

pub struct MockPerwerdeScoreProvider;
impl pezpallet_trust::PerwerdeScoreProvider<u64> for MockPerwerdeScoreProvider {
	fn max_score() -> u32 {
		PERWERDE_MAX
	}
	fn get_perwerde_score(who: &u64) -> u32 {
		PERWERDE.with(|s| s.borrow().get(who).copied().unwrap_or(30))
	}
}

pub struct MockTikiScoreProvider;
impl pezpallet_trust::TikiScoreProvider<u64> for MockTikiScoreProvider {
	fn max_score() -> u32 {
		TIKI_MAX
	}
	fn get_tiki_score(who: &u64) -> u32 {
		TIKI.with(|s| s.borrow().get(who).copied().unwrap_or(20))
	}
}

pub struct MockCitizenshipStatusProvider;
impl pezpallet_trust::CitizenshipStatusProvider<u64> for MockCitizenshipStatusProvider {
	fn is_citizen(who: &u64) -> bool {
		// For tests: accounts 1-100 are citizens, 999 is not -- and so is anyone with an
		// approved KYC record, which is how the benchmarks make one.
		(*who >= 1 && *who <= 100 && *who != 999) || IdentityKyc::is_citizen(who)
	}
}

impl pezpallet_trust::Config for Test {
	type WeightInfo = ();
	type Score = u128;
	type ScoreScale = TrustScoreScale;
	type StakingWeight = StakingWeight;
	type ReferralWeight = ReferralWeight;
	type PerwerdeWeight = PerwerdeWeight;
	type TikiWeight = TikiWeight;
	type UpdateInterval = TrustUpdateInterval;
	type MaxBatchSize = MaxBatchSizeValue;
	type StakingScoreSource = MockStakingScoreProvider;
	type ReferralScoreSource = MockReferralScoreProvider;
	type PerwerdeScoreSource = MockPerwerdeScoreProvider;
	type TikiScoreSource = MockTikiScoreProvider;
	type CitizenshipSource = MockCitizenshipStatusProvider;
	#[cfg(feature = "runtime-benchmarks")]
	type BenchmarkHelper = ();
}

pub fn new_test_ext() -> pezsp_io::TestExternalities {
	system::GenesisConfig::<Test>::default().build_storage().unwrap().into()
}
