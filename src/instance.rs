use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Write};
use std::path::PathBuf;

fn inbox() -> PathBuf {
    super::accounts::home().join("launch-requests")
}

/// Queue the request before trying the lock so a concurrent startup can pick it up.
pub fn launch(link: Option<&str>) -> io::Result<Option<File>> {
    let dir = inbox();
    fs::create_dir_all(&dir)?;
    let mut request = tempfile::NamedTempFile::new_in(&dir)?;
    request.write_all(link.unwrap_or_default().as_bytes())?;
    let mut ready = request.path().to_owned();
    ready.set_extension("ready");
    request.persist_noclobber(ready).map_err(|e| e.error)?;

    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join("window.lock"))?;
    match lock.try_lock() {
        Ok(()) => Ok(Some(lock)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

pub fn take_requests() -> Vec<String> {
    let Ok(entries) = fs::read_dir(inbox()) else {
        return Vec::new();
    };
    let mut requests = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("ready") {
            continue;
        }
        let Ok(request) = fs::read_to_string(&path) else {
            continue;
        };
        if fs::remove_file(path).is_ok() {
            requests.push(request);
        }
    }
    requests
}
