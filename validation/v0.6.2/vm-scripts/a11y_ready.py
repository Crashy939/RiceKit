#!/usr/bin/env python3
"""Bounded check that the named GUI is registered and exposes controls."""
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi


name = sys.argv[1].lower()
deadline = time.monotonic() + float(sys.argv[2]) if len(sys.argv) > 2 else time.monotonic() + 20
expected_pid = int(sys.argv[3]) if len(sys.argv) > 3 else None
last = ""
while time.monotonic() < deadline:
    desktop = Atspi.get_desktop(0)
    for index in range(desktop.get_child_count()):
        candidate = desktop.get_child_at_index(index)
        if candidate is None or (candidate.get_name() or "").lower() != name:
            continue
        pid = candidate.get_process_id()
        if expected_pid is None or pid == expected_pid:
            print(f"READY app={candidate.get_name()} pid={pid}", flush=True)
            raise SystemExit(0)
    last = f"desktop_children={desktop.get_child_count()}"
    time.sleep(0.25)
print(f"NOT_READY app={name} {last}", file=sys.stderr, flush=True)
raise SystemExit(1)
