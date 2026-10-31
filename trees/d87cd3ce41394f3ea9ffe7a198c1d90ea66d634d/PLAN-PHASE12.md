# PLAN-PHASE12.md — Continuation: R0.5 ratification readiness (audit + checklist burn-down), ABI design dispositions, boot-log hygiene

Planner: architect-of-record (solo continuation) · Base: `f786f30` (`hoplite/parion-f1e092d0`, phase11 11.6 closure)
Status: **RATIFIED by the architect-of-record, 2026-09-07** — implementation delegated to the implementing session per `WORKORDER-PHASE12.md` · Convention: every step lands with its own commit, gate, and evidence artifact; no step starts before its predecessor's exit gate.

## 0. Baseline and state ledger

| Item | Value | Evidence |
|---|---|---|
| Base commit | `f786f30b4406168b0d081392c4d0c3dc573bcf5a` | phase11-closure.cmd.txt; PLAN-PHASE11 verdict CLOSED |
| Phase 11 state | 11.1–11.6 all DONE (pi-inheritance donation core + 6/6 [PI] markers; pi-inheritance-order + [PIO] markers; registry reply-failure hardening + [REG] PASS; F-E3-3/4/5 dispositions; R0.2B-I.3A-R2 CLOSED; closure) | PLAN-PHASE11.md sequencing |
| Gates at base | checks ×{default, pi-inheritance+bringup, pi-inheritance-order+bringup} 0 errors; r01a 938/0/19; platform 1109/0; component 272+453/0; VFS 1186/0; shared 2/0; default TCG smoke PASS ([REG] marker chain, zero forbidden) | kernel/logs/solo-integration/phase11-closure.cmd.txt |
| Toolchain | pinned `nightly-2026-09-02` | rust-toolchain.toml — never change |
| Sandbox | provisioned; `.hoplite/settings.json` carried unchanged | 8.0 provisioning |
| Hypervisor in sandbox | QEMU/TCG ONLY. KVM/VT-x/VT-d gates stay HOST-GATED, no waiver | WORKORDER-PHASE7-5-6 landmines |

**Known-open ledger** (re-verified against `f786f30` on 2026-09-07; none invented):

1. **R0.5 common virtualization ABI** — design document UNRATIFIED
   (`docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md`, 7-item ratification
   checklist, §7). After 11.5's doc clean-up the unmet items are exactly:
   (a) field/offset mapping confirmation (several §3.1/§5.2 rows still
   carry `?` uncertainty marks — e.g. external-interrupt, PAUSE, VMCALL,
   RDTSC mappings); (b) capability-mediated Vm/Vcpu/GuestMemory creation
   rights defined in `veridian-shared` or a policy note; (c) teardown
   ordering law composed with the A1/A2/A3 destruction path; (d) a host
   test/type skeleton proving `VmExit` decodes from both backends without
   kernel changes; (e) exit-taxonomy coverage of the Linux-boot smoke's
   reachable exits; (f) architect/owner approval — rendered at closure
   on the recorded evidence.
2. **SYS_CALL/SYS_REPLY_RECV word-transfer parity** (R0.1B.3-recorded):
   their argument allocation does not provide the `SYS_SEND` extra-word
   pointer — a separate ABI-design gate, still without an ADR (next
   number: ADR-0010).
3. **D3 multi-client / zero-copy bulk-data** (ADR-0009 open question):
   the provider/vfs_server chunk protocol is single-client by
   construction; multi-requester service and granted-frame bulk data are
   the recorded open question — a design disposition, not a defect.
4. **llm_agent boot-tail flood** (11.1-recorded, pre-existing): the
   `[CAP] retype_into_slot: untyped failure … free=0` tail in the default
   TCG smoke — never root-caused; identical tail in the 2026-09-05
   reverify log. Classification owed: expected untyped exhaustion vs.
   accounting/leak defect.
