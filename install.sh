#!/bin/sh
set -eu
cd "$(dirname "$0")"
bin="$HOME/.local/bin/droiddeck"
apps="$HOME/.local/share/applications"
icon="$HOME/.local/share/icons/hicolor/scalable/apps/droiddeck.svg"
case "${1:-}" in
    --ukloni)
        rm -f "$apps/droiddeck.desktop" "$icon" "$HOME/.local/share/icons/hicolor/256x256/apps/droiddeck.png" "$bin"
        ;;
    "")
        cargo build --manifest-path rust/Cargo.toml --locked --release --target-dir rust/target
        install -Dm755 rust/target/release/droiddeck "$bin"
        install -Dm644 rust/packaging/droiddeck.svg "$icon"
        mkdir -p "$apps"
        escaped=$(printf '%s' "$bin" | sed -e 's/[\\"`$]/\\\\&/g' -e 's/%/%%/g')
        tmp=$(mktemp "$apps/.droiddeck.XXXXXX")
        while IFS= read -r line; do
            case "$line" in
                Exec=*) printf 'Exec="%s"\n' "$escaped" ;;
                *) printf '%s\n' "$line" ;;
            esac
        done < rust/packaging/droiddeck.desktop > "$tmp"
        chmod 644 "$tmp"
        mv -f "$tmp" "$apps/droiddeck.desktop"
        ;;
    *) echo "sh install.sh [--ukloni]" >&2; exit 2 ;;
esac
update-desktop-database "$apps" 2>/dev/null || true
