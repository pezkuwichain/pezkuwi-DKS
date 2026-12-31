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

use super::{
	AccountId, AllPalletsWithSystem, Assets, Balance, Balances, BaseDeliveryFee, CollatorSelection,
	FeeAssetId, ForeignAssets, PezkuwiXcm, PoolAssets, Runtime, RuntimeCall, RuntimeEvent,
	RuntimeHoldReason, RuntimeOrigin, TeyrchainInfo, TeyrchainSystem, ToPezkuwichainXcmRouter,
	TransactionByteFee, Uniques, WeightToFee, XcmpQueue,
};
use pez_assets_common::{
	matching::{
		FromNetwork, IsForeignConcreteAsset, NonTeleportableAssetFromTrustedReserve,
		ParentLocation, TeleportableAssetWithTrustedReserve,
	},
	TrustBackedAssetsAsLocation,
};
use pezframe_support::{
	parameter_types,
	traits::{
		fungible::HoldConsideration,
		tokens::imbalance::{ResolveAssetTo, ResolveTo},
		ConstU32, Contains, Equals, Everything, LinearStoragePrice, PalletInfoAccess,
	},
	PalletId,
};
use pezframe_system::EnsureRoot;
use pezkuwi_runtime_common::xcm_sender::ExponentialPrice;
use pezkuwi_teyrchain_primitives::primitives::Sibling;
use pezkuwichain_runtime_constants::system_teyrchain::ASSET_HUB_ID;
use pezpallet_xcm::{AuthorizedAliasers, XcmPassthrough};
use pezsp_runtime::traits::{AccountIdConversion, TryConvertInto};
// Read from this chain's own ecosystem module. These were taken from `pezkuwichain::` — the two
// modules carry the same figures today, so nothing was misbehaving, but the whole reason the
// modules are separate is that either ecosystem may point at a different Ethereum, and this chain
// would have silently followed the mainnet's choice.
use testnet_teyrchains_constants::zagros::locations::PeopleLocation;
use testnet_teyrchains_constants::zagros::snowbridge::{
	EthereumNetwork, INBOUND_QUEUE_PALLET_INDEX_V1, INBOUND_QUEUE_PALLET_INDEX_V2,
};
use teyrchains_common::{
	xcm_config::{
		AllSiblingSystemTeyrchains, ConcreteAssetFromSystem, ParentRelayOrSiblingTeyrchains,
		RelayOrOtherSystemTeyrchains,
	},
	TREASURY_PALLET_ID,
};
use xcm::latest::{prelude::*, PEZKUWICHAIN_GENESIS_HASH, ZAGROS_GENESIS_HASH};
use xcm_builder::{
	unique_instances::UniqueInstancesAdapter, AccountId32Aliases, AliasChildLocation,
	AllowExplicitUnpaidExecutionFrom, AllowHrmpNotificationsFromRelayChain,
	AllowKnownQueryResponses, AllowSubscriptionsFrom, AllowTopLevelPaidExecutionFrom,
	DenyRecursively, DenyReserveTransferToRelayChain, DenyThenTry, DescribeAllTerminal,
	DescribeFamily, EnsureXcmOrigin, ExternalConsensusLocationsConverterFor,
	FrameTransactionalProcessor, FungibleAdapter, FungiblesAdapter, HashedDescription, IsConcrete,
	LocalMint, MatchInClassInstances, MatchedConvertedConcreteId, MintLocation,
	NetworkExportTableItem, NoChecking, ParentAsSuperuser, ParentIsPreset, RelayChainAsNative,
	SendXcmFeeToAccount, SiblingTeyrchainAsNative, SiblingTeyrchainConvertsVia,
	SignedAccountId32AsNative, SignedToAccountId32, SingleAssetExchangeAdapter,
	SovereignPaidRemoteExporter, SovereignSignedViaLocation, StartsWith,
	StartsWithExplicitGlobalConsensus, TakeWeightCredit, TrailingSetTopicAsId, UsingComponents,
	WeightInfoBounds, WithComputedOrigin, WithLatestLocationConverter, WithUniqueTopic,
	XcmFeeManagerFromComponents,
};
use xcm_executor::XcmExecutor;