5. **PI default-profile enablement** — contracted item (iii) of the C2
   Ratification Record; architect verdict (2026-09-07): NOT YET — the D5
   ordering change alters observable IPC semantics and all contention
   evidence is host-gated; enablement waits for the owner-side multi-AP
   matrix.
6. **I.3B multi-AP** — HOLD, host-gated (R2 baseline review stands).
7. **Host-gated (owner-side, no waiver)**: KVM/multi-AP PI
   donation/ordering under contention; I.3B matrix; PS1 twin;
   multi-AMD-unit flush; multi-AP AUD-055; VT-x launch runtime;
   D1/D2/D3a/D3b storage markers; r01c2 documented-blocked; smp=1
   BspOnly external classification.

## Principles (carried; not negotiable per step)

1. Evidence-first: kernel-side steps end with a gate run AND a QEMU boot artifact.
2. Fail-closed; no panic on syscall-reachable paths (TLB-1 rule).
3. Least-privilege by default (ADR-0005); no ABI/wire change without a policy note in `shared`.
4. Lock order is law; never hold THREADS/CORE_QUEUES across VMM edits.
5. Never weaken/skip/delete a test. Regressions are added, never loosened.

## Track A — Boot-log hygiene (bounded diagnostic)

**A1 (12.1) — `retype free=0` flood root-cause.**
What: classify the default-smoke tail — the `[CAP] retype_into_slot:
untyped failure … free=0` flood attributed to the llm_agent spawn tail.
Determine which caller issues the retrying retype (llm_agent runtime /
init loader worker provisioning), which untyped is exhausted, and whether
the flood is (a) expected exhaustion with an over-chatty retry loop, or
(b) an accounting/leak defect (untyped free-space never credited, a
revoked-region leak, an off-by-one watermark). Fix ONLY a verified
defect; if the verdict is (a), the fix is bounded to quieting the retry
loop after a terminal failure (fail-visible once, then stop) — never
silence the kernel's first-failure log. Either way the classification
and the mechanism are written into the sidecar.
Exit gate: classification recorded with code anchors; if code changed,
default check + TCG smoke (the tail either gone with the marker reason
printed once, or unchanged with the defect explained); host suites
green; identity per the change's reach.

## Track B — R0.5 ratification readiness (checklist burn-down; audit + host tests, no implementation)

**B1 (12.2) — Backend mapping audit (checklist: mappings confirmed).**
What: one bounded audit pass resolving EVERY `?`-marked and uncertain
row of the R0_5 tables against source: §2 operation table, §3.1/§5.2
exit-reason mapping, §5 state-save field table — verified against
`kernel/src/arch/x86_64/vmx.rs` (EXIT_REASON_* ~214-219,
`handle_vmexit` ~2952, VMCS field constants) and `svm.rs`
(VMCB_CONTROL_EXITCODE ~75, exit record path ~839-861, `record_exit`
~2533, VMCB save-area offsets). Each row gets VERIFIED / CORRECTED /
UNVERIFIABLE with the source anchor; corrected rows update the doc
in-place with a dated audit note; UNVERIFIABLE rows are named explicitly
(never silently left `?`). Fixes land ONLY for verified fail-closed
violations (the 8.7 precedent); anything else stays recorded.
Exit gate: dated audit section committed; zero `?` uncertainty marks
remaining in the R0_5 tables; if code changed, the touched-profile
checks + smoke per protocol.

**B2 (12.3) — VmExit coverage + host decode skeleton (checklist: decode proof + smoke coverage).**
What: (a) enumerate every exit reason both backends can emit on the
Linux-smoke paths and prove the unified `VmExit` taxonomy covers each —
a coverage table committed into the doc or sidecar, gaps named; (b) a
minimal host test/type skeleton proving `VmExit` decodes from BOTH
backends' exit records without changing kernel code — if the backends'
exit types are not host-reachable, the test is a pure decode-model over
the captured field layout (the honest form; record which).
Exit gate: coverage table + host test committed and green in the host
suite it joins; gaps (if any) named, not hidden.

