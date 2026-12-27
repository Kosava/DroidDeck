#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
if [ "$#" -eq 0 ]; then
    exec cargo test --locked --bin droiddeck profiles::tests::session_flow
fi
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cat > "$tmp/waydroid" <<'SCRIPT'
#!/bin/sh
case "$*" in
  status) echo "Session: $(cat "$STATE")" ;;
  "session start") echo "$XDG_DATA_HOME" > "$STATE.home"; echo RUNNING > "$STATE" ;;
  "prop get persist.waydroid.multi_windows") cat "$STATE.multi" ;;
  "prop set persist.waydroid.multi_windows true") echo true > "$STATE.multi" ;;
  "prop set persist.waydroid.multi_windows false") echo false > "$STATE.multi" ;;
  "prop get sys.boot_completed") echo 1 ;;
  "app launch org.fail") echo "Failed to access IPlatform service" >&2 ;;
  "app remove org.fail") echo "Failed to uninstall package: org.fail" >&2 ;;
  "app launch org.demo") grep -q RUNNING "$STATE" && echo launched > "$STATE.result" ;;
  "app install $STATE.dir/test file.apk") echo Success ;;
  "app install $STATE.dir/bad.apk") echo "Failure [INSTALL_FAILED_INVALID_APK]" ;;
  "session stop") echo STOPPED > "$STATE" ;;
  *) exit 1 ;;
esac
SCRIPT
cat > "$tmp/weston" <<'SCRIPT'
#!/bin/sh
trap 'echo stopped > "$STATE.stopped"; exit 0' TERM
echo "$*" > "$STATE.weston"
while :; do sleep 0.05; done
SCRIPT
chmod +x "$tmp/waydroid" "$tmp/weston"
ln -s /usr/bin/true "$tmp/systemctl"
ln -s /usr/bin/false "$tmp/pkexec"
echo STOPPED > "$tmp/state"
mkdir "$tmp/state.dir"
touch "$tmp/state.dir/test file.apk" "$tmp/state.dir/bad.apk"
cat > "$tmp/busctl" <<'SCRIPT'
#!/bin/sh
printf '{"type":"a{ss}","data":[{"waydroid_data":"%s/waydroid/data"}]}' "$(cat "$STATE.home")"
SCRIPT
chmod +x "$tmp/busctl"
STATE="$tmp/state" PATH="$tmp:/usr/bin" WAYLAND_DISPLAY=test XDG_DATA_HOME="$tmp/main" DD_ISOLATED_TEST=1 "$1" --exact profiles::tests::session_flow
grep -qx launched "$tmp/state.result"
grep -qx -- '--socket=droiddeck --width=1920 --height=1080' "$tmp/state.weston"
grep -qx stopped "$tmp/state.stopped"
echo OK
