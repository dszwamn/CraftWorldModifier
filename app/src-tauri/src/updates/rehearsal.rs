//! Offline trial. A one-time signing key and inert text fixtures are scoped
//! to this call. No verification result here grants installation rights.
use super::manifest::{Authenticated, Manifest, Policy, Reject, PRODUCT, SCHEMA};
use crate::save_snapshots::digest;
use ring::{
    rand::SystemRandom,
    signature::{Ed25519KeyPair, KeyPair},
};
use semver::Version;
use serde_json::{json, Value};
use std::env::consts::{ARCH, OS};

mod files;
use files::{Checkpoint, Scenario};

type Result<T> = std::result::Result<T, String>;
const CHANNEL: &str = "offline-rehearsal";
const OLD: &[u8] = b"ctw: previous offline text fixture\n";
const NEW: &[u8] = b"ctw: candidate offline text fixture\n";
fn keys() -> Result<Ed25519KeyPair> {
    let doc =
        Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).map_err(|_| "无法生成临时演练密钥")?;
    Ed25519KeyPair::from_pkcs8(doc.as_ref()).map_err(|_| "无法读取临时演练密钥".into())
}

fn encode(m: &Manifest) -> Result<Vec<u8>> {
    serde_json::to_vec(m).map_err(|_| "演练清单无法序列化".into())
}
fn fixture(current: &Version, target: &str) -> Result<Manifest> {
    let next = Version::new(
        current.major,
        current.minor,
        current.patch.checked_add(1).ok_or("无法构造演练版本")?,
    );
    Ok(Manifest {
        schema: SCHEMA.into(),
        product: PRODUCT.into(),
        channel: CHANNEL.into(),
        target: target.into(),
        version: next.to_string(),
        bytes: NEW.len() as u64,
        sha256: digest(NEW),
    })
}

