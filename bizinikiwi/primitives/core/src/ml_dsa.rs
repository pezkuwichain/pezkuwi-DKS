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
//! This is the post-quantum half of [`crate::duqat`]. The arithmetic is Cryspen's `libcrux-ml-dsa`
//! (Apache-2.0, `no_std`, partly formally verified with hax and F*), using its portable code
//! path. Its output is pinned below against known answers taken from Quantus Network's
//! ML-DSA-87, which Neodyme and HashCloak audited; on every key and signature compared the two
//! are byte-identical. Verification runs inside the runtime as plain wasm: there is no host
//! function, so no node has to upgrade for it.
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
use libcrux_ml_dsa::{ml_dsa_87, MLDSASignature, MLDSAVerificationKey};

/// An identifier used to match public keys against ML-DSA-87 keys.
pub const CRYPTO_ID: CryptoTypeId = CryptoTypeId(*b"md87");

/// The byte length of a public key.
pub const PUBLIC_KEY_SERIALIZED_SIZE: usize = 2592;

/// The byte length of a signature.
pub const SIGNATURE_SERIALIZED_SIZE: usize = 4627;

const _: () = assert!(PUBLIC_KEY_SERIALIZED_SIZE == ml_dsa_87::MLDSA87VerificationKey::len());
const _: () = assert!(SIGNATURE_SERIALIZED_SIZE == ml_dsa_87::MLDSA87Signature::len());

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

/// `ML-DSA.KeyGen_internal` on the domain-hashed seed. The caller wipes the signing key.
fn keypair_from_seed(seed: &Seed) -> ml_dsa_87::MLDSA87KeyPair {
	use codec::Encode;
	use zeroize::Zeroize;
	let mut entropy = (KEYGEN_DOMAIN, seed).using_encoded(pezsp_crypto_hashing::blake2_256);
	let keypair = ml_dsa_87::generate_key_pair(entropy);
	entropy.zeroize();
	keypair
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
		use zeroize::Zeroize;
		let mut keypair = keypair_from_seed(&self.seed);
		// All zeros is FIPS 204's deterministic variant.
		#[allow(unused_mut)]
		let mut rnd = [0u8; libcrux_ml_dsa::SIGNING_RANDOMNESS_SIZE];
		#[cfg(feature = "std")]
		rand::RngCore::fill_bytes(&mut rand::rngs::OsRng, &mut rnd);
		let signed = ml_dsa_87::sign(&keypair.signing_key, message, ctx, rnd);
		keypair.signing_key.as_mut_slice().zeroize();
		rnd.zeroize();
		let signature = signed.expect("ctx is a fixed tag well under 255 bytes; qed");
		Signature::from_raw(*signature.as_ref())
	}

	/// Sign deterministically (FIPS 204, zero randomness). For known-answer tests.
	#[cfg(all(test, feature = "full_crypto"))]
	fn sign_deterministic(&self, message: &[u8], ctx: &[u8]) -> Signature {
		let keypair = keypair_from_seed(&self.seed);
		let signature = ml_dsa_87::sign(&keypair.signing_key, message, ctx, [0u8; 32]).unwrap();
		Signature::from_raw(*signature.as_ref())
	}

	/// Verify `sig` on `message` under the context string `ctx`.
	pub fn verify_with_context(
		sig: &Signature,
		message: &[u8],
		ctx: &[u8],
		public: &Public,
	) -> bool {
		let public = MLDSAVerificationKey::new(public.0);
		let sig = MLDSASignature::new(sig.0);
		ml_dsa_87::verify(&public, message, ctx, &sig).is_ok()
	}
}

impl TraitPair for Pair {
	type Public = Public;
	type Seed = Seed;
	type Signature = Signature;
	type ProofOfPossession = ProofOfPossession;

	fn from_seed_slice(seed_slice: &[u8]) -> Result<Pair, SecretStringError> {
		let seed: Seed = seed_slice.try_into().map_err(|_| SecretStringError::InvalidSeedLength)?;
		let mut keypair = keypair_from_seed(&seed);
		let public = Public::from_raw(*keypair.verification_key.as_ref());
		{
			use zeroize::Zeroize;
			keypair.signing_key.as_mut_slice().zeroize();
		}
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
		let undomained = ml_dsa_87::generate_key_pair([1u8; 32]);
		assert_ne!(&a.public().0, undomained.verification_key.as_ref());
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

	/// Known answers from Quantus Network's audited ML-DSA-87 (`qp-rusty-crystals-dilithium`
	/// 4.1.1): for a raw 32-byte seed, `blake2_256` of the public key and of the deterministic
	/// signature of a fixed message under the duqat context. Our keys go through a domain hash
	/// first, so this calls the library on the raw seed, as Quantus's keygen does. If libcrux ever
	/// drifts from the audited implementation, this is what turns red.
	#[test]
	fn matches_the_audited_implementation() {
		const KNOWN: [([u8; 32], &str, &str); 4] = [
			(
				[0x01; 32],
				"e9d57fdd6f006b191e6b5604be808ce2d62b5dcba38f0c8cfadbce39987693c6",
				"f9e718f7200659ae889c026b2c190d9774d5206105602b88e4854b12228c1267",
			),
			(
				[0x26; 32],
				"31f06301d93c18334a5acfc70539676f70f93ba50d27509d20a68e1d4952cf96",
				"6d54c12acd582511a84404bf1989f7b8505efdda295e295cc50370ffd1148092",
			),
			(
				[0x4b; 32],
				"2aff53bc56da5b8f35b47b8cfd37d924602cb7fbf1856819819c247a983c8847",
				"1383c6f9e8b49a877eb44b81d2075b99f40c7df6d90a1d97c44b7b976c77f25e",
			),
			(
				[0x70; 32],
				"53d0006718972c28497c1f9fc80db9168353affbe528dd88e15ffaaa3117d11f",
				"001e6e522856509548dac73eb0c3c106fc5188276672714b255f38219b587fd9",
			),
		];
		let hex = |x: &[u8]| array_bytes::bytes2hex("", pezsp_crypto_hashing::blake2_256(x));
		for (seed, pk_hash, sig_hash) in KNOWN {
			let keypair = ml_dsa_87::generate_key_pair(seed);
			assert_eq!(hex(keypair.verification_key.as_ref()), pk_hash);
			let sig = ml_dsa_87::sign(
				&keypair.signing_key,
				b"pezkuwi duqat known answer",
				b"pezkuwi/duqat/v1",
				[0u8; 32],
			)
			.unwrap();
			assert_eq!(hex(sig.as_ref()), sig_hash);
			assert!(ml_dsa_87::verify(
				&keypair.verification_key,
				b"pezkuwi duqat known answer",
				b"pezkuwi/duqat/v1",
				&sig
			)
			.is_ok());
		}
	}

	#[test]
	fn deterministic_signing_is_reproducible() {
		let pair = Pair::from_seed(&[9u8; 32]);
		assert_eq!(pair.sign_deterministic(b"m", b"c"), pair.sign_deterministic(b"m", b"c"));
		assert!(Pair::verify_with_context(
			&pair.sign_deterministic(b"m", b"c"),
			b"m",
			b"c",
			&pair.public()
		));
	}

	#[test]
	fn degenerate_public_key_is_rejected() {
		let pair = Pair::from_seed(&[3u8; 32]);
		let sig = pair.sign(b"msg");
		assert!(!Pair::verify(&sig, b"msg", &Public::from_raw([0u8; PUBLIC_KEY_SERIALIZED_SIZE])));
	}
}
