#!/usr/bin/env python3
"""Native Wayland GUI interaction through AT-SPI accessible button actions."""
import gi, sys, time, subprocess
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

def app():
    desktop = Atspi.get_desktop(0)
    for i in range(desktop.get_child_count()):
        candidate = desktop.get_child_at_index(i)
        if candidate.get_name().lower() == "ricekit":
            return candidate
    raise RuntimeError("RiceKit not registered in accessibility tree")

def all_nodes(node, out):
    out.append(node)
    for i in range(node.get_child_count()):
        child = node.get_child_at_index(i)
        if child is not None:
            all_nodes(child, out)
    return out

def buttons(name):
    return [n for n in all_nodes(app(), []) if n.get_role_name() == "button" and n.get_name() == name]

def labels():
    return [n.get_name() or "" for n in all_nodes(app(), []) if n.get_role_name() == "label"]

def wait_for(predicate, timeout=25, what="state"):
    deadline = time.time() + timeout
    while time.time() < deadline:
        try:
            if predicate():
                return True
        except Exception:
            pass
        time.sleep(0.25)
    raise TimeoutError(f"timed out waiting for {what}")

def click(node):
    if node.get_n_actions() < 1:
        raise RuntimeError(f"no accessible action on {node.get_name()!r}")
    print(f"ACT {node.get_name()!r} -> {node.get_action_name(0)}", flush=True)
    node.do_action(0)

phase = sys.argv[1]

if phase == "apply":
    candidates = buttons("Apply")
    print("APPLY_BUTTONS", len(candidates), flush=True)
    click(candidates[1])  # Rice A card
    wait_for(lambda: bool(buttons("Cancel Application")), what="application review")
    detail = "\n".join(labels())
    print("REVIEW_OK", "Review application" in detail or "Rice A" in detail, flush=True)
    subprocess.run(["import", "-window", "root", "/tmp/review-a11y.png"], check=False)
    click(buttons("Cancel Application")[0])  # first cancel: verify no writes
    wait_for(lambda: not buttons("Cancel Application"), what="review dismissed")
    print("CANCEL_OK", flush=True)
    click(buttons("Apply")[1])
    wait_for(lambda: bool(buttons("Confirm Apply")), what="application review again")
    subprocess.run(["import", "-window", "root", "/tmp/review-confirm-a11y.png"], check=False)
    click(buttons("Confirm Apply")[0])
    wait_for(lambda: any("applied" in text.lower() or "failed" in text.lower() for text in labels()),
             what="application result")
    subprocess.run(["import", "-window", "root", "/tmp/result-a11y.png"], check=False)
    print("RESULT_LABELS", [t for t in labels() if "applied" in t.lower() or "failed" in t.lower()][:5], flush=True)

elif phase == "rollback":
    def rollback_buttons():
        return buttons("Review Rollback") or buttons("Restore Previous Configuration")
    wait_for(lambda: bool(rollback_buttons()), what="rollback button")
    click(rollback_buttons()[0])
    wait_for(lambda: bool(buttons("Confirm Rollback")), what="rollback review")
    subprocess.run(["import", "-window", "root", "/tmp/rollback-review-a11y.png"], check=False)
    click(buttons("Confirm Rollback")[0])
    wait_for(lambda: any("restored" in t.lower() or "failed" in t.lower() for t in labels()),
             what="rollback result")
    subprocess.run(["import", "-window", "root", "/tmp/rollback-result-a11y.png"], check=False)
    print("RESULT_LABELS", [t for t in labels() if "restored" in t.lower() or "failed" in t.lower()][:5], flush=True)

else:
    raise SystemExit("usage: a11y_interact.py apply|rollback")
