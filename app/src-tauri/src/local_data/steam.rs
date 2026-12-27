//! Resolve the Steam client separately from its game libraries. Steam keeps
//! userdata at the client, while each library has its own app manifests.
use super::{valid_root, Path, PathBuf};
use std::{fs, io::Read};

const MANIFEST: &str = "appmanifest_248390.acf";

fn add(roots: &mut Vec<PathBuf>, path: PathBuf) {
    if !path.is_absolute()
        || path
            .components()
            .any(|c| c == std::path::Component::ParentDir)
    {
        return;
    }
    // Never follow a UNC/device path from a local library list.
    #[cfg(windows)]
    if !matches!(path.components().next(), Some(std::path::Component::Prefix(p))
        if matches!(p.kind(), std::path::Prefix::Disk(_)))
    {
        return;
    }
    if roots.len() < 128
        && !roots
            .iter()
            .any(|other| other.as_os_str().eq_ignore_ascii_case(path.as_os_str()))
    {
        roots.push(path);
    }
}

pub(crate) fn clients() -> Vec<PathBuf> {
    let mut out = Vec::new();
    #[cfg(windows)]
    {
        use winreg::{enums::*, RegKey};
        for (hive, flag, value) in [
            (HKEY_CURRENT_USER, 0, "SteamPath"),
            (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY, "InstallPath"),
            (HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY, "InstallPath"),
        ] {
            let Ok(key) = RegKey::predef(hive)
                .open_subkey_with_flags(r"Software\Valve\Steam", KEY_READ | flag)
            else {
                continue;
            };
            if let Ok(path) = key.get_value::<String, _>(value) {
                let path = PathBuf::from(path.replace('/', r"\"));
                // SteamPath is often lower-case. Use the filesystem spelling
                // so a previously saved profile path keeps its identity.
                let actual = path
                    .canonicalize()
                    .ok()
                    .and_then(|p| p.to_str()?.strip_prefix(r"\\?\").map(PathBuf::from));
                add(&mut out, actual.unwrap_or(path));
            }
        }
        for name in ["ProgramFiles(x86)", "ProgramFiles"] {
            if let Some(base) = std::env::var_os(name) {
                add(&mut out, PathBuf::from(base).join("Steam"));
            }
        }
        // Last resort for portable clients without a registry entry.
        for drive in ["C", "D", "E", "F"] {
            for folder in [r"Steam", r"Program Files (x86)\Steam"] {
                add(&mut out, PathBuf::from(format!(r"{drive}:\{folder}")));
            }
        }
    }
    out
}

fn read_text(path: &Path) -> Option<String> {
    const MAX: u64 = 4 * 1024 * 1024;
    let mut s = String::new();
    let n = fs::File::open(path)
        .ok()?
        .take(MAX + 1)
        .read_to_string(&mut s)
        .ok()?;
    (n as u64 <= MAX).then_some(s)
}

// Only accept quoted Valve KeyValues, with section boundaries. An "apps"
// entry in libraryfolders.vdf must never be mistaken for a library path.
fn values(text: &str, root: &str, mut visit: impl FnMut(&[String], String, String)) -> Option<()> {
    let mut remaining = text.trim_start_matches('\u{feff}');
    let mut stack: Vec<String> = vec![];
    let mut key: Option<String> = None;
    let mut closed = false;
    loop {
        remaining = remaining.trim_start();
        if remaining.is_empty() {
            return (closed && stack.is_empty() && key.is_none()).then_some(());
        }
        if remaining.starts_with("//") {
            remaining = remaining.split_once('\n').map_or("", |(_, rest)| rest);
            continue;
        }
        if closed {
            return None;
        }
        if let Some(rest) = remaining.strip_prefix('{') {
            let name = key.take()?;
            if stack.len() >= 16 || (stack.is_empty() && !name.eq_ignore_ascii_case(root)) {
                return None;
            }
            stack.push(name);
            remaining = rest;
        } else if let Some(rest) = remaining.strip_prefix('}') {
            if key.is_some() {
                return None;
            }
            stack.pop()?;
            closed = stack.is_empty();
            remaining = rest;
        } else {
            let mut chars = remaining.strip_prefix('"')?.chars();
            let mut word = String::new();
            loop {
                match chars.next()? {
                    '"' => break,
                    '\0' | '\n' | '\r' => return None,
                    '\\' if chars.as_str().starts_with(['\\', '"']) => word.push(chars.next()?),
                    ch => word.push(ch),
                }
            }
            remaining = chars.as_str();
            if let Some(name) = key.take() {
                if stack.is_empty() {
                    return None;
                }
                if stack.len() <= 2 {
                    visit(&stack, name, word);
                }
            } else {
                key = Some(word);
            }
        }
    }
}

fn number(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit())
}

fn library_paths(text: &str) -> Option<Vec<PathBuf>> {
    let mut results = vec![];
    values(text, "libraryfolders", |section, name, value| {
        let modern = section.len() == 2 && number(&section[1]) && name.eq_ignore_ascii_case("path");
        let old = section.len() == 1 && number(&name);
        if modern || old {
            add(&mut results, PathBuf::from(value));
        }
    })?;
    Some(results)
}

pub(super) struct Manifest {
    pub(super) directory: String,
    pub(super) build: Option<String>,
}

pub(super) fn parse_manifest(text: &str) -> Option<Manifest> {
    let (mut app, mut dir, mut build) = (None, None, None);
    let mut duplicate = false;
    values(text, "AppState", |section, name, value| {
        if section.len() != 1 {
            return;
        }
        let field = match name.to_ascii_lowercase().as_str() {
            "appid" => &mut app,
            "installdir" => &mut dir,
            "buildid" => &mut build,
            _ => return,
        };
        duplicate |= field.replace(value).is_some();
    })?;
    let directory = dir?;
    if duplicate
        || app.is_some_and(|id| id != "248390")
        || directory.trim().is_empty()
        || directory.contains(['/', '\\', ':'])
        || directory.ends_with(['.', ' '])
    {
        return None;
    }
    Some(Manifest {
        directory,
        build: build.filter(|v| number(v)),
    })
}

pub(crate) fn build(executable: &Path) -> Option<String> {
    let root = executable.parent()?;
    let common = root.parent()?;
    if !common.file_name()?.eq_ignore_ascii_case("common") {
        return None;
    }
    let manifest = parse_manifest(&read_text(&common.parent()?.join(MANIFEST))?)?;
    if !root.file_name()?.eq_ignore_ascii_case(&manifest.directory) {
        return None;
    }
    manifest.build
}

pub(super) fn installed(clients: &[PathBuf]) -> Option<PathBuf> {
    let mut libraries = Vec::new();
    for client in clients {
        add(&mut libraries, client.clone());
        for folder in ["steamapps", "config"] {
            let vdf = client.join(folder).join("libraryfolders.vdf");
            if let Some(paths) = read_text(&vdf).and_then(|s| library_paths(&s)) {
                for path in paths {
                    add(&mut libraries, path);
                }
                break;
            }
        }
    }
    let mut fallback = None;
    for library in libraries {
        let apps = library.join("steamapps");
        let manifest = apps.join(MANIFEST);
        if let Some(info) = read_text(&manifest).and_then(|s| parse_manifest(&s)) {
            if let Some(root) = valid_root(&apps.join("common").join(info.directory)) {
                return Some(root);
            }
        } else if fallback.is_none() && !manifest.exists() {
            fallback = valid_root(&apps.join("common/CraftTheWorld"));
        }
    }
    fallback
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library(root: &Path, dir: &str, manifest: &str) -> PathBuf {
        let apps = root.join("steamapps");
        let game = apps.join("common").join(dir);
        fs::create_dir_all(game.join("data")).unwrap();
        fs::write(game.join(crate::GAME_EXE), b"").unwrap();
        fs::write(apps.join(MANIFEST), manifest).unwrap();
        game
    }

    #[test]
    fn steam_build_only_matches_this_install_and_top_level_build() {
        let temp = tempfile::tempdir().unwrap();
        let data = r#""AppState"
        {
            "buildid" "27313933"
            "installdir" "CraftTheWorld"
            "nested" { "buildid" "7" }
        }"#;
        let game = library(temp.path(), "crafttheworld", data);
        let exe = game.join(crate::GAME_EXE);
        assert_eq!(build(&exe).as_deref(), Some("27313933"));
        let file = temp.path().join("steamapps").join(MANIFEST);
        for wrong in [
            data.replace("CraftTheWorld", "Elsewhere"),
            data.replace("27313933", "bad"),
            data.replace("CraftTheWorld", "../elsewhere"),
            data.replace("\"nested\"", "\"appid\" \"123\" \"nested\""),
            data.replace("\"nested\"", "\"buildid\" \"77\" \"nested\""),
            data.trim_end_matches('}').to_owned(),
        ] {
            fs::write(&file, wrong).unwrap();
            assert!(build(&exe).is_none());
        }
    }

    #[test]
    fn offline_library_can_be_on_any_drive_or_in_another_language() {
        let temp = tempfile::tempdir().unwrap();
        let client = temp.path().join("自定义 Steam");
        let second = temp.path().join("游戏库 二");
        let game = library(
            &second,
            "打造 世界",
            r#""AppState" { "appid" "248390" "installdir" "打造 世界" "buildid" "27408575" }"#,
        );
        // A leftover installation without a manifest must not win.
        let stale = client.join("steamapps/common/CraftTheWorld");
        fs::create_dir_all(stale.join("data")).unwrap();
        fs::write(stale.join(crate::GAME_EXE), b"").unwrap();
        let escaped = second.to_str().unwrap().replace('\\', r"\\");
        let modern = format!("\u{feff}\"libraryfolders\" {{\n// comment\n\"1\" {{\"path\" \"{escaped}\" \"apps\" {{\"248390\" \"99\"}} }} }}");
        let old = format!(r#""LibraryFolders" {{ "1" "{escaped}" }}"#);
        for text in [modern, old] {
            fs::write(client.join("steamapps/libraryfolders.vdf"), text).unwrap();
            let discovered = installed(std::slice::from_ref(&client)).unwrap();
            assert_eq!(discovered, game);
            assert_eq!(
                build(&discovered.join(crate::GAME_EXE)).as_deref(),
                Some("27408575")
            );
        }
        assert!(
            library_paths(r#""libraryfolders" {"9" {"path" "relative"}} "#)
                .unwrap()
                .is_empty()
        );
        assert!(
            library_paths(r#""libraryfolders" {"0" {"apps" {"path" "C:\\fake"}}}"#)
                .unwrap()
                .is_empty()
        );
        assert!(library_paths(r#""libraryfolders" {"0" {"path" "C:\\bad"}"#).is_none());
    }
}