**B3 (12.4) — Capability mediation + teardown-ordering composition (checklist: rights + ordering law).**
What: (a) the Vm/Vcpu/GuestMemory creation-rights model written as a
policy note in `shared` (doc-level — NO new capability types, syscalls,
or mint code before ratification); (b) a composition audit of the R0_5
§1.5 ordering law (vCPUs → VM → memory) against the existing teardown
machinery — `destroy_cspace` (~cap/space.rs:1492), the
SYS_PROCESS_EXIT=49 path, the `PENDING_EXIT_VSPACES` reaper
(~scheduler.rs:3205) — recording exactly where VM teardown hooks would
compose or where the current path cannot express the ordering (a named
gap list for the R0.5 implementation phase, not in-scope fixes).
Exit gate: policy note + audit section committed; doc-only, no
build/boot impact claimed.

## Track C — Design dispositions (doc-only)

**C1 (12.5) — ADR-0010: SYS_CALL/SYS_REPLY_RECV word-parity.**
What: the R0.1B.3-recorded ABI asymmetry gets its decision artifact —
whether CALL/REPLY_RECV grow an extra-word pointer argument to parity
with SYS_SEND, or the asymmetry is ratified as final. Source-anchored to
`shared/src/syscall_abi.rs` (the register table ~39, SYS_CALL=33/
REPLY_RECV=34 ~120-121) and the dispatcher arms; covers the current
argument allocation per syscall, the candidate shapes, the compatibility
cost under pre-R0.12 discipline, and a ratification checklist. Lands
UNRATIFIED — no implementation, no ABI change.
Exit gate: `docs/ring0/decisions/ADR-0010-*` committed; zero code
change; checks unchanged.

**C2 (12.6) — D3 multi-client/zero-copy disposition.**
What: the ADR-0009 open question gets a written disposition (an addendum
to ADR-0009 or a short section in the storage docs): EITHER a bounded
design sketch — multi-requester discipline for the provider/vfs_server
chunk protocol and a granted-frame bulk-data channel (the vision/llm
pattern) — OR an explicit deferral with named entry criteria. The
architect's lean: deferral is acceptable; the single-client contract is
honest and the storage runtime is still host-gated. Doc-only either way.
Exit gate: disposition committed; the open question is no longer
"recorded undecided".

## Track D — Closure

**D1 (12.7) — Phase-12 closure + R0.5 checklist disposition.**
Threat-model refresh (R0.5 readiness rows; the retype classification;
the two design dispositions); ledger complete; closing report with
landed steps, deviations, host-gated opens re-recorded verbatim. The
step ALSO produces the R0.5 checklist disposition table — every §7 item
mapped to its phase-12 evidence or named unmet. **The ratification
verdict itself is rendered by the architect on that evidence — the
implementer does not mark R0.5 ratified.**
Exit gate: final check set + full host suites + default TCG smoke;
evidence sidecar for every step.

## Sequencing

