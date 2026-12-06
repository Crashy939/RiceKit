#!/usr/bin/env python3
"""AT-SPI operations that reacquire the application tree after GTK rebuilds."""
import os
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi


APP_NAME = sys.argv[1]
APP_PID = int(os.environ.get("RICEKIT_A11Y_PID", "0"))


def app():
    desktop = Atspi.get_desktop(0)
    for index in range(desktop.get_child_count()):
        candidate = desktop.get_child_at_index(index)
        if (
            candidate is not None
            and candidate.get_name().lower() == APP_NAME.lower()
            and (not APP_PID or candidate.get_process_id() == APP_PID)
        ):
            return candidate
    return None


def walk(node):
    yield node
    for index in range(node.get_child_count()):
        child = node.get_child_at_index(index)
        if child is not None:
            yield from walk(child)


def nodes():
    root = app()
    return [] if root is None else list(walk(root))


def named(role, value):
    return [node for node in nodes() if node.get_role_name() == role and node.get_name() == value]


def click_button(value):
    matches = named("button", value)
    if not matches:
        return False
    if matches[0].get_n_actions() < 1:
        return False
    matches[0].do_action(0)
    return True


def card_button(identifier, button):
    # Prefer the card container itself.  This matches the stable AT-SPI shape
    # used by the dedicated PID helper and survives GTK card reconstruction.
    for node in nodes():
        if node.get_role_name() != "table cell":
            continue
        name = node.get_name() or ""
        if not (
            name == identifier
            or name.startswith(identifier + " ")
            or f" {identifier} " in f" {name} "
        ):
            continue
        for candidate in walk(node):
            if (
                candidate.get_role_name() == "button"
                and candidate.get_name() == button
            ):
                return candidate
    titles = [
        node
        for node in nodes()
        if node.get_role_name() == "label"
        and (node.get_name() == identifier or node.get_name().startswith(identifier + " "))
    ]
    titles.extend(
        node
        for node in nodes()
        if node.get_role_name() == "table cell"
        and (
            node.get_name() == identifier
            or node.get_name().startswith(identifier + " ")
            or f" {identifier} " in f" {node.get_name()} "
        )
    )
    for title in titles:
        node = title
        # GTK rebuilds the card subtree after refreshes and operation results.
        # In that shape the action button is a descendant of the table-cell
        # container, not a sibling reached only by walking parents.
        for candidate in walk(node):
            if (
                candidate.get_role_name() == "button"
                and candidate.get_name() == button
            ):
                return candidate
        for _ in range(10):
            node = node.get_parent()
            if node is None:
                break
            for candidate in walk(node):
                if (
                    candidate.get_role_name() == "button"
                    and candidate.get_name() == button
                ):
                    return candidate
    return None


def wait_for(predicate, timeout=120):
    deadline = time.time() + timeout
    while time.time() < deadline:
        try:
            if predicate():
                return True
        except Exception:
            pass
        time.sleep(0.25)
    return False


def apply_start(identifier):
    if not wait_for(lambda: card_button(identifier, "Apply") is not None):
        raise SystemExit("apply button not found")
    button = card_button(identifier, "Apply")
    button.do_action(0)
    if not wait_for(lambda: bool(named("button", "Confirm Apply"))):
        raise SystemExit("confirm button not found")
    if not click_button("Confirm Apply"):
        raise SystemExit("confirm action failed")
    print("APPLY_STARTED", identifier, flush=True)


def prepare_apply(identifier):
    if not wait_for(lambda: card_button(identifier, "Apply") is not None):
        raise SystemExit("apply button not found")
    card_button(identifier, "Apply").do_action(0)
    if not wait_for(lambda: bool(named("button", "Confirm Apply"))):
        raise SystemExit("confirm button not found")
    print("APPLY_READY_FOR_RAPID_CONFIRM", identifier, flush=True)


def apply_index(index):
    if not wait_for(lambda: len(named("button", "Apply")) > index):
        raise SystemExit("apply index not found")
    named("button", "Apply")[index].do_action(0)
    if not wait_for(lambda: bool(named("button", "Confirm Apply"))):
        raise SystemExit("confirm button not found")
    print("APPLY_READY_FOR_RAPID_CONFIRM", index, flush=True)


def rollback_start():
    if not wait_for(
        lambda: bool(named("button", "Review Rollback"))
        or bool(named("button", "Restore Previous Configuration"))
    ):
        raise SystemExit("rollback entry not found")
    if not click_button("Review Rollback") and not click_button(
        "Restore Previous Configuration"
    ):
        raise SystemExit("rollback review action failed")
    if not wait_for(lambda: bool(named("button", "Confirm Rollback"))):
        raise SystemExit("rollback confirmation not found")
    if not click_button("Confirm Rollback"):
        raise SystemExit("rollback confirmation failed")
    print("ROLLBACK_STARTED", flush=True)


