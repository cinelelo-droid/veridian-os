# WORKORDER-PHASE12.md — Hand-off for Phase 12 (R0.5 ratification readiness + design dispositions + boot-log hygiene)

Audience: an implementing AI session with direct repo + build + QEMU access.
Author: architect-of-record (solo continuation line). Status: RATIFIED for hand-off.
Everything below is verified fact unless explicitly marked otherwise. When
you discover a contradiction with this document, STOP and re-verify before
acting on either claim — do not silently pick one.

The binding contract is `PLAN-PHASE12.md` (ratified 2026-09-07). The R0.5
design doc (`docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md`) stays
**UNRATIFIED** all phase — this phase produces the checklist evidence,
never the verdict and never implementation code.

---

## 0. Base state (do not re-derive; verify once)

| Item | Value |
|---|---|
| Repository | github.com/cinelelo-droid/veridian-os (remote `origin`) |
| Branch | `hoplite/parion-f1e092d0` — the current solo-integration line |
| Expected head at start | the 12.0 plan commit on top of `f786f30` (phase11 11.6 closure). If the remote moved, `git log` first and re-baseline. |
| FIRST ACTION | **Push the pending line to origin**: the phase-11 commits (`61a041a..f786f30`) plus the 12.0 plan commit are local-only. `git push origin hoplite/parion-f1e092d0` — verify the remote head after push. From then on, push each step commit as it lands. |
| Toolchain | pinned `nightly-2026-09-02` via `rust-toolchain.toml`. Never change it. |
| Targets | `x86_64-unknown-none` (kernel) — workspace `.cargo/config.toml` sets build-std + kernel flags. |
| Hypervisor in sandbox | QEMU/TCG ONLY. No KVM, no invtsc, no VT-d level-4 — all such evidence is HOST-GATED, owner-side, no waiver. |
| Gates at base | checks ×{default, pi-inheritance+bringup, pi-inheritance-order+bringup} 0 errors; r01a 938/0/19; platform 1109/0; component 272+453/0; VFS 1186/0; shared 2/0; default TCG smoke PASS. |

### Environment landmines (carried verbatim — each cost a debugging cycle)

1. **Host tests run from a NEUTRAL CWD** (`cd /` in the Linux/WSL
   sandbox): `cd / && RUST_MIN_STACK=16777216 cargo test
   --manifest-path <repo>/kernel/tests/<crate>/Cargo.toml
   --no-fail-fast -- --test-threads=1`
2. **RUST_MIN_STACK=16777216** mandatory for host suites.
3. **Identity checks are fresh-vs-fresh ONLY** — dedicated fresh target
   dir per comparison; never let a feature build overwrite the default
   binary being inspected.
4. **`cargo fmt` on the kernel crate reformats ~76 files (CRLF)** —
   never run it broadly.
5. **Interpreter heredocs are blocked** — `printf` octal escapes or
   script FILES for binary fixtures.
6. **sha2 keeps `features=["force-soft"]`** in `kernel/Cargo.toml`.
7. Lock-order law (inviolable): `CAP_SPACE→CDT`, `CAP_SPACE→THREADS`,
   never `THREADS`/`CORE_QUEUES` across VMM edits, never `CAP_SPACE`
   under a `CORE_QUEUES` lock.
8. Fail-closed over panic on syscall-reachable paths (TLB-1 rule).
9. **Never weaken/skip/delete a test.**
10. **Arch fastpaths are copyout-free by construction (10.1)** — the
    r14/out-ptr gates and the both-links reply-chain pairing are
    invariants; any new IPC userspace wrapper passes `in("r15") 0u64`.
11. **The `pi-inheritance`/`pi-inheritance-order` gates stay OFF the
    default profile** — enablement is not ratified; do not wire them
    into `default` or any existing profile.

### The evidence/commit protocol (every step, no exceptions)

1. Implement → self-review → fix → re-review until a pass finds nothing.
   For audit steps the artifact is the audit itself: a dated section with
   per-row verdicts and source anchors, not a summary.
2. Gates per kernel-touching step (default check, step profile check,
   the three host suites from neutral CWD, TCG smoke for the touched
   profile, identity sanity when default-reachable code changed).
   Doc-only steps: commit the doc diff and record "no build/boot impact"
   honestly.
