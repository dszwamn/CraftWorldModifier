fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // Cargo's OUT_DIR is specific to this build. No installer is tracked in
        // the repository, and no web runtime is needed by the preflight dialog.
        println!("cargo:rerun-if-changed=webview2-bootstrap.ps1");
        println!("cargo:rerun-if-env-changed=CTW_WEBVIEW2_BOOTSTRAPPER");
        if let Some(path) = std::env::var_os("CTW_WEBVIEW2_BOOTSTRAPPER").filter(|p| !p.is_empty())
        {
            println!(
                "cargo:rerun-if-changed={}",
                std::path::Path::new(&path).display()
            );
        }
        let system =
            std::env::var_os("SystemRoot").expect("Building for Windows requires a Windows host");
        let shell = std::path::PathBuf::from(system)
            .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        // Do not inherit incompatible PowerShell 7 modules from the build shell.
        let result = std::process::Command::new(&shell)
            .env("PSModulePath", shell.with_file_name("Modules"))
            .args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                include_str!("webview2-bootstrap.ps1"),
            ])
            .status()
            .expect("Cannot verify the WebView2 bootstrapper with Windows PowerShell");
        assert!(result.success(), "WebView2 bootstrapper missing or failed Microsoft signature checks. Set CTW_WEBVIEW2_BOOTSTRAPPER to a genuine Evergreen Bootstrapper for offline builds.");
    }
    tauri_build::build()
}
