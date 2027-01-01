// This file is part of PezkuwiChain.

// Copyright (C) Dijital Kurdistan Tech Institute
// SPDX-License-Identifier: Apache-2.0

use crate::{
	mock::{
		add_parliament_member, endorsed_by, install_prime_minister, last_event, make_citizen,
		run_to_block, seat_president, sent_xcm, AirdropCeiling, ExtBuilder, LargeAirdropDelay,
		MaxAppointedRewsenbir, RuntimeEvent, RuntimeOrigin, System, Test, Welati,
	},
	types::*,
	ActiveProposals, AirdropProposals, Error, Event as WelatiEvent, NextAirdropId,
	PresaleProposals, PresaleSentTotal,
};
use pezframe_support::{assert_noop, assert_ok, BoundedVec};
use pezpallet_tiki::Tiki;
use pezsp_runtime::{traits::BadOrigin, DispatchResult};

// ===== ELECTION SYSTEM TESTS =====

#[test]
fn initiate_election_works() {
	ExtBuilder::default().build().execute_with(|| {
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Presidential,
			None,
			None,
		));

		let expected_event = RuntimeEvent::Welati(WelatiEvent::ElectionStarted {
			election_id: 0,
			election_type: ElectionType::Presidential,
			start_block: 1,
			// Read from the constants rather than written out: the numbers themselves are a
			// runtime choice, and a test that hardcodes them fails when the choice changes
			// without anything actually being wrong.
			end_block: 1
				+ crate::mock::CandidacyPeriod::get()
				+ crate::mock::CampaignPeriod::get()
				+ crate::mock::ElectionPeriod::get(),
		});
		assert_eq!(last_event(), expected_event);

		assert!(Welati::active_elections(0).is_some());
		assert_eq!(Welati::next_election_id(), 1);
	});
}

#[test]
fn initiate_election_fails_for_non_root() {
	ExtBuilder::default().build().execute_with(|| {
		assert_noop!(
			Welati::initiate_election(
				RuntimeOrigin::signed(1),
				ElectionType::Presidential,
				None,
				None,
			),
			BadOrigin
		);
	});
}

#[test]
fn register_candidate_works_for_parliamentary() {
	ExtBuilder::default().build().execute_with(|| {
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Parliamentary,
			None,
			None,
		));

		let parliamentary_endorsers = endorsed_by(0, 1, (2..=51).collect());

		assert_ok!(Welati::register_candidate(
			RuntimeOrigin::signed(1),
			0,
			None,
			parliamentary_endorsers,
		));

		assert_eq!(
			last_event(),
			RuntimeEvent::Welati(WelatiEvent::CandidateRegistered {
				election_id: 0,
				candidate: 1,
				deposit_paid: 10_000,
			})
		);

		assert!(Welati::election_candidates(0, 1).is_some());
	});
}

#[test]
fn register_candidate_fails_insufficient_endorsements() {
	ExtBuilder::default().build().execute_with(|| {
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Presidential,
			None,
			None,
		));

		let endorsers = endorsed_by(0, 1, vec![2, 3, 4]);

		assert_noop!(
			Welati::register_candidate(RuntimeOrigin::signed(1), 0, None, endorsers,),
			Error::<Test>::InsufficientEndorsements
		);
	});
}

#[test]
fn register_candidate_fails_after_deadline() {
	ExtBuilder::default().build().execute_with(|| {
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Parliamentary,
			None,
			None,
		));

		// Support is gathered while candidacies are open, which is the only time it can be
		// given -- so this happens before the deadline, and only the registration is late.
		let endorsers = endorsed_by(0, 1, (2..=51).collect());

		run_to_block(crate::mock::CandidacyPeriod::get() + 2);

		assert_noop!(
			Welati::register_candidate(RuntimeOrigin::signed(1), 0, None, endorsers,),
			Error::<Test>::CandidacyPeriodExpired
		);
	});
}

#[test]
fn register_candidate_fails_already_candidate() {
	ExtBuilder::default().build().execute_with(|| {
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Parliamentary,
			None,
			None,
		));

		let endorsers = endorsed_by(0, 1, (2..=51).collect());

		assert_ok!(Welati::register_candidate(
			RuntimeOrigin::signed(1),
			0,
			None,
			endorsers.clone(),
		));

		assert_noop!(
			Welati::register_candidate(RuntimeOrigin::signed(1), 0, None, endorsers,),
			Error::<Test>::AlreadyCandidate
		);
	});
}

/// A ballot names each candidate once.
///
/// The tally adds the voter's weight once per name on the ballot, and the ballot was never
/// deduplicated: ten copies of one name were ten votes for that candidate, from one citizen
/// (L-7, 2026-10-21).
#[test]
fn a_ballot_naming_one_candidate_twice_is_refused() {
	ExtBuilder::default().build().execute_with(|| {
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Parliamentary,
			None,
			None,
		));
		let endorsers = endorsed_by(0, 1, (3..=52).collect());
		assert_ok!(Welati::register_candidate(RuntimeOrigin::signed(1), 0, None, endorsers));
		run_to_block(crate::mock::CandidacyPeriod::get() + crate::mock::CampaignPeriod::get() + 1);

		assert_noop!(
			Welati::cast_vote(RuntimeOrigin::signed(2), 0, vec![1; 10], None),
			Error::<Test>::CandidateNamedTwice
		);
		assert_noop!(
			Welati::cast_vote(RuntimeOrigin::signed(2), 0, vec![1; 11], None),
			Error::<Test>::BallotTooLong
		);

		assert_ok!(Welati::cast_vote(RuntimeOrigin::signed(2), 0, vec![1], None));
		assert_eq!(
			crate::ElectionCandidates::<Test>::get(0, 1).unwrap().vote_count,
			Welati::election_votes(0, 2).unwrap().vote_weight,
			"one ballot counts once"
		);
	});
}

/// An endorsement counts once, and never the candidate's own.
///
/// The threshold was checked against the list as given and each name only for having endorsed
/// this candidate, so one endorsement repeated met it, and a candidate could endorse
/// themselves (L-7, 2026-10-21).
#[test]
fn an_endorsement_counts_once_and_never_the_candidates_own() {
	ExtBuilder::default().build().execute_with(|| {
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Parliamentary,
			None,
			None,
		));
		let needed = Welati::get_required_endorsements(&ElectionType::Parliamentary) as usize;
		assert_ok!(Welati::endorse_candidate(RuntimeOrigin::signed(3), 0, 1));
		assert_noop!(
			Welati::register_candidate(RuntimeOrigin::signed(1), 0, None, vec![3; needed]),
			Error::<Test>::EndorserNamedTwice
		);
		assert_noop!(
			Welati::endorse_candidate(RuntimeOrigin::signed(1), 0, 1),
			Error::<Test>::CannotEndorseSelf
		);
		let mut with_self: Vec<u64> = (3..(3 + needed as u64 - 1)).collect();
		with_self.push(1);
		assert_noop!(
			Welati::register_candidate(RuntimeOrigin::signed(1), 0, None, with_self),
			Error::<Test>::CannotEndorseSelf
		);
	});
}

#[test]
fn cast_vote_works() {
	ExtBuilder::default().build().execute_with(|| {
		// 1. Start the election
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Parliamentary,
			None,
			None,
		));

		// 2. Register a candidate (account 1)
		let endorsers = endorsed_by(0, 1, (3..=52).collect());
		assert_ok!(Welati::register_candidate(
			RuntimeOrigin::signed(1), // Candidate
			0,                        // Election ID
			None,                     // District ID
			endorsers,
		));

		// 3. Advance to the voting period
		run_to_block(crate::mock::CandidacyPeriod::get() + crate::mock::CampaignPeriod::get() + 1);

		// 4. Cast a vote (account 2 votes for candidate 1)
		let candidates_to_vote_for = vec![1];
		assert_ok!(Welati::cast_vote(
			RuntimeOrigin::signed(2),       // Voter
			0,                              // Election ID
			candidates_to_vote_for.clone(), // Candidate(s) voted for
			None,                           // District ID
		));

		// 5. Verify the event and storage state
		assert_eq!(
			last_event(),
			RuntimeEvent::Welati(WelatiEvent::VoteCast {
				election_id: 0,
				voter: 2,
				candidates: candidates_to_vote_for,
				district_id: None,
			})
		);
		assert!(Welati::election_votes(0, 2).is_some());
	});
}

#[test]
fn cast_vote_fails_already_voted() {
	ExtBuilder::default().build().execute_with(|| {
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Parliamentary,
			None,
			None,
		));

		let endorsers = endorsed_by(0, 1, (3..=52).collect());
		assert_ok!(Welati::register_candidate(RuntimeOrigin::signed(1), 0, None, endorsers,));

		run_to_block(crate::mock::CandidacyPeriod::get() + crate::mock::CampaignPeriod::get() + 1);

		let candidates = vec![1];

		assert_ok!(Welati::cast_vote(RuntimeOrigin::signed(2), 0, candidates.clone(), None,));

		assert_noop!(
			Welati::cast_vote(RuntimeOrigin::signed(2), 0, candidates, None,),
			Error::<Test>::AlreadyVoted
		);
	});
}

#[test]
fn cast_vote_fails_wrong_period() {
	ExtBuilder::default().build().execute_with(|| {
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Parliamentary,
			None,
			None,
		));

		let candidates = vec![1];

		assert_noop!(
			Welati::cast_vote(RuntimeOrigin::signed(2), 0, candidates, None,),
			Error::<Test>::VotingPeriodNotStarted
		);
	});
}

#[test]
fn finalize_election_works() {
	ExtBuilder::default().build().execute_with(|| {
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Parliamentary,
			None,
			None,
		));

		// A candidate and enough voters to clear the 40% Parliamentary quorum
		// (MockTrustProvider's fixed citizen_count() is 110, so 44+ votes).
		let endorsers = endorsed_by(0, 1, (200..=249).collect());
		assert_ok!(Welati::register_candidate(RuntimeOrigin::signed(1), 0, None, endorsers,));

		run_to_block(crate::mock::CandidacyPeriod::get() + crate::mock::CampaignPeriod::get() + 1);
		for voter in 300..=343u64 {
			assert_ok!(Welati::cast_vote(RuntimeOrigin::signed(voter), 0, vec![1], None,));
		}

		// Move past the election end date
		// candidacy + campaign + voting, then past the end
		run_to_block(
			crate::mock::CandidacyPeriod::get()
				+ crate::mock::CampaignPeriod::get()
				+ crate::mock::ElectionPeriod::get()
				+ 10,
		); // +10 for extra safety

		assert_ok!(Welati::finalize_election(RuntimeOrigin::signed(99), 0,));

		if let Some(election) = Welati::active_elections(0) {
			assert_eq!(election.status, ElectionStatus::Completed);
		}
	});
}

// ===== APPOINTMENT SYSTEM TESTS =====

/// The account the tests seat as Serok, and the one they seat in Parliament.
///
/// They are different people on purpose. An appointment has two parties in this state, and a
/// fixture that let one account play both would test nothing about the separation.
const SEROK: u64 = 1;
const MP: u64 = 42;

/// Seat a Parliament that can confirm, and a Serok who can nominate.
fn seat_the_two_bodies() {
	// The President the way an election seats one -- the tiki, its holder index and the
	// mandate. Writing the holder index alone left a President with no role and no term, a
	// state `try_state` refuses and the chain cannot reach.
	seat_president(SEROK);
	add_parliament_member(MP);
}

/// Carry an appointment through whichever body confirms that particular office.
///
/// Which body it is belongs to the office rather than to the caller: this asks the same
/// `requires_parliament_approval` the pallet branches on, so a test cannot drift from the
/// pallet by hard-coding the wrong route.
///
/// An office that carries standing needs both parties: a name the President did not put
/// forward goes to him first, and the house seats it.
fn install(process_id: u32, role: OfficialRole) -> DispatchResult {
	if Welati::confirmation_is_required(&role) {
		let waiting_on_president = crate::AppointmentProcesses::<Test>::get(process_id)
			.map(|p| p.status == AppointmentStatus::WaitingPresidentialApproval)
			.unwrap_or(false);
		if waiting_on_president {
			Welati::approve_appointment(RuntimeOrigin::signed(SEROK), process_id)?;
		}
		Welati::confirm_appointment(RuntimeOrigin::signed(MP), process_id)
	} else {
		Welati::approve_appointment(RuntimeOrigin::signed(SEROK), process_id)
	}
}

#[test]
fn nominate_official_works() {
	ExtBuilder::default().build().execute_with(|| {
		// Setup: Make user 1 the Serok (President) so they can nominate
		pezpallet_tiki::TikiHolder::<Test>::insert(Tiki::Serok, 1);

		let justification = b"Qualified candidate".to_vec().try_into().unwrap();

		assert_ok!(Welati::nominate_official(
			RuntimeOrigin::signed(1),
			2,
			OfficialRole::Dadger,
			justification,
		));

		assert_eq!(Welati::next_appointment_id(), 1);
	});
}

/// A nomination is the office's work, and it leaves nothing behind that nobody can remove.
///
/// It was free whether or not it succeeded, took any account for a nominee, had no limit and
/// was never cleared, so one minister's key could write records into the state for as long
/// as it liked at no cost (audit 2026-12-22, GOV-3).
mod a_nomination_is_bounded_and_can_be_closed {
	use super::*;
	use crate::{
		AppointmentProcesses, OpenNominationsOf, PendingNominations,
		MAX_OPEN_NOMINATIONS_PER_NOMINATOR,
	};

	fn name(nominee: u64) -> DispatchResult {
		Welati::nominate_official(
			RuntimeOrigin::signed(SEROK),
			nominee,
			OfficialRole::Dadger,
			b"a name".to_vec().try_into().unwrap(),
		)
	}

	#[test]
	fn the_nominee_is_a_citizen() {
		ExtBuilder::default().build().execute_with(|| {
			pezpallet_tiki::TikiHolder::<Test>::insert(Tiki::Serok, SEROK);
			pezpallet_tiki::CitizenNft::<Test>::remove(2u64);

			assert!(!Welati::nomination_is_admissible(&SEROK, &2, &OfficialRole::Dadger));
			// A benchmark build names accounts that hold nothing; see `nominate_official`.
			if cfg!(not(feature = "runtime-benchmarks")) {
				assert_noop!(name(2), Error::<Test>::NotACitizen);
			}
		});
	}

	#[test]
	fn one_nominator_holds_a_limited_number_open() {
		ExtBuilder::default().build().execute_with(|| {
			pezpallet_tiki::TikiHolder::<Test>::insert(Tiki::Serok, SEROK);

			let first = 3_000u64;
			for i in 0..u64::from(MAX_OPEN_NOMINATIONS_PER_NOMINATOR) {
				crate::mock::make_citizen(first + i);
				assert!(Welati::nomination_is_admissible(
					&SEROK,
					&(first + i),
					&OfficialRole::Dadger
				));
				assert_ok!(name(first + i));
			}
			let one_more = first + u64::from(MAX_OPEN_NOMINATIONS_PER_NOMINATOR);
			crate::mock::make_citizen(one_more);
			// Refused, and no longer free to try.
			assert!(!Welati::nomination_is_admissible(&SEROK, &one_more, &OfficialRole::Dadger));
			assert_noop!(name(one_more), Error::<Test>::TooManyOpenNominations);

			// Closing one makes room for it.
			assert_ok!(Welati::close_nomination(RuntimeOrigin::signed(SEROK), 0));
			assert_ok!(name(one_more));
		});
	}

	#[test]
	fn an_unanswered_one_is_cleared_by_anybody_once_it_has_expired() {
		ExtBuilder::default().build().execute_with(|| {
			seat_the_two_bodies();
			presidents_track_for_the_treasurer();
			crate::mock::make_citizen(2);
			assert_ok!(Welati::nominate_official(
				RuntimeOrigin::signed(SEROK),
				2,
				OfficialRole::Xezinedar,
				b"a name".to_vec().try_into().unwrap(),
			));
			let process = AppointmentProcesses::<Test>::get(0).unwrap();
			assert_eq!(process.status, AppointmentStatus::WaitingPresidentialApproval);

			assert_noop!(
				Welati::close_nomination(RuntimeOrigin::signed(99), 0),
				Error::<Test>::NominationStillOpen
			);
			System::set_block_number(process.deadline + 1);
			assert_ok!(Welati::close_nomination(RuntimeOrigin::signed(99), 0));

			assert!(AppointmentProcesses::<Test>::get(0).is_none());
			assert!(!PendingNominations::<Test>::contains_key(OfficialRole::Xezinedar, 2));
			assert!(!OpenNominationsOf::<Test>::contains_key(SEROK));
		});
	}

	/// The house votes for as long as the deadline runs, so a name before it is not a
	/// stranger's to strike. Whoever sent it, or the President, may still take it back.
	#[test]
	fn one_before_the_house_is_not_a_strangers_to_clear() {
		ExtBuilder::default().build().execute_with(|| {
			pezpallet_tiki::TikiHolder::<Test>::insert(Tiki::Serok, SEROK);
			crate::mock::make_citizen(2);
			assert_ok!(name(2));
			let process = AppointmentProcesses::<Test>::get(0).unwrap();
			assert_eq!(process.status, AppointmentStatus::WaitingParliamentaryApproval);

			System::set_block_number(process.deadline + 1);
			assert_noop!(
				Welati::close_nomination(RuntimeOrigin::signed(99), 0),
				Error::<Test>::NominationStillOpen
			);
			assert_ok!(Welati::close_nomination(RuntimeOrigin::signed(SEROK), 0));
			assert!(AppointmentProcesses::<Test>::get(0).is_none());
		});
	}

	/// An appointment that completes is pending no longer.
	#[test]
	fn a_completed_appointment_gives_the_room_back() {
		ExtBuilder::default().build().execute_with(|| {
			seat_the_two_bodies();
			presidents_track_for_the_treasurer();
			crate::mock::make_citizen(2);
			assert_ok!(Welati::nominate_official(
				RuntimeOrigin::signed(SEROK),
				2,
				OfficialRole::Xezinedar,
				b"a name".to_vec().try_into().unwrap(),
			));
			assert_eq!(OpenNominationsOf::<Test>::get(SEROK), 1);
			assert_ok!(install(0, OfficialRole::Xezinedar));

			assert!(!PendingNominations::<Test>::contains_key(OfficialRole::Xezinedar, 2));
			assert!(!OpenNominationsOf::<Test>::contains_key(SEROK));
			// The appointment is the record that stays, and it is not a nomination to close.
			assert_noop!(
				Welati::close_nomination(RuntimeOrigin::signed(SEROK), 0),
				Error::<Test>::AppointmentAlreadyProcessed
			);
		});
	}
}

#[test]
fn approve_appointment_works() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_two_bodies();

		// The President's own track is what is left once the house lets an office go, and only
		// an office that adds nothing to standing can be let go (Y12).
		presidents_track_for_the_treasurer();
		let justification = b"Qualified candidate".to_vec().try_into().unwrap();
		assert_ok!(Welati::nominate_official(
			RuntimeOrigin::signed(SEROK),
			2,
			OfficialRole::Xezinedar,
			justification,
		));

		assert_ok!(Welati::approve_appointment(RuntimeOrigin::signed(SEROK), 0,));
		assert_eq!(pezpallet_tiki::TikiHolder::<Test>::get(Tiki::Xezinedar), Some(2));
	});
}

/// Take the Treasurer off the house's list -- the one kind of office the legislature may still
/// leave to the President, because it adds nothing to its holder's standing.
fn presidents_track_for_the_treasurer() {
	assert_ok!(Welati::set_confirmation_requirement(
		RuntimeOrigin::signed(MP),
		OfficialRole::Xezinedar,
		false
	));
}

/// Seat an education minister the way the register records any portfolio.
fn seat_education_minister(who: u64) {
	make_citizen(who);
	assert_ok!(pezpallet_tiki::Pezpallet::<Test>::internal_grant_role(&who, Tiki::WezireBelaw));
}

/// The nominee must already be a citizen: making them one inside the call would write storage
/// and defeat the `assert_noop!` around a refused nomination.
fn nominate_rewsenbir(by: u64, who: u64) -> DispatchResult {
	Welati::nominate_official(
		RuntimeOrigin::signed(by),
		who,
		OfficialRole::Rewsenbîr,
		b"Taught for twenty years".to_vec().try_into().unwrap(),
	)
}

/// Rewsenbîr is the education system's title, so its minister proposes the name: not the
/// President, who approves it, and not whichever minister happens to ask.
#[test]
fn only_the_education_minister_nominates_a_rewsenbir() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_two_bodies();
		let finance = 30u64;
		make_citizen(finance);
		assert_ok!(pezpallet_tiki::Pezpallet::<Test>::internal_grant_role(
			&finance,
			Tiki::WezireDarayiye
		));
		let education = 32u64;
		seat_education_minister(education);
		let nominee = 31u64;
		make_citizen(nominee);

		assert_noop!(
			nominate_rewsenbir(SEROK, nominee),
			Error::<Test>::OnlyTheEducationMinisterNominatesRewsenbir
		);
		assert_noop!(
			nominate_rewsenbir(finance, nominee),
			Error::<Test>::OnlyTheEducationMinisterNominatesRewsenbir
		);
		// A nomination that will be refused is not free to send.
		for refused in [SEROK, finance] {
			assert!(!Welati::nomination_is_admissible(
				&refused,
				&nominee,
				&OfficialRole::Rewsenbîr
			));
		}
		assert!(Welati::nomination_is_admissible(&education, &nominee, &OfficialRole::Rewsenbîr));

		assert_ok!(nominate_rewsenbir(education, nominee));
		assert_ok!(Welati::approve_appointment(RuntimeOrigin::signed(SEROK), 0));
		assert_ok!(Welati::confirm_appointment(RuntimeOrigin::signed(MP), 0));
		assert!(pezpallet_tiki::Pezpallet::<Test>::has_tiki(&nominee, &Tiki::Rewsenbîr));
		assert_eq!(crate::AppointedRewsenbirCount::<Test>::get(), 1);
	});
}

/// A President who also held the education portfolio would be both parties to the title. The
/// title carries standing, so his name goes to the house and his own signature seats nobody.
#[test]
fn the_president_cannot_approve_a_rewsenbir_he_nominated() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_two_bodies();
		seat_education_minister(SEROK);
		let nominee = 31u64;
		make_citizen(nominee);

		assert_ok!(nominate_rewsenbir(SEROK, nominee));
		assert_noop!(
			Welati::approve_appointment(RuntimeOrigin::signed(SEROK), 0),
			Error::<Test>::AppointmentAlreadyProcessed
		);
		assert!(!pezpallet_tiki::Pezpallet::<Test>::has_tiki(&nominee, &Tiki::Rewsenbîr));
		assert_ok!(Welati::confirm_appointment(RuntimeOrigin::signed(MP), 0));
		assert!(pezpallet_tiki::Pezpallet::<Test>::has_tiki(&nominee, &Tiki::Rewsenbîr));
	});
}

/// The cap is spent when the title is granted. Nominations can outnumber the places left, so
/// the grant is where it binds; the nomination check only saves a doomed process.
#[test]
fn appointed_rewsenbir_stop_at_the_cap() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_two_bodies();
		let education = 32u64;
		seat_education_minister(education);
		assert_eq!(
			MaxAppointedRewsenbir::get(),
			2,
			"the nominations below are written for a cap of two"
		);

		for nominee in [31u64, 33, 34, 35] {
			make_citizen(nominee);
		}
		for nominee in [31u64, 33, 34] {
			assert_ok!(nominate_rewsenbir(education, nominee));
		}
		// The President sends all three on; the cap binds where the title is granted.
		for id in 0..3 {
			assert_ok!(Welati::approve_appointment(RuntimeOrigin::signed(SEROK), id));
		}
		assert_ok!(Welati::confirm_appointment(RuntimeOrigin::signed(MP), 0));
		assert_ok!(Welati::confirm_appointment(RuntimeOrigin::signed(MP), 1));
		assert_noop!(
			Welati::confirm_appointment(RuntimeOrigin::signed(MP), 2),
			Error::<Test>::AppointedRewsenbirLimitReached
		);
		assert!(!pezpallet_tiki::Pezpallet::<Test>::has_tiki(&34, &Tiki::Rewsenbîr));
		assert_noop!(
			nominate_rewsenbir(education, 35),
			Error::<Test>::AppointedRewsenbirLimitReached
		);
	});
}

/// The title carries standing, so the house confirms it, and the cap follows it there.
#[test]
fn the_cap_also_counts_a_rewsenbir_the_house_confirms() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_two_bodies();
		let education = 32u64;
		seat_education_minister(education);
		make_citizen(31);

		assert_ok!(nominate_rewsenbir(education, 31));
		assert_ok!(Welati::approve_appointment(RuntimeOrigin::signed(SEROK), 0));
		assert_ok!(Welati::confirm_appointment(RuntimeOrigin::signed(MP), 0));
		assert!(pezpallet_tiki::Pezpallet::<Test>::has_tiki(&31, &Tiki::Rewsenbîr));
		assert_eq!(crate::AppointedRewsenbirCount::<Test>::get(), 1);
	});
}

#[test]
fn a_judge_is_not_seated_by_the_president_alone() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_two_bodies();

		let justification = b"Qualified candidate".to_vec().try_into().unwrap();
		assert_ok!(Welati::nominate_official(
			RuntimeOrigin::signed(SEROK),
			2,
			OfficialRole::Dadger,
			justification,
		));

		// The office carries its own rule, and the President is not the body that rule names.
		// He put the process on the parliamentary track by nominating; his own signature no
		// longer reaches it.
		assert_noop!(
			Welati::approve_appointment(RuntimeOrigin::signed(SEROK), 0),
			Error::<Test>::AppointmentAlreadyProcessed
		);
		assert!(!pezpallet_tiki::UserTikis::<Test>::get(2).contains(&Tiki::Dadger));

		assert_ok!(Welati::confirm_appointment(RuntimeOrigin::signed(MP), 0));
		assert!(pezpallet_tiki::UserTikis::<Test>::get(2).contains(&Tiki::Dadger));
	});
}

#[test]
fn a_stranger_cannot_confirm_and_neither_can_the_president() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_two_bodies();

		let justification = b"Qualified candidate".to_vec().try_into().unwrap();
		assert_ok!(Welati::nominate_official(
			RuntimeOrigin::signed(SEROK),
			2,
			OfficialRole::Dadger,
			justification,
		));

		assert_noop!(Welati::confirm_appointment(RuntimeOrigin::signed(999), 0), BadOrigin);
		assert_noop!(Welati::confirm_appointment(RuntimeOrigin::signed(SEROK), 0), BadOrigin);
	});
}

#[test]
fn nobody_is_both_parties_to_their_own_appointment() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_two_bodies();

		let justification = b"I am qualified".to_vec().try_into().unwrap();
		assert_noop!(
			Welati::nominate_official(
				RuntimeOrigin::signed(SEROK),
				SEROK,
				OfficialRole::Xezinedar,
				justification,
			),
			Error::<Test>::CannotNominateSelf
		);
	});
}

#[test]
fn the_record_says_which_body_agreed_to_seat_them() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_two_bodies();
		run_to_block(9);

		let reason = || b"Qualified candidate".to_vec().try_into().unwrap();

		// The President's own track names the person, because there the decision is one
		// person's.
		presidents_track_for_the_treasurer();
		assert_ok!(Welati::nominate_official(
			RuntimeOrigin::signed(SEROK),
			2,
			OfficialRole::Xezinedar,
			reason(),
		));
		assert_ok!(Welati::approve_appointment(RuntimeOrigin::signed(SEROK), 0));
		let clerk = Welati::appointment_processes(0).expect("recorded");
		assert_eq!(clerk.confirmed_by, Some(ConfirmedBy::Appointer(SEROK)));
		assert_eq!(clerk.confirmed_at, Some(9));

		// Parliament's track names the House, not the member who submitted the call. A
		// register that recorded MP as the decision would be recording a clerk.
		assert_ok!(Welati::nominate_official(
			RuntimeOrigin::signed(SEROK),
			3,
			OfficialRole::Dadger,
			reason(),
		));
		assert_ok!(Welati::confirm_appointment(RuntimeOrigin::signed(MP), 1));
		let judge = Welati::appointment_processes(1).expect("recorded");
		assert_eq!(judge.confirmed_by, Some(ConfirmedBy::Parliament));
		assert_eq!(judge.confirmed_at, Some(9));
	});
}

#[test]
fn the_legislature_draws_the_line_and_the_president_cannot() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_two_bodies();
		let reason = || b"Qualified candidate".to_vec().try_into().unwrap();

		// The Treasurer needs the house at founding. It adds nothing to standing, so it is
		// one of the offices the legislature may move (an office that does is fixed: Y12).
		assert!(Welati::confirmation_is_required(&OfficialRole::Xezinedar));

		// The executive cannot decide which of his own appointments need consent.
		assert_noop!(
			Welati::set_confirmation_requirement(
				RuntimeOrigin::signed(SEROK),
				OfficialRole::Xezinedar,
				false
			),
			BadOrigin
		);

		// The House can, and the next nomination lands on the President's track.
		assert_ok!(Welati::set_confirmation_requirement(
			RuntimeOrigin::signed(MP),
			OfficialRole::Xezinedar,
			false
		));
		assert!(!Welati::confirmation_is_required(&OfficialRole::Xezinedar));

		assert_ok!(Welati::nominate_official(
			RuntimeOrigin::signed(SEROK),
			2,
			OfficialRole::Xezinedar,
			reason(),
		));
		assert_noop!(
			Welati::confirm_appointment(RuntimeOrigin::signed(MP), 0),
			Error::<Test>::AppointmentAlreadyProcessed
		);
		assert_ok!(Welati::approve_appointment(RuntimeOrigin::signed(SEROK), 0));

		// Putting it back stores nothing: the map holds departures from the constitution, so
		// an office restored to its founding rule leaves no entry behind.
		assert_ok!(Welati::set_confirmation_requirement(
			RuntimeOrigin::signed(MP),
			OfficialRole::Xezinedar,
			true
		));
		assert_eq!(crate::ConfirmationRequired::<Test>::get(OfficialRole::Xezinedar), None);
		assert!(Welati::confirmation_is_required(&OfficialRole::Xezinedar));
	});
}

#[test]
fn moving_the_line_does_not_move_a_nomination_already_in_flight() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_two_bodies();
		let reason = || b"Qualified candidate".to_vec().try_into().unwrap();

		// A Treasurer is nominated while Treasurers need Parliament.
		assert_ok!(Welati::nominate_official(
			RuntimeOrigin::signed(SEROK),
			2,
			OfficialRole::Xezinedar,
			reason(),
		));

		// Parliament then exempts the office. That is the law from here on, and it is not
		// how this pending nomination gets seated -- otherwise a confirmation requirement
		// could be erased one nomination at a time, after the fact.
		assert_ok!(Welati::set_confirmation_requirement(
			RuntimeOrigin::signed(MP),
			OfficialRole::Xezinedar,
			false
		));
		assert_noop!(
			Welati::approve_appointment(RuntimeOrigin::signed(SEROK), 0),
			Error::<Test>::AppointmentAlreadyProcessed
		);
		assert_ok!(Welati::confirm_appointment(RuntimeOrigin::signed(MP), 0));
	});
}

#[test]
fn the_president_names_the_prime_minister_and_the_house_seats_him() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_two_bodies();

		assert_ok!(Welati::appoint_prime_minister(RuntimeOrigin::signed(SEROK), 2));

		// Naming is not seating. Until the House acts there is no head of government, and the
		// President cannot supply the second signature himself.
		assert_eq!(pezpallet_tiki::TikiHolder::<Test>::get(Tiki::SerokWeziran), None);
		assert_noop!(Welati::confirm_prime_minister(RuntimeOrigin::signed(SEROK)), BadOrigin);

		assert_ok!(Welati::confirm_prime_minister(RuntimeOrigin::signed(MP)));
		assert_eq!(pezpallet_tiki::TikiHolder::<Test>::get(Tiki::SerokWeziran), Some(2));
		assert_eq!(crate::PendingPrimeMinister::<Test>::get(), None);
	});
}

#[test]
fn the_house_can_refuse_the_prime_minister_out_loud() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_two_bodies();

		assert_ok!(Welati::appoint_prime_minister(RuntimeOrigin::signed(SEROK), 2));
		assert_ok!(Welati::reject_prime_minister(RuntimeOrigin::signed(MP)));

		assert_eq!(pezpallet_tiki::TikiHolder::<Test>::get(Tiki::SerokWeziran), None);
		// Refusing consumes the nomination, so a later confirmation cannot resurrect it.
		assert_noop!(
			Welati::confirm_prime_minister(RuntimeOrigin::signed(MP)),
			Error::<Test>::NoNomineeStanding
		);

		// The President may put a different name forward, which is the whole remedy.
		assert_ok!(Welati::appoint_prime_minister(RuntimeOrigin::signed(SEROK), 3));
		assert_ok!(Welati::confirm_prime_minister(RuntimeOrigin::signed(MP)));
		assert_eq!(pezpallet_tiki::TikiHolder::<Test>::get(Tiki::SerokWeziran), Some(3));
	});
}

#[test]
fn naming_again_replaces_the_standing_nominee() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_two_bodies();

		assert_ok!(Welati::appoint_prime_minister(RuntimeOrigin::signed(SEROK), 2));
		assert_ok!(Welati::appoint_prime_minister(RuntimeOrigin::signed(SEROK), 3));

		// Withdrawing is the only power the President keeps over a name already sent, and it
		// works by sending another one -- he never reaches the seat itself.
		assert_ok!(Welati::confirm_prime_minister(RuntimeOrigin::signed(MP)));
		assert_eq!(pezpallet_tiki::TikiHolder::<Test>::get(Tiki::SerokWeziran), Some(3));
	});
}

/// The court's separation is the split, not a confirmation on top of it.
///
/// Six seats are the house's -- it elects them from candidates who stand for themselves, and
/// the President reaches none of them. Five are the President's, and he seats them with his
/// own signature. Each half is chosen by a body the other does not control.
///
/// A parliamentary confirmation on the President's five was written and reverted. It would
/// have let the house touch all eleven seats while its own six stayed beyond the President's
/// reach: one-sided, not separated. This test holds the decision, so the confirmation cannot
/// come back as a tidy-up.
#[test]
fn the_president_seats_his_five_and_the_house_cannot_reach_them() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_two_bodies();
		make_citizen(2);
		pezpallet_tiki::UserTikis::<Test>::mutate(2, |tikis| {
			let _ = tikis.try_push(Tiki::Hiquqnas);
		});

		// One call, one signature, one judge.
		assert_ok!(Welati::appoint_diwan_member(RuntimeOrigin::signed(SEROK), 2));
		assert_eq!(Welati::diwan_members().len(), 1);

		// And the house has no call that reaches this half of the bench: a member of
		// parliament is not an appointing authority here.
		assert_noop!(
			Welati::appoint_diwan_member(RuntimeOrigin::signed(MP), 3),
			Error::<Test>::NotAuthorizedToNominate
		);
	});
}