```
12.0  plan + workorder (this document; provisioning carried unchanged)
12.1  A1  DONE — retype free=0 flood root-cause: classification (a),
      expected exhaustion + over-chatty retry, no accounting defect.
      Caller: init loader provision_zeroed_region (AGENT_MEM_GRANT_SLOT
      490) probing AGENT_MEM_UNTYPED_SLOTS per page; the kernel's
      source= prints the resolved untyped object id (ids 3-7 = pool
      cptrs 24-28); dead untypeds were re-probed once per page (the
      8241-line flood = 4620 demanded pages x dead-source prefix, each
      pool untyped serving exactly its 1024 pages — demand accounted
      exactly, id7 never exhausted). Fix: a monotone AGENT_MEM_NEXT_SRC
      cursor in init/src/loader.rs stops re-probing terminal sources;
      each source's first failure still reaches the kernel log once;
      kernel untouched. Gates: init+kernel checks 0 errors; TCG smoke
      8241->5 free=0 lines, llm/vision spawns complete, [REG] chain
      PASS, zero forbidden markers; r01a 938/0/19, platform 1109/0,
      component 272+453/0, shared 2/0, VFS 1186/0. Adjacent observation
      recorded (bootstrap untyped id1 also reaches free=0 once — echo
      rodata retype, bounded, sizing question for the architect).
      Evidence: kernel/logs/solo-integration/12.1-a1-retype-flood-rootcause.cmd.txt
12.2  B1  DONE — R0.5 backend mapping audit: every ?-row and every
      uncertain row of §2/§3.1/§4/§5/§5.2 resolved against vmx.rs/svm.rs
      + SDM/APM/KVM references; corrections applied in place (§3.1:
      HLT/exception/shutdown/UD/extint/pause/unknown; §5.2: systematic
      decimal-as-hex on unused VMX reasons + wrong SVM codes; §2.4
      int_ctl bit claims; §4 bitmap sizes; §5 DR6). Audit appendix §8
      added with per-row VERIFIED/CORRECTED/RECORDED verdicts and
      findings F-12-1..F-12-5 (no EFER.SVME restore on SVM teardown;
      intercept bits verified correct vs APM flat index; anchor drift;
      unmap/intercept-granularity design-level only; SVM verification
      host-gated). No audit-blocking rows. Doc-only; no code touched.
      Evidence: kernel/logs/solo-integration/12.2-b1-r05-backend-mapping-audit.cmd.txt
12.3  B2  DONE — VmExit coverage + host decode skeleton: every exit
      both backends can emit on the Linux-smoke paths enumerated from
      the dispatch code (VMX 10/12/30/31/32/48+`_`; SVM
      0x72/0x78/0x7b/0x7c/0x7f/0x400/u64::MAX+`_`) — coverage table in
      R0_5 §8.3; gaps named (SVM_EXIT_INVALID is a run() error outside
      the taxonomy; 7 variants never emitted on smoke). Decode skeleton:
      kernel/tests/r01a-host/src/r05_vmexit_decode.rs — pure decode-model
      over the captured field layout (backend types not host-reachable,
      honest form recorded); 6 new tests green, r01a 944/0/19.
      Evidence: kernel/logs/solo-integration/12.3-b2-vmexit-coverage-decode-skeleton.cmd.txt
12.4  B3  DONE — capability-rights policy note (shared/src/
      r05_vm_policy.rs, doc-only: Vm/Vcpu/GuestMemory rights over the
      existing CapRights vocabulary; creation-rights rules under
      ADR-0005; UNRATIFIED) + teardown-ordering composition audit in
      R0_5 §8.4 (vCPUs->VM->memory vs destroy_cspace/SYS_PROCESS_EXIT/
      PENDING_EXIT_VSPACES; composable points + named gaps
      G-B3-1..G-B3-5 recorded, not fixed). shared check+tests green.
      Evidence: kernel/logs/solo-integration/12.4-b3-cap-rights-policy-teardown-audit.cmd.txt
12.5  C1  DONE — ADR-0010-CALL-REPLYRECV-WORD-PARITY committed
      UNRATIFIED: full register allocation audited (CALL puts window in
      R13 preserving R8=extra_ptr; REPLY_RECV put window in R8 ->
      extra_ptr has no register; RCX/R11 clobbered, R14/R15 taken) —
      candidate shapes A1/A2/A3 (extend) vs B (freeze) with pre-R0.12
      compatibility cost + ratification checklist; evidence leans B,
      verdict reserved to the architect. Doc-only, zero code change.
      Evidence: kernel/logs/solo-integration/12.5-c1-adr0010-word-parity.cmd.txt
12.6  C2  DONE — D3 multi-client/zero-copy disposition: Adenda C2 on
      ADR-0009 — explicit DEFERRAL with three named entry criteria
      (second real VFS client; measured chunk-stream bottleneck;
      storage leaving host-gate) + bounded sketch of the future shape
      (requester table by sender_tid; granted-frame bulk channel on the
      vision/llm pattern — slot_layout scratch slot + vspace_map_frame).
      Open question no longer "recorded undecided". Doc-only.
      Evidence: kernel/logs/solo-integration/12.6-c2-d3-multiclient-zerocopy-disposition.cmd.txt (design-only)
12.7  D1  DONE — phase closure: R0_5 §7.1 checklist disposition table
      (5 items evidenced, 2 unmet-by-construction — architect approval +
      teardown merge); THREAT_MODEL refreshed (Phase-12 boundaries
      table + D3/R0.5/ADR-0010 gap updates); final check set all green
      (944+1109+272+453+2+1186, TCG smoke healthy exit=124, free=0=4);
      host-gated opens re-recorded. R0.5 remains UNRATIFIED — the
      verdict is the architect's.
      Evidence: kernel/logs/solo-integration/12.7-d1-phase12-closure.cmd.txt
```

