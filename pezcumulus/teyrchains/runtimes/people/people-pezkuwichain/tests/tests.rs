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

use people_pezkuwichain_runtime::{
	xcm_config::{GovernanceLocation, LocationToAccountId},
	Block, Runtime, RuntimeCall, RuntimeOrigin,
};
use pezframe_support::{assert_err, assert_ok};
use pezsp_core::crypto::Ss58Codec;
use pezsp_runtime::Either;
use testnet_teyrchains_constants::pezkuwichain::fee::WeightToFee;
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

/// Who may tell this chain to accept a new runtime.
///
/// The mainnet twin of the test people-zagros carries. It was missing here entirely, which is
/// how a difference between the two chains' XCM barriers could have gone unnoticed: the twins
/// are supposed to answer this identically, and only one of them was ever asked.
///
/// The answer is the relay chain and its governance, and nothing else. Asset Hub holds the
/// state's money but not its authority -- every power it exercises arrives as an instruction
/// from People, never the reverse -- so a message from there is refused at the barrier.
#[test]
fn governance_authorize_upgrade_works() {
	use pezkuwichain_runtime_constants::system_teyrchain::ASSET_HUB_ID;

	// no - a teyrchain nobody granted anything to
	assert_err!(
		teyrchains_runtimes_test_utils::test_cases::can_governance_authorize_upgrade::<
			Runtime,
			RuntimeOrigin,
		>(GovernanceOrigin::Location(Location::new(1, Teyrchain(12334)))),
		Either::Right(InstructionError { index: 0, error: XcmError::Barrier })
	);

	// no - Asset Hub. Upstream allows this because its governance has moved there; ours has
	// not, and `GovernanceLocation` below is the proof.
	//
	// Refused at the origin rather than at the barrier, and the difference is deliberate. The
	// rewards pallet here is funded from the Asset Hub, so the barrier has to let a message
	// from there arrive at all -- it decides who may speak, not what they may say. What they
	// may say is the origin converter's question, and it converts a sibling into nothing
	// privileged. Two doors rather than one, and the second is the one that belongs here:
	// were this asserted at the barrier, funding could not reach us either.
	assert_err!(
		teyrchains_runtimes_test_utils::test_cases::can_governance_authorize_upgrade::<
			Runtime,
			RuntimeOrigin,
		>(GovernanceOrigin::Location(Location::new(1, Teyrchain(ASSET_HUB_ID)))),
		Either::Right(InstructionError { index: 1, error: XcmError::BadOrigin })
	);

	// ok - the relay chain
	assert_ok!(teyrchains_runtimes_test_utils::test_cases::can_governance_authorize_upgrade::<
		Runtime,
		RuntimeOrigin,
	>(GovernanceOrigin::Location(Location::parent())));

	// ok - the governance location this runtime declares
	assert_ok!(teyrchains_runtimes_test_utils::test_cases::can_governance_authorize_upgrade::<
		Runtime,
		RuntimeOrigin,
	>(GovernanceOrigin::Location(GovernanceLocation::get())));
}

// =============================================================================
// THE COURT'S TWO REGISTERS
// =============================================================================

/// welati decides who sits on the Diwan; the collective is what lets them decide as a court.
/// That is two places holding the same fact, and the only thing keeping them together is that
/// welati writes both. This is the test of that -- at the runtime, because the pallet's own
/// mock has nowhere to relay to.
///
/// It matters because the two halves fail differently. A collective that keeps somebody
/// welati removed is a judge who still votes; one that misses somebody welati seated is a
/// judge who cannot.
mod the_court_roster {
	use super::*;
	use people_pezkuwichain_runtime::{DiwanCollective, Welati};
	use pezsp_runtime::BuildStorage;

	pub(crate) const FOUNDER: [u8; 32] = [9u8; 32];
	const JURIST: [u8; 32] = [10u8; 32];
	const ENGINEER: [u8; 32] = [11u8; 32];

	pub(crate) fn account(raw: [u8; 32]) -> AccountId {
		raw.into()
	}

	/// A founding citizen can be given an office.
	///
	/// Genesis writes citizenship in two pallets and they used to disagree.
	/// `identity-kyc`'s genesis sets the KYC status, the identity hash and `CitizenSince`; the
	/// running path, `confirm_citizenship`, does all of that *and* mints the citizen NFT through
	/// `CitizenNftProvider`. Genesis skipped the mint, so a founding citizen was a citizen by the
	/// register's reckoning and not by `tiki`'s -- and `internal_grant_role` refuses an account
	/// with no NFT.
	///
	/// The failure had no way out. Already being a citizen, the account could not apply again to
	/// earn the mint it had been skipped, so every founding citizen named in genesis was
	/// permanently unappointable. Found on 2026-09-19 when the rehearsal could not qualify its
	/// court.
	///
	/// The assertion is the grant itself rather than the presence of an NFT: what matters is that
	/// the office can be filled, and reading the NFT would pass on a chain where the grant still
	/// refused for some other reason.
	#[test]
	fn a_founding_citizen_can_be_given_an_office() {
		// Not [9u8; 32]: that is `FOUNDER`, and tiki's genesis mints the founder's NFT in its
		// own step. Granting to the founder passes whether or not founding citizens are minted
		// for, which is how the first version of this test came out green with the fix reverted.
		let citizen = account([12u8; 32]);
		let mut t = pezframe_system::GenesisConfig::<Runtime>::default().build_storage().unwrap();

		pezpallet_identity_kyc::GenesisConfig::<Runtime> {
			founding_citizens: vec![(citizen.clone(), pezsp_core::H256::repeat_byte(9))],
			..Default::default()
		}
		.assimilate_storage(&mut t)
		.unwrap();
		pezpallet_tiki::GenesisConfig::<Runtime> {
			founding_citizen: Some(account(FOUNDER)),
			..Default::default()
		}
		.assimilate_storage(&mut t)
		.unwrap();

		let mut ext = pezsp_io::TestExternalities::new(t);
		ext.execute_with(|| {
			pezframe_system::Pezpallet::<Runtime>::set_block_number(1);
			assert_ok!(pezpallet_tiki::Pezpallet::<Runtime>::internal_grant_role(
				&citizen,
				pezpallet_tiki::Tiki::Hiquqnas,
			));
		});
	}

