use super::*;

#[test]
fn accepts_released_versions_only() {
    for version in ["90.0.1.0", "159.0.4402.78"] {
        assert!(stable_version(version));
    }
    for version in [
        "",
        "0.0.0.0",
        "159.0.4",
        "159.0.4.",
        "+1.2.3.4",
        "1..2.3",
        "1.2.3.4.5",
        "159.0.4.0 dev",
        "159.0.4.0 beta",
    ] {
        assert!(!stable_version(version), "{version}");
    }
}

#[test]
fn present_skips_all_prompts_and_installation() {
    assert!(preflight(
        || true,
        |_| unreachable!(),
        || unreachable!(),
        || unreachable!()
    ));
}

#[test]
fn quitting_before_install_never_runs_setup() {
    assert!(!preflight(
        || false,
        |issue| {
            assert_eq!(issue, Issue::Missing);
            Choice::Quit
        },
        || unreachable!(),
        || unreachable!()
    ));
}

#[test]
fn setup_runs_once_and_launches_only_after_loader_confirms() {
    let installed = Cell::new(false);
    let mut count = 0;
    assert!(preflight(
        || installed.get(),
        |issue| {
            assert_eq!(issue, Issue::Missing);
            Choice::Install
        },
        || {
            count += 1;
            installed.set(true);
            Finish::Check
        },
        || unreachable!()
    ));
    assert_eq!(count, 1);
}

#[test]
fn successful_exit_but_missing_runtime_does_not_open_or_retry() {
    let mut prompts = vec![];
    let mut count = 0;
    assert!(!preflight(
        || false,
        |issue| {
            prompts.push(issue);
            if prompts.len() == 1 {
                Choice::Install
            } else {
                Choice::Quit
            }
        },
        || {
            count += 1;
            Finish::Check
        },
        || unreachable!()
    ));
    assert_eq!(count, 1);
    assert_eq!(prompts, [Issue::Missing, Issue::Undetected]);
}

#[test]
fn after_error_retry_requires_another_click() {
    for issue in [
        Issue::Prepare,
        Issue::Start(5),
        Issue::Installer(-1),
        Issue::Unexpected,
    ] {
        let installed = Cell::new(false);
        let mut prompts = vec![];
        let mut attempts = 0;
        assert!(preflight(
            || installed.get(),
            |msg| {
                prompts.push(msg);
                assert!(prompts.len() <= 2);
                Choice::Install
            },
            || {
                attempts += 1;
                if attempts == 1 {
                    Finish::Error(issue)
                } else {
                    installed.set(true);
                    Finish::Check
                }
            },
            || unreachable!()
        ));
        assert_eq!(prompts, [Issue::Missing, issue]);
        assert_eq!(attempts, 2);
    }
}

#[test]
fn manual_download_and_recheck_never_start_setup() {
    let installed = Cell::new(false);
    let mut prompts = 0;
    let mut opened = 0;
    assert!(preflight(
        || installed.get(),
        |_| {
            prompts += 1;
            if prompts == 1 {
                Choice::Manual
            } else {
                installed.set(true);
                Choice::Recheck
            }
        },
        || unreachable!(),
        || opened += 1
    ));
    assert_eq!((opened, prompts), (1, 2));
}

#[test]
fn another_install_between_prompt_and_click_needs_no_second_setup() {
    let installed = Cell::new(false);
    assert!(preflight(
        || installed.get(),
        |_| {
            installed.set(true);
            Choice::Install
        },
        || unreachable!(),
        || unreachable!()
    ));
}

#[test]
fn dismissing_progress_suppresses_automatic_launch() {
    let installed = Cell::new(false);
    assert!(!preflight(
        || installed.get(),
        |_| Choice::Install,
        || {
            installed.set(true);
            Finish::Cancelled
        },
        || unreachable!()
    ));
}

#[test]
fn handles_concurrent_install_or_timeout_without_extra_install() {
    for issue in [Issue::Timeout, Issue::InProgress] {
        let installed = Cell::new(false);
        let mut attempts = 0;
        assert!(preflight(
            || installed.get(),
            |msg| {
                if msg == Issue::Missing {
                    Choice::Install
                } else {
                    assert_eq!(msg, issue);
                    installed.set(true);
                    Choice::Recheck
                }
            },
            || {
                attempts += 1;
                Finish::Error(issue)
            },
            || unreachable!()
        ));
        assert_eq!(attempts, 1);
    }
}

#[test]
fn named_guard_prevents_overlapping_installers() {
    let guard = InstallGuard::acquire().unwrap();
    assert!(matches!(InstallGuard::acquire(), Err(Issue::InProgress)));
    drop(guard);
    assert!(InstallGuard::acquire().is_ok());
}

#[test]
fn staged_installer_is_exact_locked_and_temporary() {
    assert!(SETUP.starts_with(b"MZ"));
    let dir = tempfile::tempdir().unwrap();
    let (path, guard) = stage(dir.path()).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), SETUP);
    assert!(OpenOptions::new().write(true).open(&path).is_err());
    assert!(stage(dir.path()).is_err());
    drop(guard);
    dir.close().unwrap();
    assert!(!path.exists());
}

#[test]
fn setup_never_reuses_an_existing_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("MicrosoftEdgeWebview2Setup.exe");
    std::fs::write(&path, b"untrusted").unwrap();
    assert!(stage(dir.path()).is_err());
    assert_eq!(std::fs::read(path).unwrap(), b"untrusted");
}

#[test]
#[ignore = "requires installed stable WebView2 on Windows, never runs its installer"]
fn local_loader_detects_runtime() {
    let version = tauri::webview_version().unwrap();
    println!("Installed WebView2 version: {version}");
    assert!(stable_version(&version));
    assert!(preflight(
        ready,
        |_| panic!("unexpected dialog"),
        || unreachable!(),
        || unreachable!()
    ));
}

/// Exercise the real WebView2Loader on both sides of setup without installing
/// software or changing system settings. Only the child sees an empty runtime
/// directory. After consent the test restores the system loader in that same
/// process, then opens the actual desktop UI with a temporary profile.
#[test]
#[ignore = "requires installed WebView2; isolated loader and desktop test, no installation"]
fn missing_then_available_opens_desktop_in_same_process() {
    const CHILD: &str = "CTW_TEST_RECOVER_WEBVIEW2";
    if std::env::var_os(CHILD).is_none() {
        assert!(
            ready(),
            "this test requires an installed stable WebView2 runtime"
        );
        let empty = tempfile::tempdir().unwrap();
        let status = Command::new(std::env::current_exe().unwrap())
            .args([
                "--ignored",
                "--exact",
                "webview_runtime::tests::missing_then_available_opens_desktop_in_same_process",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(CHILD, "1")
            .env("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER", empty.path())
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let process = std::process::id();
    assert!(!ready(), "the empty runtime directory was not respected");
    let mut prompts = 0;
    let mut installs = 0;
    assert!(preflight(
        ready,
        |issue| {
            prompts += 1;
            assert_eq!(prompts, 1);
            assert_eq!(issue, Issue::Missing);
            Choice::Install
        },
        || {
            installs += 1;
            // The simulated installer only removes the child's test override.
            std::env::remove_var("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER");
            Finish::Check
        },
        || unreachable!(),
    ));
    assert_eq!((prompts, installs), (1, 1));
    assert_eq!(std::process::id(), process);
    println!(
        "Recovered WebView2 {} in PID {process}",
        tauri::webview_version().unwrap()
    );
    crate::desktop_read_test::desktop_feature_scope();
}
