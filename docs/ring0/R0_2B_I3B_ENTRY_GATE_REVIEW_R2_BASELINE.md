# R0.2B-I.3B entry-gate re-review — R2 baseline

Status: **HOLD — I.3B remains NOT STARTED on the current `solo-integration` baseline.**

This is a gate re-review only. It neither implements nor authorizes I.3B. The
previous rejection (`docs/ring0/R0_2B_I3B_ENTRY_GATE_REVIEW.md`) was issued
against a pre-R2 baseline; R0.2B-I.3A-R2 (linearizable post-INIT admission) has
since landed in-tree. This memo re-derives each original rejection criterion
against `solo-integration` at the time of review.

---

## 1. Baseline

| Item | Value |
|---|---|
| Branch | `solo-integration` |
| Review head | `b8f35f0` (Phase 7.5 D1 storage) |
| Original rejection | `docs/ring0/R0_2B_I3B_ENTRY_GATE_REVIEW.md` |
| R2 implementation | in-tree behind `r02b-i3ar2-linearizable` |
| I.3B branch | `r02b-i3b-logical-topology` (code-complete, sealed) |

The R2 code is present in the worktree:

* `kernel/src/arch/x86_64/bootstrap_slot.rs:478` — `EpochStateWord` (56-bit attempt epoch + 4-bit state + 4-bit terminal cause).
* `kernel/src/arch/x86_64/bootstrap_slot.rs:715` — `ApBootstrapControlR2` struct.
* `kernel/src/arch/x86_64/bootstrap_slot.rs:950` — `arbitrate_deadline_expiry` method.
* `kernel/src/arch/x86_64/bootstrap_slot.rs:1004` — `help_commit_chain` method.
* `kernel/src/arch/x86_64/smp.rs:1393` — R2 BSP path doc-comment; `smp.rs:1648` calls `arbitrate_deadline_expiry`.
* `kernel/src/arch/x86_64/smp.rs:1416` — `[R02BI3AR2] bootstrap clock unavailable error=...; BSP-only before INIT` marker.
* `kernel/src/arch/x86_64/smp.rs:1719` / `2239` — `help_commit_chain` calls with bounded helping.
* `kernel/src/arch/x86_64/smp.rs:248` — `Err(ClockError::MissingInvariantTsc)` return from TSC probe.
* `kernel/Cargo.toml:119` — feature `r02b-i3ar2-linearizable = ["r02b-i3af-hpet-tsc-calibration"]`.
* `kernel/Cargo.toml:96` — feature `storage-d1 = ["pci-program"]` (D1 dependency chain).
* `kernel/Cargo.toml:133` — `sha2` with `features = ["force-soft"]` preserved.

---

## 2. Original rejection criteria vs. current evidence

The original rejection (`R0_2B_I3B_ENTRY_GATE_REVIEW.md` section 11) listed the
actual blocker as:

> Reproducible modern I.3A-F post-INIT timeout and insufficient late-Online
> containment evidence.
> Corrective prerequisite: Close I.3A-R with stable production I.3A-F/fault
> matrix.

R2 is the I.3A-R corrective. The questions for this re-review are therefore:

1. Is R2 present in the current baseline?
2. Can the R2 verifier contract be reproduced sandbox-side?
3. Is fresh multi-AP runtime evidence available for the current head?
4. Are the production regression gates still satisfied?