parameter_types! {
	pub const RootLocation: Location = Location::here();
	pub const TokenLocation: Location = Location::parent();
	// The relay above this chain is Zagros. See the note in the Zagros relay's xcm_config.
	pub const RelayNetwork: NetworkId = NetworkId::ByGenesis(ZAGROS_GENESIS_HASH);
	pub const AssetHubParaId: crate::ParaId = crate::ParaId::new(ASSET_HUB_ID);
	pub RelayChainOrigin: RuntimeOrigin = pezcumulus_pezpallet_xcm::Origin::Relay.into();
	pub UniversalLocation: InteriorLocation =
		[GlobalConsensus(RelayNetwork::get()), Teyrchain(TeyrchainInfo::teyrchain_id().into())].into();
	pub UniversalLocationNetworkId: NetworkId = UniversalLocation::get().global_consensus().unwrap();
	pub TrustBackedAssetsPalletLocation: Location =
		PalletInstance(TrustBackedAssetsPalletIndex::get()).into();
	pub TrustBackedAssetsPalletIndex: u8 = <Assets as PalletInfoAccess>::index() as u8;
	pub TrustBackedAssetsPalletLocationV3: xcm::v3::Location =
		xcm::v3::Junction::PalletInstance(<Assets as PalletInfoAccess>::index() as u8).into();
	pub PoolAssetsPalletLocationV3: xcm::v3::Location =
		xcm::v3::Junction::PalletInstance(<PoolAssets as PalletInfoAccess>::index() as u8).into();
	pub ForeignAssetsPalletLocation: Location =
		PalletInstance(<ForeignAssets as PalletInfoAccess>::index() as u8).into();
	pub PoolAssetsPalletLocation: Location =
		PalletInstance(<PoolAssets as PalletInfoAccess>::index() as u8).into();
	pub UniquesPalletLocation: Location =
		PalletInstance(<Uniques as PalletInfoAccess>::index() as u8).into();
	pub CheckingAccount: AccountId = PezkuwiXcm::check_account();
	/// Asset Hub has mint authority since the Asset Hub migration, so teleported
	/// funds are burned from and minted into the checking account and stay
	/// accounted for.
	///
	/// The mainnet Asset Hub currently sets this to `None`, which lets teleports
	/// work without a pre-seeded checking account at the cost of that accounting.
	/// Mirroring the runtimes carried that choice here and took the accounting with
	/// it. Zagros keeps it on: this is the behaviour we want on the mainnet too, and
	/// enabling it there needs the checking account seeded first — which is exactly
	/// the kind of step a testnet exists to rehearse.
	pub TeleportTracking: Option<(AccountId, MintLocation)> = Some((CheckingAccount::get(), MintLocation::Local));
	pub const GovernanceLocation: Location = Location::parent();
	pub StakingPot: AccountId = CollatorSelection::account_id();
	pub TreasuryAccount: AccountId = TREASURY_PALLET_ID.into_account_truncating();
	/// The two salary pallets on the Collectives chain. Each pays from an account held here --
	/// the Secretary in USDT, the Ambassador programme in the native token -- and so dispatches
	/// unpaid XCM to this chain to settle each payout. Without these entries the barrier rejects
	/// every payout before the message is read: both collectives were once fully configured,
	/// ranks, budget and paymaster, and unable to pay anyone.
	///
	/// These entries are local to this runtime rather than mirrored from the mainnet Asset Hub:
	/// that ecosystem runs no Collectives chain, so it has nothing to admit.
	pub SecretarySalaryLocation: Location =
		(Parent, Teyrchain(COLLECTIVES_PARA_ID), PalletInstance(SECRETARY_SALARY_PALLET_INDEX)).into();
	pub AmbassadorSalaryLocation: Location =
		(Parent, Teyrchain(COLLECTIVES_PARA_ID), PalletInstance(AMBASSADOR_SALARY_PALLET_INDEX)).into();
}

/// Para id of the Collectives chain in this ecosystem, and the indices of the pallets there that
/// settle their spends on this chain.
const COLLECTIVES_PARA_ID: u32 = 1001;
const AMBASSADOR_SALARY_PALLET_INDEX: u8 = 74;
const SECRETARY_SALARY_PALLET_INDEX: u8 = 91;

/// Type for specifying how a `Location` can be converted into an `AccountId`. This is used
/// when determining ownership of accounts for asset transacting and when attempting to use XCM
/// `Transact` in order to determine the dispatch Origin.
pub type LocationToAccountId = (
	// The parent (Relay-chain) origin converts to the parent `AccountId`.
	ParentIsPreset<AccountId>,
	// Sibling teyrchain origins convert to AccountId via the `ParaId::into`.
	SiblingTeyrchainConvertsVia<Sibling, AccountId>,
	// Straight up local `AccountId32` origins just alias directly to `AccountId`.
	AccountId32Aliases<RelayNetwork, AccountId>,
	// Foreign locations alias into accounts according to a hash of their standard description.
	HashedDescription<AccountId, DescribeFamily<DescribeAllTerminal>>,
	// Different global consensus locations sovereign accounts.
	ExternalConsensusLocationsConverterFor<UniversalLocation, AccountId>,
);

/// Means for transacting the native currency on this chain.
pub type FungibleTransactor = FungibleAdapter<
	// Use this currency:
	Balances,
	// Use this currency when it is a fungible asset matching the given location or name:
	IsConcrete<TokenLocation>,
	// Convert an XCM Location into a local account id:
	LocationToAccountId,
	// Our chain's account ID type (we can't get away without mentioning it explicitly):
	AccountId,
	// Teleports tracking — Asset Hub is the canonical minter post-migration.
	TeleportTracking,
>;

/// `AssetId`/`Balance` converter for `TrustBackedAssets`.
pub type TrustBackedAssetsConvertedConcreteId =
	pez_assets_common::TrustBackedAssetsConvertedConcreteId<
		TrustBackedAssetsPalletLocation,
		Balance,
	>;

/// Means for transacting assets besides the native currency on this chain.
pub type FungiblesTransactor = FungiblesAdapter<
	// Use this fungibles implementation:
	Assets,
	// Use this currency when it is a fungible asset matching the given location or name:
	TrustBackedAssetsConvertedConcreteId,
	// Convert an XCM Location into a local account id:
	LocationToAccountId,
	// Our chain's account ID type (we can't get away without mentioning it explicitly):
	AccountId,
	// We only want to allow teleports of known assets. We use non-zero issuance as an indication
	// that this asset is known.
	LocalMint<teyrchains_common::impls::NonZeroIssuance<AccountId, Assets>>,
	// The account to use for tracking teleports.
	CheckingAccount,
>;

/// Matcher for converting `ClassId`/`InstanceId` into a uniques asset.
pub type UniquesConvertedConcreteId =
	pez_assets_common::UniquesConvertedConcreteId<UniquesPalletLocation>;

/// Means for transacting unique assets.
pub type UniquesTransactor = UniqueInstancesAdapter<
	AccountId,
	LocationToAccountId,
	MatchInClassInstances<UniquesConvertedConcreteId>,
	pezpallet_uniques::asset_ops::Item<Uniques>,
>;

/// `AssetId`/`Balance` converter for `ForeignAssets`.
pub type ForeignAssetsConvertedConcreteId = pez_assets_common::ForeignAssetsConvertedConcreteId<
	(
		// Ignore `TrustBackedAssets` explicitly
		StartsWith<TrustBackedAssetsPalletLocation>,
		// Ignore assets that start explicitly with our `GlobalConsensus(NetworkId)`, means:
		// - foreign assets from our consensus should be: `Location {parents: 1, X*(Teyrchain(xyz),
		//   ..)}`
		// - foreign assets outside our consensus with the same `GlobalConsensus(NetworkId)` won't
		//   be accepted here
		StartsWithExplicitGlobalConsensus<UniversalLocationNetworkId>,
	),
	Balance,
	xcm::v5::Location,
