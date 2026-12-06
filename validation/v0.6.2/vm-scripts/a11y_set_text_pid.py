#!/usr/bin/env python3
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi


pid = int(sys.argv[1])
value = sys.argv[2]
deadline = time.monotonic() + 20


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
        if app is None or app.get_process_id() != pid:
            continue
        for node in walk(app):
            if node.get_role_name() not in {"entry", "text"}:
                continue
            try:
                node.get_editable_text().set_text_contents(value)
                print(f"SET_TEXT pid={pid} role={node.get_role_name()}", flush=True)
                raise SystemExit(0)
            except Exception:
                continue
    time.sleep(0.25)
raise SystemExit(f"editable control not found pid={pid}")
