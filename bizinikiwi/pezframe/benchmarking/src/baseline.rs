// This file is part of Bizinikiwi.

// Copyright (C) Parity Technologies (UK) Ltd. and Dijital Kurdistan Tech Institute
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

//! A set of benchmarks which can establish a global baseline for all other
//! benchmarking. These benchmarks do not require a pezpallet to be deployed.

#![cfg(feature = "runtime-benchmarks")]

use crate::benchmarks;
use alloc::{vec, vec::Vec};
use pezframe_system::Pezpallet as System;
use pezsp_core::duqat;
use pezsp_runtime::{
	traits::{AppVerify, Hash, Verify},
	AccountId32, DuqatSignature, MultiSignature, RuntimeAppPublic,
};

mod crypto {
	use pezsp_application_crypto::{app_crypto, sr25519, KeyTypeId};

	pub const TEST_KEY_TYPE_ID: KeyTypeId = KeyTypeId(*b"test");
	app_crypto!(sr25519, TEST_KEY_TYPE_ID);
}
pub type SignerId = crypto::Public;

/// The message the duqat fixture signs. Signed payloads above 256 bytes are hashed before
/// signing, so 256 bytes is the longest message a transaction signature ever covers.
pub const DUQAT_FIXTURE_MESSAGE: [u8; 256] = [0x42; 256];

/// A duqat signature on [`DUQAT_FIXTURE_MESSAGE`] and the account it belongs to.
///
/// A runtime cannot sign with a duqat key (that needs `full_crypto`, which no runtime builds
/// with, and there is no host function for ML-DSA), so the benchmark verifies a signature made
/// ahead of time. `write_duqat_fixture` below regenerates the two files.
pub fn duqat_fixture() -> (MultiSignature, AccountId32) {
	let public = duqat::Public::from_raw(*include_bytes!("duqat_fixture/public.bin"));
	let signature = duqat::Signature::from_raw(*include_bytes!("duqat_fixture/signature.bin"));
	let who = AccountId32::from(duqat::account_id(&public));
	(DuqatSignature { public, signature }.into(), who)
}

pub struct Pezpallet<T: Config>(System<T>);
pub trait Config: pezframe_system::Config {}

benchmarks! {
	addition {
		let i in 0 .. 1_000_000;
		let mut start = 0;
	}: {
		(0..i).for_each(|_| start += 1);
	} verify {
		assert_eq!(start, i);
	}

	subtraction {
		let i in 0 .. 1_000_000;
		let mut start = u32::MAX;
	}: {
		(0..i).for_each(|_| start -= 1);
	} verify {
		assert_eq!(start, u32::MAX - i);
	}

	multiplication {
		let i in 0 .. 1_000_000;
		let mut out = 0;
	}:  {
		(1..=i).for_each(|j| out = 2 * j);
	} verify {
		assert_eq!(out, 2 * i);
	}

	division {
		let i in 0 .. 1_000_000;
		let mut out = 0;
	}: {
		(0..=i).for_each(|j| out = j / 2);
	} verify {
		assert_eq!(out, i / 2);
	}

	hashing {
		let mut hash = T::Hash::default();
	}: {
		(0..=100_000u32).for_each(|j| hash = T::Hashing::hash(&j.to_be_bytes()));
	} verify {
		assert!(hash != T::Hash::default());
	}

	sr25519_verification {
		let i in 0 .. 100;

		let public = SignerId::generate_pair(None);

		let sigs_count: u8 = i.try_into().unwrap();
		let msg_and_sigs: Vec<_> = (0..sigs_count).map(|j| {
			let msg = vec![j, j];
			(msg.clone(), public.sign(&msg).unwrap())
		})
		.collect();
	}: {
		msg_and_sigs.iter().for_each(|(msg, sig)| {
			assert!(sig.verify(&msg[..], &public));
		});
	}

	// A duqat signature verified the way a signed transaction is: `MultiSignature::verify`
	// against the account, which hashes the carried key, checks the sr25519 half through the
	// host function and the ML-DSA-87 half in the runtime itself. Comparing it with
	// `sr25519_verification` gives what a duqat signature costs on top of a classic one.
	duqat_verification {
		let i in 0 .. 100;

		let (sig, who) = duqat_fixture();
	}: {
		(0..i).for_each(|_| {
			assert!(sig.verify(&DUQAT_FIXTURE_MESSAGE[..], &who));
		});
	}

	impl_benchmark_test_suite!(
		Pezpallet,
		mock::new_test_ext(),
		mock::Test,
	);
}

