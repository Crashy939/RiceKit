#!/usr/bin/env python3
import sys
import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

app_name = sys.argv[1]
desktop = Atspi.get_desktop(0)
app = next(
    desktop.get_child_at_index(i)
    for i in range(desktop.get_child_count())
    if desktop.get_child_at_index(i).get_name().lower() == app_name.lower()
)


def walk(node):
    yield node
    for i in range(node.get_child_count()):
        child = node.get_child_at_index(i)
        if child is not None:
            yield from walk(child)


for node in walk(app):
    role = node.get_role_name()
    if role not in {"entry", "text", "password text", "combo box", "button"}:
        continue
    name = node.get_name() or ""
    try:
        text = node.get_text(0, -1)
    except Exception:
        text = "<no-text>"
    print(role, repr(name), repr(text), "actions", node.get_n_actions())