| Criterion | Original finding | Current evidence | Status |
|---|---|---|---|
| R2 code present in baseline | Missing | `bootstrap_slot.rs:715` (`ApBootstrapControlR2`), `bootstrap_slot.rs:950` (`arbitrate_deadline_expiry`), `bootstrap_slot.rs:1004` (`help_commit_chain`), `smp.rs:1648`/`1719`/`2239` (call sites), `Cargo.toml:119` (feature) | SATISFIED |
| R2 compile gate | N/A | `cargo build -p veridian-kernel --target x86_64-unknown-none --features r02b-i3ar2-linearizable` exits 0; sidecar `e1-r2-baseline-builds.cmd.txt` | SATISFIED |
| Host invariant regressions | N/A | `r01a-host` 931 passed; 0 failed; 19 ignored (doc-tests 19/0); sidecar `e1-r2-baseline-host.cmd.txt` | SATISFIED |
| Component manifest tests | N/A | `phase5-component-manifest` 271+453 passed; 0 failed; sidecar `followup-component-platform.cmd.txt` | SATISFIED |
| Platform adapter tests | N/A | `phase5-platform-adapters` 1109 passed; 0 failed; sidecar `followup-component-platform.cmd.txt` | SATISFIED |
| R2 verifier contract | N/A | `tools/test-verify-r02bi3ar2-log.sh` 16/16 PASS; sidecar `e1-r2-baseline-verifier.cmd.txt` | SATISFIED |
| TCG fail-safe behaviour | N/A | QEMU/TCG boot with `r02b-i3ar2-linearizable` reaches `[R02BI3AR2] bootstrap clock unavailable error=MissingInvariantTsc; BSP-only before INIT` (`smp.rs:1416`); sidecar `e1-r2-baseline-tcg-smoke.cmd.txt` | SATISFIED (fail-safe proven) |
| Multi-AP R2 runtime matrix (smp=2/4 ×3) | FAILED at `PerCpuInitialized` | Not reproducible under TCG (TCG does not expose `invtsc`); `smp.rs:248` returns `MissingInvariantTsc`; requires KVM host | HOST-GATED / NOT REPRODUCED this session |
| Production regressions (R0.1C.2, R0.1D, R0.1E) | Stopped at AP 1 timeout | Not run on current head; historical R2 evidence exists on sealed branch | HOST-GATED / NOT REPRODUCED this session |
| I.3B code on `solo-integration` | Not started | Code-complete on `r02b-i3b-logical-topology`, not merged to `solo-integration`; `RING0_ROADMAP.md:326` remains `NOT STARTED / not authorized` | NOT YET |

---

## 3. Sandbox-verifiable evidence

All of the following were executed in this session against `solo-integration`
`90ad614` (HEAD at time of re-review; D1 storage landed in `b8f35f0`).

### 3.1 R2-profile build

```text
cargo build -p veridian-kernel --target x86_64-unknown-none --features r02b-i3ar2-linearizable
   Compiling veridian-kernel ...
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 18.08s
```

Result: **exit 0**.
Sidecar: `kernel/logs/solo-integration/e1-r2-baseline-builds.cmd.txt`.

### 3.2 Host invariant suite

```text
cd /
RUST_MIN_STACK=16777216 cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml --no-fail-fast -- --test-threads=1
```

Result:

```text
test result: ok. 931 passed; 0 failed; 19 ignored; ...
test result: ok. 19 passed; 0 failed; 0 ignored; ...
```

Sidecar: `kernel/logs/solo-integration/e1-r2-baseline-host.cmd.txt`.

### 3.2b Component manifest and platform adapter suites

```text
cd /
RUST_MIN_STACK=16777216 cargo test --manifest-path <repo>/kernel/tests/phase5-component-manifest/Cargo.toml --no-fail-fast -- --test-threads=1
RUST_MIN_STACK=16777216 cargo test --manifest-path <repo>/kernel/tests/phase5-platform-adapters/Cargo.toml --no-fail-fast -- --test-threads=1
```

Result:

```text
phase5-component-manifest: 271 passed; 0 failed; 0 ignored  (+ 453 passed; 0 failed; 0 ignored)
phase5-platform-adapters:  1109 passed; 0 failed; 0 ignored
```

Sidecar: `kernel/logs/solo-integration/followup-component-platform.cmd.txt`.

### 3.3 R2 verifier self-tests

```text
bash tools/test-verify-r02bi3ar2-log.sh
```

Result:

```text
verifier self-tests: 16 passed, 0 failed
```

Sidecar: `kernel/logs/solo-integration/e1-r2-baseline-verifier.cmd.txt`.

### 3.4 TCG fail-safe smoke

```text
qemu-system-x86_64 -accel tcg -cpu max -machine q35 -m 256M -smp 1 \
  -drive format=raw,file=fat:rw:<esp> \
  -drive if=pflash,format=raw,readonly=on,file=OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,file=OVMF_VARS.fd
```

Boot image built with `features=r02b-i3ar2-linearizable`.

Relevant boot markers (from `kernel/logs/solo-integration/e1-r2-baseline-tcg-smoke.log`):

```text
[R02BI3AF] calibration rejected reason=MissingInvariantTsc restore=none; BSP-only before INIT
[R02BI3AR2] bootstrap clock unavailable error=MissingInvariantTsc; BSP-only before INIT
```

This is positive evidence that every SMP bringup chain in this kernel validates
TSC invariance as a hard precondition and fails safe to BSP-only when it is
absent. QEMU TCG refuses to expose `CPUID.80000007H:EDX.invtsc`.

Sidecars:

* `kernel/logs/solo-integration/e1-r2-baseline-tcg-smoke.cmd.txt`
* `kernel/logs/solo-integration/e1-r2-baseline-tcg-smoke.log`

---

## 4. Host-gated evidence

