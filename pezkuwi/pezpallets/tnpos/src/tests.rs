// This file is part of PezkuwiChain.

// Copyright (C) Dijital Kurdistan Tech Institute
// SPDX-License-Identifier: Apache-2.0

use crate::{mock::*, *};
use pezframe_support::{assert_noop, assert_ok};
use pezsp_io::hashing::blake2_256;

#[test]
fn genesis_installs_the_nine_strata() {
	new_test_ext().execute_with(|| {
		assert_eq!(Strata::<Test>::get().len(), 9);
		assert_eq!(CurrentEra::<Test>::get(), 0);
		assert!(CurrentCommittee::<Test>::get().is_empty());
	});
}

#[test]
fn genesis_refuses_a_configuration_that_cannot_be_seated() {
	// Four strata cannot clear MIN_STRATA, so building genesis with them must fail rather
	// than start a chain whose committee is below the security budget from block zero.
	assert!(std::panic::catch_unwind(|| { new_test_ext_with_strata(4) }).is_err());
}

#[test]
fn set_strata_requires_the_manager_origin() {
	new_test_ext().execute_with(|| {
		assert_ok!(Tnpos::set_strata(RuntimeOrigin::root(), nine_strata()));
	});
}

#[test]
fn joining_measures_the_score_it_does_not_take_the_callers_word() {
	new_test_ext().execute_with(|| {
		// ALICE has no perwerde credential in the mock; nothing she can put in the call
		// should get her into that stratum. Keys are granted up front so this failure is
		// the score gate, not the session-keys gate underneath it.
		ensure_has_keys(ALICE);
		set_perwerde(ALICE, 0);
		assert_noop!(
			Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Perwerde),
			Error::<Test>::NotEligible
		);
		set_perwerde(ALICE, 500);
		assert_ok!(Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Perwerde));
		assert_eq!(PoolMembers::<Test>::get(ALICE), Some(StratumId::Perwerde));
		assert_eq!(StratumSize::<Test>::get(StratumId::Perwerde), 1);
	});
}

#[test]
fn a_stale_score_blocks_joining_and_says_so() {
	new_test_ext().execute_with(|| {
		ensure_has_keys(ALICE);
		set_perwerde_at(ALICE, 500, 1);
		run_to_block(1 + MaxScoreAge::get() + 1);
		// Not NotEligible: the account may well qualify. The chain simply does not know.
		assert_noop!(
			Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Perwerde),
			Error::<Test>::ScoreUnavailable
		);
	});
}

#[test]
fn a_member_stands_in_exactly_one_stratum() {
	new_test_ext().execute_with(|| {
		ensure_has_keys(ALICE);
		set_perwerde(ALICE, 500);
		set_tiki(ALICE, 500);
		assert_ok!(Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Perwerde));
		assert_noop!(
			Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Tiki),
			Error::<Test>::AlreadyInPool
		);
	});
}

#[test]
fn leaving_decrements_the_stratum_it_left() {
	new_test_ext().execute_with(|| {
		ensure_has_keys(ALICE);
		set_perwerde(ALICE, 500);
		assert_ok!(Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Perwerde));
		assert_ok!(Tnpos::leave(RuntimeOrigin::signed(ALICE)));
		assert_eq!(StratumSize::<Test>::get(StratumId::Perwerde), 0);
		assert_eq!(PoolMembers::<Test>::get(ALICE), None);
	});
}

#[test]
fn office_tikis_do_not_open_the_tiki_stratum() {
	// Tiki and Meclis must stay independent gates. An office tiki is granted by the
	// assembly, so counting it here would quietly collapse two strata into one and the
	// security arithmetic would be measuring a chain that does not exist.
	new_test_ext().execute_with(|| {
		ensure_has_keys(ALICE);
		set_office_tiki_only(ALICE);
		assert_noop!(
			Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Tiki),
			Error::<Test>::NotEligible
		);
	});
}

#[test]
fn joining_without_session_keys_is_refused() {
	// Session silently drops a keyless validator on rotation, so the join gate has to
	// catch this itself rather than let it surface later as an unexplained absence.
	// Nothing has keys by default, so ALICE is already in exactly the state this checks.
	new_test_ext().execute_with(|| {
		set_perwerde(ALICE, 500);
		assert_noop!(
			Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Perwerde),
			Error::<Test>::NoSessionKeys
		);
	});
}

#[test]
fn an_account_that_loses_its_keys_after_joining_is_not_drawn() {
	// `join` only catches a keyless account at the door; an account that deregisters
	// afterwards stays in `PoolMembers`, so the draw has to filter it too. Five of Perwerde's
	// sixty lose their keys, which leaves fifty-five -- still above the floor, so the stratum
	// is seated and the five simply cannot be among its three.
	new_test_ext().execute_with(|| {
		fill_every_stratum(60);
		let perwerde: Vec<AccountId> = PoolMembers::<Test>::iter()
			.filter_map(|(w, s)| (s == StratumId::Perwerde).then_some(w))
			.collect();
		let dropped = &perwerde[..5];
		for &who in dropped {
			remove_keys(who);
		}
		assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));
		let committee = CurrentCommittee::<Test>::get();
		for &who in dropped {
			assert!(!committee.contains(&who), "a keyless account must not be seated");
		}
		assert_eq!(committee.len(), 27, "the stratum is still above its floor");
	});
}

/// A gate that reads a state has to be read again at the draw, not only at the door.
///
/// This is what the disqualifying gates are for. A member whose court seat is vacated for
/// silence, whose term ends, or whose region is cancelled stays in `PoolMembers` -- and if
/// eligibility were checked only on the way in, they would go on being seated as the court's
/// representative long after the court stopped recognising them. The gate would disqualify
/// nobody who was already inside, which is everybody it exists to catch.
///
/// Deterministic by construction: the court's stratum carries a floor of three, so leaving
/// exactly three live members means those three and nobody else can fill its three seats.
#[test]
fn a_member_who_stops_qualifying_stops_being_drawn() {
	new_test_ext().execute_with(|| {
		fill_every_stratum(60);
		let bench: Vec<AccountId> = PoolMembers::<Test>::iter()
			.filter_map(|(w, s)| (s == StratumId::Divan).then_some(w))
			.collect();
		let (keep, vacated) = bench.split_at(3);
		for &who in vacated {
			unseat_from_the_diwan(who);
		}

		assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));
		let committee = CurrentCommittee::<Test>::get();

		for &who in keep {
			assert!(committee.contains(&who), "a sitting judge must still be drawable");
		}
		for &who in vacated {
			assert!(
				!committee.contains(&who),
				"a vacated seat must stop being drawn, not wait for the member to leave"
			);
		}
	});
}

#[test]
fn a_stratum_whose_live_candidates_fall_below_the_floor_stands_down() {
	// This used to fail the whole era, and the reason was a mismatch rather than a decision:
	// `seat` judged a stratum from `StratumSize`, which counts membership, while the draw ran
	// against a list filtered by session keys. When the two disagreed the draw came back short
	// and the era was refused -- so a handful of members deregistering could stop the committee
	// rotating at all.
	//
	// Both now read the same list. Perwerde keeps two keyed candidates out of sixty, which is
	// below the floor, so it stands down exactly as a stratum short of members does: the era
	// succeeds, the committee is twenty-four, and its three seats go to nobody. Seating those
	// two would have been the other error -- three candidates for three seats is not a lottery,
	// which is what the floor exists to prevent.
	new_test_ext().execute_with(|| {
		fill_every_stratum(60);
		let perwerde: Vec<AccountId> = PoolMembers::<Test>::iter()
			.filter_map(|(w, s)| (s == StratumId::Perwerde).then_some(w))
			.collect();
		for &who in &perwerde[2..] {
			remove_keys(who);
		}
		assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));

		let committee = CurrentCommittee::<Test>::get();
		assert_eq!(
			committee.len() as u32,
			SEATS_PER_STRATUM * (StratumId::ALL.len() as u32 - 1),
			"perwerde should have stood down and taken exactly its own seats with it"
		);
		for who in committee.iter() {
			assert_ne!(
				PoolMembers::<Test>::get(who),
				Some(StratumId::Perwerde),
				"a stratum below its floor must seat nobody"
			);
		}
	});
}

#[test]
fn the_pool_is_bounded() {
	new_test_ext().execute_with(|| {
		// Every stratum filled to its share leaves the pool at or under its bound.
		let share = Tnpos::stratum_cap();
		let mut who: AccountId = 1_000;
		for _ in 0..share {
			ensure_has_keys(who);
			set_perwerde(who, 500);
			assert_ok!(Tnpos::join(RuntimeOrigin::signed(who), StratumId::Perwerde));
			who += 1;
		}
		assert!(share * Strata::<Test>::get().len() as u32 <= MaxPoolSize::get());
		ensure_has_keys(9_999);
		set_perwerde(9_999, 500);
		assert_noop!(
			Tnpos::join(RuntimeOrigin::signed(9_999), StratumId::Perwerde),
			Error::<Test>::StratumFull
		);
	});
}

/// The pool's bound is shared, so without a share per stratum the cheapest strata could take
/// every place and the house and the court -- 201 and 11 people -- would find no room at all.
mod pool_bounds {
	use super::*;

	fn fill(stratum: StratumId, from: AccountId) -> AccountId {
		let mut who = from;
		for _ in 0..Tnpos::stratum_cap() {
			ensure_has_keys(who);
			set_trust(who, 1_000);
			set_perwerde(who, 1_000);
			assert_ok!(Tnpos::join(RuntimeOrigin::signed(who), stratum));
			who += 1;
		}
		who
	}

