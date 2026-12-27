use std::{
    cell::{Cell, RefCell},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

thread_local! {
 static CHILD:RefCell<Option<Child>>=const{RefCell::new(None)};
 static SIZE:Cell<usize>=const{Cell::new(0)};
}
pub const SIZES: [(u32, u32); 3] = [(1280, 720), (1600, 900), (1920, 1080)];
pub fn configure(size: usize) {
    SIZE.set(if size < SIZES.len() { size } else { 0 });
}
pub fn launch() -> Result<(), String> {
    if alive() {
        return Ok(());
    }
    let (w, h) = SIZES[SIZE.get()];
    let child = Command::new("weston")
        .args([
            "--socket=droiddeck",
            &format!("--width={w}"),
            &format!("--height={h}"),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .spawn()
        .map_err(|e| format!("Weston — {e}"))?;
    CHILD.set(Some(child));
    Ok(())
}
fn alive() -> bool {
    CHILD.with_borrow_mut(|slot| {
        if let Some(child) = slot {
            if matches!(child.try_wait(), Ok(Some(_))) {
                *slot = None;
            } else {
                return true;
            }
        }
        false
    })
}
pub fn stop() {
    if !alive() {
        return;
    }
    if let Some(mut child) = CHILD.take() {
        let _ = Command::new("/usr/bin/kill")
            .args(["-TERM", &child.id().to_string()])
            .status();
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(3) {
            if matches!(child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(80));
        }
        let _ = child.kill();
        let _ = child.wait();
    }
}
