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

//! # Asset Hub Pezkuwichain Runtime genesis config presets
//!
//! This module contains genesis configuration for:
//! - TrustBackedAssets (Instance1): PEZ (ID:1) and wHEZ (ID:2)
//! - ForeignAssets (Instance2): Bridged assets from other chains
//! - Initial token distributions

use crate::{
	xcm_config::{bridging::to_pezkuwichain::PezkuwichainNetwork, UniversalLocation},
	*,
};
use alloc::{vec, vec::Vec};
use hex_literal::hex;
use pezcumulus_primitives_core::ParaId;
use pezframe_support::build_struct_json_patch;
use pezsp_core::crypto::UncheckedInto;
use pezsp_genesis_builder::PresetId;
use pezsp_keyring::Sr25519Keyring;
use pezsp_runtime::traits::AccountIdConversion;
use testnet_teyrchains_constants::pezkuwichain::{currency::UNITS, xcm_version::SAFE_XCM_VERSION};
use teyrchains_common::{AccountId, AssetIdForTrustBackedAssets, AuraId};
use xcm::latest::prelude::*;
use xcm_builder::GlobalConsensusConvertsFor;
use xcm_executor::traits::ConvertLocation;

const ASSET_HUB_PEZKUWICHAIN_ED: Balance = ExistentialDeposit::get();

/// The treasury's own account, derived from `PezTreasuryPalletId`.
///
/// No seed produces this address, which is the whole point: the state's PEZ is not held by
/// anyone who could be persuaded, compelled or compromised into moving it. It leaves only
/// through `pezpallet-pez-treasury`'s monthly release, on the schedule written into the
/// runtime.
fn pez_treasury_pot() -> AccountId {
	PezTreasuryPalletId::get().into_account_truncating()
}

/// The account that owns the PEZ asset -- see `PezAssetTeamId` for why it is keyless.
fn pez_asset_team() -> AccountId {
	PezAssetTeamId::get().into_account_truncating()
}

/// The account that owns the wHEZ asset: the token wrapper's own, which no seed produces.
///
/// The wrapper mints and burns wHEZ itself, against the HEZ it holds; it needs none of the
/// owner's roles to do so. Any key holding them could mint wHEZ with nothing behind it.
fn whez_owner() -> AccountId {
	TokenWrapperPalletId::get().into_account_truncating()
}

// ============================================================================
// PEZ TOKEN CONSTANTS
// ============================================================================

/// PEZ Token Asset ID - Governance token with fixed 5B supply
pub const PEZ_ASSET_ID: AssetIdForTrustBackedAssets = 1;

/// Wrapped HEZ (wHEZ) Asset ID - Used by TokenWrapper pezpallet
pub const WHEZ_ASSET_ID: AssetIdForTrustBackedAssets = 2;

/// wUSDT Asset ID - Wrapped USDT (1:1 backed by Polkadot USDT or TRC20 USDT)
/// Using 1000 to match chains.json configuration in pezWallet
pub const WUSDT_ASSET_ID: AssetIdForTrustBackedAssets = 1000;

/// Where permissionless asset creation starts. Everything below is reserved for the assets
/// genesis creates above. `pezpallet_assets` enforces this as the *only* id `force_create`
/// will accept while it is set, so the benchmark helper has to hand out this same value.
pub const FIRST_AUTO_ASSET_ID: AssetIdForTrustBackedAssets = 1001;

/// PEZ Token decimals (same as HEZ)
pub const PEZ_DECIMALS: u8 = 12;

/// wUSDT decimals (USDT standard: 6 decimals)
pub const WUSDT_DECIMALS: u8 = 6;

/// Treasury allocation: 20.25% = 1,012,500,000 PEZ
pub const PEZ_TREASURY_ALLOCATION: Balance = 1_012_500_000 * UNITS;

/// Founder allocation: 1.875% = 93,750,000 PEZ
pub const PEZ_FOUNDER_ALLOCATION: Balance = 93_750_000 * UNITS;

/// Presale allocation: 1.875% = 93,750,000 PEZ
pub const PEZ_PRESALE_ALLOCATION: Balance = 93_750_000 * UNITS;

/// Rewards pool: 76% = 3,800,000,000 PEZ (distributed via sentetik halving)
pub const PEZ_REWARDS_POOL: Balance = 3_800_000_000 * UNITS;

/// Total PEZ supply: 5 Billion (derived from allocations)
pub const PEZ_TOTAL_SUPPLY: Balance =
	PEZ_TREASURY_ALLOCATION + PEZ_FOUNDER_ALLOCATION + PEZ_PRESALE_ALLOCATION + PEZ_REWARDS_POOL;

// Compile-time verification that total equals expected 5 billion
const _: () = assert!(
	PEZ_TOTAL_SUPPLY == 5_000_000_000 * UNITS,
	"PEZ allocations must sum to exactly 5 billion tokens"
);

/// Genesis configuration for Asset Hub Pezkuwichain
///
/// # Parameters
/// - `invulnerables`: Initial collators with their Aura keys
/// - `endowed_accounts`: Accounts to receive initial HEZ balance
/// - `endowment`: HEZ amount for each endowed account
/// - `id`: Teyrchain ID
/// - `asset_owner`: Account that administers the wUSDT asset, which the bridge mints and
///   burns and so needs a team that can act. PEZ and wHEZ are deliberately not given to it --
///   see `pez_asset_team()` and `whez_owner()`.
/// - `founder_account`: Account holding the Founder PEZ allocation. This one is genuinely
///   owned -- it is property, and what happens to it is the founder's to decide.
/// - `pez_presale_custody`: Account holding the PEZ presale allocation. The sale happens on
///   the exchange, not on chain, so this allocation is moved by whoever holds it rather than
///   released by a pallet -- and "whoever holds it" is a board rather than a person, so no
///   single key can move it. Where, how much and for how long the PEZ presale runs is that
///   board's to decide. HEZ's presale is not here at all -- it is a pot on this chain that
///   only Parliament can release.
/// - `founding_office`: Holder of `Tiki::Serok`, funded here for its calls on this chain
/// - `foreign_assets`: Foreign assets to create at genesis
/// - `foreign_assets_endowed_accounts`: Initial balances for foreign assets
/// The fewest winners the Asset Hub's election asks for before People's first committee
/// snapshot arrives; from then on `Komite` sets it to the committee members who validate here.
/// The election seats no one -- the committee comes from People, every stratum drawn by lot --
/// it builds the exposures the payout and slashing read.
///
/// A floor, not the genesis count. Genesis asks for every genesis validator, because until the
/// committee forms they are the relay's set, and a validator the election does not pick has no
/// exposure and so no pay: this figure alone, as the count, paid three of twenty-seven and sent
/// the rest of the validators' share to the treasury. The committee needs its pool to fill
/// every stratum floor first, which on a young register can take months.
pub const STAKE_STRATUM_SEATS: u32 = 3;

