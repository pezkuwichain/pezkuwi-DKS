// This file is part of Pezcumulus.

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

//! Tests for the Pezkuwichain Assets Hub chain.

extern crate alloc;

use alloy_core::{
	primitives::U256,
	sol_types::{sol_data, SolType},
};
use asset_hub_pezkuwichain_runtime::{
	xcm_config,
	xcm_config::{
		bridging, CheckingAccount, GovernanceLocation, LocationToAccountId, StakingPot,
		TokenLocation, TrustBackedAssetsPalletLocation, UniquesConvertedConcreteId,
		UniquesPalletLocation, XcmConfig,
	},
	AllPalletsWithoutSystem, AssetConversion, AssetDeposit, Assets, Balances, Block,
	CollatorSelection, ExistentialDeposit, ForeignAssets, ForeignAssetsInstance,
	MetadataDepositBase, MetadataDepositPerByte, PezkuwiXcm, Revive, Runtime, RuntimeCall,
	RuntimeEvent, RuntimeOrigin, SessionKeys, TeyrchainSystem, ToZagrosXcmRouterInstance,
	TrustBackedAssetsInstance, Uniques, WeightToFee, XcmpQueue,
};
use asset_test_pezutils::{
	test_cases_over_bridge::TestBridgingConfig, CollatorSessionKey, CollatorSessionKeys,
	ExtBuilder, GovernanceOrigin, SlotDurations,
};
use codec::{Decode, Encode};
use hex_literal::hex;
use pezframe_support::{
	assert_err, assert_noop, assert_ok, parameter_types,
	traits::{
		fungible::{self, Inspect, Mutate},
		fungibles::{
			self, Create, Inspect as FungiblesInspect, InspectEnumerable, Mutate as FungiblesMutate,
		},
		tokens::asset_ops::{
			common_strategies::{Bytes, Owner},
			Inspect as InspectUniqueAsset,
		},
		ContainsPair,
	},
	weights::{Weight, WeightToFee as WeightToFeeT},
};
use pezpallet_revive::{
	test_utils::builder::{BareInstantiateBuilder, Contract},
	Code, TransactionLimits,
};
use pezpallet_revive_fixtures::{compile_module, compile_module_with_type, FixtureType};
use pezpallet_uniques::{asset_ops::Item, asset_strategies::Attribute};
use pezsp_consensus_aura::SlotDuration;
use pezsp_core::crypto::Ss58Codec;
use pezsp_runtime::{traits::MaybeEquivalence, MultiAddress};
use std::convert::Into;
use testnet_teyrchains_constants::pezkuwichain::{consensus::*, currency::UNITS};
use teyrchains_common::{AccountId, AssetIdForTrustBackedAssets, AuraId, Balance};
use xcm::{
	latest::{
		prelude::{Assets as XcmAssets, *},
		ZAGROS_GENESIS_HASH,
	},
	VersionedXcm,
};
use xcm_builder::{
	unique_instances::UniqueInstancesAdapter as NewNftAdapter, MatchInClassInstances, NoChecking,
	NonFungiblesAdapter as OldNftAdapter, WithLatestLocationConverter,
};
use xcm_executor::traits::{JustTry, TransactAsset, WeightTrader};
use xcm_runtime_pezapis::conversions::LocationToAccountHelper;

const ALICE: [u8; 32] = [1u8; 32];
const BOB: [u8; 32] = [2u8; 32];
const SOME_ASSET_ADMIN: [u8; 32] = [5u8; 32];

/// The three ERC20 fixtures, compiled from their Solidity rather than read as bytes.
///
/// They used to be `include_bytes!` of three `.polkavm` blobs checked in beside their sources,
/// and nothing in the tree built them. Editing the `.sol` left the blob untouched, so the test
/// went on passing against the old binary and said nothing -- and `fake_erc20.polkavm` had no
/// source at all, a binary in the tree that nobody could regenerate or read.
///
/// `compile_module_with_type` is what the rest of the fixtures already use, and the crate
/// already requires resolc to build its other thirty contracts, so this costs no new tooling.
fn erc20_code(name: &str) -> Vec<u8> {
	compile_module_with_type(name, FixtureType::Resolc)
		.unwrap_or_else(|e| panic!("compiling {name}: {e}"))
		.0
}

parameter_types! {
	pub Governance: GovernanceOrigin<RuntimeOrigin> = GovernanceOrigin::Location(GovernanceLocation::get());
}

type AssetIdForTrustBackedAssetsConvert =
	pez_assets_common::AssetIdForTrustBackedAssetsConvert<TrustBackedAssetsPalletLocation>;

type RuntimeHelper = asset_test_pezutils::RuntimeHelper<Runtime, AllPalletsWithoutSystem>;

fn collator_session_key(account: [u8; 32]) -> CollatorSessionKey<Runtime> {
	CollatorSessionKey::new(
		AccountId::from(account),
		AccountId::from(account),
		SessionKeys { aura: AuraId::from(pezsp_core::sr25519::Public::from_raw(account)) },
	)
}

fn collator_session_keys() -> CollatorSessionKeys<Runtime> {
	CollatorSessionKeys::default().add(collator_session_key(ALICE))
}

fn slot_durations() -> SlotDurations {
	SlotDurations {
		relay: SlotDuration::from_millis(RELAY_CHAIN_SLOT_DURATION_MILLIS.into()),
		para: SlotDuration::from_millis(SLOT_DURATION),
	}
}

/// Build a bare_instantiate call.
fn bare_instantiate(origin: &AccountId, code: Vec<u8>) -> BareInstantiateBuilder<Runtime> {
	let origin = RuntimeOrigin::signed(origin.clone());
	BareInstantiateBuilder::<Runtime>::bare_instantiate(origin, Code::Upload(code))
}

#[test]
fn test_buy_and_refund_weight_in_native() {
	ExtBuilder::<Runtime>::default()
		.with_collators(vec![AccountId::from(ALICE)])
		.with_session_keys(vec![(
			AccountId::from(ALICE),
			AccountId::from(ALICE),
			SessionKeys { aura: AuraId::from(pezsp_core::sr25519::Public::from_raw(ALICE)) },
		)])
		.build()
		.execute_with(|| {
			let bob: AccountId = SOME_ASSET_ADMIN.into();
			let staking_pot = CollatorSelection::account_id();
			let native_location = TokenLocation::get();
			let initial_balance = 200 * UNITS;

			assert_ok!(Balances::mint_into(&bob, initial_balance));
			assert_ok!(Balances::mint_into(&staking_pot, initial_balance));

			// keep initial total issuance to assert later.
			let total_issuance = Balances::total_issuance();

			// prepare input to buy weight.
			let weight = Weight::from_parts(4_000_000_000, 0);
			let fee = WeightToFee::weight_to_fee(&weight);
			let extra_amount = 100;
			let ctx = XcmContext { origin: None, message_id: XcmHash::default(), topic: None };
			let payment: Asset = (native_location.clone(), fee + extra_amount).into();

			// AssetsInHolding no longer converts from an Asset: it carries imbalances now, so the
			// payment has to come out of a real account.
			let bob_location: Location =
				Junction::AccountId32 { network: None, id: bob.clone().into() }.into();
			let payment_holding =
				<XcmConfig as xcm_executor::Config>::AssetTransactor::withdraw_asset(
					&payment,
					&bob_location,
					Some(&ctx),
				)
				.expect("Failed to withdraw payment");

			// init trader and buy weight.
			let mut trader = <XcmConfig as xcm_executor::Config>::Trader::new();
			let unused_asset =
				trader.buy_weight(weight, payment_holding, &ctx).expect("Expected Ok");

			// assert.
			let unused_amount = unused_asset
				.fungible
				.get(&native_location.clone().into())
				.map_or(0, |a| a.amount());
			assert_eq!(unused_amount, extra_amount);
			assert_eq!(Balances::total_issuance(), total_issuance);

			// prepare input to refund weight.
			let refund_weight = Weight::from_parts(1_000_000_000, 0);
			let refund = WeightToFee::weight_to_fee(&refund_weight);

			// refund.
			let actual_refund = trader.refund_weight(refund_weight, &ctx).unwrap();
			let actual_refund_amount = actual_refund
				.fungible
				.get(&native_location.clone().into())
				.map_or(0, |a| a.amount());
			assert_eq!(actual_refund_amount, refund);

			// assert.
			assert_eq!(Balances::balance(&staking_pot), initial_balance);
			// only after `trader` is dropped we expect the fee to be resolved into the treasury
			// account.
			drop(trader);
			assert_eq!(Balances::balance(&staking_pot), initial_balance + fee - refund);
			// Unchanged, not raised by the fee. The fee is *moved* -- withdrawn from the payer
			// and deposited to the pot -- so nothing is created by charging it. The old
			// expectation came from the holding model this file was half-migrated away from,
			// where a trader's fee appeared out of the accounting rather than out of an
			// account, and a fee that inflates the supply is the last thing a fixed-supply
			// chain should assert as correct.
			assert_eq!(Balances::total_issuance(), total_issuance);
		})
}

#[test]
fn test_buy_and_refund_weight_with_swap_local_asset_xcm_trader() {
	ExtBuilder::<Runtime>::default()
		.with_collators(vec![AccountId::from(ALICE)])
		.with_session_keys(vec![(
			AccountId::from(ALICE),
			AccountId::from(ALICE),
			SessionKeys { aura: AuraId::from(pezsp_core::sr25519::Public::from_raw(ALICE)) },
		)])
		.build()
		.execute_with(|| {
			let bob: AccountId = SOME_ASSET_ADMIN.into();
			let staking_pot = CollatorSelection::account_id();
			let asset_1: u32 = 1;
			let native_location = TokenLocation::get();
			let asset_1_location =
				AssetIdForTrustBackedAssetsConvert::convert_back(&asset_1).unwrap();
			// bob's initial balance for native and `asset1` assets.
			let initial_balance = 200 * UNITS;
			// liquidity for both arms of (native, asset1) pool.
			let pool_liquidity = 100 * UNITS;

			// init asset, balances and pool.
			assert_ok!(<Assets as Create<_>>::create(asset_1, bob.clone(), true, 10));

			assert_ok!(Assets::mint_into(asset_1, &bob, initial_balance));
			assert_ok!(Balances::mint_into(&bob, initial_balance));
			assert_ok!(Balances::mint_into(&staking_pot, initial_balance));

			assert_ok!(AssetConversion::create_pool(
				RuntimeHelper::origin_of(bob.clone()),
				Box::new(Location::try_from(native_location.clone()).expect("conversion works")),
				Box::new(Location::try_from(asset_1_location.clone()).expect("conversion works"))
			));

			assert_ok!(AssetConversion::add_liquidity(
				RuntimeHelper::origin_of(bob.clone()),
				Box::new(Location::try_from(native_location.clone()).expect("conversion works")),
				Box::new(Location::try_from(asset_1_location.clone()).expect("conversion works")),
				pool_liquidity,
				pool_liquidity,
				1,
				1,
				bob.clone(),
			));

			// keep initial total issuance to assert later.
			let asset_total_issuance = Assets::total_issuance(asset_1);
			let native_total_issuance = Balances::total_issuance();

			// prepare input to buy weight.
			let weight = Weight::from_parts(4_000_000_000, 0);
			let fee = WeightToFee::weight_to_fee(&weight);
			let asset_fee =
				AssetConversion::get_amount_in(&fee, &pool_liquidity, &pool_liquidity).unwrap();
			let extra_amount = 100;
			let ctx = XcmContext { origin: None, message_id: XcmHash::default(), topic: None };
			let payment: Asset = (asset_1_location.clone(), asset_fee + extra_amount).into();

			// AssetsInHolding no longer converts from an Asset: it carries imbalances now, so the
			// payment has to come out of a real account.
			let bob_location: Location =
				Junction::AccountId32 { network: None, id: bob.clone().into() }.into();
			let payment_holding =
				<XcmConfig as xcm_executor::Config>::AssetTransactor::withdraw_asset(
					&payment,
					&bob_location,
					Some(&ctx),
				)
				.expect("Failed to withdraw payment");

			// init trader and buy weight.
			let mut trader = <XcmConfig as xcm_executor::Config>::Trader::new();
			let unused_asset =
				trader.buy_weight(weight, payment_holding, &ctx).expect("Expected Ok");

			// assert.
			let unused_amount = unused_asset
				.fungible
				.get(&asset_1_location.clone().into())
				.map_or(0, |a| a.amount());
			assert_eq!(unused_amount, extra_amount);
			// Unchanged: the fee is taken from the payer and swapped, not minted. See the
			// note on the native trader above -- the `+ fee` expectations are leftovers from
			// the holding model this file was half-migrated away from.
			assert_eq!(Assets::total_issuance(asset_1), asset_total_issuance);

			// prepare input to refund weight.
			let refund_weight = Weight::from_parts(1_000_000_000, 0);
			let refund = WeightToFee::weight_to_fee(&refund_weight);
			let (reserve1, reserve2) = AssetConversion::get_reserves(
				Location::try_from(native_location).expect("conversion works"),
				Location::try_from(asset_1_location.clone()).expect("conversion works"),
			)
			.unwrap();
			let asset_refund =
				AssetConversion::get_amount_out(&refund, &reserve1, &reserve2).unwrap();

			// refund.
			let actual_refund = trader.refund_weight(refund_weight, &ctx).unwrap();
			let actual_refund_amount = actual_refund
				.fungible
				.get(&asset_1_location.clone().into())
				.map_or(0, |a| a.amount());
			assert_eq!(actual_refund_amount, asset_refund);

			// assert.
			assert_eq!(Balances::balance(&staking_pot), initial_balance);
			// only after `trader` is dropped we expect the fee to be resolved into the treasury
			// account.
			drop(trader);
			assert_eq!(Balances::balance(&staking_pot), initial_balance + fee - refund);
			// Unchanged: the fee is taken from the payer and swapped, not minted. See the
			// note on the native trader above -- the `+ fee` expectations are leftovers from
			// the holding model this file was half-migrated away from.
			assert_eq!(Assets::total_issuance(asset_1), asset_total_issuance);
			assert_eq!(Balances::total_issuance(), native_total_issuance);
		})
}

#[test]
fn test_buy_and_refund_weight_with_swap_foreign_asset_xcm_trader() {
	ExtBuilder::<Runtime>::default()
		.with_collators(vec![AccountId::from(ALICE)])
		.with_session_keys(vec![(
			AccountId::from(ALICE),
			AccountId::from(ALICE),
			SessionKeys { aura: AuraId::from(pezsp_core::sr25519::Public::from_raw(ALICE)) },
		)])
		.build()
		.execute_with(|| {
			let bob: AccountId = SOME_ASSET_ADMIN.into();
			let staking_pot = CollatorSelection::account_id();
			let native_location =
				Location::try_from(TokenLocation::get()).expect("conversion works");
			let foreign_location = Location {
				parents: 1,
				interior: (Junction::Teyrchain(1234), Junction::GeneralIndex(12345)).into(),
			};
			// bob's initial balance for native and `asset1` assets.
			let initial_balance = 200 * UNITS;
			// liquidity for both arms of (native, asset1) pool.
			let pool_liquidity = 100 * UNITS;

			// init asset, balances and pool.
			assert_ok!(<ForeignAssets as Create<_>>::create(
				foreign_location.clone(),
				bob.clone(),
				true,
				10
			));

			assert_ok!(ForeignAssets::mint_into(foreign_location.clone(), &bob, initial_balance));
			assert_ok!(Balances::mint_into(&bob, initial_balance));
			assert_ok!(Balances::mint_into(&staking_pot, initial_balance));

			assert_ok!(AssetConversion::create_pool(
				RuntimeHelper::origin_of(bob.clone()),
				Box::new(native_location.clone()),
				Box::new(foreign_location.clone())
			));

			assert_ok!(AssetConversion::add_liquidity(
				RuntimeHelper::origin_of(bob.clone()),
				Box::new(native_location.clone()),
				Box::new(foreign_location.clone()),
				pool_liquidity,
				pool_liquidity,
				1,
				1,
				bob.clone(),
			));

			// keep initial total issuance to assert later.
			let asset_total_issuance = ForeignAssets::total_issuance(foreign_location.clone());
			let native_total_issuance = Balances::total_issuance();

			// prepare input to buy weight.
			let weight = Weight::from_parts(4_000_000_000, 0);
			let fee = WeightToFee::weight_to_fee(&weight);
			let asset_fee =
				AssetConversion::get_amount_in(&fee, &pool_liquidity, &pool_liquidity).unwrap();
			let extra_amount = 100;
			let ctx = XcmContext { origin: None, message_id: XcmHash::default(), topic: None };
			let payment: Asset = (foreign_location.clone(), asset_fee + extra_amount).into();

			// AssetsInHolding no longer converts from an Asset: it carries imbalances now, so the
			// payment has to come out of a real account.
			let bob_location: Location =
				Junction::AccountId32 { network: None, id: bob.clone().into() }.into();
			let payment_holding =
				<XcmConfig as xcm_executor::Config>::AssetTransactor::withdraw_asset(
					&payment,
					&bob_location,
					Some(&ctx),
				)
				.expect("Failed to withdraw payment");

			// init trader and buy weight.
			let mut trader = <XcmConfig as xcm_executor::Config>::Trader::new();
			let unused_asset =
				trader.buy_weight(weight, payment_holding, &ctx).expect("Expected Ok");

			// assert.
			let unused_amount = unused_asset
				.fungible
				.get(&foreign_location.clone().into())
				.map_or(0, |a| a.amount());
			assert_eq!(unused_amount, extra_amount);
			// Unchanged: the fee is taken from the payer and swapped, not minted. See the
			// note on the native trader above -- the `+ fee` expectations are leftovers from
			// the holding model this file was half-migrated away from.
			assert_eq!(
				ForeignAssets::total_issuance(foreign_location.clone()),
				asset_total_issuance
			);

			// prepare input to refund weight.
			let refund_weight = Weight::from_parts(1_000_000_000, 0);
			let refund = WeightToFee::weight_to_fee(&refund_weight);
			let (reserve1, reserve2) =
				AssetConversion::get_reserves(native_location, foreign_location.clone()).unwrap();
			let asset_refund =
				AssetConversion::get_amount_out(&refund, &reserve1, &reserve2).unwrap();

			// refund.
			let actual_refund = trader.refund_weight(refund_weight, &ctx).unwrap();
			let actual_refund_amount = actual_refund
				.fungible
				.get(&foreign_location.clone().into())
				.map_or(0, |a| a.amount());
			assert_eq!(actual_refund_amount, asset_refund);

			// assert.
			assert_eq!(Balances::balance(&staking_pot), initial_balance);
			// only after `trader` is dropped we expect the fee to be resolved into the treasury
			// account.
			drop(trader);
			assert_eq!(Balances::balance(&staking_pot), initial_balance + fee - refund);
			// Unchanged, for the same reason as every other issuance assertion here: the fee
			// moves, it is not created.
			assert_eq!(ForeignAssets::total_issuance(foreign_location), asset_total_issuance);
			assert_eq!(Balances::total_issuance(), native_total_issuance);
		})
}

