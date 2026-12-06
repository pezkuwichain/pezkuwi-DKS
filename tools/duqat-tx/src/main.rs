// Copyright (C) Dijital Kurdistan Tech Institute
// SPDX-License-Identifier: Apache-2.0

//! Duqat drill tool.
//!
//! `account` prints the account id of a duqat key; `transfer` signs a balance transfer with a
//! duqat key and waits for it to be finalized. It talks to any chain whose `MultiSignature` has
//! the `Duqat` variant at index 4, and uses the dynamic API, so it needs no metadata file.

use anyhow::{anyhow, Context, Result};
use clap::{Parser, Subcommand};
use pezkuwi_subxt::{
	config::bizinikiwi::{AccountId32, MultiSignature},
	dynamic::Value,
	tx::Signer,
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
	}
	Ok(())
}
