#!/usr/bin/env python3
"""Signature, trust and catalog rollback protection scenarios (test-only keys)."""

import json, os, shutil, subprocess, time
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.hazmat.primitives import serialization

ROOT = "/home/Isaac/ricekit/validation/v0.3.0"
BIN = "/home/Isaac/ricekit/target/debug/ricectl"
DEMO = "/home/Isaac/ricekit/examples/remote-repository"
PORT = 8766

def make_key():
    private = Ed25519PrivateKey.generate()
    public = private.public_key().public_bytes(
        encoding=serialization.Encoding.Raw, format=serialization.PublicFormat.Raw).hex()
    return private, public

def catalog_text(sequence=1, expires="2099-01-01T00:00:00Z", archive_hash=None, repo_id="demo"):
    package = f"{DEMO}/packages/tokyo-night-1.0.0.tar.zst"
    digest = archive_hash or __import__("hashlib").sha256(open(package, "rb").read()).hexdigest()
    size = os.path.getsize(package)
    return f'''schema_version = 1
[repository]
id = "{repo_id}"
name = "Test"
description = "Adversarial test"
sequence = {sequence}
generated_at = "2026-11-29T00:00:00Z"
expires_at = "{expires}"
[[packages]]
id = "tokyo-night"
name = "Tokyo Night"
version = "1.0.0"
archive = "packages/tokyo-night-1.0.0.tar.zst"
archive_sha256 = "sha256:{digest}"
archive_size = {size}
'''

def write_repo(directory, text, private):
    shutil.rmtree(directory, ignore_errors=True)
    os.makedirs(f"{directory}/packages", exist_ok=True)
    shutil.copy(f"{DEMO}/packages/tokyo-night-1.0.0.tar.zst", f"{directory}/packages/")
    open(f"{directory}/index.toml", "wb").write(text.encode())
    open(f"{directory}/index.toml.sig", "w").write(private.sign(text.encode()).hex() + "\n")
    open(f"{directory}/key.pub", "w").write(private.public_key().public_bytes(
        encoding=serialization.Encoding.Raw, format=serialization.PublicFormat.Raw).hex() + "\n")

def new_sandbox(name):
    base = f"{ROOT}/signature-{name}"
    shutil.rmtree(base, ignore_errors=True)
    for sub in ["home", "emptybin"]:
        os.makedirs(f"{base}/{sub}", exist_ok=True)
    env = dict(PATH=f"{base}/emptybin", HOME=f"{base}/home",
               XDG_CONFIG_HOME=f"{base}/config", XDG_DATA_HOME=f"{base}/data",
               XDG_STATE_HOME=f"{base}/state", XDG_CACHE_HOME=f"{base}/cache",
               RICEKIT_TEST_ALLOW_HTTP="1")
    return base, env

def run(env, *args, inp=None):
    return subprocess.run([BIN, *args], env=env, input=inp, text=True,
                          capture_output=True, timeout=120)

def scenario(name, prepare, steps):
    base, env = new_sandbox(name)
    directory = f"{ROOT}/served-{name}"
    private, public = make_key()
    prepare(directory, private, public)
    server = subprocess.Popen(["python3", "-m", "http.server", str(PORT), "--bind", "127.0.0.1"],
                              cwd=directory, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(0.35)
    url = f"http://127.0.0.1:{PORT}/index.toml"
    run(env, "repo", "add", "demo", url)
    if name != "unknown-key":
        run(env, "trust", "add", "demo", f"{directory}/key.pub", inp="y\n")
    output = steps(env, directory, public, url)
    server.terminate(); server.wait(timeout=10)
    return output

results = {}

def valid_prepare(directory, private, public):
    write_repo(directory, catalog_text(), private)

def sync_result(env, *_):
    p = run(env, "repo", "sync", "demo")
    return {"exit": p.returncode, "output": (p.stdout + p.stderr).strip()}

results["valid_signature"] = scenario("valid", valid_prepare, sync_result)

def tampered_prepare(directory, private, public):
    write_repo(directory, catalog_text(), private)
    text = open(f"{directory}/index.toml").read().replace('name = "Test"', 'name = "Tampered"')
    open(f"{directory}/index.toml", "wb").write(text.encode())
results["tampered_catalog"] = scenario("tampered", tampered_prepare, sync_result)

def unknown_key_steps(env, directory, public, url):
    # Do not authorize the key.
    return sync_result(env)
results["unknown_key"] = scenario("unknown-key", valid_prepare, unknown_key_steps)

def revoked_steps(env, directory, public, url):
    run(env, "trust", "remove", __import__("json").loads(run(env, "trust", "list", "--json").stdout)["items"][0]["id"])
    return sync_result(env)
results["revoked_key"] = scenario("revoked", valid_prepare, revoked_steps)

def expired_prepare(directory, private, public):
    write_repo(directory, catalog_text(expires="2020-01-01T00:00:00Z"), private)
results["expired_catalog"] = scenario("expired", expired_prepare, sync_result)

def downgrade_steps(env, directory, public, url):
    first = run(env, "repo", "sync", "demo")
    write_repo(directory, catalog_text(sequence=0), Ed25519PrivateKey.from_private_bytes(
        bytes.fromhex(open(f"{directory}/key.private").read().strip())) if os.path.exists(f"{directory}/key.private") else make_key()[0])
    # Re-sign with the original key: regenerate catalog with same key.
    write_repo(directory, catalog_text(sequence=0), private_key_holder[0])
    second = run(env, "repo", "sync", "demo")
    cached = run(env, "search", "tokyo", "--remote").stdout
    return {"first": first.stdout.strip(), "second": (second.stdout + second.stderr).strip(),
            "old_catalog_kept": "tokyo-night" in cached}

private_key_holder = {}
def downgrade_prepare(directory, private, public):
    private_key_holder["key"] = private
    write_repo(directory, catalog_text(sequence=5), private)
def downgrade_steps_fixed(env, directory, public, url):
    first = run(env, "repo", "sync", "demo")
    write_repo(directory, catalog_text(sequence=3), private_key_holder["key"])
    second = run(env, "repo", "sync", "demo")
    cached = run(env, "search", "tokyo", "--remote").stdout
    return {"first": first.stdout.strip(), "second": (second.stdout + second.stderr).strip(),
            "downgrade_rejected": "downgrade" in (second.stdout + second.stderr).lower(),
            "old_catalog_kept": "tokyo-night" in cached}
results["downgrade"] = scenario("downgrade", downgrade_prepare, downgrade_steps_fixed)

def hash_mismatch_prepare(directory, private, public):
    import hashlib
    write_repo(directory, catalog_text(archive_hash="0" * 64), private)
def hash_mismatch_steps(env, directory, public, url):
    sync = run(env, "repo", "sync", "demo")
    download = run(env, "download", "demo/tokyo-night")
    return {"sync": sync.stdout.strip(), "download_exit": download.returncode,
            "hash_rejected": "hash" in (download.stdout + download.stderr).lower()}
results["hash_mismatch"] = scenario("hash-mismatch", hash_mismatch_prepare, hash_mismatch_steps)

with open(f"{ROOT}/signature-tests.json", "w") as f:
    json.dump(results, f, indent=2)
print(json.dumps(results, indent=2))
