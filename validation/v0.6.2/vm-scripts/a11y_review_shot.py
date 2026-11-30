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

def wait(pred, timeout=20):
    end = time.time() + timeout
    while time.time() < end:
        if pred():
            return
        time.sleep(0.2)
    raise TimeoutError("state not reached")

buttons("Apply")[1].do_action(0)
wait(lambda: bool(buttons("Confirm Apply")))
subprocess.run(["grim", "/tmp/native-review.png"], check=True)
buttons("Cancel Application")[0].do_action(0)
print("SHOT_REVIEW_OK")
