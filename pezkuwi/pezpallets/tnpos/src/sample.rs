// This file is part of PezkuwiChain.

// Copyright (C) Dijital Kurdistan Tech Institute
// SPDX-License-Identifier: Apache-2.0

//! Seating a committee.

use crate::*;
use alloc::collections::BTreeMap;

impl<T: Config> Pezpallet<T> {
	/// Candidates standing in `stratum`, bounded by `MaxPoolSize`.
	///
	/// Filtered on session keys here as well as at `join`: `join` keeps a keyless account
	/// out, but an account can deregister its keys after joining and would otherwise stay
	/// in `PoolMembers` with nothing to back a seat. Checking both places closes both the
	/// entry and the standing-membership route to the same silent drop in session.
	fn candidates(stratum: StratumId) -> Vec<T::AccountId> {
		// The bond report, read once for the whole pool rather than once per member: it names
		// up to `MaxBonded` accounts, and decoding it for each of a thousand members was the
		// largest cost of a seating.
		let bonded = BondedOnAssetHub::<T>::get();
		PoolMembers::<T>::iter()
			.take(T::MaxPoolSize::get() as usize)
			.filter_map(|(who, s)| {
				// Eligibility is re-read here and not trusted from the day they joined.
				// Every gate that reads a *state* rather than a score can stop being true
				// while the member sits: a term ends, a court seat is vacated for silence, a
				// region is cancelled, an operating record develops a pattern. Checked only
				// at the door, a stratum would go on seating people the register no longer
				// recognises -- and the disqualifying gates would disqualify nobody who was
				// already inside, which is the whole of what they are for.
				(s == stratum
					&& bonded.as_ref().map_or(true, |b| b.contains(&who))
					&& T::HasSessionKeys::has_keys(&who)
					&& Self::stands_for(&who, stratum).is_ok())
				.then_some(who)
			})
			.collect()
	}

	/// Freeze every stratum's candidates for `era`'s draw (see `FrozenCandidates`).
	pub(crate) fn freeze_candidates(era: u32) {
		let lists = Strata::<T>::get()
			.iter()
			.map(|c| (c.id, BoundedVec::truncate_from(Self::candidates(c.id))))
			.collect::<Vec<_>>();
		let regions = lists
			.iter()
			.find(|(id, _)| *id == StratumId::Geography)
			.map(|(_, list)| {
				list.iter()
					.filter_map(|who| T::Scores::region_of(who).map(|r| (who.clone(), r)))
					.collect::<Vec<_>>()
			})
			.unwrap_or_default();
		FrozenRegions::<T>::put((era, BoundedVec::truncate_from(regions)));
		FrozenCandidates::<T>::put((era, BoundedVec::truncate_from(lists)));
	}

	/// The geography stratum's candidates, grouped by region and in index order.
	///
	/// Sorted so the rotation below is a function of the era and the regions present, and not
	/// of whatever order the pool happens to iterate in -- storage order is not something a
	/// reader can reproduce, and a seat allocation nobody can reproduce is not auditable.
	///
	/// `region_of` is the region each held at the freeze where the list is frozen, and the live
	/// one where it is not.
	fn group_by_region(
		pool: &[T::AccountId],
		region_of: impl Fn(&T::AccountId) -> Option<u8>,
	) -> Vec<(u8, Vec<T::AccountId>)> {
		let mut groups: Vec<(u8, Vec<T::AccountId>)> = Vec::new();
		for who in pool.iter().cloned() {
			let Some(region) = region_of(&who) else { continue };
			match groups.iter_mut().find(|(r, _)| *r == region) {
				Some((_, members)) => members.push(who),
				None => groups.push((region, alloc::vec![who])),
			}
		}
		groups.sort_by_key(|(r, _)| *r);
		groups
	}

