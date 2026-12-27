//! Test-only snapshots for multi-step operations. Keep the real save reader
//! and stale-file checks, while the game can autosave between assertions.
use super::save_snapshots::{fixture_files, plain};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

fn times(folder: &Path, files: &BTreeMap<String, Vec<u8>>) -> Option<BTreeMap<String, SystemTime>> {
    files
        .keys()
        .map(|name| {
            let path = folder.join(name);
            plain(&path, false).ok()?;
            Some((name.clone(), fs::metadata(path).ok()?.modified().ok()?))
        })
        .collect()
}

pub(crate) fn capture(profile: &Path) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for (idx, root) in super::save_roots().iter().enumerate() {
        if !root.try_exists().unwrap() {
            continue;
        }
        plain(root, true).unwrap();
        let target = profile.join(format!("source-{idx}")).join("saves");
        fs::create_dir_all(&target).unwrap();
        let folders = super::save_map::paths(std::slice::from_ref(root))
            .into_iter()
            .map(|path| path.parent().unwrap().to_owned())
            .collect::<std::collections::BTreeSet<_>>();
        for folder in folders {
            let output = target.join(folder.file_name().unwrap());
            fs::create_dir(&output).unwrap();
            let (files, stamps) = (0..3)
                .find_map(|_| {
                    let initial = fixture_files(&folder).ok()?;
                    let stamps = times(&folder, &initial)?;
                    (fixture_files(&folder).ok()? == initial && times(&folder, &initial)? == stamps)
                        .then_some((initial, stamps))
                })
                .expect("存档采样期间不断变化");
            for (name, bytes) in &files {
                let path = output.join(name);
                fs::write(&path, bytes).unwrap();
                fs::File::options()
                    .write(true)
                    .open(&path)
                    .unwrap()
                    .set_modified(stamps[name])
                    .unwrap();
            }
            assert_eq!(files, fixture_files(&output).unwrap());
            assert_eq!(times(&output, &files).unwrap(), stamps);
        }
        roots.push(target);
    }
    assert!(!roots.is_empty());
    roots
}

// Desktop tests have their own process and IPC worker threads. The ordinary
// Rust tests share a process, so scope the override to a single test thread.
thread_local! {
    static LOCAL: RefCell<Option<Vec<PathBuf>>> = const { RefCell::new(None) };
}
pub(crate) fn current() -> Option<Vec<PathBuf>> {
    LOCAL.with(|v| v.borrow().clone())
}
#[must_use]
pub(crate) fn isolated() -> impl Drop {
    struct Fixture {
        _dir: tempfile::TempDir,
        _local: std::marker::PhantomData<std::rc::Rc<()>>,
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            LOCAL.with(|v| v.borrow_mut().take());
        }
    }
    assert!(current().is_none());
    let dir = tempfile::tempdir().unwrap();
    let roots = capture(dir.path());
    LOCAL.with(|v| *v.borrow_mut() = Some(roots));
    Fixture {
        _dir: dir,
        _local: std::marker::PhantomData,
    }
}
