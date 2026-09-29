# REV-W2-I3B-KVM-INTEL — hostile independent review of `w2-i3b-kvm-intel`

Lane under review: `feat/w2-i3b-kvm-intel` @ `c04b16e8` (PR #35), base
`a6ddd2b5` (`origin/wave1/integration`). Claim: KI-7, the I.3B
re-attempt's Intel half — "I.3B multi-AP KVM matrix (WS4-CANON-1 + T1
storm)" executed on nested-VMX KVM Intel (Xeon Platinum 8559C), with
findings d-W2I3B-1 FIXED / d-W2I3B-2 DISCLOSED / d-W2I3B-3 DISCLOSED.

**Verdict: REVISE — 0c/0M/1m/2n.** The evidence is genuine and honestly
labeled — every verdict re-derived and both legs re-executed — but the
d-W2I3B-2 disclosure mis-classifies a fixable kernel-side defect.

## Method (independent, none trusting the lane's own asserts)

1. **Committed-serial re-verification**: the strict verifier
   (`tools/verify-r02bi3ar2-log.sh`) was re-run against all 18
   committed serials — the same contract the lane's verify.txt files
   assert, re-derived from the raw logs:

   | Leg | Command | Result |
   |---|---|---|
   | `smp2/run01..05` | `--mode Success --expect-aps 1 --expect-mask 0x3` | `PASS: R2 Success aps=1 mask=0x3` **5/5** |
   | `smp4/run01..05` | `--mode Success --expect-aps 3 --expect-mask 0xf` | `PASS: R2 Success aps=3 mask=0xf` **5/5** |
   | `storm-smp4/run01..05` | `--expect-aps 3 --expect-mask 0xf` | `FAIL: forbidden: KERNEL PANIC` **5/5** — verbatim vs verify.txt; storm verdict precedes the panic in-file |
   | `env-gate/smp{2,4}-run01` | Success mode | `FAIL: expected exactly 1 final online mask marker, found 0` — confirms BSP-only fail-closed, no AP online |

2. **Independent KVM re-execution on this host** (the same box:
   `/dev/kvm` rw, vmx ×16, QEMU 6.2.0, OVMF 4M — ACL-granted
   `u:ubuntu:rw`):

   - `tools/run-w2-i3b-kvm.sh --run-root /tmp/rev-w2i3b-rerun
     --features r02b-i3ar2-linearizable --smp 4 --cpu
     Icelake-Server-v5,+invtsc --timeout 90` → exit 124; strict
     verifier on the fresh serial: **`PASS: R2 Success aps=3
     mask=0xf`** — per-AP ordered quadruples, `frequency source
     selected source=hpet-calibrated` (median_hz=2404224970, fresh
     calibration), zero panic. The committed multi-AP evidence is
     genuine.
   - Same runner with `--features
     r02b-i3ar2-linearizable,bringup-self-tests,r01s-alloc-storm` →
     fresh serial: `[R01S] alloc storm: PASS cpus=4 claims=32 all
     distinct`, then **`KERNEL PANIC` at
     `kernel/src/syscall/mod.rs:7519` — `self-test CSpace root
     allocation: "failed to allocate bootstrap untyped memory"`**.
     d-W2I3B-2 reproduces deterministically, verbatim, on my own
     execution — not fabricated, storm verdict genuinely earlier.