/// The emission rate is the Treasurer's, and the finance minister cannot reach it.
///
/// This is the separation the office exists for. `WezîrêDarayiyê` draws against what Parliament
/// appropriated; `Xezinedar` decides what comes into being. One hand spends, the other creates,
/// and a state where they are the same hand pays its bills by printing.
#[test]
fn only_the_treasurer_moves_the_emission_rate() {
	ExtBuilder::default().build().execute_with(|| {
		let treasurer = 20u64;
		let minister = 21u64;
		make_citizen(treasurer);
		make_citizen(minister);
		pezpallet_tiki::TikiHolder::<Test>::insert(Tiki::Xezinedar, treasurer);
		pezpallet_tiki::TikiHolder::<Test>::insert(Tiki::WezireDarayiye, minister);

		let rate = pezsp_runtime::Perbill::from_percent(8);

		assert_noop!(
			Welati::set_emission_rate(RuntimeOrigin::signed(minister), rate),
			Error::<Test>::NotTheTreasurer
		);
		assert_noop!(
			Welati::set_emission_rate(RuntimeOrigin::signed(SEROK), rate),
			Error::<Test>::NotTheTreasurer
		);
		assert_noop!(Welati::set_emission_rate(RuntimeOrigin::root(), rate), BadOrigin);

		assert_ok!(Welati::set_emission_rate(RuntimeOrigin::signed(treasurer), rate));
		assert_eq!(crate::EmissionRate::<Test>::get().map(|(r, _)| r), Some(rate));
	});
}

/// A mandate cannot be spent in one call.
///
/// The ceiling on the treasury chain says how high the rate may ever go. Without a limit on the
/// step, the ceiling is the only limit and one call reaches it -- which is the difference
/// between an office with a mandate and an office with a lever.
#[test]
fn the_rate_moves_by_steps_and_not_in_one_leap() {
	ExtBuilder::default().build().execute_with(|| {
		let treasurer = 20u64;
		make_citizen(treasurer);
		pezpallet_tiki::TikiHolder::<Test>::insert(Tiki::Xezinedar, treasurer);
		let pct = pezsp_runtime::Perbill::from_percent;

		// The first setting has nothing to step from -- there is no rate on record yet, so
		// there is no distance to measure. Every one after it is bounded.
		assert_ok!(Welati::set_emission_rate(RuntimeOrigin::signed(treasurer), pct(8)));

		run_to_block(50);
		assert_noop!(
			Welati::set_emission_rate(RuntimeOrigin::signed(treasurer), pct(10)),
			Error::<Test>::EmissionStepTooLarge
		);
		// Down is bounded the same way: starving the chain's security is a move too.
		assert_noop!(
			Welati::set_emission_rate(RuntimeOrigin::signed(treasurer), pct(4)),
			Error::<Test>::EmissionStepTooLarge
		);

		assert_ok!(Welati::set_emission_rate(RuntimeOrigin::signed(treasurer), pct(9)));
		assert_eq!(crate::EmissionRate::<Test>::get().map(|(r, _)| r), Some(pct(9)));
	});
}

/// And not twice in quick succession.
///
/// A rate moved faster than its own effect can be observed is not policy. The interval is what
/// makes the step limit mean something: without it, two calls in two blocks cover the same
/// ground one large call would have.
#[test]
fn the_rate_cannot_be_moved_twice_in_quick_succession() {
	ExtBuilder::default().build().execute_with(|| {
		let treasurer = 20u64;
		make_citizen(treasurer);
		pezpallet_tiki::TikiHolder::<Test>::insert(Tiki::Xezinedar, treasurer);
		let pct = pezsp_runtime::Perbill::from_percent;

		assert_ok!(Welati::set_emission_rate(RuntimeOrigin::signed(treasurer), pct(8)));

		run_to_block(System::block_number() + 3);
		assert_noop!(
			Welati::set_emission_rate(RuntimeOrigin::signed(treasurer), pct(9)),
			Error::<Test>::EmissionChangedTooRecently
		);

		run_to_block(System::block_number() + 10);
		assert_ok!(Welati::set_emission_rate(RuntimeOrigin::signed(treasurer), pct(9)));
	});
}

// ===== COLLECTIVE DECISION TESTS =====

#[test]
fn submit_proposal_works() {
	ExtBuilder::default().build().execute_with(|| {
		let title = b"Test Proposal".to_vec().try_into().unwrap();
		let description = b"Test proposal description".to_vec().try_into().unwrap();

		// CRITICAL FIX: Use the helper function
		add_parliament_member(1);

		assert_ok!(Welati::submit_proposal(
			RuntimeOrigin::signed(1),
			title,
			description,
			CollectiveDecisionType::ParliamentSimpleMajority,
			ProposalPriority::Normal,
			None,
		));

		assert_eq!(Welati::next_proposal_id(), 1);
		assert!(Welati::active_proposals(0).is_some());
	});
}

#[test]
fn vote_on_proposal_works() {
	ExtBuilder::default().build().execute_with(|| {
		let title = b"Test Proposal".to_vec().try_into().unwrap();
		let description = b"Test proposal description".to_vec().try_into().unwrap();

		// CRITICAL FIX: Use the helper functions
		add_parliament_member(1);
		add_parliament_member(2);

		assert_ok!(Welati::submit_proposal(
			RuntimeOrigin::signed(1),
			title,
			description,
			CollectiveDecisionType::ParliamentSimpleMajority,
			ProposalPriority::Normal,
			None,
		));

		let proposal = Welati::active_proposals(0).unwrap();
		run_to_block(proposal.voting_starts_at + 1);

		let rationale = Some(b"Good proposal".to_vec().try_into().unwrap());

		assert_ok!(Welati::vote_on_proposal(
			RuntimeOrigin::signed(2),
			0,
			VoteChoice::Aye,
			rationale,
		));

		assert!(Welati::collective_votes(0, 2).is_some());
	});
}

// ===== HELPER FUNCTION TESTS =====

#[test]
fn get_required_trust_score_works() {
	ExtBuilder::default().build().execute_with(|| {
		assert_eq!(Welati::get_required_trust_score(&ElectionType::Presidential), 250);

		assert_eq!(Welati::get_required_trust_score(&ElectionType::Parliamentary), 100);

		assert_eq!(Welati::get_required_trust_score(&ElectionType::ConstitutionalCourt), 275);
	});
}

/// The named requirements, at the roll they were written for.
///
/// This used to assert them against an empty register, which is where the defect lived: the
/// numbers are what a mature country asks and they were being asked of a village. The roll is
/// now part of the question, so the test has to say which roll it means.
#[test]
fn get_required_endorsements_works() {
	ExtBuilder::default().build().execute_with(|| {
		pezpallet_identity_kyc::CitizenCount::<Test>::put(crate::mock::MatureRoll::get());

		assert_eq!(Welati::get_required_endorsements(&ElectionType::Presidential), 100);

		assert_eq!(Welati::get_required_endorsements(&ElectionType::Parliamentary), 50);

		// Offices filled from a body rather than from the register endorse nothing: the
		// speaker is chosen by the house, and a house of two hundred cannot supply a hundred
		// endorsements without the vote and the endorsement being the same act.
		assert_eq!(Welati::get_required_endorsements(&ElectionType::SpeakerElection), 0);
	});
}

#[test]
fn get_minimum_turnout_works() {
	ExtBuilder::default().build().execute_with(|| {
		assert_eq!(Welati::get_minimum_turnout(&ElectionType::Presidential), 50);

		assert_eq!(Welati::get_minimum_turnout(&ElectionType::Parliamentary), 40);

		assert_eq!(Welati::get_minimum_turnout(&ElectionType::SpeakerElection), 30);
	});
}

#[test]
fn one_citizen_is_one_vote_in_every_election() {
	// The Diwan and the Speaker used to be elected on a trust-weighted ballot, up to ten
	// votes for one person. Standing decides who may stand; it must not decide what a vote
	// weighs. The weighting also broke the quorum: turnout counted weights against a head
	// count, so a hundred voters at weight ten cleared a thousand-vote bar.
	ExtBuilder::default().build().execute_with(|| {
		for election_type in [
			ElectionType::Presidential,
			ElectionType::Parliamentary,
			ElectionType::SpeakerElection,
			ElectionType::ConstitutionalCourt,
		] {
			assert_eq!(Welati::calculate_vote_weight(&1, &election_type), 1);
		}

		// And it does not depend on who is asking: an account with every component maxed
		// counts for exactly as much as one with nothing.
		assert_eq!(
			Welati::calculate_vote_weight(&1, &ElectionType::ConstitutionalCourt),
			Welati::calculate_vote_weight(&9_999, &ElectionType::ConstitutionalCourt)
		);
	});
}

#[test]
fn parliament_is_elected_at_the_midpoint_of_a_presidency() {
	// The stagger, and the one shortened term that creates it. Without this the two clocks
	// start together and stay together, and a single vote hands one side both the government
	// and the legislature for four years.
	// The founding house has no term, so the first house this applies to is the first one
	// elected: it is the one that starts Parliament's calendar.
	ExtBuilder::default().build().execute_with(|| {
		let now = System::block_number();
		let term = crate::mock::TermLength::get();

		let parliament_ends = Welati::begin_term(&ElectionType::Parliamentary);
		assert_eq!(parliament_ends, now + term / 2, "the first elected house sits half a term");

		// Every house after it serves a full term, so the offset persists. Its election is
		// counted as that first term runs out.
		System::set_block_number(parliament_ends - 1);
		assert_eq!(
			Welati::begin_term(&ElectionType::Parliamentary),
			parliament_ends + term,
			"and the ones after it serve whole terms from that anchor"
		);
	});
}

/// An office that falls empty mid-term is filled for what is left of the term.
#[test]
fn a_by_election_serves_out_the_running_term() {
	ExtBuilder::default().build().execute_with(|| {
		let term = crate::mock::TermLength::get();
		let first_ends = Welati::begin_term(&ElectionType::Presidential);

		// A year in, the office is vacated and its by-election counted.
		System::set_block_number(System::block_number() + term / 4);
		assert_eq!(
			Welati::begin_term(&ElectionType::Presidential),
			first_ends,
			"the winner of a by-election was given a whole new term on top of the old one"
		);
		// And again, for a second vacancy in the same term.
		System::set_block_number(System::block_number() + term / 4);
		assert_eq!(Welati::begin_term(&ElectionType::Presidential), first_ends);

		// The election the calendar calls, counted as the term ends, starts the next one.
		System::set_block_number(first_ends - 1);
		assert_eq!(Welati::begin_term(&ElectionType::Presidential), first_ends + term);
	});
}

// ===== ERROR CASE TESTS =====

#[test]
fn election_not_found_error_works() {
	ExtBuilder::default().build().execute_with(|| {
		assert_noop!(
			Welati::register_candidate(RuntimeOrigin::signed(1), 999, None, vec![2, 3],),
			Error::<Test>::ElectionNotFound
		);
	});
}

#[test]
fn proposal_not_found_error_works() {
	ExtBuilder::default().build().execute_with(|| {
		assert_noop!(
			Welati::vote_on_proposal(RuntimeOrigin::signed(1), 999, VoteChoice::Aye, None,),
			Error::<Test>::ProposalNotFound
		);
	});
}

// ===== INTEGRATION TESTS =====

#[test]
fn complete_election_cycle_works() {
	ExtBuilder::default().build().execute_with(|| {
		// 1. Start the election
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Parliamentary,
			None,
			None,
		));

		// 2. Register candidates
		let endorsers1 = endorsed_by(0, 1, (10..=59).collect());
		let endorsers2 = endorsed_by(0, 2, (60..=109).collect());

		assert_ok!(Welati::register_candidate(RuntimeOrigin::signed(1), 0, None, endorsers1,));

		assert_ok!(Welati::register_candidate(RuntimeOrigin::signed(2), 0, None, endorsers2,));

		// 3. Move to the voting period
		run_to_block(crate::mock::CandidacyPeriod::get() + crate::mock::CampaignPeriod::get() + 1);

		// 4. Cast votes — enough to clear the 40% Parliamentary quorum
		// (MockTrustProvider's fixed citizen_count() is 110, so 44+ votes).
		assert_ok!(Welati::cast_vote(RuntimeOrigin::signed(3), 0, vec![1], None,));

		assert_ok!(Welati::cast_vote(RuntimeOrigin::signed(4), 0, vec![2], None,));

		for voter in 500..=541u64 {
			assert_ok!(Welati::cast_vote(RuntimeOrigin::signed(voter), 0, vec![1], None,));
		}

		// 5. Finalize the election
		run_to_block(
			crate::mock::CandidacyPeriod::get()
				+ crate::mock::CampaignPeriod::get()
				+ crate::mock::ElectionPeriod::get()
				+ 2,
		);

		assert_ok!(Welati::finalize_election(RuntimeOrigin::signed(99), 0,));

		assert!(Welati::election_results(0).is_some());
	});
}

#[test]
fn complete_appointment_cycle_works() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_two_bodies();

		let justification = b"Experienced lawyer".to_vec().try_into().unwrap();

		assert_ok!(Welati::nominate_official(
			RuntimeOrigin::signed(SEROK),
			5,
			OfficialRole::Dadger,
			justification,
		));

		// A judge is nominated by the President and confirmed by Parliament, and the record
		// walks both moments: it waits before it is approved.
		let waiting = Welati::appointment_processes(0).expect("the process was recorded");
		assert_eq!(waiting.status, AppointmentStatus::WaitingParliamentaryApproval);

		assert_ok!(Welati::confirm_appointment(RuntimeOrigin::signed(MP), 0));

		// `if let Some(..)` used to stand here, so a vanished process asserted nothing at all.
		let process = Welati::appointment_processes(0).expect("the process survived approval");
		assert_eq!(process.status, AppointmentStatus::Approved);
	});
}

#[test]
fn complete_proposal_cycle_works() {
	ExtBuilder::default().build().execute_with(|| {
		let title = b"Budget Amendment".to_vec().try_into().unwrap();
		let description = b"Increase education budget by 10%".to_vec().try_into().unwrap();

		// CRITICAL FIX: Use the helper functions
		add_parliament_member(1);
		add_parliament_member(2);
		add_parliament_member(3);

		assert_ok!(Welati::submit_proposal(
			RuntimeOrigin::signed(1),
			title,
			description,
			CollectiveDecisionType::ParliamentSimpleMajority,
			ProposalPriority::High,
			None,
		));

		let proposal = Welati::active_proposals(0).unwrap();
		run_to_block(proposal.voting_starts_at + 1);

		assert_ok!(Welati::vote_on_proposal(RuntimeOrigin::signed(2), 0, VoteChoice::Aye, None,));

		assert_ok!(Welati::vote_on_proposal(RuntimeOrigin::signed(3), 0, VoteChoice::Aye, None,));

		if let Some(proposal) = Welati::active_proposals(0) {
			assert_eq!(proposal.aye_votes, 2);
		}
	});
}

// ===== RUNOFF ELECTION TESTS =====

#[test]
fn initiate_runoff_election_works() {
	ExtBuilder::default().build().execute_with(|| {
		let runoff_candidates: BoundedVec<u64, _> = vec![1, 2].try_into().unwrap();

		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Presidential,
			None,
			Some(runoff_candidates),
		));

		assert!(Welati::active_elections(0).is_some());
		assert!(Welati::election_candidates(0, 1).is_some());
		assert!(Welati::election_candidates(0, 2).is_some());

		if let Some(election) = Welati::active_elections(0) {
			assert_eq!(election.status, ElectionStatus::CampaignPeriod);
		}
	});
}

#[test]
fn runoff_election_fails_with_wrong_candidate_count() {
	ExtBuilder::default().build().execute_with(|| {
		let invalid_candidates: Result<BoundedVec<u64, _>, _> = vec![1, 2, 3].try_into();

		if let Ok(candidates) = invalid_candidates {
			assert_noop!(
				Welati::initiate_election(
					RuntimeOrigin::root(),
					ElectionType::Presidential,
					None,
					Some(candidates),
				),
				Error::<Test>::InvalidInitialCandidates
			);
		}
	});
}

#[test]
fn runoff_election_fails_for_non_presidential() {
	ExtBuilder::default().build().execute_with(|| {
		let runoff_candidates: BoundedVec<u64, _> = vec![1, 2].try_into().unwrap();

		assert_noop!(
			Welati::initiate_election(
				RuntimeOrigin::root(),
				ElectionType::Parliamentary,
				None,
				Some(runoff_candidates),
			),
			Error::<Test>::InvalidElectionType
		);
	});
}

// ============================================================================
// ELECTION SYSTEM - EDGE CASES (8 tests)
// ============================================================================

#[test]
fn initiate_election_with_districts() {
	ExtBuilder::default().build().execute_with(|| {
		let districts = vec![
			ElectoralDistrict {
				district_id: 1,
				name: b"District 1".to_vec().try_into().unwrap(),
				seat_count: 5,
				voter_population: 10_000,
				geographic_bounds: None,
			},
			ElectoralDistrict {
				district_id: 2,
				name: b"District 2".to_vec().try_into().unwrap(),
				seat_count: 3,
				voter_population: 6_000,
				geographic_bounds: None,
			},
		];

		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Parliamentary,
			Some(districts.clone()),
			None,
		));

		let election = Welati::active_elections(0).unwrap();
		assert_eq!(election.districts.len(), 2);
		assert_eq!(election.election_type, ElectionType::Parliamentary);
	});
}

#[test]
fn register_candidate_presidential_with_max_endorsements() {
	ExtBuilder::default().build().execute_with(|| {
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Presidential,
			None,
			None,
		));

		// Presidential requires 100 endorsements
		let endorsers = endorsed_by(0, 1, (2..=101).collect());

		assert_ok!(Welati::register_candidate(RuntimeOrigin::signed(1), 0, None, endorsers,));

		let candidate_info = Welati::election_candidates(0, 1).unwrap();
		assert_eq!(candidate_info.endorsement_count, 100);
	});
}

#[test]
fn register_candidate_fails_election_not_found() {
	ExtBuilder::default().build().execute_with(|| {
		let endorsers = vec![2, 3];

		assert_noop!(
			Welati::register_candidate(
				RuntimeOrigin::signed(1),
				999, // Non-existent election
				None,
				endorsers,
			),
			Error::<Test>::ElectionNotFound
		);
	});
}

#[test]
fn cast_vote_multiple_candidates_parliamentary() {
	ExtBuilder::default().build().execute_with(|| {
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Parliamentary,
			None,
			None,
		));

		// Each candidate needs endorsers of their own: one citizen, one endorsement, per
		// election. Sharing a list between candidates -- which this test used to do -- is
		// exactly what the rule refuses, because support that can be given to everybody
		// distinguishes nobody.
		for candidate_id in 1..=3u64 {
			let base = 10 + (candidate_id - 1) * 50;
			let endorsers = endorsed_by(0, candidate_id, (base..base + 50).collect());
			assert_ok!(Welati::register_candidate(
				RuntimeOrigin::signed(candidate_id),
				0,
				None,
				endorsers,
			));
		}

		// Move to voting period
		run_to_block(crate::mock::CandidacyPeriod::get() + crate::mock::CampaignPeriod::get() + 2);

		// Vote for multiple candidates (parliamentary allows this)
		let candidates_to_vote = vec![1, 2, 3];
		assert_ok!(Welati::cast_vote(
			RuntimeOrigin::signed(100),
			0,
			candidates_to_vote.clone(),
			None,
		));

		let vote_info = Welati::election_votes(0, 100).unwrap();
		assert_eq!(vote_info.candidates.len(), 3);
	});
}

#[test]
fn cast_vote_fails_invalid_candidate() {
	ExtBuilder::default().build().execute_with(|| {
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Parliamentary,
			None,
			None,
		));

		run_to_block(crate::mock::CandidacyPeriod::get() + crate::mock::CampaignPeriod::get() + 2);

		// Try to vote for non-existent candidate
		assert_noop!(
			Welati::cast_vote(RuntimeOrigin::signed(100), 0, vec![999], None,),
			Error::<Test>::ElectionNotFound
		);
	});
}

#[test]
fn cast_vote_with_district_id() {
	ExtBuilder::default().build().execute_with(|| {
		let districts = vec![ElectoralDistrict {
			district_id: 1,
			name: b"District 1".to_vec().try_into().unwrap(),
			seat_count: 5,
			voter_population: 10_000,
			geographic_bounds: None,
		}];

		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Parliamentary,
			Some(districts),
			None,
		));

		let endorsers = endorsed_by(0, 1, (2..=51).collect());
		assert_ok!(Welati::register_candidate(
			RuntimeOrigin::signed(1),
			0,
			Some(1), // District 1
			endorsers,
		));

		run_to_block(crate::mock::CandidacyPeriod::get() + crate::mock::CampaignPeriod::get() + 2);

		assert_ok!(Welati::cast_vote(
			RuntimeOrigin::signed(100),
			0,
			vec![1],
			Some(1), // Vote in District 1
		));

		let vote_info = Welati::election_votes(0, 100).unwrap();
		assert_eq!(vote_info.district_id, Some(1));
	});
}

#[test]
fn finalize_election_fails_not_started() {
	ExtBuilder::default().build().execute_with(|| {
		// Try to finalize non-existent election
		assert_noop!(
			Welati::finalize_election(RuntimeOrigin::signed(99), 999,),
			Error::<Test>::ElectionNotFound
		);
	});
}

#[test]
fn finalize_election_updates_election_status() {
	ExtBuilder::default().build().execute_with(|| {
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Parliamentary,
			None,
			None,
		));

		let endorsers = endorsed_by(0, 1, (2..=51).collect());
		assert_ok!(Welati::register_candidate(RuntimeOrigin::signed(1), 0, None, endorsers,));

		run_to_block(crate::mock::CandidacyPeriod::get() + crate::mock::CampaignPeriod::get() + 2);

		// Enough votes to clear the 40% Parliamentary quorum (MockTrustProvider's
		// fixed citizen_count() is 110, so 44+ votes).
		assert_ok!(Welati::cast_vote(RuntimeOrigin::signed(100), 0, vec![1], None,));
		for voter in 600..=642u64 {
			assert_ok!(Welati::cast_vote(RuntimeOrigin::signed(voter), 0, vec![1], None,));
		}

		run_to_block(
			crate::mock::CandidacyPeriod::get()
				+ crate::mock::CampaignPeriod::get()
				+ crate::mock::ElectionPeriod::get()
				+ 100,
		);

		assert_ok!(Welati::finalize_election(RuntimeOrigin::signed(99), 0,));

		let election = Welati::active_elections(0).unwrap();
		assert_eq!(election.status, ElectionStatus::Completed);
	});
}

// ============================================================================
// NOMINATION & APPOINTMENT SYSTEM (7 tests)
// ============================================================================

#[test]
fn nominate_official_fails_not_authorized() {
	ExtBuilder::default().build().execute_with(|| {
		// Regular user cannot nominate
		let justification = b"Test justification".to_vec().try_into().unwrap();

		assert_noop!(
			Welati::nominate_official(
				RuntimeOrigin::signed(999),
				2,
				OfficialRole::Dadger,
				justification,
			),
			Error::<Test>::NotAuthorizedToNominate
		);
	});
}

#[test]
fn a_bench_takes_more_than_one_judge_and_a_single_seat_takes_one() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_two_bodies();

		let reason = || b"Qualified candidate".to_vec().try_into().unwrap();
		let appoint = |who: u64, role: OfficialRole| {
			Welati::nominate_official(RuntimeOrigin::signed(SEROK), who, role, reason())?;
			let id = Welati::next_appointment_id() - 1;
			install(id, role)
		};

		// A state has more than one judge. Refusing the second was the register confusing
		// an office with the person holding it.
		assert_ok!(appoint(2, OfficialRole::Dadger));
		assert_ok!(appoint(3, OfficialRole::Dadger));
		assert!(pezpallet_tiki::UserTikis::<Test>::get(2).contains(&Tiki::Dadger));
		assert!(pezpallet_tiki::UserTikis::<Test>::get(3).contains(&Tiki::Dadger));

		// The embassy has one seat, and `tiki` is where that is written down. Appointing a
		// successor moves it, and the ambassador it is taken from retires.
		assert_ok!(appoint(4, OfficialRole::Balyoz));
		assert_ok!(appoint(5, OfficialRole::Balyoz));
		assert_eq!(pezpallet_tiki::TikiHolder::<Test>::get(Tiki::Balyoz), Some(5));
		let held_by_4 = pezpallet_tiki::UserTikis::<Test>::get(4);
		assert!(!held_by_4.contains(&Tiki::Balyoz));
		assert!(held_by_4.contains(&Tiki::Xanenişîn));

		// The treasurer is held during good behaviour: a successor would be a removal by
		// another name, so only the court empties the seat.
		assert_ok!(appoint(6, OfficialRole::Xezinedar));
		assert_noop!(
			Welati::nominate_official(
				RuntimeOrigin::signed(SEROK),
				7,
				OfficialRole::Xezinedar,
				reason()
			),
			Error::<Test>::OfficeHeldDuringGoodBehaviour
		);
		// And the refusal is not free to send.
		assert!(!Welati::nomination_is_admissible(&SEROK, &7, &OfficialRole::Xezinedar));
		assert_eq!(pezpallet_tiki::TikiHolder::<Test>::get(Tiki::Xezinedar), Some(6));
		// A judge added beside another replaces nobody, so nobody retires.
		assert!(!pezpallet_tiki::UserTikis::<Test>::get(2).contains(&Tiki::Xanenişîn));
	});
}

#[test]
fn nominate_official_requires_president() {
	ExtBuilder::default().build().execute_with(|| {
		// Without president, cannot nominate officials
		let justification = b"Test justification".to_vec().try_into().unwrap();

		assert_noop!(
			Welati::nominate_official(
				RuntimeOrigin::signed(1),
				2,
				OfficialRole::Dadger,
				justification,
			),
			Error::<Test>::NotAuthorizedToNominate
		);
	});
}

#[test]
fn approve_appointment_fails_not_authorized() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_two_bodies();

		let justification = b"Qualified candidate".to_vec().try_into().unwrap();

		assert_ok!(Welati::nominate_official(
			RuntimeOrigin::signed(SEROK),
			2,
			OfficialRole::Noter,
			justification,
		));

		let process_id = Welati::next_appointment_id() - 1;

		// Regular user cannot approve
		assert_noop!(
			Welati::approve_appointment(RuntimeOrigin::signed(999), process_id,),
			Error::<Test>::NotAuthorizedToApprove
		);
	});
}

#[test]
fn approve_appointment_fails_already_processed() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_two_bodies();
		presidents_track_for_the_treasurer();

		let justification = b"Qualified candidate".to_vec().try_into().unwrap();

		assert_ok!(Welati::nominate_official(
			RuntimeOrigin::signed(SEROK),
			2,
			OfficialRole::Xezinedar,
			justification,
		));

		let process_id = Welati::next_appointment_id() - 1;

		// First approval
		assert_ok!(Welati::approve_appointment(RuntimeOrigin::signed(SEROK), process_id,));

		// Try to approve again
		assert_noop!(
			Welati::approve_appointment(RuntimeOrigin::signed(SEROK), process_id,),
			Error::<Test>::AppointmentAlreadyProcessed
		);
	});
}

#[test]
fn approve_appointment_process_not_found() {
	ExtBuilder::default().build().execute_with(|| {
		pezpallet_tiki::TikiHolder::<Test>::insert(Tiki::Serok, 1);

		assert_noop!(
			Welati::approve_appointment(
				RuntimeOrigin::signed(1),
				999, // Non-existent process
			),
			Error::<Test>::AppointmentProcessNotFound
		);
	});
}

#[test]
fn nominate_and_approve_multiple_officials() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_two_bodies();

		// Two of these three offices answer to Parliament and one does not, which is the
		// point of running them together: the route is a property of the office.
		let officials = vec![
			(2, OfficialRole::Dadger),
			(3, OfficialRole::Dozger),
			(4, OfficialRole::Xezinedar),
		];

		for (nominee, role) in officials {
			let justification = b"Qualified candidate".to_vec().try_into().unwrap();

			assert_ok!(Welati::nominate_official(
				RuntimeOrigin::signed(SEROK),
				nominee,
				role,
				justification,
			));

			let process_id = Welati::next_appointment_id() - 1;
			assert_ok!(install(process_id, role));

			let process =
				Welati::appointment_processes(process_id).expect("the process was recorded");
			assert_eq!(process.status, AppointmentStatus::Approved);
		}
	});
}

// ============================================================================
// PROPOSAL & VOTING SYSTEM (5 tests)
// ============================================================================

#[test]
fn submit_proposal_fails_not_authorized() {
	ExtBuilder::default().build().execute_with(|| {
		// Regular user cannot submit proposal without being parliament member
		let title = b"Test proposal".to_vec().try_into().unwrap();
		let description = b"Test description".to_vec().try_into().unwrap();

		assert_noop!(
			Welati::submit_proposal(
				RuntimeOrigin::signed(999),
				title,
				description,
				CollectiveDecisionType::ParliamentSimpleMajority,
				ProposalPriority::Normal,
				None,
			),
			Error::<Test>::NotAuthorizedToPropose
		);
	});
}

#[test]
fn vote_on_proposal_fails_not_authorized() {
	ExtBuilder::default().build().execute_with(|| {
		// Add user to parliament
		add_parliament_member(1);

		let title = b"Test proposal".to_vec().try_into().unwrap();
		let description = b"Test description".to_vec().try_into().unwrap();

		assert_ok!(Welati::submit_proposal(
			RuntimeOrigin::signed(1),
			title,
			description,
			CollectiveDecisionType::ParliamentSimpleMajority,
			ProposalPriority::Normal,
			None,
		));

		let proposal_id = Welati::next_proposal_id() - 1;

		// Non-parliament member cannot vote
		assert_noop!(
			Welati::vote_on_proposal(
				RuntimeOrigin::signed(999),
				proposal_id,
				VoteChoice::Aye,
				None,
			),
			Error::<Test>::NotAuthorizedToVote
		);
	});
}

#[test]
fn vote_on_proposal_fails_already_voted() {
	ExtBuilder::default().build().execute_with(|| {
		add_parliament_member(1);
		add_parliament_member(2);

		let title = b"Test proposal".to_vec().try_into().unwrap();
		let description = b"Test description".to_vec().try_into().unwrap();

		assert_ok!(Welati::submit_proposal(
			RuntimeOrigin::signed(1),
			title,
			description,
			CollectiveDecisionType::ParliamentSimpleMajority,
			ProposalPriority::Normal,
			None,
		));

		let proposal_id = Welati::next_proposal_id() - 1;

		// Voting opens some blocks after a proposal is filed, so the house has time to read
		// it. The test used to vote immediately, which the pallet allowed because the window
		// it wrote onto the proposal was never checked.
		let opens_at = Welati::active_proposals(proposal_id).unwrap().voting_starts_at;
		run_to_block(opens_at + 1);

		// First vote
		assert_ok!(Welati::vote_on_proposal(
			RuntimeOrigin::signed(1),
			proposal_id,
			VoteChoice::Aye,
			None,
		));

		// Try to vote again
		assert_noop!(
			Welati::vote_on_proposal(RuntimeOrigin::signed(1), proposal_id, VoteChoice::Nay, None,),
			Error::<Test>::ProposalAlreadyVoted
		);
	});
}

#[test]
fn vote_on_proposal_fails_proposal_not_found() {
	ExtBuilder::default().build().execute_with(|| {
		add_parliament_member(1);

		assert_noop!(
			Welati::vote_on_proposal(
				RuntimeOrigin::signed(1),
				999, // Non-existent proposal
				VoteChoice::Aye,
				None,
			),
			Error::<Test>::ProposalNotFound
		);
	});
}

#[test]
fn proposal_with_multiple_votes() {
	ExtBuilder::default().build().execute_with(|| {
		// Add 5 parliament members
		for i in 1..=5 {
			add_parliament_member(i);
		}

		let title = b"Test proposal".to_vec().try_into().unwrap();
		let description = b"Test description".to_vec().try_into().unwrap();

		assert_ok!(Welati::submit_proposal(
			RuntimeOrigin::signed(1),
			title,
			description,
			CollectiveDecisionType::ParliamentSimpleMajority,
			ProposalPriority::Normal,
			None,
		));

		let proposal_id = Welati::next_proposal_id() - 1;
		let opens_at = Welati::active_proposals(proposal_id).unwrap().voting_starts_at;
		run_to_block(opens_at + 1);

		// Multiple votes: 3 aye, 1 nay, 1 abstain
		assert_ok!(Welati::vote_on_proposal(
			RuntimeOrigin::signed(1),
			proposal_id,
			VoteChoice::Aye,
			None
		));
		assert_ok!(Welati::vote_on_proposal(
			RuntimeOrigin::signed(2),
			proposal_id,
			VoteChoice::Aye,
			None
		));
		assert_ok!(Welati::vote_on_proposal(
			RuntimeOrigin::signed(3),
			proposal_id,
			VoteChoice::Aye,
			None
		));
		assert_ok!(Welati::vote_on_proposal(
			RuntimeOrigin::signed(4),
			proposal_id,
			VoteChoice::Nay,
			None
		));
		assert_ok!(Welati::vote_on_proposal(
			RuntimeOrigin::signed(5),
			proposal_id,
			VoteChoice::Abstain,
			None
		));

		// Verify all votes recorded
		assert!(Welati::collective_votes(proposal_id, 1).is_some());
		assert!(Welati::collective_votes(proposal_id, 2).is_some());
		assert!(Welati::collective_votes(proposal_id, 3).is_some());
		assert!(Welati::collective_votes(proposal_id, 4).is_some());
		assert!(Welati::collective_votes(proposal_id, 5).is_some());
	});
}

// ============================================================================
// INTEGRATION & STORAGE TESTS (5 tests)
// ============================================================================

#[test]
fn storage_consistency_multi_election() {
	ExtBuilder::default().build().execute_with(|| {
		// Create multiple elections
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Presidential,
			None,
			None,
		));

		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Parliamentary,
			None,
			None,
		));

		// Verify storage consistency
		assert!(Welati::active_elections(0).is_some());
		assert!(Welati::active_elections(1).is_some());
		assert_eq!(Welati::next_election_id(), 2);

		let election_0 = Welati::active_elections(0).unwrap();
		let election_1 = Welati::active_elections(1).unwrap();

		assert_eq!(election_0.election_id, 0);
		assert_eq!(election_1.election_id, 1);
		assert_eq!(election_0.election_type, ElectionType::Presidential);
		assert_eq!(election_1.election_type, ElectionType::Parliamentary);
	});
}

#[test]
fn multiple_candidates_same_election() {
	ExtBuilder::default().build().execute_with(|| {
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Parliamentary,
			None,
			None,
		));

		// Ten candidates, each with their own fifty endorsers.
		for candidate_id in 1..=10u64 {
			let base = 100 + (candidate_id - 1) * 50;
			let endorsers = endorsed_by(0, candidate_id, (base..base + 50).collect());
			assert_ok!(Welati::register_candidate(
				RuntimeOrigin::signed(candidate_id),
				0,
				None,
				endorsers,
			));
		}

		// Verify all candidates registered
		for candidate_id in 1..=10 {
			assert!(Welati::election_candidates(0, candidate_id).is_some());
		}

		let election = Welati::active_elections(0).unwrap();
		assert_eq!(election.candidates.len(), 10);
	});
}

#[test]
fn election_id_increments_correctly() {
	ExtBuilder::default().build().execute_with(|| {
		assert_eq!(Welati::next_election_id(), 0);

		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Presidential,
			None,
			None,
		));
		assert_eq!(Welati::next_election_id(), 1);

		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Parliamentary,
			None,
			None,
		));
		assert_eq!(Welati::next_election_id(), 2);

		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Presidential,
			None,
			None,
		));
		assert_eq!(Welati::next_election_id(), 3);
	});
}

