#!/usr/bin/env python3
"""Run controlled overlapping VM operations and emit auditable JSON records.

The scenario file contains only commands for the disposable validation VM.
This harness never starts a VM, changes the host desktop, or treats sequential
completion as overlap. A qualifying record requires the held process to reach
the requested checkpoint while the competing process is still alive.
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import time
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
VM_SSH = ROOT.parent / "rk-vm" / "ssh_cmd.py"
VM_ORDINARY_CLI = os.environ.get(
    "RICEKIT_VM_ORDINARY_CLI", "/home/tester/ricekit-validation/bin/ordinary/ricectl"
)


def vm(command: str, timeout: int = 300) -> str:
    completed = subprocess.run(
        ["python3", str(VM_SSH), command, "root", "test"],
        check=False,
        capture_output=True,
        text=True,
        timeout=timeout,
    )
    return completed.stdout.strip()


def start_guest(command: str) -> subprocess.Popen[str]:
    return subprocess.Popen(
        ["python3", str(VM_SSH), command, "root", "test"],
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
    )


def wait_for_remote_file(path: str, timeout: float) -> bool:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if vm(f"test -f {path} && echo reached || echo waiting", timeout=8) == "reached":
            return True
        time.sleep(0.25)
    return False


def start_marker_watcher(marker: str) -> subprocess.Popen[str]:
    """Arm a persistent guest observer before the GUI control is activated."""
    command = (
        f"touch {marker}.armed; "
        f"for _ in $(seq 1 1800); do "
        f"if test -f {marker}; then echo reached; exit 0; fi; "
        f"sleep 0.1; done; exit 1"
    )
    return start_guest(command)


def transaction_snapshot() -> str:
    return vm(f"su - tester -c '{VM_ORDINARY_CLI} transactions 2>&1'", timeout=30)


def wait_for_marker(watcher: subprocess.Popen[str], timeout: float) -> bool:
    try:
        watcher.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        watcher.kill()
        watcher.communicate()
        return False
    return watcher.returncode == 0


def run_case(case: dict[str, object]) -> dict[str, object]:
    case_id = str(case["id"])
    repetition = int(case["repetition"])
    token = f"{os.getpid()}-{time.time_ns()}"
    marker = f"/tmp/ricekit-con-{case_id}-{repetition}-{token}"
    hook = str(case.get("hook", "lock_acquired"))
    fault = case.get("fault")
    held = str(case["held_command"])
    competing = str(case["competing_command"])
    vm(f"rm -f {marker} {marker}.armed {marker}.release {marker}.done")
    transactions_before = transaction_snapshot()
    if fault:
        held_command = (
            f"RICEKIT_TEST_FAULT={fault} RICEKIT_TEST_FAULT_FILE={marker} "
            f"RICEKIT_TEST_FAULT_TIMEOUT_SECS=180 {held}"
        )
    else:
        held_command = (
            f"RICEKIT_TEST_HOOK={hook} RICEKIT_TEST_HOOK_FILE={marker} {held}"
        )
    marker_watcher = start_marker_watcher(marker)
    armed = wait_for_remote_file(f"{marker}.armed", 10)
    if not armed:
        marker_watcher.kill()
        marker_watcher.communicate()
    held_process = start_guest(held_command) if armed else None
    reached = (
        wait_for_marker(marker_watcher, float(case.get("timeout_seconds", 30)))
        if held_process is not None
        else False
    )
    overlap_process = None
    overlap_observed = False
    competing_output = ""
    if reached and held_process is not None:
        overlap_process = start_guest(competing)
        # Let the remote wrapper reach its actual worker before releasing the
        # held operation.  The default preserves the historical timing; the
        # validation VM can request a bounded, slower guest startup settle.
        settle_seconds = float(os.environ.get("RICEKIT_CONCURRENCY_SETTLE_SECS", "0.5"))
        time.sleep(max(0.0, settle_seconds))
        overlap_observed = overlap_process.poll() is None and held_process.poll() is None
        vm(f"touch {marker}.release")
    try:
        held_output = held_process.communicate(timeout=120)[0] if held_process else ""
    except subprocess.TimeoutExpired:
        if held_process is not None:
            held_process.kill()
        held_output = "TIMEOUT"
    if overlap_process is not None:
        try:
            competing_output = overlap_process.communicate(timeout=120)[0]
        except subprocess.TimeoutExpired:
            overlap_process.kill()
            competing_output = "TIMEOUT"
    diagnostics = vm(
        "ps -ef | grep -E 'ricekit|a11y_reacquire|run_gui_' | grep -v grep || true; "
        "echo ---a11y---; "
        "su - tester -c 'DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus "
        "AT_SPI_BUS_ADDRESS=unix:path=/run/user/1000/at-spi/bus "
        "XDG_RUNTIME_DIR=/run/user/1000 timeout 8 python3 "
        "/home/tester/ricekit-validation/scripts/a11y_ready.py ricekit 5' 2>&1; "
        "echo ---markers---; ls -l /tmp/ricekit-con-* 2>/dev/null || true",
        timeout=20,
    )
    transactions = vm(
        f"su - tester -c '{VM_ORDINARY_CLI} transactions 2>&1'", timeout=30
    )
    status = vm(f"su - tester -c '{VM_ORDINARY_CLI} status 2>&1'", timeout=30)
    new_transactions = [
        line for line in transactions.splitlines()
        if line.strip() and line.strip() not in transactions_before.splitlines()
    ]
    worker_completion_observed = any(
        any(phase in line for phase in ("Committed", "RolledBack", "Aborted"))
        for line in new_transactions
    )
    return {
        "id": case_id,
        "repetition": repetition,
        "hook": hook,
        "fault": fault,
        "marker": marker,
        "marker_armed": armed,
        "reached_checkpoint": reached,
        "actual_process_overlap": overlap_observed,
        "held_exit": None if held_process is None else held_process.returncode,
        "competing_exit": None if overlap_process is None else overlap_process.returncode,
        "held_output": held_output[-1200:],
        "competing_output": competing_output[-1200:],
        "held_process_timeout": held_output == "TIMEOUT",
        "worker_completion_observed": worker_completion_observed,
        "new_transaction_records": new_transactions[-12:],
        "diagnostics": diagnostics[-2400:],
        "transactions": transactions[-2400:],
        "status": status[-1200:],
        # A marker and overlap are necessary but not sufficient.  Both
        # participants must also return so timeout-only attempts cannot be
        # promoted by the coordinator.
        "qualifies": (
            reached
            and overlap_observed
            and held_process is not None
            and held_process.returncode is not None
            and overlap_process is not None
            and overlap_process.returncode is not None
        ),
    }


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("scenario_file", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    scenarios = json.loads(args.scenario_file.read_text(encoding="utf-8"))
    records = [run_case(case) for case in scenarios]
    args.output.write_text(json.dumps(records, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"runs": len(records), "qualifying": sum(r["qualifies"] for r in records)}))


if __name__ == "__main__":
    main()
