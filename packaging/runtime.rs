use anyhow::{Context, Result, ensure};
use flate2::read::ZlibDecoder;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{self, Read},
    path::{Component, Path, PathBuf},
};

#[derive(Deserialize)]
struct Entry {
    path: PathBuf,
    size: u64,
    sha256: [u8; 32],
}

impl Entry {
    fn matches(&self, bytes: &[u8]) -> bool {
        bytes.len() as u64 == self.size && Sha256::digest(bytes).as_slice() == self.sha256
    }
}

fn intact(dir: &Path, files: &[Entry]) -> io::Result<bool> {
    // Reject unexpected files too. Windows may load DLLs from the app
    // directory even when they aren't direct dependencies of the program.
    if !dir.symlink_metadata()?.is_dir() {
        return Ok(false);
    }
    let mut expected: HashMap<_, _> = files.iter().map(|e| (dir.join(&e.path), e)).collect();
    let mut pending = vec![dir.to_owned()];
    while let Some(folder) = pending.pop() {
        for item in fs::read_dir(folder)? {
            let file = item?;
            let path = file.path();
            let meta = file.metadata()?;
            if meta.is_dir() {
                pending.push(path);
                continue;
            }
            let Some(entry) = expected.remove(&path) else {
                return Ok(false);
            };
            if !meta.is_file() || meta.len() != entry.size || !entry.matches(&fs::read(path)?) {
                return Ok(false);
            }
        }
    }
    Ok(expected.is_empty())
}

pub fn prepare(root: &Path, manifest: &[u8], compressed: &[u8]) -> Result<PathBuf> {
    let files: Vec<Entry> = serde_json::from_slice(manifest)?;
    ensure!(
        files.iter().any(|e| e.path == Path::new("kotya.exe")),
        "Missing Kotya executable"
    );
    for entry in &files {
        ensure!(
            !entry.path.as_os_str().is_empty()
                && entry
                    .path
                    .components()
                    .all(|c| matches!(c, Component::Normal(_))),
            "Invalid runtime path"
        );
    }
    let id = u64::from_be_bytes(Sha256::digest(manifest)[..8].try_into().unwrap());
    let dir = root.join(format!("{}-{id:016x}", env!("CARGO_PKG_VERSION")));
    fs::create_dir_all(root)?;
    // Serialize only preparation. The lock drops before launching, so the
    // existing single-instance and preview commands work independently.
    let lock = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(root.join("prepare.lock"))?;
    lock.lock()?;
    if dir.try_exists()? && intact(&dir, &files)? {
        return Ok(dir);
    }

    let stage = tempfile::tempdir_in(root)?;
    let fresh = stage.path().join("new");
    let mut stream = ZlibDecoder::new(compressed);
    let mut bytes = Vec::new();
    for entry in &files {
        let path = fresh.join(&entry.path);
        fs::create_dir_all(path.parent().unwrap())?;
        bytes.clear();
        stream.by_ref().take(entry.size).read_to_end(&mut bytes)?;
        ensure!(
            entry.matches(&bytes),
            "Damaged embedded file {}",
            entry.path.display()
        );
        fs::write(&path, &bytes).with_context(|| format!("Writing {}", entry.path.display()))?;
    }
    ensure!(
        stream.read(&mut [0])? == 0,
        "Unexpected trailing runtime data"
    );
    // Switch to the fully checked copy only after every file was written.
    // Settings and runtimes for other builds stay outside this directory.
    if dir.try_exists()? {
        fs::rename(&dir, stage.path().join("damaged"))?;
    }
    fs::rename(fresh, &dir)?;
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::ZlibEncoder};
    use std::{io::Write, thread};

    fn bundle(app: &[u8], resource: &str) -> (Vec<u8>, Vec<u8>) {
        let mut stream = ZlibEncoder::new(Vec::new(), Compression::fast());
        let mut files = Vec::new();
        for (path, data) in [("kotya.exe", app), (resource, &b"icon"[..])] {
            stream.write_all(data).unwrap();
            files.push(serde_json::json!({
                "path":path, "size":data.len(), "sha256":Sha256::digest(data).to_vec(),
            }));
        }
        (
            serde_json::to_vec(&files).unwrap(),
            stream.finish().unwrap(),
        )
    }

    #[test]
    fn reuse_and_repair_leave_other_versions_and_settings_untouched() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().join("Котя 1/runtime");
        let (files, data) = bundle(b"first", "icons/cat");
        let first = prepare(&root, &files, &data)?;
        let settings = root.parent().unwrap().join("settings.json");
        fs::write(&settings, b"original")?;
        // A warm launch must not even need to read the compression stream.
        assert_eq!(prepare(&root, &files, &[])?, first);
        fs::write(first.join("kotya.exe"), b"wrong")?;
        assert_eq!(prepare(&root, &files, &data)?, first);
        assert_eq!(fs::read(first.join("kotya.exe"))?, b"first");
        fs::remove_file(first.join("icons/cat"))?;
        prepare(&root, &files, &data)?;
        assert_eq!(fs::read(first.join("icons/cat"))?, b"icon");
        fs::write(first.join("stale.dll"), b"old")?;
        prepare(&root, &files, &data)?;
        assert!(!first.join("stale.dll").exists());
        let (files, data) = bundle(b"other", "icons/cat");
        let second = prepare(&root, &files, &data)?;
        assert_ne!(first, second);
        assert_eq!(fs::read(first.join("kotya.exe"))?, b"first");
        assert_eq!(fs::read(settings)?, b"original");
        Ok(())
    }

    #[test]
    fn partial_or_invalid_bundles_cannot_publish_a_runtime() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().join("runtime");
        let (files, data) = bundle(b"app", "../escape");
        assert!(prepare(&root, &files, &data).is_err());
        let (files, data) = bundle(b"app", "nested/icon");
        assert!(prepare(&root, &files, &data[..4]).is_err());
        assert!(!root.read_dir()?.any(|p| p.unwrap().path().is_dir()));
        assert!(prepare(&root, &files, &data)?.join("kotya.exe").exists());
        Ok(())
    }

    #[test]
    fn simultaneous_launches_share_one_complete_copy() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let (files, data) = bundle(b"app", "icons/cat");
        thread::scope(|scope| {
            let launches: Vec<_> = (0..6)
                .map(|_| scope.spawn(|| prepare(tmp.path(), &files, &data)))
                .collect();
            for launch in launches {
                let dir = launch.join().unwrap().unwrap();
                assert_eq!(fs::read(dir.join("icons/cat")).unwrap(), b"icon");
            }
        });
        assert_eq!(
            tmp.path()
                .read_dir()?
                .filter(|p| p.as_ref().unwrap().path().is_dir())
                .count(),
            1
        );
        Ok(())
    }
}
