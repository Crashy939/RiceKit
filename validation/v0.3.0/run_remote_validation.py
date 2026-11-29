#!/usr/bin/env python3
"""Remote integration scenario using a local test-only HTTP server."""

import json, os, shutil, subprocess, time

ROOT = "/home/Isaac/ricekit/validation/v0.3.0"
REPO = "/home/Isaac/ricekit/examples/remote-repository"
BIN = "/home/Isaac/ricekit/target/debug/ricectl"
BASE = f"{ROOT}/sandbox"
PORT = 8765
URL = f"http://127.0.0.1:{PORT}/index.toml"

shutil.rmtree(BASE, ignore_errors=True)
os.makedirs(f"{BASE}/emptybin", exist_ok=True)
os.makedirs(f"{BASE}/home", exist_ok=True)
env = dict(PATH=f"{BASE}/emptybin", HOME=f"{BASE}/home",
           XDG_CONFIG_HOME=f"{BASE}/config", XDG_DATA_HOME=f"{BASE}/data",
           XDG_STATE_HOME=f"{BASE}/state", XDG_CACHE_HOME=f"{BASE}/cache",
           RICEKIT_TEST_ALLOW_HTTP="1")

server = subprocess.Popen(["python3", "-m", "http.server", str(PORT), "--bind", "127.0.0.1"],
                          cwd=REPO, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(0.5)

def run(*args, inp=None):
    return subprocess.run([BIN, *args], env=env, input=inp, text=True,
                          capture_output=True, timeout=120)

def ok(*args, inp=None):
    p = run(*args, inp=inp)
    if p.returncode != 0: raise RuntimeError(f"{args}: {p.stderr}")
    return p.stdout

results = {}

# Repository administration.
results["repo_add"] = {"exit": run("repo", "add", "demo", URL).returncode}
results["invalid_url"] = {"exit": run("repo", "add", "bad", "https://user:pass@example.org/index.toml").returncode}
results["repo_list_json"] = json.loads(ok("repo", "list", "--json"))["schema_version"]

# No automatic trust: sync must fail before the key is authorized.
before = run("repo", "sync", "demo")
results["sync_untrusted"] = {"exit": before.returncode, "message": "trust" in before.stdout.lower()}

# Trust with explicit confirmation.
results["trust_add"] = {"exit": run("trust", "add", "demo", f"{REPO}/test-key.pub", inp="y\n").returncode}
results["trust_list_json"] = json.loads(ok("trust", "list", "--json"))["schema_version"]

# Sync and cached queries.
sync = ok("repo", "sync", "demo")
results["sync"] = {"output": sync.strip(), "verified": "VERIFIED" in sync}
remote_search = ok("search", "tokyo", "--remote")
remote_json = json.loads(ok("search", "tokyo", "--remote", "--json"))
results["remote_search"] = {"found": "tokyo-night" in remote_search, "json_items": len(remote_json["items"])}
info = ok("info", "demo/tokyo-night")
results["remote_info"] = {"has_signature": "Expected integrity" in info, "has_repository": "Repository: demo" in info}

# Download dry-run must not import anything.
dry = ok("download", "demo/tokyo-night@1.1.0", "--dry-run")
results["download_dry_run"] = {"plan": "Expected hash" in dry, "no_import": "No files were modified" in dry}

# Real download, integrity check and library import.
downloaded = ok("download", "demo/tokyo-night@1.1.0")
results["download"] = {"imported": "Imported to:" in downloaded, "not_applied": "NOT applied" in downloaded}
local = ok("list")
results["library_after_download"] = {"contains": "tokyo-night" in local}

# Updates, apply and rollback from the library.
updates = ok("updates", "--json")
results["updates"] = {"json_schema": json.loads(updates)["schema_version"]}
applied = run("apply", "tokyo-night", "--yes")
results["apply_from_library"] = {"exit": applied.returncode, "active": "tokyo-night" in ok("status")}
results["rollback"] = {"exit": run("rollback").returncode, "inactive": "No active rice" in ok("status")}

# Disabled repositories must not allow new downloads.
run("repo", "disable", "demo")
blocked = run("download", "demo/gruvbox")
results["disabled_download"] = {"exit": blocked.returncode, "message": "disabled" in blocked.stderr.lower()}

# Removing the repository must not remove imported packages.
run("repo", "remove", "demo")
results["repo_removed_library_intact"] = {"contains": "tokyo-night" in ok("list")}

# Cache inspection and dry-run cleaning.
cache = ok("cache", "info")
clean = ok("cache", "clean", "--dry-run")
results["cache"] = {"info": "Catalogs:" in cache, "clean_dry": "would remove" in clean}

# Adverse network response: missing catalog.
bad = run("repo", "add", "missing", f"http://127.0.0.1:{PORT}/missing.toml")
run("trust", "add", "missing", f"{REPO}/test-key.pub", inp="y\n")
failed = run("repo", "sync", "missing")
results["http_404"] = {"exit": failed.returncode, "reported": "HTTP status" in failed.stdout}

server.terminate()
server.wait(timeout=10)
with open(f"{ROOT}/repository-tests.json", "w") as f:
    json.dump(results, f, indent=2)
print(json.dumps(results, indent=2))
