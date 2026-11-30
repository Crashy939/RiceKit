#!/usr/bin/env python3
import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

desktop = Atspi.get_desktop(0)
for i in range(desktop.get_child_count()):
    app = desktop.get_child_at_index(i)
    try:
        print(f"APP {app.get_name()!r} role={app.get_role_name()!r}")
    except Exception as exc:
        print("ERR", exc)