	/// Which regions take this era's geography seats.
	///
	/// Three seats and six regions, so a uniform draw over the whole marked pool would let the
	/// most populous region take all three and the region label would decide nothing -- the
	/// stratum would be "citizens a notary vouched for", which is not what it is named after.
	/// Instead the seats rotate: the regions present are ordered, an offset advances with the
	/// era, and three consecutive regions each supply one member. Six regions complete a cycle
	/// in two eras, and every region present is served before any is served twice.
	///
	/// The rotation is deliberately *not* random. Randomness is what decides which member of a
	/// region sits; which regions are served is a distribution guarantee, and a guarantee that
	/// holds only on average is not one.
	pub(crate) fn regions_for_era(era: u32, present: usize) -> Vec<usize> {
		if present == 0 {
			return Vec::new();
		}
		let take = core::cmp::min(SEATS_PER_STRATUM as usize, present);
		// The offset advances by a whole eraful, not by one. Advancing by one would overlap
		// consecutive eras -- 0,1,2 then 1,2,3 -- so two eras would reach four regions instead
		// of six and the two at the back of the list would wait far longer than the two at the
		// front. Advancing by `take` serves every region once before any is served twice.
		let offset = (era as usize).saturating_mul(take) % present;
		(0..take).map(|i| (offset + i) % present).collect()
	}

	/// Draw a committee for the next era.
	///
	/// A stratum that misses its floor stands down and the committee is smaller for it.
	/// Its seats are never given to another stratum: that repair would concentrate the very
	/// power the strata exist to divide, so `seat` does not offer it.
	pub(crate) fn do_seat_committee() -> Result<Seating, Error<T>> {
		let outcome = Self::try_seat_committee();
		// The round is spent whether or not it produced a committee. Its preimages are
		// public now, and so is the relay value, so carrying either into another draw would
		// draw from a seed anyone can recompute. The frozen lists belong to this draw too.
		NextSeed::<T>::kill();
		RelayEntropy::<T>::kill();
		FrozenCandidates::<T>::kill();
		FrozenRegions::<T>::kill();
		outcome
	}