	#[test]
	fn the_share_is_the_bound_divided_by_the_strata() {
		new_test_ext().execute_with(|| {
			assert_eq!(Tnpos::stratum_cap(), MaxPoolSize::get() / 9);
		});
		new_test_ext_with_strata(5).execute_with(|| {
			assert_eq!(Tnpos::stratum_cap(), MaxPoolSize::get() / 5);
		});
	}

	#[test]
	fn the_cheap_strata_cannot_crowd_out_the_house() {
		new_test_ext().execute_with(|| {
			// The attack itself: try to take every place in the pool through the open lottery.
			for i in 0..MaxPoolSize::get() as AccountId {
				let who = 10_000 + i;
				ensure_has_keys(who);
				set_trust(who, 1_000);
				let _ = Tnpos::join(RuntimeOrigin::signed(who), StratumId::WelatiLottery);
			}
			assert_eq!(StratumSize::<Test>::get(StratumId::WelatiLottery), Tnpos::stratum_cap());
			let mp: AccountId = 77;
			seat_in_meclis(mp);
			ensure_has_keys(mp);
			assert_ok!(Tnpos::join(RuntimeOrigin::signed(mp), StratumId::Meclis));
		});
	}

	#[test]
	fn a_member_cannot_switch_into_a_full_stratum() {
		new_test_ext().execute_with(|| {
			fill(StratumId::WelatiLottery, 1_000);
			let who: AccountId = 77;
			ensure_has_keys(who);
			set_trust(who, 1_000);
			set_perwerde(who, 1_000);
			assert_ok!(Tnpos::join(RuntimeOrigin::signed(who), StratumId::Perwerde));
			assert_noop!(
				Tnpos::switch_stratum(RuntimeOrigin::signed(who), StratumId::WelatiLottery),
				Error::<Test>::StratumFull
			);
		});
	}

	#[test]
	fn a_stratum_nobody_is_drawn_from_takes_nobody() {
		// The first five strata: Stake, Meclis, Divan, Perwerde, Tiki.
		new_test_ext_with_strata(5).execute_with(|| {
			let who: AccountId = 77;
			ensure_has_keys(who);
			set_trust(who, 1_000);
			assert_noop!(
				Tnpos::join(RuntimeOrigin::signed(who), StratumId::WelatiLottery),
				Error::<Test>::StratumNotConfigured
			);
		});
	}
}

/// A member who no longer stands keeps a place the draw skips; anyone may give it back, but only
/// on an answer the chain is sure of.
mod eviction {
	use super::*;
	use pezframe_support::dispatch::Pays;

	const MP: AccountId = 77;
	const BY: AccountId = 88;

	fn seated_mp() {
		seat_in_meclis(MP);
		ensure_has_keys(MP);
		assert_ok!(Tnpos::join(RuntimeOrigin::signed(MP), StratumId::Meclis));
	}

	#[test]
	fn a_member_whose_term_ended_can_be_evicted_by_anyone_for_free() {
		new_test_ext().execute_with(|| {
			seated_mp();
			MECLIS.with(|m| m.borrow_mut().retain(|a| *a != MP));
			let size = StratumSize::<Test>::get(StratumId::Meclis);
			let post = Tnpos::evict(RuntimeOrigin::signed(BY), MP).expect("evictable");
			assert_eq!(post.pays_fee, Pays::No);
			assert!(!PoolMembers::<Test>::contains_key(MP));
			assert_eq!(StratumSize::<Test>::get(StratumId::Meclis), size - 1);
			System::assert_has_event(
				Event::Evicted { who: MP, stratum: StratumId::Meclis, by: BY }.into(),
			);
		});
	}

	#[test]
	fn a_member_who_still_stands_cannot_be_evicted() {
		new_test_ext().execute_with(|| {
			seated_mp();
			assert_noop!(Tnpos::evict(RuntimeOrigin::signed(BY), MP), Error::<Test>::StillStanding);
		});
	}

	#[test]
	fn a_silent_oracle_is_not_a_reason_to_evict() {
		new_test_ext().execute_with(|| {
			let who: AccountId = 55;
			ensure_has_keys(who);
			set_perwerde(who, 500);
			assert_ok!(Tnpos::join(RuntimeOrigin::signed(who), StratumId::Perwerde));
			// The score goes stale: the chain can no longer see the standing, which is an
			// outage and not a judgement.
			System::set_block_number(System::block_number() + MaxScoreAge::get() + 1);
			assert!(matches!(
				Tnpos::stands_for(&who, StratumId::Perwerde),
				Err(Error::<Test>::ScoreUnavailable)
			));
			assert_noop!(
				Tnpos::evict(RuntimeOrigin::signed(BY), who),
				Error::<Test>::StillStanding
			);
		});
	}

	#[test]
	fn a_member_without_keys_can_be_evicted() {
		new_test_ext().execute_with(|| {
			seated_mp();
			remove_keys(MP);
			assert_ok!(Tnpos::evict(RuntimeOrigin::signed(BY), MP));
			assert!(!PoolMembers::<Test>::contains_key(MP));
		});
	}

	#[test]
	fn a_member_of_a_stratum_no_longer_drawn_from_can_be_evicted() {
		new_test_ext().execute_with(|| {
			let who: AccountId = 55;
			ensure_has_keys(who);
			set_trust(who, 1_000);
			assert_ok!(Tnpos::join(RuntimeOrigin::signed(who), StratumId::WelatiLottery));
			let without: Vec<_> =
				nine_strata().into_iter().filter(|c| c.id != StratumId::WelatiLottery).collect();
			assert_ok!(Tnpos::set_strata(RuntimeOrigin::root(), without));
			assert_ok!(Tnpos::evict(RuntimeOrigin::signed(BY), who));
		});
	}

	#[test]
	fn the_tenure_clock_is_not_a_reason_to_evict() {
		new_test_ext().execute_with(|| {
			let who: AccountId = 55;
			// Joined in the chain's first period, on trust, just before it ends.
			jump_to(TenurePeriod::get() - 1);
			ensure_has_keys(who);
			set_trust(who, 1_000);
			assert_ok!(Tnpos::join(RuntimeOrigin::signed(who), StratumId::Tenure));
			// The period is over and this member has not served one yet: skipped by the draw,
			// but still accruing the very spell eviction would reset.
			jump_to(TenurePeriod::get() + 1);
			assert!(matches!(
				Tnpos::stands_for(&who, StratumId::Tenure),
				Err(Error::<Test>::NotEligible)
			));
			assert_noop!(
				Tnpos::evict(RuntimeOrigin::signed(BY), who),
				Error::<Test>::StillStanding
			);
		});
	}

	#[test]
	fn an_evicted_member_may_join_again_once_they_stand() {
		new_test_ext().execute_with(|| {
			seated_mp();
			MECLIS.with(|m| m.borrow_mut().retain(|a| *a != MP));
			assert_ok!(Tnpos::evict(RuntimeOrigin::signed(BY), MP));
			seat_in_meclis(MP);
			assert_ok!(Tnpos::join(RuntimeOrigin::signed(MP), StratumId::Meclis));
		});
	}

	#[test]
	fn evicting_someone_outside_the_pool_fails() {
		new_test_ext().execute_with(|| {
			assert_noop!(Tnpos::evict(RuntimeOrigin::signed(BY), MP), Error::<Test>::NotInPool);
		});
	}
}

/// The open seat asks for something, and the something is "more than the cheapest possible act".
///
/// Forty is not a number somebody picked. Trust weights staking at twenty of a hundred against
/// a maximum of a hundred, so an account that stakes the smallest tier and does nothing else
/// lands on exactly forty. Above it means the citizen has held the stake long enough to earn
/// the duration multiplier, or vouched for somebody, or earned a badge or a course -- and any
/// of those is beyond what an account minted for the draw will bother with.
///
/// The gate stays light on purpose. This stratum's security is the size of the pool, not the
/// height of the bar; a hard gate would duplicate one of the other eight and shut out the
/// ordinary citizens it exists to seat.
#[test]
fn the_open_lottery_refuses_the_account_that_did_the_minimum_and_nothing_else() {
	new_test_ext().execute_with(|| {
		let floor = LotteryTrustFloor::get();
		ensure_has_keys(ALICE);

		// Exactly the floor: one HEZ staked, nothing else done. This is the profile the pool
		// cannot dilute cheaply, because it costs an attacker almost nothing per identity.
		set_trust(ALICE, floor);
		assert_noop!(
			Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::WelatiLottery),
			Error::<Test>::NotEligible
		);

		// One step past it -- any duration, any referral, any badge -- and the seat is open.
		set_trust(ALICE, floor + 1);
		assert_ok!(Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::WelatiLottery));
		assert_eq!(PoolMembers::<Test>::get(ALICE), Some(StratumId::WelatiLottery));
	});
}

mod the_operating_record {
	use super::*;

	fn report(scored: Vec<AccountId>, failed: Vec<AccountId>) {
		assert_ok!(Tnpos::note_session_performance(RuntimeOrigin::root(), scored, failed));
	}

	/// The ninth gate is the only one that asks for work done, and nobody else may report it.
	#[test]
	fn only_the_relay_says_what_a_session_produced() {
		new_test_ext().execute_with(|| {
			assert_noop!(
				Tnpos::note_session_performance(RuntimeOrigin::signed(ALICE), vec![ALICE], vec![]),
				pezsp_runtime::DispatchError::BadOrigin
			);
			assert_eq!(SessionsObserved::<Test>::get(), 0);
		});
	}

