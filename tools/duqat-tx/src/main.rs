// Copyright (C) Dijital Kurdistan Tech Institute
// SPDX-License-Identifier: Apache-2.0

//! Duqat drill tool.
//!
//! `account` prints the account id of a duqat key; `transfer` signs a balance transfer with a
//! duqat key and waits for it to be finalized; `call` signs an already encoded call, such as a
//! sudo call built elsewhere, which is how a chain running the emergency (duqat-only) runtime is
//! governed. It talks to any chain whose `MultiSignature` has the `Duqat` variant at index 4, and
//! uses the dynamic API, so it needs no metadata file.

use anyhow::{anyhow, Context, Result};
use clap::{Parser, Subcommand};
use pezkuwi_subxt::{
	config::bizinikiwi::{AccountId32, MultiSignature},
	dynamic::Value,
	ext::pezkuwi_subxt_core::{error::ExtrinsicError, Metadata},
	tx::{Payload, Signer},
	Config, OnlineClient, PezkuwiConfig,
};
use pezsp_core::{
	crypto::{Ss58AddressFormat, Ss58Codec},
	duqat, Pair as _,
};
use pezsp_runtime::{traits::IdentifyAccount, MultiSigner};

#[derive(Parser)]
#[command(about = "Duqat (sr25519 + ML-DSA-87) accounts and transfers")]
struct Cli {
	/// SS58 prefix used when printing addresses.
	#[arg(long, default_value_t = 42)]
	ss58: u16,
	#[command(subcommand)]
	command: Command,
}

#[derive(Subcommand)]
enum Command {
	/// Print the account id of a duqat key.
	Account {
		/// Secret URI: a phrase or hex seed, optionally with hard junctions (`//name`).
		#[arg(long, env = "DUQAT_SURI")]
		suri: String,
	},
	/// Sign `Balances::transfer_keep_alive` with a duqat key and wait for finality.
	Transfer {
		/// Secret URI of the sender.
		#[arg(long, env = "DUQAT_SURI")]
		suri: String,
		/// WebSocket endpoint of the chain.
		#[arg(long)]
		url: String,
		/// Destination account, SS58.
		#[arg(long)]
		dest: String,
		/// Amount in planck.
		#[arg(long)]
		amount: u128,
	},
	/// Sign an encoded call with a duqat key, submit it and wait for finality.
	Call {
		/// Secret URI of the sender.
		#[arg(long, env = "DUQAT_SURI")]
		suri: String,
		/// WebSocket endpoint of the chain.
		#[arg(long)]
		url: String,
		/// File holding the SCALE-encoded call as hex (`0x` optional; surrounding whitespace is
		/// ignored). A file, because a `set_code` call is megabytes long.
		#[arg(long)]
		call_file: std::path::PathBuf,
	},
}

/// An already encoded call, submitted as it is.
struct EncodedCall(Vec<u8>);

impl Payload for EncodedCall {
	fn encode_call_data_to(
		&self,
		_metadata: &Metadata,
		out: &mut Vec<u8>,
	) -> Result<(), ExtrinsicError> {
		out.extend_from_slice(&self.0);
		Ok(())
	}
}

fn read_call(path: &std::path::Path) -> Result<Vec<u8>> {
	let text =
		std::fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
	let hex = text.trim();
	let hex = hex.strip_prefix("0x").unwrap_or(hex);
	let bytes = (0..hex.len())
		.step_by(2)
		.map(|i| {
			hex.get(i..i + 2)
				.and_then(|b| u8::from_str_radix(b, 16).ok())
				.ok_or_else(|| anyhow!("{} is not hex", path.display()))
		})
		.collect::<Result<Vec<u8>>>()?;
	if bytes.len() < 2 {
		return Err(anyhow!("{} holds no call", path.display()));
	}
	Ok(bytes)
}

struct DuqatSigner {
	pair: duqat::Pair,
	account: AccountId32,
}

impl DuqatSigner {
	fn new(suri: &str) -> Result<Self> {
		let pair = duqat::Pair::from_string(suri, None)
			.map_err(|e| anyhow!("cannot read the secret URI: {e:?}"))?;
		let account: [u8; 32] = MultiSigner::from(pair.public()).into_account().into();
		Ok(Self { pair, account: AccountId32(account) })
	}
}

impl Signer<PezkuwiConfig> for DuqatSigner {
	fn account_id(&self) -> <PezkuwiConfig as Config>::AccountId {
		self.account.clone()
	}

	fn sign(&self, signer_payload: &[u8]) -> <PezkuwiConfig as Config>::Signature {
		MultiSignature::Duqat(self.pair.public().0, self.pair.sign(signer_payload).0)
	}
}

fn ss58(account: &AccountId32, prefix: u16) -> String {
	pezsp_runtime::AccountId32::from(account.0)
		.to_ss58check_with_version(Ss58AddressFormat::custom(prefix))
}

#[tokio::main]
async fn main() -> Result<()> {
	let cli = Cli::parse();
	match cli.command {
		Command::Account { suri } => {
			let signer = DuqatSigner::new(&suri)?;
			println!("{}", ss58(&signer.account, cli.ss58));
		},
		Command::Transfer { suri, url, dest, amount } => {
			let signer = DuqatSigner::new(&suri)?;
			let dest = pezsp_runtime::AccountId32::from_ss58check(&dest)
				.map_err(|e| anyhow!("bad destination address: {e:?}"))?;
			let api = OnlineClient::<PezkuwiConfig>::from_url(&url)
				.await
				.with_context(|| format!("cannot connect to {url}"))?;
			let call = pezkuwi_subxt::dynamic::tx(
				"Balances",
				"transfer_keep_alive",
				vec![
					Value::unnamed_variant("Id", [Value::from_bytes(<[u8; 32]>::from(dest))]),
					Value::u128(amount),
				],
			);
			println!("from {}", ss58(&signer.account, cli.ss58));
			let events = api
				.tx()
				.sign_and_submit_then_watch_default(&call, &signer)
				.await?
				.wait_for_finalized_success()
				.await?;
			println!("finalized, extrinsic {:?}", events.extrinsic_hash());
		},
		Command::Call { suri, url, call_file } => {
			let signer = DuqatSigner::new(&suri)?;
			let call = EncodedCall(read_call(&call_file)?);
			let api = OnlineClient::<PezkuwiConfig>::from_url(&url)
				.await
				.with_context(|| format!("cannot connect to {url}"))?;
			println!(
				"from {}, call {} bytes (pallet {}, call {})",
				ss58(&signer.account, cli.ss58),
				call.0.len(),
				call.0[0],
				call.0[1]
			);
			let events = api
				.tx()
				.sign_and_submit_then_watch_default(&call, &signer)
				.await?
				.wait_for_finalized_success()
				.await?;
			println!("finalized, extrinsic {:?}", events.extrinsic_hash());
			// A sudo call succeeds as an extrinsic even when the call inside it fails, so the
			// events are printed and the inner result of a sudo call is spelled out.
			let mut inner_failed = false;
			for event in events.iter() {
				let event = event?;
				let fields = event.field_bytes();
				let note = match (event.pallet_name(), event.variant_name(), fields.first()) {
					("Sudo", "Sudid", Some(0)) => " (inner call ok)",
					("Sudo", "Sudid", Some(_)) => {
						inner_failed = true;
						" (INNER CALL FAILED)"
					},
					_ => "",
				};
				println!("  {}.{}{note}", event.pallet_name(), event.variant_name());
			}
			if inner_failed {
				return Err(anyhow!("the call inside sudo failed"));
			}
		},
	}
	Ok(())
}
