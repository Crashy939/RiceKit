#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Rejects release binaries that contain integration-test fault injection code.
# Ordinary release builds compile the fault module to a no-op, so neither the
# environment variable name nor the injected-error text may appear in the
# binary. This guard is intentionally independent of Cargo features: it checks
# the artefact that will actually be packaged.
set -euo pipefail

if [ "$#" -lt 1 ]; then
    echo "usage: $0 <binary> [binary...]" >&2
    exit 2
fi

status=0
scratch="$(mktemp)"
trap 'rm -f "$scratch"' EXIT
for binary in "$@"; do
    if [ ! -f "$binary" ]; then
        echo "error: $binary does not exist" >&2
        status=1
        continue
    fi
    if ! command -v strings >/dev/null 2>&1; then
        echo "error: strings is required to inspect $binary" >&2
        exit 2
    fi
    strings "$binary" > "$scratch"
    if grep -qE 'RICEKIT_TEST_FAULT|injected fault at' "$scratch"; then
        echo "error: $binary contains integration-test fault hooks" >&2
        echo "       build packaging artefacts from an ordinary release build" >&2
        status=1
        continue
    fi
    echo "ok: $binary is a release build without fault hooks"
done

exit "$status"
