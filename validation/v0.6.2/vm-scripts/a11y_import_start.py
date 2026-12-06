#!/usr/bin/env python3
"""Activate RiceKit's production local-import path entry for one GUI PID."""
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

pid = int(sys.argv[1])
path = sys.argv[2]
focus_only = len(sys.argv) > 3 and sys.argv[3] == "focus"
deadline = time.monotonic() + 45

def walk(node):
    yield node
    for index in range(node.get_child_count()):
        child = node.get_child_at_index(index)
        if child is not None:
            yield from walk(child)

def app_for_pid():
    desktop = Atspi.get_desktop(0)
    for index in range(desktop.get_child_count()):
        app = desktop.get_child_at_index(index)
        if app is not None and app.get_process_id() == pid and app.get_name().lower() == "ricekit":
            return app
    return None

def named(app, name):
    return next((node for node in walk(app) if node.get_name() == name), None)

def import_entry(app):
    # GTK exposes the path entry with an empty accessible name.  Bind it to
    # the production Import-from-path button by their shared row instead of
    # guessing an entry index or relying on the native chooser.
    entries = []
    for node in walk(app):
        if node.get_role_name() not in {"entry", "text"}:
            continue
        if node.get_role_name() == "text" and node.get_name() == "Rice directory path":
            return node
        entries.append(node)
        parent = node.get_parent()
        for _ in range(3):
            if parent is None:
                break
            if any(child.get_name() == "Import from path" for child in walk(parent)):
                return node
            parent = parent.get_parent()
    # Export destination entries are created per library card; the dedicated
    # import path entry is the final entry in the Library page.
    return entries[-1] if entries else None

while time.monotonic() < deadline:
    app = app_for_pid()
    if app is None:
        time.sleep(0.25)
        continue
    entry = import_entry(app)
    button = named(app, "Import from path")
    if entry is None or button is None:
        time.sleep(0.25)
        continue
    if focus_only:
        entry.grab_focus()
        print(f"FOCUSED_IMPORT_ENTRY pid={pid}", flush=True)
        raise SystemExit(0)
    try:
        entry.grab_focus()
    except Exception:
        pass
    entry.get_editable_text().set_text_contents(path)
    if button.get_n_actions() < 1:
        raise SystemExit("Import from path has no accessible action")
    button.do_action(0)
    print(f"IMPORT_STARTED pid={pid} path={path}", flush=True)
    raise SystemExit(0)

raise SystemExit("local import controls not found")
