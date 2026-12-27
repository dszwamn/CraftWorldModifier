//! Local maintainer utility. It is an example target, never a desktop command.
//! The application embeds only the public verification key.
use ring::{
    digest::{digest, SHA256},
    rand::SystemRandom,
    signature::{Ed25519KeyPair, KeyPair, UnparsedPublicKey, ED25519},
};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};
use windows::{
    core::w,
    Win32::{
        Foundation::{LocalFree, HLOCAL},
        Security::Cryptography::{
            CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        },
    },
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn protect(bytes: &[u8], encrypt: bool) -> Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(bytes.len())?,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    // DPAPI is scoped to the current Windows user. Never use LOCAL_MACHINE.
    // Both calls are synchronous and the input lives until they return.
    unsafe {
        if encrypt {
            CryptProtectData(
                &input,
                w!("CraftWorldModifier update signing"),
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )?;
        } else {
            CryptUnprotectData(
                &input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )?;
        }
        if output.pbData.is_null() {
            return Err("Windows did not return a key".into());
        }
        let buf = std::slice::from_raw_parts_mut(output.pbData, output.cbData as usize);
        let result = buf.to_vec();
        for b in buf {
            std::ptr::write_volatile(b, 0);
        }
        let _ = LocalFree(Some(HLOCAL(output.pbData.cast())));
        Ok(result)
    }
}

fn secret_path() -> Result<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is unavailable")?;
    let root = PathBuf::from(base);
    if !root.is_absolute() {
        return Err("Expected absolute LOCALAPPDATA".into());
    }
    Ok(root
        .join("CraftWorldModifierPublisher")
        .join("update-v1.dpapi"))
}

fn public_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/updates/official-key.hex")
}

fn create(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut f = OpenOptions::new().write(true).create_new(true).open(path)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    Ok(())
}

fn load(path: &Path) -> Result<Ed25519KeyPair> {
    let mut clear = protect(&fs::read(path)?, false)?;
    let key = Ed25519KeyPair::from_pkcs8(&clear);
    for b in &mut clear {
        unsafe { std::ptr::write_volatile(b, 0) }
    }
    key.map_err(|_| "Cannot read signing key".into())
}

fn init(secret: &Path, public: &Path) -> Result<()> {
    if !secret.try_exists()? {
        if public.try_exists()? {
            return Err(
                "Public key already exists. Restore the original signer; refusing to replace it."
                    .into(),
            );
        }
        fs::create_dir_all(secret.parent().ok_or("missing key directory")?)?;
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
            .map_err(|_| "Key generation failed")?;
        create(secret, &protect(pkcs8.as_ref(), true)?)?;
    }
    let key = load(secret)?;
    let expected = hex(key.public_key().as_ref());
    if !public.try_exists()? {
        create(public, format!("{expected}\n").as_bytes())?;
    }
    if fs::read_to_string(public)?.trim() != expected {
        return Err("Public and private key do not match; no rotation performed.".into());
    }
    println!(
        "Public key confirmed. Fingerprint {}",
        hex(digest(&SHA256, key.public_key().as_ref()).as_ref())
    );
    Ok(())
}

fn sign(dir: &Path, secret: &Path, public: &Path) -> Result<()> {
    let key = load(secret)?;
    if fs::read_to_string(public)?.trim() != hex(key.public_key().as_ref()) {
        return Err("This account's signing key does not match the application".into());
    }
    let exe = fs::read(dir.join("ctw-app.exe"))?;
    if !exe.starts_with(b"MZ") || exe.len() > 256 * 1024 * 1024 {
        return Err("Expected a Windows EXE under 256 MiB".into());
    }
    let version = semver::Version::parse(env!("CARGO_PKG_VERSION"))?;
    if !version.pre.is_empty() || !version.build.is_empty() {
        return Err("Expected a stable package version".into());
    }
    let manifest = serde_json::to_vec(&serde_json::json!({
        "schema":"ctw-update/1", "product":"ctw-app", "channel":"rust",
        "target":"windows-x86_64", "version":version.to_string(), "bytes":exe.len(),
        "sha256":hex(digest(&SHA256,&exe).as_ref())
    }))?;
    let sig = key.sign(&manifest);
    UnparsedPublicKey::new(&ED25519, key.public_key())
        .verify(&manifest, sig.as_ref())
        .map_err(|_| "Update signature self-check failed")?;
    let m = dir.join("ctw-app.manifest.json");
    let s = dir.join("ctw-app.manifest.sig");
    if m.try_exists()? || s.try_exists()? {
        return Err("Use a fresh output folder".into());
    }
    create(&m, &manifest)?;
    create(&s, sig.as_ref())?;
    UnparsedPublicKey::new(&ED25519, key.public_key())
        .verify(&fs::read(m)?, &fs::read(s)?)
        .map_err(|_| "On-disk signature check failed")?;
    println!(
        "Verified signed manifest for v{version} ({} bytes)",
        exe.len()
    );
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let key = secret_path()?;
    let public = public_path();
    match args.as_slice() {
        [op] if op == "init" => init(&key, &public),
        [op, dir] if op == "sign" => sign(Path::new(dir), &key, &public),
        _ => Err("Usage: update_release init | sign <local staging folder>".into()),
    }
}

#[test]
fn dpapi_round_trip_and_no_accidental_key_replacement() {
    let temp = tempfile::tempdir().unwrap();
    let secret = temp.path().join("private.dpapi");
    let public = temp.path().join("public.hex");
    init(&secret, &public).unwrap();
    let first = fs::read(&secret).unwrap();
    init(&secret, &public).unwrap();
    assert_eq!(first, fs::read(&secret).unwrap());
    let clear = protect(&first, false).unwrap();
    assert_ne!(first, clear);
    assert_eq!(fs::read_to_string(&public).unwrap().trim().len(), 64);
    let missing = temp.path().join("other-key.dpapi");
    assert!(init(&missing, &public).is_err());
    assert!(!missing.exists());
    create(&temp.path().join("ctw-app.exe"), b"MZ-test-only-inert").unwrap();
    sign(temp.path(), &secret, &public).unwrap();
    assert!(sign(temp.path(), &secret, &public).is_err());
}
