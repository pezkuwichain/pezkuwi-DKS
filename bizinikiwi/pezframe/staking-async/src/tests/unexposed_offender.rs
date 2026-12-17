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
