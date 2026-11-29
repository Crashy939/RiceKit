SECURITY AUDIT — v0.4.0
Executed: strict package-name validation (injection, paths, URLs, control chars);
repository policy; no -Sy/--noconfirm; no package removal; no db.lck deletion;
no credentials in logs; mock backend compiled out of release; policy gate blocks
privileged installation by default.
Skipped: root VM, network isolation, ENOSPC, public TLS, cargo-audit.
Known vulnerabilities: unknown (audit not executed).