/// The least a validator bonds here (spec K4). Below it `validate` is refused, so a seat
/// without it has no exposure and its pay goes to the treasury.
pub const MIN_VALIDATOR_BOND: Balance = 10_000 * UNITS;

fn asset_hub_pezkuwichain_genesis(
	invulnerables: Vec<(AccountId, AuraId)>,
	endowed_accounts: Vec<AccountId>,
	endowment: Balance,
	id: ParaId,
	asset_owner: AccountId,
	founder_account: AccountId,
	// The holder of `Tiki::Serok` on People, or `None` on a chain that has no founding to do.
	// It is funded here as well as on People and on the relay because the office spends from
	// the pots this chain holds, and a budget on two chains out of three is a gap found on the
	// day rather than in a test.
	founding_office: Option<AccountId>,
	pez_presale_custody: AccountId,
	foreign_assets: Vec<(Location, AccountId, Balance)>,
	foreign_assets_endowed_accounts: Vec<(Location, AccountId, Balance)>,
	dev_stakers: Option<(u32, u32)>,
	// The genesis validators' stashes (spec K5): each starts with `HEZ_GENESIS_VALIDATOR_STAKE`
	// and bonds `HEZ_GENESIS_VALIDATOR_BOND` of it as a validator. Empty on dev and local.
	genesis_validators: Vec<AccountId>,
) -> serde_json::Value {
	// Verify total PEZ minted at genesis equals PEZ_TOTAL_SUPPLY (5 billion)
	debug_assert_eq!(
		PEZ_TREASURY_ALLOCATION
			+ PEZ_REWARDS_POOL
			+ PEZ_FOUNDER_ALLOCATION
			+ PEZ_PRESALE_ALLOCATION,
		PEZ_TOTAL_SUPPLY,
		"PEZ genesis allocations must equal total supply"
	);

	// The airdrop pot's 40M HEZ, minted here rather than on the relay.
	//
	// The pot is `pezpallet_treasury`'s second instance and its account is derived from a
	// pallet id, so nobody holds a key to it -- the balance can only leave through an
	// approved spend, which the People chain authorises with two signatures under a million
	// HEZ and three above. Minting it straight here means no key ever holds the amount and no
	// post-launch transfer has to be remembered; the relay's `hez_allocations_sum_to_200m`
	// asserts the other side of this split.
	let airdrop_pot: AccountId = AirdropPotPalletId::get().into_account_truncating();
	const AIRDROP_ALLOCATION: Balance = 40_000_000 * UNITS;

	// The presale pot's 100M HEZ -- half the supply -- minted here for the same reason and by
	// the same means, but answering to Parliament rather than to the two offices above. It
	// used to be a plain balance on a single key called `Presale_1`; a key holding half the
	// supply is not a presale mechanism, it is a person who can end one.
	let presale_pot: AccountId = PresalePotPalletId::get().into_account_truncating();
	const PRESALE_ALLOCATION: Balance = 100_000_000 * UNITS;

	// The treasury's 40M HEZ, minted into the account `pezpallet_treasury` pays from.
	//
	// It used to be minted on the relay, onto a key called `Treasury_1` -- and the relay has no
	// treasury pallet, so that balance had no governance path at all: the pot with the authority
	// held nothing and the money with no authority held everything. The five spender tracks that
	// decide these payments are here, so the money is here.
	//
	// Less the validators' initial stashes, which are carved out of this share and minted on the
	// relay because the accounts that need them are there. The relay subtracts the same constant
	// from what it escrows, and `hez_allocations_sum_to_200m` asserts both halves.
	let treasury_pot: AccountId = TreasuryPalletId::get().into_account_truncating();
	const TREASURY_ALLOCATION: Balance =
		40_000_000 * UNITS - zagros_runtime_constants::currency::HEZ_VALIDATOR_FUNDING;

	// The XCM checking account, holding everything that does *not* live here.
	//
	// This chain sets `TeleportTracking` to `MintLocation::Local`, which means an arriving
	// teleport is paid out of this account rather than minted freely -- the ledger entry that
	// makes the invariant "no more returns than was sent out" enforceable. Without a seed the
	// account does not exist, every inbound teleport fails with `NotWithdrawable`, and the
	// sender's balance is gone on the other side while its extrinsic reported success. That
	// is what the first launch did: 10 HEZ left the relay and never arrived.
	//
	// The rule is `total supply - what this chain holds`, not a figure: the relay's preset
	// writes the mirror of it, and the two must not be able to drift apart. On the genesis
	// preset today it is 19,956,000 HEZ: the relay's share, plus the founding office's budget on
	// People, minus the office's budget and the genesis validators' stakes held here. The People chain is no longer empty -- it mints the one
	// budget its register cannot be written without -- so "the relay's whole share" stopped
	// being the right figure the day that landed, and the expression below is what keeps the
	// two presets from drifting. It does not need to cover this chain's own pots: sending those
	// out accrues to this same account and raises the ceiling for their return.
	const TOTAL_SUPPLY: Balance = 200_000_000 * UNITS;
	let office_here: Balance = match founding_office {
		Some(_) => zagros_runtime_constants::currency::HEZ_FOUNDING_OFFICE_FUNDING,
		None => 0,
	};
	let validator_stake = zagros_runtime_constants::currency::HEZ_GENESIS_VALIDATOR_STAKE;
	let stakes_here: Balance = genesis_validators.len() as Balance * validator_stake;
	// The collators' pot, where every fee paid on this chain lands, at its existential deposit.
	// See `HEZ_COLLATOR_POT_ASSET_HUB`: without it every fee below the deposit is burned.
	let collator_pot_here: Balance = zagros_runtime_constants::currency::HEZ_COLLATOR_POT_ASSET_HUB;
	let checking_account_seed: Balance = TOTAL_SUPPLY
		- (AIRDROP_ALLOCATION + PRESALE_ALLOCATION + TREASURY_ALLOCATION)
		- office_here
		- stakes_here
		- collator_pot_here;
	let checking_account: AccountId = crate::PezkuwiXcm::check_account();

	build_struct_json_patch!(RuntimeGenesisConfig {
		balances: BalancesConfig {
			balances: endowed_accounts
				.iter()
				.cloned()
				.map(|k| (k, endowment))
				.chain(core::iter::once((airdrop_pot, AIRDROP_ALLOCATION)))
				.chain(core::iter::once((presale_pot, PRESALE_ALLOCATION)))
				.chain(core::iter::once((treasury_pot, TREASURY_ALLOCATION)))
				.chain(founding_office.clone().map(|office| (office, office_here)))
				.chain(genesis_validators.iter().cloned().map(|v| (v, validator_stake)))
				.chain(core::iter::once((
					crate::CollatorSelection::account_id(),
					collator_pot_here,
				)))
				.chain(core::iter::once((checking_account, checking_account_seed)))
				.collect(),
		},
		// The account the founder's pot pays when the gate fires -- whatever this preset
		// chose above, so a development chain keeps its development founder.
		pez_treasury: PezTreasuryConfig { founder: Some(founder_account.clone()) },
		teyrchain_info: TeyrchainInfoConfig { teyrchain_id: id },
		collator_selection: CollatorSelectionConfig {
			invulnerables: invulnerables.iter().cloned().map(|(acc, _)| acc).collect(),
			candidacy_bond: ASSET_HUB_PEZKUWICHAIN_ED * 16,
		},
		session: SessionConfig {
			keys: invulnerables
				.into_iter()
				.map(|(acc, aura)| {
					(
						acc.clone(),          // account id
						acc,                  // validator id
						SessionKeys { aura }, // session keys
					)
				})
				.collect(),
		},
		pezkuwi_xcm: PezkuwiXcmConfig { safe_xcm_version: Some(SAFE_XCM_VERSION) },
		staking: StakingConfig {
			// The era clock runs from genesis. `ForceNone` here, with "trigger manually with
			// force_new_era()" in a comment, left the live Zagros at era 0 for weeks: nothing
			// was ever minted. Spec res/specs/2026-10-04-hez-emission-design.md, C1.
			force_era: pezpallet_staking_async::Forcing::NotForcing,
			// Every genesis validator, until People's first committee snapshot sets it (see
			// `STAKE_STRATUM_SEATS`).
			validator_count: (genesis_validators.len() as u32).max(STAKE_STRATUM_SEATS),
			// Spec K4: 10,000 HEZ bonded to validate, the condition for being paid.
			min_validator_bond: MIN_VALIDATOR_BOND,
			// No more validators than one bond report can name. People learns who is bonded
			// here only from that report, which holds `MAX_BONDED_REPORT` accounts; with more
			// validators than that, which ones it named was decided by storage order, and a
			// bonded member of People's pool could be left out -- skipped at every draw,
			// refused at the door, refused relay keys -- for no reason of their own. Capping
			// the set at the report's size makes "every bonded account is named" true rather
			// than hoped. The relay set is twenty-seven and a committee at most sixty-four, so
			// a thousand candidacies is not a limit anyone meets by accident.
			//
			// A cap can be filled on purpose: 1,024 bonds of 10,000 HEZ, about five percent of
			// the supply, locked but not lost, would refuse every new candidacy. That trade is
			// taken knowingly. Uncapped, the same money bought something worse and invisible --
			// a report that silently dropped whichever members storage order put last. Capped,
			// the refusal is visible (`TooManyValidators`) and has staking's own remedy: Root
			// here -- reached by a People referendum through the relay -- calls
			// `set_staking_configs` to raise `MinValidatorBond` and set `ChillThreshold`
			// together, and `chill_other` then lets anyone remove every candidacy below the new
			// bond. Squatting the set costs whatever the people decide a candidacy is worth.
			max_validator_count: Some(pezkuwi_tnpos_primitives::invariant::MAX_BONDED_REPORT),
			// Synthetic stakers, for the presets that ask for them. The multi-block election
			// benchmarks assert that a snapshot page is FULL -- `TargetSnapshotPerBlock` is
			// `MaxValidatorSet`, i.e. 1000 -- and a genesis with no stakers makes that
			// assertion fail before any weight is taken, which is why
			// `pezpallet_election_provider_multi_block` and its verifier had no measured
			// weights at all. Only the dev and local presets set this; the real genesis is a
			// deliberate design and does not get 25k invented nominators.
			dev_stakers,
			// The genesis validators, bonded at the validator floor and validating, so the
			// first era can elect and pay them (spec K5).
			stakers: genesis_validators
				.iter()
				.cloned()
				.map(|v| {
					(
						v,
						zagros_runtime_constants::currency::HEZ_GENESIS_VALIDATOR_BOND,
						pezpallet_staking_async::StakerStatus::Validator,
					)
				})
				.collect(),
			..Default::default()
		},

		// ====================================================================
		// TrustBackedAssets (Instance1) - PEZ, wHEZ, and wUSDT tokens
		// ====================================================================
		assets: AssetsConfig {
			// Asset definitions: (id, owner, is_sufficient, min_balance)
			assets: vec![
				// PEZ Token - Governance token with 5B fixed supply.
				// The asset team is keyless by design -- see `PezAssetTeamId`.
				// Sufficient, so holding it keeps an account alive: it costs the existential
				// deposit, as HEZ does, not one planck.
				(PEZ_ASSET_ID, pez_asset_team(), true, ExistentialDeposit::get()),
				// wHEZ Token - Wrapped HEZ for DeFi operations.
				// Owned by the wrapper's keyless account -- see `whez_owner()`.
				// One wHEZ is one HEZ, so its minimum is HEZ's.
				(WHEZ_ASSET_ID, whez_owner(), true, ExistentialDeposit::get()),
				// wUSDT - Wrapped USDT (1:1 backed by Polkadot USDT or TRC20 USDT)
				// Min balance: 10_000 (0.01 USDT with 6 decimals)
				(WUSDT_ASSET_ID, asset_owner.clone(), true, 10_000),
			],
			// Asset metadata: (id, name, symbol, decimals)
			metadata: vec![
				(PEZ_ASSET_ID, b"Pez Token".to_vec(), b"PEZ".to_vec(), PEZ_DECIMALS),
				(WHEZ_ASSET_ID, b"Wrapped HEZ".to_vec(), b"wHEZ".to_vec(), PEZ_DECIMALS),
				(WUSDT_ASSET_ID, b"Wrapped USDT".to_vec(), b"wUSDT".to_vec(), WUSDT_DECIMALS),
			],
			// Initial balances: (asset_id, account, balance)
			accounts: vec![
				// Treasury: 20.25% + 76% rewards pool = 4,812,500,000 PEZ, held by the
				// treasury pallet's own keyless account. Released monthly, halving every 48
				// releases; nothing else can move it.
				(PEZ_ASSET_ID, pez_treasury_pot(), PEZ_TREASURY_ALLOCATION + PEZ_REWARDS_POOL),
				// Founder allocation: 1.875% = 93,750,000 PEZ. Property, not treasury.
				// The founder's PEZ waits in a keyless pot, not in the founder's account. It
				// leaves when the population gate fires and the citizens' payments start --
				// the same latch, not a parallel schedule. See `pezpallet_pez_treasury`'s
				// `FounderPotId` and `do_initialize_treasury`.
				(
					PEZ_ASSET_ID,
					PezFounderPotId::get().into_account_truncating(),
					PEZ_FOUNDER_ALLOCATION
				),
				// Presale allocation: 1.875% = 93,750,000 PEZ. Sold on the exchange, so it
				// is held by an account that can move it, not by a pallet -- and that account
				// answers to a board rather than to a key.
				(PEZ_ASSET_ID, pez_presale_custody.clone(), PEZ_PRESALE_ALLOCATION),
				// wHEZ starts with 0 balance - only created via TokenWrapper
				// wUSDT starts with 0 balance - minted via Custodial Bridge
			],
			// Next asset ID after PEZ (1), wHEZ (2), and wUSDT (1000)
			next_asset_id: Some(FIRST_AUTO_ASSET_ID),
			..Default::default()
		},

		// ====================================================================
		// ForeignAssets (Instance2) - Bridged assets from other chains
		// ====================================================================
		foreign_assets: ForeignAssetsConfig {
			assets: foreign_assets
				.into_iter()
				.map(|asset| (asset.0.try_into().unwrap(), asset.1, false, asset.2))
				.collect(),
			accounts: foreign_assets_endowed_accounts
				.into_iter()
				.map(|asset| (asset.0.try_into().unwrap(), asset.1, asset.2))
				.collect(),
			..Default::default()
		},
	})
}

