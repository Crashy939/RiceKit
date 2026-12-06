#!/usr/bin/env python3
import sys
import time
from collections import deque

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

pid = int(sys.argv[1])
deadline = time.monotonic() + 25
desktop = Atspi.get_desktop(0)
root = next((desktop.get_child_at_index(i) for i in range(desktop.get_child_count())
             if desktop.get_child_at_index(i).get_process_id() == pid), None)
if root is None:
    raise SystemExit("application not registered")
queue = deque([root])
seen = 0
while queue and time.monotonic() < deadline and seen < 15000:
    node = queue.popleft()
    seen += 1
    role = node.get_role_name()
    if role in {"entry", "text", "button"}:
        focused = False
        state_names = []
        try:
            state_set = node.get_state_set()
            focused = state_set.contains(Atspi.StateType.FOCUSED)
            for state in (Atspi.StateType.EDITABLE, Atspi.StateType.FOCUSABLE,
                          Atspi.StateType.SENSITIVE, Atspi.StateType.SHOWING,
                          Atspi.StateType.VISIBLE, Atspi.StateType.ENABLED):
                if state_set.contains(state):
                    state_names.append(state.value_nick)
        except Exception:
            pass
        print(f"role={role!r} name={(node.get_name() or '')!r} focused={focused} states={state_names!r} pid={node.get_process_id()}", flush=True)
    for index in range(node.get_child_count()):
        child = node.get_child_at_index(index)
        if child is not None:
            queue.append(child)
print(f"seen={seen}", flush=True)