#[test]
fn appointment_id_increments_correctly() {
	ExtBuilder::default().build().execute_with(|| {
		pezpallet_tiki::TikiHolder::<Test>::insert(Tiki::Serok, 1);

		assert_eq!(Welati::next_appointment_id(), 0);

		let justification1 = b"Qualified candidate".to_vec().try_into().unwrap();

		assert_ok!(Welati::nominate_official(
			RuntimeOrigin::signed(1),
			2,
			OfficialRole::Dadger,
			justification1,
		));
		assert_eq!(Welati::next_appointment_id(), 1);

		let justification2 = b"Another qualified candidate".to_vec().try_into().unwrap();

		assert_ok!(Welati::nominate_official(
			RuntimeOrigin::signed(1),
			3,
			OfficialRole::Dozger,
			justification2,
		));
		assert_eq!(Welati::next_appointment_id(), 2);
	});
}

#[test]
fn proposal_id_increments_correctly() {
	ExtBuilder::default().build().execute_with(|| {
		add_parliament_member(1);

		assert_eq!(Welati::next_proposal_id(), 0);

		let title1 = b"Proposal 1".to_vec().try_into().unwrap();
		let description1 = b"First proposal".to_vec().try_into().unwrap();

		assert_ok!(Welati::submit_proposal(
			RuntimeOrigin::signed(1),
			title1,
			description1,
			CollectiveDecisionType::ParliamentSimpleMajority,
			ProposalPriority::Normal,
			None,
		));
		assert_eq!(Welati::next_proposal_id(), 1);

		let title2 = b"Proposal 2".to_vec().try_into().unwrap();
		let description2 = b"Second proposal".to_vec().try_into().unwrap();

		assert_ok!(Welati::submit_proposal(
			RuntimeOrigin::signed(1),
			title2,
			description2,
			CollectiveDecisionType::ParliamentSimpleMajority,
			ProposalPriority::Normal,
			None,
		));
		assert_eq!(Welati::next_proposal_id(), 2);
	});
}

// ============================================================================
// Additional Tests to reach 53 total tests (3 new tests)
// ============================================================================

#[test]
fn multiple_elections_different_types() {
	ExtBuilder::default().build().execute_with(|| {
		pezframe_system::Pezpallet::<Test>::set_block_number(1);

		// Start presidential election
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Presidential,
			None,
			None,
		));

		// Start parliamentary election
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Parliamentary,
			None,
			None,
		));

		// Both elections should be active
		assert!(Welati::active_elections(0).is_some());
		assert!(Welati::active_elections(1).is_some());

		// Elections should have different types
		let election0 = Welati::active_elections(0).unwrap();
		let election1 = Welati::active_elections(1).unwrap();

		assert_eq!(election0.election_type, ElectionType::Presidential);
		assert_eq!(election1.election_type, ElectionType::Parliamentary);

		// Next election ID should be 2
		assert_eq!(Welati::next_election_id(), 2);
	});
}

#[test]
fn sequential_elections_id_increment() {
	ExtBuilder::default().build().execute_with(|| {
		pezframe_system::Pezpallet::<Test>::set_block_number(1);

		// Initial ID should be 0
		assert_eq!(Welati::next_election_id(), 0);

		// Create first election
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Presidential,
			None,
			None,
		));

		assert_eq!(Welati::next_election_id(), 1);

		// Create second election
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Parliamentary,
			None,
			None,
		));

		assert_eq!(Welati::next_election_id(), 2);

		// Verify both elections exist
		assert!(Welati::active_elections(0).is_some());
		assert!(Welati::active_elections(1).is_some());
	});
}

#[test]
fn proposal_and_election_storage_independent() {
	ExtBuilder::default().build().execute_with(|| {
		pezframe_system::Pezpallet::<Test>::set_block_number(1);
		add_parliament_member(1);

		// Create a proposal
		let title = b"Test Proposal".to_vec().try_into().unwrap();
		let desc = b"Test Description".to_vec().try_into().unwrap();

		assert_ok!(Welati::submit_proposal(
			RuntimeOrigin::signed(1),
			title,
			desc,
			CollectiveDecisionType::ParliamentSimpleMajority,
			ProposalPriority::Normal,
			None,
		));

		// Create an election
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Presidential,
			None,
			None,
		));

		// Verify both storages are independent
		assert_eq!(Welati::next_proposal_id(), 1);
		assert_eq!(Welati::next_election_id(), 1);

		// Verify both exist
		assert!(Welati::active_proposals(0).is_some());
		assert!(Welati::active_elections(0).is_some());

		// Create another proposal
		let title2 = b"Second Proposal".to_vec().try_into().unwrap();
		let desc2 = b"Second Description".to_vec().try_into().unwrap();

		assert_ok!(Welati::submit_proposal(
			RuntimeOrigin::signed(1),
			title2,
			desc2,
			CollectiveDecisionType::ParliamentSimpleMajority,
			ProposalPriority::High,
			None,
		));

		// Proposal ID incremented, election ID unchanged
		assert_eq!(Welati::next_proposal_id(), 2);
		assert_eq!(Welati::next_election_id(), 1);
	});
}

// ===== THE POPULATION GATE =====
//
// The citizen register is here; the money is on the Asset Hub. Nobody there can see how many
// citizens the state has, so they have to be told -- once, when it first passes the threshold.

mod population_gate {
	use super::*;
	use crate::{
		mock::{clear_sent_xcm, sent_xcm, set_citizen_count, MockPopulationThresholdOverride},
		PopulationGateReported,
	};

	#[test]
	fn nothing_is_sent_below_the_threshold() {
		ExtBuilder::default().build().execute_with(|| {
			set_citizen_count(99); // the mock threshold is 100
			clear_sent_xcm();

			run_to_block(100); // ten check periods

			assert!(!PopulationGateReported::<Test>::get());
			assert!(
				sent_xcm().is_empty(),
				"the treasury was told before there was anything to tell"
			);
		});
	}

	#[test]
	fn crossing_the_threshold_sends_exactly_one_message() {
		ExtBuilder::default().build().execute_with(|| {
			set_citizen_count(99);
			clear_sent_xcm();
			run_to_block(30);
			assert!(sent_xcm().is_empty());

			set_citizen_count(100);
			run_to_block(40);

			assert!(PopulationGateReported::<Test>::get());
			assert_eq!(sent_xcm().len(), 1);
		});
	}

	/// A referendum can lower the gate, and lowering it fires it.
	///
	/// The specified figure is a guess about how many citizens make a payroll worth defrauding.
	/// If it turns out wrong, the alternative to correcting it is leaving most of the supply
	/// locked with no written way out -- so the register can move it, on its own ninety-day
	/// track.
	#[test]
	fn the_register_can_lower_the_gate() {
		ExtBuilder::default().build().execute_with(|| {
			set_citizen_count(50); // half the mock threshold of 100
			clear_sent_xcm();
			run_to_block(30);
			assert!(!PopulationGateReported::<Test>::get(), "fifty is under the specified gate");

			MockPopulationThresholdOverride::set(40);
			run_to_block(40);

			assert!(
				PopulationGateReported::<Test>::get(),
				"the register lowered the gate below the roll, so the gate is met"
			);
		});
	}

	/// But only downwards. Raising it would push the citizens' first payment further away.
	#[test]
	fn the_register_cannot_raise_the_gate() {
		ExtBuilder::default().build().execute_with(|| {
			set_citizen_count(100); // exactly the mock threshold
			clear_sent_xcm();

			MockPopulationThresholdOverride::set(1_000_000);
			run_to_block(40);

			assert!(
				PopulationGateReported::<Test>::get(),
				"an override above the specified figure must not delay the gate"
			);
		});
	}

	#[test]
	fn the_latch_does_not_turn_back() {
		// A state whose population dips below the threshold does not stop paying its citizens.
		// Nor does it send a second message: the treasury has already started, and a stream of
		// era-by-era messages that change nothing is a stream nobody would notice going wrong.
		ExtBuilder::default().build().execute_with(|| {
			set_citizen_count(100);
			clear_sent_xcm();
			run_to_block(20);
			assert_eq!(sent_xcm().len(), 1);

			set_citizen_count(50);
			run_to_block(100);

			assert!(PopulationGateReported::<Test>::get());
			assert_eq!(sent_xcm().len(), 1, "the gate reported more than once");
		});
	}

	#[test]
	fn the_message_addresses_the_treasury_chain_and_its_activation_call() {
		ExtBuilder::default().build().execute_with(|| {
			set_citizen_count(100);
			clear_sent_xcm();
			run_to_block(20);

			let (destination, message) = sent_xcm().pop().expect("nothing was sent");
			assert_eq!(destination, crate::mock::TreasuryChain::get());

			let transact = message
				.into_iter()
				.find_map(|i| match i {
					xcm::latest::Instruction::Transact { call, .. } => Some(call),
					_ => None,
				})
				.expect("no Transact in the message");

			// Pallet 70, call 0: `pez_treasury::activate_distribution`, and no arguments --
			// the treasury is being told a fact, not handed parameters.
			assert_eq!(transact.into_encoded(), vec![70u8, 0u8]);
		});
	}

	#[test]
	fn the_check_only_runs_on_era_boundaries() {
		// The point of the period is that this is not on the hot path. If the gate ran every
		// block it would read the register once per block for the entire life of the chain
		// before the threshold, and once per block forever after it.
		ExtBuilder::default().build().execute_with(|| {
			set_citizen_count(100);
			clear_sent_xcm();

			run_to_block(9); // period is 10, so no boundary has been crossed
			assert!(sent_xcm().is_empty());

			run_to_block(10);
			assert_eq!(sent_xcm().len(), 1);
		});
	}
}

// ===== THE APPOINTMENT CHAIN =====
//
// The President names the Prime Minister; the Prime Minister names the cabinet. What limits
// the President is not who he may appoint but that the minister he appoints cannot write his
// own budget -- Parliament approves it, and the finance minister only spends what was
// approved. These tests are that chain, link by link.

mod appointments {
	use super::*;
	use crate::mock::{holder_of, make_citizen, seat_president};
	use pezpallet_tiki::Tiki;

	const SEROK: u64 = 1;
	const PM: u64 = 2;
	const MINISTER: u64 = 3;
	const OUTSIDER: u64 = 4;

	#[test]
	fn the_president_appoints_the_prime_minister() {
		ExtBuilder::default().build().execute_with(|| {
			seat_president(SEROK);
			make_citizen(PM);

			install_prime_minister(RuntimeOrigin::signed(SEROK), PM);

			assert_eq!(holder_of(Tiki::SerokWeziran), Some(PM));
		});
	}

	#[test]
	fn nobody_else_appoints_the_prime_minister() {
		ExtBuilder::default().build().execute_with(|| {
			seat_president(SEROK);
			make_citizen(PM);

			assert_noop!(
				Welati::appoint_prime_minister(RuntimeOrigin::signed(OUTSIDER), PM),
				Error::<Test>::NotAuthorizedToNominate
			);
			assert_eq!(holder_of(Tiki::SerokWeziran), None);
		});
	}

	#[test]
	fn root_may_still_appoint_while_sudo_exists() {
		// The one arm that is meant to go away. When sudo is removed this test is the thing
		// that has to be deleted, deliberately, rather than a behaviour that quietly changes.
		ExtBuilder::default().build().execute_with(|| {
			make_citizen(PM);
			install_prime_minister(RuntimeOrigin::root(), PM);
			assert_eq!(holder_of(Tiki::SerokWeziran), Some(PM));
		});
	}

	#[test]
	fn the_prime_minister_appoints_ministers_and_the_president_does_not() {
		ExtBuilder::default().build().execute_with(|| {
			seat_president(SEROK);
			make_citizen(PM);
			make_citizen(MINISTER);
			install_prime_minister(RuntimeOrigin::signed(SEROK), PM);

			// The President names the head of government, not the cabinet.
			assert_noop!(
				Welati::appoint_minister(
					RuntimeOrigin::signed(SEROK),
					MINISTER,
					Tiki::WezireDarayiye
				),
				Error::<Test>::NotThePrimeMinister
			);

			assert_ok!(Welati::appoint_minister(
				RuntimeOrigin::signed(PM),
				MINISTER,
				Tiki::WezireDarayiye
			));
			assert_eq!(holder_of(Tiki::WezireDarayiye), Some(MINISTER));
		});
	}

	#[test]
	fn a_named_portfolio_has_one_holder_and_changing_it_is_one_step() {
		ExtBuilder::default().build().execute_with(|| {
			make_citizen(PM);
			make_citizen(MINISTER);
			make_citizen(OUTSIDER);
			install_prime_minister(RuntimeOrigin::root(), PM);
			assert_ok!(Welati::appoint_minister(
				RuntimeOrigin::signed(PM),
				MINISTER,
				Tiki::WezireDarayiye
			));

			// Appointing a second finance minister moves the office rather than duplicating
			// it: the outgoing holder loses it in the same call.
			assert_ok!(Welati::appoint_minister(
				RuntimeOrigin::signed(PM),
				OUTSIDER,
				Tiki::WezireDarayiye
			));

			assert_eq!(holder_of(Tiki::WezireDarayiye), Some(OUTSIDER));
			assert!(
				!pezpallet_tiki::UserTikis::<Test>::get(MINISTER).contains(&Tiki::WezireDarayiye)
			);
		});
	}

	#[test]
	fn the_generic_wezir_can_be_held_by_several_people_at_once() {
		// So the state can create a ministry for something nobody has thought of yet without
		// a runtime upgrade -- which is what it cannot do with the named portfolios.
		ExtBuilder::default().build().execute_with(|| {
			make_citizen(PM);
			make_citizen(MINISTER);
			make_citizen(OUTSIDER);
			install_prime_minister(RuntimeOrigin::root(), PM);

			assert_ok!(Welati::appoint_minister(RuntimeOrigin::signed(PM), MINISTER, Tiki::Wezir));
			assert_ok!(Welati::appoint_minister(RuntimeOrigin::signed(PM), OUTSIDER, Tiki::Wezir));

			assert!(pezpallet_tiki::UserTikis::<Test>::get(MINISTER).contains(&Tiki::Wezir));
			assert!(pezpallet_tiki::UserTikis::<Test>::get(OUTSIDER).contains(&Tiki::Wezir));
		});
	}

	#[test]
	fn only_cabinet_posts_can_be_appointed_this_way() {
		// The Prime Minister runs the government; he does not hand out judgeships or seats in
		// Parliament, and this call is not a way around the paths that do.
		ExtBuilder::default().build().execute_with(|| {
			make_citizen(PM);
			make_citizen(MINISTER);
			install_prime_minister(RuntimeOrigin::root(), PM);

			for forbidden in [Tiki::Serok, Tiki::Parlementer, Tiki::Dadger, Tiki::SerokWeziran] {
				assert_noop!(
					Welati::appoint_minister(RuntimeOrigin::signed(PM), MINISTER, forbidden),
					Error::<Test>::NotACabinetPost
				);
			}
		});
	}

	#[test]
	fn dismissing_the_prime_minister_leaves_the_cabinet_standing() {
		// Emptying the cabinet here would mean one call darkens every ministry at the moment
		// there is nobody left to refill them.
		ExtBuilder::default().build().execute_with(|| {
			make_citizen(PM);
			make_citizen(MINISTER);
			install_prime_minister(RuntimeOrigin::root(), PM);
			assert_ok!(Welati::appoint_minister(
				RuntimeOrigin::signed(PM),
				MINISTER,
				Tiki::WezireDarayiye
			));

			assert_ok!(Welati::dismiss_prime_minister(RuntimeOrigin::root()));

			assert_eq!(holder_of(Tiki::SerokWeziran), None);
			assert_eq!(holder_of(Tiki::WezireDarayiye), Some(MINISTER));
		});
	}

	#[test]
	fn a_minister_is_someone_holding_a_cabinet_tiki() {
		// `is_minister` used to read a map that nothing in the pallet ever wrote, so it was
		// false for everyone and every authority check built on it was silently off.
		ExtBuilder::default().build().execute_with(|| {
			make_citizen(PM);
			make_citizen(MINISTER);
			assert!(!Welati::is_minister(&MINISTER));

			install_prime_minister(RuntimeOrigin::root(), PM);
			assert_ok!(Welati::appoint_minister(
				RuntimeOrigin::signed(PM),
				MINISTER,
				Tiki::WezireDarayiye
			));

			assert!(Welati::is_minister(&MINISTER));
		});
	}
}

// ===== THE BUDGET =====
//
// Three bodies, three different records, and a payment needs all three to agree: the caller
// holds the finance portfolio (the tiki), the allowance covers it (Parliament's vote), and the
// pot has the money (checked on the treasury chain, on arrival). What a real state does is
// stop the executive writing its own cheques, and that is what this is.

mod budget {
	use super::*;
	use crate::{
		mock::{clear_sent_xcm, make_citizen, sent_xcm},
		ApprovedBudget,
	};
	use codec::Encode;
	use pezpallet_tiki::Tiki;

	const PM: u64 = 2;
	const FINANCE: u64 = 3;
	const OUTSIDER: u64 = 4;
	const BENEFICIARY: u64 = 5;

	/// Seat a finance minister, the way the appointment chain would.
	fn seat_finance_minister() {
		make_citizen(PM);
		make_citizen(FINANCE);
		install_prime_minister(RuntimeOrigin::root(), PM);
		assert_ok!(Welati::appoint_minister(
			RuntimeOrigin::signed(PM),
			FINANCE,
			Tiki::WezireDarayiye
		));
	}

	/// Put `amount` through Parliament and have it carried.
	fn parliament_approves(amount: u128) {
		let id = Welati::next_proposal_id();
		assert_ok!(Welati::submit_proposal(
			RuntimeOrigin::signed(1),
			b"Budget".to_vec().try_into().unwrap(),
			b"A budget for the year".to_vec().try_into().unwrap(),
			CollectiveDecisionType::ParliamentSimpleMajority,
			ProposalPriority::Normal,
			Some(amount),
		));
		let proposal = Welati::active_proposals(id).unwrap();
		run_to_block(proposal.voting_starts_at + 1);
		for member in 1..=(proposal.threshold as u64) {
			add_parliament_member(member);
			assert_ok!(Welati::vote_on_proposal(
				RuntimeOrigin::signed(member),
				id,
				VoteChoice::Aye,
				None
			));
		}
		assert_ok!(Welati::finalize_proposal(RuntimeOrigin::signed(99), id));
	}

	#[test]
	fn only_parliament_raises_the_allowance() {
		// There is no extrinsic that sets it. The only way the number moves is a proposal
		// that reached its threshold -- not the President, not a minister, not root.
		ExtBuilder::default().build().execute_with(|| {
			add_parliament_member(1);
			assert_eq!(ApprovedBudget::<Test>::get(), 0);

			parliament_approves(1_000);
			assert_eq!(ApprovedBudget::<Test>::get(), 1_000);
		});
	}

	#[test]
	fn approvals_accumulate() {
		ExtBuilder::default().build().execute_with(|| {
			add_parliament_member(1);
			parliament_approves(1_000);
			parliament_approves(500);
			assert_eq!(ApprovedBudget::<Test>::get(), 1_500);
		});
	}

	#[test]
	fn the_finance_minister_spends_within_the_allowance() {
		ExtBuilder::default().build().execute_with(|| {
			add_parliament_member(1);
			seat_finance_minister();
			parliament_approves(1_000);
			clear_sent_xcm();

			assert_ok!(Welati::spend_budget(RuntimeOrigin::signed(FINANCE), BENEFICIARY, 400));

			assert_eq!(ApprovedBudget::<Test>::get(), 600);
			assert_eq!(sent_xcm().len(), 1, "the treasury chain was not asked to pay");
		});
	}

	#[test]
	fn nobody_but_the_finance_minister_spends() {
		ExtBuilder::default().build().execute_with(|| {
			add_parliament_member(1);
			seat_finance_minister();
			parliament_approves(1_000);
			clear_sent_xcm();

			// Not an outsider, and not the Prime Minister who appointed him: the portfolio is
			// what authorises a payment, not the rank above it.
			for who in [OUTSIDER, PM] {
				assert_noop!(
					Welati::spend_budget(RuntimeOrigin::signed(who), BENEFICIARY, 100),
					Error::<Test>::NotTheFinanceMinister
				);
			}

			assert_eq!(ApprovedBudget::<Test>::get(), 1_000);
			assert!(sent_xcm().is_empty());
		});
	}

	#[test]
	fn the_minister_cannot_spend_past_the_allowance() {
		ExtBuilder::default().build().execute_with(|| {
			add_parliament_member(1);
			seat_finance_minister();
			parliament_approves(1_000);
			clear_sent_xcm();

			assert_noop!(
				Welati::spend_budget(RuntimeOrigin::signed(FINANCE), BENEFICIARY, 1_001),
				Error::<Test>::BudgetExceeded
			);

			assert_eq!(ApprovedBudget::<Test>::get(), 1_000);
			assert!(sent_xcm().is_empty(), "a refused payment was still sent");
		});
	}

	#[test]
	fn the_allowance_cannot_be_spent_twice() {
		ExtBuilder::default().build().execute_with(|| {
			add_parliament_member(1);
			seat_finance_minister();
			parliament_approves(1_000);
			clear_sent_xcm();

			assert_ok!(Welati::spend_budget(RuntimeOrigin::signed(FINANCE), BENEFICIARY, 1_000));
			assert_eq!(ApprovedBudget::<Test>::get(), 0);

			assert_noop!(
				Welati::spend_budget(RuntimeOrigin::signed(FINANCE), BENEFICIARY, 1),
				Error::<Test>::BudgetExceeded
			);
			assert_eq!(sent_xcm().len(), 1);
		});
	}

	#[test]
	fn a_dismissed_minister_stops_being_able_to_pay() {
		ExtBuilder::default().build().execute_with(|| {
			add_parliament_member(1);
			seat_finance_minister();
			parliament_approves(1_000);

			assert_ok!(Welati::dismiss_minister(
				RuntimeOrigin::signed(PM),
				FINANCE,
				Tiki::WezireDarayiye
			));

			assert_noop!(
				Welati::spend_budget(RuntimeOrigin::signed(FINANCE), BENEFICIARY, 100),
				Error::<Test>::NotTheFinanceMinister
			);
		});
	}

	#[test]
	fn the_payment_names_the_treasury_pallet_its_spend_call_and_the_beneficiary() {
		ExtBuilder::default().build().execute_with(|| {
			add_parliament_member(1);
			seat_finance_minister();
			parliament_approves(1_000);
			clear_sent_xcm();

			assert_ok!(Welati::spend_budget(RuntimeOrigin::signed(FINANCE), BENEFICIARY, 400));

			let (destination, message) = sent_xcm().pop().expect("nothing was sent");
			assert_eq!(destination, crate::mock::TreasuryChain::get());

			let transact = message
				.into_iter()
				.find_map(|i| match i {
					xcm::latest::Instruction::Transact { call, .. } => Some(call),
					_ => None,
				})
				.expect("no Transact in the message");

			// Pallet 70, call 1: `pez_treasury::spend_from_government_pot`, then the
			// beneficiary and the amount. The amount is plain, not compact -- that pallet's
			// call takes a bare `Balance`. This expectation used to be copied from the code
			// it was checking rather than from the call it has to decode as, so it agreed
			// with a message the treasury chain could not read. The Asset Hub runtimes now
			// pin the same bytes from the other side.
			let expected = (70u8, 1u8, BENEFICIARY, 400u128).encode();
			assert_eq!(transact.into_encoded(), expected);
		});
	}

	#[test]
	fn a_payment_of_nothing_is_refused() {
		ExtBuilder::default().build().execute_with(|| {
			add_parliament_member(1);
			seat_finance_minister();
			parliament_approves(1_000);
			assert_noop!(
				Welati::spend_budget(RuntimeOrigin::signed(FINANCE), BENEFICIARY, 0),
				Error::<Test>::NothingToSpend
			);
		});
	}
}

// ===== FINALISING A PROPOSAL =====
//
// Before this existed, `vote_on_proposal` recorded ayes and nays and no code path anywhere
// read them: Parliament could vote and nothing could follow. The threshold was computed when a
// proposal was made, written onto it, and never compared against anything.

mod proposals {
	use super::*;
	use crate::ApprovedBudget;

	/// Submit a proposal, optionally asking for a budget, and open voting.
	fn open_proposal(budget: Option<u128>) -> u32 {
		let id = Welati::next_proposal_id();
		assert_ok!(Welati::submit_proposal(
			RuntimeOrigin::signed(1),
			b"Budget".to_vec().try_into().unwrap(),
			b"A budget for the year".to_vec().try_into().unwrap(),
			CollectiveDecisionType::ParliamentSimpleMajority,
			ProposalPriority::Normal,
			budget,
		));
		let proposal = Welati::active_proposals(id).unwrap();
		run_to_block(proposal.voting_starts_at + 1);
		id
	}

	/// Enough members to carry a simple majority of the mock's Parliament, then their ayes.
	fn carry(id: u32) {
		let threshold = Welati::active_proposals(id).unwrap().threshold;
		for member in 1..=(threshold as u64) {
			add_parliament_member(member);
			assert_ok!(Welati::vote_on_proposal(
				RuntimeOrigin::signed(member),
				id,
				VoteChoice::Aye,
				None
			));
		}
	}

	#[test]
	fn a_proposal_that_reaches_its_threshold_passes() {
		ExtBuilder::default().build().execute_with(|| {
			add_parliament_member(1);
			let id = open_proposal(None);
			carry(id);

			assert_ok!(Welati::finalize_proposal(RuntimeOrigin::signed(99), id));

			assert_eq!(Welati::active_proposals(id).unwrap().status, ProposalStatus::Approved);
		});
	}

	#[test]
	fn a_proposal_still_open_and_short_of_its_threshold_cannot_be_finalised() {
		// Otherwise anyone could close a vote the moment it was going their way.
		ExtBuilder::default().build().execute_with(|| {
			add_parliament_member(1);
			let id = open_proposal(None);

			assert_ok!(Welati::vote_on_proposal(
				RuntimeOrigin::signed(1),
				id,
				VoteChoice::Aye,
				None
			));

			assert_noop!(
				Welati::finalize_proposal(RuntimeOrigin::signed(99), id),
				Error::<Test>::ProposalStillOpen
			);
		});
	}

	#[test]
	fn a_proposal_that_runs_out_of_time_without_the_votes_is_rejected() {
		ExtBuilder::default().build().execute_with(|| {
			add_parliament_member(1);
			let id = open_proposal(None);
			assert_ok!(Welati::vote_on_proposal(
				RuntimeOrigin::signed(1),
				id,
				VoteChoice::Aye,
				None
			));

			let expires = Welati::active_proposals(id).unwrap().expires_at;
			run_to_block(expires + 1);

			assert_ok!(Welati::finalize_proposal(RuntimeOrigin::signed(99), id));
			assert_eq!(Welati::active_proposals(id).unwrap().status, ProposalStatus::Rejected);
		});
	}

	#[test]
	fn a_proposal_is_only_finalised_once() {
		ExtBuilder::default().build().execute_with(|| {
			add_parliament_member(1);
			let id = open_proposal(None);
			carry(id);
			assert_ok!(Welati::finalize_proposal(RuntimeOrigin::signed(99), id));

			assert_noop!(
				Welati::finalize_proposal(RuntimeOrigin::signed(99), id),
				Error::<Test>::ProposalNotActive
			);
		});
	}

	#[test]
	fn what_a_proposal_asks_for_survives_the_trip_to_storage() {
		// The field this replaced was `#[codec(skip)]`, so it was dropped on the way in and
		// read back empty every time -- which is why the proposal system could never enact
		// anything, whatever the vote said.
		ExtBuilder::default().build().execute_with(|| {
			add_parliament_member(1);
			let id = open_proposal(Some(5_000));
			assert_eq!(Welati::active_proposals(id).unwrap().budget_amount, Some(5_000));
		});
	}

	#[test]
	fn a_passed_budget_proposal_raises_the_allowance() {
		// The whole point of the chain: Parliament votes, and the vote is what moves the
		// number the finance minister spends against. Nobody holds a key that does this.
		ExtBuilder::default().build().execute_with(|| {
			add_parliament_member(1);
			let id = open_proposal(Some(5_000));
			carry(id);

			assert_eq!(ApprovedBudget::<Test>::get(), 0);
			assert_ok!(Welati::finalize_proposal(RuntimeOrigin::signed(99), id));
			assert_eq!(ApprovedBudget::<Test>::get(), 5_000);
		});
	}

	#[test]
	fn a_rejected_budget_proposal_raises_nothing() {
		ExtBuilder::default().build().execute_with(|| {
			add_parliament_member(1);
			let id = open_proposal(Some(5_000));
			assert_ok!(Welati::vote_on_proposal(
				RuntimeOrigin::signed(1),
				id,
				VoteChoice::Nay,
				None
			));

			let expires = Welati::active_proposals(id).unwrap().expires_at;
			run_to_block(expires + 1);
			assert_ok!(Welati::finalize_proposal(RuntimeOrigin::signed(99), id));

			assert_eq!(Welati::active_proposals(id).unwrap().status, ProposalStatus::Rejected);
			assert_eq!(ApprovedBudget::<Test>::get(), 0);
		});
	}

	fn submit(by: u64) -> DispatchResult {
		Welati::submit_proposal(
			RuntimeOrigin::signed(by),
			b"Budget".to_vec().try_into().unwrap(),
			b"A budget for the year".to_vec().try_into().unwrap(),
			CollectiveDecisionType::ParliamentSimpleMajority,
			ProposalPriority::Normal,
			None,
		)
	}

	#[test]
	fn a_member_may_have_only_so_many_proposals_open() {
		// Opening a proposal is free; without a cap one member could write records for ever.
		ExtBuilder::default().build().execute_with(|| {
			add_parliament_member(1);
			add_parliament_member(2);
			for _ in 0..crate::MAX_OPEN_PROPOSALS_PER_PROPOSER {
				assert_ok!(submit(1));
			}
			assert_noop!(submit(1), Error::<Test>::TooManyOpenProposals);
			// The cap is per member, not for the house.
			assert_ok!(submit(2));
		});
	}

	#[test]
	fn finalizing_a_proposal_frees_its_place_under_the_cap() {
		ExtBuilder::default().build().execute_with(|| {
			add_parliament_member(1);
			let first = Welati::next_proposal_id();
			for _ in 0..crate::MAX_OPEN_PROPOSALS_PER_PROPOSER {
				assert_ok!(submit(1));
			}
			let expires = Welati::active_proposals(first).unwrap().expires_at;
			run_to_block(expires + 1);
			assert_ok!(Welati::finalize_proposal(RuntimeOrigin::signed(99), first));

			assert_ok!(submit(1));
			assert_noop!(submit(1), Error::<Test>::TooManyOpenProposals);
		});
	}

	#[test]
	fn a_finalized_proposal_and_its_votes_can_be_cleared() {
		let mut ext = ExtBuilder::default().build();
		let mut id = 0;
		let mut votes = 0;
		ext.execute_with(|| {
			add_parliament_member(1);
			id = open_proposal(None);
			carry(id);
			votes = crate::CollectiveVotes::<Test>::iter_prefix(id).count() as u32;
			assert!(votes > 1, "the clearing has to be able to take more than one call");

			// Not while it is open.
			assert_noop!(
				Welati::clear_proposal_records(RuntimeOrigin::signed(99), id, 1_000),
				Error::<Test>::ProposalNotFinished
			);
			assert_ok!(Welati::finalize_proposal(RuntimeOrigin::signed(99), id));
		});
		// Into the backend, where a chain's records are: an overlay `clear_prefix` removes
		// everything regardless of the limit (see `a_finished_elections_records_go_in_bounded_steps`).
		ext.commit_all().expect("the votes commit");
		ext.execute_with(|| {
			// One vote at a time: the proposal stays as long as any of its votes do.
			assert_ok!(Welati::clear_proposal_records(RuntimeOrigin::signed(99), id, 1));
			assert!(Welati::active_proposals(id).is_some());
			assert_eq!(crate::CollectiveVotes::<Test>::iter_prefix(id).count() as u32, votes - 1);
		});
		ext.commit_all().expect("the first clearing commits");
		ext.execute_with(|| {
			assert_ok!(Welati::clear_proposal_records(RuntimeOrigin::signed(99), id, 1_000));

			assert!(Welati::active_proposals(id).is_none());
			assert_eq!(crate::CollectiveVotes::<Test>::iter_prefix(id).count(), 0);
			System::assert_last_event(
				WelatiEvent::ProposalRecordsCleared {
					proposal_id: id,
					removed: votes - 1,
					complete: true,
				}
				.into(),
			);
		});
	}
}

// ===== THE ELECTORAL CLOCK =====
//
// Before this, `initiate_election` required root and nothing called it, and the President had
// no term at all. An office could be won once and held for ever: the term was recorded for
// Parliament, nothing read it, and the only way a second election ever happened was somebody
// with sudo remembering to ask for one. A state whose elections depend on an outside key is
// not governing itself.

mod electoral_clock {
	use super::*;
	use crate::{
		mock::{holder_of, System},
		FailedAttempts, OpenElection, TermEnds,
	};
	use pezpallet_tiki::Tiki;

	/// Blocks from opening an election to having a result.
	fn cycle() -> u64 {
		crate::mock::CandidacyPeriod::get()
			+ crate::mock::CampaignPeriod::get()
			+ crate::mock::ElectionPeriod::get()
	}

	/// Endorse `candidate` with as many citizens as the office requires, each signing for
	/// themselves, and hand back the list for the candidacy.
	fn gather_endorsements(id: u32, candidate: u64, count: u32) -> Vec<u64> {
		let mut endorsers = Vec::new();
		// Skip the candidate: nobody nominates themselves into a threshold.
		for who in (1..=110u64).filter(|w| *w != candidate).take(count as usize) {
			assert_ok!(Welati::endorse_candidate(RuntimeOrigin::signed(who), id, candidate));
			endorsers.push(who);
		}
		endorsers
	}

