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

//! # Asset Hub Pezkuwichain Runtime
//!
//! Asset Hub Pezkuwichain, is the test network for its Dicle cousin.

#![cfg_attr(not(feature = "std"), no_std)]
#![recursion_limit = "512"]

// Make the WASM binary available.
#[cfg(feature = "std")]
include!(concat!(env!("OUT_DIR"), "/wasm_binary.rs"));

mod bag_thresholds;
// Public so the emulated test fixtures can build their Asset Hub from the same asset
// ids the launch preset uses, rather than from a copy that drifts.
pub mod genesis_config_presets;
pub mod governance;
// Public so the integration tests can hold the emission rule to its ceiling.
pub mod staking;
pub mod weights;
pub mod xcm_config;

// Re-export staking configurations
pub use staking::*;

extern crate alloc;

use alloc::{vec, vec::Vec};
use governance::pezpallet_custom_origins;
use pez_assets_common::{
	foreign_creators::ForeignCreators,
	local_and_foreign_assets::{LocalFromLeft, TargetFromLeft},
	matching::{FromNetwork, FromSiblingTeyrchain},
	AssetIdForPoolAssets, AssetIdForPoolAssetsConvert, AssetIdForTrustBackedAssetsConvert,
};
use pezbp_asset_hub_pezkuwichain::CreateForeignAssetDeposit;
use pezcumulus_pezpallet_teyrchain_system::{
	RelayNumberMonotonicallyIncreases, RelaychainDataProvider,
};
use pezcumulus_primitives_core::AggregateMessageOrigin;
use pezsp_api::impl_runtime_apis;
use pezsp_core::{crypto::KeyTypeId, OpaqueMetadata};
use pezsp_runtime::{
	generic, impl_opaque_keys,
	traits::{AccountIdConversion, BlakeTwo256, Block as BlockT, Verify},
	transaction_validity::{TransactionSource, TransactionValidity},
	ApplyExtrinsicResult, FixedU128, Permill, Perquintill,
};
use testnet_teyrchains_constants::zagros::{
	locations::PeopleLocation, snowbridge::EthereumNetwork,
};

#[cfg(feature = "std")]
use pezsp_version::NativeVersion;
use pezsp_version::RuntimeVersion;

use codec::{Decode, DecodeWithMemTracking, Encode, MaxEncodedLen};
pub use pez_assets_common::local_and_foreign_assets::ForeignAssetReserveData;
use pezcumulus_primitives_core::ParaId;
use pezframe_support::{
	construct_runtime, derive_impl,
	dispatch::DispatchClass,
	dynamic_params::{dynamic_params, dynamic_pezpallet_params},
	genesis_builder_helper::{build_state, get_preset},
	ord_parameter_types, parameter_types,
	traits::tokens::imbalance::ResolveTo,
	traits::{
		fungible, fungibles, tokens::imbalance::ResolveAssetTo, AsEnsureOriginWithArg, ConstBool,
		ConstU128, ConstU32, ConstU64, ConstU8, ConstantStoragePrice, EitherOfDiverse, Equals,
		InstanceFilter, Nothing, TransformOrigin,
	},
	weights::{ConstantMultiplier, Weight},
	BoundedVec, PalletId,
};
use pezframe_system::{
	limits::{BlockLength, BlockWeights},
	EnsureRoot, EnsureSigned, EnsureSignedBy,
};
use pezpallet_asset_conversion_tx_payment::SwapAssetAdapter;
use pezpallet_assets_precompiles::{InlineIdConfig, ERC20};
use pezpallet_collator_selection::StakingPotAccountId;
use pezpallet_nfts::PalletFeatures;
use pezpallet_revive::evm::runtime::EthExtra;
use pezpallet_xcm_precompiles::XcmPrecompile;
use pezsp_runtime::Perbill;
use testnet_teyrchains_constants::pezkuwichain::{consensus::*, currency::*, time::*};
use teyrchains_common::{
	impls::DealWithFees,
	message_queue::{NarrowOriginToSibling, ParaIdToSibling},
	AccountId, AssetIdForTrustBackedAssets, AuraId, Balance, BlockNumber, CollectionId, Hash,
	Header, ItemId, Nonce, AVERAGE_ON_INITIALIZE_RATIO, NORMAL_DISPATCH_RATIO,
};
// The signature this runtime accepts. The emergency build (`post-quantum-only`) refuses every
// elliptic-curve signature and keeps only duqat; see `pezsp_runtime::PostQuantumOnly`.
#[cfg(feature = "post-quantum-only")]
use pezsp_runtime::PostQuantumOnly as Signature;
#[cfg(not(feature = "post-quantum-only"))]
use teyrchains_common::Signature;
use xcm_config::{
	ForeignAssetsConvertedConcreteId, GovernanceLocation, LocationToAccountId,
	PoolAssetsConvertedConcreteId, PoolAssetsPalletLocation, TokenLocation,
	TrustBackedAssetsConvertedConcreteId, TrustBackedAssetsPalletLocation, XcmConfig,
};

#[cfg(test)]
mod tests;

#[cfg(any(feature = "std", test))]
pub use pezsp_runtime::BuildStorage;

// Pezkuwi imports
use pezkuwi_runtime_common::{prod_or_fast, BlockHashCount, SlowAdjustingFeeUpdate};
use pezpallet_xcm::{EnsureXcm, IsVoiceOfBody};
#[cfg(feature = "runtime-benchmarks")]
use xcm::latest::prelude::{
	Asset, Assets as XcmAssets, Fungible, Here, InteriorLocation, Junction, Junction::*, Location,
	NetworkId, ParentThen, Response, WeightLimit, XCM_VERSION,
};
use xcm::{
	latest::prelude::{AssetId, BodyId},
	Version as XcmVersion, VersionedAsset, VersionedAssetId, VersionedAssets, VersionedLocation,
	VersionedXcm,
};
use xcm_runtime_pezapis::{
	dry_run::{CallDryRunEffects, Error as XcmDryRunApiError, XcmDryRunEffects},
	fees::Error as XcmPaymentApiError,
};

#[cfg(feature = "runtime-benchmarks")]
use pezframe_support::traits::PalletInfoAccess;
use weights::{BlockExecutionWeight, ExtrinsicBaseWeight, RocksDbWeight};

impl_opaque_keys! {
	pub struct SessionKeys {
		pub aura: Aura,
	}
}

/// Spec version of the normal build. The emergency build (`post-quantum-only`) of the same
/// commit is one higher, so that it can replace the normal build on a live chain: `set_code`
/// takes only a higher spec version. A real emergency then needs no new commit, only a build.
const SPEC_VERSION: u32 = 1_020_024;
/// Transaction version, the same in both builds.
const TRANSACTION_VERSION: u32 = 16;

#[cfg(not(feature = "post-quantum-only"))]
#[pezsp_version::runtime_version]
pub const VERSION: RuntimeVersion = RuntimeVersion {
	spec_name: alloc::borrow::Cow::Borrowed("asset-hub-zagros"),
	impl_name: alloc::borrow::Cow::Borrowed("asset-hub-zagros"),
	authoring_version: 1,
	spec_version: 1_020_024,
	impl_version: 0,
	apis: RUNTIME_API_VERSIONS,
	transaction_version: 16,
	system_version: 1,
};

/// Runtime version of the emergency post-quantum-only build.
#[cfg(feature = "post-quantum-only")]
#[pezsp_version::runtime_version]
pub const VERSION: RuntimeVersion = RuntimeVersion {
	spec_name: alloc::borrow::Cow::Borrowed("asset-hub-zagros"),
	impl_name: alloc::borrow::Cow::Borrowed("asset-hub-zagros"),
	authoring_version: 1,
	spec_version: 1_020_025,
	impl_version: 0,
	apis: RUNTIME_API_VERSIONS,
	transaction_version: 16,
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

// Configure FRAME pallets to include in runtime.
#[derive_impl(pezframe_system::config_preludes::TeyrchainDefaultConfig)]
impl pezframe_system::Config for Runtime {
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
	type MaxConsumers = pezframe_support::traits::ConstU32<16>;
	// `pezpallet_revive::Config::AutoMap` is on for this chain. Turning it on disables the
	// `map_account` dispatchable -- it returns `Ok(())` and maps nothing -- and moves the
	// mapping to these two hooks. They were left at their default of `()` when `AutoMap` was
	// adopted, so nothing was ever mapped and every signed contract call was refused with
	// `AccountUnmapped`, including for users who dutifully called `map_account` first.
	type OnNewAccount = pezpallet_revive::AutoMapper<Runtime>;
	type OnKilledAccount = pezpallet_revive::AutoMapper<Runtime>;
	type SingleBlockMigrations = Migrations;
	// The pallet sits in this runtime at index 6, but leaving this at the default `()`
	// leaves it unreachable: `frame_system` never hands it a block, so a multi-block
	// migration would silently never run. Both People chains already wire it this way,
	// and the migrations pallet's own integrity test asserts it.
	type MultiBlockMigrator = MultiBlockMigrations;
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
	type MaxLocks = ConstU32<50>;
	/// The type for recording an account's balance.
	type Balance = Balance;
	/// The ubiquitous event type.
	type RuntimeEvent = RuntimeEvent;
	/// Dust -- what is left in an account too small to keep -- goes where this chain's fee
	/// income goes, rather than being dropped.
	///
	/// `()` destroys it. Small per account and not small across a population, and on a chain
	/// that collects fees for its treasury there is no reason for the remainder to be the one
	/// thing that vanishes. Upstream stopped dropping it too, with a pallet of its own; this
	/// gets the same result without taking on a new pallet.
	type DustRemoval = ResolveTo<StakingPotAccountId<Runtime>, Balances>;
	type ExistentialDeposit = ExistentialDeposit;
	type AccountStore = System;
	type WeightInfo = weights::pezpallet_balances::WeightInfo<Runtime>;
	type MaxReserves = ConstU32<50>;
	type ReserveIdentifier = [u8; 8];
	type RuntimeHoldReason = RuntimeHoldReason;
	type RuntimeFreezeReason = RuntimeFreezeReason;
	type FreezeIdentifier = RuntimeFreezeReason;
	type MaxFreezes = ConstU32<50>;
	type DoneSlashHandler = ();
}

parameter_types! {
	/// Relay Chain `TransactionByteFee` / 10
	pub const TransactionByteFee: Balance = MILLICENTS;
}

/// `pezpallet_revive` requires this specific `WeightToFee` implementation: the contract
/// pallet assumes a fixed relationship between weight and fee, and enforces it at compile
/// time. Keeping it here is what allows Ethereum transactions to be priced consistently with
/// native ones.
pub type WeightToFee = pezpallet_revive::evm::fees::BlockRatioFee<
	// p
	CENTS,
	// q
	{ 100 * ExtrinsicBaseWeight::get().ref_time() as u128 },
	Runtime,
	Balance,
>;

impl pezpallet_transaction_payment::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type OnChargeTransaction =
		pezpallet_transaction_payment::FungibleAdapter<Balances, DealWithFees<Runtime>>;
	type WeightToFee = WeightToFee;
	type LengthToFee = ConstantMultiplier<Balance, TransactionByteFee>;
	type FeeMultiplierUpdate = SlowAdjustingFeeUpdate<Self>;
	type OperationalFeeMultiplier = ConstU8<5>;
	type WeightInfo = weights::pezpallet_transaction_payment::WeightInfo<Runtime>;
}

parameter_types! {
	pub const AssetDeposit: Balance = UNITS / 10; // 1 / 10 UNITS deposit to create asset
	pub const AssetAccountDeposit: Balance = deposit(1, 16);
	pub const ApprovalDeposit: Balance = EXISTENTIAL_DEPOSIT;
	pub const AssetsStringLimit: u32 = 50;
	/// Key = 32 bytes, Value = 36 bytes (32+1+1+1+1)
	// https://github.com/pezkuwichain/pezkuwi-DKS/blob/main/bizinikiwi/pezframe/assets/src/lib.rs#L257L271
	pub const MetadataDepositBase: Balance = deposit(1, 68);
	pub const MetadataDepositPerByte: Balance = deposit(0, 1);
}

/// We allow root to execute privileged asset operations.
pub type AssetsForceOrigin = EnsureRoot<AccountId>;

// Called "Trust Backed" assets because these are generally registered by some account, and users of
// the asset assume it has some claimed backing. The pezpallet is called `Assets` in
// `construct_runtime` to avoid breaking changes on storage reads.
/// The airdrop pot, as a second treasury.
///
/// `Instance2` because `Instance1` is free but reads as "the first one of these", and there is
/// only ever meant to be one ordinary treasury. Numbered rather than named for the same reason
/// every instance here is: the type is what the storage prefix is derived from, and renaming it
/// after genesis moves every key it owns.
pub type AirdropPotInstance = pezpallet_treasury::Instance2;

/// The presale pot, as a third treasury.
///
/// Separate from the airdrop pot because the two answer to different bodies and hold different
/// money: the airdrop is a distribution the President and Prime Minister authorise, the presale
/// is the sale of half the supply and Parliament authorises it. One pot with two doors would
/// let either body's ceiling be reached through the other's.
pub type PresalePotInstance = pezpallet_treasury::Instance3;

pub type TrustBackedAssetsInstance = pezpallet_assets::Instance1;
type TrustBackedAssetsCall = pezpallet_assets::Call<Runtime, TrustBackedAssetsInstance>;
impl pezpallet_assets::Config<TrustBackedAssetsInstance> for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type Balance = Balance;
	type AssetId = AssetIdForTrustBackedAssets;
	type AssetIdParameter = codec::Compact<AssetIdForTrustBackedAssets>;
	type ReserveData = ();
	type Currency = Balances;
	type CreateOrigin = AsEnsureOriginWithArg<EnsureSigned<AccountId>>;
	type ForceOrigin = AssetsForceOrigin;
	type AssetDeposit = AssetDeposit;
	type MetadataDepositBase = MetadataDepositBase;
	type MetadataDepositPerByte = MetadataDepositPerByte;
	type ApprovalDeposit = ApprovalDeposit;
	type StringLimit = AssetsStringLimit;
	type Holder = ();
	type Freezer = AssetsFreezer;
	type Extra = ();
	type WeightInfo = weights::pezpallet_assets_local::WeightInfo<Runtime>;
	type CallbackHandle = pezpallet_assets::AutoIncAssetId<Runtime, TrustBackedAssetsInstance>;
	type AssetAccountDeposit = AssetAccountDeposit;
	type RemoveItemsLimit = pezframe_support::traits::ConstU32<1000>;
	#[cfg(feature = "runtime-benchmarks")]
	type BenchmarkHelper = TrustBackedAssetsBenchmarkHelper;
}

/// Genesis sets `NextAssetId`, and while it is set `force_create` accepts that id and no other.
/// The pallet's default helper asks for id 0, which the benchmarks then fail to create; this
/// hands out the id the chain will actually accept. Every benchmark starts from genesis and
/// creates at most one asset, so the value is stable for the reference lookups that follow.
#[cfg(feature = "runtime-benchmarks")]
pub struct TrustBackedAssetsBenchmarkHelper;
#[cfg(feature = "runtime-benchmarks")]
impl pezpallet_assets::BenchmarkHelper<codec::Compact<AssetIdForTrustBackedAssets>, ()>
	for TrustBackedAssetsBenchmarkHelper
{
	fn create_asset_id_parameter(_id: u32) -> codec::Compact<AssetIdForTrustBackedAssets> {
		codec::Compact(genesis_config_presets::FIRST_AUTO_ASSET_ID)
	}

	fn create_reserve_id_parameter(_id: u32) {}
}

// Allow Freezes for the `Assets` pezpallet
pub type AssetsFreezerInstance = pezpallet_assets_freezer::Instance1;
impl pezpallet_assets_freezer::Config<AssetsFreezerInstance> for Runtime {
	type RuntimeFreezeReason = RuntimeFreezeReason;
	type RuntimeEvent = RuntimeEvent;
}

parameter_types! {
	pub const AssetConversionPalletId: PalletId = PalletId(*b"py/ascon");
	/// Liquidity provider fee, now expressed as a rate rather than a raw numerator.
	pub LpFee: Permill = Permill::from_rational(3u32, 1_000u32); // 0.3%, unchanged
	pub const LiquidityWithdrawalFee: Permill = Permill::from_percent(0);
}

