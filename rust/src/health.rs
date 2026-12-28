use std::{
    fs,
    path::Path,
    time::{Duration, SystemTime},
};

pub fn warning(home: &Path) -> &'static str {
    let tasks = fs::read_to_string("/sys/fs/cgroup/lxc.payload.waydroid/pids.current")
        .ok()
        .and_then(|s| s.trim().parse::<usize>().ok());
    if tasks.is_some_and(|n| n >= 6000) {
        return "Waydroid ima najmanje 6000 procesa i niti. Sačuvaj rad i ugasi Android da oslobodiš memoriju.";
    }
    let now = SystemTime::now();
    let Ok(files) = fs::read_dir(home.join("waydroid/data/system/dropbox")) else {
        return "";
    };
    let restarts = files.flatten().filter_map(|entry| {
        let name = entry.file_name();
        let name = name.to_str()?;
        let millis = name
            .strip_prefix("SYSTEM_RESTART@")?
            .split('.')
            .next()?
            .parse()
            .ok()?;
        Some(millis)
    });
    if repeated(restarts, now) {
        "Android se više puta ponovo pokrenuo. Memorija se može popuniti. Sačuvaj rad i ugasi Android."
    } else {
        ""
    }
}

fn repeated(times: impl Iterator<Item = u64>, now: SystemTime) -> bool {
    times
        .filter(|&t| {
            SystemTime::UNIX_EPOCH
                .checked_add(Duration::from_millis(t))
                .and_then(|stamp| now.duration_since(stamp).ok())
                .is_some_and(|age| age <= Duration::from_secs(180))
        })
        .take(3)
        .count()
        == 3
}

#[test]
fn restart_window() {
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(200);
    assert!(repeated([20000, 100000, 199999].into_iter(), now));
    assert!(!repeated([19999, 100000, 199999, 200001].into_iter(), now));
}