	/// Run a presidential election through to a seated winner.
	fn elect_president(winner: u64) -> u32 {
		let id = Welati::next_election_id();
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Presidential,
			None,
			None,
		));
		let endorsers =
			gather_endorsements(id, winner, crate::mock::PresidentialEndorsements::get());
		assert_ok!(Welati::register_candidate(RuntimeOrigin::signed(winner), id, None, endorsers));
		let election = Welati::active_elections(id).unwrap();
		run_to_block(election.voting_start + 1);
		// A presidential election needs half the country to turn out, so the helper has to
		// produce a real turnout rather than one vote.
		for voter in 1..=60u64 {
			assert_ok!(Welati::cast_vote(RuntimeOrigin::signed(voter), id, vec![winner], None));
		}
		run_to_block(election.end_block + 1);
		assert_ok!(Welati::finalize_election(RuntimeOrigin::signed(99), id));
		id
	}

	// ===== THE FOUNDING PERIOD =====
	//
	// The founding President (seated by genesis) and the founding house (seated by that
	// President) are interim, and the register ends them: the day it reaches
	// `FoundingPeriodThreshold` citizens, the elections that replace them open on their own.
	// No date ends it, nothing the founding government can set brings it forward, and it
	// does not come back.
	mod founding_period {
		use super::*;
		use crate::{
			mock::{
				set_citizen_count, MockFoundingPeriodThreshold, MockPopulationThresholdOverride,
			},
			FirstElectionOwed, FoundingPeriodEnded, PopulationGateReported,
		};

		/// The state as genesis and the founding President leave it: a President with no
		/// term, and a house seated without one.
		fn found_the_state() {
			seat_president(1);
			TermEnds::<Test>::remove(ElectionType::Presidential);
			assert_ok!(Welati::seat_founding_parliament(RuntimeOrigin::signed(1), vec![2, 3]));
			run_to_block(System::block_number() + 2);
		}

		fn open(election_type: ElectionType) -> Option<u32> {
			OpenElection::<Test>::get(election_type)
		}

		/// Run the presidential election that is open to a seated winner.
		fn win_the_open_presidential(winner: u64) {
			let id = open(ElectionType::Presidential).expect("no presidential election is open");
			let endorsers =
				gather_endorsements(id, winner, crate::mock::PresidentialEndorsements::get());
			assert_ok!(Welati::register_candidate(
				RuntimeOrigin::signed(winner),
				id,
				None,
				endorsers
			));
			let election = Welati::active_elections(id).unwrap();
			run_to_block(election.voting_start + 1);
			for voter in 1..=60u64 {
				assert_ok!(Welati::cast_vote(RuntimeOrigin::signed(voter), id, vec![winner], None));
			}
			run_to_block(election.end_block + 1);
			assert_ok!(Welati::finalize_election(RuntimeOrigin::signed(99), id));
		}

		#[test]
		fn below_the_threshold_the_founding_government_stays_however_long_it_takes() {
			ExtBuilder::default().build().execute_with(|| {
				MockFoundingPeriodThreshold::set(200); // the register holds 110
				found_the_state();

				run_to_block(System::block_number() + 3 * crate::mock::TermLength::get());

				assert!(!FoundingPeriodEnded::<Test>::get());
				assert_eq!(open(ElectionType::Presidential), None, "no presidential election");
				assert_eq!(open(ElectionType::Parliamentary), None, "no parliamentary election");
				assert_eq!(holder_of(Tiki::Serok), Some(1), "the founding President still sits");
				assert!(Welati::is_parliament_member(&2), "and so does the founding house");
			});
		}

		#[test]
		fn reaching_the_threshold_opens_both_first_elections() {
			ExtBuilder::default().build().execute_with(|| {
				MockFoundingPeriodThreshold::set(200);
				found_the_state();
				run_to_block(30);
				assert_eq!(open(ElectionType::Presidential), None);

				MockFoundingPeriodThreshold::set(110); // the register reaches it
				run_to_block(40);

				assert!(FoundingPeriodEnded::<Test>::get());
				assert!(open(ElectionType::Presidential).is_some(), "the President is replaced");
				assert!(open(ElectionType::Parliamentary).is_some(), "and so is the house");
				System::assert_has_event(RuntimeEvent::Welati(WelatiEvent::FoundingPeriodEnded {
					citizen_count: 110,
				}));
			});
		}

		#[test]
		fn the_payment_override_does_not_end_the_founding_period() {
			// The override lowers the payment gate, and only that. If it reached this one, a
			// founding government could lower the bar for its own replacement and choose
			// the electorate that replaces it.
			ExtBuilder::default().build().execute_with(|| {
				MockFoundingPeriodThreshold::set(200);
				MockPopulationThresholdOverride::set(50);
				found_the_state();

				run_to_block(100);

				assert!(PopulationGateReported::<Test>::get(), "the payment gate did open");
				assert!(!FoundingPeriodEnded::<Test>::get(), "the founding period did not end");
				assert_eq!(open(ElectionType::Presidential), None);
			});
		}

		#[test]
		fn a_first_election_without_a_winner_is_opened_again() {
			// Nobody stood, so nobody won, and the founding President is still sitting. If the
			// first election were opened once and then forgotten, that would be the end of
			// elections: the founding offices have no term for the clock to act on.
			ExtBuilder::default().build().execute_with(|| {
				MockFoundingPeriodThreshold::set(110);
				found_the_state();
				run_to_block(10);
				let first = open(ElectionType::Presidential).expect("opened at the threshold");

				let election = Welati::active_elections(first).unwrap();
				run_to_block(election.end_block + 1);
				assert_ok!(Welati::finalize_election(RuntimeOrigin::signed(99), first));
				assert_eq!(open(ElectionType::Presidential), None, "it ended without a winner");
				assert!(FirstElectionOwed::<Test>::contains_key(ElectionType::Presidential));

				run_to_block(System::block_number() + crate::mock::PopulationCheckPeriod::get());
				let second = open(ElectionType::Presidential).expect("the debt was not forgotten");
				assert_ne!(second, first, "a new election, not the old one");
			});
		}

		#[test]
		fn a_seated_winner_settles_the_debt() {
			ExtBuilder::default().build().execute_with(|| {
				MockFoundingPeriodThreshold::set(110);
				found_the_state();
				run_to_block(10);

				win_the_open_presidential(4);

				assert_eq!(holder_of(Tiki::Serok), Some(4), "the elected President took office");
				assert!(!FirstElectionOwed::<Test>::contains_key(ElectionType::Presidential));
				assert!(
					TermEnds::<Test>::get(ElectionType::Presidential).is_some(),
					"from here on the office runs on its term like any elected one"
				);

				run_to_block(System::block_number() + crate::mock::PopulationCheckPeriod::get());
				assert_eq!(open(ElectionType::Presidential), None, "nothing more is owed");
			});
		}

		/// The founding President is the one officeholder allowed no mandate, and only until a
		/// successor is elected. After that the exception is gone.
		#[cfg(feature = "try-runtime")]
		#[test]
		#[should_panic(expected = "an elected office is held under no mandate")]
		fn after_the_founding_period_every_president_has_a_mandate() {
			ExtBuilder::default().build().execute_with(|| {
				MockFoundingPeriodThreshold::set(110);
				found_the_state();
				run_to_block(10);
				win_the_open_presidential(4);

				TermEnds::<Test>::remove(ElectionType::Presidential);
				crate::mock::check_invariants();
			});
		}

		#[test]
		fn the_founding_period_does_not_come_back() {
			ExtBuilder::default().build().execute_with(|| {
				MockFoundingPeriodThreshold::set(110);
				found_the_state();
				run_to_block(10);
				assert!(FoundingPeriodEnded::<Test>::get());

				set_citizen_count(10);
				run_to_block(100);
				assert!(FoundingPeriodEnded::<Test>::get(), "a smaller register does not undo it");

				// And with it goes the one power the founding period had: appointing a house.
				crate::ParliamentMembers::<Test>::kill();
				assert_noop!(
					Welati::seat_founding_parliament(RuntimeOrigin::signed(1), vec![5, 6]),
					Error::<Test>::FoundingPeriodOver
				);
			});
		}
	}

	#[test]
	fn winning_starts_a_mandate_that_runs_out() {
		ExtBuilder::default().build().execute_with(|| {
			elect_president(2);

			let ends_at = TermEnds::<Test>::get(ElectionType::Presidential)
				.expect("the winner took office under no mandate");
			assert_eq!(ends_at, System::block_number() + crate::mock::TermLength::get());
			assert_eq!(holder_of(Tiki::Serok), Some(2));
		});
	}

	#[test]
	fn the_next_election_opens_by_itself() {
		// The whole point. Nobody calls anything; the clock does it.
		ExtBuilder::default().build().execute_with(|| {
			elect_president(2);
			let ends_at = TermEnds::<Test>::get(ElectionType::Presidential).unwrap();
			OpenElection::<Test>::remove(ElectionType::Presidential);

			// Well before the run-up, nothing happens.
			run_to_block(ends_at - cycle() - 10);
			assert!(!OpenElection::<Test>::contains_key(ElectionType::Presidential));

			// One cycle out, the election opens on its own.
			run_to_block(ends_at - cycle() + 1);
			assert!(
				OpenElection::<Test>::contains_key(ElectionType::Presidential),
				"the mandate ran down and no election was called"
			);
		});
	}

	#[test]
	fn only_one_election_per_office_is_open_at_a_time() {
		ExtBuilder::default().build().execute_with(|| {
			elect_president(2);
			let ends_at = TermEnds::<Test>::get(ElectionType::Presidential).unwrap();
			OpenElection::<Test>::remove(ElectionType::Presidential);

			run_to_block(ends_at - cycle() + 1);
			let opened = OpenElection::<Test>::get(ElectionType::Presidential).unwrap();

			// The run-up lasts many blocks; the scheduler must not open one per block.
			run_to_block(ends_at - cycle() + 50);
			assert_eq!(OpenElection::<Test>::get(ElectionType::Presidential), Some(opened));
		});
	}

	#[test]
	fn the_calendar_does_not_drift() {
		// A mandate measured from the moment of counting would push the next one back by
		// however late the count was, and every cycle would slide a little further.
		ExtBuilder::default().build().execute_with(|| {
			elect_president(2);
			let first_end = TermEnds::<Test>::get(ElectionType::Presidential).unwrap();

			// The second election is counted well after the first term expired.
			run_to_block(first_end + 500);
			OpenElection::<Test>::remove(ElectionType::Presidential);
			elect_president(3);

			// The count came in after the first term had already expired, so the calendar
			// steps whole terms until it lands in the future -- it does not restart from
			// whenever the arithmetic happened to arrive.
			let second_end = TermEnds::<Test>::get(ElectionType::Presidential).unwrap();
			let length = crate::mock::TermLength::get();
			assert_eq!(
				(second_end - first_end) % length,
				0,
				"the term was measured from the count instead of from the previous term"
			);
			assert!(second_end > System::block_number());
		});
	}

	#[test]
	fn an_officeholder_keeps_going_for_one_cycle_and_no_longer() {
		// Emptying the office the instant the clock runs out would leave the state without a
		// President while the replacement is still being counted. Never emptying it would let
		// a broken election keep somebody in place for ever.
		ExtBuilder::default().build().execute_with(|| {
			elect_president(2);
			let ends_at = TermEnds::<Test>::get(ElectionType::Presidential).unwrap();

			run_to_block(ends_at + 1);
			assert_eq!(
				pezpallet_tiki::Pezpallet::<Test>::current_holder(&Tiki::Serok),
				Some(2),
				"the office emptied mid-handover"
			);

			System::set_block_number(ends_at + cycle() + 1);
			assert_eq!(
				pezpallet_tiki::Pezpallet::<Test>::current_holder(&Tiki::Serok),
				None,
				"the mandate never actually ended"
			);
			// The raw map still names them, which is why nothing reads it directly.
			assert_eq!(holder_of(Tiki::Serok), Some(2));
		});
	}

	#[test]
	fn a_vacancy_calls_an_election_without_waiting_for_the_clock() {
		ExtBuilder::default().build().execute_with(|| {
			elect_president(2);
			OpenElection::<Test>::remove(ElectionType::Presidential);

			// The President stops being President -- resignation, impeachment, loss of
			// citizenship; the reason does not change the answer.
			assert_ok!(pezpallet_tiki::Pezpallet::<Test>::internal_revoke_role(&2, Tiki::Serok));
			assert_eq!(holder_of(Tiki::Serok), None);

			run_to_block(System::block_number() + 1);
			assert!(
				OpenElection::<Test>::contains_key(ElectionType::Presidential),
				"the presidency fell empty and nothing called an election"
			);
		});
	}

	#[test]
	fn the_speaker_acts_while_the_presidency_is_empty() {
		ExtBuilder::default().build().execute_with(|| {
			elect_president(2);
			assert_eq!(Welati::acting_president(), Some(2));

			assert_ok!(Welati::seat_unique_tiki(&3, Tiki::SerokiMeclise));
			assert_ok!(pezpallet_tiki::Pezpallet::<Test>::internal_revoke_role(&2, Tiki::Serok));

			assert_eq!(Welati::acting_president(), Some(3));
			// Acting is not holding: the office itself is still empty, which is what keeps
			// the scheduler calling the by-election.
			assert_eq!(holder_of(Tiki::Serok), None);
		});
	}

	#[test]
	fn nobody_serves_more_consecutive_terms_than_the_office_allows() {
		ExtBuilder::default().build().execute_with(|| {
			elect_president(2);
			let first_end = TermEnds::<Test>::get(ElectionType::Presidential).unwrap();
			run_to_block(first_end + 1);
			OpenElection::<Test>::remove(ElectionType::Presidential);
			elect_president(2);

			// Two terms is the limit in the mock, so a third candidacy is refused.
			let id = Welati::next_election_id();
			assert_ok!(Welati::initiate_election(
				RuntimeOrigin::root(),
				ElectionType::Presidential,
				None,
				None,
			));
			let for_two = gather_endorsements(id, 2, crate::mock::PresidentialEndorsements::get());
			assert_noop!(
				Welati::register_candidate(RuntimeOrigin::signed(2), id, None, for_two),
				Error::<Test>::TermLimitReached
			);

			// Somebody else may stand. The endorsers who already spoke for account 2 cannot
			// speak again, so this needs fresh ones -- which is the rule working.
			// Accounts 1..=101 have already spoken for account 2 in this election and cannot
			// speak again, so a second candidate has to find support elsewhere -- which is
			// the rule doing its work.
			assert_noop!(
				Welati::endorse_candidate(RuntimeOrigin::signed(50), id, 3),
				Error::<Test>::AlreadyEndorsed
			);
			assert_ok!(Welati::endorse_candidate(RuntimeOrigin::signed(105), id, 3));
			assert_noop!(
				Welati::register_candidate(RuntimeOrigin::signed(3), id, None, vec![105]),
				Error::<Test>::InsufficientEndorsements
			);
		});
	}

	#[test]
	fn a_failed_turnout_ends_the_election_instead_of_freezing_it() {
		// This used to return an error and leave the record untouched, so the election stayed
		// `Active` for ever: it could never be counted again, and nothing would open a
		// replacement. The office simply stopped existing.
		ExtBuilder::default().build().execute_with(|| {
			crate::mock::set_citizen_count(1_000_000); // nobody's votes will reach the quorum
			let id = Welati::next_election_id();
			assert_ok!(Welati::initiate_election(
				RuntimeOrigin::root(),
				ElectionType::Presidential,
				None,
				None,
			));
			let endorsers =
				gather_endorsements(id, 2, crate::mock::PresidentialEndorsements::get());
			assert_ok!(Welati::register_candidate(RuntimeOrigin::signed(2), id, None, endorsers));
			let election = Welati::active_elections(id).unwrap();
			run_to_block(election.voting_start + 1);
			assert_ok!(Welati::cast_vote(RuntimeOrigin::signed(1), id, vec![2], None));
			run_to_block(election.end_block + 1);

			assert_ok!(Welati::finalize_election(RuntimeOrigin::signed(99), id));

			assert_eq!(
				Welati::active_elections(id).unwrap().status,
				ElectionStatus::FailedForTurnout
			);
			assert!(!OpenElection::<Test>::contains_key(ElectionType::Presidential));
			assert_eq!(FailedAttempts::<Test>::get(ElectionType::Presidential), 1);
		});
	}

	/// A failed count is final: counting it again neither seats anyone nor refunds twice.
	///
	/// It used to be countable again. The second count found `FailedAttempts` at one, skipped
	/// the quorum the first had just failed, and seated whoever led -- a President on one vote
	/// out of a million -- and released the candidates' deposits again out of whatever else they
	/// had reserved (L-7, 2026-10-21).
	#[test]
	fn a_failed_election_cannot_be_counted_twice() {
		ExtBuilder::default().build().execute_with(|| {
			crate::mock::set_citizen_count(1_000_000);
			let id = Welati::next_election_id();
			assert_ok!(Welati::initiate_election(
				RuntimeOrigin::root(),
				ElectionType::Presidential,
				None,
				None,
			));
			let endorsers =
				gather_endorsements(id, 2, crate::mock::PresidentialEndorsements::get());
			assert_ok!(Welati::register_candidate(RuntimeOrigin::signed(2), id, None, endorsers));
			let election = Welati::active_elections(id).unwrap();
			run_to_block(election.voting_start + 1);
			assert_ok!(Welati::cast_vote(RuntimeOrigin::signed(1), id, vec![2], None));
			run_to_block(election.end_block + 1);
			assert_ok!(Welati::finalize_election(RuntimeOrigin::signed(99), id));

			// Something else of candidate 2's held in reserve, which a second refund would free.
			use pezframe_support::traits::ReservableCurrency;
			assert_ok!(crate::mock::Balances::reserve(&2, 7));

			assert_noop!(
				Welati::finalize_election(RuntimeOrigin::signed(99), id),
				Error::<Test>::ElectionAlreadyFinalized
			);
			assert_ne!(holder_of(Tiki::Serok), Some(2), "a failed count seated a President");
			assert_eq!(crate::mock::Balances::reserved_balance(2), 7, "a deposit came back twice");
		});
	}

	#[test]
	fn the_re_run_does_not_ask_again_for_a_quorum_the_country_missed() {
		// Applying the same threshold unchanged produces the same failure for ever, and an
		// office that can never be filled is worse than one filled by a small turnout.
		ExtBuilder::default().build().execute_with(|| {
			crate::mock::set_citizen_count(1_000_000);
			FailedAttempts::<Test>::insert(ElectionType::Presidential, 1);

			let id = Welati::next_election_id();
			assert_ok!(Welati::initiate_election(
				RuntimeOrigin::root(),
				ElectionType::Presidential,
				None,
				None,
			));
			let endorsers =
				gather_endorsements(id, 2, crate::mock::PresidentialEndorsements::get());
			assert_ok!(Welati::register_candidate(RuntimeOrigin::signed(2), id, None, endorsers));
			let election = Welati::active_elections(id).unwrap();
			run_to_block(election.voting_start + 1);
			assert_ok!(Welati::cast_vote(RuntimeOrigin::signed(1), id, vec![2], None));
			run_to_block(election.end_block + 1);

			assert_ok!(Welati::finalize_election(RuntimeOrigin::signed(99), id));

			assert_eq!(Welati::active_elections(id).unwrap().status, ElectionStatus::Completed);
			assert_eq!(holder_of(Tiki::Serok), Some(2));
			assert_eq!(FailedAttempts::<Test>::get(ElectionType::Presidential), 0);
		});
	}

	#[test]
	fn counting_the_votes_needs_no_special_authority() {
		ExtBuilder::default().build().execute_with(|| {
			let id = Welati::next_election_id();
			assert_ok!(Welati::initiate_election(
				RuntimeOrigin::root(),
				ElectionType::Presidential,
				None,
				None,
			));
			let endorsers =
				gather_endorsements(id, 2, crate::mock::PresidentialEndorsements::get());
			assert_ok!(Welati::register_candidate(RuntimeOrigin::signed(2), id, None, endorsers));
			let election = Welati::active_elections(id).unwrap();
			run_to_block(election.voting_start + 1);
			assert_ok!(Welati::cast_vote(RuntimeOrigin::signed(1), id, vec![2], None));
			run_to_block(election.end_block + 1);

			// Any citizen may ask for the sum to be taken. It decides nothing: the votes are
			// cast and the rules were fixed when the election opened.
			assert_ok!(Welati::finalize_election(RuntimeOrigin::signed(50), id));
		});
	}
}

// ===== THE INVARIANT CAN FAIL =====
//
// `try_state` runs after every block of every test above. That only means something if it can
// reject a bad state; a check that always passes reads as coverage and is worse than none.

#[cfg(feature = "try-runtime")]
mod invariant {
	use super::*;
	use crate::{mock::System, ConsecutiveTerms, OpenElection, TermEnds};
	use pezframe_support::traits::Hooks;
	use pezpallet_tiki::Tiki;

	fn check() -> Result<(), pezsp_runtime::TryRuntimeError> {
		<Welati as Hooks<u64>>::try_state(System::block_number())
	}

	fn assert_rejected(what: &str) {
		assert!(check().is_err(), "try_state accepted a state where {what}");
	}

	/// A President in office, recorded in both places.
	fn seated_president() {
		assert_ok!(Welati::seat_unique_tiki(&2, Tiki::Serok));
		pezpallet_tiki::TikiHolder::<Test>::insert(Tiki::Serok, 2);
		TermEnds::<Test>::insert(ElectionType::Presidential, 10_000);
	}

	#[test]
	fn an_ordinary_state_passes() {
		ExtBuilder::default().build().execute_with(|| {
			seated_president();
			assert_ok!(check());
		});
	}

	#[test]
	fn a_founding_house_with_a_term_is_caught() {
		// The first elected house would take this term as its predecessor's and be given the
		// wrong calendar; meanwhile it opens a Speaker's election the founding house cannot hold.
		ExtBuilder::default().build().execute_with(|| {
			seated_president();
			crate::FoundingPeriodEnded::<Test>::put(true);
			crate::FirstElectionOwed::<Test>::insert(ElectionType::Parliamentary, ());
			assert_ok!(check());
			TermEnds::<Test>::insert(ElectionType::Parliamentary, 10_714_544);
			assert_rejected("the founding house carried a term");
		});
	}

	#[test]
	fn an_office_voting_on_an_election_that_does_not_exist_is_caught() {
		// A stale entry here stops the scheduler from ever opening another election for that
		// office -- it would quietly stop being contested, with nothing to say why.
		ExtBuilder::default().build().execute_with(|| {
			seated_president();
			OpenElection::<Test>::insert(ElectionType::Presidential, 999);
			assert_rejected("an office was voting on an election that does not exist");
		});
	}

	#[test]
	fn an_office_voting_on_another_offices_election_is_caught() {
		ExtBuilder::default().build().execute_with(|| {
			seated_president();
			assert_ok!(Welati::initiate_election(
				RuntimeOrigin::root(),
				ElectionType::Parliamentary,
				None,
				None,
			));
			let id = OpenElection::<Test>::get(ElectionType::Parliamentary).unwrap();
			OpenElection::<Test>::insert(ElectionType::Presidential, id);
			assert_rejected("one election was open for two different offices");
		});
	}

	#[test]
	fn a_holder_the_government_register_does_not_name_is_caught() {
		// The shape of a real failure: "who is President" answered differently depending on
		// which record the asking pallet happens to read. Since 39d91555a there is one register,
		// tiki's, so the disagreement left to catch is inside it -- the holder index naming
		// somebody whose own role list does not have the office -- and tiki's `try_state` is
		// the one that has to refuse it. This asked welati, which no longer keeps a copy, and
		// it did not compile from then until it was found.
		ExtBuilder::default().build().execute_with(|| {
			seated_president();
			pezpallet_tiki::TikiHolder::<Test>::insert(Tiki::Serok, 3);
			assert!(
				<crate::mock::Tiki as Hooks<u64>>::try_state(System::block_number()).is_err(),
				"try_state accepted a state where the office and the register named different people"
			);
		});
	}

	#[test]
	fn an_elected_office_held_under_no_mandate_is_caught() {
		// An officeholder no clock will ever remove: nothing schedules an election, because
		// there is no term running down to schedule it against. Past the founding period, and
		// with no first election owed -- before that, the founding President is the one holder
		// allowed no mandate (see `founding_period`).
		ExtBuilder::default().build().execute_with(|| {
			seated_president();
			crate::FoundingPeriodEnded::<Test>::put(true);
			TermEnds::<Test>::remove(ElectionType::Presidential);
			assert_rejected("somebody held an elected office with no mandate recorded");
		});
	}

	#[test]
	fn serving_past_the_term_limit_is_caught() {
		ExtBuilder::default().build().execute_with(|| {
			seated_president();
			ConsecutiveTerms::<Test>::insert(
				ElectionType::Presidential,
				2,
				crate::mock::MaxConsecutiveTerms::get() + 1,
			);
			assert_rejected("somebody had served past the term limit");
		});
	}
}

// ===== PARLIAMENTARY SEATS =====
//
// The seat is the `Parlementer` tiki and nothing else. `ParliamentMembers` records who won it
// so that the reward pallet has two hundred and one accounts to look at instead of the whole
// population; the tiki is what says whether they still hold it. Everything below is about
// keeping those two from drifting, and about the handover not landing in one block.

/// Who currently holds a parliamentary seat, by the only measure that counts.
fn seat_holders() -> Vec<u64> {
	let mut held: Vec<u64> = pezpallet_tiki::UserTikis::<Test>::iter()
		.filter(|(_, tikis)| tikis.contains(&pezpallet_tiki::Tiki::Parlementer))
		.map(|(who, _)| who)
		.collect();
	held.sort();
	held
}

fn listed_members() -> Vec<u64> {
	let mut listed: Vec<u64> =
		Welati::parliament_members().iter().map(|member| member.account).collect();
	listed.sort();
	listed
}

/// One election cycle, as the mock configures it.
const CYCLE: u64 = 60;

#[test]
fn the_founding_parliament_is_seated_without_a_clock() {
	// The house that passes the first budget cannot itself have been elected -- there is
	// nobody to elect it yet. It is seated without a term: what replaces it is the register
	// reaching the founding threshold, not a calendar (see `mod founding_period`).
	ExtBuilder::default().build().execute_with(|| {
		seat_president(1);
		let founding: Vec<u64> = (2..=6).collect();

		assert_ok!(Welati::seat_founding_parliament(RuntimeOrigin::signed(1), founding.clone()));

		assert_eq!(listed_members(), founding);
		assert!(
			!crate::TermEnds::<Test>::contains_key(ElectionType::Parliamentary),
			"a term on the founding house would open its election by the calendar"
		);

		// The seats arrive over the following blocks, not in the call.
		run_to_block(System::block_number() + 2);
		assert_eq!(seat_holders(), founding);
	});
}

#[test]
fn a_founding_seat_does_not_run_out() {
	// A seat with an expiry would empty the founding house on a date, and an empty house
	// opens an election -- the calendar coming back in by the side door.
	ExtBuilder::default().build().execute_with(|| {
		seat_president(1);
		assert_ok!(Welati::seat_founding_parliament(RuntimeOrigin::signed(1), vec![2, 3]));
		run_to_block(System::block_number() + 2);

		assert_eq!(
			pezpallet_tiki::TikiExpiry::<Test>::get(2, pezpallet_tiki::Tiki::Parlementer),
			None,
			"a founding seat carries no expiry"
		);
		run_to_block(System::block_number() + 3 * crate::mock::TermLength::get());
		assert!(
			pezpallet_tiki::Pezpallet::<Test>::has_tiki(&2, &pezpallet_tiki::Tiki::Parlementer),
			"three full terms later the founding member still sits"
		);
	});
}

#[test]
fn only_the_president_or_root_can_seat_the_founding_parliament() {
	ExtBuilder::default().build().execute_with(|| {
		seat_president(1);
		assert_noop!(
			Welati::seat_founding_parliament(RuntimeOrigin::signed(7), vec![2, 3]),
			Error::<Test>::NotAuthorizedToNominate
		);
		assert!(listed_members().is_empty());

		assert_ok!(Welati::seat_founding_parliament(RuntimeOrigin::root(), vec![2, 3]));
	});
}

#[test]
fn the_founding_parliament_cannot_be_seated_over_a_sitting_house() {
	// The one power here is to constitute a house where there is none. If it could be used
	// again it would be a power to dissolve an elected Parliament and appoint another.
	ExtBuilder::default().build().execute_with(|| {
		seat_president(1);
		assert_ok!(Welati::seat_founding_parliament(RuntimeOrigin::signed(1), vec![2, 3]));

		assert_noop!(
			Welati::seat_founding_parliament(RuntimeOrigin::signed(1), vec![4, 5]),
			Error::<Test>::ParliamentAlreadySeated
		);
	});
}

#[test]
fn seats_change_hands_a_few_at_a_time() {
	// Each seat rewrites a citizen NFT. Two hundred and one of those in the block that counts
	// the votes would be a block nothing else fits into, so the queue is drained over several.
	ExtBuilder::default().build().execute_with(|| {
		seat_president(1);
		let founding: Vec<u64> = (2..=12).collect(); // eleven, one more than a block takes
		assert_ok!(Welati::seat_founding_parliament(RuntimeOrigin::signed(1), founding.clone()));

		assert!(seat_holders().is_empty(), "no seat is given in the call itself");

		run_to_block(System::block_number() + 1);
		assert_eq!(seat_holders().len(), 10, "ten seats a block, no more");

		run_to_block(System::block_number() + 1);
		assert_eq!(seat_holders(), founding, "and the rest on the next block");
		assert!(
			crate::PendingSeatTerm::<Test>::get().is_none(),
			"a finished handover leaves no term behind"
		);
	});
}

#[test]
fn a_member_who_keeps_their_seat_never_loses_it() {
	// Revoking everyone and re-granting would be simpler to write and wrong to run: the trust
	// score behind the seat would dip, and anything reading authority mid-handover would see
	// a sitting member as a private citizen.
	ExtBuilder::default().build().execute_with(|| {
		seat_president(1);
		assert_ok!(Welati::seat_founding_parliament(RuntimeOrigin::signed(1), vec![2, 3, 4]));
		run_to_block(System::block_number() + 2);
		assert_eq!(seat_holders(), vec![2, 3, 4]);

		// A new house: 3 stays, 2 and 4 go, 5 arrives.
		let incoming = vec![3u64, 5];
		let outgoing: Vec<u64> = vec![2, 3, 4];
		let term_end = System::block_number() + crate::mock::TermLength::get();
		assert_ok!(Welati::queue_seat_handover(&outgoing, &incoming, Some(term_end)));

		assert_eq!(
			Welati::pending_seat_revokes().to_vec(),
			vec![2, 4],
			"only the members who actually left"
		);
		assert_eq!(Welati::pending_seat_grants().to_vec(), vec![5], "only the members who arrived");
		assert!(
			pezpallet_tiki::Pezpallet::<Test>::has_tiki(&3, &pezpallet_tiki::Tiki::Parlementer),
			"the returning member is never unseated, not even for a block"
		);
		assert_eq!(
			pezpallet_tiki::TikiExpiry::<Test>::get(3, pezpallet_tiki::Tiki::Parlementer),
			Some(term_end + CYCLE),
			"but their seat runs to the new term, not the old one"
		);
	});
}

#[test]
fn a_winner_who_is_no_longer_a_citizen_does_not_stall_the_queue() {
	// A seat that cannot be given is a seat that stays empty -- and its share of the
	// parliamentary reward stays in the pot. What it must not do is stop the other two
	// hundred seats from changing hands.
	ExtBuilder::default().build().execute_with(|| {
		seat_president(1);
		// 77 was never made a citizen, so `internal_grant_role` will refuse it.
		assert_ok!(Welati::seat_founding_parliament(RuntimeOrigin::signed(1), vec![2, 77, 3]));
		run_to_block(System::block_number() + 2);

		assert_eq!(seat_holders(), vec![2, 3], "the other seats were still given");
		assert!(Welati::pending_seat_grants().is_empty(), "the queue drained");
		System::assert_has_event(RuntimeEvent::Welati(WelatiEvent::SeatCouldNotBeTaken {
			who: 77,
		}));
	});
}

#[test]
fn an_elected_house_is_replaced_by_the_clock() {
	// The ordinary path once the founding period is over: a house is replaced when its term
	// runs out. There is an emptiness arm beside it -- see
	// `an_emptied_house_does_not_wait_for_its_term`. An elected house is stood in for by its
	// term, which is what the election's arm writes.
	ExtBuilder::default().build().execute_with(|| {
		seat_president(1);
		assert_ok!(Welati::seat_founding_parliament(RuntimeOrigin::signed(1), vec![2, 3]));
		run_to_block(System::block_number() + 2);
		let term_end = System::block_number() + crate::mock::TermLength::get();
		crate::TermEnds::<Test>::insert(ElectionType::Parliamentary, term_end);
		assert!(Welati::scheduled_election(ElectionType::Parliamentary).is_none());

		// The election opens one cycle before the term ends, so the count is finished in time.
		run_to_block(term_end - CYCLE);
		assert!(
			Welati::scheduled_election(ElectionType::Parliamentary).is_some(),
			"an elected house has to hand over to the next one on schedule"
		);
	});
}

#[cfg(feature = "try-runtime")]
#[test]
#[should_panic(expected = "somebody holds a parliamentary seat that no election gave them")]
fn a_seat_nobody_was_given_is_caught() {
	// The invariant that makes the two records safe to keep apart. If a seat could appear
	// without an election behind it, the reward pallet would pay it and the house would have
	// a member nobody chose.
	ExtBuilder::default().build().execute_with(|| {
		make_citizen(9);
		assert_ok!(pezpallet_tiki::Pezpallet::<Test>::internal_grant_role(
			&9,
			pezpallet_tiki::Tiki::Parlementer
		));
		crate::mock::check_invariants();
	});
}

/// A house that lost every seat cannot vote itself back, so the scheduler has to.
///
/// Rare to the point of never -- it takes every member removed by the court or stripped of
/// citizenship inside one term -- and that is exactly why it needed an arm: there is no other
/// way out. Without it the country has no legislature until a term nobody can serve runs out.
#[test]
fn an_emptied_house_does_not_wait_for_its_term() {
	ExtBuilder::default().build().execute_with(|| {
		seat_president(1);
		assert_ok!(Welati::seat_founding_parliament(RuntimeOrigin::signed(1), vec![2, 3]));
		run_to_block(System::block_number() + 2);
		// An elected house, as far as the scheduler can tell: one with a term.
		crate::TermEnds::<Test>::insert(
			ElectionType::Parliamentary,
			System::block_number() + crate::mock::TermLength::get(),
		);
		assert!(
			Welati::scheduled_election(ElectionType::Parliamentary).is_none(),
			"a sitting house schedules nothing"
		);

		// Every seat gone, long before the term ends -- both members stripped of citizenship,
		// the one way a seat empties inside a term. This used to kill the roll directly and
		// leave both holding the seat's tiki, a state the chain cannot reach and `try_state`
		// refuses; the test only passed because nothing ran it with that check on.
		revoke_citizenship(2);
		revoke_citizenship(3);
		run_to_block(System::block_number() + 1);

		assert!(
			Welati::scheduled_election(ElectionType::Parliamentary).is_some(),
			"an empty house must open an election without waiting for the calendar"
		);
	});
}

/// A seat the court takes away takes the vote in the house with it.
///
/// The house read its own roll and nothing told it when the court revoked a seat: the member
/// kept proposing, voting, and their place in the Parliament collective (L-7, 2026-10-21).
#[test]
fn a_member_whose_seat_the_court_took_no_longer_votes() {
	ExtBuilder::default().build().execute_with(|| {
		add_parliament_member(5);
		assert!(Welati::is_parliament_member(&5));

		assert_ok!(pezpallet_tiki::Pezpallet::<Test>::revoke_tiki(
			RuntimeOrigin::root(),
			5,
			Tiki::Parlementer
		));

		assert!(!Welati::is_parliament_member(&5), "the seat is gone but the vote remained");
		assert!(
			!Welati::parliament_members().iter().any(|m| m.account == 5),
			"the roll still names a member the court removed"
		);
		assert!(!Welati::is_authorized_to_vote(
			&CollectiveDecisionType::ParliamentSimpleMajority,
			&5
		));
	});
}

/// What a revocation does in the runtime: identity-kyc burns the citizen NFT through tiki,
/// which strips every role, and tells welati. The mock wires neither, so this does both.
fn revoke_citizenship(who: u64) {
	use pezpallet_identity_kyc::types::{CitizenNftProvider, OnCitizenshipRevoked};
	assert_ok!(<crate::mock::Tiki as CitizenNftProvider<u64>>::burn_citizen_nft(&who));
	<Welati as OnCitizenshipRevoked<u64>>::on_citizenship_revoked(&who);
}

