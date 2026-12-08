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

//! Duqat ("twofold"): a hybrid of sr25519 and ML-DSA-87.
//!
//! A signature is valid only if both halves are. A quantum computer that breaks sr25519 still
//! has to forge ML-DSA-87; a flaw found in ML-DSA (structured lattices are young) still leaves
//! sr25519 standing. The cost over plain ML-DSA-87 is 96 bytes.
//!
//! Both halves are bound to the message and to this scheme:
//! - the sr25519 half signs `blake2_256(DOMAIN ++ message)`, so it is never a valid plain sr25519
//!   signature over any transaction payload;
//! - the ML-DSA-87 half signs `message` under the FIPS 204 context string `DOMAIN`.
//!
//! Both secret keys come from one 32-byte seed, each through its own domain-tagged hash, so the
//! sr25519 half is not the plain sr25519 account of the same phrase. Only hard derivation is
//! supported, because ML-DSA has no soft derivation.

use crate::{
	crypto::{
		ByteArray, CryptoType, CryptoTypeId, DeriveError, DeriveJunction, Pair as TraitPair,
		PublicBytes, SecretStringError, SignatureBytes,
	},
	ml_dsa,
	proof_of_possession::NonAggregatable,
	sr25519,
};

use alloc::vec::Vec;

/// An identifier used to match public keys against duqat keys.
pub const CRYPTO_ID: CryptoTypeId = CryptoTypeId(*b"duqt");

/// Domain tag for both halves of a signature, and for the account id derived from a key.
pub const DOMAIN: &[u8] = b"pezkuwi/duqat/v1";

/// Byte length of a public key: sr25519 public key followed by ML-DSA-87 public key.
pub const PUBLIC_KEY_SERIALIZED_SIZE: usize = 32 + ml_dsa::PUBLIC_KEY_SERIALIZED_SIZE;

/// Byte length of a signature: sr25519 signature followed by ML-DSA-87 signature.
pub const SIGNATURE_SERIALIZED_SIZE: usize = 64 + ml_dsa::SIGNATURE_SERIALIZED_SIZE;

const SR25519_SEED_DOMAIN: &[u8] = b"pezkuwi/duqat/sr25519";
const ML_DSA_SEED_DOMAIN: &[u8] = b"pezkuwi/duqat/ml-dsa-87";
const HDKD_DOMAIN: &str = "DuqatHDKD";

/// A secret seed.
type Seed = [u8; 32];

#[doc(hidden)]
pub struct DuqatTag;

/// A public key.
pub type Public = PublicBytes<PUBLIC_KEY_SERIALIZED_SIZE, DuqatTag>;

/// A signature.
pub type Signature = SignatureBytes<SIGNATURE_SERIALIZED_SIZE, DuqatTag>;

/// Proof of possession is a signature over the ownership statement.
pub type ProofOfPossession = Signature;

/// The 32-byte message the sr25519 half signs for `message`.
pub fn sr25519_message(message: &[u8]) -> [u8; 32] {
	// DOMAIN has a fixed length, so the concatenation is unambiguous.
	let mut data = Vec::with_capacity(DOMAIN.len() + message.len());
	data.extend_from_slice(DOMAIN);
	data.extend_from_slice(message);
	pezsp_crypto_hashing::blake2_256(&data)
}

/// The 32-byte account id of a duqat public key: `blake2_256(DOMAIN ++ public)`.
///
/// Hashing under the domain tag keeps duqat ids apart from every other scheme's: no sr25519 or
/// ed25519 key equals one, and an ECDSA id hashes the bare key.
pub fn account_id(public: &Public) -> [u8; 32] {
	let mut data = Vec::with_capacity(DOMAIN.len() + PUBLIC_KEY_SERIALIZED_SIZE);
	data.extend_from_slice(DOMAIN);
	data.extend_from_slice(public.as_slice());
	pezsp_crypto_hashing::blake2_256(&data)
}

/// Split a public key into its sr25519 and ML-DSA-87 halves.
pub fn split_public(public: &Public) -> (sr25519::Public, ml_dsa::Public) {
	let raw = public.as_slice();
	let sr = sr25519::Public::from_slice(&raw[..32]).expect("32 bytes; qed");
	let pq = ml_dsa::Public::from_slice(&raw[32..]).expect("2592 bytes; qed");
	(sr, pq)
}

/// Split a signature into its sr25519 and ML-DSA-87 halves.
pub fn split_signature(sig: &Signature) -> (sr25519::Signature, ml_dsa::Signature) {
	let raw = sig.as_slice();
	let sr = sr25519::Signature::try_from(&raw[..64]).expect("64 bytes; qed");
	let pq = ml_dsa::Signature::try_from(&raw[64..]).expect("4627 bytes; qed");
	(sr, pq)
}

/// A key pair.
#[derive(Clone)]
pub struct Pair {
	seed: Seed,
	sr: sr25519::Pair,
	pq: ml_dsa::Pair,
}