	/// Genesis with a citizen register that exists and two people qualified for the bench.
	pub(crate) fn new_test_ext() -> pezsp_io::TestExternalities {
		let mut t = pezframe_system::GenesisConfig::<Runtime>::default().build_storage().unwrap();

		pezpallet_tiki::GenesisConfig::<Runtime> {
			founding_citizen: Some(account(FOUNDER)),
			founding_government: vec![
				(account(JURIST), pezpallet_tiki::Tiki::Hiquqnas),
				(account(ENGINEER), pezpallet_tiki::Tiki::Bernamenivîs),
			],
			..Default::default()
		}
		.assimilate_storage(&mut t)
		.unwrap();

		let mut ext = pezsp_io::TestExternalities::new(t);
		ext.execute_with(|| pezframe_system::Pezpallet::<Runtime>::set_block_number(1));
		ext
	}

	fn bench() -> Vec<AccountId> {
		Welati::diwan_members().iter().map(|member| member.account.clone()).collect()
	}

	/// The house, its Speaker and the court that genesis seats reach their collectives.
	///
	/// Built as the chain builds it, from the whole runtime's genesis, because the order is the
	/// risk: welati writes the collectives' members, and the collectives' own genesis runs after
	/// it. If that genesis overwrote what welati wrote, the founding house and court would hold
	/// their seats and be unable to vote in either body -- which no pallet's mock can show.
	#[test]
	fn the_founding_bodies_reach_their_collectives_at_genesis() {
		use people_pezkuwichain_runtime::{
			ParliamentCollective, RuntimeGenesisConfig, TikiConfig, WelatiConfig,
		};
		let serok = account([20u8; 32]);
		let (speaker, member, judge) =
			(account([21u8; 32]), account([22u8; 32]), account([23u8; 32]));
		let sorted = |mut v: Vec<AccountId>| {
			v.sort();
			v
		};

		let t = RuntimeGenesisConfig {
			tiki: TikiConfig {
				founding_citizen: Some(account(FOUNDER)),
				founding_government: vec![
					(serok.clone(), pezpallet_tiki::Tiki::Serok),
					(account(JURIST), pezpallet_tiki::Tiki::Hiquqnas),
				],
				..Default::default()
			},
			welati: WelatiConfig {
				founding_parliament: vec![speaker.clone(), member.clone()],
				founding_speaker: Some(speaker.clone()),
				founding_court_elected: vec![judge.clone()],
				founding_court_appointed: vec![account(JURIST)],
				..Default::default()
			},
			..Default::default()
		}
		.build_storage()
		.unwrap();

		pezsp_io::TestExternalities::new(t).execute_with(|| {
			assert_eq!(
				pezpallet_collective::Members::<Runtime, ParliamentCollective>::get(),
				sorted(vec![speaker.clone(), member.clone()]),
				"the founding house cannot vote in its own chamber"
			);
			assert_eq!(
				collective(),
				sorted(vec![judge.clone(), account(JURIST)]),
				"the founding court cannot vote as a court"
			);
			assert_eq!(
				pezpallet_tiki::TikiHolder::<Runtime>::get(pezpallet_tiki::Tiki::SerokiMeclise),
				Some(speaker.clone())
			);
		});
	}

	fn collective() -> Vec<AccountId> {
		pezpallet_collective::Members::<Runtime, DiwanCollective>::get()
	}

	/// Seat a judge the way the state does: the President's own signature, and nothing else.
	///
	/// Root stands in for the President while sudo lives. These tests are about whether the
	/// two registers stay one list, not about who signed.
	fn seat_judge(who: AccountId) -> pezsp_runtime::DispatchResult {
		Welati::appoint_diwan_member(RuntimeOrigin::root(), who.into())
	}

	#[test]
	fn seating_a_judge_puts_them_on_both_registers() {
		new_test_ext().execute_with(|| {
			assert!(bench().is_empty());
			assert!(collective().is_empty());

			assert_ok!(seat_judge(account(JURIST)));

			assert_eq!(bench(), vec![account(JURIST)]);
			assert_eq!(
				collective(),
				vec![account(JURIST)],
				"a judge welati seated who cannot vote is not on the court"
			);
		});
	}

	#[test]
	fn the_two_registers_stay_together_as_the_bench_grows() {
		new_test_ext().execute_with(|| {
			assert_ok!(seat_judge(account(JURIST)));
			assert_ok!(seat_judge(account(ENGINEER)));

			let mut seated = bench();
			let mut voting = collective();
			seated.sort();
			voting.sort();

			assert_eq!(seated.len(), 2);
			assert_eq!(seated, voting, "the bench and the body that votes it must be one list");
		});
	}

	#[test]
	fn a_refused_appointment_leaves_neither_register_touched() {
		// The failure that would be hardest to see: welati rejects the nominee but the
		// collective was already told. Then somebody nobody appointed can vote on the court.
		new_test_ext().execute_with(|| {
			assert_ok!(seat_judge(account(JURIST)));

			// The founder is a citizen and nothing more, so the qualification gate refuses.
			assert!(seat_judge(account(FOUNDER)).is_err());

			assert_eq!(bench(), vec![account(JURIST)]);
			assert_eq!(collective(), vec![account(JURIST)]);
		});
	}

	/// Kept honest about what the qualification pool actually is: a jurist and an engineer
	/// both belong on this bench, and a citizen with neither does not.
	#[test]
	fn the_pool_admits_law_and_the_chain_alike() {
		new_test_ext().execute_with(|| {
			for who in [JURIST, ENGINEER] {
				assert_ok!(seat_judge(account(who)));
			}
			assert_eq!(collective().len(), 2);
		});
	}
}

/// No message from another chain may write the register.
///
/// `ParentAsSuperuser` hands the relay Root here, and Root is what every register call asks
/// for -- so the relay's token-weighted electorate could revoke a citizenship. The rule is a
/// call filter rather than a narrower origin because FRAME's Root bypasses origin filters.
mod the_register_is_not_writable_from_abroad {
	use super::*;
	use people_pezkuwichain_runtime::xcm_config::TheRegisterIsNotWritableFromAbroad as Filter;
	use pezframe_support::traits::Contains;

