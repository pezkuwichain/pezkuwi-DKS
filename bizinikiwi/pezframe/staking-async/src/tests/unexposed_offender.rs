// This file is part of PezkuwiChain.

// Copyright (C) Dijital Kurdistan Tech Institute
// SPDX-License-Identifier: Apache-2.0

//! An offender with no exposure in the era of its offence (audit 2026-12-17, STAKING-2 and
//! REG-6). The validator set can be chosen outside this pallet, so an account can validate
//! without having been elected here; its offence used to be dropped.

use super::*;

// The audit's proof: 31 is a validator here with no exposure, chills and unbonds all of it
// while its offence travels, and used to withdraw the whole bond untouched.
#[test]
fn an_unexposed_validator_answers_with_what_it_has_bonded() {
	ExtBuilder::default().build_and_execute(|| {
		assert!(Validators::<T>::contains_key(31));
		assert!(ErasStakersOverview::<T>::get(active_era(), 31).is_none());
		let bonded = asset::staked::<T>(&31);
		let held = asset::total_balance::<T>(&31);
		assert_ok!(Staking::chill(RuntimeOrigin::signed(31)));
		assert_ok!(Staking::unbond(RuntimeOrigin::signed(31), bonded));
		let _ = staking_events_since_last_call();

		add_slash_with_percent(31, 10);
		Session::roll_next();

		let expected = Perbill::from_percent(10) * bonded;
		let events = staking_events_since_last_call();
		assert!(
			events.contains(&Event::OffenceReported {
				offence_era: active_era(),
				validator: 31,
				fraction: Perbill::from_percent(10),
			}),
			"{events:?}"
		);
		assert!(events.contains(&Event::Slashed { staker: 31, amount: expected }), "{events:?}");
		assert!(UnexposedOffenderStake::<T>::iter().next().is_none(), "the entry is spent");

		let era = active_era();
		Session::roll_until_active_era(era + BondingDuration::get() + 1);
		assert_ok!(Staking::withdraw_unbonded(RuntimeOrigin::signed(31), 0));
		assert_eq!(asset::staked::<T>(&31), 0);
		assert_eq!(asset::total_balance::<T>(&31), held - expected);
	});
}

// REG-6: the relay reports a session after it ends, so the outgoing validators' last session
// can be booked to the era after theirs, where they have no exposure. They are charged in the
// era before, nominators included.
#[test]
fn an_outgoing_validator_is_charged_in_the_era_it_was_exposed() {
	ExtBuilder::default().build_and_execute(|| {
		Session::roll_until_active_era(2);
		let exposed = active_era();
		assert!(ErasStakersOverview::<T>::get(exposed, 11).is_some());
		assert_ok!(Staking::chill(RuntimeOrigin::signed(11)));
		Session::roll_until_active_era(exposed + 1);
		assert!(ErasStakersOverview::<T>::get(active_era(), 11).is_none());
		let _ = staking_events_since_last_call();

		add_slash_with_percent(11, 10);

		assert!(
			staking_events_since_last_call().contains(&Event::OffenceReported {
				offence_era: exposed,
				validator: 11,
				fraction: Perbill::from_percent(10),
			}),
			"the offence was not charged where 11 was exposed"
		);
		assert!(UnexposedOffenderStake::<T>::iter().next().is_none());
	});
}

// Nothing bonded, nothing to charge: the offence is still dropped, and nothing is recorded.
#[test]
fn an_offender_with_nothing_bonded_records_nothing() {
	ExtBuilder::default().build_and_execute(|| {
		let stranger: AccountId = 9_999;
		let _ = staking_events_since_last_call();
		add_slash_with_percent(stranger, 10);
		assert!(staking_events_since_last_call().is_empty());
		assert!(UnexposedOffenderStake::<T>::iter().next().is_none());
	});
}

// Audit 2026-12-19, FR-2: slashes wait two eras here, and a chunk unbonded before the seat can
// unlock first. An offender charged on what it holds is slashed as its offence is processed.
#[test]
fn an_unexposed_offence_is_applied_at_once_when_slashes_wait() {
	ExtBuilder::default().slash_defer_duration(2).build_and_execute(|| {
		let bonded = asset::staked::<T>(&31);
		assert_ok!(Staking::chill(RuntimeOrigin::signed(31)));
		assert_ok!(Staking::unbond(RuntimeOrigin::signed(31), bonded));
		let _ = staking_events_since_last_call();

		add_slash_with_percent(31, 10);
		Session::roll_next();

		let expected = Perbill::from_percent(10) * bonded;
		assert!(
			staking_events_since_last_call()
				.contains(&Event::Slashed { staker: 31, amount: expected }),
			"the slash waited"
		);
		assert!(UnappliedSlashes::<T>::iter().next().is_none());
	});
}

