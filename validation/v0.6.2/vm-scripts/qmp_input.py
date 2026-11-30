#!/usr/bin/env python3
"""Send QEMU virtual input events to the disposable VM over a local QMP socket."""
import json, socket, sys, time

SOCK = "/home/Isaac/rk-vm/qmp.sock"

class QMP:
    def __init__(self):
        self.s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.s.connect(SOCK)
        self.s.settimeout(2)
        self.buf = b""
        self.read_line()  # greeting
        self.command("qmp_capabilities")

    def read_line(self):
        while b"\n" not in self.buf:
            chunk = self.s.recv(65536)
            if not chunk:
                raise RuntimeError("qmp closed")
            self.buf += chunk
        line, self.buf = self.buf.split(b"\n", 1)
        return json.loads(line)

    def command(self, name, arguments=None):
        payload = {"execute": name}
        if arguments is not None:
            payload["arguments"] = arguments
        self.s.sendall(json.dumps(payload).encode() + b"\n")
        while True:
            message = self.read_line()
            if message.get("return") is not None or "error" in message:
                return message

    def key(self, qcode):
        self.command("input-send-event", {
            "events": [{"type": "key", "data": {"key": {"type": "qcode", "data": qcode}, "down": True}}]
        })
        self.command("input-send-event", {
            "events": [{"type": "key", "data": {"key": {"type": "qcode", "data": qcode}, "down": False}}]
        })

    def move(self, x, y):
        self.command("input-send-event", {
            "events": [{"type": "abs", "data": {"axis": "x", "value": x}},
                       {"type": "abs", "data": {"axis": "y", "value": y}}]
        })

    def click(self, button="left"):
        self.command("input-send-event", {
            "events": [{"type": "btn", "data": {"button": button, "down": True}}]
        })
        self.command("input-send-event", {
            "events": [{"type": "btn", "data": {"button": button, "down": False}}]
        })

if __name__ == "__main__":
    q = QMP()
    action = sys.argv[1]
    if action == "key":
        q.key(sys.argv[2])
    elif action == "click":
        q.click()
    elif action == "move":
        q.move(int(sys.argv[2]), int(sys.argv[3]))
    elif action == "sequence":
        for item in sys.argv[2:]:
            if item.startswith("key:"):
                q.key(item[4:])
            elif item.startswith("sleep:"):
                time.sleep(float(item[6:]))
    print("QMP_OK")