	#[test]
	fn a_record_is_earned_by_validating_and_cannot_be_bought() {
		new_test_ext().execute_with(|| {
			set_trust(ALICE, 1_000);
			ensure_has_keys(ALICE);

			// Maximum trust, maximum everything: none of it is work done.
			assert_noop!(
				Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Infrastructure),
				Error::<Test>::NotEligible
			);

			// One short of the requirement is still short.
			let need = InfrastructureSessions::get();
			for _ in 0..need - 1 {
				report(vec![ALICE], vec![]);
			}
			assert_noop!(
				Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Infrastructure),
				Error::<Test>::NotEligible
			);

			report(vec![ALICE], vec![]);
			assert_ok!(Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Infrastructure));
		});
	}

	#[test]
	fn failing_alone_costs_nothing_and_failing_in_company_repeatedly_costs_the_seat() {
		new_test_ext().execute_with(|| {
			set_trust(ALICE, 1_000);
			ensure_has_keys(ALICE);
			credit_sessions(ALICE, InfrastructureSessions::get());

			// Down on their own, over and over. That is an operator's own outage and says
			// nothing about whose ground they share.
			for _ in 0..10 {
				report(vec![BOB, 3, 4, 5, 6, 7, 8, 9], vec![ALICE]);
			}
			assert_ok!(Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Infrastructure));
			assert_ok!(Tnpos::leave(RuntimeOrigin::signed(ALICE)));
			credit_sessions(ALICE, InfrastructureSessions::get());

			// Down with three others, twice. A pattern is not yet established.
			let group = vec![ALICE, BOB, 3, 4];
			for _ in 0..(CoFailureRepeats::get() - 1) {
				report(vec![5, 6, 7, 8, 9, 10, 11, 12], group.clone());
			}
			assert_ok!(Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Infrastructure));
			assert_ok!(Tnpos::leave(RuntimeOrigin::signed(ALICE)));
			credit_sessions(ALICE, InfrastructureSessions::get());

			// The third time is the pattern.
			report(vec![5, 6, 7, 8, 9, 10, 11, 12], group);
			assert_noop!(
				Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Infrastructure),
				Error::<Test>::NotEligible
			);
		});
	}

	#[test]
	fn a_chain_wide_outage_marks_nobody() {
		new_test_ext().execute_with(|| {
			set_trust(ALICE, 1_000);
			ensure_has_keys(ALICE);
			credit_sessions(ALICE, InfrastructureSessions::get());

			// More than half the committee down. That is the network having a bad day, and it
			// says nothing about who shares a rack -- counting it would mark every honest
			// operator at once and empty this stratum on the first real incident.
			for _ in 0..10 {
				report(vec![9, 10], vec![ALICE, BOB, 3, 4, 5, 6, 7, 8]);
			}
			assert!(CoFailures::<Test>::get(ALICE).is_empty());
			assert_ok!(Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Infrastructure));
		});
	}

	#[test]
	fn the_window_forgives_a_pattern_that_stopped() {
		new_test_ext().execute_with(|| {
			set_trust(ALICE, 1_000);
			ensure_has_keys(ALICE);
			credit_sessions(ALICE, InfrastructureSessions::get());

			let group = vec![ALICE, BOB, 3, 4];
			for _ in 0..CoFailureRepeats::get() {
				report(vec![5, 6, 7, 8, 9, 10, 11, 12], group.clone());
			}
			assert_noop!(
				Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Infrastructure),
				Error::<Test>::NotEligible
			);

			// An operator who moves off a bad host should not carry it for ever. A window of
			// clean sessions later, the record is spent.
			for _ in 0..InfrastructureWindow::get() + 1 {
				report(vec![ALICE], vec![]);
			}
			assert_ok!(Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Infrastructure));
		});
	}
}

/// Time is the one qualification nobody can grant, and the grace window closes itself.
#[test]
fn tenure_admits_on_trust_until_the_chain_is_old_enough_to_have_any() {
	new_test_ext().execute_with(|| {
		let period = TenurePeriod::get();
		set_trust(ALICE, 1_000);
		ensure_has_keys(ALICE);

		// Younger than one period: nobody can have served one, so the stratum admits on trust
		// and the members admitted that way are the ones serving it.
		assert!(System::block_number() < period);
		assert_ok!(Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Tenure));
		assert_eq!(InPoolSince::<Test>::get(ALICE), Some(System::block_number()));

		// Past the window the gate is strict, and a newcomer with a perfect score is refused.
		jump_to(period + 1);
		set_trust(BOB, 1_000);
		ensure_has_keys(BOB);
		assert_noop!(
			Tnpos::join(RuntimeOrigin::signed(BOB), StratumId::Tenure),
			Error::<Test>::NotEligible
		);

		// Nothing switched the window off: the chain simply got older than the period.
	});
}

/// An offence costs the spell, not just the ban.
#[test]
fn an_offender_starts_their_tenure_again_rather_than_waiting_the_ban_out() {
	new_test_ext().execute_with(|| {
		let period = TenurePeriod::get();
		set_trust(ALICE, 1_000);
		ensure_has_keys(ALICE);
		assert_ok!(Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Tenure));

		// A long, clean spell.
		jump_to(period * 3);
		assert!(InPoolSince::<Test>::get(ALICE).is_some());

		// The offence removes them from the pool and takes the spell with it. Without that the
		// ban would expire and the offender would walk back in carrying the standing they had
		// before it -- costing them a few eras and nothing in the stratum that measures a
		// clean record.
		assert_ok!(Tnpos::do_report_offence(ALICE, Offence::Equivocation));
		assert!(InPoolSince::<Test>::get(ALICE).is_none());

		// The way back in is the way everybody else takes: serve somewhere else, then switch.
		// Straight back into tenure is refused, because the spell it measures is gone.
		Banned::<Test>::remove(ALICE);
		// The snapshot has to be current: `fresh` refuses a stale score, which is the point of
		// it, and the clock has moved a long way in this test.
		set_trust(ALICE, 1_000);
		assert_noop!(
			Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Tenure),
			Error::<Test>::NotEligible
		);

		assert_ok!(Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::WelatiLottery));
		let restarted = System::block_number();
		assert_eq!(InPoolSince::<Test>::get(ALICE), Some(restarted));

		// Still short of a period, so switching is refused too -- the gate is the same from
		// inside the pool as from outside it.
		jump_to(restarted + period - 1);
		set_trust(ALICE, 1_000);
		assert_noop!(
			Tnpos::switch_stratum(RuntimeOrigin::signed(ALICE), StratumId::Tenure),
			Error::<Test>::NotEligible
		);

		// A full clean spell later, the switch is allowed and it does not reset the clock:
		// moving stratum is not leaving the pool.
		jump_to(restarted + period);
		set_trust(ALICE, 1_000);
		assert_ok!(Tnpos::switch_stratum(RuntimeOrigin::signed(ALICE), StratumId::Tenure));
		assert_eq!(InPoolSince::<Test>::get(ALICE), Some(restarted));
		assert_eq!(PoolMembers::<Test>::get(ALICE), Some(StratumId::Tenure));
	});
}

/// Three seats, six regions, and the label has to decide something.
///
/// A uniform draw over the whole marked pool would let the most populous region take all three
/// and the stratum would be "citizens a notary vouched for" -- which is not what it is named
/// after. The seats rotate instead, so which regions are served is a guarantee rather than an
/// average, and randomness decides only *who* inside each region.
#[test]
fn the_geography_seats_land_in_three_different_regions_and_move_on() {
	new_test_ext().execute_with(|| {
		// Six regions, plenty of members in each.
		let mut who = 500u64;
		for region in 0..6u8 {
			for _ in 0..10 {
				set_trust(who, 1_000);
				attest_region(who, region);
				ensure_has_keys(who);
				assert_ok!(Tnpos::join(RuntimeOrigin::signed(who), StratumId::Geography));
				who += 1;
			}
		}

		let served = |era: u32| -> Vec<usize> { Tnpos::regions_for_era(era, 6) };

		// Three distinct regions, every era.
		for era in 0..12u32 {
			let s = served(era);
			assert_eq!(s.len(), 3, "era {era} did not serve three regions");
			let mut sorted = s.clone();
			sorted.sort_unstable();
			sorted.dedup();
			assert_eq!(sorted.len(), 3, "era {era} served the same region twice");
		}

		// And the six are covered in two eras: nobody waits while another is served twice.
		let mut two_eras: Vec<usize> = served(0).into_iter().chain(served(1)).collect();
		two_eras.sort_unstable();
		two_eras.dedup();
		assert_eq!(two_eras.len(), 6, "a full cycle did not reach every region");
	});
}

/// Fewer regions than seats stands the stratum down; it does not cost the chain its committee.
#[test]
fn too_few_regions_shrinks_the_committee_rather_than_failing_the_era() {
	new_test_ext().execute_with(|| {
		fill_every_stratum(60);

		// Collapse geography onto two regions. There are still sixty marked members, so the
		// floor is met and only the rotation cannot be satisfied -- which is exactly the case
		// that would otherwise fail the whole draw rather than one stratum.
		let geography: Vec<u64> = PoolMembers::<Test>::iter()
			.filter(|(_, s)| *s == StratumId::Geography)
			.map(|(w, _)| w)
			.collect();
		for member in geography {
			attest_region(member, (member % 2) as u8);
		}

		assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));

		let seated = CurrentCommittee::<Test>::get();
		assert!(!seated.is_empty(), "the era produced no committee at all");
		assert_eq!(
			seated.len() as u32,
			SEATS_PER_STRATUM * (StratumId::ALL.len() as u32 - 1),
			"geography should have stood down and taken exactly its own seats with it"
		);
	});
}

