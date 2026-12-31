// This file is part of PezkuwiChain.

// Copyright (C) Dijital Kurdistan Tech Institute
// SPDX-License-Identifier: Apache-2.0

//! Tests for pezpallet-staking-score.
//! All tests use receive_staking_details to populate CachedStakingDetails,
//! mirroring the real People Chain architecture.

use crate::{
	mock::*, CachedStakingDetails, Error, Event, NoterBonds, PendingStakingDetails,
	StakingScoreProvider, StakingSource, StakingStartBlock, MONTH_IN_BLOCKS, UNITS,
};
use pezframe_support::{assert_noop, assert_ok};

const USER_STASH: AccountId = 10;

// ============================================================================
// Basic Score Calculation
// ============================================================================

#[test]
fn zero_stake_should_return_zero_score() {
	ExtBuilder.build_and_execute(|| {
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 0);
	});
}

#[test]
fn score_is_calculated_correctly_without_time_tracking() {
	ExtBuilder.build_and_execute(|| {
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::RelayChain,
			50 * UNITS,
			0,
			0
		));

		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 20);
	});
}

#[test]
fn start_score_tracking_works_and_enables_duration_multiplier() {
	ExtBuilder.build_and_execute(|| {
		let initial_block = 10u64;
		System::set_block_number(initial_block);

		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::RelayChain,
			500 * UNITS,
			0,
			0
		));

		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));

		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 40);

		// After 4 months: 40 * 1.4 = 56
		let target_block_4m = initial_block + (4 * MONTH_IN_BLOCKS) as u64;
		System::set_block_number(target_block_4m);

		let (score_4m, duration_4m) = StakingScore::get_staking_score(&USER_STASH);
		assert_eq!(duration_4m, target_block_4m - initial_block);
		assert_eq!(score_4m, 56);

		// After 13 months: 40 * 2.0 = 80
		let target_block_13m = initial_block + (13 * MONTH_IN_BLOCKS) as u64;
		System::set_block_number(target_block_13m);

		let (score_13m, duration_13m) = StakingScore::get_staking_score(&USER_STASH);
		assert_eq!(duration_13m, target_block_13m - initial_block);
		assert_eq!(score_13m, 80);
	});
}

#[test]
fn get_staking_score_works_without_explicit_tracking() {
	ExtBuilder.build_and_execute(|| {
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::RelayChain,
			751 * UNITS,
			0,
			0
		));

		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 50);

		// Even after time passes, score stays the same without tracking
		System::set_block_number(1_000_000_000);
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 50);
	});
}

// ============================================================================
// Amount-Based Scoring Tiers
// ============================================================================

#[test]
fn amount_score_boundary_100_hez() {
	ExtBuilder.build_and_execute(|| {
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::RelayChain,
			100 * UNITS,
			0,
			0
		));

		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 20);
	});
}

#[test]
fn amount_score_boundary_250_hez() {
	ExtBuilder.build_and_execute(|| {
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::RelayChain,
			250 * UNITS,
			0,
			0
		));

		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 30);
	});
}

#[test]
fn amount_score_boundary_750_hez() {
	ExtBuilder.build_and_execute(|| {
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::RelayChain,
			750 * UNITS,
			0,
			0
		));

		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 40);
	});
}

#[test]
fn score_capped_at_100() {
	ExtBuilder.build_and_execute(|| {
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::RelayChain,
			1000 * UNITS,
			0,
			0
		));

		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));

		// After 12+ months: 50 * 2.0 = 100 (capped)
		System::set_block_number((12 * MONTH_IN_BLOCKS + 1) as u64);

		let (score, _) = StakingScore::get_staking_score(&USER_STASH);
		assert_eq!(score, 100);
	});
}

// ============================================================================
// Duration Multiplier Tests
// ============================================================================

#[test]
fn duration_multiplier_1_month() {
	ExtBuilder.build_and_execute(|| {
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::RelayChain,
			500 * UNITS,
			0,
			0
		));

		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));

		System::set_block_number((MONTH_IN_BLOCKS + 1) as u64);

		// 40 * 1.2 = 48
		let (score, _) = StakingScore::get_staking_score(&USER_STASH);
		assert_eq!(score, 48);
	});
}

#[test]
fn duration_multiplier_6_months() {
	ExtBuilder.build_and_execute(|| {
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::RelayChain,
			500 * UNITS,
			0,
			0
		));

		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));

		System::set_block_number((6 * MONTH_IN_BLOCKS + 1) as u64);

		// 40 * 1.7 = 68
		let (score, _) = StakingScore::get_staking_score(&USER_STASH);
		assert_eq!(score, 68);
	});
}

#[test]
fn duration_multiplier_progression() {
	ExtBuilder.build_and_execute(|| {
		let base_block = 100u64;
		System::set_block_number(base_block);

		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::RelayChain,
			100 * UNITS,
			0,
			0
		));

		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));

		// Start: 20 * 1.0 = 20
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 20);

		// After 3 months: 20 * 1.4 = 28
		System::set_block_number(base_block + (3 * MONTH_IN_BLOCKS) as u64);
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 28);

		// After 12 months: 20 * 2.0 = 40
		System::set_block_number(base_block + (12 * MONTH_IN_BLOCKS) as u64);
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 40);
	});
}

// ============================================================================
// start_score_tracking Extrinsic Tests
// ============================================================================

#[test]
fn start_tracking_works_without_stake() {
	ExtBuilder.build_and_execute(|| {
		// Opt-in without any cached staking data — should succeed.
		// Bot + noter will submit staking data later.
		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));

		// StakingStartBlock is set, but score is 0 (no cached data yet).
		assert!(StakingStartBlock::<Test>::get(USER_STASH).is_some());
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 0);
	});
}

#[test]
fn start_tracking_fails_if_already_started() {
	ExtBuilder.build_and_execute(|| {
		// First opt-in succeeds (no stake needed).
		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));

		// Second attempt fails.
		assert_noop!(
			StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)),
			Error::<Test>::TrackingAlreadyStarted
		);
	});
}

#[test]
fn start_tracking_emits_event() {
	ExtBuilder.build_and_execute(|| {
		System::set_block_number(1);

		// Opt-in without stake — event should still fire.
		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));

		let events = System::events();
		assert!(events.iter().any(|event| {
			matches!(event.event, RuntimeEvent::StakingScore(Event::ScoreTrackingStarted { .. }))
		}));
	});
}

#[test]
fn start_tracking_works_with_only_asset_hub_stake() {
	ExtBuilder.build_and_execute(|| {
		System::set_block_number(1);

		// Only Asset Hub stake, no Relay Chain stake
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::AssetHub,
			500 * UNITS,
			3,
			0
		));

		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 40);
	});
}

// ============================================================================
// receive_staking_details Tests
// ============================================================================

#[test]
fn receive_staking_details_rejects_non_noter() {
	ExtBuilder.build_and_execute(|| {
		// Regular user (not noter) cannot submit staking details.
		assert_noop!(
			StakingScore::receive_staking_details(
				RuntimeOrigin::signed(USER_STASH),
				USER_STASH,
				StakingSource::RelayChain,
				100 * UNITS,
				0,
				0
			),
			Error::<Test>::NotAuthorized
		);
	});
}

#[test]
fn receive_staking_details_emits_event() {
	ExtBuilder.build_and_execute(|| {
		System::set_block_number(1);

		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::AssetHub,
			500 * UNITS,
			2,
			1
		));

		let events = System::events();
		assert!(events.iter().any(|event| {
			matches!(event.event, RuntimeEvent::StakingScore(Event::StakingDetailsReceived { .. }))
		}));
	});
}

#[test]
fn receive_staking_details_overwrites_same_source() {
	ExtBuilder.build_and_execute(|| {
		// First: 100 HEZ from Relay
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::RelayChain,
			100 * UNITS,
			0,
			0
		));
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 20);

		// Update same source to 300 HEZ
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::RelayChain,
			300 * UNITS,
			0,
			0
		));
		// 300 HEZ is in 250-750 tier = 40 points
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 40);
	});
}

// ============================================================================
// Dual-Source Aggregation Tests (NEW)
// ============================================================================

#[test]
fn relay_and_asset_hub_stake_aggregated() {
	ExtBuilder.build_and_execute(|| {
		// Relay Chain: 200 HEZ
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::RelayChain,
			200 * UNITS,
			0,
			0
		));

		// Asset Hub: 300 HEZ
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::AssetHub,
			300 * UNITS,
			1,
			0
		));

		// Total: 500 HEZ -> 250-750 tier -> 40 points
		let (score, _) = StakingScore::get_staking_score(&USER_STASH);
		assert_eq!(score, 40);
	});
}

#[test]
fn single_source_update_changes_aggregate() {
	ExtBuilder.build_and_execute(|| {
		// Relay: 100 HEZ -> <=100 tier -> 20 points
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::RelayChain,
			100 * UNITS,
			0,
			0
		));
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 20);

		// Add Asset Hub: 60 HEZ -> total 160 HEZ -> 101-250 tier -> 30 points
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::AssetHub,
			60 * UNITS,
			0,
			0
		));
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 30);
	});
}

#[test]
fn dual_source_with_duration_multiplier() {
	ExtBuilder.build_and_execute(|| {
		let base_block = 100u64;
		System::set_block_number(base_block);

		// Relay: 200 HEZ + Asset Hub: 300 HEZ = 500 HEZ -> 40 base
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::RelayChain,
			200 * UNITS,
			0,
			0
		));
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::AssetHub,
			300 * UNITS,
			1,
			0
		));

		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 40);

		// After 6 months: 40 * 1.7 = 68
		System::set_block_number(base_block + (6 * MONTH_IN_BLOCKS) as u64);
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 68);
	});
}

// ============================================================================
// Multiple Users and Edge Cases
// ============================================================================