>;

/// Means for transacting foreign assets from different global consensus.
pub type ForeignFungiblesTransactor = FungiblesAdapter<
	// Use this fungibles implementation:
	ForeignAssets,
	// Use this currency when it is a fungible asset matching the given location or name:
	ForeignAssetsConvertedConcreteId,
	// Convert an XCM Location into a local account id:
	LocationToAccountId,
	// Our chain's account ID type (we can't get away without mentioning it explicitly):
	AccountId,
	// We don't need to check teleports here.
	NoChecking,
	// The account to use for tracking teleports.
	CheckingAccount,
>;

/// `AssetId`/`Balance` converter for `PoolAssets`.
pub type PoolAssetsConvertedConcreteId =
	pez_assets_common::PoolAssetsConvertedConcreteId<PoolAssetsPalletLocation, Balance>;

/// Means for transacting asset conversion pool assets on this chain.
pub type PoolFungiblesTransactor = FungiblesAdapter<
	// Use this fungibles implementation:
	PoolAssets,
	// Use this currency when it is a fungible asset matching the given location or name:
	PoolAssetsConvertedConcreteId,
	// Convert an XCM Location into a local account id:
	LocationToAccountId,
	// Our chain's account ID type (we can't get away without mentioning it explicitly):
	AccountId,
	// We only want to allow teleports of known assets. We use non-zero issuance as an indication
	// that this asset is known.
	LocalMint<teyrchains_common::impls::NonZeroIssuance<AccountId, PoolAssets>>,
	// The account to use for tracking teleports.
	CheckingAccount,
>;

// `pezpallet-revive` (index 66) holds ERC20 balances inside contracts. Without a transactor for
// them, XCM could not move those assets at all: the pallet would be on the chain and its tokens
// stranded there. The mainnet Asset Hub carries the same transactor; this chain exercised the
// path first.
parameter_types! {
	/// Taken from the real gas and deposits of a standard ERC20 transfer call.
	pub const ERC20TransferGasLimit: Weight = Weight::from_parts(500_000_000_000, 10 * 1024 * 1024);
	pub const ERC20TransferStorageDepositLimit: Balance = 10_200_000_000;
	pub ERC20TransfersCheckingAccount: AccountId = PalletId(*b"py/revch").into_account_truncating();
}

/// Transactor for ERC20 tokens.
pub type ERC20Transactor = pez_assets_common::ERC20Transactor<
	// We need this for accessing pezpallet-revive.
	Runtime,
	// The matcher for smart contracts.
	pez_assets_common::ERC20Matcher,
	// How to convert from a location to an account id.
	LocationToAccountId,
	// The maximum gas that can be used by a standard ERC20 transfer.
	ERC20TransferGasLimit,
	// The maximum storage deposit that can be used by a standard ERC20 transfer.
	ERC20TransferStorageDepositLimit,
	// We're generic over this so we can't escape specifying it.
	AccountId,
	// Checking account for ERC20 transfers.
	ERC20TransfersCheckingAccount,
>;

/// Means for transacting assets on this chain.
pub type AssetTransactors = (
	FungibleTransactor,
	FungiblesTransactor,
	ForeignFungiblesTransactor,
	PoolFungiblesTransactor,
	UniquesTransactor,
	ERC20Transactor,
);

/// This is the type we use to convert an (incoming) XCM origin into a local `Origin` instance,
/// ready for dispatching a transaction with Xcm's `Transact`. There is an `OriginKind` which can
/// biases the kind of local `Origin` it will become.
pub type XcmOriginToTransactDispatchOrigin = (
	// Sovereign account converter; this attempts to derive an `AccountId` from the origin location
	// using `LocationToAccountId` and then turn that into the usual `Signed` origin. Useful for
	// foreign chains who want to have a local sovereign account on this chain which they control.
	SovereignSignedViaLocation<LocationToAccountId, RuntimeOrigin>,
	// Native converter for Relay-chain (Parent) location; will convert to a `Relay` origin when
	// recognised.
	RelayChainAsNative<RelayChainOrigin, RuntimeOrigin>,
	// Native converter for sibling Teyrchains; will convert to a `SiblingPara` origin when
	// recognised.
	SiblingTeyrchainAsNative<pezcumulus_pezpallet_xcm::Origin, RuntimeOrigin>,
	// Superuser converter for the Relay-chain (Parent) location. This will allow it to issue a
	// transaction from the Root origin.
	ParentAsSuperuser<RuntimeOrigin>,
	// Native signed account converter; this just converts an `AccountId32` origin into a normal
	// `RuntimeOrigin::Signed` origin of the same 32-byte value.
	SignedAccountId32AsNative<RelayNetwork, RuntimeOrigin>,
	// Xcm origins can be represented natively under the Xcm pezpallet's Xcm origin.
	XcmPassthrough<RuntimeOrigin>,
);

parameter_types! {
	pub const MaxInstructions: u32 = 100;
	pub const MaxAssetsIntoHolding: u32 = 64;
}

pub struct ParentOrParentsPlurality;
impl Contains<Location> for ParentOrParentsPlurality {
	fn contains(location: &Location) -> bool {
		matches!(location.unpack(), (1, []) | (1, [Plurality { .. }]))
	}
}

