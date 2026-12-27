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
	AccountId, AllPalletsWithSystem, Balance, Balances, PezkuwiXcm, Runtime, RuntimeCall,
	RuntimeEvent, RuntimeHoldReason, RuntimeOrigin, TeyrchainInfo, TeyrchainSystem, WeightToFee,
	XcmpQueue,
};
use crate::{TransactionByteFee, CENTS};
use pezframe_support::{
	parameter_types,
	traits::{
		fungible::HoldConsideration, tokens::imbalance::ResolveTo, ConstU32, Contains, Equals,
		Everything, LinearStoragePrice, Nothing,
	},
};
use pezframe_system::EnsureRoot;
use pezkuwi_teyrchain_primitives::primitives::Sibling;
use pezpallet_collator_selection::StakingPotAccountId;
use pezpallet_xcm::{AuthorizedAliasers, XcmPassthrough};
use testnet_teyrchains_constants::zagros::locations::AssetHubLocation;
use teyrchains_common::xcm_config::{
	AliasAccountId32FromSiblingSystemChain, AllSiblingSystemTeyrchains, ConcreteAssetFromSystem,
	ParentRelayOrSiblingTeyrchains, RelayOrOtherSystemTeyrchains,
};
use xcm::latest::{prelude::*, ZAGROS_GENESIS_HASH};
use xcm_builder::{
	AccountId32Aliases, AliasChildLocation, AliasOriginRootUsingFilter,
	AllowExplicitUnpaidExecutionFrom, AllowHrmpNotificationsFromRelayChain,
	AllowKnownQueryResponses, AllowSubscriptionsFrom, AllowTopLevelPaidExecutionFrom,
	DenyRecursively, DenyReserveTransferToRelayChain, DenyThenTry, DescribeAllTerminal,
	DescribeFamily, DescribeTerminus, EnsureXcmOrigin, FrameTransactionalProcessor,
	FungibleAdapter, HashedDescription, IsConcrete, OriginToPluralityVoice, ParentAsSuperuser,
	ParentIsPreset, RelayChainAsNative, SendXcmFeeToAccount, SiblingTeyrchainAsNative,
	SiblingTeyrchainConvertsVia, SignedAccountId32AsNative, SignedToAccountId32,
	SovereignSignedViaLocation, TakeWeightCredit, TrailingSetTopicAsId, UsingComponents,
	WeightInfoBounds, WithComputedOrigin, WithUniqueTopic, XcmFeeManagerFromComponents,
};
use xcm_executor::XcmExecutor;

parameter_types! {
	pub const RootLocation: Location = Location::here();
	pub const RelayLocation: Location = Location::parent();
	// The relay above this chain is Zagros. See the note in the Zagros relay's xcm_config.
	pub const RelayNetwork: Option<NetworkId> = Some(NetworkId::ByGenesis(ZAGROS_GENESIS_HASH));
	pub RelayChainOrigin: RuntimeOrigin = pezcumulus_pezpallet_xcm::Origin::Relay.into();
	pub UniversalLocation: InteriorLocation =
		[GlobalConsensus(RelayNetwork::get().unwrap()), Teyrchain(TeyrchainInfo::teyrchain_id().into())].into();
	pub const MaxInstructions: u32 = 100;
	pub const MaxAssetsIntoHolding: u32 = 64;
	pub const GovernanceLocation: Location = Location::parent();
	/// The asset ID for the asset that we use to pay for message delivery fees. Just HEZ.
	pub FeeAssetId: AssetId = AssetId(RelayLocation::get());
	/// The base fee for the message delivery fees.
	pub const BaseDeliveryFee: u128 = CENTS.saturating_mul(3);
	/// Delivery fees for messages this chain forwards.
	///
	/// They used to go to an address derived from the treasury's pallet id, which is right on a
	/// chain that has a treasury and meaningless on one that does not: the money arrived at an
	/// address with no pallet behind it and stayed there. This chain has no treasury, so the
	/// fee goes where its other operating income goes -- the collators who did the delivering.
	pub StakingPot: AccountId =
		<StakingPotAccountId<Runtime> as pezframe_support::traits::TypedGet>::get();
}

