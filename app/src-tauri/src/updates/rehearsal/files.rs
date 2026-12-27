//! This rehearsal can only own newly created temporary directories. There is
//! no destination argument, executable file, install path or process launch.
use super::{Authenticated, Result, NEW, OLD};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

fn io(e: std::io::Error) -> String {
    format!("临时文件读写失败：{e}")
}
fn write(path: &Path, data: &[u8]) -> Result<()> {
    let mut file = fs::File::create_new(path).map_err(io)?;
    file.write_all(data)
        .and_then(|_| file.sync_all())
        .map_err(io)
}
fn read(path: &Path) -> Result<Vec<u8>> {
    crate::save_snapshots::plain(path, false)?;
    if fs::metadata(path).map_err(io)?.len() > 8192 {
        return Err("演练文件超出范围".into());
    }
    fs::read(path).map_err(io)
}
fn expect(path: &Path, data: &[u8]) -> Result<()> {
    if read(path)? != data {
        return Err("临时文件与预期内容不一致".into());
    }
    Ok(())
}
fn exists(path: &Path) -> Result<bool> {
    path.try_exists().map_err(io)
}
fn move_file(source: &Path, to: &Path) -> Result<()> {
    if exists(to)? {
        return Err("预期的临时目标位置已被占用".into());
    }
    fs::rename(source, to).map_err(io)
}
struct Files {
    active: PathBuf,
    next: PathBuf,
    backup: PathBuf,
    rejected: PathBuf,
    pending: PathBuf,
    confirmed: PathBuf,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(super) enum Checkpoint {
    Staged,
    BackedUp,
    Swapped,
    Isolated,
    Restored,
    Pending,
    Confirmed,
    Cleaned,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(super) enum Scenario {
    Success,
    Stop(Checkpoint),
    Corrupt,
    Unhealthy,
}

impl Files {
    fn at(d: &Path) -> Self {
        Self {
            active: d.join("active.txt"),
            next: d.join("staged.txt"),
            backup: d.join("previous.txt"),
            rejected: d.join("rejected.txt"),
            pending: d.join("health.pending"),
            confirmed: d.join("health.confirmed"),
        }
    }
    fn reopen(dir: &TempDir) -> Self {
        Self::at(dir.path())
    }

    fn discard(path: &Path) -> Result<()> {
        if exists(path)? {
            crate::save_snapshots::plain(path, false)?;
            fs::remove_file(path).map_err(io)?;
        }
        Ok(())
    }

    fn restore(&self, stop: &mut impl FnMut(Checkpoint) -> bool) -> Result<()> {
        // Do not move the remaining candidate if the known fallback was lost.
        if exists(&self.backup)? {
            expect(&self.backup, OLD)?;
            if exists(&self.active)? {
                move_file(&self.active, &self.rejected)?;
                if stop(Checkpoint::Isolated) {
                    return Ok(());
                }
            }
            move_file(&self.backup, &self.active)?;
            if stop(Checkpoint::Restored) {
                return Ok(());
            }
        }
        expect(&self.active, OLD)?;
        for file in [&self.next, &self.rejected, &self.pending, &self.confirmed] {
            Self::discard(file)?;
        }
        Ok(())
    }

    fn complete(&self, auth: &Authenticated) -> Result<()> {
        // The receipt records a successful trial. The payload must still
        // independently match the authenticated manifest on every reopen.
        auth.verify_receipt(&read(&self.confirmed)?)
            .map_err(|_| "确认记录与已验签清单不匹配")?;
        auth.check_payload(&read(&self.active)?)
            .map_err(|_| "确认后样例内容已变化")?;
        if exists(&self.next)? || exists(&self.rejected)? || exists(&self.pending)? {
            return Err("确认后存在冲突的临时文件".into());
        }
        if exists(&self.backup)? {
            expect(&self.backup, OLD)?;
            Self::discard(&self.backup)?;
        }
        Ok(())
    }

    fn resume(&self, auth: &Authenticated) -> Result<bool> {
        if exists(&self.confirmed)? {
            self.complete(auth)?;
            return Ok(true);
        }
        self.restore(&mut |_| false)?;
        Ok(false)
    }

    fn advance(
        &self,
        auth: &Authenticated,
        case: Scenario,
        mut stop: impl FnMut(Checkpoint) -> bool,
    ) -> Result<()> {
        write(&self.active, OLD)?;
        auth.check_payload(NEW)
            .map_err(|_| "样例文件未通过内容校验")?;
        write(&self.next, NEW)?;
        auth.check_payload(&read(&self.next)?)
            .map_err(|_| "临时文件回读失败")?;
        if stop(Checkpoint::Staged) {
            return Ok(());
        }
        expect(&self.active, OLD)?;
        move_file(&self.active, &self.backup)?;
        if stop(Checkpoint::BackedUp) {
            return Ok(());
        }
        expect(&self.backup, OLD)?;
        move_file(&self.next, &self.active)?;
        if stop(Checkpoint::Swapped) {
            return Ok(());
        }
        if case == Scenario::Corrupt {
            let mut damaged = NEW.to_vec();
            damaged[0] ^= 1;
            fs::write(&self.active, damaged).map_err(io)?;
        }
        let verified = auth.check_payload(&read(&self.active)?);
        if case == Scenario::Corrupt && verified != Err(super::Reject::Digest)
            || case != Scenario::Corrupt && verified.is_err()
        {
            return Err("切换后摘要检查与预期不一致".into());
        }
        if verified.is_err()
            || matches!(
                case,
                Scenario::Unhealthy | Scenario::Stop(Checkpoint::Isolated | Checkpoint::Restored)
            )
        {
            return self.restore(&mut stop);
        }
        let receipt = auth.receipt().map_err(|_| "无法生成样例确认记录")?;
        write(&self.pending, receipt.as_bytes())?;
        if stop(Checkpoint::Pending) {
            return Ok(());
        }
        move_file(&self.pending, &self.confirmed)?;
        if stop(Checkpoint::Confirmed) {
            return Ok(());
        }
        self.complete(auth)?;
        stop(Checkpoint::Cleaned);
        Ok(())
    }
}

pub(super) fn exercise(auth: &Authenticated, case: Scenario) -> Result<()> {
    let dir = tempfile::Builder::new()
        .prefix("ctw-update-check-")
        .tempdir()
        .map_err(io)?;
    let mut reached = None;
    Files::reopen(&dir).advance(auth, case, |step| {
        if case == Scenario::Stop(step) {
            reached = Some(step);
            true
        } else {
            false
        }
    })?;
    if let Scenario::Stop(step) = case {
        if reached != Some(step) {
            return Err("演练没有到达指定中断点".into());
        }
    }
    let accepted = matches!(
        case,
        Scenario::Success | Scenario::Stop(Checkpoint::Confirmed | Checkpoint::Cleaned)
    );
    for _ in 0..2 {
        let files = Files::reopen(&dir);
        if files.resume(auth)? != accepted {
            return Err("演练重新打开后的版本不符".into());
        }
        expect(&files.active, if accepted { NEW } else { OLD })?;
    }
    if accepted {
        Files::discard(&Files::reopen(&dir).confirmed)?;
    }
    if fs::read_dir(dir.path()).map_err(io)?.count() != 1 {
        return Err("临时目录中仍有未处理的文件".into());
    }
    dir.close().map_err(io)
}
#[cfg(test)]
mod tests {
    use super::super::{encode, fixture, keys, Policy, CHANNEL};
    use super::*;
    use ring::signature::KeyPair;
    use semver::Version;

    const POINTS: [Checkpoint; 8] = [
        Checkpoint::Staged,
        Checkpoint::BackedUp,
        Checkpoint::Swapped,
        Checkpoint::Isolated,
        Checkpoint::Restored,
        Checkpoint::Pending,
        Checkpoint::Confirmed,
        Checkpoint::Cleaned,
    ];

    fn authenticated(dir: &Path, key: &[u8]) -> Authenticated {
        let version = Version::new(1, 2, 3);
        let policy = Policy {
            key,
            target: "trial",
            channel: CHANNEL,
            current: &version,
        };
        policy
            .authenticate(
                &read(&dir.join("manifest.json")).unwrap(),
                &read(&dir.join("manifest.sig")).unwrap(),
            )
            .unwrap()
    }

    #[test]
    #[ignore = "Child of signed_recovery_survives_real_process_exits only"]
    fn exit_at_checkpoint() {
        let Some(value) = std::env::var_os("CTW_UPDATE_FIXTURE") else {
            return;
        };
        let root = PathBuf::from(value);
        assert_eq!(
            root.parent().unwrap().canonicalize().unwrap(),
            std::env::temp_dir().canonicalize().unwrap()
        );
        assert!(root
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("ctw-checkpoint-"));
        let step = POINTS[std::env::var("CTW_UPDATE_STEP")
            .unwrap()
            .parse::<usize>()
            .unwrap()];
        let key: Vec<u8> =
            serde_json::from_str(&std::env::var("CTW_UPDATE_TEST_KEY").unwrap()).unwrap();
        let auth = authenticated(&root, &key);
        let scratch = root.join("scratch");
        fs::create_dir(&scratch).unwrap();
        Files::at(&scratch)
            .advance(&auth, Scenario::Stop(step), |at| {
                if at == step {
                    std::process::exit(35);
                }
                false
            })
            .unwrap();
        panic!("interruption not reached");
    }

    #[test]
    fn signed_recovery_survives_real_process_exits() {
        let signing = keys().unwrap();
        let key = signing.public_key().as_ref();
        let manifest = encode(&fixture(&Version::new(1, 2, 3), "trial").unwrap()).unwrap();
        let name = format!(
            "{}::exit_at_checkpoint",
            module_path!().split_once("::").unwrap().1
        );
        for (i, step) in POINTS.iter().copied().enumerate() {
            let dir = tempfile::Builder::new()
                .prefix("ctw-checkpoint-")
                .tempdir()
                .unwrap();
            write(&dir.path().join("manifest.json"), &manifest).unwrap();
            write(
                &dir.path().join("manifest.sig"),
                signing.sign(&manifest).as_ref(),
            )
            .unwrap();
            let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x08000000);
            }
            let output = cmd
                .args([
                    "--exact",
                    &name,
                    "--ignored",
                    "--test-threads=1",
                    "--nocapture",
                ])
                .env("CTW_UPDATE_FIXTURE", dir.path())
                .env("CTW_UPDATE_STEP", i.to_string())
                .env("CTW_UPDATE_TEST_KEY", serde_json::to_string(key).unwrap())
                .output()
                .unwrap();
            assert_eq!(
                output.status.code(),
                Some(35),
                "{step:?} {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let scratch = dir.path().join("scratch");
            let expected = matches!(step, Checkpoint::Confirmed | Checkpoint::Cleaned);
            for _ in 0..2 {
                let auth = authenticated(dir.path(), key);
                let files = Files::at(&scratch);
                assert_eq!(files.resume(&auth).unwrap(), expected);
                expect(&files.active, if expected { NEW } else { OLD }).unwrap();
                assert_eq!(
                    fs::read_dir(&scratch).unwrap().count(),
                    if expected { 2 } else { 1 }
                );
            }
            eprintln!(
                "exit(35) at {step:?}: reauthenticated and reopened twice, confirmed={expected}"
            );
        }
    }

    #[test]
    fn confirmation_cannot_override_changed_content_or_another_version() {
        let signing = keys().unwrap();
        let version = Version::new(1, 2, 3);
        let policy = Policy {
            key: signing.public_key().as_ref(),
            target: "trial",
            channel: CHANNEL,
            current: &version,
        };
        let create = |v: &Version| {
            let raw = encode(&fixture(v, "trial").unwrap()).unwrap();
            policy
                .authenticate(&raw, signing.sign(&raw).as_ref())
                .unwrap()
        };
        let auth = create(&version);
        let dir = tempfile::tempdir().unwrap();
        let files = Files::reopen(&dir);
        files
            .advance(&auth, Scenario::Success, |at| at == Checkpoint::Confirmed)
            .unwrap();
        assert!(files.resume(&create(&Version::new(1, 2, 4))).is_err());
        expect(&files.backup, OLD).unwrap();
        fs::write(&files.active, b"changed").unwrap();
        assert!(files.resume(&auth).is_err());
        expect(&files.backup, OLD).unwrap();
        expect(&files.active, b"changed").unwrap();
        fs::write(&files.active, NEW).unwrap();
        fs::write(&files.confirmed, b"partial").unwrap();
        assert!(files.resume(&auth).is_err());
        expect(&files.active, NEW).unwrap();
        expect(&files.backup, OLD).unwrap();
    }

    #[test]
    fn damaged_confirmation_keeps_the_fallback_for_retry() {
        let signing = keys().unwrap();
        let version = Version::new(1, 2, 3);
        let policy = Policy {
            key: signing.public_key().as_ref(),
            target: "trial",
            channel: CHANNEL,
            current: &version,
        };
        let raw = encode(&fixture(&version, "trial").unwrap()).unwrap();
        let auth = policy
            .authenticate(&raw, signing.sign(&raw).as_ref())
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let files = Files::reopen(&dir);
        files
            .advance(&auth, Scenario::Stop(Checkpoint::Confirmed), |at| {
                at == Checkpoint::Confirmed
            })
            .unwrap();

        fs::write(&files.confirmed, b"ctw-update-receipt/1:damaged").unwrap();
        assert!(files.resume(&auth).is_err());
        expect(&files.active, NEW).unwrap();
        expect(&files.backup, OLD).unwrap();
        assert!(files.confirmed.exists());
    }
    #[test]
    fn missing_or_corrupt_backup_does_not_discard_the_only_remaining_file() {
        let dir = tempfile::tempdir().unwrap();
        let set = Files::reopen(&dir);
        write(&set.active, NEW).unwrap();
        assert!(set.restore(&mut |_| false).is_err());
        write(&set.backup, b"corrupt").unwrap();
        assert!(set.restore(&mut |_| false).is_err());
        expect(&set.active, NEW).unwrap();
        expect(&set.backup, b"corrupt").unwrap();
    }
    #[test]
    fn recovery_is_repeatable_after_quarantining_the_candidate() {
        let dir = tempfile::tempdir().unwrap();
        let set = Files::reopen(&dir);
        write(&set.rejected, NEW).unwrap();
        write(&set.backup, OLD).unwrap();
        for _ in 0..2 {
            Files::reopen(&dir).restore(&mut |_| false).unwrap();
        }
        expect(&set.active, OLD).unwrap();
        assert!(!set.backup.exists() && !set.rejected.exists());
    }
}
