#!/usr/bin/env python3
"""Set a named GTK text control through AT-SPI EditableText."""
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi


app_name, control_name, value = sys.argv[1:4]


def walk(node):
    yield node
    for index in range(node.get_child_count()):
        child = node.get_child_at_index(index)
        if child is not None:
            yield from walk(child)


def find():
    desktop = Atspi.get_desktop(0)
    for index in range(desktop.get_child_count()):
        app = desktop.get_child_at_index(index)
        if app is not None and app.get_name().lower() == app_name.lower():
            for node in walk(app):
                if node.get_name() == control_name:
                    return node
    return None


deadline = time.time() + 30
node = None
while time.time() < deadline and node is None:
    node = find()
    if node is None:
        time.sleep(0.25)
if node is None:
    raise SystemExit(f"control not found: {control_name}")

editable = node.get_editable_text()
editable.set_text_contents(value)
print(f"SET_TEXT {control_name!r}", flush=True)