#[test]
fn multiple_users_independent_scores() {
	ExtBuilder.build_and_execute(|| {
		let user1 = USER_STASH;
		let user2 = 20;

		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			user1,
			StakingSource::RelayChain,
			100 * UNITS,
			0,
			0
		));

		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			user2,
			StakingSource::AssetHub,
			500 * UNITS,
			2,
			0
		));

		// User2 starts tracking
		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(user2)));

		assert_eq!(StakingScore::get_staking_score(&user1).0, 20);
		assert_eq!(StakingScore::get_staking_score(&user2).0, 40);

		// Advance time
		System::set_block_number((3 * MONTH_IN_BLOCKS) as u64);

		// User1 unchanged (no tracking)
		assert_eq!(StakingScore::get_staking_score(&user1).0, 20);

		// User2 increased (40 * 1.4 = 56)
		assert_eq!(StakingScore::get_staking_score(&user2).0, 56);
	});
}

#[test]
fn duration_returned_correctly() {
	ExtBuilder.build_and_execute(|| {
		let start_block = 100u64;
		System::set_block_number(start_block);

		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::RelayChain,
			100 * UNITS,
			0,
			0
		));

		// Without tracking, duration should be 0
		let (_, duration) = StakingScore::get_staking_score(&USER_STASH);
		assert_eq!(duration, 0);

		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));

		// After 5 months
		let target_block = start_block + (5 * MONTH_IN_BLOCKS) as u64;
		System::set_block_number(target_block);

		let (_, duration) = StakingScore::get_staking_score(&USER_STASH);
		assert_eq!(duration, target_block - start_block);
	});
}

// ============================================================================
// Noter Authorization Tests
// ============================================================================

const NOTER: AccountId = 99; // MockNoterChecker recognizes 99 as noter

#[test]
fn noter_can_submit_staking_details() {
	ExtBuilder.build_and_execute(|| {
		submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 200 * UNITS, 0, 0);

		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 30);
	});
}

#[test]
fn noter_signed_submission_is_pending_not_immediate() {
	ExtBuilder.build_and_execute(|| {
		System::set_block_number(1);
		ensure_registered(NOTER);
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::signed(NOTER),
			USER_STASH,
			StakingSource::RelayChain,
			200 * UNITS,
			0,
			0
		));

		// Not yet effective: sits in PendingStakingDetails, not CachedStakingDetails.
		assert!(CachedStakingDetails::<Test>::get(USER_STASH, StakingSource::RelayChain).is_none());
		assert!(PendingStakingDetails::<Test>::get(USER_STASH, StakingSource::RelayChain).is_some());
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 0);

		let events = System::events();
		assert!(events.iter().any(|event| {
			matches!(event.event, RuntimeEvent::StakingScore(Event::StakingDetailsPending { .. }))
		}));
	});
}

#[test]
fn root_can_still_submit_staking_details() {
	ExtBuilder.build_and_execute(|| {
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::RelayChain,
			200 * UNITS,
			0,
			0
		));

		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 30);
	});
}

// ============================================================================
// Zero-Stake Cleanup Tests
// ============================================================================

#[test]
fn zero_stake_removes_cached_entry() {
	ExtBuilder.build_and_execute(|| {
		// Setup: noter submits 200 HEZ for relay chain
		submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 200 * UNITS, 0, 0);
		assert!(CachedStakingDetails::<Test>::get(USER_STASH, StakingSource::RelayChain).is_some());

		// Zero stake removes the entry
		submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 0u128, 0, 0);
		assert!(CachedStakingDetails::<Test>::get(USER_STASH, StakingSource::RelayChain).is_none());
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 0);
	});
}

#[test]
fn zero_stake_cleans_up_tracking_when_no_stake_remains() {
	ExtBuilder.build_and_execute(|| {
		// User opts in
		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));
		assert!(StakingStartBlock::<Test>::get(USER_STASH).is_some());

		// Noter submits stake
		submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 200 * UNITS, 0, 0);

		// Zero out the only source → StakingStartBlock should be cleaned up
		submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 0u128, 0, 0);
		assert!(StakingStartBlock::<Test>::get(USER_STASH).is_none());
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 0);
	});
}

#[test]
fn zero_stake_one_source_keeps_tracking_if_other_source_has_stake() {
	ExtBuilder.build_and_execute(|| {
		// User opts in
		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));

		// Noter submits stake for both sources
		submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 100 * UNITS, 0, 0);
		submit_and_finalize(NOTER, USER_STASH, StakingSource::AssetHub, 150 * UNITS, 0, 0);
		// Total 250 HEZ → tier 30
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 30);

		// Zero out relay chain only
		submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 0u128, 0, 0);

		// Tracking preserved (AssetHub still has stake)
		assert!(StakingStartBlock::<Test>::get(USER_STASH).is_some());
		// 150 HEZ → tier 30
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 30);
	});
}

// ============================================================================
// Full Workflow Simulation (Plan Scenarios)
// ============================================================================

#[test]
fn full_workflow_ali_scenario() {
	ExtBuilder.build_and_execute(|| {
		let ali = USER_STASH;

		// 1. Ali opts in at block 1000
		System::set_block_number(1000);
		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(ali)));
		assert_eq!(StakingScore::get_staking_score(&ali).0, 0); // No data yet

		// 2. Bot + noter submit Ali's 200 HEZ relay stake
		submit_and_finalize(NOTER, ali, StakingSource::RelayChain, 200 * UNITS, 0, 0);
		// 200 HEZ → tier 30, duration < 1 month → x1.0 → 30
		assert_eq!(StakingScore::get_staking_score(&ali).0, 30);

		// 3. After 28 days → still < 1 month → x1.0 → 30
		System::set_block_number(1000 + 28 * 24 * 60 * 5);
		assert_eq!(StakingScore::get_staking_score(&ali).0, 30);
	});
}

#[test]
fn full_workflow_bob_unbond_scenario() {
	ExtBuilder.build_and_execute(|| {
		let bob = 20;

		// Bob opts in and has stake
		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(bob)));
		submit_and_finalize(NOTER, bob, StakingSource::RelayChain, 200 * UNITS, 0, 0);
		assert_eq!(StakingScore::get_staking_score(&bob).0, 30);

		// Bob unbonds → noter reports zero
		submit_and_finalize(NOTER, bob, StakingSource::RelayChain, 0u128, 0, 0);

		// Score = 0, tracking cleaned up
		assert_eq!(StakingScore::get_staking_score(&bob).0, 0);
		assert!(StakingStartBlock::<Test>::get(bob).is_none());
	});
}

#[test]
fn full_workflow_charlie_dual_chain_partial_unbond() {
	ExtBuilder.build_and_execute(|| {
		let charlie = 30;
		System::set_block_number(500);

		// Charlie opts in
		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(charlie)));

		// Noter submits both sources: 100 relay + 150 asset hub = 250 HEZ
		submit_and_finalize(NOTER, charlie, StakingSource::RelayChain, 100 * UNITS, 0, 0);
		// A stake that grew keeps only its share of the time behind it, so this second,
		// stake-increasing submission moves StakingStartBlock — read it back.
		submit_and_finalize(NOTER, charlie, StakingSource::AssetHub, 150 * UNITS, 0, 0);
		// 250 HEZ → tier 30
		assert_eq!(StakingScore::get_staking_score(&charlie).0, 30);
		let effective_start = StakingStartBlock::<Test>::get(charlie).unwrap();

		// Charlie unbonds from Relay Chain
		submit_and_finalize(NOTER, charlie, StakingSource::RelayChain, 0u128, 0, 0);

		// Relay entry removed, Asset Hub remains
		assert!(CachedStakingDetails::<Test>::get(charlie, StakingSource::RelayChain).is_none());
		assert!(CachedStakingDetails::<Test>::get(charlie, StakingSource::AssetHub).is_some());
		// Tracking preserved, unaffected by the zero-stake unbond above
		// (the guard only fires on stake *increases*, not removals).
		assert_eq!(StakingStartBlock::<Test>::get(charlie), Some(effective_start));
		// 150 HEZ → tier 30 (still in 101-250 range)
		assert_eq!(StakingScore::get_staking_score(&charlie).0, 30);

		// After 3 months from the effective start: 30 * 1.4 = 42
		System::set_block_number(effective_start + (3 * MONTH_IN_BLOCKS) as u64);
		assert_eq!(StakingScore::get_staking_score(&charlie).0, 42);

		// Charlie unbonds from Asset Hub too → fully zeroed
		submit_and_finalize(NOTER, charlie, StakingSource::AssetHub, 0u128, 0, 0);
		assert!(StakingStartBlock::<Test>::get(charlie).is_none());
		assert_eq!(StakingScore::get_staking_score(&charlie).0, 0);
	});
}

// ============================================================================
// E2E: Duration Counts from Opt-in, Bounded by the Stake Actually Existing
// ============================================================================

#[test]
fn the_delay_in_getting_the_data_here_is_not_charged_to_the_user() {
	// Staking details arrive through a bot and a noter, so there is always a gap between
	// asking for your time to be counted and the chain being able to see any stake. That gap
	// is the system's, not the user's.
	ExtBuilder.build_and_execute(|| {
		System::set_block_number(100);
		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));

		// The data lands a few blocks later -- ordinary latency, well inside the grace.
		System::set_block_number(150);
		submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 200 * UNITS, 0, 0);

		System::set_block_number(100 + MONTH_IN_BLOCKS as u64);
		let (score, duration) = StakingScore::get_staking_score(&USER_STASH);

		// Counted from the opt-in at 100, not from when the message arrived.
		assert_eq!(duration, MONTH_IN_BLOCKS as u64);
		assert_eq!(score, 36); // 30 * 1.2
	});
}

