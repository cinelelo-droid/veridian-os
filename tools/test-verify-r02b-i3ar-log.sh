#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
v="$root/tools/verify-r02b-i3ar-log.sh"
tmpdir="$(mktemp -d /tmp/r02b-i3ar-v.XXXXXX)"
trap 'rm -rf "$tmpdir"' EXIT
pass=0; fail=0
expect_pass() { local n="$1"; shift; if "$@" >"$tmpdir/o" 2>"$tmpdir/e"; then pass=$((pass+1)); echo PASS "$n"; else fail=$((fail+1)); echo FAIL "$n"; cat "$tmpdir/e"; fi; }
expect_fail() { local n="$1"; shift; if "$@" >"$tmpdir/o" 2>"$tmpdir/e"; then fail=$((fail+1)); echo FAIL "$n expected reject"; else pass=$((pass+1)); echo PASS "$n rejected"; fi; }

# 1 Success correct
cat >"$tmpdir/ok.log" <<'LOG'
[R02BI3AF] frequency source selected source=hpet-calibrated frequency_hz=3700000000
[R02BI3A] AP progress deadlines honored clock=invariant-tsc logical_id=1 attempt_epoch=1 stage=Online
[R02BI3AR] OnlineAttempted logical=1 epoch=1
[R02BI3AR] OnlineCasAccepted logical=1 epoch=1
[R02BI3AR] AP transition accepted stage=Online logical=1
[R02BI2] AP online acknowledged logical_id=1
[SMP] AP Core 1 booted successfully.
LOG
expect_pass success-ok "$v" --log "$tmpdir/ok.log" --mode Success --expected-aps 1 --expected-mask 0x3

# 2 timeout then Online accepted (bad)
cat >"$tmpdir/late-ok.log" <<'LOG'
[R02BI3A] bootstrap timeout classified stage=PerCpuInitialized
KERNEL PANIC: terminal
[R02BI3AR] OnlineCasAccepted logical=1 epoch=1
LOG
expect_fail timeout-then-accept "$v" --log "$tmpdir/late-ok.log" --mode TerminalBeforeOnline

# 3 timeout then Online rejected (good)
cat >"$tmpdir/late-rej.log" <<'LOG'
[R02BI3A] bootstrap timeout classified stage=PerCpuInitialized
KERNEL PANIC: terminal
[R02BI3AR] OnlineAttempted logical=1 epoch=1
[R02BI3AR] OnlineCasRejected logical=1 state=Quarantined
[R02BI3AR] late transition rejected logical=1 target=Online
LOG
expect_pass timeout-then-reject "$v" --log "$tmpdir/late-rej.log" --mode TerminalBeforeOnline

# 4 stage=Online only in timeout text
cat >"$tmpdir/text-online.log" <<'LOG'
[R02BI3A] bootstrap timeout classified stage=Online elapsed_us=250000
KERNEL PANIC: terminal
LOG
expect_pass timeout-online-text "$v" --log "$tmpdir/text-online.log" --mode TerminalBeforeOnline
expect_fail success-from-timeout-text "$v" --log "$tmpdir/text-online.log" --mode Success --expected-aps 1

# 5 partial token
cat >"$tmpdir/partial.log" <<'LOG'
[R02BI3AF] frequency source selected source=hpet-calibrated
expected stage=Online
[R02BI3A] AP progress deadlines honored stage=Online
[R02BI2] AP online acknowledged logical_id=1
LOG
expect_fail partial-token "$v" --log "$tmpdir/partial.log" --mode Success --expected-aps 1

# 6 inverted ordering OnlineCasAccepted before OnlineAttempted
cat >"$tmpdir/inv.log" <<'LOG'
[R02BI3AF] frequency source selected source=hpet-calibrated
[R02BI3A] AP progress deadlines honored stage=Online
[R02BI3AR] OnlineCasAccepted logical=1 epoch=1
[R02BI3AR] OnlineAttempted logical=1 epoch=1
[R02BI2] AP online acknowledged logical_id=1
LOG
expect_fail inverted "$v" --log "$tmpdir/inv.log" --mode Success --expected-aps 1

# 7 terminal with honored (bad)
cat >"$tmpdir/term-honored.log" <<'LOG'
[R02BI3A] bootstrap timeout classified stage=PerCpuInitialized
[R02BI3A] AP progress deadlines honored stage=Online
KERNEL PANIC
LOG
expect_fail term-honored "$v" --log "$tmpdir/term-honored.log" --mode TerminalBeforeOnline

# 8 pre-init ok
cat >"$tmpdir/pre.log" <<'LOG'
[R02BI3AF] calibration rejected reason=calibration-unstable restore=verified; BSP-only before INIT
LOG
expect_pass preinit "$v" --log "$tmpdir/pre.log" --mode PreInitFallback

# 9 pre-init with attempt
cat >"$tmpdir/pre-ap.log" <<'LOG'
BSP-only before INIT
[R02BI2] AP attempt published logical_id=1
LOG
expect_fail pre-attempt "$v" --log "$tmpdir/pre-ap.log" --mode PreInitFallback

# 10 success with OnlineCasRejected
cat >"$tmpdir/suc-rej.log" <<'LOG'
[R02BI3AF] frequency source selected source=hpet-calibrated
[R02BI3A] AP progress deadlines honored stage=Online
[R02BI3AR] OnlineCasRejected logical=1
[R02BI2] AP online acknowledged logical_id=1
LOG
expect_fail success-reject "$v" --log "$tmpdir/suc-rej.log" --mode Success --expected-aps 1

# 11 timeout without panic
cat >"$tmpdir/no-panic.log" <<'LOG'
[R02BI3A] bootstrap timeout classified stage=PerCpuInitialized
LOG
expect_fail term-no-panic "$v" --log "$tmpdir/no-panic.log" --mode TerminalBeforeOnline

# 12 success missing honored
cat >"$tmpdir/no-hon.log" <<'LOG'
[R02BI3AF] frequency source selected source=hpet-calibrated
[R02BI2] AP online acknowledged logical_id=1
LOG
expect_fail no-honored "$v" --log "$tmpdir/no-hon.log" --mode Success --expected-aps 1

# 13 online ack on terminal
cat >"$tmpdir/term-ack.log" <<'LOG'
[R02BI3A] bootstrap timeout classified stage=PerCpuInitialized
KERNEL PANIC
[R02BI2] AP online acknowledged logical_id=1
LOG
expect_fail term-ack "$v" --log "$tmpdir/term-ack.log" --mode TerminalBeforeOnline

# 14 attempted without reject after terminal
cat >"$tmpdir/att-only.log" <<'LOG'
[R02BI3A] bootstrap timeout classified stage=PerCpuInitialized
KERNEL PANIC
[R02BI3AR] OnlineAttempted logical=1 epoch=1
LOG
expect_fail att-no-rej "$v" --log "$tmpdir/att-only.log" --mode TerminalBeforeOnline

printf '\n[R02BI3AR verifier tests] pass=%s fail=%s\n' "$pass" "$fail"
[[ "$fail" -eq 0 ]]