	fn try_seat_committee() -> Result<Seating, Error<T>> {
		let strata = Strata::<T>::get();

		// One list per stratum, drawn once and used for both decisions. `seat` used to judge
		// a stratum on `StratumSize`, which counts membership, while the draw ran against a
		// filtered list -- and when the two disagreed the draw came back short and the whole
		// era failed. Members deregistering their keys was enough to do it. Judging and
		// drawing from the same list means they cannot disagree.
		//
		// The lists frozen when the commit third closed, where there are some for this era;
		// `force_new_era` between eras has none and reads them live.
		let era = CurrentEra::<T>::get().saturating_add(1);
		let frozen = FrozenCandidates::<T>::get().filter(|(e, _)| *e == era).map(|(_, l)| l);
		let pools: Vec<Vec<T::AccountId>> = strata
			.iter()
			.map(|c| {
				frozen
					.as_ref()
					.and_then(|f| f.iter().find(|(id, _)| *id == c.id))
					// A ban takes effect at once, frozen list or not: an offence after the freeze
					// is not something a member can bring on themselves for free, so dropping the
					// banned cannot be used to move anyone up a list.
					.map(|(_, list)| {
						let now = CurrentEra::<T>::get();
						list.iter()
							.filter(|who| Banned::<T>::get(who).map_or(true, |until| now >= until))
							.cloned()
							.collect()
					})
					.unwrap_or_else(|| Self::candidates(c.id))
			})
			.collect();
		// Looked up once for every member of the pool: a map, not a walk of the list each time.
		let frozen_regions = FrozenRegions::<T>::get()
			.filter(|(e, _)| *e == era)
			.map(|(_, regions)| regions.into_iter().collect::<BTreeMap<_, _>>());
		let by_region = Self::group_by_region(
			strata
				.iter()
				.position(|c| c.id == StratumId::Geography)
				.map(|i| pools[i].as_slice())
				.unwrap_or(&[]),
			|who| match &frozen_regions {
				Some(regions) => regions.get(who).copied(),
				None => T::Scores::region_of(who),
			},
		);

		let sizes: Vec<u32> = strata
			.iter()
			.zip(pools.iter())
			.map(|(c, pool)| {
				// Geography needs one region per seat, so fewer regions than seats means the
				// stratum cannot be drawn however many marks exist. Reported as zero here
				// rather than discovered in the draw: `seat` decides seating from this number,
				// and a stratum that stands down leaves a committee of twenty-four with its
				// seats unredistributed.
				if c.id == StratumId::Geography && by_region.len() < SEATS_PER_STRATUM as usize {
					0
				} else {
					pool.len() as u32
				}
			})
			.collect();

		let seating = seat(&strata, &sizes).map_err(|e| match e {
			InvariantError::TooFewStrata
			| InvariantError::CommitteeTooSmall
			| InvariantError::LengthMismatch
			| InvariantError::EmptyStratum
			| InvariantError::DuplicateStratum
			| InvariantError::CommitteeTooLarge
			| InvariantError::DegenerateCommitteeSize
			| InvariantError::FloorTooLow => Error::<T>::UnseatableConfiguration,
		})?;

		let mut committee = Vec::with_capacity(seating.n as usize);
		for cfg in seating.seated.iter() {
			let pool = strata
				.iter()
				.position(|c| c.id == cfg.id)
				.map(|i| pools[i].clone())
				.unwrap_or_default();
			// Geography draws once per region rather than once for the stratum, so that the
			// three seats land in three different places. Every other stratum draws once.
			let drawn = if cfg.id == StratumId::Geography {
				let mut picked = Vec::with_capacity(cfg.seats as usize);
				for i in Self::regions_for_era(era, by_region.len()) {
					let (region, members) = &by_region[i];
					// Salted with the region: without it every region would be shuffled by
					// the same domain and each would return the same position of its own list.
					let one = T::Sortition::select(era, cfg.id, members, 1, &[*region])
						.ok_or(Error::<T>::UnseatableConfiguration)?;
					picked.extend(one);
				}
				picked
			} else {
				T::Sortition::select(era, cfg.id, &pool, cfg.seats, &[])
					.ok_or(Error::<T>::UnseatableConfiguration)?
			};
			// `seat` judged this stratum on `StratumSize`, which counts pool membership;
			// `candidates` filters that same pool by session keys. If enough members have
			// deregistered, the draw comes back short -- and a short draw seated anyway
			// would announce a committee, and a quorum, that do not exist.
			ensure!(drawn.len() as u32 == cfg.seats, Error::<T>::UnseatableConfiguration);
			committee.extend(drawn);
		}

		// The ceiling is named once, in the primitives crate, and `CurrentCommittee` is
		// declared against the same constant -- two places that must agree should not be two
		// numbers. `seat` already refuses configurations above it, so this conversion cannot
		// fail today; the branch stays because a future change to `seat` should surface as a
		// refused era rather than a panic.
		let bounded: BoundedVec<
			T::AccountId,
			ConstU32<{ pezkuwi_tnpos_primitives::invariant::MAX_COMMITTEE }>,
		> = committee.try_into().map_err(|_| Error::<T>::UnseatableConfiguration)?;

		let unseated: Vec<StratumId> = strata
			.iter()
			.filter(|c| !seating.seated.iter().any(|s| s.id == c.id))
			.map(|c| c.id)
			.collect();

		CurrentEra::<T>::put(era);
		EraStart::<T>::put(pezframe_system::Pezpallet::<T>::block_number());
		CurrentCommittee::<T>::put(&bounded);

		Self::deposit_event(Event::CommitteeSeated {
			era,
			size: seating.n,
			quorum: seating.quorum(),
			unseated,
		});

		// Hand it to the chain that will validate with it.
		Self::export_committee(era);

		Ok(seating)
	}
}