#[test]
fn time_is_never_credited_for_longer_than_there_has_been_a_stake() {
	// The other half of the rule, and the reason it exists: opting in on an empty account,
	// waiting a year and then staking would otherwise collect the twelve-month multiplier the
	// moment the funds landed. Nothing was held for those twelve months.
	ExtBuilder.build_and_execute(|| {
		System::set_block_number(100);
		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));

		// A year passes with no stake at all.
		System::set_block_number(100 + 12 * MONTH_IN_BLOCKS as u64);
		submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 200 * UNITS, 0, 0);

		let (score, duration) = StakingScore::get_staking_score(&USER_STASH);

		// Credited with the grace and the handful of blocks the stake has existed for --
		// not with the year of holding nothing.
		assert!(duration <= OracleGracePeriod::get() + DISPUTE_WINDOW, "the year was banked");
		assert_eq!(score, 30, "the multiplier was collected without holding anything");
	});
}

#[test]
fn a_stake_that_stays_earns_its_multiplier_in_time() {
	// The cap bites only while the stake is young. Once it has genuinely been held, the
	// opt-in anchor is what counts again.
	ExtBuilder.build_and_execute(|| {
		System::set_block_number(100);
		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));
		System::set_block_number(150);
		submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 200 * UNITS, 0, 0);

		System::set_block_number(150 + 12 * MONTH_IN_BLOCKS as u64);
		let (score, _) = StakingScore::get_staking_score(&USER_STASH);
		assert_eq!(score, 60); // 30 * 2.0
	});
}

// ============================================================================
// E2E: Re-opt-in After Full Unbond
// ============================================================================

#[test]
fn re_optin_after_full_unbond() {
	ExtBuilder.build_and_execute(|| {
		// Phase 1: opt-in + stake + score
		System::set_block_number(100);
		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));
		submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 200 * UNITS, 0, 0);
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 30);

		// Phase 2: full unbond → cleanup
		submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 0u128, 0, 0);
		assert!(StakingStartBlock::<Test>::get(USER_STASH).is_none());

		// Phase 3: re-opt-in at block 1000 (fresh start)
		System::set_block_number(1000);
		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));
		assert_eq!(StakingStartBlock::<Test>::get(USER_STASH), Some(1000));

		// Phase 4: new stake data
		submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 500 * UNITS, 0, 0);
		// 500 HEZ → tier 40, duration from block 1000
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 40);

		// After 6 months from re-opt-in: 40 * 1.7 = 68
		System::set_block_number(1000 + (6 * MONTH_IN_BLOCKS) as u64);
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 68);
	});
}

// ============================================================================
// E2E: Noter Batch (Multiple Users in Sequence)
// ============================================================================

#[test]
fn noter_batch_multiple_users() {
	ExtBuilder.build_and_execute(|| {
		let user1: AccountId = 10;
		let user2: AccountId = 20;
		let user3: AccountId = 30;

		// All users opt in
		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(user1)));
		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(user2)));
		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(user3)));

		// Noter submits batch: different amounts for each user
		submit_and_finalize(NOTER, user1, StakingSource::RelayChain, 50 * UNITS, 0, 0); // tier 20
		submit_and_finalize(NOTER, user2, StakingSource::RelayChain, 200 * UNITS, 0, 0); // tier 30
		submit_and_finalize(NOTER, user3, StakingSource::AssetHub, 800 * UNITS, 0, 0); // tier 50

		assert_eq!(StakingScore::get_staking_score(&user1).0, 20);
		assert_eq!(StakingScore::get_staking_score(&user2).0, 30);
		assert_eq!(StakingScore::get_staking_score(&user3).0, 50);
	});
}

// ============================================================================
// E2E: Data Submitted Without Opt-in (No StakingStartBlock)
// ============================================================================

#[test]
fn data_without_optin_still_cached_but_no_duration() {
	ExtBuilder.build_and_execute(|| {
		System::set_block_number(100);

		// Noter submits data for user who hasn't opted in
		submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 300 * UNITS, 0, 0);

		// Data is cached → score is base tier only (no duration)
		assert!(CachedStakingDetails::<Test>::get(USER_STASH, StakingSource::RelayChain).is_some());
		assert!(StakingStartBlock::<Test>::get(USER_STASH).is_none());
		// 300 HEZ → tier 40, no duration multiplier
		let (score, duration) = StakingScore::get_staking_score(&USER_STASH);
		assert_eq!(score, 40);
		assert_eq!(duration, 0);

		// Time passes without opt-in → no duration benefit
		System::set_block_number(100 + (12 * MONTH_IN_BLOCKS) as u64);
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 40);

		// User finally opts in → duration starts NOW
		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));
		assert_eq!(
			StakingStartBlock::<Test>::get(USER_STASH),
			Some(100 + (12 * MONTH_IN_BLOCKS) as u64)
		);
		// Still x1.0 because just started
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 40);
	});
}

// ============================================================================
// Edge Cases: Exact Tier Boundaries
// ============================================================================

#[test]
fn tier_boundary_101_hez() {
	ExtBuilder.build_and_execute(|| {
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::RelayChain,
			101 * UNITS,
			0,
			0
		));
		// 101 > 100 → tier 30
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 30);
	});
}

#[test]
fn tier_boundary_251_hez() {
	ExtBuilder.build_and_execute(|| {
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::RelayChain,
			251 * UNITS,
			0,
			0
		));
		// 251 > 250 → tier 40
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 40);
	});
}

#[test]
fn tier_boundary_751_hez() {
	ExtBuilder.build_and_execute(|| {
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::RelayChain,
			751 * UNITS,
			0,
			0
		));
		// 751 > 750 → tier 50
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 50);
	});
}

#[test]
fn sub_unit_stake_rounds_to_zero() {
	ExtBuilder.build_and_execute(|| {
		// Less than 1 HEZ (sub-UNITS)
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::RelayChain,
			UNITS / 2, // 0.5 HEZ
			0,
			0
		));
		// staked_hez = 0.5 / 1 = 0 (integer division) → score 0
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 0);
	});
}

#[test]
fn exactly_one_hez_returns_tier_20() {
	ExtBuilder.build_and_execute(|| {
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::RelayChain,
			UNITS, // 1 HEZ
			0,
			0
		));
		// 1 HEZ ≤ 100 → tier 20
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 20);
	});
}

// ============================================================================
// Edge Cases: Unsigned Origin Rejection
// ============================================================================

#[test]
fn unsigned_origin_rejected_for_start_tracking() {
	ExtBuilder.build_and_execute(|| {
		assert_noop!(
			StakingScore::start_score_tracking(RuntimeOrigin::none()),
			pezsp_runtime::DispatchError::BadOrigin
		);
	});
}

#[test]
fn unsigned_origin_rejected_for_receive_details() {
	ExtBuilder.build_and_execute(|| {
		assert_noop!(
			StakingScore::receive_staking_details(
				RuntimeOrigin::none(),
				USER_STASH,
				StakingSource::RelayChain,
				100 * UNITS,
				0,
				0
			),
			pezsp_runtime::DispatchError::BadOrigin
		);
	});
}

// ============================================================================
// Edge Cases: Zero-Stake Events
// ============================================================================

#[test]
fn zero_stake_emits_event_with_zero_amount() {
	ExtBuilder.build_and_execute(|| {
		System::set_block_number(1);

		// Setup
		submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 200 * UNITS, 0, 0);

		// Zero-stake
		submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 0u128, 0, 0);

		let events = System::events();
		// Last event should be StakingDetailsReceived with amount 0
		let last_staking_event = events
			.iter()
			.rev()
			.find(|e| {
				matches!(e.event, RuntimeEvent::StakingScore(Event::StakingDetailsReceived { .. }))
			})
			.expect("should have StakingDetailsReceived event");

		match &last_staking_event.event {
			RuntimeEvent::StakingScore(Event::StakingDetailsReceived { staked_amount, .. }) => {
				assert_eq!(*staked_amount, 0u128)
			},
			_ => panic!("wrong event type"),
		}
	});
}

// ============================================================================
// Edge Cases: Noter Overwrites Previous Noter Submission
// ============================================================================

#[test]
fn noter_overwrites_previous_submission() {
	ExtBuilder.build_and_execute(|| {
		// First submission: 100 HEZ
		submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 100 * UNITS, 5, 2);
		let details =
			CachedStakingDetails::<Test>::get(USER_STASH, StakingSource::RelayChain).unwrap();
		assert_eq!(details.staked_amount, 100 * UNITS);
		assert_eq!(details.nominations_count, 5);
		assert_eq!(details.unlocking_chunks_count, 2);

		// Second submission: updated values
		submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 300 * UNITS, 10, 1);
		let details =
			CachedStakingDetails::<Test>::get(USER_STASH, StakingSource::RelayChain).unwrap();
		assert_eq!(details.staked_amount, 300 * UNITS);
		assert_eq!(details.nominations_count, 10);
		assert_eq!(details.unlocking_chunks_count, 1);
	});
}

// ============================================================================
// Storage Integrity: Zero-stake Does Not Create Ghost Entries
// ============================================================================

#[test]
fn zero_stake_for_nonexistent_source_is_noop() {
	ExtBuilder.build_and_execute(|| {
		// Zero-stake for a source that was never set — should be a no-op
		submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 0u128, 0, 0);

		// No ghost entries
		assert!(CachedStakingDetails::<Test>::get(USER_STASH, StakingSource::RelayChain).is_none());
		assert!(StakingStartBlock::<Test>::get(USER_STASH).is_none());
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 0);
	});
}

// ============================================================================
// Max Score Scenario: Highest Tier + Max Duration
// ============================================================================

