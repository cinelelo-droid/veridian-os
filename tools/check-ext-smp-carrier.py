#!/usr/bin/env python3
"""Derive concurrency evidence from the verbatim carrier, never add marks."""
import hashlib
import pathlib
import re
import sys

path = pathlib.Path(sys.argv[1])
raw = path.read_bytes()
text = raw.decode()
# Kernel timeout records can interrupt the VMM's multi-syscall line output.
# Remove only that known diagnostic record, joining its interrupted fragments.
clean = re.sub(r"\[SCHED\] IPC_TIMEOUT_LAPSED[^\n]*\n", "", text)
assert "ext-smp-concurrency FAIL" not in clean, "persona aborted"
idle = re.search(r"concurrency AP idle: cpuhp=5 child-ready=1 halted=1 ap-rip=(0x[0-9a-f]+) bsp-rip=(0x[0-9a-f]+)", clean)
assert idle, "no checked child-ready AP HLT"
wake = re.search(r"concurrency ICR: sender=0 raw=0x1000000000000fd targets=0x2 shorthand=0 dest=1 other-parked=0x2", clean[idle.end():])
assert wake, "no targeted ordinary IPI to an AP still at the HLT fence"
wake_at = idle.end() + wake.start()
accepted = clean.find("concurrency inject: target=1 event=Fixed(253) accepted=true", wake_at)
assert accepted >= 0, "wake claim not accepted on AP"
assert "concurrency futex wake: source=0 count=1 rc-checked=1" in clean[accepted:], "no checked futex waiter wake"
handoffs = re.findall(r"concurrency handoff: source=(\d) iteration=(\d+) count=(\d+) lock=1 page=0x6000000", clean)
expected = [(str(i % 2), str(i // 2 + 1), str(i + 1)) for i in range(48)]
assert handoffs == expected, "handoffs must be exactly 48 alternating checked acquisitions"
events = re.findall(r"concurrency exit: seq=(\d+) source=(\d) exit=Io \{ port: 1287, size: 4, write: true, value: (\d+) \}", clean)
locks = [(int(seq), int(cpu), int(value)) for seq, cpu, value in events if 0x10000 <= int(value) <= 0x180001]
assert [(cpu, value) for _, cpu, value in locks] == [(i % 2, ((i // 2 + 1) << 16) | (i % 2)) for i in range(48)], "hardware source/value handoffs disagree"
assert all(a[0] < b[0] for a, b in zip(locks, locks[1:])), "exit sequence must advance"
assert "ext-smp-concurrency PASS page=06000000 bsp=24 ap=24 handoffs=48 cpu0=0 cpu1=1" in clean
assert "concurrency door final: verified=1 handoffs=48 bsp-writes=24 ap-writes=24 page=0x6000000" in clean
census = re.search(r"concurrency backend census: total=(\d+) bsp=(\d+) ap=(\d+) polls=excluded entry-failures=excluded", clean)
assert census, "no actual backend census"
total, bsp, ap = map(int, census.groups())
assert total == bsp + ap and min(bsp, ap) > 0
assert "warm-attempts=0 warm-commits=0 warm-restarts=0 warm-refused=0" in clean
assert "exiting; teardown via SYS_PROCESS_EXIT" in clean
assert "mode=5" not in clean[wake_at:] and "mode=6" not in clean[wake_at:], "warm INIT/SIPI after wake"
print(f"carrier={path}")
print(f"sha256={hashlib.sha256(raw).hexdigest()}")
print(f"backend-exits={total} bsp={bsp} ap={ap}; empty HLT polls and failed entries excluded")
print(f"AP-idle-rip={idle.group(1)} BSP-user-rip={idle.group(2)}")
print(f"handoffs=48 BSP=24 AP=24 hardware-source-switches=47 seq-first={locks[0][0]} seq-last={locks[-1][0]}")
print("PASS: cpuhp -> child futex park -> real HLT -> destination-1 IPI -> AP acceptance -> futex wake -> shared spinlock census")