/// The relay may not speak here as one of its teyrchains.
///
/// People's money paths on this chain -- the treasury's activation and spends, the airdrop and
/// presale pots, the committee -- accept `EnsureXcm<Equals<PeopleLocation>>` and deliberately
/// not Root. But the relay is the parent, and from the parent `DescendOrigin(Teyrchain(People))`
/// computes exactly People's location, `ExecuteWithOrigin` with that descendant does the same
/// for a nested message, and `AliasChildLocation` lets the parent alias into it too. So the relay's governance, or its sudo, could have spent from the incentive pot as
/// People with one message and no code upgrade -- the one route the treasury's rule is meant
/// to leave (L-7, 2026-10-21). A teyrchain speaks for itself, over its own channel; nothing the
/// relay legitimately sends here descends or aliases into one. Applied recursively, so a nested
/// `ExecuteWithOrigin` or appendix cannot carry it either.
pub struct TheRelayCannotSpeakAsATeyrchain;
impl xcm_executor::traits::DenyExecution for TheRelayCannotSpeakAsATeyrchain {
	fn deny_execution<RuntimeCall>(
		origin: &Location,
		message: &mut [Instruction<RuntimeCall>],
		_max_weight: Weight,
		_properties: &mut xcm_executor::traits::Properties,
	) -> Result<(), pezframe_support::traits::ProcessMessageError> {
		use xcm_builder::{CreateMatcher, MatchXcm};
		if !matches!(origin, Location { parents: 1, interior: Here }) {
			return Ok(());
		}
		let becomes_a_teyrchain =
			|junctions: &Junctions| matches!(junctions.first(), Some(Teyrchain(_)));
		message.matcher().match_next_inst_while(
			|_| true,
			|inst| match inst {
				DescendOrigin(junctions) if becomes_a_teyrchain(junctions) => {
					Err(pezframe_support::traits::ProcessMessageError::Unsupported)
				},
				AliasOrigin(Location { parents: 1, interior }) if becomes_a_teyrchain(interior) => {
					Err(pezframe_support::traits::ProcessMessageError::Unsupported)
				},
				// The third way to change the origin: run a nested message as a descendant.
				ExecuteWithOrigin { descendant_origin: Some(junctions), .. }
					if becomes_a_teyrchain(junctions) =>
				{
					Err(pezframe_support::traits::ProcessMessageError::Unsupported)
				},
				_ => Ok(core::ops::ControlFlow::Continue(())),
			},
		)?;
		Ok(())
	}
}

pub type Barrier = TrailingSetTopicAsId<
	DenyThenTry<
		DenyRecursively<(DenyReserveTransferToRelayChain, TheRelayCannotSpeakAsATeyrchain)>,
		(
			TakeWeightCredit,
			// Expected responses are OK.
			AllowKnownQueryResponses<PezkuwiXcm>,
			// Allow XCMs with some computed origins to pass through.
			WithComputedOrigin<
				(
					// If the message is one that immediately attempts to pay for execution, then
					// allow it.
					AllowTopLevelPaidExecutionFrom<Everything>,
					// Parent, its pluralities (i.e. governance bodies), relay treasury pezpallet
					// and BridgeHub get free execution.
					AllowExplicitUnpaidExecutionFrom<(
						ParentOrParentsPlurality,
						// The relay's treasury used to be waived here because it paid over XCM. It is retired:
						// the treasury is on the Asset Hub now and pays from its own account, so no treasury
						// sends messages to this chain. Should that ever change back to `PayOverXcm`, the
						// sending body has to be waived again or every payment is charged a fee it cannot pay
						// and is dropped without an error.
						Equals<SecretarySalaryLocation>,
						Equals<AmbassadorSalaryLocation>,
						// The register decides and the treasury pays, so the chain holding the
						// register has to be able to reach the one holding the money.
						// `WaivedLocations` already charges it nothing; without this the
						// barrier turns the message away before the fee policy is consulted.
						Equals<PeopleLocation>,
						Equals<bridging::SiblingBridgeHub>,
					)>,
					// Subscriptions for version tracking are OK.
					AllowSubscriptionsFrom<ParentRelayOrSiblingTeyrchains>,
					// HRMP notifications from the relay chain are OK.
					AllowHrmpNotificationsFromRelayChain,
				),
				UniversalLocation,
				ConstU32<8>,
			>,
		),
	>,
>;

/// Locations that will not be charged fees in the executor,
/// either execution or delivery.
/// We only waive fees for system functions, which these locations represent.
pub type WaivedLocations = (
	Equals<RootLocation>,
	RelayOrOtherSystemTeyrchains<AllSiblingSystemTeyrchains, Runtime>,
	// The relay's treasury used to be waived here because it paid over XCM. It is retired:
	// the treasury is on the Asset Hub now and pays from its own account, so no treasury
	// sends messages to this chain. Should that ever change back to `PayOverXcm`, the
	// sending body has to be waived again or every payment is charged a fee it cannot pay
	// and is dropped without an error.
	// The Collectives chain's spending pallets. `RelayOrOtherSystemTeyrchains` admits the
	// Collectives chain itself but not a pallet within it, and these payouts carry an
	// appendix that reports the outcome home under `SetFeesMode { jit_withdraw }` — so without
	// this the delivery fee is charged to the paying pallet's sovereign account here, which holds
	// no native balance, and the payout fails with `FundsUnavailable`. Making each collective
	// keep a balance on this chain just to acknowledge its own spends would be the wrong fix.
	Equals<SecretarySalaryLocation>,
	Equals<AmbassadorSalaryLocation>,
);

// Asset Hub trusts only particular, pre-configured bridged locations from a different consensus
// as reserve locations (we trust the Bridge Hub to relay the message that a reserve is being
// held). On Pezkuwichain Asset Hub, we allow Zagros Asset Hub to act as reserve for any asset
// native to the Zagros ecosystem. We also allow Ethereum contracts to act as reserves for the
// foreign assets identified by the same respective contracts locations.
pub type TrustedReserves = (
	bridging::to_pezkuwichain::PezkuwichainOrEthereumAssetFromAssetHubPezkuwichain,
	bridging::to_ethereum::EthereumAssetFromEthereum,
	IsForeignConcreteAsset<
		NonTeleportableAssetFromTrustedReserve<AssetHubParaId, crate::ForeignAssets>,
	>,
);

/// Cases where a remote origin is accepted as trusted Teleporter for a given asset:
///
/// - HEZ with the parent Relay Chain and sibling system teyrchains; and
/// - Sibling teyrchains' assets from where they originate (as `ForeignCreators`).
pub type TrustedTeleporters = (
	ConcreteAssetFromSystem<TokenLocation>,
	IsForeignConcreteAsset<
		TeleportableAssetWithTrustedReserve<AssetHubParaId, crate::ForeignAssets>,
	>,
);