/// A revoked citizen stops voting in the house the day the citizenship goes.
///
/// The salary already stopped -- it is read from the seat's tiki, which the revocation strips --
/// but the vote is read from the house's roll, and nothing took the member off it. A non-citizen
/// went on voting in Parliament until the term ran out.
#[test]
fn a_revoked_citizen_loses_the_vote_in_the_house() {
	ExtBuilder::default().build().execute_with(|| {
		seat_president(1);
		assert_ok!(Welati::seat_founding_parliament(RuntimeOrigin::signed(1), vec![2, 3]));
		run_to_block(System::block_number() + 2);
		assert!(Welati::is_parliament_member(&2));

		revoke_citizenship(2);

		assert!(!Welati::is_parliament_member(&2));
		assert!(!Welati::is_authorized_to_vote(
			&CollectiveDecisionType::ParliamentSimpleMajority,
			&2
		));
		assert!(Welati::is_parliament_member(&3), "only the revoked member leaves");
		run_to_block(System::block_number() + 1);
	});
}

/// And a revoked judge leaves the court, which the vacancy rules then fill.
#[test]
fn a_revoked_citizen_leaves_the_court() {
	ExtBuilder::default().build().execute_with(|| {
		let mut bench = Welati::diwan_members();
		make_citizen(20);
		let _ = bench.try_push(crate::types::DiwanMember {
			account: 20,
			appointed_at: 1,
			term_ends_at: 999_999,
			appointed_by: crate::types::AppointmentAuthority::Parliament,
		});
		crate::DiwanMembers::<Test>::put(bench);
		assert!(Welati::is_diwan_member(&20));

		revoke_citizenship(20);

		assert!(!Welati::is_diwan_member(&20));
	});
}

/// A court seat vacated for silence has no other way back.
///
/// The President fills an appointed vacancy the moment one opens; the elected six have no such
/// route. Without this arm the vacancy rule in §5.4 would restore the court's ability to decide
/// -- two thirds counts over the members who sit -- while quietly leaving it smaller for the
/// rest of a seventeen-year term.
#[test]
fn an_elected_court_seat_short_opens_an_election() {
	ExtBuilder::default().build().execute_with(|| {
		seat_president(1);
		let term_end = System::block_number() + 999_999;
		crate::TermEnds::<Test>::insert(ElectionType::ConstitutionalCourt, term_end);

		let mut bench = Welati::diwan_members();
		for who in 20..20 + crate::mock::DiwanElectedSeats::get() as u64 {
			make_citizen(who);
			let _ = bench.try_push(crate::types::DiwanMember {
				account: who,
				appointed_at: 1,
				term_ends_at: term_end,
				appointed_by: crate::types::AppointmentAuthority::Parliament,
			});
		}
		crate::DiwanMembers::<Test>::put(bench.clone());
		run_to_block(System::block_number() + 1);
		assert!(
			Welati::scheduled_election(ElectionType::ConstitutionalCourt).is_none(),
			"a full elected half schedules nothing"
		);

		// One seat vacated, as a silence would.
		let mut short = bench;
		short.remove(0);
		crate::DiwanMembers::<Test>::put(short);
		run_to_block(System::block_number() + 1);

		assert!(
			Welati::scheduled_election(ElectionType::ConstitutionalCourt).is_some(),
			"an elected seat left empty must open an election"
		);
	});
}

// ===== THE COURT =====
//
// Eleven seats. Six the sitting house elects, five the President appoints. The two halves
// carry different conditions on purpose: the elected six answer to a vote and need no
// qualification beyond citizenship; the appointed five answer to nobody, so they have to be
// able to read what they rule on.

/// Give `who` a tiki that qualifies them for an appointed seat.
fn make_qualified(who: u64, tiki: pezpallet_tiki::Tiki) {
	make_citizen(who);
	assert_ok!(pezpallet_tiki::Pezpallet::<Test>::internal_grant_role(&who, tiki));
}

fn bench() -> Vec<u64> {
	Welati::diwan_members().iter().map(|m| m.account).collect()
}

#[test]
fn the_president_may_only_appoint_somebody_qualified() {
	// The whole reason the appointed half exists. A court that rules on whether an upgrade is
	// constitutional needs somebody who can read the upgrade; one that rules on a slash needs
	// somebody who can read the ledger. Citizenship alone is the elected half's bar, not this
	// one.
	ExtBuilder::default().build().execute_with(|| {
		seat_president(1);
		make_citizen(7); // a citizen and nothing more

		assert_noop!(
			Welati::appoint_diwan_member(RuntimeOrigin::signed(1), 7),
			Error::<Test>::NotQualifiedForTheCourt
		);

		make_qualified(8, pezpallet_tiki::Tiki::Bernamenivîs);
		assert_ok!(Welati::appoint_diwan_member(RuntimeOrigin::signed(1), 8));
		assert_eq!(bench(), vec![8]);
		assert!(pezpallet_tiki::Pezpallet::<Test>::has_tiki(
			&8,
			&pezpallet_tiki::Tiki::EndameDiwane
		));
	});
}

#[test]
fn the_qualifying_pool_is_wider_than_law() {
	// A bench of lawyers could not read a runtime. Each of these five competences is on the
	// court because the caseload needs it.
	ExtBuilder::default().build().execute_with(|| {
		seat_president(1);
		for (who, tiki) in [
			(10, pezpallet_tiki::Tiki::Hiquqnas),             // law
			(11, pezpallet_tiki::Tiki::PisporêEwlehiyaSîber), // the chain
			(12, pezpallet_tiki::Tiki::Aborînas),             // the economy
			(13, pezpallet_tiki::Tiki::Hilbijartinkar),       // elections
			(14, pezpallet_tiki::Tiki::Rewsenbîr),            // society
		] {
			make_qualified(who, tiki);
			assert_ok!(Welati::appoint_diwan_member(RuntimeOrigin::signed(1), who));
		}
		assert_eq!(bench().len(), 5);
	});
}

#[test]
fn the_president_cannot_take_more_than_five_seats() {
	// Six of the eleven are the house's. If the President could fill them the court would be
	// an office of the presidency.
	ExtBuilder::default().build().execute_with(|| {
		seat_president(1);
		for who in 10..=14u64 {
			make_qualified(who, pezpallet_tiki::Tiki::Hiquqnas);
			assert_ok!(Welati::appoint_diwan_member(RuntimeOrigin::signed(1), who));
		}

		make_qualified(15, pezpallet_tiki::Tiki::Hiquqnas);
		assert_noop!(
			Welati::appoint_diwan_member(RuntimeOrigin::signed(1), 15),
			Error::<Test>::AppointedCourtSeatsAreFull
		);
	});
}

#[test]
fn nobody_takes_two_seats() {
	ExtBuilder::default().build().execute_with(|| {
		seat_president(1);
		make_qualified(10, pezpallet_tiki::Tiki::Dadger);
		assert_ok!(Welati::appoint_diwan_member(RuntimeOrigin::signed(1), 10));
		assert_noop!(
			Welati::appoint_diwan_member(RuntimeOrigin::signed(1), 10),
			Error::<Test>::AlreadyOnTheCourt
		);
	});
}

#[test]
fn only_the_president_or_root_appoints_to_the_court() {
	ExtBuilder::default().build().execute_with(|| {
		seat_president(1);
		make_qualified(10, pezpallet_tiki::Tiki::Dadger);

		assert_noop!(
			Welati::appoint_diwan_member(RuntimeOrigin::signed(7), 10),
			Error::<Test>::NotAuthorizedToNominate
		);
		assert_ok!(Welati::appoint_diwan_member(RuntimeOrigin::root(), 10));
	});
}

#[test]
fn only_the_house_votes_for_the_courts_elected_seats() {
	// The one election with a restricted electorate. Those six seats belong to Parliament, so
	// Parliament casts them -- a citizen who is not a member has no vote here.
	ExtBuilder::default().build().execute_with(|| {
		seat_president(1);
		assert_ok!(Welati::seat_founding_parliament(RuntimeOrigin::signed(1), vec![2, 3]));
		run_to_block(System::block_number() + 2);

		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::ConstitutionalCourt,
			None,
			None,
		));
		let endorsers = endorsed_by(0, 4, (200..=249).collect());
		assert_ok!(Welati::register_candidate(RuntimeOrigin::signed(4), 0, None, endorsers));
		let voting_start = Welati::active_elections(0).unwrap().voting_start;
		run_to_block(voting_start);

		// 300 is a citizen but not a member of the house.
		make_citizen(300);
		assert_noop!(
			Welati::cast_vote(RuntimeOrigin::signed(300), 0, vec![4], None),
			Error::<Test>::NotAParliamentMember
		);

		// 2 holds the Parlementer tiki, so 2 may.
		assert_ok!(Welati::cast_vote(RuntimeOrigin::signed(2), 0, vec![4], None));
	});
}

#[test]
fn an_appointed_judge_does_not_stand_for_an_elected_seat() {
	// One account on the bench twice is ten people in eleven seats.
	ExtBuilder::default().build().execute_with(|| {
		seat_president(1);
		assert_ok!(Welati::seat_founding_parliament(RuntimeOrigin::signed(1), vec![2, 3]));
		run_to_block(System::block_number() + 2);
		let seat = |who: u64, by: crate::types::AppointmentAuthority<Test>| {
			crate::DiwanMembers::<Test>::mutate(|bench| {
				let _ = bench.try_push(crate::types::DiwanMember {
					account: who,
					appointed_at: 1,
					term_ends_at: 1_000_000,
					appointed_by: by,
				});
			});
		};
		make_qualified(4, pezpallet_tiki::Tiki::Dadger);
		seat(4, crate::types::AppointmentAuthority::President(1));
		seat(5, crate::types::AppointmentAuthority::Parliament);

		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::ConstitutionalCourt,
			None,
			None,
		));
		assert_noop!(
			Welati::register_candidate(
				RuntimeOrigin::signed(4),
				0,
				None,
				endorsed_by(0, 4, vec![])
			),
			Error::<Test>::AlreadyOnTheBench
		);
		// A judge the house elected stands again, and so does anybody not on the bench.
		assert_ok!(Welati::register_candidate(
			RuntimeOrigin::signed(5),
			0,
			None,
			endorsed_by(0, 5, vec![])
		));
		assert_ok!(Welati::register_candidate(
			RuntimeOrigin::signed(6),
			0,
			None,
			endorsed_by(0, 6, vec![])
		));
	});
}

#[test]
fn a_candidate_appointed_before_the_count_is_passed_over() {
	// Registration cannot see an appointment that comes after it.
	ExtBuilder::default().build().execute_with(|| {
		seat_president(1);
		assert_ok!(Welati::seat_founding_parliament(RuntimeOrigin::signed(1), vec![2, 3]));
		run_to_block(System::block_number() + 2);
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::ConstitutionalCourt,
			None,
			None,
		));
		for who in [4u64, 6] {
			assert_ok!(Welati::register_candidate(
				RuntimeOrigin::signed(who),
				0,
				None,
				endorsed_by(0, who, vec![])
			));
		}
		make_qualified(4, pezpallet_tiki::Tiki::Dadger);
		crate::DiwanMembers::<Test>::mutate(|bench| {
			let _ = bench.try_push(crate::types::DiwanMember {
				account: 4,
				appointed_at: 1,
				term_ends_at: 1_000_000,
				appointed_by: crate::types::AppointmentAuthority::President(1),
			});
		});

		let election = Welati::active_elections(0).unwrap();
		run_to_block(election.voting_start);
		for voter in [2u64, 3] {
			assert_ok!(Welati::cast_vote(RuntimeOrigin::signed(voter), 0, vec![4], None));
		}
		run_to_block(election.end_block + 1);
		assert_ok!(Welati::finalize_election(RuntimeOrigin::signed(99), 0));

		let bench = Welati::diwan_members();
		assert_eq!(bench.iter().filter(|m| m.account == 4).count(), 1, "4 sits twice");
		assert!(bench.iter().any(|m| m.account == 4
			&& matches!(m.appointed_by, crate::types::AppointmentAuthority::President(_))));
	});
}

#[cfg(feature = "try-runtime")]
#[test]
#[should_panic(expected = "the President has taken more of the court than they appoint")]
fn a_president_who_overfills_the_court_is_caught() {
	ExtBuilder::default().build().execute_with(|| {
		seat_president(1);
		let mut members = Welati::diwan_members();
		for who in 10..=16u64 {
			make_qualified(who, pezpallet_tiki::Tiki::Dadger);
			let _ = members.try_push(crate::types::DiwanMember {
				account: who,
				appointed_at: 1,
				term_ends_at: 999_999,
				appointed_by: crate::types::AppointmentAuthority::President(1),
			});
		}
		crate::DiwanMembers::<Test>::put(members);
		crate::mock::check_invariants();
	});
}

#[cfg(feature = "try-runtime")]
#[test]
#[should_panic(expected = "an appointed member of the court holds none of the qualifying tikis")]
fn an_unqualified_appointee_is_caught() {
	ExtBuilder::default().build().execute_with(|| {
		make_citizen(9);
		let mut members = Welati::diwan_members();
		let _ = members.try_push(crate::types::DiwanMember {
			account: 9,
			appointed_at: 1,
			term_ends_at: 999_999,
			appointed_by: crate::types::AppointmentAuthority::President(1),
		});
		crate::DiwanMembers::<Test>::put(members);
		crate::mock::check_invariants();
	});
}

mod a_geographic_mark {
	use super::*;
	use crate::types::Region;

	const NOTARY: u64 = 40;
	const APPLICANT: u64 = 41;

	fn a_citizen_with_a_record(who: u64, referrals: u32) {
		make_citizen(who);
		pezpallet_identity_kyc::KycStatuses::<Test>::insert(
			who,
			pezpallet_identity_kyc::types::KycLevel::Approved,
		);
		pezpallet_referral::ReferralCount::<Test>::insert(who, referrals);
	}

	fn a_notary() {
		make_citizen(NOTARY);
		assert_ok!(pezpallet_tiki::Pezpallet::<Test>::internal_grant_role(
			&NOTARY,
			pezpallet_tiki::Tiki::Noter
		));
	}

	#[test]
	fn a_record_built_out_of_other_people_is_what_buys_the_right_to_ask() {
		ExtBuilder::default().build().execute_with(|| {
			let threshold = crate::mock::GeographicMarkReferrals::get();
			a_citizen_with_a_record(APPLICANT, threshold - 1);

			// One short. The mark opens a stratum of the validator pool, so what qualifies
			// somebody to ask for it has to be something a manufactured account cannot have.
			assert_noop!(
				Welati::claim_region(RuntimeOrigin::signed(APPLICANT), Region::Bakur),
				Error::<Test>::NotEnoughReferralsForARegion
			);

			pezpallet_referral::ReferralCount::<Test>::insert(APPLICANT, threshold);
			assert_ok!(Welati::claim_region(RuntimeOrigin::signed(APPLICANT), Region::Bakur));
			// A claim is not a record.
			assert!(crate::AttestedRegion::<Test>::get(APPLICANT).is_none());
		});
	}

	#[test]
	fn only_a_notary_attests_and_only_the_claim_that_was_made() {
		ExtBuilder::default().build().execute_with(|| {
			a_citizen_with_a_record(APPLICANT, crate::mock::GeographicMarkReferrals::get());
			assert_ok!(Welati::claim_region(RuntimeOrigin::signed(APPLICANT), Region::Bakur));

			// A citizen who is not a notary cannot confirm anything.
			make_citizen(42);
			assert_noop!(
				Welati::attest_region(RuntimeOrigin::signed(42), APPLICANT, Region::Bakur),
				Error::<Test>::NotANotary
			);

			a_notary();
			// A notary who could write any region would be placing citizens rather than
			// verifying them, so the attestation has to match the claim.
			assert_noop!(
				Welati::attest_region(RuntimeOrigin::signed(NOTARY), APPLICANT, Region::Rojava),
				Error::<Test>::AttestedADifferentRegion
			);

			assert_ok!(Welati::attest_region(
				RuntimeOrigin::signed(NOTARY),
				APPLICANT,
				Region::Bakur
			));
			assert_eq!(crate::AttestedRegion::<Test>::get(APPLICANT), Some(Region::Bakur));
			assert!(crate::ClaimedRegion::<Test>::get(APPLICANT).is_none());
		});
	}

	#[test]
	fn nobody_attests_their_own_claim() {
		ExtBuilder::default().build().execute_with(|| {
			a_notary();
			pezpallet_referral::ReferralCount::<Test>::insert(
				NOTARY,
				crate::mock::GeographicMarkReferrals::get(),
			);
			pezpallet_identity_kyc::KycStatuses::<Test>::insert(
				NOTARY,
				pezpallet_identity_kyc::types::KycLevel::Approved,
			);
			assert_ok!(Welati::claim_region(RuntimeOrigin::signed(NOTARY), Region::Diaspora));
			assert_noop!(
				Welati::attest_region(RuntimeOrigin::signed(NOTARY), NOTARY, Region::Diaspora),
				Error::<Test>::CannotAttestYourOwnRegion
			);
		});
	}

	#[test]
	fn what_a_citizen_volunteered_a_citizen_can_take_back() {
		ExtBuilder::default().build().execute_with(|| {
			a_citizen_with_a_record(APPLICANT, crate::mock::GeographicMarkReferrals::get());

			// Nothing to take back yet.
			assert_noop!(
				Welati::withdraw_region(RuntimeOrigin::signed(APPLICANT)),
				Error::<Test>::NoRegionClaimed
			);

			// A claim no notary ever looked at would otherwise sit in the register for good:
			// the exposure of saying where you live, with none of the standing it buys.
			assert_ok!(Welati::claim_region(RuntimeOrigin::signed(APPLICANT), Region::Kafkasya));
			assert_ok!(Welati::withdraw_region(RuntimeOrigin::signed(APPLICANT)));
			assert!(crate::ClaimedRegion::<Test>::get(APPLICANT).is_none());

			// And an attested one, for the same reason. Nothing to game: giving it up only
			// removes the citizen from the stratum it opens.
			a_notary();
			assert_ok!(Welati::claim_region(RuntimeOrigin::signed(APPLICANT), Region::Kafkasya));
			assert_ok!(Welati::attest_region(
				RuntimeOrigin::signed(NOTARY),
				APPLICANT,
				Region::Kafkasya
			));
			assert_ok!(Welati::withdraw_region(RuntimeOrigin::signed(APPLICANT)));
			assert!(crate::AttestedRegion::<Test>::get(APPLICANT).is_none());
		});
	}

	#[test]
	fn the_court_undoes_what_a_notary_wrote_and_the_notary_cannot() {
		ExtBuilder::default().build().execute_with(|| {
			a_citizen_with_a_record(APPLICANT, crate::mock::GeographicMarkReferrals::get());
			a_notary();
			assert_ok!(Welati::claim_region(RuntimeOrigin::signed(APPLICANT), Region::Rojhilat));
			assert_ok!(Welati::attest_region(
				RuntimeOrigin::signed(NOTARY),
				APPLICANT,
				Region::Rojhilat
			));

			// Notaries are the President's appointees. If one could also cancel, the whole
			// mark would be the executive's and this stratum would answer to the same office
			// the community stratum does.
			assert_noop!(
				Welati::revoke_region(RuntimeOrigin::signed(NOTARY), APPLICANT),
				pezsp_runtime::DispatchError::BadOrigin
			);
			assert_ok!(Welati::revoke_region(RuntimeOrigin::root(), APPLICANT));
			assert!(crate::AttestedRegion::<Test>::get(APPLICANT).is_none());
		});
	}
}

mod a_candidacy_bar_that_fits_the_country {
	use super::*;

	fn roll_of(n: u32) {
		pezpallet_identity_kyc::CitizenCount::<Test>::put(n);
	}

	#[test]
	fn the_bar_is_a_share_of_the_register_not_a_number_out_of_it() {
		ExtBuilder::default().build().execute_with(|| {
			let mature = crate::mock::MatureRoll::get();
			let ceiling = crate::mock::PresidentialEndorsements::get();

			// At the mature roll nothing changes: this is the number the constitution names.
			roll_of(mature);
			assert_eq!(Welati::get_required_endorsements(&ElectionType::Presidential), ceiling);
			// And it does not keep climbing past it. A share of forty million would be a bar
			// no candidate could clear either, in the opposite direction.
			roll_of(mature * 400);
			assert_eq!(Welati::get_required_endorsements(&ElectionType::Presidential), ceiling);

			// Half the country, half the bar. Before this the same thousand were required of a
			// register of two thousand -- half the population, each needing standing that comes
			// mostly from education, which is zero on the day the chain starts.
			roll_of(mature / 2);
			assert_eq!(Welati::get_required_endorsements(&ElectionType::Presidential), ceiling / 2);
		});
	}

	#[test]
	fn a_tiny_register_still_has_a_bar() {
		ExtBuilder::default().build().execute_with(|| {
			// A share of nearly nobody is nothing, and a candidacy that costs nothing is not a
			// candidacy: the endorsement exists so that standing spends somebody else's
			// reputation as well as your own.
			roll_of(1);
			let floor = crate::mock::PresidentialEndorsements::get() / 20;
			assert_eq!(
				Welati::get_required_endorsements(&ElectionType::Presidential),
				floor.max(10)
			);
			assert!(Welati::get_required_endorsements(&ElectionType::Parliamentary) >= 10);
		});
	}
}

mod a_denominator_that_can_shrink {
	use super::*;

	// Support is ayes over the roll, and the roll only ever grew. Lost keys, deaths and people
	// who registered once and never returned stayed in it for good, so the share a question
	// needs climbed for ever while the people who could supply it did not. That ends in an
	// unpassable referendum, which is a captured state arrived at by arithmetic.

	fn a_citizen_who_has_never_voted() -> u64 {
		let who = 30u64;
		make_citizen(who);
		pezpallet_identity_kyc::KycStatuses::<Test>::insert(
			who,
			pezpallet_identity_kyc::types::KycLevel::Approved,
		);
		pezpallet_identity_kyc::CitizenSince::<Test>::insert(who, System::block_number());
		// `citizen_count()` reads a maintained counter, not the status map, so writing the
		// status directly leaves the roll at zero and `active_electorate` measures nothing.
		pezpallet_identity_kyc::CitizenCount::<Test>::mutate(|c| *c = c.saturating_add(1));
		who
	}

	#[test]
	fn silence_leaves_the_denominator_and_one_vote_returns_to_it() {
		ExtBuilder::default().build().execute_with(|| {
			let who = a_citizen_who_has_never_voted();
			let roll = Welati::active_electorate();

			// Not yet: one block short of the period, however plainly gone they look.
			System::set_block_number(
				System::block_number() + crate::mock::DormancyPeriod::get() - 1,
			);
			assert_noop!(
				Welati::mark_dormant(RuntimeOrigin::signed(OUTSIDER), who),
				Error::<Test>::CitizenIsStillTakingPart
			);

			System::set_block_number(System::block_number() + 1);
			// Permissionless: a body that could choose whose absence counts could shrink the
			// electorate before a vote it cared about.
			assert_ok!(Welati::mark_dormant(RuntimeOrigin::signed(OUTSIDER), who));
			assert_eq!(Welati::active_electorate(), roll - 1);
			assert_noop!(
				Welati::mark_dormant(RuntimeOrigin::signed(OUTSIDER), who),
				Error::<Test>::AlreadyDormant
			);

			// Still a citizen. Dormancy is a statement about a denominator, not a person.
			assert!(pezpallet_identity_kyc::Pezpallet::<Test>::is_citizen(&who));

			// And taking part puts them back in the same block, with nobody having to notice.
			Welati::note_governance_activity(&who);
			assert_eq!(Welati::active_electorate(), roll);
		});
	}

	#[test]
	fn a_new_citizen_is_not_dormant_for_never_having_voted() {
		ExtBuilder::default().build().execute_with(|| {
			// The clock runs from admission, not from zero -- otherwise everybody admitted
			// after the chain has been up for a period is dormant on arrival.
			System::set_block_number(crate::mock::DormancyPeriod::get() * 3);
			let who = a_citizen_who_has_never_voted();
			assert_noop!(
				Welati::mark_dormant(RuntimeOrigin::signed(OUTSIDER), who),
				Error::<Test>::CitizenIsStillTakingPart
			);
		});
	}

	#[test]
	fn a_struck_off_dormant_citizen_is_not_subtracted_twice() {
		ExtBuilder::default().build().execute_with(|| {
			use pezpallet_identity_kyc::types::OnCitizenshipRevoked;
			// A roll with room in it. With one citizen on the roll the arithmetic saturates at
			// zero and the double subtraction is invisible -- the first version of this test
			// passed with the hook removed for exactly that reason.
			pezpallet_identity_kyc::CitizenCount::<Test>::mutate(|c| *c = c.saturating_add(9));
			let who = a_citizen_who_has_never_voted();
			System::set_block_number(System::block_number() + crate::mock::DormancyPeriod::get());
			assert_ok!(Welati::mark_dormant(RuntimeOrigin::signed(OUTSIDER), who));
			let after_dormant = Welati::active_electorate();

			// Revocation moves the roll. Without the hook the dormancy flag survives it and the
			// electorate drifts below the truth by one, in the direction that makes questions
			// easier to carry -- and it never comes back.
			Welati::on_citizenship_revoked(&who);
			pezpallet_identity_kyc::KycStatuses::<Test>::insert(
				who,
				pezpallet_identity_kyc::types::KycLevel::Revoked,
			);
			pezpallet_identity_kyc::CitizenCount::<Test>::mutate(|c| *c = c.saturating_sub(1));

			assert_eq!(Welati::active_electorate(), after_dormant);
		});
	}
}

mod the_courts_fast_track {
	use super::*;
	use xcm::latest::prelude::*;

	#[test]
	fn the_message_descends_to_the_judicial_body_after_asking_for_free_execution() {
		ExtBuilder::default().build().execute_with(|| {
			crate::mock::clear_sent_xcm();
			let call_hash = pezsp_core::H256::repeat_byte(9);

			assert_ok!(Welati::court_whitelists_on_the_relay(RuntimeOrigin::root(), call_hash));

			let sent = crate::mock::sent_xcm();
			assert_eq!(sent.len(), 1, "the court's request never left the chain");
			let (dest, message) = sent.into_iter().next().unwrap();
			assert_eq!(dest, Location::parent(), "the whitelist lives on the relay");

			// The order is the test. The relay computes the origin from any leading
			// `DescendOrigin` *before* it decides whether the sender may skip the fee, so
			// descending first would present a plurality where a bare system teyrchain is
			// expected and the message would be refused before its origin was ever judged --
			// silently, from this chain's point of view, because nothing comes back.
			let instructions: Vec<_> = message.into_iter().collect();
			assert!(
				matches!(instructions.first(), Some(UnpaidExecution { .. })),
				"free execution must be asked for before the origin descends"
			);
			assert!(
				matches!(
					instructions.get(1),
					Some(DescendOrigin(junctions))
						if junctions.clone().into_iter().eq([Plurality {
							id: BodyId::Judicial,
							part: BodyPart::Voice,
						}])
				),
				"the message did not descend to the judicial body"
			);
			// Without the descent the relay reads this chain speaking as itself, which is the
			// origin its register-as-root converter answers -- the court would be asking for
			// the constitution rather than for the whitelist.
			assert!(
				matches!(instructions.get(2), Some(Transact { origin_kind: OriginKind::Xcm, .. })),
				"the call must travel as an Xcm origin, not a native one"
			);
		});
	}

	#[test]
	fn nobody_but_the_court_may_ask() {
		ExtBuilder::default().build().execute_with(|| {
			crate::mock::clear_sent_xcm();
			make_citizen(9);
			assert_noop!(
				Welati::court_whitelists_on_the_relay(
					RuntimeOrigin::signed(9),
					pezsp_core::H256::repeat_byte(9)
				),
				pezsp_runtime::DispatchError::BadOrigin
			);
			assert!(crate::mock::sent_xcm().is_empty());
		});
	}
}

mod a_reissued_citizenship {
	use super::*;
	use crate::mock::holder_of;
	use pezpallet_identity_kyc::types::KycLevel;

	const LOST: u64 = 20;
	const NEW: u64 = 21;

	/// A citizen with something to lose: a hash, an office, a trust score and a vouching record.
	fn a_citizen_with_standing() {
		make_citizen(LOST);
		let hash = pezsp_core::H256::repeat_byte(7);
		pezpallet_identity_kyc::KycStatuses::<Test>::insert(LOST, KycLevel::Approved);
		pezpallet_identity_kyc::IdentityHashes::<Test>::insert(LOST, hash);
		pezpallet_identity_kyc::IdentityHashToAccount::<Test>::insert(hash, LOST);
		pezpallet_identity_kyc::CitizenSince::<Test>::insert(LOST, 1);

		assert_ok!(Welati::seat_unique_tiki(&LOST, pezpallet_tiki::Tiki::Xezinedar));
		pezpallet_trust::TrustScores::<Test>::insert(LOST, 640u128);
		pezpallet_referral::ReferralCount::<Test>::insert(LOST, 12u32);
	}

	#[test]
	fn everything_follows_the_person_and_nothing_stays_behind() {
		ExtBuilder::default().build().execute_with(|| {
			a_citizen_with_standing();
			let hash = pezpallet_identity_kyc::IdentityHashes::<Test>::get(LOST).unwrap();
			let roll_before = pezpallet_identity_kyc::Pezpallet::<Test>::citizen_count();

			assert_ok!(Welati::reissue_citizenship(RuntimeOrigin::root(), LOST, NEW));

			// Arrived.
			assert!(pezpallet_identity_kyc::Pezpallet::<Test>::is_citizen(&NEW));
			assert_eq!(pezpallet_identity_kyc::IdentityHashes::<Test>::get(NEW), Some(hash));
			assert_eq!(pezpallet_trust::TrustScores::<Test>::get(NEW), 640u128);
			assert_eq!(pezpallet_referral::ReferralCount::<Test>::get(NEW), 12u32);
			assert_eq!(holder_of(pezpallet_tiki::Tiki::Xezinedar), Some(NEW));

			// And left. A copy would be a duplication of standing, which is worse than the
			// loss the reissue exists to repair.
			assert!(!pezpallet_identity_kyc::Pezpallet::<Test>::is_citizen(&LOST));
			assert!(pezpallet_identity_kyc::IdentityHashes::<Test>::get(LOST).is_none());
			assert_eq!(pezpallet_trust::TrustScores::<Test>::get(LOST), 0u128);
			assert_eq!(pezpallet_referral::ReferralCount::<Test>::get(LOST), 0u32);

			// The hash still names exactly one living account, or the same person could be
			// admitted a second time under the successor.
			assert_eq!(pezpallet_identity_kyc::IdentityHashToAccount::<Test>::get(hash), Some(NEW));
			// One person left and the same person arrived.
			assert_eq!(pezpallet_identity_kyc::Pezpallet::<Test>::citizen_count(), roll_before);
		});
	}

	#[test]
	fn a_retired_account_stays_retired_at_both_ends() {
		ExtBuilder::default().build().execute_with(|| {
			a_citizen_with_standing();
			assert_ok!(Welati::reissue_citizenship(RuntimeOrigin::root(), LOST, NEW));

			// Not reissued again...
			assert_noop!(
				Welati::reissue_citizenship(RuntimeOrigin::root(), LOST, 22),
				pezpallet_identity_kyc::Error::<Test>::AccountAlreadyRetired
			);
			// ...and not reissued *to*, which is what stops a chain of accounts being used to
			// launder standing through a series of court orders.
			pezpallet_identity_kyc::KycStatuses::<Test>::insert(23, KycLevel::Approved);
			assert_noop!(
				Welati::reissue_citizenship(RuntimeOrigin::root(), 23, LOST),
				pezpallet_identity_kyc::Error::<Test>::AccountAlreadyRetired
			);
		});
	}

	#[test]
	fn a_reissue_moves_and_never_merges() {
		ExtBuilder::default().build().execute_with(|| {
			a_citizen_with_standing();
			// The successor is already somebody. Grafting one person's record onto another's
			// is the one thing this call must never be able to do.
			pezpallet_identity_kyc::KycStatuses::<Test>::insert(NEW, KycLevel::Approved);

			assert_noop!(
				Welati::reissue_citizenship(RuntimeOrigin::root(), LOST, NEW),
				pezpallet_identity_kyc::Error::<Test>::SuccessorIsNotEmpty
			);
			assert_noop!(
				Welati::reissue_citizenship(RuntimeOrigin::root(), LOST, LOST),
				pezpallet_identity_kyc::Error::<Test>::CannotReissueToTheSameAccount
			);
		});
	}

	#[test]
	fn nobody_but_the_register_authority_may_reissue() {
		ExtBuilder::default().build().execute_with(|| {
			a_citizen_with_standing();
			// Least of all the holder of the account being moved to: the premise is that the
			// signature is gone, so a signed recovery is a theft mechanism.
			assert_noop!(
				Welati::reissue_citizenship(RuntimeOrigin::signed(NEW), LOST, NEW),
				pezsp_runtime::DispatchError::BadOrigin
			);
			assert!(!pezpallet_identity_kyc::Pezpallet::<Test>::is_citizen(&NEW));
		});
	}

	#[test]
	fn observed_stake_is_the_one_thing_left_behind() {
		ExtBuilder::default().build().execute_with(|| {
			a_citizen_with_standing();
			// The bonded funds are on another chain, held by the key that was lost. Carrying
			// this across would credit the successor with money nobody can move, and no noter
			// will ever observe a stake for an account that has none, so nothing would correct
			// it. Conduct as a noter does move -- a bad record must not be shed with a key.
			pezpallet_staking_score::StakingStartBlock::<Test>::insert(LOST, 1u64);
			pezpallet_staking_score::DisputesAgainstNoter::<Test>::insert(LOST, 3u32);

			assert_ok!(Welati::reissue_citizenship(RuntimeOrigin::root(), LOST, NEW));

			assert!(pezpallet_staking_score::StakingStartBlock::<Test>::get(NEW).is_none());
			assert_eq!(pezpallet_staking_score::DisputesAgainstNoter::<Test>::get(NEW), 3u32);
			assert_eq!(pezpallet_staking_score::DisputesAgainstNoter::<Test>::get(LOST), 0u32);
		});
	}
}

mod a_silent_court_seat {
	use super::*;

	// The court is the one body with no dismissal call, which is what makes it a court -- and
	// which is exactly why a seat that stops signing had to be given its own way out. Four
	// unreachable seats out of eleven put a two-thirds decision beyond the remaining nine for
	// the rest of a seventeen-year term, and every authority the court carries stops with it.

	fn a_seated_judge() -> u64 {
		seat_president(1);
		make_qualified(8, pezpallet_tiki::Tiki::Bernamenivîs);
		assert_ok!(Welati::appoint_diwan_member(RuntimeOrigin::signed(1), 8));
		8
	}

	#[test]
	fn a_seat_that_still_signs_cannot_be_taken() {
		ExtBuilder::default().build().execute_with(|| {
			let judge = a_seated_judge();
			let period = <Test as crate::Config>::CourtInactivityPeriod::get();

			// One block short of the period, and the seat is obviously idle. It stays.
			System::set_block_number(1 + period - 1);
			assert_noop!(
				Welati::vacate_inactive_court_seat(RuntimeOrigin::signed(99), judge),
				Error::<Test>::CourtMemberIsStillReachable
			);
			assert_eq!(bench(), vec![judge]);

			// A check-in resets the clock, so the seat survives the period it was about to fail.
			assert_ok!(Welati::court_check_in(RuntimeOrigin::signed(judge)));
			System::set_block_number(1 + period + 10);
			assert_noop!(
				Welati::vacate_inactive_court_seat(RuntimeOrigin::signed(99), judge),
				Error::<Test>::CourtMemberIsStillReachable
			);
			assert_eq!(bench(), vec![judge]);
		});
	}