ord_parameter_types! {
	pub const AssetConversionOrigin: pezsp_runtime::AccountId32 =
		AccountIdConversion::<pezsp_runtime::AccountId32>::into_account_truncating(&AssetConversionPalletId::get());
}

pub type PoolAssetsInstance = pezpallet_assets::Instance3;
impl pezpallet_assets::Config<PoolAssetsInstance> for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type Balance = Balance;
	type RemoveItemsLimit = ConstU32<1000>;
	type AssetId = AssetIdForPoolAssets;
	type AssetIdParameter = u32;
	type ReserveData = ();
	type Currency = Balances;
	type CreateOrigin =
		AsEnsureOriginWithArg<EnsureSignedBy<AssetConversionOrigin, pezsp_runtime::AccountId32>>;
	type ForceOrigin = AssetsForceOrigin;
	// Deposits are zero because creation/admin is limited to Asset Conversion pezpallet.
	type AssetDeposit = ConstU128<0>;
	type AssetAccountDeposit = ConstU128<0>;
	type MetadataDepositBase = ConstU128<0>;
	type MetadataDepositPerByte = ConstU128<0>;
	type ApprovalDeposit = ApprovalDeposit;
	type StringLimit = ConstU32<50>;
	type Holder = ();
	type Freezer = PoolAssetsFreezer;
	type Extra = ();
	type WeightInfo = weights::pezpallet_assets_pool::WeightInfo<Runtime>;
	type CallbackHandle = ();
	#[cfg(feature = "runtime-benchmarks")]
	type BenchmarkHelper = ();
}

// Allow Freezes for the `PoolAssets` pezpallet
pub type PoolAssetsFreezerInstance = pezpallet_assets_freezer::Instance3;
impl pezpallet_assets_freezer::Config<PoolAssetsFreezerInstance> for Runtime {
	type RuntimeFreezeReason = RuntimeFreezeReason;
	type RuntimeEvent = RuntimeEvent;
}

/// Union fungibles implementation for `Assets` and `ForeignAssets`.
pub type LocalAndForeignAssets = fungibles::UnionOf<
	Assets,
	ForeignAssets,
	LocalFromLeft<
		AssetIdForTrustBackedAssetsConvert<TrustBackedAssetsPalletLocation, xcm::v5::Location>,
		AssetIdForTrustBackedAssets,
		xcm::v5::Location,
	>,
	xcm::v5::Location,
	AccountId,
>;

/// Union fungibles implementation for `AssetsFreezer` and `ForeignAssetsFreezer`.
pub type LocalAndForeignAssetsFreezer = fungibles::UnionOf<
	AssetsFreezer,
	ForeignAssetsFreezer,
	LocalFromLeft<
		AssetIdForTrustBackedAssetsConvert<TrustBackedAssetsPalletLocation, xcm::v5::Location>,
		AssetIdForTrustBackedAssets,
		xcm::v5::Location,
	>,
	xcm::v5::Location,
	AccountId,
>;

/// Union fungibles implementation for [`LocalAndForeignAssets`] and [`Balances`].
pub type NativeAndNonPoolAssets = fungible::UnionOf<
	Balances,
	LocalAndForeignAssets,
	TargetFromLeft<TokenLocation, xcm::v5::Location>,
	xcm::v5::Location,
	AccountId,
>;

/// Union fungibles implementation for [`LocalAndForeignAssetsFreezer`] and [`Balances`].
pub type NativeAndNonPoolAssetsFreezer = fungible::UnionOf<
	Balances,
	LocalAndForeignAssetsFreezer,
	TargetFromLeft<TokenLocation, xcm::v5::Location>,
	xcm::v5::Location,
	AccountId,
>;

/// Union fungibles implementation for [`PoolAssets`] and [`NativeAndNonPoolAssets`].
///
/// NOTE: Should be kept updated to include ALL balances and assets in the runtime.
pub type NativeAndAllAssets = fungibles::UnionOf<
	PoolAssets,
	NativeAndNonPoolAssets,
	LocalFromLeft<
		AssetIdForPoolAssetsConvert<PoolAssetsPalletLocation, xcm::v5::Location>,
		AssetIdForPoolAssets,
		xcm::v5::Location,
	>,
	xcm::v5::Location,
	AccountId,
>;

/// Union fungibles implementation for [`PoolAssetsFreezer`] and [`NativeAndNonPoolAssetsFreezer`].
///
/// NOTE: Should be kept updated to include ALL balances and assets in the runtime.
pub type NativeAndAllAssetsFreezer = fungibles::UnionOf<
	PoolAssetsFreezer,
	NativeAndNonPoolAssetsFreezer,
	LocalFromLeft<
		AssetIdForPoolAssetsConvert<PoolAssetsPalletLocation, xcm::v5::Location>,
		AssetIdForPoolAssets,
		xcm::v5::Location,
	>,
	xcm::v5::Location,
	AccountId,
>;

pub type PoolIdToAccountId = pezpallet_asset_conversion::AccountIdConverter<
	AssetConversionPalletId,
	(xcm::v5::Location, xcm::v5::Location),
>;

impl pezpallet_asset_conversion::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type Balance = Balance;
	type HigherPrecisionBalance = pezsp_core::U256;
	type AssetKind = xcm::v5::Location;
	type Assets = NativeAndNonPoolAssets;
	type PoolId = (Self::AssetKind, Self::AssetKind);
	type PoolLocator = pezpallet_asset_conversion::WithFirstAsset<
		TokenLocation,
		AccountId,
		Self::AssetKind,
		PoolIdToAccountId,
	>;
	type PoolAssetId = u32;
	type PoolAssets = PoolAssets;
	type PoolSetupFee = ConstU128<0>; // Asset class deposit fees are sufficient to prevent spam
	type PoolSetupFeeAsset = TokenLocation;
	type PoolSetupFeeTarget = ResolveAssetTo<AssetConversionOrigin, Self::Assets>;
	type LiquidityWithdrawalFee = LiquidityWithdrawalFee;
	type LPFee = LpFee;
	type PalletId = AssetConversionPalletId;
	type MaxSwapPathLength = ConstU32<3>;
	type MintMinLiquidity = ConstU128<100>;
	type WeightInfo = weights::pezpallet_asset_conversion::WeightInfo<Runtime>;
	#[cfg(feature = "runtime-benchmarks")]
	type BenchmarkHelper = pez_assets_common::benchmarks::AssetPairFactory<
		TokenLocation,
		teyrchain_info::Pezpallet<Runtime>,
		xcm_config::TrustBackedAssetsPalletIndex,
		xcm::v5::Location,
	>;
}

impl pezpallet_asset_conversion_ops::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type PriorAccountIdConverter = pezpallet_asset_conversion::AccountIdConverterNoSeed<
		<Runtime as pezpallet_asset_conversion::Config>::PoolId,
	>;
	type AssetsRefund = <Runtime as pezpallet_asset_conversion::Config>::Assets;
	type PoolAssetsRefund = <Runtime as pezpallet_asset_conversion::Config>::PoolAssets;
	type PoolAssetsTeam = <Runtime as pezpallet_asset_conversion::Config>::PoolAssets;
	type DepositAsset = Balances;
	type WeightInfo = weights::pezpallet_asset_conversion_ops::WeightInfo<Runtime>;
}

parameter_types! {
	pub const ForeignAssetsAssetDeposit: Balance = CreateForeignAssetDeposit::get();
	pub const ForeignAssetsAssetAccountDeposit: Balance = AssetAccountDeposit::get();
	pub const ForeignAssetsApprovalDeposit: Balance = ApprovalDeposit::get();
	pub const ForeignAssetsAssetsStringLimit: u32 = AssetsStringLimit::get();
	pub const ForeignAssetsMetadataDepositBase: Balance = MetadataDepositBase::get();
	pub const ForeignAssetsMetadataDepositPerByte: Balance = MetadataDepositPerByte::get();
}

/// Assets managed by some foreign location. Note: we do not declare a `ForeignAssetsCall` type, as
/// this type is used in proxy definitions. We assume that a foreign location would not want to set
/// an individual, local account as a proxy for the issuance of their assets. This issuance should
/// be managed by the foreign location's governance.
pub type ForeignAssetsInstance = pezpallet_assets::Instance2;
impl pezpallet_assets::Config<ForeignAssetsInstance> for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type Balance = Balance;
	type AssetId = xcm::v5::Location;
	type AssetIdParameter = xcm::v5::Location;
	type ReserveData = ForeignAssetReserveData;
	type Currency = Balances;
	type CreateOrigin = ForeignCreators<
		(
			FromSiblingTeyrchain<teyrchain_info::Pezpallet<Runtime>, xcm::v5::Location>,
			FromNetwork<xcm_config::UniversalLocation, EthereumNetwork, xcm::v5::Location>,
			xcm_config::bridging::to_pezkuwichain::PezkuwichainOrEthereumAssetFromAssetHubPezkuwichain,
		),
		LocationToAccountId,
		AccountId,
		xcm::v5::Location,
	>;
	type ForceOrigin = AssetsForceOrigin;
	type AssetDeposit = ForeignAssetsAssetDeposit;
	type MetadataDepositBase = ForeignAssetsMetadataDepositBase;
	type MetadataDepositPerByte = ForeignAssetsMetadataDepositPerByte;
	type ApprovalDeposit = ForeignAssetsApprovalDeposit;
	type StringLimit = ForeignAssetsAssetsStringLimit;
	type Holder = ();
	type Freezer = ForeignAssetsFreezer;
	type Extra = ();
	type WeightInfo = weights::pezpallet_assets_foreign::WeightInfo<Runtime>;
	type CallbackHandle = ();
	type AssetAccountDeposit = ForeignAssetsAssetAccountDeposit;
	type RemoveItemsLimit = pezframe_support::traits::ConstU32<1000>;
	#[cfg(feature = "runtime-benchmarks")]
	type BenchmarkHelper = pez_assets_common::benchmarks::LocationAssetsBenchmarkHelper;
}

// Allow Freezes for the `ForeignAssets` pezpallet
pub type ForeignAssetsFreezerInstance = pezpallet_assets_freezer::Instance2;
impl pezpallet_assets_freezer::Config<ForeignAssetsFreezerInstance> for Runtime {
	type RuntimeFreezeReason = RuntimeFreezeReason;
	type RuntimeEvent = RuntimeEvent;
}

parameter_types! {
	// One storage item; key size is 32; value is size 4+4+16+32 bytes = 56 bytes.
	pub const DepositBase: Balance = deposit(1, 88);
	// Additional storage item size of 32 bytes.
	pub const DepositFactor: Balance = deposit(0, 32);
	pub const MaxSignatories: u32 = 100;
}

impl pezpallet_multisig::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type RuntimeCall = RuntimeCall;
	type Currency = Balances;
	type DepositBase = DepositBase;
	type DepositFactor = DepositFactor;
	type MaxSignatories = MaxSignatories;
	type WeightInfo = weights::pezpallet_multisig::WeightInfo<Runtime>;
	type BlockNumberProvider = pezframe_system::Pezpallet<Runtime>;
}

impl pezpallet_utility::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type RuntimeCall = RuntimeCall;
	type PalletsOrigin = OriginCaller;
	type WeightInfo = weights::pezpallet_utility::WeightInfo<Runtime>;
}

parameter_types! {
	// One storage item; key size 32, value size 8; .
	pub const ProxyDepositBase: Balance = deposit(1, 40);
	// Additional storage item size of 33 bytes.
	pub const ProxyDepositFactor: Balance = deposit(0, 33);
	pub const MaxProxies: u16 = 32;
	// One storage item; key size 32, value size 16
	pub const AnnouncementDepositBase: Balance = deposit(1, 48);
	pub const AnnouncementDepositFactor: Balance = deposit(0, 66);
	pub const MaxPending: u16 = 32;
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
	/// Assets proxy. Can execute any call from `assets`, **including asset transfers**.
	Assets,
	/// Owner proxy. Can execute calls related to asset ownership.
	AssetOwner,
	/// Asset manager. Can execute calls related to asset management.
	AssetManager,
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
			// An allowlist, as on People. The deny-list it replaces named five pallets and left
			// every value-moving pallet added since open to the delegate: `PezkuwiXcm::execute`
			// withdrew the principal's HEZ and deposited it to the delegate, and foreign and
			// pool assets, swaps with a `send_to`, contract calls with a value and a staking
			// payee were reachable too. A pallet added to the runtime is now closed to
			// delegates until it is listed here.
			ProxyType::NonTransfer => {
				matches!(
					c,
					RuntimeCall::System(..) |
						RuntimeCall::Utility(..) |
						RuntimeCall::Multisig(pezpallet_multisig::Call::cancel_as_multi { .. }) |
						RuntimeCall::Proxy(..) |
						RuntimeCall::Scheduler(..) |
						RuntimeCall::Preimage(..) |
						RuntimeCall::Session(..) |
						RuntimeCall::CollatorSelection(..) |
						RuntimeCall::ConvictionVoting(..) |
						RuntimeCall::VoterList(..) |
						// Leaving a pool and collecting what it owes the principal; joining,
						// creating or running a pool can hand its rewards to another account.
						RuntimeCall::NominationPools(
							pezpallet_nomination_pools::Call::claim_payout { .. } |
								pezpallet_nomination_pools::Call::unbond { .. } |
								pezpallet_nomination_pools::Call::pool_withdraw_unbonded { .. } |
								pezpallet_nomination_pools::Call::withdraw_unbonded { .. }
						)
				) || match c {
					// These two reserve the principal's balance.
					RuntimeCall::Referenda(call) => !matches!(
						call,
						pezpallet_referenda::Call::submit { .. }
							| pezpallet_referenda::Call::place_decision_deposit { .. }
					),
					// Staking stays with the principal's stash, except where it is paid: a
					// delegate may not name another account as the payee.
					RuntimeCall::Staking(call) => match call {
						pezpallet_staking_async::Call::bond { payee, .. }
						| pezpallet_staking_async::Call::set_payee { payee } => {
							!matches!(payee, pezpallet_staking_async::RewardDestination::Account(_))
						},
						_ => true,
					},
					_ => false,
				}
			},
			ProxyType::CancelProxy => matches!(
				c,
				RuntimeCall::Proxy(pezpallet_proxy::Call::reject_announcement { .. })
					| RuntimeCall::Utility { .. }
					| RuntimeCall::Multisig(pezpallet_multisig::Call::cancel_as_multi { .. })
			),
			ProxyType::Assets => {
				matches!(
					c,
					RuntimeCall::Assets { .. }
						| RuntimeCall::Utility { .. }
						| RuntimeCall::Multisig(pezpallet_multisig::Call::cancel_as_multi { .. })
						| RuntimeCall::NftFractionalization { .. }
						| RuntimeCall::Nfts { .. }
						| RuntimeCall::Uniques { .. }
				)
			},
			ProxyType::AssetOwner => matches!(
				c,
				RuntimeCall::Assets(TrustBackedAssetsCall::create { .. })
					| RuntimeCall::Assets(TrustBackedAssetsCall::start_destroy { .. })
					| RuntimeCall::Assets(TrustBackedAssetsCall::destroy_accounts { .. })
					| RuntimeCall::Assets(TrustBackedAssetsCall::destroy_approvals { .. })
					| RuntimeCall::Assets(TrustBackedAssetsCall::finish_destroy { .. })
					| RuntimeCall::Assets(TrustBackedAssetsCall::transfer_ownership { .. })
					| RuntimeCall::Assets(TrustBackedAssetsCall::set_team { .. })
					| RuntimeCall::Assets(TrustBackedAssetsCall::set_metadata { .. })
					| RuntimeCall::Assets(TrustBackedAssetsCall::clear_metadata { .. })
					| RuntimeCall::Assets(TrustBackedAssetsCall::set_min_balance { .. })
					| RuntimeCall::Nfts(pezpallet_nfts::Call::create { .. })
					| RuntimeCall::Nfts(pezpallet_nfts::Call::destroy { .. })
					| RuntimeCall::Nfts(pezpallet_nfts::Call::redeposit { .. })
					| RuntimeCall::Nfts(pezpallet_nfts::Call::transfer_ownership { .. })
					| RuntimeCall::Nfts(pezpallet_nfts::Call::set_team { .. })
					| RuntimeCall::Nfts(pezpallet_nfts::Call::set_collection_max_supply { .. })
					| RuntimeCall::Nfts(pezpallet_nfts::Call::lock_collection { .. })
					| RuntimeCall::Uniques(pezpallet_uniques::Call::create { .. })
					| RuntimeCall::Uniques(pezpallet_uniques::Call::destroy { .. })
					| RuntimeCall::Uniques(pezpallet_uniques::Call::transfer_ownership { .. })
					| RuntimeCall::Uniques(pezpallet_uniques::Call::set_team { .. })
					| RuntimeCall::Uniques(pezpallet_uniques::Call::set_metadata { .. })
					| RuntimeCall::Uniques(pezpallet_uniques::Call::set_attribute { .. })
					| RuntimeCall::Uniques(pezpallet_uniques::Call::set_collection_metadata { .. })
					| RuntimeCall::Uniques(pezpallet_uniques::Call::clear_metadata { .. })
					| RuntimeCall::Uniques(pezpallet_uniques::Call::clear_attribute { .. })
					| RuntimeCall::Uniques(
						pezpallet_uniques::Call::clear_collection_metadata { .. }
					) | RuntimeCall::Uniques(pezpallet_uniques::Call::set_collection_max_supply { .. })
					| RuntimeCall::Utility { .. }
					| RuntimeCall::Multisig(pezpallet_multisig::Call::cancel_as_multi { .. })
			),
			ProxyType::AssetManager => matches!(
				c,
				RuntimeCall::Assets(TrustBackedAssetsCall::mint { .. })
					| RuntimeCall::Assets(TrustBackedAssetsCall::burn { .. })
					| RuntimeCall::Assets(TrustBackedAssetsCall::freeze { .. })
					| RuntimeCall::Assets(TrustBackedAssetsCall::block { .. })
					| RuntimeCall::Assets(TrustBackedAssetsCall::thaw { .. })
					| RuntimeCall::Assets(TrustBackedAssetsCall::freeze_asset { .. })
					| RuntimeCall::Assets(TrustBackedAssetsCall::thaw_asset { .. })
					| RuntimeCall::Assets(TrustBackedAssetsCall::touch_other { .. })
					| RuntimeCall::Assets(TrustBackedAssetsCall::refund_other { .. })
					| RuntimeCall::Nfts(pezpallet_nfts::Call::force_mint { .. })
					| RuntimeCall::Nfts(pezpallet_nfts::Call::update_mint_settings { .. })
					| RuntimeCall::Nfts(pezpallet_nfts::Call::mint_pre_signed { .. })
					| RuntimeCall::Nfts(pezpallet_nfts::Call::set_attributes_pre_signed { .. })
					| RuntimeCall::Nfts(pezpallet_nfts::Call::lock_item_transfer { .. })
					| RuntimeCall::Nfts(pezpallet_nfts::Call::unlock_item_transfer { .. })
					| RuntimeCall::Nfts(pezpallet_nfts::Call::lock_item_properties { .. })
					| RuntimeCall::Nfts(pezpallet_nfts::Call::set_metadata { .. })
					| RuntimeCall::Nfts(pezpallet_nfts::Call::clear_metadata { .. })
					| RuntimeCall::Nfts(pezpallet_nfts::Call::set_collection_metadata { .. })
					| RuntimeCall::Nfts(pezpallet_nfts::Call::clear_collection_metadata { .. })
					| RuntimeCall::Uniques(pezpallet_uniques::Call::mint { .. })
					| RuntimeCall::Uniques(pezpallet_uniques::Call::burn { .. })
					| RuntimeCall::Uniques(pezpallet_uniques::Call::freeze { .. })
					| RuntimeCall::Uniques(pezpallet_uniques::Call::thaw { .. })
					| RuntimeCall::Uniques(pezpallet_uniques::Call::freeze_collection { .. })
					| RuntimeCall::Uniques(pezpallet_uniques::Call::thaw_collection { .. })
					| RuntimeCall::Utility { .. }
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
			(ProxyType::Assets, ProxyType::AssetOwner) => true,
			(ProxyType::Assets, ProxyType::AssetManager) => true,
			(ProxyType::NonTransfer, ProxyType::Collator) => true,
			_ => false,
		}
	}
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