	#[test]
	fn who_is_a_person_who_holds_office_and_who_sits_are_all_refused() {
		let calls = vec![
			RuntimeCall::IdentityKyc(pezpallet_identity_kyc::Call::revoke_citizenship {
				who: ALICE.into(),
			}),
			RuntimeCall::Welati(pezpallet_welati::Call::confirm_prime_minister {}),
			RuntimeCall::Tiki(pezpallet_tiki::Call::grant_honorary_citizenship {
				dest: AccountId::from(ALICE).into(),
			}),
		];

		for call in calls {
			assert!(!Filter::contains(&call), "an off-chain message reached the register");
		}
	}

	/// The `.kurd` register: the state's names, where payments and sites point. Every call,
	/// including the ones only Parliament or the court may make, is refused from abroad.
	#[test]
	fn the_name_register_is_not_writable_from_abroad() {
		use pezpallet_navnisan::{Call as N, Change, Owner};
		let node = pezpallet_navnisan::kurd_node();
		let who: AccountId = ALICE.into();
		let calls = vec![
			N::commit { commitment: node },
			N::register { label: b"ahmet".to_vec(), owner: who.clone(), secret: [0; 32], years: 1 },
			N::transfer { node, to: who.clone() },
			N::set_account { node, account: Some(who.clone()) },
			N::set_content { node, content: None },
			N::grant { parent: None, label: b"gov".to_vec(), owner: Owner::Governance },
			N::revoke { node },
			N::force_change { node, change: Change::Account(None) },
			N::schedule_revocation { node, reason: node },
			N::set_prices { prices: Default::default() },
			N::lock { label: b"serok".to_vec(), category: 5 },
		];
		for call in calls {
			assert!(
				!Filter::contains(&RuntimeCall::Navnisan(call)),
				"an off-chain message reached the name register"
			);
		}
	}

	/// The founding calls are refused too, so the founding hand is not the relay's.
	///
	/// Three true facts that do not compose: `seat_founding_parliament` accepts Root, a testnet
	/// relay holds a sudo key, and `ParentAsSuperuser` turns the parent into Root here. The
	/// filter runs before the origin is resolved, so the composition never happens -- and it
	/// fails quietly, because a `Transact` dropped on this side does not fail the relay
	/// extrinsic that carried it. A rehearsal was built on exactly that composition and every
	/// call of it vanished.
	///
	/// The second half is the one that matters. A refusal with no local signer behind it is not
	/// a design, it is a chain that cannot be founded: this runtime has no sudo pallet, and its
	/// own Root track wants a referendum, which wants a roll. So the founding hand has to be
	/// named in genesis, and `ensure_root_or_serok` is what accepts the holder.
	#[test]
	fn the_founding_calls_are_refused_and_genesis_names_the_hand_that_can_make_them() {
		let seat = RuntimeCall::Welati(pezpallet_welati::Call::seat_founding_parliament {
			members: vec![AccountId::from(ALICE)],
		});
		assert!(!Filter::contains(&seat), "the founding sequence could be driven from the relay");

		// `PresetId` is a `String`, so the name is spelled out rather than imported: naming
		// `pezsp_genesis_builder` here would mean adding it as a dev-dependency of a runtime
		// that already carries it as a normal one, and a preset id is a wire-level name that
		// has to keep working when it is spelled out anyway.
		let preset = people_pezkuwichain_runtime::genesis_config_presets::get_preset(
			&"local_testnet".into(),
		)
		.expect("the local preset exists");
		let json = core::str::from_utf8(&preset).expect("a preset is utf-8 json");
		assert!(
			json.contains("\"Serok\""),
			"the local preset seats no Serok, so nothing on this chain can make the founding \
			 calls the filter above has just refused to carry"
		);
	}

	#[test]
	fn the_relay_keeps_this_chains_code() {
		let upgrade = RuntimeCall::System(pezframe_system::Call::authorize_upgrade {
			code_hash: Default::default(),
		});
		assert!(Filter::contains(&upgrade), "the upgrade path must stay open");
	}

	/// A register write wrapped in another call, or written to storage directly, is refused.
	///
	/// The filter used to look at the outermost call alone. Each of these carried a register
	/// write past it as Root: `Utility` dispatches its inner calls around every filter when the
	/// origin is Root, `Scheduler` runs a call later as Root, `set_storage` writes the register's
	/// keys without any pallet, and the Council's roster is set by Root and then satisfies
	/// `Tiki`'s admin origin. Found by the L-7 audit, 2026-10-21.
	#[test]
	fn a_register_write_wrapped_or_raw_is_refused() {
		let revoke = RuntimeCall::IdentityKyc(pezpallet_identity_kyc::Call::revoke_citizenship {
			who: ALICE.into(),
		});
		let calls = vec![
			RuntimeCall::Utility(pezpallet_utility::Call::batch_all {
				calls: vec![revoke.clone()],
			}),
			RuntimeCall::Utility(pezpallet_utility::Call::force_batch {
				calls: vec![revoke.clone()],
			}),
			RuntimeCall::Utility(pezpallet_utility::Call::dispatch_as {
				as_origin: Box::new(people_pezkuwichain_runtime::OriginCaller::system(
					pezframe_system::RawOrigin::Root,
				)),
				call: Box::new(revoke.clone()),
			}),
			RuntimeCall::Scheduler(pezpallet_scheduler::Call::schedule {
				when: 1,
				maybe_periodic: None,
				priority: 0,
				call: Box::new(revoke.clone()),
			}),
			RuntimeCall::System(pezframe_system::Call::set_storage {
				items: vec![(b"any key".to_vec(), b"any value".to_vec())],
			}),
			RuntimeCall::Council(pezpallet_collective::Call::set_members {
				new_members: vec![ALICE.into()],
				prime: None,
				old_count: 0,
			}),
		];
		for call in calls {
			assert!(
				!Filter::contains(&call),
				"a register write reached the chain from abroad: {call:?}"
			);
		}
	}