/// The two institutional strata admit the institution, and a full trust score is not it.
///
/// This is the whole of the independence argument in one test. Both gates used to read trust
/// like five others, so the stratum named for the house and the stratum named for the court
/// admitted anybody in the country with standing -- nine strata on paper and one authority
/// behind six of them. A citizen with a perfect score and no seat must be refused, or the name
/// is the only thing separating these gates from the rest.
#[test]
fn the_house_and_the_bench_admit_their_own_members_and_nobody_else() {
	new_test_ext().execute_with(|| {
		ensure_has_keys(ALICE);
		set_trust(ALICE, 1_000);

		// Maximum trust, no seat: refused by both.
		assert_noop!(
			Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Meclis),
			Error::<Test>::NotEligible
		);
		assert_noop!(
			Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Divan),
			Error::<Test>::NotEligible
		);

		// A seat in the house opens the house's stratum and not the court's.
		seat_in_meclis(ALICE);
		assert_noop!(
			Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Divan),
			Error::<Test>::NotEligible
		);
		assert_ok!(Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Meclis));
		assert_eq!(PoolMembers::<Test>::get(ALICE), Some(StratumId::Meclis));

		// And the bench opens the bench's, for somebody else.
		ensure_has_keys(BOB);
		set_trust(BOB, 0);
		seat_on_the_diwan(BOB);
		assert_ok!(Tnpos::join(RuntimeOrigin::signed(BOB), StratumId::Divan));
		assert_eq!(PoolMembers::<Test>::get(BOB), Some(StratumId::Divan));
	});
}

#[test]
fn a_healthy_pool_seats_twenty_seven_across_nine_strata() {
	new_test_ext().execute_with(|| {
		fill_every_stratum(60);
		assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));
		let c = CurrentCommittee::<Test>::get();
		assert_eq!(c.len(), 27);
		let mut per = std::collections::BTreeMap::new();
		for who in c.iter() {
			*per.entry(PoolMembers::<Test>::get(who).unwrap()).or_insert(0) += 1;
		}
		assert_eq!(per.len(), 9);
		assert!(per.values().all(|&v| v == 3), "each stratum seats exactly three");
	});
}

#[test]
fn a_short_stratum_shrinks_the_committee_it_does_not_hand_its_seats_away() {
	new_test_ext().execute_with(|| {
		fill_every_stratum(60);
		empty_stratum(StratumId::Tiki);
		assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));
		let c = CurrentCommittee::<Test>::get();
		assert_eq!(c.len(), 24, "three seats are lost, not moved");
		assert!(!c.iter().any(|w| PoolMembers::<Test>::get(w) == Some(StratumId::Tiki)));
	});
}

#[test]
fn seating_is_refused_rather_than_run_below_the_budget() {
	new_test_ext().execute_with(|| {
		fill_every_stratum(60);
		for s in [
			StratumId::Tiki,
			StratumId::Divan,
			StratumId::Geography,
			StratumId::Tenure,
			StratumId::Infrastructure,
		] {
			empty_stratum(s);
		}
		let before = CurrentCommittee::<Test>::get();
		assert_noop!(
			Tnpos::force_new_era(RuntimeOrigin::root()),
			Error::<Test>::UnseatableConfiguration
		);
		assert_eq!(CurrentCommittee::<Test>::get(), before, "the old committee stays");
	});
}

#[test]
fn nobody_is_seated_twice() {
	new_test_ext().execute_with(|| {
		fill_every_stratum(60);
		assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));
		let mut c = CurrentCommittee::<Test>::get().to_vec();
		let n = c.len();
		c.sort();
		c.dedup();
		assert_eq!(c.len(), n);
	});
}

#[test]
fn a_new_era_draws_a_different_committee() {
	new_test_ext().execute_with(|| {
		fill_every_stratum(200);
		assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));
		let first = CurrentCommittee::<Test>::get();
		seed_the_era();
		assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));
		assert_ne!(CurrentCommittee::<Test>::get(), first);
	});
}

#[test]
fn the_era_advances_on_schedule() {
	new_test_ext().execute_with(|| {
		fill_every_stratum(60);
		run_to_block(EraLength::get());
		assert_eq!(CurrentEra::<Test>::get(), 1);
	});
}

#[test]
fn a_refused_seating_does_not_retry_every_block() {
	// The pallet this replaces swallowed the error and left EraStart untouched, so it
	// re-ran the whole selection on every single block and paid full weight for it.
	new_test_ext().execute_with(|| {
		fill_every_stratum(60);
		for s in [
			StratumId::Tiki,
			StratumId::Divan,
			StratumId::Geography,
			StratumId::Tenure,
			StratumId::Infrastructure,
		] {
			empty_stratum(s);
		}
		run_to_block(EraLength::get());
		// The window must have been written even though seating failed. Asserting only that
		// it is unchanged between two blocks would pass while it sat at genesis zero, which
		// is the exact bug this test exists for.
		assert_eq!(
			EraStart::<Test>::get(),
			EraLength::get(),
			"a failed seating must still move the era window"
		);
		run_to_block(EraLength::get() + 1);
		assert_eq!(
			EraStart::<Test>::get(),
			EraLength::get(),
			"and must not fire again on the very next block"
		);
	});
}

#[test]
fn a_revealed_seed_matches_its_commitment() {
	new_test_ext().execute_with(|| {
		join_pool(ALICE);
		let pre = [3u8; 32];
		assert_ok!(Tnpos::commit_seed(RuntimeOrigin::signed(ALICE), blake2_256(&pre)));
		advance_to_reveal_window();
		assert_ok!(Tnpos::reveal_seed(RuntimeOrigin::signed(ALICE), pre));
		assert!(NextSeed::<Test>::get().is_some());
	});
}

#[test]
fn a_reveal_that_does_not_match_is_rejected() {
	new_test_ext().execute_with(|| {
		join_pool(ALICE);
		assert_ok!(Tnpos::commit_seed(RuntimeOrigin::signed(ALICE), blake2_256(&[3u8; 32])));
		advance_to_reveal_window();
		assert_noop!(
			Tnpos::reveal_seed(RuntimeOrigin::signed(ALICE), [9u8; 32]),
			Error::<Test>::BadReveal
		);
	});
}

#[test]
fn one_honest_contributor_changes_the_seed() {
	// The property the whole scheme rests on: an adversary who reveals last still cannot
	// choose the result, because every contribution is mixed in. Both commits land inside
	// the commit half (the window is one shared deadline, not one per account), then both
	// reveals land after it closes.
	new_test_ext().execute_with(|| {
		join_pool(ALICE);
		join_pool(BOB);
		assert_ok!(Tnpos::commit_seed(RuntimeOrigin::signed(ALICE), blake2_256(&[1u8; 32])));
		assert_ok!(Tnpos::commit_seed(RuntimeOrigin::signed(BOB), blake2_256(&[2u8; 32])));
		advance_to_reveal_window();
		assert_ok!(Tnpos::reveal_seed(RuntimeOrigin::signed(ALICE), [1u8; 32]));
		let only_alice = NextSeed::<Test>::get().unwrap();
		assert_ok!(Tnpos::reveal_seed(RuntimeOrigin::signed(BOB), [2u8; 32]));
		assert_ne!(NextSeed::<Test>::get().unwrap(), only_alice);
	});
}

#[test]
fn seating_is_refused_with_nothing_unseen_to_draw_from() {
	// Falling back to a predictable seed would hand an adversary the draw. Refusing keeps
	// the previous committee, which is the safe direction. Reveals without the relay value
	// are refused too: they are what a sole committer chooses.
	new_test_ext().execute_with(|| {
		fill_every_stratum(60);
		RelayEntropy::<Test>::kill();
		assert_noop!(
			Tnpos::force_new_era(RuntimeOrigin::root()),
			Error::<Test>::UnseatableConfiguration
		);
		clear_seed();
		assert_noop!(
			Tnpos::force_new_era(RuntimeOrigin::root()),
			Error::<Test>::UnseatableConfiguration
		);
	});
}

mod relay_entropy {
	use super::*;

	fn drawn(relay: Option<[u8; 32]>) -> Vec<AccountId> {
		let mut committee = Vec::new();
		new_test_ext().execute_with(|| {
			fill_every_stratum(60);
			if let Some(vrf) = relay {
				Tnpos::note_relay_entropy(vrf);
			}
			assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));
			committee = CurrentCommittee::<Test>::get().into_inner();
		});
		committee
	}

	// The audit's attack (STAKING-1): the only committer knows every preimage, so with the
	// reveals as the whole seed they chose the committee offline. The same reveals under
	// another relay value seat another committee, and that value does not exist yet when
	// anybody commits or reveals.
	#[test]
	fn the_same_reveals_draw_differently_under_another_relay_value() {
		let a = drawn(Some([1u8; 32]));
		let b = drawn(Some([2u8; 32]));
		assert!(!a.is_empty() && !b.is_empty());
		assert_ne!(a, b, "the relay value did not reach the draw");
	}

	// STAKING-3: with nobody committing the committee never rotated. The relay value alone is
	// unseen until the era's last block, so it is drawn from.
	#[test]
	fn a_round_nobody_committed_to_is_drawn_from_the_relay_value() {
		new_test_ext().execute_with(|| {
			fill_every_stratum(60);
			clear_seed();
			Tnpos::note_relay_entropy([7u8; 32]);
			assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));
			assert!(!CurrentCommittee::<Test>::get().is_empty());
		});
	}

	// A value the proof stopped carrying stays in storage, and everybody has seen it.
	#[test]
	fn a_stale_relay_value_is_not_drawn_from() {
		new_test_ext().execute_with(|| {
			fill_every_stratum(60);
			clear_seed();
			Tnpos::note_relay_entropy([7u8; 32]);
			System::set_block_number(System::block_number() + 2);
			assert!(RelayEntropy::<Test>::get().is_some());
			assert_noop!(
				Tnpos::force_new_era(RuntimeOrigin::root()),
				Error::<Test>::UnseatableConfiguration
			);
		});
	}
}