#[test]
fn test_asset_xcm_take_first_trader_refund_not_possible_since_amount_less_than_ed() {
	ExtBuilder::<Runtime>::default()
		.with_collators(vec![AccountId::from(ALICE)])
		.with_session_keys(vec![(
			AccountId::from(ALICE),
			AccountId::from(ALICE),
			SessionKeys { aura: AuraId::from(pezsp_core::sr25519::Public::from_raw(ALICE)) },
		)])
		.build()
		.execute_with(|| {
			// We need root origin to create a sufficient asset
			// We set existential deposit to be identical to the one for Balances first
			assert_ok!(Assets::force_create(
				RuntimeHelper::root_origin(),
				1.into(),
				AccountId::from(ALICE).into(),
				true,
				ExistentialDeposit::get()
			));

			let mut trader = <XcmConfig as xcm_executor::Config>::Trader::new();
			let ctx = XcmContext { origin: None, message_id: XcmHash::default(), topic: None };

			// Set Alice as block author, who will receive fees
			RuntimeHelper::run_to_block(2, AccountId::from(ALICE));

			// We are going to buy small amount
			let bought = Weight::from_parts(500_000_000u64, 0);

			let asset_location = AssetIdForTrustBackedAssetsConvert::convert_back(&1).unwrap();

			let amount_bought = WeightToFee::weight_to_fee(&bought);

			assert!(
				amount_bought < ExistentialDeposit::get(),
				"we are testing what happens when the amount does not exceed ED"
			);

			let asset: Asset = (asset_location.clone(), amount_bought).into();

			// Mint the asset to alice so the withdraw below has something to take; at least
			// ED, or the mint itself is rejected.
			let mint_amount = amount_bought.max(ExistentialDeposit::get() + 1);
			assert_ok!(Assets::mint(
				RuntimeHelper::origin_of(AccountId::from(ALICE)),
				1.into(),
				AccountId::from(ALICE).into(),
				mint_amount
			));
			let alice_location: Location =
				Junction::AccountId32 { network: None, id: ALICE.into() }.into();
			let asset_holding =
				<XcmConfig as xcm_executor::Config>::AssetTransactor::withdraw_asset(
					&asset,
					&alice_location,
					Some(&ctx),
				)
				.expect("Failed to withdraw asset");

			// Buy weight fails and hands the asset back inside the error.
			let result = trader.buy_weight(bought, asset_holding, &ctx);
			assert!(result.is_err());
			if let Err((returned_asset, xcm_error)) = result {
				assert_eq!(xcm_error, XcmError::TooExpensive);
				// The whole minted amount comes back: withdrawing only `amount_bought` would
				// leave a sub-ED remainder, so the transactor takes the account down.
				assert_eq!(
					returned_asset.fungible.get(&asset_location.into()).map_or(0, |a| a.amount()),
					mint_amount
				);
			}

			// not credited since the ED is higher than this value
			assert_eq!(Assets::balance(1, AccountId::from(ALICE)), 0);

			// We also need to ensure the total supply did not increase
			assert_eq!(Assets::total_supply(1), 0);
		});
}

#[test]
fn test_asset_xcm_trader_not_possible_for_non_sufficient_assets() {
	ExtBuilder::<Runtime>::default()
		.with_collators(vec![AccountId::from(ALICE)])
		.with_session_keys(vec![(
			AccountId::from(ALICE),
			AccountId::from(ALICE),
			SessionKeys { aura: AuraId::from(pezsp_core::sr25519::Public::from_raw(ALICE)) },
		)])
		.build()
		.execute_with(|| {
			// Create a non-sufficient asset with specific existential deposit
			let minimum_asset_balance = 1_000_000_u128;
			assert_ok!(Assets::force_create(
				RuntimeHelper::root_origin(),
				1.into(),
				AccountId::from(ALICE).into(),
				false,
				minimum_asset_balance
			));

			// We first mint enough asset for the account to exist for assets
			assert_ok!(Assets::mint(
				RuntimeHelper::origin_of(AccountId::from(ALICE)),
				1.into(),
				AccountId::from(ALICE).into(),
				minimum_asset_balance
			));

			let mut trader = <XcmConfig as xcm_executor::Config>::Trader::new();
			let ctx = XcmContext { origin: None, message_id: XcmHash::default(), topic: None };

			// Set Alice as block author, who will receive fees
			RuntimeHelper::run_to_block(2, AccountId::from(ALICE));

			// We are going to buy 4e9 weight
			let bought = Weight::from_parts(4_000_000_000u64, 0);

			// lets calculate amount needed
			let asset_amount_needed = WeightToFee::weight_to_fee(&bought);

			let asset_location = AssetIdForTrustBackedAssetsConvert::convert_back(&1).unwrap();

			let asset: Asset = (asset_location.clone(), asset_amount_needed).into();

			// Mint what the withdraw below takes; alice only holds the minimum balance.
			assert_ok!(Assets::mint(
				RuntimeHelper::origin_of(AccountId::from(ALICE)),
				1.into(),
				AccountId::from(ALICE).into(),
				asset_amount_needed
			));
			let alice_location: Location =
				Junction::AccountId32 { network: None, id: ALICE.into() }.into();
			let asset_holding =
				<XcmConfig as xcm_executor::Config>::AssetTransactor::withdraw_asset(
					&asset,
					&alice_location,
					Some(&ctx),
				)
				.expect("Failed to withdraw asset");

			// Make sure again buy_weight does return an error, handing the asset back.
			let result = trader.buy_weight(bought, asset_holding, &ctx);
			assert!(result.is_err());
			if let Err((returned_asset, xcm_error)) = result {
				assert_eq!(xcm_error, XcmError::TooExpensive);
				assert_eq!(
					returned_asset.fungible.get(&asset_location.into()).map_or(0, |a| a.amount()),
					asset_amount_needed
				);
			}

			// Drop trader
			drop(trader);

			// Make sure author(Alice) has NOT received the amount
			assert_eq!(Assets::balance(1, AccountId::from(ALICE)), minimum_asset_balance);

			// We also need to ensure the total supply NOT increased
			assert_eq!(Assets::total_supply(1), minimum_asset_balance);
		});
}

fn test_nft_asset_transactor_works<T: TransactAsset>() {
	ExtBuilder::<Runtime>::default()
		.with_tracing()
		.with_collators(vec![AccountId::from(ALICE)])
		.with_session_keys(vec![(
			AccountId::from(ALICE),
			AccountId::from(ALICE),
			SessionKeys { aura: AuraId::from(pezsp_core::sr25519::Public::from_raw(ALICE)) },
		)])
		.build()
		.execute_with(|| {
			let collection_id = 42;
			let item_id = 101;

			let alice = AccountId::from(ALICE);
			let bob = AccountId::from(BOB);
			let ctx = XcmContext { origin: None, message_id: XcmHash::default(), topic: None };

			assert_ok!(Balances::mint_into(&alice, 2 * UNITS));

			assert_ok!(Uniques::create(
				RuntimeHelper::origin_of(alice.clone()),
				collection_id,
				MultiAddress::Id(alice.clone()),
			));

			assert_ok!(Uniques::mint(
				RuntimeHelper::origin_of(alice.clone()),
				collection_id,
				item_id,
				MultiAddress::Id(bob.clone()),
			));

			let attr_key = vec![0xA, 0xA, 0xB, 0xB];
			let attr_value = vec![0xC, 0x0, 0x0, 0x1, 0xF, 0x0, 0x0, 0xD];

			assert_ok!(Uniques::set_attribute(
				RuntimeHelper::origin_of(alice.clone()),
				collection_id,
				Some(item_id),
				attr_key.clone().try_into().unwrap(),
				attr_value.clone().try_into().unwrap(),
			));

			let collection_location = UniquesPalletLocation::get()
				.appended_with(GeneralIndex(collection_id.into()))
				.unwrap();
			let item_asset: Asset =
				(collection_location.clone(), AssetInstance::Index(item_id.into())).into();

			let alice_account_location: Location = alice.clone().into();
			let bob_account_location: Location = bob.clone().into();

			// Can't deposit the token that isn't withdrawn
			let item_holding = xcm_executor::AssetsInHolding::new_from_non_fungible(
				collection_location.clone().into(),
				AssetInstance::Index(item_id.into()),
			);
			assert!(matches!(
				T::deposit_asset(item_holding, &alice_account_location, Some(&ctx)),
				Err((_, XcmError::FailedToTransactAsset("AlreadyExists")))
			));

			// Alice isn't the owner, she can't withdraw the token
			assert_noop!(
				T::withdraw_asset(&item_asset, &alice_account_location, Some(&ctx),),
				XcmError::FailedToTransactAsset("NoPermission")
			);

			// Bob, the owner, can withdraw the token. The holding it returns is what the
			// deposit below consumes -- deposit_asset takes a holding, not an asset.
			let withdrawn_holding =
				T::withdraw_asset(&item_asset, &bob_account_location, Some(&ctx))
					.expect("Bob owns the token");

			// The token is withdrawn
			assert_eq!(
				Item::<Uniques>::inspect(&(collection_id, item_id), Owner::default()),
				Err(pezpallet_uniques::Error::<Runtime>::UnknownItem.into()),
			);

			// But the attribute data is preserved as the pezpallet-uniques works that way.
			assert_eq!(
				Item::<Uniques>::inspect(
					&(collection_id, item_id),
					Bytes(Attribute(attr_key.as_slice()))
				),
				Ok(attr_value.clone()),
			);

			// Can't withdraw the already withdrawn token
			assert_err!(
				T::withdraw_asset(&item_asset, &bob_account_location, Some(&ctx),),
				XcmError::FailedToTransactAsset("UnknownCollection")
			);

			// Deposit the token to alice, using the holding bob's withdraw produced
			assert_ok!(T::deposit_asset(withdrawn_holding, &alice_account_location, Some(&ctx),));

			// The token is deposited
			assert_eq!(
				Item::<Uniques>::inspect(&(collection_id, item_id), Owner::default()),
				Ok(alice.clone()),
			);

			// The attribute data is the same
			assert_eq!(
				Item::<Uniques>::inspect(
					&(collection_id, item_id),
					Bytes(Attribute(attr_key.as_slice()))
				),
				Ok(attr_value.clone()),
			);

			// Can't deposit the token twice
			let item_holding_again = xcm_executor::AssetsInHolding::new_from_non_fungible(
				collection_location.clone().into(),
				AssetInstance::Index(item_id.into()),
			);
			assert!(matches!(
				T::deposit_asset(item_holding_again, &alice_account_location, Some(&ctx)),
				Err((_, XcmError::FailedToTransactAsset("AlreadyExists")))
			));

			// Transfer the token directly
			assert_ok!(T::transfer_asset(
				&item_asset,
				&alice_account_location,
				&bob_account_location,
				&ctx,
			));

			// The token's owner has changed
			assert_eq!(
				Item::<Uniques>::inspect(&(collection_id, item_id), Owner::default()),
				Ok(bob.clone()),
			);

			// The attribute data is the same
			assert_eq!(
				Item::<Uniques>::inspect(
					&(collection_id, item_id),
					Bytes(Attribute(attr_key.as_slice()))
				),
				Ok(attr_value.clone()),
			);
		});
}

#[test]
fn test_new_nft_config_works_as_the_old_one() {
	type OldNftTransactor = OldNftAdapter<
		Uniques,
		UniquesConvertedConcreteId,
		LocationToAccountId,
		AccountId,
		NoChecking,
		CheckingAccount,
	>;

	type NewNftTransactor = NewNftAdapter<
		AccountId,
		LocationToAccountId,
		MatchInClassInstances<UniquesConvertedConcreteId>,
		Item<Uniques>,
	>;

	test_nft_asset_transactor_works::<OldNftTransactor>();
	test_nft_asset_transactor_works::<NewNftTransactor>();
}

#[test]
fn test_assets_balances_api_works() {
	use pez_assets_common::runtime_api::runtime_decl_for_fungibles_api::FungiblesApi;

	ExtBuilder::<Runtime>::default()
		.with_collators(vec![AccountId::from(ALICE)])
		.with_session_keys(vec![(
			AccountId::from(ALICE),
			AccountId::from(ALICE),
			SessionKeys { aura: AuraId::from(pezsp_core::sr25519::Public::from_raw(ALICE)) },
		)])
		.build()
		.execute_with(|| {
			let local_asset_id = 1;
			let foreign_asset_id_location =
				Location::new(1, [Junction::Teyrchain(1234), Junction::GeneralIndex(12345)]);

			// check before
			assert_eq!(Assets::balance(local_asset_id, AccountId::from(ALICE)), 0);
			assert_eq!(
				ForeignAssets::balance(foreign_asset_id_location.clone(), AccountId::from(ALICE)),
				0
			);
			assert_eq!(Balances::free_balance(AccountId::from(ALICE)), 0);
			assert!(Runtime::query_account_balances(AccountId::from(ALICE))
				.unwrap()
				.try_as::<XcmAssets>()
				.unwrap()
				.is_none());

			// Drip some balance
			use pezframe_support::traits::fungible::Mutate;
			let some_currency = ExistentialDeposit::get();
			Balances::mint_into(&AccountId::from(ALICE), some_currency).unwrap();

			// We need root origin to create a sufficient asset
			let minimum_asset_balance = 3333333_u128;
			assert_ok!(Assets::force_create(
				RuntimeHelper::root_origin(),
				local_asset_id.into(),
				AccountId::from(ALICE).into(),
				true,
				minimum_asset_balance
			));

			// We first mint enough asset for the account to exist for assets
			assert_ok!(Assets::mint(
				RuntimeHelper::origin_of(AccountId::from(ALICE)),
				local_asset_id.into(),
				AccountId::from(ALICE).into(),
				minimum_asset_balance
			));

			// create foreign asset
			let foreign_asset_minimum_asset_balance = 3333333_u128;
			assert_ok!(ForeignAssets::force_create(
				RuntimeHelper::root_origin(),
				foreign_asset_id_location.clone(),
				AccountId::from(SOME_ASSET_ADMIN).into(),
				false,
				foreign_asset_minimum_asset_balance
			));

			// We first mint enough asset for the account to exist for assets
			assert_ok!(ForeignAssets::mint(
				RuntimeHelper::origin_of(AccountId::from(SOME_ASSET_ADMIN)),
				foreign_asset_id_location.clone(),
				AccountId::from(ALICE).into(),
				6 * foreign_asset_minimum_asset_balance
			));

			// check after
			assert_eq!(
				Assets::balance(local_asset_id, AccountId::from(ALICE)),
				minimum_asset_balance
			);
			assert_eq!(
				ForeignAssets::balance(foreign_asset_id_location.clone(), AccountId::from(ALICE)),
				6 * minimum_asset_balance
			);
			assert_eq!(Balances::free_balance(AccountId::from(ALICE)), some_currency);

			let result: XcmAssets = Runtime::query_account_balances(AccountId::from(ALICE))
				.unwrap()
				.try_into()
				.unwrap();
			assert_eq!(result.len(), 3);

			// check currency
			assert!(result.inner().iter().any(|asset| asset.eq(
				&pez_assets_common::fungible_conversion::convert_balance::<TokenLocation, Balance>(
					some_currency
				)
				.unwrap()
			)));
			// check trusted asset
			assert!(result.inner().iter().any(|asset| asset.eq(&(
				AssetIdForTrustBackedAssetsConvert::convert_back(&local_asset_id).unwrap(),
				minimum_asset_balance
			)
				.into())));
			// check foreign asset
			assert!(result.inner().iter().any(|asset| asset.eq(&(
				WithLatestLocationConverter::<Location>::convert_back(&foreign_asset_id_location)
					.unwrap(),
				6 * foreign_asset_minimum_asset_balance
			)
				.into())));
		});
}

