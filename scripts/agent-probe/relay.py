#!/usr/bin/env python3
"""Unix-socket relay to the cache, optionally through an HTTP CONNECT proxy.

Bazel's --remote_proxy accepts only a Unix domain socket (Bazel 9.3.3 help:
"Currently this flag can only be used to configure a Unix domain socket").
Sandboxes that allow egress only through an HTTP proxy need this relay:
Bazel -> unix socket -> (CONNECT via proxy | direct TCP) -> cache:443.
TLS stays end to end: the relay copies bytes and never terminates TLS.

usage: relay.py <socket-path> <host> <port> [proxy-url]
"""
import os, socket, sys, threading
from urllib.parse import urlparse


def open_upstream(host, port, proxy):
    if not proxy:
        return socket.create_connection((host, port), timeout=15)
    u = urlparse(proxy if "://" in proxy else "http://" + proxy)
    s = socket.create_connection((u.hostname, u.port or 80), timeout=15)
    req = f"CONNECT {host}:{port} HTTP/1.1\r\nHost: {host}:{port}\r\n"
    if u.username:
        import base64
        cred = base64.b64encode(f"{u.username}:{u.password or ''}".encode()).decode()
        req += f"Proxy-Authorization: Basic {cred}\r\n"
    s.sendall((req + "\r\n").encode())
    buf = b""
    while b"\r\n\r\n" not in buf:
        chunk = s.recv(4096)
        if not chunk:
            raise OSError("proxy closed during CONNECT")
        buf += chunk
    status = buf.split(b"\r\n", 1)[0].decode(errors="replace")
    if " 200" not in status:
        raise OSError(f"proxy refused CONNECT: {status}")
    return s


def pipe(a, b):
    try:
        while True:
            d = a.recv(65536)
            if not d:
                break
            b.sendall(d)
    except OSError:
        pass
    finally:
        for x in (a, b):
            try:
                x.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass


def main():
    path, host, port = sys.argv[1], sys.argv[2], int(sys.argv[3])
    proxy = sys.argv[4] if len(sys.argv) > 4 else ""
    if os.path.exists(path):
        os.unlink(path)
    srv = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    srv.bind(path)
    srv.listen(64)
    while True:
        c, _ = srv.accept()
        try:
            up = open_upstream(host, port, proxy)
            up.settimeout(None)
        except OSError as e:
            sys.stderr.write(f"relay: {e}\n")
            c.close()
            continue
        threading.Thread(target=pipe, args=(c, up), daemon=True).start()
        threading.Thread(target=pipe, args=(up, c), daemon=True).start()


if __name__ == "__main__":
    main()
