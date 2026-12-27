//! Detached Ed25519 over the original manifest bytes. The caller supplies
//! the trusted key and policy independently of any downloaded content.
use crate::save_snapshots::digest;
use ring::signature::{UnparsedPublicKey, ED25519};
use semver::Version;
use serde::{Deserialize, Serialize};

pub(super) const SCHEMA: &str = "ctw-update/1";
pub(super) const PRODUCT: &str = "ctw-app";
const MAX_MANIFEST: usize = 8 * 1024;
pub(super) const MAX_BYTES: u64 = 256 * 1024 * 1024;
const RECEIPT_PREFIX: &str = "ctw-update-receipt/1:";

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub(super) struct Manifest {
    pub schema: String,
    pub product: String,
    pub channel: String,
    pub target: String,
    pub version: String,
    pub bytes: u64,
    pub sha256: String,
}

pub(super) struct Policy<'a> {
    pub key: &'a [u8],
    pub channel: &'a str,
    pub target: &'a str,
    pub current: &'a Version,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reject {
    Format,
    Signature,
    Product,
    Channel,
    Target,
    Version,
    Replay,
    Size,
    Digest,
    Receipt,
}

// A manifest becomes usable only after authentication *and* policy checks.
// Keep the digest of the signed bytes as part of the receipt identity. This
// prevents a staged confirmation from being reused for a differently encoded
// manifest that happens to deserialize to the same fields.
#[derive(Debug)]
pub(super) struct Authenticated {
    manifest: Manifest,
    raw_digest: String,
}
impl Policy<'_> {
    pub fn authenticate(&self, raw: &[u8], signature: &[u8]) -> Result<Authenticated, Reject> {
        if raw.is_empty() || raw.len() > MAX_MANIFEST {
            return Err(Reject::Format);
        }
        if self.channel.trim().is_empty() {
            return Err(Reject::Channel);
        }
        if self.target.trim().is_empty() {
            return Err(Reject::Target);
        }
        UnparsedPublicKey::new(&ED25519, self.key)
            .verify(raw, signature)
            .map_err(|_| Reject::Signature)?;
        let m: Manifest = serde_json::from_slice(raw).map_err(|_| Reject::Format)?;
        if m.schema != SCHEMA {
            return Err(Reject::Format);
        }
        if m.product != PRODUCT {
            return Err(Reject::Product);
        }
        if m.channel.trim().is_empty() || m.channel != self.channel {
            return Err(Reject::Channel);
        }
        if m.target.trim().is_empty() || m.target != self.target {
            return Err(Reject::Target);
        }
        let version = Version::parse(&m.version).map_err(|_| Reject::Version)?;
        if !version.pre.is_empty() || !version.build.is_empty() {
            return Err(Reject::Version);
        }
        if !version.cmp_precedence(self.current).is_gt() {
            return Err(Reject::Replay);
        }
        if !(1..=MAX_BYTES).contains(&m.bytes) {
            return Err(Reject::Size);
        }
        if m.sha256.len() != 64
            || !m
                .sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
        {
            return Err(Reject::Digest);
        }
        Ok(Authenticated {
            manifest: m,
            raw_digest: digest(raw),
        })
    }
}
impl Authenticated {
    pub(super) fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    pub(super) fn raw_digest(&self) -> &str {
        &self.raw_digest
    }

    /// Bind the local health receipt to this exact verified release, not just
    /// to a file of the right length. The receipt never replaces verification.
    pub fn receipt(&self) -> Result<String, Reject> {
        let bytes =
            serde_json::to_vec(&(&self.raw_digest, &self.manifest)).map_err(|_| Reject::Format)?;
        Ok(format!("{RECEIPT_PREFIX}{}", digest(&bytes)))
    }

    /// Confirm only the exact receipt produced from this authenticated,
    /// channel-bound manifest. A changed receipt must leave the fallback in
    /// place so recovery can be retried safely.
    pub fn verify_receipt(&self, raw: &[u8]) -> Result<(), Reject> {
        let expected = self.receipt()?;
        if raw == expected.as_bytes() {
            Ok(())
        } else {
            Err(Reject::Receipt)
        }
    }

    pub fn check_payload(&self, payload: &[u8]) -> Result<(), Reject> {
        if payload.len() as u64 != self.manifest.bytes {
            return Err(Reject::Size);
        }
        if digest(payload) != self.manifest.sha256 {
            return Err(Reject::Digest);
        }
        Ok(())
    }
}
