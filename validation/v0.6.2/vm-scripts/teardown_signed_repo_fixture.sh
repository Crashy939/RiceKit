#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Remove only the exact disposable Gate A fixture and its own HTTP server.
set -euo pipefail

BASE=${RICEKIT_GATEA_FIXTURE_DIR:-/tmp/ricekit-gatea-fixture}
if [[ "$(id -u)" -ne 0 ]]; then
    echo "teardown_signed_repo_fixture.sh must run as root in the disposable VM" >&2
    exit 2
fi

if [[ -f "$BASE/server.pid" ]]; then
    pid=$(cat "$BASE/server.pid")
    command=$(ps -p "$pid" -o args= 2>/dev/null || true)
    if [[ "$command" == *"python3 -m http.server"* && "$command" == *"$BASE/repo"* ]]; then
        kill "$pid" 2>/dev/null || true
    fi
fi

if [[ -d "$BASE" ]]; then
    find "$BASE" -mindepth 1 -maxdepth 1 -exec rm -rf -- {} +
    rmdir "$BASE"
fi
echo "removed=$BASE"