pub type PriceForParentDelivery = pezkuwi_runtime_common::xcm_sender::ExponentialPrice<
	FeeAssetId,
	BaseDeliveryFee,
	TransactionByteFee,
	TeyrchainSystem,
>;

pub type PriceForSiblingTeyrchainDelivery = pezkuwi_runtime_common::xcm_sender::ExponentialPrice<
	FeeAssetId,
	BaseDeliveryFee,
	TransactionByteFee,
	XcmpQueue,
>;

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
	// Here/local root location to `AccountId`.
	HashedDescription<AccountId, DescribeTerminus>,
	// Foreign locations alias into accounts according to a hash of their standard description.
	HashedDescription<AccountId, DescribeFamily<DescribeAllTerminal>>,
);

/// Means for transacting the native currency on this chain.
pub type FungibleTransactor = FungibleAdapter<
	// Use this currency:
	Balances,
	// Use this currency when it is a fungible asset matching the given location or name:
	IsConcrete<RelayLocation>,
	// Do a simple punn to convert an `AccountId32` `Location` into a native chain
	// `AccountId`:
	LocationToAccountId,
	// Our chain's `AccountId` type (we can't get away without mentioning it explicitly):
	AccountId,
	// We don't track any teleports of `Balances`.
	(),
>;

/// No message from another chain may write the register, whoever sends it.
///
/// `ParentAsSuperuser` gives the relay Root here, and Root is what every register call asks
/// for. This chain's referenda count heads; the relay's weigh tokens and conviction. So a
/// token vote upstairs could revoke a citizenship, seat an official or run an election,
/// without ever appearing on this chain's own tracks.
///
/// The narrowing is written as a call filter rather than a narrower origin because FRAME's
/// Root origin bypasses origin filters by construction -- `add_filter` on a Root origin is a
/// no-op, so a converter that handed out "Root, but only for upgrades" would have handed out
/// plain Root. `SafeCallFilter` runs on every incoming `Transact` before the origin is even
/// resolved, which is the honest place for this rule: it is not a fact about the relay, it is
/// a fact about the register. Who is a person, who holds office and who sits in the house are
/// decided here or not at all.
///
/// The relay keeps everything else, including this chain's code. A runtime upgrade can of
/// course reinstate anything -- but it is a published artefact on the slowest track there is,
/// and every citizen can read what it would do before it lands. `Transact` is none of those
/// things.
///
/// The filter reads the call and never the origin, so it holds against the relay's sudo too.
/// That is the point of writing it here, and it settles where the founding hand lives: not on
/// the relay. This chain has no sudo pallet, so the only Root it can raise is its own -- the
/// Root track of its own referenda, which counts heads. That track is unusable on the first
/// day, when the roll is five. So the founding calls are signed by an office instead:
/// `TikiConfig::founding_government` seats the first `Tiki::Serok` in this chain's genesis,
/// and `ensure_root_or_serok` accepts that holder.
///
/// This paragraph used to name the relay's sudo as the founding hand. It is the one hand this
/// filter takes away, and a rehearsal was written against the sentence rather than against the
/// code: it drove the whole founding sequence through `Transact`, and every call was dropped
/// here, silently, because a filtered `Transact` is not a failed extrinsic on the relay.
///
/// **An allowlist, not a denylist (2026-10-21).** It used to refuse the seven register pallets
/// by name and let everything else through, and the executor only shows it the outermost call.
/// So `Utility::batch_all([IdentityKyc::revoke_citizenship(..)])` arriving as Root passed it,
/// and `Utility` dispatches its inner calls past every filter when the origin is Root; so did
/// `Scheduler::schedule` of a register call, `System::set_storage` writing the register's keys
/// directly, `Council::set_members`, and the Root paths of pallets that feed the register
/// (`StakingScore`'s Root submission sets anyone's stake, which trust reads). No list of what
/// to refuse can keep up with what a Root-shaped call can reach. So it names what another
/// chain has a reason to send here, and refuses the rest -- each entry below is a path some
/// other runtime's code builds, or the relay's governance doing a job only it can do.
pub struct TheRegisterIsNotWritableFromAbroad;
impl Contains<RuntimeCall> for TheRegisterIsNotWritableFromAbroad {
	fn contains(call: &RuntimeCall) -> bool {
		matches!(
			call,
			// The Asset Hub's bond report and the relay's session report into the committee
			// register, and the treasury's funding report into the payroll. Each checks its own
			// origin (`BondOrigin`, the relay, the hub) when it dispatches.
			RuntimeCall::Tnpos(
				pezpallet_tnpos::Call::note_bonded { .. }
					| pezpallet_tnpos::Call::note_session_performance { .. }
			) | RuntimeCall::PezRewards(pezpallet_pez_rewards::Call::note_incentive_funding { .. })
				// Upgrading this chain's code: the relay's governance, checked against this
				// chain's spec name and version. The register is in the code, so an upgrade is
				// the one way abroad can change it -- and it is public before it lands.
				| RuntimeCall::System(pezframe_system::Call::authorize_upgrade { .. })
				// On-chain identity -- display names, registrars' judgements, usernames -- which is
				// not the register: citizenship is `IdentityKyc`, and nothing here reads this
				// pallet to decide who is a citizen. The relay's governance administers it as on
				// every Polkadot-shaped People chain (registrars, killing an abusive identity,
				// username authorities), and a user on another chain aliases into their own
				// account here to set their own identity.
				| RuntimeCall::Identity(..)
				// Keeping the transport and the block producers running. None of it reads or
				// writes the register.
				| RuntimeCall::PezkuwiXcm(
					pezpallet_xcm::Call::force_xcm_version { .. }
						| pezpallet_xcm::Call::force_default_xcm_version { .. }
						| pezpallet_xcm::Call::force_subscribe_version_notify { .. }
						| pezpallet_xcm::Call::force_unsubscribe_version_notify { .. }
						| pezpallet_xcm::Call::force_suspension { .. }
				) | RuntimeCall::XcmpQueue(..)
				| RuntimeCall::CollatorSelection(
					pezpallet_collator_selection::Call::set_invulnerables { .. }
						| pezpallet_collator_selection::Call::add_invulnerable { .. }
						| pezpallet_collator_selection::Call::remove_invulnerable { .. }
						| pezpallet_collator_selection::Call::set_desired_candidates { .. }
						| pezpallet_collator_selection::Call::set_candidacy_bond { .. }
				)
		)
	}
}

