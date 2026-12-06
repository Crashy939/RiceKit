#!/usr/bin/env python3
import sys

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi


target = sys.argv[1]
desktop = Atspi.get_desktop(0)
app = next(
    desktop.get_child_at_index(i)
    for i in range(desktop.get_child_count())
    if (desktop.get_child_at_index(i).get_name() or "").lower() == "ricekit"
)


def find(node):
    if node.get_role_name() == "button" and node.get_name() == target:
        return node
    for index in range(node.get_child_count()):
        child = node.get_child_at_index(index)
        if child is not None:
            found = find(child)
            if found is not None:
                return found
    return None


button = find(app)
if button is None:
    raise SystemExit(f"control {target!r} not found")
rect = button.get_component().get_extents(Atspi.CoordType.SCREEN)
print(f"EXTENTS {rect.x} {rect.y} {rect.width} {rect.height}")