#[test]
fn authorized_aliases_work() {
	ExtBuilder::<Runtime>::default()
		.with_tracing()
		.with_collators(vec![AccountId::from(ALICE)])
		.with_session_keys(vec![(
			AccountId::from(ALICE),
			AccountId::from(ALICE),
			SessionKeys { aura: AuraId::from(pezsp_core::sr25519::Public::from_raw(ALICE)) },
		)])
		.build()
		.execute_with(|| {
			let alice: AccountId = ALICE.into();
			let local_alice = Location::new(0, AccountId32 { network: None, id: ALICE });
			let alice_on_sibling_para =
				Location::new(1, [Teyrchain(42), AccountId32 { network: None, id: ALICE }]);
			let alice_on_relay = Location::new(1, AccountId32 { network: None, id: ALICE });
			let bob_on_relay = Location::new(1, AccountId32 { network: None, id: [42_u8; 32] });

			assert_ok!(Balances::mint_into(&alice, 2 * UNITS));

			// neither `alice_on_sibling_para`, `alice_on_relay`, `bob_on_relay` are allowed to
			// alias into `local_alice`
			for aliaser in [&alice_on_sibling_para, &alice_on_relay, &bob_on_relay] {
				assert!(!<XcmConfig as xcm_executor::Config>::Aliasers::contains(
					aliaser,
					&local_alice
				));
			}

			// Alice explicitly authorizes `alice_on_sibling_para` to alias her local account
			assert_ok!(PezkuwiXcm::add_authorized_alias(
				RuntimeHelper::origin_of(alice.clone()),
				Box::new(alice_on_sibling_para.clone().into()),
				None
			));

			// `alice_on_sibling_para` now explicitly allowed to alias into `local_alice`
			assert!(<XcmConfig as xcm_executor::Config>::Aliasers::contains(
				&alice_on_sibling_para,
				&local_alice
			));
			// as expected, `alice_on_relay` and `bob_on_relay` still can't alias into `local_alice`
			for aliaser in [&alice_on_relay, &bob_on_relay] {
				assert!(!<XcmConfig as xcm_executor::Config>::Aliasers::contains(
					aliaser,
					&local_alice
				));
			}

			// Alice explicitly authorizes `alice_on_relay` to alias her local account
			assert_ok!(PezkuwiXcm::add_authorized_alias(
				RuntimeHelper::origin_of(alice.clone()),
				Box::new(alice_on_relay.clone().into()),
				None
			));
			// Now both `alice_on_relay` and `alice_on_sibling_para` can alias into her local
			// account
			for aliaser in [&alice_on_relay, &alice_on_sibling_para] {
				assert!(<XcmConfig as xcm_executor::Config>::Aliasers::contains(
					aliaser,
					&local_alice
				));
			}

			// Alice removes authorization for `alice_on_relay` to alias her local account
			assert_ok!(PezkuwiXcm::remove_authorized_alias(
				RuntimeHelper::origin_of(alice.clone()),
				Box::new(alice_on_relay.clone().into())
			));

			// `alice_on_relay` no longer allowed to alias into `local_alice`
			assert!(!<XcmConfig as xcm_executor::Config>::Aliasers::contains(
				&alice_on_relay,
				&local_alice
			));

			// `alice_on_sibling_para` still allowed to alias into `local_alice`
			assert!(<XcmConfig as xcm_executor::Config>::Aliasers::contains(
				&alice_on_sibling_para,
				&local_alice
			));
		})
}

asset_test_pezutils::include_teleports_for_native_asset_works!(
	Runtime,
	AllPalletsWithoutSystem,
	XcmConfig,
	// The checking account, not `()`. This read `()` while `TeleportTracking` was `None`:
	// with no accounting there was none to check, and the test passed by not looking. Turning
	// tracking on made it fail with the very error the chain would have given a user --
	// `NotWithdrawable`, because the test builds its own genesis and nothing seeded the
	// account. The Zagros twin has always passed `CheckingAccount` here.
	CheckingAccount,
	WeightToFee,
	TeyrchainSystem,
	collator_session_keys(),
	slot_durations(),
	ExistentialDeposit::get(),
	Box::new(|runtime_event_encoded: Vec<u8>| {
		match RuntimeEvent::decode(&mut &runtime_event_encoded[..]) {
			Ok(RuntimeEvent::PezkuwiXcm(event)) => Some(event),
			_ => None,
		}
	}),
	1000
);

asset_test_pezutils::include_teleports_for_foreign_assets_works!(
	Runtime,
	AllPalletsWithoutSystem,
	XcmConfig,
	CheckingAccount,
	WeightToFee,
	TeyrchainSystem,
	LocationToAccountId,
	ForeignAssetsInstance,
	collator_session_keys(),
	slot_durations(),
	ExistentialDeposit::get(),
	Box::new(|runtime_event_encoded: Vec<u8>| {
		match RuntimeEvent::decode(&mut &runtime_event_encoded[..]) {
			Ok(RuntimeEvent::PezkuwiXcm(event)) => Some(event),
			_ => None,
		}
	}),
	Box::new(|runtime_event_encoded: Vec<u8>| {
		match RuntimeEvent::decode(&mut &runtime_event_encoded[..]) {
			Ok(RuntimeEvent::XcmpQueue(event)) => Some(event),
			_ => None,
		}
	})
);

asset_test_pezutils::include_asset_transactor_transfer_with_local_consensus_currency_works!(
	Runtime,
	XcmConfig,
	collator_session_keys(),
	ExistentialDeposit::get(),
	Box::new(|| {
		assert!(Assets::asset_ids().collect::<Vec<_>>().is_empty());
		assert!(ForeignAssets::asset_ids().collect::<Vec<_>>().is_empty());
	}),
	Box::new(|| {
		assert!(Assets::asset_ids().collect::<Vec<_>>().is_empty());
		assert!(ForeignAssets::asset_ids().collect::<Vec<_>>().is_empty());
	})
);

asset_test_pezutils::include_asset_transactor_transfer_with_pezpallet_assets_instance_works!(
	asset_transactor_transfer_with_trust_backed_assets_works,
	Runtime,
	XcmConfig,
	TrustBackedAssetsInstance,
	AssetIdForTrustBackedAssets,
	AssetIdForTrustBackedAssetsConvert,
	collator_session_keys(),
	ExistentialDeposit::get(),
	12345,
	Box::new(|| {
		assert!(ForeignAssets::asset_ids().collect::<Vec<_>>().is_empty());
	}),
	Box::new(|| {
		assert!(ForeignAssets::asset_ids().collect::<Vec<_>>().is_empty());
	})
);

asset_test_pezutils::include_asset_transactor_transfer_with_pezpallet_assets_instance_works!(
	asset_transactor_transfer_with_foreign_assets_works,
	Runtime,
	XcmConfig,
	ForeignAssetsInstance,
	Location,
	JustTry,
	collator_session_keys(),
	ExistentialDeposit::get(),
	Location::new(1, [Junction::Teyrchain(1313), Junction::GeneralIndex(12345)]),
	Box::new(|| {
		assert!(Assets::asset_ids().collect::<Vec<_>>().is_empty());
	}),
	Box::new(|| {
		assert!(Assets::asset_ids().collect::<Vec<_>>().is_empty());
	})
);

asset_test_pezutils::include_create_and_manage_foreign_assets_for_local_consensus_teyrchain_assets_works!(
	Runtime,
	XcmConfig,
	WeightToFee,
	LocationToAccountId,
	ForeignAssetsInstance,
	Location,
	WithLatestLocationConverter<Location>,
	collator_session_keys(),
	ExistentialDeposit::get(),
	AssetDeposit::get(),
	MetadataDepositBase::get(),
	MetadataDepositPerByte::get(),
	Box::new(|pezpallet_asset_call| RuntimeCall::ForeignAssets(pezpallet_asset_call).encode()),
	Box::new(|runtime_event_encoded: Vec<u8>| {
		match RuntimeEvent::decode(&mut &runtime_event_encoded[..]) {
			Ok(RuntimeEvent::ForeignAssets(pezpallet_asset_event)) => Some(pezpallet_asset_event),
			_ => None,
		}
	}),
	Box::new(|| {
		assert!(Assets::asset_ids().collect::<Vec<_>>().is_empty());
		assert!(ForeignAssets::asset_ids().collect::<Vec<_>>().is_empty());
	}),
	Box::new(|| {
		assert!(Assets::asset_ids().collect::<Vec<_>>().is_empty());
		assert_eq!(ForeignAssets::asset_ids().collect::<Vec<_>>().len(), 1);
	})
);

fn limited_reserve_transfer_assets_for_native_asset_over_bridge_works(
	bridging_configuration: fn() -> TestBridgingConfig,
) {
	asset_test_pezutils::test_cases_over_bridge::limited_reserve_transfer_assets_for_native_asset_works::<
		Runtime,
		AllPalletsWithoutSystem,
		XcmConfig,
		TeyrchainSystem,
		XcmpQueue,
		LocationToAccountId,
	>(
		collator_session_keys(),
		slot_durations(),
		ExistentialDeposit::get(),
		AccountId::from(ALICE),
		Box::new(|runtime_event_encoded: Vec<u8>| {
			match RuntimeEvent::decode(&mut &runtime_event_encoded[..]) {
				Ok(RuntimeEvent::PezkuwiXcm(event)) => Some(event),
				_ => None,
			}
		}),
		Box::new(|runtime_event_encoded: Vec<u8>| {
			match RuntimeEvent::decode(&mut &runtime_event_encoded[..]) {
				Ok(RuntimeEvent::XcmpQueue(event)) => Some(event),
				_ => None,
			}
		}),
		bridging_configuration,
		WeightLimit::Unlimited,
		// `None`: this chain's router is configured `UnpaidExport = true`, so the export
		// message it sends to the Bridge Hub carries no `WithdrawAsset`/`BuyExecution`.
		// Upstream's equivalent is paid, which is why this argument was `Some(fee_asset)`
		// and why the test was red.
		//
		// OPEN, and worth a decision rather than a default: `XcmBridgeHubRouterBaseFee` and
		// `XcmBridgeHubRouterByteFee` are configured, and the router's doc comment above its
		// `Config` impl promises "dynamic fees and back-pressure" -- all of which
		// `UnpaidExport = true` makes inert. Either the bridge should charge and this becomes
		// `Some(..)` again, or it should not and the fee apparatus should go.
		None,
		Some(xcm_config::TreasuryAccount::get()),
	)
}

mod asset_hub_pezkuwichain_tests {
	use super::*;
	use asset_hub_pezkuwichain_runtime::{ForeignAssetReserveData, PezkuwiXcm};
	use xcm::latest::ZAGROS_GENESIS_HASH;
	use xcm_executor::traits::ConvertLocation;

	fn bridging_to_asset_hub_zagros() -> TestBridgingConfig {
		let _ = PezkuwiXcm::force_xcm_version(
			RuntimeOrigin::root(),
			Box::new(bridging::to_zagros::AssetHubZagros::get()),
			XCM_VERSION,
		)
		.expect("version saved!");
		TestBridgingConfig {
			bridged_network: bridging::to_zagros::ZagrosNetwork::get(),
			local_bridge_hub_para_id: bridging::SiblingBridgeHubParaId::get(),
			local_bridge_hub_location: bridging::SiblingBridgeHub::get(),
			bridged_target_location: bridging::to_zagros::AssetHubZagros::get(),
		}
	}

	#[test]
	fn limited_reserve_transfer_assets_for_native_asset_to_asset_hub_zagros_works() {
		limited_reserve_transfer_assets_for_native_asset_over_bridge_works(
			bridging_to_asset_hub_zagros,
		)
	}

	#[test]
	fn receive_reserve_asset_deposited_wnd_from_asset_hub_zagros_fees_paid_by_pool_swap_works() {
		const BLOCK_AUTHOR_ACCOUNT: [u8; 32] = [13; 32];
		let block_author_account = AccountId::from(BLOCK_AUTHOR_ACCOUNT);
		let staking_pot = StakingPot::get();

		let foreign_asset_id_location =
			Location::new(2, [GlobalConsensus(ByGenesis(ZAGROS_GENESIS_HASH))]);
		let reserve_location =
			Location::new(2, [GlobalConsensus(ByGenesis(ZAGROS_GENESIS_HASH)), Teyrchain(1000)]);
		let foreign_asset_reserve_data =
			ForeignAssetReserveData { reserve: reserve_location, teleportable: false };
		let foreign_asset_id_minimum_balance = 1_000_000_000;
		// sovereign account as foreign asset owner (can be whoever for this scenario)
		let foreign_asset_owner =
			LocationToAccountId::convert_location(&Location::parent()).unwrap();
		let foreign_asset_create_params = (
			foreign_asset_owner.clone(),
			foreign_asset_id_location.clone(),
			foreign_asset_reserve_data,
			foreign_asset_id_minimum_balance,
		);
		let pool_params = (
			foreign_asset_owner,
			foreign_asset_id_location.clone(),
			foreign_asset_id_minimum_balance,
		);

		asset_test_pezutils::test_cases_over_bridge::receive_reserve_asset_deposited_from_different_consensus_works::<
			Runtime,
			AllPalletsWithoutSystem,
			XcmConfig,
			ForeignAssetsInstance,
		>(
			collator_session_keys().add(collator_session_key(BLOCK_AUTHOR_ACCOUNT)),
			ExistentialDeposit::get(),
			AccountId::from([73; 32]),
			block_author_account,
			// receiving WNDs
			foreign_asset_create_params,
			1000000000000,
			|| {
				// setup pool for paying fees to touch `SwapFirstAssetTrader`
				asset_test_pezutils::test_cases::setup_pool_for_paying_fees_with_foreign_assets::<Runtime, RuntimeOrigin>(ExistentialDeposit::get(), pool_params);
				// staking pot account for collecting local native fees from `BuyExecution`
				let _ = Balances::force_set_balance(RuntimeOrigin::root(), StakingPot::get().into(), ExistentialDeposit::get());
				// prepare bridge configuration
				bridging_to_asset_hub_zagros()
			},
			(
				[PalletInstance(pezbp_bridge_hub_pezkuwichain::WITH_BRIDGE_PEZKUWICHAIN_TO_ZAGROS_MESSAGES_PALLET_INDEX)].into(),
				GlobalConsensus(ByGenesis(ZAGROS_GENESIS_HASH)),
				[xcm::latest::Junction::Teyrchain(1000)].into()
			),
			|| {
				// check staking pot for ED
				assert_eq!(Balances::free_balance(&staking_pot), ExistentialDeposit::get());
				// check now foreign asset for staking pot
				assert_eq!(
					ForeignAssets::balance(
						foreign_asset_id_location.clone().into(),
						&staking_pot
					),
					0
				);
			},
			|| {
				// `SwapFirstAssetTrader` - staking pot receives xcm fees in HEZ
				assert!(
					Balances::free_balance(&staking_pot) > ExistentialDeposit::get()
				);
				// staking pot receives no foreign assets
				assert_eq!(
					ForeignAssets::balance(
						foreign_asset_id_location.clone().into(),
						&staking_pot
					),
					0
				);
			}
		)
	}