#[test]
fn max_score_scenario() {
	ExtBuilder.build_and_execute(|| {
		System::set_block_number(1);

		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));

		// Dual-chain max: 500 relay + 500 asset hub = 1000 HEZ → tier 50
		submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 500 * UNITS, 0, 0);
		// A stake that grew keeps only its share of the time behind it, so this second,
		// stake-increasing submission moves StakingStartBlock: "start" for duration
		// purposes is not block 1. Read it back instead of assuming block 1.
		submit_and_finalize(NOTER, USER_STASH, StakingSource::AssetHub, 500 * UNITS, 0, 0);
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 50);
		let effective_start = StakingStartBlock::<Test>::get(USER_STASH).unwrap();

		// 12+ months → 50 * 2.0 = 100 (capped)
		System::set_block_number(effective_start + (12 * MONTH_IN_BLOCKS) as u64);
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 100);

		// 24 months → still 100 (cap)
		System::set_block_number(effective_start + (24 * MONTH_IN_BLOCKS) as u64);
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 100);
	});
}

// ============================================================================
// Duration Boundary: Exact Month Boundaries
// ============================================================================

#[test]
fn duration_exact_month_boundaries() {
	ExtBuilder.build_and_execute(|| {
		System::set_block_number(0);
		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::RelayChain,
			100 * UNITS, // tier 20
			0,
			0
		));

		// Exactly 1 month - 1 block: still x1.0
		System::set_block_number(MONTH_IN_BLOCKS as u64 - 1);
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 20);

		// Exactly 1 month: x1.2 → 20 * 1.2 = 24
		System::set_block_number(MONTH_IN_BLOCKS as u64);
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 24);

		// Exactly 3 months - 1: still x1.2
		System::set_block_number((3 * MONTH_IN_BLOCKS) as u64 - 1);
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 24);

		// Exactly 3 months: x1.4 → 20 * 1.4 = 28
		System::set_block_number((3 * MONTH_IN_BLOCKS) as u64);
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 28);

		// Exactly 6 months: x1.7 → 20 * 1.7 = 34
		System::set_block_number((6 * MONTH_IN_BLOCKS) as u64);
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 34);

		// Exactly 12 months: x2.0 → 20 * 2.0 = 40
		System::set_block_number((12 * MONTH_IN_BLOCKS) as u64);
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 40);
	});
}

// ============================================================================
// Bonded Noter Registration
// ============================================================================

#[test]
fn unregistered_noter_cannot_submit() {
	ExtBuilder.build_and_execute(|| {
		// NOTER holds the tiki (MockNoterChecker recognizes 99) but has not
		// called register_as_noter — submissions must be rejected.
		assert_noop!(
			StakingScore::receive_staking_details(
				RuntimeOrigin::signed(NOTER),
				USER_STASH,
				StakingSource::RelayChain,
				100 * UNITS,
				0,
				0
			),
			Error::<Test>::NotRegisteredNoter
		);
	});
}

#[test]
fn register_as_noter_reserves_bond() {
	ExtBuilder.build_and_execute(|| {
		System::set_block_number(1);
		let free_before = Balances::free_balance(NOTER);

		assert_ok!(StakingScore::register_as_noter(RuntimeOrigin::signed(NOTER)));

		assert_eq!(NoterBonds::<Test>::get(NOTER), Some(NoterBondAmount::get()));
		assert_eq!(Balances::reserved_balance(NOTER), NoterBondAmount::get());
		assert_eq!(Balances::free_balance(NOTER), free_before - NoterBondAmount::get());

		let events = System::events();
		assert!(events.iter().any(|event| {
			matches!(event.event, RuntimeEvent::StakingScore(Event::NoterRegistered { .. }))
		}));
	});
}

#[test]
fn register_as_noter_rejects_non_tiki_holder() {
	ExtBuilder.build_and_execute(|| {
		// USER_STASH does not hold the Noter tiki per MockNoterChecker.
		assert_noop!(
			StakingScore::register_as_noter(RuntimeOrigin::signed(USER_STASH)),
			Error::<Test>::NotAuthorized
		);
	});
}

#[test]
fn register_as_noter_rejects_double_registration() {
	ExtBuilder.build_and_execute(|| {
		assert_ok!(StakingScore::register_as_noter(RuntimeOrigin::signed(NOTER)));
		assert_noop!(
			StakingScore::register_as_noter(RuntimeOrigin::signed(NOTER)),
			Error::<Test>::AlreadyRegisteredNoter
		);
	});
}

#[test]
fn unregister_as_noter_returns_bond_when_no_pending_activity() {
	ExtBuilder.build_and_execute(|| {
		let free_before = Balances::free_balance(NOTER);
		assert_ok!(StakingScore::register_as_noter(RuntimeOrigin::signed(NOTER)));

		assert_ok!(StakingScore::unregister_as_noter(RuntimeOrigin::signed(NOTER)));

		assert!(NoterBonds::<Test>::get(NOTER).is_none());
		assert_eq!(Balances::reserved_balance(NOTER), 0);
		assert_eq!(Balances::free_balance(NOTER), free_before);
	});
}

#[test]
fn unregister_as_noter_blocked_within_dispute_window() {
	ExtBuilder.build_and_execute(|| {
		System::set_block_number(100);
		ensure_registered(NOTER);
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::signed(NOTER),
			USER_STASH,
			StakingSource::RelayChain,
			100 * UNITS,
			0,
			0
		));

		// Still inside the window: blocked.
		assert_noop!(
			StakingScore::unregister_as_noter(RuntimeOrigin::signed(NOTER)),
			Error::<Test>::PendingSubmissionExists
		);

		// After the window elapses: allowed.
		System::set_block_number(100 + DISPUTE_WINDOW);
		assert_ok!(StakingScore::unregister_as_noter(RuntimeOrigin::signed(NOTER)));
	});
}

#[test]
fn unregister_as_noter_rejects_never_registered() {
	ExtBuilder.build_and_execute(|| {
		assert_noop!(
			StakingScore::unregister_as_noter(RuntimeOrigin::signed(USER_STASH)),
			Error::<Test>::NotRegisteredNoter
		);
	});
}

// ============================================================================
// Dispute Window
// ============================================================================

#[test]
fn finalize_before_window_elapses_fails() {
	ExtBuilder.build_and_execute(|| {
		System::set_block_number(100);
		ensure_registered(NOTER);
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::signed(NOTER),
			USER_STASH,
			StakingSource::RelayChain,
			100 * UNITS,
			0,
			0
		));

		// One block before maturity.
		System::set_block_number(100 + DISPUTE_WINDOW - 1);
		assert_noop!(
			StakingScore::finalize_staking_details(
				RuntimeOrigin::signed(USER_STASH),
				USER_STASH,
				StakingSource::RelayChain
			),
			Error::<Test>::NotYetMatured
		);
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 0);
	});
}

#[test]
fn finalize_is_permissionless() {
	ExtBuilder.build_and_execute(|| {
		System::set_block_number(100);
		ensure_registered(NOTER);
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::signed(NOTER),
			USER_STASH,
			StakingSource::RelayChain,
			100 * UNITS,
			0,
			0
		));

		System::set_block_number(100 + DISPUTE_WINDOW);
		// Finalized by an unrelated bystander account, not the noter or the
		// affected user — anyone may trigger it once matured.
		let bystander = 77;
		assert_ok!(StakingScore::finalize_staking_details(
			RuntimeOrigin::signed(bystander),
			USER_STASH,
			StakingSource::RelayChain
		));
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 20);
	});
}

#[test]
fn finalize_with_nothing_pending_fails() {
	ExtBuilder.build_and_execute(|| {
		assert_noop!(
			StakingScore::finalize_staking_details(
				RuntimeOrigin::signed(USER_STASH),
				USER_STASH,
				StakingSource::RelayChain
			),
			Error::<Test>::NoPendingSubmission
		);
	});
}

#[test]
fn dispute_discards_pending_submission_before_it_takes_effect() {
	ExtBuilder.build_and_execute(|| {
		System::set_block_number(100);
		ensure_registered(NOTER);
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::signed(NOTER),
			USER_STASH,
			StakingSource::RelayChain,
			500 * UNITS,
			0,
			0
		));

		assert_ok!(StakingScore::dispute_staking_details(
			RuntimeOrigin::signed(DISPUTE_MEMBER),
			USER_STASH,
			StakingSource::RelayChain
		));

		// Even well past the window, a disputed submission never takes effect.
		System::set_block_number(100 + DISPUTE_WINDOW * 10);
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 0);
		assert_noop!(
			StakingScore::finalize_staking_details(
				RuntimeOrigin::signed(USER_STASH),
				USER_STASH,
				StakingSource::RelayChain
			),
			Error::<Test>::NoPendingSubmission
		);

		let events = System::events();
		assert!(events.iter().any(|event| {
			matches!(event.event, RuntimeEvent::StakingScore(Event::StakingDetailsDisputed { .. }))
		}));
	});
}

#[test]
fn dispute_rejects_non_dispute_origin() {
	ExtBuilder.build_and_execute(|| {
		ensure_registered(NOTER);
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::signed(NOTER),
			USER_STASH,
			StakingSource::RelayChain,
			500 * UNITS,
			0,
			0
		));

		// A random signed account (not DISPUTE_MEMBER, not Root) cannot dispute.
		assert_noop!(
			StakingScore::dispute_staking_details(
				RuntimeOrigin::signed(USER_STASH),
				USER_STASH,
				StakingSource::RelayChain
			),
			pezsp_runtime::DispatchError::BadOrigin
		);
	});
}

#[test]
fn dispute_with_nothing_pending_fails() {
	ExtBuilder.build_and_execute(|| {
		assert_noop!(
			StakingScore::dispute_staking_details(
				RuntimeOrigin::signed(DISPUTE_MEMBER),
				USER_STASH,
				StakingSource::RelayChain
			),
			Error::<Test>::NoPendingSubmission
		);
	});
}

