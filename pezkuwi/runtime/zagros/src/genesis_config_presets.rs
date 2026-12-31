// Copyright (C) Parity Technologies (UK) Ltd. and Dijital Kurdistan Tech Institute
// This file is part of Pezkuwi.

// Pezkuwi is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.

// Pezkuwi is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.

// You should have received a copy of the GNU General Public License
// along with Pezkuwi.  If not, see <http://www.gnu.org/licenses/>.

//! Genesis configs presets for the Pezkuwichain runtime
//!
//! This module contains genesis configuration for:
//! - HEZ token initial distribution (200M genesis supply)
//! - Validator session keys
//! - Initial balance distributions
//!
//! ## HEZ Genesis Distribution (200M Total)
//! - 10% Founder: 20,000,000 HEZ
//! - 50% Presale: 100,000,000 HEZ
//! - 20% Kurdistan Treasury: 40,000,000 HEZ
//! - 20% Airdrop: 40,000,000 HEZ

use crate::{
	BabeConfig, BalancesConfig, ConfigurationConfig, RegistrarConfig, RuntimeGenesisConfig,
	SessionConfig, SessionKeys, StakingAhClientConfig, SudoConfig, BABE_GENESIS_EPOCH_CONFIG,
};
#[cfg(not(feature = "std"))]
use alloc::format;
use alloc::{vec, vec::Vec};
use pezframe_support::build_struct_json_patch;
use pezkuwi_primitives::{
	// HostConfiguration carries the vstaging shape, which added on_demand_queue_max_size;
	// the root re-export still points at v9 and no longer matches the field it fills.
	vstaging::SchedulerParams,
	AccountId,
	AssignmentId,
	ValidatorId,
};
use pezsp_authority_discovery::AuthorityId as AuthorityDiscoveryId;
use pezsp_consensus_babe::AuthorityId as BabeId;
use pezsp_consensus_beefy::ecdsa_crypto::AuthorityId as BeefyId;
use pezsp_consensus_grandpa::AuthorityId as GrandpaId;
use pezsp_core::{crypto::get_public_from_string_or_panic, sr25519};
use pezsp_genesis_builder::PresetId;
use pezsp_keyring::Sr25519Keyring;
use zagros_runtime_constants::currency::UNITS as HEZ;

// ============================================================================
// HEZ TOKEN GENESIS CONSTANTS (Total Supply: 200 Million HEZ)
// ============================================================================

/// Founder allocation: 10% = 20,000,000 HEZ
pub const HEZ_FOUNDER_ALLOCATION: u128 = 20_000_000 * HEZ;

/// Presale allocation: 50% = 100,000,000 HEZ.
///
/// **Minted on the Asset Hub, not here** -- into `PresalePot`, a keyless treasury instance
/// that only Parliament can release. It used to be a plain balance on `Presale_1`, a single
/// key holding half the supply.
pub const HEZ_PRESALE_ALLOCATION: u128 = 100_000_000 * HEZ;

/// Kurdistan Treasury allocation: 20% = 40,000,000 HEZ.
///
/// **Minted on the Asset Hub, not here** -- into the account `pezpallet_treasury` pays from,
/// which is derived from a pallet id and holds no key. It used to be minted on the relay onto
/// `Treasury_1`, and the relay has no treasury pallet: the pot with the authority held nothing
/// and the balance with no authority held everything, reachable by a key or by root and by no
/// vote. The five spender tracks that decide these payments are on the Asset Hub, so the money
/// is now where the authority is. Same reasoning as the airdrop and presale pots above.
pub const HEZ_TREASURY_ALLOCATION: u128 = 40_000_000 * HEZ;

/// Airdrop allocation: 20% = 40,000,000 HEZ.
///
/// **Minted on the Asset Hub, not here** -- into `AirdropPot`, a keyless treasury instance
/// spendable only by the People chain. The number lives in this file because this is where
/// the 200M is split and where anyone changing one share will look; the chain that holds it
/// is a separate question from the share it holds.
pub const HEZ_AIRDROP_ALLOCATION: u128 = 40_000_000 * HEZ;

// ===========================================================================
// COMPILE-TIME VALIDATION: the four shares still sum to 200M.
//
// Unchanged by the airdrop and the presale moving to the Asset Hub: what moved is where a
// share is minted, not how the supply is divided. `hez_allocations_sum_to_200m` below checks
// the other half of that -- which chain mints which share -- because this assert cannot see
// it, and a share that moved chain while keeping its number would pass here in silence.
// ===========================================================================
const _: () = assert!(
	HEZ_FOUNDER_ALLOCATION
		+ HEZ_PRESALE_ALLOCATION
		+ HEZ_TREASURY_ALLOCATION
		+ HEZ_AIRDROP_ALLOCATION
		== 200_000_000 * HEZ,
	"HEZ allocations MUST sum to genesis supply (200M)"
);

/// Helper function to generate stash, controller and session key from seed
fn get_authority_keys_from_seed(
	seed: &str,
) -> (
	AccountId,
	AccountId,
	BabeId,
	GrandpaId,
	ValidatorId,
	AssignmentId,
	AuthorityDiscoveryId,
	BeefyId,
) {
	let keys = get_authority_keys_from_seed_no_beefy(seed);
	(
		keys.0,
		keys.1,
		keys.2,
		keys.3,
		keys.4,
		keys.5,
		keys.6,
		get_public_from_string_or_panic::<BeefyId>(seed),
	)
}

/// Helper function to generate stash, controller and session key from seed
fn get_authority_keys_from_seed_no_beefy(
	seed: &str,
) -> (AccountId, AccountId, BabeId, GrandpaId, ValidatorId, AssignmentId, AuthorityDiscoveryId) {
	(
		get_public_from_string_or_panic::<sr25519::Public>(&format!("{}//stash", seed)).into(),
		get_public_from_string_or_panic::<sr25519::Public>(seed).into(),
		get_public_from_string_or_panic::<BabeId>(seed),
		get_public_from_string_or_panic::<GrandpaId>(seed),
		get_public_from_string_or_panic::<ValidatorId>(seed),
		get_public_from_string_or_panic::<AssignmentId>(seed),
		get_public_from_string_or_panic::<AuthorityDiscoveryId>(seed),
	)
}

fn testnet_accounts() -> Vec<AccountId> {
	Sr25519Keyring::well_known().map(|x| x.to_account_id()).collect()
}

fn pezkuwichain_session_keys(
	babe: BabeId,
	grandpa: GrandpaId,
	para_validator: ValidatorId,
	para_assignment: AssignmentId,
	authority_discovery: AuthorityDiscoveryId,
	beefy: BeefyId,
) -> SessionKeys {
	SessionKeys { babe, grandpa, para_validator, para_assignment, authority_discovery, beefy }
}

/// The code size the host configuration starts with -- upstream's long-standing 3 MiB, which
/// leaves 2 MiB of the relay block for the rest of the inherent. Raising it later by governance
/// also needs `enter_backed_candidate_code_upgrade` measured again: it is benchmarked at this size.
const GENESIS_MAX_CODE_SIZE: u32 = 3 * 1024 * 1024;

