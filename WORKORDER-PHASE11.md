# WORKORDER-PHASE11.md — Hand-off for Phase 11 (PI implementation contract + registry hardening + doc close-outs)

Audience: an implementing AI session with direct repo + build + QEMU access.
Author: architect-of-record (solo continuation line). Status: RATIFIED for hand-off.
Everything below is verified fact unless explicitly marked otherwise. When
you discover a contradiction with this document, STOP and re-verify before
acting on either claim — do not silently pick one.

The binding contract is `PLAN-PHASE11.md` (ratified 2026-09-07) plus
`docs/ring0/C2_PRIORITY_INHERITANCE_DESIGN.md` including its Ratification
Record (2026-09-07, RATIFIED-AMENDED). This workorder is the operational
companion: it does not override the plan or the design doc. If they
disagree, STOP-and-report.

---

## 0. Base state (do not re-derive; verify once)

| Item | Value |
|---|---|
| Repository | github.com/cinelelo-droid/veridian-os (remote `origin`) |
| Branch | `hoplite/parion-f1e092d0` — the current solo-integration line |
| Expected head at start | `16bbf77a487f487d0a1c9ed5428e2ec9a6b7e6b4` (phase10 10.7 closure). If the remote moved, `git log` first and re-baseline before editing. |
| Toolchain | pinned `nightly-2026-09-02` via `rust-toolchain.toml`. Never change it. |
| Targets | `x86_64-unknown-none` (kernel) — workspace `.cargo/config.toml` sets build-std + `-C code-model=kernel -C relocation-model=static -Tkernel/linker.ld` (kernel only). |
| Hypervisor in sandbox | QEMU/TCG ONLY. No KVM, no invtsc. Anything requiring KVM or VT-d level-4 (the storage profile) is HOST-GATED: run-by-owner, no waiver, STOP-and-report (the WS4-CANON-1 precedent). |
| Phase 10 completed | Read `PLAN-PHASE10.md` "Sequencing" — it is the authoritative ledger. The phase-10 closure sidecar is `kernel/logs/solo-integration/phase10-closure.cmd.txt`. |
| Gates at base | default check 0 errors; `component-manifest,bringup-self-tests` check 0 errors; r01a-host 932/0/19; platform 1109/0; component 272+453/0; VFS 1186/0; shared 2/0; default TCG smoke PASS. |

### Environment landmines (each one already cost a debugging cycle — respect them)

1. **Host tests run from a NEUTRAL CWD** (`cd /` in the Linux/WSL sandbox),
   not inside the worktree: `.cargo/config.toml`'s build-std leaks E0152
   otherwise. Canonical form:
   `cd / && RUST_MIN_STACK=16777216 cargo test --manifest-path <repo>/kernel/tests/<crate>/Cargo.toml --no-fail-fast -- --test-threads=1`
2. **RUST_MIN_STACK=16777216** is mandatory for the host suites (large
   on-stack structs in debug builds; without it you get phantom stack
   overflows).
3. **Identity checks are fresh-vs-fresh ONLY.** A dedicated, freshly
   removed target dir per comparison; never let a feature build overwrite
   the default binary you are inspecting. For 11.1 the bar is strict:
   the default-profile ELF must be **zero-delta** — all PI code is
   `cfg(feature = "pi-inheritance")`-gated.
4. **`cargo fmt` on the kernel crate reformats ~76 files (CRLF)** — never
   run it broadly. Format only the hunks you touched, by hand.
5. **Interpreter heredocs are blocked** by the platform's source-control
   guard. Build binary fixtures with `printf` octal escapes or script
   FILES.
6. **sha2 keeps `features=["force-soft"]`** in `kernel/Cargo.toml`.
7. Lock-order law (inviolable): `CAP_SPACE→CDT`, `CAP_SPACE→THREADS`,
   never hold `THREADS`/`CORE_QUEUES` across VMM edits, never take
   `CAP_SPACE` under a `CORE_QUEUES` lock (the A3 reaper and
   `delete_thread` show the sanctioned drop-then-act patterns). For PI
   specifically: donation writes touch ONLY the donor's and the peer's
   `THREADS` locks inside the existing publish critical sections (D7).