	/// The paths other runtimes build still arrive.
	///
	/// An allowlist that forgot one would close it silently: a filtered `Transact` is not a
	/// failed extrinsic on the chain that sent it. So every call another runtime's code
	/// addresses here is named and must pass.
	#[test]
	fn the_paths_other_chains_build_still_arrive() {
		let calls = vec![
			RuntimeCall::Tnpos(pezpallet_tnpos::Call::note_bonded {
				era: 1,
				bonded: Default::default(),
			}),
			RuntimeCall::Tnpos(pezpallet_tnpos::Call::note_session_performance {
				scored: vec![],
				failed: vec![],
			}),
			RuntimeCall::PezRewards(pezpallet_pez_rewards::Call::note_incentive_funding {
				total: 1,
			}),
			// The relay's governance administering identity, and a user on another chain
			// setting their own.
			RuntimeCall::Identity(pezpallet_identity::Call::add_registrar {
				account: AccountId::from(ALICE).into(),
			}),
			RuntimeCall::Identity(pezpallet_identity::Call::set_identity {
				info: Box::new(Default::default()),
			}),
		];
		for call in calls {
			assert!(Filter::contains(&call), "a cross-chain path was closed: {call:?}");
		}
	}
}

/// The register's scores are read locally, and the oracle's is the only one that can be stale.
///
/// This is the measurement behind putting TNPoS on this chain rather than the relay. Four of
/// the five scores are computed here from state written here, so they are current by
/// construction. The fifth comes from off-chain and carries the observation height the oracle
/// itself reported -- which is what lets `value_if_fresh` turn a stalled oracle into an absent
/// score instead of a confident old one.
///
/// A relay-side TNPoS would have had all five arrive over XCM, and the failure that matters is
/// not all five going stale at once -- that seats nobody and leaves the authorities alone. It
/// is three of five going stale, which seats a committee whose stratum proportions are wrong
/// while storage still says they are right.
mod register_scores {
	use super::*;
	// Borrowed rather than duplicated: two `new_test_ext`s in one file drift, and the second
	// one is always the one that stops matching the runtime.
	use crate::the_court_roster::{account, new_test_ext, FOUNDER};
	use people_pezkuwichain_runtime::people::RegisterScores;
	use pezkuwi_tnpos_primitives::scores::ScoreProvider;

	#[test]
	fn four_scores_are_current_and_the_oracle_carries_its_own_height() {
		new_test_ext().execute_with(|| {
			let who: AccountId = account(FOUNDER);
			pezframe_system::Pezpallet::<Runtime>::set_block_number(500);

			// Computed on this chain, so their height is this block -- not a remembered one.
			for got in [
				RegisterScores::trust_of(&who),
				RegisterScores::tiki_of(&who),
				RegisterScores::perwerde_of(&who),
				RegisterScores::referral_of(&who),
			] {
				assert_eq!(got.last_updated, 500, "a local score claimed a height it did not have");
				assert!(got.value_if_fresh(500, 1).is_some(), "a local score read as stale");
			}

			// The oracle carries its own height: nothing observed means height zero, not this
			// block. Once the chain is older than the window that reads as absent, which is
			// what the type exists for -- a stalled oracle must not hand back a confident old
			// number.
			let staking = RegisterScores::staking_of(&who);
			assert_eq!(staking.last_updated, 0, "the oracle claimed a height it never reported");
			assert!(
				staking.value_if_fresh(500, 4 * 600).is_some(),
				"before the window has elapsed nothing can be stale -- staleness is measured \
				 as an absolute distance, and at block 500 no distance exceeds 2400"
			);

			pezframe_system::Pezpallet::<Runtime>::set_block_number(100_000);
			assert!(
				RegisterScores::staking_of(&who).value_if_fresh(100_000, 4 * 600).is_none(),
				"an unobserved stake must read absent once the window has passed"
			);

			// And the four local ones follow the block, so they never go stale by sitting.
			assert_eq!(RegisterScores::trust_of(&who).last_updated, 100_000);
		});
	}
}

/// The register's rules moved from the binary to storage. Two things must stay true.
mod register_parameters {
	use super::*;
	use pezframe_support::{assert_noop, traits::Get};
	use pezsp_runtime::{traits::BadOrigin, BuildStorage};
	use testnet_teyrchains_constants::pezkuwichain::time::DAYS;

	fn new_test_ext() -> pezsp_io::TestExternalities {
		pezframe_system::GenesisConfig::<Runtime>::default()
			.build_storage()
			.unwrap()
			.into()
	}

	/// Genesis behaves exactly as it did when these were `const`.
	///
	/// A default that drifted from the constant it replaced would change the register's growth
	/// rules on the day of the move, and nothing else in the tree would say so.
	#[test]
	fn the_defaults_are_what_the_constants_were() {
		use people_pezkuwichain_runtime::dynamic_params::qeyd;

		new_test_ext().execute_with(|| {
			// The same expression the default is written with: a rehearsal build compresses the
			// wait on purpose, and asserting the production day there failed every such build.
			assert_eq!(
				qeyd::VouchingWaitingPeriod::get(),
				pezkuwi_runtime_common::rehearsal_period!(1 * DAYS, DAYS)
			);
			assert_eq!(qeyd::ReferralScoreCeiling::get(), 50);
			assert_eq!(qeyd::SuspensionRevocationFloor::get(), 3);
			assert_eq!(qeyd::SuspensionRevocationPercent::get(), 20);
			assert_eq!(qeyd::PenaltyPerRevocation::get(), 10);
		});
	}

	/// The slow track turns them, and nothing faster does -- not even Root.
	///
	/// Root reaches this chain in twenty-eight days through track 0, and from the relay
	/// directly. Either one left in `AdminOrigin` would make the ninety-day track optional,
	/// and an optional slow path is a fast path. The court is excluded for a different reason:
	/// it writes the register's entries, and a body that also sets the rules for writing them
	/// has no rule above it.
	#[test]
	fn only_the_slow_track_turns_them() {
		use people_pezkuwichain_runtime::{
			dynamic_params::qeyd, governance::pezpallet_custom_origins, Parameters,
			RuntimeParameters,
		};

		let widen = || {
			RuntimeParameters::Qeyd(qeyd::Parameters::ReferralScoreCeiling(
				qeyd::ReferralScoreCeiling,
				Some(50_000),
			))
		};

		new_test_ext().execute_with(|| {
			assert_noop!(
				Parameters::set_parameter(
					RuntimeOrigin::signed(AccountId::from([1u8; 32])),
					widen()
				),
				BadOrigin
			);
			// Root is the one that has to be refused here. It is the origin a proposal would
			// reach for if the slow track were merely inconvenient.
			assert_noop!(Parameters::set_parameter(RuntimeOrigin::root(), widen()), BadOrigin);

			let track = pezpallet_custom_origins::Origin::QeydRules;
			assert_ok!(Parameters::set_parameter(track.into(), widen()));
			assert_eq!(qeyd::ReferralScoreCeiling::get(), 50_000);
		});
	}
}