fn default_teyrchains_host_configuration(
) -> pezkuwi_runtime_teyrchains::configuration::HostConfiguration<pezkuwi_primitives::BlockNumber> {
	use pezkuwi_primitives::{node_features::FeatureIndex, AsyncBackingParams, MAX_POV_SIZE};

	pezkuwi_runtime_teyrchains::configuration::HostConfiguration {
		validation_upgrade_cooldown: 2u32,
		validation_upgrade_delay: 2,
		code_retention_period: 1200,
		// Below the 5 MiB `MAX_CODE_SIZE` ceiling on purpose: a candidate carrying a code upgrade
		// rides in the relay block, which is itself 5 MiB, so code at the ceiling can never be
		// included and the teyrchain stalls behind it. See the test below.
		max_code_size: GENESIS_MAX_CODE_SIZE,
		max_pov_size: MAX_POV_SIZE,
		max_head_data_size: 32 * 1024,
		max_upward_queue_count: 8,
		max_upward_queue_size: 1024 * 1024,
		max_downward_message_size: 1024 * 1024,
		max_upward_message_size: 50 * 1024,
		max_upward_message_num_per_candidate: 5,
		hrmp_sender_deposit: 0,
		hrmp_recipient_deposit: 0,
		// A channel sends its head page only while the page is smaller than the room left
		// in it, and a page grows up to the message size. So the message size has to be
		// strictly below the channel's total, or one full page can never leave an empty
		// channel and is never dropped either: everything queued behind it waits for good.
		// These were 8 KiB total against a 1 MiB message, which the Asset Hub's bond report
		// alone outgrows at about 255 validators (L-7, 2026-10-21). Polkadot's figures for
		// capacity and total, and half the total for a message, the same as upward messages.
		hrmp_channel_max_capacity: 1000,
		hrmp_channel_max_total_size: 100 * 1024,
		hrmp_max_teyrchain_inbound_channels: 4,
		hrmp_channel_max_message_size: 50 * 1024,
		hrmp_max_teyrchain_outbound_channels: 4,
		hrmp_max_message_num_per_candidate: 5,
		dispute_period: 6,
		no_show_slots: 2,
		n_delay_tranches: 25,
		needed_approvals: 2,
		relay_vrf_modulo_samples: 2,
		zeroth_delay_tranche_width: 0,
		minimum_validation_upgrade_delay: 5,
		async_backing_params: AsyncBackingParams {
			max_candidate_depth: 0,
			allowed_ancestry_len: 0,
		},
		node_features: bitvec::vec::BitVec::from_element(
			(1u8 << (FeatureIndex::ElasticScalingMVP as usize))
				| (1u8 << (FeatureIndex::EnableAssignmentsV2 as usize))
				| (1u8 << (FeatureIndex::CandidateReceiptV2 as usize)),
		),
		scheduler_params: SchedulerParams {
			lookahead: 3,
			group_rotation_frequency: 20,
			paras_availability_period: 4,
			// Two cores, one for each system teyrchain: the Asset Hub and People.
			num_cores: 2,
			..Default::default()
		},
		..Default::default()
	}
}

/// A code upgrade at the configured maximum fits in a relay block, with room left over.
///
/// The paras inherent is mandatory and its size is bounded by the block length for that class;
/// a backed candidate is filtered out when it does not fit. Stable2606 raised `MAX_CODE_SIZE`
/// to 5 MiB -- the block length itself -- so a configuration at that ceiling admits upgrades that
/// can never be included: the teyrchain accepts its own `set_code`, the relay drops the
/// candidate every block, and the chain stops. `panic_if_not_consistent` cannot see this; it
/// does not know the block length.
#[test]
fn a_code_upgrade_at_the_maximum_fits_in_a_relay_block() {
	use pezframe_support::dispatch::DispatchClass;
	let config = default_teyrchains_host_configuration();
	let block = *crate::BlockLength::get().max.get(DispatchClass::Mandatory);
	// The rest of the inherent -- bitfields, the other cores' candidates, disputes -- needs room.
	let rest_of_inherent = 1024 * 1024;
	assert!(
		config.max_code_size + rest_of_inherent <= block,
		"max_code_size {} leaves less than 1 MiB of a {} byte relay block",
		config.max_code_size,
		block,
	);
}

#[test]
fn default_teyrchains_host_configuration_is_consistent() {
	default_teyrchains_host_configuration().panic_if_not_consistent();
}

/// A full page always fits an empty channel.
///
/// `xcmp-queue` sends a channel's head page only when it is smaller than the room left, and
/// fills pages up to the channel's message size. With the message size at or above the total,
/// a page that reaches it is never sent and never dropped, and the channel is dead behind it --
/// the Asset Hub's bond report to People and People's payroll messages would have stopped for
/// good. `panic_if_not_consistent` does not check this; the host configuration has no rule
/// tying the two together.
#[test]
fn an_hrmp_page_always_fits_an_empty_channel() {
	let config = default_teyrchains_host_configuration();
	assert!(
		config.hrmp_channel_max_message_size < config.hrmp_channel_max_total_size,
		"a channel's message size must be below its total, or one full page blocks it for good"
	);
}

/// The four allocations still sum to 200M, across two chains rather than one.
///
/// Two are minted here; the airdrop's 40M and the presale's 100M are minted into the Asset
/// Hub's `AirdropPot` and `PresalePot`. The constants stay in this file because this is where
/// the split is decided and where anybody changing one share will look -- moving them to the
/// chain that holds the money would leave half the arithmetic here and half somewhere else.
///
/// One stays whole: the founder's, which is property and has an owner. The other three answer
/// to a body rather than to a key, and the pots that hold them are on the Asset Hub. The
/// treasury was the last to move -- it was minted here, onto a key, while the pallet that
/// spends it has always been there.
///
/// What still starts on the relay out of the treasury's share is the validators' funding, and
/// only because the accounts that need it are here.
#[test]
fn hez_allocations_sum_to_200m() {
	// Two of the founding office's three budgets are minted on the other two chains, so they
	// leave the relay's side of the ledger even though they come out of the founder's share.
	// The genesis validators' stakes (spec K5) come out of it too, and are minted on the
	// Asset Hub where they are bonded.
	let off_relay = 2 * zagros_runtime_constants::currency::HEZ_FOUNDING_OFFICE_FUNDING
		+ zagros_runtime_constants::currency::HEZ_GENESIS_STAKE_CARVE_OUT;
	let here = HEZ_FOUNDER_ALLOCATION - off_relay
		+ zagros_runtime_constants::currency::HEZ_VALIDATOR_FUNDING;
	let elsewhere = HEZ_AIRDROP_ALLOCATION + HEZ_PRESALE_ALLOCATION + HEZ_TREASURY_ALLOCATION
		- zagros_runtime_constants::currency::HEZ_VALIDATOR_FUNDING
		+ off_relay;
	assert_eq!(
		here,
		19_955_000 * HEZ,
		"the relay mints the founder's 20M less the two office budgets held on the Asset Hub \
		 and on People and the validators' 44,000 staked there, plus the validators' funding \
		 out of the treasury"
	);
	assert_eq!(here + elsewhere, 200_000_000 * HEZ, "HEZ total supply must equal 200M");
}