8. Fail-closed over panic on any syscall-reachable path (TLB-1 rule).
9. **Never weaken/skip/delete a test to make a gate pass.** Fix causes.
10. **The arch fastpaths are copyout-free by construction (10.1).** If
    your work touches `kernel/src/arch/x86_64/syscall.rs`, preserve the
    gates: `r14 != 0 → slowpath` on both arms (out-struct requests take
    the complete path), non-CALL out-ptr reply clients → slowpath, and
    BOTH reply-chain links paired at every delivery site (the 10.1
    pairing fix — seven sites). Any new IPC userspace wrapper must pass
    `in("r15") 0u64` explicitly (the libveridian r15 discipline).
11. **Feature gates are additive and off by default.** Add to
    `kernel/Cargo.toml [features]`:
    `pi-inheritance = []` and `pi-inheritance-order = ["pi-inheritance"]`.
    Do not wire them into `default` or any existing profile.

### The evidence/commit protocol (every step, no exceptions)

1. Implement → self-review → fix → re-review, until a review pass finds
   nothing. Review-by-boot is a first-class technique — phases 9 and 10
   each found real kernel defects this way; expect to find some, fix them
   in-step, and record them honestly in the sidecar.
2. Gates per kernel-touching step:
   - `cargo check -p veridian-kernel --target x86_64-unknown-none` rc=0
   - `cargo check … --features <the step's profile>` rc=0
     (for 11.1/11.2: `pi-inheritance,bringup-self-tests`;
     for 11.3: `pi-inheritance,pi-inheritance-order,bringup-self-tests`)
   - host suites from neutral CWD: r01a-host (932/0/19 at base; new tests
     raise the count), phase5-platform-adapters (1109/0),
     phase5-component-manifest (272+453/0)
   - QEMU TCG boot smoke for the touched profile with marker grep;
     default smoke for anything default-reachable
   - default-identity: fresh-vs-fresh, zero new symbols — for 11.1/11.3
     this means literally zero delta (all code is feature-gated).
3. Evidence artifact: `kernel/logs/solo-integration/<step>-<name>.cmd.txt`
   — timestamp, runner, features, commands, markers with LINE NUMBERS,
   root-cause narratives for every FAIL diagnosed, gates. Read
   `a1-reply-fastpath.cmd.txt` and `c3-d3b-vfs-server.cmd.txt` for the
   current style.
4. Update `PLAN-PHASE11.md`'s Sequencing section for your step (DONE +
   one-paragraph record + evidence pointer) in the SAME commit.
5. Commit message in the established style: `phase11 11.x (TRACK): …`
   (read `git log --oneline -12` first). One commit per step.
6. Publish only where the owner directs (the `hoplite/*` line). Never
   touch `master`, `phase5-reconciled`, or `solo-integration` directly.

### Component payload pipeline (only if a step needs a new pinned ring-3 component)

The full recipe (pin, VCMC manifest, ustar rules, charset rules) is in
`WORKORDER-PHASE7-5-6.md` §"The component payload pipeline" — reuse it
verbatim. Reference implementations: `ipc_copyout/` (the current 3-thread
fixture), `provider_svc/`, `vfs_server/`. Every new pinned component also
gets a permanent host regression of the
`pinned_<name>_payload_resolves_end_to_end` form in
phase5-component-manifest.

**Note:** the ordering fixture (11.3) and the donation self-tests (11.2)
are expected to be *bringup self-tests* (kernel-side, deterministic —
the A055/A1 precedence from 8.3: `kernel/src/sched/mod.rs` ~167,
`kernel/src/sched/scheduler.rs` ~2972/3033, wired at
`kernel/src/main.rs` ~111/126). Choose a pinned component instead ONLY if
the in-kernel form cannot produce the scenario honestly — record the
reason in the sidecar.

---

## 1. Step-by-step instructions

### 11.1 (A1) — `pi-inheritance` donation core (kernel, feature-gated)

Contract: `C2_PRIORITY_INHERITANCE_DESIGN.md` D1–D4, D6–D8 exactly;
the Ratification Record is binding (single donor, depth 4, priority-only,
closed event set, TCB-resident state, kernel-internal observability).

Source anchors (verify before editing — lines may have drifted):