parameter_types! {
	pub const ReservedXcmpWeight: Weight = MAXIMUM_BLOCK_WEIGHT.saturating_div(4);
	pub const ReservedDmpWeight: Weight = MAXIMUM_BLOCK_WEIGHT.saturating_div(4);
}

impl pezcumulus_pezpallet_teyrchain_system::Config for Runtime {
	type WeightInfo = weights::pezcumulus_pezpallet_teyrchain_system::WeightInfo<Runtime>;
	type RuntimeEvent = RuntimeEvent;
	type OnSystemEvent = ();
	type SelfParaId = teyrchain_info::Pezpallet<Runtime>;
	type DmpQueue = pezframe_support::traits::EnqueueWithOrigin<MessageQueue, RelayOrigin>;
	type ReservedDmpWeight = ReservedDmpWeight;
	type OutboundXcmpMessageSource = XcmpQueue;
	type XcmpMessageHandler = XcmpQueue;
	type ReservedXcmpWeight = ReservedXcmpWeight;
	type CheckAssociatedRelayNumber = RelayNumberMonotonicallyIncreases;
	type ConsensusHook = ConsensusHook;
	type RelayParentOffset = ConstU32<0>;
	type SchedulingSignatureVerifier = ();
}

type ConsensusHook = pezcumulus_pezpallet_aura_ext::FixedVelocityConsensusHook<
	Runtime,
	RELAY_CHAIN_SLOT_DURATION_MILLIS,
	BLOCK_PROCESSING_VELOCITY,
	UNINCLUDED_SEGMENT_CAPACITY,
>;

parameter_types! {
	pub MessageQueueServiceWeight: Weight = Perbill::from_percent(35) * RuntimeBlockWeights::get().max_block;
}

impl pezpallet_message_queue::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type WeightInfo = weights::pezpallet_message_queue::WeightInfo<Runtime>;
	#[cfg(feature = "runtime-benchmarks")]
	type MessageProcessor = pezpallet_message_queue::mock_helpers::NoopMessageProcessor<
		pezcumulus_primitives_core::AggregateMessageOrigin,
	>;
	#[cfg(not(feature = "runtime-benchmarks"))]
	type MessageProcessor = xcm_builder::ProcessXcmMessage<
		AggregateMessageOrigin,
		xcm_executor::XcmExecutor<xcm_config::XcmConfig>,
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
}

impl teyrchain_info::Config for Runtime {}

impl pezcumulus_pezpallet_aura_ext::Config for Runtime {}

parameter_types! {
	/// The asset ID for the asset that we use to pay for message delivery fees.
	pub FeeAssetId: AssetId = AssetId(xcm_config::TokenLocation::get());
	/// The base fee for the message delivery fees.
	pub const BaseDeliveryFee: u128 = CENTS.saturating_mul(3);
}

pub type PriceForSiblingTeyrchainDelivery = pezkuwi_runtime_common::xcm_sender::ExponentialPrice<
	FeeAssetId,
	BaseDeliveryFee,
	TransactionByteFee,
	XcmpQueue,
>;

impl pezcumulus_pezpallet_xcmp_queue::Config for Runtime {
	type WeightInfo = weights::pezcumulus_pezpallet_xcmp_queue::WeightInfo<Runtime>;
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
	type ControllerOriginConverter = xcm_config::XcmOriginToTransactDispatchOrigin;
	type PriceForSiblingDelivery = PriceForSiblingTeyrchainDelivery;
}

impl pezcumulus_pezpallet_xcmp_queue::migration::v5::V5Config for Runtime {
	// This must be the same as the `ChannelInfo` from the `Config`:
	type ChannelList = TeyrchainSystem;
}

parameter_types! {
	pub const RelayOrigin: AggregateMessageOrigin = AggregateMessageOrigin::Parent;
}

parameter_types! {
	// One hour, the relay's session length. An era is `SessionsPerEra - PlanningEraOffset + 1`
	// sessions (five) and `EraPayout` is capped at `MaxEraDuration`, six relay hours; six-hour
	// sessions made a thirty-hour era paid for six, a fifth of the set inflation. `KickThreshold`
	// is `Period` too, so a non-invulnerable candidate silent for an hour is kicked (none on the
	// live Zagros on 2026-10-07).
	pub const Period: u32 = prod_or_fast!(1 * HOURS, 20);
	pub const Offset: u32 = 0;
}

impl pezpallet_session::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type ValidatorId = <Self as pezframe_system::Config>::AccountId;
	// we don't have stash and controller, thus we don't need the convert as well.
	type ValidatorIdOf = pezpallet_collator_selection::IdentityCollator;
	type ShouldEndSession = pezpallet_session::PeriodicSessions<Period, Offset>;
	type NextSessionRotation = pezpallet_session::PeriodicSessions<Period, Offset>;
	type SessionManager = StakingSessionManager;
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
	pub const SessionLength: BlockNumber = prod_or_fast!(6 * HOURS, 20);
	// StakingAdmin pluralistic body.
	pub const StakingAdminBodyId: BodyId = BodyId::Defense;
}

/// We allow root and the `StakingAdmin` to execute privileged collator selection operations.
pub type CollatorSelectionUpdateOrigin = EitherOfDiverse<
	EnsureRoot<AccountId>,
	EnsureXcm<IsVoiceOfBody<GovernanceLocation, StakingAdminBodyId>>,
>;

impl pezpallet_collator_selection::Config for Runtime {
	type MaxInvulnerables = ConstU32<20>;
	type RuntimeEvent = RuntimeEvent;
	type Currency = Balances;
	type UpdateOrigin = CollatorSelectionUpdateOrigin;
	type PotId = PotId;
	type MaxCandidates = ConstU32<100>;
	type MinEligibleCollators = ConstU32<4>;
	// should be a multiple of session or things will get inconsistent
	type KickThreshold = Period;
	type ValidatorId = <Self as pezframe_system::Config>::AccountId;
	type ValidatorIdOf = pezpallet_collator_selection::IdentityCollator;
	type ValidatorRegistration = Session;
	type WeightInfo = weights::pezpallet_collator_selection::WeightInfo<Runtime>;
}

parameter_types! {
	pub StakingPot: AccountId = CollatorSelection::account_id();
}

impl pezpallet_asset_conversion_tx_payment::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type AssetId = xcm::v5::Location;
	type OnChargeAssetTransaction = SwapAssetAdapter<
		TokenLocation,
		NativeAndNonPoolAssets,
		AssetConversion,
		ResolveAssetTo<StakingPot, NativeAndNonPoolAssets>,
	>;
	type WeightInfo = weights::pezpallet_asset_conversion_tx_payment::WeightInfo<Runtime>;
	#[cfg(feature = "runtime-benchmarks")]
	type BenchmarkHelper = AssetConversionTxHelper;
}

parameter_types! {
	pub const UniquesCollectionDeposit: Balance = UNITS / 10; // 1 / 10 UNIT deposit to create a collection
	pub const UniquesItemDeposit: Balance = UNITS / 1_000; // 1 / 1000 UNIT deposit to mint an item
	pub const UniquesMetadataDepositBase: Balance = deposit(1, 129);
	pub const UniquesAttributeDepositBase: Balance = deposit(1, 0);
	pub const UniquesDepositPerByte: Balance = deposit(0, 1);
}

impl pezpallet_uniques::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type CollectionId = CollectionId;
	type ItemId = ItemId;
	type Currency = Balances;
	type ForceOrigin = AssetsForceOrigin;
	type CollectionDeposit = UniquesCollectionDeposit;
	type ItemDeposit = UniquesItemDeposit;
	type MetadataDepositBase = UniquesMetadataDepositBase;
	type AttributeDepositBase = UniquesAttributeDepositBase;
	type DepositPerByte = UniquesDepositPerByte;
	type StringLimit = ConstU32<128>;
	type KeyLimit = ConstU32<32>;
	type ValueLimit = ConstU32<64>;
	type WeightInfo = weights::pezpallet_uniques::WeightInfo<Runtime>;
	#[cfg(feature = "runtime-benchmarks")]
	type Helper = ();
	type CreateOrigin = AsEnsureOriginWithArg<EnsureSigned<AccountId>>;
	type Locker = ();
}

parameter_types! {
	pub const NftFractionalizationPalletId: PalletId = PalletId(*b"fraction");
	pub NewAssetSymbol: BoundedVec<u8, AssetsStringLimit> = (*b"FRAC").to_vec().try_into().unwrap();
	pub NewAssetName: BoundedVec<u8, AssetsStringLimit> = (*b"Frac").to_vec().try_into().unwrap();
}

impl pezpallet_nft_fractionalization::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type Deposit = AssetDeposit;
	type Currency = Balances;
	type NewAssetSymbol = NewAssetSymbol;
	type NewAssetName = NewAssetName;
	type StringLimit = AssetsStringLimit;
	type NftCollectionId = <Self as pezpallet_nfts::Config>::CollectionId;
	type NftId = <Self as pezpallet_nfts::Config>::ItemId;
	type AssetBalance = <Self as pezpallet_balances::Config>::Balance;
	type AssetId = <Self as pezpallet_assets::Config<TrustBackedAssetsInstance>>::AssetId;
	type Assets = Assets;
	type Nfts = Nfts;
	#[cfg(feature = "runtime-benchmarks")]
	type BenchmarkHelper = NftFractionalizationBenchmarkHelper;
	type PalletId = NftFractionalizationPalletId;
	type WeightInfo = weights::pezpallet_nft_fractionalization::WeightInfo<Runtime>;
	type RuntimeHoldReason = RuntimeHoldReason;
}

parameter_types! {
	pub NftsPalletFeatures: PalletFeatures = PalletFeatures::all_enabled();
	pub const NftsMaxDeadlineDuration: BlockNumber = 12 * 30 * DAYS;
	// re-use the Uniques deposits
	pub const NftsCollectionDeposit: Balance = UniquesCollectionDeposit::get();
	pub const NftsItemDeposit: Balance = UniquesItemDeposit::get();
	pub const NftsMetadataDepositBase: Balance = UniquesMetadataDepositBase::get();
	pub const NftsAttributeDepositBase: Balance = UniquesAttributeDepositBase::get();
	pub const NftsDepositPerByte: Balance = UniquesDepositPerByte::get();
}

impl pezpallet_nfts::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type CollectionId = CollectionId;
	type ItemId = ItemId;
	type Currency = Balances;
	type CreateOrigin = AsEnsureOriginWithArg<EnsureSigned<AccountId>>;
	type ForceOrigin = AssetsForceOrigin;
	type Locker = ();
	type CollectionDeposit = NftsCollectionDeposit;
	type ItemDeposit = NftsItemDeposit;
	type MetadataDepositBase = NftsMetadataDepositBase;
	type AttributeDepositBase = NftsAttributeDepositBase;
	type DepositPerByte = NftsDepositPerByte;
	type StringLimit = ConstU32<256>;
	type KeyLimit = ConstU32<64>;
	type ValueLimit = ConstU32<256>;
	type ApprovalsLimit = ConstU32<20>;
	type ItemAttributesApprovalsLimit = ConstU32<30>;
	type MaxTips = ConstU32<10>;
	type MaxDeadlineDuration = NftsMaxDeadlineDuration;
	type MaxAttributesPerCall = ConstU32<10>;
	type Features = NftsPalletFeatures;
	type OffchainSignature = Signature;
	type OffchainPublic = <Signature as Verify>::Signer;
	type WeightInfo = weights::pezpallet_nfts::WeightInfo<Runtime>;
	#[cfg(feature = "runtime-benchmarks")]
	type Helper = ();
	type BlockNumberProvider = pezframe_system::Pezpallet<Runtime>;
}

