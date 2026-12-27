use crate::waydroid;
use std::{
    fs,
    io::{self, BufReader, Read},
    path::Path,
    process::Command,
    sync::mpsc::Sender,
};

const CFG: &str = "/var/lib/waydroid/waydroid.cfg";
const ID_QUERY: &str = r#"ANDROID_RUNTIME_ROOT=/apex/com.android.runtime ANDROID_DATA=/data ANDROID_TZDATA_ROOT=/apex/com.android.tzdata ANDROID_I18N_ROOT=/apex/com.android.i18n sqlite3 /data/data/com.google.android.gsf/databases/gservices.db "select value from main where name = 'android_id';""#;

pub enum Event {
    Report(String),
    Progress(String, f32),
    Id(String),
}
fn read(path: &str) -> String {
    fs::read_to_string(path).unwrap_or_default()
}
fn report() -> String {
    let kernel = read("/proc/sys/kernel/osrelease");
    let binder = if read("/proc/filesystems").contains("binder")
        || Path::new("/dev/binder").exists()
        || Path::new("/dev/binderfs").exists()
    {
        "aktivan"
    } else if Path::new(&format!(
        "/lib/modules/{}/kernel/drivers/android",
        kernel.trim()
    ))
    .is_dir()
    {
        "proveri modul binder_linux"
    } else {
        "nije detektovan"
    };
    let cfg = read(CFG);
    let image = if cfg.is_empty() {
        "nema čitljive konfiguracije"
    } else if cfg.to_uppercase().contains("GAPPS") {
        "GAPPS"
    } else {
        "bez oznake GAPPS"
    };
    let arm = if cfg.contains("arm64-v8a")
        || read("/var/lib/waydroid/waydroid_base.prop").contains("arm64-v8a")
    {
        "detektovan"
    } else {
        "nije detektovan"
    };
    let service = |flag| waydroid::run(&["systemctl", flag, "waydroid-container"], 5).is_ok();
    let enabled = if service("is-enabled") {
        "automatski start"
    } else {
        "automatski start nije potvrđen"
    };
    let active = if service("is-active") {
        "aktivan"
    } else {
        "aktivnost nije potvrđena"
    };
    let wd = if Path::new("/usr/bin/waydroid").is_file() {
        "Waydroid"
    } else {
        "Nedostaje /usr/bin/waydroid"
    };
    format!(
        "Linux {} · Binder {binder}\n{wd} · {image}\nServis — {active}, {enabled}\nARM64 — {arm}",
        kernel.trim()
    )
}

fn android_id(text: &str) -> Option<&str> {
    text.lines()
        .map(str::trim)
        .find(|s| (10..=20).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit()))
}
fn fraction(line: &str) -> Option<f32> {
    let text = line.to_ascii_lowercase().replace(' ', "");
    let (left, right) = text.split_once("mb/")?;
    let done: f32 = left
        .rsplit(|c: char| !c.is_ascii_digit() && c != '.')
        .next()?
        .parse()
        .ok()?;
    let total: f32 = right.split_once("mb")?.0.parse().ok()?;
    (total > 0. && done <= total).then_some(done / total)
}

fn stream(mut cmd: Command, tx: &Sender<Event>) -> io::Result<()> {
    let (reader, writer) = io::pipe()?;
    let mut child = cmd.stdout(writer.try_clone()?).stderr(writer).spawn()?;
    drop(cmd);
    let mut line = Vec::new();
    let mut last = String::new();
    for b in BufReader::new(reader)
        .bytes()
        .chain(std::iter::once(Ok(b'\n')))
    {
        let b = b?;
        if b != b'\r' && b != b'\n' {
            if line.len() < 4096 {
                line.push(b)
            }
            continue;
        }
        let msg = String::from_utf8_lossy(&line).trim().to_string();
        line.clear();
        if !msg.is_empty() {
            let value = fraction(&msg).unwrap_or(-1.);
            last = msg;
            let _ = tx.send(Event::Progress(last.clone(), value));
        }
    }
    let status = child.wait()?;
    if !status.success() {
        return Err(io::Error::other(format!("{status} — {last}")));
    }
    Ok(())
}