- `kernel/src/sched/tcb.rs`: `struct Tcb` at ~187; `priority: u8` at ~223;
  `reply_thread: Option<usize>` at ~270; field defaults at ~392. Add
  `effective_priority: u8` and
  `donated_by: Option<(usize, u8)>`, both `#[cfg(feature = "pi-inheritance")]`,
  initialized to `priority`/`None` respectively.
- `kernel/src/sched/scheduler.rs`: `NUM_PRIORITIES = 256` at ~22;
  `ready` array at ~137; `push_ready_back_inner` at ~975 (placement input
  switches to effective priority under the feature); `DEST_INSERT`
  migration site at ~1270; the priority scan at ~1514;
  `reschedule_current_inner` at ~1562 (budget replenish — UNTOUCHED, D6);
  `arm_ipc_timeout` ~1971 / `take_ipc_timeout` ~1996 (the timeout-purge
  donation release rides the existing purge path);
  `delete_thread` at ~2687 (lifecycle purge of records referencing the
  slot; compose with ADR-0007 `switch_out_pending`, do not disturb it).
- `kernel/src/ipc/endpoint.rs`: `send_head`/`recv_head` at ~23/25;
  `push_send` ~48, `pop_send` ~83, `push_recv` ~138 — donation is
  established/changed at publish/pop, released at delivery pop, timeout
  wake, and purge (D3). The peer is the endpoint's current counterpart /
  the reply_thread link per the design.
- The pure recompute function (`max(base, donated)` + single-donor
  replace/release + depth bound) must be a free-standing, host-testable
  function — place it so `kernel/tests/r01a-host` can include it by
  `#[path]` (the established facade pattern; the scheduler itself has no
  host seam, so ONLY the pure function gets host tests).

Watch-points:

- Propagation hops re-derive the next link from `reply_thread` or the
  endpoint wait-queue head at event time — never pointer-chase at wake.
- Depth overflow stops propagation silently-bounded (no panic).
- Under `pi-inheritance` ALONE (no `-order`), observable IPC ordering is
  unchanged: delivery still takes the FIFO head. Donation affects
  *placement* only. Any diff in delivery order under the donation-only
  gate is a defect.
- The 10.1 slowpath pairing sites and fastpath gates are untouchable
  invariants here.

Exit gate: per §"Gates"; identity zero-delta mandatory.

### 11.2 (A2) — Donation-core bringup self-test evidence

Six deterministic self-tests under `pi-inheritance,bringup-self-tests`,
exercising real TCBs/endpoints (the R0.1C.2 loader-created-TCB pattern):

(a) donation established — low-priority server with a high-priority
    waiter donates; `effective_priority`/`donated_by` verified;
(b) donation removed on delivery/wake;
(c) bounded chain depth — constructed H→S→T→… chain stops at hop 4;
(d) timeout purge — timed-out donor stops donating in-path,
    `SYS_ERR_IPC_TIMEOUT` semantics untouched;
(e) exit purge — dying/exited donor leaves no stale record;
(f) migration — donation rides the mailbox, `DEST_INSERT` places by
    effective priority.

One serial marker per sub-test (e.g. `[PI] donation established: PASS`);
a single feature-profile TCG boot must emit all of them, zero forbidden
markers. A control boot of the same profile with the feature OFF must be
unchanged. Sidecar per the protocol.

### 11.3 (B1) — `pi-inheritance-order`: D5 delivery-order + fixture

Under `pi-inheritance-order` (implies `pi-inheritance`): the endpoint
delivery CHOICE — which waiter a server's REPLY_RECV/fastpath serves
next, and which receiver a sender wakes — selects by `effective_priority`
(highest first, FIFO tie-break among equals). Queues stay FIFO-linked;
only selection changes. Audit ALL selection sites: `pop_send`/
`pop_send_already_locked`/`send_head`/`recv_head` in endpoint.rs AND the
arch fastpath's next-client pick (`arch/x86_64/syscall.rs` ~549
`ep.send_head()` and its siblings) — the fastpath must honor the same
order or gate itself off under the feature (correctness over the
fastpath saving, the 9.2/10.1 precedent).

Ordering fixture: three waiters at distinct effective priorities on one
endpoint → highest-effective-first proven; two equal-effective waiters →
FIFO proven. Markers `[PIO] highest-effective-first: PASS` and
`[PIO] fifo tie-break: PASS`.