/// Defines origin aliasing rules for this chain.
///
/// - Allow any origin to alias into a child sub-location (equivalent to DescendOrigin),
/// - Allow origins explicitly authorized by the alias target location.
pub type TrustedAliasers = (AliasChildLocation, AuthorizedAliasers<Runtime>);

/// Asset converter for pool assets.
/// Used to convert one asset to another, when there is a pool available between the two.
/// This type thus allows paying fees with any asset as long as there is a pool between said
/// asset and the asset required for fee payment.
pub type PoolAssetsExchanger = SingleAssetExchangeAdapter<
	crate::AssetConversion,
	crate::NativeAndNonPoolAssets,
	(
		TrustBackedAssetsAsLocation<TrustBackedAssetsPalletLocation, Balance, xcm::v5::Location>,
		ForeignAssetsConvertedConcreteId,
		// `ForeignAssetsConvertedConcreteId` excludes the relay token, so we add it back here.
		MatchedConvertedConcreteId<
			xcm::v5::Location,
			Balance,
			Equals<ParentLocation>,
			WithLatestLocationConverter<xcm::v5::Location>,
			TryConvertInto,
		>,
	),
	AccountId,
>;

pub struct XcmConfig;
/// What XCM `Transact` may dispatch here, whatever origin it arrives with.
///
/// PEZ has a fixed supply of five billion and a halving schedule; nothing mints it and nothing
/// burns it. That is a property of the design, and until now it was only a property of nobody
/// having tried: PEZ is asset {pez}, `Assets`' `ForceOrigin` is `EnsureRoot`, and Root arrives
/// here from the relay through `ParentAsSuperuser`. So the relay's sudo key could reassign the
/// asset's issuer with `force_asset_status` and mint without limit, or call `start_destroy` and
/// take the whole supply out. Neither is a hole in sudo -- sudo is meant to be absolute during
/// the founding period -- it is a hole in the token, and Serok's rule is explicit that no
/// force-mint of PEZ exists even with sudo.
///
/// This is the door that can actually be shut. `pallet_sudo` dispatches with
/// `dispatch_bypass_filter` and so ignores `BaseCallFilter` by construction; a call arriving
/// over XCM does not, and every route from the relay to this chain's Root is an XCM `Transact`.
///
/// Wrapped HEZ stands behind the same door. One wHEZ is one HEZ held by the token wrapper,
/// which mints and burns it against what it holds; an issuer named from abroad would mint
/// wHEZ with nothing behind it.
///
/// The filter names the asset rather than the call, so ordinary asset administration keeps
/// working for every other asset on the hub.
pub struct NoTouchingPez;
impl Contains<RuntimeCall> for NoTouchingPez {
	fn contains(call: &RuntimeCall) -> bool {
		let pez = crate::PezAssetId::get();
		let whez = crate::WrappedAssetId::get();
		match call {
			RuntimeCall::Assets(inner) => !matches!(
				inner,
				pezpallet_assets::Call::force_asset_status { id, .. }
					| pezpallet_assets::Call::start_destroy { id }
					| pezpallet_assets::Call::mint { id, .. }
					| pezpallet_assets::Call::burn { id, .. }
					| pezpallet_assets::Call::force_create { id, .. }
				if id.0 == pez || id.0 == whez
			),
			_ => ReachableFromAbroad::contains(call),
		}
	}
}

/// What another chain may dispatch here with `Transact`, besides administering assets other
/// than PEZ: an allowlist (audit 2026-12-17, WIRING-2).
///
/// The executor shows `SafeCallFilter` only the outermost call, and Root dispatches what a
/// wrapper carries past every filter. When this was a list of five PEZ calls to refuse,
/// `Utility::batch_all([Assets::force_asset_status(pez, ..)])` from the relay made anyone
/// PEZ's issuer, `Utility::dispatch_as` minted as the issuer or moved PEZ out of the
/// treasury's keyless pots, and `Balances::force_transfer` emptied the airdrop and presale
/// pots that "only People can spend, neither can Root". People closed the same door the same
/// way (`TheRegisterIsNotWritableFromAbroad`). So this names the paths another chain's code
/// builds and the jobs the relay's governance has here, and refuses the rest: no wrappers, no
/// scheduler, no balance forcing, and raw storage only under the keys of the tunable constants
/// (`governed_storage_keys`).
pub struct ReachableFromAbroad;

/// The storage-backed constants the relay's governance tunes with `System::set_storage`, as it
/// does on every Asset Hub: the bridge fees and the election's phase lengths. Nothing else may be
/// written raw from abroad -- a raw write is a write of anything, PEZ balances included.
pub fn governed_storage_keys() -> [[u8; 16]; 8] {
	[
		bridging::XcmBridgeHubRouterBaseFee::key(),
		bridging::XcmBridgeHubRouterByteFee::key(),
		bridging::to_ethereum::BridgeHubEthereumBaseFee::key(),
		crate::staking::SignedPhase::key(),
		crate::staking::UnsignedPhase::key(),
		crate::staking::SignedValidationPhase::key(),
		crate::staking::StalledRoundTimeout::key(),
		crate::staking::MinerPages::key(),
	]
}

