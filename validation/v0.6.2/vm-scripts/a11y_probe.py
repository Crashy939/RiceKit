#!/usr/bin/env python3
"""Bounded AT-SPI tree probe used only to diagnose slow/rebuilt widgets."""
from collections import deque
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi


target = sys.argv[1].lower()
deadline = time.monotonic() + 8
desktop = Atspi.get_desktop(0)
root = next(
    (desktop.get_child_at_index(i) for i in range(desktop.get_child_count())
     if (desktop.get_child_at_index(i).get_name() or "").lower() == target),
    None,
)
if root is None:
    raise SystemExit("application not registered")
queue = deque([(root, 0)])
seen = 0
while queue and time.monotonic() < deadline and seen < 5000:
    node, depth = queue.popleft()
    seen += 1
    name = node.get_name() or ""
    role = node.get_role_name()
    if name or role in {"button", "entry", "text", "label"}:
        print(f"{seen} depth={depth} role={role} name={name!r} children={node.get_child_count()}", flush=True)
    if depth < 12:
        for index in range(node.get_child_count()):
            child = node.get_child_at_index(index)
            if child is not None:
                queue.append((child, depth + 1))
print(f"PROBE_DONE seen={seen} queued={len(queue)}", flush=True)
