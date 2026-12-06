#!/usr/bin/env python3
"""Click one existing card action in the GUI selected by its process ID."""
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi


target_pid = int(sys.argv[1])
identifier = sys.argv[2]
action = sys.argv[3]
deadline = time.monotonic() + 30


def walk(node):
    yield node
    for index in range(node.get_child_count()):
        child = node.get_child_at_index(index)
        if child is not None:
            yield from walk(child)


def app_for_pid():
    desktop = Atspi.get_desktop(0)
    for index in range(desktop.get_child_count()):
        candidate = desktop.get_child_at_index(index)
        if candidate is not None and candidate.get_name() in {"ricekit", "ricekit-second"}:
            try:
                if candidate.get_process_id() == target_pid:
                    return candidate
            except Exception:
                pass
    return None


while time.monotonic() < deadline:
    app = app_for_pid()
    if app is None:
        time.sleep(0.25)
        continue
    for node in walk(app):
        if node.get_role_name() != "table cell":
            continue
        name = node.get_name() or ""
        if not (name == identifier or name.startswith(identifier + " ") or f" {identifier} " in f" {name} "):
            continue
        for descendant in walk(node):
            if descendant.get_role_name() == "button" and descendant.get_name() == action:
                descendant.do_action(0)
                print(f"CLICKED pid={target_pid} card={identifier} action={action}", flush=True)
                raise SystemExit(0)
        parent = node
        for _ in range(6):
            parent = parent.get_parent()
            if parent is None:
                break
            for child_index in range(parent.get_child_count()):
                child = parent.get_child_at_index(child_index)
                if child is not None and child.get_role_name() == "button" and child.get_name() == action:
                    child.do_action(0)
                    print(f"CLICKED pid={target_pid} card={identifier} action={action}", flush=True)
                    raise SystemExit(0)
    time.sleep(0.25)
raise SystemExit(f"card action not found pid={target_pid} card={identifier} action={action}")
