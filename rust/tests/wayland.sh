#!/bin/sh
# Run on a private headless compositor, without starting Android.
set -eu
app=${1:-target/debug/droiddeck}
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export XDG_RUNTIME_DIR="$tmp" XDG_CONFIG_HOME="$tmp/config" XDG_STATE_HOME="$tmp/state" XDG_CACHE_HOME="$tmp/cache" XDG_SESSION_TYPE=wayland
mkdir "$tmp/config"
export WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_HEADLESS_OUTPUTS=1
unset DISPLAY WAYLAND_DISPLAY
export DD_TEST_APP="$app"
cat > "$tmp/check" <<'CHECK'
#!/bin/sh
set -eu
python3 - <<'PYTEST'
import os, subprocess, time, signal
from pathlib import Path

app=os.environ["DD_TEST_APP"]
lock=Path(os.environ["XDG_RUNTIME_DIR"])/"droiddeck-rust/instance.lock"
processes=[]
def launch():
    proc=subprocess.Popen([app])
    processes.append(proc)
    return proc

def verify():
    alive=[p for p in processes if p.poll() is None]
    assert len(alive)==1, [(p.pid,p.poll()) for p in processes]
    assert all(p.returncode==0 for p in processes if p not in alive)
    return alive[0]

try:
    for _ in range(12):
        launch()
    time.sleep(3)
    first=verify()
    print("12 concurrent starts: 1 active, 11 clean exits, PID",first.pid)
    assert lock.stat().st_size==0
    # Pause event handling to observe the notification before it is consumed.
    first.send_signal(signal.SIGSTOP)
    try:
        for _ in range(3):
            assert launch().wait(timeout=3)==0
        assert lock.stat().st_size==1
    finally:
        first.send_signal(signal.SIGCONT)
    time.sleep(1)
    assert verify() is first and lock.stat().st_size==0
    print("3 sequential starts: original PID retained, notification consumed")
    first.terminate()
    first.wait(timeout=3)
    processes.clear()
    restarted=launch()
    time.sleep(2)
    assert verify() is restarted
    print("Restart after termination OK, PID",restarted.pid)
finally:
    for p in processes:
        if p.poll() is None:
            p.kill()
        p.wait()
PYTEST
touch "$XDG_RUNTIME_DIR/passed"
CHECK
chmod +x "$tmp/check"
# Disable activation of unrelated desktop services in this temporary session.
sed "/<standard_session_servicedirs/d" /usr/share/dbus-1/session.conf > "$tmp/bus.conf"
timeout 15 dbus-run-session --config-file="$tmp/bus.conf" -- labwc -C "$tmp/config" -S "$tmp/check"
test -e "$tmp/passed"
echo "Wayland OK"