	#[test]
	fn receive_reserve_asset_deposited_wnd_from_asset_hub_zagros_fees_paid_by_sufficient_asset_works(
	) {
		const BLOCK_AUTHOR_ACCOUNT: [u8; 32] = [13; 32];
		let block_author_account = AccountId::from(BLOCK_AUTHOR_ACCOUNT);
		let staking_pot = StakingPot::get();

		let foreign_asset_id_location =
			Location::new(2, [GlobalConsensus(ByGenesis(ZAGROS_GENESIS_HASH))]);
		let reserve_location =
			Location::new(2, [GlobalConsensus(ByGenesis(ZAGROS_GENESIS_HASH)), Teyrchain(1000)]);
		let foreign_asset_reserve_data =
			ForeignAssetReserveData { reserve: reserve_location, teleportable: false };
		let foreign_asset_id_minimum_balance = 1_000_000_000;
		// sovereign account as foreign asset owner (can be whoever for this scenario)
		let foreign_asset_owner =
			LocationToAccountId::convert_location(&Location::parent()).unwrap();
		let foreign_asset_create_params = (
			foreign_asset_owner.clone(),
			foreign_asset_id_location.clone(),
			foreign_asset_reserve_data,
			foreign_asset_id_minimum_balance,
		);
		let pool_params = (
			foreign_asset_owner,
			foreign_asset_id_location.clone(),
			foreign_asset_id_minimum_balance,
		);

		asset_test_pezutils::test_cases_over_bridge::receive_reserve_asset_deposited_from_different_consensus_works::<
			Runtime,
			AllPalletsWithoutSystem,
			XcmConfig,
			ForeignAssetsInstance,
		>(
			collator_session_keys().add(collator_session_key(BLOCK_AUTHOR_ACCOUNT)),
			ExistentialDeposit::get(),
			AccountId::from([73; 32]),
			block_author_account.clone(),
			// receiving WNDs
			foreign_asset_create_params,
			1000000000000,
			|| {
				asset_test_pezutils::test_cases::setup_pool_for_paying_fees_with_foreign_assets::<Runtime, RuntimeOrigin>(ExistentialDeposit::get(), pool_params);
				bridging_to_asset_hub_zagros()
			},
			(
				[PalletInstance(pezbp_bridge_hub_pezkuwichain::WITH_BRIDGE_PEZKUWICHAIN_TO_ZAGROS_MESSAGES_PALLET_INDEX)].into(),
				GlobalConsensus(ByGenesis(ZAGROS_GENESIS_HASH)),
				[xcm::latest::Junction::Teyrchain(1000)].into()
			),
			|| {
				// check block author before
				assert_eq!(
					ForeignAssets::balance(
						foreign_asset_id_location.clone().into(),
						&block_author_account
					),
					0
				);
			},
			|| {
				// check staking pot has at least ED
				assert!(Balances::free_balance(&staking_pot) >= ExistentialDeposit::get());
				// check now foreign asset for staking pot
				assert_eq!(
					ForeignAssets::balance(
						foreign_asset_id_location.clone().into(),
						&staking_pot
					),
					0
				);
			}
		)
	}

	#[test]
	fn report_bridge_status_from_xcm_bridge_router_for_zagros_works() {
		asset_test_pezutils::test_cases_over_bridge::report_bridge_status_from_xcm_bridge_router_works::<
			Runtime,
			AllPalletsWithoutSystem,
			XcmConfig,
			LocationToAccountId,
			ToZagrosXcmRouterInstance,
		>(
			collator_session_keys(),
			bridging_to_asset_hub_zagros,
			|| pezbp_asset_hub_pezkuwichain::build_congestion_message(Default::default(), true).into(),
			|| {
				pezbp_asset_hub_pezkuwichain::build_congestion_message(Default::default(), false)
					.into()
			},
		)
	}

	#[test]
	fn test_report_bridge_status_call_compatibility() {
		// if this test fails, make sure `pezbp_asset_hub_pezkuwichain` has valid encoding
		assert_eq!(
			RuntimeCall::ToZagrosXcmRouter(
				pezpallet_xcm_bridge_hub_router::Call::report_bridge_status {
					bridge_id: Default::default(),
					is_congested: true,
				}
			)
			.encode(),
			pezbp_asset_hub_pezkuwichain::Call::ToZagrosXcmRouter(
				pezbp_asset_hub_pezkuwichain::XcmBridgeHubRouterCall::report_bridge_status {
					bridge_id: Default::default(),
					is_congested: true,
				}
			)
			.encode()
		);
	}

	#[test]
	fn check_sane_weight_report_bridge_status_for_zagros() {
		use pezpallet_xcm_bridge_hub_router::WeightInfo;
		let actual = <Runtime as pezpallet_xcm_bridge_hub_router::Config<
			ToZagrosXcmRouterInstance,
		>>::WeightInfo::report_bridge_status();
		let max_weight =
			pezbp_asset_hub_pezkuwichain::XcmBridgeHubRouterTransactCallMaxWeight::get();
		assert!(
			actual.all_lte(max_weight),
			"max_weight: {:?} should be adjusted to actual {:?}",
			max_weight,
			actual
		);
	}

	#[test]
	fn reserve_transfer_native_asset_to_non_teleport_para_works() {
		asset_test_pezutils::test_cases::reserve_transfer_native_asset_to_non_teleport_para_works::<
			Runtime,
			AllPalletsWithoutSystem,
			XcmConfig,
			TeyrchainSystem,
			XcmpQueue,
			LocationToAccountId,
		>(
			collator_session_keys(),
			slot_durations(),
			ExistentialDeposit::get(),
			AccountId::from(ALICE),
			Box::new(|runtime_event_encoded: Vec<u8>| {
				match RuntimeEvent::decode(&mut &runtime_event_encoded[..]) {
					Ok(RuntimeEvent::PezkuwiXcm(event)) => Some(event),
					_ => None,
				}
			}),
			Box::new(|runtime_event_encoded: Vec<u8>| {
				match RuntimeEvent::decode(&mut &runtime_event_encoded[..]) {
					Ok(RuntimeEvent::XcmpQueue(event)) => Some(event),
					_ => None,
				}
			}),
			WeightLimit::Unlimited,
		);
	}
}

#[test]
fn change_xcm_bridge_hub_router_byte_fee_by_governance_works() {
	asset_test_pezutils::test_cases::change_storage_constant_by_governance_works::<
		Runtime,
		bridging::XcmBridgeHubRouterByteFee,
		Balance,
	>(
		collator_session_keys(),
		1000,
		Governance::get(),
		|| {
			(
				bridging::XcmBridgeHubRouterByteFee::key().to_vec(),
				bridging::XcmBridgeHubRouterByteFee::get(),
			)
		},
		|old_value| {
			if let Some(new_value) = old_value.checked_add(1) {
				new_value
			} else {
				old_value.checked_sub(1).unwrap()
			}
		},
	)
}

#[test]
fn change_xcm_bridge_hub_router_base_fee_by_governance_works() {
	asset_test_pezutils::test_cases::change_storage_constant_by_governance_works::<
		Runtime,
		bridging::XcmBridgeHubRouterBaseFee,
		Balance,
	>(
		collator_session_keys(),
		1000,
		Governance::get(),
		|| {
			tracing::error!(
				target: "bridges::estimate",
				actual_value=%bridging::XcmBridgeHubRouterBaseFee::get(),
				runtime=%<Runtime as pezframe_system::Config>::Version::get(),
				"`bridging::XcmBridgeHubRouterBaseFee`"
			);
			(
				bridging::XcmBridgeHubRouterBaseFee::key().to_vec(),
				bridging::XcmBridgeHubRouterBaseFee::get(),
			)
		},
		|old_value| {
			if let Some(new_value) = old_value.checked_add(1) {
				new_value
			} else {
				old_value.checked_sub(1).unwrap()
			}
		},
	)
}

#[test]
fn change_xcm_bridge_hub_ethereum_base_fee_by_governance_works() {
	asset_test_pezutils::test_cases::change_storage_constant_by_governance_works::<
		Runtime,
		bridging::to_ethereum::BridgeHubEthereumBaseFee,
		Balance,
	>(
		collator_session_keys(),
		1000,
		Governance::get(),
		|| {
			tracing::error!(
				target: "bridges::estimate",
				actual_value=%bridging::to_ethereum::BridgeHubEthereumBaseFee::get(),
				runtime=%<Runtime as pezframe_system::Config>::Version::get(),
				"`bridging::BridgeHubEthereumBaseFee`"
			);
			(
				bridging::to_ethereum::BridgeHubEthereumBaseFee::key().to_vec(),
				bridging::to_ethereum::BridgeHubEthereumBaseFee::get(),
			)
		},
		|old_value| {
			if let Some(new_value) = old_value.checked_add(1) {
				new_value
			} else {
				old_value.checked_sub(1).unwrap()
			}
		},
	)
}

#[test]
fn location_conversion_works() {
	// The expected accounts are derived, not chosen: `blake2_256` over the location's standard
	// description. The Zagros ones therefore move with `ZAGROS_GENESIS_HASH` -- whenever Zagros's
	// genesis is reset they all change, and this test is what will say so. Regenerate them from
	// the failure output; do not hand-edit one and leave the rest.
	// the purpose of hardcoded values is to catch an unintended location conversion logic change.
	struct TestCase {
		description: &'static str,
		location: Location,
		expected_account_id_str: &'static str,
	}

	let test_cases = vec![
		// DescribeTerminus
		TestCase {
			description: "DescribeTerminus Parent",
			location: Location::new(1, Here),
			expected_account_id_str: "5Dt6dpkWPwLaH4BBCKJwjiWrFVAGyYk3tLUabvyn4v7KtESG",
		},
		TestCase {
			description: "DescribeTerminus Sibling",
			location: Location::new(1, [Teyrchain(1111)]),
			expected_account_id_str: "5Eg2fnssmmJnF3z1iZ1NouAuzciDaaDQH7qURAy3w15jULDk",
		},
		// DescribePalletTerminal
		TestCase {
			description: "DescribePalletTerminal Parent",
			location: Location::new(1, [PalletInstance(50)]),
			expected_account_id_str: "5CnwemvaAXkWFVwibiCvf2EjqwiqBi29S5cLLydZLEaEw6jZ",
		},
		TestCase {
			description: "DescribePalletTerminal Sibling",
			location: Location::new(1, [Teyrchain(1111), PalletInstance(50)]),
			expected_account_id_str: "5GFBgPjpEQPdaxEnFirUoa51u5erVx84twYxJVuBRAT2UP2g",
		},
		// DescribeAccountId32Terminal
		TestCase {
			description: "DescribeAccountId32Terminal Parent",
			location: Location::new(
				1,
				[AccountId32 { network: None, id: AccountId::from(ALICE).into() }],
			),
			expected_account_id_str: "5DN5SGsuUG7PAqFL47J9meViwdnk9AdeSWKFkcHC45hEzVz4",
		},
		TestCase {
			description: "DescribeAccountId32Terminal Sibling",
			location: Location::new(
				1,
				[
					Teyrchain(1111),
					Junction::AccountId32 { network: None, id: AccountId::from(ALICE).into() },
				],
			),
			expected_account_id_str: "5DGRXLYwWGce7wvm14vX1Ms4Vf118FSWQbJkyQigY2pfm6bg",
		},
		// DescribeAccountKey20Terminal
		TestCase {
			description: "DescribeAccountKey20Terminal Parent",
			location: Location::new(1, [AccountKey20 { network: None, key: [0u8; 20] }]),
			expected_account_id_str: "5F5Ec11567pa919wJkX6VHtv2ZXS5W698YCW35EdEbrg14cg",
		},
		TestCase {
			description: "DescribeAccountKey20Terminal Sibling",
			location: Location::new(
				1,
				[
					xcm::latest::Junction::Teyrchain(1111),
					AccountKey20 { network: None, key: [0u8; 20] },
				],
			),
			expected_account_id_str: "5CB2FbUds2qvcJNhDiTbRZwiS3trAy6ydFGMSVutmYijpPAg",
		},
		// DescribeTreasuryVoiceTerminal
		TestCase {
			description: "DescribeTreasuryVoiceTerminal Parent",
			location: Location::new(1, [Plurality { id: BodyId::Treasury, part: BodyPart::Voice }]),
			expected_account_id_str: "5CUjnE2vgcUCuhxPwFoQ5r7p1DkhujgvMNDHaF2bLqRp4D5F",
		},
		TestCase {
			description: "DescribeTreasuryVoiceTerminal Sibling",
			location: Location::new(
				1,
				[
					xcm::latest::Junction::Teyrchain(1111),
					Plurality { id: BodyId::Treasury, part: BodyPart::Voice },
				],
			),
			expected_account_id_str: "5G6TDwaVgbWmhqRUKjBhRRnH4ry9L9cjRymUEmiRsLbSE4gB",
		},
		// DescribeBodyTerminal
		TestCase {
			description: "DescribeBodyTerminal Parent",
			location: Location::new(1, [Plurality { id: BodyId::Unit, part: BodyPart::Voice }]),
			expected_account_id_str: "5EBRMTBkDisEXsaN283SRbzx9Xf2PXwUxxFCJohSGo4jYe6B",
		},
		TestCase {
			description: "DescribeBodyTerminal Sibling",
			location: Location::new(
				1,
				[
					xcm::latest::Junction::Teyrchain(1111),
					Plurality { id: BodyId::Unit, part: BodyPart::Voice },
				],
			),
			expected_account_id_str: "5DBoExvojy8tYnHgLL97phNH975CyT45PWTZEeGoBZfAyRMH",
		},
		// ExternalConsensusLocationsConverterFor
		TestCase {
			description: "Describe Ethereum Location",
			location: Location::new(2, [GlobalConsensus(Ethereum { chain_id: 11155111 })]),
			expected_account_id_str: "5GjRnmh5o3usSYzVmsxBWzHEpvJyHK4tKNPhjpUR3ASrruBy",
		},
		TestCase {
			description: "Describe Ethereum AccountKey",
			location: Location::new(
				2,
				[
					GlobalConsensus(Ethereum { chain_id: 11155111 }),
					AccountKey20 {
						network: None,
						key: hex!("87d1f7fdfEe7f651FaBc8bFCB6E086C278b77A7d"),
					},
				],
			),
			expected_account_id_str: "5HV4j4AsqT349oLRZmTjhGKDofPBWmWaPUfWGaRkuvzkjW9i",
		},
		TestCase {
			description: "Describe Zagros Location",
			location: Location::new(2, [GlobalConsensus(ByGenesis(ZAGROS_GENESIS_HASH))]),
			expected_account_id_str: "5FM2txzU7iJML1axk9uV8dDBDcJwQr6rcfqooKQ8gfcL9aVZ",
		},
		TestCase {
			description: "Describe Zagros AccountID",
			location: Location::new(
				2,
				[
					GlobalConsensus(ByGenesis(ZAGROS_GENESIS_HASH)),
					AccountId32 { network: None, id: AccountId::from(ALICE).into() },
				],
			),
			expected_account_id_str: "5CR6AD143tcr3mWo3gy9odndCMkataEAyRr8ozq7mw7RBnao",
		},
		TestCase {
			description: "Describe Zagros AccountKey",
			location: Location::new(
				2,
				[
					GlobalConsensus(ByGenesis(ZAGROS_GENESIS_HASH)),
					AccountKey20 { network: None, key: [0u8; 20] },
				],
			),
			expected_account_id_str: "5GgvMmhn3yvi3oquu9k1aayQKp4CiYDCH9QCXvZUjdL3dRgY",
		},
		TestCase {
			description: "Describe Zagros Treasury Plurality",
			location: Location::new(
				2,
				[
					GlobalConsensus(ByGenesis(ZAGROS_GENESIS_HASH)),
					Plurality { id: BodyId::Treasury, part: BodyPart::Voice },
				],
			),
			expected_account_id_str: "5EKQcC1MVzKgYCPtkmLEtMnMwid2BepEMWcGjanbB97fpXn2",
		},
		TestCase {
			description: "Describe Zagros Teyrchain Location",
			location: Location::new(
				2,
				[GlobalConsensus(ByGenesis(ZAGROS_GENESIS_HASH)), Teyrchain(1000)],
			),
			expected_account_id_str: "5HnFoiGEFS9mRWXxkqEquyqqMrEcXN6CqqfwbJLa434iC6GQ",
		},
		TestCase {
			description: "Describe Zagros Teyrchain AccountID",
			location: Location::new(
				2,
				[
					GlobalConsensus(ByGenesis(ZAGROS_GENESIS_HASH)),
					Teyrchain(1000),
					AccountId32 { network: None, id: AccountId::from(ALICE).into() },
				],
			),
			expected_account_id_str: "5Fu3rSWcnDaEoYtXgttguiTzYKxiTUL1waYha1UHWhGTTs4G",
		},
		TestCase {
			description: "Describe Zagros Teyrchain AccountKey",
			location: Location::new(
				2,
				[
					GlobalConsensus(ByGenesis(ZAGROS_GENESIS_HASH)),
					Teyrchain(1000),
					AccountKey20 { network: None, key: [0u8; 20] },
				],
			),
			expected_account_id_str: "5DSN99SbUA5K6V4uL5oXUsCyeApbwvvW8WxXaHtZrgFVgBzu",
		},
		TestCase {
			description: "Describe Zagros Teyrchain Treasury Plurality",
			location: Location::new(
				2,
				[
					GlobalConsensus(ByGenesis(ZAGROS_GENESIS_HASH)),
					Teyrchain(1000),
					Plurality { id: BodyId::Treasury, part: BodyPart::Voice },
				],
			),
			expected_account_id_str: "5Cx3yvAbLmN2YWZSYAMjBbDzNTxRcEFVPk1j6yinNekVxgvc",
		},
		TestCase {
			description: "Describe Zagros USDT Location",
			location: Location::new(
				2,
				[
					GlobalConsensus(ByGenesis(ZAGROS_GENESIS_HASH)),
					Teyrchain(1000),
					PalletInstance(50),
					GeneralIndex(1984),
				],
			),
			expected_account_id_str: "5GDnEaP68nfrgNc8s1UJW9vVBEWLLx362BrZfaG66D43DCXb",
		},
	];

	ExtBuilder::<Runtime>::default()
		.with_collators(collator_session_keys().collators())
		.with_session_keys(collator_session_keys().session_keys())
		.with_para_id(1000.into())
		.build()
		.execute_with(|| {
			// Collected rather than asserted one at a time: these expectations are derived
			// from this chain's own constants, so when one is stale the rest usually are
			// too, and finding them one test run at a time is a waste of an afternoon.
			let mut wrong = alloc::vec::Vec::new();
			for tc in test_cases {
				let expected = AccountId::from_string(tc.expected_account_id_str)
					.expect("Invalid AccountId string");

				let got =
					LocationToAccountHelper::<AccountId, LocationToAccountId>::convert_location(
						tc.location.into(),
					)
					.unwrap();

				if got != expected {
					wrong.push(alloc::format!(
						"{}: expected {}, derived {}",
						tc.description,
						tc.expected_account_id_str,
						got.to_ss58check()
					));
				}
			}
			assert!(wrong.is_empty(), "location conversions disagree:\n{}", wrong.join("\n"));
		});
}

