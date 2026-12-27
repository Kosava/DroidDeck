use crate::waydroid;
use std::sync::mpsc::Sender;

pub fn choose_and_install(log: &Sender<String>) -> Result<(), String> {
    let Some(files) = rfd::FileDialog::new()
        .set_title("Izaberi APK fajlove")
        .add_filter("Android", &["apk", "APK"])
        .pick_files()
    else {
        return Ok(());
    };
    install(files, log)
}
pub fn install(files: Vec<std::path::PathBuf>, log: &Sender<String>) -> Result<(), String> {
    let total = files.len();
    let _ = log.send(format!("Pripremam Android za instalaciju ({total})…"));
    if let Err(e) = waydroid::start() {
        let _ = log.send(format!("Instalacija prekinuta — {e}"));
        return Err(e);
    }
    for (i, path) in files.iter().enumerate() {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if log
            .send(format!("{}/{total}   Instaliram {name}…", i + 1))
            .is_err()
        {
            break;
        }
        let result = match waydroid::install(path) {
            Ok(msg) => msg.to_owned(),
            Err(e) => {
                crate::diagnostics::record(&format!("APK — {e}"));
                format!("Greška — {e}")
            }
        };
        let _ = log.send(format!("{name} · {result}"));
    }
    Ok(())
}
