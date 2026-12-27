use std::{
    env,
    os::unix::net::UnixStream,
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, String>;

fn nested() -> bool {
    env::var_os("WAYLAND_DISPLAY").is_none()
        && env::var("XDG_SESSION_TYPE").as_deref() != Ok("wayland")
}
thread_local! {static HOME:std::cell::RefCell<Option<PathBuf>>=const{std::cell::RefCell::new(None)};}
pub fn set_home(path: PathBuf) {
    HOME.set(Some(path));
}
fn display(cmd: &mut Command) {
    HOME.with_borrow(|home| {
        if let Some(path) = home {
            cmd.env("XDG_DATA_HOME", path);
        }
    });
    if nested() {
        cmd.env("WAYLAND_DISPLAY", "droiddeck");
    }
}

pub(crate) fn run(args: &[&str], seconds: u32) -> Result<String> {
    let mut cmd = Command::new("timeout");
    cmd.args(["-k", "2", &seconds.to_string()]).args(args);
    if args[0] == "waydroid" {
        display(&mut cmd)
    }
    let out = cmd.output().map_err(|e| e.to_string())?;
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    if out.status.success() && args.starts_with(&["waydroid", "app"]) {
        check_app_output(&text)?;
    }
    if out.status.success() {
        Ok(text)
    } else {
        Err(match out.status.code() {
            Some(124) => "Isteklo je vreme za komandu.".into(),
            Some(127) => format!("Nedostaje komanda {}.", args[0]),
            _ => text
                .lines()
                .rev()
                .find(|s| !s.is_empty())
                .unwrap_or("Komanda nije uspela.")
                .into(),
        })
    }
}

// Waydroid 1.6 can log a failed operation but exit successfully.
fn check_app_output(text: &str) -> Result<()> {
    for line in text.lines() {
        let lower = line.to_ascii_lowercase();
        if [
            "failed to access iplatform service",
            "failed to uninstall package",
            "waydroid session is stopped",
            "waydroid is not initialized",
        ]
        .iter()
        .any(|msg| lower.contains(msg))
        {
            return Err(line.trim().to_owned());
        }
    }
    Ok(())
}
pub const NOT_INITIALIZED: &str = "Waydroid nije podešen.";
fn parse_status(text: &str) -> Result<bool> {
    if text.to_lowercase().contains("not initialized") {
        return Err(NOT_INITIALIZED.into());
    }
    for line in text.lines() {
        if let Some((key, value)) = line.split_once(':')
            && key.trim().eq_ignore_ascii_case("session")
        {
            return match value.trim() {
                "RUNNING" => Ok(true),
                "STOPPED" => Ok(false),
                _ => Err("Nepoznato stanje sesije.".into()),
            };
        }
    }
    Err("Nije moguće očitati stanje Androida.".into())
}
pub fn status() -> Result<bool> {
    let running = parse_status(&run(&["waydroid", "status"], 5)?)?;
    if running {
        HOME.with_borrow(|home| home.as_deref().map_or(Ok(()), crate::profiles::verify))?;
    }
    Ok(running)
}

fn spawn(program: &str, args: &[&str]) -> Result<()> {
    let mut cmd = Command::new(program);
    if program == "waydroid" {
        display(&mut cmd)
    }
    let mut child = cmd
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .spawn()
        .map_err(|e| format!("{program} — {e}"))?;
    thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

fn wait_for(seconds: u64, mut check: impl FnMut() -> bool) -> Result<()> {
    let start = Instant::now();
    while !check() {
        if start.elapsed() >= Duration::from_secs(seconds) {
            return Err("Isteklo je vreme čekanja na promenu stanja.".into());
        }
        thread::sleep(Duration::from_millis(600));
    }
    Ok(())
}

pub fn start() -> Result<()> {
    if !status()? {
        if run(
            &["systemctl", "is-active", "--quiet", "waydroid-container"],
            5,
        )
        .is_err()
        {
            run(
                &[
                    "pkexec",
                    "/usr/bin/systemctl",
                    "start",
                    "waydroid-container",
                ],
                60,
            )?;
        }
        if nested() {
            let socket =
                PathBuf::from(env::var_os("XDG_RUNTIME_DIR").ok_or("Nedostaje XDG_RUNTIME_DIR.")?)
                    .join("droiddeck");
            let ready = || UnixStream::connect(&socket).is_ok();
            if !ready() {
                crate::compositor::launch()?;
                if let Err(e) = wait_for(10, ready) {
                    crate::compositor::stop();
                    return Err(format!("Weston — {e}"));
                }
            }
        }
        if let Err(e) = spawn("waydroid", &["session", "start"])
            .and_then(|_| wait_for(30, || status() == Ok(true)))
        {
            if status() == Ok(false) {
                crate::compositor::stop();
            }
            return Err(e);
        }
    }
    wait_for(90, || {
        run(&["waydroid", "prop", "get", "sys.boot_completed"], 4)
            .is_ok_and(|s| s.lines().any(|l| l.trim() == "1"))
    })
}

pub fn stop() -> Result<()> {
    status()?;
    run(&["waydroid", "session", "stop"], 30)?;
    wait_for(15, || status() == Ok(false))?;
    crate::compositor::stop();
    Ok(())
}
pub fn launch(package: &str) -> Result<()> {
    if !crate::apps::valid(package) {
        return Err("Neispravan naziv paketa.".into());
    }
    start()?;
    run(&["waydroid", "app", "launch", package], 30).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn states() {
        assert_eq!(
            parse_status("Session:\tRUNNING\nContainer: RUNNING"),
            Ok(true)
        );
        assert_eq!(parse_status("Session: STOPPED"), Ok(false));
    }
    #[test]
    fn unknown() {
        for s in ["", "not initialized", "Session: ???", "Container: RUNNING"] {
            assert!(parse_status(s).is_err())
        }
    }
}

pub fn full_ui() -> Result<()> {
    start()?;
    spawn("waydroid", &["show-full-ui"])
}

fn install_result(output: &str) -> Result<&'static str> {
    if let Some(line) = output.lines().find(|line| {
        let lower = line.to_ascii_lowercase();
        ["failure", "failed", "error", "invalid apk", "denied"]
            .iter()
            .any(|s| lower.contains(s))
    }) {
        return Err(line.trim().to_string());
    }
    Ok(if output.lines().any(|l| l.trim() == "Success") {
        "Instalirano"
    } else {
        "Bez potvrde — proveri u Androidu"
    })
}

pub fn install(path: &std::path::Path) -> Result<&'static str> {
    if !path.is_absolute()
        || !path.is_file()
        || !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("apk"))
    {
        return Err("Izaberi postojeći APK fajl.".into());
    }
    let name = path.to_str().ok_or("Putanja nije UTF-8.")?;
    if !status()? {
        return Err("Android je ugašen.".into());
    }
    install_result(&run(&["waydroid", "app", "install", name], 180)?)
}