/// The relay seats exactly the stashes the Asset Hub's genesis bonds (spec K5): one list in
/// `zagros_runtime_constants::genesis`, read by both. A seat whose stash is not bonded there
/// earns nothing; a stash bonded there that is not seated validates nothing.
#[test]
fn the_relay_seats_the_stashes_the_asset_hub_bonds() {
	let genesis = pezkuwichain_genesis_config();
	let seated: Vec<serde_json::Value> = genesis["session"]["keys"]
		.as_array()
		.expect("the session patch lists keys")
		.iter()
		.map(|k| k[0].clone())
		.collect();
	let bonded: Vec<serde_json::Value> = zagros_runtime_constants::genesis::VALIDATOR_STASHES
		.iter()
		.map(|s| serde_json::to_value(AccountId::from(*s)).expect("an account id serialises"))
		.collect();
	assert_eq!(seated, bonded);
}

/// The genesis seats the four validators Zagros runs.
///
/// The authority block is generated (`res/genesis/zagros/emit_relay_authorities.py`) and the
/// generator takes a `--count`. Run it with the wrong one and the chain launches with a
/// smaller set than the machines standing behind it -- which is not a shortfall that shows up
/// as an error. The relay has no staking pallet; the genesis authority list *is* the set. Seat
/// more than are running and GRANDPA never finalises, because the threshold is two thirds;
/// seat fewer and the extra nodes sync without ever being asked to sign. Both look like a healthy chain from the logs of the node you happen to be reading.
#[test]
fn the_genesis_seats_four_validators() {
	let genesis = pezkuwichain_genesis_config();
	let keys = genesis["session"]["keys"].as_array().expect("the session patch lists keys");
	assert_eq!(
		keys.len(),
		4,
		"Zagros runs four validators -- regenerate the authority block with \
		 `emit_relay_authorities.py --count 4` if this moved"
	);

	// One stash, one seat. A duplicated tuple would pass the count and give one key two votes.
	let mut stashes: Vec<&str> = keys.iter().map(|k| k[0].as_str().expect("a stash")).collect();
	stashes.sort_unstable();
	let seated = stashes.len();
	stashes.dedup();
	assert_eq!(seated, stashes.len(), "a validator is seated twice -- one key, two votes");

	// Every seat is funded, or its first heartbeat cannot pay.
	let funded: Vec<&str> = genesis["balances"]["balances"]
		.as_array()
		.expect("balances")
		.iter()
		.map(|e| e[0].as_str().expect("an account"))
		.collect();
	for s in &stashes {
		assert!(funded.contains(s), "validator {s} is seated but holds nothing at genesis");
	}
}
/// A local or dev chain can reproduce a teleport, because its escrow exists.
///
/// `TeleportTracking` is `MintLocation::Local` here, so HEZ arriving from a teyrchain is paid
/// out of the checking account rather than minted. An unseeded account does not exist, every
/// inbound teleport fails with `NotWithdrawable`, and the sender's balance is gone on the far
/// side while its extrinsic reported success. That is the defect the Zagros launch shipped on
/// 2026-09-11 -- and the preset a developer reaches for first could not have shown it, because
/// the account was missing here too. A defect the testnet cannot reproduce is one the testnet
/// cannot catch, which is the whole argument for this test existing at all.
#[test]
fn the_local_preset_seeds_the_escrow() {
	let genesis = pezkuwichain_local_testnet_genesis();
	let amount = |e: &serde_json::Value| -> u128 {
		e[1].as_u64()
			.map(u128::from)
			.unwrap_or_else(|| e[1].to_string().parse().unwrap())
	};
	let rows = genesis["balances"]["balances"].as_array().expect("balances");

	use pezsp_core::crypto::Ss58Codec;
	let checking = crate::XcmPallet::check_account().to_ss58check();
	let seeded = rows
		.iter()
		.find(|e| e[0].as_str() == Some(checking.as_str()))
		.map(amount)
		.unwrap_or(0);
	assert!(seeded > 0, "the checking account must be seeded or no teleport can arrive");

	// And the rule is the production one: the two halves are the whole supply, counted once.
	let total: u128 = rows.iter().map(amount).sum();
	assert_eq!(
		total,
		200_000_000 * HEZ,
		"a testnet that mints a different supply than the mainnet is rehearsing a different \
		 chain -- the endowments and the escrow together are the two hundred million"
	);
}

/// Root can pay for its own first call.
///
/// The two supply tests above both stay green whether root is funded or not, because the
/// funding is carved out of the founder's share -- the total never moves. That is the right
/// shape for the supply and the wrong shape for a guard, so the guard is here: it reads the
/// key out of `SudoConfig` and asks what the genesis actually mints to it.
///
/// Measured 2026-09-14 on the relaunched chain: root held nothing, `sudo_schedule_para_initialize`
/// could not pay its fee, and the teyrchains could not be registered until an account was funded
/// by hand. A chain that is up but cannot be governed looks healthy from every angle except this
/// one.
#[test]
fn sudo_starts_with_a_fee_budget() {
	let genesis = pezkuwichain_genesis_config();
	let root = genesis["sudo"]["key"].as_str().expect("the genesis names a root key");

	let amount = |entry: &serde_json::Value| -> u128 {
		entry[1]
			.as_u64()
			.map(u128::from)
			.unwrap_or_else(|| entry[1].to_string().parse().expect("a balance is a number"))
	};
	let balances = genesis["balances"]["balances"]
		.as_array()
		.expect("the balances patch is an array of (account, amount)");

	let to_root: u128 = balances.iter().filter(|e| e[0].as_str() == Some(root)).map(amount).sum();
	assert_eq!(
		to_root,
		zagros_runtime_constants::currency::HEZ_SUDO_FUNDING,
		"root must launch with its fee budget -- without it the first sudo call cannot pay"
	);

	// Carved, not added. If someone later funds root by minting extra, the supply tests catch
	// it; if they fund it by taking from somewhere that is not the founder, only this does.
	let founder_line: u128 = balances
		.iter()
		.map(amount)
		.find(|&a| {
			a == HEZ_FOUNDER_ALLOCATION
				- zagros_runtime_constants::currency::HEZ_SUDO_FUNDING
				- zagros_runtime_constants::currency::HEZ_FOUNDING_OFFICE_CARVE_OUT
				- zagros_runtime_constants::currency::HEZ_ACCUMULATION_CARVE_OUT
				- zagros_runtime_constants::currency::HEZ_COLLATOR_POT_CARVE_OUT
				- zagros_runtime_constants::currency::HEZ_GENESIS_STAKE_CARVE_OUT
		})
		.unwrap_or(0);
	assert_eq!(
		founder_line,
		HEZ_FOUNDER_ALLOCATION
			- zagros_runtime_constants::currency::HEZ_SUDO_FUNDING
			- zagros_runtime_constants::currency::HEZ_FOUNDING_OFFICE_CARVE_OUT
			- zagros_runtime_constants::currency::HEZ_ACCUMULATION_CARVE_OUT
						- zagros_runtime_constants::currency::HEZ_COLLATOR_POT_CARVE_OUT
			- zagros_runtime_constants::currency::HEZ_GENESIS_STAKE_CARVE_OUT,
		"root's budget, the founding office's, the accumulation accounts', the collators' pots and \
		 the genesis validators' stakes come out of the founder's allocation, not on top of it"
	);
}

