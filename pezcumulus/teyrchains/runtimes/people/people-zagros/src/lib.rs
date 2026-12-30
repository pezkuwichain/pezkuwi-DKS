// Copyright (C) Parity Technologies (UK) Ltd. and Dijital Kurdistan Tech Institute
// SPDX-License-Identifier: Apache-2.0

// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// 	http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

#![cfg_attr(not(feature = "std"), no_std)]
#![recursion_limit = "256"]
#[cfg(feature = "std")]
include!(concat!(env!("OUT_DIR"), "/wasm_binary.rs"));

pub mod genesis_config_presets;
pub mod governance;
use governance::pezpallet_custom_origins;
pub mod people;
mod weights;
pub mod xcm_config;

// Re-exported so `lib.rs` can name the collectives.
pub use people::{CouncilCollective, DiwanCollective, ParliamentCollective};

extern crate alloc;

use alloc::{vec, vec::Vec};
use codec::{Decode, DecodeWithMemTracking, Encode, MaxEncodedLen};
use pezcumulus_pezpallet_teyrchain_system::RelayNumberMonotonicallyIncreases;
use pezcumulus_primitives_core::{AggregateMessageOrigin, ParaId};
use pezframe_support::traits::tokens::imbalance::ResolveTo;
use pezframe_support::{
	construct_runtime, derive_impl,
	dispatch::DispatchClass,
	dynamic_params::{dynamic_params, dynamic_pezpallet_params},
	genesis_builder_helper::{build_state, get_preset},
	parameter_types,
	traits::{
		ConstBool, ConstU32, ConstU64, ConstU8, EitherOfDiverse, Everything, InstanceFilter,
		TransformOrigin,
	},
	weights::{ConstantMultiplier, Weight},
	PalletId,
};
use pezframe_system::{
	limits::{BlockLength, BlockWeights},
	EnsureRoot,
};
use pezkuwi_runtime_common::{identity_migrator, BlockHashCount, SlowAdjustingFeeUpdate};
use pezpallet_collator_selection::StakingPotAccountId;
use pezpallet_xcm::{EnsureXcm, IsVoiceOfBody};
use pezsp_api::impl_runtime_apis;
pub use pezsp_consensus_aura::sr25519::AuthorityId as AuraId;
use pezsp_core::{crypto::KeyTypeId, OpaqueMetadata};
#[cfg(any(feature = "std", test))]
pub use pezsp_runtime::BuildStorage;
use pezsp_runtime::{
	generic, impl_opaque_keys,
	traits::{BlakeTwo256, Block as BlockT},
	transaction_validity::{TransactionSource, TransactionValidity},
	ApplyExtrinsicResult,
};
pub use pezsp_runtime::{MultiAddress, Perbill, Permill};
#[cfg(feature = "std")]
use pezsp_version::NativeVersion;
use pezsp_version::RuntimeVersion;
use testnet_teyrchains_constants::zagros::{consensus::*, currency::*, fee::WeightToFee, time::*};
use teyrchains_common::{
	impls::DealWithFees,
	message_queue::{NarrowOriginToSibling, ParaIdToSibling},
	AccountId, Balance, BlockNumber, Hash, Header, Nonce, AVERAGE_ON_INITIALIZE_RATIO,
	NORMAL_DISPATCH_RATIO,
};
// The signature this runtime accepts. The emergency build (`post-quantum-only`) refuses every
// elliptic-curve signature and keeps only duqat; see `pezsp_runtime::PostQuantumOnly`.
#[cfg(feature = "post-quantum-only")]
use pezsp_runtime::PostQuantumOnly as Signature;
#[cfg(not(feature = "post-quantum-only"))]
use teyrchains_common::Signature;
use weights::{BlockExecutionWeight, ExtrinsicBaseWeight, RocksDbWeight};
use xcm::{prelude::*, Version as XcmVersion};
use xcm_config::{
	GovernanceLocation, PriceForSiblingTeyrchainDelivery, XcmConfig,
	XcmOriginToTransactDispatchOrigin,
};
use xcm_runtime_pezapis::{
	dry_run::{CallDryRunEffects, Error as XcmDryRunApiError, XcmDryRunEffects},
	fees::Error as XcmPaymentApiError,
};

/// The address format for describing accounts.
pub type Address = MultiAddress<AccountId, ()>;

/// Block type as expected by this runtime.
pub type Block = generic::Block<Header, UncheckedExtrinsic>;

/// A Block signed with an [`pezsp_runtime::Justification`].
pub type SignedBlock = generic::SignedBlock<Block>;

/// BlockId type as expected by this runtime.
pub type BlockId = generic::BlockId<Block>;

/// The TransactionExtension to the basic transaction logic.
/// Includes SkipCheckIfFeeless to exempt governance members from fees
/// when using `#[pezpallet::feeless_if]` marked extrinsics.
pub type TxExtension = pezcumulus_pezpallet_weight_reclaim::StorageWeightReclaim<
	Runtime,
	(
		pezframe_system::AuthorizeCall<Runtime>,
		pezframe_system::CheckNonZeroSender<Runtime>,
		pezframe_system::CheckSpecVersion<Runtime>,
		pezframe_system::CheckTxVersion<Runtime>,
		pezframe_system::CheckGenesis<Runtime>,
		pezframe_system::CheckEra<Runtime>,
		pezframe_system::CheckNonce<Runtime>,
		pezframe_system::CheckWeight<Runtime>,
		pezpallet_skip_feeless_payment::SkipCheckIfFeeless<
			Runtime,
			pezpallet_transaction_payment::ChargeTransactionPayment<Runtime>,
		>,
	),
>;

/// Unchecked extrinsic type as expected by this runtime.
pub type UncheckedExtrinsic =
	generic::UncheckedExtrinsic<Address, RuntimeCall, Signature, TxExtension>;

/// Migrations to apply on runtime upgrade.
///
/// Only the permanent ones remain. The one-off entries were removed with the genesis reset: each
/// converted state that only the chain before the reset had, and a chain born from this
/// runtime's genesis starts with every pallet at its in-code storage version and none of that
/// state.
pub type Migrations = (
	// A founding house seated before the founding term was abolished keeps no term
	// (Zagros; on a chain founded since, its genesis writes version 2 and this is a no-op).
	pezpallet_welati::migrations::v2::DropTheFoundingHousesTerm<Runtime>,
	// Tier crossings for the clocks already running (Zagros; a no-op on a chain founded since).
	pezpallet_staking_score::migrations::v2::ScheduleTierCrossings<Runtime>,
	// The `.kurd` register's genesis set (Zagros; a no-op on a chain founded since).
	pezpallet_navnisan::migrations::v1::SeedNavnisan<Runtime, people::NavnisanSeed>,
	// permanent
	pezpallet_xcm::migration::MigrateToLatestXcmVersion<Runtime>,
);

/// Executive: handles dispatch to the various modules.
pub type Executive = pezframe_executive::Executive<
	Runtime,
	Block,
	pezframe_system::ChainContext<Runtime>,
	Runtime,
	AllPalletsWithSystem,
>;

impl_opaque_keys! {
	pub struct SessionKeys {
		pub aura: Aura,
	}
}

/// Spec version of the normal build. The emergency build (`post-quantum-only`) of the same
/// commit is one higher, so that it can replace the normal build on a live chain: `set_code`
/// takes only a higher spec version. A real emergency then needs no new commit, only a build.
const SPEC_VERSION: u32 = 1_020_033;
/// Transaction version, the same in both builds.
const TRANSACTION_VERSION: u32 = 1;

#[cfg(not(feature = "post-quantum-only"))]
#[pezsp_version::runtime_version]
pub const VERSION: RuntimeVersion = RuntimeVersion {
	spec_name: alloc::borrow::Cow::Borrowed("people-zagros"),
	impl_name: alloc::borrow::Cow::Borrowed("people-zagros"),
	authoring_version: 1,
	spec_version: 1_020_033,
	impl_version: 0,
	apis: RUNTIME_API_VERSIONS,
	transaction_version: 1,
	system_version: 1,
};

/// Runtime version of the emergency post-quantum-only build.
#[cfg(feature = "post-quantum-only")]
#[pezsp_version::runtime_version]
pub const VERSION: RuntimeVersion = RuntimeVersion {
	spec_name: alloc::borrow::Cow::Borrowed("people-zagros"),
	impl_name: alloc::borrow::Cow::Borrowed("people-zagros"),
	authoring_version: 1,
	spec_version: 1_020_034,
	impl_version: 0,
	apis: RUNTIME_API_VERSIONS,
	transaction_version: 1,
	system_version: 1,
};

// The version macro takes literals only, so the two blocks repeat the numbers; this keeps them
// in step with the constants above.
const _: () = {
	let offset = if cfg!(feature = "post-quantum-only") { 1 } else { 0 };
	assert!(VERSION.spec_version == SPEC_VERSION + offset);
	assert!(VERSION.transaction_version == TRANSACTION_VERSION);
};

/// The version information used to identify this runtime when compiled natively.
#[cfg(feature = "std")]
pub fn native_version() -> NativeVersion {
	NativeVersion { runtime_version: VERSION, can_author_with: Default::default() }
}

