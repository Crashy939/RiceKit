#!/usr/bin/env python3
import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

desktop = Atspi.get_desktop(0)
app = None
for i in range(desktop.get_child_count()):
    candidate = desktop.get_child_at_index(i)
    if candidate.get_name().lower() == "ricekit":
        app = candidate
        break
if app is None:
    raise SystemExit("RiceKit not found in accessibility tree")

def walk(node, depth=0):
    role = node.get_role_name()
    name = node.get_name()
    if role in ("button", "label", "toggle button", "check box") and name:
        actions = ""
        try:
            action = node.get_action()
            if action:
                actions = f" actions={[action.get_name(i) for i in range(action.get_n_actions())]}"
        except Exception:
            pass
        print("  " * depth + f"{role}: {name!r}{actions}")
    try:
        count = node.get_child_count()
    except Exception:
        return
    for index in range(min(count, 200)):
        try:
            child = node.get_child_at_index(index)
        except Exception:
            continue
        if child is not None:
            walk(child, depth + 1)

walk(app)