/// The accumulation account starts at its existential deposit.
///
/// Every fee, every bit of dust and all coretime revenue reach it through `resolve`, which
/// refuses a deposit that would leave the account below the existential deposit. Unfunded,
/// the account turns each such deposit away and the credit is burned -- measured 2026-09-25 on
/// both live chains, where the account did not exist. This reads the genesis the chain is
/// built from, not the constant, so a line dropped from the balances list turns it red.
#[test]
fn the_accumulation_account_starts_at_its_existential_deposit() {
	let genesis = pezkuwichain_genesis_config();
	let account = serde_json::to_value(
		pezpallet_accumulate_and_forward::Pezpallet::<crate::Runtime>::accumulation_account(),
	)
	.expect("an account id serialises");
	let funded: u128 = genesis["balances"]["balances"]
		.as_array()
		.expect("the balances patch is an array of (account, amount)")
		.iter()
		.filter(|entry| entry[0] == account)
		.map(|entry| {
			entry[1]
				.as_u64()
				.map(u128::from)
				.unwrap_or_else(|| entry[1].to_string().parse().expect("a balance is a number"))
		})
		.sum();
	assert_eq!(
		funded,
		<crate::Runtime as pezpallet_balances::Config>::ExistentialDeposit::get(),
		"the accumulation account must start at the existential deposit, or small fees are burned"
	);
}

/// The relay's genesis mints exactly the share it keeps -- to the planck.
///
/// `hez_allocations_sum_to_200m` adds four constants and is right about them, but constants are
/// not what a chain mints. This builds the genesis and adds up what is in it, which is the only
/// way to see the thing that was there before: every validator was funded `STASH * 2` on top of
/// the allocations, so the relay minted 200,000,800 HEZ while asserting 200,000,000.
///
/// It also catches a share that moved chain without its line being deleted -- a hundred million
/// minted here and again on the Asset Hub would pass the constant check untouched.
#[test]
fn the_relay_mints_exactly_its_share() {
	let genesis = pezkuwichain_genesis_config();
	let total: u128 = genesis["balances"]["balances"]
		.as_array()
		.expect("the balances patch is an array of (account, amount)")
		.iter()
		.map(|entry| {
			entry[1].as_u64().map(u128::from).unwrap_or_else(|| {
				// Anything past u64 arrives as a JSON number too large for `as_u64`; parse
				// rather than silently skip it.
				entry[1].to_string().parse().expect("a balance is a number")
			})
		})
		.sum();

	// Owned balances: the founder's, and the validators' funding carved out of the treasury's
	// share. The rest of the treasury is not here -- it is minted into the pot on the Asset Hub
	// that the spender tracks pay from.
	// Less the two office budgets that are minted on the Asset Hub and on People: they are
	// carved from the founder's share but they are not held here.
	// And less the genesis validators' stakes, minted and bonded on the Asset Hub.
	let owned = HEZ_FOUNDER_ALLOCATION
		- 2 * zagros_runtime_constants::currency::HEZ_FOUNDING_OFFICE_FUNDING
		- zagros_runtime_constants::currency::HEZ_GENESIS_STAKE_CARVE_OUT
		+ zagros_runtime_constants::currency::HEZ_VALIDATOR_FUNDING;
	// Escrow: the mirror of what the Asset Hub holds, so a teleport back has something to
	// release. Not new supply -- the same HEZ, represented there and held here.
	let escrow = HEZ_AIRDROP_ALLOCATION + HEZ_PRESALE_ALLOCATION + HEZ_TREASURY_ALLOCATION
		- zagros_runtime_constants::currency::HEZ_VALIDATOR_FUNDING
		+ 2 * zagros_runtime_constants::currency::HEZ_FOUNDING_OFFICE_FUNDING
		+ zagros_runtime_constants::currency::HEZ_GENESIS_STAKE_CARVE_OUT;

	assert_eq!(
		total,
		owned + escrow,
		"the relay mints two things and no third: what it owns, and the escrow behind what the \
		 Asset Hub holds"
	);
	assert_eq!(
		owned + escrow,
		200_000_000 * HEZ,
		"and those two are the whole supply -- the Asset Hub's hundred and forty million is \
		 this escrow seen from the other side, not a second hundred and forty million"
	);
}

fn pezkuwichain_testnet_genesis(
	initial_authorities: Vec<(
		AccountId,
		AccountId,
		BabeId,
		GrandpaId,
		ValidatorId,
		AssignmentId,
		AuthorityDiscoveryId,
		BeefyId,
	)>,
	root_key: AccountId,
	endowed_accounts: Option<Vec<AccountId>>,
) -> serde_json::Value {
	let endowed_accounts: Vec<AccountId> = endowed_accounts.unwrap_or_else(testnet_accounts);

	const ENDOWMENT: u128 = 1_000_000 * HEZ;

	// The XCM checking account, seeded here for the same reason the production preset seeds it.
	//
	// `TeleportTracking` is `MintLocation::Local`, so an arriving teleport is paid out of this
	// account rather than minted. Without a seed the account does not exist, every inbound
	// teleport fails with `NotWithdrawable`, and the sender's balance is gone on the other side
	// while its extrinsic reported success. That is what the Zagros launch did on 2026-09-11 --
	// and a local or dev chain built from this preset could not reproduce it, because the
	// account was missing here too. A defect the testnet cannot show is a defect the testnet
	// cannot catch.
	//
	// The rule is the production one: total supply less what this chain holds. Written as an
	// expression rather than a figure so it cannot drift from the endowments above.
	const TOTAL_SUPPLY: u128 = 200_000_000 * HEZ;
	let owned: u128 = ENDOWMENT.saturating_mul(endowed_accounts.len() as u128);
	let checking_account_seed = TOTAL_SUPPLY.saturating_sub(owned);
	let checking_account: AccountId = crate::XcmPallet::check_account();

	build_struct_json_patch!(RuntimeGenesisConfig {
		balances: BalancesConfig {
			balances: endowed_accounts
				.iter()
				.map(|k| (k.clone(), ENDOWMENT))
				.chain(core::iter::once((checking_account, checking_account_seed)))
				.collect::<Vec<_>>(),
		},
		session: SessionConfig {
			keys: initial_authorities
				.iter()
				.map(|x| {
					(
						x.0.clone(),
						x.0.clone(),
						pezkuwichain_session_keys(
							x.2.clone(),
							x.3.clone(),
							x.4.clone(),
							x.5.clone(),
							x.6.clone(),
							x.7.clone(),
						),
					)
				})
				.collect::<Vec<_>>(),
		},
		babe: BabeConfig { epoch_config: BABE_GENESIS_EPOCH_CONFIG },
		sudo: SudoConfig { key: Some(root_key.clone()) },
		configuration: ConfigurationConfig {
			config: pezkuwi_runtime_teyrchains::configuration::HostConfiguration {
				scheduler_params: SchedulerParams {
					max_validators_per_core: Some(1),
					..default_teyrchains_host_configuration().scheduler_params
				},
				..default_teyrchains_host_configuration()
			},
		},
		registrar: RegistrarConfig { next_free_para_id: pezkuwi_primitives::LOWEST_PUBLIC_ID },
		staking_ah_client: StakingAhClientConfig {
			operating_mode: pezpallet_staking_async_ah_client::OperatingMode::Active,
			..Default::default()
		},
	})
}

