use std::{collections::BTreeSet, fs, io, path::Path};
#[derive(Default, serde::Serialize, serde::Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Settings {
    pub light: bool,
    pub resolution: usize,
    pub recent: Vec<String>,
    pub favorites: BTreeSet<String>,
}
impl Settings {
    pub fn remember(&mut self, package: &str) {
        self.recent.retain(|p| p != package);
        self.recent.insert(0, package.to_owned());
        self.recent.truncate(8);
    }
    pub fn load(path: &Path) -> io::Result<Self> {
        match fs::read(path) {
            Ok(data) => Ok(serde_json::from_slice(&data)?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, path)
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
    assert_eq!(Settings::load(&path).unwrap(), cfg);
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