/// An account can let another location act as it, and take that permission back.
///
/// Aliasing is on for this chain: `xcm_config::TrustedAliasers` admits a child of the origin, the
/// same account on a sibling system chain, the Asset Hub's root, and whatever an account has
/// authorized for itself. The last of these is the only rule a user controls, so it is the one
/// asserted here -- that the authorization is what opens the door, that it opens it for exactly
/// the location named, and that removing it closes it again. The hold behind it is what makes
/// `add_authorized_alias` succeed at all: with `AuthorizedAliasConsideration = Disabled` the
/// call is refused and the first `add_authorized_alias` below fails.
mod authorized_aliases {
	use super::*;
	use people_pezkuwichain_runtime::{xcm_config::XcmConfig, Balances, PezkuwiXcm};
	use pezframe_support::traits::{fungible::Mutate, ContainsPair};
	use pezsp_runtime::BuildStorage;
	use testnet_teyrchains_constants::pezkuwichain::currency::UNITS;

	#[test]
	fn authorized_aliases_work() {
		let mut ext: pezsp_io::TestExternalities =
			pezframe_system::GenesisConfig::<Runtime>::default()
				.build_storage()
				.unwrap()
				.into();
		ext.execute_with(|| {
			pezframe_system::Pezpallet::<Runtime>::set_block_number(1);

			let alice: AccountId = ALICE.into();
			let local_alice = Location::new(0, AccountId32 { network: None, id: ALICE });
			// A user teyrchain: the same-account rule covers system chains only, so nothing
			// but Alice's own authorization can let this one in.
			let alice_on_sibling_para =
				Location::new(1, [Teyrchain(2000), AccountId32 { network: None, id: ALICE }]);
			let alice_on_relay = Location::new(1, AccountId32 { network: None, id: ALICE });
			let bob_on_relay = Location::new(1, AccountId32 { network: None, id: [42_u8; 32] });

			assert_ok!(Balances::mint_into(&alice, 2 * UNITS));

			// The same account on a sibling system chain needs no authorization.
			let alice_on_asset_hub =
				Location::new(1, [Teyrchain(1000), AccountId32 { network: None, id: ALICE }]);
			assert!(<XcmConfig as xcm_executor::Config>::Aliasers::contains(
				&alice_on_asset_hub,
				&local_alice
			));

			// None of them may alias into `local_alice` before she says so.
			for aliaser in [&alice_on_sibling_para, &alice_on_relay, &bob_on_relay] {
				assert!(!<XcmConfig as xcm_executor::Config>::Aliasers::contains(
					aliaser,
					&local_alice
				));
			}

			// Alice authorizes `alice_on_sibling_para`.
			assert_ok!(PezkuwiXcm::add_authorized_alias(
				RuntimeOrigin::signed(alice.clone()),
				Box::new(alice_on_sibling_para.clone().into()),
				None
			));
			assert!(<XcmConfig as xcm_executor::Config>::Aliasers::contains(
				&alice_on_sibling_para,
				&local_alice
			));
			for aliaser in [&alice_on_relay, &bob_on_relay] {
				assert!(!<XcmConfig as xcm_executor::Config>::Aliasers::contains(
					aliaser,
					&local_alice
				));
			}

			// Alice authorizes `alice_on_relay` as well.
			assert_ok!(PezkuwiXcm::add_authorized_alias(
				RuntimeOrigin::signed(alice.clone()),
				Box::new(alice_on_relay.clone().into()),
				None
			));
			for aliaser in [&alice_on_relay, &alice_on_sibling_para] {
				assert!(<XcmConfig as xcm_executor::Config>::Aliasers::contains(
					aliaser,
					&local_alice
				));
			}

			// Removing one authorization closes that door and leaves the other open.
			assert_ok!(PezkuwiXcm::remove_authorized_alias(
				RuntimeOrigin::signed(alice.clone()),
				Box::new(alice_on_relay.clone().into())
			));
			assert!(!<XcmConfig as xcm_executor::Config>::Aliasers::contains(
				&alice_on_relay,
				&local_alice
			));
			assert!(<XcmConfig as xcm_executor::Config>::Aliasers::contains(
				&alice_on_sibling_para,
				&local_alice
			));
		});
	}
}

/// The founding Serok answers to the court, as an elected Serok would -- not to the Council.
///
/// Every founding office used to be recorded as an appointment, and an appointed role is
/// revoked by the admin origin, which a Council majority satisfies. So the Council could take
/// the founding Serok's tiki, and the register's own consistency check failed from genesis
/// (L-7, 2026-10-21).
mod the_founding_serok {
	use super::*;
	use people_pezkuwichain_runtime::{CouncilCollective, Tiki};
	use pezsp_runtime::BuildStorage;

	const SEROK: [u8; 32] = [21u8; 32];

	#[test]
	fn is_recorded_as_elected_and_beyond_the_councils_reach() {
		let mut t = pezframe_system::GenesisConfig::<Runtime>::default().build_storage().unwrap();
		pezpallet_tiki::GenesisConfig::<Runtime> {
			founding_citizen: Some(AccountId::from([9u8; 32])),
			founding_government: vec![(AccountId::from(SEROK), pezpallet_tiki::Tiki::Serok)],
			..Default::default()
		}
		.assimilate_storage(&mut t)
		.unwrap();

		pezsp_io::TestExternalities::new(t).execute_with(|| {
			let serok = AccountId::from(SEROK);
			assert_eq!(
				pezpallet_tiki::RoleAssignmentTypeOf::<Runtime>::get(
					&serok,
					pezpallet_tiki::Tiki::Serok
				),
				Some(pezpallet_tiki::RoleAssignmentType::Elected),
			);

			let council_majority: RuntimeOrigin =
				pezpallet_collective::RawOrigin::<AccountId, CouncilCollective>::Members(3, 3)
					.into();
			assert!(Tiki::revoke_tiki(
				council_majority,
				serok.clone().into(),
				pezpallet_tiki::Tiki::Serok
			)
			.is_err());
			assert!(pezpallet_tiki::Pezpallet::<Runtime>::has_tiki(
				&serok,
				&pezpallet_tiki::Tiki::Serok
			));
		});
	}
}