impl Contains<RuntimeCall> for ReachableFromAbroad {
	fn contains(call: &RuntimeCall) -> bool {
		if let RuntimeCall::System(pezframe_system::Call::set_storage { items }) = call {
			let governed = governed_storage_keys();
			return !items.is_empty()
				&& items.iter().all(|(key, _)| governed.iter().any(|k| &k[..] == &key[..]));
		}
		matches!(
			call,
			// The relay's session and offence reports. Root-only, which here is the relay.
			RuntimeCall::StakingRcClient(
				pezpallet_staking_async_rc_client::Call::relay_session_report { .. }
					| pezpallet_staking_async_rc_client::Call::relay_new_offence_paged { .. }
			)
			// From People, each checking that origin when it dispatches: the committee, the
			// treasury's distribution and spends, the two pots' spends, the emission parameter.
			| RuntimeCall::Komite(pezpallet_komite::Call::set_committee { .. })
			| RuntimeCall::PezTreasury(
				pezpallet_pez_treasury::Call::activate_distribution { .. }
					| pezpallet_pez_treasury::Call::spend_from_government_pot { .. }
					| pezpallet_pez_treasury::Call::pay_from_incentive_pot { .. }
			)
			| RuntimeCall::AirdropPot(pezpallet_treasury::Call::spend { .. })
			| RuntimeCall::PresalePot(pezpallet_treasury::Call::spend { .. })
			| RuntimeCall::Parameters(..)
			// The bridge hub reporting congestion on the bridge.
			| RuntimeCall::ToPezkuwichainXcmRouter(
				pezpallet_xcm_bridge_hub_router::Call::report_bridge_status { .. }
			)
			// Foreign assets are created and run by the chains they come from.
			| RuntimeCall::ForeignAssets(..)
			// The relay's governance: this chain's code (public before it lands), the transport,
			// the block producers, staking and its election (Root-only since F1), the treasury.
			| RuntimeCall::System(pezframe_system::Call::authorize_upgrade { .. })
			| RuntimeCall::PezkuwiXcm(
				pezpallet_xcm::Call::force_xcm_version { .. }
					| pezpallet_xcm::Call::force_default_xcm_version { .. }
					| pezpallet_xcm::Call::force_subscribe_version_notify { .. }
					| pezpallet_xcm::Call::force_unsubscribe_version_notify { .. }
					| pezpallet_xcm::Call::force_suspension { .. }
			)
			| RuntimeCall::XcmpQueue(..)
			| RuntimeCall::CollatorSelection(
				pezpallet_collator_selection::Call::set_invulnerables { .. }
					| pezpallet_collator_selection::Call::add_invulnerable { .. }
					| pezpallet_collator_selection::Call::remove_invulnerable { .. }
					| pezpallet_collator_selection::Call::set_desired_candidates { .. }
					| pezpallet_collator_selection::Call::set_candidacy_bond { .. }
			)
			| RuntimeCall::Staking(..)
			| RuntimeCall::MultiBlockElection(..)
			| RuntimeCall::Treasury(..)
		)
	}
}

impl xcm_executor::Config for XcmConfig {
	type RuntimeCall = RuntimeCall;
	type XcmSender = XcmRouter;
	type XcmEventEmitter = PezkuwiXcm;
	type AssetTransactor = AssetTransactors;
	type OriginConverter = XcmOriginToTransactDispatchOrigin;
	type IsReserve = TrustedReserves;
	type IsTeleporter = TrustedTeleporters;
	type UniversalLocation = UniversalLocation;
	type Barrier = Barrier;
	type Weigher = WeightInfoBounds<
		crate::weights::xcm::AssetHubPezkuwichainXcmWeight<RuntimeCall>,
		RuntimeCall,
		MaxInstructions,
	>;
	type Trader = (
		UsingComponents<
			WeightToFee,
			TokenLocation,
			AccountId,
			Balances,
			ResolveTo<StakingPot, Balances>,
		>,
		pezcumulus_primitives_utility::SwapFirstAssetTrader<
			TokenLocation,
			crate::AssetConversion,
			WeightToFee,
			crate::NativeAndNonPoolAssets,
			(
				TrustBackedAssetsAsLocation<
					TrustBackedAssetsPalletLocation,
					Balance,
					xcm::v5::Location,
				>,
				ForeignAssetsConvertedConcreteId,
			),
			ResolveAssetTo<StakingPot, crate::NativeAndNonPoolAssets>,
			AccountId,
		>,
	);
	type ResponseHandler = PezkuwiXcm;
	type AssetTrap = PezkuwiXcm;
	type SubscriptionService = PezkuwiXcm;
	type PalletInstancesInfo = AllPalletsWithSystem;
	type MaxAssetsIntoHolding = MaxAssetsIntoHolding;
	type AssetLocker = ();
	type AssetExchanger = PoolAssetsExchanger;
	type FeeManager = XcmFeeManagerFromComponents<
		WaivedLocations,
		SendXcmFeeToAccount<Self::AssetTransactor, TreasuryAccount>,
	>;
	type MessageExporter = ();
	type UniversalAliases =
		(bridging::to_pezkuwichain::UniversalAliases, bridging::to_ethereum::UniversalAliases);
	type CallDispatcher = RuntimeCall;
	type SafeCallFilter = NoTouchingPez;
	// We allow any origin to alias into a child sub-location (equivalent to DescendOrigin).
	type Aliasers = TrustedAliasers;
	type TransactionalProcessor = FrameTransactionalProcessor;
	type HrmpNewChannelOpenRequestHandler = ();
	type HrmpChannelAcceptedHandler = ();
	type HrmpChannelClosingHandler = ();
	type XcmRecorder = PezkuwiXcm;
}

/// Converts a local signed origin into an XCM location. Forms the basis for local origins
/// sending/executing XCMs.
pub type LocalOriginToLocation = SignedToAccountId32<RuntimeOrigin, AccountId, RelayNetwork>;

pub type PriceForParentDelivery =
	ExponentialPrice<FeeAssetId, BaseDeliveryFee, TransactionByteFee, TeyrchainSystem>;

/// For routing XCM messages which do not cross local consensus boundary.
type LocalXcmRouter = (
	// Two routers - use UMP to communicate with the relay chain:
	pezcumulus_primitives_utility::ParentAsUmp<TeyrchainSystem, PezkuwiXcm, PriceForParentDelivery>,
	// ..and XCMP to communicate with the sibling chains.
	XcmpQueue,
);

/// The means for routing XCM messages which are not for local execution into the right message
/// queues.
pub type XcmRouter = WithUniqueTopic<(
	LocalXcmRouter,
	// Router which wraps and sends xcm to BridgeHub to be delivered to the Zagros
	// GlobalConsensus
	ToPezkuwichainXcmRouter,
	// Router which wraps and sends xcm to BridgeHub to be delivered to the Ethereum
	// GlobalConsensus
	SovereignPaidRemoteExporter<bridging::EthereumNetworkExportTable, XcmpQueue, UniversalLocation>,
)>;