#[test]
fn only_pool_members_may_contribute() {
	new_test_ext().execute_with(|| {
		assert_noop!(
			Tnpos::commit_seed(RuntimeOrigin::signed(9_999), blake2_256(&[1u8; 32])),
			Error::<Test>::NotInPool
		);
	});
}

#[test]
fn a_drawn_seed_is_spent_and_the_next_draw_needs_its_own_round() {
	// Every preimage is public the instant it is revealed, so carrying a spent seed into
	// another era would let anyone compute that era's committee in advance.
	new_test_ext().execute_with(|| {
		fill_every_stratum(60);
		assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));
		assert!(NextSeed::<Test>::get().is_none(), "the seed is spent once its era is drawn");
		assert_noop!(
			Tnpos::force_new_era(RuntimeOrigin::root()),
			Error::<Test>::UnseatableConfiguration
		);
	});
}

#[test]
fn an_account_may_commit_only_once_per_round() {
	// An unscoped commitment pot would let an account commit again after seeing what
	// others revealed -- not withholding, but steering.
	new_test_ext().execute_with(|| {
		join_pool(ALICE);
		assert_ok!(Tnpos::commit_seed(RuntimeOrigin::signed(ALICE), blake2_256(&[1u8; 32])));
		assert_noop!(
			Tnpos::commit_seed(RuntimeOrigin::signed(ALICE), blake2_256(&[2u8; 32])),
			Error::<Test>::AlreadyCommitted
		);
	});
}

#[test]
fn committing_after_the_window_closes_is_rejected() {
	new_test_ext().execute_with(|| {
		join_pool(ALICE);
		advance_to_reveal_window();
		assert_noop!(
			Tnpos::commit_seed(RuntimeOrigin::signed(ALICE), blake2_256(&[1u8; 32])),
			Error::<Test>::CommitWindowClosed
		);
	});
}

#[test]
fn revealing_before_the_window_opens_is_rejected() {
	// Without this deadline a member could wait for everyone else to reveal, then commit
	// and reveal in the same block with a preimage chosen to land the seed where they want.
	new_test_ext().execute_with(|| {
		join_pool(ALICE);
		let pre = [1u8; 32];
		assert_ok!(Tnpos::commit_seed(RuntimeOrigin::signed(ALICE), blake2_256(&pre)));
		assert_noop!(
			Tnpos::reveal_seed(RuntimeOrigin::signed(ALICE), pre),
			Error::<Test>::RevealWindowNotOpen
		);
	});
}

#[test]
fn an_offence_bans_the_member_from_the_pool() {
	new_test_ext().execute_with(|| {
		ensure_has_keys(ALICE);
		set_perwerde(ALICE, 500);
		assert_ok!(Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Perwerde));
		assert_ok!(Tnpos::report_offence(RuntimeOrigin::root(), ALICE, Offence::Equivocation));
		assert_eq!(PoolMembers::<Test>::get(ALICE), None);
		assert_eq!(StratumSize::<Test>::get(StratumId::Perwerde), 0);
		assert_eq!(Banned::<Test>::get(ALICE), Some(360));
	});
}

#[test]
fn a_reissued_citizenship_carries_its_ban() {
	// The register can move a citizenship to a new account and the trust score moves with it.
	// Without the ban moving too, reissuing a banned account would hand its successor the
	// standing that opens the lottery stratum and none of the penalty.
	new_test_ext().execute_with(|| {
		ensure_has_keys(ALICE);
		set_perwerde(ALICE, 500);
		assert_ok!(Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Perwerde));
		assert_ok!(Tnpos::report_offence(RuntimeOrigin::root(), ALICE, Offence::Equivocation));
		SeatedSessions::<Test>::insert(ALICE, 12);

		assert_ok!(Tnpos::rebind_account(&ALICE, &BOB));

		assert_eq!(Banned::<Test>::get(ALICE), None);
		assert_eq!(Banned::<Test>::get(BOB), Some(360));
		assert_eq!(SeatedSessions::<Test>::get(BOB), 12);
		ensure_has_keys(BOB);
		set_perwerde(BOB, 500);
		assert_noop!(
			Tnpos::join(RuntimeOrigin::signed(BOB), StratumId::Perwerde),
			Error::<Test>::Banned
		);
	});
}

#[test]
fn a_reissued_member_leaves_the_pool_and_the_successor_joins_with_its_own_keys() {
	new_test_ext().execute_with(|| {
		ensure_has_keys(ALICE);
		set_perwerde(ALICE, 500);
		assert_ok!(Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Perwerde));

		assert_ok!(Tnpos::rebind_account(&ALICE, &BOB));

		assert_eq!(PoolMembers::<Test>::get(ALICE), None);
		assert_eq!(StratumSize::<Test>::get(StratumId::Perwerde), 0);
		ensure_has_keys(BOB);
		set_perwerde(BOB, 500);
		assert_ok!(Tnpos::join(RuntimeOrigin::signed(BOB), StratumId::Perwerde));
	});
}

#[test]
fn co_failures_merge_and_keep_the_most_recent() {
	new_test_ext().execute_with(|| {
		CoFailures::<Test>::insert(ALICE, BoundedVec::truncate_from(vec![1, 3, 5, 7, 9]));
		CoFailures::<Test>::insert(BOB, BoundedVec::truncate_from(vec![2, 4, 6, 8, 10]));

		assert_ok!(Tnpos::rebind_account(&ALICE, &BOB));

		assert!(CoFailures::<Test>::get(ALICE).is_empty());
		assert_eq!(CoFailures::<Test>::get(BOB).into_inner(), vec![3, 4, 5, 6, 7, 8, 9, 10]);
	});
}

#[test]
fn a_banned_member_cannot_rejoin_until_the_ban_expires() {
	new_test_ext().execute_with(|| {
		ensure_has_keys(ALICE);
		set_perwerde(ALICE, 500);
		assert_ok!(Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Perwerde));
		assert_ok!(Tnpos::report_offence(RuntimeOrigin::root(), ALICE, Offence::Unavailable));
		assert_noop!(
			Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Perwerde),
			Error::<Test>::Banned
		);
		advance_eras(24);
		assert_ok!(Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Perwerde));
	});
}

#[test]
fn being_unavailable_costs_less_than_equivocating() {
	// Going offline is a failure; signing two conflicting blocks is an attack. The ladder
	// has to say so, or the deterrent for the thing that can fork the chain is the same as
	// the deterrent for a bad connection.
	new_test_ext().execute_with(|| {
		ensure_has_keys(ALICE);
		ensure_has_keys(BOB);
		set_perwerde(ALICE, 500);
		set_perwerde(BOB, 500);
		assert_ok!(Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Perwerde));
		assert_ok!(Tnpos::join(RuntimeOrigin::signed(BOB), StratumId::Perwerde));
		assert_ok!(Tnpos::report_offence(RuntimeOrigin::root(), ALICE, Offence::Unavailable));
		assert_ok!(Tnpos::report_offence(RuntimeOrigin::root(), BOB, Offence::Equivocation));
		assert!(Banned::<Test>::get(BOB) > Banned::<Test>::get(ALICE));
	});
}

#[test]
fn reporting_requires_the_manager_origin() {
	new_test_ext().execute_with(|| {
		assert_noop!(
			Tnpos::report_offence(RuntimeOrigin::signed(ALICE), BOB, Offence::Unavailable),
			pezsp_runtime::DispatchError::BadOrigin
		);
	});
}

#[test]
fn an_offence_removes_the_member_from_the_seated_committee() {
	new_test_ext().execute_with(|| {
		fill_every_stratum(60);
		assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));
		let victim = CurrentCommittee::<Test>::get()[0];
		assert_ok!(Tnpos::report_offence(RuntimeOrigin::root(), victim, Offence::Equivocation));
		assert!(!CurrentCommittee::<Test>::get().contains(&victim));
	});
}

#[test]
fn a_lesser_offence_cannot_shorten_a_longer_ban() {
	// Reports arrive from outside and in no guaranteed order. Recomputed from whichever
	// came last, a trivial report following an equivocation would cut the penalty from
	// three hundred and sixty eras to twenty-four.
	new_test_ext().execute_with(|| {
		ensure_has_keys(ALICE);
		set_perwerde(ALICE, 500);
		assert_ok!(Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Perwerde));
		assert_ok!(Tnpos::report_offence(RuntimeOrigin::root(), ALICE, Offence::Equivocation));
		let heavy = Banned::<Test>::get(ALICE);
		assert_ok!(Tnpos::report_offence(RuntimeOrigin::root(), ALICE, Offence::Unavailable));
		assert_eq!(Banned::<Test>::get(ALICE), heavy, "a ban may only ever lengthen");
	});
}

#[test]
fn an_offender_who_already_left_the_pool_still_leaves_the_committee() {
	// Leaving the pool does not unseat a member from the era they are already serving.
	// If punishment only reached pool members, an offender could call `leave` first and
	// keep counting towards quorum for the rest of the era.
	new_test_ext().execute_with(|| {
		fill_every_stratum(60);
		assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));
		let victim = CurrentCommittee::<Test>::get()[0];
		assert_ok!(Tnpos::leave(RuntimeOrigin::signed(victim)));
		assert!(CurrentCommittee::<Test>::get().contains(&victim));
		assert_ok!(Tnpos::report_offence(RuntimeOrigin::root(), victim, Offence::Equivocation));
		assert!(!CurrentCommittee::<Test>::get().contains(&victim));
	});
}

#[test]
fn what_is_sent_is_what_was_seated() {
	new_test_ext().execute_with(|| {
		fill_every_stratum(60);
		assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));

		let (_, sent) = EXPORTED.with(|e| e.borrow().last().cloned().expect("nothing was sent"));
		assert_eq!(sent, CurrentCommittee::<Test>::get().to_vec());
		assert_eq!(sent.len(), 27);
	});
}