parameter_types! {
	pub const Version: RuntimeVersion = VERSION;
	pub RuntimeBlockLength: BlockLength =
		BlockLength::builder()
		.max_length(5 * 1024 * 1024)
		.modify_max_length_for_class(DispatchClass::Normal, |m| {
			*m = NORMAL_DISPATCH_RATIO * *m
		})
		.build();
	pub RuntimeBlockWeights: BlockWeights = BlockWeights::builder()
		.base_block(BlockExecutionWeight::get())
		.for_class(DispatchClass::all(), |weights| {
			weights.base_extrinsic =
				ExtrinsicBaseWeight::get().saturating_add(pezsp_runtime::DUQAT_SIGNATURE_EXTRA_WEIGHT);
		})
		.for_class(DispatchClass::Normal, |weights| {
			weights.max_total = Some(NORMAL_DISPATCH_RATIO * MAXIMUM_BLOCK_WEIGHT);
		})
		.for_class(DispatchClass::Operational, |weights| {
			weights.max_total = Some(MAXIMUM_BLOCK_WEIGHT);
			// Operational transactions have some extra reserved space, so that they
			// are included even if block reached `MAXIMUM_BLOCK_WEIGHT`.
			weights.reserved = Some(
				MAXIMUM_BLOCK_WEIGHT - NORMAL_DISPATCH_RATIO * MAXIMUM_BLOCK_WEIGHT
			);
		})
		.avg_block_initialization(AVERAGE_ON_INITIALIZE_RATIO)
		.build_or_panic();
	pub const SS58Prefix: u8 = 42;
}

#[derive_impl(pezframe_system::config_preludes::TeyrchainDefaultConfig)]
impl pezframe_system::Config for Runtime {
	type BaseCallFilter = Everything;
	type BlockWeights = RuntimeBlockWeights;
	type BlockLength = RuntimeBlockLength;
	type AccountId = AccountId;
	type Nonce = Nonce;
	type Hash = Hash;
	type Block = Block;
	type BlockHashCount = BlockHashCount;
	type DbWeight = RocksDbWeight;
	type Version = Version;
	type AccountData = pezpallet_balances::AccountData<Balance>;
	type SystemWeightInfo = weights::pezframe_system::WeightInfo<Runtime>;
	type ExtensionsWeightInfo = weights::pezframe_system_extensions::WeightInfo<Runtime>;
	type SS58Prefix = SS58Prefix;
	type OnSetCode = pezcumulus_pezpallet_teyrchain_system::TeyrchainSetCode<Self>;
	type MaxConsumers = ConstU32<16>;
	type MultiBlockMigrator = MultiBlockMigrations;
	type SingleBlockMigrations = Migrations;
}

impl pezcumulus_pezpallet_weight_reclaim::Config for Runtime {
	type WeightInfo = weights::pezcumulus_pezpallet_weight_reclaim::WeightInfo<Runtime>;
}

impl pezpallet_timestamp::Config for Runtime {
	/// A timestamp: milliseconds since the unix epoch.
	type Moment = u64;
	type OnTimestampSet = Aura;
	type MinimumPeriod = ConstU64<0>;
	type WeightInfo = weights::pezpallet_timestamp::WeightInfo<Runtime>;
}

impl pezpallet_authorship::Config for Runtime {
	type FindAuthor = pezpallet_session::FindAccountFromAuthorIndex<Self, Aura>;
	type EventHandler = (CollatorSelection,);
}

parameter_types! {
	pub const ExistentialDeposit: Balance = EXISTENTIAL_DEPOSIT;
}

impl pezpallet_balances::Config for Runtime {
	type Balance = Balance;
	/// Dust -- what is left in an account too small to keep -- goes where this chain's fee
	/// income goes, rather than being dropped.
	///
	/// `()` destroys it. Small per account and not small across a population, and on a chain
	/// that collects fees for its treasury there is no reason for the remainder to be the one
	/// thing that vanishes. Upstream stopped dropping it too, with a pallet of its own; this
	/// gets the same result without taking on a new pallet.
	type DustRemoval = ResolveTo<StakingPotAccountId<Runtime>, Balances>;
	type RuntimeEvent = RuntimeEvent;
	type ExistentialDeposit = ExistentialDeposit;
	type AccountStore = System;
	type WeightInfo = weights::pezpallet_balances::WeightInfo<Runtime>;
	type MaxLocks = ConstU32<50>;
	type MaxReserves = ConstU32<50>;
	type ReserveIdentifier = [u8; 8];
	type RuntimeFreezeReason = RuntimeFreezeReason;
	type RuntimeHoldReason = RuntimeHoldReason;
	type FreezeIdentifier = ();
	type MaxFreezes = ConstU32<0>;
	type DoneSlashHandler = ();
}

parameter_types! {
	/// Relay Chain `TransactionByteFee` / 10.
	pub const TransactionByteFee: Balance = MILLICENTS;
}

impl pezpallet_transaction_payment::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type OnChargeTransaction =
		pezpallet_transaction_payment::FungibleAdapter<Balances, DealWithFees<Runtime>>;
	type OperationalFeeMultiplier = ConstU8<5>;
	type WeightToFee = WeightToFee;
	type LengthToFee = ConstantMultiplier<Balance, TransactionByteFee>;
	type FeeMultiplierUpdate = SlowAdjustingFeeUpdate<Self>;
	type WeightInfo = weights::pezpallet_transaction_payment::WeightInfo<Runtime>;
}

impl pezpallet_skip_feeless_payment::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
}

parameter_types! {
	pub const ReservedXcmpWeight: Weight = MAXIMUM_BLOCK_WEIGHT.saturating_div(4);
	pub const ReservedDmpWeight: Weight = MAXIMUM_BLOCK_WEIGHT.saturating_div(4);
	pub const RelayOrigin: AggregateMessageOrigin = AggregateMessageOrigin::Parent;
}

impl pezcumulus_pezpallet_teyrchain_system::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type OnSystemEvent = NoteRelayEntropy;
	type SelfParaId = teyrchain_info::Pezpallet<Runtime>;
	type OutboundXcmpMessageSource = XcmpQueue;
	type DmpQueue = pezframe_support::traits::EnqueueWithOrigin<MessageQueue, RelayOrigin>;
	type ReservedDmpWeight = ReservedDmpWeight;
	type XcmpMessageHandler = XcmpQueue;
	type ReservedXcmpWeight = ReservedXcmpWeight;
	type CheckAssociatedRelayNumber = RelayNumberMonotonicallyIncreases;
	type ConsensusHook = ConsensusHook;
	type WeightInfo = weights::pezcumulus_pezpallet_teyrchain_system::WeightInfo<Runtime>;
	type RelayParentOffset = ConstU32<0>;
	type SchedulingSignatureVerifier = ();
}

/// Hands TNPoS the relay's epoch randomness from the verified relay state proof, every block.
///
/// The committee draw mixes it in so that no member who commits a seed can know the outcome
/// in advance (see `pezpallet_tnpos::seed`). It is one value for a whole relay epoch, so the
/// collator building a block cannot pick among values by picking a relay parent or by leaving
/// the key out. Collators put this key into every proof.
pub struct NoteRelayEntropy;
impl pezcumulus_pezpallet_teyrchain_system::OnSystemEvent for NoteRelayEntropy {
	fn on_validation_data(_: &pezcumulus_primitives_core::PersistedValidationData) {}
	fn on_validation_code_applied() {}
	fn on_relay_state_proof(
		proof: &pezcumulus_pezpallet_teyrchain_system::RelayChainStateProof,
	) -> Weight {
		let read = proof.read_optional_entry::<[u8; 32]>(
			pezcumulus_primitives_core::relay_chain::well_known_keys::ONE_EPOCH_AGO_RANDOMNESS,
		);
		if let Ok(Some(randomness)) = read {
			pezpallet_tnpos::Pezpallet::<Runtime>::note_relay_entropy(randomness);
		}
		<Runtime as pezframe_system::Config>::DbWeight::get().writes(1)
	}
}

type ConsensusHook = pezcumulus_pezpallet_aura_ext::FixedVelocityConsensusHook<
	Runtime,
	RELAY_CHAIN_SLOT_DURATION_MILLIS,
	BLOCK_PROCESSING_VELOCITY,
	UNINCLUDED_SEGMENT_CAPACITY,
>;

parameter_types! {
	pub MessageQueueServiceWeight: Weight =
		Perbill::from_percent(35) * RuntimeBlockWeights::get().max_block;
}

impl pezpallet_message_queue::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	#[cfg(feature = "runtime-benchmarks")]
	type MessageProcessor = pezpallet_message_queue::mock_helpers::NoopMessageProcessor<
		pezcumulus_primitives_core::AggregateMessageOrigin,
	>;
	#[cfg(not(feature = "runtime-benchmarks"))]
	type MessageProcessor = xcm_builder::ProcessXcmMessage<
		AggregateMessageOrigin,
		xcm_executor::XcmExecutor<XcmConfig>,
		RuntimeCall,
	>;
	type Size = u32;
	// The XCMP queue pezpallet is only ever able to handle the `Sibling(ParaId)` origin:
	type QueueChangeHandler = NarrowOriginToSibling<XcmpQueue>;
	type QueuePausedQuery = NarrowOriginToSibling<XcmpQueue>;
	type HeapSize = pezsp_core::ConstU32<{ 103 * 1024 }>;
	type MaxStale = pezsp_core::ConstU32<8>;
	type ServiceWeight = MessageQueueServiceWeight;
	type IdleMaxServiceWeight = MessageQueueServiceWeight;
	type WeightInfo = weights::pezpallet_message_queue::WeightInfo<Runtime>;
}

impl teyrchain_info::Config for Runtime {}

