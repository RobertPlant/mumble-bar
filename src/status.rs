use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::{fs, io};

#[derive(Debug, thiserror::Error)]
pub enum StatusError {
    #[error("XDG_RUNTIME_DIR isn't set, so there's nowhere to write the status")]
    NoRuntimeDir,
    #[error("Couldn't write {path}")]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

/// The last status written. Holding it for the whole write keeps the disconnect event (Mumble's
/// network thread) and everything else (its main thread) from interleaving, and an unchanged
/// status, from someone talking in another channel, doesn't touch the file or wake the bar
static LAST: Mutex<String> = Mutex::new(String::new());

/// Replaces $XDG_RUNTIME_DIR/mumble-bar/status.json in one rename, so the bar never reads half
/// a file. The bar watches the directory, as a rename swaps the file it would be watching
pub fn write(status: &serde_json::Value) -> Result<(), StatusError> {
    let body = status.to_string();
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if *last == body {
        return Ok(());
    }
    let dir = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").ok_or(StatusError::NoRuntimeDir)?)
        .join("mumble-bar");
    let path = dir.join("status.json");
    let temporary = dir.join(".status.json.tmp");
    let replace = || -> io::Result<()> {
        fs::create_dir_all(&dir)?;
        fs::write(&temporary, &body)?;
        fs::rename(&temporary, &path)
    };
    replace().map_err(|source| StatusError::Write { path, source })?;
    *last = body;
    Ok(())
}