#[test]
fn xcm_payment_api_works() {
	teyrchains_runtimes_test_utils::test_cases::xcm_payment_api_with_native_token_works::<
		Runtime,
		RuntimeCall,
		RuntimeOrigin,
		Block,
		WeightToFee,
	>();
	asset_test_pezutils::test_cases::xcm_payment_api_with_pools_works::<
		Runtime,
		RuntimeCall,
		RuntimeOrigin,
		Block,
		WeightToFee,
	>();

	asset_test_pezutils::test_cases::xcm_payment_api_foreign_asset_pool_works::<
		Runtime,
		RuntimeCall,
		RuntimeOrigin,
		LocationToAccountId,
		Block,
		WeightToFee,
	>(ExistentialDeposit::get(), ZAGROS_GENESIS_HASH);
}

/// The register decides and the treasury pays, so a spend voted on People has to reach the
/// Asset Hub. Two gates stand in the way and only one of them was open: `WaivedLocations`
/// already charges a sibling system chain nothing, but the barrier runs first and named only
/// the relay, its pluralities, the relay treasury and the Bridge Hub -- so the
/// message `welati::send_government_spend` builds was refused before the fee policy was ever
/// consulted, and the origin check it was written against was never reached.
///
/// Neither side of that pair is exercised by the runtime's other tests, and the pallet's own
/// tests use a mock sender, so nothing caught it.
#[test]
fn people_may_execute_unpaid_on_this_asset_hub() {
	use pezframe_support::traits::Contains;
	use testnet_teyrchains_constants::pezkuwichain::locations::PeopleLocation;
	use xcm::latest::prelude::*;
	use xcm_executor::traits::{Properties, ShouldExecute};

	let people = PeopleLocation::get();

	pezsp_io::TestExternalities::new_empty().execute_with(|| {
		// The shape `send_government_spend` produces, instruction for instruction.
		let mut message: Vec<Instruction<()>> = vec![
			UnpaidExecution { weight_limit: Unlimited, check_origin: None },
			Transact {
				origin_kind: OriginKind::Xcm,
				call: vec![0u8; 8].into(),
				fallback_max_weight: None,
			},
		];
		let mut properties = Properties { weight_credit: Weight::zero(), message_id: None };

		assert!(
			<xcm_config::Barrier as ShouldExecute>::should_execute(
				&people,
				&mut message,
				Weight::from_parts(1_000_000_000, 100_000),
				&mut properties,
			)
			.is_ok(),
			"the barrier refuses the government spend People sends",
		);

		// The fee side has to agree, or the spend is charged to a sovereign account that holds
		// nothing here.
		assert!(
			<xcm_config::WaivedLocations as Contains<Location>>::contains(&people),
			"People pays a fee it has no balance for",
		);
	});
}

/// `welati` cannot name this runtime's `RuntimeCall`, so `send_government_spend` builds the
/// treasury call by hand: pallet index, call index, beneficiary, amount. That hand-built
/// encoding is an ABI between two crates that never see each other, and nothing here fails
/// if it drifts -- the `Transact` simply cannot decode, while `welati` has already docked the
/// budget and emitted `BudgetSpent`. This pins the bytes it has to produce.
#[test]
fn the_treasury_call_encodes_the_way_welati_builds_it() {
	use codec::Encode;

	let beneficiary: AccountId = [7u8; 32].into();
	let amount: Balance = 1_000_000_000_000;

	let real = RuntimeCall::PezTreasury(
		pezpallet_pez_treasury::Call::<Runtime>::spend_from_government_pot {
			beneficiary: beneficiary.clone(),
			amount,
		},
	)
	.encode();

	// Exactly what `welati::send_government_spend` puts on the wire.
	let by_hand = (70u8, 1u8, beneficiary, amount).encode();

	assert_eq!(real, by_hand, "welati builds a treasury call this runtime cannot decode");
}

/// `welati` builds the emission call by hand, and nothing fails if the bytes drift.
///
/// The Treasurer's call lives on the People chain, which cannot name this runtime's types, so
/// `send_emission_rate` writes the address itself: pallet index, call index, then the two
/// variant indices that reach `InflationRate` inside `RuntimeParameters`. If any of the four
/// moves, the `Transact` stops decoding -- silently, because the sending chain has already
/// recorded the change and emitted its event. This pins the bytes it has to produce, exactly
/// as `the_treasury_call_encodes_the_way_welati_builds_it` does for the spending call.
#[test]
fn the_emission_call_encodes_the_way_welati_builds_it() {
	use asset_hub_pezkuwichain_runtime::dynamic_params::hez;
	use codec::Encode;

	let rate = pezsp_runtime::Perbill::from_percent(9);

	let real = RuntimeCall::Parameters(pezpallet_parameters::Call::<Runtime>::set_parameter {
		key_value: asset_hub_pezkuwichain_runtime::RuntimeParameters::Hez(
			hez::Parameters::InflationRate(hez::InflationRate, Some(rate)),
		),
	})
	.encode();

	// Exactly what `welati::send_emission_rate` puts on the wire: pallet 79, call 0, then
	// `Hez` (0), `InflationRate` (0), and the value.
	let by_hand = (79u8, 0u8, 0u8, 0u8, Some(rate)).encode();

	assert_eq!(real, by_hand, "welati builds an emission call this runtime cannot decode");
}

// `state_and_economic_origins_do_not_overlap` stood here and moved to the emulated tests.
//
// It compared this chain's track names against a *hardcoded copy* of the register's three, and
// never read the relay at all. A sentinel holding a copy of the thing it guards goes stale the
// first time the original changes -- rename a track on People and this one keeps passing over a
// list nobody updated. The emulated crate can see all three runtimes, so the version there reads
// the real lists instead of remembering them.

/// PEZ cannot be minted or destroyed by anything arriving over XCM, including the relay's sudo.
///
/// The path this closes: relay sudo sends `Transact` with `OriginKind::Superuser`,
/// `ParentAsSuperuser` turns it into this chain's Root, and `Assets`' `ForceOrigin` is
/// `EnsureRoot`. From there `force_asset_status` reassigns the issuer and `mint` has no
/// ceiling, or `start_destroy` removes the supply outright. Five billion PEZ, fixed and
/// halving, held open by nobody having tried it.
///
/// The filter is written against the asset id rather than the call, so every other asset on
/// the hub is administered exactly as before. Both halves are asserted here, because a filter
/// that rejects everything would also pass the first half.
#[test]
fn pez_cannot_be_minted_or_destroyed_over_xcm() {
	use asset_hub_pezkuwichain_runtime::{
		xcm_config::NoTouchingPez, PezAssetId, RuntimeCall, WrappedAssetId,
	};
	use pezframe_support::traits::Contains;

	let who = || -> pezsp_runtime::MultiAddress<pezsp_runtime::AccountId32, ()> {
		pezsp_runtime::MultiAddress::Id(pezsp_runtime::AccountId32::new([0u8; 32]))
	};
	let pez = PezAssetId::get();
	// Wrapped HEZ is one HEZ held by the wrapper; an issuer named over XCM would mint it bare.
	let whez = WrappedAssetId::get();
	let other = 1000;
	assert!(other != pez && other != whez);

	let calls = |id: u32| -> Vec<(&'static str, RuntimeCall)> {
		vec![
			(
				"force_asset_status",
				RuntimeCall::Assets(pezpallet_assets::Call::force_asset_status {
					id: id.into(),
					owner: who(),
					issuer: who(),
					admin: who(),
					freezer: who(),
					min_balance: 1,
					is_sufficient: false,
					is_frozen: false,
				}),
			),
			(
				"start_destroy",
				RuntimeCall::Assets(pezpallet_assets::Call::start_destroy { id: id.into() }),
			),
			(
				"mint",
				RuntimeCall::Assets(pezpallet_assets::Call::mint {
					id: id.into(),
					beneficiary: who(),
					amount: 1,
				}),
			),
		]
	};

	for (name, call) in calls(pez) {
		assert!(!NoTouchingPez::contains(&call), "XCM can still reach `{name}` on PEZ");
	}
	for (name, call) in calls(whez) {
		assert!(!NoTouchingPez::contains(&call), "XCM can still reach `{name}` on wHEZ");
	}
	for (name, call) in calls(other) {
		assert!(
			NoTouchingPez::contains(&call),
			"`{name}` on another asset was refused; the filter names the asset, not the call"
		);
	}
}

/// HEZ's rate is policy, its ceiling and its base are not.
///
/// The two knobs moved from the binary into storage so the franchise that bears them can turn
/// them; the ceiling stayed compiled in, because a ceiling the same body could raise is not a
/// ceiling.
mod hez_parameters {
	use asset_hub_pezkuwichain_runtime::{
		dynamic_params::hez, staking::MAX_INFLATION_RATE, Runtime, RuntimeOrigin,
	};
	use pezframe_support::{assert_noop, assert_ok, traits::Get};
	use pezsp_runtime::{traits::BadOrigin, BuildStorage, Perbill};

	fn new_test_ext() -> pezsp_io::TestExternalities {
		pezframe_system::GenesisConfig::<Runtime>::default()
			.build_storage()
			.unwrap()
			.into()
	}

	const YEAR_MS: u64 = (1000 * 3600 * 24 * 36525) / 100;

	/// The People chain speaking as itself -- what `welati::set_emission_rate` produces after
	/// the Treasurer's tiki has been checked over there. This chain trusts the register's chain
	/// and does not re-check which office sent it, exactly as it does for `spend_budget`.
	fn people_origin() -> RuntimeOrigin {
		// `EnsureXcm` reads `pezpallet_xcm::Origin::Xcm(location)` -- the location an incoming
		// message was converted from -- not the sibling-teyrchain origin. Those are two
		// different things and only the first one carries where the message came from.
		pezpallet_xcm::Origin::Xcm(xcm::latest::Location::new(
			1,
			[xcm::latest::Junction::Teyrchain(
				pezkuwichain_runtime_constants::system_teyrchain::PEOPLE_ID,
			)],
		))
		.into()
	}

	fn yearly_payout() -> (u128, u128) {
		<asset_hub_pezkuwichain_runtime::staking::EraPayout as pezpallet_staking_async::EraPayout<
			u128,
		>>::era_payout(0, 0, YEAR_MS)
	}

	#[test]
	fn the_defaults_are_what_the_constants_were() {
		new_test_ext().execute_with(|| {
			assert_eq!(hez::InflationRate::get(), Perbill::from_percent(8));
			assert_eq!(hez::TreasuryShare::get(), Perbill::from_percent(15));

			// 8% of 200M, split 85/15. Moving these to storage must not have moved the money.
			let (stakers, treasury) = yearly_payout();
			let emission = 16_000_000_000_000_000_000u128;
			assert_eq!(treasury, Perbill::from_percent(15).mul_floor(emission));
			assert_eq!(stakers + treasury, emission);
		});
	}

	#[test]
	fn the_people_chain_turns_them_and_nobody_else_does() {
		new_test_ext().execute_with(|| {
			let raise = |o: RuntimeOrigin| {
				pezpallet_parameters::Pezpallet::<Runtime>::set_parameter(
					o,
					asset_hub_pezkuwichain_runtime::RuntimeParameters::Hez(
						hez::Parameters::InflationRate(
							hez::InflationRate,
							Some(Perbill::from_percent(9)),
						),
					),
				)
			};

			// Neither Root nor a signed account: the rate is the Treasurer's, and the Treasurer
			// is an office on the People chain. What arrives here is that chain's message.
			assert_noop!(raise(RuntimeOrigin::root()), BadOrigin);
			assert_noop!(raise(RuntimeOrigin::signed([1u8; 32].into())), BadOrigin);

			assert_ok!(raise(people_origin()));
			assert_eq!(hez::InflationRate::get(), Perbill::from_percent(9));
			assert_eq!(yearly_payout().0 + yearly_payout().1, 18_000_000_000_000_000_000);
		});
	}

	#[test]
	fn the_ceiling_holds_whatever_the_parameter_says() {
		new_test_ext().execute_with(|| {
			assert_ok!(pezpallet_parameters::Pezpallet::<Runtime>::set_parameter(
				people_origin(),
				asset_hub_pezkuwichain_runtime::RuntimeParameters::Hez(
					hez::Parameters::InflationRate(
						hez::InflationRate,
						Some(Perbill::from_percent(90)),
					)
				),
			));

			// The parameter took the value; the payout did not.
			assert_eq!(hez::InflationRate::get(), Perbill::from_percent(90));
			let (stakers, treasury) = yearly_payout();
			assert_eq!(
				stakers + treasury,
				MAX_INFLATION_RATE.mul_floor(200_000_000_000_000_000_000u128)
			);
		});
	}
}

/// A relay session report is work, and never turns this chain's era clock.
///
/// Under two writers a relay report -- numbered with the relay's sessions, carrying the relay's
/// activation -- would end a session here and could start or skip an era. Measured live on
/// 2026-10-04: relay session 200 against this chain's 13. Spec C1.
#[test]
fn a_relay_session_report_is_work_and_never_turns_the_era_clock() {
	use pezpallet_staking_async_rc_client::SessionReport;
	ExtBuilder::<Runtime>::default()
		.with_collators(vec![AccountId::from(ALICE)])
		.with_session_keys(vec![(
			AccountId::from(ALICE),
			AccountId::from(ALICE),
			SessionKeys { aura: AuraId::from(pezsp_core::sr25519::Public::from_raw(ALICE)) },
		)])
		.build()
		.execute_with(|| {
			// Every real genesis has an active era (staking's genesis build puts era 0); this
			// builder does not run it, and points for no active era are dropped.
			pezpallet_staking_async::ActiveEra::<Runtime>::put(
				pezpallet_staking_async::ActiveEraInfo { index: 0, start: Some(0) },
			);
			let active = pezpallet_staking_async::ActiveEra::<Runtime>::get();
			let current = pezpallet_staking_async::CurrentEra::<Runtime>::get();
			let bonded = pezpallet_staking_async::BondedEras::<Runtime>::get();
			let era = active.as_ref().map(|a| a.index).unwrap_or(0);
			let before = pezpallet_staking_async::ErasRewardPoints::<Runtime>::get(era).total;

			let report = SessionReport::new_terminal(
				200,
				vec![(AccountId::from(ALICE), 40)],
				Some((1_700_000_000_000, 7)),
			);
			// Through rc-client, the way the relay's XCM arrives, so the test pins the wiring
			// (`type AHStakingInterface = RelayReportsAreWork`) and not only the wrapper's body.
			pezframe_support::assert_ok!(
				asset_hub_pezkuwichain_runtime::StakingRcClient::relay_session_report(
					RuntimeOrigin::root(),
					report,
				)
			);

			// Weighed by trust; with no committee snapshot every account weighs in full.
			assert_eq!(
				pezpallet_staking_async::ErasRewardPoints::<Runtime>::get(era).total,
				before + 40
			);
			assert_eq!(pezpallet_staking_async::ActiveEra::<Runtime>::get(), active);
			assert_eq!(pezpallet_staking_async::CurrentEra::<Runtime>::get(), current);
			assert_eq!(pezpallet_staking_async::BondedEras::<Runtime>::get(), bonded);
		});
}

/// People builds `set_committee` by hand as (71, 0, era, members) -- it cannot name this
/// runtime's types. This pins the receiving end: if the pallet moves or the call renumbers,
/// this fails here instead of People's message landing on whatever now sits at 71.
#[test]
fn the_committee_call_decodes_the_way_people_builds_it() {
	let who = AccountId::from(ALICE);
	let bytes = (71u8, 0u8, 9u32, vec![(who.clone(), 42u128)]).encode();
	let call =
		asset_hub_pezkuwichain_runtime::RuntimeCall::decode(&mut &bytes[..]).expect("decodes");
	match call {
		asset_hub_pezkuwichain_runtime::RuntimeCall::Komite(
			pezpallet_komite::Call::set_committee { era, members },
		) => {
			assert_eq!(era, 9);
			assert_eq!(members.into_inner(), vec![(who, 42u128)]);
		},
		other => panic!("71/0 decodes as {other:?}"),
	}
}