/// An empty committee is never sent, and the silence is announced.
///
/// The receiving chain reads a set of no validators as an instruction to install none, which
/// stops it. "Change nothing" is the recoverable answer, but it has to be distinguishable
/// from a delivery that failed -- the two have different causes and different fixes.
#[test]
fn an_empty_committee_is_not_sent_at_all() {
	new_test_ext().execute_with(|| {
		Tnpos::export_committee(0);

		assert!(EXPORTED.with(|e| e.borrow().is_empty()), "an empty set was offered to the relay");
		assert!(System::events()
			.iter()
			.any(|r| matches!(r.event, RuntimeEvent::Tnpos(Event::EmptyCommitteeNotSent { .. }))));
	});
}

/// A member removed inside an era is sent again, not left until the next one.
///
/// This is the behaviour that was nearly lost. While the pallet implemented `SessionManager`,
/// session re-read `CurrentCommittee` every session, so a ban took effect within a session on
/// its own. Exporting once per era replaced that with a copy on the other chain that nothing
/// refreshes -- and an equivocator would have kept signing there for the rest of the era while
/// this chain's storage said they were gone.
#[test]
fn a_member_banned_mid_era_is_exported_again_without_them() {
	new_test_ext().execute_with(|| {
		fill_every_stratum(60);
		assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));
		let sends_after_seating = EXPORTED.with(|e| e.borrow().len());

		let victim = CurrentCommittee::<Test>::get()[0];
		assert_ok!(Tnpos::report_offence(RuntimeOrigin::root(), victim, Offence::Equivocation));

		let exported = EXPORTED.with(|e| e.borrow().clone());
		assert_eq!(exported.len(), sends_after_seating + 1, "the ban never left this chain");
		let (era, sent) = exported.last().unwrap();
		assert_eq!(*era, CurrentEra::<Test>::get());
		assert!(!sent.contains(&victim));
		assert_eq!(sent.len(), 26);
	});
}

/// Punishing somebody who was not seated does not re-send the committee.
///
/// Every export is a cross-chain message. A pool member who is banned before ever being drawn
/// changes nothing the validating chain knows, and sending anyway would put the cost of every
/// offence report on a path that has nothing to carry.
#[test]
fn punishing_an_unseated_member_sends_nothing() {
	new_test_ext().execute_with(|| {
		fill_every_stratum(60);
		assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));
		let seated = CurrentCommittee::<Test>::get();
		let bystander = PoolMembers::<Test>::iter()
			.map(|(w, _)| w)
			.find(|w| !seated.contains(w))
			.expect("sixty per stratum cannot all be seated");
		let before = EXPORTED.with(|e| e.borrow().len());

		assert_ok!(Tnpos::report_offence(RuntimeOrigin::root(), bystander, Offence::Unavailable));

		assert_eq!(EXPORTED.with(|e| e.borrow().len()), before);
	});
}

// ===== RELAY KEY REGISTER =====
//
// The pallet keeps the register of who holds relay session keys, and the relay keeps the keys
// consensus reads. Those are two writes and they must not come apart -- a local record of a key
// the relay never received would let a keyless account into the pool, and session drops a
// keyless validator silently on rotation.

/// Keys are recorded only if the relay accepted the message.
#[test]
fn a_key_the_relay_did_not_receive_is_not_recorded() {
	new_test_ext().execute_with(|| {
		bond_for_keys(&[ALICE]);
		let keys = mock_keys(ALICE);
		let proof = mock_proof(ALICE);

		SEND_FAILS.with(|f| *f.borrow_mut() = true);
		assert_noop!(
			Tnpos::set_relay_keys(RuntimeOrigin::signed(ALICE), keys.clone(), proof.clone()),
			Error::<Test>::CouldNotReachRelay
		);
		assert!(!RelayKeys::<Test>::contains_key(ALICE), "recorded a key that never arrived");

		SEND_FAILS.with(|f| *f.borrow_mut() = false);
		assert_ok!(Tnpos::set_relay_keys(RuntimeOrigin::signed(ALICE), keys, proof));
		assert!(RelayKeys::<Test>::contains_key(ALICE));
	});
}

/// Bytes that are not the relay's keys are refused before they are recorded.
#[test]
fn keys_that_would_not_decode_on_the_relay_are_refused_here() {
	new_test_ext().execute_with(|| {
		bond_for_keys(&[ALICE]);
		assert_noop!(
			Tnpos::set_relay_keys(RuntimeOrigin::signed(ALICE), vec![0xff], vec![]),
			Error::<Test>::InvalidRelayKeys
		);
		assert!(!RelayKeys::<Test>::contains_key(ALICE));
	});
}

/// A proof for somebody else's account does not register keys for this one.
#[test]
fn the_proof_has_to_belong_to_the_account_offering_it() {
	new_test_ext().execute_with(|| {
		bond_for_keys(&[ALICE]);
		assert_noop!(
			Tnpos::set_relay_keys(RuntimeOrigin::signed(ALICE), mock_keys(ALICE), mock_proof(BOB)),
			Error::<Test>::InvalidKeyOwnershipProof
		);
		assert!(!RelayKeys::<Test>::contains_key(ALICE));
	});
}

/// Withdrawing keys takes the member out of the pool in the same call.
///
/// A member without keys is a seat the session would silently drop, which is the reason `join`
/// refuses one. Leaving them in the pool would let the stratum counts claim a seat that cannot
/// be filled -- the same arithmetic error, arrived at from the other direction.
#[test]
fn purging_keys_also_leaves_the_pool() {
	new_test_ext().execute_with(|| {
		bond_for_keys(&[ALICE]);
		assert_ok!(Tnpos::set_relay_keys(
			RuntimeOrigin::signed(ALICE),
			mock_keys(ALICE),
			mock_proof(ALICE)
		));
		set_perwerde(ALICE, 500);
		assert_ok!(Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Perwerde));
		assert_eq!(StratumSize::<Test>::get(StratumId::Perwerde), 1);

		assert_ok!(Tnpos::purge_relay_keys(RuntimeOrigin::signed(ALICE)));
		assert!(!RelayKeys::<Test>::contains_key(ALICE));
		assert!(!PoolMembers::<Test>::contains_key(ALICE));
		assert_eq!(StratumSize::<Test>::get(StratumId::Perwerde), 0, "a seat was left behind");
	});
}

/// Who the Asset Hub reports as bonded, which is who may register relay keys.
fn bond_for_keys(who: &[AccountId]) {
	let era = BondReportEra::<Test>::get() + 1;
	assert_ok!(Tnpos::note_bonded(RuntimeOrigin::root(), era, bonded(who)));
}

fn keys_sent() -> u32 {
	KEYS_SENT.with(|n| *n.borrow())
}

/// Only an account the Asset Hub reports as bonded may send keys to the relay.
///
/// Every registration is an upward message nobody pays the relay for, and a key write there
/// with no deposit. Open to anyone, it was a way to queue messages faster than the relay drains
/// them, in front of the committee's own export (L-7, 2026-10-21). Bonded is also the only kind
/// of account that can be seated, so nobody with a reason to register is turned away. Before
/// the first bond report the answer is no, not yes: the genesis validators' keys come from
/// genesis.
#[test]
fn an_unbonded_account_cannot_send_keys_to_the_relay() {
	new_test_ext().execute_with(|| {
		assert_noop!(
			Tnpos::set_relay_keys(
				RuntimeOrigin::signed(ALICE),
				mock_keys(ALICE),
				mock_proof(ALICE)
			),
			Error::<Test>::NotBondedForRelayKeys
		);
		bond_for_keys(&[BOB]);
		assert_noop!(
			Tnpos::set_relay_keys(
				RuntimeOrigin::signed(ALICE),
				mock_keys(ALICE),
				mock_proof(ALICE)
			),
			Error::<Test>::NotBondedForRelayKeys
		);
		assert_eq!(keys_sent(), 0, "an unbonded account reached the relay");

		bond_for_keys(&[ALICE]);
		assert_ok!(Tnpos::set_relay_keys(
			RuntimeOrigin::signed(ALICE),
			mock_keys(ALICE),
			mock_proof(ALICE)
		));
		assert_eq!(keys_sent(), 1);
	});
}

/// The keys already held are not sent again.
#[test]
fn the_same_keys_twice_reach_the_relay_once() {
	new_test_ext().execute_with(|| {
		bond_for_keys(&[ALICE]);
		assert_ok!(Tnpos::set_relay_keys(
			RuntimeOrigin::signed(ALICE),
			mock_keys(ALICE),
			mock_proof(ALICE)
		));
		run_to_block(System::block_number() + EraLength::get());
		assert_noop!(
			Tnpos::set_relay_keys(
				RuntimeOrigin::signed(ALICE),
				mock_keys(ALICE),
				mock_proof(ALICE)
			),
			Error::<Test>::RelayKeysUnchanged
		);
		assert_eq!(keys_sent(), 1, "the same keys were sent to the relay twice");
	});
}

/// Keys change at most once an era, purging included.
#[test]
fn relay_keys_change_at_most_once_an_era() {
	new_test_ext().execute_with(|| {
		bond_for_keys(&[ALICE]);
		assert_ok!(Tnpos::set_relay_keys(
			RuntimeOrigin::signed(ALICE),
			mock_keys(ALICE),
			mock_proof(ALICE)
		));
		// Purging and registering again is a change like any other.
		assert_ok!(Tnpos::purge_relay_keys(RuntimeOrigin::signed(ALICE)));
		assert_noop!(
			Tnpos::set_relay_keys(
				RuntimeOrigin::signed(ALICE),
				mock_keys(ALICE),
				mock_proof(ALICE)
			),
			Error::<Test>::RelayKeysChangedTooRecently
		);
		run_to_block(System::block_number() + EraLength::get());
		assert_ok!(Tnpos::set_relay_keys(
			RuntimeOrigin::signed(ALICE),
			mock_keys(ALICE),
			mock_proof(ALICE)
		));
		assert_eq!(keys_sent(), 2);
	});
}

