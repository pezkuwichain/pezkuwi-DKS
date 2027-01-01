// This file is part of PezkuwiChain.

// Copyright (C) Dijital Kurdistan Tech Institute
// SPDX-License-Identifier: Apache-2.0

//! Phase 1 randomness: a participatory commit-reveal, mixed with the relay's epoch randomness.
//!
//! Commit-reveal alone is not enough (audit 2026-12-17, STAKING-1): a member who is the only
//! one to commit chooses the seed outright, and since the pool is public they can try
//! preimages offline until the committee suits them; several committers choose among the
//! orders they reveal in. So every draw also mixes in the relay's BABE randomness for the
//! epoch the draw falls in (`RelayEntropy`), which nobody can know when they commit or reveal.
//!
//! That value is public from the start of the epoch before -- relay epochs are an hour, so up
//! to two hours before a draw -- and so is the commit-reveal seed once revealed. Either alone
//! is harmless; together they are the draw. So a round is cut in three: commits in the first
//! third of the era, reveals until its half, and nothing after. When the commit third closes
//! each stratum's candidate list is frozen and the draw reads the frozen lists, so neither
//! leaving the pool nor dropping eligibility afterwards can move anyone up a list (REG-7).
//! Everything a committer or a member controls is fixed three hours before the draw, an hour
//! before anybody can know the relay value it is mixed with.
//!
//! The relay value is one for the whole epoch, so the collator building a block cannot choose
//! among values by choosing a relay parent, nor by leaving the key out of its proof: there is
//! no draw without the value, and the next block draws with the same one. With it in, a round
//! nobody committed to is drawn from it alone rather than refused, so the committee rotates
//! even when no member commits (STAKING-3). What is left is BABE's own: the relay authors at
//! the end of the epoch that fixes the value can each withhold their block. Ring-VRF in phase
//! 2 removes that.
//!
//! A round belongs to exactly one era, and commits and reveals never overlap: commits only in
//! the first third, reveals only after it. Without that split a member could wait for
//! everyone else to reveal and then commit and reveal in the same block with a preimage
//! chosen to land the seed where they want -- that is not withholding, it is picking the
//! committee. The seed itself is spent the moment its era is drawn (see `sample.rs`):
//! every preimage is public the instant it is revealed, so carrying a spent seed into
//! another era would let anyone compute that era's committee in advance. The relay value is
//! spent with it.

use crate::*;
use pezframe_support::weights::WeightMeter;
use pezsp_io::hashing::blake2_256;

/// Where a seed round stands within its era.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Phase {
	/// Commitments are taken and the pool is open.
	Commit,
	/// Reveals are taken; the pool and the candidate lists are frozen.
	Reveal,
	/// Nothing is taken until the era turns.
	Quiet,
}

impl<T: Config> Pezpallet<T> {
	/// Where the commit third and the reveal window end, counted from the era's start.
	pub(crate) fn phase_ends() -> (BlockNumberFor<T>, BlockNumberFor<T>) {
		let era = T::EraLength::get();
		(era / 3u32.into(), era / 2u32.into())
	}

	/// The era a contribution made now is building a seed for, and where its round stands.
	pub(crate) fn round(now: BlockNumberFor<T>) -> (u32, Phase) {
		let start = EraStart::<T>::get();
		let (commit_end, reveal_end) = Self::phase_ends();
		let phase = if now < start.saturating_add(commit_end) {
			Phase::Commit
		} else if now < start.saturating_add(reveal_end) {
			Phase::Reveal
		} else {
			Phase::Quiet
		};
		(CurrentEra::<T>::get().saturating_add(1), phase)
	}

	/// Refuse a change to the pool once its candidate lists are frozen.
	///
	/// The draw reads the lists frozen when the commit third closes (`freeze_candidates`).
	/// A member who left after that would still be on them, and one who joined would not be
	/// drawn, so the pool stays as it was frozen until the era turns. It opens again then.
	pub(crate) fn ensure_pool_open() -> DispatchResult {
		let (_, phase) = Self::round(pezframe_system::Pezpallet::<T>::block_number());
		ensure!(phase == Phase::Commit, Error::<T>::PoolClosedForTheDraw);
		Ok(())
	}

