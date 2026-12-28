use std::{collections::BTreeSet, fs, io, path::Path};
#[derive(Default, serde::Serialize, serde::Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Settings {
    pub light: bool,
    pub resolution: usize,
    pub recent: Vec<String>,
    pub favorites: BTreeSet<String>,
}
use std::{
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
};

pub fn save_private(path: &Path, value: &impl serde::Serialize) -> io::Result<()> {
    let bytes = serde_json::to_vec_pretty(value)?;
    if let Some(dir) = path.parent() {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)?;
    }
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let result = file.write_all(&bytes).and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

pub fn read_private(path: &Path) -> io::Result<Vec<u8>> {
    use std::io::Read;
    let mut file = fs::File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(io::Error::other("Očekivana je obična datoteka."));
    }
    if meta.permissions().mode() & 0o077 != 0 {
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

impl Settings {
    pub fn remember(&mut self, package: &str) {
        self.recent.retain(|p| p != package);
        self.recent.insert(0, package.to_owned());
        self.recent.truncate(8);
    }
    pub fn load(path: &Path) -> io::Result<Self> {
        match read_private(path) {
            Ok(data) => Ok(serde_json::from_slice(&data)?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        save_private(path, self)
    }
}
#[test]
fn settings_roundtrip() {
    let path = std::env::temp_dir().join(format!("dd-settings-{}.json", std::process::id()));
    let cfg = Settings {
        light: true,
        favorites: ["org.demo".into()].into(),
        ..Default::default()
    };
    cfg.save(&path).unwrap();
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(Settings::load(&path).unwrap(), cfg);
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    cfg.save(&path).unwrap();
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    fs::remove_file(path).unwrap();
}
#[test]
fn history_order() {
    let mut prefs: Settings = serde_json::from_str(r#"{"light":true}"#).unwrap();
    for i in 0..10 {
        prefs.remember(&format!("org.app{i}"))
    }
    prefs.remember("org.app5");
    assert_eq!(prefs.recent.len(), 8);
    assert_eq!(prefs.recent[0], "org.app5");
    assert_eq!(prefs.recent[1], "org.app9");
}