#[test]
fn repeated_legitimate_submissions_do_not_regress_score_during_window() {
	// A noter sending a second update before anyone finalized the first
	// shouldn't drop the account's effective score back to 0 for the second
	// update's own window — `receive_staking_details` opportunistically
	// finalizes an already-matured prior pending entry before recording the
	// new one, so the first update's result is never lost.
	ExtBuilder.build_and_execute(|| {
		System::set_block_number(100);
		ensure_registered(NOTER);

		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::signed(NOTER),
			USER_STASH,
			StakingSource::RelayChain,
			100 * UNITS, // tier 20
			0,
			0
		));

		// First submission's window has matured, but nobody called
		// finalize_staking_details yet.
		System::set_block_number(100 + DISPUTE_WINDOW);

		// A second submission arrives before anyone finalized the first.
		// Its own `receive_staking_details` call must opportunistically
		// commit the first (matured) value before recording this candidate.
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::signed(NOTER),
			USER_STASH,
			StakingSource::RelayChain,
			300 * UNITS, // tier 40
			0,
			0
		));
		// The first submission's value is now visible via CachedStakingDetails
		// — not 0, even though the second submission's own window hasn't
		// elapsed yet.
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 20);

		// Second submission's window elapses; finalize it explicitly.
		System::set_block_number(100 + DISPUTE_WINDOW + DISPUTE_WINDOW);
		assert_ok!(StakingScore::finalize_staking_details(
			RuntimeOrigin::signed(USER_STASH),
			USER_STASH,
			StakingSource::RelayChain
		));
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 40);
	});
}

// ============================================================================
// Root Path Unaffected (immediate, no bond, no window)
// ============================================================================

#[test]
fn root_submission_is_immediate_and_needs_no_bond() {
	ExtBuilder.build_and_execute(|| {
		// USER_STASH is not a registered noter at all — Root doesn't care.
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::RelayChain,
			200 * UNITS,
			0,
			0
		));

		assert!(PendingStakingDetails::<Test>::get(USER_STASH, StakingSource::RelayChain).is_none());
		assert!(CachedStakingDetails::<Test>::get(USER_STASH, StakingSource::RelayChain).is_some());
		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 30);
	});
}

// ============================================================================
// Slashing
// ============================================================================

#[test]
fn slash_noter_burns_bond_to_treasury() {
	ExtBuilder.build_and_execute(|| {
		System::set_block_number(1);
		assert_ok!(StakingScore::register_as_noter(RuntimeOrigin::signed(NOTER)));
		let treasury_before = Balances::free_balance(TREASURY);
		let bond = NoterBondAmount::get();

		assert_ok!(StakingScore::slash_noter(RuntimeOrigin::signed(SLASH_MEMBER), NOTER));

		assert!(NoterBonds::<Test>::get(NOTER).is_none());
		assert_eq!(Balances::reserved_balance(NOTER), 0);
		assert_eq!(Balances::free_balance(TREASURY), treasury_before + bond);

		let events = System::events();
		assert!(events.iter().any(|event| {
			matches!(event.event, RuntimeEvent::StakingScore(Event::NoterSlashed { .. }))
		}));
	});
}

#[test]
fn slash_noter_rejects_non_slash_origin() {
	ExtBuilder.build_and_execute(|| {
		assert_ok!(StakingScore::register_as_noter(RuntimeOrigin::signed(NOTER)));

		// DISPUTE_MEMBER can freeze a submission but cannot slash — that's a
		// deliberately stronger bar (SlashOrigin), not the lightweight
		// DisputeOrigin.
		assert_noop!(
			StakingScore::slash_noter(RuntimeOrigin::signed(DISPUTE_MEMBER), NOTER),
			pezsp_runtime::DispatchError::BadOrigin
		);
	});
}

#[test]
fn slash_noter_rejects_unregistered_account() {
	ExtBuilder.build_and_execute(|| {
		assert_noop!(
			StakingScore::slash_noter(RuntimeOrigin::signed(SLASH_MEMBER), USER_STASH),
			Error::<Test>::NotRegisteredNoter
		);
	});
}

#[test]
fn a_second_independent_noter_can_register_and_submit() {
	// The system is designed to support any number of independently
	// registered noters, not a single hardcoded account.
	ExtBuilder.build_and_execute(|| {
		submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 100 * UNITS, 0, 0);
		submit_and_finalize(NOTER_2, 20, StakingSource::RelayChain, 200 * UNITS, 0, 0);

		assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 20);
		assert_eq!(StakingScore::get_staking_score(&20).0, 30);
		assert!(NoterBonds::<Test>::get(NOTER).is_some());
		assert!(NoterBonds::<Test>::get(NOTER_2).is_some());
	});
}

// ============================================================================
// FREEZING SOMEBODY'S DATA
// ============================================================================
//
// A frozen submission is discarded, so the noter has to send it again. If freezing were free
// and repeatable by one person, that person could keep any account's stake at zero for ever --
// and zero stake is a trust score of zero, which is no candidacy for any office at all.

mod disputes {
	use super::*;
	use crate::{DisputeCount, DisputesAgainstNoter};

	fn pending_submission(who: u64) {
		ensure_registered(NOTER);
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::signed(NOTER),
			who,
			StakingSource::RelayChain,
			200 * UNITS,
			0,
			0,
		));
	}

	#[test]
	fn the_first_objection_is_one_members_to_make() {
		ExtBuilder.build_and_execute(|| {
			pending_submission(USER_STASH);
			assert_ok!(StakingScore::dispute_staking_details(
				RuntimeOrigin::signed(DISPUTE_MEMBER),
				USER_STASH,
				StakingSource::RelayChain,
			));
			assert!(
				PendingStakingDetails::<Test>::get(USER_STASH, StakingSource::RelayChain).is_none()
			);
			assert_eq!(DisputeCount::<Test>::get(USER_STASH, StakingSource::RelayChain), 1);
		});
	}

	#[test]
	fn repeating_it_is_not() {
		// The griefing case: freeze, the noter resends, freeze again, for ever and for
		// nothing. The second time it takes governance.
		ExtBuilder.build_and_execute(|| {
			pending_submission(USER_STASH);
			assert_ok!(StakingScore::dispute_staking_details(
				RuntimeOrigin::signed(DISPUTE_MEMBER),
				USER_STASH,
				StakingSource::RelayChain,
			));

			pending_submission(USER_STASH);
			assert_noop!(
				StakingScore::dispute_staking_details(
					RuntimeOrigin::signed(DISPUTE_MEMBER),
					USER_STASH,
					StakingSource::RelayChain,
				),
				Error::<Test>::RepeatDisputeNeedsGovernance
			);
			// And the submission is still standing.
			assert!(
				PendingStakingDetails::<Test>::get(USER_STASH, StakingSource::RelayChain).is_some()
			);
		});
	}

	#[test]
	fn governance_can_still_freeze_it_again() {
		ExtBuilder.build_and_execute(|| {
			pending_submission(USER_STASH);
			assert_ok!(StakingScore::dispute_staking_details(
				RuntimeOrigin::signed(DISPUTE_MEMBER),
				USER_STASH,
				StakingSource::RelayChain,
			));

			pending_submission(USER_STASH);
			assert_ok!(StakingScore::dispute_staking_details(
				RuntimeOrigin::signed(SLASH_MEMBER),
				USER_STASH,
				StakingSource::RelayChain,
			));
			assert_eq!(DisputeCount::<Test>::get(USER_STASH, StakingSource::RelayChain), 2);
		});
	}

	#[test]
	fn a_pattern_against_one_noter_is_recorded() {
		// Evidence rather than punishment: one frozen submission is an accusation, several is
		// something governance can act on when it decides whether to slash.
		ExtBuilder.build_and_execute(|| {
			for who in [USER_STASH, NOTER_2] {
				pending_submission(who);
				assert_ok!(StakingScore::dispute_staking_details(
					RuntimeOrigin::signed(DISPUTE_MEMBER),
					who,
					StakingSource::RelayChain,
				));
			}
			assert_eq!(DisputesAgainstNoter::<Test>::get(NOTER), 2);
		});
	}
}

// ============================================================================
// A NOTARY DOES NOT NOTARISE THEIR OWN DEED
// ============================================================================

#[test]
fn a_noter_cannot_submit_their_own_staking_data() {
	// The bond makes a false submission expensive; it does not make it proper to be the only
	// witness to your own stake, which is the one submission a noter has an interest in.
	ExtBuilder.build_and_execute(|| {
		ensure_registered(NOTER);
		assert_noop!(
			StakingScore::receive_staking_details(
				RuntimeOrigin::signed(NOTER),
				NOTER,
				StakingSource::RelayChain,
				200 * UNITS,
				0,
				0,
			),
			Error::<Test>::NoterCannotAttestSelf
		);
	});
}

// ============================================================================
// FRESHNESS: the multiplier stops climbing when confirmations stop
// ============================================================================

mod freshness {
	use super::*;
	use crate::LastConfirmed;

	const AGE: u64 = 14 * 24 * 60 * 10; // fourteen days of blocks