	pub(crate) fn do_commit_seed(who: T::AccountId, hash: [u8; 32]) -> DispatchResult {
		ensure!(PoolMembers::<T>::contains_key(&who), Error::<T>::NotInPool);
		let (era, phase) = Self::round(pezframe_system::Pezpallet::<T>::block_number());
		// The commit half must close before any reveal is seen. Without that deadline a
		// member could wait for everyone else to reveal, then commit and reveal in one
		// block with a preimage chosen to land the seed where they want -- that is not
		// withholding, it is picking the committee.
		ensure!(phase == Phase::Commit, Error::<T>::CommitWindowClosed);
		ensure!(!SeedCommitments::<T>::contains_key(era, &who), Error::<T>::AlreadyCommitted);
		SeedCommitments::<T>::insert(era, &who, hash);
		Ok(())
	}

	pub(crate) fn do_reveal_seed(who: T::AccountId, preimage: [u8; 32]) -> DispatchResult {
		let (era, phase) = Self::round(pezframe_system::Pezpallet::<T>::block_number());
		ensure!(phase != Phase::Commit, Error::<T>::RevealWindowNotOpen);
		// Reveals close well before anybody can know the relay value the seed is mixed with,
		// so withholding a reveal cannot be decided against it.
		ensure!(phase == Phase::Reveal, Error::<T>::RevealWindowClosed);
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

	/// Note the relay's randomness for the epoch this People block's relay parent is in.
	///
	/// Called by the runtime once per block from the verified relay state proof.
	pub fn note_relay_entropy(randomness: [u8; 32]) {
		RelayEntropy::<T>::put((randomness, pezframe_system::Pezpallet::<T>::block_number()));
	}

	/// The relay value noted by this block or the previous one, if either did.
	///
	/// A draw at the era turn runs in `on_initialize`, before this block's own proof is read,
	/// so there the freshest value is the previous block's; `force_new_era` runs after it and
	/// finds this block's. Anything older is not used: everybody has seen it.
	pub(crate) fn fresh_relay_entropy() -> Option<[u8; 32]> {
		let now = pezframe_system::Pezpallet::<T>::block_number();
		RelayEntropy::<T>::get()
			.filter(|(_, noted)| noted.saturating_add(1u32.into()) >= now)
			.map(|(randomness, _)| randomness)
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

	/// Drop what was committed to the round open now, if that round is being cut short.
	///
	/// A draw forced before the reveal window has closed ends a round its members could
	/// not have finished: some had no chance to reveal yet, and the rest still had time.
	/// Their commitments would be found afterwards under an era already drawn and read as
	/// withheld, and every one of them banned for something the manager did. They are
	/// dropped here instead. Once the window has closed a commitment still standing was
	/// withheld, and it is left for `clear_spent_rounds` to find.
	pub(crate) fn forgive_a_round_cut_short() {
		let (era, phase) = Self::round(pezframe_system::Pezpallet::<T>::block_number());
		if phase != Phase::Quiet {
			let _ = SeedCommitments::<T>::clear_prefix(era, u32::MAX, None);
		}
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
		// A seed belongs to one era: reveals made for another round are not used, so a
		// value everyone can already compute is never drawn from again.
		let revealed = NextSeed::<T>::get().filter(|(_, e)| *e == era).map(|(seed, _)| seed);
		// No relay value, no draw. The reveals alone are what a sole committer chooses, and
		// the collator building the block decides whether the proof carries the value: a
		// draw that went ahead without it would hand that collator the choice.
		let relay = Pezpallet::<T>::fresh_relay_entropy()?;
		let mut buf = [0u8; 68];
		buf[..32].copy_from_slice(&revealed.unwrap_or([0u8; 32]));
		buf[32..36].copy_from_slice(&era.to_le_bytes());
		buf[36..].copy_from_slice(&relay);
		let seed = blake2_256(&buf);
		let mut domain = alloc::vec::Vec::with_capacity(1 + salt.len());
		domain.push(stratum as u8);
		domain.extend_from_slice(salt);
		Some(pezkuwi_tnpos_primitives::sortition::sample_k(candidates, k, &seed, &domain))
	}
}