impl pezcumulus_pezpallet_aura_ext::Config for Runtime {}

// =============================================================================
// Origins for progressive decentralisation
// =============================================================================
//
// These begin as Root (sudo) and hand over to the elected bodies as Welati seats them.
//
// At first Root holds everything; after an election, Root or the elected body; once sudo
// retires, the elected body alone.
// =============================================================================

/// Root, or the President.
/// For high-level administrative decisions and appointments.
pub type RootOrSerok =
	EitherOfDiverse<EnsureRoot<AccountId>, pezpallet_welati::EnsureSerok<Runtime>>;

// `RootOrParliament` used to sit here. Its comment said "legislative acts, budget
// approvals"; its body accepted **one** member of the house. Nothing used it. An origin
// meaning "the house resolved" belongs with the state franchise, and it is not this.

/// Root, or the house resolving by simple majority.
///
/// The alias that used to carry this name accepted a single member of Parliament while its
/// comment said "legislative acts, budget approvals". Nothing used it, which is the only
/// reason that was harmless. This one means what it says.
pub type RootOrParliament = EitherOfDiverse<
	EnsureRoot<AccountId>,
	pezpallet_collective::EnsureProportionMoreThan<AccountId, people::ParliamentCollective, 1, 2>,
>;

/// Root, or the Diwan.
/// For constitutional decisions and citizenship.
/// Root, or the Diwan deciding as a court.
///
/// Two thirds of the bench -- eight of eleven. It used to accept any single member, which
/// meant the powers behind it (citizenship, impeachment, fraud) each had eleven independent
/// keys. A court convenes and rules; one judge acting alone is not the court.
pub type RootOrDiwan = EitherOfDiverse<EnsureRoot<AccountId>, TheDiwanAsACourt>;

/// The Diwan ruling: two thirds of the judges who sit, and never fewer than a majority of the
/// whole bench.
///
/// Two thirds is counted over the seats that are filled, so that a silent seat leaving the
/// bench lets the rest resume. Counted that way alone, a bench of one is a court of one, and
/// the President's five appointees are a court while the house's six seats stand empty. The
/// floor is the majority of the eleven -- six: the appointed half cannot reach it without an
/// elected judge, and the elected half can.
pub struct TheDiwanAsACourt;
impl pezframe_support::traits::EnsureOrigin<RuntimeOrigin> for TheDiwanAsACourt {
	type Success = ();

	fn try_origin(o: RuntimeOrigin) -> Result<Self::Success, RuntimeOrigin> {
		use pezframe_support::traits::OriginTrait;
		type Bench = pezpallet_collective::RawOrigin<AccountId, people::DiwanCollective>;
		let ruling: Result<&Bench, _> = o.caller().try_into();
		match ruling {
			Ok(Bench::Members(ayes, seated))
				if ayes.saturating_mul(3) >= seated.saturating_mul(2)
					&& *ayes >= Self::fewest_ayes() =>
			{
				Ok(())
			},
			_ => Err(o),
		}
	}

	#[cfg(feature = "runtime-benchmarks")]
	fn try_successful_origin() -> Result<RuntimeOrigin, ()> {
		let all = <Runtime as pezpallet_welati::Config>::DiwanSize::get();
		Ok(pezpallet_collective::RawOrigin::<AccountId, people::DiwanCollective>::Members(all, all)
			.into())
	}
}
impl TheDiwanAsACourt {
	/// The fewest ayes that are a ruling, however few judges sit.
	pub fn fewest_ayes() -> u32 {
		<Runtime as pezpallet_welati::Config>::DiwanSize::get() / 2 + 1
	}
}

/// Two thirds of the bench -- and Root, but only until there is a bench.
///
/// The register is the one thing no other organ should write. Whoever writes the electorate
/// wins the election, so an executive that can add or remove citizens does not need to win
/// one.
///
/// The Root admitted here is this chain's own. `TheRegisterIsNotWritableFromAbroad` stops
/// every register call that arrives by `Transact`, so the relay's sudo cannot reach this
/// origin however loud it shouts; what reaches it is the Root track of this chain's referenda,
/// which counts heads rather than tokens. The correction stays with the electorate whose
/// register it is.
///
/// Yet a register with no correction at all is worse during the founding period than one the
/// executive can correct, because a forged citizen compounds -- each one can vouch for more.
/// So the exemption exists and expires by construction rather than by promise: Root is
/// admitted only while the court is not yet whole, and the day the bench is seated that door
/// shuts on its own. Nobody has to remember to close it.
pub struct RegisterAuthority;
impl pezframe_support::traits::EnsureOrigin<RuntimeOrigin> for RegisterAuthority {
	type Success = ();

	fn try_origin(o: RuntimeOrigin) -> Result<Self::Success, RuntimeOrigin> {
		match TheDiwanAsACourt::try_origin(o) {
			Ok(_) => Ok(()),
			Err(o) => {
				let seated =
					pezpallet_collective::Members::<Runtime, people::DiwanCollective>::get().len()
						as u32;
				if seated < <Runtime as pezpallet_welati::Config>::DiwanSize::get() {
					EnsureRoot::<AccountId>::try_origin(o).map(|_| ())
				} else {
					Err(o)
				}
			},
		}
	}

	#[cfg(feature = "runtime-benchmarks")]
	fn try_successful_origin() -> Result<RuntimeOrigin, ()> {
		Ok(pezframe_system::RawOrigin::Root.into())
	}
}

/// Root, the President, or the Council.
/// The looser authority most administrative work runs under.
pub type RootOrSerokOrCouncil = EitherOfDiverse<
	RootOrSerok,
	pezpallet_collective::EnsureProportionMoreThan<AccountId, CouncilCollective, 1, 2>,
>;

// =============================================================================
// Origin combinations built on Welati
// =============================================================================
//
// These currently name only Welati's origins; collective instances can join them later.
//
// Fee exemption: office holders acting in office should not pay one. A `SignedExtension`
// is where that would go; it is not written yet.
// =============================================================================

/// Root, the President, or two thirds of the Council.
///
/// Named for what it contains. The alias that used to sit here was called
/// `RootOrTreasuryCommittee` and there is no treasury committee; a reader had to open the
/// definition to learn that one signature from the President satisfies it.
pub type RootOrSerokOrCouncilTwoThirds = EitherOfDiverse<
	RootOrSerok,
	pezpallet_collective::EnsureProportionMoreThan<AccountId, CouncilCollective, 2, 3>,
>;

/// Root, two thirds of the Diwan, or more than half the Council.
///
/// Named `RootOrDiwanOrTechnical` until now, which promised a technical committee. There is no
/// technical committee on this chain and never has been; the third arm is the Council. A name
/// that describes a body the chain does not have is how a reader concludes a power is narrower
/// than it is.
pub type RootOrDiwanOrCouncil = EitherOfDiverse<
	RootOrDiwan,
	pezpallet_collective::EnsureProportionMoreThan<AccountId, CouncilCollective, 1, 2>,
>;

impl pezcumulus_pezpallet_xcmp_queue::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type ChannelInfo = TeyrchainSystem;
	type VersionWrapper = PezkuwiXcm;
	type XcmpQueue = TransformOrigin<MessageQueue, AggregateMessageOrigin, ParaId, ParaIdToSibling>;
	type MaxInboundSuspended = ConstU32<1_000>;
	type MaxActiveOutboundChannels = ConstU32<128>;
	// Most on-chain HRMP channels are configured to use 102400 bytes of max message size, so we
	// need to set the page size larger than that until we reduce the channel size on-chain.
	type MaxPageSize = ConstU32<{ 103 * 1024 }>;
	type ControllerOrigin = EnsureRoot<AccountId>;
	type ControllerOriginConverter = XcmOriginToTransactDispatchOrigin;
	type PriceForSiblingDelivery = PriceForSiblingTeyrchainDelivery;
	type WeightInfo = weights::pezcumulus_pezpallet_xcmp_queue::WeightInfo<Runtime>;
}

impl pezcumulus_pezpallet_xcmp_queue::migration::v5::V5Config for Runtime {
	// This must be the same as the `ChannelInfo` from the `Config`:
	type ChannelList = TeyrchainSystem;
}

pub const PERIOD: u32 = 6 * HOURS;
pub const OFFSET: u32 = 0;

impl pezpallet_session::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type ValidatorId = <Self as pezframe_system::Config>::AccountId;
	// we don't have stash and controller, thus we don't need the convert as well.
	type ValidatorIdOf = pezpallet_collator_selection::IdentityCollator;
	type ShouldEndSession = pezpallet_session::PeriodicSessions<ConstU32<PERIOD>, ConstU32<OFFSET>>;
	type NextSessionRotation =
		pezpallet_session::PeriodicSessions<ConstU32<PERIOD>, ConstU32<OFFSET>>;
	type SessionManager = CollatorSelection;
	// Essentially just Aura, but let's be pedantic.
	type SessionHandler = <SessionKeys as pezsp_runtime::traits::OpaqueKeys>::KeyTypeIdProviders;
	type Keys = SessionKeys;
	type DisablingStrategy = ();
	type WeightInfo = weights::pezpallet_session::WeightInfo<Runtime>;
	type Currency = Balances;
	type KeyDeposit = ();
}

impl pezpallet_aura::Config for Runtime {
	type AuthorityId = AuraId;
	type DisabledValidators = ();
	type MaxAuthorities = ConstU32<100_000>;
	type AllowMultipleBlocksPerSlot = ConstBool<true>;
	type SlotDuration = ConstU64<SLOT_DURATION>;
}