/// Encapsulates names of predefined presets.
mod preset_names {
	pub const PRESET_GENESIS: &str = "genesis";
}

/// Provides the JSON representation of predefined genesis config for given `id`.
pub fn get_preset(id: &PresetId) -> Option<Vec<u8>> {
	use preset_names::*;
	let patch = match id.as_ref() {
		// ====================================================================
		// GENESIS PRESET - For mainnet or production use
		// Uses hardcoded hex keys for collators, and the wallets generated on 2026-01-29
		// for the founder and the presale holder. The treasury needs no address: it is a
		// keyless pallet account, and so is the PEZ asset team.
		// ====================================================================
		PRESET_GENESIS => {
			// MAINNET ACCOUNTS - NEW SECURE WALLETS (2026-01-29)
			// Administrator of wUSDT only -- the bridge mints and burns it, so it needs a
			// team that can act. PEZ and wHEZ are deliberately not given to it; see
			// `PezAssetTeamId` and `whez_owner()`.
			// Asset_Admin_1 on Zagros is the Zagros treasury account, mirroring the hub on
			// Pezkuwichain where the same two roles share an address -- but this is Zagros's
			// treasury, not mainnet's: 5E5Go6imnF68WRN7pmHyKo3vVZmg71YCMaUbMkHeJdTYzWfY
			let asset_owner: AccountId =
				hex!("58e758ff62a1ca0ce950986596aa24607826d506b685351cc3c04abd7a07614a").into();
			// Zagros founder: 5Fhjq3KmYHgChQ7mfaRGz3hotzC1XTSsGXK8HChaid5sUrNS
			// Zagros's own, from the Zagros wallet set. The Pezkuwichain hub's value here
			// belongs to mainnet; sharing it would put one key on two chains.
			// The founding office, funded here for the calls it makes against this chain's
			// pots. Same key as People's `founding_government` and the relay's line; SS58
			// 5FP4tMpDaoURCktetrc7LeCm8cncHdE78L5L3CNDVX5hZrJ2, path `//zagros//office//serok` in
			// res/genesis/zagros/zagros-wallets.json.
			let serok_account: AccountId =
				hex!("92b5e877ed42d604c921154f456dd2effe85991d07c1577b9709beb7dee41119").into();
			let founder_account: AccountId =
				hex!("a0f36b1ed6006a5ed8e492a1a5c5820cec6cb6feba17282f0bd41faacc1f8c12").into();
			// Custody for the PEZ presale share, generated for Zagros and used nowhere else.
			// It is not the account the Pezkuwichain hub uses; `check-chain-key-overlap.py`
			// is what keeps the two apart.
			//
			// HEZ's presale needs no account at all on either chain: it is a keyless pot only
			// Parliament can release. PEZ does need one, because PEZ is an asset sold on an
			// exchange rather than a balance a treasury pallet can hold.
			let pez_presale_custody: AccountId =
				hex!("01bfd0a9b680e04e0ac4e736df93009e297f7f490a8c83e62202bba35b473303").into();

			asset_hub_pezkuwichain_genesis(
				// initial collators - 2 Asset Hub collators - Generated 2026-01-29
				vec![
					// Zagros asset-hub collator 1 (5DcWq9WApLoE2uARnoZVUvmsbqM8ViXtucTSFzcsTJHw9KfD)
					(
						hex!("447ef802e3935074908b7ac522875806f5510bc49a4ae88908b59a920485df08")
							.into(),
						hex!("447ef802e3935074908b7ac522875806f5510bc49a4ae88908b59a920485df08")
							.unchecked_into(),
					),
					// Zagros asset-hub collator 2 (5Et6HY6CtjCAmQpMrQaDtogH6AWaKj9f9RMZ4T5oPNQtVodg)
					(
						hex!("7c9c80baaa9e925dd338ad3069850cd7be17c047bd92b4f59dc10460d4ff0843")
							.into(),
						hex!("7c9c80baaa9e925dd338ad3069850cd7be17c047bd92b4f59dc10460d4ff0843")
							.unchecked_into(),
					),
				],
				Vec::new(),
				ASSET_HUB_PEZKUWICHAIN_ED * 524_288,
				1000.into(),
				asset_owner,
				founder_account,
				Some(serok_account),
				pez_presale_custody,
				vec![],
				vec![],
				None,
				zagros_runtime_constants::genesis::VALIDATOR_STASHES
					.iter()
					.map(|s| AccountId::from(*s))
					.collect(),
			)
		},

		// ====================================================================
		// LOCAL TESTNET PRESET - For local multi-node testing (Alice + Bob)
		// ====================================================================
		pezsp_genesis_builder::LOCAL_TESTNET_RUNTIME_PRESET => {
			// For local testnet, Alice acts as treasury/founder/presale
			let asset_owner = Sr25519Keyring::Alice.to_account_id();
			let founder_account = Sr25519Keyring::Alice.to_account_id();
			let pez_presale_custody = Sr25519Keyring::Alice.to_account_id();

			asset_hub_pezkuwichain_genesis(
				// initial collators.
				vec![
					(Sr25519Keyring::Alice.to_account_id(), Sr25519Keyring::Alice.public().into()),
					(Sr25519Keyring::Bob.to_account_id(), Sr25519Keyring::Bob.public().into()),
				],
				Sr25519Keyring::well_known().map(|x| x.to_account_id()).collect(),
				testnet_teyrchains_constants::pezkuwichain::currency::UNITS * 1_000_000,
				1000.into(),
				asset_owner,
				founder_account,
				None,
				pez_presale_custody,
				vec![
					// bridged ZGR
					(
						Location::new(2, [GlobalConsensus(PezkuwichainNetwork::get())]),
						GlobalConsensusConvertsFor::<UniversalLocation, AccountId>::convert_location(
							&Location { parents: 2, interior: [GlobalConsensus(PezkuwichainNetwork::get())].into() },
						)
						.unwrap(),
						10_000_000,
					),
				],
				vec![
					// bridged ZGR to Bob
					(
						Location::new(2, [GlobalConsensus(PezkuwichainNetwork::get())]),
						Sr25519Keyring::Bob.to_account_id(),
						10_000_000 * 4096 * 4096,
					),
				],
				Some((1000, 25_000)),
				Vec::new(),
			)
		},

		// ====================================================================
		// DEV PRESET - For single-node development (Alice only)
		// ====================================================================
		pezsp_genesis_builder::DEV_RUNTIME_PRESET => {
			// For dev, Alice acts as all special accounts
			let asset_owner = Sr25519Keyring::Alice.to_account_id();
			let founder_account = Sr25519Keyring::Alice.to_account_id();
			let pez_presale_custody = Sr25519Keyring::Alice.to_account_id();

			asset_hub_pezkuwichain_genesis(
				// initial collators.
				vec![(
					Sr25519Keyring::Alice.to_account_id(),
					Sr25519Keyring::Alice.public().into(),
				)],
				vec![
					Sr25519Keyring::Alice.to_account_id(),
					Sr25519Keyring::Bob.to_account_id(),
					Sr25519Keyring::AliceStash.to_account_id(),
					Sr25519Keyring::BobStash.to_account_id(),
				],
				UNITS * 1_000_000,
				1000.into(),
				asset_owner,
				founder_account,
				None,
				pez_presale_custody,
				vec![],
				vec![],
				Some((1000, 25_000)),
				Vec::new(),
			)
		},

		_ => return None,
	};

	Some(
		serde_json::to_string(&patch)
			.expect("serialization to json is expected to work. qed.")
			.into_bytes(),
	)
}