/// The Asset Hub's election builds exposures only for the committee People seated, and asks for
/// as many winners as that committee has validators here. Before People's first snapshot every
/// validator is a target, so the era clock never waits on a message.
#[test]
fn the_election_targets_only_the_seated_committee() {
	// Through staking's own `TargetList` and the election's own data provider, so the test
	// measures what the election reads.
	type CommitteeTargets = <Runtime as pezpallet_staking_async::Config>::TargetList;
	type ElectionData = <Runtime as pezpallet_election_provider_multi_block::Config>::DataProvider;
	use pezframe_election_provider_support::{ElectionDataProvider, SortedListProvider};
	ExtBuilder::<Runtime>::default().build().execute_with(|| {
		let (a, b, c) =
			(AccountId::from([1u8; 32]), AccountId::from([2u8; 32]), AccountId::from([3u8; 32]));
		for v in [&a, &b, &c] {
			pezpallet_staking_async::Validators::<Runtime>::insert(
				v,
				pezpallet_staking_async::ValidatorPrefs::default(),
			);
		}
		let targets = || {
			let mut t: Vec<_> = CommitteeTargets::iter().collect();
			t.sort();
			t
		};
		let people = || -> asset_hub_pezkuwichain_runtime::RuntimeOrigin {
			pezpallet_xcm::Origin::Xcm(
				testnet_teyrchains_constants::pezkuwichain::locations::PeopleLocation::get(),
			)
			.into()
		};
		assert_eq!(targets(), vec![a.clone(), b.clone(), c.clone()]);

		// Seated: a and b, who validate here, and one who has not started yet.
		let seated = pezframe_support::BoundedVec::try_from(vec![
			(a.clone(), 10u128),
			(b.clone(), 20u128),
			(AccountId::from([9u8; 32]), 5u128),
		])
		.unwrap();
		pezframe_support::assert_ok!(asset_hub_pezkuwichain_runtime::Komite::set_committee(
			people(),
			1,
			seated
		));
		assert_eq!(targets(), vec![a.clone(), b.clone()]);
		assert!(CommitteeTargets::contains(&a));
		assert!(!CommitteeTargets::contains(&c));
		// The count asks for every seat; the election asks for as many as can be elected now.
		assert_eq!(pezpallet_staking_async::ValidatorCount::<Runtime>::get(), 3);
		assert_eq!(ElectionData::desired_targets(), Ok(2));

		// A seated member stops validating before the snapshot: the election still completes.
		pezpallet_staking_async::Validators::<Runtime>::remove(&b);
		assert_eq!(ElectionData::desired_targets(), Ok(1));

		// A committee none of whom validates here would leave the election no target and stop
		// the era clock; the filter steps aside rather than starve it, and the count stands.
		let strangers =
			pezframe_support::BoundedVec::try_from(vec![(AccountId::from([8u8; 32]), 1u128)])
				.unwrap();
		pezframe_support::assert_ok!(asset_hub_pezkuwichain_runtime::Komite::set_committee(
			people(),
			2,
			strangers
		));
		assert_eq!(targets(), vec![a, c]);
		assert_eq!(pezpallet_staking_async::ValidatorCount::<Runtime>::get(), 3);
		assert_eq!(ElectionData::desired_targets(), Ok(2));
	});
}

/// An era starts once its election has been delivered, so its exposures are whole when it
/// starts -- but never later than the payout cap: an era is paid for at most `MaxEraDuration`,
/// `SessionsPerEra` sessions, and an election that will not finish must not stop the clock.
#[test]
fn the_era_waits_for_its_election_but_not_past_the_payout_cap() {
	use asset_hub_pezkuwichain_runtime::staking::{SessionsPerEra, StakingSessionManager};
	use pezpallet_session::SessionManager;
	use pezpallet_staking_async::{
		ActiveEra, ActiveEraInfo, BondedEras, CurrentEra, NextElectionPage,
	};
	ExtBuilder::<Runtime>::default().build().execute_with(|| {
		let active = || ActiveEra::<Runtime>::get().map(|e| e.index);
		ActiveEra::<Runtime>::put(ActiveEraInfo { index: 0, start: Some(0) });
		BondedEras::<Runtime>::put(pezframe_support::BoundedVec::truncate_from(vec![(0, 0)]));

		// Era 1 is planned and its election is still being fetched.
		CurrentEra::<Runtime>::put(1);
		NextElectionPage::<Runtime>::put(0);
		StakingSessionManager::end_session(3);
		assert_eq!(active(), Some(0), "an era started before its election was delivered");

		// Delivered: the next session end starts it.
		NextElectionPage::<Runtime>::kill();
		StakingSessionManager::end_session(4);
		assert_eq!(active(), Some(1));

		// Era 2 planned, and its election never finishes. Era 1 started at session 5.
		CurrentEra::<Runtime>::put(2);
		NextElectionPage::<Runtime>::put(0);
		let cap = SessionsPerEra::get();
		StakingSessionManager::end_session(5 + cap - 2);
		assert_eq!(active(), Some(1), "an era started early with its election unfinished");
		StakingSessionManager::end_session(5 + cap - 1);
		assert_eq!(active(), Some(2), "an unfinished election held the era past the payout cap");
	});
}

/// Work is weighed by trust: each point the relay reports is multiplied by the member's trust in
/// thousandths of the committee's highest. An account People did not seat keeps full weight: it
/// has no exposure, so its share goes to the treasury at era end instead of being spread over
/// the committee.
#[test]
fn work_is_weighed_by_trust_and_outsiders_are_kept_for_the_treasury() {
	use pezpallet_staking_async_rc_client::SessionReport;
	ExtBuilder::<Runtime>::default().build().execute_with(|| {
		pezpallet_staking_async::ActiveEra::<Runtime>::put(
			pezpallet_staking_async::ActiveEraInfo { index: 0, start: Some(0) },
		);
		let (hi, lo, out) =
			(AccountId::from([1u8; 32]), AccountId::from([2u8; 32]), AccountId::from([3u8; 32]));
		let seated = pezframe_support::BoundedVec::try_from(vec![
			(hi.clone(), 200u128),
			(lo.clone(), 100u128),
		])
		.unwrap();
		let people: asset_hub_pezkuwichain_runtime::RuntimeOrigin = pezpallet_xcm::Origin::Xcm(
			testnet_teyrchains_constants::pezkuwichain::locations::PeopleLocation::get(),
		)
		.into();
		pezframe_support::assert_ok!(asset_hub_pezkuwichain_runtime::Komite::set_committee(
			people, 1, seated
		));
		let report = SessionReport::new_terminal(
			200,
			vec![(hi.clone(), 10), (lo.clone(), 10), (out.clone(), 10)],
			None,
		);
		// Through rc-client, the way the relay's report arrives.
		pezframe_support::assert_ok!(
			asset_hub_pezkuwichain_runtime::StakingRcClient::relay_session_report(
				RuntimeOrigin::root(),
				report
			)
		);
		let p = pezpallet_staking_async::ErasRewardPoints::<Runtime>::get(0);
		// Points keep the relay's magnitude -- weighed, not multiplied -- so an era's total
		// stays as far from `u32::MAX` as the relay's own.
		assert_eq!(p.individual.get(&hi).copied(), Some(10));
		assert_eq!(p.individual.get(&lo).copied(), Some(5));
		assert_eq!(p.individual.get(&out).copied(), Some(10));
	});
}

/// The relay names an offence by its own session index; this chain's eras are counted in its
/// own sessions. An offence the relay places in a session that ended during an earlier era here
/// belongs to that era, and must not be charged against the active era's exposures.
#[test]
fn a_relay_offence_lands_in_the_era_its_session_ran_in() {
	use pezpallet_staking_async::{
		ActiveEra, ActiveEraInfo, BondedEras, ErasStakersOverview, Event as StakingEvent,
	};
	use pezpallet_staking_async_rc_client::{AHStakingInterface, Offence, SessionReport};
	type Work = <Runtime as pezpallet_staking_async_rc_client::Config>::AHStakingInterface;
	ExtBuilder::<Runtime>::default().build().execute_with(|| {
		pezframe_system::Pezpallet::<Runtime>::set_block_number(1);
		let offender = AccountId::from([7u8; 32]);
		for era in [0, 1, 2] {
			ErasStakersOverview::<Runtime>::insert(
				era,
				&offender,
				pezsp_staking::PagedExposureMetadata {
					total: 1_000,
					own: 1_000,
					nominator_count: 0,
					page_count: 1,
				},
			);
		}
		// Relay sessions 198, 199 and 200 end in this chain's eras 0, 1 and 2, which start at
		// this chain's sessions 0, 5 and 10.
		let mut bonded = vec![];
		for (era, session, relay) in [(0u32, 0u32, 198u32), (1, 5, 199), (2, 10, 200)] {
			ActiveEra::<Runtime>::put(ActiveEraInfo { index: era, start: Some(era as u64) });
			bonded.push((era, session));
			BondedEras::<Runtime>::put(pezframe_support::BoundedVec::truncate_from(bonded.clone()));
			Work::on_relay_session_report(SessionReport::new_terminal(relay, vec![], None));
		}
		let report = |session: u32| {
			pezframe_system::Pezpallet::<Runtime>::reset_events();
			Work::on_new_offences(
				session,
				vec![Offence {
					offender: offender.clone(),
					reporters: vec![],
					slash_fraction: pezsp_runtime::Perbill::from_percent(10),
				}],
			);
			pezframe_system::Pezpallet::<Runtime>::events()
				.into_iter()
				.filter_map(|r| match r.event {
					RuntimeEvent::Staking(StakingEvent::OffenceReported {
						offence_era, ..
					}) => Some(("reported", offence_era)),
					RuntimeEvent::Staking(StakingEvent::OffenceTooOld { offence_era, .. }) => {
						Some(("too old", offence_era))
					},
					_ => None,
				})
				.collect::<Vec<_>>()
		};

		// An offence in the previous era is charged to that era, not the active one: it may
		// reach this chain after the boundary, and the deferral leaves room for it.
		assert_eq!(report(199), vec![("reported", 1)]);
		// Two eras back is past the deferral window: refused as too old, not charged to era 2.
		assert_eq!(report(198), vec![("too old", 0)]);
		// A session older than anything the book recorded cannot be placed, and is not charged
		// anywhere -- in particular not to the active era.
		assert_eq!(report(150), vec![]);
	});
}

/// Work is weighed by the trust of the committee the active era was elected under, not by the
/// latest snapshot: a member People removes mid-era still holds that era's exposure and keeps
/// its own trust to the era's end, rather than jumping to full weight.
#[test]
fn work_is_weighed_by_the_committee_the_era_was_elected_under() {
	use pezpallet_staking_async_rc_client::SessionReport;
	ExtBuilder::<Runtime>::default().build().execute_with(|| {
		pezpallet_staking_async::ActiveEra::<Runtime>::put(
			pezpallet_staking_async::ActiveEraInfo { index: 0, start: Some(0) },
		);
		let (hi, lo) = (AccountId::from([1u8; 32]), AccountId::from([2u8; 32]));
		let people = || -> asset_hub_pezkuwichain_runtime::RuntimeOrigin {
			pezpallet_xcm::Origin::Xcm(
				testnet_teyrchains_constants::pezkuwichain::locations::PeopleLocation::get(),
			)
			.into()
		};
		let elected = pezframe_support::BoundedVec::try_from(vec![
			(hi.clone(), 200u128),
			(lo.clone(), 100u128),
		])
		.unwrap();
		pezframe_support::assert_ok!(asset_hub_pezkuwichain_runtime::Komite::set_committee(
			people(),
			1,
			elected
		));
		asset_hub_pezkuwichain_runtime::Komite::note_era_planned();
		asset_hub_pezkuwichain_runtime::Komite::note_era_activated();
		// People seats a new committee without lo while era 0 is still running.
		let next = pezframe_support::BoundedVec::try_from(vec![(hi.clone(), 100u128)]).unwrap();
		pezframe_support::assert_ok!(asset_hub_pezkuwichain_runtime::Komite::set_committee(
			people(),
			2,
			next
		));
		let report =
			SessionReport::new_terminal(200, vec![(hi.clone(), 10), (lo.clone(), 10)], None);
		pezframe_support::assert_ok!(
			asset_hub_pezkuwichain_runtime::StakingRcClient::relay_session_report(
				RuntimeOrigin::root(),
				report
			)
		);
		let p = pezpallet_staking_async::ErasRewardPoints::<Runtime>::get(0);
		assert_eq!(p.individual.get(&hi).copied(), Some(10));
		assert_eq!(p.individual.get(&lo).copied(), Some(5));
	});
}

/// The session manager freezes the committee when an era's election is planned, and makes that
/// copy the active era's when the era starts -- the copy work is weighed by.
#[test]
fn the_session_manager_freezes_the_committee_at_planning_and_activation() {
	use asset_hub_pezkuwichain_runtime::staking::StakingSessionManager;
	use pezpallet_session::SessionManager;
	use pezpallet_staking_async::{ActiveEra, ActiveEraInfo, BondedEras, CurrentEra};
	ExtBuilder::<Runtime>::default().build().execute_with(|| {
		ActiveEra::<Runtime>::put(ActiveEraInfo { index: 0, start: Some(0) });
		CurrentEra::<Runtime>::put(0);
		BondedEras::<Runtime>::put(pezframe_support::BoundedVec::truncate_from(vec![(0, 0)]));
		let seated =
			pezframe_support::BoundedVec::try_from(vec![(AccountId::from([1u8; 32]), 7u128)])
				.unwrap();
		let people: asset_hub_pezkuwichain_runtime::RuntimeOrigin = pezpallet_xcm::Origin::Xcm(
			testnet_teyrchains_constants::pezkuwichain::locations::PeopleLocation::get(),
		)
		.into();
		pezframe_support::assert_ok!(asset_hub_pezkuwichain_runtime::Komite::set_committee(
			people, 1, seated
		));
		let committee = pezpallet_komite::Committee::<Runtime>::get();

		// End sessions until staking plans era 1.
		let mut session = 0;
		while CurrentEra::<Runtime>::get() == Some(0) && session < 20 {
			StakingSessionManager::end_session(session);
			session += 1;
		}
		assert_eq!(CurrentEra::<Runtime>::get(), Some(1), "era 1 was never planned");
		assert_eq!(
			pezpallet_komite::PlannedCommittee::<Runtime>::get().map(|s| s.era),
			committee.map(|s| s.era)
		);
		assert!(pezpallet_komite::ActiveCommittee::<Runtime>::get().is_none());
	});
}

/// At each era's start this chain tells People who validates here -- each bonded at least the
/// validator floor -- as `Tnpos::note_bonded` (83, 11, era, accounts): the bytes People's own
/// test decodes. A candidacy there needs one (spec C4).
#[test]
fn the_bond_report_names_every_validator_here() {
	use codec::Encode;
	ExtBuilder::<Runtime>::default().build().execute_with(|| {
		let (a, b) = (AccountId::from([2u8; 32]), AccountId::from([1u8; 32]));
		for v in [&a, &b] {
			pezpallet_staking_async::Validators::<Runtime>::insert(
				v,
				pezpallet_staking_async::ValidatorPrefs::default(),
			);
		}
		let call = asset_hub_pezkuwichain_runtime::staking::bond_report_for_people(3);
		// Sorted, so the same validators always make the same message.
		assert_eq!(call, (83u8, 11u8, 3u32, vec![b, a]).encode());
	});
}

#[test]
fn weight_of_message_increases_when_dealing_with_erc20s() {
	use xcm::VersionedXcm;
	use xcm_runtime_pezapis::fees::runtime_decl_for_xcm_payment_api::XcmPaymentApiV2;
	let message = Xcm::<()>::builder_unsafe().withdraw_asset((Parent, 100u128)).build();
	let versioned = VersionedXcm::<()>::V5(message);
	let regular_asset_weight = Runtime::query_xcm_weight(versioned).unwrap();

	let message = Xcm::<()>::builder_unsafe()
		.withdraw_asset((AccountKey20 { network: None, key: [1u8; 20] }, 100u128))
		.build();
	let versioned = VersionedXcm::<()>::V5(message);
	let weight = Runtime::query_xcm_weight(versioned).unwrap();
	assert!(
		weight.ref_time() > regular_asset_weight.ref_time()
			// The proof size really blows up.
			&& weight.proof_size() > 10 * regular_asset_weight.proof_size()
	);
	assert_eq!(weight, crate::xcm_config::ERC20TransferGasLimit::get());
}