	#[test]
	fn a_seat_that_has_gone_silent_is_vacated_by_anyone() {
		ExtBuilder::default().build().execute_with(|| {
			let judge = a_seated_judge();
			let period = <Test as crate::Config>::CourtInactivityPeriod::get();

			// Never checked in, so the clock runs from the appointment rather than from zero.
			System::set_block_number(1 + period);

			// Permissionless: 99 holds no office and needs none. Handing this call to the
			// president or the house would hand them a way to empty a seat.
			assert_ok!(Welati::vacate_inactive_court_seat(RuntimeOrigin::signed(99), judge));

			assert!(bench().is_empty());
			assert!(!pezpallet_tiki::Pezpallet::<Test>::has_tiki(
				&judge,
				&pezpallet_tiki::Tiki::EndameDiwane
			));
			// The mock relays nothing to a collective (`CourtRoster = ()`), so the roster
			// itself cannot be read here. What can be checked is the state the pallet is left
			// in, and try_state is what holds the bench and its tikis together.
			crate::mock::check_invariants();
		});
	}

	#[test]
	fn only_a_sitting_member_may_check_in_or_be_vacated() {
		ExtBuilder::default().build().execute_with(|| {
			let judge = a_seated_judge();
			make_citizen(9);

			assert_noop!(
				Welati::court_check_in(RuntimeOrigin::signed(9)),
				Error::<Test>::NotOnTheCourt
			);
			System::set_block_number(1 + <Test as crate::Config>::CourtInactivityPeriod::get());
			assert_noop!(
				Welati::vacate_inactive_court_seat(RuntimeOrigin::signed(99), 9),
				Error::<Test>::NotOnTheCourt
			);
			assert_eq!(bench(), vec![judge]);
		});
	}
}

mod citizen_tally {
	use super::*;
	use crate::types::CitizenTally;
	use pezframe_support::traits::VoteTally;
	use pezsp_runtime::Perbill;

	pezframe_support::parameter_types! {
		pub storage Roll: u32 = 0;
		/// The floor these cases set for themselves, so each one says what it is measuring
		/// against rather than borrowing the mock runtime's number.
		pub storage Floor: u32 = 0;
	}
	type Tally = CitizenTally<Roll, Floor>;

	fn tally(ayes: u32, nays: u32) -> Tally {
		let mut t = <Tally as VoteTally<u32, ()>>::new(());
		t.ayes = ayes;
		t.nays = nays;
		t
	}

	#[test]
	fn every_citizen_counts_once() {
		ExtBuilder::default().build().execute_with(|| {
			// Not a weight: a hundred citizens who vote aye are a hundred ayes, whatever they hold.
			let t = tally(100, 40);
			assert_eq!(VoteTally::<u32, ()>::ayes(&t, ()), 100);
			assert_eq!(
				VoteTally::<u32, ()>::approval(&t, ()),
				Perbill::from_rational(100u32, 140u32)
			);
		});
	}

	#[test]
	fn support_is_measured_against_the_whole_roll_not_the_turnout() {
		ExtBuilder::default().build().execute_with(|| {
			Roll::set(&1_000);
			let t = tally(100, 40);
			// 100 of a thousand citizens, not 100 of the 140 who bothered.
			assert_eq!(
				VoteTally::<u32, ()>::support(&t, ()),
				Perbill::from_rational(100u32, 1_000u32)
			);
			assert_eq!(
				VoteTally::<u32, ()>::approval(&t, ()),
				Perbill::from_rational(100u32, 140u32)
			);
		});
	}

	#[test]
	fn silence_is_not_consent() {
		ExtBuilder::default().build().execute_with(|| {
			Roll::set(&1_000);
			let t = tally(0, 0);
			// The failure this guards: dividing by turnout would make an unvoted proposal
			// unanimously supported.
			assert_eq!(VoteTally::<u32, ()>::support(&t, ()), Perbill::zero());
			assert_eq!(VoteTally::<u32, ()>::approval(&t, ()), Perbill::zero());
		});
	}

	#[test]
	fn an_empty_roll_gives_no_support_rather_than_dividing_by_zero() {
		ExtBuilder::default().build().execute_with(|| {
			Roll::set(&0);
			let t = tally(5, 0);
			assert_eq!(VoteTally::<u32, ()>::support(&t, ()), Perbill::zero());
		});
	}

	#[test]
	fn a_whole_roll_voting_aye_is_full_support_and_full_approval() {
		ExtBuilder::default().build().execute_with(|| {
			Roll::set(&7);
			let t = tally(7, 0);
			assert_eq!(VoteTally::<u32, ()>::support(&t, ()), Perbill::one());
			assert_eq!(VoteTally::<u32, ()>::approval(&t, ()), Perbill::one());
		});
	}

	/// Below the floor, support is a share of the floor rather than of the roll.
	///
	/// This is the whole point of it. The support curves are calibrated for a register with
	/// millions in it, and the root track settles at two per cent: on a roll of a thousand that
	/// is twenty people, and this chain's root is the only door into the relay's. With the floor
	/// at a hundred thousand the same two per cent is two thousand citizens, whatever the roll
	/// happens to be — so the requirement stops shrinking with the register.
	#[test]
	fn below_the_floor_support_is_measured_against_the_floor() {
		ExtBuilder::default().build().execute_with(|| {
			Roll::set(&1_000);
			Floor::set(&100_000);

			// Twenty ayes clears two per cent of the roll, and would have carried a root referendum.
			let t = tally(20, 0);
			assert!(
				<Tally as VoteTally<u32, ()>>::support(&t, ()) < Perbill::from_percent(2),
				"twenty citizens must not reach the root track's floor"
			);

			// Two per cent of the floor is what it takes instead.
			let t = tally(2_000, 0);
			assert_eq!(
				<Tally as VoteTally<u32, ()>>::support(&t, ()),
				Perbill::from_percent(2),
				"two per cent of the floor is the requirement while the roll is under it"
			);
		});
	}

	/// And it retires itself: once the roll passes the floor the denominator is the roll again.
	#[test]
	fn above_the_floor_the_roll_is_the_denominator_again() {
		ExtBuilder::default().build().execute_with(|| {
			Floor::set(&100_000);
			Roll::set(&40_000_000);

			let t = tally(800_000, 0);
			assert_eq!(
				<Tally as VoteTally<u32, ()>>::support(&t, ()),
				Perbill::from_percent(2),
				"at forty million welatî, two per cent is eight hundred thousand ayes"
			);
		});
	}

	/// The floor moves `support` and nothing else.
	///
	/// `approval` is the share among those who voted, and its denominator is `ayes + nays`. If
	/// the floor reached it, a question could be carried by a minority of the people who
	/// actually answered it.
	#[test]
	fn the_floor_does_not_touch_approval() {
		ExtBuilder::default().build().execute_with(|| {
			Roll::set(&1_000);
			Floor::set(&100_000);

			let t = tally(30, 10);
			assert_eq!(
				<Tally as VoteTally<u32, ()>>::approval(&t, ()),
				Perbill::from_percent(75),
				"three ayes in four stays three ayes in four whatever the support floor is"
			);
		});
	}
}

// ===== ANSWERING A STATE REFERENDUM =====
//
// The ballot box counts heads. Everything below is about that being true in the awkward
// cases: a citizen who changes their mind, one who tries to answer twice, one whose trust has
// gone to zero, and a question that is no longer open.

mod state_referendum {
	use super::*;
	use crate::{
		mock::{
			set_trust_score, MockElectorate, MockMinElectorate, MockPollState, MockPolls, TestPolls,
		},
		ReferendumVotes,
	};
	use pezframe_support::traits::{Polling, VoteTally};

	const VOTER: u64 = 7;
	const OTHER: u64 = 8;
	/// The poll the mock starts with, open and empty.
	const OPEN: u32 = 1;

	fn tally() -> crate::types::CitizenTally<MockElectorate, MockMinElectorate> {
		TestPolls::as_ongoing(OPEN).expect("poll 1 is open in the mock").0
	}

	#[test]
	fn a_citizen_answers_once_and_the_count_moves_by_one() {
		ExtBuilder::default().build().execute_with(|| {
			assert_ok!(Welati::answer_referendum(RuntimeOrigin::signed(VOTER), OPEN, true));

			let t = tally();
			assert_eq!(t.ayes, 1);
			assert_eq!(t.nays, 0);
			assert_eq!(ReferendumVotes::<Test>::get(OPEN, VOTER), Some(true));
		});
	}

	#[test]
	fn two_citizens_are_two_voices_not_two_stakes() {
		ExtBuilder::default().build().execute_with(|| {
			assert_ok!(Welati::answer_referendum(RuntimeOrigin::signed(VOTER), OPEN, true));
			assert_ok!(Welati::answer_referendum(RuntimeOrigin::signed(OTHER), OPEN, true));

			assert_eq!(tally().ayes, 2);
		});
	}

	#[test]
	fn changing_sides_moves_the_count_by_one_not_two() {
		ExtBuilder::default().build().execute_with(|| {
			assert_ok!(Welati::answer_referendum(RuntimeOrigin::signed(VOTER), OPEN, true));
			assert_ok!(Welati::answer_referendum(RuntimeOrigin::signed(VOTER), OPEN, false));

			// The earlier aye has to come back out, or one citizen stands on both sides.
			let t = tally();
			assert_eq!(t.ayes, 0);
			assert_eq!(t.nays, 1);
			assert_eq!(ReferendumVotes::<Test>::get(OPEN, VOTER), Some(false));
		});
	}

	#[test]
	fn the_same_answer_twice_is_refused() {
		ExtBuilder::default().build().execute_with(|| {
			assert_ok!(Welati::answer_referendum(RuntimeOrigin::signed(VOTER), OPEN, true));
			assert_noop!(
				Welati::answer_referendum(RuntimeOrigin::signed(VOTER), OPEN, true),
				Error::<Test>::AlreadyAnsweredThatWay
			);
			assert_eq!(tally().ayes, 1);
		});
	}

	#[test]
	fn trust_of_zero_does_not_vote() {
		ExtBuilder::default().build().execute_with(|| {
			set_trust_score(0);
			assert_noop!(
				Welati::answer_referendum(RuntimeOrigin::signed(VOTER), OPEN, true),
				Error::<Test>::NoTrustToVote
			);
			set_trust_score(1000);
		});
	}

	#[test]
	fn a_question_that_is_not_open_takes_no_answer() {
		ExtBuilder::default().build().execute_with(|| {
			assert_noop!(
				Welati::answer_referendum(RuntimeOrigin::signed(VOTER), 99, true),
				Error::<Test>::ReferendumNotOngoing
			);
		});
	}

	#[test]
	fn answers_are_kept_until_the_question_is_settled_and_then_anyone_may_discard_them() {
		ExtBuilder::default().build().execute_with(|| {
			assert_ok!(Welati::answer_referendum(RuntimeOrigin::signed(VOTER), OPEN, true));
			assert_ok!(Welati::answer_referendum(RuntimeOrigin::signed(OTHER), OPEN, false));

			// While it is open the record stands: it is what stops a second vote.
			assert_noop!(
				Welati::clear_referendum_answers(RuntimeOrigin::signed(VOTER), OPEN, 10),
				Error::<Test>::ReferendumStillOngoing
			);

			let mut polls = MockPolls::get();
			polls.insert(OPEN, MockPollState::Completed(1, true));
			MockPolls::set(polls);

			assert_ok!(Welati::clear_referendum_answers(RuntimeOrigin::signed(VOTER), OPEN, 10));
			assert_eq!(ReferendumVotes::<Test>::get(OPEN, VOTER), None);
			assert_eq!(ReferendumVotes::<Test>::get(OPEN, OTHER), None);
		});
	}

	#[test]
	fn support_is_measured_against_the_whole_roll_not_against_who_turned_up() {
		ExtBuilder::default().build().execute_with(|| {
			assert_ok!(Welati::answer_referendum(RuntimeOrigin::signed(VOTER), OPEN, true));

			let t = tally();
			// One aye out of a hundred citizens is one percent of the register, however
			// lopsided the turnout was.
			assert_eq!(t.support(0u16), pezsp_runtime::Perbill::from_rational(1u32, 100u32));
			// ..and unanimous among those who came, which is a different question.
			assert_eq!(t.approval(0u16), pezsp_runtime::Perbill::from_percent(100));
		});
	}
}

// ===== CITIZENS' INITIATIVE =====
//
// No state lets one person put a question to the whole country alone. What a citizen may do
// alone is ask; the register decides whether the asking becomes a question. These are about
// where that line sits: the threshold moving with the roll, one signature per person, the
// window running out, and the deposit going somewhere rather than nowhere.

mod initiative {
	use super::*;
	use crate::{
		mock::{launched, set_citizen_count, set_trust_score, Balances},
		InitiativeBacking, Initiatives,
	};
	use pezframe_support::traits::Currency;

	const PROPOSER: u64 = 11;
	const SIGNER: u64 = 12;
	const TREASURY: u64 = 999;
	const DEPOSIT: u128 = 10;

	fn hash() -> pezsp_core::H256 {
		pezsp_core::H256::repeat_byte(9)
	}

	fn open() -> u32 {
		let _ = Balances::deposit_creating(&PROPOSER, 1_000);
		assert_ok!(Welati::open_initiative(RuntimeOrigin::signed(PROPOSER), 0, hash(), 42));
		0
	}

	#[test]
	fn opening_takes_a_deposit_and_counts_the_proposer_as_the_first_signature() {
		ExtBuilder::default().build().execute_with(|| {
			let id = open();

			let init = Initiatives::<Test>::get(id).expect("opened");
			assert_eq!(init.proposer, PROPOSER);
			assert_eq!(init.backing, 1, "asking is backing");
			assert_eq!(Balances::reserved_balance(PROPOSER), DEPOSIT);
			assert!(InitiativeBacking::<Test>::contains_key(id, PROPOSER));
		});
	}

	#[test]
	fn the_threshold_is_a_share_of_the_roll_not_a_fixed_count() {
		ExtBuilder::default().build().execute_with(|| {
			// One percent of the mock register.
			set_citizen_count(1_000);
			assert_eq!(Welati::initiative_threshold(), 10);

			set_citizen_count(100_000);
			assert_eq!(Welati::initiative_threshold(), 1_000);

			// An empty register must not let a proposal through unasked.
			set_citizen_count(0);
			assert_eq!(Welati::initiative_threshold(), 1);

			set_citizen_count(110);
		});
	}

	#[test]
	fn one_signature_per_citizen() {
		ExtBuilder::default().build().execute_with(|| {
			let id = open();
			assert_ok!(Welati::back_initiative(RuntimeOrigin::signed(SIGNER), id));
			assert_noop!(
				Welati::back_initiative(RuntimeOrigin::signed(SIGNER), id),
				Error::<Test>::AlreadyBacked
			);
			assert_eq!(Initiatives::<Test>::get(id).unwrap().backing, 2);
		});
	}

	#[test]
	fn trust_of_zero_neither_opens_nor_signs() {
		ExtBuilder::default().build().execute_with(|| {
			let id = open();
			set_trust_score(0);
			assert_noop!(
				Welati::back_initiative(RuntimeOrigin::signed(SIGNER), id),
				Error::<Test>::NoTrustToVote
			);
			assert_noop!(
				Welati::open_initiative(RuntimeOrigin::signed(SIGNER), 0, hash(), 42),
				Error::<Test>::NoTrustToVote
			);
			set_trust_score(1000);
		});
	}

	#[test]
	fn backing_stops_when_the_window_closes() {
		ExtBuilder::default().build().execute_with(|| {
			let id = open();
			System::set_block_number(System::block_number() + 101);
			assert_noop!(
				Welati::back_initiative(RuntimeOrigin::signed(SIGNER), id),
				Error::<Test>::InitiativeClosed
			);
		});
	}

	#[test]
	fn enough_backing_reaches_the_ballot_and_returns_the_deposit() {
		ExtBuilder::default().build().execute_with(|| {
			// Two signatures clear one percent of a register of a hundred and ten.
			let id = open();
			assert_ok!(Welati::back_initiative(RuntimeOrigin::signed(SIGNER), id));

			assert_ok!(Welati::launch_initiative(RuntimeOrigin::signed(SIGNER), id));

			assert_eq!(launched(), vec![(PROPOSER, 0u16, hash(), 42u32)]);
			assert_eq!(Balances::reserved_balance(PROPOSER), 0, "it did what it was taken for");
			assert!(Initiatives::<Test>::get(id).is_none());

			// The backers stay until somebody clears them, in bounded and paid-for steps.
			// Clearing them inside the launch was every backer at a fixed weight.
			assert!(InitiativeBacking::<Test>::contains_key(id, PROPOSER));
			assert_ok!(Welati::clear_initiative_backing(RuntimeOrigin::signed(SIGNER), id, 10));
			assert!(!InitiativeBacking::<Test>::contains_key(id, PROPOSER));
		});
	}

	/// An open initiative's backing is not cleared: it is what stops a second signature.
	#[test]
	fn an_open_initiatives_backing_cannot_be_cleared() {
		ExtBuilder::default().build().execute_with(|| {
			let id = open();
			assert_noop!(
				Welati::clear_initiative_backing(RuntimeOrigin::signed(SIGNER), id, 10),
				Error::<Test>::InitiativeStillOpen
			);
		});
	}

	/// Clearing is bounded per call and charged for what it is asked to clear.
	///
	/// It used to take any limit at a fixed weight, so one fee could ask for a deletion larger
	/// than a block can prove (L-7, 2026-10-21).
	#[test]
	fn clearing_is_bounded_and_charged_for_what_it_clears() {
		use pezframe_support::dispatch::GetDispatchInfo;
		let mut ext = ExtBuilder::default().build();
		ext.execute_with(|| {
			let small = crate::Call::<Test>::clear_referendum_answers { poll: 9, limit: 1 }
				.get_dispatch_info()
				.call_weight;
			let huge = crate::Call::<Test>::clear_referendum_answers { poll: 9, limit: u32::MAX }
				.get_dispatch_info()
				.call_weight;
			assert!(huge.all_gt(small), "asking to clear more did not cost more");
			assert_eq!(huge, Welati::clearing_weight(crate::MAX_CLEARED_PER_CALL));

			// A finished question with more answers than one call may clear.
			let mut polls = crate::mock::MockPolls::get();
			polls.insert(9, crate::mock::MockPollState::Completed(1, true));
			crate::mock::MockPolls::set(polls);
			for who in 0..(crate::MAX_CLEARED_PER_CALL as u64 + 5) {
				crate::ReferendumVotes::<Test>::insert(9, 10_000 + who, true);
			}
		});
		// Into the backend: `clear_prefix` counts its limit against stored keys, and removes
		// keys that exist only in the overlay without counting them -- a chain's answers were
		// written in earlier blocks, so this is the case that matters.
		ext.commit_all().expect("the answers commit");
		ext.execute_with(|| {
			assert_ok!(Welati::clear_referendum_answers(
				RuntimeOrigin::signed(SIGNER),
				9,
				u32::MAX
			));
			assert_eq!(
				crate::ReferendumVotes::<Test>::iter_prefix(9).count(),
				5,
				"one call cleared past its bound"
			);
		});
	}

	#[test]
	fn too_little_backing_reaches_nothing() {
		ExtBuilder::default().build().execute_with(|| {
			set_citizen_count(100_000); // threshold 1000, and only the proposer has asked
			let id = open();
			assert_noop!(
				Welati::launch_initiative(RuntimeOrigin::signed(SIGNER), id),
				Error::<Test>::NotEnoughBacking
			);
			assert!(launched().is_empty());
			set_citizen_count(110);
		});
	}

	#[test]
	fn a_lapsed_deposit_goes_to_the_treasury_rather_than_nowhere() {
		ExtBuilder::default().build().execute_with(|| {
			set_citizen_count(100_000);
			let id = open();
			let before = Balances::free_balance(TREASURY);

			// Still inside the window, so there is nothing to settle yet.
			assert_noop!(
				Welati::close_lapsed_initiative(RuntimeOrigin::signed(SIGNER), id),
				Error::<Test>::InitiativeStillOpen
			);

			System::set_block_number(System::block_number() + 101);
			assert_ok!(Welati::close_lapsed_initiative(RuntimeOrigin::signed(SIGNER), id));

			assert_eq!(Balances::reserved_balance(PROPOSER), 0);
			// A forfeit deposit moves, it does not vanish: destroying HEZ would pay it out to
			// every other holder rather than to the state.
			assert_eq!(Balances::free_balance(TREASURY), before + DEPOSIT);
			assert!(Initiatives::<Test>::get(id).is_none());
			set_citizen_count(110);
		});
	}
}

mod initiative_cooldown {
	use super::*;
	use crate::mock::{set_citizen_count, Balances};
	use pezframe_support::traits::Currency;

	const PROPOSER: u64 = 21;

	fn hash() -> pezsp_core::H256 {
		pezsp_core::H256::repeat_byte(8)
	}

	#[test]
	fn a_lapsed_proposer_waits_before_asking_again() {
		ExtBuilder::default().build().execute_with(|| {
			set_citizen_count(100_000); // threshold far above one signature
			let _ = Balances::deposit_creating(&PROPOSER, 1_000);

			assert_ok!(Welati::open_initiative(RuntimeOrigin::signed(PROPOSER), 0, hash(), 42));
			System::set_block_number(System::block_number() + 101);
			assert_ok!(Welati::close_lapsed_initiative(RuntimeOrigin::signed(PROPOSER), 0));

			// Re-asking the next block would make the window settle nothing.
			assert_noop!(
				Welati::open_initiative(RuntimeOrigin::signed(PROPOSER), 0, hash(), 42),
				Error::<Test>::InitiativeCooldown
			);

			System::set_block_number(System::block_number() + 51);
			assert_ok!(Welati::open_initiative(RuntimeOrigin::signed(PROPOSER), 0, hash(), 42));

			set_citizen_count(110);
		});
	}
}

// ===== STORED ENUM INDEX TESTS =====
//
// A variant's index is what the chain wrote into storage. Move it and the old bytes decode as
// a different variant -- no error, no crash, a different answer. `VoteChoice` is the one that
// shows what that means: shift it and a recorded Aye reads back as Nay.
//
// The check reads `scale_info` rather than encoding values, so it also fails when a variant is
// added without a number, and it names the variant that moved.

use scale_info::{TypeDef, TypeInfo};

fn pinned<T: TypeInfo + 'static>(name: &str, expected: &[(&str, u8)]) {
	let info = <T as TypeInfo>::type_info();
	let TypeDef::Variant(v) = &info.type_def else { panic!("{name} is not an enum") };
	let got: Vec<(String, u8)> = v.variants.iter().map(|x| (x.name.to_string(), x.index)).collect();
	assert_eq!(
		got.len(),
		expected.len(),
		"{name}: the chain has {} variants, this list pins {} -- a new variant needs a \
		 number of its own and a line here",
		got.len(),
		expected.len()
	);
	for (i, (want_name, want_index)) in expected.iter().enumerate() {
		let (have_name, have_index) = &got[i];
		assert_eq!(
			(have_name.as_str(), *have_index),
			(*want_name, *want_index),
			"{name}: variant {i} is now {have_name}={have_index}, was {want_name}={want_index}"
		);
	}
}

#[test]
fn appointmentauthority_indices_are_pinned() {
	pinned::<AppointmentAuthority<crate::mock::Test>>(
		"AppointmentAuthority",
		&[("Parliament", 0u8), ("President", 1u8)],
	);
}

#[test]
fn appointmentstatus_indices_are_pinned() {
	pinned::<AppointmentStatus>(
		"AppointmentStatus",
		&[
			("WaitingNomination", 0u8),
			("WaitingPresidentialApproval", 1u8),
			("WaitingParliamentaryApproval", 2u8),
			("Approved", 3u8),
			("Rejected", 4u8),
			("Expired", 5u8),
		],
	);
}

#[test]
fn collectivedecisiontype_indices_are_pinned() {
	pinned::<CollectiveDecisionType>(
		"CollectiveDecisionType",
		&[
			("ParliamentSimpleMajority", 0u8),
			("ParliamentSuperMajority", 1u8),
			("ParliamentAbsoluteMajority", 2u8),
			("HybridDecision", 3u8),
			("ExecutiveDecision", 4u8),
			("VetoOverride", 5u8),
		],
	);
}

#[test]
fn committeetype_indices_are_pinned() {
	pinned::<CommitteeType>(
		"CommitteeType",
		&[
			("Budget", 0u8),
			("ForeignAffairs", 1u8),
			("Justice", 2u8),
			("Technology", 3u8),
			("Education", 4u8),
			("Health", 5u8),
			("Constitutional", 6u8),
		],
	);
}

#[test]
fn electionstatus_indices_are_pinned() {
	pinned::<ElectionStatus>(
		"ElectionStatus",
		&[
			("CandidacyPeriod", 0u8),
			("CampaignPeriod", 1u8),
			("VotingPeriod", 2u8),
			("Completed", 3u8),
			("Cancelled", 4u8),
			("FailedForTurnout", 5u8),
		],
	);
}

#[test]
fn nominationstatus_indices_are_pinned() {
	pinned::<NominationStatus>(
		"NominationStatus",
		&[
			("Pending", 0u8),
			("Approved", 1u8),
			("Rejected", 2u8),
			("Cancelled", 3u8),
			("Expired", 4u8),
		],
	);
}

#[test]
fn proposalpriority_indices_are_pinned() {
	pinned::<ProposalPriority>(
		"ProposalPriority",
		&[("Low", 0u8), ("Normal", 1u8), ("High", 2u8), ("Urgent", 3u8), ("Critical", 4u8)],
	);
}

#[test]
fn proposalstatus_indices_are_pinned() {
	pinned::<ProposalStatus>(
		"ProposalStatus",
		&[
			("Draft", 0u8),
			("Active", 1u8),
			("Approved", 2u8),
			("Rejected", 3u8),
			("Cancelled", 4u8),
			("Expired", 5u8),
			("Vetoed", 6u8),
			("UnderConstitutionalReview", 7u8),
		],
	);
}

#[test]
fn votechoice_indices_are_pinned() {
	pinned::<VoteChoice>("VoteChoice", &[("Aye", 0u8), ("Nay", 1u8), ("Abstain", 2u8)]);
}

#[test]
fn votetype_indices_are_pinned() {
	pinned::<VoteType>("VoteType", &[("Citizen", 0u8), ("Weighted", 1u8), ("Delegated", 2u8)]);
}

// ===== TERM EXPIRY =====

/// A President whose term has run out is not the President any more.
///
/// `tiki` keeps the term next to the office and offers `current_holder`, which reads the map
/// and then checks the expiry. Every authority check in this pallet read the raw map instead,
/// which is the exact case a term exists to prevent: nobody has to remove a lapsed holder for
/// them to keep the office, and `tiki`'s own comment says as much above `current_holder`.
///
/// The powers below are the ones that answer to the seat, so each has to stop answering:
/// appointing and dismissing a Prime Minister, seating a Diwan member, nominating and
/// approving an official, and proposing an executive decision.
#[test]
fn an_expired_president_holds_no_authority() {
	ExtBuilder::default().build().execute_with(|| {
		let president = 1u64;
		let nominee = 2u64;
		seat_president(president);
		make_citizen(nominee);

		// Give the seat a term, the way an election does.
		let ends_at = System::block_number() + 10;
		pezpallet_tiki::TikiExpiry::<Test>::insert(president, pezpallet_tiki::Tiki::Serok, ends_at);

		assert!(Welati::is_serok(&president), "still in office before the term ends");
		assert_ok!(Welati::ensure_serok(RuntimeOrigin::signed(president)));

		run_to_block(ends_at + 1);

		assert!(!Welati::is_serok(&president), "the term ran out and nobody removed them");
		assert_noop!(
			Welati::ensure_serok(RuntimeOrigin::signed(president)),
			pezsp_runtime::DispatchError::BadOrigin
		);
		// These two go through `ensure_root_or_serok`, which answers with its own reason
		// rather than a bare bad origin. Pinned as they are rather than smoothed over: what
		// matters is that the seat no longer opens them.
		assert_noop!(
			Welati::appoint_prime_minister(RuntimeOrigin::signed(president), nominee),
			Error::<Test>::NotAuthorizedToNominate
		);
		assert_noop!(
			Welati::appoint_diwan_member(RuntimeOrigin::signed(president), nominee),
			Error::<Test>::NotAuthorizedToNominate
		);
	});
}

// ===== THE AIRDROP POT =====
//
// Forty million HEZ sits in a keyless treasury instance on the Asset Hub and this chain is the
// only thing that can spend it. What follows holds the shape of that authority: who may
// propose, who must sign, when a third signature is required, and that the wait above the
// ceiling is real rather than decorative.
//
// The recipients are usually exchanges, whose customers cannot be enumerated on chain -- which
// is why the mechanism is discretionary at all. What replaces a rule is the signature count.

const PM: u64 = 7;
const TREASURER: u64 = 8;
const OUTSIDER: u64 = 9;
const EXCHANGE: u64 = 77;

fn seat_the_three_offices() {
	pezpallet_tiki::TikiHolder::<Test>::insert(Tiki::Serok, SEROK);
	pezpallet_tiki::TikiHolder::<Test>::insert(Tiki::SerokWeziran, PM);
	pezpallet_tiki::TikiHolder::<Test>::insert(Tiki::Xezinedar, TREASURER);
}

/// Only the Prime Minister proposes.
#[test]
fn an_airdrop_is_proposed_by_the_prime_minister_alone() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_three_offices();
		for who in [SEROK, TREASURER, OUTSIDER] {
			assert_noop!(
				Welati::propose_airdrop(RuntimeOrigin::signed(who), EXCHANGE, 100, b"x".to_vec()),
				Error::<Test>::NotThePrimeMinister
			);
		}
		assert_ok!(Welati::propose_airdrop(
			RuntimeOrigin::signed(PM),
			EXCHANGE,
			100,
			b"listing".to_vec()
		));
		assert!(AirdropProposals::<Test>::get(0).is_some());
	});
}

/// A proposal alone moves nothing, and the President's signature is what completes a small one.
#[test]
fn a_small_airdrop_needs_the_president_and_nobody_else() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_three_offices();
		assert_ok!(Welati::propose_airdrop(
			RuntimeOrigin::signed(PM),
			EXCHANGE,
			100,
			b"listing".to_vec()
		));

		// Proposed is not approved.
		assert_noop!(
			Welati::pay_airdrop(RuntimeOrigin::signed(OUTSIDER), 0),
			Error::<Test>::AirdropNotApproved
		);

		assert_ok!(Welati::approve_airdrop(RuntimeOrigin::signed(SEROK), 0));
		let p = AirdropProposals::<Test>::get(0).unwrap();
		assert!(p.approved_by_president);
		// Below the ceiling there is no wait: payable in the block it was approved.
		assert_eq!(p.payable_from, System::block_number());
	});
}

/// Above the ceiling the President is not enough.
#[test]
fn a_large_airdrop_needs_the_treasurer_too() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_three_offices();
		let large = AirdropCeiling::get() + 1;
		assert_ok!(Welati::propose_airdrop(
			RuntimeOrigin::signed(PM),
			EXCHANGE,
			large,
			b"big".to_vec()
		));
		assert_ok!(Welati::approve_airdrop(RuntimeOrigin::signed(SEROK), 0));

		// One signature short, and the shortfall is what stops it -- not the delay.
		assert_noop!(
			Welati::pay_airdrop(RuntimeOrigin::signed(OUTSIDER), 0),
			Error::<Test>::AirdropNotApproved
		);

		assert_ok!(Welati::approve_airdrop(RuntimeOrigin::signed(TREASURER), 0));
		let p = AirdropProposals::<Test>::get(0).unwrap();
		assert!(p.approved_by_president && p.approved_by_treasurer);
	});
}

/// The ceiling bounds one payment; the window bounds a run of them.
///
/// Before this the pot had no memory: two signatures could move the ceiling, and then move it
/// again, forty times over. The office that would have noticed is the office being skipped.
#[test]
fn the_window_pulls_in_the_treasurer_once_recent_spending_adds_up() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_three_offices();
		let each = AirdropCeiling::get(); // at the single-payment limit, never over it

		// Two payments at the limit: each is small on its own and together they are still
		// inside the window.
		for id in 0..2u32 {
			assert_ok!(Welati::propose_airdrop(
				RuntimeOrigin::signed(PM),
				EXCHANGE,
				each,
				b"listing".to_vec()
			));
			assert_ok!(Welati::approve_airdrop(RuntimeOrigin::signed(SEROK), id));
			assert_ok!(Welati::pay_airdrop(RuntimeOrigin::signed(OUTSIDER), id));
		}
		assert_eq!(Welati::airdrop_spent_recently(), each * 2);

		// The third is identical to the first two and is no longer the same decision.
		assert_ok!(Welati::propose_airdrop(
			RuntimeOrigin::signed(PM),
			EXCHANGE,
			each,
			b"listing".to_vec()
		));
		assert_ok!(Welati::approve_airdrop(RuntimeOrigin::signed(SEROK), 2));
		assert_noop!(
			Welati::pay_airdrop(RuntimeOrigin::signed(OUTSIDER), 2),
			Error::<Test>::AirdropNotApproved
		);

		// And the Treasurer's signature brings the wait with it, measured from the signature.
		assert_ok!(Welati::approve_airdrop(RuntimeOrigin::signed(TREASURER), 2));
		let p = AirdropProposals::<Test>::get(2).unwrap();
		assert_eq!(p.payable_from, System::block_number() + LargeAirdropDelay::get());
	});
}

/// The window drains rather than resetting, and that is the whole point of it.
///
/// A window that resets on a boundary is worth twice its ceiling to anybody who reads the
/// clock: pay the maximum at the end of one period and again at the start of the next. There
/// is no boundary here to wait for -- the level falls continuously, so half a window returns
/// half the room.
#[test]
fn the_window_drains_continuously_and_has_no_boundary_to_wait_for() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_three_offices();
		let each = AirdropCeiling::get();

		assert_ok!(Welati::propose_airdrop(
			RuntimeOrigin::signed(PM),
			EXCHANGE,
			each,
			b"listing".to_vec()
		));
		assert_ok!(Welati::approve_airdrop(RuntimeOrigin::signed(SEROK), 0));
		assert_ok!(Welati::pay_airdrop(RuntimeOrigin::signed(OUTSIDER), 0));
		assert_eq!(Welati::airdrop_spent_recently(), each);

		// Half a window later, half of it is forgotten.
		System::set_block_number(System::block_number() + crate::mock::AirdropWindow::get() / 2);
		assert_eq!(Welati::airdrop_spent_recently(), each / 2);

		// A whole window later, nothing is remembered and the pot is unencumbered again.
		System::set_block_number(System::block_number() + crate::mock::AirdropWindow::get());
		assert_eq!(Welati::airdrop_spent_recently(), 0);
		assert!(!Welati::airdrop_needs_the_treasurer(each));
	});
}