/// List of supported presets.
pub fn preset_names() -> Vec<PresetId> {
	use preset_names::*;
	vec![
		PresetId::from(PRESET_GENESIS),
		PresetId::from(pezsp_genesis_builder::DEV_RUNTIME_PRESET),
		PresetId::from(pezsp_genesis_builder::LOCAL_TESTNET_RUNTIME_PRESET),
	]
}

/// The Asset Hub mints its own share and the escrow behind the relay's, and no third thing.
///
/// The mirror of the relay's `the_relay_mints_exactly_its_share`. It exists because the relay's
/// half was written and this half was not: the relay seeded its escrow, this chain seeded none,
/// and `TeleportTracking` here is `MintLocation::Local` -- so every inbound teleport failed with
/// `NotWithdrawable` and the sender's balance was gone on the far side while its extrinsic
/// reported success. Zagros launched in that state and lost the first teleport sent through it.
///
/// Summing alone would not have caught it, and does not catch it now: a sum is equally happy if
/// the escrow is handed to the wrong account. So the last assertion names the account.
#[test]
fn the_asset_hub_mints_exactly_its_share() {
	let bytes = get_preset(&PresetId::from(preset_names::PRESET_GENESIS))
		.expect("the genesis preset exists");
	let genesis: serde_json::Value =
		serde_json::from_slice(&bytes).expect("the preset is valid json");
	let entries = genesis["balances"]["balances"]
		.as_array()
		.expect("the balances patch is an array of (account, amount)");

	let amount = |entry: &serde_json::Value| -> u128 {
		entry[1].as_u64().map(u128::from).unwrap_or_else(|| {
			// Anything past u64 arrives as a JSON number too large for `as_u64`; parse
			// rather than silently skip it.
			entry[1].to_string().parse().expect("a balance is a number")
		})
	};
	let total: u128 = entries.iter().map(amount).sum();

	// Held here: the three pots. Everything else in the supply lives on the relay.
	// The three pots, and the founding office's fee budget -- the fourth thing this chain now
	// holds. It is carved out of the founder's line on the relay, so the total does not move;
	// what moves is which side of the escrow it sits on.
	let held = 40_000_000 * UNITS
		+ 100_000_000 * UNITS
		+ (40_000_000 * UNITS - zagros_runtime_constants::currency::HEZ_VALIDATOR_FUNDING)
		+ zagros_runtime_constants::currency::HEZ_FOUNDING_OFFICE_FUNDING
		// The genesis validators' stakes (spec K5), out of the founder's line on the relay.
		+ zagros_runtime_constants::currency::HEZ_GENESIS_STAKE_CARVE_OUT
		// The collators' pot, out of the founder's line on the relay.
		+ zagros_runtime_constants::currency::HEZ_COLLATOR_POT_ASSET_HUB;
	let escrow = 200_000_000 * UNITS - held;

	assert_eq!(
		total,
		held + escrow,
		"the Asset Hub mints two things and no third: the pots it holds, and the escrow \
		 behind what the relay holds"
	);
	assert_eq!(
		held + escrow,
		200_000_000 * UNITS,
		"and those two are the whole supply -- the relay's twenty million is this escrow \
		 seen from the other side, not a second twenty million"
	);

	let checking =
		serde_json::to_value(crate::PezkuwiXcm::check_account()).expect("an account id serialises");
	let seeded = entries.iter().find(|entry| entry[0] == checking).map(amount).expect(
		"the XCM checking account must be seeded at genesis: `TeleportTracking` is \
			 `MintLocation::Local` here, so an arriving teleport is paid out of it, and an \
			 account that does not exist pays nothing -- every inbound teleport fails with \
			 `NotWithdrawable` and the sender's funds are lost",
	);
	assert_eq!(
		seeded, escrow,
		"the escrow is the supply that does not live here, so that no more can arrive than \
		 exists elsewhere"
	);
}

