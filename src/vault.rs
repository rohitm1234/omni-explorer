//! Separate per-connection configs. rclone encrypts the tokens; DPAPI wraps
//! the random configuration password and optional desktop client settings.
use super::*;
use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::Stdio,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
#[cfg(test)]
pub fn home() -> PathBuf {
    accounts::home().join("connections")
}
#[cfg(not(test))]
pub fn home() -> PathBuf {
    PathBuf::from(env::var_os("LOCALAPPDATA").expect("Windows profile unavailable"))
        .join("Omni Explorer")
        .join("connections")
}
pub fn protect(input: &[u8], encrypt: bool) -> Result<Vec<u8>, String> {
    let blob = CRYPT_INTEGER_BLOB {
        pbData: input.as_ptr() as *mut u8,
        cbData: input.len().try_into().map_err(|_| "Invalid input length")?,
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    // The input remains valid during the call. Copy the OS-owned result before LocalFree.
    unsafe {
        let ok = if encrypt {
            CryptProtectData(
                &blob,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &blob,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 || out.pbData.is_null() {
            return Err("Windows could not unlock the account data.".into());
        }
        let result = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Ok(result)
    }
}
fn random() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    // Windows fills exactly the writable region passed here.
    if unsafe {
        BCryptGenRandom(
            null_mut(),
            bytes.as_mut_ptr(),
            32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    } != 0
    {
        return Err("No secure random source available".into());
    }
    Ok(bytes.iter().map(|n| format!("{n:02x}")).collect())
}
fn read(dir: &Path) -> Result<serde_json::Value, String> {
    let b = fs::read(dir.join("access.bin")).map_err(|_| "No account settings found")?;
    serde_json::from_slice(&protect(&b, false)?).map_err(|_| "Invalid account data".into())
}
fn private(cmd: &mut Command, dir: &Path, password: &str) {
    cmd.env("RCLONE_CONFIG", dir.join("storage.conf"))
        .env("RCLONE_CONFIG_PASS", password)
        .env("RCLONE_ASK_PASSWORD", "false")
        .env_remove("RCLONE_PASSWORD_COMMAND");
}
fn init(
    dir: &Path,
    provider: &str,
    client: Option<(String, String)>,
    mut cmd: Command,
) -> Result<(), String> {
    let password = random()?;
    let bytes = serde_json::to_vec(
        &serde_json::json!({"password":password,"client":client,"provider":provider}),
    )
    .unwrap();
    let mut file = fs::File::create_new(dir.join("access.bin"))
        .map_err(|_| "Unable to create account settings")?;
    file.write_all(&protect(&bytes, true)?)
        .map_err(|_| "Unable to save account settings")?;
    let shell = PathBuf::from(env::var_os("SystemRoot").ok_or("Windows folder missing")?)
        .join("System32")
        .join("cmd.exe");
    let prompt = format!("\"{}\" /d /c echo %OMNI_INIT%", shell.display());
    let ok = cmd
        .env_remove("RCLONE_CONFIG_PASS")
        .env_remove("RCLONE_PASSWORD_COMMAND")
        .env("OMNI_INIT", &password)
        .arg("--config")
        .arg(dir.join("storage.conf"))
        .args([
            "config",
            "encryption",
            "set",
            "--password-command",
            &prompt,
            "--ask-password=false",
        ])
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .output()
        .map_err(|_| "Could not launch rclone")?;
    if !ok.status.success() || !encrypted(dir) {
        return Err("Could not enable encrypted storage. Login cancelled.".into());
    }
    Ok(())
}
fn encrypted(dir: &Path) -> bool {
    fs::read(dir.join("storage.conf")).is_ok_and(|b| {
        b.starts_with(b"# Encrypted rclone configuration File")
            && b.windows(18).any(|s| s == b"RCLONE_ENCRYPT_V0:")
    })
}
pub fn managed(name: &str) -> bool {
    !name.is_empty()
        && name.bytes().all(|c| c.is_ascii_alphanumeric())
        && home().join(name).join("access.bin").is_file()
}
pub fn create(name: &str, provider: &str, client: Option<(String, String)>) -> Result<(), String> {
    if !name.bytes().all(|c| c.is_ascii_alphanumeric()) || name.is_empty() {
        return Err("Invalid account label".into());
    }
    fs::create_dir_all(home()).map_err(|_| "Cannot create local profile")?;
    let dir = home().join(name);
    fs::create_dir(&dir).map_err(|_| "Account name already in use")?;
    match init(&dir, provider, client, rc()) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = forget(name);
            Err(e)
        }
    }
}
fn load(cmd: &mut Command, dir: &Path, name: &str) -> Result<(), String> {
    if !encrypted(dir) {
        return Err("Encrypted connection unavailable".into());
    }
    let data = read(dir)?;
    private(
        cmd,
        dir,
        data["password"].as_str().ok_or("Account key missing")?,
    );
    if let (Some(id), Some(secret)) = (data["client"][0].as_str(), data["client"][1].as_str()) {
        let n = name.to_ascii_uppercase();
        cmd.env(format!("RCLONE_CONFIG_{n}_CLIENT_ID"), id)
            .env(format!("RCLONE_CONFIG_{n}_CLIENT_SECRET"), secret);
    }
    Ok(())
}
pub fn command(name: &str) -> Result<Command, String> {
    let mut cmd = rc();
    let account = shared::account(name);
    if managed(account) {
        load(&mut cmd, &home().join(account), account)?
    } else if accounts::is_native(account) {
        let upper = account.to_ascii_uppercase();
        for dir in [client_dir(), accounts::legacy()] {
            if let Some((id, key)) = client(&dir.join(format!("{account}.json"))) {
                cmd.env(format!("RCLONE_CONFIG_{upper}_CLIENT_ID"), id)
                    .env(format!("RCLONE_CONFIG_{upper}_CLIENT_SECRET"), key);
                break;
            }
        }
    }
    Ok(cmd)
}
pub fn activate(name: &str) -> Result<(), String> {
    if !managed(name) {
        return Err("Connection unavailable".into());
    }
    let out = command(name)?
        .arg("listremotes")
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .output()
        .map_err(|_| "Cannot check the new account")?;
    let remote = format!("{name}:");
    if !out.status.success()
        || !String::from_utf8_lossy(&out.stdout)
            .lines()
            .any(|n| n.trim() == remote)
    {
        return Err("No saved connection found. Please try signing in again.".into());
    }
    fs::write(home().join(name).join("connected"), b"ok")
        .map_err(|_| "Cannot save connection".into())
}
pub fn list() -> Vec<(String, String)> {
    let mut v = Vec::new();
    if let Ok(entries) = fs::read_dir(home()) {
        for f in entries.flatten() {
            let n = f.file_name().to_string_lossy().to_string();
            let d = f.path();
            if managed(&n) && d.join("connected").exists() && encrypted(&d) {
                if let Ok(data) = read(&d) {
                    if let Some(provider) = data["provider"].as_str() {
                        v.push((n, provider.to_string()))
                    }
                }
            }
        }
    }
    v.sort();
    v
}
pub fn saved_client(name: &str) -> Option<(String, String)> {
    if !managed(name) {
        return None;
    }
    let data = read(&home().join(name)).ok()?;
    Some((
        data["client"][0].as_str()?.into(),
        data["client"][1].as_str()?.into(),
    ))
}
pub fn forget(name: &str) -> Result<(), String> {
    if !managed(name) {
        return Err("Only Omni-managed accounts can be removed here.".into());
    }
    let dir = home().join(name);
    for file in [
        "access.bin",
        "connected",
        "storage.conf",
        "storage.conf.old",
    ] {
        let p = dir.join(file);
        if p.exists() {
            fs::remove_file(p).map_err(|_| "Could not remove local connection file")?
        }
    }
    let _ = fs::remove_dir(dir);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn remove_keeps_files() {
        let tmp = tempfile::tempdir().unwrap();
        let original = tmp.path().join("keep.txt");
        fs::write(&original, b"keep").unwrap();
        let name = "VaultRemovalTest";
        create(name, "alias", None).unwrap();
        assert!(!list().iter().any(|(n, _)| n == name));
        let out = command(name)
            .unwrap()
            .args(["config", "create", name, "alias", "remote"])
            .arg(tmp.path())
            .arg("--no-output")
            .output()
            .unwrap();
        assert!(out.status.success());
        activate(name).unwrap();
        assert!(list().iter().any(|(n, _)| n == name));
        assert!(
            super::super::run(&["lsf", "VaultRemovalTest:"])
                .unwrap()
                .contains("keep.txt")
        );
        forget(name).unwrap();
        assert!(!home().join(name).exists());
        assert!(forget(name).is_err());
        assert_eq!(fs::read(original).unwrap(), b"keep");
    }
    #[test]
    fn private_config_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let make = || Command::new(env::var("OMNI_TEST_BIN").unwrap());
        init(
            dir.path(),
            "local",
            Some(("test-id".into(), "fake-client-data".into())),
            make(),
        )
        .unwrap();
        let mut cmd = make();
        load(&mut cmd, dir.path(), "OmniDrive").unwrap();
        assert!(
            cmd.args(["config", "create", "OmniDrive", "local", "--no-output"])
                .output()
                .unwrap()
                .status
                .success()
        );
        assert!(encrypted(dir.path()));
        let mut cmd = make();
        load(&mut cmd, dir.path(), "OmniDrive").unwrap();
        let out = cmd.arg("listremotes").output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "OmniDrive:");
        assert!(
            !String::from_utf8_lossy(&fs::read(dir.path().join("access.bin")).unwrap())
                .contains("fake-client-data")
        );
    }
}