parameter_types! {
	pub const PotId: PalletId = PalletId(*b"PotStake");
	pub const SessionLength: BlockNumber = 6 * HOURS;
	// StakingAdmin pluralistic body.
	pub const StakingAdminBodyId: BodyId = BodyId::Defense;
}

/// We allow Root and the `StakingAdmin` to execute privileged collator selection operations.
pub type CollatorSelectionUpdateOrigin = EitherOfDiverse<
	EnsureRoot<AccountId>,
	EnsureXcm<IsVoiceOfBody<GovernanceLocation, StakingAdminBodyId>>,
>;

impl pezpallet_collator_selection::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type Currency = Balances;
	type UpdateOrigin = CollatorSelectionUpdateOrigin;
	type PotId = PotId;
	type MaxCandidates = ConstU32<100>;
	type MinEligibleCollators = ConstU32<4>;
	type MaxInvulnerables = ConstU32<20>;
	// should be a multiple of session or things will get inconsistent
	type KickThreshold = ConstU32<PERIOD>;
	type ValidatorId = <Self as pezframe_system::Config>::AccountId;
	type ValidatorIdOf = pezpallet_collator_selection::IdentityCollator;
	type ValidatorRegistration = Session;
	type WeightInfo = weights::pezpallet_collator_selection::WeightInfo<Runtime>;
}

parameter_types! {
	// One storage item; key size is 32; value is size 4+4+16+32 bytes = 56 bytes.
	pub const DepositBase: Balance = deposit(1, 88);
	// Additional storage item size of 32 bytes.
	pub const DepositFactor: Balance = deposit(0, 32);
}

impl pezpallet_multisig::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type RuntimeCall = RuntimeCall;
	type Currency = Balances;
	type DepositBase = DepositBase;
	type DepositFactor = DepositFactor;
	type MaxSignatories = ConstU32<100>;
	type WeightInfo = weights::pezpallet_multisig::WeightInfo<Runtime>;
	type BlockNumberProvider = pezframe_system::Pezpallet<Runtime>;
}

/// The type used to represent the kinds of proxying allowed.
#[derive(
	Copy,
	Clone,
	Eq,
	PartialEq,
	Ord,
	PartialOrd,
	Encode,
	Decode,
	DecodeWithMemTracking,
	Debug,
	MaxEncodedLen,
	scale_info::TypeInfo,
)]
pub enum ProxyType {
	/// Fully permissioned proxy. Can execute any call on behalf of _proxied_.
	Any,
	/// Can execute any call that does not transfer funds or assets.
	NonTransfer,
	/// Proxy with the ability to reject time-delay proxy announcements.
	CancelProxy,
	/// Proxy for all Identity pezpallet calls.
	Identity,
	/// Proxy for identity registrars.
	IdentityJudgement,
	/// Collator selection proxy. Can execute calls related to collator selection mechanism.
	Collator,
}
impl Default for ProxyType {
	fn default() -> Self {
		Self::Any
	}
}

impl InstanceFilter<RuntimeCall> for ProxyType {
	fn filter(&self, c: &RuntimeCall) -> bool {
		match self {
			ProxyType::Any => true,
			// An allowlist. It used to name what a delegate may *not* do, so every pallet added
			// to the runtime reached every NonTransfer proxy unless somebody remembered to
			// exclude it -- and `Vesting::vested_transfer` was never named, which let a delegate
			// move the principal's balance to itself. Recovery, Assets, Nfts and Society were
			// open the same way. A new pallet is now closed to delegates until it is listed.
			ProxyType::NonTransfer => {
				matches!(
					c,
					RuntimeCall::System(..) |
					RuntimeCall::Session(..) |
					RuntimeCall::CollatorSelection(..) |
					RuntimeCall::Utility(..) |
					RuntimeCall::Multisig(pezpallet_multisig::Call::cancel_as_multi { .. }) |
					RuntimeCall::Proxy(..) |
					// Unlocking what has vested is the principal's own money staying put;
					// `vested_transfer` and `force_*` are not listed.
					RuntimeCall::Vesting(
						pezpallet_vesting::Call::vest { .. } |
							pezpallet_vesting::Call::vest_other { .. } |
							pezpallet_vesting::Call::merge_schedules { .. }
					) |
					RuntimeCall::Council(..) |
					RuntimeCall::Diwan(..) |
					RuntimeCall::Parliament(..) |
					RuntimeCall::Perwerde(..) |
					RuntimeCall::Messaging(..) |
					RuntimeCall::Referral(..) |
					RuntimeCall::Tiki(..) |
					RuntimeCall::Trust(..) |
					RuntimeCall::Tnpos(..) |
					RuntimeCall::PezRewards(..) |
					RuntimeCall::Preimage(..)
				) || match c {
					// Keeping the principal's own record. Not listed: `request_judgement`, which puts
					// up a deposit to transfer to a registrar; `set_subs` and `add_sub`, because a
					// sub-account is backed by the principal's deposit and `quit_sub` pays it to the
					// sub, so a delegate naming its own accounts drew the principal down; and the
					// registrar calls, of which `set_account_id` would send the fees elsewhere.
					RuntimeCall::Identity(call) => matches!(
						call,
						pezpallet_identity::Call::set_identity { .. }
							| pezpallet_identity::Call::clear_identity { .. }
							| pezpallet_identity::Call::cancel_request { .. }
							| pezpallet_identity::Call::rename_sub { .. }
							| pezpallet_identity::Call::remove_sub { .. }
							| pezpallet_identity::Call::quit_sub { .. }
							| pezpallet_identity::Call::accept_username { .. }
							| pezpallet_identity::Call::remove_expired_approval { .. }
							| pezpallet_identity::Call::set_primary_username { .. }
							| pezpallet_identity::Call::unbind_username { .. }
							| pezpallet_identity::Call::remove_username { .. }
					),
					// Leaving the register cannot be undone by the principal; it is theirs to do.
					RuntimeCall::IdentityKyc(call) => {
						!matches!(call, pezpallet_identity_kyc::Call::renounce_citizenship { .. })
					},
					// These two reserve the principal's balance.
					RuntimeCall::Referenda(call) => !matches!(
						call,
						pezpallet_referenda::Call::submit { .. }
							| pezpallet_referenda::Call::place_decision_deposit { .. }
					),
					// The state's purse: an officer's delegate may not spend it in their name.
					RuntimeCall::Welati(call) => !matches!(
						call,
						pezpallet_welati::Call::spend_budget { .. }
							| pezpallet_welati::Call::set_emission_rate { .. }
							| pezpallet_welati::Call::propose_airdrop { .. }
							| pezpallet_welati::Call::approve_airdrop { .. }
							| pezpallet_welati::Call::pay_airdrop { .. }
							| pezpallet_welati::Call::cancel_airdrop { .. }
							| pezpallet_welati::Call::propose_presale { .. }
							| pezpallet_welati::Call::execute_presale { .. }
							| pezpallet_welati::Call::cancel_presale { .. }
					),
					// Registering as a noter puts up a slashable bond, and a delegate's false report
					// would be slashed from it. `prove_stake` as the principal puts the principal's
					// deposit behind the stake's mark, and whoever then proves a fall is paid it: a
					// delegate set the mark in the principal's name and collected it from its own
					// account, a deposit a round (audit 2026-12-22, REGRESSION-1). Anyone may still
					// prove anyone's stake as themselves; that sets no mark.
					RuntimeCall::StakingScore(call) => {
						matches!(call, pezpallet_staking_score::Call::start_score_tracking { .. })
					},
					// Balances, Recovery (a delegate could name itself a recovery friend), Assets,
					// Nfts, Society, Navnisan (names carry payments), XCM and the rest: closed.
					_ => false,
				}
			},
			ProxyType::CancelProxy => matches!(
				c,
				RuntimeCall::Proxy(pezpallet_proxy::Call::reject_announcement { .. })
					| RuntimeCall::Utility { .. }
					| RuntimeCall::Multisig(pezpallet_multisig::Call::cancel_as_multi { .. })
			),
			ProxyType::Identity => {
				matches!(
					c,
					RuntimeCall::Identity { .. }
						| RuntimeCall::Utility { .. }
						| RuntimeCall::Multisig(pezpallet_multisig::Call::cancel_as_multi { .. })
				)
			},
			ProxyType::IdentityJudgement => matches!(
				c,
				RuntimeCall::Identity(pezpallet_identity::Call::provide_judgement { .. })
					| RuntimeCall::Utility(..)
					| RuntimeCall::Multisig(pezpallet_multisig::Call::cancel_as_multi { .. })
			),
			ProxyType::Collator => matches!(
				c,
				RuntimeCall::CollatorSelection { .. }
					| RuntimeCall::Utility { .. }
					| RuntimeCall::Multisig(pezpallet_multisig::Call::cancel_as_multi { .. })
			),
		}
	}

	fn is_superset(&self, o: &Self) -> bool {
		match (self, o) {
			(x, y) if x == y => true,
			(ProxyType::Any, _) => true,
			(_, ProxyType::Any) => false,
			(ProxyType::Identity, ProxyType::IdentityJudgement) => true,
			(ProxyType::NonTransfer, ProxyType::IdentityJudgement) => true,
			(ProxyType::NonTransfer, ProxyType::Collator) => true,
			_ => false,
		}
	}
}

