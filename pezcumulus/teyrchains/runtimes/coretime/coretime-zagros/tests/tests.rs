// Copyright (C) Parity Technologies (UK) Ltd. and Dijital Kurdistan Tech Institute
// This file is part of Pezcumulus.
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

#![cfg(test)]

use coretime_zagros_runtime::{
	xcm_config::{GovernanceLocation, LocationToAccountId},
	Block, Runtime, RuntimeCall, RuntimeOrigin,
};
use pezframe_support::{assert_err, assert_ok};
use pezsp_core::crypto::Ss58Codec;
use pezsp_runtime::Either;
use testnet_teyrchains_constants::zagros::fee::WeightToFee;
use teyrchains_common::AccountId;
use teyrchains_runtimes_test_utils::GovernanceOrigin;
use xcm::latest::prelude::*;
use xcm_runtime_pezapis::conversions::LocationToAccountHelper;

const ALICE: [u8; 32] = [1u8; 32];

#[test]
fn location_conversion_works() {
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
				[Junction::AccountId32 { network: None, id: AccountId::from(ALICE).into() }],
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
				[Teyrchain(1111), AccountKey20 { network: None, key: [0u8; 20] }],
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
				[Teyrchain(1111), Plurality { id: BodyId::Treasury, part: BodyPart::Voice }],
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
				[Teyrchain(1111), Plurality { id: BodyId::Unit, part: BodyPart::Voice }],
			),
			expected_account_id_str: "5DBoExvojy8tYnHgLL97phNH975CyT45PWTZEeGoBZfAyRMH",
		},
	];

	for tc in test_cases {
		let expected =
			AccountId::from_string(tc.expected_account_id_str).expect("Invalid AccountId string");

		let got = LocationToAccountHelper::<AccountId, LocationToAccountId>::convert_location(
			tc.location.into(),
		)
		.unwrap();

		assert_eq!(got, expected, "{}", tc.description);
	}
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
}

#[test]
fn governance_authorize_upgrade_works() {
	use zagros_runtime_constants::system_teyrchain::{ASSET_HUB_ID, COLLECTIVES_ID};

	// no - random para
	assert_err!(
		teyrchains_runtimes_test_utils::test_cases::can_governance_authorize_upgrade::<
			Runtime,
			RuntimeOrigin,
		>(GovernanceOrigin::Location(Location::new(1, Teyrchain(12334)))),
		Either::Right(InstructionError { index: 0, error: XcmError::Barrier })
	);
	// no - Asset Hub. Upstream expects this to pass because their governance moved there; ours
	// did not. `GovernanceLocation` on this network is the relay, and its own declaration says
	// so: administering a coretime broker or a bridge is not an economic question, and the
	// Asset Hub holds the economy rather than the constitution.
	//
	// The assertion never held here. It arrived with the fork asserting upstream's arrangement
	// and nothing ran it -- the per-push gate type-checked the runtimes without running their
	// integration tests. It surfaced the first time that job reached this file.
	assert_err!(
		teyrchains_runtimes_test_utils::test_cases::can_governance_authorize_upgrade::<
			Runtime,
			RuntimeOrigin,
		>(GovernanceOrigin::Location(Location::new(1, Teyrchain(ASSET_HUB_ID)))),
		Either::Right(InstructionError { index: 0, error: XcmError::Barrier })
	);
	// no - Collectives
	assert_err!(
		teyrchains_runtimes_test_utils::test_cases::can_governance_authorize_upgrade::<
			Runtime,
			RuntimeOrigin,
		>(GovernanceOrigin::Location(Location::new(1, Teyrchain(COLLECTIVES_ID)))),
		Either::Right(InstructionError { index: 0, error: XcmError::Barrier })
	);
	// no - Collectives Voice of Fellows plurality. The barrier used to admit it and the origin
	// check refused it; with the Fellowship retired the barrier no longer names it, so it is
	// turned away at the first instruction instead.
	assert_err!(
		teyrchains_runtimes_test_utils::test_cases::can_governance_authorize_upgrade::<
			Runtime,
			RuntimeOrigin,
		>(GovernanceOrigin::LocationAndDescendOrigin(
			Location::new(1, Teyrchain(COLLECTIVES_ID)),
			Plurality { id: BodyId::Technical, part: BodyPart::Voice }.into()
		)),
		Either::Right(InstructionError { index: 0, error: XcmError::Barrier })
	);

	// ok - relaychain
	assert_ok!(teyrchains_runtimes_test_utils::test_cases::can_governance_authorize_upgrade::<
		Runtime,
		RuntimeOrigin,
	>(GovernanceOrigin::Location(Location::parent())));

	// ok - governance location
	assert_ok!(teyrchains_runtimes_test_utils::test_cases::can_governance_authorize_upgrade::<
		Runtime,
		RuntimeOrigin,
	>(GovernanceOrigin::Location(GovernanceLocation::get())));
}

