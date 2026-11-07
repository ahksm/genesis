//! Whole-file writes that are either complete or absent: write a
//! temporary file next to the target, flush it to disk, then rename.

use crate::frame::LogError;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

/// Writes `bytes` to `path` atomically, replacing an existing file.
pub fn write(path: &Path, bytes: &[u8]) -> Result<(), LogError> {
    let tmp = path.with_extension("tmp");
    let io = |source| LogError::Io { path: path.to_path_buf(), source };
    {
        let mut f = File::create(&tmp).map_err(io)?;
        f.write_all(bytes).map_err(io)?;
        f.sync_all().map_err(io)?;
    }
    fs::rename(&tmp, path).map_err(io)?;
    sync_parent(path)
}

/// Makes a rename or a new file in the parent directory durable. Windows
/// has no directory fsync; NTFS journals the metadata itself.
pub fn sync_parent(path: &Path) -> Result<(), LogError> {
    #[cfg(unix)]
    if let Some(parent) = path.parent() {
        let dir = if parent.as_os_str().is_empty() { Path::new(".") } else { parent };
        File::open(dir)
            .and_then(|d| d.sync_all())
            .map_err(|source| LogError::Io { path: dir.to_path_buf(), source })?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_whole_file() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("snap.bin");
        write(&p, b"first").unwrap();
        write(&p, b"second, longer").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"second, longer");
        assert!(!p.with_extension("tmp").exists());
    }
}
