# e2e-vfs-storage -- sustained VFS + tmpfs + virtio-blk + program-execution

Lane: functional-development (`e2e-vfs-storage`), heals land `corr-e2e-vfs`.
Base: `origin/wave1-integration` tip `398b816a5`.
Vehicle: `tools/run-userland-tcg.sh --e2e-vfs --timeout 3600` (QEMU TCG,
COM1 FIFO injection, marker-gated; `--repeat` for stateful defects).

## Harness

`--e2e-vfs` stages three corrupt `user-*.elf` DATA members beside the
manifest (bad-magic `user-corrupt.elf`, short `user-tiny.elf`,
phdr-past-EOF `user-phdr.elf`), appends `,uart-claim-mirror` to the
kernel feature set (deduped), and -- after the stock U7 chain -- injects
the W1-W10 sustained-use block. Every leg gates on the next
`veridian> ` prompt, never wall-clock. CHAIN_E2E (16 markers) +
ORDER_PAIRS_E2E (5 pairs) gate the evidence; verdict + census cells
report `[E2E]` rows.

W-block legs:

* W1 write/cat/overwrite/append cycle on `tmp:w1` -- truncate-recreate
  must not surface the pre-truncate tail; append lands at post-write
  len (SEEK_END).
* W2 many small writes -- 64 appends of 2B across two `for` bodies.
* W3 chunk-spanning file -- appends push `tmp:big` to the 8192B cap;
  the tail appends refuse `file-too-large`; `cat` streams all 8KiB.
* W4 populated `ls`, tmpfs staging, `source` + the `ATTR_EXEC` gate
  (refuses until `chmod +x`, then runs).
* W5 `run` legs + session-admission probes -- `bulkread` (parked,
  epochs-held), `fsbind` (exits holding two leaked sessions),
  `fsprobe` (admission read-out).
* W6 8-file pool bound -- the ninth CREATE is typed; a freed slot
  re-admits (generation bump = fresh content).
* W7 EOF edges -- empty `touch`, boundary reads.
* W8 interleaved blk reads while tmpfs writes land (`hello.txt`,
  `multisector.bin`, `about.txt`).
* W9 missing/corrupt exec -- `run corrupt|tiny|phdr|missing` are the
  typed `malformed`/`no-such-program` refusals, never a crash.
* W10 spawn-pool exhaustion + recovery -- `run echo` hits the typed
  `pool-exhausted` bound; `kill` + retry proves sweep+acquire.

## Healed defects

| id | sev | defect | heal | site |
|----|-----|--------|------|------|
| F-E2E-VFS-1 | m | CONSOLE_OP_READ drained only the IRQ-fed rx ring; an injected byte whose UART IRQ was masked/retired sat in the hardware FIFO forever -- the in-domain evidence client polled its full 2^22 bound holding the console epoch while the shell HELLOed `busy`: a boot wedge | READ drains the hardware FIFO on an empty ring | `console/src/main.rs` |
| F-E2E-VFS-2 | m | n-U-2's claimed-UART held-ring diversion permanently gated all SYS_PRINT once the console domain took its permanent COM1 grant -- scripted marker-gated evidence went blind for the rest of the boot | `uart-claim-mirror` kernel feature: keeps `[uart] claimed|released` markers, mirrors prints through the claim; default build byte-identical; runner opts in only under `--e2e-vfs` | `kernel/src/serial.rs`, `kernel/Cargo.toml`, `tools/run-userland-tcg.sh` |
| F-E2E-VFS-3 | M | ipc-fase5's absolute-R15 redefinition turned `ipc_deadline_after(0)` from "unbounded" into "deadline = now" -- every D3 NEXT pull armed a born-expired deadline, lapsed on entry (`IPC_TIMEOUT_LAPSED deadline==now`), no stream word ever landed: VFS mount could never complete (`FAIL reason=mount`), fetch `read-empty`, and each lapsed call left a stale `-1` send delivered to the provider door | `budget_us == 0` maps to R15=0 (the unarmed operand); positive budgets unchanged | `libveridian/src/syscalls.rs` |
| F-E2E-VFS-4 | n | every user/fetch FAIL arm `park()`ed the domain -- `wait pid=` never returned and the COM1 injection chain died behind a failed demo | FAIL arms print `[FETCH] exit` then `process_exit()` | `user/fetch/src/main.rs` |

Also in lane: `shell/src/main.rs` `pm_err_tag` split -- `cmd_run`'s ERR
arm emits `leg run-<tag>: PASS` for the typed refusal classes
(malformed/no-such-program/pool-exhausted), giving the corrupt/missing
exec legs their pair markers.

## Evidence

`kernel/logs/e2e-vfs-storage/track-u7-userland-tcg.log` -- the committed
run: `[D1] VFS mount ok`, `hello.txt`/`multisector.bin`/`about.txt`
blk reads, all CHAIN_E2E markers + order pairs, `[FETCH] exit`
recovery. Sidecar `kernel/logs/solo-integration/e2e-vfs-storage.cmd.txt`
carries the exact invocation + gate tails.

Ledger: `docs/tracku/AUDIT_FINDINGS.md` section `e2e-vfs-storage` --
`| F-E2E-VFS-1..4 | ... | e2e-vfs-storage | corr-e2e-vfs | MERGED |`.

## Gates

```
cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<clone> \
  CARGO_TARGET_DIR=/tmp/cargo-target-<you> \
  cargo test --manifest-path <clone>/kernel/tests/r01a-host/Cargo.toml \
  --lib r_e2e_vfs_storage
bash tools/check-abi-freeze.sh
```

Known ambient residuals (not healed in this lane): `[init] ERROR:
Retyping MMIO to IoMem failed!` (Phase 7 Part 4) and fetch's vfs-door
`open err -1` fall through to the honest tmpfs `read-empty` FAIL --
both recorded for follow-up lanes.
