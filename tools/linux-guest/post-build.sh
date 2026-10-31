#!/usr/bin/env bash
# board/veridian-ldd/post-build.sh — staged by tools/linux-guest/build.sh.
# Runs inside the Buildroot tree after the rootfs is assembled, before
# the cpio is packed (TARGET_DIR/HOST_DIR are Buildroot-provided env).
# Compiles the project-authored guest tool(s) statically with the
# just-built cross toolchain and checks the /init mode bits.
set -euo pipefail

[[ -n "${TARGET_DIR:-}" && -n "${HOST_DIR:-}" ]] || {
    echo "[LDD-POST] TARGET_DIR/HOST_DIR unset — must run under Buildroot" >&2
    exit 1
}

cc="$(ls "$HOST_DIR"/bin/*-buildroot-linux-*-gcc 2>/dev/null | head -n1)"
[[ -n "$cc" ]] || {
    echo "[LDD-POST] no cross gcc under $HOST_DIR/bin" >&2
    exit 1
}
echo "[LDD-POST] cross gcc: $cc"

# the 31-K2-named vsock probe (src/vsock-probe.c travels with this script)
"$cc" -static -O2 -Wall \
    -o "$TARGET_DIR/usr/bin/vsock-probe" \
    "$(dirname "$0")/src/vsock-probe.c"
echo "[LDD-POST] staged usr/bin/vsock-probe (static)"

# the ext-time-e2e advancing-time probe (src/time-probe.c travels with this
# script) -- FREESTANDING guest helper (no libc, no CRT): reads the clock
# twice per path (vDSO + raw syscall) proving advance at sane magnitude plus
# a nanosleep pair as tick-delivery proof; staged beside the vsock probe,
# invoked by the overlay /init pre-shell hook (and runnable as a
# park-forever init target without the --hook arg).
"$cc" -static -nostdlib -fno-builtin -fno-stack-clash-protection -no-pie -O2 -Wall \
    -o "$TARGET_DIR/usr/bin/time-probe" \
    "$(dirname "$0")/src/time-probe.c"
echo "[LDD-POST] staged usr/bin/time-probe (static freestanding)"

# optional: a prebuilt static vbridge daemon staged by the caller lands
# verbatim — absent today (no guest crate exists); the record says so.
if [[ -x "$(dirname "$0")/vbridge/vbridge" ]]; then
    install -m0755 "$(dirname "$0")/vbridge/vbridge" "$TARGET_DIR/usr/bin/vbridge"
    echo "[LDD-POST] staged usr/bin/vbridge"
else
    echo "[LDD-POST] vbridge absent — no guest crate in tree (recorded, not staged)"
fi

# the overlay /init must arrive executable
chmod 0755 "$TARGET_DIR/init" 2>/dev/null || true
echo "[LDD-POST] init mode: $(stat -c '%a %n' "$TARGET_DIR/init" 2>/dev/null || echo MISSING)"
