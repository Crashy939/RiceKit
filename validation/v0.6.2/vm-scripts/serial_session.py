"""Attach to the running VM serial console via a fresh QEMU monitor? Not possible.

Instead, this helper is a placeholder: serial console of a running QEMU cannot
be reattached without a Unix socket. See serial_mux.py for the real approach.
"""
print("Use serial_mux.py: QEMU must be started with -serial unix:/home/Isaac/rk-vm/serial.sock,server")