parameter_types! {
	pub const DepositPerItem: Balance = crate::deposit(1, 0);
	pub const DepositPerByte: Balance = crate::deposit(0, 1);
	pub const AuthorizeAliasHoldReason: RuntimeHoldReason = RuntimeHoldReason::PezkuwiXcm(pezpallet_xcm::HoldReason::AuthorizeAlias);
}

impl pezpallet_xcm::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	// We want to disallow users sending (arbitrary) XCMs from this chain.
	type SendXcmOrigin = EnsureXcmOrigin<RuntimeOrigin, ()>;
	type XcmRouter = XcmRouter;
	// We support local origins dispatching XCM executions.
	type ExecuteXcmOrigin = EnsureXcmOrigin<RuntimeOrigin, LocalOriginToLocation>;
	type XcmExecuteFilter = Everything;
	type XcmExecutor = XcmExecutor<XcmConfig>;
	type XcmTeleportFilter = Everything;
	type XcmReserveTransferFilter = Everything;
	type Weigher = WeightInfoBounds<
		crate::weights::xcm::AssetHubPezkuwichainXcmWeight<RuntimeCall>,
		RuntimeCall,
		MaxInstructions,
	>;
	type UniversalLocation = UniversalLocation;
	type RuntimeOrigin = RuntimeOrigin;
	type RuntimeCall = RuntimeCall;
	const VERSION_DISCOVERY_QUEUE_SIZE: u32 = 100;
	type AdvertisedXcmVersion = pezpallet_xcm::CurrentXcmVersion;
	type Currency = Balances;
	type CurrencyMatcher = ();
	type TrustedLockers = ();
	type SovereignAccountOf = LocationToAccountId;
	type MaxLockers = ConstU32<8>;
	type WeightInfo = crate::weights::pezpallet_xcm::WeightInfo<Runtime>;
	type AdminOrigin = EnsureRoot<AccountId>;
	type MaxRemoteLockConsumers = ConstU32<0>;
	type RemoteLockConsumerIdentifier = ();
	// xcm_executor::Config::Aliasers also uses pezpallet_xcm::AuthorizedAliasers.
	type AuthorizedAliasConsideration = HoldConsideration<
		AccountId,
		Balances,
		AuthorizeAliasHoldReason,
		LinearStoragePrice<DepositPerItem, DepositPerByte, Balance>,
	>;
}

impl pezcumulus_pezpallet_xcm::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	type XcmExecutor = XcmExecutor<XcmConfig>;
}

/// All configuration related to bridging
pub mod bridging {
	use super::*;
	use alloc::collections::btree_set::BTreeSet;
	use pez_assets_common::matching;

	// common/shared parameters
	parameter_types! {
		/// Base price of every byte of the Pezkuwichain -> Zagros message. Can be adjusted via
		/// governance `set_storage` call.
		///
		/// Default value is our estimation of the:
		///
		/// 1) an approximate cost of XCM execution (`ExportMessage` and surroundings) at Pezkuwichain bridge hub;
		///
		/// 2) the approximate cost of Pezkuwichain -> Zagros message delivery transaction on Zagros Bridge Hub,
		///    converted into HEZ using 1:1 conversion rate;
		///
		/// 3) the approximate cost of Pezkuwichain -> Zagros message confirmation transaction on Pezkuwichain Bridge Hub.
		pub storage XcmBridgeHubRouterBaseFee: Balance =
			pezbp_bridge_hub_pezkuwichain::BridgeHubPezkuwichainBaseXcmFeeInRocs::get()
				.saturating_add(pezbp_bridge_hub_zagros::BridgeHubZagrosBaseDeliveryFeeInWnds::get())
				.saturating_add(pezbp_bridge_hub_pezkuwichain::BridgeHubPezkuwichainBaseConfirmationFeeInRocs::get());
		/// Price of every byte of the Pezkuwichain -> Zagros message. Can be adjusted via
		/// governance `set_storage` call.
		pub storage XcmBridgeHubRouterByteFee: Balance = TransactionByteFee::get();

		pub SiblingBridgeHubParaId: u32 = pezbp_bridge_hub_pezkuwichain::BRIDGE_HUB_PEZKUWICHAIN_TEYRCHAIN_ID;
		pub SiblingBridgeHub: Location = Location::new(1, [Teyrchain(SiblingBridgeHubParaId::get())]);
		/// Router expects payment with this `AssetId`.
		/// (`AssetId` has to be aligned with `BridgeTable`)
		pub XcmBridgeHubRouterFeeAssetId: AssetId = TokenLocation::get().into();

		pub BridgeTable: alloc::vec::Vec<NetworkExportTableItem> =
			alloc::vec::Vec::new().into_iter()
			.chain(to_pezkuwichain::BridgeTable::get())
			.collect();

		pub EthereumBridgeTable: alloc::vec::Vec<NetworkExportTableItem> =
			alloc::vec::Vec::new().into_iter()
			.chain(to_ethereum::BridgeTable::get())
			.collect();
	}

	pub type NetworkExportTable = xcm_builder::NetworkExportTable<BridgeTable>;

	pub type EthereumNetworkExportTable = xcm_builder::NetworkExportTable<EthereumBridgeTable>;

	pub mod to_pezkuwichain {
		use super::*;