/// The wait above the ceiling is real, and it starts at the last signature.
///
/// If it started at the proposal, a proposal left sitting for a week would be payable the
/// moment it was signed -- and the week in which anyone could have objected would have passed
/// before there was anything to object to.
#[test]
fn a_large_airdrop_waits_and_the_wait_starts_at_the_last_signature() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_three_offices();
		let large = AirdropCeiling::get() + 1;
		assert_ok!(Welati::propose_airdrop(
			RuntimeOrigin::signed(PM),
			EXCHANGE,
			large,
			b"big".to_vec()
		));

		// A week passes with the proposal sitting unsigned.
		System::set_block_number(System::block_number() + LargeAirdropDelay::get() * 2);
		assert_ok!(Welati::approve_airdrop(RuntimeOrigin::signed(SEROK), 0));
		let signed_at = System::block_number();
		assert_ok!(Welati::approve_airdrop(RuntimeOrigin::signed(TREASURER), 0));

		let p = AirdropProposals::<Test>::get(0).unwrap();
		assert_eq!(
			p.payable_from,
			signed_at + LargeAirdropDelay::get(),
			"the wait must start when the last signature lands, not when the proposal was made"
		);
		assert_noop!(
			Welati::pay_airdrop(RuntimeOrigin::signed(OUTSIDER), 0),
			Error::<Test>::AirdropNotYetPayable
		);

		System::set_block_number(p.payable_from);
		assert_ok!(Welati::pay_airdrop(RuntimeOrigin::signed(OUTSIDER), 0));
		assert!(AirdropProposals::<Test>::get(0).is_none(), "a paid proposal is gone");
	});
}

/// The same office cannot sign twice to make up the numbers.
#[test]
fn one_office_cannot_supply_two_signatures() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_three_offices();
		let large = AirdropCeiling::get() + 1;
		assert_ok!(Welati::propose_airdrop(
			RuntimeOrigin::signed(PM),
			EXCHANGE,
			large,
			b"big".to_vec()
		));
		assert_ok!(Welati::approve_airdrop(RuntimeOrigin::signed(SEROK), 0));
		assert_noop!(
			Welati::approve_airdrop(RuntimeOrigin::signed(SEROK), 0),
			Error::<Test>::AlreadyApproved
		);
		// And someone holding no office at all supplies none.
		assert_noop!(
			Welati::approve_airdrop(RuntimeOrigin::signed(OUTSIDER), 0),
			Error::<Test>::NotThePresident
		);
	});
}

/// A paid proposal cannot be paid again.
#[test]
fn an_airdrop_cannot_be_paid_twice() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_three_offices();
		assert_ok!(Welati::propose_airdrop(
			RuntimeOrigin::signed(PM),
			EXCHANGE,
			100,
			b"listing".to_vec()
		));
		assert_ok!(Welati::approve_airdrop(RuntimeOrigin::signed(SEROK), 0));
		assert_ok!(Welati::pay_airdrop(RuntimeOrigin::signed(OUTSIDER), 0));
		assert_noop!(
			Welati::pay_airdrop(RuntimeOrigin::signed(OUTSIDER), 0),
			Error::<Test>::AirdropNotFound
		);
	});
}

/// The proposer may withdraw, and the President may refuse.
#[test]
fn a_proposal_can_be_withdrawn_or_refused() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_three_offices();
		for canceller in [PM, SEROK] {
			assert_ok!(Welati::propose_airdrop(
				RuntimeOrigin::signed(PM),
				EXCHANGE,
				100,
				b"x".to_vec()
			));
			let id = NextAirdropId::<Test>::get() - 1;
			assert_noop!(
				Welati::cancel_airdrop(RuntimeOrigin::signed(OUTSIDER), id),
				Error::<Test>::NotThePresident
			);
			assert_ok!(Welati::cancel_airdrop(RuntimeOrigin::signed(canceller), id));
			assert!(AirdropProposals::<Test>::get(id).is_none());
		}
	});
}

/// Ids are never reused, so an id in a log always names the same proposal.
#[test]
fn airdrop_ids_are_not_reused() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_three_offices();
		for _ in 0..3 {
			assert_ok!(Welati::propose_airdrop(
				RuntimeOrigin::signed(PM),
				EXCHANGE,
				100,
				b"x".to_vec()
			));
		}
		assert_ok!(Welati::cancel_airdrop(RuntimeOrigin::signed(PM), 1));
		assert_ok!(Welati::propose_airdrop(
			RuntimeOrigin::signed(PM),
			EXCHANGE,
			100,
			b"x".to_vec()
		));
		assert_eq!(NextAirdropId::<Test>::get(), 4, "a cancelled id is not handed out again");
		assert!(AirdropProposals::<Test>::get(1).is_none());
		assert!(AirdropProposals::<Test>::get(3).is_some());
	});
}

// ============================================================================
// PRESALE
// ============================================================================

const MINISTER: u64 = 11;
const BUYER: u64 = 78;

fn seat_the_finance_minister() {
	pezpallet_tiki::TikiHolder::<Test>::insert(Tiki::WezireDarayiye, MINISTER);
}

/// Carry a vote the way the house would: seat as many members as the threshold needs and record
/// an aye from each.
///
/// The ballots are written directly and `finalize_proposal` is then called for real, so what is
/// short-circuited is the casting and not the counting: the recount over sitting members, the
/// threshold, the status transition and the permissionless finalize are all the pallet's own.
/// Setting the status directly instead would test nothing -- `execute_presale` reads the status,
/// so a test that wrote it would be asserting its own arrangement. Writing the tally field would
/// no longer carry anything either: since GOV-2 only sitting members' ballots are counted.
fn carry_the_vote(vote_id: u32) {
	let threshold = ActiveProposals::<Test>::get(vote_id).expect("the vote exists").threshold;
	for m in 0..u64::from(threshold) {
		let who = 50_000 + m;
		add_parliament_member(who);
		crate::CollectiveVotes::<Test>::insert(
			vote_id,
			who,
			crate::types::CollectiveVote {
				voter: who,
				proposal_id: vote_id,
				vote: VoteChoice::Aye,
				voted_at: System::block_number(),
				rationale: None,
			},
		);
	}
	assert_ok!(Welati::finalize_proposal(RuntimeOrigin::signed(OUTSIDER), vote_id));
}

/// Only the Finance Minister opens a release.
#[test]
fn a_presale_is_proposed_by_the_finance_minister_alone() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_three_offices();
		seat_the_finance_minister();
		// The President, the Prime Minister and the Treasurer are all refused here. The
		// Treasurer especially: that office is the one this was nearly bound to.
		for who in [SEROK, PM, TREASURER, OUTSIDER] {
			assert_noop!(
				Welati::propose_presale(
					RuntimeOrigin::signed(who),
					PresaleVerb::Transfer,
					BUYER,
					100,
					b"x".to_vec()
				),
				Error::<Test>::NotTheFinanceMinisterForPresale
			);
		}
		assert_ok!(Welati::propose_presale(
			RuntimeOrigin::signed(MINISTER),
			PresaleVerb::Transfer,
			BUYER,
			100,
			b"1M HEZ to PEX at listing price".to_vec()
		));
		assert!(PresaleProposals::<Test>::get(0).is_some());
	});
}

/// A release the house has not agreed to moves nothing.
#[test]
fn a_presale_release_waits_for_parliament() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_finance_minister();
		assert_ok!(Welati::propose_presale(
			RuntimeOrigin::signed(MINISTER),
			PresaleVerb::Transfer,
			BUYER,
			1_000,
			b"terms".to_vec()
		));
		assert_noop!(
			Welati::execute_presale(RuntimeOrigin::signed(OUTSIDER), 0),
			Error::<Test>::PresaleNotApproved
		);
		assert!(sent_xcm().is_empty(), "nothing may be sent before the vote carries");
	});
}

/// The verb decides when, and a locked release cannot be carried out as an immediate one.
///
/// This is the whole reason the verb is a field rather than a note beside the amount. The
/// house agreed to a sale locked for six months; if `execute_presale` could pay it out today
/// the lock would be a sentence in the terms and nothing else.
#[test]
fn a_locked_presale_cannot_be_paid_early() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_finance_minister();
		assert_ok!(Welati::propose_presale(
			RuntimeOrigin::signed(MINISTER),
			PresaleVerb::Locked { months: 6 },
			BUYER,
			1_000,
			b"early buyer, six months".to_vec()
		));
		let p = PresaleProposals::<Test>::get(0).unwrap();
		let vote_id = p.vote_id;
		assert_eq!(
			p.payable_from,
			p.proposed_at + 6 * crate::mock::PresaleLockMonth::get(),
			"the lock is six of this chain's months from the proposal"
		);

		carry_the_vote(vote_id);

		// Agreed, and still not payable.
		assert_noop!(
			Welati::execute_presale(RuntimeOrigin::signed(OUTSIDER), 0),
			Error::<Test>::PresaleStillLocked
		);
		assert!(sent_xcm().is_empty(), "the money stays in the pot for the whole term");

		// One block before it opens, still refused.
		run_to_block(p.payable_from - 1);
		assert_noop!(
			Welati::execute_presale(RuntimeOrigin::signed(OUTSIDER), 0),
			Error::<Test>::PresaleStillLocked
		);

		run_to_block(p.payable_from);
		// The delta, not the total: `check_population_gate` runs in `on_initialize` and sends
		// its own message once the citizen count crosses the threshold, which it does while
		// these blocks go by. Counting everything sent would make this test fail for a reason
		// that has nothing to do with the presale.
		let before = sent_xcm().len();
		assert_ok!(Welati::execute_presale(RuntimeOrigin::signed(OUTSIDER), 0));
		assert_eq!(sent_xcm().len(), before + 1, "and then exactly one spend is sent");
	});
}

/// A plain transfer is payable as soon as the vote carries, and pays once.
#[test]
fn a_plain_presale_transfer_pays_when_the_vote_carries() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_finance_minister();
		assert_ok!(Welati::propose_presale(
			RuntimeOrigin::signed(MINISTER),
			PresaleVerb::Transfer,
			BUYER,
			1_000,
			b"to the exchange cold wallet".to_vec()
		));
		let vote_id = PresaleProposals::<Test>::get(0).unwrap().vote_id;
		carry_the_vote(vote_id);

		assert_ok!(Welati::execute_presale(RuntimeOrigin::signed(OUTSIDER), 0));
		assert_eq!(sent_xcm().len(), 1);
		// The record is gone, so a second call cannot pay the same release twice.
		assert_noop!(
			Welati::execute_presale(RuntimeOrigin::signed(OUTSIDER), 0),
			Error::<Test>::PresaleNotFound
		);
		assert_eq!(sent_xcm().len(), 1);
	});
}

/// What has left the pot is counted, because the pot's balance does not answer that question.
#[test]
fn the_released_total_counts_what_left() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_finance_minister();
		assert_eq!(PresaleSentTotal::<Test>::get(), 0);
		for (id, amount) in [(0u32, 1_000u128), (1, 250)] {
			assert_ok!(Welati::propose_presale(
				RuntimeOrigin::signed(MINISTER),
				PresaleVerb::Transfer,
				BUYER,
				amount,
				b"terms".to_vec()
			));
			let vote_id = PresaleProposals::<Test>::get(id).unwrap().vote_id;
			carry_the_vote(vote_id);
			assert_ok!(Welati::execute_presale(RuntimeOrigin::signed(OUTSIDER), id));
		}
		assert_eq!(PresaleSentTotal::<Test>::get(), 1_250);
	});
}

/// A lock of no months, or one longer than ten years, is refused.
#[test]
fn a_presale_lock_is_bounded_at_both_ends() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_finance_minister();
		for months in [0u8, 121] {
			assert_noop!(
				Welati::propose_presale(
					RuntimeOrigin::signed(MINISTER),
					PresaleVerb::Locked { months },
					BUYER,
					100,
					b"x".to_vec()
				),
				Error::<Test>::PresaleLockOutOfRange
			);
		}
	});
}

/// The proposer may withdraw before the vote closes; nobody else may.
#[test]
fn only_the_proposer_withdraws_a_presale() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_three_offices();
		seat_the_finance_minister();
		assert_ok!(Welati::propose_presale(
			RuntimeOrigin::signed(MINISTER),
			PresaleVerb::Transfer,
			BUYER,
			100,
			b"terms".to_vec()
		));
		for who in [SEROK, PM, OUTSIDER] {
			assert_noop!(
				Welati::cancel_presale(RuntimeOrigin::signed(who), 0),
				Error::<Test>::NotTheFinanceMinisterForPresale
			);
		}
		assert_ok!(Welati::cancel_presale(RuntimeOrigin::signed(MINISTER), 0));
		assert!(PresaleProposals::<Test>::get(0).is_none());
	});
}

/// A release the house refused is anyone's to clear.
///
/// Otherwise it stays in storage until the minister who proposed it happens to remove it, and
/// a minister who leaves office cannot: the record would outlive the office that made it.
#[test]
fn a_refused_presale_can_be_cleared_by_anyone() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_finance_minister();
		assert_ok!(Welati::propose_presale(
			RuntimeOrigin::signed(MINISTER),
			PresaleVerb::Transfer,
			BUYER,
			100,
			b"terms".to_vec()
		));
		let vote_id = PresaleProposals::<Test>::get(0).unwrap().vote_id;

		// While the vote is open an outsider is still refused.
		assert_noop!(
			Welati::cancel_presale(RuntimeOrigin::signed(OUTSIDER), 0),
			Error::<Test>::NotTheFinanceMinisterForPresale
		);

		// Let the window close with no ayes. `finalize_proposal` takes it as a refusal.
		let expires_at = ActiveProposals::<Test>::get(vote_id).unwrap().expires_at;
		run_to_block(expires_at + 1);
		assert_ok!(Welati::finalize_proposal(RuntimeOrigin::signed(OUTSIDER), vote_id));
		assert_eq!(ActiveProposals::<Test>::get(vote_id).unwrap().status, ProposalStatus::Rejected);

		assert_ok!(Welati::cancel_presale(RuntimeOrigin::signed(OUTSIDER), 0));
		assert!(PresaleProposals::<Test>::get(0).is_none());
	});
}

/// A refused release cannot be carried out, cleared or not.
#[test]
fn a_refused_presale_is_never_paid() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_finance_minister();
		assert_ok!(Welati::propose_presale(
			RuntimeOrigin::signed(MINISTER),
			PresaleVerb::Transfer,
			BUYER,
			100,
			b"terms".to_vec()
		));
		let vote_id = PresaleProposals::<Test>::get(0).unwrap().vote_id;
		let expires_at = ActiveProposals::<Test>::get(vote_id).unwrap().expires_at;
		run_to_block(expires_at + 1);
		assert_ok!(Welati::finalize_proposal(RuntimeOrigin::signed(OUTSIDER), vote_id));

		let before = sent_xcm().len();
		assert_noop!(
			Welati::execute_presale(RuntimeOrigin::signed(OUTSIDER), 0),
			Error::<Test>::PresaleNotApproved
		);
		assert_eq!(sent_xcm().len(), before, "a refused release sends nothing");
		assert_eq!(PresaleSentTotal::<Test>::get(), 0);
	});
}

mod a_silent_office {
	use super::*;
	use crate::mock::holder_of;
	use pezpallet_identity_kyc::types::KycLevel;

	const PRESIDENT: u64 = 2;
	const SPEAKER: u64 = 3;

	fn period() -> u64 {
		<Test as crate::Config>::OfficeInactivityPeriod::get()
	}

	/// An elected President: seated, and with the term the calendar refills from.
	fn seat_president(who: u64) {
		System::set_block_number(1);
		assert_ok!(Welati::seat_unique_tiki(&who, Tiki::Serok));
		crate::TermEnds::<Test>::insert(
			crate::types::ElectionType::Presidential,
			1 + <Test as crate::Config>::TermLength::get(),
		);
	}

	/// A Speaker the house has just elected is not silent.
	///
	/// Seating by election wrote no check-in, so the silence was measured from the start of the
	/// term -- and the Speaker's term is the house's, half a term old by the time the first
	/// elected house chose a Speaker. Anyone could vacate the chair the moment it was filled,
	/// and every by-election's winner after it (L-7, 2026-10-21).
	#[test]
	fn a_freshly_elected_speaker_is_not_silent() {
		ExtBuilder::default().build().execute_with(|| {
			// The first elected house: half a term, starting now.
			crate::TermEnds::<Test>::insert(
				ElectionType::Parliamentary,
				System::block_number() + crate::mock::TermLength::get() / 2,
			);
			let speaker = 7u64;
			// The house that chooses its Speaker.
			for member in 7..=10u64 {
				crate::mock::add_parliament_member(member);
			}

			let id = Welati::next_election_id();
			assert_ok!(Welati::initiate_election(
				RuntimeOrigin::root(),
				ElectionType::SpeakerElection,
				None,
				None,
			));
			assert_ok!(Welati::register_candidate(
				RuntimeOrigin::signed(speaker),
				id,
				None,
				vec![]
			));
			let election = Welati::active_elections(id).unwrap();
			crate::mock::run_to_block(election.voting_start + 1);
			for voter in 8..=10u64 {
				assert_ok!(Welati::cast_vote(
					RuntimeOrigin::signed(voter),
					id,
					vec![speaker],
					None
				));
			}
			crate::mock::run_to_block(election.end_block + 1);
			assert_ok!(Welati::finalize_election(RuntimeOrigin::signed(99), id));
			assert_eq!(holder_of(Tiki::SerokiMeclise), Some(speaker));

			assert_noop!(
				Welati::vacate_silent_office(RuntimeOrigin::signed(99), Tiki::SerokiMeclise),
				Error::<Test>::OfficeHolderIsStillReachable
			);
		});
	}

	#[test]
	fn a_founding_president_is_not_emptied_for_silence() {
		ExtBuilder::default().build().execute_with(|| {
			// Seated the way genesis seats the founding office: the tiki, and no term.
			System::set_block_number(1);
			assert_ok!(Welati::seat_unique_tiki(&PRESIDENT, Tiki::Serok));
			System::set_block_number(1 + period() * 10);

			// However long the silence, emptying it would open no by-election -- the scheduler
			// only refills an office with a recorded term -- so the state would be left headless.
			assert_noop!(
				Welati::vacate_silent_office(RuntimeOrigin::signed(99), Tiki::Serok),
				Error::<Test>::OfficeHasNoElectedTerm
			);
			assert_eq!(holder_of(Tiki::Serok), Some(PRESIDENT));
		});
	}

	#[test]
	fn a_president_who_still_signs_cannot_be_removed() {
		ExtBuilder::default().build().execute_with(|| {
			seat_president(PRESIDENT);

			// One block short of the period: the office stays, however idle it looks.
			System::set_block_number(1 + period() - 1);
			assert_noop!(
				Welati::vacate_silent_office(RuntimeOrigin::signed(99), Tiki::Serok),
				Error::<Test>::OfficeHolderIsStillReachable
			);

			// A check-in resets the clock, so the office survives the period it was about to fail.
			assert_ok!(Welati::office_check_in(RuntimeOrigin::signed(PRESIDENT), Tiki::Serok));
			System::set_block_number(1 + period() + 10);
			assert_noop!(
				Welati::vacate_silent_office(RuntimeOrigin::signed(99), Tiki::Serok),
				Error::<Test>::OfficeHolderIsStillReachable
			);
			assert_eq!(holder_of(Tiki::Serok), Some(PRESIDENT));
		});
	}

	#[test]
	fn a_silent_president_is_removed_by_anyone_and_the_speaker_acts() {
		ExtBuilder::default().build().execute_with(|| {
			seat_president(PRESIDENT);
			assert_ok!(Welati::seat_unique_tiki(&SPEAKER, Tiki::SerokiMeclise));
			assert_eq!(Welati::acting_president(), Some(PRESIDENT));

			// Never checked in, so the clock runs from the day the office was filled.
			System::set_block_number(1 + period());
			// Permissionless: 99 holds no office and needs none.
			assert_ok!(Welati::vacate_silent_office(RuntimeOrigin::signed(99), Tiki::Serok));

			assert_eq!(holder_of(Tiki::Serok), None);
			// The vacancy rules that already existed now reach a silent office: the Speaker
			// acts, and the empty office is what keeps the scheduler calling the by-election.
			assert_eq!(Welati::acting_president(), Some(SPEAKER));
			assert!(crate::OfficeLastActive::<Test>::get(Tiki::Serok).is_none());
		});
	}

	#[test]
	fn only_the_holder_checks_in_and_only_two_offices_qualify() {
		ExtBuilder::default().build().execute_with(|| {
			// An elected office that has since emptied: a term is on the calendar, nobody holds it.
			crate::TermEnds::<Test>::insert(
				crate::types::ElectionType::Presidential,
				1 + <Test as crate::Config>::TermLength::get(),
			);
			// An empty office has nobody to check in or to remove.
			assert_noop!(
				Welati::vacate_silent_office(RuntimeOrigin::signed(99), Tiki::Serok),
				Error::<Test>::OfficeIsEmpty
			);

			seat_president(PRESIDENT);
			assert_noop!(
				Welati::office_check_in(RuntimeOrigin::signed(9), Tiki::Serok),
				Error::<Test>::NotTheOfficeHolder
			);

			// Appointed offices are refilled by whoever appointed them, and the court has its
			// own rule; neither can be emptied this way.
			for office in [Tiki::SerokWeziran, Tiki::EndameDiwane, Tiki::Parlementer] {
				assert_noop!(
					Welati::vacate_silent_office(RuntimeOrigin::signed(99), office),
					Error::<Test>::NotASilenceVacatableOffice
				);
				assert_noop!(
					Welati::office_check_in(RuntimeOrigin::signed(PRESIDENT), office),
					Error::<Test>::NotASilenceVacatableOffice
				);
			}
		});
	}

	#[test]
	fn a_reissued_president_keeps_the_last_check_in() {
		const LOST: u64 = 20;
		const NEW: u64 = 21;
		ExtBuilder::default().build().execute_with(|| {
			make_citizen(LOST);
			let hash = pezsp_core::H256::repeat_byte(9);
			pezpallet_identity_kyc::KycStatuses::<Test>::insert(LOST, KycLevel::Approved);
			pezpallet_identity_kyc::IdentityHashes::<Test>::insert(LOST, hash);
			pezpallet_identity_kyc::IdentityHashToAccount::<Test>::insert(hash, LOST);
			pezpallet_identity_kyc::CitizenSince::<Test>::insert(LOST, 1);
			seat_president(LOST);

			// The president checks in late in the period, then loses the key and the court
			// moves the citizenship.
			System::set_block_number(period() - 10);
			assert_ok!(Welati::office_check_in(RuntimeOrigin::signed(LOST), Tiki::Serok));
			assert_ok!(Welati::reissue_citizenship(RuntimeOrigin::root(), LOST, NEW));
			assert_eq!(holder_of(Tiki::Serok), Some(NEW));

			// Past a period from the seating, but not from the check-in: the restored president
			// is still reachable. Had the check-in stayed under the old account, the reader
			// would have fallen back to the start of the term and emptied the office.
			System::set_block_number(1 + period() + 5);
			assert_noop!(
				Welati::vacate_silent_office(RuntimeOrigin::signed(99), Tiki::Serok),
				Error::<Test>::OfficeHolderIsStillReachable
			);
		});
	}
}

// ===== A FREE CALL IS ONE THAT WILL BE COUNTED =====
//
// The register's votes are free so that the franchise costs nothing. A fee exemption that
// asks less than the call does is something else: a call the body is certain to refuse goes
// through for nothing, as often as its sender likes, and fills the block it lands in. The
// exemption used to ask only whether the vote existed and had not been cast -- not whether
// the caller could cast it (L-7 Y4, 2026-10-21).

mod free_only_when_counted {
	use super::*;
	use crate::{mock::set_trust_score, Call, Initiatives};
	use pezframe_support::{dispatch::CheckIfFeeless, traits::Currency};

	fn free(who: u64, call: Call<Test>) -> bool {
		call.is_feeless(&RuntimeOrigin::signed(who))
	}

	fn open_initiative() -> u32 {
		let _ = crate::mock::Balances::deposit_creating(&11, 1_000);
		assert_ok!(Welati::open_initiative(
			RuntimeOrigin::signed(11),
			0,
			pezsp_core::H256::repeat_byte(9),
			42
		));
		0
	}

	#[test]
	fn backing_an_initiative() {
		ExtBuilder::default().build().execute_with(|| {
			let id = open_initiative();
			assert!(free(12, Call::back_initiative { id }));

			set_trust_score(0);
			assert!(!free(12, Call::back_initiative { id }), "trust of zero cannot sign");
			set_trust_score(1000);

			assert!(!free(11, Call::back_initiative { id }), "the proposer already signed");

			run_to_block(Initiatives::<Test>::get(id).unwrap().closes + 1);
			assert!(!free(12, Call::back_initiative { id }), "the window has closed");
		});
	}

	#[test]
	fn answering_a_referendum() {
		ExtBuilder::default().build().execute_with(|| {
			assert!(free(7, Call::answer_referendum { poll: 1, aye: true }));

			set_trust_score(0);
			assert!(!free(7, Call::answer_referendum { poll: 1, aye: true }));
			set_trust_score(1000);

			assert_ok!(Welati::answer_referendum(RuntimeOrigin::signed(7), 1, true));
			assert!(!free(7, Call::answer_referendum { poll: 1, aye: false }), "a change is paid");
		});
	}

	#[test]
	fn endorsing_a_candidate() {
		ExtBuilder::default().build().execute_with(|| {
			assert_ok!(Welati::initiate_election(
				RuntimeOrigin::root(),
				ElectionType::Parliamentary,
				None,
				None,
			));
			assert!(free(3, Call::endorse_candidate { election_id: 0, candidate: 1 }));
			assert!(
				!free(1, Call::endorse_candidate { election_id: 0, candidate: 1 }),
				"nobody endorses themselves"
			);

			run_to_block(crate::mock::CandidacyPeriod::get() + 2);
			assert!(
				!free(3, Call::endorse_candidate { election_id: 0, candidate: 1 }),
				"the candidacy period is over"
			);
		});
	}

	#[test]
	fn casting_a_ballot() {
		ExtBuilder::default().build().execute_with(|| {
			assert_ok!(Welati::initiate_election(
				RuntimeOrigin::root(),
				ElectionType::Parliamentary,
				None,
				None,
			));
			let endorsers = endorsed_by(0, 1, (3..=52).collect());
			assert_ok!(Welati::register_candidate(RuntimeOrigin::signed(1), 0, None, endorsers));
			let ballot = |candidates: Vec<u64>| Call::cast_vote {
				election_id: 0,
				candidates,
				district_id: None,
			};

			assert!(!free(2, ballot(vec![1])), "voting has not opened");

			run_to_block(
				crate::mock::CandidacyPeriod::get() + crate::mock::CampaignPeriod::get() + 1,
			);
			assert!(free(2, ballot(vec![1])));
			assert!(!free(2, ballot(vec![99])), "nobody of that name is standing");
			assert!(!free(2, ballot(vec![1, 1])), "a name counts once");
			assert!(!free(2, ballot((1..=11).collect())), "a ballot holds ten names");
		});
	}

	#[test]
	fn voting_on_a_proposal() {
		ExtBuilder::default().build().execute_with(|| {
			add_parliament_member(1);
			add_parliament_member(2);
			assert_ok!(Welati::submit_proposal(
				RuntimeOrigin::signed(1),
				b"t".to_vec().try_into().unwrap(),
				b"d".to_vec().try_into().unwrap(),
				CollectiveDecisionType::ParliamentSimpleMajority,
				ProposalPriority::Normal,
				None,
			));
			let aye = || Call::vote_on_proposal {
				proposal_id: 0,
				vote: VoteChoice::Aye,
				rationale: None,
			};

			let proposal = Welati::active_proposals(0).unwrap();
			if proposal.voting_starts_at > System::block_number() {
				assert!(!free(2, aye()), "debate has not opened");
			}
			run_to_block(proposal.voting_starts_at + 1);
			assert!(free(2, aye()));

			assert_ok!(Welati::vote_on_proposal(
				RuntimeOrigin::signed(2),
				0,
				VoteChoice::Aye,
				None
			));
			assert!(!free(2, aye()), "a second vote is refused, so it is not free");

			run_to_block(proposal.expires_at + 1);
			assert!(!free(1, aye()), "the window has closed");
		});
	}
}

// ===== THE HOUSE'S OWN ELECTIONS =====
//
// The Speaker is "the presiding officer of the elected house, chosen by that house"
// (whitepaper §5.3), and six of the court's eleven seats are the house's to fill (§5.4). Two
// things were wrong. Every citizen could vote for the Speaker. And both elections measured
// turnout against the whole register, which a house of 201 can never reach: the first round
// always failed, and the re-run asks for no quorum at all (L-7, 2026-10-21).

mod the_houses_own_elections {
	use super::*;
	use crate::FailedAttempts;

	#[test]
	fn the_speaker_is_chosen_by_the_house() {
		ExtBuilder::default().build().execute_with(|| {
			let speaker = 7u64;
			add_parliament_member(speaker);
			add_parliament_member(8);
			let id = Welati::next_election_id();
			assert_ok!(Welati::initiate_election(
				RuntimeOrigin::root(),
				ElectionType::SpeakerElection,
				None,
				None,
			));
			assert_ok!(Welati::register_candidate(
				RuntimeOrigin::signed(speaker),
				id,
				None,
				vec![]
			));
			run_to_block(Welati::active_elections(id).unwrap().voting_start + 1);

			make_citizen(50);
			assert_noop!(
				Welati::cast_vote(RuntimeOrigin::signed(50), id, vec![speaker], None),
				Error::<Test>::NotAParliamentMember
			);
			assert_ok!(Welati::cast_vote(RuntimeOrigin::signed(8), id, vec![speaker], None));
		});
	}

	#[test]
	fn a_house_that_turns_out_elects_at_the_first_attempt() {
		ExtBuilder::default().build().execute_with(|| {
			let speaker = 7u64;
			for member in 7..=10u64 {
				add_parliament_member(member);
			}
			let id = Welati::next_election_id();
			assert_ok!(Welati::initiate_election(
				RuntimeOrigin::root(),
				ElectionType::SpeakerElection,
				None,
				None,
			));
			assert_ok!(Welati::register_candidate(
				RuntimeOrigin::signed(speaker),
				id,
				None,
				vec![]
			));
			let election = Welati::active_elections(id).unwrap();
			run_to_block(election.voting_start + 1);
			// The whole house, four of four -- and four of the register's hundred and ten.
			for member in 7..=10u64 {
				assert_ok!(Welati::cast_vote(
					RuntimeOrigin::signed(member),
					id,
					vec![speaker],
					None
				));
			}
			run_to_block(election.end_block + 1);
			assert_ok!(Welati::finalize_election(RuntimeOrigin::signed(99), id));

			assert_eq!(Welati::active_elections(id).unwrap().status, ElectionStatus::Completed);
			assert_eq!(FailedAttempts::<Test>::get(ElectionType::SpeakerElection), 0);
		});
	}

	#[test]
	fn a_house_that_stays_home_does_not_elect() {
		ExtBuilder::default().build().execute_with(|| {
			let speaker = 7u64;
			for member in 7..=16u64 {
				add_parliament_member(member);
			}
			let id = Welati::next_election_id();
			assert_ok!(Welati::initiate_election(
				RuntimeOrigin::root(),
				ElectionType::SpeakerElection,
				None,
				None,
			));
			assert_ok!(Welati::register_candidate(
				RuntimeOrigin::signed(speaker),
				id,
				None,
				vec![]
			));
			let election = Welati::active_elections(id).unwrap();
			run_to_block(election.voting_start + 1);
			// Two of ten, under the thirty per cent the election asks for.
			for member in 7..=8u64 {
				assert_ok!(Welati::cast_vote(
					RuntimeOrigin::signed(member),
					id,
					vec![speaker],
					None
				));
			}
			run_to_block(election.end_block + 1);
			assert_ok!(Welati::finalize_election(RuntimeOrigin::signed(99), id));

			assert_eq!(
				Welati::active_elections(id).unwrap().status,
				ElectionStatus::FailedForTurnout
			);
		});
	}
}

/// A first round that goes to a runoff returns its deposits.
///
/// A completed or failed election returns every candidacy deposit; one that went to a runoff
/// was marked completed and returned none, so every first-round candidate's deposit stayed
/// reserved for good (L-7, 2026-10-21).
#[test]
fn a_first_round_that_goes_to_a_runoff_returns_its_deposits() {
	use crate::mock::{Balances, CandidacyDeposit};

	ExtBuilder::default().build().execute_with(|| {
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Presidential,
			None,
			None,
		));
		for (candidate, endorsers) in [(1u64, 200..=299u64), (2, 300..=399), (3, 400..=499)] {
			let endorsers = endorsed_by(0, candidate, endorsers.collect());
			assert_ok!(Welati::register_candidate(
				RuntimeOrigin::signed(candidate),
				0,
				None,
				endorsers
			));
			// A benchmark build takes no deposit; see `register_candidate`.
			if cfg!(not(feature = "runtime-benchmarks")) {
				assert_eq!(Balances::reserved_balance(candidate), CandidacyDeposit::get());
			}
		}

		let election = Welati::active_elections(0).unwrap();
		run_to_block(election.voting_start + 1);
		// 25, 20 and 15 of sixty: nobody has half, so the first two go to a runoff.
		for (voter, candidate) in (1000..1060u64).map(|v| {
			(
				v,
				if v < 1025 {
					1
				} else if v < 1045 {
					2
				} else {
					3
				},
			)
		}) {
			assert_ok!(Welati::cast_vote(RuntimeOrigin::signed(voter), 0, vec![candidate], None));
		}
		run_to_block(election.end_block + 1);
		assert_ok!(Welati::finalize_election(RuntimeOrigin::signed(99), 0));
		assert!(Welati::active_elections(1).is_some(), "the runoff is open");

		for candidate in 1..=3u64 {
			assert_eq!(Balances::reserved_balance(candidate), 0, "candidate {candidate}");
		}
	});
}

/// Half the votes is not a majority. An even split goes to the runoff.
#[test]
fn an_even_split_elects_nobody_in_the_first_round() {
	ExtBuilder::default().build().execute_with(|| {
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Presidential,
			None,
			None,
		));
		for (candidate, endorsers) in [(1u64, 200..=299u64), (2, 300..=399)] {
			let endorsers = endorsed_by(0, candidate, endorsers.collect());
			assert_ok!(Welati::register_candidate(
				RuntimeOrigin::signed(candidate),
				0,
				None,
				endorsers
			));
		}
		let election = Welati::active_elections(0).unwrap();
		run_to_block(election.voting_start + 1);
		// Thirty each of sixty.
		for voter in 1000..1060u64 {
			let candidate = if voter < 1030 { 1 } else { 2 };
			assert_ok!(Welati::cast_vote(RuntimeOrigin::signed(voter), 0, vec![candidate], None));
		}
		run_to_block(election.end_block + 1);
		assert_ok!(Welati::finalize_election(RuntimeOrigin::signed(99), 0));

		assert!(
			Welati::active_elections(1).is_some(),
			"exactly half the votes won the presidency outright"
		);
		assert_ne!(
			pezpallet_tiki::Pezpallet::<Test>::current_holder(&Tiki::Serok),
			Some(1),
			"the first name on an even count was seated"
		);
	});
}