// Ported from the mainnet Asset Hub on 2026-09-19, where it had been living alone.
//
// It was mainnet-only, and that is backwards: Zagros exists to rehearse mainnet, so a genesis
// guard that mainnet has and Zagros does not is a guard the rehearsal cannot exercise. It earned
// the port the same day -- adding the founding office's balance moved the checking pot by a
// thousand and changed the account count, and the mainnet copy caught both while this chain
// noticed neither.
#[cfg(test)]
mod genesis_ledger {
	use super::*;

	/// The People Chain refuses a PEZ payout below this figure (`PayoutMinimum` there, pinned
	/// by `the_payout_minimum_is_the_minimum_balance_of_pez_on_the_asset_hub`). The two chains
	/// share no code that ties them: raised here alone, a claim the People Chain lets through
	/// does not land. Move one, move both.
	#[test]
	fn pez_minimum_balance_is_the_figure_the_people_chain_pays_to() {
		let raw = get_preset(&PresetId::from(preset_names::PRESET_GENESIS))
			.expect("the genesis preset exists");
		let g: serde_json::Value = serde_json::from_slice(&raw).expect("valid json");
		let pez: alloc::vec::Vec<&serde_json::Value> = g["assets"]["assets"]
			.as_array()
			.expect("assets")
			.iter()
			.filter(|e| e[0].as_u64() == Some(u64::from(PEZ_ASSET_ID)))
			.collect();
		assert_eq!(pez.len(), 1, "PEZ is created once");
		assert_eq!(pez[0][3].as_u64(), Some(3_333_333));
	}

