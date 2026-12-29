//! Inert files only. No environment overrides, network client or process launcher.
use super::super::{
    apply_staged_update_result, manifest, release_result_for_source, stage_update_with,
    update_info_for, version,
};
use super::*;
use ring::{
    rand::SystemRandom,
    signature::{Ed25519KeyPair, KeyPair},
};

const OLD: &[u8] = b"previous text fixture\n";
const NEW: &[u8] = b"verified text fixture\n";
const SETTINGS: &[u8] = b"{ \"theme\": \"dark\", \"zoom\": 125 }\r\n";

struct Trial {
    _root: tempfile::TempDir,
    key: Ed25519KeyPair,
    source: source::Source,
    source_bytes: Vec<u8>,
    target: PathBuf,
    current: Version,
}

impl Trial {
    fn new() -> Self {
        let root = tempfile::Builder::new()
            .prefix("ctw-f070-")
            .tempdir()
            .unwrap();
        let config = root.path().join("config").join("update_source.json");
        let doc = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        let key = Ed25519KeyPair::from_pkcs8(doc.as_ref()).unwrap();
        let source = source::save_at(
            config.clone(),
            source::UpdateSourceConfig {
                feed_url: Some("https://updates.invalid/latest".into()),
                public_key_hex: Some(
                    key.public_key()
                        .as_ref()
                        .iter()
                        .map(|byte| format!("{byte:02x}"))
                        .collect(),
                ),
                manifest_asset: Some("release.json".into()),
                signature_asset: Some("release.sig".into()),
                package_asset: Some("candidate.txt".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let target = root.path().join("application").join("active.txt");
        fs::create_dir(target.parent().unwrap()).unwrap();
        write_new(&target, OLD).unwrap();
        write_new(&target.with_file_name("preferences.json"), SETTINGS).unwrap();
        Self {
            _root: root,
            key,
            source,
            source_bytes: fs::read(config).unwrap(),
            target,
            current: Version::parse(version()).unwrap(),
        }
    }

    fn reopen(&self) -> source::Source {
        source::load_from(self.source.path.clone()).unwrap()
    }

    fn stage(&self, increment: u64, payload: &[u8]) -> ValidatedStage {
        let source = self.reopen();
        let next = Version::new(
            self.current.major,
            self.current.minor,
            self.current.patch + increment,
        );
        let raw = serde_json::to_vec(&json!({
            "schema": manifest::SCHEMA, "product": manifest::PRODUCT,
            "channel": source.channel(), "target": source.target(),
            "version": next.to_string(), "bytes": payload.len(), "sha256": digest(payload)
        }))
        .unwrap();
        let signature = self.key.sign(&raw);
        let files = [
            (source.manifest_name(), raw.as_slice()),
            (source.signature_name(), signature.as_ref()),
            (source.package_name(), payload),
        ];
        let assets: Vec<_> = files
            .iter()
            .map(|(name, bytes)| {
                json!({
                    "name": name, "size": bytes.len(),
                    "browser_download_url": format!("https://updates.invalid/{name}")
                })
            })
            .collect();
        let release = json!({"tag_name":format!("v{next}"), "assets":assets});
        let info = release_result_for_source(&release, &source).unwrap();
        assert_eq!(info["available"], true);
        let result = stage_update_with(Ok(self.reopen()), |source, current| {
            stage_with_reader(source, &release, current, |url, limit, _| {
                let name = url.strip_prefix("https://updates.invalid/").unwrap();
                let bytes = files.iter().find(|(asset, _)| *asset == name).unwrap().1;
                assert!(bytes.len() <= limit);
                Ok(bytes.to_vec())
            })
        });
        assert_eq!(result["ok"], true, "{result}");
        assert_eq!(result["package_ready"], true);
        let stage = validate_staged(&self.reopen(), &self.current).unwrap();
        assert_eq!(stage.state.version, next.to_string());
        stage
    }

    fn install(
        &self,
        stage: &ValidatedStage,
        health: impl FnOnce(&Path) -> Result<(), String>,
    ) -> Result<(), String> {
        install_staged_files(
            &self.source,
            &self.current,
            stage,
            &stage.package,
            &self.target,
            health,
        )
    }

    fn assert_files(&self, active: &[u8]) {
        assert_eq!(fs::read(&self.target).unwrap(), active);
        assert_eq!(
            fs::read(self.target.with_file_name("preferences.json")).unwrap(),
            SETTINGS
        );
        assert_eq!(
            fs::read(self.source.path.as_ref().unwrap()).unwrap(),
            self.source_bytes
        );
        assert_eq!(
            fs::read_dir(self.target.parent().unwrap()).unwrap().count(),
            2
        );
    }
}

#[test]
fn signed_update_reopens_installs_and_cleans_up_without_changing_settings() {
    let trial = Trial::new();
    let stage = trial.stage(1, NEW);
    let info = update_info_for(Ok(trial.reopen()));
    assert_eq!(info["staged"]["verified"], true);
    apply_staged_update_result(Ok(trial.reopen()), |checked| {
        assert_eq!(checked.state, stage.state);
        trial.install(checked, |active| {
            assert_eq!(active, trial.target.as_path());
            assert_eq!(fs::read(active).unwrap(), NEW);
            Ok(())
        })?;
        Ok(Value::Null)
    })
    .unwrap();
    trial.assert_files(NEW);
    assert!(!stage.package.parent().unwrap().exists());
    assert!(!state_path(&trial.source).unwrap().exists());
    let info = update_info_for(Ok(trial.reopen()));
    assert_eq!(info["package_ready"], false);
    assert_eq!(info["staged_error"], Value::Null);
    assert!(apply_staged_update_result(Ok(trial.reopen()), |_| panic!("repeat install")).is_err());
}

#[test]
fn failed_start_restores_original_and_allows_a_verified_retry() {
    let trial = Trial::new();
    let stage = trial.stage(1, NEW);
    let state = state_path(&trial.source).unwrap();
    let before = fs::read(&state).unwrap();
    let error = trial
        .install(&stage, |active| {
            assert_eq!(fs::read(active).unwrap(), NEW);
            Err("模拟启动失败".into())
        })
        .unwrap_err();
    assert!(error.contains("已恢复旧程序"), "{error}");
    trial.assert_files(OLD);
    assert_eq!(fs::read(&state).unwrap(), before);
    let retry = validate_staged(&trial.reopen(), &trial.current).unwrap();
    assert_eq!(retry.state, stage.state);
    trial.install(&retry, |_| Ok(())).unwrap();
    trial.assert_files(NEW);
    assert!(!state.exists());
}

#[cfg(windows)]
#[test]
fn blocked_replacement_keeps_the_original_path_and_verified_stage() {
    use std::os::windows::fs::OpenOptionsExt;
    use windows::Win32::Storage::FileSystem::FILE_SHARE_READ;

    let trial = Trial::new();
    let stage = trial.stage(1, NEW);
    // This test owns both handles. Deny rename of the inert target only.
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ.0)
        .open(&trial.target)
        .unwrap();
    assert!(trial
        .install(&stage, |_| panic!("unexpected launch"))
        .is_err());
    drop(held);
    trial.assert_files(OLD);
    let retry = validate_staged(&trial.reopen(), &trial.current).unwrap();
    assert_eq!(retry.state, stage.state);
    trial.install(&retry, |_| Ok(())).unwrap();
    trial.assert_files(NEW);
}

#[test]
fn modified_candidate_after_health_check_is_rolled_back() {
    let trial = Trial::new();
    let stage = trial.stage(1, NEW);
    let error = trial
        .install(&stage, |active| {
            let mut changed = NEW.to_vec();
            changed[0] ^= 1;
            fs::write(active, changed).unwrap();
            Ok(())
        })
        .unwrap_err();
    assert!(
        error.contains("摘要") && error.contains("已恢复旧程序"),
        "{error}"
    );
    trial.assert_files(OLD);
    assert!(validate_staged(&trial.reopen(), &trial.current).is_ok());
}

#[test]
fn new_stage_created_during_health_check_survives_old_cleanup() {
    let trial = Trial::new();
    let first = trial.stage(1, NEW);
    let next = b"next text fixture\n";
    trial
        .install(&first, |_| {
            trial.stage(2, next);
            Ok(())
        })
        .unwrap();
    trial.assert_files(NEW);
    let upgraded = Version::parse(&first.state.version).unwrap();
    let remaining = validate_staged(&trial.reopen(), &upgraded).unwrap();
    assert_eq!(fs::read(remaining.package).unwrap(), next);
}

#[cfg(windows)]
#[test]
fn cleanup_cannot_remove_state_during_a_staging_commit() {
    let trial = Trial::new();
    let stage = trial.stage(1, NEW);
    let root = staging_root(&trial.source).unwrap();
    let writing = stage_write_guard(&root).unwrap();
    assert!(clear_installed_stage(&trial.source, &stage.state).is_err());
    assert!(validate_staged(&trial.reopen(), &trial.current).is_ok());
    drop(writing);
    trial.install(&stage, |_| Ok(())).unwrap();
    trial.assert_files(NEW);
    assert_eq!(fs::read_dir(root).unwrap().count(), 0);
}

#[test]
fn unusable_backup_never_discards_the_only_active_file() {
    for missing in [true, false] {
        let trial = Trial::new();
        let stage = trial.stage(1, NEW);
        let mut fallback = None;
        let error = trial
            .install(&stage, |active| {
                let backup = fs::read_dir(active.parent().unwrap())
                    .unwrap()
                    .map(|entry| entry.unwrap().path())
                    .find(|path| {
                        path.file_name()
                            .unwrap()
                            .to_string_lossy()
                            .starts_with(".ctw-backup-")
                    })
                    .unwrap();
                assert_eq!(fs::read(&backup).unwrap(), OLD);
                if missing {
                    fs::remove_file(&backup).unwrap();
                } else {
                    fs::write(&backup, b"damaged").unwrap();
                }
                fallback = Some(backup);
                Err("模拟启动失败".into())
            })
            .unwrap_err();
        let fallback = fallback.unwrap();
        assert!(error.contains("恢复旧程序失败"), "{error}");
        assert!(
            error.contains(fallback.to_string_lossy().as_ref()),
            "{error}"
        );
        assert_eq!(fs::read(&trial.target).unwrap(), NEW);
        if !missing {
            assert_eq!(fs::read(fallback).unwrap(), b"damaged");
        }
        assert!(validate_staged(&trial.reopen(), &trial.current).is_ok());
    }
}

#[test]
fn second_verification_rejects_changed_signature_replay_and_substituted_stage() {
    let trial = Trial::new();
    let stage = trial.stage(1, NEW);
    let signature = stage.package.with_file_name(SIGNATURE_FILE);
    let mut bytes = fs::read(&signature).unwrap();
    bytes[0] ^= 1;
    fs::write(&signature, &bytes).unwrap();
    let error = trial
        .install(&stage, |_| panic!("invalid signature"))
        .unwrap_err();
    assert!(error.contains("Signature"), "{error}");
    trial.assert_files(OLD);

    bytes[0] ^= 1;
    fs::write(&signature, bytes).unwrap();
    let upgraded = Version::parse(&stage.state.version).unwrap();
    let error = install_staged_files(
        &trial.source,
        &upgraded,
        &stage,
        &stage.package,
        &trial.target,
        |_| panic!("replayed version"),
    )
    .unwrap_err();
    assert!(error.contains("Replay"), "{error}");
    trial.assert_files(OLD);

    let other = trial.stage(2, b"other verified text\n");
    let error = trial
        .install(&stage, |_| panic!("substituted stage"))
        .unwrap_err();
    assert!(error.contains("身份发生变化"), "{error}");
    trial.assert_files(OLD);
    assert_eq!(
        validate_staged(&trial.reopen(), &trial.current)
            .unwrap()
            .state,
        other.state
    );
}

#[test]
fn staging_and_install_leave_unrelated_files_in_shared_directories() {
    let trial = Trial::new();
    let root = staging_root(&trial.source).unwrap();
    let notes = root.join("stage-notes");
    fs::create_dir_all(&notes).unwrap();
    write_new(&notes.join("preferences.json"), SETTINGS).unwrap();
    let stage = trial.stage(1, NEW);
    assert_eq!(fs::read(notes.join("preferences.json")).unwrap(), SETTINGS);
    let extra = stage.package.with_file_name("preferences.json");
    write_new(&extra, SETTINGS).unwrap();
    trial.install(&stage, |_| Ok(())).unwrap();
    trial.assert_files(NEW);
    assert_eq!(fs::read(extra).unwrap(), SETTINGS);
    assert!(!state_path(&trial.source).unwrap().exists());
}

#[test]
#[ignore = "Reads locally prepared release artifacts and stages only in a new temporary directory. Never launches."]
fn verify_local_release_with_included_key() {
    let input = PathBuf::from(
        std::env::var_os("CTW_TEST_SIGNED_RELEASE").expect("Set CTW_TEST_SIGNED_RELEASE"),
    );
    let profile = tempfile::tempdir().unwrap();
    let source = source::load_from(Some(profile.path().join("update_source.json"))).unwrap();
    assert!(source.builtin());
    let raw = fs::read(input.join(source.manifest_name())).unwrap();
    let def: Value = serde_json::from_slice(&raw).unwrap();
    let tag = format!("v{}", def["version"].as_str().unwrap());
    assert_eq!(tag, format!("v{}", env!("CARGO_PKG_VERSION")));
    let assets=[source.package_name(),source.manifest_name(),source.signature_name()].map(|name|{
        let path=input.join(name);
        json!({"name":name,"size":fs::metadata(path).unwrap().len(),"browser_download_url":super::super::feed::asset_url(&tag,name)})
    });
    let release = json!({"tag_name":tag,"assets":assets});
    // v2.1.0 was the first public build with the built-in verification key.
    let prior = Version::new(2, 1, 0);
    let staged = stage_with_reader(&source, &release, &prior, |address, limit, _| {
        let asset = address.rsplit('/').next().unwrap();
        assert!([
            source.package_name(),
            source.manifest_name(),
            source.signature_name()
        ]
        .contains(&asset));
        read_limited(&input.join(asset), limit)
    })
    .unwrap();
    assert_eq!(staged["package_ready"], true);
    let verified = validate_staged(&source, &prior).unwrap();
    assert_eq!(verified.state.sha256, def["sha256"]);
    assert_eq!(
        digest(&fs::read(input.join("CraftWorldModifier.exe")).unwrap()),
        verified.state.sha256
    );
    assert!(validate_staged(&source, &Version::parse(version()).unwrap()).is_err());
    println!("Verified signed package {}, {} bytes, compatible EXE identical. No replay of installed version.",tag,verified.state.bytes);
}
