#!/usr/bin/env python3
import time
import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

deadline = time.monotonic() + 120
last = None
while time.monotonic() < deadline:
    desktop = Atspi.get_desktop(0)
    found = None
    for index in range(desktop.get_child_count()):
        app = desktop.get_child_at_index(index)
        if app is None or app.get_name().lower() != "ricekit":
            continue
        stack = [app]
        while stack:
            node = stack.pop()
            try:
                if node.get_state_set().contains(Atspi.StateType.FOCUSED):
                    found = (node.get_role_name(), node.get_name() or "")
                    break
            except Exception:
                pass
            for child_index in range(node.get_child_count()):
                child = node.get_child_at_index(child_index)
                if child is not None:
                    stack.append(child)
        if found:
            break
    if found != last:
        print(repr(found), flush=True)
        last = found
    time.sleep(0.2)