// ===== EXPORT =====
//
// A committee is a list in storage until the chain that validates with it receives it. These
// hold the delivery, because a pallet that draws a committee nobody gets is a mechanism that
// was designed and never wired.

/// Seating a committee hands it to the relay, with the era it belongs to.
#[test]
fn a_seated_committee_is_handed_to_the_relay() {
	new_test_ext().execute_with(|| {
		fill_every_stratum(60);
		assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));

		let seated = CurrentCommittee::<Test>::get().to_vec();
		assert!(!seated.is_empty(), "nothing was seated, so the test proves nothing");

		let exported = EXPORTED.with(|e| e.borrow().clone());
		assert_eq!(exported.len(), 1, "the committee was seated but never offered to the relay");
		let (era, sent) = &exported[0];
		assert_eq!(*era, CurrentEra::<Test>::get());
		assert_eq!(sent, &seated, "the relay was sent a different set than the one seated");
	});
}

/// A delivery that fails is reported, and the era still moves.
///
/// The alternative -- refusing to seat because the message could not go out -- would let an
/// unreachable relay freeze this chain's era clock. What must not happen is silence: the
/// difference between "the relay has an old committee because delivery failed" and "because
/// nothing was drawn" has to be visible without reading the relay.
#[test]
fn a_committee_that_could_not_be_delivered_says_so() {
	new_test_ext().execute_with(|| {
		fill_every_stratum(60);
		SEND_FAILS.with(|f| *f.borrow_mut() = true);

		let era_before = CurrentEra::<Test>::get();
		assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));

		assert!(CurrentEra::<Test>::get() > era_before, "a failed send froze the era clock");
		assert!(
			EXPORTED.with(|e| !e.borrow().is_empty()),
			"the committee was never offered, which is a different fault"
		);
		assert!(
			System::events().iter().any(|r| matches!(
				r.event,
				RuntimeEvent::Tnpos(Event::CommitteeCouldNotBeSent { .. })
			)),
			"a failed delivery must be visible on chain, not only in a log line"
		);
	});
}

/// Shrinking past the security floor is announced, not inferred.
///
/// Thirteen removals take a committee of 27 down to 14, one under `MIN_COMMITTEE`. The chain
/// keeps going -- refusing the removals would leave equivocators signing, and a redraw is
/// impossible mid-era because the seed is consumed at seating -- but the era it is running
/// degraded has to be visible from a block explorer. Without this the only symptom is a
/// validator set that quietly got shorter.
#[test]
fn falling_under_the_security_floor_is_announced() {
	new_test_ext().execute_with(|| {
		fill_every_stratum(60);
		assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));
		assert_eq!(CurrentCommittee::<Test>::get().len(), 27);

		let floor = pezkuwi_tnpos_primitives::invariant::MIN_COMMITTEE;
		let mut announced_at = None;
		for _ in 0..13 {
			let victim = CurrentCommittee::<Test>::get()[0];
			assert_ok!(Tnpos::report_offence(RuntimeOrigin::root(), victim, Offence::Equivocation));
			let size = CurrentCommittee::<Test>::get().len() as u32;
			let fired = System::events().iter().any(|r| {
				matches!(r.event, RuntimeEvent::Tnpos(Event::CommitteeBelowSecurityFloor { .. }))
			});
			if fired && announced_at.is_none() {
				announced_at = Some(size);
			}
			// The alarm must not fire while the committee is still at or above the floor;
			// an alarm that cries early is one operators learn to ignore.
			assert_eq!(fired, size < floor, "alarm disagreed with the floor at size {size}");
		}

		assert_eq!(announced_at, Some(floor - 1), "the alarm fired at the wrong size");
		assert_eq!(CurrentCommittee::<Test>::get().len() as u32, 14);
	});
}

fn bonded(v: &[AccountId]) -> pezframe_support::BoundedVec<AccountId, MaxBonded> {
	pezframe_support::BoundedVec::try_from(v.to_vec()).unwrap()
}

#[test]
fn only_the_asset_hub_may_report_who_is_bonded_and_not_backwards() {
	new_test_ext().execute_with(|| {
		assert_noop!(
			Tnpos::note_bonded(RuntimeOrigin::signed(ALICE), 1, bonded(&[ALICE])),
			pezsp_runtime::DispatchError::BadOrigin
		);
		assert_ok!(Tnpos::note_bonded(RuntimeOrigin::root(), 5, bonded(&[ALICE])));
		assert_noop!(
			Tnpos::note_bonded(RuntimeOrigin::root(), 4, bonded(&[BOB])),
			Error::<Test>::StaleBondReport
		);
	});
}

/// Spec C4: a candidate stands only with a validator's bond on the Asset Hub. Before the first
/// report the gate is open -- the era clock must not wait on a message -- and once a report
/// has arrived an account it does not name cannot join.
#[test]
fn an_account_not_bonded_on_the_asset_hub_cannot_join() {
	new_test_ext().execute_with(|| {
		ensure_has_keys(ALICE);
		set_perwerde(ALICE, 500);
		assert_ok!(Tnpos::note_bonded(RuntimeOrigin::root(), 1, bonded(&[BOB])));
		assert_noop!(
			Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Perwerde),
			Error::<Test>::NotBondedOnAssetHub
		);
		assert_ok!(Tnpos::note_bonded(RuntimeOrigin::root(), 2, bonded(&[ALICE, BOB])));
		assert_ok!(Tnpos::join(RuntimeOrigin::signed(ALICE), StratumId::Perwerde));
	});
}

/// The bond is read again at every draw, not trusted from the day a member joined: one whose
/// bond lapses is not drawn.
#[test]
fn a_member_whose_bond_lapses_is_not_drawn() {
	new_test_ext().execute_with(|| {
		fill_every_stratum(60);
		let bench: Vec<AccountId> = PoolMembers::<Test>::iter()
			.filter_map(|(w, s)| (s == StratumId::Divan).then_some(w))
			.collect();
		let (keep, lapsed) = bench.split_at(3);
		let still: Vec<AccountId> = PoolMembers::<Test>::iter()
			.map(|(w, _)| w)
			.filter(|w| !lapsed.contains(w))
			.collect();
		assert_ok!(Tnpos::note_bonded(RuntimeOrigin::root(), 1, bonded(&still)));

		assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));
		let committee = CurrentCommittee::<Test>::get();
		for &who in keep {
			assert!(committee.contains(&who), "a bonded judge must still be drawable");
		}
		for &who in lapsed {
			assert!(!committee.contains(&who), "a lapsed bond must stop being drawn");
		}
	});
}

mod spent_rounds {
	use super::*;
	use pezframe_support::{traits::Hooks, weights::Weight};

	fn leftovers(era: u32) -> usize {
		SeedCommitments::<Test>::iter_prefix(era).count()
	}

	/// Commitments to era 1's round that were never revealed, then era 1 drawn.
	fn era_one_drawn_with_unrevealed(n: AccountId) {
		fill_every_stratum(60);
		for who in 0..n {
			SeedCommitments::<Test>::insert(1, 7_000 + who, [7u8; 32]);
		}
		assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));
		assert_eq!(CurrentEra::<Test>::get(), 1);
	}

	#[test]
	fn an_unrevealed_commitment_goes_once_its_era_is_drawn() {
		// A member who commits and never reveals left the commitment in state for good, and
		// a pool that changes its membership leaves a new set behind every era.
		new_test_ext().execute_with(|| {
			era_one_drawn_with_unrevealed(5);
			// The next round's commitment is live and stays.
			SeedCommitments::<Test>::insert(2, 7_100, [8u8; 32]);

			Tnpos::on_idle(System::block_number(), Weight::MAX);
			assert_eq!(leftovers(1), 0, "a drawn era's commitments stay in state");
			assert_eq!(leftovers(2), 1, "the open round's commitment was cleared");
		});
	}

	#[test]
	fn clearing_takes_only_the_weight_it_is_given() {
		// `clear_prefix` removes keys still only in the overlay without counting them against
		// its limit, and a second call in the same block walks the keys the first deleted. A
		// real block reads committed state, so the setup and every pass are committed here.
		let mut ext = new_test_ext();
		ext.execute_with(|| era_one_drawn_with_unrevealed(5));
		ext.commit_all().unwrap();

		// Room for about two commitments, not five.
		let each = 150 + <() as crate::weights::WeightInfo>::report_offence().proof_size();
		let given = Weight::from_parts(u64::MAX / 2, 2 * each + 100);
		let mut passes = 0;
		while ext.execute_with(|| leftovers(1)) > 0 {
			ext.execute_with(|| {
				let before = leftovers(1);
				let used = Tnpos::on_idle(System::block_number(), given);
				assert!(used.all_lte(given), "used {used:?} of {given:?}");
				assert!(before - leftovers(1) < 5, "one pass cleared more than it could pay for");
			});
			ext.commit_all().unwrap();
			passes += 1;
			assert!(passes < 10, "clearing never finished");
		}
		ext.execute_with(|| {
			assert_eq!(Tnpos::on_idle(System::block_number(), Weight::zero()), Weight::zero());
		});
	}
}

mod withheld_seeds {
	use super::*;
	use pezframe_support::{traits::Hooks, weights::Weight};

