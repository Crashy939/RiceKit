#!/usr/bin/env python3
"""List accessible labels and buttons for one named RiceKit application."""
import sys

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

application_name = sys.argv[1]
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
for node in nodes:
    if node.get_role_name() in {
        "button",
        "label",
        "toggle button",
        "check box",
        "entry",
        "text",
        "combo box",
        "password text",
    }:
        name = node.get_name() or ""
        if name:
            print(f"{node.get_role_name()}: {name!r}")
