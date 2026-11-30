from vm import VM
v = VM()
try:
    v.boot_to_root()
    print("[NET1]", v.run("curl -sS -o /dev/null -w 'geo=%{http_code} %{speed_download}B/s %{time_total}s' --max-time 40 https://geo.mirror.pkgbuild.com/core/os/x86_64/core.db", timeout=90)[-200:])
    print("[NET2]", v.run("curl -sS -o /dev/null -w 'host=%{http_code} %{speed_download}B/s %{time_total}s' --max-time 30 http://10.0.2.2:8899/core.db", timeout=60)[-200:])
    print("[NET3]", v.run("curl -sS -o /dev/null -w 'rack=%{http_code} %{speed_download}B/s %{time_total}s' --max-time 40 https://mirror.rackspace.com/archlinux/core/os/x86_64/core.db", timeout=90)[-200:])
finally:
    v.close()