	/// Move to the block the open round's reveal window closes at. A commitment still
	/// standing from here on is one its member chose not to reveal.
	fn the_reveal_window_closes() {
		let (_, reveal_end) = Tnpos::phase_ends();
		System::set_block_number(EraStart::<Test>::get() + reveal_end);
		// And the relay value that block's inherent would have noted, so a draw can follow.
		Tnpos::note_relay_entropy([0x5e; 32]);
	}

	#[test]
	fn a_seed_committed_and_never_revealed_costs_its_member_24_eras() {
		// The last to reveal sees what the seed will be and can decline to reveal, steering
		// the draw by a bit for nothing. Committing and not following through is the same
		// failure as being seated and not voting, and costs the same (Serok 2026-10-22).
		new_test_ext().execute_with(|| {
			fill_every_stratum(60);
			let revealed = PoolMembers::<Test>::iter().next().map(|(w, _)| w).unwrap();
			let withheld = PoolMembers::<Test>::iter().nth(1).map(|(w, _)| w).unwrap();
			let next_round = PoolMembers::<Test>::iter().nth(2).map(|(w, _)| w).unwrap();
			SeedCommitments::<Test>::insert(1, withheld, [7u8; 32]);
			the_reveal_window_closes();
			assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));
			// Committed to the round now open, which can still be revealed.
			SeedCommitments::<Test>::insert(2, next_round, [8u8; 32]);

			Tnpos::on_idle(System::block_number(), Weight::MAX);

			assert_eq!(
				Banned::<Test>::get(withheld),
				Some(1 + crate::slash::BAN_UNAVAILABLE),
				"a withheld seed cost nothing"
			);
			assert!(!PoolMembers::<Test>::contains_key(withheld));
			assert!(Banned::<Test>::get(revealed).is_none(), "a revealed seed was punished");
			assert!(Banned::<Test>::get(next_round).is_none(), "an open round was punished");
			assert!(PoolMembers::<Test>::contains_key(next_round));
		});
	}

	#[test]
	fn a_withheld_seed_is_punished_even_after_leaving_the_pool() {
		// Leaving before the draw must not be the way out of it.
		new_test_ext().execute_with(|| {
			fill_every_stratum(60);
			let withheld = PoolMembers::<Test>::iter().nth(1).map(|(w, _)| w).unwrap();
			SeedCommitments::<Test>::insert(1, withheld, [7u8; 32]);
			// The round is being revealed, so leaving now is refused outright...
			assert_noop!(
				Tnpos::leave(RuntimeOrigin::signed(withheld)),
				Error::<Test>::PoolClosedForTheDraw
			);
			// ...and a member who left while it was still open is punished all the same.
			assert_ok!(Tnpos::do_leave(withheld));
			the_reveal_window_closes();
			assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));

			Tnpos::on_idle(System::block_number(), Weight::MAX);
			assert_eq!(Banned::<Test>::get(withheld), Some(1 + crate::slash::BAN_UNAVAILABLE));
		});
	}

	/// A draw the manager forces before the reveal window has closed ends a round nobody
	/// could have finished. Those who committed to it withheld nothing: they are not
	/// banned, and they keep their place in the pool.
	#[test]
	fn a_round_cut_short_by_a_forced_draw_bans_nobody() {
		new_test_ext().execute_with(|| {
			fill_every_stratum(60);
			let committed: Vec<_> = PoolMembers::<Test>::iter().take(5).map(|(w, _)| w).collect();
			for who in &committed {
				SeedCommitments::<Test>::insert(1, who, [7u8; 32]);
			}
			let (_, reveal_end) = Tnpos::phase_ends();
			assert!(System::block_number() < EraStart::<Test>::get() + reveal_end);
			assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));

			Tnpos::on_idle(System::block_number(), Weight::MAX);

			for who in &committed {
				assert!(
					Banned::<Test>::get(who).is_none(),
					"a member was banned for a round the manager ended"
				);
				assert!(PoolMembers::<Test>::contains_key(who));
			}
			assert_eq!(SeedCommitments::<Test>::iter_prefix(1).count(), 0);
		});
	}
}

mod session_report_weight {
	use super::*;
	use pezframe_support::dispatch::GetDispatchInfo;

	fn charged_for(names: u64) -> pezframe_support::weights::Weight {
		let scored: Vec<AccountId> = (0..names).collect();
		RuntimeCall::Tnpos(crate::Call::note_session_performance { scored, failed: Vec::new() })
			.get_dispatch_info()
			.call_weight
	}

	/// The report writes a record for every validator it names, so a report naming a
	/// thousand must cost more than one naming none. It cost the same: the call borrowed
	/// `join`'s flat weight.
	#[test]
	fn a_longer_report_costs_more() {
		new_test_ext().execute_with(|| {
			assert!(charged_for(1_000).all_gt(charged_for(0)));
		});
	}
}

/// Once the commit third closes the candidate lists are frozen, so the pool is fixed until the
/// era turns, in every round: a round nobody committed to is drawn too, from the relay value.
#[test]
fn the_pool_is_closed_from_the_freeze_until_the_era_turns() {
	new_test_ext().execute_with(|| {
		let carol: AccountId = 3;
		join_pool(ALICE);
		for who in [BOB, carol] {
			set_perwerde(who, 1_000);
			ensure_has_keys(who);
		}
		assert_ok!(Tnpos::join(RuntimeOrigin::signed(BOB), StratumId::Perwerde));

		// Nothing committed, and still nobody moves once the commit third has closed.
		advance_to_reveal_window();
		assert_noop!(
			Tnpos::join(RuntimeOrigin::signed(carol), StratumId::Perwerde),
			Error::<Test>::PoolClosedForTheDraw
		);
		assert_noop!(Tnpos::leave(RuntimeOrigin::signed(BOB)), Error::<Test>::PoolClosedForTheDraw);
		assert_noop!(
			Tnpos::switch_stratum(RuntimeOrigin::signed(ALICE), StratumId::Stake),
			Error::<Test>::PoolClosedForTheDraw
		);

		// The era turns, and the pool opens again for the next round's commit third.
		run_to_block(EraStart::<Test>::get() + EraLength::get());
		assert_ok!(Tnpos::leave(RuntimeOrigin::signed(BOB)));
	});
}

/// A ban takes effect at once, frozen list or not.
#[test]
fn a_member_banned_after_the_freeze_is_not_seated() {
	let draw = |ban: Option<AccountId>| {
		let mut committee = Vec::new();
		new_test_ext().execute_with(|| {
			fill_every_stratum(60);
			Tnpos::freeze_candidates(CurrentEra::<Test>::get() + 1);
			if let Some(who) = ban {
				Banned::<Test>::insert(who, CurrentEra::<Test>::get() + 100);
			}
			assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));
			committee = CurrentCommittee::<Test>::get().into_inner();
		});
		committee
	};
	let seated = draw(None)[0];
	assert!(!draw(Some(seated)).contains(&seated));
}

/// Reveals close at the era's half. The relay value the seed is mixed with can be known to
/// its author up to two hours before the draw; a reveal still open then could be withheld
/// against it.
#[test]
fn reveals_close_at_the_half() {
	new_test_ext().execute_with(|| {
		join_pool(ALICE);
		let pre = [9u8; 32];
		assert_ok!(Tnpos::commit_seed(RuntimeOrigin::signed(ALICE), blake2_256(&pre)));
		let half = EraStart::<Test>::get() + EraLength::get() / 2;
		System::set_block_number(half);
		assert_noop!(
			Tnpos::reveal_seed(RuntimeOrigin::signed(ALICE), pre),
			Error::<Test>::RevealWindowClosed
		);
	});
}

/// REG-7: with the lists read live at the draw, a member who knew the seed could drop their
/// own eligibility to move the others they hold up the list. The draw reads the lists frozen
/// at the close of the commit third, so what is done after that changes nothing.
#[test]
fn dropping_eligibility_after_the_freeze_does_not_move_the_draw() {
	let draw = |drop_one: bool| {
		let mut committee = Vec::new();
		new_test_ext().execute_with(|| {
			fill_every_stratum(60);
			Tnpos::freeze_candidates(CurrentEra::<Test>::get() + 1);
			if drop_one {
				let (who, _) =
					PoolMembers::<Test>::iter().find(|(_, s)| *s == StratumId::Stake).unwrap();
				remove_keys(who);
			}
			assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));
			committee = CurrentCommittee::<Test>::get().into_inner();
		});
		committee
	};
	assert_eq!(draw(false), draw(true));
}

/// Audit 2026-12-19, FR-1: the geography stratum is grouped by the region each member held at
/// the freeze. Withdrawing regions after it -- one member's, or a whole region's to turn the
/// rotation -- changes nothing.
#[test]
fn withdrawing_a_region_after_the_freeze_does_not_move_the_draw() {
	let draw = |withdraw: Option<fn(&(AccountId, u8)) -> bool>| {
		let mut committee = Vec::new();
		new_test_ext().execute_with(|| {
			fill_every_stratum(60);
			Tnpos::freeze_candidates(CurrentEra::<Test>::get() + 1);
			if let Some(withdrawn) = withdraw {
				crate::mock::REGIONS.with(|r| r.borrow_mut().retain(|e| !withdrawn(e)));
			}
			assert_ok!(Tnpos::force_new_era(RuntimeOrigin::root()));
			committee = CurrentCommittee::<Test>::get().into_inner();
		});
		committee
	};
	let untouched = draw(None);
	assert!(!untouched.is_empty());
	assert_eq!(untouched, draw(Some(|(_, region)| *region == 0)), "emptying a region moved it");
	assert_eq!(untouched, draw(Some(|(_, region)| *region % 2 == 1)), "withdrawing moved it");
}
