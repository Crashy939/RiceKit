#!/usr/bin/env python3
"""Click one named AT-SPI button in the named RiceKit test application."""
import sys

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

application_name, button_name = sys.argv[1:3]
desktop = Atspi.get_desktop(0)
application = next(
    desktop.get_child_at_index(index)
    for index in range(desktop.get_child_count())
    if desktop.get_child_at_index(index).get_name() == application_name
)


def walk(node, found):
    found.append(node)
    for index in range(node.get_child_count()):
        child = node.get_child_at_index(index)
        if child is not None:
            walk(child, found)


nodes = []
walk(application, nodes)
matches = [
    node
    for node in nodes
    if node.get_role_name() == "button" and node.get_name() == button_name
]
if len(matches) != 1:
    raise SystemExit(f"expected one {button_name!r}, found {len(matches)}")
matches[0].do_action(0)
print(f"clicked {button_name}")
