#!/usr/bin/env python3
"""v0.4.0 dependency-manager scenarios with the debug-only mock backend."""

import json, os, shutil, subprocess

ROOT = "/home/Isaac/ricekit/validation/v0.4.0"
BIN = "/home/Isaac/ricekit/target/debug/ricectl"
FIXTURE = f"{ROOT}/mock-fixture.toml"
TOKYO = "/home/Isaac/ricekit/examples/tokyo-night"
BASE = f"{ROOT}/sandbox"

shutil.rmtree(BASE, ignore_errors=True)
for sub in ["home", "emptybin"]:
    os.makedirs(f"{BASE}/{sub}", exist_ok=True)
base_env = dict(PATH=f"{BASE}/emptybin", HOME=f"{BASE}/home",
                XDG_CONFIG_HOME=f"{BASE}/config", XDG_DATA_HOME=f"{BASE}/data",
                XDG_STATE_HOME=f"{BASE}/state", XDG_CACHE_HOME=f"{BASE}/cache")
mock_env = dict(base_env, RICEKIT_TEST_DEPS_BACKEND="mock",
                RICEKIT_TEST_DEPS_FIXTURE=FIXTURE)
simulated_env = dict(mock_env, RICEKIT_TEST_DEPS_VERIFY_INSTALLED="1")

def run(env, *args, inp=None):
    return subprocess.run([BIN, *args], env=env, input=inp, text=True,
                          capture_output=True, timeout=120)

assert run(base_env, "import", TOKYO).returncode == 0
results = {}

check = run(mock_env, "deps", "check", "tokyo-night", "--json")
report = json.loads(check.stdout) if check.returncode == 0 else {}
results["check"] = {"exit": check.returncode,
                    "installed": [item["name"] for item in report.get("required", []) if item["status"].lower() == "installed"],
                    "missing": [item["name"] for item in report.get("required", []) if item["status"] == "available"],
                    "optional_satisfied": report.get("optional_satisfied")}

results["info"] = {"exit": run(mock_env, "deps", "info", "tokyo-night").returncode}
results["list"] = {"exit": run(mock_env, "deps", "list", "tokyo-night").returncode}

plan = run(mock_env, "deps", "plan", "tokyo-night", "--json")
plan_data = json.loads(plan.stdout) if plan.returncode == 0 else {}
results["plan"] = {"exit": plan.returncode,
                   "packages": [item["name"] for item in plan_data.get("packages", [])],
                   "authorization": plan_data.get("requires_authorization")}

dry = run(mock_env, "deps", "install", "tokyo-night", "--dry-run")
results["install_dry_run"] = {"exit": dry.returncode, "no_changes": "No changes have been made." in dry.stdout}

install = run(simulated_env, "deps", "install", "tokyo-night", inp="y\n")
results["install"] = {"exit": install.returncode, "exit": install.returncode, "message": install.stdout.strip()}

after = run(dict(mock_env, RICEKIT_TEST_DEPS_SIMULATE_INSTALLED="1"), "deps", "check", "tokyo-night", "--json")
after_report = json.loads(after.stdout) if after.returncode == 0 else {}
results["check_after"] = {"satisfied": after_report.get("status"),
                          "required_satisfied": after_report.get("required_satisfied")}

results["history"] = {"exit": run(mock_env, "deps", "history", "--verbose").returncode,
                      "has_record": "dep-" in run(mock_env, "deps", "history").stdout}
results["unused"] = {"exit": run(mock_env, "deps", "unused", "--json").returncode}

combined_dry = run(mock_env, "apply", "tokyo-night", "--install-deps", "--dry-run")
results["apply_combined_dry_run"] = {"exit": combined_dry.returncode,
                                     "phases": all(x in combined_dry.stdout for x in ["PHASE 1", "PHASE 2", "PHASE 3"])}

real_check = run(base_env, "deps", "check", "tokyo-night")
results["real_pacman_check"] = {"exit": real_check.returncode,
                                "uses_pacman": "REQUIRED DEPENDENCIES" in real_check.stdout}

# Real privileged installation is disabled by local policy. No authorized
# disposable environment exists to execute it, so this is reported as SKIPPED.
results["repo_policy_gate"] = {"status": "SKIPPED",
                               "reason": "no authorized disposable environment for real privileged installation"}

with open(f"{ROOT}/dependency-results.json", "w") as handle:
    json.dump(results, handle, indent=2)
print(json.dumps(results, indent=2))