//development
fn pezkuwichain_development_config_genesis() -> serde_json::Value {
	pezkuwichain_testnet_genesis(
		Vec::from([get_authority_keys_from_seed("Alice")]),
		Sr25519Keyring::Alice.to_account_id(),
		None,
	)
}

//local_testnet
fn pezkuwichain_local_testnet_genesis() -> serde_json::Value {
	pezkuwichain_testnet_genesis(
		Vec::from([get_authority_keys_from_seed("Alice"), get_authority_keys_from_seed("Bob")]),
		Sr25519Keyring::Alice.to_account_id(),
		None,
	)
}

/// `Versi` is a temporary testnet that uses the same runtime as pezkuwichain.
// versi_local_testnet
fn versi_local_testnet_genesis() -> serde_json::Value {
	pezkuwichain_testnet_genesis(
		Vec::from([
			get_authority_keys_from_seed("Alice"),
			get_authority_keys_from_seed("Bob"),
			get_authority_keys_from_seed("Charlie"),
			get_authority_keys_from_seed("Dave"),
		]),
		Sr25519Keyring::Alice.to_account_id(),
		None,
	)
}

/// Encapsulates names of predefined presets.
mod preset_names {
	pub const PRESET_GENESIS: &str = "genesis";
}

// ============================================================================
// PEZKUWICHAIN GENESIS MESSAGE
// ============================================================================
//
// Satoshi Qazi Muhammed:
// {
//   "block_height": 0,
//   "timestamp": "1947-03-31T00:00:00Z",
//   "message": "Heger hûn min darve bikin, an jî parçe parçe bikin, Kurdistan yek e û nabe çar!",
//   "philosophy": "Collective Sovereignty through Proof of Unity",
//   "encoded_vow": "0xdfdfbaff585a988e269606bf7595b6899b521192a628cef55b1ef54044571efd"
// }
//
// In memory of Qazi Muhammad (1893-1947), President of the Republic of Mahabad,
// executed on March 31, 1947. His final words before the gallows:
// "Even if you hang me or tear me to pieces, Kurdistan is one and will not become four!"
//
// This blockchain is built on the principle that no force can divide a people
// who choose unity through technology, trust, and collective sovereignty.
// ============================================================================