parameter_types! {
	// One storage item; key size 32, value size 8.
	pub const ProxyDepositBase: Balance = deposit(1, 40);
	// Additional storage item size of 33 bytes.
	pub const ProxyDepositFactor: Balance = deposit(0, 33);
	pub const MaxProxies: u16 = 32;
	// One storage item; key size 32, value size 16.
	pub const AnnouncementDepositBase: Balance = deposit(1, 48);
	pub const AnnouncementDepositFactor: Balance = deposit(0, 66);
	pub const MaxPending: u16 = 32;
}

impl pezpallet_proxy::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type RuntimeCall = RuntimeCall;
	type Currency = Balances;
	type ProxyType = ProxyType;
	type ProxyDepositBase = ProxyDepositBase;
	type ProxyDepositFactor = ProxyDepositFactor;
	type MaxProxies = MaxProxies;
	type WeightInfo = weights::pezpallet_proxy::WeightInfo<Runtime>;
	type MaxPending = MaxPending;
	type CallHasher = BlakeTwo256;
	type AnnouncementDepositBase = AnnouncementDepositBase;
	type AnnouncementDepositFactor = AnnouncementDepositFactor;
	type BlockNumberProvider = pezframe_system::Pezpallet<Runtime>;
}

impl pezpallet_utility::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type RuntimeCall = RuntimeCall;
	type PalletsOrigin = OriginCaller;
	type WeightInfo = weights::pezpallet_utility::WeightInfo<Runtime>;
}

// To be removed after migration is complete.
impl identity_migrator::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type Reaper = EnsureRoot<AccountId>;
	type ReapIdentityHandler = ();
	type WeightInfo = weights::pezkuwi_runtime_common_identity_migrator::WeightInfo<Runtime>;
}

parameter_types! {
	pub MbmServiceWeight: Weight = Perbill::from_percent(80) * RuntimeBlockWeights::get().max_block;
}

impl pezpallet_migrations::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	// None: the identity v1 -> v2 lazy migration that sat here only acts when the pallet's
	// on-chain storage version is 1, and a chain born from this runtime's genesis starts at 2.
	#[cfg(not(feature = "runtime-benchmarks"))]
	type Migrations = ();
	// Benchmarks need mocked migrations to guarantee that they succeed.
	#[cfg(feature = "runtime-benchmarks")]
	type Migrations = pezpallet_migrations::mock_helpers::MockedMigrations;
	type CursorMaxLen = ConstU32<65_536>;
	type IdentifierMaxLen = ConstU32<256>;
	type MigrationStatusHandler = ();
	type FailedMigrationHandler = pezframe_support::migrations::FreezeChainOnFailedMigration;
	type MaxServiceWeight = MbmServiceWeight;
	type WeightInfo = weights::pezpallet_migrations::WeightInfo<Runtime>;
}

// Create the runtime by composing the FRAME pallets that were previously configured.
construct_runtime!(
	pub enum Runtime
	{
		// System support stuff.
		System: pezframe_system = 0,
		TeyrchainSystem: pezcumulus_pezpallet_teyrchain_system = 1,
		Timestamp: pezpallet_timestamp = 2,
		TeyrchainInfo: teyrchain_info = 3,
		WeightReclaim: pezcumulus_pezpallet_weight_reclaim = 4,

		// Monetary stuff.
		Balances: pezpallet_balances = 10,
		TransactionPayment: pezpallet_transaction_payment = 11,
		SkipFeelessPayment: pezpallet_skip_feeless_payment = 12,

		// Collator support. The order of these 5 are important and shall not change.
		Authorship: pezpallet_authorship = 20,
		CollatorSelection: pezpallet_collator_selection = 21,
		Session: pezpallet_session = 22,
		Aura: pezpallet_aura = 23,
		AuraExt: pezcumulus_pezpallet_aura_ext = 24,

		// XCM & related
		XcmpQueue: pezcumulus_pezpallet_xcmp_queue = 30,
		PezkuwiXcm: pezpallet_xcm = 31,
		CumulusXcm: pezcumulus_pezpallet_xcm = 32,
		MessageQueue: pezpallet_message_queue = 34,

		// Handy utilities.
		Utility: pezpallet_utility = 40,
		Multisig: pezpallet_multisig = 41,
		Proxy: pezpallet_proxy = 42,
		Recovery: pezpallet_recovery = 43,
		Vesting: pezpallet_vesting = 44,

		// The main stage - Identity & People
		Identity: pezpallet_identity = 50,
		IdentityKyc: pezpallet_identity_kyc = 51,
		Referral: pezpallet_referral = 52,
		Perwerde: pezpallet_perwerde = 53,
		Navnisan: pezpallet_navnisan = 54,
		Messaging: pezpallet_messaging = 55,

		// NFTs and Roles
		Nfts: pezpallet_nfts = 60,
		Tiki: pezpallet_tiki = 61,

		// Governance - Core Council
		Council: pezpallet_collective::<Instance1> = 70,
		Scheduler: pezpallet_scheduler = 71,
		Referenda: pezpallet_referenda = 62,
		Preimage: pezpallet_preimage = 64,
		AccumulateAndForward: pezpallet_accumulate_and_forward = 65,
		Origins: pezpallet_custom_origins = 63,

		// RIP Democracy 72, Elections 73. Indices left unused on purpose.

		// PezkuwiChain Governance (Welati handles committees internally)
		Welati: pezpallet_welati = 75,

		Diwan: pezpallet_collective::<Instance2> = 74,

		Parliament: pezpallet_collective::<Instance3> = 78,

		// Reserved slots for future committee instances:
		// TechnicalCommittee: pezpallet_collective::<Instance4> = 76,
		// TreasuryCommittee: pezpallet_collective::<Instance5> = 77,

		// Trust & Staking
		Parameters: pezpallet_parameters = 79,
		StakingScore: pezpallet_staking_score = 80,
		Trust: pezpallet_trust = 81,
		Society: pezpallet_society = 82,
		// The validator committee. It lives here rather than on the relay because all five
		// scores it reads are pallets on this chain -- see `RegisterScores` in `people.rs`.
		Tnpos: pezpallet_tnpos = 83,

		// Assets & Rewards
		Assets: pezpallet_assets = 90,
		PezRewards: pezpallet_pez_rewards = 91,

		// Migrations pezpallet
		MultiBlockMigrations: pezpallet_migrations = 98,

		// To migrate deposits
		IdentityMigrator: identity_migrator = 248,
	}
);

#[cfg(feature = "runtime-benchmarks")]
mod benches {
	pezframe_benchmarking::define_benchmarks!(
		// Bizinikiwi
		[pezframe_system, SystemBench::<Runtime>]
		[pezframe_system_extensions, SystemExtensionsBench::<Runtime>]
		[pezpallet_balances, Balances]
		[pezpallet_collective, Council]
		[pezpallet_identity, Identity]
		[pezpallet_message_queue, MessageQueue]
		[pezpallet_multisig, Multisig]
		[pezpallet_parameters, Parameters]
		[pezpallet_nfts, Nfts]
		[pezpallet_proxy, Proxy]
		[pezpallet_recovery, Recovery]
		[pezpallet_session, SessionBench::<Runtime>]
		[pezpallet_society, Society]
		[pezpallet_utility, Utility]
		[pezpallet_vesting, Vesting]
		[pezpallet_timestamp, Timestamp]
		[pezpallet_migrations, MultiBlockMigrations]
		[pezpallet_transaction_payment, TransactionPayment]
		// Governance pallets
		[pezpallet_scheduler, Scheduler]
		[pezpallet_preimage, Preimage]
		[pezpallet_referenda, Referenda]
		[pezpallet_assets, PeopleAssets]
		// Pezkuwi - Custom People Pallets
		[pezpallet_identity_kyc, IdentityKyc]
		[pezpallet_messaging, Messaging]
		[pezpallet_perwerde, Perwerde]
		[pezpallet_referral, Referral]
		[pezpallet_tiki, Tiki]
		[pezpallet_navnisan, Navnisan]
		[pezpallet_staking_score, StakingScore]
		[pezpallet_accumulate_and_forward, AccumulateAndForward]
		[pezpallet_tnpos, Tnpos]
		[pezpallet_trust, Trust]
		[pezpallet_welati, Welati]
		[pezpallet_pez_rewards, PezRewards]
		[pezkuwi_runtime_common::identity_migrator, IdentityMigrator]
		// Pezcumulus
		[pezcumulus_pezpallet_teyrchain_system, TeyrchainSystem]
		[pezcumulus_pezpallet_xcmp_queue, XcmpQueue]
		[pezpallet_collator_selection, CollatorSelection]
		// XCM
		[pezpallet_xcm, PalletXcmExtrinsicsBenchmark::<Runtime>]
		[pezpallet_xcm_benchmarks::fungible, XcmBalances]
		[pezpallet_xcm_benchmarks::generic, XcmGeneric]
		[pezcumulus_pezpallet_weight_reclaim, WeightReclaim]
	);
}

// The transaction-payment benchmarks need this. Upstream's people runtime does not list that
// pallet at all, so there was nothing to copy; the runtimes that do list it implement this empty
// trait too. It lives here rather than inside the `Benchmark` runtime API, because an impl inside
// a function body is a non-local definition.
#[cfg(feature = "runtime-benchmarks")]
impl pezpallet_transaction_payment::BenchmarkConfig for Runtime {}