#[test]
fn installation_confirmation() {
    assert_eq!(install_result("Success\n"), Ok("Instalirano"));
    assert!(install_result("Success\nFailure [INSTALL_FAILED_INVALID_APK]").is_err());
    assert!(install_result("").unwrap().contains("Bez potvrde"));
}

pub fn control(action: &str) -> Result<()> {
    if !status()? {
        return Err("Android je ugašen.".into());
    }
    let key = match action {
        "back" => "4",
        "home" => "3",
        "recent" => "187",
        _ => {
            let (op, pkg) = action.split_once(':').ok_or("Nepoznata akcija")?;
            if !crate::apps::valid(pkg) {
                return Err("Neispravan paket".into());
            }
            return match op {
                "force" => run(
                    &[
                        "pkexec",
                        "/usr/bin/waydroid",
                        "shell",
                        "--",
                        "am",
                        "force-stop",
                        pkg,
                    ],
                    30,
                )
                .map(drop),
                "remove" => run(&["waydroid", "app", "remove", pkg], 90).map(drop),
                _ => Err("Nepoznata akcija".into()),
            };
        }
    };
    run(
        &[
            "pkexec",
            "/usr/bin/waydroid",
            "shell",
            "--",
            "input",
            "keyevent",
            key,
        ],
        30,
    )
    .map(drop)
}

const MULTI: &str = "persist.waydroid.multi_windows";
pub fn multi() -> Option<bool> {
    run(&["waydroid", "prop", "get", MULTI], 5)
        .ok()?
        .lines()
        .map(str::trim)
        .rev()
        .find(|l| !l.is_empty())?
        .parse()
        .ok()
}
pub fn set_multi(on: bool) -> Result<()> {
    if !status()? {
        return Err("Android je ugašen.".into());
    }
    run(
        &[
            "waydroid",
            "prop",
            "set",
            MULTI,
            if on { "true" } else { "false" },
        ],
        15,
    )?;
    if multi() == Some(on) {
        Ok(())
    } else {
        Err("Waydroid nije potvrdio promenu režima prozora.".into())
    }
}

#[test]
fn cli_errors_with_zero_status() {
    assert_eq!(
        parse_status(r#"Waydroid is not initialized, run "waydroid init""#),
        Err(NOT_INITIALIZED.into())
    );
    for line in [
        "[11:00] Failed to access IPlatform service",
        "WayDroid session is stopped",
        "Failed to uninstall package: org.example",
    ] {
        assert!(check_app_output(line).is_err());
    }
    assert!(check_app_output("Failed to unfreeze container. Trying to launch anyways...").is_ok());
}