3. **Source verification**:
   - d-W2I3B-1: `#[cfg(feature = "pci")]` sits directly on the
     `if let Some(table) = mcfg` persist block (main.rs); `mod pci` is
     gated at main.rs:26-27; `r02b-i3ar2-linearizable` maps only to
     `r02b-i3af-hpet-tsc-calibration` (no `pci` — feature graph
     verified), so the ungated base call was a real E0433.
     `cargo check -p veridian-kernel --target x86_64-unknown-none
     --features r02b-i3ar2-linearizable` on this head: **clean**.
     `mcfg` still feeds `boot_resource_hints` on all profiles — no
     collateral.
   - `.gitignore`: un-ignore is exactly
     `!kernel/logs/w2-i3b-kvm-intel/**/*.log` with
     build-stage/esp/ovmf/target re-ignored under it
     (`git check-ignore` verified). No other dir re-admitted.
   - `tools/run-w2-i3b-kvm.sh`: fail-closed probe (`/dev/kvm` rw +
     `vmx` → else exit 3 "authored-run-ready-parked"); the only
     `-accel` literal is `kvm` — no TCG arm exists, so the TCG bound
     is structurally respected; cmd.txt records
     `backend=nested-VMX-KVM-Intel`, `carrier_cpu`, `command`, exit
     statuses verbatim — my re-run produced the same sidecar shape.
   - Evidence classes: all 15 named-model sidecars carry
     `carrier_cpu=Icelake-Server-v5,+invtsc`; env-gate sidecars carry
     `carrier_cpu=host,migratable=off`. Nothing rounds the Icelake
     accommodation to `host`; the lane doc's class section is honest.
   - Census: **18 runs / 53 files** (18 `.log`, 18 `.cmd.txt`, 17
     `.verify.txt` — isolation carries no verify.txt). The mission
     brief's "23 committed logs" is a miscount; the lane's own doc
     reports rep counts accurately.

4. **Host suite** (lane head, `/tmp`,
   `RUST_MIN_STACK=16777216`): 6793 pass / 150 fail — every red is in
   the lane-head census class (`recount_cells`, `kernel_src_recount`,
   `evidence_and_bookkeeping` drift pins from prior lanes); all 7
   `r_w2_i3b_kvm_intel` pins green. No non-census failure.
   `tools/check-abi-freeze.sh`: PASS rc=0.

## FINDINGS

**F-W2I3B-REV-1 (m) — d-W2I3B-2 is a fixable kernel-side suite defect;
disclosure-without-corr under-sells it.**

The lane discloses the deterministic panic but files it as
disclosed-and-done. The defect is real, kernel-side, and fixable:
`run_bringup_self_tests` (main.rs:113) runs nine members; the fifth,
`cspace_dispatch_self_test` (syscall/mod.rs:7484), calls
`create_process_root_cspace()` → `RootCspaceProfile::SystemManager` —
per the lane doc ~7 order-10 buddy blocks (≈28 MiB) against the 256
MiB fixture's already-drained pool, with **no free path** between
members. `PMM.lock().allocate(BOOTSTRAP_UNTYPED_ORDER)` → `None` →
`expect` → panic, verbatim:

```
║ Location: kernel/src/syscall/mod.rs:7519: 57
║ Message:  self-test CSpace root allocation: "failed to allocate bootstrap untyped memory"
```

It is **not** an env bound (d-W2I3B-3 is): the failure is deterministic
on the committed `bringup-self-tests` feature combo on any carrier —
isolation run reproduces it without the storm (verified), and my own
storm re-execution reproduces it. It permanently reds the strict
verifier (`FAIL: forbidden: KERNEL PANIC`) for every future lane that
enables the suite — the next I.x leg needing `bringup-self-tests`
inherits a guaranteed panic. The lane's "touching cap accounting would
perturb the pinned surface" argument is fair for an in-lane fix — but
the correct disposal is a **corr lane** (fix-in-corr), not defer to
wave 3: candidate fixes are self-test-scoped (Minimal-profile root, or
an explicit teardown/free of test roots between members) — neither
touches the pinned production surface the tests guard.

Recommended corr shape (pinned expected-red in
`defect_m_w2i3b_rev1_selftest_systemmanager_root`):
`cspace_dispatch_self_test` no longer calls
`create_process_root_cspace()` — a Minimal root or a teardown in-corr
closes it.

**F-W2I3B-REV-2 (n) — env-gate `verify.txt` provenance drift.** The 15
passing/storm reps carry verbatim strict-verifier output in
`*.verify.txt`; the two env-gate reps carry hand-authored records
(`class:`/`absent:` fields — no verifier mode fits BSP-only). Content
is honest and self-labeled, but the filename convention implies
verifier provenance; name the format or the authoring tool.

**F-W2I3B-REV-3 (n) — sidecar ESP-dir name reuse.** `smp4`/`storm`
cmd.txt files record `-drive …,file=fat:rw:target/w2-i3b-runroot/
esp-smp2` and `…/esp-nostorm` — reused ESP path names, cosmetic only;
`command=` still records the verbatim invocation.

## SOUND summary