#[cfg(test)]
mod duqat_fixture_tests {
	use super::*;
	use pezsp_core::Pair;

	#[test]
	fn the_fixture_verifies_and_a_flipped_byte_does_not() {
		let (sig, who) = duqat_fixture();
		assert!(sig.verify(&DUQAT_FIXTURE_MESSAGE[..], &who));

		let MultiSignature::Duqat(inner) = sig.clone() else { panic!("not duqat") };
		// One byte in each half of the signature, and the message.
		for at in [3, 64 + 3] {
			let mut bad = inner.clone();
			let mut raw = bad.signature.0;
			raw[at] ^= 1;
			bad.signature = duqat::Signature::from_raw(raw);
			assert!(!MultiSignature::from(*bad).verify(&DUQAT_FIXTURE_MESSAGE[..], &who));
		}
		assert!(!sig.verify(&[0x43u8; 256][..], &who));
	}

	// The fixture is the key `write_duqat_fixture` makes today. A key made before the generator
	// learned to skip ids that read as an EC public key was refused by `verify`, which left the
	// benchmark unable to run; a stale fixture fails here rather than in the benchmark.
	#[test]
	fn the_fixture_is_the_current_key_for_its_seed() {
		let (_, who) = duqat_fixture();
		let pair = duqat::Pair::from_seed(&[0x44; 32]);
		assert_eq!(*include_bytes!("duqat_fixture/public.bin"), pair.public().0);
		let id: &[u8; 32] = who.as_ref();
		assert!(!duqat::is_classical_public_key(id));
	}

	/// `cargo test -p pezframe-benchmarking --features runtime-benchmarks write_duqat_fixture -- --ignored`
	#[test]
	#[ignore]
	fn write_duqat_fixture() {
		let pair = duqat::Pair::from_seed(&[0x44; 32]);
		let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/duqat_fixture");
		std::fs::create_dir_all(dir).unwrap();
		std::fs::write(format!("{dir}/public.bin"), pair.public().0).unwrap();
		std::fs::write(format!("{dir}/signature.bin"), pair.sign(&DUQAT_FIXTURE_MESSAGE).0)
			.unwrap();
	}
}

#[cfg(test)]
pub mod mock {
	use pezframe_support::derive_impl;
	use pezsp_runtime::{testing::H256, BuildStorage};

	type AccountId = u64;
	type Nonce = u32;

	type Block = pezframe_system::mocking::MockBlock<Test>;

	pezframe_support::construct_runtime!(
		pub enum Test
		{
			System: pezframe_system,
		}
	);

	#[derive_impl(pezframe_system::config_preludes::TestDefaultConfig)]
	impl pezframe_system::Config for Test {
		type BaseCallFilter = pezframe_support::traits::Everything;
		type BlockWeights = ();
		type BlockLength = ();
		type DbWeight = ();
		type RuntimeOrigin = RuntimeOrigin;
		type Nonce = Nonce;
		type RuntimeCall = RuntimeCall;
		type Hash = H256;
		type Hashing = ::pezsp_runtime::traits::BlakeTwo256;
		type AccountId = AccountId;
		type Lookup = pezsp_runtime::traits::IdentityLookup<Self::AccountId>;
		type Block = Block;
		type RuntimeEvent = RuntimeEvent;
		type BlockHashCount = ();
		type Version = ();
		type PalletInfo = PalletInfo;
		type AccountData = ();
		type OnNewAccount = ();
		type OnKilledAccount = ();
		type SystemWeightInfo = ();
		type SS58Prefix = ();
		type OnSetCode = ();
		type MaxConsumers = pezframe_support::traits::ConstU32<16>;
	}

	impl super::Config for Test {}

	pub fn new_test_ext() -> pezsp_io::TestExternalities {
		use pezsp_keystore::{testing::MemoryKeystore, KeystoreExt};

		let t = pezframe_system::GenesisConfig::<Test>::default().build_storage().unwrap();
		let mut ext = pezsp_io::TestExternalities::new(t);
		ext.register_extension(KeystoreExt::new(MemoryKeystore::new()));

		ext
	}
}