	fn confirm(amount: Balance) {
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			USER_STASH,
			StakingSource::RelayChain,
			amount,
			0,
			0
		));
	}

	fn tracked_from(block: u64, amount: Balance) {
		MaxDataAge::set(&AGE);
		System::set_block_number(block);
		confirm(amount);
		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));
	}

	#[test]
	fn the_multiplier_holds_once_confirmations_stop() {
		// The bot stops the day after the stake is recorded. Thirteen months later the
		// account would read twelve-month data on a stake nobody has looked at in a year --
		// it may well be gone. The clock stops at the last confirmation plus the allowance.
		ExtBuilder.build_and_execute(|| {
			tracked_from(10, 500 * UNITS);

			System::set_block_number(10 + 13 * MONTH_IN_BLOCKS as u64);
			let (score, duration) = StakingScore::get_staking_score(&USER_STASH);
			assert_eq!(duration, AGE, "counted past the last confirmation");
			assert_eq!(score, 40, "the multiplier climbed on unconfirmed data");
		});
	}

	#[test]
	fn a_confirmation_of_unchanged_stake_keeps_the_clock_running() {
		// What a healthy noter does: the same numbers again, inside the allowance. Nothing
		// about the stake changed, so nothing about the duration resets, and it keeps counting.
		ExtBuilder.build_and_execute(|| {
			tracked_from(10, 500 * UNITS);

			let mut at = 10u64;
			while at < 10 + 13 * MONTH_IN_BLOCKS as u64 {
				at += AGE / 2;
				System::set_block_number(at);
				confirm(500 * UNITS);
			}

			let (score, duration) = StakingScore::get_staking_score(&USER_STASH);
			assert_eq!(duration, at - 10, "an unchanged confirmation reset or froze the clock");
			assert_eq!(score, 80);
		});
	}

	#[test]
	fn a_late_confirmation_gives_the_time_back() {
		// The allowance is about the chain not knowing, not about the user being at fault: once
		// a noter confirms the stake is still there, the time it was held counts in full.
		ExtBuilder.build_and_execute(|| {
			tracked_from(10, 500 * UNITS);

			let later = 10 + 4 * MONTH_IN_BLOCKS as u64;
			System::set_block_number(later);
			assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 40);

			confirm(500 * UNITS);
			let (score, duration) = StakingScore::get_staking_score(&USER_STASH);
			assert_eq!(duration, later - 10);
			assert_eq!(score, 56);
		});
	}

	/// What a reader with its own freshness bound is told: current while confirmations keep
	/// coming, the real age once they stop -- and never the holding duration.
	#[test]
	fn the_observation_height_is_current_while_confirmed() {
		ExtBuilder.build_and_execute(|| {
			assert_eq!(StakingScore::observed_at(&USER_STASH), 0, "nothing was ever confirmed");
			tracked_from(10, 500 * UNITS);

			// Months held and still confirmed: current, whatever the duration.
			let mut at = 10u64;
			while at < 10 + 4 * MONTH_IN_BLOCKS as u64 {
				at += AGE / 2;
				System::set_block_number(at);
				confirm(500 * UNITS);
			}
			System::set_block_number(at + 1);
			assert_eq!(StakingScore::observed_at(&USER_STASH), at + 1);

			// Confirmations stop: past the allowance it reports the last one.
			System::set_block_number(at + AGE + 1);
			assert_eq!(StakingScore::observed_at(&USER_STASH), at);
		});
	}

	#[test]
	fn the_newest_source_is_what_counts() {
		// Two sources, one gone quiet: the account is as fresh as its freshest confirmation.
		ExtBuilder.build_and_execute(|| {
			let pool = |amount| {
				assert_ok!(StakingScore::receive_staking_details(
					RuntimeOrigin::root(),
					USER_STASH,
					StakingSource::AssetHub,
					amount,
					0,
					0
				));
			};
			MaxDataAge::set(&AGE);
			System::set_block_number(10);
			pool(300 * UNITS);
			tracked_from(10, 500 * UNITS);

			let later = 10 + 4 * MONTH_IN_BLOCKS as u64;
			System::set_block_number(later);
			pool(300 * UNITS);
			assert_eq!(StakingScore::get_staking_score(&USER_STASH).1, later - 10);
		});
	}

	#[test]
	fn unstaking_clears_the_confirmation() {
		ExtBuilder.build_and_execute(|| {
			tracked_from(10, 500 * UNITS);
			assert!(LastConfirmed::<Test>::get(USER_STASH, StakingSource::RelayChain).is_some());

			confirm(0);
			assert!(LastConfirmed::<Test>::get(USER_STASH, StakingSource::RelayChain).is_none());
		});
	}

	#[test]
	fn stake_recorded_before_confirmations_counts_from_when_it_was_first_seen() {
		// A chain upgraded into this holds stake with no confirmation on record. It is
		// reckoned confirmed at first sight, so it freezes like any other until a noter
		// confirms it -- not left running for ever because the record predates the rule.
		ExtBuilder.build_and_execute(|| {
			tracked_from(10, 500 * UNITS);
			LastConfirmed::<Test>::remove(USER_STASH, StakingSource::RelayChain);

			System::set_block_number(10 + 13 * MONTH_IN_BLOCKS as u64);
			assert_eq!(StakingScore::get_staking_score(&USER_STASH).1, AGE);
		});
	}
}

// ============================================================================
// THE INVARIANT CAN FAIL
// ============================================================================

#[cfg(feature = "try-runtime")]
mod invariant {
	use super::*;
	use pezframe_support::traits::Hooks;

	fn check() -> Result<(), pezsp_runtime::TryRuntimeError> {
		<StakingScore as Hooks<u64>>::try_state(System::block_number())
	}

	fn assert_rejected(what: &str) {
		assert!(check().is_err(), "try_state accepted a state where {what}");
	}

	#[test]
	fn an_ordinary_state_passes() {
		ExtBuilder.build_and_execute(|| {
			ensure_registered(NOTER);
			assert_ok!(StakingScore::receive_staking_details(
				RuntimeOrigin::signed(NOTER),
				USER_STASH,
				StakingSource::RelayChain,
				200 * UNITS,
				0,
				0,
			));
			assert_ok!(check());
		});
	}

	#[test]
	fn a_bond_recorded_but_not_reserved_is_caught() {
		// The bond is the whole reason a noter's word is accepted about state this chain
		// cannot see. A registration with nothing behind it is that assurance quietly gone.
		ExtBuilder.build_and_execute(|| {
			NoterBonds::<Test>::insert(USER_STASH, 1_000_000_000_000u128);
			assert_rejected("a noter's bond was recorded but never reserved");
		});
	}

	#[test]
	fn a_confirmation_without_a_stake_is_caught() {
		ExtBuilder.build_and_execute(|| {
			crate::LastConfirmed::<Test>::insert(USER_STASH, StakingSource::RelayChain, 1u64);
			assert_rejected("a stake confirmation outlived the stake it confirms");
		});
	}

	#[test]
	fn a_pending_submission_from_an_unbonded_account_is_caught() {
		ExtBuilder.build_and_execute(|| {
			ensure_registered(NOTER);
			assert_ok!(StakingScore::receive_staking_details(
				RuntimeOrigin::signed(NOTER),
				USER_STASH,
				StakingSource::RelayChain,
				200 * UNITS,
				0,
				0,
			));
			NoterBonds::<Test>::remove(NOTER);
			assert_rejected("a pending submission was left by somebody with no bond");
		});
	}
}

// =============================================================================
// L-7: A NOTER'S BOND, A FALSE ZERO, AND A WINDOW THAT CAN BE KEPT OPEN
// =============================================================================

mod noter_accountability {
	use super::*;
	use crate::{LapsedStake, StakeFirstSeen, StakingStartBlock, UnresolvedDisputes};

	fn submit(noter: AccountId, amount: Balance) -> pezsp_runtime::DispatchResult {
		StakingScore::receive_staking_details(
			RuntimeOrigin::signed(noter),
			USER_STASH,
			StakingSource::RelayChain,
			amount,
			0,
			0,
		)
	}

	fn dispute() {
		assert_ok!(StakingScore::dispute_staking_details(
			RuntimeOrigin::signed(DISPUTE_MEMBER),
			USER_STASH,
			StakingSource::RelayChain,
		));
	}

	/// The bond answers for a disputed submission until governance rules on it.
	#[test]
	fn a_disputed_noter_keeps_the_bond_in_place_until_the_ruling() {
		ExtBuilder.build_and_execute(|| {
			ensure_registered(NOTER);
			assert_ok!(submit(NOTER, 200 * UNITS));
			dispute();

			// Long past the dispute window, and still no ruling.
			System::set_block_number(System::block_number() + 10 * DISPUTE_WINDOW);
			assert_noop!(
				StakingScore::unregister_as_noter(RuntimeOrigin::signed(NOTER)),
				Error::<Test>::DisputeUnresolved
			);

			// Ruled unfounded: the bond is free again.
			assert_ok!(StakingScore::dismiss_disputes(RuntimeOrigin::signed(SLASH_MEMBER), NOTER));
			assert_eq!(UnresolvedDisputes::<Test>::get(NOTER), 0);
			assert_ok!(StakingScore::unregister_as_noter(RuntimeOrigin::signed(NOTER)));
		});
	}

	#[test]
	fn only_governance_dismisses_and_only_what_is_open() {
		ExtBuilder.build_and_execute(|| {
			ensure_registered(NOTER);
			assert_noop!(
				StakingScore::dismiss_disputes(RuntimeOrigin::signed(SLASH_MEMBER), NOTER),
				Error::<Test>::NoUnresolvedDisputes
			);
			assert_ok!(submit(NOTER, 200 * UNITS));
			dispute();
			assert!(StakingScore::dismiss_disputes(RuntimeOrigin::signed(NOTER), NOTER).is_err());
			// A slash is the other ruling, and it settles them too.
			assert_ok!(StakingScore::slash_noter(RuntimeOrigin::signed(SLASH_MEMBER), NOTER));
			assert_eq!(UnresolvedDisputes::<Test>::get(NOTER), 0);
		});
	}

	/// Resending the same numbers does not restart the window, and other numbers wait.
	#[test]
	fn a_pending_submission_cannot_be_kept_from_maturing() {
		ExtBuilder.build_and_execute(|| {
			ensure_registered(NOTER);
			ensure_registered(NOTER_2);
			let start = System::block_number();
			assert_ok!(submit(NOTER, 200 * UNITS));

			// Every few blocks, the same data again: accepted, window untouched.
			for step in 1..DISPUTE_WINDOW {
				System::set_block_number(start + step);
				assert_ok!(submit(NOTER, 200 * UNITS));
			}
			let pending =
				PendingStakingDetails::<Test>::get(USER_STASH, StakingSource::RelayChain).unwrap();
			assert_eq!(pending.submitted_at, start, "a resubmission restarted the window");

			// Different data, from anyone, waits for this one.
			assert_noop!(submit(NOTER_2, 300 * UNITS), Error::<Test>::SubmissionAwaitingWindow);

			// And it matures on time.
			System::set_block_number(start + DISPUTE_WINDOW);
			assert_ok!(StakingScore::finalize_staking_details(
				RuntimeOrigin::signed(USER_STASH),
				USER_STASH,
				StakingSource::RelayChain,
			));
			assert_eq!(StakingScore::total_cached_stake(&USER_STASH), 200 * UNITS);
		});
	}