/// Genesis configuration for mainnet with HEZ distribution
/// Accounts from Founder_treasury_presale_wallets.json
fn pezkuwichain_genesis_config() -> serde_json::Value {
	use hex_literal::hex;
	use pezsp_core::crypto::UncheckedInto;

	// ==========================================================================
	// ZAGROS ACCOUNTS - generated 2026-08-31, keys held with the Zagros wallet set
	//
	// Every address in this function used to be mainnet's: the same twenty-one validators,
	// the same founder, the same treasury, on both chains. A testnet exists to be broken
	// into, so a key that leaked here was a key to mainnet funds -- and a testnet whose
	// validators are mainnet's cannot be restarted from scratch without touching mainnet's
	// keystores, which is the one thing a testnet has to allow.
	// ==========================================================================

	// Founder account - receives 10% (20M HEZ)
	// SS58: 5Fhjq3KmYHgChQ7mfaRGz3hotzC1XTSsGXK8HChaid5sUrNS
	let founder_account: AccountId =
		hex!("a0f36b1ed6006a5ed8e492a1a5c5820cec6cb6feba17282f0bd41faacc1f8c12").into();

	// Zagros's root key -- a separate account, not the founder's. See the `SudoConfig` note
	// below for why a testnet keeps its own.
	//
	// It is derived here rather than inline in `SudoConfig` so the key that receives
	// `HEZ_SUDO_FUNDING` and the key that holds root are the same one by construction. Written
	// twice, they could drift, and the failure would be silent: a funded stranger and a
	// penniless root.
	let sudo_account: AccountId =
		hex!("fe5ff27956998b38004d1c49eb4ef1f1cd8d11bd4c89d3a8c12c00aa6fd5ee15").into();

	// The founding office: holder of `Tiki::Serok` on the People chain, funded on all three.
	//
	// It is declared on the relay because the relay is where the founder's line is computed,
	// and the carve-out has to be subtracted exactly once. The People chain names the same
	// account in `TikiConfig::founding_government`; the two are the same key by the address
	// below, and `//zagros//office//serok` in res/genesis/zagros/zagros-wallets.json is where it comes from.
	// SS58: 5FP4tMpDaoURCktetrc7LeCm8cncHdE78L5L3CNDVX5hZrJ2
	let serok_account: AccountId =
		hex!("92b5e877ed42d604c921154f456dd2effe85991d07c1577b9709beb7dee41119").into();

	// There is no airdrop account here any more, and that is the fix rather than an omission.
	// It used to hold 40M HEZ that nothing in the tree ever read: `Claims` is wired but its
	// genesis list is empty, and Claims pays Ethereum-signed claims out of newly minted funds
	// anyway, so it never touched this balance. The only way to distribute it was for whoever
	// held the key to send transfers by hand.
	//
	// The 40M is minted into the Asset Hub's `AirdropPot` instead -- a keyless treasury
	// instance, spendable only by the People chain, two signatures under a million HEZ and
	// three above it. No key holds it, so none can be lost or leaked, and no post-launch
	// transfer has to be remembered.

	// ==========================================================================
	// INITIAL VALIDATORS - four
	//
	// Four, not the twenty-one Pezkuwichain seats, and the number is decided here rather
	// than by starting fewer nodes. This relay has no staking pallet -- elections live on
	// the Asset Hub -- so the genesis authority set is exactly what `SessionConfig` lists.
	// Seat twenty-one and run four and GRANDPA never finalises: four is under a fifth of
	// the set and the threshold is two thirds.
	//
	// Four rather than two because two makes the threshold two: a single restart stops
	// finality, so there is no maintenance window. At four the threshold is three and one
	// node can go down.
	//
	// Generated by `emit_relay_authorities.py --count 4` from the Zagros wallet set, which
	// holds twenty-one; the remaining seventeen are spare rather than missing.
	// ==========================================================================
	let initial_authorities: Vec<(
		AccountId,
		AccountId,
		BabeId,
		GrandpaId,
		ValidatorId,
		AssignmentId,
		AuthorityDiscoveryId,
		BeefyId,
	)> = Vec::from([
		(
			// Validator 01 (5Gbb57WXHVrtVG6ozytVjAm9BCg1sNdBLLmtR1UmVcTm2UJB)
			hex!("c87eb313036e491d0b5c7b0777e89e84b1259191f434977acc47270c76754803").into(),
			hex!("52407c5c2f729c9637479999bacedf5ecde25e6f1f210c784964fdecc98b3850").into(),
			hex!("746f4eee0a4272db06bba47fdd9ed400bd9d33d2201fdc42b72ebab9a8ab0b2b")
				.unchecked_into(),
			hex!("8d999d5795b1b925ae8c8ea8e3c3f5d0b83cdcd48a828587b8a12db561f23841")
				.unchecked_into(),
			hex!("700fd76572b1fca1efba093b3b58e2d2feca4240ac38156b8273ad18f71d644a")
				.unchecked_into(),
			hex!("a04f2696209fc3d68541873eeb5ea5c9481966a8ae0917f770f2a81086fd0a2d")
				.unchecked_into(),
			hex!("e64c61be956d9535ec0db95a7cf9d7bdf90f5430fd9745a2271157a0b1368d7d")
				.unchecked_into(),
			// BEEFY is ecdsa: 33 compressed bytes, not an AccountId
			hex!("038dc15e2d91f12e2da4fcbc9f6f50df286443c3b134fa07154f24adc4a35add79")
				.unchecked_into(),
		),
		(
			// Validator 02 (5ED8FZU9u2xDYqdT2gX1p9QM96ivmCPTRMmNXT3Z9jSGkmQR)
			hex!("5ee48ccb625f4bbc567a535fc9afcda4609df861a3320d1910d99ec90e97eb65").into(),
			hex!("eaec3a7618960ab351c247c4d7a1b66f1e6481ddfe4c4a31e5fd71ef7e61917c").into(),
			hex!("58d1961601286709f5881ad74470979da6fb46bfced790f867699406a8fc6a6b")
				.unchecked_into(),
			hex!("bdc3feef9c3c9f6691581db9ba742c2ab1d32a7a7a02443d51bf1cf46e94fdd1")
				.unchecked_into(),
			hex!("c460392d5a5f645c0cfe7ccb18d92eb73cff220d6f4c1895493759afd4a30a6a")
				.unchecked_into(),
			hex!("966c1394a7ec07e7737b1645f29ec1228ac90ec7455e8ea936e014ee96dda834")
				.unchecked_into(),
			hex!("6a269400ea93792c187348da0aa39fd067f4114d221b31af8f6230be5bebc717")
				.unchecked_into(),
			// BEEFY is ecdsa: 33 compressed bytes, not an AccountId
			hex!("03aba644665a0e35f7ec9fa6b710bacda721c818d2cefab7004b0e22137c9e747c")
				.unchecked_into(),
		),
		(
			// Validator 03 (5Dkd9PhMvuvYGSQmfBrqeH2F8FVnmaQ1MW8pM5Fe5MmhnjBU)
			hex!("4aae3051a6d781b8e25f9cace9488aacb31afc2a9e2a03120f52767bb0e8a908").into(),
			hex!("4afeeb5b2f7b7b5bf6963a97d451729327fcd02c816cb04939c36471758d9557").into(),
			hex!("6eef96d024a9c8a37ad485289e405882bbdfeb5c05c7be90aa8d3f7a67728b34")
				.unchecked_into(),
			hex!("97c9acdf6049bbbe3469cbef37ff8e299fe2e9d22eaeb2f09998f3f805540767")
				.unchecked_into(),
			hex!("002edd41eac61588ad360ba4fd6f7b4631f38e17a2acac0487c9ea689437456a")
				.unchecked_into(),
			hex!("62ab60c4087087a260ffd2cd0c74d4d2da33e9331e9357962298e7cdfaf4747a")
				.unchecked_into(),
			hex!("806bde0f35c591028a1e5ff2924915637460d02080cb2fdc19296a28fd2a0c2d")
				.unchecked_into(),
			// BEEFY is ecdsa: 33 compressed bytes, not an AccountId
			hex!("03b9664d708ddced935acf5b8b4d67a4dae68b372ada17589e464f5b8af5a3c156")
				.unchecked_into(),
		),
		(
			// Validator 04 (5HYNdbYjhvZaFUvtZK2q8MqQL1F46jccH1eRL5TXnemNaJZQ)
			hex!("f24751f6eeb86f2636cbf9679fcb8aacc6cf5e266c7f472505c9173fdc3b5458").into(),
			hex!("244b0b47c1b627b28a05531cb5d76539bb5a0bc6c9f0c51cd6a22403cdb38e6d").into(),
			hex!("d6e5a2fad0c8fe7bf656bafceee4e5019fda7d7bce94604a605cdf6a21634e51")
				.unchecked_into(),
			hex!("a47126f0b1da217ba52f9d7b039d489f55c16c7d465068eefa13881eb4b8dd78")
				.unchecked_into(),
			hex!("9492aec0d4e38e920ebed4d274df6fe026dceab04b6652b8536dc51db299d223")
				.unchecked_into(),
			hex!("6e218a3c2e5d2140174996a7046c1ca9dbb58829cd2c268e6a07108fcd0cb713")
				.unchecked_into(),
			hex!("c6c2ba4c04c5157169d3e6e5c4575222cbc71b3c8a3136c469c9faf72a76a139")
				.unchecked_into(),
			// BEEFY is ecdsa: 33 compressed bytes, not an AccountId
			hex!("0337f726c06697901ca27f0e6ba2b17ad3174dd19210589e7741937890329b31a5")
				.unchecked_into(),
		),
	]);

	// What the validators are funded with, taken out of the treasury's share rather than added
	// beside it.
	//
	// It used to be added: the four allocations summed to 200M and then every validator got
	// `STASH * 2` on top, so genesis actually minted 200,000,800 HEZ here and 200,004,200 on
	// Pezkuwichain. `hez_allocations_sum_to_200m` did not see it -- it adds four constants,
	// and the constants were right; what was wrong was the sentence beside them saying the
	// constants are the genesis supply. Two hundred million is a claim this project makes in
	// public, so the arithmetic is made to match the claim rather than the claim relaxed to
	// match the arithmetic.
	//
	// The treasury pays because bootstrapping the validators is what a state treasury is for,
	// and because it is the only allocation here big enough not to notice.
	// Divided out of the constant rather than multiplied up from a count, so seating another
	// validator moves nobody else's share and the Asset Hub's subtraction stays correct.
	let validator_funding: u128 = zagros_runtime_constants::currency::HEZ_VALIDATOR_FUNDING;
	let validator_count = initial_authorities.len() as u128;
	let per_validator: u128 = validator_funding / validator_count;
	// Integer division leaves a remainder whenever the count does not divide the constant, and
	// dropping it would mint less than two hundred million. The first validator carries it.
	let first_validator_extra: u128 = validator_funding - per_validator * validator_count;

	// The XCM checking account's seed.
	//
	// `TeleportTracking` is `Some((CheckAccount::get(), MintLocation::Local))` here, so HEZ
	// that leaves for a teyrchain is held in this account rather than burned, and HEZ coming
	// back is released from it. An empty account therefore does not mean "nothing has moved";
	// it means nothing *can* move back, and the teleport is refused. That refusal is correct
	// and it is what two relay-side tests assert -- which is why this is a genesis matter and
	// not something to notice in production.
	//
	// The size is derived, not chosen. The rule: the seed must cover the most that could ever
	// come back, which is the HEZ in circulation on the other chains. At genesis that is the
	// airdrop pot and the presale pot, both minted on the Asset Hub -- everything the relay
	// does not mint itself. Writing a round number here instead would make the testnet
	// rehearse a flow the mainnet then fails, which is the whole reason a rehearsal exists.
	//
	// This is a mirror rather than new supply: the same HEZ is represented on the Asset Hub
	// and escrowed here, exactly as a teleport out would have left it. Governance is not
	// distorted by the size because `MaxTurnout` reads `VotableIssuance`, which is active
	// issuance minus this account.
	//
	// Two of the founding office's three budgets are held off this chain -- one on the Asset
	// Hub, one on People -- so the escrow covers them too. Without this the seed would be
	// short by exactly what those two chains mint, and the first teleport home of that size
	// would be refused with nothing on either chain saying why.
	let checking_account_seed: u128 = HEZ_AIRDROP_ALLOCATION + HEZ_PRESALE_ALLOCATION + HEZ_TREASURY_ALLOCATION
			- zagros_runtime_constants::currency::HEZ_VALIDATOR_FUNDING
			+ 2 * zagros_runtime_constants::currency::HEZ_FOUNDING_OFFICE_FUNDING
			+ zagros_runtime_constants::currency::HEZ_ACCUMULATION_PEOPLE
			// The collators' pots on the Asset Hub and on People, minted there.
			+ zagros_runtime_constants::currency::HEZ_COLLATOR_POT_CARVE_OUT
			// The genesis validators' stakes are held on the Asset Hub too (spec K5).
			+ zagros_runtime_constants::currency::HEZ_GENESIS_STAKE_CARVE_OUT;
	let checking_account: AccountId = crate::XcmPallet::check_account();

	build_struct_json_patch!(RuntimeGenesisConfig {
		balances: BalancesConfig {
			balances: vec![
				// HEZ Genesis Distribution (200M Total)
				// The airdrop's 40M is not here. It is minted straight into the Asset Hub's
				// airdrop pot, a keyless treasury instance -- so no key ever holds it and no
				// manual transfer has to be remembered after launch. See
				// `HEZ_AIRDROP_ALLOCATION`'s comment and the Asset Hub's `AirdropPot`.
				// 10% = 20M HEZ, less the fee budget carved out for root below.
				(
					founder_account.clone(),
					HEZ_FOUNDER_ALLOCATION
						- zagros_runtime_constants::currency::HEZ_SUDO_FUNDING
						- zagros_runtime_constants::currency::HEZ_FOUNDING_OFFICE_CARVE_OUT
						- zagros_runtime_constants::currency::HEZ_ACCUMULATION_CARVE_OUT
						- zagros_runtime_constants::currency::HEZ_COLLATOR_POT_CARVE_OUT
						// The genesis validators' stakes, minted and bonded on the Asset Hub.
						- zagros_runtime_constants::currency::HEZ_GENESIS_STAKE_CARVE_OUT,
				),
				// Root's fee budget. Carved out of the founder's share, not added to it, so the
				// genesis total is untouched -- the same shape as `HEZ_VALIDATOR_FUNDING` coming
				// out of the treasury's. Without it the first `sudo` call cannot pay its fee and
				// the chain launches ungovernable; measured on 2026-09-14, when registering the
				// teyrchains needed a hand transfer before it would go through.
				(sudo_account.clone(), zagros_runtime_constants::currency::HEZ_SUDO_FUNDING,),
				// The founding office's fee budget on this chain. Two more like it are minted
				// on the Asset Hub and on People; all three come out of the founder's line
				// above through `HEZ_FOUNDING_OFFICE_CARVE_OUT`, and the two that are held
				// elsewhere are escrowed in `checking_account_seed` below. Nothing is added
				// to the supply and nothing is taken from anyone but the founder.
				(
					serok_account.clone(),
					zagros_runtime_constants::currency::HEZ_FOUNDING_OFFICE_FUNDING,
				),
				// The accumulation account, funded to its existential deposit so a fee smaller
				// than that deposit is kept rather than refused and burned. Out of the founder's
				// line through `HEZ_ACCUMULATION_CARVE_OUT`, like the office budgets; People's
				// twin is minted there and escrowed below.
				(
					pezpallet_accumulate_and_forward::Pezpallet::<crate::Runtime>::accumulation_account(),
					zagros_runtime_constants::currency::HEZ_ACCUMULATION_RELAY,
				),
				// The treasury's 40M is not here either. It is minted into the account the
				// Asset Hub's treasury pallet pays from -- see `HEZ_TREASURY_ALLOCATION`. What
				// stays on this side of it is the validator funding, below.
				// Escrow for what the Asset Hub holds -- see `checking_account_seed`.
				(checking_account, checking_account_seed),
			]
			.into_iter()
			// The validators' stashes, divided out of `HEZ_VALIDATOR_FUNDING` rather than
			// added on top of the allocations -- see the constant's own comment.
			.chain(initial_authorities.iter().enumerate().map(|(i, x)| {
				(
					x.0.clone(),
					if i == 0 { per_validator + first_validator_extra } else { per_validator },
				)
			}))
			.collect::<Vec<_>>(),
		},
		session: SessionConfig {
			keys: initial_authorities
				.iter()
				.map(|x| (
					x.0.clone(),
					x.0.clone(),
					pezkuwichain_session_keys(
						x.2.clone(),
						x.3.clone(),
						x.4.clone(),
						x.5.clone(),
						x.6.clone(),
						x.7.clone(),
					)
				))
				.collect::<Vec<_>>(),
		},
		babe: BabeConfig { epoch_config: BABE_GENESIS_EPOCH_CONFIG },
		// Zagros's own root key: 5HpEXEim6dogBSXRmWEzXXNjFeS97EYRVsfSpyfGBhGfpn4x
		//
		// This was Alice, and the reasoning was that every developer already holds her key and
		// a testnet has nothing to protect from them. The second half of that sentence is why
		// it was wrong: every developer holds her key, and so does everyone else. On a network
		// anyone can reach, Alice as root means anyone can upgrade the runtime, mint, or halt
		// the chain. Upstream draws the line in the same place -- its public testnet's sudo is
		// a real address, and Alice belongs to `dev` and `local`, which keep her below.
		//
		// The rehearsal argument is the stronger one. Mainnet's root is a key somebody guards,
		// and retiring sudo is a step this chain exists to practise; neither can be practised
		// with a key the world has. Held with the rest of the Zagros wallet set.
		sudo: SudoConfig { key: Some(sudo_account) },
		configuration: ConfigurationConfig { config: default_teyrchains_host_configuration() },
		registrar: RegistrarConfig { next_free_para_id: pezkuwi_primitives::LOWEST_PUBLIC_ID },
		staking_ah_client: StakingAhClientConfig {
			operating_mode: pezpallet_staking_async_ah_client::OperatingMode::Active,
			..Default::default()
		},
	})
}