Every primary claim verified: 10/10 multi-AP strict-PASS re-derived
*and* re-executed fresh on this host; storm verdict-before-panic
ordering on all 5 reps; env-gate `ZeroDenominator`→BSP-only verbatim;
isolation storm-exoneration supported; evidence classes honest;
d-W2I3B-1 fix correct with zero collateral; harness fail-closed and
TCG-bound; .gitignore scoped; host-suite reds confined to the
lane-head census class. The lane's evidence integrity is clean — the
single actionable issue is the d-W2I3B-2 classification: **fix-in-corr
recommended over defer-to-wave-3.**

Review pins: `kernel/tests/r01a-host/src/r_rev_w2_i3b_kvm_intel.rs`
(census, strict-contract re-derivation, class/TCG/gitignore, d-W2I3B-1
fix-shape, F-1 expected-red defect pin, bookkeeping — 9 tests).
Gates: verbatim tails in
`kernel/logs/solo-integration/rev-w2-i3b-kvm-intel.cmd.txt`.

## Corrective addendum — `corr/w2-i3b-kvm-intel`

Per-finding closure on this corrective head:

| Finding | Closure |
|---|---|
| F-W2I3B-REV-1 (m, kernel defect) | **Closed at source, both recommended shapes.** `cspace_dispatch_self_test` now allocates a **Minimal** root via `create_minimal_root_cspace()` (self CNode + one order-10 bootstrap Untyped — everything the CNode-syscall exercise needs) instead of a SystemManager grant set (~7 order-10 ≈28 MiB), and the suite gains the missing free path: both disposable test roots take an explicit `destroy_cspace` teardown — `test_ioport_recompute`'s SystemManager root after its managed thread is deleted (it keeps the grant-set profile because the exercise needs its IoPort cap; its ~28 MiB now returns to the PMM instead of leaking across members), and the dispatcher test's Minimal root after the previous root is restored. The teardown is the production exit path (`destroy_cspace_on_exit`) — PmmOwned untypeds freed, Foreign kept. Re-executed under nested-VMX KVM on this host: `bringup-self-tests` (selftest-nostorm) AND `+r01s-alloc-storm` (selftest-storm) both run to completion — `[R01S] alloc storm: PASS cpus=4 claims=32 all distinct` → `[T8b] IoPort revocation recompute: PASS` → `[SYSCALL] CSpace dispatcher self-test passed` (the panic site) → `[IPC] All self-tests passed` → A2 PASS `pmm_before == pmm_after` → `[B012] exit-status table: PASS` → `VeridianOS Phase V: Userland Transition`. Zero `KERNEL PANIC`/`panic at` markers; the expected-red pin `defect_m_w2i3b_rev1_selftest_systemmanager_root` goes green. Surfaced by the fix (disclosed, non-fatal): A1 `vspace destroy: FAIL reason=vspace incarnation unknown` — preexisting F-MEM-REV-1-1 fail-closed gate vs `create_new_vspace`'s unregistered root, masked on every prior `bringup-self-tests` leg by the panic. |
| F-W2I3B-REV-2 (n) | **Closed.** Both env-gate `verify.txt` records carry a `provenance: hand-authored` line naming the class/absent field-record format — the filename no longer implies strict-verifier output; content unchanged. |
| F-W2I3B-REV-3 (n) | **Closed.** The 13 committed cmd.txt sidecars that record leg-shared/reused ESP dir names (smp4×5 + env-gate×2 → `esp-smp2`, storm×5 → `esp-storm`, isolation → `esp-nostorm`) each carry a `note=esp-dir-name-reuse` line; `command=` stays the verbatim invocation. Additive edits only. |

Corr conventions: pins at `kernel/tests/r01a-host/src/r_corr_w2_i3b_kvm_intel.rs` (8 tests); `pub mod r_corr_w2_i3b_kvm_intel;` at lib.rs END + sorted MODS/ROWS admits; TRACK-U END row (census 453→454); sidecar `kernel/logs/solo-integration/corr-w2-i3b-kvm-intel.cmd.txt`; doc `docs/tracku/CORR_W2_I3B_KVM_INTEL.md`. Kernel diff is `kernel/src/syscall/mod.rs` only (Minimal profile + two `destroy_cspace` teardowns); no ABI drift (`tools/check-abi-freeze.sh` rc=0).
