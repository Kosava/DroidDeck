use crate::waydroid;
use std::{
    env, fs, io,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, serde::Serialize, serde::Deserialize, Debug)]
pub struct Catalog {
    pub active: usize,
    pub names: Vec<String>,
}
impl Default for Catalog {
    fn default() -> Self {
        Self {
            active: 0,
            names: vec!["Glavni".into()],
        }
    }
}
pub struct Profiles {
    base: PathBuf,
    pub catalog: Catalog,
}

fn private_dir(path: &Path) -> io::Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
}
impl Profiles {
    pub fn load() -> io::Result<Self> {
        let base = env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")))
            .ok_or(io::ErrorKind::NotFound)?;
        Self::open(base)
    }
    fn open(base: PathBuf) -> io::Result<Self> {
        let catalog: Catalog =
            match crate::settings::read_private(&base.join("droiddeck/profiles.json")) {
                Ok(bytes) => serde_json::from_slice(&bytes)?,
                Err(e) if e.kind() == io::ErrorKind::NotFound => Catalog::default(),
                Err(e) => return Err(e),
            };
        if catalog.active >= catalog.names.len() {
            return Err(io::Error::other("Nepoznat aktivni profil."));
        }
        Ok(Self { base, catalog })
    }
    pub fn home(&self) -> PathBuf {
        self.path(self.catalog.active)
    }
    fn path(&self, id: usize) -> PathBuf {
        if id == 0 {
            self.base.clone()
        } else {
            self.base.join(format!("droiddeck/profiles/{id}"))
        }
    }
    fn commit(&mut self, catalog: Catalog) -> io::Result<()> {
        let dir = self.base.join("droiddeck");
        crate::settings::save_private(&dir.join("profiles.json"), &catalog)?;
        self.catalog = catalog;
        Ok(())
    }
    fn name(&mut self, new: bool, name: &str) -> io::Result<()> {
        let name = name.trim();
        let mut next = self.catalog.clone();
        if name.is_empty() || name.chars().count() > 32 || name.chars().any(char::is_control) {
            return Err(io::Error::other("Unesi naziv od 1 do 32 znaka."));
        }
        if next
            .names
            .iter()
            .enumerate()
            .any(|(i, n)| (new || i != next.active) && n.to_lowercase() == name.to_lowercase())
        {
            return Err(io::Error::other("Naziv već postoji."));
        }
        if new {
            let path = self.path(next.names.len());
            private_dir(path.parent().unwrap())?;
            fs::DirBuilder::new().mode(0o700).create(&path)?;
            next.names.push(name.into());
            if let Err(e) = self.commit(next) {
                let _ = fs::remove_dir(path);
                return Err(e);
            }
        } else {
            next.names[next.active] = name.into();
            self.commit(next)?;
        }
        Ok(())
    }
    fn switch(&mut self, id: usize) -> Result<String, String> {
        if id >= self.catalog.names.len() || !self.path(id).is_dir() {
            return Err("Direktorijum profila nije dostupan.".into());
        }
        let restart = match waydroid::status() {
            Ok(running) => running,
            Err(e) if e == waydroid::NOT_INITIALIZED => false,
            Err(_) if verify(&self.path(id)).is_ok() => false,
            Err(e) => return Err(e),
        };
        if restart {
            waydroid::stop()?;
        }
        let mut next = self.catalog.clone();
        next.active = id;
        self.commit(next).map_err(|e| e.to_string())?;
        waydroid::set_home(self.home());
        if restart {
            waydroid::start()
                .map_err(|e| format!("Profil je promenjen, ali pokretanje nije uspelo — {e}"))?;
        }
        Ok(format!("Izabran profil „{}“.", self.catalog.names[id]))
    }
    pub fn action(&mut self, cmd: &str) -> Result<String, String> {
        let (op, arg) = cmd.split_once(':').unwrap_or((cmd, ""));
        match op {
            "new" | "rename" => {
                self.name(op == "new", arg).map_err(|e| e.to_string())?;
                Ok(if op == "new" {
                    "Profil je napravljen. Izaberi ga u listi."
                } else {
                    "Naziv je sačuvan."
                }
                .into())
            }
            "switch" => self.switch(arg.parse().map_err(|_| "Nepoznat profil.")?),
            "backup" => {
                check_offline()?;
                let Some(folder) = rfd::FileDialog::new()
                    .set_title("Gde sačuvati rezervnu kopiju?")
                    .pick_folder()
                else {
                    return Ok("Kopiranje otkazano.".into());
                };
                check_offline()?;
                let data = self.home().join("waydroid/data");
                let admin = arg == "admin";
                let path = backup(&data, &folder, self.catalog.active, admin)
                    .map_err(|e| e.to_string())?;
                Ok(format!("Kopija podataka — {}", path.display()))
            }
            _ => Err("Nepoznata komanda profila.".into()),
        }
    }
}

fn check_offline() -> Result<(), String> {
    match waydroid::status() {
        Ok(false) => Ok(()),
        Err(e) if e == waydroid::NOT_INITIALIZED => Ok(()),
        _ => Err("Ugasi Android i proveri stanje sesije pre kopiranja.".into()),
    }
}