/// This is the type we use to convert an (incoming) XCM origin into a local `Origin` instance,
/// ready for dispatching a transaction with XCM's `Transact`. There is an `OriginKind` that can
/// bias the kind of local `Origin` it will become.
pub type XcmOriginToTransactDispatchOrigin = (
	// Sovereign account converter; this attempts to derive an `AccountId` from the origin location
	// using `LocationToAccountId` and then turn that into the usual `Signed` origin. Useful for
	// foreign chains who want to have a local sovereign account on this chain that they control.
	SovereignSignedViaLocation<LocationToAccountId, RuntimeOrigin>,
	// Native converter for Relay-chain (Parent) location; will convert to a `Relay` origin when
	// recognized.
	RelayChainAsNative<RelayChainOrigin, RuntimeOrigin>,
	// Native converter for sibling Teyrchains; will convert to a `SiblingPara` origin when
	// recognized.
	SiblingTeyrchainAsNative<pezcumulus_pezpallet_xcm::Origin, RuntimeOrigin>,
	// Superuser converter for the Relay-chain (Parent) location. This will allow it to issue a
	// transaction from the Root origin.
	ParentAsSuperuser<RuntimeOrigin>,
	// Native signed account converter; this just converts an `AccountId32` origin into a normal
	// `RuntimeOrigin::Signed` origin of the same 32-byte value.
	SignedAccountId32AsNative<RelayNetwork, RuntimeOrigin>,
	// XCM origins can be represented natively under the XCM pezpallet's `Xcm` origin.
	XcmPassthrough<RuntimeOrigin>,
);

pub struct LocalPlurality;
impl Contains<Location> for LocalPlurality {
	fn contains(location: &Location) -> bool {
		matches!(location.unpack(), (0, [Plurality { .. }]))
	}
}