impl_runtime_apis! {
	impl pezsp_consensus_aura::AuraApi<Block, AuraId> for Runtime {
		fn slot_duration() -> pezsp_consensus_aura::SlotDuration {
			pezsp_consensus_aura::SlotDuration::from_millis(SLOT_DURATION)
		}

		fn authorities() -> Vec<AuraId> {
			pezpallet_aura::Authorities::<Runtime>::get().into_inner()
		}
	}

	impl pezcumulus_primitives_core::RelayParentOffsetApi<Block> for Runtime {
		fn relay_parent_offset() -> u32 {
			0
		}

		fn max_claim_queue_offset() -> u8 {
			pezcumulus_pezpallet_teyrchain_system::Pezpallet::<Runtime>::max_claim_queue_offset()
		}
	}

	impl pezcumulus_primitives_aura::AuraUnincludedSegmentApi<Block> for Runtime {
		fn can_build_upon(
			included_hash: <Block as BlockT>::Hash,
			slot: pezcumulus_primitives_aura::Slot,
		) -> bool {
			ConsensusHook::can_build_upon(included_hash, slot)
		}
	}

	impl pezsp_api::Core<Block> for Runtime {
		fn version() -> RuntimeVersion {
			VERSION
		}

		fn execute_block(block: <Block as BlockT>::LazyBlock) {
			Executive::execute_block(block)
		}

		fn initialize_block(header: &<Block as BlockT>::Header) -> pezsp_runtime::ExtrinsicInclusionMode {
			Executive::initialize_block(header)
		}
	}

	impl pezsp_api::Metadata<Block> for Runtime {
		fn metadata() -> OpaqueMetadata {
			OpaqueMetadata::new(Runtime::metadata().into())
		}

		fn metadata_at_version(version: u32) -> Option<OpaqueMetadata> {
			Runtime::metadata_at_version(version)
		}

		fn metadata_versions() -> alloc::vec::Vec<u32> {
			Runtime::metadata_versions()
		}
	}

	impl pezsp_block_builder::BlockBuilder<Block> for Runtime {
		fn apply_extrinsic(extrinsic: <Block as BlockT>::Extrinsic) -> ApplyExtrinsicResult {
			Executive::apply_extrinsic(extrinsic)
		}

		fn finalize_block() -> <Block as BlockT>::Header {
			Executive::finalize_block()
		}

		fn inherent_extrinsics(data: pezsp_inherents::InherentData) -> Vec<<Block as BlockT>::Extrinsic> {
			data.create_extrinsics()
		}

		fn check_inherents(
			block: <Block as BlockT>::LazyBlock,
			data: pezsp_inherents::InherentData,
		) -> pezsp_inherents::CheckInherentsResult {
			data.check_extrinsics(&block)
		}
	}

	impl pezsp_transaction_pool::runtime_api::TaggedTransactionQueue<Block> for Runtime {
		fn validate_transaction(
			source: TransactionSource,
			tx: <Block as BlockT>::Extrinsic,
			block_hash: <Block as BlockT>::Hash,
		) -> TransactionValidity {
			Executive::validate_transaction(source, tx, block_hash)
		}
	}

	impl pezsp_offchain::OffchainWorkerApi<Block> for Runtime {
		fn offchain_worker(header: &<Block as BlockT>::Header) {
			Executive::offchain_worker(header)
		}
	}

	impl pezsp_session::SessionKeys<Block> for Runtime {
		fn generate_session_keys(
			owner: Vec<u8>,
			seed: Option<Vec<u8>>,
		) -> pezsp_session::OpaqueGeneratedSessionKeys {
			SessionKeys::generate(&owner, seed).into()
		}

		fn decode_session_keys(
			encoded: Vec<u8>,
		) -> Option<Vec<(Vec<u8>, KeyTypeId)>> {
			SessionKeys::decode_into_raw_public_keys(&encoded)
		}
	}

	impl pezframe_system_rpc_runtime_api::AccountNonceApi<Block, AccountId, Nonce> for Runtime {
		fn account_nonce(account: AccountId) -> Nonce {
			System::account_nonce(account)
		}
	}

	impl pezpallet_transaction_payment_rpc_runtime_api::TransactionPaymentApi<Block, Balance> for Runtime {
		fn query_info(
			uxt: <Block as BlockT>::Extrinsic,
			len: u32,
		) -> pezpallet_transaction_payment_rpc_runtime_api::RuntimeDispatchInfo<Balance> {
			TransactionPayment::query_info(uxt, len)
		}
		fn query_fee_details(
			uxt: <Block as BlockT>::Extrinsic,
			len: u32,
		) -> pezpallet_transaction_payment::FeeDetails<Balance> {
			TransactionPayment::query_fee_details(uxt, len)
		}
		fn query_weight_to_fee(weight: Weight) -> Balance {
			TransactionPayment::weight_to_fee(weight)
		}
		fn query_length_to_fee(length: u32) -> Balance {
			TransactionPayment::length_to_fee(length)
		}
	}

	impl pezpallet_transaction_payment_rpc_runtime_api::TransactionPaymentCallApi<Block, Balance, RuntimeCall>
		for Runtime
	{
		fn query_call_info(
			call: RuntimeCall,
			len: u32,
		) -> pezpallet_transaction_payment::RuntimeDispatchInfo<Balance> {
			TransactionPayment::query_call_info(call, len)
		}
		fn query_call_fee_details(
			call: RuntimeCall,
			len: u32,
		) -> pezpallet_transaction_payment::FeeDetails<Balance> {
			TransactionPayment::query_call_fee_details(call, len)
		}
		fn query_weight_to_fee(weight: Weight) -> Balance {
			TransactionPayment::weight_to_fee(weight)
		}
		fn query_length_to_fee(length: u32) -> Balance {
			TransactionPayment::length_to_fee(length)
		}
	}

	impl xcm_runtime_pezapis::fees::XcmPaymentApi<Block> for Runtime {
		fn query_acceptable_payment_assets(xcm_version: xcm::Version) -> Result<Vec<VersionedAssetId>, XcmPaymentApiError> {
			let acceptable_assets = vec![AssetId(xcm_config::RelayLocation::get())];
			PezkuwiXcm::query_acceptable_payment_assets(xcm_version, acceptable_assets)
		}

		fn query_weight_to_asset_fee(weight: Weight, asset: VersionedAssetId) -> Result<u128, XcmPaymentApiError> {
			type Trader = <XcmConfig as xcm_executor::Config>::Trader;
			PezkuwiXcm::query_weight_to_asset_fee::<Trader>(weight, asset)
		}

		fn query_xcm_weight(message: VersionedXcm<()>) -> Result<Weight, XcmPaymentApiError> {
			PezkuwiXcm::query_xcm_weight(message)
		}

		fn query_delivery_fees(destination: VersionedLocation, message: VersionedXcm<()>, asset_id: VersionedAssetId) -> Result<VersionedAssets, XcmPaymentApiError> {
			type AssetExchanger = <XcmConfig as xcm_executor::Config>::AssetExchanger;
			PezkuwiXcm::query_delivery_fees::<AssetExchanger>(destination, message, asset_id)
		}
	}

	impl xcm_runtime_pezapis::dry_run::DryRunApi<Block, RuntimeCall, RuntimeEvent, OriginCaller> for Runtime {
		fn dry_run_call(origin: OriginCaller, call: RuntimeCall, result_xcms_version: XcmVersion) -> Result<CallDryRunEffects<RuntimeEvent>, XcmDryRunApiError> {
			PezkuwiXcm::dry_run_call::<Runtime, xcm_config::XcmRouter, OriginCaller, RuntimeCall>(origin, call, result_xcms_version)
		}

		fn dry_run_xcm(origin_location: VersionedLocation, xcm: VersionedXcm<RuntimeCall>) -> Result<XcmDryRunEffects<RuntimeEvent>, XcmDryRunApiError> {
			PezkuwiXcm::dry_run_xcm::<xcm_config::XcmRouter>(origin_location, xcm)
		}
	}

	impl xcm_runtime_pezapis::conversions::LocationToAccountApi<Block, AccountId> for Runtime {
		fn convert_location(location: VersionedLocation) -> Result<
			AccountId,
			xcm_runtime_pezapis::conversions::Error
		> {
			xcm_runtime_pezapis::conversions::LocationToAccountHelper::<
				AccountId,
				xcm_config::LocationToAccountId,
			>::convert_location(location)
		}
	}

	impl pezcumulus_primitives_core::CollectCollationInfo<Block> for Runtime {
		fn collect_collation_info(header: &<Block as BlockT>::Header) -> pezcumulus_primitives_core::CollationInfo {
			TeyrchainSystem::collect_collation_info(header)
		}
	}

	#[cfg(feature = "try-runtime")]
	impl pezframe_try_runtime::TryRuntime<Block> for Runtime {
		fn on_runtime_upgrade(checks: pezframe_try_runtime::UpgradeCheckSelect) -> (Weight, Weight) {
			let weight = Executive::try_runtime_upgrade(checks).unwrap();
			(weight, RuntimeBlockWeights::get().max_block)
		}

		fn execute_block(
			block: <Block as BlockT>::LazyBlock,
			state_root_check: bool,
			signature_check: bool,
			select: pezframe_try_runtime::TryStateSelect,
		) -> Weight {
			// NOTE: intentional unwrap: we don't want to propagate the error backwards, and want to
			// have a backtrace here.
			Executive::try_execute_block(block, state_root_check, signature_check, select).unwrap()
		}
	}

	#[cfg(feature = "runtime-benchmarks")]
	impl pezframe_benchmarking::Benchmark<Block> for Runtime {
		fn benchmark_metadata(extra: bool) -> (
			Vec<pezframe_benchmarking::BenchmarkList>,
			Vec<pezframe_support::traits::StorageInfo>,
		) {
			use pezframe_benchmarking::BenchmarkList;
			use pezframe_support::traits::StorageInfoTrait;
			use pezframe_system_benchmarking::Pezpallet as SystemBench;
			use pezframe_system_benchmarking::extensions::Pezpallet as SystemExtensionsBench;
			use pezcumulus_pezpallet_session_benchmarking::Pezpallet as SessionBench;
			use pezpallet_xcm::benchmarking::Pezpallet as PalletXcmExtrinsicsBenchmark;

			// This is defined once again in dispatch_benchmark, because list_benchmarks!
			// and add_benchmarks! are macros exported by define_benchmarks! macros and those types
			// are referenced in that call.
			type XcmBalances = pezpallet_xcm_benchmarks::fungible::Pezpallet::<Runtime>;
			type XcmGeneric = pezpallet_xcm_benchmarks::generic::Pezpallet::<Runtime>;
			type PeopleAssets = pezpallet_assets::Pezpallet::<Runtime>;

			let mut list = Vec::<BenchmarkList>::new();
			list_benchmarks!(list, extra);

			let storage_info = AllPalletsWithSystem::storage_info();
			(list, storage_info)
		}

		#[allow(non_local_definitions)]
		fn dispatch_benchmark(
			config: pezframe_benchmarking::BenchmarkConfig
		) -> Result<Vec<pezframe_benchmarking::BenchmarkBatch>, alloc::string::String> {
			use pezframe_benchmarking::{BenchmarkBatch, BenchmarkError};
			use pezsp_storage::TrackedStorageKey;

			use pezframe_system_benchmarking::Pezpallet as SystemBench;
			use pezframe_system_benchmarking::extensions::Pezpallet as SystemExtensionsBench;
			impl pezframe_system_benchmarking::Config for Runtime {
				fn setup_set_code_requirements(code: &alloc::vec::Vec<u8>) -> Result<(), BenchmarkError> {
					TeyrchainSystem::initialize_for_set_code_benchmark(code.len() as u32);
					Ok(())
				}

				fn verify_set_code() {
					System::assert_last_event(pezcumulus_pezpallet_teyrchain_system::Event::<Runtime>::ValidationFunctionStored.into());
				}
			}

			use pezcumulus_pezpallet_session_benchmarking::Pezpallet as SessionBench;
			impl pezcumulus_pezpallet_session_benchmarking::Config for Runtime {
				fn generate_session_keys_and_proof(owner: Self::AccountId) -> (Self::Keys, Vec<u8>) {
					let keys = SessionKeys::generate(&owner.encode(), None);
					(keys.keys, keys.proof.encode())
				}
			}
			use testnet_teyrchains_constants::zagros::locations::{AssetHubParaId, AssetHubLocation};

			use pezpallet_xcm::benchmarking::Pezpallet as PalletXcmExtrinsicsBenchmark;
			impl pezpallet_xcm::benchmarking::Config for Runtime {
				type DeliveryHelper = pezkuwi_runtime_common::xcm_sender::ToTeyrchainDeliveryHelper<
					xcm_config::XcmConfig,
					ExistentialDepositAsset,
					PriceForSiblingTeyrchainDelivery,
					AssetHubParaId,
					TeyrchainSystem
				>;

				fn reachable_dest() -> Option<Location> {
					Some(AssetHubLocation::get())
				}

				fn teleportable_asset_and_dest() -> Option<(Asset, Location)> {
					// Relay/native token can be teleported between People and Relay.
					Some((
						Asset {
							fun: Fungible(ExistentialDeposit::get()),
							id: AssetId(RelayLocation::get())
						},
						AssetHubLocation::get(),
					))
				}

				fn reserve_transferable_asset_and_dest() -> Option<(Asset, Location)> {
					None
				}

				fn set_up_complex_asset_transfer() -> Option<(Assets, u32, Location, alloc::boxed::Box<dyn FnOnce()>)> {
					let native_location = Parent.into();
					let dest = AssetHubLocation::get();

					pezpallet_xcm::benchmarking::helpers::native_teleport_as_asset_transfer::<Runtime>(
						native_location,
						dest,
					)
				}

				fn get_asset() -> Asset {
					Asset {
						id: AssetId(RelayLocation::get()),
						fun: Fungible(ExistentialDeposit::get()),
					}
				}
			}

			use xcm::latest::prelude::*;
			use xcm_config::RelayLocation;

			parameter_types! {
				pub ExistentialDepositAsset: Option<Asset> = Some((
					RelayLocation::get(),
					ExistentialDeposit::get()
				).into());
			}

			impl pezpallet_xcm_benchmarks::Config for Runtime {
				type XcmConfig = XcmConfig;
				type AccountIdConverter = xcm_config::LocationToAccountId;
				type DeliveryHelper = pezkuwi_runtime_common::xcm_sender::ToTeyrchainDeliveryHelper<
						xcm_config::XcmConfig,
						ExistentialDepositAsset,
						PriceForSiblingTeyrchainDelivery,
						AssetHubParaId,
						TeyrchainSystem,
					>;
				fn valid_destination() -> Result<Location, BenchmarkError> {
					Ok(AssetHubLocation::get())
				}
				fn worst_case_holding(_depositable_count: u32) -> xcm_executor::AssetsInHolding {
					use pezpallet_xcm_benchmarks::MockCredit;
					// just concrete assets according to relay chain.
					let mut holding = xcm_executor::AssetsInHolding::new();
					holding.fungible.insert(
						AssetId(RelayLocation::get()),
						alloc::boxed::Box::new(MockCredit(1_000_000 * UNITS)),
					);
					holding
				}
			}

			parameter_types! {
				pub TrustedTeleporter: Option<(Location, Asset)> = Some((
					AssetHubLocation::get(),
					Asset { fun: Fungible(UNITS), id: AssetId(RelayLocation::get()) },
				));
				pub const CheckedAccount: Option<(AccountId, xcm_builder::MintLocation)> = None;
				pub const TrustedReserve: Option<(Location, Asset)> = None;
			}

			impl pezpallet_xcm_benchmarks::fungible::Config for Runtime {
				type TransactAsset = Balances;

				type CheckedAccount = CheckedAccount;
				type TrustedTeleporter = TrustedTeleporter;
				type TrustedReserve = TrustedReserve;

				fn get_asset() -> Asset {
					Asset {
						id: AssetId(RelayLocation::get()),
						fun: Fungible(UNITS),
					}
				}
			}

			impl pezpallet_xcm_benchmarks::generic::Config for Runtime {
				type RuntimeCall = RuntimeCall;
				type TransactAsset = Balances;

				fn worst_case_response() -> (u64, Response) {
					(0u64, Response::Version(Default::default()))
				}

				fn worst_case_asset_exchange() -> Result<(Assets, Assets), BenchmarkError> {
					Err(BenchmarkError::Skip)
				}

				fn universal_alias() -> Result<(Location, Junction), BenchmarkError> {
					Err(BenchmarkError::Skip)
				}

				fn transact_origin_and_runtime_call() -> Result<(Location, RuntimeCall), BenchmarkError> {
					Ok((AssetHubLocation::get(), pezframe_system::Call::remark_with_event { remark: vec![] }.into()))
				}

				fn subscribe_origin() -> Result<Location, BenchmarkError> {
					Ok(AssetHubLocation::get())
				}

				fn claimable_asset() -> Result<(Location, Location, Assets), BenchmarkError> {
					let origin = AssetHubLocation::get();
					let assets: Assets = (AssetId(RelayLocation::get()), 1_000 * UNITS).into();
					let ticket = Location::new(0, []);
					Ok((origin, ticket, assets))
				}

				fn worst_case_for_trader() -> Result<(Asset, WeightLimit), BenchmarkError> {
					Ok((Asset {
						id: AssetId(RelayLocation::get()),
						fun: Fungible(1_000_000 * UNITS),
					}, WeightLimit::Limited(Weight::from_parts(5000, 5000))))
				}

				fn unlockable_asset() -> Result<(Location, Location, Asset), BenchmarkError> {
					Err(BenchmarkError::Skip)
				}

				fn export_message_origin_and_destination(
				) -> Result<(Location, NetworkId, InteriorLocation), BenchmarkError> {
					Err(BenchmarkError::Skip)
				}

				fn alias_origin() -> Result<(Location, Location), BenchmarkError> {
					// `TrustedAliasers` lets any origin alias into its own child, so a sibling
					// aliasing into an account under itself is admitted without setup. Skipping
					// here left `AliasOrigin` with no measured weight on this chain.
					Ok((
						Location::new(1, [Teyrchain(1001)]),
						Location::new(1, [Teyrchain(1001), AccountId32 { id: [111u8; 32], network: None }]),
					))
				}
			}

			type XcmBalances = pezpallet_xcm_benchmarks::fungible::Pezpallet::<Runtime>;
			type XcmGeneric = pezpallet_xcm_benchmarks::generic::Pezpallet::<Runtime>;
			type PeopleAssets = pezpallet_assets::Pezpallet::<Runtime>;

			use pezframe_support::traits::WhitelistedStorageKeys;
			let whitelist: Vec<TrackedStorageKey> = AllPalletsWithSystem::whitelisted_storage_keys();

			let mut batches = Vec::<BenchmarkBatch>::new();
			let params = (&config, &whitelist);
			add_benchmarks!(params, batches);

			Ok(batches)
		}
	}

	impl pezsp_genesis_builder::GenesisBuilder<Block> for Runtime {
		fn build_state(config: Vec<u8>) -> pezsp_genesis_builder::Result {
			build_state::<RuntimeGenesisConfig>(config)
		}

		fn get_preset(id: &Option<pezsp_genesis_builder::PresetId>) -> Option<Vec<u8>> {
			get_preset::<RuntimeGenesisConfig>(id, &genesis_config_presets::get_preset)
		}

		fn preset_names() -> Vec<pezsp_genesis_builder::PresetId> {
			genesis_config_presets::preset_names()
		}
	}

	impl xcm_runtime_pezapis::trusted_query::TrustedQueryApi<Block> for Runtime {
		fn is_trusted_reserve(asset: VersionedAsset, location: VersionedLocation) -> xcm_runtime_pezapis::trusted_query::XcmTrustedQueryResult {
			PezkuwiXcm::is_trusted_reserve(asset, location)
		}
		fn is_trusted_teleporter(asset: VersionedAsset, location: VersionedLocation) -> xcm_runtime_pezapis::trusted_query::XcmTrustedQueryResult {
			PezkuwiXcm::is_trusted_teleporter(asset, location)
		}
	}

	impl pezcumulus_primitives_core::GetTeyrchainInfo<Block> for Runtime {
		fn teyrchain_id() -> ParaId {
			TeyrchainInfo::teyrchain_id()
		}
	}

	impl pezcumulus_primitives_core::TargetBlockRate<Block> for Runtime {
		fn target_block_rate() -> u32 {
			1
		}
	}

	impl pezpallet_navnisan::runtime_api::NavnisanApi<Block, AccountId, pezpallet_tiki::Tiki, Balance> for Runtime {
		fn resolve(name: Vec<u8>) -> Option<pezpallet_navnisan::runtime_api::Resolution<AccountId, pezpallet_tiki::Tiki>> {
			Navnisan::api_resolve(&name)
		}
		fn text(name: Vec<u8>, key: Vec<u8>) -> Option<Vec<u8>> {
			Navnisan::api_text(&name, &key)
		}
		fn reverse(who: AccountId) -> Option<Vec<u8>> {
			Navnisan::api_reverse(&who)
		}
		fn price(label: Vec<u8>, years: u32) -> Option<Balance> {
			Navnisan::api_price(&label, years)
		}
		fn availability(label: Vec<u8>) -> pezpallet_navnisan::runtime_api::Availability {
			Navnisan::api_availability(&label)
		}
	}
}

