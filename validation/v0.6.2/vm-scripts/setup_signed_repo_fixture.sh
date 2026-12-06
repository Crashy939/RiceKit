#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Create a disposable, signed repository fixture inside the validation VM.
# The private key and all generated packages remain below /tmp and are never
# copied into the repository or a distributed package.
set -euo pipefail

BASE=${RICEKIT_GATEA_FIXTURE_DIR:-/tmp/ricekit-gatea-fixture}
BIN=${RICEKIT_FIXTURE_RICECTL:-/tmp/ricectl}
PORT=${RICEKIT_GATEA_FIXTURE_PORT:-8765}
REPO_ID=${RICEKIT_GATEA_REPOSITORY:-gatea-fixture}

if [[ "$(id -u)" -ne 0 ]]; then
    echo "setup_signed_repo_fixture.sh must run as root in the disposable VM" >&2
    exit 2
fi
if [[ ! -x "$BIN" ]]; then
    echo "missing ricectl fixture binary: $BIN" >&2
    exit 2
fi

if [[ -d "$BASE" ]]; then
    find "$BASE" -mindepth 1 -maxdepth 1 -exec rm -rf -- {} +
else
    mkdir -p "$BASE"
fi
mkdir -p "$BASE"/private "$BASE"/repo/packages \
    "$BASE"/rices/gatea-theme-1.0.0/dotfiles/hypr \
    "$BASE"/rices/gatea-theme-1.0.0/dotfiles/waybar \
    "$BASE"/rices/gatea-theme-2.0.0/dotfiles/hypr \
    "$BASE"/rices/gatea-theme-2.0.0/dotfiles/waybar
chmod 700 "$BASE/private"
chown -R tester:tester "$BASE/rices" "$BASE/repo"

write_manifest() {
    local root=$1 version=$2
    cat > "$root/rice.toml" <<EOF
schema_version = 1

[rice]
id = "gatea-theme"
name = "Gate A Theme"
version = "$version"
author = "RiceKit Gate A Fixture"
description = "Ephemeral signed repository fixture for Gate A concurrency validation"
license = "GPL-3.0-or-later"
tags = ["gate-a", "test-only"]

[compatibility]
distributions = ["arch"]
compositors = ["hyprland"]

[dependencies]
required = []
optional = []

[components]
compositor = "hyprland"
bar = "waybar"

[[dotfiles]]
source = "dotfiles/hypr/hyprland.conf"
target = "hypr/hyprland.conf"

[[dotfiles]]
source = "dotfiles/waybar/config"
target = "waybar/config"
EOF
    printf '# Gate A fixture %s\n' "$version" > "$root/dotfiles/hypr/hyprland.conf"
    printf '{"layer":"top","modules-left":["clock"]}\n' > "$root/dotfiles/waybar/config"
}

write_manifest "$BASE/rices/gatea-theme-1.0.0" 1.0.0
write_manifest "$BASE/rices/gatea-theme-2.0.0" 2.0.0

runuser -u tester -- "$BIN" pack \
    "$BASE/rices/gatea-theme-1.0.0" \
    "$BASE/repo/packages/gatea-theme-1.0.0.tar.zst"
runuser -u tester -- "$BIN" pack \
    "$BASE/rices/gatea-theme-2.0.0" \
    "$BASE/repo/packages/gatea-theme-2.0.0.tar.zst"
runuser -u tester -- "$BIN" repo build \
    "$BASE/repo/packages" "$BASE/repo"
sed -i "s/id = \"local\"/id = \"$REPO_ID\"/" "$BASE/repo/index.toml"

openssl genpkey -algorithm ED25519 -out "$BASE/private/signing-key.pem" >/dev/null 2>&1
chmod 600 "$BASE/private/signing-key.pem"
openssl pkey -in "$BASE/private/signing-key.pem" -pubout -outform DER \
    -out "$BASE/private/public.der" >/dev/null 2>&1
tail -c 32 "$BASE/private/public.der" | od -An -tx1 -v | tr -d ' \n' \
    > "$BASE/public-key.hex"
openssl pkeyutl -sign -inkey "$BASE/private/signing-key.pem" -rawin \
    -in "$BASE/repo/index.toml" -out "$BASE/private/signature.bin" >/dev/null 2>&1
od -An -tx1 -v "$BASE/private/signature.bin" | tr -d ' \n' \
    > "$BASE/repo/index.toml.sig"
chmod 644 "$BASE/public-key.hex" "$BASE/repo/index.toml" "$BASE/repo/index.toml.sig"

if [[ -f "$BASE/server.pid" ]]; then
    old_pid=$(cat "$BASE/server.pid")
    kill "$old_pid" 2>/dev/null || true
fi
python3 -m http.server "$PORT" --bind 127.0.0.1 --directory "$BASE/repo" \
    > "$BASE/server.log" 2>&1 &
server_pid=$!
printf '%s\n' "$server_pid" > "$BASE/server.pid"
sleep 1
if ! kill -0 "$server_pid" 2>/dev/null; then
    cat "$BASE/server.log" >&2
    exit 1
fi

cat > "$BASE/fixture.env" <<EOF
RICEKIT_GATEA_FIXTURE_DIR=$BASE
RICEKIT_GATEA_REPOSITORY=$REPO_ID
RICEKIT_GATEA_URL=http://127.0.0.1:$PORT/index.toml
RICEKIT_GATEA_PUBLIC_KEY=$BASE/public-key.hex
RICEKIT_GATEA_PRIVATE_KEY=$BASE/private/signing-key.pem
RICEKIT_GATEA_SERVER_PID=$server_pid
EOF
chmod 600 "$BASE/fixture.env"
printf 'fixture_dir=%s\nrepository=%s\nurl=http://127.0.0.1:%s/index.toml\n' \
    "$BASE" "$REPO_ID" "$PORT"
printf 'public_key='; cat "$BASE/public-key.hex"; printf '\n'
printf 'server_pid=%s\n' "$server_pid"