3. Evidence artifact: `kernel/logs/solo-integration/<step>-<name>.cmd.txt`
   — timestamp, runner, commands, markers with LINE NUMBERS, root-cause
   narratives, gates. Style: `a1-reply-fastpath.cmd.txt`,
   `c3-d3b-vfs-server.cmd.txt`, `phase11-closure.cmd.txt`.
4. Update `PLAN-PHASE12.md`'s Sequencing for your step (DONE + record +
   evidence pointer) in the SAME commit.
5. Commit message style: `phase12 12.x (TRACK): …` (read
   `git log --oneline -12` first). One commit per step.
6. **Push discipline**: push each step commit to
   `origin hoplite/parion-f1e092d0` as it lands. Never touch `master`,
   `phase5-reconciled`, or `solo-integration` directly.

---

## 1. Step-by-step instructions

### 12.1 (A1) — `retype free=0` flood root-cause

The default TCG smoke ends in a flood of
`[CAP] retype_into_slot: untyped failure … free=0` lines (kernel-side log
at `kernel/src/cap/*` ~line 751; pre-existing, identical in the
2026-09-05 reverify). Root-cause it:

1. Reproduce: `tools/run-phase4-virtio.sh --accel tcg --iommu none
   --virtio-blk 0 --smp 1 --timeout 150 --run-root <dir>` and isolate the
   flood's start in the serial log.
2. Identify the caller (llm_agent worker-provisioning tail vs. init
   loader — the worker stack/heap provisioning loops in
   `llm_agent/src/main.rs` and `init/src/loader.rs` are the candidates)
   and WHICH untyped reports free=0.
3. Classify: (a) expected exhaustion + over-chatty retry — then bound the
   retry (fail-visible once, then stop retrying); the kernel's
   first-failure log stays; OR (b) accounting/leak defect — fix the
   cause, never the symptom. Record the classification with code anchors
   either way.
4. If classification is (a): the quieting is a userland change (the
   caller stops retyping a terminal failure), not a kernel-log change.

Exit gate: classification + mechanism written into the sidecar; if code
changed, default check + TCG smoke (tail gone with the reason printed
once, or unchanged with the defect explained); host suites green.

### 12.2 (B1) — R0.5 backend mapping audit

One bounded audit pass over `docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md`:

- §2 operation table, §3.1/§5.2 exit-reason mapping, §5 state-save field
  table — every row verified against `kernel/src/arch/x86_64/vmx.rs`
  (EXIT_REASON_* ~214-219, `handle_vmexit` ~2952, VMCS field constants)
  and `kernel/src/arch/x86_64/svm.rs` (VMCB_CONTROL_EXITCODE ~75, exit
  path ~839-861, `record_exit` ~2533, VMCB save-area offsets).
- Every `?`-marked row gets a verdict: VERIFIED (anchor), CORRECTED
  (doc updated in place + anchor), or UNVERIFIABLE (named explicitly —
  never left `?`). Intel SDM / AMD APM volume references are acceptable
  anchors where the kernel doesn't yet use a field.
- Fixes land ONLY for verified fail-closed violations (the 8.7
  precedent). Disagreements between doc and code that are not defects →
  recorded, not "fixed" silently.

Exit gate: dated audit section appended to the R0_5 doc (status stays
UNRATIFIED); zero `?` marks left; doc-only unless a violation surfaced.

### 12.3 (B2) — VmExit coverage + host decode skeleton

1. Enumerate every exit reason both backends can emit on the
   Linux-smoke-reachable paths (walk the VMX exit-reason switch and the
   SVM exitcode path; include the "unknown/exit-limit" terminations the
   phase-11.5 contract lists: unknown VM-exits, unsupported MSRs/PIO,
   guest panic/oops, exit limit).
2. Coverage table: each reachable exit → its unified `VmExit` variant or
   a named GAP.
3. Host test/type skeleton proving `VmExit` decodes from both backends'
   exit records without kernel changes. If the backend exit types are
   not host-reachable (feature-gated `hypervisor` code), the honest form
   is a pure decode-model over the documented field layout — say so in
   the test comment and sidecar. Join it to the suite that fits (r01a
   facade pattern if kernel types are reachable by `#[path]`; otherwise
   a small standalone host crate/test — decide in-step, record why).