	/// Every pot named, and the amount in it -- not just the totals.
	///
	/// `PEZ_TOTAL_SUPPLY` and the debug_assert above it add the constants and are right about
	/// them, but constants are not what a chain mints. A share that moved from one pot to
	/// another, or to a key, passes every constant check untouched: the sum is the same and the
	/// owner is not. That is the failure this pins, because the owner is the whole point --
	/// three of these accounts are keyless by design, and "keyless" is a property of the
	/// address, not of the number beside it.
	#[test]
	fn the_asset_hub_mints_into_the_accounts_it_is_supposed_to() {
		let raw = get_preset(&PresetId::from(preset_names::PRESET_GENESIS))
			.expect("the genesis preset exists");
		let g: serde_json::Value = serde_json::from_slice(&raw).expect("valid json");
		let n = |e: &serde_json::Value, i: usize| -> u128 {
			e[i].as_u64()
				.map(u128::from)
				.unwrap_or_else(|| e[i].to_string().parse().unwrap())
		};

		// A `modl`-prefixed account is a pallet account: no seed produces it, so nothing can
		// sign for it. Checking the prefix is checking that claim, rather than trusting a name.
		let keyless = |addr: &str| -> bool {
			use pezsp_core::crypto::Ss58Codec;
			AccountId::from_ss58check(addr)
				.map(|a| <[u8; 32]>::from(a).starts_with(b"modl"))
				.unwrap_or(false)
		};

		let hez: alloc::collections::BTreeMap<String, u128> = g["balances"]["balances"]
			.as_array()
			.expect("balances")
			.iter()
			.map(|e| (e[0].as_str().unwrap().to_string(), n(e, 1)))
			.collect();

		let airdrop = AirdropPotPalletId::get().into_account_truncating();
		let presale = PresalePotPalletId::get().into_account_truncating();
		let treasury: AccountId = TreasuryPalletId::get().into_account_truncating();
		let checking = crate::PezkuwiXcm::check_account();
		let collator_pot: AccountId = crate::CollatorSelection::account_id();
		let ss58 = |a: &AccountId| -> String {
			use pezsp_core::crypto::Ss58Codec;
			a.to_ss58check()
		};

		// Written out rather than read back from the constants that built this. A test that
		// recomputes from the same constant proves the code is consistent with itself and
		// nothing about whether the number is the agreed one; changing an allocation has to
		// cost an edit here, which is the whole friction a genesis number deserves.
		//
		// The treasury's 39,999,000 is not a typo: `HEZ_VALIDATOR_FUNDING` (1,000 HEZ) is carved
		// out of its share and minted onto the relay's validator stashes.
		//
		// The checking pot's 20,000,000 moved for the same kind of reason and in the other
		// direction: the founding office's fee budget is now held *here*, so the escrow behind
		// what the relay holds is a thousand smaller. The rule has not changed -- this account
		// is always `total supply - what this chain holds` -- only what this chain holds has.
		for (name, acc, want) in [
			("airdrop", &airdrop, 40_000_000 * UNITS),
			("presale", &presale, 100_000_000 * UNITS),
			("treasury", &treasury, 39_999_000 * UNITS),
			// 44,000 less again: the genesis validators' stakes are held here too (spec K5).
			// Less the collators' pot below, which is held here as well.
			("checking", &checking, 19_956_000 * UNITS - 3_333_333),
			// The collators' pot at this chain's existential deposit (a tenth of a cent),
			// out of the founder's line on the relay. Without it every fee below that is burned.
			("collators'", &collator_pot, 3_333_333),
		] {
			let addr = ss58(acc);
			assert_eq!(
				hez.get(&addr).copied(),
				Some(want),
				"the {name} pot must hold exactly its allocation"
			);
			assert!(
				keyless(&addr),
				"the {name} pot must be keyless -- {addr} is not a modl account"
			);
		}
		// The sixth, and the only one of them that is allowed to have a key.
		//
		// Every pot above is keyless by design: a balance that can only leave through an
		// approved spend. The founding office is the deliberate opposite -- it exists to sign,
		// and a keyless account signs nothing. So it is asserted separately rather than added
		// to the loop, because dropping it into that list would have quietly relaxed the
		// keyless rule for all five.
		// Found as "the account that is not one of the five pots" rather than by a copy of its
		// public key. A second copy of a genesis key is a second thing to update, and the one
		// that gets missed is always the copy -- *which* key it is is asserted on People, where
		// the tiki that makes it the founding office actually lives.
		let pots: alloc::collections::BTreeSet<String> =
			[ss58(&airdrop), ss58(&presale), ss58(&treasury), ss58(&checking), ss58(&collator_pot)]
				.into_iter()
				.collect();
		// The genesis validators, each with its stake (spec K5).
		let validators: alloc::collections::BTreeSet<String> =
			zagros_runtime_constants::genesis::VALIDATOR_STASHES
				.iter()
				.map(|s| ss58(&AccountId::from(*s)))
				.collect();
		for v in &validators {
			assert_eq!(
				hez.get(v).copied(),
				Some(zagros_runtime_constants::currency::HEZ_GENESIS_VALIDATOR_STAKE),
				"genesis validator {v} must start with its 11,000 HEZ"
			);
		}
		let office = hez
			.keys()
			.find(|k| !pots.contains(*k) && !validators.contains(*k))
			.expect("the genesis mints the founding office's fee budget on this chain")
			.clone();
		assert_eq!(
			hez.get(&office).copied(),
			Some(zagros_runtime_constants::currency::HEZ_FOUNDING_OFFICE_FUNDING),
			"the founding office must hold exactly its fee budget on this chain"
		);
		assert!(
			!keyless(&office),
			"the founding office must be a key -- a keyless account cannot sign the founding \
			 calls it is the only origin for"
		);
		assert_eq!(
			hez.len(),
			6 + validators.len(),
			"the Asset Hub mints HEZ into six accounts and the genesis validators, and no more"
		);
		assert_eq!(
			hez.values().sum::<u128>(),
			200_000_000 * UNITS,
			"and they are the whole supply, mirrored"
		);

		// PEZ. The founder's share is the one that must NOT be on a key at genesis: it is held
		// in a keyless pot and leaves only through `activate_distribution`, in the same atomic
		// call that starts the citizens' payments. Minting it straight to the founder would
		// silently untie that knot while every total still added up.
		let mut pez: alloc::vec::Vec<(String, u128)> = g["assets"]["accounts"]
			.as_array()
			.expect("asset accounts")
			.iter()
			.filter(|e| n(e, 0) == PEZ_ASSET_ID as u128)
			.map(|e| (e[1].as_str().unwrap().to_string(), n(e, 2)))
			.collect();
		pez.sort_by_key(|(_, v)| core::cmp::Reverse(*v));

		assert_eq!(pez.len(), 3, "PEZ is minted into three accounts");
		assert_eq!(
			pez[0],
			(ss58(&pez_treasury_pot()), 4_812_500_000 * UNITS),
			"the treasury pot holds the treasury allocation and the rewards pool together"
		);
		assert!(keyless(&pez[0].0), "the PEZ treasury pot must be keyless");

		let founder_pot: AccountId = PezFounderPotId::get().into_account_truncating();
		let founder_line = pez.iter().find(|(a, _)| *a == ss58(&founder_pot));
		assert_eq!(
			founder_line.map(|(_, v)| *v),
			Some(93_750_000 * UNITS),
			"the founder's PEZ starts in its pot, not on the founder's key -- it is released by \
			 `activate_distribution`, the same call that starts paying citizens"
		);
		assert!(keyless(&ss58(&founder_pot)), "the founder pot must be keyless");

		assert_eq!(
			pez.iter().map(|(_, v)| *v).sum::<u128>(),
			5_000_000_000 * UNITS,
			"PEZ genesis must mint exactly five billion"
		);
	}
}