/// XCM router instance to BridgeHub with bridging capabilities for `Zagros` global
/// consensus with dynamic fees and back-pressure.
pub type ToPezkuwichainXcmRouterInstance = pezpallet_xcm_bridge_hub_router::Instance3;
impl pezpallet_xcm_bridge_hub_router::Config<ToPezkuwichainXcmRouterInstance> for Runtime {
	type UnpaidExport = pezframe_support::traits::ConstBool<true>;
	type RuntimeEvent = RuntimeEvent;
	type WeightInfo = weights::pezpallet_xcm_bridge_hub_router::WeightInfo<Runtime>;

	type UniversalLocation = xcm_config::UniversalLocation;
	type SiblingBridgeHubLocation = xcm_config::bridging::SiblingBridgeHub;
	type BridgedNetworkId = xcm_config::bridging::to_pezkuwichain::PezkuwichainNetwork;
	type Bridges = xcm_config::bridging::NetworkExportTable;
	type DestinationVersion = PezkuwiXcm;

	type BridgeHubOrigin = pezframe_support::traits::EitherOfDiverse<
		EnsureRoot<AccountId>,
		EnsureXcm<Equals<Self::SiblingBridgeHubLocation>>,
	>;
	type ToBridgeHubSender = XcmpQueue;
	type LocalXcmChannelManager =
		pezcumulus_pezpallet_xcmp_queue::bridging::InAndOutXcmpChannelStatusProvider<Runtime>;

	type ByteFee = xcm_config::bridging::XcmBridgeHubRouterByteFee;
	type FeeAsset = xcm_config::bridging::XcmBridgeHubRouterFeeAssetId;
}

/// The default helper asks for asset id 0, which `force_create` refuses while genesis has
/// `NextAssetId` set. Hands out the id the chain will accept instead.
#[cfg(feature = "runtime-benchmarks")]
pub struct NftFractionalizationBenchmarkHelper;
#[cfg(feature = "runtime-benchmarks")]
impl
	pezpallet_nft_fractionalization::BenchmarkHelper<
		AssetIdForTrustBackedAssets,
		CollectionId,
		ItemId,
	> for NftFractionalizationBenchmarkHelper
{
	fn asset(_id: u32) -> AssetIdForTrustBackedAssets {
		genesis_config_presets::FIRST_AUTO_ASSET_ID
	}

	fn collection(id: u32) -> CollectionId {
		id.into()
	}

	fn nft(id: u32) -> ItemId {
		id.into()
	}
}

pub struct PalletAssetRewardsBenchmarkHelper;

#[cfg(feature = "runtime-benchmarks")]
impl pezpallet_asset_rewards::benchmarking::BenchmarkHelper<xcm::v5::Location>
	for PalletAssetRewardsBenchmarkHelper
{
	fn staked_asset() -> Location {
		Location::new(
			0,
			[
				PalletInstance(<Assets as PalletInfoAccess>::index() as u8),
				GeneralIndex(genesis_config_presets::FIRST_AUTO_ASSET_ID as u128),
			],
		)
	}
	fn reward_asset() -> Location {
		Location::new(
			0,
			[
				PalletInstance(<Assets as PalletInfoAccess>::index() as u8),
				GeneralIndex(genesis_config_presets::FIRST_AUTO_ASSET_ID as u128 + 1),
			],
		)
	}
}

parameter_types! {
	pub const AssetRewardsPalletId: PalletId = PalletId(*b"py/astrd");
	pub const RewardsPoolCreationHoldReason: RuntimeHoldReason =
		RuntimeHoldReason::AssetRewards(pezpallet_asset_rewards::HoldReason::PoolCreation);
	// 1 item, 135 bytes into the storage on pool creation.
	pub const StakePoolCreationDeposit: Balance = deposit(1, 135);
}

impl pezpallet_asset_rewards::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type PalletId = AssetRewardsPalletId;
	type Balance = Balance;
	type Assets = NativeAndAllAssets;
	type AssetsFreezer = NativeAndAllAssetsFreezer;
	type AssetId = xcm::v5::Location;
	type CreatePoolOrigin = EnsureSigned<AccountId>;
	type RuntimeFreezeReason = RuntimeFreezeReason;
	type Consideration = pezframe_support::traits::fungible::HoldConsideration<
		AccountId,
		Balances,
		RewardsPoolCreationHoldReason,
		ConstantStoragePrice<StakePoolCreationDeposit, Balance>,
	>;
	type WeightInfo = weights::pezpallet_asset_rewards::WeightInfo<Runtime>;
	type BlockNumberProvider = pezframe_system::Pezpallet<Runtime>;
	#[cfg(feature = "runtime-benchmarks")]
	type BenchmarkHelper = PalletAssetRewardsBenchmarkHelper;
}

// -----------------------------------------------------------------------------
// NIS Pezpallet
// -----------------------------------------------------------------------------
parameter_types! {
	pub const QueueCount: u32 = 10;
	pub const MaxQueueLen: u32 = 100;
	pub const FifoQueueLen: u32 = 50;
	pub const NisBasePeriod: BlockNumber = 30 * DAYS;
	pub const MinBid: Balance = 10 * UNITS;
	pub const MinReceipt: Perquintill = Perquintill::from_percent(1);
	pub const IntakePeriod: BlockNumber = 10;
	pub MaxIntakeWeight: Weight = RuntimeBlockWeights::get().max_block / 10;
	pub const ThawThrottle: (Perquintill, BlockNumber) = (Perquintill::from_percent(25), 5);
	pub Target: Perquintill = Perquintill::zero();
	pub const NisPalletId: PalletId = PalletId(*b"py/nis  ");
}

use pezframe_support::traits::fungible::ItemOf;
use pezpallet_nis::WithMaximumOf;

impl pezpallet_nis::Config for Runtime {
	type WeightInfo = weights::pezpallet_nis::WeightInfo<Runtime>;
	type RuntimeEvent = RuntimeEvent;
	type Currency = Balances;
	type CurrencyBalance = Balance;
	type FundOrigin = pezframe_system::EnsureSigned<AccountId>;
	type Counterpart = ItemOf<Assets, PezAssetId, AccountId>;
	type CounterpartAmount = WithMaximumOf<ConstU128<{ u128::MAX }>>;
	type Deficit = ();
	type IgnoredIssuance = ();
	type Target = Target;
	type PalletId = NisPalletId;
	type QueueCount = QueueCount;
	type MaxQueueLen = MaxQueueLen;
	type FifoQueueLen = FifoQueueLen;
	type BasePeriod = NisBasePeriod;
	type MinBid = MinBid;
	type MinReceipt = MinReceipt;
	type IntakePeriod = IntakePeriod;
	type MaxIntakeWeight = MaxIntakeWeight;
	type ThawThrottle = ThawThrottle;
	type RuntimeHoldReason = RuntimeHoldReason;
	#[cfg(feature = "runtime-benchmarks")]
	type BenchmarkSetup = ();
}

// -----------------------------------------------------------------------------
// Treasury Pezpallet
// -----------------------------------------------------------------------------
parameter_types! {
	pub const TreasuryPalletId: PalletId = PalletId(*b"py/trsry");
	pub const SpendPeriod: BlockNumber = 6 * DAYS;
	/// Nothing -- and this is an open question, not a settled one.
	///
	/// The reason written here until 2026-08-30 was that the supply is fixed and halving. That
	/// is PEZ's property, not HEZ's: HEZ inflates, capped at ten per cent a year, so a treasury
	/// burn is exactly the counter-inflationary sink upstream uses it as. The number stays at
	/// zero because moving it is a monetary decision, and a wrong reason for a number is not by
	/// itself a reason to change the number -- but it now rests on nothing rather than on
	/// something false.
	///
	/// Measured, so the cost of leaving it is visible: the treasury takes 15% of a 16M HEZ
	/// yearly emission, so 2.4M HEZ a year arrives with no sink. Unspent, that is 24M in a
	/// decade, about seven per cent of the supply by then, and nothing takes it back.
	///
	/// `BurnDestination` is `()`, which drops the imbalance rather than moving it. Upstream ran
	/// this live at two per thousand of the unspent balance every spend period: a slow leak out
	/// of total issuance that no event names. Zero rather than a destination is deliberate --
	/// giving the burn somewhere to go would say this chain burns and has chosen a recipient.
	pub const Burn: Permill = Permill::zero();
	pub const MaxApprovals: u32 = 100;
	pub const PayoutSpendPeriod: BlockNumber = 30 * DAYS;
	pub TreasuryAccount: AccountId = Treasury::account_id();
}

impl pezpallet_treasury::Config for Runtime {
	type PalletId = TreasuryPalletId;
	type Currency = Balances;
	type RejectOrigin = EnsureRoot<AccountId>;
	type RuntimeEvent = RuntimeEvent;
	type SpendPeriod = SpendPeriod;
	type Burn = Burn;
	type BurnDestination = ();
	type MaxApprovals = MaxApprovals;
	// Not `()`: that is zero weight, which prices every call in this pallet at
	// nothing. These are the pallet's own reference figures, measured on
	// somebody else's hardware -- the same caveat every weight file here carries
	// -- and a wrong non-zero number is not in the same class as no number.
	type WeightInfo = weights::pezpallet_treasury_treasury::WeightInfo<Runtime>;
	// Approved bounties are funded in the treasury's spend period, through this hook. With `()`
	// a bounty could be approved and would never leave `Approved`.
	type SpendFunds = Bounties;
	// Root, or a spender the economic franchise elected to trust with an amount.
	//
	// Root alone meant there was no governance path to this treasury at all: the five
	// spending tracks could be voted through and the origin they produced could not reach the
	// money. `Spender` maps each tier to its ceiling, so what a referendum authorises is
	// bounded by the track it ran on rather than by nothing.
	type SpendOrigin = pezframe_support::traits::EitherOf<
		pezframe_system::EnsureRootWithSuccess<AccountId, ConstU128<{ Balance::max_value() }>>,
		governance::Spender,
	>;
	type AssetKind = ();
	type Beneficiary = AccountId;
	type BeneficiaryLookup = pezsp_runtime::traits::IdentityLookup<Self::Beneficiary>;
	type Paymaster = pez_assets_common::treasury::PayFromPot<Balances, TreasuryAccount>;
	type BalanceConverter = pezframe_support::traits::tokens::UnityAssetBalanceConversion;
	type PayoutPeriod = PayoutSpendPeriod;
	type BlockNumberProvider = pezframe_system::Pezpallet<Runtime>;
	#[cfg(feature = "runtime-benchmarks")]
	type BenchmarkHelper = ();
}

parameter_types! {
	/// The airdrop pot: a treasury of its own, holding the 40M HEZ genesis sets aside for
	/// distribution.
	///
	/// A second `pezpallet_treasury` instance rather than a new pallet. Everything this needs
	/// -- a keyless account nobody holds a key to, a per-spend ceiling bound to an origin, the
	/// payout machinery -- the treasury already has and upstream already audits. What is left
	/// to write is the authorisation, and that lives on People with the offices that give it.
	pub const AirdropPotPalletId: PalletId = PalletId(*b"py/airdr");
	pub AirdropPotAccount: AccountId = AirdropPot::account_id();
	/// What one authorised spend may move without a third signature.
	///
	/// An exchange listing campaign is a few tenths of a per cent of supply, so a million HEZ
	/// clears one on two signatures and forty of them cannot empty the pot. Above this the
	/// People chain requires the Treasurer as well and holds the payment for seven days --
	/// long enough that a week containing a weekend still leaves five days in which anyone can
	/// see it coming.
	pub const AirdropSpendCeiling: Balance = 1_000_000 * UNITS;

	/// The presale pot, holding half the supply until Parliament releases it.
	///
	/// A third `pezpallet_treasury` instance, for the same reason the airdrop is a second one:
	/// a keyless account, an origin-bound spend, and upstream's audited payout machinery are
	/// all already here. What is written on People is the authorisation.
	pub const PresalePotPalletId: PalletId = PalletId(*b"py/prsal");
	pub PresalePotAccount: AccountId = PresalePot::account_id();
	/// No ceiling. `Balance::MAX` rather than the allocation, so this is a ceiling only in the
	/// type's sense and never in the pot's: how much of the presale goes out is Parliament's
	/// decision in full, and the one real limit is what the pot holds. Writing 100M here would
	/// read as a cap that happens to equal the balance, which is a different rule wearing the
	/// same number.
	pub const PresaleSpendCeiling: Balance = Balance::MAX;
	/// How long a released sum stays claimable after its lock opens.
	///
	/// The ordinary treasury gives thirty days, which suits a supplier who is waiting to be
	/// paid this month. A presale buyer may be waiting a year: the spend is approved now and
	/// `valid_from` holds it until the lock opens, so thirty days after that would put a
	/// purchase made in the first week of the chain's life on a deadline the buyer has had a
	/// year to forget. An unclaimed spend is voided and the money stays in the pot, so the
	/// short window is not a safety property -- it is a way to lose a sale.
	pub const PresalePayoutPeriod: BlockNumber = 365 * DAYS;
}

/// The airdrop pot.
///
/// Deliberately *not* reachable from this chain's own governance tracks. The Asset Hub counts
/// holdings and the airdrop is not an economic question -- who receives a distribution is a
/// question for the offices the register seats, and the register is on People. So the only
/// origin that can spend here is People speaking as itself; a HEZ referendum cannot reach it,
/// and neither can Root.
///
/// `SpendPeriod` and `Burn` are inherited from the main treasury's shape but do nothing here:
/// nothing is ever burned (HEZ inflates -- burning pays a confiscation out to whoever still
/// holds some) and there are no proposals to expire, because the only path in is an approved
/// spend that People has already agreed twice over.
impl pezpallet_treasury::Config<AirdropPotInstance> for Runtime {
	type PalletId = AirdropPotPalletId;
	type Currency = Balances;
	type RejectOrigin = EnsureRoot<AccountId>;
	type RuntimeEvent = RuntimeEvent;
	type SpendPeriod = SpendPeriod;
	type Burn = Burn;
	type BurnDestination = ();
	type MaxApprovals = MaxApprovals;
	type WeightInfo = weights::pezpallet_treasury_airdrop_pot::WeightInfo<Runtime>;
	type SpendFunds = ();
	// People, and only People -- with a ceiling. `EnsureWithSuccess` is what turns "this
	// origin may spend" into "this origin may spend up to this much", and the amount it
	// returns is what the pallet checks the spend against.
	type SpendOrigin = pezframe_system::EnsureWithSuccess<
		pez_assets_common::treasury::EnsureXcmFrom<PeopleLocation>,
		AccountId,
		AirdropSpendCeiling,
	>;
	type AssetKind = ();
	type Beneficiary = AccountId;
	type BeneficiaryLookup = pezsp_runtime::traits::IdentityLookup<Self::Beneficiary>;
	type Paymaster = pez_assets_common::treasury::PayFromPot<Balances, AirdropPotAccount>;
	type BalanceConverter = pezframe_support::traits::tokens::UnityAssetBalanceConversion;
	type PayoutPeriod = PayoutSpendPeriod;
	type BlockNumberProvider = pezframe_system::Pezpallet<Runtime>;
	#[cfg(feature = "runtime-benchmarks")]
	type BenchmarkHelper = ();
}

/// The presale pot.
///
/// Half the supply, and the only way out is a vote. Like the airdrop pot this is reachable
/// only from People -- but for a different reason. The airdrop is not an economic question;
/// the presale plainly is, and an economic question is exactly what this chain's conviction
/// voting decides. It is still kept away from that track: conviction voting weighs holdings,
/// and letting holdings release the supply that has not been sold yet would let whoever holds
/// most decide how much more is issued to the market. Parliament counts members, so the
/// authorisation lives there.
impl pezpallet_treasury::Config<PresalePotInstance> for Runtime {
	type PalletId = PresalePotPalletId;
	type Currency = Balances;
	type RejectOrigin = EnsureRoot<AccountId>;
	type RuntimeEvent = RuntimeEvent;
	type SpendPeriod = SpendPeriod;
	type Burn = Burn;
	type BurnDestination = ();
	type MaxApprovals = MaxApprovals;
	type WeightInfo = weights::pezpallet_treasury_presale_pot::WeightInfo<Runtime>;
	type SpendFunds = ();
	type SpendOrigin = pezframe_system::EnsureWithSuccess<
		pez_assets_common::treasury::EnsureXcmFrom<PeopleLocation>,
		AccountId,
		PresaleSpendCeiling,
	>;
	type AssetKind = ();
	type Beneficiary = AccountId;
	type BeneficiaryLookup = pezsp_runtime::traits::IdentityLookup<Self::Beneficiary>;
	type Paymaster = pez_assets_common::treasury::PayFromPot<Balances, PresalePotAccount>;
	type BalanceConverter = pezframe_support::traits::tokens::UnityAssetBalanceConversion;
	type PayoutPeriod = PresalePayoutPeriod;
	type BlockNumberProvider = pezframe_system::Pezpallet<Runtime>;
	#[cfg(feature = "runtime-benchmarks")]
	type BenchmarkHelper = ();
}