**PHASE 12 CLOSED (implementer side).** All steps landed and pushed:
12.0 b7b4fed / 12.1 8b8dcf1 / 12.2 99ba228 / 12.3 efd699e /
12.4 3ea05c3 / 12.5 4dd08c9 / 12.6 66c380b / 12.7 closure commit.

Order rationale: A1 is the smallest sandbox-reproducible unknown and
clears the boot log before the audit trail gets longer; B1–B3 burn down
the R0.5 checklist in dependency order (mappings → decode proof →
rights/teardown); C1/C2 are doc-only and land after the code-adjacent
steps so any audit finding can inform them; D closes and hands the
verdict to the architect.

## Architect decision points (recorded, not decided by this plan)

- **R0.5 ratification verdict** — rendered by the architect on the 12.7
  disposition table; the implementer produces evidence, never the verdict.
- **PI default-profile enablement** — stays DEFERRED (architect verdict
  2026-09-07): awaits owner-side multi-AP contention evidence.
- **ADR-0010 verdict** — produced by 12.5, decided by the architect.
- **I.3B entry** — remains HOLD; only fresh multi-AP KVM evidence moves it.

## Forbidden before the corresponding exits

- No `Vm`/`Vcpu`/`GuestMemory` implementation code — R0.5 is UNRATIFIED;
  this phase produces audit + checklist evidence only.
- No new capability types, syscalls, or mint paths — the rights model is
  a policy note, not code.
- No PI code in the default profile (carried; enablement not ratified).
- No ABI/wire change without a `shared` policy note; ADR-0010 is
  design-only.
- No passthrough or active-IOMMU expansion without the R0.6/R0.7 gates.
- No I.3B start (HOLD, host-gated).
- Toolchain pin and `sha2` `force-soft` are never changed to clear a gate.
- Never weaken a test; unproducible evidence = STOP-and-report.
- No sandbox substitute for host-gated runtime markers (WS4-CANON-1
  precedent).
- Do not silence the kernel's first-failure logs in 12.1 — quiet only
  the retry flood, keep the terminal failure visible.

## Step protocol (carried; every step, no exceptions)

Implement → self-review → fix → re-review until a pass finds nothing;
gates per kernel-touching step (default `cargo check`, step profile
check, r01a-host from neutral CWD with
`RUST_MIN_STACK=16777216 --test-threads=1`, component + platform suites,
TCG boot smoke with fresh OVMF vars, default-identity sanity when
default-reachable code changed); evidence sidecar
`kernel/logs/solo-integration/<step>-<name>.cmd.txt`; PLAN-PHASE12.md
sequencing ledger updated in the same commit; publish per the workorder
(the implementer pushes the hoplite line to `origin` as directed; never
touch `master`/`phase5-reconciled`/`solo-integration` directly).
