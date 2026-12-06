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
    if node.get_role_name() == "entry":
        print("entry", [name for name in dir(node) if "text" in name.lower() or "edit" in name.lower()])
        for method in ("get_editable_text", "queryEditableText", "get_text", "queryText"):
            try:
                value = getattr(node, method)()
                print(method, type(value), dir(value)[:30])
            except Exception as exc:
                print(method, type(exc).__name__, str(exc))
        break
