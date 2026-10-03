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

# the w16-pf-delivery probe (src/pf-probe.c travels with this script)
"$cc" -static -O2 -Wall \
    -o "$TARGET_DIR/usr/bin/pf-probe" \
    "$(dirname "$0")/src/pf-probe.c"
echo "[LDD-POST] staged usr/bin/pf-probe (static)"

# the w19-rng-bind hwrng demand probe (src/rng-probe.c travels with
# this script) -- raw-COM1 emit like pf-probe.
"$cc" -static -O2 -Wall \
    -o "$TARGET_DIR/usr/bin/rng-probe" \
    "$(dirname "$0")/src/rng-probe.c"
echo "[LDD-POST] staged usr/bin/rng-probe (static)"

# the w21-console-open console-binding census (src/con-probe.c
# travels with this script) -- raw-COM1 emit like pf-probe.
"$cc" -static -O2 -Wall \
    -o "$TARGET_DIR/usr/bin/con-probe" \
    "$(dirname "$0")/src/con-probe.c"
echo "[LDD-POST] staged usr/bin/con-probe (static)"

# the w21-cf9-reset native-door writer (src/cf9rst.c travels with
# this script) -- ioperm+outb on 0xCF9 / 0x64, invoked by the leg's
# staged scripts at the interactive shell.
"$cc" -static -O2 -Wall \
    -o "$TARGET_DIR/usr/bin/cf9rst" \
    "$(dirname "$0")/src/cf9rst.c"
echo "[LDD-POST] staged usr/bin/cf9rst (static)"

# the w24-guest-tick jiffies/sleep probe (src/tick-probe.c travels
# with this script) -- raw-COM1 emit like the other probes.
"$cc" -static -O2 -Wall \
    -o "$TARGET_DIR/usr/bin/tick-probe" \
    "$(dirname "$0")/src/tick-probe.c"
echo "[LDD-POST] staged usr/bin/tick-probe (static)"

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
