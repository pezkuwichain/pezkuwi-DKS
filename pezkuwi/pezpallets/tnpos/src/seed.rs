// This file is part of PezkuwiChain.

// Copyright (C) Dijital Kurdistan Tech Institute
// SPDX-License-Identifier: Apache-2.0

//! Phase 1 randomness: a participatory commit-reveal.
//!
//! `RandomnessFromOneEpochAgo` is computable by everyone an epoch ahead and can be nudged
//! by whoever authors the epoch's last blocks -- both fatal for a draw whose whole value is
//! that nobody can see it coming. Commit-reveal is unpredictable as long as one contributor
//! is honest, which is enough to run on Zagros while ring-VRF lands in phase 2.
//!
//! A round belongs to exactly one era and has two non-overlapping halves: commits only in
//! the first half, reveals only in the second. Without that split a member could wait for
//! everyone else to reveal and then commit and reveal in the same block with a preimage
//! chosen to land the seed where they want -- that is not withholding, it is picking the
//! committee. The seed itself is spent the moment its era is drawn (see `sample.rs`):
//! every preimage is public the instant it is revealed, so carrying a spent seed into
//! another era would let anyone compute that era's committee in advance.

use crate::*;
use pezframe_support::weights::WeightMeter;
use pezsp_io::hashing::blake2_256;

impl<T: Config> Pezpallet<T> {
	/// The era a contribution made now is building a seed for, and whether that round's
	/// commit half is still open.
	fn round(now: BlockNumberFor<T>) -> (u32, bool) {
		let half = T::EraLength::get() / 2u32.into();
		let commit_open = now < EraStart::<T>::get().saturating_add(half);
		(CurrentEra::<T>::get().saturating_add(1), commit_open)
	}

	/// Refuse a change to who is drawn once the seed can start to be seen.
	///
	/// The candidate lists are read when the era turns, and every reveal makes the seed
	/// public a little more; after the last one anybody can compute the draw. If the pool
	/// were still open then, a member holding several places in a stratum could try which of
	/// them to withdraw -- or which new ones to add -- until the draw landed the seats on
	/// theirs, and nine of twenty-seven seats stop finality. So the pool is fixed when the
	/// commit half closes, while nobody yet knows anything about the seed, and opens again
	/// when the era turns. What remains is giving up a place by losing what it stands on --
	/// a stake, a citizenship -- which costs more than the seat it would steer.
	///
	/// Only a round that is building a seed closes it: one with a commitment still to reveal
	/// or a reveal already mixed in. A round nobody committed to draws nothing, so there is
	/// nothing to steer and no reason to keep anyone in or out.
	pub(crate) fn ensure_pool_open() -> DispatchResult {
		let (era, commit_open) = Self::round(pezframe_system::Pezpallet::<T>::block_number());
		if commit_open {
			return Ok(());
		}
		let seeding = NextSeed::<T>::get().is_some_and(|(_, e)| e == era)
			|| SeedCommitments::<T>::iter_prefix(era).next().is_some();
		ensure!(!seeding, Error::<T>::PoolClosedForTheDraw);
		Ok(())
	}

	pub(crate) fn do_commit_seed(who: T::AccountId, hash: [u8; 32]) -> DispatchResult {
		ensure!(PoolMembers::<T>::contains_key(&who), Error::<T>::NotInPool);
		let (era, commit_open) = Self::round(pezframe_system::Pezpallet::<T>::block_number());
		// The commit half must close before any reveal is seen. Without that deadline a
		// member could wait for everyone else to reveal, then commit and reveal in one
		// block with a preimage chosen to land the seed where they want -- that is not
		// withholding, it is picking the committee.
		ensure!(commit_open, Error::<T>::CommitWindowClosed);
		ensure!(!SeedCommitments::<T>::contains_key(era, &who), Error::<T>::AlreadyCommitted);
		SeedCommitments::<T>::insert(era, &who, hash);
		Ok(())
	}

	pub(crate) fn do_reveal_seed(who: T::AccountId, preimage: [u8; 32]) -> DispatchResult {
		let (era, commit_open) = Self::round(pezframe_system::Pezpallet::<T>::block_number());
		ensure!(!commit_open, Error::<T>::RevealWindowNotOpen);
		let commitment = SeedCommitments::<T>::take(era, &who).ok_or(Error::<T>::NoCommitment)?;
		ensure!(blake2_256(&preimage) == commitment, Error::<T>::BadReveal);

		// Mix rather than replace: a contributor who reveals last must not be able to pick
		// the outcome by choosing when to speak.
		NextSeed::<T>::mutate(|slot| {
			let base = match slot {
				Some((seed, e)) if *e == era => *seed,
				_ => [0u8; 32],
			};
			let mut buf = [0u8; 64];
			buf[..32].copy_from_slice(&base);
			buf[32..].copy_from_slice(&preimage);
			*slot = Some((blake2_256(&buf), era));
		});
		Ok(())
	}