/// The register's own rules, in storage rather than in the binary.
///
/// These are the numbers that decide how fast the electorate can grow and how wide one
/// person's mistake reaches. They were compile-time constants, which meant changing one took a
/// runtime upgrade -- a referendum. Moving them to storage is what gives a governance track
/// something to turn; it is also, by itself, a loosening, so `AdminOrigin` below is deliberately
/// Root until the register-rules track exists to hold them at their proper pace.
///
/// The defaults are the constants they replace, so genesis behaves exactly as it did.
#[dynamic_params(RuntimeParameters, pezpallet_parameters::Parameters::<Runtime>)]
pub mod dynamic_params {
	use super::*;

	#[dynamic_pezpallet_params]
	#[codec(index = 0)]
	pub mod qeyd {
		/// How long a new citizen waits before vouching for anyone.
		///
		/// Bounds how *fast* a chain of vouching can deepen. There is no bound on how *wide*
		/// one citizen may vouch: the referral score's ceiling caps what width is worth, and
		/// a record of revoked vouches suspends it.
		#[codec(index = 0)]
		/// Compressed in a rehearsal build, for the same reason the track periods are: a
		/// register that takes a day per generation cannot be grown to the population gate
		/// inside a test run, and the gate is what opens the first cross-chain path.
		/// Production keeps the day.
		pub static VouchingWaitingPeriod: BlockNumber =
			pezkuwi_runtime_common::rehearsal_period!(1 * DAYS, DAYS);