// ============================================================================
// MAINNET SIMULATION PRESET - For local upgrade testing with real sudo key
// ============================================================================
//
// 2 validators: mainnet's Validator_01 and Validator_02, session keys included, each loaded
// into a local keystore from its own phrase (never the master's)
// Sudo = real founder account (requires SUDO_MNEMONIC at runtime)
// NO Alice/Bob — tests the exact upgrade path used on mainnet
//
fn pezkuwichain_mainnet_simulation_genesis() -> serde_json::Value {
	use hex_literal::hex;
	use pezsp_core::crypto::UncheckedInto;

	// Real founder account -- the new mainnet founder, generated 2026-09-15.
	// SS58: 5DPA5ctyUhFZcLoqNj11w1xEn3QqtDSmUjk4L6YxQNBWiDxS
	let founder_account: AccountId =
		hex!("3a4eed1ba224f6d76dec6f24da10b850248dc8db5e8de7effcaf25bea977fe7f").into();

	// 2 validators — real mainnet Validator_01 and Validator_02 keys, the same tuples as
	// `pezkuwichain_genesis_config`. Their session phrases are kept off-repository, one per key.
	let initial_authorities: Vec<(
		AccountId,
		AccountId,
		BabeId,
		GrandpaId,
		ValidatorId,
		AssignmentId,
		AuthorityDiscoveryId,
		BeefyId,
	)> = Vec::from([
		(
			// Validator 01 (5G4e6KKUViiwUp6qPgvdqNxwtaGM7LzYB2KVr9bXMjJAfMDF)
			hex!("b0e442bf467ef368a9247474bf1a97a1c08ad9213673e3180fdab407a758ac3c").into(),
			hex!("10aec0daa42782e62b375845a5a496d6943a3b28c0d8803c12df0be24a641d22").into(),
			hex!("4e261f75a97625fe1d4258ae7671c1aeb77d29022282c235f8b25ff721f6de47")
				.unchecked_into(),
			hex!("12359b7c659f93473a8cdc9f236a4c9dab90dce478ef5a21d4a8be9587552565")
				.unchecked_into(),
			hex!("94f3bd94986d886db66743988c679be0f6d134bc10ec99809e577f788a490543")
				.unchecked_into(),
			hex!("3aa9fdea783b84df2f3a5b1024720de6b781c2df5e2bf65aa6794271c9a22874")
				.unchecked_into(),
			hex!("985b961a9fec7c232e90a609f908addb6129b3883da5b6b281b92bfe1cbbbf16")
				.unchecked_into(),
			// BEEFY is ecdsa: 33 compressed bytes, not an AccountId
			hex!("02507df6ce8f663ea68a3ea29da7ac1fda8dd467461f07d1afefa67b7969f1a59f")
				.unchecked_into(),
		),
		(
			// Validator 02 (5E5239nsL71Qb2MUmPwPtUM8pLb1Md4KkNBajmJ6wAHQwZP1)
			hex!("58b5ab34bfef86ccd2fda24b4b4034d8e77f03e24b19c810b1d3025456036806").into(),
			hex!("9cb78ac63399b9257d8ccb5a4fd0160e251f971b0ca5d4a8fb98d196e4b7721a").into(),
			hex!("8a1d0c705d1dd6e08bd3f75e4da1567a03b53baf26286b3db033f11cce4de327")
				.unchecked_into(),
			hex!("be0362dbef8ed5a21686a324ddf78575e09fe619944fa26fa79664888631034e")
				.unchecked_into(),
			hex!("84141c4692dda61075de310540ec4bde2d59508b8c58d6f1218442540ff88704")
				.unchecked_into(),
			hex!("e4226d2d23e1ace8ba9b4204a2fa3e9d416bd40349991f3c51aa92f3e54c9466")
				.unchecked_into(),
			hex!("8216ddb36f2229edc194f29fd87dee7777f24b09d749dce381f54fa9d2f2b30a")
				.unchecked_into(),
			// BEEFY is ecdsa: 33 compressed bytes, not an AccountId
			hex!("026e1a3e151b57fe4cffb9967c9c816ecc227ae13633400937b02faea2cc6ea998")
				.unchecked_into(),
		),
	]);

	const STASH: u128 = 100 * HEZ;

	build_struct_json_patch!(RuntimeGenesisConfig {
		balances: BalancesConfig {
			balances: vec![
				// Founder gets enough balance to pay for upgrades + testing
				(founder_account.clone(), 1_000_000 * HEZ),
			]
			.into_iter()
			.chain(initial_authorities.iter().map(|x| (x.0.clone(), STASH * 2)))
			.collect::<Vec<_>>(),
		},
		session: SessionConfig {
			keys: initial_authorities
				.iter()
				.map(|x| {
					(
						x.0.clone(),
						x.0.clone(),
						pezkuwichain_session_keys(
							x.2.clone(),
							x.3.clone(),
							x.4.clone(),
							x.5.clone(),
							x.6.clone(),
							x.7.clone(),
						),
					)
				})
				.collect::<Vec<_>>(),
		},
		babe: BabeConfig { epoch_config: BABE_GENESIS_EPOCH_CONFIG },
		// Mainnet's root is its signers' 2-of-3 multisig now (`pezkuwichain_runtime_constants::
		// genesis::SUDO_MULTISIG`), not the founder's key and not one key. A simulation that
		// keeps an old shape rehearses a chain that no longer exists.
		// SS58: 5FkoDQZX5cd9vQBzaf2zAqSrE99j91Sman3cdZvjKDC3rzrD
		sudo: SudoConfig {
			key: Some(
				hex!("a3488d3aade054ace7500f51c3db8c0bfb1fe633a9ec227dd75615bbac448f95").into(),
			),
		},
		configuration: ConfigurationConfig { config: default_teyrchains_host_configuration() },
		registrar: RegistrarConfig { next_free_para_id: pezkuwi_primitives::LOWEST_PUBLIC_ID },
		staking_ah_client: StakingAhClientConfig {
			operating_mode: pezpallet_staking_async_ah_client::OperatingMode::Active,
			..Default::default()
		},
	})
}