/// Every preset starts the era clock and elects someone.
///
/// `ForceNone` here, with "trigger manually with force_new_era()" in a comment, left the live
/// Zagros at era 0 for weeks after its relaunch: no era ended, so nothing was minted. A preset
/// that elects nobody stalls the same way. Spec res/specs/2026-10-04-hez-emission-design.md, C1.
#[test]
fn every_preset_starts_the_era_clock() {
	// The dev and local presets read runtime storage parameters, so they need externalities.
	pezsp_io::TestExternalities::default().execute_with(|| {
		for preset in preset_names() {
			let raw = get_preset(&preset).expect("listed preset exists");
			let g: serde_json::Value = serde_json::from_slice(&raw).expect("valid json");
			let staking = &g["staking"];
			assert_ne!(
				staking["forceEra"],
				serde_json::json!("ForceNone"),
				"preset {preset:?} starts with ForceNone: no era is ever planned, nothing is minted"
			);
			assert!(
				staking["validatorCount"].as_u64().unwrap_or(0) > 0,
				"preset {preset:?} elects no validators: the first era never activates"
			);
			// Spec K4: 10,000 HEZ bonded to validate here, the condition for being paid.
			assert_eq!(
				staking["minValidatorBond"].as_u64(),
				Some(10_000 * UNITS as u64),
				"preset {preset:?} lets a validator in below the 10,000 HEZ bond"
			);
			// People reads who is bonded here from one report of at most
			// `MAX_BONDED_REPORT` names; more validators than that and the report picks.
			assert_eq!(
				staking["maxValidatorCount"].as_u64(),
				Some(pezkuwi_tnpos_primitives::invariant::MAX_BONDED_REPORT as u64),
				"preset {preset:?} allows more validators than People's bond report can name"
			);
		}
	});
}

