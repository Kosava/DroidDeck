use std::{
    env,
    fs::{self, File, TryLockError},
    io,
    path::{Path, PathBuf},
};

pub struct Primary(File);
impl Primary {
    pub fn requested(&self) -> io::Result<bool> {
        if self.0.metadata()?.len() == 0 {
            return Ok(false);
        }
        self.0.set_len(0)?;
        Ok(true)
    }
}
fn acquire(path: &Path) -> io::Result<Option<Primary>> {
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(Primary(file))),
        Err(TryLockError::WouldBlock) => {
            file.set_len(1)?;
            Ok(None)
        }
        Err(TryLockError::Error(e)) => Err(e),
    }
}
pub fn primary() -> io::Result<Option<Primary>> {
    let dir = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))
        .ok_or(io::ErrorKind::NotFound)?
        .join("droiddeck-rust");
    fs::create_dir_all(&dir)?;
    acquire(&dir.join("instance.lock"))
}
#[test]
fn second_launch_notifies_primary() {
    let path = env::temp_dir().join(format!("droiddeck-test-{}.lock", std::process::id()));
    let first = acquire(&path).unwrap().unwrap();
    assert!(acquire(&path).unwrap().is_none());
    assert!(first.requested().unwrap());
    assert!(!first.requested().unwrap());
    drop(first);
    assert!(acquire(&path).unwrap().is_some());
    fs::remove_file(path).unwrap();
}