fn execute(job: &str, tx: &Sender<Event>) -> Result<String, String> {
    match job {
        "check" => return Ok("Provera završena.".into()),
        "google" => {
            waydroid::run(
                &["xdg-open", "https://www.google.com/android/uncertified"],
                15,
            )?;
            return Ok("Na Google stranici unesi prikazani ID i potvrdi registraciju.".into());
        }
        "id" => {
            if !waydroid::status()? {
                return Err("Prvo pokreni Android i otvori Play Store.".into());
            }
            let output = waydroid::run(
                &[
                    "pkexec",
                    "/usr/bin/waydroid",
                    "shell",
                    "--",
                    "sh",
                    "-c",
                    ID_QUERY,
                ],
                60,
            )?;
            let id =
                android_id(&output).ok_or("Otvori Play Store, sačekaj minut i pokušaj ponovo.")?;
            let _ = tx.send(Event::Id(id.into()));
            return Ok("Označi i kopiraj ID, pa otvori Google stranicu.".into());
        }
        "service" => {
            waydroid::run(
                &[
                    "pkexec",
                    "/usr/bin/systemctl",
                    "enable",
                    "--now",
                    "waydroid-container",
                ],
                90,
            )?;
            return Ok("Komanda za uključivanje servisa je završena.".into());
        }
        "init" | "reset" | "libndk" | "libhoudini" => (),
        _ => return Err("Nepoznat korak.".into()),
    }
    let mut cmd = Command::new("pkexec");
    let result = if matches!(job, "init" | "reset") {
        if job == "reset" || Path::new(CFG).try_exists().map_err(|e| e.to_string())? {
            if waydroid::status()? {
                return Err("Prvo ugasi Android.".into());
            }
            if job != "reset" {
                return Err("Android već postoji. Za zamenu koristi ponovnu instalaciju.".into());
            }
        }
        let _ = tx.send(Event::Id(String::new()));
        cmd.args([
            "/usr/bin/env",
            "PYTHONUNBUFFERED=1",
            "/usr/bin/waydroid",
            "init",
            "-s",
            "GAPPS",
        ]);
        if job == "reset" {
            cmd.arg("-f");
        }
        "Inicijalizacija završena. Proveri izveštaj i uključi servis."
    } else {
        if waydroid::status()? {
            return Err("Pre instalacije ARM podrške ugasi Android.".into());
        }
        if !Path::new("/usr/bin/waydroid-extras").is_file() {
            return Err(
                "Potrebno je instalirati paket koji pruža /usr/bin/waydroid-extras.".into(),
            );
        }
        cmd.args(["/usr/bin/waydroid-extras", "install", job]);
        "Komanda za ARM podršku je završena. Pokreni Android."
    };
    stream(cmd, tx).map_err(|e| e.to_string())?;
    Ok(result.into())
}

pub fn run(job: &str, tx: &Sender<Event>) -> Result<(), String> {
    let result = execute(job, tx);
    let _ = tx.send(Event::Report(report()));
    let msg = match &result {
        Ok(s) => s.clone(),
        Err(e) => format!("Greška — {e}"),
    };
    let _ = tx.send(Event::Progress(msg, -1.));
    result.map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_google() {
        assert_eq!(
            android_id("log\n 12345678901234567890 \n"),
            Some("12345678901234567890")
        );
        assert_eq!(
            android_id("123456789\nid 123456789012\n123456789012345678901"),
            None
        );
    }
    #[test]
    fn progress() {
        assert_eq!(
            fraction("[Downloading] 312.45 MB/624.90 MB 123 kbps"),
            Some(0.5)
        );
        assert_eq!(fraction("0MB/0MB"), None);
        assert_eq!(fraction("Extracting"), None);
    }
    #[test]
    fn simulated_install() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut command = Command::new("sh");
        command.args([
            "-c",
            "printf '10MB/20MB\\rDone\\n'; printf 'failed' >&2; exit 1",
        ]);
        assert!(
            stream(command, &tx)
                .unwrap_err()
                .to_string()
                .contains("failed")
        );
        assert!(matches!(rx.recv().unwrap(), Event::Progress(_, 0.5)));
        assert!(matches!(rx.recv().unwrap(),Event::Progress(s,_) if s=="Done"));
        assert!(execute("unknown", &tx).is_err());
    }
}
