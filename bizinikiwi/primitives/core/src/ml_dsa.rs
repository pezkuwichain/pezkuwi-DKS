// This file is part of Bizinikiwi.

// Copyright (C) Dijital Kurdistan Tech Institute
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

//! ML-DSA-87 (FIPS 204, security category 5) keys and signatures.
//!
//! This is the post-quantum half of [`crate::duqat`]. The arithmetic is the pure-Rust,
//! `no_std` implementation from Quantus Network's `qp-rusty-crystals-dilithium` (Apache-2.0),
//! which was audited by Neodyme and HashCloak. Verification runs inside the runtime as plain
//! wasm: there is no host function, so no node has to upgrade for it.
//!
//! A key is derived from a 32-byte seed. The seed is hashed under a domain tag before it reaches
//! the key generator, so the same seed never yields related keys in two schemes.

use crate::{
	crypto::{
		CryptoType, CryptoTypeId, DeriveError, DeriveJunction, Pair as TraitPair, PublicBytes,
		SecretStringError, SignatureBytes,
	},
	proof_of_possession::NonAggregatable,
};

use alloc::vec::Vec;
use qp_rusty_crystals_dilithium::ml_dsa_87;

/// An identifier used to match public keys against ML-DSA-87 keys.
pub const CRYPTO_ID: CryptoTypeId = CryptoTypeId(*b"md87");

/// The byte length of a public key.
pub const PUBLIC_KEY_SERIALIZED_SIZE: usize = 2592;

/// The byte length of a signature.
pub const SIGNATURE_SERIALIZED_SIZE: usize = 4627;

const _: () = assert!(PUBLIC_KEY_SERIALIZED_SIZE == ml_dsa_87::PUBLICKEYBYTES);
const _: () = assert!(SIGNATURE_SERIALIZED_SIZE == ml_dsa_87::SIGNBYTES);

/// Domain tag hashed with the seed before key generation.
const KEYGEN_DOMAIN: &[u8] = b"pezkuwi/ml-dsa-87/keygen";

/// Domain tag for hard derivation.
const HDKD_DOMAIN: &str = "MlDsa87HDKD";

/// A secret seed.
type Seed = [u8; 32];

#[doc(hidden)]
pub struct MlDsa87Tag;

/// A public key.
pub type Public = PublicBytes<PUBLIC_KEY_SERIALIZED_SIZE, MlDsa87Tag>;

/// A signature.
pub type Signature = SignatureBytes<SIGNATURE_SERIALIZED_SIZE, MlDsa87Tag>;

/// Proof of possession is a signature over the ownership statement.
pub type ProofOfPossession = Signature;

/// A key pair.
///
/// Only the seed and the public key are kept. The expanded secret key is several kilobytes on the
/// heap and is rebuilt for each signature, then wiped, so no copy of it outlives the call.
#[derive(Clone)]
pub struct Pair {
	seed: Seed,
	public: Public,
}

impl Drop for Pair {
	fn drop(&mut self) {
		use zeroize::Zeroize;
		self.seed.zeroize();
	}
}

fn keypair_from_seed(seed: &Seed) -> ml_dsa_87::Keypair {
	use codec::Encode;
	let mut entropy = (KEYGEN_DOMAIN, seed).using_encoded(pezsp_crypto_hashing::blake2_256);
	// `SensitiveBytes32::new` wipes `entropy` in place and the keygen wipes its own copy.
	let mut entropy = qp_rusty_crystals_dilithium::SensitiveBytes32::new(&mut entropy);
	ml_dsa_87::Keypair::generate(&mut entropy)
}

fn derive_hard_junction(secret_seed: &Seed, cc: &[u8; 32]) -> Seed {
	use codec::Encode;
	(HDKD_DOMAIN, secret_seed, cc).using_encoded(pezsp_crypto_hashing::blake2_256)
}

impl Pair {
	/// Get the seed for this key.
	pub fn seed(&self) -> Seed {
		self.seed
	}

	/// Sign `message` under the FIPS 204 context string `ctx` (at most 255 bytes).
	///
	/// Signing is hedged with fresh randomness where an RNG exists (`std`) and deterministic
	/// otherwise; both produce signatures any verifier accepts.
	#[cfg(feature = "full_crypto")]
	pub fn sign_with_context(&self, message: &[u8], ctx: &[u8]) -> Signature {
		let keypair = keypair_from_seed(&self.seed);
		#[cfg(feature = "std")]
		let hedge = {
			let mut rnd = [0u8; 32];
			rand::RngCore::fill_bytes(&mut rand::rngs::OsRng, &mut rnd);
			Some(qp_rusty_crystals_dilithium::SensitiveBytes32::new(&mut rnd))
		};
		#[cfg(not(feature = "std"))]
		let hedge = None;
		let raw = keypair
			.sign(message, Some(ctx), hedge.as_ref())
			.expect("message is within the 64 MiB limit and ctx within 255 bytes; qed");
		Signature::from_raw(raw)
	}

