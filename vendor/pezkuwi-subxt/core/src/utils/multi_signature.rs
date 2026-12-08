// Copyright (C) Parity Technologies (UK) Ltd. and Dijital Kurdistan Tech Institute
// This file is dual-licensed as Apache-2.0 or GPL-3.0.
// see LICENSE for license details.

//! The "default" Bizinikiwi/Pezkuwi Signature type. This is used in codegen, as well as signing
//! related bits. This doesn't contain much functionality itself, but is easy to convert to/from an
//! `sp_runtime::MultiSignature` for instance, to gain functionality without forcing a dependency on
//! Bizinikiwi crates here.

use codec::{Decode, Encode};

/// Signature container that can store known signature types. This is a simplified version of
/// `sp_runtime::MultiSignature`. To obtain more functionality, convert this into that type.
#[derive(Clone, Eq, PartialEq, Ord, PartialOrd, Encode, Decode, Debug, scale_info::TypeInfo)]
pub enum MultiSignature {
	/// An Ed25519 signature.
	Ed25519([u8; 64]),
	/// An Sr25519 signature.
	Sr25519([u8; 64]),
	/// An ECDSA/SECP256k1 signature (a 512-bit value, plus 8 bits for recovery ID).
	Ecdsa([u8; 65]),
	/// An ECDSA/SECP256k1 signature whose account id is derived from the Ethereum address.
	Eth([u8; 65]),
	/// A hybrid sr25519 + ML-DSA-87 signature: the signer's 2624-byte public key followed by the
	/// 4691-byte signature. Encodes exactly as `pezsp_runtime::DuqatSignature`.
	Duqat([u8; 2624], [u8; 4691]),
}
