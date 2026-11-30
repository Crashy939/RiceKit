"""Talk to the installed VM through a Unix-domain serial socket."""
import socket, time, sys

SOCK = "/home/Isaac/rk-vm/serial.sock"

class VMSerial:
    def __init__(self):
        self.s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.s.connect(SOCK)
        self.s.settimeout(2)
        self.buf = ""

    def read_until(self, token, timeout=30):
        deadline = time.time() + timeout
        while token not in self.buf:
            if time.time() > deadline:
                raise TimeoutError(f"waiting for {token!r}; buffer tail={self.buf[-300:]!r}")
            try:
                data = self.s.recv(65536)
                if not data:
                    break
                self.buf += data.decode("utf-8", "replace")
            except socket.timeout:
                continue
        idx = self.buf.index(token) + len(token)
        out, self.buf = self.buf[:idx], self.buf[idx:]
        return out

    def login(self, user="root", password="test", timeout=180):
        # QEMU discards serial output until a client connects; a newline
        # forces the guest to emit a fresh prompt.
        self.s.sendall(b"\n")
        # The console may already be logged in from a previous connection.
        deadline = time.time() + 2
        while "login:" not in self.buf and "# " not in self.buf and time.time() < deadline:
            try:
                data = self.s.recv(65536)
                if not data:
                    break
                self.buf += data.decode("utf-8", "replace")
            except socket.timeout:
                continue
        if "login:" in self.buf:
            self.read_until("login:", 5)
            self.s.sendall((user + "\n").encode())
            self.read_until("Password:", 30)
            self.s.sendall((password + "\n").encode())
            self.read_until("# ", 60)
        elif "# " not in self.buf:
            self.read_until("# ", timeout)
        self.s.sendall(b"stty -echo\n")
        time.sleep(0.5)
        # Drain any remaining echo from the login sequence.
        try:
            while self.s.recv(65536):
                pass
        except socket.timeout:
            pass

    def run(self, command, timeout=120):
        marker = "__VM_CMD_DONE__"
        self.s.sendall((f"{command}; echo {marker}\n").encode())
        out = self.read_until(marker, timeout)
        return out

if __name__ == "__main__":
    v = VMSerial()
    v.login()
    print(v.run(sys.argv[1]))