/// A staker confirmed by the noters stands for the Stake stratum however long they have held.
///
/// The committee read the score's holding duration as the height it was observed at, so after
/// the chain's first hours every staker looked stale and the stratum admitted nobody
/// (L-7, 2026-10-21).
mod the_stake_stratum {
	use super::*;
	use people_pezkuwichain_runtime::people::{RegisterScores, TnposMaxScoreAge};
	use pezkuwi_tnpos_primitives::scores::ScoreProvider;
	use pezpallet_staking_score::StakingSource;

	#[test]
	fn a_long_held_confirmed_stake_is_fresh() {
		pezsp_io::TestExternalities::default().execute_with(|| {
			let who = AccountId::from([31u8; 32]);
			let now: u32 = 200_000;
			pezframe_system::Pezpallet::<Runtime>::set_block_number(now);

			pezpallet_staking_score::CachedStakingDetails::<Runtime>::insert(
				&who,
				StakingSource::RelayChain,
				pezpallet_staking_score::StakingDetails {
					staked_amount: 1_000 * pezpallet_staking_score::UNITS,
					nominations_count: 1,
					unlocking_chunks_count: 0,
				},
			);
			// Held since block 50 000, confirmed by a noter a thousand blocks ago.
			pezpallet_staking_score::StakingStartBlock::<Runtime>::insert(&who, 50_000u32);
			pezpallet_staking_score::StakeFirstSeen::<Runtime>::insert(&who, 50_000u32);
			pezpallet_staking_score::LastConfirmed::<Runtime>::insert(
				&who,
				StakingSource::RelayChain,
				now - 1_000,
			);

			let snapshot = RegisterScores::staking_of(&who);
			assert!(
				snapshot.value_if_fresh(now, TnposMaxScoreAge::get()).is_some_and(|v| v > 0),
				"a confirmed stake read as stale: {snapshot:?}"
			);
		});
	}
}

/// `evict` is free and anyone may call it, so it must be charged for its heaviest path. Its
/// benchmark reads the court's gate. The house's gate reads `ParliamentMembers`, which is the
/// read `switch_stratum` measures, and the call must cover that read in both time and proof.
#[test]
fn evict_is_charged_for_the_house_gate() {
	use pezframe_support::dispatch::GetDispatchInfo;
	use pezpallet_tnpos::WeightInfo;
	type W = <Runtime as pezpallet_tnpos::Config>::WeightInfo;

	let charged = RuntimeCall::Tnpos(pezpallet_tnpos::Call::evict { who: AccountId::from(ALICE) })
		.get_dispatch_info()
		.call_weight;
	assert!(charged.all_gte(W::switch_stratum()), "{charged:?} < {:?}", W::switch_stratum());
	assert!(charged.all_gte(W::evict()));
}

/// Leaving of one's own accord clears what a revocation clears: the seat, the collective's
/// copy of it, and the trust standing. A judge who renounced used to keep the bench and the
/// vote with nobody able to remove them, and the score kept drawing reward shares for good.
mod renouncing_clears_seat_and_standing {
	use super::the_court_roster::{account, new_test_ext};
	use super::*;
	use people_pezkuwichain_runtime::{DiwanCollective, IdentityKyc, Welati};
	use pezframe_support::assert_ok;
	use pezpallet_identity_kyc::types::KycLevel;

	const JURIST: [u8; 32] = [10u8; 32];

	#[test]
	fn a_judge_who_renounces_leaves_the_bench_and_the_score() {
		new_test_ext().execute_with(|| {
			let judge = account(JURIST);
			// Genesis mints the founding government's NFT; the register entry is the other half
			// of being a citizen.
			pezpallet_identity_kyc::KycStatuses::<Runtime>::insert(&judge, KycLevel::Approved);
			pezpallet_identity_kyc::CitizenCount::<Runtime>::mutate(|n| *n += 1);
			assert_ok!(Welati::appoint_diwan_member(RuntimeOrigin::root(), judge.clone().into()));
			pezpallet_trust::TrustScores::<Runtime>::insert(&judge, 100);
			pezpallet_trust::TotalActiveTrustScore::<Runtime>::put(100);

			assert_ok!(IdentityKyc::renounce_citizenship(RuntimeOrigin::signed(judge.clone())));

			assert!(Welati::diwan_members().iter().all(|m| m.account != judge));
			assert!(
				!pezpallet_collective::Members::<Runtime, DiwanCollective>::get().contains(&judge)
			);
			assert_eq!(pezpallet_trust::TrustScores::<Runtime>::get(&judge), 0);
			assert_eq!(pezpallet_trust::TotalActiveTrustScore::<Runtime>::get(), 0);
		});
	}
}

/// A NonTransfer delegate is told what it may do, not what it may not. The filter used to be a
/// list of exclusions, and `Vesting::vested_transfer` was not on it: a delegate the principal
/// had limited could move the principal's balance to itself.
mod a_non_transfer_proxy_moves_nothing {
	use super::*;
	use people_pezkuwichain_runtime::ProxyType;
	use pezframe_support::traits::InstanceFilter;

	fn bob() -> AccountId {
		AccountId::from([2u8; 32])
	}

	#[test]
	fn value_moving_calls_are_refused() {
		let calls = vec![
			RuntimeCall::Vesting(pezpallet_vesting::Call::vested_transfer {
				target: bob().into(),
				schedule: pezpallet_vesting::VestingInfo::new(500, 500, 0),
			}),
			RuntimeCall::Balances(pezpallet_balances::Call::transfer_keep_alive {
				dest: bob().into(),
				value: 1,
			}),
			RuntimeCall::Recovery(pezpallet_recovery::Call::set_friend_groups {
				friend_groups: vec![],
			}),
			RuntimeCall::Society(pezpallet_society::Call::bid { value: 1 }),
			RuntimeCall::Identity(pezpallet_identity::Call::set_subs { subs: vec![] }),
			RuntimeCall::Identity(pezpallet_identity::Call::add_sub {
				sub: bob().into(),
				data: pezpallet_identity::Data::None,
			}),
			RuntimeCall::Identity(pezpallet_identity::Call::set_account_id {
				index: 0,
				new: bob().into(),
			}),
			RuntimeCall::Welati(pezpallet_welati::Call::spend_budget {
				beneficiary: bob(),
				amount: 1,
			}),
			RuntimeCall::IdentityKyc(pezpallet_identity_kyc::Call::renounce_citizenship {}),
		];
		for call in calls {
			assert!(!ProxyType::NonTransfer.filter(&call), "a delegate could make {call:?}");
		}
	}