impl Drop for Pair {
	fn drop(&mut self) {
		use zeroize::Zeroize;
		self.seed.zeroize();
	}
}

fn sub_seed(domain: &[u8], seed: &Seed) -> Seed {
	use codec::Encode;
	(domain, seed).using_encoded(pezsp_crypto_hashing::blake2_256)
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
}

impl TraitPair for Pair {
	type Public = Public;
	type Seed = Seed;
	type Signature = Signature;
	type ProofOfPossession = ProofOfPossession;

	fn from_seed_slice(seed_slice: &[u8]) -> Result<Pair, SecretStringError> {
		let seed: Seed = seed_slice.try_into().map_err(|_| SecretStringError::InvalidSeedLength)?;
		let sr = sr25519::Pair::from_seed(&sub_seed(SR25519_SEED_DOMAIN, &seed));
		let pq = ml_dsa::Pair::from_seed(&sub_seed(ML_DSA_SEED_DOMAIN, &seed));
		Ok(Pair { seed, sr, pq })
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
		let mut raw = [0u8; PUBLIC_KEY_SERIALIZED_SIZE];
		raw[..32].copy_from_slice(self.sr.public().as_ref());
		raw[32..].copy_from_slice(self.pq.public().as_ref());
		Public::from_raw(raw)
	}

	#[cfg(feature = "full_crypto")]
	fn sign(&self, message: &[u8]) -> Signature {
		let mut raw = [0u8; SIGNATURE_SERIALIZED_SIZE];
		raw[..64].copy_from_slice(self.sr.sign(&sr25519_message(message)).as_ref());
		raw[64..].copy_from_slice(self.pq.sign_with_context(message, DOMAIN).as_ref());
		Signature::from_raw(raw)
	}

	fn verify<M: AsRef<[u8]>>(sig: &Signature, message: M, public: &Public) -> bool {
		let message = message.as_ref();
		let (sr_public, pq_public) = split_public(public);
		let (sr_sig, pq_sig) = split_signature(sig);
		sr25519::Pair::verify(&sr_sig, sr25519_message(message), &sr_public)
			&& ml_dsa::Pair::verify_with_context(&pq_sig, message, DOMAIN, &pq_public)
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

	fn alice() -> Pair {
		Pair::from_string(&format!("{}//Alice", DEV_PHRASE), None).unwrap()
	}

	#[test]
	fn sizes_are_what_the_chain_expects() {
		assert_eq!(PUBLIC_KEY_SERIALIZED_SIZE, 2624);
		assert_eq!(SIGNATURE_SERIALIZED_SIZE, 4691);
	}

	#[test]
	fn sign_and_verify_round_trip() {
		let pair = alice();
		let sig = pair.sign("welatî".as_bytes());
		assert!(Pair::verify(&sig, "welatî".as_bytes(), &pair.public()));
		assert!(!Pair::verify(&sig, b"welati", &pair.public()));
	}

	#[test]
	fn each_half_is_required() {
		let pair = alice();
		let other = Pair::from_string(&format!("{}//Bob", DEV_PHRASE), None).unwrap();
		let good = pair.sign(b"msg");
		let foreign = other.sign(b"msg");

		// Valid sr25519 half, foreign ML-DSA half.
		let mut mixed = good.0;
		mixed[64..].copy_from_slice(&foreign.0[64..]);
		assert!(!Pair::verify(&Signature::from_raw(mixed), b"msg", &pair.public()));

		// Foreign sr25519 half, valid ML-DSA half.
		let mut mixed = good.0;
		mixed[..64].copy_from_slice(&foreign.0[..64]);
		assert!(!Pair::verify(&Signature::from_raw(mixed), b"msg", &pair.public()));
	}

	#[test]
	fn halves_are_not_valid_outside_the_scheme() {
		let pair = alice();
		let sig = pair.sign(b"msg");
		let (sr_public, pq_public) = split_public(&pair.public());
		let (sr_sig, pq_sig) = split_signature(&sig);
		// The sr25519 half does not sign the raw message...
		assert!(!sr25519::Pair::verify(&sr_sig, b"msg", &sr_public));
		// ...and the ML-DSA half does not verify without the context string.
		assert!(!ml_dsa::Pair::verify(&pq_sig, b"msg", &pq_public));
	}

	#[test]
	fn sr25519_half_is_not_the_plain_account_of_the_phrase() {
		let plain = sr25519::Pair::from_string(&format!("{}//Alice", DEV_PHRASE), None).unwrap();
		let (sr_public, _) = split_public(&alice().public());
		assert_ne!(plain.public(), sr_public);
	}

	#[test]
	fn derivation_is_deterministic_and_soft_is_refused() {
		assert_eq!(alice().public(), alice().public());
		assert_eq!(alice().seed(), alice().seed());
		assert!(Pair::from_string(&format!("{}/soft", DEV_PHRASE), None).is_err());
	}
}