#[test]
fn withdraw_and_deposit_erc20s() {
	let sender: AccountId = ALICE.into();
	let beneficiary: AccountId = BOB.into();
	let revive_account = pezpallet_revive::Pezpallet::<Runtime>::account_id();
	let checking_account =
		asset_hub_pezkuwichain_runtime::xcm_config::ERC20TransfersCheckingAccount::get();
	let initial_hez_amount = 100_000_000_000_000_000u128;
	pezsp_tracing::init_for_tests();

	ExtBuilder::<Runtime>::default().build().execute_with(|| {
		// Bring the revive account to life.
		assert_ok!(Balances::mint_into(&revive_account, initial_hez_amount));
		// We need to give enough funds for every account involved so they
		// can call `Revive::map_account`.
		assert_ok!(Balances::mint_into(&sender, initial_hez_amount));
		assert_ok!(Balances::mint_into(&beneficiary, initial_hez_amount));
		assert_ok!(Balances::mint_into(&checking_account, initial_hez_amount));

		// We need to map all accounts.
		assert_ok!(Revive::map_account(RuntimeOrigin::signed(checking_account.clone())));
		assert_ok!(Revive::map_account(RuntimeOrigin::signed(sender.clone())));
		assert_ok!(Revive::map_account(RuntimeOrigin::signed(beneficiary.clone())));

		let code = erc20_code("MyToken");

		let initial_amount_u256 = U256::from(1_000_000_000_000u128);
		let constructor_data = sol_data::Uint::<256>::abi_encode(&initial_amount_u256);
		let Contract { addr: erc20_address, .. } = bare_instantiate(&sender, code)
			.transaction_limits(TransactionLimits::WeightAndDeposit {
				weight_limit: Weight::from_parts(500_000_000_000, 10 * 1024 * 1024),
				deposit_limit: Balance::MAX,
			})
			.data(constructor_data)
			.build_and_unwrap_contract();

		let sender_balance_before = <Balances as fungible::Inspect<_>>::balance(&sender);

		let erc20_transfer_amount = 100u128;
		let hez_amount_for_fees = 10_000_000_000_000u128;
		// Actual XCM to execute locally.
		let message = Xcm::<RuntimeCall>::builder()
			.withdraw_asset((Parent, hez_amount_for_fees))
			.pay_fees((Parent, hez_amount_for_fees))
			.withdraw_asset((
				AccountKey20 { key: erc20_address.into(), network: None },
				erc20_transfer_amount,
			))
			.deposit_asset(AllCounted(1), beneficiary.clone())
			.refund_surplus()
			.deposit_asset(AllCounted(1), sender.clone())
			.build();
		assert_ok!(PezkuwiXcm::execute(
			RuntimeOrigin::signed(sender.clone()),
			Box::new(VersionedXcm::V5(message)),
			Weight::from_parts(600_000_000_000, 15 * 1024 * 1024),
		));

		// Revive is not taking any fees.
		let sender_balance_after = <Balances as fungible::Inspect<_>>::balance(&sender);
		// Balance after is larger than the difference between balance before and transferred
		// amount because of the refund.
		assert!(sender_balance_after > sender_balance_before - hez_amount_for_fees);

		// Beneficiary receives the ERC20.
		let beneficiary_amount =
			<Revive as fungibles::Inspect<_>>::balance(erc20_address, &beneficiary);
		assert_eq!(beneficiary_amount, erc20_transfer_amount);
	});
}

#[test]
fn non_existent_erc20_will_error() {
	let sender: AccountId = ALICE.into();
	let beneficiary: AccountId = BOB.into();
	let revive_account = pezpallet_revive::Pezpallet::<Runtime>::account_id();
	let checking_account =
		asset_hub_pezkuwichain_runtime::xcm_config::ERC20TransfersCheckingAccount::get();
	let initial_hez_amount = 10_000_000_000_000u128;
	// We try to withdraw an ERC20 token but the address doesn't exist.
	let non_existent_contract_address = [1u8; 20];

	ExtBuilder::<Runtime>::default().build().execute_with(|| {
		// Bring the revive account to life.
		assert_ok!(Balances::mint_into(&revive_account, initial_hez_amount));
		// We need to give enough funds for every account involved so they
		// can call `Revive::map_account`.
		assert_ok!(Balances::mint_into(&sender, initial_hez_amount));
		assert_ok!(Balances::mint_into(&beneficiary, initial_hez_amount));
		assert_ok!(Balances::mint_into(&checking_account, initial_hez_amount));

		// We need to map all accounts.
		assert_ok!(Revive::map_account(RuntimeOrigin::signed(checking_account.clone())));
		assert_ok!(Revive::map_account(RuntimeOrigin::signed(sender.clone())));
		assert_ok!(Revive::map_account(RuntimeOrigin::signed(beneficiary.clone())));

		let hez_amount_for_fees = 1_000_000_000_000u128;
		let erc20_transfer_amount = 100u128;
		let message = Xcm::<RuntimeCall>::builder()
			.withdraw_asset((Parent, hez_amount_for_fees))
			.pay_fees((Parent, hez_amount_for_fees))
			.withdraw_asset((
				AccountKey20 { key: non_existent_contract_address, network: None },
				erc20_transfer_amount,
			))
			.deposit_asset(AllCounted(1), beneficiary.clone())
			.build();
		// Execution fails but doesn't panic.
		assert!(PezkuwiXcm::execute(
			RuntimeOrigin::signed(sender.clone()),
			Box::new(VersionedXcm::V5(message)),
			Weight::from_parts(2_500_000_000, 120_000),
		)
		.is_err());
	});
}

#[test]
fn smart_contract_not_erc20_will_error() {
	let sender: AccountId = ALICE.into();
	let beneficiary: AccountId = BOB.into();
	let revive_account = pezpallet_revive::Pezpallet::<Runtime>::account_id();
	let checking_account =
		asset_hub_pezkuwichain_runtime::xcm_config::ERC20TransfersCheckingAccount::get();
	let initial_hez_amount = 10_000_000_000_000u128;

	ExtBuilder::<Runtime>::default().build().execute_with(|| {
		// Bring the revive account to life.
		assert_ok!(Balances::mint_into(&revive_account, initial_hez_amount));

		// We need to give enough funds for every account involved so they
		// can call `Revive::map_account`.
		assert_ok!(Balances::mint_into(&sender, initial_hez_amount));
		assert_ok!(Balances::mint_into(&beneficiary, initial_hez_amount));
		assert_ok!(Balances::mint_into(&checking_account, initial_hez_amount));

		// We need to map all accounts.
		assert_ok!(Revive::map_account(RuntimeOrigin::signed(checking_account.clone())));
		assert_ok!(Revive::map_account(RuntimeOrigin::signed(sender.clone())));
		assert_ok!(Revive::map_account(RuntimeOrigin::signed(beneficiary.clone())));

		let (code, _) = compile_module("dummy").unwrap();

		let Contract { addr: non_erc20_address, .. } = bare_instantiate(&sender, code)
			.transaction_limits(TransactionLimits::WeightAndDeposit {
				weight_limit: Weight::from_parts(500_000_000_000, 10 * 1024 * 1024),
				deposit_limit: Balance::MAX,
			})
			.build_and_unwrap_contract();

		let hez_amount_for_fees = 1_000_000_000_000u128;
		let erc20_transfer_amount = 100u128;
		let message = Xcm::<RuntimeCall>::builder()
			.withdraw_asset((Parent, hez_amount_for_fees))
			.pay_fees((Parent, hez_amount_for_fees))
			.withdraw_asset((
				AccountKey20 { key: non_erc20_address.into(), network: None },
				erc20_transfer_amount,
			))
			.deposit_asset(AllCounted(1), beneficiary.clone())
			.build();
		// Execution fails but doesn't panic.
		assert!(PezkuwiXcm::execute(
			RuntimeOrigin::signed(sender.clone()),
			Box::new(VersionedXcm::V5(message)),
			Weight::from_parts(2_500_000_000, 120_000),
		)
		.is_err());
	});
}

// Here the contract returns a number but because it can be cast to true
// it still succeeds.
#[test]
fn smart_contract_does_not_return_bool_fails() {
	let sender: AccountId = ALICE.into();
	let beneficiary: AccountId = BOB.into();
	let revive_account = pezpallet_revive::Pezpallet::<Runtime>::account_id();
	let checking_account =
		asset_hub_pezkuwichain_runtime::xcm_config::ERC20TransfersCheckingAccount::get();
	let initial_hez_amount = 10_000_000_000_000u128;

	ExtBuilder::<Runtime>::default().build().execute_with(|| {
		// Bring the revive account to life.
		assert_ok!(Balances::mint_into(&revive_account, initial_hez_amount));

		// We need to give enough funds for every account involved so they
		// can call `Revive::map_account`.
		assert_ok!(Balances::mint_into(&sender, initial_hez_amount));
		assert_ok!(Balances::mint_into(&beneficiary, initial_hez_amount));
		assert_ok!(Balances::mint_into(&checking_account, initial_hez_amount));

		// We need to map all accounts.
		assert_ok!(Revive::map_account(RuntimeOrigin::signed(checking_account.clone())));
		assert_ok!(Revive::map_account(RuntimeOrigin::signed(sender.clone())));
		assert_ok!(Revive::map_account(RuntimeOrigin::signed(beneficiary.clone())));

		// This contract implements the ERC20 interface for `transfer` except it returns a uint256.
		let code = erc20_code("MyTokenFake");

		let initial_amount_u256 = U256::from(1_000_000_000_000u128);
		let constructor_data = sol_data::Uint::<256>::abi_encode(&initial_amount_u256);

		let Contract { addr: non_erc20_address, .. } = bare_instantiate(&sender, code)
			.transaction_limits(TransactionLimits::WeightAndDeposit {
				weight_limit: Weight::from_parts(500_000_000_000, 10 * 1024 * 1024),
				deposit_limit: Balance::MAX,
			})
			.data(constructor_data)
			.build_and_unwrap_contract();

		let hez_amount_for_fees = 1_000_000_000_000u128;
		let erc20_transfer_amount = 100u128;
		let message = Xcm::<RuntimeCall>::builder()
			.withdraw_asset((Parent, hez_amount_for_fees))
			.pay_fees((Parent, hez_amount_for_fees))
			.withdraw_asset((
				AccountKey20 { key: non_erc20_address.into(), network: None },
				erc20_transfer_amount,
			))
			.deposit_asset(AllCounted(1), beneficiary.clone())
			.build();
		// Execution fails but doesn't panic.
		assert!(PezkuwiXcm::execute(
			RuntimeOrigin::signed(sender.clone()),
			Box::new(VersionedXcm::V5(message)),
			Weight::from_parts(2_500_000_000, 220_000),
		)
		.is_err());
	});
}

#[test]
fn expensive_erc20_runs_out_of_gas() {
	let sender: AccountId = ALICE.into();
	let beneficiary: AccountId = BOB.into();
	let revive_account = pezpallet_revive::Pezpallet::<Runtime>::account_id();
	let checking_account =
		asset_hub_pezkuwichain_runtime::xcm_config::ERC20TransfersCheckingAccount::get();
	let initial_hez_amount = 10_000_000_000_000u128;

	ExtBuilder::<Runtime>::default().build().execute_with(|| {
		// Bring the revive account to life.
		assert_ok!(Balances::mint_into(&revive_account, initial_hez_amount));

		// We need to give enough funds for every account involved so they
		// can call `Revive::map_account`.
		assert_ok!(Balances::mint_into(&sender, initial_hez_amount));
		assert_ok!(Balances::mint_into(&beneficiary, initial_hez_amount));
		assert_ok!(Balances::mint_into(&checking_account, initial_hez_amount));

		// We need to map all accounts.
		assert_ok!(Revive::map_account(RuntimeOrigin::signed(checking_account.clone())));
		assert_ok!(Revive::map_account(RuntimeOrigin::signed(sender.clone())));
		assert_ok!(Revive::map_account(RuntimeOrigin::signed(beneficiary.clone())));

		// This contract does a lot more storage writes in `transfer`.
		let code = erc20_code("MyTokenExpensive");

		let initial_amount_u256 = U256::from(1_000_000_000_000u128);
		let constructor_data = sol_data::Uint::<256>::abi_encode(&initial_amount_u256);
		let Contract { addr: non_erc20_address, .. } = bare_instantiate(&sender, code)
			.transaction_limits(TransactionLimits::WeightAndDeposit {
				weight_limit: Weight::from_parts(500_000_000_000, 10 * 1024 * 1024),
				deposit_limit: Balance::MAX,
			})
			.data(constructor_data)
			.build_and_unwrap_contract();

		let hez_amount_for_fees = 1_000_000_000_000u128;
		let erc20_transfer_amount = 100u128;
		let message = Xcm::<RuntimeCall>::builder()
			.withdraw_asset((Parent, hez_amount_for_fees))
			.pay_fees((Parent, hez_amount_for_fees))
			.withdraw_asset((
				AccountKey20 { key: non_erc20_address.into(), network: None },
				erc20_transfer_amount,
			))
			.deposit_asset(AllCounted(1), beneficiary.clone())
			.build();
		// Execution fails but doesn't panic.
		assert!(PezkuwiXcm::execute(
			RuntimeOrigin::signed(sender.clone()),
			Box::new(VersionedXcm::V5(message)),
			Weight::from_parts(2_500_000_000, 120_000),
		)
		.is_err());
	});
}

/// This chain must be able to receive a teleport at all.
///
/// `receive_teleported_asset` carries `u64::MAX` when its benchmark did not produce a
/// measurement -- which is what the generator writes when the benchmark's `CheckedAccount`
/// disagrees with the runtime's `TeleportTracking`, as it did on Zagros. An instruction weighted
/// at `u64::MAX` can never fit in a block, so every incoming teleport would be refused before it
/// executes, and the failure surfaces elsewhere only as an opaque `Overflow` during weight
/// calculation.
///
/// The fix is never a number typed into the weights file. Re-run
/// `pezpallet_xcm_benchmarks::fungible` against this runtime and import the result.
#[test]
fn this_chain_can_be_teleported_to() {
	use asset_hub_pezkuwichain_runtime::weights::xcm::pezpallet_xcm_benchmarks_fungible::WeightInfo as XcmFungibleWeight;

	let weight = XcmFungibleWeight::<Runtime>::receive_teleported_asset();
	assert!(
		weight.ref_time() < u64::MAX / 2,
		"receive_teleported_asset is weighted at {} -- the benchmark for it never ran, and \
		 this chain therefore rejects every teleport into it",
		weight.ref_time()
	);
}

/// EIP-155 chain id. The fork carried an upstream test network's id, so a transaction signed for
/// that network was valid here and wallets listed this chain under its name. Ids from the upstream
/// 4204204xx family are refused outright, and the value is pinned to our own.
#[test]
fn evm_chain_id_is_our_own() {
	let id = <<Runtime as pezpallet_revive::Config>::ChainId as pezframe_support::traits::Get<
		u64,
	>>::get();
	assert!(!(420_420_400..420_420_500).contains(&id), "upstream EVM chain id {id}");
	assert_eq!(id, 1920);
}

/// An approved bounty is funded in the treasury's next spend period, and only through the
/// treasury's `SpendFunds` hook: bounties has no other way to move the value into the bounty's
/// account. Both Asset Hubs had `SpendFunds = ()`, so a bounty could be approved and would sit in
/// `Approved` for ever; the bounties benchmarks found it, failing with `UnexpectedStatus`.
#[test]
fn an_approved_bounty_is_funded_in_the_next_spend_period() {
	use asset_hub_pezkuwichain_runtime::{Bounties, SpendPeriod, System, Treasury};
	use pezframe_support::traits::Hooks;
	use pezpallet_bounties::BountyStatus;

	ExtBuilder::<Runtime>::default().build().execute_with(|| {
		let proposer: AccountId = [9u8; 32].into();
		let value = 10 * UNITS;
		assert_ok!(Balances::mint_into(&proposer, 100 * UNITS));
		assert_ok!(Balances::mint_into(&Treasury::account_id(), 1_000 * UNITS));

		assert_ok!(Bounties::propose_bounty(RuntimeOrigin::signed(proposer), value, b"x".to_vec()));
		assert_ok!(Bounties::approve_bounty(RuntimeOrigin::root(), 0));

		// The first call records the spend period it falls in; the second lands one period later.
		System::set_block_number(1);
		Treasury::on_initialize(1);
		let next = SpendPeriod::get() + 1;
		System::set_block_number(next);
		Treasury::on_initialize(next);

		let bounty = pezpallet_bounties::Bounties::<Runtime>::get(0).expect("the bounty exists");
		assert_eq!(bounty.get_status(), BountyStatus::Funded, "an approved bounty was not funded");
		assert_eq!(Balances::free_balance(Bounties::bounty_account_id(0)), value);
	});
}

/// Who may authorise a runtime upgrade of this chain.
///
/// The mainnet twin of the test asset-hub-zagros carries; it was missing here, which is how the
/// two chains' answers could drift apart without anything noticing. The answer is this chain's
/// own root and the relay chain, and nothing else. People sends this chain instructions -- the
/// treasury's spends arrive from there -- but its authority is over money it is granted, not
/// over the code, so a message from People must not be able to install a runtime.
#[test]
fn governance_authorize_upgrade_works() {
	use pezkuwichain_runtime_constants::system_teyrchain::PEOPLE_ID;
	use pezsp_runtime::Either;

	// no - a teyrchain nobody granted anything to
	assert_err!(
		teyrchains_runtimes_test_utils::test_cases::can_governance_authorize_upgrade::<
			Runtime,
			RuntimeOrigin,
		>(GovernanceOrigin::Location(Location::new(1, Teyrchain(12334)))),
		Either::Right(InstructionError { index: 0, error: XcmError::Barrier })
	);

	// no - People
	assert!(teyrchains_runtimes_test_utils::test_cases::can_governance_authorize_upgrade::<
		Runtime,
		RuntimeOrigin,
	>(GovernanceOrigin::Location(Location::new(1, Teyrchain(PEOPLE_ID))))
	.is_err());

	// ok - this chain's root
	assert_ok!(teyrchains_runtimes_test_utils::test_cases::can_governance_authorize_upgrade::<
		Runtime,
		RuntimeOrigin,
	>(GovernanceOrigin::Origin(RuntimeOrigin::root())));

	// ok - the relay chain, which is the governance location this runtime declares
	assert_eq!(xcm_config::GovernanceLocation::get(), Location::parent());
	assert_ok!(teyrchains_runtimes_test_utils::test_cases::can_governance_authorize_upgrade::<
		Runtime,
		RuntimeOrigin,
	>(GovernanceOrigin::Location(Location::parent())));
}