pub struct ParentOrParentsPlurality;
impl Contains<Location> for ParentOrParentsPlurality {
	fn contains(location: &Location) -> bool {
		matches!(location.unpack(), (1, []) | (1, [Plurality { .. }]))
	}
}

/// The relay may not speak here as one of its teyrchains.
///
/// The barrier below gives the Asset Hub free execution, and the rewards pallet takes the
/// hub's word for what the incentive pot was funded with (`EnsureXcm<Equals<AssetHubLocation>>`
/// and deliberately not Root). But the relay is the parent, and from the parent
/// `DescendOrigin(Teyrchain(hub))` computes exactly the hub's location, as does an alias into
/// it or a nested message run as that descendant. One relay message could report any total:
/// a month's pool to one account, or a figure so high that no honest report is accepted again
/// (audit 2026-12-22, MONEY-1). The hub closed the same door on its side (L-7, 2026-10-21). A
/// teyrchain speaks for itself, over its own channel; nothing the relay legitimately sends
/// here descends or aliases into one. Applied recursively, so a nested message cannot carry
/// it either.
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
			// Allow local users to buy weight credit.
			TakeWeightCredit,
			// Expected responses are OK.
			AllowKnownQueryResponses<PezkuwiXcm>,
			WithComputedOrigin<
				(
					// If the message is one that immediately attempts to pay for execution, then
					// allow it.
					AllowTopLevelPaidExecutionFrom<Everything>,
					// Parent and its pluralities (i.e. governance bodies) get free execution.
					AllowExplicitUnpaidExecutionFrom<(
						ParentOrParentsPlurality,
						// The rewards pallet here is funded from the Asset Hub, and the
						// treasury there is reached from here. Both directions were
						// configured and only the Asset Hub's door was open: this barrier
						// named the relay and its bodies alone, so a sibling's message was
						// turned away before the origin check that was written for it.
						Equals<AssetHubLocation>,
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

/// Locations that will not be charged fees in the executor, neither for execution nor delivery. We
/// only waive fees for system functions, which these locations represent.
pub type WaivedLocations = (
	RelayOrOtherSystemTeyrchains<AllSiblingSystemTeyrchains, Runtime>,
	// The relay's treasury used to be waived here because it paid over XCM. It is retired:
	// the treasury is on the Asset Hub now and pays from its own account, so no treasury
	// sends messages to this chain. Should that ever change back to `PayOverXcm`, the
	// sending body has to be waived again or every payment is charged a fee it cannot pay
	// and is dropped without an error.
	Equals<RootLocation>,
	LocalPlurality,
);

/// Defines origin aliasing rules for this chain.
///
/// - Allow any origin to alias into a child sub-location (equivalent to DescendOrigin),
/// - Allow same accounts to alias into each other across system chains,
/// - Allow AssetHub root to alias into anything,
/// - Allow origins explicitly authorized to alias into target location.
pub type TrustedAliasers = (
	AliasChildLocation,
	AliasAccountId32FromSiblingSystemChain,
	AliasOriginRootUsingFilter<AssetHubLocation, Everything>,
	AuthorizedAliasers<Runtime>,
);

pub struct XcmConfig;
impl xcm_executor::Config for XcmConfig {
	type RuntimeCall = RuntimeCall;
	type XcmSender = XcmRouter;
	type XcmEventEmitter = PezkuwiXcm;
	type AssetTransactor = FungibleTransactor;
	type OriginConverter = XcmOriginToTransactDispatchOrigin;
	// People chain does not recognize a reserve location for any asset. Users must teleport HEZ
	// where allowed (e.g. with the Relay Chain).
	type IsReserve = ();
	/// Only allow teleportation of HEZ.
	type IsTeleporter = ConcreteAssetFromSystem<RelayLocation>;
	type UniversalLocation = UniversalLocation;
	type Barrier = Barrier;
	type Weigher = WeightInfoBounds<
		crate::weights::xcm::PeoplePezkuwichainXcmWeight<RuntimeCall>,
		RuntimeCall,
		MaxInstructions,
	>;
	type Trader = UsingComponents<
		WeightToFee,
		RelayLocation,
		AccountId,
		Balances,
		ResolveTo<StakingPotAccountId<Runtime>, Balances>,
	>;
	type ResponseHandler = PezkuwiXcm;
	type AssetTrap = PezkuwiXcm;
	type SubscriptionService = PezkuwiXcm;
	type PalletInstancesInfo = AllPalletsWithSystem;
	type MaxAssetsIntoHolding = MaxAssetsIntoHolding;
	type AssetLocker = ();
	type AssetExchanger = ();
	type FeeManager = XcmFeeManagerFromComponents<
		WaivedLocations,
		SendXcmFeeToAccount<Self::AssetTransactor, StakingPot>,
	>;
	type MessageExporter = ();
	type UniversalAliases = Nothing;
	type CallDispatcher = RuntimeCall;
	type SafeCallFilter = TheRegisterIsNotWritableFromAbroad;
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

/// The means for routing XCM messages which are not for local execution into the right message
/// queues.
pub type XcmRouter = WithUniqueTopic<(
	// Two routers - use UMP to communicate with the relay chain:
	pezcumulus_primitives_utility::ParentAsUmp<TeyrchainSystem, PezkuwiXcm, PriceForParentDelivery>,
	// ..and XCMP to communicate with the sibling chains.
	XcmpQueue,
)>;

parameter_types! {
	/// The three bodies the register speaks as when it sends a message out.
	///
	/// The relay used to address these same indices inbound, and a converter here turned them
	/// into Root -- so the relay's token-weighted electorate could revoke a citizenship. That
	/// converter is gone and these indices are now outbound only: this chain's head-counted
	/// tracks naming which office decided, never a way in.
	pub const WelatiElectionBodyId: BodyId = BodyId::Index(40);
	pub const WelatiAdminBodyId: BodyId = BodyId::Index(41);
	pub const CitizenshipAdminBodyId: BodyId = BodyId::Index(42);
}

/// The state governance origins, as the voice of the body that holds them.
///
/// A message sent this way carries which office decided it, rather than only that this chain
/// did -- a building asks its own question at its own door, and the answer has to say who is
/// standing there. Only the three administrative origins convert: `ReferendumCanceller` and
/// `ReferendumKiller` act on this chain's own referenda and have nothing to say elsewhere.
pub type GovernanceToPlurality = (
	OriginToPluralityVoice<
		RuntimeOrigin,
		crate::governance::pezpallet_custom_origins::WelatiElection,
		WelatiElectionBodyId,
	>,
	OriginToPluralityVoice<
		RuntimeOrigin,
		crate::governance::pezpallet_custom_origins::WelatiAdmin,
		WelatiAdminBodyId,
	>,
	OriginToPluralityVoice<
		RuntimeOrigin,
		crate::governance::pezpallet_custom_origins::CitizenshipAdmin,
		CitizenshipAdminBodyId,
	>,
);

parameter_types! {
	pub const DepositPerItem: Balance = crate::deposit(1, 0);
	pub const DepositPerByte: Balance = crate::deposit(0, 1);
	pub const AuthorizeAliasHoldReason: RuntimeHoldReason = RuntimeHoldReason::PezkuwiXcm(pezpallet_xcm::HoldReason::AuthorizeAlias);
}

impl pezpallet_xcm::Config for Runtime {
	type RuntimeEvent = RuntimeEvent;
	// Users may not send arbitrary XCM from here. The state governance origins may, as the
	// voice of their body; `EnsureXcmOrigin`'s root fallback covers a referendum that carries
	// the whole chain rather than one office.
	type SendXcmOrigin = EnsureXcmOrigin<RuntimeOrigin, GovernanceToPlurality>;
	type XcmRouter = XcmRouter;
	// We support local origins dispatching XCM executions.
	type ExecuteXcmOrigin = EnsureXcmOrigin<RuntimeOrigin, LocalOriginToLocation>;
	type XcmExecuteFilter = Everything;
	type XcmExecutor = XcmExecutor<XcmConfig>;
	type XcmTeleportFilter = Everything;
	type XcmReserveTransferFilter = Nothing; // This teyrchain is not meant as a reserve location.
	type Weigher = WeightInfoBounds<
		crate::weights::xcm::PeoplePezkuwichainXcmWeight<RuntimeCall>,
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