// -----------------------------------------------------------------------------
// AssetRate Pezpallet
// -----------------------------------------------------------------------------
impl pezpallet_asset_rate::Config for Runtime {
	// Not `()`: that is zero weight, which prices every call in this pallet at
	// nothing. These are the pallet's own reference figures, measured on
	// somebody else's hardware -- the same caveat every weight file here carries
	// -- and a wrong non-zero number is not in the same class as no number.
	type WeightInfo = weights::pezpallet_asset_rate::WeightInfo<Runtime>;
	type RuntimeEvent = RuntimeEvent;
	type CreateOrigin = EnsureRoot<AccountId>;
	type RemoveOrigin = EnsureRoot<AccountId>;
	type UpdateOrigin = EnsureRoot<AccountId>;
	type Currency = Balances;
	type AssetKind = ();
	#[cfg(feature = "runtime-benchmarks")]
	type BenchmarkHelper = ();
}

// -----------------------------------------------------------------------------
// Bounties Pezpallet
// -----------------------------------------------------------------------------
parameter_types! {
	pub const BountiesDepositBase: Balance = 100 * CENTS;
	pub const BountyDepositPayoutDelay: BlockNumber = 1 * DAYS;
	pub const BountyUpdatePeriod: BlockNumber = 14 * DAYS;
	pub const MaximumReasonLength: u32 = 16384;
	pub const BountyCuratorDeposit: Permill = Permill::from_percent(50);
	pub const BountyValueMinimum: Balance = 5 * UNITS;
	pub const DataDepositPerByte: Balance = 1 * CENTS;
}

parameter_types! {
	/// Assets a bounty account can hold. Native first, as the mover requires.
	pub BountyRelevantAssets: alloc::vec::Vec<xcm::v5::Location> =
		alloc::vec![xcm_config::TokenLocation::get()];
}

// ERC20 precompiles now offer EIP-2612 permits, which need their own pallet for the nonce
// and domain separator. Without it the precompile set does not satisfy its bounds.
impl pezpallet_assets_precompiles::PermitConfig for Runtime {
	type ChainId = <Runtime as pezpallet_revive::Config>::ChainId;
	type WeightInfo = weights::pezpallet_assets_precompiles_permit::WeightInfo<Runtime>;
}

impl pezpallet_bounties::Config for Runtime {
	// On cancellation the bounty account is emptied into the treasury. Binding this to the
	// unit type would compile and silently strand whatever the account holds, so it is
	// wired to the real mover. Bounties here are funded in the native token (Treasury's
	// Currency is Balances), which is what the relevant-asset list names.
	type TransferAllAssets = pezpallet_bounties::TransferAllFungibles<
		AccountId,
		NativeAndAllAssets,
		BountyRelevantAssets,
	>;
	type RuntimeEvent = RuntimeEvent;
	type BountyDepositBase = BountiesDepositBase;
	type BountyDepositPayoutDelay = BountyDepositPayoutDelay;
	type BountyUpdatePeriod = BountyUpdatePeriod;
	type CuratorDepositMultiplier = BountyCuratorDeposit;
	type CuratorDepositMin = ConstU128<{ 1 * UNITS }>;
	type CuratorDepositMax = ConstU128<{ 100 * UNITS }>;
	type BountyValueMinimum = BountyValueMinimum;
	type DataDepositPerByte = DataDepositPerByte;
	type MaximumReasonLength = MaximumReasonLength;
	// Not `()`: that is zero weight, which prices every call in this pallet at
	// nothing. These are the pallet's own reference figures, measured on
	// somebody else's hardware -- the same caveat every weight file here carries
	// -- and a wrong non-zero number is not in the same class as no number.
	type WeightInfo = weights::pezpallet_bounties::WeightInfo<Runtime>;
	type ChildBountyManager = ChildBounties;
	type OnSlash = Treasury;
}

// -----------------------------------------------------------------------------
// ChildBounties Pezpallet
// -----------------------------------------------------------------------------
parameter_types! {
	pub const MaxActiveChildBountyCount: u32 = 100;
	pub const ChildBountyValueMinimum: Balance = 1 * UNITS;
}

impl pezpallet_child_bounties::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type MaxActiveChildBountyCount = MaxActiveChildBountyCount;
	type ChildBountyValueMinimum = ChildBountyValueMinimum;
	// Not `()`: that is zero weight, which prices every call in this pallet at
	// nothing. These are the pallet's own reference figures, measured on
	// somebody else's hardware -- the same caveat every weight file here carries
	// -- and a wrong non-zero number is not in the same class as no number.
	type WeightInfo = weights::pezpallet_child_bounties::WeightInfo<Runtime>;
}

// =============================================================================
// PezkuwiChain Custom Asset Hub Pallets Configuration
// =============================================================================

// -----------------------------------------------------------------------------
// PEZ Treasury Pezpallet
// -----------------------------------------------------------------------------

parameter_types! {
	pub const PezTreasuryPalletId: PalletId = PalletId(*b"pez/trea");
	pub const PezIncentivePotId: PalletId = PalletId(*b"pez/incv");
	pub const PezGovernmentPotId: PalletId = PalletId(*b"pez/govr");
	pub const PezFounderPotId: PalletId = PalletId(*b"pez/fndr");
	pub const PezAssetId: u32 = 1; // PEZ token asset ID
	/// Owner, issuer, admin and freezer of the PEZ asset.
	///
	/// A `PalletId` account: no seed produces it, so none of those four roles can ever be
	/// exercised. PEZ needs none of them -- the entire supply is created at genesis and the
	/// fixed five billion is the whole point of the token.
	///
	/// wUSDT is administered normally, because the bridge mints and burns it. PEZ must not
	/// be, and neither must wHEZ, which belongs to `TokenWrapperPalletId`'s account. Do not
	/// give this asset a signable owner.
	pub const PezAssetTeamId: PalletId = PalletId(*b"pez/asst");
	/// `PezRewards` on the People chain, which is where the funding report is addressed.
	pub const PezRewardsPalletIndex: u8 = 91;
}

/// The origin the Asset Hub's treasury origins accept, for benchmarks.
///
/// All three -- `ActivationOrigin`, `GovernmentSpendOrigin`, `IncentiveSpendOrigin` -- are
/// `EnsureXcm<Equals<PeopleLocation>>`, and upstream's `try_successful_origin()` offers
/// `Origin::Xcm(Here)`, which `Equals` refuses exactly as it should. Only this file knows the
/// location, so this file says it. Measured 2026-09-22.
#[cfg(feature = "runtime-benchmarks")]
pub struct PezTreasuryBenchmarkSetup;
#[cfg(feature = "runtime-benchmarks")]
impl pezpallet_pez_treasury::BenchmarkSetup<RuntimeOrigin> for PezTreasuryBenchmarkSetup {
	fn people_chain_origin() -> RuntimeOrigin {
		pezpallet_xcm::Origin::Xcm(PeopleLocation::get()).into()
	}
}

/// The origin `Komite` accepts, for benchmarks: People, as `CommitteeOrigin` requires.
#[cfg(feature = "runtime-benchmarks")]
pub struct KomiteBenchmarkSetup;
#[cfg(feature = "runtime-benchmarks")]
impl pezpallet_komite::BenchmarkSetup<RuntimeOrigin> for KomiteBenchmarkSetup {
	fn committee_origin() -> RuntimeOrigin {
		pezpallet_xcm::Origin::Xcm(PeopleLocation::get()).into()
	}
}

impl pezpallet_komite::Config for Runtime {
	// TNPoS seats the committee, and TNPoS lives on People.
	type CommitteeOrigin = EnsureXcm<Equals<PeopleLocation>>;
	// The election asks for as many winners as the committee has validators here.
	type OnCommittee = staking::SetValidatorCountToSeatedValidators;
	type MaxMembers = ConstU32<{ pezkuwi_tnpos_primitives::invariant::MAX_COMMITTEE }>;
	type WeightInfo = weights::pezpallet_komite::WeightInfo<Runtime>;
	#[cfg(feature = "runtime-benchmarks")]
	type BenchmarkHelper = KomiteBenchmarkSetup;
}

impl pezpallet_pez_treasury::Config for Runtime {
	type Assets = Assets;
	type WeightInfo = weights::pezpallet_pez_treasury::WeightInfo<Runtime>;
	type PezAssetId = PezAssetId;
	type TreasuryPalletId = PezTreasuryPalletId;
	type IncentivePotId = PezIncentivePotId;
	type GovernmentPotId = PezGovernmentPotId;
	type FounderPotId = PezFounderPotId;
	// Only the People chain may report that the citizen register has passed the threshold.
	// It is the chain that holds the register, so it is the only body in a position to know;
	// root is deliberately not accepted, because a key that can start the schedule early is a
	// key that can pay a month to a state that has not yet earned it.
	type ActivationOrigin = EnsureXcm<Equals<PeopleLocation>>;
	// Same chain, same reason: the budget that authorises a payment and the officeholder who
	// draws against it both live on People. This chain only holds the money.
	type GovernmentSpendOrigin = EnsureXcm<Equals<PeopleLocation>>;
	// And the same again for the incentive pot. Every number behind a reward -- the trust
	// score, the epoch rate, the parliamentary seat -- is computed on People; this chain
	// holds the money and takes instruction.
	type IncentiveSpendOrigin = EnsureXcm<Equals<PeopleLocation>>;
	#[cfg(feature = "runtime-benchmarks")]
	type BenchmarkHelper = PezTreasuryBenchmarkSetup;
	type XcmSender = xcm_config::XcmRouter;
	type RewardsChainLocation = PeopleLocation;
	type RewardsPalletIndex = PezRewardsPalletIndex;
}

// -----------------------------------------------------------------------------
// Token Wrapper Pezpallet
// -----------------------------------------------------------------------------

parameter_types! {
	pub const TokenWrapperPalletId: PalletId = PalletId(*b"pez/wrap");
	pub const WrappedAssetId: AssetIdForTrustBackedAssets = 2; // wHEZ asset ID
}

impl pezpallet_token_wrapper::Config for Runtime {
	type WeightInfo = weights::pezpallet_token_wrapper::WeightInfo<Runtime>;
	type Currency = Balances;
	type AssetId = AssetIdForTrustBackedAssets;
	type Assets = Assets;
	type PalletId = TokenWrapperPalletId;
	type WrapperAssetId = WrappedAssetId;
}

parameter_types! {
	/// Deposits for the contract pallet's storage, and the share of a code hash's deposit that
	/// is locked up while the code is in use.
	pub const DepositPerItem: Balance = deposit(1, 0);
	pub const DepositPerChildTrieItem: Balance = deposit(1, 0) / 100;
	pub const DepositPerByte: Balance = deposit(0, 1);
	pub const CodeHashLockupDepositPercent: Perbill = Perbill::from_percent(30);
	/// An Ethereum transaction may not claim more than this share of a block.
	pub const MaxEthExtrinsicWeight: FixedU128 = FixedU128::from_rational(9, 10);
	/// Multi-block migrations may use up to 80% of the block for their own work.
	pub MbmServiceWeight: Weight = Perbill::from_percent(80) * RuntimeBlockWeights::get().max_block;
}

#[cfg(feature = "runtime-benchmarks")]
type MultiBlockMigrationsType = pezpallet_migrations::mock_helpers::MockedMigrations;
#[cfg(not(feature = "runtime-benchmarks"))]
type MultiBlockMigrationsType = ();

impl pezpallet_migrations::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type Migrations = MultiBlockMigrationsType;
	type CursorMaxLen = ConstU32<65_536>;
	type IdentifierMaxLen = ConstU32<256>;
	type MigrationStatusHandler = ();
	type FailedMigrationHandler = pezframe_support::migrations::FreezeChainOnFailedMigration;
	type MaxServiceWeight = MbmServiceWeight;
	type WeightInfo = weights::pezpallet_migrations::WeightInfo<Runtime>;
}

/// The Ethereum-transaction extension used by `pezpallet_revive`. The derives are required
/// because it appears as a type parameter of the runtime's `UncheckedExtrinsic`.
#[derive(Clone, PartialEq, Eq, Debug, scale_info::TypeInfo)]
pub struct EthExtraImpl;

impl EthExtra for EthExtraImpl {
	type Config = Runtime;
	type ExtensionV0 = TxExtension;
	// No transaction extension version beyond 0 is accepted.
	type ExtensionOtherVersions = pezsp_runtime::traits::InvalidVersion;

	/// The emergency build refuses Ethereum-signed transactions outright: they are ECDSA, which
	/// is exactly what that build exists to stop trusting.
	#[cfg(feature = "post-quantum-only")]
	fn try_into_checked_extrinsic(
		_payload: &[u8],
		_encoded_len: usize,
	) -> Result<
		generic::CheckedExtrinsic<
			AccountId,
			RuntimeCall,
			TxExtension,
			pezsp_runtime::traits::InvalidVersion,
		>,
		pezsp_runtime::transaction_validity::InvalidTransaction,
	> {
		Err(pezsp_runtime::transaction_validity::InvalidTransaction::BadProof)
	}

	fn get_eth_extension(nonce: u32, tip: Balance) -> Self::ExtensionV0 {
		(
			pezframe_system::AuthorizeCall::<Runtime>::new(),
			pezframe_system::CheckNonZeroSender::<Runtime>::new(),
			pezframe_system::CheckSpecVersion::<Runtime>::new(),
			pezframe_system::CheckTxVersion::<Runtime>::new(),
			pezframe_system::CheckGenesis::<Runtime>::new(),
			pezframe_system::CheckMortality::from(generic::Era::Immortal),
			pezframe_system::CheckNonce::<Runtime>::from(nonce),
			pezframe_system::CheckWeight::<Runtime>::new(),
			pezpallet_asset_conversion_tx_payment::ChargeAssetTxPayment::<Runtime>::from(tip, None),
			pezframe_metadata_hash_extension::CheckMetadataHash::<Runtime>::new(false),
			pezpallet_revive::evm::tx_extension::SetOrigin::<Runtime>::new_from_eth_transaction(),
		)
			.into()
	}
}

impl pezpallet_revive::Config for Runtime {
	type AutoMap = ConstBool<true>;
	type GasScale = ConstU32<1000>;
	// Upstream sends burned value to its DAP pallet. This chain has no DAP; the value
	// goes to the treasury, which is where this runtime already routes slashes and
	// fee remainders. The pallet documents treasury as an intended target.
	type OnBurn = ResolveTo<xcm_config::TreasuryAccount, Balances>;
	// The unit binding charges storage deposits in the native currency, which is what
	// this chain uses; upstream's PGasDeposit belongs to its PGas allowance scheme.
	type Deposit = ();
	type Time = Timestamp;
	type Balance = Balance;
	type Currency = Balances;
	type RuntimeEvent = RuntimeEvent;
	type RuntimeCall = RuntimeCall;
	type RuntimeOrigin = RuntimeOrigin;
	type DepositPerItem = DepositPerItem;
	type DepositPerChildTrieItem = DepositPerChildTrieItem;
	type DepositPerByte = DepositPerByte;
	type WeightInfo = weights::pezpallet_revive::WeightInfo<Self>;
	type Precompiles = (
		ERC20<Self, InlineIdConfig<0x120>, TrustBackedAssetsInstance>,
		ERC20<Self, InlineIdConfig<0x320>, PoolAssetsInstance>,
		XcmPrecompile<Self>,
	);
	type AddressMapper = pezpallet_revive::AccountId32Mapper<Self>;
	type RuntimeMemory = ConstU32<{ 128 * 1024 * 1024 }>;
	type PVFMemory = ConstU32<{ 512 * 1024 * 1024 }>;
	type AllowEVMBytecode = ConstBool<true>;
	type UploadOrigin = EnsureSigned<Self::AccountId>;
	type InstantiateOrigin = EnsureSigned<Self::AccountId>;
	type RuntimeHoldReason = RuntimeHoldReason;
	type CodeHashLockupDepositPercent = CodeHashLockupDepositPercent;
	// EIP-155 chain id. The fork carried an upstream test network's id; Zagros Asset Hub has its own,
	// and Pezkuwichain Asset Hub 1920. Pinned by `evm_chain_id_is_our_own`.
	type ChainId = ConstU64<1921>;
	type NativeToEthRatio = ConstU32<1_000_000>; // 10^(18 - 12) Eth is 10^18, Native is 10^12.
	type FindAuthor = <Runtime as pezpallet_authorship::Config>::FindAuthor;
	type FeeInfo = pezpallet_revive::evm::fees::Info<Address, Signature, EthExtraImpl>;
	type MaxEthExtrinsicWeight = MaxEthExtrinsicWeight;
	type DebugEnabled = ConstBool<false>;
}