	/// Verify `sig` on `message` under the context string `ctx`.
	pub fn verify_with_context(
		sig: &Signature,
		message: &[u8],
		ctx: &[u8],
		public: &Public,
	) -> bool {
		let Ok(public) = ml_dsa_87::PublicKey::from_bytes(public.as_ref()) else { return false };
		public.verify(message, sig.as_ref(), Some(ctx))
	}
}

impl TraitPair for Pair {
	type Public = Public;
	type Seed = Seed;
	type Signature = Signature;
	type ProofOfPossession = ProofOfPossession;

	fn from_seed_slice(seed_slice: &[u8]) -> Result<Pair, SecretStringError> {
		let seed: Seed = seed_slice.try_into().map_err(|_| SecretStringError::InvalidSeedLength)?;
		let public = Public::from_raw(keypair_from_seed(&seed).public().to_bytes());
		Ok(Pair { seed, public })
	}

	fn derive<Iter: Iterator<Item = DeriveJunction>>(
		&self,
		path: Iter,
		_seed: Option<Seed>,
	) -> Result<(Pair, Option<Seed>), DeriveError> {
		let mut acc = self.seed;
		for j in path {
			match j {
				DeriveJunction::Soft(_cc) => return Err(DeriveError::SoftKeyInPath),
				DeriveJunction::Hard(cc) => acc = derive_hard_junction(&acc, &cc),
			}
		}
		Ok((Self::from_seed(&acc), Some(acc)))
	}

	fn public(&self) -> Public {
		self.public
	}

	#[cfg(feature = "full_crypto")]
	fn sign(&self, message: &[u8]) -> Signature {
		self.sign_with_context(message, &[])
	}

	fn verify<M: AsRef<[u8]>>(sig: &Signature, message: M, public: &Public) -> bool {
		Self::verify_with_context(sig, message.as_ref(), &[], public)
	}

	fn to_raw_vec(&self) -> Vec<u8> {
		self.seed.to_vec()
	}
}

impl CryptoType for Public {
	type Pair = Pair;
}

impl CryptoType for Signature {
	type Pair = Pair;
}

impl CryptoType for Pair {
	type Pair = Pair;
}

impl NonAggregatable for Pair {}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::crypto::DEV_PHRASE;

	#[test]
	fn sign_and_verify_round_trip() {
		let pair = Pair::from_seed(&[7u8; 32]);
		let sig = pair.sign("welatî".as_bytes());
		assert!(Pair::verify(&sig, "welatî".as_bytes(), &pair.public()));
		assert!(!Pair::verify(&sig, b"welati", &pair.public()));
	}

	#[test]
	fn context_separates_signatures() {
		let pair = Pair::from_seed(&[7u8; 32]);
		let sig = pair.sign_with_context(b"msg", b"one");
		assert!(Pair::verify_with_context(&sig, b"msg", b"one", &pair.public()));
		assert!(!Pair::verify_with_context(&sig, b"msg", b"two", &pair.public()));
		assert!(!Pair::verify(&sig, b"msg", &pair.public()));
	}

	#[test]
	fn seed_is_deterministic_and_domain_separated() {
		let a = Pair::from_seed(&[1u8; 32]);
		let b = Pair::from_seed(&[1u8; 32]);
		assert_eq!(a.public(), b.public());
		assert_ne!(a.public(), Pair::from_seed(&[2u8; 32]).public());
		// The raw seed is not fed to the key generator directly.
		let mut raw = [1u8; 32];
		let undomained = ml_dsa_87::Keypair::generate(
			&mut qp_rusty_crystals_dilithium::SensitiveBytes32::new(&mut raw),
		);
		assert_ne!(a.public().0, undomained.public().to_bytes());
	}

	#[test]
	fn hard_derivation_works_and_soft_is_refused() {
		let pair = Pair::from_string(&format!("{}//Alice", DEV_PHRASE), None).unwrap();
		let again = Pair::from_string(&format!("{}//Alice", DEV_PHRASE), None).unwrap();
		assert_eq!(pair.public(), again.public());
		let bob = Pair::from_string(&format!("{}//Bob", DEV_PHRASE), None).unwrap();
		assert_ne!(pair.public(), bob.public());
		assert!(Pair::from_string(&format!("{}/soft", DEV_PHRASE), None).is_err());
	}

	#[test]
	fn degenerate_public_key_is_rejected() {
		let pair = Pair::from_seed(&[3u8; 32]);
		let sig = pair.sign(b"msg");
		assert!(!Pair::verify(&sig, b"msg", &Public::from_raw([0u8; PUBLIC_KEY_SERIALIZED_SIZE])));
	}
}
