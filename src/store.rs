use crate::{Error, Result, State, invalid};
use std::{
    env,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
};
const MAX: u64 = 64 << 20;
pub fn read(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(path)?;
    if !f.metadata()?.is_file() {
        return invalid();
    }
    let mut buf = vec![];
    f.take(limit + 1).read_to_end(&mut buf)?;
    if buf.len() as u64 > limit {
        return invalid();
    }
    Ok(buf)
}
pub struct Store {
    root: PathBuf,
    _guard: File,
}
impl Store {
    pub fn open(init: bool) -> Result<(Self, State)> {
        let root = if let Some(p) = env::var_os("MAJAKKA_HOME") {
            PathBuf::from(p)
        } else {
            env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")))
                .ok_or(Error::Io)?
                .join("majakka")
        };
        if !root.is_absolute() {
            return invalid();
        }
        if init {
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&root)?
        }
        let guard = OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(root.join("lock"))?;
        guard.try_lock().map_err(|_| Error::Conflict)?;
        let path = root.join("state.json");
        let state = if init && !path.try_exists()? {
            State {
                version: 1,
                ..Default::default()
            }
        } else {
            serde_json::from_slice::<State>(&read(&path, MAX)?)?
        };
        if !matches!(state.version, 1 | 2) {
            return invalid();
        }
        Ok((
            Self {
                root,
                _guard: guard,
            },
            state,
        ))
    }
    pub fn signing_path(&self) -> PathBuf {
        self.root.join("directory.key")
    }
    pub fn save(&self, state: &State) -> Result<()> {
        let bytes = serde_json::to_vec(state)?;
        if bytes.len() as u64 > MAX {
            return invalid();
        }
        let mut f = tempfile::NamedTempFile::new_in(&self.root)?;
        f.write_all(&bytes)?;
        f.as_file().sync_all()?;
        f.persist(self.root.join("state.json"))
            .map_err(|_| Error::Io)?;
        File::open(&self.root)?.sync_all()?;
        Ok(())
    }
}

/// Publish a complete file without replacing an existing key or export.
pub fn create(path: &Path, data: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut f = tempfile::NamedTempFile::new_in(parent)?;
    f.write_all(data)?;
    f.as_file().sync_all()?;
    f.persist_noclobber(path)
        .map_err(|e| match e.error.kind() {
            std::io::ErrorKind::AlreadyExists => Error::Conflict,
            _ => Error::Io,
        })?;
    File::open(parent)?.sync_all()?;
    Ok(())
}