		// Indices 1 and 2 held the vouching quota, removed 2026-10-21; not reused.

		/// The number of good referrals at which the referral score is full.
		///
		/// Not a limit on vouching -- there is none -- but the point past which more vouches
		/// add nothing to standing.
		#[codec(index = 3)]
		pub static ReferralScoreCeiling: u32 = 50;

		/// Revocations before a voucher's record is judged at all.
		///
		/// The floor keeps a rate from meaning anything on small numbers; the share below keeps
		/// a prolific and honest voucher from being stopped by three mistakes in a hundred.
		#[codec(index = 4)]
		pub static SuspensionRevocationFloor: u32 = 3;

		/// The share of revocations that suspends a voucher.
		#[codec(index = 5)]
		pub static SuspensionRevocationPercent: u32 = 20;

		/// Trust lost per revoked referral.
		#[codec(index = 6)]
		pub static PenaltyPerRevocation: u32 = 10;

		/// A lower figure for the population gate, if the register decides the specified one
		/// was wrong.
		///
		/// Defaults to the specified threshold, so until a referendum says otherwise this
		/// changes nothing. It is read as a minimum against that constant, so it can only move
		/// the gate down -- pushing the citizens' first payment further away is not something
		/// any origin here should be able to do.
		///
		/// Safe to leave on the register's own track even though the gate guards most of the
		/// supply: below `MinElectorate` a referendum on this chain cannot carry at all, so the
		/// handful of citizens who exist before the gate fires cannot reach it.
		///
		/// Defaults to this chain's `WelatiPopulationThreshold`, which is a hundred here and a
		/// hundred thousand on the mainnet -- the default has to follow the constant it can
		/// only lower, or the `min()` above silently reinstates the mainnet's gate on a testnet.
		#[codec(index = 7)]
		pub static PopulationThresholdOverride: u32 = 100;
	}
}

#[cfg(feature = "runtime-benchmarks")]
impl Default for RuntimeParameters {
	fn default() -> Self {
		RuntimeParameters::Qeyd(dynamic_params::qeyd::Parameters::ReferralScoreCeiling(
			dynamic_params::qeyd::ReferralScoreCeiling,
			Some(50),
		))
	}
}

impl pezpallet_parameters::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type RuntimeParameters = RuntimeParameters;
	// The `qeyd_rules` track, and deliberately nothing else -- not Root.
	//
	// Root reaches this chain two ways: track 0, a referendum that decides in twenty-eight
	// days, and the relay. Leaving either of them here would make the ninety-day track
	// optional, and an optional slow path is a fast path: nobody takes the long road when the
	// short one arrives at the same place.
	//
	// Not `RegisterAuthority` either. The court writes the register's *entries*; these are the
	// *rules under which entries are made*, and a body that holds both has no rule above it.
	//
	// The escape hatch is the honest one: a runtime upgrade can still change the defaults, and
	// an upgrade is the constitution being amended, which is what changing this ought to be.
	type AdminOrigin = pezframe_support::traits::AsEnsureOriginWithArg<governance::QeydRules>;
	// The pallet's reference weight. A zero-weight extrinsic is a free block; a measured
	// number for this chain comes with the next benchmarking pass.
	type WeightInfo = weights::pezpallet_parameters::WeightInfo<Runtime>;
}

pezcumulus_pezpallet_teyrchain_system::register_validate_block! {
	Runtime = Runtime,
	BlockExecutor = pezcumulus_pezpallet_aura_ext::BlockExecutor::<Runtime, Executive>,
}

/// A multisig's inner call is dispatched from the multisig's own account, where no proxy
/// filter follows it. A restricted delegate therefore signs nothing in the principal's name
/// on a multisig: it may withdraw an approval, and that is all.
#[cfg(test)]
mod a_restricted_proxy_approves_nothing_on_a_multisig {
	use super::*;
	use pezframe_support::traits::InstanceFilter;

	#[test]
	fn it_can_cancel_and_cannot_approve_or_execute() {
		let inner =
			|| Box::new(RuntimeCall::System(pezframe_system::Call::remark { remark: vec![] }));
		let signing = || {
			vec![
				RuntimeCall::Multisig(pezpallet_multisig::Call::as_multi_threshold_1 {
					other_signatories: vec![],
					call: inner(),
				}),
				RuntimeCall::Multisig(pezpallet_multisig::Call::as_multi {
					threshold: 2,
					other_signatories: vec![],
					maybe_timepoint: None,
					call: inner(),
					max_weight: Weight::zero(),
				}),
				RuntimeCall::Multisig(pezpallet_multisig::Call::approve_as_multi {
					threshold: 2,
					other_signatories: vec![],
					maybe_timepoint: None,
					call_hash: [0u8; 32],
					max_weight: Weight::zero(),
				}),
			]
		};
		let cancel = RuntimeCall::Multisig(pezpallet_multisig::Call::cancel_as_multi {
			threshold: 2,
			other_signatories: vec![],
			timepoint: Default::default(),
			call_hash: [0u8; 32],
		});
		for kind in [
			ProxyType::NonTransfer,
			ProxyType::CancelProxy,
			ProxyType::Identity,
			ProxyType::IdentityJudgement,
			ProxyType::Collator,
		] {
			for call in signing() {
				assert!(!kind.filter(&call), "{kind:?} let a delegate make {call:?}");
			}
		}
		assert!(ProxyType::NonTransfer.filter(&cancel));
		assert!(ProxyType::Any.filter(&signing()[0]));
	}
}