pub(super) fn run() -> Result<Value> {
    let target = format!("{OS}-{ARCH}");
    let current = Version::parse(super::version()).map_err(|_| "当前版本号不符合格式")?;
    let key = keys()?;
    let trust = Policy {
        key: key.public_key().as_ref(),
        target: &target,
        channel: CHANNEL,
        current: &current,
    };
    let m = fixture(&current, &target)?;
    let raw = encode(&m)?;
    let sig = key.sign(&raw);
    let verified = trust
        .authenticate(&raw, sig.as_ref())
        .map_err(|_| "演练清单验签未通过")?;
    verified
        .check_payload(NEW)
        .map_err(|_| "演练内容核对失败")?;

    let mut denied = Vec::new();
    let mut reject = |name: &str, result: Option<Reject>, why: Reject| -> Result<()> {
        if result != Some(why) {
            return Err(format!("{name} 没有按预期拦截"));
        }
        denied.push(name.to_owned());
        Ok(())
    };
    let mut damaged = raw.clone();
    damaged.push(b' ');
    reject(
        "清单被改动",
        trust.authenticate(&damaged, sig.as_ref()).err(),
        Reject::Signature,
    )?;
    let stranger = keys()?;
    reject(
        "签名密钥不符",
        trust.authenticate(&raw, stranger.sign(&raw).as_ref()).err(),
        Reject::Signature,
    )?;
    for (title, bad, why) in [
        (
            "产品不符",
            Manifest {
                product: "different".into(),
                ..m.clone()
            },
            Reject::Product,
        ),
        (
            "渠道不符",
            Manifest {
                channel: "different".into(),
                ..m.clone()
            },
            Reject::Channel,
        ),
        (
            "平台不符",
            Manifest {
                target: "different".into(),
                ..m.clone()
            },
            Reject::Target,
        ),
        (
            "重复版本",
            Manifest {
                version: current.to_string(),
                ..m.clone()
            },
            Reject::Replay,
        ),
        (
            "旧版本",
            Manifest {
                version: "0.0.0".into(),
                ..m.clone()
            },
            Reject::Replay,
        ),
    ] {
        let bytes = encode(&bad)?;
        reject(
            title,
            trust.authenticate(&bytes, key.sign(&bytes).as_ref()).err(),
            why,
        )?;
    }
    let mut changed = NEW.to_vec();
    changed[0] ^= 1;
    reject(
        "内容截断",
        verified.check_payload(&NEW[1..]).err(),
        Reject::Size,
    )?;
    reject(
        "同长度内容被改动",
        verified.check_payload(&changed).err(),
        Reject::Digest,
    )?;

    files::exercise(&verified, Scenario::Success)?;
    let mut restored = Vec::new();
    for (case, title) in [
        (Scenario::Stop(Checkpoint::Staged), "暂存后中断"),
        (Scenario::Stop(Checkpoint::BackedUp), "备份后中断"),
        (Scenario::Stop(Checkpoint::Swapped), "切换后中断"),
        (Scenario::Corrupt, "回读摘要不符"),
        (Scenario::Unhealthy, "模拟启动检查失败"),
        (Scenario::Stop(Checkpoint::Isolated), "隔离失败样例后中断"),
        (Scenario::Stop(Checkpoint::Restored), "还原后清理中断"),
        (Scenario::Stop(Checkpoint::Pending), "确认记录尚未生效"),
    ] {
        files::exercise(&verified, case)?;
        restored.push(title);
    }
    let mut completed = Vec::new();
    for (step, title) in [
        (Checkpoint::Confirmed, "确认后清理中断"),
        (Checkpoint::Cleaned, "旧备份已清理"),
    ] {
        files::exercise(&verified, Scenario::Stop(step))?;
        completed.push(title);
    }
    Ok(
        json!({"ok":true,"offline":true,"installed":false,"package_ready":false,
        "channel":CHANNEL,"current_version":current.to_string(),"example_version":m.version,
        "target":target,"signature":"Ed25519","one_time_key":true,
        "verified_sha256":m.sha256,"previous_sha256":digest(OLD),"trial_swapped":true,
        "rejected":denied,"recovered":restored,"completed":completed,
        "repeated_recovery":true,"scratch_removed":true}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn staged_receipt_is_bound_to_the_channel_and_signed_manifest_bytes() {
        let current = Version::new(1, 2, 3);
        let raw = encode(&fixture(&current, "trial").unwrap()).unwrap();
        let sign = |key: &Ed25519KeyPair, bytes: &[u8]| {
            Policy {
                key: key.public_key().as_ref(),
                current: &current,
                target: "trial",
                channel: CHANNEL,
            }
            .authenticate(bytes, key.sign(bytes).as_ref())
            .unwrap()
        };
        let first = keys().unwrap();
        let original = sign(&first, &raw);
        assert_eq!(original.receipt(), sign(&first, &raw).receipt());

        let wrong_channel = Policy {
            channel: "release",
            key: first.public_key().as_ref(),
            current: &current,
            target: "trial",
        };
        assert_eq!(
            wrong_channel
                .authenticate(&raw, first.sign(&raw).as_ref())
                .unwrap_err(),
            Reject::Channel
        );

        let stranger = keys().unwrap();
        let same_channel_wrong_key = Policy {
            key: first.public_key().as_ref(),
            channel: CHANNEL,
            current: &current,
            target: "trial",
        };
        assert_eq!(
            same_channel_wrong_key
                .authenticate(&raw, stranger.sign(&raw).as_ref())
                .unwrap_err(),
            Reject::Signature
        );

        let mut reencoded = raw;
        reencoded.push(b'\n');
        let reencoded_auth = sign(&first, &reencoded);
        assert_ne!(original.receipt(), reencoded_auth.receipt());
    }

    #[test]
    fn offline_cycle_never_authorizes_installation() {
        use super::super::{
            apply_staged_update_result, source, stage_update_with, update_info_for,
        };

        let dir = tempfile::tempdir().unwrap();
        let load = || source::load_from(Some(dir.path().join("update_source.json")));
        let info = run().unwrap();
        assert_eq!(info["rejected"].as_array().unwrap().len(), 9);
        assert_eq!(info["recovered"].as_array().unwrap().len(), 8);
        assert_eq!(info["completed"].as_array().unwrap().len(), 2);
        assert_eq!(info["repeated_recovery"], true);
        assert_eq!(info["scratch_removed"], true);
        assert_eq!(info["installed"], false);
        assert_eq!(info["package_ready"], false);
        assert_eq!(update_info_for(load())["staged"], Value::Null);
        assert!(apply_staged_update_result(load(), |_| panic!("unexpected install")).is_err());
        // An offline rehearsal grants no trusted key to an unrelated custom feed.
        let mut offline = load().unwrap();
        offline.config.feed_url = Some("https://offline.invalid/releases".into());
        assert!(!offline.configured());
        let action = stage_update_with(Ok(offline), |_, _| panic!("unexpected fetch"));
        assert_eq!(action["ok"], false);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
    #[test]
    fn reject_unknown_fields_unsuitable_versions_lengths_and_replay_after_upgrade() {
        let key = keys().unwrap();
        let current = Version::new(1, 9, 0);
        let policy = Policy {
            key: key.public_key().as_ref(),
            current: &current,
            target: "local",
            channel: CHANNEL,
        };
        let mut valid = fixture(&current, "local").unwrap();
        valid.version = "1.10.0".into();
        let sign = |bytes: &[u8]| policy.authenticate(bytes, key.sign(bytes).as_ref());
        let mut extra = json!(valid);
        extra["destination"] = json!("test.txt");
        assert_eq!(
            sign(&serde_json::to_vec(&extra).unwrap()).unwrap_err(),
            Reject::Format
        );
        assert_eq!(
            sign(b"{\"schema\":\"a\",\"schema\":\"b\"}").unwrap_err(),
            Reject::Format
        );
        assert_eq!(sign(&[b' '; 8193]).unwrap_err(), Reject::Format);
        for (bad, why) in [
            (
                Manifest {
                    version: "1.9.0+retry".into(),
                    ..valid.clone()
                },
                Reject::Version,
            ),
            (
                Manifest {
                    version: "01.2.3".into(),
                    ..valid.clone()
                },
                Reject::Version,
            ),
            (
                Manifest {
                    version: "2.0.0-dev".into(),
                    ..valid.clone()
                },
                Reject::Version,
            ),
            (
                Manifest {
                    schema: "unknown".into(),
                    ..valid.clone()
                },
                Reject::Format,
            ),
            (
                Manifest {
                    bytes: 0,
                    ..valid.clone()
                },
                Reject::Size,
            ),
            (
                Manifest {
                    bytes: u64::MAX,
                    ..valid.clone()
                },
                Reject::Size,
            ),
            (
                Manifest {
                    sha256: "z".repeat(64),
                    ..valid.clone()
                },
                Reject::Digest,
            ),
        ] {
            assert_eq!(sign(&encode(&bad).unwrap()).unwrap_err(), why);
        }
        let bytes = encode(&valid).unwrap();
        assert!(sign(&bytes).unwrap().check_payload(NEW).is_ok());
        assert_eq!(
            policy.authenticate(&bytes, &[]).unwrap_err(),
            Reject::Signature
        );
        let next = Version::new(1, 10, 0);
        let upgraded = Policy {
            current: &next,
            ..policy
        };
        assert_eq!(
            upgraded
                .authenticate(&bytes, key.sign(&bytes).as_ref())
                .unwrap_err(),
            Reject::Replay
        );
    }
}