// ===== THE SPEAKER'S ELECTION =====
//
// The Speaker holds no term of their own: the chair is the house's, filled by the house, and
// vacated when the house is replaced (whitepaper §5.3). Seating a new house cleared the
// Speaker's term "so the scheduler opens a Speaker election" -- but the scheduler reads no
// term as an office never elected and opens nothing, so an elected house never got a Speaker.
// And a Speaker who did have a term had the house's, so the scheduler would have re-elected
// the chair in the outgoing house's last weeks (L-7, 2026-10-21).

mod the_speakers_election {
	use super::*;
	use crate::{OpenElection, TermEnds};
	use pezframe_support::traits::Hooks;

	#[test]
	fn an_elected_house_without_a_speaker_opens_the_election() {
		ExtBuilder::default().build().execute_with(|| {
			let now = System::block_number();
			TermEnds::<Test>::insert(ElectionType::Parliamentary, now + 100_000);
			for member in 7..=10u64 {
				add_parliament_member(member);
			}
			run_to_block(now + 1);
			assert!(OpenElection::<Test>::contains_key(ElectionType::SpeakerElection));
		});
	}

	#[test]
	fn the_founding_house_does_not_open_it() {
		ExtBuilder::default().build().execute_with(|| {
			// No term for the house: it was seated by the founding President, not elected.
			for member in 7..=10u64 {
				add_parliament_member(member);
			}
			run_to_block(System::block_number() + 1);
			assert!(!OpenElection::<Test>::contains_key(ElectionType::SpeakerElection));
		});
	}

	#[test]
	fn a_founding_house_that_still_carries_a_term_does_not_open_it() {
		ExtBuilder::default().build().execute_with(|| {
			// Zagros on 2026-10-24: the founding period over, the house's first election
			// owed, and the founding house still carrying the term it was seated with before
			// the founding term was abolished.
			crate::FoundingPeriodEnded::<Test>::put(true);
			crate::FirstElectionOwed::<Test>::insert(ElectionType::Parliamentary, ());
			TermEnds::<Test>::insert(ElectionType::Parliamentary, System::block_number() + 100_000);
			for member in 7..=10u64 {
				add_parliament_member(member);
			}
			// One hook call rather than `run_to_block`: `try_state` refuses this state, and the
			// question here is what the scheduler does when it meets it anyway.
			let next = System::block_number() + 1;
			System::set_block_number(next);
			Welati::on_initialize(next);
			assert!(!OpenElection::<Test>::contains_key(ElectionType::SpeakerElection));
		});
	}

	#[test]
	fn a_seated_speaker_is_not_re_elected_on_the_houses_clock() {
		ExtBuilder::default().build().execute_with(|| {
			let ends = System::block_number() + 2_000;
			TermEnds::<Test>::insert(ElectionType::Parliamentary, ends);
			TermEnds::<Test>::insert(ElectionType::SpeakerElection, ends);
			for member in 7..=10u64 {
				add_parliament_member(member);
			}
			assert_ok!(Welati::seat_unique_tiki(&7, Tiki::SerokiMeclise));
			// Keep the chair from falling silent while the house runs down.
			crate::OfficeLastActive::<Test>::insert(Tiki::SerokiMeclise, (7u64, ends));

			run_to_block(ends - 1);
			assert!(
				!OpenElection::<Test>::contains_key(ElectionType::SpeakerElection),
				"the chair is filled and the house still sits"
			);
		});
	}
}

// ===== AN ELECTION'S RECORDS ARE DISCARDED ONCE IT IS OVER =====
//
// Every ballot, endorsement and candidacy stayed in state for good: one entry per voter per
// election, forty million a presidency at the scale this chain is built for, and nothing ever
// removed them. A finished election's records are now cleared by anyone, in bounded steps,
// as referendum answers and initiative backing already were (L-7, 2026-10-21).

mod election_records {
	use super::*;
	use crate::{ActiveElections, ElectionCandidates, Endorsements, MAX_CLEARED_PER_CALL};

	fn candidacy(account: u64) -> CandidateInfo<Test> {
		CandidateInfo {
			account,
			district_id: None,
			registered_at: 1,
			endorsement_count: 0,
			vote_count: 0,
			deposit_paid: 0,
			campaign_data: Default::default(),
		}
	}

	#[test]
	fn a_running_election_keeps_its_records() {
		ExtBuilder::default().build().execute_with(|| {
			assert_ok!(Welati::initiate_election(
				RuntimeOrigin::root(),
				ElectionType::Parliamentary,
				None,
				None,
			));
			assert_noop!(
				Welati::clear_election_records(RuntimeOrigin::signed(99), 0, 10),
				Error::<Test>::ElectionNotFinished
			);
		});
	}

	#[test]
	fn a_finished_elections_records_go_in_bounded_steps() {
		let mut ext = ExtBuilder::default().build();
		ext.execute_with(|| {
			assert_ok!(Welati::initiate_election(
				RuntimeOrigin::root(),
				ElectionType::Parliamentary,
				None,
				None,
			));
			ActiveElections::<Test>::mutate(0, |e| {
				e.as_mut().unwrap().status = ElectionStatus::Completed
			});
			for who in 0..(MAX_CLEARED_PER_CALL as u64 + 5) {
				Endorsements::<Test>::insert(0, 10_000 + who, 1u64);
			}
			ElectionCandidates::<Test>::insert(0, 1u64, candidacy(1));
			ElectionCandidates::<Test>::insert(0, 2u64, candidacy(2));
		});
		// Into the backend, where a chain's records are: see
		// `clearing_is_bounded_and_charged_for_what_it_clears`.
		ext.commit_all().expect("the records commit");
		ext.execute_with(|| {
			assert_ok!(Welati::clear_election_records(RuntimeOrigin::signed(99), 0, u32::MAX));
			let left = Endorsements::<Test>::iter_prefix(0).count()
				+ ElectionCandidates::<Test>::iter_prefix(0).count();
			assert_eq!(left, 7, "one call cleared past its bound");
		});
		// The next call comes in a later block, after this one's removals are stored.
		ext.commit_all().expect("the first clearing commits");
		ext.execute_with(|| {
			assert_ok!(Welati::clear_election_records(RuntimeOrigin::signed(99), 0, u32::MAX));
			assert_eq!(Endorsements::<Test>::iter_prefix(0).count(), 0);
			assert_eq!(ElectionCandidates::<Test>::iter_prefix(0).count(), 0);
		});
	}
}

// ===== ONE PERSON, ONE VOTE, ACROSS A REISSUE =====
//
// A court-ordered reissue moves a citizenship to a new key. Every "already voted" check read
// the voting key only, so the new key could vote again in a ballot, a proposal, an
// endorsement round, an initiative or a referendum its predecessor had already answered
// (L-7, 2026-10-22).

mod one_person_one_vote {
	use super::*;
	use crate::mock::{set_trust_score, TestPolls};
	use pezframe_support::traits::{Currency, Polling};

	const SUCCESSOR_OFFSET: u64 = 1_000;

	/// Reissue `who`'s citizenship to `who + SUCCESSOR_OFFSET`, as the register and this
	/// pallet do it on a real runtime.
	fn reissue(who: u64) -> u64 {
		let to = who + SUCCESSOR_OFFSET;
		pezpallet_identity_kyc::KycStatuses::<Test>::insert(
			who,
			pezpallet_identity_kyc::types::KycLevel::Approved,
		);
		assert_ok!(pezpallet_identity_kyc::Pezpallet::<Test>::rebind_account(&who, &to));
		assert_ok!(Welati::rebind_account(&who, &to));
		to
	}

	fn election_open_for_ballots() {
		assert_ok!(Welati::initiate_election(
			RuntimeOrigin::root(),
			ElectionType::Parliamentary,
			None,
			None,
		));
		let endorsers = endorsed_by(0, 1, (3..=52).collect());
		assert_ok!(Welati::register_candidate(RuntimeOrigin::signed(1), 0, None, endorsers));
		run_to_block(crate::mock::CandidacyPeriod::get() + crate::mock::CampaignPeriod::get() + 1);
	}

	#[test]
	fn a_ballot() {
		ExtBuilder::default().build().execute_with(|| {
			election_open_for_ballots();
			assert_ok!(Welati::cast_vote(RuntimeOrigin::signed(60), 0, vec![1], None));
			let successor = reissue(60);
			assert_noop!(
				Welati::cast_vote(RuntimeOrigin::signed(successor), 0, vec![1], None),
				Error::<Test>::AlreadyVoted
			);
		});
	}

	#[test]
	fn an_endorsement() {
		ExtBuilder::default().build().execute_with(|| {
			assert_ok!(Welati::initiate_election(
				RuntimeOrigin::root(),
				ElectionType::Parliamentary,
				None,
				None,
			));
			assert_ok!(Welati::endorse_candidate(RuntimeOrigin::signed(3), 0, 1));
			let successor = reissue(3);
			assert_noop!(
				Welati::endorse_candidate(RuntimeOrigin::signed(successor), 0, 1),
				Error::<Test>::AlreadyEndorsed
			);
		});
	}

	#[test]
	fn a_proposal() {
		ExtBuilder::default().build().execute_with(|| {
			add_parliament_member(1);
			add_parliament_member(2);
			assert_ok!(Welati::submit_proposal(
				RuntimeOrigin::signed(1),
				b"t".to_vec().try_into().unwrap(),
				b"d".to_vec().try_into().unwrap(),
				CollectiveDecisionType::ParliamentSimpleMajority,
				ProposalPriority::Normal,
				None,
			));
			run_to_block(Welati::active_proposals(0).unwrap().voting_starts_at + 1);
			assert_ok!(Welati::vote_on_proposal(
				RuntimeOrigin::signed(2),
				0,
				VoteChoice::Aye,
				None
			));
			let successor = reissue(2);
			assert_noop!(
				Welati::vote_on_proposal(
					RuntimeOrigin::signed(successor),
					0,
					VoteChoice::Aye,
					None
				),
				Error::<Test>::ProposalAlreadyVoted
			);
		});
	}

	#[test]
	fn an_initiative() {
		ExtBuilder::default().build().execute_with(|| {
			let _ = crate::mock::Balances::deposit_creating(&11, 1_000);
			assert_ok!(Welati::open_initiative(
				RuntimeOrigin::signed(11),
				0,
				pezsp_core::H256::repeat_byte(9),
				42
			));
			set_trust_score(1000);
			assert_ok!(Welati::back_initiative(RuntimeOrigin::signed(12), 0));
			let successor = reissue(12);
			assert_noop!(
				Welati::back_initiative(RuntimeOrigin::signed(successor), 0),
				Error::<Test>::AlreadyBacked
			);
		});
	}

	#[test]
	fn a_referendum_answer_is_changed_not_repeated() {
		// A referendum answer may be changed while the question is open. The successor
		// changes the person's answer; it does not add a second one.
		ExtBuilder::default().build().execute_with(|| {
			assert_ok!(Welati::answer_referendum(RuntimeOrigin::signed(7), 1, true));
			let successor = reissue(7);
			assert_noop!(
				Welati::answer_referendum(RuntimeOrigin::signed(successor), 1, true),
				Error::<Test>::AlreadyAnsweredThatWay
			);
			assert_ok!(Welati::answer_referendum(RuntimeOrigin::signed(successor), 1, false));
			let (tally, _) = TestPolls::as_ongoing(1).unwrap();
			assert_eq!((tally.ayes, tally.nays), (0, 1), "one person, one answer");
		});
	}
}

mod hook_charges {
	use super::*;
	use crate::weights::WeightInfo;
	use pezframe_support::traits::Hooks;

	/// Opening an election from the clock does what `initiate_election` does, so the block
	/// pays at least that. It paid two writes.
	#[test]
	fn an_election_the_clock_opens_is_charged_as_one() {
		ExtBuilder::default().build().execute_with(|| {
			seat_president(1);
			assert_ok!(Welati::seat_founding_parliament(RuntimeOrigin::signed(1), vec![2, 3]));
			run_to_block(System::block_number() + 2);
			let term_end = System::block_number() + crate::mock::TermLength::get();
			crate::TermEnds::<Test>::insert(ElectionType::Parliamentary, term_end);

			let at = term_end - CYCLE;
			System::set_block_number(at);
			let charged = Welati::on_initialize(at);

			assert!(Welati::scheduled_election(ElectionType::Parliamentary).is_some());
			assert!(charged.all_gte(<() as WeightInfo>::initiate_election()));
		});
	}

	/// Each seat handed over is a tiki granted, so a block that hands over ten pays for ten
	/// grants. It paid four writes a seat.
	#[test]
	fn a_seat_handed_over_is_charged_as_a_grant() {
		ExtBuilder::default().build().execute_with(|| {
			let seats: Vec<u64> = (100..110).collect();
			for who in &seats {
				make_citizen(*who);
			}
			crate::PendingSeatGrants::<Test>::put(
				BoundedVec::try_from(seats.clone()).expect("ten fit the house"),
			);

			let charged = Welati::on_initialize(System::block_number());

			assert!(crate::PendingSeatGrants::<Test>::get().is_empty());
			let grant = <() as pezpallet_tiki::weights::WeightInfo>::grant_elected_role();
			assert!(charged.all_gte(grant.saturating_mul(seats.len() as u64)));
		});
	}
}

// ===== RETIREMENT =====
//
// An appointee leaves when a successor is appointed, and leaves retired (`Xanenişîn`). A
// dismissal is not a retirement, and an elected officeholder replaced at the ballot box has
// reached the end of a term, so neither records one.

mod retirement {
	use super::*;
	use crate::mock::{holder_of, seat_president};

	fn retired(who: u64) -> bool {
		pezpallet_tiki::UserTikis::<Test>::get(who).contains(&Tiki::Xanenişîn)
	}

	#[test]
	fn a_prime_minister_replaced_by_a_successor_retires() {
		ExtBuilder::default().build().execute_with(|| {
			seat_president(1);
			make_citizen(2);
			make_citizen(3);
			install_prime_minister(RuntimeOrigin::signed(1), 2);

			install_prime_minister(RuntimeOrigin::signed(1), 3);

			assert_eq!(holder_of(Tiki::SerokWeziran), Some(3));
			assert!(retired(2), "the Prime Minister the successor replaced retired");
			assert!(!retired(3));
			System::assert_has_event(RuntimeEvent::Tiki(pezpallet_tiki::Event::Retired {
				who: 2,
				office: Tiki::SerokWeziran,
			}));
		});
	}

	#[test]
	fn a_minister_replaced_by_a_successor_retires() {
		ExtBuilder::default().build().execute_with(|| {
			make_citizen(2);
			make_citizen(3);
			make_citizen(4);
			install_prime_minister(RuntimeOrigin::root(), 2);
			assert_ok!(Welati::appoint_minister(RuntimeOrigin::signed(2), 3, Tiki::WezireDarayiye));

			assert_ok!(Welati::appoint_minister(RuntimeOrigin::signed(2), 4, Tiki::WezireDarayiye));

			assert!(retired(3));
			// Reappointing the holder to the office they hold replaces nobody.
			assert_ok!(Welati::appoint_minister(RuntimeOrigin::signed(2), 4, Tiki::WezireDarayiye));
			assert!(!retired(4));
		});
	}

	#[test]
	fn a_dismissal_is_not_a_retirement() {
		ExtBuilder::default().build().execute_with(|| {
			make_citizen(2);
			make_citizen(3);
			install_prime_minister(RuntimeOrigin::root(), 2);
			assert_ok!(Welati::appoint_minister(RuntimeOrigin::signed(2), 3, Tiki::WezireDarayiye));

			assert_ok!(Welati::dismiss_minister(RuntimeOrigin::signed(2), 3, Tiki::WezireDarayiye));
			assert_ok!(Welati::dismiss_prime_minister(RuntimeOrigin::root()));

			assert!(!retired(3), "a dismissed minister");
			assert!(!retired(2), "a dismissed Prime Minister");
		});
	}

	#[test]
	fn a_second_retirement_is_recorded_once() {
		ExtBuilder::default().build().execute_with(|| {
			make_citizen(2);
			make_citizen(3);
			make_citizen(4);
			install_prime_minister(RuntimeOrigin::root(), 2);
			assert_ok!(Welati::appoint_minister(RuntimeOrigin::signed(2), 3, Tiki::WezireDarayiye));
			assert_ok!(Welati::appoint_minister(RuntimeOrigin::signed(2), 4, Tiki::WezireDarayiye));
			assert_ok!(Welati::appoint_minister(RuntimeOrigin::signed(2), 3, Tiki::WezireParez));
			assert_ok!(Welati::appoint_minister(RuntimeOrigin::signed(2), 4, Tiki::WezireParez));

			let held = pezpallet_tiki::UserTikis::<Test>::get(3);
			assert_eq!(held.iter().filter(|t| **t == Tiki::Xanenişîn).count(), 1);
		});
	}

	#[test]
	fn nobody_can_hand_out_or_strike_a_retirement() {
		ExtBuilder::default().build().execute_with(|| {
			make_citizen(5);
			assert_noop!(
				pezpallet_tiki::Pezpallet::<Test>::grant_tiki(
					RuntimeOrigin::root(),
					5,
					Tiki::Xanenişîn
				),
				pezpallet_tiki::Error::<Test>::SeatedByGovernance
			);
			assert_ok!(pezpallet_tiki::Pezpallet::<Test>::retire(&5, Tiki::Xezinedar));
			assert_noop!(
				pezpallet_tiki::Pezpallet::<Test>::revoke_tiki(
					RuntimeOrigin::root(),
					5,
					Tiki::Xanenişîn
				),
				pezpallet_tiki::Error::<Test>::SeatedByGovernance
			);
		});
	}
}

// ===== THE FOUNDING BODIES AT GENESIS =====
//
// The whole interim state starts in the first block: the President and cabinet through
// `tiki`'s genesis, and the house, its Speaker and the court through this pallet's.

mod founding_bodies_at_genesis {
	use super::*;
	use crate::{
		mock::{holder_of, seat_president},
		DiwanMembers, FirstElectionOwed, FoundingPeriodEnded, GenesisConfig, OpenElection,
		TermEnds,
	};
	use pezframe_support::traits::{BuildGenesisConfig, Hooks};

	fn founding_president() {
		seat_president(1);
		TermEnds::<Test>::remove(ElectionType::Presidential);
	}

	fn qualified(who: u64) {
		make_citizen(who);
		assert_ok!(pezpallet_tiki::Pezpallet::<Test>::internal_grant_role(&who, Tiki::Hiquqnas));
	}

	fn bodies() -> GenesisConfig<Test> {
		GenesisConfig {
			founding_parliament: vec![20, 21, 22],
			founding_speaker: Some(20),
			founding_court_elected: vec![23],
			founding_court_appointed: vec![24],
		}
	}

	fn found() {
		founding_president();
		qualified(24);
		bodies().build();
	}

	#[test]
	fn the_whole_interim_state_sits_in_the_first_block() {
		ExtBuilder::default().build().execute_with(|| {
			found();

			let mut house: Vec<u64> =
				Welati::parliament_members().iter().map(|member| member.account).collect();
			house.sort();
			assert_eq!(house, vec![20, 21, 22]);
			// Seated now, not queued for the blocks after: there are none before this one.
			assert!(Welati::pending_seat_grants().is_empty());
			for member in [20, 21, 22] {
				assert!(pezpallet_tiki::Pezpallet::<Test>::has_tiki(&member, &Tiki::Parlementer));
				assert_eq!(
					pezpallet_tiki::TikiExpiry::<Test>::get(member, Tiki::Parlementer),
					None
				);
			}
			assert_eq!(holder_of(Tiki::SerokiMeclise), Some(20));

			let bench = DiwanMembers::<Test>::get();
			assert_eq!(bench.len(), 2);
			assert!(bench
				.iter()
				.any(|m| m.account == 23 && m.appointed_by == AppointmentAuthority::Parliament));
			assert!(bench
				.iter()
				.any(|m| m.account == 24 && m.appointed_by == AppointmentAuthority::President(1)));
			for judge in [23, 24] {
				assert!(pezpallet_tiki::Pezpallet::<Test>::has_tiki(&judge, &Tiki::EndameDiwane));
			}

			// And the constitution's invariants hold of it, block after block.
			crate::mock::check_invariants();
			run_to_block(System::block_number() + 5);
		});
	}

	#[test]
	#[should_panic(expected = "the founding Speaker does not sit in the founding house")]
	fn the_founding_speaker_comes_from_the_founding_house() {
		ExtBuilder::default().build().execute_with(|| {
			founding_president();
			GenesisConfig::<Test> { founding_speaker: Some(30), ..bodies() }.build();
		});
	}

	#[test]
	#[should_panic(expected = "needs a founding President")]
	fn the_presidents_half_of_the_court_needs_a_president() {
		ExtBuilder::default().build().execute_with(|| {
			qualified(24);
			bodies().build();
		});
	}

	#[test]
	#[should_panic(expected = "an appointed founding judge cannot take a seat")]
	fn an_appointed_founding_judge_has_to_be_qualified() {
		ExtBuilder::default().build().execute_with(|| {
			founding_president();
			bodies().build();
		});
	}

	#[test]
	fn the_founding_court_waits_for_the_first_elected_house() {
		ExtBuilder::default().build().execute_with(|| {
			found();

			// The founding period over, but the founding house still sits: the court's
			// election is the house's to cast, and this is not the house that casts it.
			FoundingPeriodEnded::<Test>::put(true);
			FirstElectionOwed::<Test>::insert(ElectionType::Parliamentary, ());
			let next = System::block_number() + 1;
			System::set_block_number(next);
			Welati::on_initialize(next);
			assert!(!OpenElection::<Test>::contains_key(ElectionType::ConstitutionalCourt));

			// The first elected house sits: its first business includes the court.
			FirstElectionOwed::<Test>::remove(ElectionType::Parliamentary);
			TermEnds::<Test>::insert(ElectionType::Parliamentary, next + 100_000);
			let next = next + 1;
			System::set_block_number(next);
			Welati::on_initialize(next);
			assert!(OpenElection::<Test>::contains_key(ElectionType::ConstitutionalCourt));
		});
	}

	/// The founding Speaker needs no term only while the founding house sits.
	#[cfg(feature = "try-runtime")]
	#[test]
	#[should_panic(expected = "an elected office is held under no mandate")]
	fn a_founding_speaker_outliving_the_founding_house_is_caught() {
		ExtBuilder::default().build().execute_with(|| {
			found();
			crate::mock::check_invariants();

			FoundingPeriodEnded::<Test>::put(true);
			crate::mock::check_invariants();
		});
	}

	#[test]
	fn the_founding_speaker_leaves_with_the_founding_house() {
		ExtBuilder::default().build().execute_with(|| {
			found();
			// The founding period over, as `end_founding_period` leaves it: both first
			// elections owed, the founding President and house still sitting.
			FoundingPeriodEnded::<Test>::put(true);
			FirstElectionOwed::<Test>::insert(ElectionType::Presidential, ());
			FirstElectionOwed::<Test>::insert(ElectionType::Parliamentary, ());

			let id = Welati::next_election_id();
			assert_ok!(Welati::initiate_election(
				RuntimeOrigin::root(),
				ElectionType::Parliamentary,
				None,
				None,
			));
			// Each endorser speaks for one candidate, so the two draw from separate halves.
			for (candidate, pool) in [(7u64, 1..=55u64), (8u64, 56..=110u64)] {
				let endorsers: Vec<u64> = pool
					.filter(|w| *w != candidate)
					.take(crate::mock::ParliamentaryEndorsements::get() as usize)
					.collect();
				for who in endorsers.iter() {
					assert_ok!(Welati::endorse_candidate(
						RuntimeOrigin::signed(*who),
						id,
						candidate
					));
				}
				assert_ok!(Welati::register_candidate(
					RuntimeOrigin::signed(candidate),
					id,
					None,
					endorsers
				));
			}
			let election = Welati::active_elections(id).unwrap();
			run_to_block(election.voting_start + 1);
			for voter in 1..=60u64 {
				assert_ok!(Welati::cast_vote(RuntimeOrigin::signed(voter), id, vec![7], None));
			}
			run_to_block(election.end_block + 1);
			assert_ok!(Welati::finalize_election(RuntimeOrigin::signed(99), id));

			assert_eq!(holder_of(Tiki::SerokiMeclise), None, "the chair left with the house");
			assert!(
				!pezpallet_tiki::UserTikis::<Test>::get(20).contains(&Tiki::Xanenişîn),
				"a term that ends at an election is not a retirement"
			);
		});
	}
}

// === Y12: an office that carries standing takes the President and the house ===
//
// Standing is the divisor of every reward, and a Noter's attestation is what the register
// relies on. Decided (Serok, 2026-10-21): such an appointment is the President's yes and
// the house's. Before this a Noter was the President's signature alone.
mod standing_takes_the_house {
	use super::*;

	fn reason() -> BoundedVec<u8, pezframe_support::traits::ConstU32<1000>> {
		b"Qualified candidate".to_vec().try_into().unwrap()
	}

	fn holds(who: u64, tiki: Tiki) -> bool {
		pezpallet_tiki::UserTikis::<Test>::get(who).contains(&tiki)
	}

	#[test]
	fn the_presidents_own_name_goes_straight_to_the_house() {
		ExtBuilder::default().build().execute_with(|| {
			seat_the_two_bodies();
			make_citizen(2);
			assert_ok!(Welati::nominate_official(
				RuntimeOrigin::signed(SEROK),
				2,
				OfficialRole::Noter,
				reason()
			));
			assert_eq!(
				crate::AppointmentProcesses::<Test>::get(0).unwrap().status,
				AppointmentStatus::WaitingParliamentaryApproval
			);
			// His signature again seats nobody.
			assert_noop!(
				Welati::approve_appointment(RuntimeOrigin::signed(SEROK), 0),
				Error::<Test>::AppointmentAlreadyProcessed
			);
			assert!(!holds(2, Tiki::Noter));

			assert_ok!(Welati::confirm_appointment(RuntimeOrigin::signed(MP), 0));
			assert!(holds(2, Tiki::Noter));
		});
	}

	#[test]
	fn a_ministers_name_goes_to_the_president_and_then_the_house() {
		ExtBuilder::default().build().execute_with(|| {
			seat_the_two_bodies();
			let minister = 30u64;
			make_citizen(minister);
			assert_ok!(pezpallet_tiki::Pezpallet::<Test>::internal_grant_role(
				&minister,
				Tiki::WezireDad
			));
			make_citizen(2);
			assert_ok!(Welati::nominate_official(
				RuntimeOrigin::signed(minister),
				2,
				OfficialRole::Noter,
				reason()
			));
			assert_eq!(
				crate::AppointmentProcesses::<Test>::get(0).unwrap().status,
				AppointmentStatus::WaitingPresidentialApproval
			);
			// The house cannot skip the President.
			assert_noop!(
				Welati::confirm_appointment(RuntimeOrigin::signed(MP), 0),
				Error::<Test>::AppointmentAlreadyProcessed
			);

			assert_ok!(Welati::approve_appointment(RuntimeOrigin::signed(SEROK), 0));
			assert!(!holds(2, Tiki::Noter));
			assert_eq!(
				crate::AppointmentProcesses::<Test>::get(0).unwrap().status,
				AppointmentStatus::WaitingParliamentaryApproval
			);
			System::assert_last_event(
				WelatiEvent::AppointmentSentToParliament {
					process_id: 0,
					approver: SEROK,
					nominee: 2,
					role: OfficialRole::Noter,
				}
				.into(),
			);

			assert_ok!(Welati::confirm_appointment(RuntimeOrigin::signed(MP), 0));
			assert!(holds(2, Tiki::Noter));
		});
	}

	#[test]
	fn the_house_cannot_waive_itself_for_an_office_that_carries_standing() {
		ExtBuilder::default().build().execute_with(|| {
			seat_the_two_bodies();
			assert_noop!(
				Welati::set_confirmation_requirement(
					RuntimeOrigin::signed(MP),
					OfficialRole::Noter,
					false
				),
				Error::<Test>::ConfirmationCannotBeWaived
			);
			assert!(Welati::confirmation_is_required(&OfficialRole::Noter));
			// An office that adds nothing to standing is still the legislature's to move.
			assert_ok!(Welati::set_confirmation_requirement(
				RuntimeOrigin::signed(MP),
				OfficialRole::Xezinedar,
				false
			));
			assert!(!Welati::confirmation_is_required(&OfficialRole::Xezinedar));
		});
	}
}

/// A release reads its proposal's status, so the proposal outlives the release.
#[test]
fn a_proposal_a_presale_still_reads_cannot_be_cleared() {
	ExtBuilder::default().build().execute_with(|| {
		seat_the_finance_minister();
		assert_ok!(Welati::propose_presale(
			RuntimeOrigin::signed(MINISTER),
			PresaleVerb::Locked { months: 6 },
			BUYER,
			1_000,
			b"terms".to_vec()
		));
		let vote_id = PresaleProposals::<Test>::get(0).unwrap().vote_id;
		carry_the_vote(vote_id);

		assert_noop!(
			Welati::clear_proposal_records(RuntimeOrigin::signed(OUTSIDER), vote_id, 1_000),
			Error::<Test>::ProposalHeldByPresale
		);

		// Once the release is settled the proposal is an ordinary finished one.
		assert_ok!(Welati::cancel_presale(RuntimeOrigin::signed(MINISTER), 0));
		assert_ok!(Welati::clear_proposal_records(RuntimeOrigin::signed(OUTSIDER), vote_id, 1_000));
		assert!(Welati::active_proposals(vote_id).is_none());
	});
}

// Audit 2026-12-17, GOV-1 and GOV-2, from the auditor's proofs with the outcome reversed.
mod audit2_gov {
	use super::*;
	use crate::{mock::System, OpenElection};
	use pezpallet_identity_kyc::types::CitizenNftProvider;
	use pezpallet_tiki::Tiki;

	fn gather(id: u32, candidate: u64, count: u32) -> Vec<u64> {
		let mut endorsers = Vec::new();
		for who in (1..=110u64).filter(|w| *w != candidate).take(count as usize) {
			assert_ok!(Welati::endorse_candidate(RuntimeOrigin::signed(who), id, candidate));
			endorsers.push(who);
		}
		endorsers
	}

	/// What `identity_kyc::renounce_citizenship` does in the runtime.
	fn leave_citizenship(who: u64) {
		assert_ok!(<pezpallet_tiki::Pezpallet<Test> as CitizenNftProvider<u64>>::burn_citizen_nft(
			&who
		));
		<Welati as pezpallet_identity_kyc::types::OnCitizenshipRenounced<u64>>::on_citizenship_renounced(&who);
	}

	/// A leading candidate who leaves the register before the count used to make the count
	/// fail for ever, the election stay open and the office never be contested again.
	#[test]
	fn a_winner_who_left_the_register_does_not_hold_the_election_open() {
		ExtBuilder::default().build().execute_with(|| {
			System::set_block_number(1);
			for who in 1..=110u64 {
				make_citizen(who);
			}
			let id = Welati::next_election_id();
			assert_ok!(Welati::initiate_election(
				RuntimeOrigin::root(),
				ElectionType::Presidential,
				None,
				None
			));
			let winner = 7u64;
			let endorsers = gather(id, winner, crate::mock::PresidentialEndorsements::get());
			assert_ok!(Welati::register_candidate(
				RuntimeOrigin::signed(winner),
				id,
				None,
				endorsers
			));
			let election = Welati::active_elections(id).unwrap();
			run_to_block(election.voting_start + 1);
			for voter in 1..=60u64 {
				assert_ok!(Welati::cast_vote(RuntimeOrigin::signed(voter), id, vec![winner], None));
			}
			run_to_block(election.end_block + 1);
			leave_citizenship(winner);

			assert_ok!(Welati::finalize_election(RuntimeOrigin::signed(99), id));
			assert_eq!(OpenElection::<Test>::get(ElectionType::Presidential), None);
			assert_ne!(
				pezpallet_tiki::Pezpallet::<Test>::current_holder(&Tiki::Serok),
				Some(winner)
			);
		});
	}

	/// Ayes from members who have since left the house no longer count.
	#[test]
	fn the_ayes_of_departed_members_do_not_carry_a_budget() {
		ExtBuilder::default().build().execute_with(|| {
			System::set_block_number(1);
			add_parliament_member(1);
			let id = Welati::next_proposal_id();
			assert_ok!(Welati::submit_proposal(
				RuntimeOrigin::signed(1),
				b"Budget".to_vec().try_into().unwrap(),
				b"x".to_vec().try_into().unwrap(),
				CollectiveDecisionType::ParliamentSimpleMajority,
				ProposalPriority::Normal,
				Some(1_000_000),
			));
			let p = Welati::active_proposals(id).unwrap();
			run_to_block(p.voting_starts_at + 1);
			let threshold = p.threshold as u64;
			for m in 1..=60u64 {
				add_parliament_member(m);
				assert_ok!(Welati::vote_on_proposal(
					RuntimeOrigin::signed(m),
					id,
					VoteChoice::Aye,
					None
				));
			}
			for m in 1..=60u64 {
				assert_ok!(pezpallet_tiki::Pezpallet::<Test>::internal_revoke_role(
					&m,
					Tiki::Parlementer
				));
			}
			for m in 1001..=(1000 + threshold - 60) {
				add_parliament_member(m);
				assert_ok!(Welati::vote_on_proposal(
					RuntimeOrigin::signed(m),
					id,
					VoteChoice::Aye,
					None
				));
			}
			assert_noop!(
				Welati::finalize_proposal(RuntimeOrigin::signed(99), id),
				Error::<Test>::ProposalStillOpen
			);
			assert_eq!(crate::ApprovedBudget::<Test>::get(), 0);
		});
	}
}

// Audit 2026-12-22, GOV-1.
mod a_runoff_needs_two {
	use super::*;
	use crate::{ActiveElections, OpenElection};

	/// Two candidates; the leader leaves the register after the votes are cast. The one who
	/// remains is short of a majority of every valid vote, and a runoff cannot be held between
	/// one name: asking for it failed the count for ever and left the office's election open.
	#[test]
	fn the_candidate_left_standing_alone_is_elected() {
		ExtBuilder::default().build().execute_with(|| {
			assert_ok!(Welati::initiate_election(
				RuntimeOrigin::root(),
				ElectionType::Presidential,
				None,
				None,
			));
			for (candidate, endorsers) in [(1u64, 200..=299u64), (2, 300..=399)] {
				let endorsers = endorsed_by(0, candidate, endorsers.collect());
				assert_ok!(Welati::register_candidate(
					RuntimeOrigin::signed(candidate),
					0,
					None,
					endorsers
				));
			}
			let election = Welati::active_elections(0).unwrap();
			run_to_block(election.voting_start + 1);
			// 35 for candidate 1 and 25 for candidate 2, of the mock's 110 citizens.
			for voter in 1000..1060u64 {
				let choice = if voter < 1035 { 1 } else { 2 };
				assert_ok!(Welati::cast_vote(RuntimeOrigin::signed(voter), 0, vec![choice], None));
			}
			// What leaving the register does that the count reads.
			pezpallet_tiki::CitizenNft::<Test>::remove(1u64);

			run_to_block(election.end_block + 1);
			assert_ok!(Welati::finalize_election(RuntimeOrigin::signed(99), 0));

			assert_eq!(ActiveElections::<Test>::get(0).unwrap().status, ElectionStatus::Completed);
			assert!(ActiveElections::<Test>::get(1).is_none(), "no runoff of one");
			assert_eq!(OpenElection::<Test>::get(ElectionType::Presidential), None);
			assert_eq!(pezpallet_tiki::TikiHolder::<Test>::get(Tiki::Serok), Some(2));
		});
	}
}