	#[test]
	fn the_principals_own_business_is_allowed() {
		let calls = vec![
			RuntimeCall::Vesting(pezpallet_vesting::Call::vest {}),
			RuntimeCall::System(pezframe_system::Call::remark { remark: vec![] }),
			RuntimeCall::Messaging(pezpallet_messaging::Call::acknowledge_messages {}),
		];
		for call in calls {
			assert!(ProxyType::NonTransfer.filter(&call), "a delegate could not make {call:?}");
		}
	}
}

/// Audit 2026-12-17, REG-3: a role earned by a referral count goes when the count does. A voucher
/// could otherwise hold enough unverified accounts at once to cross a threshold, collect the
/// role, and have every one of them leave -- leaving is never charged to the voucher.
mod an_earned_role_follows_its_count {
	use people_pezkuwichain_runtime::{IdentityKyc, Referral, Runtime, RuntimeOrigin, Tiki};
	use pezframe_support::assert_ok;
	use pezpallet_identity_kyc::types::{CitizenNftProvider, KycLevel, OnKycApproved};
	use pezsp_runtime::BuildStorage;
	use teyrchains_common::AccountId;

	fn voucher() -> AccountId {
		[12u8; 32].into()
	}

	fn ext() -> pezsp_io::TestExternalities {
		let mut t = pezframe_system::GenesisConfig::<Runtime>::default().build_storage().unwrap();
		pezpallet_identity_kyc::GenesisConfig::<Runtime> {
			founding_citizens: vec![(voucher(), pezsp_core::H256::repeat_byte(9))],
			..Default::default()
		}
		.assimilate_storage(&mut t)
		.unwrap();
		pezpallet_tiki::GenesisConfig::<Runtime> {
			founding_citizen: Some([9u8; 32].into()),
			..Default::default()
		}
		.assimilate_storage(&mut t)
		.unwrap();
		let mut ext = pezsp_io::TestExternalities::new(t);
		ext.execute_with(|| pezframe_system::Pezpallet::<Runtime>::set_block_number(1));
		ext
	}

	/// `threshold` citizens the voucher approved, made as `confirm_citizenship` makes them.
	fn vouch_for_threshold() -> Vec<AccountId> {
		let threshold = <Runtime as pezpallet_referral::Config>::AssociationHeadThreshold::get();
		let sybils: Vec<AccountId> = (0..threshold)
			.map(|i| {
				let mut raw = [0u8; 32];
				raw[0] = 0x5b;
				raw[1..5].copy_from_slice(&i.to_le_bytes());
				raw.into()
			})
			.collect();
		for s in &sybils {
			pezpallet_identity_kyc::KycStatuses::<Runtime>::insert(s, KycLevel::Approved);
			pezpallet_identity_kyc::CitizenCount::<Runtime>::mutate(|n| *n += 1);
			assert_ok!(<Tiki as CitizenNftProvider<AccountId>>::mint_citizen_nft_confirmed(s));
			<Referral as OnKycApproved<AccountId>>::on_kyc_approved(s, &voucher(), None);
		}
		sybils
	}

	fn holds_the_role() -> bool {
		pezpallet_tiki::UserTikis::<Runtime>::get(&voucher())
			.contains(&pezpallet_tiki::Tiki::SerokêKomele)
	}

	#[test]
	fn the_role_leaves_with_the_citizens_who_earned_it() {
		ext().execute_with(|| {
			let sybils = vouch_for_threshold();
			assert!(holds_the_role(), "the role was not awarded at the threshold");
			assert_ok!(IdentityKyc::renounce_citizenship(RuntimeOrigin::signed(sybils[0].clone())));
			assert!(!holds_the_role(), "the role outlived the count that earned it");
		});
	}

	/// The same title given another way -- here the exam path -- is not the count's to undo.
	#[test]
	fn a_role_the_count_did_not_award_stays() {
		ext().execute_with(|| {
			assert_ok!(Tiki::grant_earned_role(
				RuntimeOrigin::root(),
				voucher().into(),
				pezpallet_tiki::Tiki::SerokêKomele,
			));
			let sybils = vouch_for_threshold();
			assert_ok!(IdentityKyc::renounce_citizenship(RuntimeOrigin::signed(sybils[0].clone())));
			assert!(holds_the_role(), "a role the count did not award was taken with it");
		});
	}

	/// The count's role taken away by another path and then given back by the exam is the exam's.
	#[test]
	fn a_role_that_left_and_came_back_another_way_is_not_the_counts() {
		ext().execute_with(|| {
			let sybils = vouch_for_threshold();
			assert_ok!(pezpallet_tiki::Pezpallet::<Runtime>::internal_revoke_role(
				&voucher(),
				pezpallet_tiki::Tiki::SerokêKomele,
			));
			assert_ok!(Tiki::grant_earned_role(
				RuntimeOrigin::root(),
				voucher().into(),
				pezpallet_tiki::Tiki::SerokêKomele,
			));
			assert_ok!(IdentityKyc::renounce_citizenship(RuntimeOrigin::signed(sybils[0].clone())));
			assert!(holds_the_role(), "the count took back a role it no longer awarded");
		});
	}

	#[test]
	fn a_revocation_takes_the_role_and_a_restoration_gives_it_back() {
		ext().execute_with(|| {
			let sybils = vouch_for_threshold();
			assert_ok!(IdentityKyc::revoke_citizenship(RuntimeOrigin::root(), sybils[0].clone()));
			assert!(!holds_the_role(), "a revoked citizen still counted toward the role");
			assert_ok!(IdentityKyc::restore_citizenship(RuntimeOrigin::root(), sybils[0].clone()));
			assert!(holds_the_role(), "the restored count did not give the role back");
		});
	}
}