/// Each genesis validator starts bonded and validating here (spec K5): 10,000 of its 11,000 HEZ
/// bonded -- the validator floor -- so it can be elected and paid from the first era.
#[test]
fn the_genesis_validators_start_bonded() {
	let raw = get_preset(&PresetId::from(preset_names::PRESET_GENESIS))
		.expect("the genesis preset exists");
	let g: serde_json::Value = serde_json::from_slice(&raw).expect("valid json");
	assert_eq!(
		zagros_runtime_constants::currency::HEZ_GENESIS_VALIDATOR_BOND,
		MIN_VALIDATOR_BOND,
		"the genesis bond is the validator floor"
	);
	let stakers = g["staking"]["stakers"].as_array().expect("the genesis preset lists stakers");
	assert_eq!(
		g["staking"]["validatorCount"].as_u64(),
		Some(zagros_runtime_constants::genesis::VALIDATOR_STASHES.len() as u64),
		"the election asks for every genesis validator, or the ones it leaves out go unpaid"
	);
	let want: alloc::vec::Vec<serde_json::Value> =
		zagros_runtime_constants::genesis::VALIDATOR_STASHES
			.iter()
			.map(|s| {
				serde_json::json!([
					serde_json::to_value(AccountId::from(*s)).expect("an account id serialises"),
					zagros_runtime_constants::currency::HEZ_GENESIS_VALIDATOR_BOND,
					"Validator"
				])
			})
			.collect();
	assert_eq!(stakers, &want);
}

/// Every preset's genesis actually builds -- not just parses.
///
/// The tests above read the preset JSON, and a JSON can say exactly what was meant and still
/// fail to build: on 2026-10-08 the 10,000 HEZ validator floor reached the dev and local
/// presets' synthetic validators, some bonded below it, `validate` refused them, and genesis
/// panicked -- found by the weights run, which builds the development preset, while every test
/// here was green. Built the way the node builds it: the preset patched over the defaults.
#[test]
fn every_preset_builds_its_genesis() {
	fn merge(base: &mut serde_json::Value, patch: serde_json::Value) {
		match (base, patch) {
			(serde_json::Value::Object(b), serde_json::Value::Object(p)) => {
				for (k, v) in p {
					merge(b.entry(k).or_insert(serde_json::Value::Null), v);
				}
			},
			(b, p) => *b = p,
		}
	}
	for preset in preset_names() {
		// The dev and local presets read runtime storage parameters, and genesis is built
		// into storage: both need externalities.
		pezsp_io::TestExternalities::default().execute_with(|| {
			let patch: serde_json::Value =
				serde_json::from_slice(&get_preset(&preset).expect("listed preset exists"))
					.expect("valid json");
			let mut config =
				serde_json::to_value(crate::RuntimeGenesisConfig::default()).expect("serialises");
			merge(&mut config, patch);
			let json = serde_json::to_vec(&config).expect("serialises");
			pezframe_support::genesis_builder_helper::build_state::<crate::RuntimeGenesisConfig>(
				json,
			)
			.unwrap_or_else(|e| panic!("preset {preset:?} does not build: {e}"));
		});
	}
}

/// The collators' pot starts at this chain's existential deposit, and the relay escrows exactly
/// that.
///
/// Every transaction fee, every native XCM fee and the dust of reaped accounts reach the pot
/// through `resolve`, which refuses a deposit that would leave an account below the existential
/// deposit. Without the pot, each such credit smaller than the deposit is dropped and the supply
/// shrinks by it -- measured 2026-10-12, where a teleport's fee here was below the deposit. The
/// relay carves the seed out of the founder without seeing this chain's deposit, so the two are
/// pinned together.
#[test]
fn the_collators_pot_starts_at_its_existential_deposit() {
	let ed = <crate::Runtime as pezpallet_balances::Config>::ExistentialDeposit::get();
	assert_eq!(
		zagros_runtime_constants::currency::HEZ_COLLATOR_POT_ASSET_HUB,
		ed,
		"the relay escrows what it believes this chain's existential deposit is"
	);

	let preset = get_preset(&PresetId::from(preset_names::PRESET_GENESIS))
		.expect("the genesis preset exists");
	let genesis: serde_json::Value =
		serde_json::from_slice(&preset).expect("the preset is valid json");
	let pot = serde_json::to_value(crate::CollatorSelection::account_id())
		.expect("an account id serialises");
	let funded: u128 = genesis["balances"]["balances"]
		.as_array()
		.expect("the balances patch is an array of (account, amount)")
		.iter()
		.filter(|entry| entry[0] == pot)
		.map(|entry| {
			entry[1]
				.as_u64()
				.map(u128::from)
				.unwrap_or_else(|| entry[1].to_string().parse().expect("a balance is a number"))
		})
		.sum();
	assert_eq!(funded, ed, "the collators' pot must start at the existential deposit");
}