impl pezpallet_sudo::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type RuntimeCall = RuntimeCall;
	type WeightInfo = weights::pezpallet_sudo::WeightInfo<Runtime>;
}

// Create the runtime by composing the FRAME pallets that were previously configured.

// =============================================================================
// The economic franchise
// =============================================================================
//
// Weight-counted, and that is the whole point of it sitting here rather than on People. What
// a token costs and what the treasury spends is decided by those who bear the cost of being
// wrong about it; who holds office and who is a citizen is not, and is decided on the chain
// that holds the register, one citizen one voice.
//
// The two track lists are disjoint by construction and a test holds them apart.

parameter_types! {
	pub const EconomicMaxScheduledPerBlock: u32 = 50;
	pub MaximumSchedulerWeight: Weight = Perbill::from_percent(80) *
		RuntimeBlockWeights::get().max_block;
	pub const PreimageBaseDeposit: Balance = deposit(2, 64);
	pub const PreimageByteDeposit: Balance = deposit(0, 1);
	pub const PreimageHoldReason: RuntimeHoldReason =
		RuntimeHoldReason::Preimage(pezpallet_preimage::HoldReason::Preimage);
	pub const VoteLockingPeriod: BlockNumber = 7 * DAYS;
	pub const EconomicSubmissionDeposit: Balance = 100 * UNITS;
	pub const EconomicUndecidingTimeout: BlockNumber = 21 * DAYS;
	pub const EconomicAlarmInterval: BlockNumber = 1;
	pub const EconomicMaxQueued: u32 = 100;
}

impl pezpallet_scheduler::Config for Runtime {
	type RuntimeOrigin = RuntimeOrigin;
	type RuntimeEvent = RuntimeEvent;
	type PalletsOrigin = OriginCaller;
	type RuntimeCall = RuntimeCall;
	type MaximumWeight = MaximumSchedulerWeight;
	type ScheduleOrigin = EnsureRoot<AccountId>;
	type MaxScheduledPerBlock = EconomicMaxScheduledPerBlock;
	type WeightInfo = weights::pezpallet_scheduler::WeightInfo<Runtime>;
	type OriginPrivilegeCmp = pezframe_support::traits::EqualPrivilegeOnly;
	type Preimages = Preimage;
	type BlockNumberProvider = pezframe_system::Pezpallet<Runtime>;
}

impl pezpallet_preimage::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type Currency = Balances;
	type ManagerOrigin = EnsureRoot<AccountId>;
	type Consideration = pezframe_support::traits::fungible::HoldConsideration<
		AccountId,
		Balances,
		PreimageHoldReason,
		pezframe_support::traits::LinearStoragePrice<
			PreimageBaseDeposit,
			PreimageByteDeposit,
			Balance,
		>,
	>;
	type WeightInfo = weights::pezpallet_preimage::WeightInfo<Runtime>;
}

impl pezpallet_custom_origins::Config for Runtime {}

/// Issuance that can actually vote: active issuance, less the XCM escrow.
///
/// The escrow holds the mirror of the HEZ that lives on the other chains. It is the same
/// money counted from this side, no key can vote it, and it is a tenth of the supply -- so
/// counting it in the denominator would silently raise the bar on every referendum here.
///
/// The relay has carried this since its own escrow was seeded; this chain used plain
/// `ActiveIssuanceOf` because it had no escrow to exclude. Seeding one without changing this
/// would have moved the threshold and left no trace of why.
pub struct VotableIssuance;
impl pezframe_support::traits::Get<Balance> for VotableIssuance {
	fn get() -> Balance {
		use pezframe_support::traits::fungible::Inspect;
		Balances::active_issuance().saturating_sub(Balances::balance(&PezkuwiXcm::check_account()))
	}
}

impl pezpallet_conviction_voting::Config for Runtime {
	type WeightInfo = weights::pezpallet_conviction_voting::WeightInfo<Runtime>;
	type RuntimeEvent = RuntimeEvent;
	type Currency = Balances;
	type VoteLockingPeriod = VoteLockingPeriod;
	type MaxVotes = ConstU32<512>;
	type MaxTurnout = VotableIssuance;
	type Polls = Referenda;
	type BlockNumberProvider = pezframe_system::Pezpallet<Runtime>;
	type VotingHooks = ();
}

impl pezpallet_referenda::Config for Runtime {
	type WeightInfo = weights::pezpallet_referenda::WeightInfo<Runtime>;
	type RuntimeCall = RuntimeCall;
	type RuntimeEvent = RuntimeEvent;
	type Scheduler = Scheduler;
	type Currency = Balances;
	type SubmitOrigin = pezframe_system::EnsureSigned<AccountId>;
	type CancelOrigin =
		pezframe_support::traits::EitherOf<EnsureRoot<AccountId>, governance::ReferendumCanceller>;
	type KillOrigin =
		pezframe_support::traits::EitherOf<EnsureRoot<AccountId>, governance::ReferendumKiller>;
	// Not `()`: dropping a negative imbalance destroys the tokens. These are HEZ, HEZ
	// inflates, and burning it pays the slash out to every other holder instead of to the
	// state. The treasury can spend what it takes; a burn cannot.
	type Slash = Treasury;
	type Votes = pezpallet_conviction_voting::VotesOf<Runtime>;
	type Tally = pezpallet_conviction_voting::TallyOf<Runtime>;
	type SubmissionDeposit = EconomicSubmissionDeposit;
	type MaxQueued = EconomicMaxQueued;
	type UndecidingTimeout = EconomicUndecidingTimeout;
	type AlarmInterval = EconomicAlarmInterval;
	type Tracks = governance::TracksInfo;
	type Preimages = Preimage;
	type BlockNumberProvider = pezframe_system::Pezpallet<Runtime>;
}

construct_runtime!(
	pub enum Runtime
	{
		// System support stuff.
		System: pezframe_system = 0,
		TeyrchainSystem: pezcumulus_pezpallet_teyrchain_system = 1,
		Timestamp: pezpallet_timestamp = 3,
		TeyrchainInfo: teyrchain_info = 4,
		WeightReclaim: pezcumulus_pezpallet_weight_reclaim = 5,
		MultiBlockMigrations: pezpallet_migrations = 6,
		Sudo: pezpallet_sudo = 9,

		// Monetary stuff.
		Balances: pezpallet_balances = 10,
		TransactionPayment: pezpallet_transaction_payment = 11,
		AssetTxPayment: pezpallet_asset_conversion_tx_payment = 13,

		// Collator support. the order of these 5 are important and shall not change.
		Authorship: pezpallet_authorship = 20,
		CollatorSelection: pezpallet_collator_selection = 21,
		Session: pezpallet_session = 22,
		Aura: pezpallet_aura = 23,
		AuraExt: pezcumulus_pezpallet_aura_ext = 24,

		// XCM helpers.
		XcmpQueue: pezcumulus_pezpallet_xcmp_queue = 30,
		PezkuwiXcm: pezpallet_xcm = 31,
		CumulusXcm: pezcumulus_pezpallet_xcm = 32,
		MessageQueue: pezpallet_message_queue = 34,

		// Handy utilities.
		Utility: pezpallet_utility = 40,
		Multisig: pezpallet_multisig = 41,
		Proxy: pezpallet_proxy = 42,

		// Bridge utilities.
		ToPezkuwichainXcmRouter: pezpallet_xcm_bridge_hub_router::<Instance3> = 45,

		// The main stage.
		Assets: pezpallet_assets::<Instance1> = 50,
		Uniques: pezpallet_uniques = 51,
		Nfts: pezpallet_nfts = 52,
		ForeignAssets: pezpallet_assets::<Instance2> = 53,
		NftFractionalization: pezpallet_nft_fractionalization = 54,
		PoolAssets: pezpallet_assets::<Instance3> = 55,
		AssetConversion: pezpallet_asset_conversion = 56,

		AssetsFreezer: pezpallet_assets_freezer::<Instance1> = 57,
		ForeignAssetsFreezer: pezpallet_assets_freezer::<Instance2> = 58,
		PoolAssetsFreezer: pezpallet_assets_freezer::<Instance3> = 59,

		AssetRewards: pezpallet_asset_rewards = 60,

		Nis: pezpallet_nis = 61,
		AssetRate: pezpallet_asset_rate = 62,
		Bounties: pezpallet_bounties = 63,
		AssetsPrecompilesPermit: pezpallet_assets_precompiles::permit::pezpallet = 67,
		ChildBounties: pezpallet_child_bounties = 64,
		Treasury: pezpallet_treasury = 65,
		AirdropPot: pezpallet_treasury::<Instance2> = 68,
		PresalePot: pezpallet_treasury::<Instance3> = 69,
		Revive: pezpallet_revive = 66,

		// PezkuwiChain Custom Pallets
		PezTreasury: pezpallet_pez_treasury = 70,
		Komite: pezpallet_komite = 71,
		TokenWrapper: pezpallet_token_wrapper = 73,

		// The economic franchise: what the money decides, and how. Weight-counted, unlike the
		// register's ballot on People, which counts citizens one each.
		Scheduler: pezpallet_scheduler = 74,
		Preimage: pezpallet_preimage = 75,
		ConvictionVoting: pezpallet_conviction_voting = 76,
		Referenda: pezpallet_referenda = 77,
		Origins: pezpallet_custom_origins = 78,
		Parameters: pezpallet_parameters = 79,

		// Staking
		Staking: pezpallet_staking_async = 80,
		NominationPools: pezpallet_nomination_pools = 81,
		VoterList: pezpallet_bags_list::<Instance1> = 83,
		DelegatedStaking: pezpallet_delegated_staking = 84,
		StakingRcClient: pezpallet_staking_async_rc_client = 89,

		// Staking election apparatus.
		MultiBlockElection: pezpallet_election_provider_multi_block = 85,
		MultiBlockElectionVerifier: pezpallet_election_provider_multi_block::verifier = 86,
		MultiBlockElectionUnsigned: pezpallet_election_provider_multi_block::unsigned = 87,
		MultiBlockElectionSigned: pezpallet_election_provider_multi_block::signed = 88,

		// TODO: the pezpallet instance should be removed once all pools have migrated
		// to the new account IDs.
		AssetConversionMigration: pezpallet_asset_conversion_ops = 200,
	}
);

/// The address format for describing accounts.
pub type Address = pezsp_runtime::MultiAddress<AccountId, ()>;
/// Block type as expected by this runtime.
pub type Block = generic::Block<Header, UncheckedExtrinsic>;
/// A Block signed with a Justification
pub type SignedBlock = generic::SignedBlock<Block>;
/// BlockId type as expected by this runtime.
pub type BlockId = generic::BlockId<Block>;
/// The extension to the basic transaction logic.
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
		pezpallet_asset_conversion_tx_payment::ChargeAssetTxPayment<Runtime>,
		pezframe_metadata_hash_extension::CheckMetadataHash<Runtime>,
		// Required by `pezpallet_revive`: carries the Ethereum sender through to the call.
		pezpallet_revive::evm::tx_extension::SetOrigin<Runtime>,
	),
>;
/// Unchecked extrinsic type as expected by this runtime.
pub type UncheckedExtrinsic =
	pezpallet_revive::evm::runtime::UncheckedExtrinsic<Address, Signature, EthExtraImpl>;