// Audit 2026-12-19, SURFACE-A-1: a seat that does not vote is not counted for the motion.
mod silence_is_not_assent {
	use super::*;
	use codec::Encode;
	use people_pezkuwichain_runtime::{people::DiwanRoster, DiwanCollective, RuntimeEvent};
	use pezframe_support::{dispatch::GetDispatchInfo, traits::Get};
	use pezpallet_welati::CourtRoster;
	use pezsp_runtime::{traits::Hash, BuildStorage};

	fn judge(n: u8) -> AccountId {
		AccountId::from([n; 32])
	}

	type Court = pezpallet_collective::Pezpallet<Runtime, DiwanCollective>;

	/// Opens a two-thirds motion by `proposer`, has `ayes` and `nays` vote, lets the period
	/// run out and closes it; returns whether it was approved.
	fn motion(proposer: u8, ayes: &[u8], nays: &[u8], nonce: u8) -> bool {
		let proposal = RuntimeCall::System(pezframe_system::Call::remark { remark: vec![nonce] });
		let len = proposal.encoded_size() as u32;
		let weight = proposal.get_dispatch_info().call_weight;
		let hash = <Runtime as pezframe_system::Config>::Hashing::hash_of(&proposal);
		let index = pezpallet_collective::ProposalCount::<Runtime, DiwanCollective>::get();
		assert_ok!(Court::propose(
			RuntimeOrigin::signed(judge(proposer)),
			8,
			Box::new(proposal),
			len
		));
		// The proposer's own aye is not implied here; it is cast like any other.
		for a in core::iter::once(&proposer).chain(ayes) {
			assert_ok!(Court::vote(RuntimeOrigin::signed(judge(*a)), hash, index, true));
		}
		for n in nays {
			assert_ok!(Court::vote(RuntimeOrigin::signed(judge(*n)), hash, index, false));
		}
		let now = pezframe_system::Pezpallet::<Runtime>::block_number();
		let duration: u32 =
			<Runtime as pezpallet_collective::Config<DiwanCollective>>::MotionDuration::get();
		pezframe_system::Pezpallet::<Runtime>::set_block_number(now + duration + 1);
		assert_ok!(Court::close(RuntimeOrigin::signed(judge(1)), hash, index, weight, len));
		pezframe_system::Pezpallet::<Runtime>::events().into_iter().any(|r| {
			matches!(
				r.event,
				RuntimeEvent::Diwan(pezpallet_collective::Event::Approved { proposal_hash })
					if proposal_hash == hash
			)
		})
	}

	#[test]
	fn one_judge_and_silence_rule_nothing_and_a_bare_majority_is_not_two_thirds() {
		let t = pezframe_system::GenesisConfig::<Runtime>::default().build_storage().unwrap();
		pezsp_io::TestExternalities::new(t).execute_with(|| {
			pezframe_system::Pezpallet::<Runtime>::set_block_number(1);
			DiwanRoster::set_members((1..=11).map(judge).collect());
			assert_eq!(pezpallet_collective::Prime::<Runtime, DiwanCollective>::get(), None);
			// The judge whose account sorts first proposes, and nobody else votes.
			assert!(!motion(1, &[], &[], 0), "one judge and ten silent seats made a ruling");
			// Six for, three against, two silent: a majority, not the court's two thirds.
			assert!(!motion(2, &[3, 4, 5, 6, 7], &[8, 9, 10], 1), "six of eleven made two thirds");
			// Eight who vote for it are two thirds.
			assert!(motion(2, &[3, 4, 5, 6, 7, 8, 9], &[], 2));
		});
	}
}

/// The relay cannot speak here as the Asset Hub, so it cannot report the incentive pot's
/// funding in the hub's name (audit 2026-12-22, MONEY-1). The three ways to become a teyrchain
/// from the parent are refused at the barrier, and the hub's own message still passes.
#[test]
fn the_relay_cannot_descend_or_alias_into_a_teyrchain() {
	use people_pezkuwichain_runtime::xcm_config::Barrier;
	use pezframe_support::weights::Weight;
	use xcm_executor::traits::{Properties, ShouldExecute};

	let hub = Location::new(1, [Teyrchain(1000)]);
	let transact = || Transact {
		origin_kind: OriginKind::Xcm,
		fallback_max_weight: None,
		call: vec![0u8].into(),
	};
	let unpaid = || UnpaidExecution { weight_limit: Unlimited, check_origin: None };
	let props = || Properties { weight_credit: Weight::zero(), message_id: None };

	let impersonations: Vec<Xcm<RuntimeCall>> = vec![
		Xcm(vec![unpaid(), DescendOrigin([Teyrchain(1000)].into()), transact()]),
		Xcm(vec![DescendOrigin([Teyrchain(1000)].into()), unpaid(), transact()]),
		Xcm(vec![unpaid(), AliasOrigin(hub.clone()), transact()]),
		Xcm(vec![
			unpaid(),
			ExecuteWithOrigin {
				descendant_origin: Some([Teyrchain(1000)].into()),
				xcm: Xcm(vec![transact()]),
			},
		]),
	];
	for mut message in impersonations {
		assert!(
			<Barrier as ShouldExecute>::should_execute(
				&Location::parent(),
				message.inner_mut(),
				Weight::MAX,
				&mut props(),
			)
			.is_err(),
			"the relay spoke here as a teyrchain: {message:?}"
		);
	}

	let mut from_the_hub: Xcm<RuntimeCall> = Xcm(vec![unpaid(), transact()]);
	assert!(
		<Barrier as ShouldExecute>::should_execute(
			&hub,
			from_the_hub.inner_mut(),
			Weight::MAX,
			&mut props(),
		)
		.is_ok(),
		"the hub's own message must still pass"
	);
	let mut from_the_relay: Xcm<RuntimeCall> = Xcm(vec![unpaid(), transact()]);
	assert!(
		<Barrier as ShouldExecute>::should_execute(
			&Location::parent(),
			from_the_relay.inner_mut(),
			Weight::MAX,
			&mut props(),
		)
		.is_ok(),
		"the relay speaking as itself must still pass"
	);
}