The following criteria cannot be satisfied in this sandbox and remain open for
the owner's KVM/WSL host. They are the same host-gated items recorded in
`kernel/logs/solo-integration/storm-tcg-attempts.cmd.txt` and in the work order.

| Gate | Command / marker | Why host-gated |
|---|---|---|
| R2 multi-AP runtime matrix (smp=2/4 ×3) | `tools/run-r02bi3ar2-kvm.sh --features r02b-i3ar2-linearizable --smp 4` requires `invtsc` only exposed under KVM with `-cpu host,migratable=off` | TCG cannot prove multi-AP invariant-TSC behaviour |
| R0.1C.2 runtime regression | `tools/run-r02bi3ar2-kvm.sh` with `r01c2-runtime` or equivalent fixture | needs multi-AP runtime |
| R0.1D TLB-ack regression | `tools/run-r02bi3ar2-kvm.sh` with `r01d-tlb-ack` | needs multi-AP runtime |
| R0.1E fault diagnostic regression | `tools/run-r02bi3ar2-kvm.sh` with `r01e-tcb-pf-diagnostic` | needs multi-AP runtime |
| WS4-CANON-1 23/23 matrix | `tools/run-r02bi3ar2-kvm.sh --features r02b-i3ar2-linearizable,bringup-self-tests,r01s-alloc-storm --smp 4` expecting `[R01S] alloc storm: PASS cpus=4 claims=32 all distinct` | KVM-only, PowerShell/WSL host |

The historical R2 evidence on the sealed `r02b-i3ar2-linearizable` branch
(`kernel/logs/r02bi3ar2/FINAL_AUDIT.txt` and `kernel/logs/phase4/matrix/WS4-CANON-1/`)
remains valid for that branch, but it is not current-head evidence.

---

## 5. I.3B branch status

The I.3B implementation exists code-complete on `r02b-i3b-logical-topology`
(`PLAN-I3B.md`, `REVIEW-I3B.md`, `kernel/logs/r02bi3b/MANIFEST.md`). It was
reviewed and approved at the code level, but the boot-gate execution was
explicitly excluded by directive. It is not merged into `solo-integration`.

Because this re-review holds, I.3B remains a separate later engagement. The
`r02b-i3b-logical-topology` branch should be boot-gated on a KVM host before any
merge into `solo-integration` is proposed.

---

## 6. Decision

**Verdict: HOLD**

The R2 corrective is in-tree, compiles, passes host invariants, passes the
verifier contract, and the TCG fail-safe behaves correctly. These are real
advances over the pre-R2 baseline. However, the original rejection's central
concern was **stable multi-AP runtime evidence**, and that cannot be produced in
this QEMU/TCG sandbox. The required multi-AP R2 matrix and production
regressions are KVM-gated.

Therefore I.3B is **still not authorized to start** on `solo-integration`.
A future re-review can issue `START` only after:

1. The R2 multi-AP runtime matrix (smp=2/4 ×3) passes on the current head under
   KVM, and
2. The R0.1C.2, R0.1D, and R0.1E production regressions pass on the current head
   under KVM, and
3. The `r02b-i3b-logical-topology` branch is boot-gated and merged.

The I.3B roadmap marker remains **NOT STARTED / not authorized**. No I.3B code
was implemented as part of this re-review.

---

## 7. Evidence index

| Sidecar | Contents |
|---|---|
| `kernel/logs/solo-integration/e1-r2-baseline-builds.cmd.txt` | R2-profile kernel build, exit 0 |
| `kernel/logs/solo-integration/e1-r2-baseline-host.cmd.txt` | `r01a-host` suite run: 931/0/19, doc-tests 19/0 |
| `kernel/logs/solo-integration/followup-component-platform.cmd.txt` | `phase5-component-manifest` 271+453/0, `phase5-platform-adapters` 1109/0 |
| `kernel/logs/solo-integration/e1-r2-baseline-verifier.cmd.txt` | R2 verifier self-tests: 16/0 |
| `kernel/logs/solo-integration/e1-r2-baseline-tcg-smoke.cmd.txt` | QEMU/TCG invocation and metadata |
| `kernel/logs/solo-integration/e1-r2-baseline-tcg-smoke.log` | Serial log with `MissingInvariantTsc` and `BSP-only before INIT` |
| `kernel/logs/solo-integration/final-validation.cmd.txt` | Default/R2/storage-d1/driver/vfs-core `cargo check` all exit 0 |
| `kernel/logs/solo-integration/identity-comparison.cmd.txt` | Fresh-vs-fresh identity: symbols and binary IDENTICAL |
