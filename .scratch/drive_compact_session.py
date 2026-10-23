# Lane-02 compact evidence driver: boot the storage-d2 image in QEMU
# with a TCP serial chardev, wait for the VFS self-test to park, then
# type the compact verb sequence into the shell — verbatim serial
# capture lands in the -LogFile the chardev writes.
import socket, sys, time

PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 59420
LOG = sys.argv[2] if len(sys.argv) > 2 else "compact-session.commands.txt"

STEPS = [
    # (send, wait-substring, timeout_s)
    ("ls", "scratch.bin", 90),
    ("touch ci.txt 10", "created", 60),
    ("write ci.txt CI-DATA-01", "bytes at offset 0", 60),
    ("cp ci.txt ci2.txt", "ci2.txt", 90),
    ("rm ci.txt", "removed", 60),
    ("df", "allocated tail: 8", 60),
    ("compact", "reclaimed 1", 120),
    ("df", "allocated tail: 7", 60),
    ("cat ci2.txt", "CI-DATA-01", 60),
    ("rm ci2.txt", "removed", 60),
    ("df", "allocated tail: 6", 60),
]

def main():
    s = socket.create_connection(("127.0.0.1", PORT), timeout=30)
    s.settimeout(2)
    buf = b""
    transcript = open(LOG, "wb")
    def pump(seconds):
        nonlocal buf
        end = time.time() + seconds
        while time.time() < end:
            try:
                chunk = s.recv(4096)
                if chunk:
                    buf += chunk
                    transcript.write(chunk)
                    transcript.flush()
            except socket.timeout:
                pass
    # Boot + vfs self-test: wait for the shell prompt OR the
    # self-test's delete-busy marker; the blk driver parks right after
    # it so no remount window eats a verb.
    deadline = time.time() + 900
    while time.time() < deadline:
        pump(2)
        if b"veridian> " in buf or b"delete-busy" in buf:
            break
    transcript.write(b"\n====DRIVER: starting verb sequence====\n")
    transcript.flush()
    results = []
    for cmd, want, tmo in STEPS:
        # drain then send
        pump(1)
        mark = len(buf)
        s.sendall(cmd.encode() + b"\r")
        end = time.time() + tmo
        ok = False
        while time.time() < end:
            pump(1)
            if want.encode() in buf[mark:]:
                ok = True
                break
        results.append((cmd, ok))
        transcript.write(("\n====DRIVER: %r -> %s====\n" % (cmd, "OK" if ok else "TIMEOUT")).encode())
        transcript.flush()
        pump(2)
    transcript.write(b"\n====DRIVER: summary====\n")
    for cmd, ok in results:
        transcript.write(("%-24s %s\n" % (cmd, "OK" if ok else "TIMEOUT")).encode())
    transcript.flush()
    pump(4)
    transcript.close()
    s.close()
    bad = [c for c, ok in results if not ok]
    print("VERDICT:", "PASS" if not bad else "FAIL", bad)
    sys.exit(0 if not bad else 1)

main()