/// The relay cannot speak here as People, so it cannot reach People's money paths.
///
/// People's pots accept `EnsureXcm<Equals<PeopleLocation>>` and deliberately not Root. From the
/// parent, `DescendOrigin(Teyrchain(People))` computes exactly that location and
/// `AliasOrigin` into it was allowed by `AliasChildLocation` -- one relay message could have
/// spent from the incentive pot as People (L-7, 2026-10-21). Both are refused at the barrier,
/// and People's own message still passes.
#[test]
fn the_relay_cannot_descend_or_alias_into_a_teyrchain() {
	use xcm::latest::prelude::*;
	use xcm_executor::traits::{Properties, ShouldExecute};

	let people = Location::new(1, [Teyrchain(1004)]);
	let transact = || Transact {
		origin_kind: OriginKind::Xcm,
		fallback_max_weight: None,
		call: vec![0u8].into(),
	};
	let unpaid = || UnpaidExecution { weight_limit: Unlimited, check_origin: None };
	let props = || Properties { weight_credit: Weight::zero(), message_id: None };

	let impersonations: Vec<Xcm<asset_hub_pezkuwichain_runtime::RuntimeCall>> = vec![
		Xcm(vec![DescendOrigin([Teyrchain(1004)].into()), unpaid(), transact()]),
		Xcm(vec![unpaid(), AliasOrigin(people.clone()), transact()]),
		Xcm(vec![
			unpaid(),
			ExecuteWithOrigin {
				descendant_origin: Some([Teyrchain(1004)].into()),
				xcm: Xcm(vec![transact()]),
			},
		]),
	];
	for mut message in impersonations {
		assert!(
			<xcm_config::Barrier as ShouldExecute>::should_execute(
				&Location::parent(),
				message.inner_mut(),
				Weight::MAX,
				&mut props(),
			)
			.is_err(),
			"the relay spoke here as a teyrchain: {message:?}"
		);
	}

	let mut from_people: Xcm<asset_hub_pezkuwichain_runtime::RuntimeCall> =
		Xcm(vec![unpaid(), transact()]);
	assert!(
		<xcm_config::Barrier as ShouldExecute>::should_execute(
			&people,
			from_people.inner_mut(),
			Weight::MAX,
			&mut props(),
		)
		.is_ok(),
		"People's own message to the hub must still pass"
	);
}

#[test]
fn every_transaction_is_weighed_as_duqat_signed() {
	use pezframe_support::{dispatch::DispatchClass, traits::Get};
	// A transaction's weight cannot tell which scheme signed it, so the base weight carries
	// the duqat verification cost for all of them (`pezsp_runtime::DUQAT_SIGNATURE_EXTRA_WEIGHT`).
	let weights = asset_hub_pezkuwichain_runtime::RuntimeBlockWeights::get();
	for class in [DispatchClass::Normal, DispatchClass::Operational, DispatchClass::Mandatory] {
		assert_eq!(
			weights.get(class).base_extrinsic,
			asset_hub_pezkuwichain_runtime::weights::ExtrinsicBaseWeight::get()
				+ pezsp_runtime::DUQAT_SIGNATURE_EXTRA_WEIGHT,
		);
	}
}

#[test]
fn election_admin_and_manager_are_root_only() {
	use pezpallet_election_provider_multi_block::{AdminOperation, ManagerOperation, Phase};
	use pezsp_runtime::DispatchError;

	ExtBuilder::<Runtime>::default().build().execute_with(|| {
		pezframe_system::Pezpallet::<Runtime>::set_block_number(1);
		// The external staking-miner account the upstream runtime trusted here
		// (5GBoBNFP9TA7nAk82i6SUZJimerbdhxaRgyC2PVcdYQMdb8e); its key is held outside this
		// network, so it must hold no election power.
		let upstream_miner = AccountId::from(hex!(
			"b65991822483a6c3bd24b1dcf6afd3e270525da1f9c8c22a4373d1e1079e236a"
		));
		assert_noop!(
			asset_hub_pezkuwichain_runtime::MultiBlockElection::manage(
				RuntimeOrigin::signed(upstream_miner.clone()),
				ManagerOperation::ForceSetPhase(Phase::Emergency),
			),
			DispatchError::BadOrigin,
		);
		assert_noop!(
			asset_hub_pezkuwichain_runtime::MultiBlockElection::admin(
				RuntimeOrigin::signed(upstream_miner),
				AdminOperation::SetMinUntrustedScore(Default::default()),
			),
			DispatchError::BadOrigin,
		);
		assert_ok!(asset_hub_pezkuwichain_runtime::MultiBlockElection::manage(
			RuntimeOrigin::root(),
			ManagerOperation::ForceSetPhase(Phase::Emergency),
		));
	});
}

/// Eras follow People's committee. A new committee plans the next era at once; between
/// committees the clock is held, so a member People seats is exposed from its first era rather
/// than validating unexposed until this chain's own clock came round.
mod eras_follow_the_committee {
	use super::*;
	use asset_hub_pezkuwichain_runtime::staking::{SessionsPerEra, StakingSessionManager};
	use pezpallet_session::SessionManager;
	use pezpallet_staking_async::{ActiveEra, ActiveEraInfo, BondedEras, CurrentEra};

	fn seat(era: u32) {
		let members =
			pezframe_support::BoundedVec::try_from(vec![(AccountId::from([1u8; 32]), 7u128)])
				.unwrap();
		let people: RuntimeOrigin = pezpallet_xcm::Origin::Xcm(
			testnet_teyrchains_constants::pezkuwichain::locations::PeopleLocation::get(),
		)
		.into();
		assert_ok!(asset_hub_pezkuwichain_runtime::Komite::set_committee(people, era, members));
	}

	/// Era 1 is active, started at session 1, elected under committee 1. Written as state
	/// rather than planned, so no election is left running for the next era to wait on.
	fn era_one_active() {
		seat(1);
		asset_hub_pezkuwichain_runtime::Komite::note_era_planned();
		asset_hub_pezkuwichain_runtime::Komite::note_era_activated();
		CurrentEra::<Runtime>::put(1);
		ActiveEra::<Runtime>::put(ActiveEraInfo { index: 1, start: Some(0) });
		BondedEras::<Runtime>::put(pezframe_support::BoundedVec::truncate_from(vec![
			(0, 0),
			(1, 1),
		]));
	}

	/// The first committee waits half an era like any other, then plans at once.
	#[test]
	fn a_first_committee_plans_after_half_an_era() {
		ExtBuilder::<Runtime>::default().build().execute_with(|| {
			ActiveEra::<Runtime>::put(ActiveEraInfo { index: 0, start: Some(0) });
			CurrentEra::<Runtime>::put(0);
			BondedEras::<Runtime>::put(pezframe_support::BoundedVec::truncate_from(vec![(0, 0)]));
			seat(1);
			let mut session = 0;
			while CurrentEra::<Runtime>::get() == Some(0) && session < SessionsPerEra::get() {
				StakingSessionManager::end_session(session);
				session += 1;
			}
			assert_eq!(session, SessionsPerEra::get() / 2, "the new committee did not plan an era");
		});
	}

	#[test]
	fn a_new_committee_plans_an_era_and_the_clock_waits_for_it() {
		ExtBuilder::<Runtime>::default().build().execute_with(|| {
			era_one_active();
			// Past where the clock used to plan, short of the cap: nothing is planned.
			for session in 1..SessionsPerEra::get() - 1 {
				StakingSessionManager::end_session(session);
			}
			assert_eq!(
				CurrentEra::<Runtime>::get(),
				Some(1),
				"the clock planned between committees"
			);
		});
		ExtBuilder::<Runtime>::default().build().execute_with(|| {
			era_one_active();
			for session in 1..SessionsPerEra::get() / 2 {
				StakingSessionManager::end_session(session);
			}
			seat(2);
			StakingSessionManager::end_session(SessionsPerEra::get() / 2);
			assert_eq!(
				CurrentEra::<Runtime>::get(),
				Some(2),
				"the new committee waited for the clock"
			);
		});
	}

	#[test]
	fn governance_stopping_eras_is_not_overridden() {
		ExtBuilder::<Runtime>::default().build().execute_with(|| {
			era_one_active();
			pezpallet_staking_async::ForceEra::<Runtime>::put(
				pezpallet_staking_async::Forcing::ForceNone,
			);
			seat(2);
			for session in 1..3 * SessionsPerEra::get() {
				StakingSessionManager::end_session(session);
			}
			assert_eq!(CurrentEra::<Runtime>::get(), Some(1), "a committee overrode governance");
		});
	}

	#[test]
	fn the_clock_takes_over_when_people_falls_silent() {
		ExtBuilder::<Runtime>::default().build().execute_with(|| {
			era_one_active();
			let mut session = 1;
			while CurrentEra::<Runtime>::get() == Some(1) && session < 3 * SessionsPerEra::get() {
				StakingSessionManager::end_session(session);
				session += 1;
			}
			assert_eq!(CurrentEra::<Runtime>::get(), Some(2), "staking stopped without People");
		});
	}
}

mod a_non_transfer_proxy_moves_nothing {
	use super::*;
	use asset_hub_pezkuwichain_runtime::{Proxy, ProxyType};
	use pezframe_support::traits::InstanceFilter;

	fn alice() -> AccountId {
		AccountId::from([1u8; 32])
	}
	fn bob() -> AccountId {
		AccountId::from([2u8; 32])
	}

	#[test]
	fn value_moving_calls_are_refused() {
		let xcm: Xcm<RuntimeCall> = Xcm(vec![]);
		let calls = vec![
			RuntimeCall::Balances(pezpallet_balances::Call::transfer_keep_alive {
				dest: bob().into(),
				value: 1,
			}),
			RuntimeCall::PezkuwiXcm(pezpallet_xcm::Call::execute {
				message: Box::new(VersionedXcm::from(xcm)),
				max_weight: Weight::zero(),
			}),
			RuntimeCall::ForeignAssets(pezpallet_assets::Call::transfer_keep_alive {
				id: Location::parent().into(),
				target: bob().into(),
				amount: 1,
			}),
			RuntimeCall::PoolAssets(pezpallet_assets::Call::transfer_keep_alive {
				id: 1u32.into(),
				target: bob().into(),
				amount: 1,
			}),
			RuntimeCall::AssetConversion(
				pezpallet_asset_conversion::Call::swap_exact_tokens_for_tokens {
					path: vec![],
					amount_in: 1,
					amount_out_min: 1,
					send_to: bob(),
					keep_alive: true,
				},
			),
			RuntimeCall::Staking(pezpallet_staking_async::Call::set_payee {
				payee: pezpallet_staking_async::RewardDestination::Account(bob()),
			}),
			RuntimeCall::Staking(pezpallet_staking_async::Call::bond {
				value: 1,
				payee: pezpallet_staking_async::RewardDestination::Account(bob()),
			}),
			RuntimeCall::NominationPools(pezpallet_nomination_pools::Call::join {
				amount: 1,
				pool_id: 1,
			}),
			RuntimeCall::Referenda(pezpallet_referenda::Call::place_decision_deposit { index: 0 }),
		];
		for call in calls {
			assert!(!ProxyType::NonTransfer.filter(&call), "a delegate could make {call:?}");
		}
	}

	#[test]
	fn the_principals_own_business_is_allowed() {
		let calls = vec![
			RuntimeCall::System(pezframe_system::Call::remark { remark: vec![] }),
			RuntimeCall::Staking(pezpallet_staking_async::Call::set_payee {
				payee: pezpallet_staking_async::RewardDestination::Staked,
			}),
			RuntimeCall::Staking(pezpallet_staking_async::Call::chill {}),
			RuntimeCall::NominationPools(pezpallet_nomination_pools::Call::claim_payout {}),
		];
		for call in calls {
			assert!(ProxyType::NonTransfer.filter(&call), "a delegate could not make {call:?}");
		}
	}

	// The audit's proof of the theft, end to end: the delegate's XCM program is refused and
	// the principal's balance stays where it was.
	#[test]
	fn an_xcm_program_cannot_carry_the_principals_hez_away() {
		ExtBuilder::<Runtime>::default()
			.with_balances(vec![(alice(), 1_000 * UNITS), (bob(), 10 * UNITS)])
			.build()
			.execute_with(|| {
				pezframe_system::Pezpallet::<Runtime>::set_block_number(1);
				assert_ok!(Proxy::add_proxy(
					RuntimeOrigin::signed(alice()),
					bob().into(),
					ProxyType::NonTransfer,
					0
				));
				let msg: Xcm<RuntimeCall> = Xcm(vec![
					WithdrawAsset((Parent, 900 * UNITS).into()),
					DepositAsset {
						assets: AllCounted(1).into(),
						beneficiary: AccountId32 { network: None, id: bob().into() }.into(),
					},
				]);
				let call = RuntimeCall::PezkuwiXcm(pezpallet_xcm::Call::execute {
					message: Box::new(VersionedXcm::from(msg)),
					max_weight: Weight::from_parts(100_000_000_000, 1_000_000),
				});
				let alice_before = Balances::free_balance(alice());
				let bob_before = Balances::free_balance(bob());
				assert_ok!(Proxy::proxy(
					RuntimeOrigin::signed(bob()),
					alice().into(),
					None,
					Box::new(call)
				));
				let refused =
					pezframe_system::Pezpallet::<Runtime>::events().into_iter().any(|r| {
						matches!(
							r.event,
							RuntimeEvent::Proxy(pezpallet_proxy::Event::ProxyExecuted {
								result: Err(_)
							})
						)
					});
				assert!(refused, "the proxied XCM program was not refused");
				assert_eq!(Balances::free_balance(alice()), alice_before);
				assert_eq!(Balances::free_balance(bob()), bob_before);
			});
	}
}

/// WIRING-2: the filter saw only the outermost call, so a wrapper carried the forbidden one in,
/// and the pots that "only People can spend" were open to `Balances::force_transfer`. What
/// another chain may dispatch here is now named, and the wrappers are not among it.
#[test]
fn a_wrapped_or_forced_call_is_not_dispatchable_from_abroad() {
	use asset_hub_pezkuwichain_runtime::{xcm_config::NoTouchingPez, OriginCaller, PezAssetId};
	use pezframe_support::traits::Contains;

	let who = || pezsp_runtime::MultiAddress::<AccountId, ()>::Id(AccountId::new([7u8; 32]));
	let mint = RuntimeCall::Assets(pezpallet_assets::Call::mint {
		id: PezAssetId::get().into(),
		beneficiary: who(),
		amount: 1,
	});
	let refused = vec![
		RuntimeCall::Utility(pezpallet_utility::Call::batch_all { calls: vec![mint.clone()] }),
		RuntimeCall::Utility(pezpallet_utility::Call::force_batch { calls: vec![mint.clone()] }),
		RuntimeCall::Utility(pezpallet_utility::Call::dispatch_as {
			as_origin: Box::new(OriginCaller::system(pezframe_system::RawOrigin::Root)),
			call: Box::new(mint.clone()),
		}),
		RuntimeCall::Balances(pezpallet_balances::Call::force_transfer {
			source: who(),
			dest: who(),
			value: 1,
		}),
		RuntimeCall::System(pezframe_system::Call::set_storage { items: vec![] }),
		// A tunable constant's key alongside any other key is a raw write of that other key.
		RuntimeCall::System(pezframe_system::Call::set_storage {
			items: vec![
				(bridging::XcmBridgeHubRouterByteFee::key().to_vec(), vec![]),
				(b"anything else".to_vec(), vec![]),
			],
		}),
		RuntimeCall::Scheduler(pezpallet_scheduler::Call::schedule {
			when: 1,
			maybe_periodic: None,
			priority: 0,
			call: Box::new(mint),
		}),
	];
	for call in refused {
		assert!(!NoTouchingPez::contains(&call), "XCM can dispatch {call:?}");
	}
	let allowed = vec![
		// The relay's governance tuning the bridge fees, as it does on every Asset Hub.
		RuntimeCall::System(pezframe_system::Call::set_storage {
			items: vec![(bridging::XcmBridgeHubRouterByteFee::key().to_vec(), vec![])],
		}),
		RuntimeCall::System(pezframe_system::Call::authorize_upgrade {
			code_hash: Default::default(),
		}),
		RuntimeCall::Komite(pezpallet_komite::Call::set_committee {
			era: 1,
			members: Default::default(),
		}),
	];
	for call in allowed {
		assert!(NoTouchingPez::contains(&call), "XCM cannot dispatch {call:?}");
	}
}
