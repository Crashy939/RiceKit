#!/usr/bin/env python3
import gi, time, subprocess
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

d = Atspi.get_desktop(0)
a = next(d.get_child_at_index(i) for i in range(d.get_child_count())
         if d.get_child_at_index(i).get_name().lower() == "ricekit")

def nodes(n, out):
    out.append(n)
    for i in range(n.get_child_count()):
        c = n.get_child_at_index(i)
        if c is not None:
            nodes(c, out)
    return out

def buttons(name):
    return [n for n in nodes(a, []) if n.get_role_name() == "button" and n.get_name() == name]

(buttons("Review Rollback") or buttons("Restore Previous Configuration"))[0].do_action(0)
for _ in range(80):
    if buttons("Confirm Rollback"):
        break
    time.sleep(0.2)
subprocess.run(["grim", "/tmp/native-rollback-review.png"], check=True)
buttons("Cancel Rollback")[0].do_action(0)
print("SHOT_ROLLBACK_OK")