// Audit 2026-12-19, CAP-1: a NonTransfer delegate moves none of the principal's value.
mod a_non_transfer_proxy_moves_nothing {
	use coretime_zagros_runtime::{
		Balances, Proxy, ProxyType, Runtime, RuntimeCall, RuntimeEvent, RuntimeOrigin, System,
	};
	use pezframe_support::{assert_ok, traits::InstanceFilter, weights::Weight};
	use pezsp_runtime::BuildStorage;
	use testnet_teyrchains_constants::zagros::currency::UNITS;
	use teyrchains_common::AccountId;
	use xcm::latest::prelude::*;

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
				message: Box::new(xcm::VersionedXcm::from(xcm)),
				max_weight: Weight::zero(),
			}),
			RuntimeCall::Broker(pezpallet_broker::Call::purchase { price_limit: 1 }),
			RuntimeCall::Broker(pezpallet_broker::Call::renew { core: 0 }),
			RuntimeCall::Broker(pezpallet_broker::Call::purchase_credit {
				amount: 1,
				beneficiary: bob(),
			}),
			RuntimeCall::Broker(pezpallet_broker::Call::enable_auto_renew {
				core: 0,
				task: 1000,
				workload_end_hint: None,
			}),
		];
		for call in calls {
			assert!(!ProxyType::NonTransfer.filter(&call), "a delegate could make {call:?}");
		}
	}

	#[test]
	fn the_principals_own_business_is_allowed() {
		let calls = vec![
			RuntimeCall::System(pezframe_system::Call::remark { remark: vec![] }),
			RuntimeCall::Broker(pezpallet_broker::Call::drop_history { when: 0 }),
		];
		for call in calls {
			assert!(ProxyType::NonTransfer.filter(&call), "a delegate could not make {call:?}");
		}
	}

	// The audit's proof of the theft, end to end: the delegate's XCM program is refused and
	// both balances stay where they were.
	#[test]
	fn an_xcm_program_cannot_carry_the_principals_hez_away() {
		let mut t = pezframe_system::GenesisConfig::<Runtime>::default().build_storage().unwrap();
		pezpallet_balances::GenesisConfig::<Runtime> {
			balances: vec![(alice(), 1_000 * UNITS), (bob(), 10 * UNITS)],
			..Default::default()
		}
		.assimilate_storage(&mut t)
		.unwrap();
		pezframe_support::__private::pezsp_io::TestExternalities::new(t).execute_with(|| {
			System::set_block_number(1);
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
				message: Box::new(xcm::VersionedXcm::from(msg)),
				max_weight: Weight::from_parts(100_000_000_000, 1_000_000),
			});
			let (alice_before, bob_before) =
				(Balances::free_balance(alice()), Balances::free_balance(bob()));
			assert_ok!(Proxy::proxy(
				RuntimeOrigin::signed(bob()),
				alice().into(),
				None,
				Box::new(call)
			));
			let refused = System::events().into_iter().any(|r| {
				matches!(
					r.event,
					RuntimeEvent::Proxy(pezpallet_proxy::Event::ProxyExecuted { result: Err(_) })
				)
			});
			assert!(refused, "the delegate's XCM program ran");
			assert_eq!(Balances::free_balance(alice()), alice_before);
			assert_eq!(Balances::free_balance(bob()), bob_before);
		});
	}
}
