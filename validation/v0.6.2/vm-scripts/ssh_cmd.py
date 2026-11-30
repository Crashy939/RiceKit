#!/usr/bin/env python3
"""Run a command inside the disposable VM over SSH. Usage: ssh_cmd.py 'command' [user] [password]"""
import pexpect, sys

user = sys.argv[2] if len(sys.argv) > 2 else "root"
password = sys.argv[3] if len(sys.argv) > 3 else "test"
command = sys.argv[1]
cmd = ["ssh", "-p", "2222", "-o", "StrictHostKeyChecking=no",
       "-o", "UserKnownHostsFile=/dev/null", "-o", "LogLevel=ERROR",
       f"{user}@127.0.0.1", command]
p = pexpect.spawn(cmd[0], cmd[1:], timeout=int(__import__("os").environ.get("SSH_TIMEOUT", "600")),
                  encoding="utf-8", codec_errors="replace")
p.expect("password:", timeout=30)
p.sendline(password)
p.expect(pexpect.EOF, timeout=int(__import__("os").environ.get("SSH_TIMEOUT", "600")))
print(p.before.strip())
p.close()