/// Provides the JSON representation of predefined genesis config for given `id`.
pub fn get_preset(id: &PresetId) -> Option<Vec<u8>> {
	use preset_names::*;
	let patch = match id.as_ref() {
		// ====================================================================
		// GENESIS PRESET - For mainnet with HEZ distribution
		// ====================================================================
		PRESET_GENESIS => pezkuwichain_genesis_config(),

		// ====================================================================
		// LOCAL TESTNET PRESET - For local multi-node testing
		// ====================================================================
		pezsp_genesis_builder::LOCAL_TESTNET_RUNTIME_PRESET => pezkuwichain_local_testnet_genesis(),

		// ====================================================================
		// DEV PRESET - For single-node development
		// ====================================================================
		pezsp_genesis_builder::DEV_RUNTIME_PRESET => pezkuwichain_development_config_genesis(),

		// ====================================================================
		// VERSI LOCAL TESTNET - Extended local testing
		// ====================================================================
		"versi_local_testnet" => versi_local_testnet_genesis(),

		// ====================================================================
		// MAINNET SIMULATION - Local upgrade testing with real sudo key
		// ====================================================================
		"mainnet_simulation" => pezkuwichain_mainnet_simulation_genesis(),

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
		PresetId::from(pezsp_genesis_builder::LOCAL_TESTNET_RUNTIME_PRESET),
		PresetId::from(pezsp_genesis_builder::DEV_RUNTIME_PRESET),
		PresetId::from("versi_local_testnet"),
		PresetId::from("mainnet_simulation"),
	]
}