	/// Most commitments one `on_idle` pass clears, however much weight it is given.
	const MAX_CLEARED_PER_PASS: u32 = 1_000;

	/// What clearing one commitment costs, or looking at one era that has none: reading and
	/// removing it, the trie nodes that proves, and banning the member who withheld it.
	fn clearing_weight_per_commitment() -> Weight {
		T::DbWeight::get()
			.reads_writes(1, 1)
			.saturating_add(Weight::from_parts(0, 150))
			.saturating_add(T::WeightInfo::report_offence())
	}

	/// How many commitments `remaining` pays for, at most `MAX_CLEARED_PER_PASS`.
	fn commitments_affordable(remaining: Weight, each: Weight) -> u32 {
		let by = |have: u64, per: u64| if per == 0 { u64::MAX } else { have / per };
		by(remaining.ref_time(), each.ref_time())
			.min(by(remaining.proof_size(), each.proof_size()))
			.min(u64::from(Self::MAX_CLEARED_PER_PASS)) as u32
	}

	/// Clear what was committed to rounds already spent, within `limit`, and ban whoever
	/// committed and never revealed.
	///
	/// The round open now is for `CurrentEra + 1`; every era up to `CurrentEra` has been
	/// drawn, and its commitments can no longer be revealed. A commitment still here was
	/// withheld: the last to reveal sees what the seed will be and can decline, steering the
	/// draw for nothing. That costs what being seated and not voting costs (Serok
	/// 2026-10-22), whether or not the member has left the pool since.
	pub(crate) fn clear_spent_rounds(limit: Weight) -> Weight {
		let mut meter = WeightMeter::with_limit(limit);
		// The cursor and the current era, and the cursor written back.
		if meter.try_consume(T::DbWeight::get().reads_writes(2, 1)).is_err() {
			return Weight::zero();
		}
		let current = CurrentEra::<T>::get();
		let start = NextSeedEraToClear::<T>::get();
		let each = Self::clearing_weight_per_commitment();
		let mut era = start;
		while era <= current {
			let budget = Self::commitments_affordable(meter.remaining(), each);
			if budget == 0 {
				break;
			}
			let withheld: Vec<T::AccountId> = SeedCommitments::<T>::drain_prefix(era)
				.take(budget as usize)
				.map(|(who, _)| who)
				.collect();
			let cleared = withheld.len() as u32;
			for who in withheld {
				let _ = Self::do_report_offence(who, Offence::SeedWithheld);
			}
			// An empty era still costs a look.
			meter.consume(each.saturating_mul(u64::from(cleared.max(1))));
			// Fewer than there was room for means the era ran out. Exactly as many leaves
			// one more look, which finds it empty.
			if cleared == budget {
				break;
			}
			era = era.saturating_add(1);
		}
		if era != start {
			NextSeedEraToClear::<T>::put(era);
		}
		meter.consumed()
	}
}

/// Phase 1 `Sortition`: mixed commit-reveal seed, spent through `sample_k`.
pub struct CommitRevealSortition<T>(core::marker::PhantomData<T>);

impl<T: Config> pezkuwi_tnpos_primitives::sortition::Sortition<T::AccountId>
	for CommitRevealSortition<T>
{
	fn select(
		era: u32,
		stratum: StratumId,
		candidates: &[T::AccountId],
		k: u32,
		salt: &[u8],
	) -> Option<Vec<T::AccountId>> {
		// No contribution this era means no draw. Refusing degrades the committee; the
		// alternative -- a predictable fallback seed -- would hand the draw to whoever
		// stayed silent.
		//
		// A seed belongs to one era. An era with no round of its own draws nothing rather
		// than reusing a value everyone can already compute.
		let (base, seed_era) = NextSeed::<T>::get()?;
		if seed_era != era {
			return None;
		}
		let mut buf = [0u8; 36];
		buf[..32].copy_from_slice(&base);
		buf[32..].copy_from_slice(&era.to_le_bytes());
		let seed = blake2_256(&buf);
		let mut domain = alloc::vec::Vec::with_capacity(1 + salt.len());
		domain.push(stratum as u8);
		domain.extend_from_slice(salt);
		Some(pezkuwi_tnpos_primitives::sortition::sample_k(candidates, k, &seed, &domain))
	}
}