/// Migrations to apply on runtime upgrade.
///
/// Only the permanent ones remain. The one-off entries were removed with the genesis reset: each
/// converted state that only the chain before the reset had, and a chain born from this
/// runtime's genesis starts with every pallet at its in-code storage version and none of that
/// state.
pub type Migrations = (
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

#[cfg(feature = "runtime-benchmarks")]
pub struct AssetConversionTxHelper;

#[cfg(feature = "runtime-benchmarks")]
impl
	pezpallet_asset_conversion_tx_payment::BenchmarkHelperTrait<
		AccountId,
		pezcumulus_primitives_core::Location,
		pezcumulus_primitives_core::Location,
	> for AssetConversionTxHelper
{
	fn create_asset_id_parameter(seed: u32) -> (Location, Location) {
		// Use a different teyrchain' foreign assets pezpallet so that the asset is indeed foreign.
		let asset_id = Location::new(
			1,
			[
				pezcumulus_primitives_core::Junction::Teyrchain(3000),
				pezcumulus_primitives_core::Junction::PalletInstance(53),
				pezcumulus_primitives_core::Junction::GeneralIndex(seed.into()),
			],
		);
		(asset_id.clone(), asset_id)
	}

	fn setup_balances_and_pool(asset_id: pezcumulus_primitives_core::Location, account: AccountId) {
		use pezframe_support::{assert_ok, traits::fungibles::Mutate};
		assert_ok!(ForeignAssets::force_create(
			RuntimeOrigin::root(),
			asset_id.clone().into(),
			account.clone().into(), /* owner */
			true,                   /* is_sufficient */
			1,
		));

		let lp_provider = account.clone();
		use pezframe_support::traits::Currency;
		let _ = Balances::deposit_creating(&lp_provider, u64::MAX.into());
		assert_ok!(ForeignAssets::mint_into(
			asset_id.clone().into(),
			&lp_provider,
			u64::MAX.into()
		));

		let token_native = alloc::boxed::Box::new(TokenLocation::get());
		let token_second = alloc::boxed::Box::new(asset_id);

		assert_ok!(AssetConversion::create_pool(
			RuntimeOrigin::signed(lp_provider.clone()),
			token_native.clone(),
			token_second.clone()
		));

		assert_ok!(AssetConversion::add_liquidity(
			RuntimeOrigin::signed(lp_provider.clone()),
			token_native,
			token_second,
			(u32::MAX / 8).into(), // 1 desired
			u32::MAX.into(),       // 2 desired
			1,                     // 1 min
			1,                     // 2 min
			lp_provider,
		));
	}
}

#[cfg(feature = "runtime-benchmarks")]
type StakingRcClientBench<T> = pezpallet_staking_async_rc_client::benchmarking::Pezpallet<T>;

#[cfg(feature = "runtime-benchmarks")]
mod benches {
	pezframe_benchmarking::define_benchmarks!(
		[pezframe_system, SystemBench::<Runtime>]
		[pezframe_system_extensions, SystemExtensionsBench::<Runtime>]
		[pezpallet_assets, Local]
		[pezpallet_assets, Foreign]
		[pezpallet_assets, Pool]
		[pezpallet_asset_conversion, AssetConversion]
		[pezpallet_asset_rewards, AssetRewards]
		[pezpallet_asset_conversion_tx_payment, AssetTxPayment]
		[pezpallet_balances, Balances]
		[pezpallet_message_queue, MessageQueue]
		[pezpallet_multisig, Multisig]
		[pezpallet_nft_fractionalization, NftFractionalization]
		[pezpallet_nfts, Nfts]
		[pezpallet_parameters, Parameters]
		[pezpallet_proxy, Proxy]
		[pezpallet_session, SessionBench::<Runtime>]
		[pezpallet_uniques, Uniques]
		[pezpallet_utility, Utility]
		[pezpallet_timestamp, Timestamp]
		[pezpallet_transaction_payment, TransactionPayment]
		[pezpallet_collator_selection, CollatorSelection]
		[pezcumulus_pezpallet_teyrchain_system, TeyrchainSystem]
		[pezcumulus_pezpallet_xcmp_queue, XcmpQueue]
		[pezpallet_xcm_bridge_hub_router, ToPezkuwichain]
		[pezpallet_asset_conversion_ops, AssetConversionMigration]
		[pezpallet_assets_precompiles::permit, AssetsPrecompilesPermit]
		[pezpallet_revive, Revive]
		// Treasury, bounties and OpenGov run on this chain; without these entries their weights
		// stay the pallets' own defaults, measured on a different machine.
		[pezpallet_treasury, Treasury]
		[pezpallet_treasury, AirdropPot]
		[pezpallet_treasury, PresalePot]
		[pezpallet_asset_rate, AssetRate]
		[pezpallet_bounties, Bounties]
		[pezpallet_child_bounties, ChildBounties]
		[pezpallet_nis, Nis]
		[pezpallet_scheduler, Scheduler]
		[pezpallet_preimage, Preimage]
		[pezpallet_conviction_voting, ConvictionVoting]
		[pezpallet_referenda, Referenda]
		// XCM
		[pezpallet_xcm, PalletXcmExtrinsicsBenchmark::<Runtime>]
		// NOTE: Make sure you point to the individual modules below.
		[pezpallet_xcm_benchmarks::fungible, XcmBalances]
		[pezpallet_xcm_benchmarks::generic, XcmGeneric]
		[pezcumulus_pezpallet_weight_reclaim, WeightReclaim]
		// Staking, voter list and the multi-block election run on this chain; without these
		// entries their benchmarks are never listed and their weights are never measured.
		[pezpallet_staking_async, Staking]
		[pezpallet_staking_async_rc_client, StakingRcClientBench::<Runtime>]
		[pezpallet_bags_list, VoterList]
		[pezpallet_election_provider_multi_block, MultiBlockElection]
		[pezpallet_election_provider_multi_block::verifier, MultiBlockElectionVerifier]
		[pezpallet_election_provider_multi_block::unsigned, MultiBlockElectionUnsigned]
		[pezpallet_election_provider_multi_block::signed, MultiBlockElectionSigned]
		[pezpallet_nomination_pools, NominationPoolsBench::<Runtime>]
		[pezpallet_migrations, MultiBlockMigrations]
		[pezpallet_sudo, Sudo]
		// PezkuwiChain Custom Pallets
		[pezpallet_komite, Komite]
		[pezpallet_pez_treasury, PezTreasury]
		[pezpallet_token_wrapper, TokenWrapper]
	);
}

// The transaction-payment benchmarks need this. It lives here rather than inside the
// `Benchmark` runtime API, because an impl inside a function body is a non-local definition.
#[cfg(feature = "runtime-benchmarks")]
impl pezpallet_transaction_payment::BenchmarkConfig for Runtime {}

pezpallet_revive::impl_runtime_apis_plus_revive_traits!(
	Runtime,
	Revive,
	Executive,
	EthExtraImpl,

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

	impl pezpallet_asset_conversion::AssetConversionApi<
		Block,
		Balance,
		xcm::v5::Location,
	> for Runtime
	{
		fn quote_price_exact_tokens_for_tokens(asset1: xcm::v5::Location, asset2: xcm::v5::Location, amount: Balance, include_fee: bool) -> Option<Balance> {
			AssetConversion::quote_price_exact_tokens_for_tokens(asset1, asset2, amount, include_fee)
		}
		fn quote_price_tokens_for_exact_tokens(asset1: xcm::v5::Location, asset2: xcm::v5::Location, amount: Balance, include_fee: bool) -> Option<Balance> {
			AssetConversion::quote_price_tokens_for_exact_tokens(asset1, asset2, amount, include_fee)
		}
		fn get_reserves(asset1: xcm::v5::Location, asset2: xcm::v5::Location) -> Option<(Balance, Balance)> {
			AssetConversion::get_reserves(asset1, asset2).ok()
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

	impl pez_assets_common::runtime_api::FungiblesApi<
		Block,
		AccountId,
	> for Runtime
	{
		fn query_account_balances(account: AccountId) -> Result<xcm::VersionedAssets, pez_assets_common::runtime_api::FungiblesAccessError> {
			use pez_assets_common::fungible_conversion::{convert, convert_balance};
			Ok([
				// collect pezpallet_balance
				{
					let balance = Balances::free_balance(account.clone());
					if balance > 0 {
						vec![convert_balance::<TokenLocation, Balance>(balance)?]
					} else {
						vec![]
					}
				},
				// collect pezpallet_assets (TrustBackedAssets)
				convert::<_, _, _, _, TrustBackedAssetsConvertedConcreteId>(
					Assets::account_balances(account.clone())
						.iter()
						.filter(|(_, balance)| balance > &0)
				)?,
				// collect pezpallet_assets (ForeignAssets)
				convert::<_, _, _, _, ForeignAssetsConvertedConcreteId>(
					ForeignAssets::account_balances(account.clone())
						.iter()
						.filter(|(_, balance)| balance > &0)
				)?,
				// collect pezpallet_assets (PoolAssets)
				convert::<_, _, _, _, PoolAssetsConvertedConcreteId>(
					PoolAssets::account_balances(account)
						.iter()
						.filter(|(_, balance)| balance > &0)
				)?,
				// collect ... e.g. other tokens
			].concat().into())
		}
	}

	impl xcm_runtime_pezapis::fees::XcmPaymentApi<Block> for Runtime {
		fn query_acceptable_payment_assets(xcm_version: xcm::Version) -> Result<Vec<VersionedAssetId>, XcmPaymentApiError> {
			let native_token = xcm_config::TokenLocation::get();
			// We accept the native token to pay fees.
			let mut acceptable_assets = vec![AssetId(native_token.clone())];
			// We also accept all assets in a pool with the native token.
			acceptable_assets.extend(
				pez_assets_common::PoolAdapter::<Runtime>::get_assets_in_pool_with(native_token)
				.map_err(|()| XcmPaymentApiError::VersionedConversionFailed)?
			);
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

	impl pezpallet_asset_rewards::AssetRewards<Block, Balance> for Runtime {
		fn pool_creation_cost() -> Balance {
			StakePoolCreationDeposit::get()
		}
	}

	impl pezpallet_nomination_pools_runtime_api::NominationPoolsApi<
		Block,
		AccountId,
		Balance,
	> for Runtime {
		fn pending_rewards(member: AccountId) -> Balance {
			NominationPools::api_pending_rewards(member).unwrap_or_default()
		}

		fn points_to_balance(pool_id: pezpallet_nomination_pools::PoolId, points: Balance) -> Balance {
			NominationPools::api_points_to_balance(pool_id, points)
		}

		fn balance_to_points(pool_id: pezpallet_nomination_pools::PoolId, new_funds: Balance) -> Balance {
			NominationPools::api_balance_to_points(pool_id, new_funds)
		}

		fn pool_pending_slash(pool_id: pezpallet_nomination_pools::PoolId) -> Balance {
			NominationPools::api_pool_pending_slash(pool_id)
		}

		fn member_pending_slash(member: AccountId) -> Balance {
			NominationPools::api_member_pending_slash(member)
		}

		fn pool_needs_delegate_migration(pool_id: pezpallet_nomination_pools::PoolId) -> bool {
			NominationPools::api_pool_needs_delegate_migration(pool_id)
		}

		fn member_needs_delegate_migration(member: AccountId) -> bool {
			NominationPools::api_member_needs_delegate_migration(member)
		}

		fn member_total_balance(member: AccountId) -> Balance {
			NominationPools::api_member_total_balance(member)
		}

		fn pool_balance(pool_id: pezpallet_nomination_pools::PoolId) -> Balance {
			NominationPools::api_pool_balance(pool_id)
		}

		fn pool_accounts(pool_id: pezpallet_nomination_pools::PoolId) -> (AccountId, AccountId) {
			NominationPools::api_pool_accounts(pool_id)
		}
	}

	impl pezpallet_staking_runtime_api::StakingApi<Block, Balance, AccountId> for Runtime {
		fn nominations_quota(balance: Balance) -> u32 {
			Staking::api_nominations_quota(balance)
		}

		fn eras_stakers_page_count(era: pezsp_staking::EraIndex, account: AccountId) -> pezsp_staking::Page {
			Staking::api_eras_stakers_page_count(era, account)
		}

		fn pending_rewards(era: pezsp_staking::EraIndex, account: AccountId) -> bool {
			Staking::api_pending_rewards(era, account)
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
			use pezpallet_nomination_pools_benchmarking::Pezpallet as NominationPoolsBench;
			use pezpallet_xcm::benchmarking::Pezpallet as PalletXcmExtrinsicsBenchmark;
			use pezpallet_xcm_bridge_hub_router::benchmarking::Pezpallet as XcmBridgeHubRouterBench;

			// This is defined once again in dispatch_benchmark, because list_benchmarks!
			// and add_benchmarks! are macros exported by define_benchmarks! macros and those types
			// are referenced in that call.
			type XcmBalances = pezpallet_xcm_benchmarks::fungible::Pezpallet::<Runtime>;
			type XcmGeneric = pezpallet_xcm_benchmarks::generic::Pezpallet::<Runtime>;

			// Benchmark files generated for `Assets/ForeignAssets` instances are by default
			// `pezpallet_assets_assets.rs / pezpallet_assets_foreign_assets`, which is not really nice,
			// so with this redefinition we can change names to nicer:
			// `pezpallet_assets_local.rs / pezpallet_assets_foreign.rs`.
			type Local = pezpallet_assets::Pezpallet::<Runtime, TrustBackedAssetsInstance>;
			type Foreign = pezpallet_assets::Pezpallet::<Runtime, ForeignAssetsInstance>;
			type Pool = pezpallet_assets::Pezpallet::<Runtime, PoolAssetsInstance>;

			type ToPezkuwichain = XcmBridgeHubRouterBench<Runtime, ToPezkuwichainXcmRouterInstance>;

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
			use pezframe_support::assert_ok;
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
			use pezpallet_nomination_pools_benchmarking::Pezpallet as NominationPoolsBench;
			impl pezcumulus_pezpallet_session_benchmarking::Config for Runtime {
				fn generate_session_keys_and_proof(owner: Self::AccountId) -> (Self::Keys, Vec<u8>) {
					let keys = SessionKeys::generate(&owner.encode(), None);
					(keys.keys, keys.proof.encode())
				}
			}

			use pezpallet_xcm_bridge_hub_router::benchmarking::{
				Pezpallet as XcmBridgeHubRouterBench,
				Config as XcmBridgeHubRouterConfig,
			};

			use testnet_teyrchains_constants::pezkuwichain::locations::{PeopleParaId, PeopleLocation};
			parameter_types! {
				pub ExistentialDepositAsset: Option<Asset> = Some((
					TokenLocation::get(),
					ExistentialDeposit::get()
				).into());

				pub const RandomParaId: ParaId = ParaId::new(43211234);
			}

			use pezpallet_xcm::benchmarking::Pezpallet as PalletXcmExtrinsicsBenchmark;
			// Both helper pallets need their own Config. Rust registers impls written inside a
			// function body globally, which is how the listing block sees them too -- this is
			// where upstream puts them as well.
			impl pezpallet_nomination_pools_benchmarking::Config for Runtime {}

			impl pezpallet_staking_async_rc_client::benchmarking::Config for Runtime {
				type DeliveryHelper = pezcumulus_primitives_utility::ToParentDeliveryHelper<
					xcm_config::XcmConfig,
					ExistentialDepositAsset,
					xcm_config::PriceForParentDelivery,
				>;

				fn account_to_location(account: Self::AccountId) -> Location {
					[AccountId32 { network: None, id: account.into() }].into()
				}

				fn generate_session_keys_and_proof(owner: Self::AccountId) -> (Vec<u8>, Vec<u8>) {
					use staking::RelayChainSessionKeys;
					let keys = RelayChainSessionKeys::generate(&owner.encode(), None);
					(keys.keys.encode(), keys.proof.encode())
				}

				fn setup_validator() -> Self::AccountId {
					use pezframe_benchmarking::account;
					use pezframe_support::traits::fungible::Mutate;

					let stash: Self::AccountId = account("validator", 0, 0);
					let balance = 10_000 * UNITS;

					// Fund the account
					let _ = Balances::mint_into(&stash, balance);

					// Bond and validate
					assert_ok!(Staking::bond(
						RuntimeOrigin::signed(stash.clone()),
						balance / 2,
						pezpallet_staking_async::RewardDestination::Stash
					));
					assert_ok!(Staking::validate(
						RuntimeOrigin::signed(stash.clone()),
						pezpallet_staking_async::ValidatorPrefs::default()
					));

					stash
				}
			}

			impl pezpallet_xcm::benchmarking::Config for Runtime {
				type DeliveryHelper = (
				pezkuwi_runtime_common::xcm_sender::ToTeyrchainDeliveryHelper<
						xcm_config::XcmConfig,
						ExistentialDepositAsset,
						PriceForSiblingTeyrchainDelivery,
						RandomParaId,
						TeyrchainSystem
					>,
				pezkuwi_runtime_common::xcm_sender::ToTeyrchainDeliveryHelper<
						xcm_config::XcmConfig,
						ExistentialDepositAsset,
						PriceForSiblingTeyrchainDelivery,
						PeopleParaId,
						TeyrchainSystem
					>);

				fn reachable_dest() -> Option<Location> {
					Some(PeopleLocation::get())
				}

				fn teleportable_asset_and_dest() -> Option<(Asset, Location)> {
					// Relay/native token can be teleported between AH and Relay.
					Some((
						Asset {
							fun: Fungible(ExistentialDeposit::get()),
							id: AssetId(TokenLocation::get())
						},
						PeopleLocation::get(),
					))
				}

				fn reserve_transferable_asset_and_dest() -> Option<(Asset, Location)> {
					// We get an account to create USDT and give it enough ZGR to exist.
					let account = pezframe_benchmarking::whitelisted_caller();
					assert_ok!(<Balances as fungible::Mutate<_>>::mint_into(
						&account,
						ExistentialDeposit::get() + (1_000 * UNITS)
					));

					// We then create USDT.
					let usdt_id: u32 = genesis_config_presets::FIRST_AUTO_ASSET_ID;
					let usdt_location = Location::new(0, [PalletInstance(50), GeneralIndex(usdt_id.into())]);
					assert_ok!(Assets::force_create(
						RuntimeOrigin::root(),
						usdt_id.into(),
						account.clone().into(),
						true,
						1
					));

					// And return USDT as the reserve transferable asset.
					Some((
						Asset { fun: Fungible(ExistentialDeposit::get()), id: AssetId(usdt_location) },
						ParentThen(Teyrchain(RandomParaId::get().into()).into()).into(),
					))
				}

				fn set_up_complex_asset_transfer(
				) -> Option<(XcmAssets, u32, Location, alloc::boxed::Box<dyn FnOnce()>)> {
					let dest = PeopleLocation::get();

					let fee_amount = EXISTENTIAL_DEPOSIT;
					let fee_asset: Asset = (TokenLocation::get(), fee_amount).into();

					let who = pezframe_benchmarking::whitelisted_caller();
					// Give some multiple of the existential deposit
					let balance = fee_amount + EXISTENTIAL_DEPOSIT * 1000;
					let _ = <Balances as pezframe_support::traits::Currency<_>>::make_free_balance_be(
						&who, balance,
					);
					// verify initial balance
					assert_eq!(Balances::free_balance(&who), balance);

					// set up local asset
					let asset_amount = 10u128;
					let initial_asset_amount = asset_amount * 10;
					let (asset_id, _, _) = pezpallet_assets::benchmarking::create_default_minted_asset::<
						Runtime,
						pezpallet_assets::Instance1
					>(true, initial_asset_amount);
					let asset_location = Location::new(
						0,
						[PalletInstance(50), GeneralIndex(u32::from(asset_id).into())]
					);
					let transfer_asset: Asset = (asset_location, asset_amount).into();

					let assets: XcmAssets = vec![fee_asset.clone(), transfer_asset].into();
					// The api takes the fee's position in `assets` now, not its id.
					let fee_index = if assets.get(0).unwrap().eq(&fee_asset) { 0 } else { 1 };

					// verify transferred successfully
					let verify = alloc::boxed::Box::new(move || {
						// verify native balance after transfer, decreased by transferred fee amount
						// (plus transport fees)
						assert!(Balances::free_balance(&who) <= balance - fee_amount);
						// verify asset balance decreased by exactly transferred amount
						assert_eq!(
							Assets::balance(asset_id.into(), &who),
							initial_asset_amount - asset_amount,
						);
					});
					Some((assets, fee_index as u32, dest, verify))
				}

				fn get_asset() -> Asset {
					use pezframe_benchmarking::whitelisted_caller;
					use pezframe_support::traits::tokens::fungible::{Inspect, Mutate};
					let account = whitelisted_caller();
					assert_ok!(<Balances as Mutate<_>>::mint_into(
						&account,
						<Balances as Inspect<_>>::minimum_balance(),
					));
					let asset_id = genesis_config_presets::FIRST_AUTO_ASSET_ID;
					assert_ok!(Assets::force_create(
						RuntimeOrigin::root(),
						asset_id.into(),
						account.into(),
						true,
						1u128,
					));
					let amount = 1_000_000u128;
					let asset_location = Location::new(0, [PalletInstance(50), GeneralIndex(u32::from(asset_id).into())]);

					Asset {
						id: AssetId(asset_location),
						fun: Fungible(amount),
					}
				}
			}

			impl XcmBridgeHubRouterConfig<ToPezkuwichainXcmRouterInstance> for Runtime {
				fn make_congested() {
					pezcumulus_pezpallet_xcmp_queue::bridging::suspend_channel_for_benchmarks::<Runtime>(
						xcm_config::bridging::SiblingBridgeHubParaId::get().into()
					);
				}
				fn ensure_bridged_target_destination() -> Result<Location, BenchmarkError> {
					TeyrchainSystem::open_outbound_hrmp_channel_for_benchmarks_or_tests(
						xcm_config::bridging::SiblingBridgeHubParaId::get().into()
					);
					let bridged_asset_hub = xcm_config::bridging::to_pezkuwichain::AssetHubPezkuwichain::get();
					let _ = PezkuwiXcm::force_xcm_version(
						RuntimeOrigin::root(),
						alloc::boxed::Box::new(bridged_asset_hub.clone()),
						XCM_VERSION,
					).map_err(|e| {
						tracing::error!(
							target: "bridges::benchmark",
							error=?e,
							origin=?RuntimeOrigin::root(),
							location=?bridged_asset_hub,
							version=?XCM_VERSION,
							"Failed to dispatch `force_xcm_version`"
						);
						BenchmarkError::Stop("XcmVersion was not stored!")
					})?;
					Ok(bridged_asset_hub)
				}
			}

			use xcm_config::{TokenLocation, MaxAssetsIntoHolding};
			use pezpallet_xcm_benchmarks::asset_instance_from;

			impl pezpallet_xcm_benchmarks::Config for Runtime {
				type XcmConfig = xcm_config::XcmConfig;
				type AccountIdConverter = xcm_config::LocationToAccountId;
				type DeliveryHelper = pezkuwi_runtime_common::xcm_sender::ToTeyrchainDeliveryHelper<
						xcm_config::XcmConfig,
						ExistentialDepositAsset,
						PriceForSiblingTeyrchainDelivery,
						PeopleParaId,
						TeyrchainSystem
					>;
				fn valid_destination() -> Result<Location, BenchmarkError> {
					Ok(PeopleLocation::get())
				}
				fn worst_case_holding(depositable_count: u32) -> xcm_executor::AssetsInHolding {
					use pezpallet_xcm_benchmarks::MockCredit;
					// A mix of fungible, non-fungible, and concrete assets.
					let holding_non_fungibles = MaxAssetsIntoHolding::get() / 2 - depositable_count;
					let holding_fungibles = holding_non_fungibles.saturating_sub(2); // -2 for the two inserted below
					let fungibles_amount: u128 = 100;

					let mut holding = xcm_executor::AssetsInHolding::new();

					for i in 0..holding_fungibles {
						holding.fungible.insert(
							AssetId(GeneralIndex(i as u128).into()),
							alloc::boxed::Box::new(MockCredit(fungibles_amount * (i + 1) as u128)),
						);
					}

					holding.fungible.insert(
						AssetId(Here.into()),
						alloc::boxed::Box::new(MockCredit(u128::MAX)),
					);
					holding.fungible.insert(
						AssetId(TokenLocation::get()),
						alloc::boxed::Box::new(MockCredit(1_000_000 * UNITS)),
					);

					for i in 0..holding_non_fungibles {
						holding.non_fungible.insert((
							AssetId(GeneralIndex(i as u128).into()),
							asset_instance_from(i),
						));
					}

					holding
				}
			}

			parameter_types! {
				pub TrustedTeleporter: Option<(Location, Asset)> = Some((
					PeopleLocation::get(),
					Asset { fun: Fungible(UNITS), id: AssetId(TokenLocation::get()) },
				));
				// Must match this runtime's `TeleportTracking`, which is
				// `Some((CheckingAccount, MintLocation::Local))`. It did not: the benchmark
				// declared no checking account while the executor insisted on one, so
				// `receive_teleported_asset` could never complete a run and the generator
				// wrote `u64::MAX` for it -- a weight no block can hold, which barred every
				// teleport into this chain. A benchmark configured differently from the
				// runtime it measures does not measure that runtime.
				pub CheckedAccount: Option<(AccountId, xcm_builder::MintLocation)> =
					Some((xcm_config::CheckingAccount::get(), xcm_builder::MintLocation::Local));
				// AssetHubPezkuwichain trusts AssetHubZagros as reserve for WNDs
				pub TrustedReserve: Option<(Location, Asset)> = Some(
					(
						xcm_config::bridging::to_pezkuwichain::AssetHubPezkuwichain::get(),
						Asset::from((xcm_config::bridging::to_pezkuwichain::PezkuwichainLocation::get(), 1000000000000 as u128))
					)
				);
			}

			impl pezpallet_xcm_benchmarks::fungible::Config for Runtime {
				type TransactAsset = Balances;

				type CheckedAccount = CheckedAccount;
				type TrustedTeleporter = TrustedTeleporter;
				type TrustedReserve = TrustedReserve;

				fn get_asset() -> Asset {
					use pezframe_support::traits::tokens::fungible::{Inspect, Mutate};
					let (account, _) = pezpallet_xcm_benchmarks::account_and_location::<Runtime>(1);
					assert_ok!(<Balances as Mutate<_>>::mint_into(
						&account,
						<Balances as Inspect<_>>::minimum_balance(),
					));
					let asset_id = genesis_config_presets::FIRST_AUTO_ASSET_ID;
					assert_ok!(Assets::force_create(
						RuntimeOrigin::root(),
						asset_id.into(),
						account.clone().into(),
						true,
						1u128,
					));
					let amount = 1_000_000u128;
					let asset_location = Location::new(0, [PalletInstance(50), GeneralIndex(u32::from(asset_id).into())]);

					Asset {
						id: AssetId(asset_location),
						fun: Fungible(amount),
					}
				}
			}

			impl pezpallet_xcm_benchmarks::generic::Config for Runtime {
				type TransactAsset = Balances;
				type RuntimeCall = RuntimeCall;

				fn worst_case_response() -> (u64, Response) {
					(0u64, Response::Version(Default::default()))
				}

				fn worst_case_asset_exchange() -> Result<(XcmAssets, XcmAssets), BenchmarkError> {
					// This used to return `Skip`, which is what a runtime says when it does not
					// support the instruction at all. Ours does: `AssetExchanger` is
					// `PoolAssetsExchanger`. The consequence of the stub was not a missing number
					// but a missing FUNCTION -- the bencher omits a skipped benchmark entirely --
					// so `weights/xcm/mod.rs` called a `WeightInfo::exchange_asset` that the
					// generated file no longer defined. Build a pool the exchange can actually
					// use, the way an exchange on this chain would be set up.
					let native_asset_location = xcm_config::TokenLocation::get();
					let native_asset_id = AssetId(native_asset_location.clone());
					let (account, _) = pezpallet_xcm_benchmarks::account_and_location::<Runtime>(1);
					let origin = RuntimeOrigin::signed(account.clone());
					let asset_location = Location::new(1, [Teyrchain(2001)]);
					let asset_id = AssetId(asset_location.clone());

					assert_ok!(
						<Balances as pezframe_support::traits::fungible::Mutate<_>>::mint_into(
							&account,
							ExistentialDeposit::get() + (1_000 * UNITS)
						)
					);

					assert_ok!(ForeignAssets::force_create(
						RuntimeOrigin::root(),
						asset_location.clone().into(),
						account.clone().into(),
						true,
						1,
					));

					assert_ok!(ForeignAssets::mint(
						origin.clone(),
						asset_location.clone().into(),
						account.clone().into(),
						3_000 * UNITS,
					));

					assert_ok!(AssetConversion::create_pool(
						origin.clone(),
						native_asset_location.clone().into(),
						asset_location.clone().into(),
					));

					assert_ok!(AssetConversion::add_liquidity(
						origin,
						native_asset_location.into(),
						asset_location.into(),
						1_000 * UNITS,
						2_000 * UNITS,
						1,
						1,
						account.into(),
					));

					let give_assets: XcmAssets = (native_asset_id, 500 * UNITS).into();
					let receive_assets: XcmAssets = (asset_id, 660 * UNITS).into();

					Ok((give_assets, receive_assets))
				}

				fn universal_alias() -> Result<(Location, Junction), BenchmarkError> {
					xcm_config::bridging::BridgingBenchmarksHelper::prepare_universal_alias()
					.ok_or(BenchmarkError::Skip)
				}

				fn transact_origin_and_runtime_call() -> Result<(Location, RuntimeCall), BenchmarkError> {
					Ok((
						PeopleLocation::get(),
						pezframe_system::Call::remark_with_event {remark: vec![]}.into()
					))
				}

				fn subscribe_origin() -> Result<Location, BenchmarkError> {
					Ok(PeopleLocation::get())
				}

				fn claimable_asset() -> Result<(Location, Location, XcmAssets), BenchmarkError> {
					let origin = PeopleLocation::get();
					let assets: XcmAssets = (TokenLocation::get(), 1_000 * UNITS).into();
					let ticket = Location { parents: 0, interior: Here };
					Ok((origin, ticket, assets))
				}

				fn worst_case_for_trader() -> Result<(Asset, WeightLimit), BenchmarkError> {
					Ok((Asset {
						id: AssetId(TokenLocation::get()),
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
					// Any location can alias to an internal location.
					// Here teyrchain 1001 aliases to an internal account.
					Ok((
						Location::new(1, [Teyrchain(1001)]),
						Location::new(1, [Teyrchain(1001), AccountId32 { id: [111u8; 32], network: None }]),
					))
				}
			}

			type XcmBalances = pezpallet_xcm_benchmarks::fungible::Pezpallet::<Runtime>;
			type XcmGeneric = pezpallet_xcm_benchmarks::generic::Pezpallet::<Runtime>;

			type Local = pezpallet_assets::Pezpallet::<Runtime, TrustBackedAssetsInstance>;
			type Foreign = pezpallet_assets::Pezpallet::<Runtime, ForeignAssetsInstance>;
			type Pool = pezpallet_assets::Pezpallet::<Runtime, PoolAssetsInstance>;

			type ToPezkuwichain = XcmBridgeHubRouterBench<Runtime, ToPezkuwichainXcmRouterInstance>;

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

	impl xcm_runtime_pezapis::authorized_aliases::AuthorizedAliasersApi<Block> for Runtime {
		fn authorized_aliasers(target: VersionedLocation) -> Result<
			Vec<xcm_runtime_pezapis::authorized_aliases::OriginAliaser>,
			xcm_runtime_pezapis::authorized_aliases::Error
		> {
			PezkuwiXcm::authorized_aliasers(target)
		}
		fn is_authorized_alias(origin: VersionedLocation, target: VersionedLocation) -> Result<
			bool,
			xcm_runtime_pezapis::authorized_aliases::Error
		> {
			PezkuwiXcm::is_authorized_alias(origin, target)
		}
	}
);

/// HEZ's economic knobs, held in storage rather than in the binary.
///
/// The rule this follows: an upgrade is the constitution and a parameter is policy. A rate is
/// not a fact about what this chain *is*, it is a decision about what it should do this year,
/// and a decision that can only be changed by shipping new code is a decision nobody can
/// revisit. These two live here so the franchise that bears them can turn them.
///
/// What is *not* here is as deliberate. The 200 million HEZ the emission is measured against
/// is the token's identity rather than a policy about it, and PEZ's fixed supply and its
/// halving are not adjustable by anyone at all.
#[dynamic_params(RuntimeParameters, pezpallet_parameters::Parameters::<Runtime>)]
pub mod dynamic_params {
	use super::*;

	#[dynamic_pezpallet_params]
	#[codec(index = 0)]
	pub mod hez {
		/// Yearly emission, as a share of the fixed 200 million base.
		///
		/// Read through `EraPayout`, which clamps it to `MAX_INFLATION_RATE`. The ceiling is
		/// in the code because a ceiling that the same body could raise is not a ceiling.
		#[codec(index = 0)]
		pub static InflationRate: Perbill = Perbill::from_percent(8);

		/// The treasury's cut of each era's emission; the rest goes to those who staked.
		#[codec(index = 1)]
		pub static TreasuryShare: Perbill = Perbill::from_percent(15);
	}
}

#[cfg(feature = "runtime-benchmarks")]
impl Default for RuntimeParameters {
	fn default() -> Self {
		RuntimeParameters::Hez(dynamic_params::hez::Parameters::InflationRate(
			dynamic_params::hez::InflationRate,
			Some(Perbill::from_percent(8)),
		))
	}
}

impl pezpallet_parameters::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type RuntimeParameters = RuntimeParameters;
	// The Treasurer, arriving from the People chain.
	//
	// This was `EconomicAdmin`, a referendum of HEZ holders, on the argument that those who bear
	// a decision decide it. That argument is right for fees and for the treasury's scale and
	// wrong for money creation, which is why central banks exist: holders voting on their own
	// dilution under-emit, and emission is what pays for the chain's security. Handing it to the
	// executive instead is the older failure -- a government that can print pays its bills by
	// printing.
	//
	// So it goes to an office that is neither: nominated by the President, confirmed by
	// Parliament, removable only by the court, and bounded on both sides -- `MAX_INFLATION_RATE`
	// here is the ceiling and only a runtime upgrade moves it, `MaxEmissionStep` on People is the
	// pace. The office check itself is on People, where the register lives, exactly as it is for
	// the finance minister's `spend_budget`.
	type AdminOrigin = pezframe_support::traits::AsEnsureOriginWithArg<EnsurePeople>;
	// Measured on the reference machine, through `EnsurePeople`'s People origin.
	type WeightInfo = weights::pezpallet_parameters::WeightInfo<Runtime>;
}

/// People, speaking over XCM -- `EnsureXcm<Equals<PeopleLocation>>` exactly, except for the
/// origin it hands a benchmark. The generic one answers `Here`, which this filter refuses, so
/// `pezpallet_parameters::set_parameter` could never be measured on this chain.
pub struct EnsurePeople;
impl pezframe_support::traits::EnsureOrigin<RuntimeOrigin> for EnsurePeople {
	type Success = xcm::latest::Location;

	fn try_origin(o: RuntimeOrigin) -> Result<Self::Success, RuntimeOrigin> {
		<EnsureXcm<Equals<PeopleLocation>> as pezframe_support::traits::EnsureOrigin<
			RuntimeOrigin,
		>>::try_origin(o)
	}

	#[cfg(feature = "runtime-benchmarks")]
	fn try_successful_origin() -> Result<RuntimeOrigin, ()> {
		Ok(pezpallet_xcm::Origin::Xcm(PeopleLocation::get()).into())
	}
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
			ProxyType::Assets,
			ProxyType::AssetOwner,
			ProxyType::AssetManager,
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
