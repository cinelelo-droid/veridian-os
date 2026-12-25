#!/usr/bin/env python3
"""Host side of `check-boot-smoke.sh --net`: an HTTP server and a UDP echo
on loopback (the guest reaches them at 10.0.2.2 through QEMU's SLIRP).

Usage: net-probe-host.py READY_FILE
Writes shell assignments (ports, expected sizes and CRCs) to READY_FILE,
then logs every request to stdout until killed.
"""
import http.server
import os
import socket
import sys
import threading
import zlib

SMALL = b"VERIDIAN-NET-OK line one\nline two \xc3\xa9\x1b[31m control\nlast line\n"
# Bigger than the guest's 4 KiB receive window several times over.
BIG = b"".join(b"%05d the quick brown fox jumps over the lazy dog\n" % i for i in range(400))
FILES = {"/file": SMALL, "/big": BIG, "/empty": b""}


class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.0"

    def do_GET(self):
        if self.path == "/short":
            # Promises more than it sends: the client must notice.
            self.send_response(200)
            self.send_header("Content-Length", "100")
            self.end_headers()
            self.wfile.write(b"only this\n")
            return
        body = FILES.get(self.path)
        self.send_response(200 if body is not None else 404)
        body = b"no such file\n" if body is None else body
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, fmt, *args):
        print("http", fmt % args, flush=True)


def udp_echo(sock):
    while True:
        data, peer = sock.recvfrom(2048)
        print("udp", data, flush=True)
        sock.sendto(b"echo:" + data, peer)


def main():
    httpd = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    udp = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    udp.bind(("127.0.0.1", 0))
    # A port nothing listens on: bound, never accepted, then released.
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        closed = s.getsockname()[1]
    threading.Thread(target=udp_echo, args=(udp,), daemon=True).start()
    ready = sys.argv[1]
    with open(ready + ".tmp", "w") as f:
        f.write(f"net_http={httpd.server_address[1]}\n")
        f.write(f"net_udp={udp.getsockname()[1]}\n")
        f.write(f"net_closed={closed}\n")
        for name, data in (("small", SMALL), ("big", BIG)):
            f.write(f"net_{name}_sum='{len(data)} bytes, crc32={zlib.crc32(data):08x}'\n")
    os.replace(ready + ".tmp", ready)
    httpd.serve_forever()


if __name__ == "__main__":
    main()