		parameter_types! {
			pub SiblingBridgeHubWithBridgeHubPezkuwichainInstance: Location = Location::new(
				1,
				[
					Teyrchain(SiblingBridgeHubParaId::get()),
					PalletInstance(pezbp_bridge_hub_zagros::WITH_BRIDGE_ZAGROS_TO_PEZKUWICHAIN_MESSAGES_PALLET_INDEX)
				]
			);

			pub const PezkuwichainNetwork: NetworkId = NetworkId::ByGenesis(PEZKUWICHAIN_GENESIS_HASH);
			pub const EthereumNetwork: NetworkId = NetworkId::Ethereum { chain_id: 11155111 };
			pub PezkuwichainEcosystem: Location = Location::new(2, [GlobalConsensus(PezkuwichainNetwork::get())]);
			pub EthereumEcosystem: Location = Location::new(2, [GlobalConsensus(EthereumNetwork::get())]);
			pub PezkuwichainLocation: Location = Location::new(2, [GlobalConsensus(PezkuwichainNetwork::get())]);
			pub AssetHubPezkuwichain: Location = Location::new(2, [
				GlobalConsensus(PezkuwichainNetwork::get()),
				Teyrchain(pezbp_asset_hub_pezkuwichain::ASSET_HUB_PEZKUWICHAIN_TEYRCHAIN_ID)
			]);

			/// Set up exporters configuration.
			/// `Option<Asset>` represents static "base fee" which is used for total delivery fee calculation.
			pub BridgeTable: alloc::vec::Vec<NetworkExportTableItem> = alloc::vec![
				NetworkExportTableItem::new(
					PezkuwichainNetwork::get(),
					Some(alloc::vec![
						AssetHubPezkuwichain::get().interior.split_global().expect("invalid configuration for AssetHubPezkuwichain").1,
					]),
					SiblingBridgeHub::get(),
					// base delivery fee to local `BridgeHub`
					Some((
						XcmBridgeHubRouterFeeAssetId::get(),
						XcmBridgeHubRouterBaseFee::get(),
					).into())
				)
			];

			/// Universal aliases
			pub UniversalAliases: BTreeSet<(Location, Junction)> = BTreeSet::from_iter(
				alloc::vec![
					(SiblingBridgeHubWithBridgeHubPezkuwichainInstance::get(), GlobalConsensus(PezkuwichainNetwork::get()))
				]
			);
		}

		impl Contains<(Location, Junction)> for UniversalAliases {
			fn contains(alias: &(Location, Junction)) -> bool {
				UniversalAliases::get().contains(alias)
			}
		}

		/// Allow any asset native to the Pezkuwichain or Ethereum ecosystems if it comes from
		/// the Pezkuwichain Asset Hub.
		pub type PezkuwichainOrEthereumAssetFromAssetHubPezkuwichain =
			matching::RemoteAssetFromLocation<
				(StartsWith<PezkuwichainEcosystem>, StartsWith<EthereumEcosystem>),
				AssetHubPezkuwichain,
			>;
	}

	pub mod to_ethereum {
		use super::*;

		parameter_types! {
			/// User fee for ERC20 token transfer back to Ethereum.
			/// (initially was calculated by test `OutboundQueue::calculate_fees` - ETH/HEZ 1/400 and fee_per_gas 20 GWEI = 2200698000000 + *25%)
			/// Needs to be more than fee calculated from DefaultFeeConfig FeeConfigRecord in snowbridge:teyrchain/pallets/outbound-queue/src/lib.rs
			/// Pezkuwi uses 10 decimals, Dicle and Pezkuwichain 12 decimals.
			pub const DefaultBridgeHubEthereumBaseFee: Balance = 3_833_568_200_000;
			pub storage BridgeHubEthereumBaseFee: Balance = DefaultBridgeHubEthereumBaseFee::get();
			pub SiblingBridgeHubWithEthereumInboundQueueInstance: Location = Location::new(
				1,
				[
					Teyrchain(SiblingBridgeHubParaId::get()),
					PalletInstance(INBOUND_QUEUE_PALLET_INDEX_V1)
				]
			);
			/// The second inbound queue on the Bridge Hub. That chain runs both, but only the
			/// first was admitted here, so every message arriving over the newer queue was
			/// refused at `UniversalOrigin` with `InvalidLocation` — the Bridge Hub could
			/// receive from Ethereum and this chain would not hear it.
			pub SiblingBridgeHubWithEthereumInboundQueueV2Instance: Location = Location::new(
				1,
				[
					Teyrchain(SiblingBridgeHubParaId::get()),
					PalletInstance(INBOUND_QUEUE_PALLET_INDEX_V2)
				]
			);

			/// Set up exporters configuration.
			/// `Option<Asset>` represents static "base fee" which is used for total delivery fee calculation.
			pub BridgeTable: alloc::vec::Vec<NetworkExportTableItem> = alloc::vec![
				NetworkExportTableItem::new(
					EthereumNetwork::get().into(),
					Some(alloc::vec![Junctions::Here]),
					SiblingBridgeHub::get(),
					Some((
						XcmBridgeHubRouterFeeAssetId::get(),
						BridgeHubEthereumBaseFee::get(),
					).into())
				),
			];

			/// Universal aliases
			pub UniversalAliases: BTreeSet<(Location, Junction)> = BTreeSet::from_iter(
				alloc::vec![
					(SiblingBridgeHubWithEthereumInboundQueueInstance::get(), GlobalConsensus(EthereumNetwork::get().into())),
					(SiblingBridgeHubWithEthereumInboundQueueV2Instance::get(), GlobalConsensus(EthereumNetwork::get().into())),
				]
			);
		}

		pub type EthereumAssetFromEthereum =
			IsForeignConcreteAsset<FromNetwork<UniversalLocation, EthereumNetwork>>;

		impl Contains<(Location, Junction)> for UniversalAliases {
			fn contains(alias: &(Location, Junction)) -> bool {
				UniversalAliases::get().contains(alias)
			}
		}
	}

	/// Benchmarks helper for bridging configuration.
	#[cfg(feature = "runtime-benchmarks")]
	pub struct BridgingBenchmarksHelper;

	#[cfg(feature = "runtime-benchmarks")]
	impl BridgingBenchmarksHelper {
		pub fn prepare_universal_alias() -> Option<(Location, Junction)> {
			let alias = to_pezkuwichain::UniversalAliases::get().into_iter().find_map(
				|(location, junction)| {
					match to_pezkuwichain::SiblingBridgeHubWithBridgeHubPezkuwichainInstance::get()
						.eq(&location)
					{
						true => Some((location, junction)),
						false => None,
					}
				},
			);
			Some(alias.expect("we expect here BridgeHubPezkuwichain to Zagros mapping at least"))
		}
	}
}