	fn held_for_months() -> (u64, u64) {
		submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 500 * UNITS, 0, 0);
		assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));
		let start = StakingStartBlock::<Test>::get(USER_STASH).unwrap();
		let first = StakeFirstSeen::<Test>::get(USER_STASH).unwrap();
		System::set_block_number(System::block_number() + 4 * MONTH_IN_BLOCKS as u64);
		submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 500 * UNITS, 0, 0);
		(start, first)
	}

	/// A false zero corrected within the grace period costs nothing.
	#[test]
	fn a_brief_zero_does_not_erase_the_holding_duration() {
		ExtBuilder.build_and_execute(|| {
			let (start, first) = held_for_months();
			let before = StakingScore::get_staking_score(&USER_STASH);

			submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 0, 0, 0);
			assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, 0);
			assert!(LapsedStake::<Test>::get(USER_STASH).is_some());

			submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 500 * UNITS, 0, 0);
			assert_eq!(StakingStartBlock::<Test>::get(USER_STASH), Some(start));
			assert_eq!(StakeFirstSeen::<Test>::get(USER_STASH), Some(first));
			assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, before.0);
		});
	}

	/// A real end of the stake still ends the duration.
	#[test]
	fn a_zero_past_the_grace_period_ends_it() {
		ExtBuilder.build_and_execute(|| {
			held_for_months();
			submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 0, 0, 0);
			System::set_block_number(System::block_number() + OracleGracePeriod::get() + 1);

			submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 500 * UNITS, 0, 0);
			assert_eq!(StakingStartBlock::<Test>::get(USER_STASH), None, "the opt-in survived");
			assert_eq!(StakeFirstSeen::<Test>::get(USER_STASH), Some(System::block_number()));
		});
	}

	/// Coming back bigger after a brief lapse is a flash stake like any other.
	#[test]
	fn a_lapse_does_not_launder_a_flash_stake() {
		ExtBuilder.build_and_execute(|| {
			let (start, _) = held_for_months();
			submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 0, 0, 0);
			submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 50_000 * UNITS, 0, 0);
			// A hundred times the stake keeps a hundredth of the time, measured against the
			// stake before the lapse.
			let now = System::block_number();
			assert_eq!(
				StakingStartBlock::<Test>::get(USER_STASH),
				Some(now - (now - start) / 100),
				"a larger stake after a lapse kept the old clock"
			);
		});
	}

	/// The time behind a stake is kept in the proportion the old stake bears to the new.
	#[test]
	fn a_stake_that_doubles_keeps_half_its_time() {
		ExtBuilder.build_and_execute(|| {
			let (start, _) = held_for_months();
			submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 1_000 * UNITS, 0, 0);
			let now = System::block_number();
			assert_eq!(StakingStartBlock::<Test>::get(USER_STASH), Some(now - (now - start) / 2));
		});
	}

	/// Opting in early and waiting with nothing staked banks no time: what a larger stake
	/// keeps is a share of the time the stake was held, not of the time since the opt-in.
	#[test]
	fn time_waited_without_a_stake_is_not_kept() {
		ExtBuilder.build_and_execute(|| {
			assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));
			System::set_block_number(System::block_number() + 24 * MONTH_IN_BLOCKS as u64);
			submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 50 * UNITS, 0, 0);
			System::set_block_number(System::block_number() + MONTH_IN_BLOCKS as u64);
			let origin = StakingScore::duration_origin(&USER_STASH).unwrap();

			submit_and_finalize(NOTER, USER_STASH, StakingSource::RelayChain, 500 * UNITS, 0, 0);
			let now = System::block_number();
			assert_eq!(
				StakingScore::duration_origin(&USER_STASH),
				Some(now - (now - origin) / 10),
				"a tenfold stake keeps a tenth of the month it was held, and none of the two years"
			);
		});
	}

	/// A reward compounded into the stake is an increase too, and anybody may report it.
	/// It costs the holder a block at most, not the months behind the stake.
	#[test]
	fn a_planck_more_does_not_cost_the_months() {
		ExtBuilder.build_and_execute(|| {
			let (start, _) = held_for_months();
			let before = StakingScore::get_staking_score(&USER_STASH);
			submit_and_finalize(
				NOTER,
				USER_STASH,
				StakingSource::RelayChain,
				500 * UNITS + 1,
				0,
				0,
			);
			let moved = StakingStartBlock::<Test>::get(USER_STASH).unwrap() - start;
			assert!(moved <= 1, "one planck moved the clock {moved} blocks");
			assert_eq!(StakingScore::get_staking_score(&USER_STASH).0, before.0);
		});
	}

	/// Growing a little at a time keeps no more than growing at once.
	#[test]
	fn small_steps_keep_no_more_time_than_one_step() {
		let grown = |steps: u128| {
			let mut kept = 0;
			ExtBuilder.build_and_execute(|| {
				held_for_months();
				for step in 1..=steps {
					assert_ok!(StakingScore::receive_staking_details(
						RuntimeOrigin::root(),
						USER_STASH,
						StakingSource::RelayChain,
						500 * UNITS + 500 * UNITS * step / steps,
						0,
						0
					));
				}
				kept = System::block_number() - StakingStartBlock::<Test>::get(USER_STASH).unwrap();
			});
			kept
		};
		let (at_once, in_steps) = (grown(1), grown(200));
		assert!(in_steps <= at_once, "{in_steps} blocks kept in steps, {at_once} at once");
		assert!(at_once - in_steps <= 200, "rounding cost more than a block a step");
	}
}

// ============================================================================
// A noter's key reissued
// ============================================================================

mod a_reissued_noter {
	use super::*;
	use pezframe_support::traits::ReservableCurrency;

	const SUCCESSOR: AccountId = 30;
	const ITS_OWN_RESERVE: Balance = 7;

	#[test]
	fn the_bond_moves_with_the_money_behind_it() {
		// The record of the bond moved to the successor and the reserve it describes stayed on
		// the lost key. Unregistering then unreserved the successor's own deposits, and a slash
		// took the successor's free balance while the bond sat out of reach.
		ExtBuilder.build_and_execute(|| {
			System::set_block_number(1);
			assert_ok!(Balances::reserve(&SUCCESSOR, ITS_OWN_RESERVE));
			ensure_registered(NOTER);
			let bond = NoterBondAmount::get();

			assert_ok!(StakingScore::rebind_account(&NOTER, &SUCCESSOR));

			assert_eq!(Balances::reserved_balance(NOTER), 0, "the bond stayed on the lost key");
			assert_eq!(Balances::reserved_balance(SUCCESSOR), bond + ITS_OWN_RESERVE);
			assert_eq!(NoterBonds::<Test>::get(SUCCESSOR), Some(bond));

			assert_ok!(StakingScore::unregister_as_noter(RuntimeOrigin::signed(SUCCESSOR)));
			assert_eq!(
				Balances::reserved_balance(SUCCESSOR),
				ITS_OWN_RESERVE,
				"unregistering released a deposit that was not the bond"
			);
		});
	}

	#[test]
	fn a_submission_made_before_the_reissue_is_still_answered_for() {
		// A dispute is charged to whoever made the submission. Charged to the retired key, it
		// left the successor -- who holds the bond -- free to unregister and walk away.
		ExtBuilder.build_and_execute(|| {
			System::set_block_number(1);
			ensure_registered(NOTER);
			assert_ok!(StakingScore::receive_staking_details(
				RuntimeOrigin::signed(NOTER),
				USER_STASH,
				StakingSource::RelayChain,
				100 * UNITS,
				0,
				0
			));
			assert_ok!(StakingScore::rebind_account(&NOTER, &SUCCESSOR));

			assert_ok!(StakingScore::dispute_staking_details(
				RuntimeOrigin::signed(DISPUTE_MEMBER),
				USER_STASH,
				StakingSource::RelayChain
			));
			System::set_block_number(1 + DISPUTE_WINDOW);
			assert_noop!(
				StakingScore::unregister_as_noter(RuntimeOrigin::signed(SUCCESSOR)),
				Error::<Test>::DisputeUnresolved
			);
		});
	}
}

mod a_noters_submission {
	use crate::weights::WeightInfo;

	/// A noter's submission applies a matured one before recording itself, so it is charged
	/// at least what applying one costs. It was charged the Root path, which only applies.
	#[test]
	fn is_charged_for_the_submission_it_applies() {
		let submit = <() as WeightInfo>::receive_staking_details();
		let apply = <() as WeightInfo>::finalize_staking_details();
		// Its own work adds reads and writes, not proof, so the time is what has to be larger.
		assert!(submit.all_gte(apply) && submit.ref_time() > apply.ref_time());
	}
}

// ============================================================================
// A TIER IS REACHED BY TIME, AND IS ANNOUNCED
// ============================================================================
//
// The multiplier is worked out when it is read, so reaching three months changes nothing that
// anyone is told about; a score derived from it -- trust -- kept the old value until a noter
// next confirmed the stake or the full sweep came round. The dates are known when the clock
// starts, so they are written down then and announced when they come.

mod tiers {
	use super::*;
	use crate::{CrossingsScheduledFrom, NextCrossingBlock, TierCrossings, TIER_MONTHS};
	use pezframe_support::traits::Hooks;

	const M: u64 = MONTH_IN_BLOCKS as u64;

	fn stake(who: AccountId, hez: u128) {
		assert_ok!(StakingScore::receive_staking_details(
			RuntimeOrigin::root(),
			who,
			StakingSource::RelayChain,
			hez * UNITS,
			1,
			0,
		));
	}

