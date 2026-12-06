#!/usr/bin/env python3
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi


pid = int(sys.argv[1])
label = sys.argv[2]
deadline = time.monotonic() + 30


def walk(node):
    yield node
    for index in range(node.get_child_count()):
        child = node.get_child_at_index(index)
        if child is not None:
            yield from walk(child)


while time.monotonic() < deadline:
    desktop = Atspi.get_desktop(0)
    for index in range(desktop.get_child_count()):
        app = desktop.get_child_at_index(index)
        if app is None or app.get_name() not in {"ricekit", "ricekit-second"}:
            continue
        if app.get_process_id() != pid:
            continue
        for node in walk(app):
            if node.get_role_name() == "button" and node.get_name() == label:
                node.do_action(0)
                print(f"CLICKED pid={pid} control={label}", flush=True)
                raise SystemExit(0)
    time.sleep(0.25)
raise SystemExit(f"control not found pid={pid} control={label}")