fn backup(data: &Path, folder: &Path, id: usize, admin: bool) -> io::Result<PathBuf> {
    if !data.is_dir() || data.is_symlink() {
        return Err(io::Error::other(
            "Profil još nema dostupan direktorijum Android podataka.",
        ));
    }
    let parent = data.parent().unwrap().canonicalize()?;
    let folder = folder.canonicalize()?;
    if folder.starts_with(data.canonicalize()?) {
        return Err(io::Error::other(
            "Izaberi odredište izvan Android podataka.",
        ));
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let path = folder.join(format!("droiddeck-{id}-{stamp}.tar"));
    let output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    let mut cmd = if admin {
        let mut c = Command::new("pkexec");
        c.arg("/usr/bin/tar");
        c
    } else {
        Command::new("/usr/bin/tar")
    };
    let result = cmd
        .env_remove("TAR_OPTIONS")
        .args([
            "--numeric-owner",
            "--xattrs",
            "--acls",
            "--sparse",
            "-cf",
            "-",
            "-C",
        ])
        .arg(parent)
        .arg("data")
        .stdout(Stdio::from(output))
        .output();
    match result {
        Ok(out) if out.status.success() => Ok(path),
        other => {
            let _ = fs::remove_file(&path);
            let out = other?;
            let reason = String::from_utf8_lossy(&out.stderr);
            Err(io::Error::other(format!(
                "Kopija nije napravljena. {}",
                reason.lines().next().unwrap_or("Proveri dozvole.")
            )))
        }
    }
}

pub fn verify(home: &Path) -> Result<(), String> {
    let output = waydroid::run(
        &[
            "busctl",
            "--system",
            "--json=short",
            "call",
            "id.waydro.Container",
            "/ContainerManager",
            "id.waydro.ContainerManager",
            "GetSession",
        ],
        5,
    )?;
    verify_json(home, &output)
}
fn verify_json(home: &Path, output: &str) -> Result<(), String> {
    let session: serde_json::Value =
        serde_json::from_str(output).map_err(|_| "Nečitljivi podaci sesije.")?;
    let data = session["data"][0]["waydroid_data"]
        .as_str()
        .ok_or("Nije moguće potvrditi profil sesije.")?;
    if Path::new(data) != home.join("waydroid/data") {
        return Err(
            "Aktivna je druga Android sesija. Izaberi odgovarajući profil ili je ugasi.".into(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compositor;
    #[test]
    fn session_flow() {
        if env::var_os("DD_ISOLATED_TEST").is_none() {
            assert!(
                Command::new("sh")
                    .arg("tests/session.sh")
                    .arg(env::current_exe().unwrap())
                    .status()
                    .unwrap()
                    .success()
            );
            return;
        }
        let tmp = PathBuf::from(env::var_os("STATE").unwrap());
        assert_eq!(
            env::split_paths(&env::var_os("PATH").unwrap())
                .next()
                .unwrap(),
            tmp.parent().unwrap()
        );
        assert!(tmp.with_file_name("waydroid").is_file());
        let mut manager = Profiles::load().unwrap();
        waydroid::set_home(manager.home());
        assert_eq!(waydroid::status(), Ok(false));
        waydroid::launch("org.demo").unwrap();
        assert_eq!(waydroid::status(), Ok(true));
        assert!(waydroid::launch("org.fail").is_err());
        assert!(waydroid::control("remove:org.fail").is_err());
        waydroid::set_multi(true).unwrap();
        assert_eq!(waydroid::multi(), Some(true));
        waydroid::set_multi(false).unwrap();
        assert_eq!(waydroid::multi(), Some(false));
        let dir = std::path::PathBuf::from(format!("{}.dir", std::env::var("STATE").unwrap()));
        assert_eq!(
            waydroid::install(&dir.join("test file.apk")),
            Ok("Instalirano")
        );
        assert!(
            waydroid::install(&dir.join("bad.apk"))
                .unwrap_err()
                .contains("INSTALL_FAILED")
        );
        assert!(waydroid::install(&dir.join("missing.apk")).is_err());
        assert!(check_offline().is_err());
        let first = manager.home();
        manager.action("new:Drugi").unwrap();
        manager.action("switch:1").unwrap();
        assert_ne!(manager.home(), first);
        assert_eq!(Profiles::load().unwrap().home(), manager.home());
        assert!(manager.action("switch:99").is_err());
        assert_eq!(waydroid::status(), Ok(true));
        waydroid::set_home(first.clone());
        assert!(waydroid::status().is_err());
        assert!(waydroid::stop().is_err());
        waydroid::set_home(manager.home());
        manager.action("switch:0").unwrap();
        assert_eq!(manager.home(), first);
        assert_eq!(waydroid::status(), Ok(true));
        compositor::configure(2);
        compositor::launch().unwrap();
        let marker = format!("{}.weston", std::env::var("STATE").unwrap());
        for _ in 0..100 {
            if std::path::Path::new(&marker).exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        waydroid::stop().unwrap();
        assert_eq!(waydroid::status(), Ok(false));
    }
    #[test]
    fn names_and_archives() {
        use std::os::unix::fs::PermissionsExt;
        let dir = env::temp_dir().join(format!("dd-profile-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let mut manager = Profiles::open(dir.clone()).unwrap();
        assert!(manager.action("new:  ").is_err());
        manager.action("new:Test").unwrap();
        assert!(manager.action("new:test").is_err());
        manager.catalog.active = 1;
        let before = manager.home();
        manager.action("rename:Drugi").unwrap();
        assert_eq!(
            fs::metadata(dir.join("droiddeck/profiles.json"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        let saved = Profiles::open(dir.clone()).unwrap();
        assert_eq!(saved.home(), before);
        assert_eq!(saved.catalog.names[1], "Drugi");
        let data = before.join("waydroid/data");
        fs::create_dir_all(&data).unwrap();
        fs::write(data.join("demo"), "probni sadržaj").unwrap();
        assert!(backup(&data, &data, 1, false).is_err());
        let file = backup(&data, &dir, 1, false).unwrap();
        assert_eq!(
            fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let out = Command::new("tar")
            .arg("-xOf")
            .arg(file)
            .arg("data/demo")
            .output()
            .unwrap();
        assert_eq!(out.stdout, "probni sadržaj".as_bytes());
        fs::remove_dir_all(dir).unwrap();
    }
}