Exit gate: coverage table + test committed and green; gaps named.

### 12.4 (B3) — Capability rights policy note + teardown-ordering audit

1. Policy note in `shared` (doc-level comment/module note): the
   Vm/Vcpu/GuestMemory creation-rights chain — Vm-creation right derived
   from a device cap with `vmm` right; Vcpu-creation from a Vm cap;
   map/unmap from a Vm cap; run/pause from a Vcpu cap (R0_5 §1.4,
   ADR-0005 discipline). NO code, NO new cap types.
2. Composition audit: R0_5 §1.5 ordering law (vCPUs → VM → memory)
   against the existing teardown machinery — `destroy_cspace`
   (`kernel/src/cap/space.rs` ~1492), the SYS_PROCESS_EXIT=49 path, the
   `PENDING_EXIT_VSPACES` reaper (`kernel/src/sched/scheduler.rs` ~3205).
   Record where VM teardown would compose and where the current path
   cannot express the ordering — a named gap list for the R0.5
   implementation phase. No in-scope fixes.

Exit gate: policy note + audit section committed; doc-only.

### 12.5 (C1) — ADR-0010: SYS_CALL/SYS_REPLY_RECV word-parity

Design document only, lands UNRATIFIED. Anchors: the register table and
the syscall numbers in `shared/src/syscall_abi.rs` (~39, ~120-121), the
dispatcher arms in `kernel/src/syscall/mod.rs`, and the arch fastpaths.
Cover: current argument allocation per syscall, the two candidate shapes
(extend the frame contract vs. freeze the asymmetry), compatibility cost
under pre-R0.12 discipline, ratification checklist. Filename:
`docs/ring0/decisions/ADR-0010-CALL-REPLYRECV-WORD-PARITY.md` (match the
existing ADR style).

### 12.6 (C2) — D3 multi-client/zero-copy disposition

The ADR-0009 open question gets a written disposition — an addendum to
`docs/ring0/decisions/ADR-0009-*.md` or a short storage-docs section:
either a bounded design sketch (multi-requester provider discipline +
granted-frame bulk channel, the vision/llm pattern) or an explicit
deferral with named entry criteria. Deferral is acceptable and is the
architect's lean — the single-client contract is honest and the storage
runtime is host-gated anyway. Doc-only either way.

### 12.7 (D1) — Closure + R0.5 checklist disposition

Threat-model refresh; ledger complete; closing report; host-gated opens
re-recorded verbatim. PLUS the R0.5 §7 checklist disposition table —
each item mapped to its phase-12 evidence or named unmet. **Do not mark
R0.5 ratified** — the verdict is rendered by the architect on your
table.

---

## 2. Forbidden (the plan's list, binding here)

- No `Vm`/`Vcpu`/`GuestMemory` implementation code.
- No new capability types, syscalls, or mint paths.
- No PI code in the default profile.
- No ABI/wire change without a `shared` policy note.
- No passthrough/active-IOMMU expansion (R0.6/R0.7 gates).
- No I.3B start (HOLD, host-gated).
- Toolchain pin and sha2 `force-soft` never change to clear a gate.
- Never weaken a test; unproducible evidence = STOP-and-report.
- No sandbox substitute for host-gated markers.
- 12.1: quiet the retry flood, never silence the first-failure log.

## 3. Host-gated open (owner-side, re-record verbatim in every closure)

1. KVM/multi-AP runtime evidence for PI donation/ordering under
   contention.
2. I.3B multi-AP KVM matrix (WS4-CANON-1 + T1 storm).
3. PS1 twin native PowerShell 5.1 execution + cmp vs bash.
4. Multi-AMD-unit flush runtime.
5. Multi-AP runtime exercise of the AUD-055 gate.
6. VMX launch runtime on real VT-x hardware.
7. D1/D2/D3a/D3b storage-profile runtime markers (commands in the
   D2/D3a/D3b sidecars; the cap-transfer copy-semantics inspection on
   the D3b run).
8. r01c2 documented-blocked; smp=1 BspOnly external classification.