// FR-2: while it validates without exposure, or its offence may still be on its way, what it
// has unbonding stays.
#[test]
fn a_validator_without_exposure_cannot_withdraw_while_it_validates() {
	ExtBuilder::default().build_and_execute(|| {
		assert!(ErasStakersOverview::<T>::get(active_era(), 31).is_none());
		let bonded = asset::staked::<T>(&31);
		assert_ok!(Staking::chill(RuntimeOrigin::signed(31)));
		assert_ok!(Staking::unbond(RuntimeOrigin::signed(31), bonded));
		let era = active_era();
		Session::roll_until_active_era(era + BondingDuration::get());

		Staking::reward_by_ids(vec![(31, 1)]);
		assert_noop!(
			Staking::withdraw_unbonded(RuntimeOrigin::signed(31), 0),
			Error::<T>::ValidatedRecently
		);
		// Still held in the era after its last points.
		Session::roll_until_active_era(active_era() + 1);
		assert_noop!(
			Staking::withdraw_unbonded(RuntimeOrigin::signed(31), 0),
			Error::<T>::ValidatedRecently
		);
		Session::roll_until_active_era(active_era() + 1);
		assert_ok!(Staking::withdraw_unbonded(RuntimeOrigin::signed(31), 0));
		assert_eq!(asset::staked::<T>(&31), 0);
	});
}

// The queue's own hold stops short of a chunk unbonded before the seat: an offence reported
// in the era the chunk unlocks, and not yet processed, holds it all the same.
#[test]
fn a_queued_unexposed_offence_holds_what_is_unbonding() {
	ExtBuilder::default().build_and_execute(|| {
		let bonded = asset::staked::<T>(&31);
		let held = asset::total_balance::<T>(&31);
		assert_ok!(Staking::chill(RuntimeOrigin::signed(31)));
		assert_ok!(Staking::unbond(RuntimeOrigin::signed(31), bonded));
		let era = active_era();
		Session::roll_until_active_era(era + BondingDuration::get());

		add_slash_with_percent(31, 10);
		assert!(UnexposedOffenderStake::<T>::contains_key(active_era(), 31));
		assert_noop!(
			Staking::withdraw_unbonded(RuntimeOrigin::signed(31), 0),
			Error::<T>::ValidatedRecently
		);

		Session::roll_next();
		assert!(UnexposedOffenderStake::<T>::iter().next().is_none());
		assert_ok!(Staking::withdraw_unbonded(RuntimeOrigin::signed(31), 0));
		assert_eq!(asset::total_balance::<T>(&31), held - Perbill::from_percent(10) * bonded);
	});
}

// Audit 2026-12-22, STAKING-1: where rewards are minted as they are claimed, as on both Asset
// Hubs, ending an era removes an unexposed account's points. The hold outlives them.
#[test]
fn the_hold_survives_the_end_of_the_era_when_rewards_are_minted() {
	ExtBuilder::default().legacy_reward_mode().build_and_execute(|| {
		assert!(ErasStakersOverview::<T>::get(active_era(), 31).is_none());
		let bonded = asset::staked::<T>(&31);
		assert_ok!(Staking::chill(RuntimeOrigin::signed(31)));
		assert_ok!(Staking::unbond(RuntimeOrigin::signed(31), bonded));
		let era = active_era();
		Session::roll_until_active_era(era + BondingDuration::get());

		Staking::reward_by_ids(vec![(31, 1)]);
		let validated_in = active_era();
		assert_noop!(
			Staking::withdraw_unbonded(RuntimeOrigin::signed(31), 0),
			Error::<T>::ValidatedRecently
		);

		Session::roll_until_active_era(validated_in + 1);
		assert!(
			!ErasRewardPoints::<T>::get(validated_in).individual.contains_key(&31),
			"this mode takes the points away at the era's end"
		);
		assert_noop!(
			Staking::withdraw_unbonded(RuntimeOrigin::signed(31), 0),
			Error::<T>::ValidatedRecently
		);
		Session::roll_until_active_era(validated_in + 2);
		assert_ok!(Staking::withdraw_unbonded(RuntimeOrigin::signed(31), 0));
		assert_eq!(asset::staked::<T>(&31), 0);
	});
}

// An exposed validator is not held by its points.
#[test]
fn an_exposed_validator_withdraws_as_before() {
	ExtBuilder::default().build_and_execute(|| {
		assert!(ErasStakersOverview::<T>::get(active_era(), 11).is_some());
		assert_ok!(Staking::unbond(RuntimeOrigin::signed(11), 100));
		let era = active_era();
		Session::roll_until_active_era(era + BondingDuration::get());
		Staking::reward_by_ids(vec![(11, 1)]);
		assert!(ErasStakersOverview::<T>::get(active_era(), 11).is_some());
		assert_ok!(Staking::withdraw_unbonded(RuntimeOrigin::signed(11), 0));
	});
}