def prepare_rollback():
    if not wait_for(
        lambda: bool(named("button", "Review Rollback"))
        or bool(named("button", "Restore Previous Configuration"))
    ):
        raise SystemExit("rollback entry not found")
    if not click_button("Review Rollback") and not click_button(
        "Restore Previous Configuration"
    ):
        raise SystemExit("rollback review action failed")
    if not wait_for(lambda: bool(named("button", "Confirm Rollback"))):
        raise SystemExit("rollback confirmation not found")
    print("ROLLBACK_READY_FOR_CONFIRM", flush=True)


def confirm_rollback():
    if not wait_for(lambda: bool(named("button", "Confirm Rollback"))):
        raise SystemExit("rollback confirmation not found")
    if not click_button("Confirm Rollback"):
        raise SystemExit("rollback confirmation failed")
    print("CONFIRM_ROLLBACK_SENT", flush=True)


def verify_start(identifier):
    if not wait_for(lambda: card_button(identifier, "Verify") is not None):
        raise SystemExit("verify button not found")
    card_button(identifier, "Verify").do_action(0)
    print("VERIFY_STARTED", identifier, flush=True)


def download_start(identifier):
    if not wait_for(lambda: card_button(identifier, "Download") is not None):
        raise SystemExit("download button not found")
    card_button(identifier, "Download").do_action(0)
    if not wait_for(lambda: bool(named("button", "Confirm"))):
        raise SystemExit("download confirmation not found")
    if not click_button("Confirm"):
        raise SystemExit("download confirmation failed")
    print("DOWNLOAD_STARTED", identifier, flush=True)


def recover_start():
    if not wait_for(lambda: bool(named("button", "Recover"))):
        raise SystemExit("recover button not found")
    if not click_button("Recover"):
        raise SystemExit("recover action failed")
    print("RECOVER_STARTED", flush=True)


def rapid_apply(identifier):
    if not wait_for(lambda: card_button(identifier, "Apply") is not None):
        raise SystemExit("apply button not found")
    card_button(identifier, "Apply").do_action(0)
    if not wait_for(lambda: bool(named("button", "Confirm Apply"))):
        raise SystemExit("confirm button not found")
    button = named("button", "Confirm Apply")[0]
    first_error = None
    second_error = None
    try:
        button.do_action(0)
    except Exception as exc:
        first_error = type(exc).__name__
    try:
        button.do_action(0)
    except Exception as exc:
        second_error = type(exc).__name__
    print(
        "RAPID_CONFIRM_SENT",
        f"first_error={first_error or 'none'}",
        f"second_error={second_error or 'none'}",
        flush=True,
    )


def rapid_confirm():
    if not wait_for(lambda: bool(named("button", "Confirm Apply"))):
        raise SystemExit("confirm button not found")
    button = named("button", "Confirm Apply")[0]
    errors = []
    for _ in range(2):
        try:
            button.do_action(0)
            errors.append("none")
        except Exception as exc:
            errors.append(type(exc).__name__)
    print("RAPID_CONFIRM_SENT", "errors=" + ",".join(errors), flush=True)


def confirm_apply():
    if not wait_for(lambda: bool(named("button", "Confirm Apply"))):
        raise SystemExit("confirm button not found")
    if not click_button("Confirm Apply"):
        raise SystemExit("confirm action failed")
    print("CONFIRM_APPLY_SENT", flush=True)


def dump_labels():
    for node in nodes():
        if node.get_role_name() == "label":
            name = node.get_name() or ""
            if name:
                print("LABEL", repr(name), flush=True)


if len(sys.argv) < 3:
    raise SystemExit("usage: a11y_reacquire.py APP apply_start|rollback_start [identifier]")
if sys.argv[2] == "apply_start":
    apply_start(sys.argv[3])
elif sys.argv[2] == "prepare_apply":
    prepare_apply(sys.argv[3])
elif sys.argv[2] == "apply_index":
    apply_index(int(sys.argv[3]))
elif sys.argv[2] == "rollback_start":
    rollback_start()
elif sys.argv[2] == "prepare_rollback":
    prepare_rollback()
elif sys.argv[2] == "confirm_rollback":
    confirm_rollback()
elif sys.argv[2] == "verify_start":
    verify_start(sys.argv[3])
elif sys.argv[2] == "download_start":
    download_start(sys.argv[3])
elif sys.argv[2] == "recover_start":
    recover_start()
elif sys.argv[2] == "rapid_apply":
    rapid_apply(sys.argv[3])
elif sys.argv[2] == "dump_labels":
    dump_labels()
elif sys.argv[2] == "rapid_confirm":
    rapid_confirm()
elif sys.argv[2] == "confirm_apply":
    confirm_apply()
else:
    raise SystemExit(f"unknown operation: {sys.argv[2]}")