	fn run_to(n: u64) {
		System::set_block_number(n);
		<StakingScore as Hooks<u64>>::on_initialize(n);
	}

	#[test]
	fn each_tier_is_announced_on_the_block_it_is_reached() {
		ExtBuilder::default().build_and_execute(|| {
			run_to(1);
			assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));
			stake(USER_STASH, 500);
			take_tiers_reached();

			let origin = StakingScore::duration_origin(&USER_STASH).unwrap();
			for months in TIER_MONTHS {
				let at = origin + u64::from(months) * M;
				run_to(at - 1);
				assert!(take_tiers_reached().is_empty(), "not before {months} months");
				// The cursor walks a bounded number of blocks each time; jumping the clock
				// ahead is the test's doing, so let it catch up first.
				NextCrossingBlock::<Test>::put(at);
				run_to(at);
				assert_eq!(take_tiers_reached(), vec![USER_STASH], "at {months} months");
			}
			assert_eq!(TierCrossings::<Test>::iter().count(), 0);
		});
	}

	#[test]
	fn a_confirmation_that_changes_nothing_writes_nothing() {
		ExtBuilder::default().build_and_execute(|| {
			run_to(1);
			assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));
			stake(USER_STASH, 500);
			assert_eq!(TierCrossings::<Test>::iter().count(), TIER_MONTHS.len());
			// Take one away: a confirmation that rewrote the dates would put it back.
			let (at, _, ()) = TierCrossings::<Test>::iter().next().unwrap();
			TierCrossings::<Test>::remove(at, USER_STASH);

			run_to(100);
			stake(USER_STASH, 500);
			assert_eq!(
				TierCrossings::<Test>::iter().count(),
				TIER_MONTHS.len() - 1,
				"the same clock, so nothing was written"
			);
		});
	}

	#[test]
	fn a_clock_that_moves_is_rescheduled_from_its_new_start() {
		ExtBuilder::default().build_and_execute(|| {
			run_to(1);
			assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));
			stake(USER_STASH, 500);
			let first = CrossingsScheduledFrom::<Test>::get(USER_STASH).unwrap();

			// More stake moves the clock forward: five ninths of the two months are kept.
			run_to(2 * M);
			stake(USER_STASH, 900);
			let second = CrossingsScheduledFrom::<Test>::get(USER_STASH).unwrap();
			assert!(second > first);
			let now = System::block_number();
			assert!(second + M < now, "the first month should already be behind it");
			// The dates still ahead are written from the new start; one already behind is not.
			for months in TIER_MONTHS {
				let at = second + u64::from(months) * M;
				assert_eq!(TierCrossings::<Test>::contains_key(at, USER_STASH), at > now);
			}
		});
	}

	#[test]
	fn no_stake_no_dates() {
		ExtBuilder::default().build_and_execute(|| {
			run_to(1);
			assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));
			assert_eq!(TierCrossings::<Test>::iter().count(), 0, "nothing to count yet");
		});
	}

	#[test]
	fn more_than_a_block_can_announce_waits_for_the_next() {
		ExtBuilder::default().build_and_execute(|| {
			run_to(1);
			let at = 50u64;
			for who in 0..(crate::MAX_TIER_CROSSINGS_PER_BLOCK as u64 + 10) {
				TierCrossings::<Test>::insert(at, 10_000 + who, ());
			}
			NextCrossingBlock::<Test>::put(at);
			run_to(at);
			assert_eq!(take_tiers_reached().len(), crate::MAX_TIER_CROSSINGS_PER_BLOCK as usize);
			run_to(at + 1);
			assert_eq!(take_tiers_reached().len(), 10, "the rest the block after");
			assert_eq!(TierCrossings::<Test>::iter().count(), 0);
		});
	}

	#[test]
	fn the_upgrade_writes_dates_for_clocks_already_running() {
		use pezframe_support::traits::{OnRuntimeUpgrade, StorageVersion};
		ExtBuilder::default().build_and_execute(|| {
			run_to(1);
			assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));
			stake(USER_STASH, 500);
			// As a clock started before version 2 left it.
			let _ = TierCrossings::<Test>::clear(u32::MAX, None);
			CrossingsScheduledFrom::<Test>::remove(USER_STASH);
			StorageVersion::new(1).put::<StakingScore>();

			run_to(10);
			crate::migrations::v2::ScheduleTierCrossings::<Test>::on_runtime_upgrade();

			let origin = StakingScore::duration_origin(&USER_STASH).unwrap();
			for months in TIER_MONTHS {
				assert!(TierCrossings::<Test>::contains_key(
					origin + u64::from(months) * M,
					USER_STASH
				));
			}
			assert_eq!(NextCrossingBlock::<Test>::get(), Some(10));
			assert_eq!(StorageVersion::get::<StakingScore>(), StorageVersion::new(2));
		});
	}
}

// ============================================================================
// A STAKE IS PROVEN FROM THE HUB'S OWN STATE
// ============================================================================
//
// The stake is on the Asset Hub. Rather than believe a noter about it, or let the hub's own
// governance write it here, anyone may prove it: a relay proof to the hub's head, a hub proof
// to the bond. The happy path needs 32-byte accounts and runs in the People runtime's tests
// against proofs the live chains produced; these are the checks that come before the proof.

mod proven {
	use super::*;
	use crate::{OldestRelayRoot, RelayRoots};
	use pezframe_support::traits::Hooks;

	fn finalize(n: u64) {
		System::set_block_number(n);
		<StakingScore as Hooks<u64>>::on_finalize(n);
	}

	fn prove(relay_block: u32) -> pezframe_support::dispatch::DispatchResultWithPostInfo {
		StakingScore::prove_stake(
			RuntimeOrigin::signed(30),
			USER_STASH,
			relay_block,
			vec![],
			vec![],
		)
	}

	#[test]
	fn each_blocks_relay_root_is_kept_and_the_old_ones_pruned() {
		ExtBuilder::default().build_and_execute(|| {
			for (n, relay) in (1u64..=30).zip(100u32..) {
				set_relay_parent(relay, [relay as u8; 32]);
				finalize(n);
			}
			// Kept for ten relay blocks back from 129, pruned below.
			assert!(RelayRoots::<Test>::get(129).is_some());
			assert!(RelayRoots::<Test>::get(119).is_some());
			assert!(RelayRoots::<Test>::get(118).is_none());
			assert!(RelayRoots::<Test>::get(100).is_none());
			assert_eq!(OldestRelayRoot::<Test>::get(), Some(119));
		});
	}

	#[test]
	fn a_relay_parent_that_jumps_does_not_leave_roots_behind() {
		ExtBuilder::default().build_and_execute(|| {
			set_relay_parent(100, [1; 32]);
			finalize(1);
			// The chain missed relay blocks; pruning catches up a few a block.
			for (n, relay) in (2u64..=8).zip([103u32, 106, 109, 112, 115, 118, 121]) {
				set_relay_parent(relay, [relay as u8; 32]);
				finalize(n);
			}
			assert_eq!(RelayRoots::<Test>::iter().filter(|(k, _)| *k < 111).count(), 0);
		});
	}

	#[test]
	fn a_proof_for_an_account_that_has_not_opted_in_is_refused() {
		ExtBuilder::default().build_and_execute(|| {
			set_relay_parent(100, [1; 32]);
			finalize(1);
			assert_noop!(prove(100), Error::<Test>::NotTracking);
		});
	}

	#[test]
	fn a_proof_from_a_relay_block_not_kept_is_refused() {
		ExtBuilder::default().build_and_execute(|| {
			set_relay_parent(100, [1; 32]);
			finalize(1);
			assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));
			assert_noop!(prove(99), Error::<Test>::UnknownRelayBlock);
		});
	}

	#[test]
	fn a_proof_no_newer_than_the_last_is_refused() {
		ExtBuilder::default().build_and_execute(|| {
			set_relay_parent(100, [1; 32]);
			finalize(1);
			assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));
			crate::ProvenAt::<Test>::insert(USER_STASH, 100);
			assert_noop!(prove(100), Error::<Test>::ProofNotNewer);
		});
	}

	#[test]
	fn a_proof_that_does_not_verify_is_refused() {
		ExtBuilder::default().build_and_execute(|| {
			set_relay_parent(100, [1; 32]);
			finalize(1);
			assert_ok!(StakingScore::start_score_tracking(RuntimeOrigin::signed(USER_STASH)));
			assert_noop!(prove(100), Error::<Test>::InvalidProof);
		});
	}

	#[test]
	fn more_proof_than_a_stake_needs_is_refused() {
		ExtBuilder::default().build_and_execute(|| {
			let big = vec![vec![0u8; 1024]; (crate::MAX_PROOF_KIB + 1) as usize];
			assert_noop!(
				StakingScore::prove_stake(RuntimeOrigin::signed(30), USER_STASH, 1, big, vec![]),
				Error::<Test>::ProofTooLarge
			);
		});
	}

	/// The weight is charged by the proof's size, and every node is hashed and stored before
	/// anything is read. Many nodes of almost no size are refused by their number.
	#[test]
	fn more_nodes_than_a_stake_needs_are_refused() {
		ExtBuilder::default().build_and_execute(|| {
			let most = vec![vec![0u8; 1]; crate::MAX_PROOF_NODES];
			assert!(crate::proof_kib(&most, &[]) <= crate::MAX_PROOF_KIB);
			let mut many = most.clone();
			many.push(vec![0u8; 1]);
			for (relay, hub) in
				[(many.clone(), vec![]), (vec![], many.clone()), (most, vec![vec![]])]
			{
				assert_noop!(
					StakingScore::prove_stake(RuntimeOrigin::signed(30), USER_STASH, 1, relay, hub),
					Error::<Test>::ProofTooLarge
				);
			}
		});
	}
}