Binding regression: the full pre-existing IPC fixture/smoke set
(ipc_copyout, ipc_timeout, default TCG smoke) passes with the feature
OFF and under the donation-only gate — unchanged.

### 11.4 (C1) — Registry reply-failure hardening (userland)

Defect (10.1 finding): `registry/src/main.rs` ~140-144 —
`ipc_reply_recv` returning `u64::MAX` (reply target gone: client
exit/suspend mid-call) prints "server loop ending" and `break`s into the
idle loop; the naming service dies.

Fix: a failed REPLY_RECV is a dropped client, not a dead server — log
(`[registry] reply_recv failed; client dropped, resuming`), re-arm a
fresh `ipc_receive(endpoint, &mut out)` (the line-53 initial-receive
pattern — on failure no receive completed, so resync exactly like boot),
and continue serving. Reference discipline: `provider_svc/src/main.rs`
and `vfs_server/src/main.rs` (the D3b pure RECV+SEND tolerance).
Preserve the reply-chain shape for the success path — do not convert the
registry to a different protocol.

Evidence: a scenario that honestly produces a mid-call client death —
e.g. an evidence agent whose thread CALLs the registry and whose process
then exits via the A3 machinery (the `roottask_exit` payload is the
existing exit-evidence pattern) — followed by a normal OP_LOOKUP still
served. Marker `[REG] reply-failure tolerated: PASS`. If the harness
cannot produce the mid-call death honestly: STOP-and-report, no marker
without evidence. The default TCG smoke must still show the registry
loop alive at kill.

### 11.5 (C2) — Documentation close-outs (doc-only)

(a) F-E3-3/4/5: write the dispositions into `docs/ring0/HYPERVISOR_STATE.md`
    (E3 section) and annotate `docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md`
    (stays UNRATIFIED): which entry-state fields the common ABI harmonizes
    vs. backend-private per the §4 table; the launch-time host-state
    revalidation contract for `Vcpu::run`.
(b) R0.2B-I.3A-R2 formal close-out: review
    `docs/ring0/R0_2B_I3AR2_LINEARIZABLE_POST_INIT_ADMISSION_HANDOFF.md`
    against the accepted evidence and write the verdict into
    `docs/ring0/RING0_ROADMAP.md` — CLOSED with review notes, or HOLD
    with the specific missing evidence named. Nothing left "pending
    review" without a named reason.

### 11.6 (D1) — Closure

Threat-model refresh (C2 → verified-boundaries with the feature-gate
state recorded: core + ordering landed under gates, enablement pending
the architect's ratified step; registry hardening + doc close-outs
recorded); ledger complete; closing report with landed steps, deviations,
host-gated opens re-recorded verbatim; the PI default-enablement decision
formally handed to the architect.

---

## 2. Forbidden (the plan's list, binding here)

- No `pi-inheritance`/`-order` code reachable in the default profile.
- No delivery-order change outside `pi-inheritance-order`; under the
  donation-only gate all FIFO fixtures pass unchanged.
- No budget donation/borrowing (D6); depth > 4 stops, never panics.
- No donation write outside donor/peer THREADS locks or the closed event
  set (D4/D7).
- No ABI/wire change without a `shared` policy note; `effective_priority`
  stays kernel-internal (D9).
- No passthrough/active-IOMMU expansion without R0.6/R0.7 gates.
- No I.3B start (HOLD, host-gated).
- Toolchain pin and sha2 `force-soft` never change to clear a gate.
- Never weaken a test; unbuildable fixture = STOP-and-report.
- No sandbox substitute for host-gated markers (WS4-CANON-1 precedent).

## 3. Host-gated open (owner-side, re-record verbatim in every closure)

1. I.3B multi-AP KVM matrix (WS4-CANON-1 + T1 storm).
2. PS1 twin native PowerShell 5.1 execution + cmp vs bash.
3. Multi-AMD-unit flush runtime (real multi-unit hardware).
4. Multi-AP runtime exercise of the AUD-055 gate.
5. VMX launch runtime on real VT-x hardware.
6. D1/D2/D3a/D3b storage-profile runtime (VT-d level-4 missing in sandbox
   QEMU 8.2.2; owner-side commands in c1-d2-write-path,
   c2-d3a-multisector-streaming, c3-d3b-vfs-server sidecars — including
   the cap-transfer copy-semantics inspection on the D3b run).
