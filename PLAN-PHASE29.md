# PLAN-PHASE29 — the LDD charter for ratification, the executable CRIT-DECAY oracle, and the first honest bound on Ring-3 `vmrun` (adopted roadmap, reconciled to the merged tree)

**Base:** `hoplite/parion-f1e092d0` @ `cf7216e` (post-merge of the full
Phase-28 wave — vfs as the first claims-free service domain, the F-12
armed-deadline correction, the agent endpoint-decay fix, the 28.7
lifecycle teardown, and the 28.8 review-majors corrective; suite
1714/0/19 + 19 doctests).
**Track:** R0.8 Track-E continuation → the adopted LDD pivot
(`PLAN-ROADMAP-PHASES-28-42.md` on `devin/1789847903-roadmap-phases-28-42`,
R-RM-1 accepted by the architect: no new native device drivers; every new
device class arrives via a Ring-3 VMM running stock Linux with the device
passed through, publishing the function on the same D3 service wire).
Track B (hypervisor) reopens for the *Ring-3 path only*.

**Why now:** our Phase 28 closed Track-E differently than the roadmap
branch's draft — the service-wire machinery (claim'd `blk`, claims-free
`vfs` domain, domain↔domain IPC) is already merged, so the roadmap's
Phase-28 deliverables that ours did *not* produce land here instead:
the LDD charter (`ARCH-DECISION-3`) the implementation lanes must be
held to, and BLK-CONF — the executable definition of "the same
conformance suite" that CRIT-DECAY (d) and INV-SYM are unmeasurable
without. The roadmap's own Phase-29 headline (a real `vmrun` from
Ring 3) follows — but its runtime legs are K-class, and the K substrate
(the AMD nested-KVM box) is still being provisioned, so this phase
lands every host/TCG-leg part of it and parks the rest explicitly
rather than leaving the bound unstated.

**What Phase 29 produces:**
1. `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` — the LDD
   charter ported from the roadmap branch and adapted to the merged
   tree (trust class, stock-Linux-only rule, INV-PT-1, the executable
   CRIT-DECAY procedure, evidence honesty), presented for architect
   signature as rulings R-LDD-1..9 (the planning lane authors; the
   architect ratifies).
2. **BLK-CONF v1** — `conformance/blk/` (host oracle) +
   `conformance/blk-tcg-client` (Ring-3 client) +
   `tools/run-blk-conf-tcg.sh`, adapted to the merged tree's domain
   band + reply-bound wire, green against the domain-spawned
   `virtio_blk_driver` `blk` provider on H+T. This is the executable
   CRIT-DECAY (d) oracle every later provider (the LDD included) must
   satisfy unchanged.
3. **DQ-29-1 answered on this box**: TCG (QEMU 6.2.0 here; 6.2 + 9.2 on
   the roadmap lane's `kernel/logs/r28-dq/` evidence) advertises
   `svm`+`npt` to guests but **not** `nrip-save`, and `svm.rs` refuses
   SVM guests without NRIPS by standing ruling (no byte-advance
   fallback) — Ring-3 `vmrun` runtime evidence is therefore **class K**
   (K not yet available: AMD box provisioning is user-owned).
4. `vmm_smoke` grown toward the bare-payload runner **as far as H+T
   honestly reach**: the NRIPS precondition refusal path (PASS-by-
   refusal on TCG), the checked-in 4 KiB guest blob, and the closed
   exit-translation table + host tests. The real-exit matrix
   (`Halt`/`Cpuid`/`Io`/`Msr`/`Npf`/`ExternalInterrupt`), the host-tick
   preemption pin, and live teardown are **K-parked** — scheduled legs,
   not skipped, executable the moment the AMD box lands.
5. **F-28-2 dispositioned on the merged tree:** the idx-4 overflow the
   roadmap branch hit was an `spawn_agent` band-arithmetic defect
   (`FRAME_ALLOC_START=500 + agent_idx*1000` vs the radix-12 root CNode
   at 4096 — idx≥4 ⇒ slot 4500+). The merged 5-spec `DRIVER_DOMAINS`
   does not trip it (domain spawns use explicit `stage_slot` windows,
   all audited < 4096), and the ported BLK-CONF client rides the
   claims-free-domain path — no agent_idx — so the phase is not
   blocked. The latent agent-path defect gets a fail-closed guard +
   bound pin (a 5th agent must refuse by name, not die inside
   `SYS_RETYPE`).

**Milestone selection (the evaluation the task asked for):**
- **(a) charter + oracle milestone — CHOSEN.** R-RM-1 is adopted but
  has no enforceable text on this tree, and "the same conformance
  suite" exists only on the roadmap branch. Landing ARCH-DECISION-3
  (ratification-ready) + BLK-CONF (green on H+T) converts the pivot
  from direction to instrument this phase.
- **(b) the vmrun milestone — held to its honest class.** The runtime
  legs are K-only (DQ-29-1); with the AMD box still provisioning,
  Phase 29 lands the refusal path + payload + exit table (H+T) and
  parks the rest — per the roadmap's own rule that a phase never
  claims a class above what it produced.
- **(c) e1000/raw-MMIO headline — deferred again (recorded).**
  DQ-28-7's two rulings (post-probe BAR authoring point under
  INV-DD-11; G3-scope extension for ring DMA) are architect's and
  only *matter* at the passthrough phase (roadmap Phase 32), where a
  BAR window is actually guest-mapped. Evaluating them now spends
  architect attention on a door no step exercises; the deferral is
  re-affirmed as a DQ-29 row so the decision is explicit, not silent.
- **(d) defect/residual sweep** — folded in as steps (29.5 F-28-2
  disposition + 29.6 sweep), not the milestone.

Rulings are marked **PROPOSED** — planning lane; the architect ratifies.

## Normative inputs (binding)

- `kernel/docs/ARCH-DECISION-2.md` — INV-SYM (provider symmetry),
  CRIT-DECAY (a)–(d) incl. "without (d) migration is not authorized;
  with (d) it is mechanical", INV-POSIX, F-16 fail-closed.
- `docs/ring0/R0_8_DRIVER_DOMAINS.md` — §1.5 shapes, §3 DDENV (INV-DD-11
  boot-frozen), §5 IRQ singleton/declared-source rules, §7.1 VMM loop
  (VCPU_RUN blocks the runner; no async channel), §7.3 guest-RAM TCB,
  §10 evidence classes (host / TCG / hardware-gated), §11 named
  deferrals.
- `docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md` — §2 object model,
  §7.5 host-gated runtime rows (SVM `vmrun`/`vmlaunch` evidence absent),
  §9 teardown order, §9.5/A-13-2 currency records on *successful* entry
  only.
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — rows 50–59 (Vm family; row
  52 `SYS_VCPU_RUN` → `RDX=exit kind, R8/R9=payload`), row 70 claim;
  Provisional 71–79 never allocated without an A-20-1 amendment.
- `shared/src/d3_contract.rs` (frozen wire — `D3_OP_*` incl. ACK-typed
  STORE_CHUNK reply), `shared/src/slot_layout.rs` (`DOMAIN_SERVICE_*`
  96..102 + `DOMAIN_DMA_EVIDENCE_SLOT`=69, additive-only),
  `shared/src/ddenv.rs` (zero-entry authoring, INV-DD-11).
- `init/src/loader.rs` — `DRIVER_DOMAINS` (5 specs at base),
  `spawn_driver_domain` (zero-request acceptance, `stage_slot`
  windows), `spawn_agent` (the `FRAME_ALLOC_START + idx*1000` band the
  F-28-2 defect lives in), `spawn_unwind`.
- `vmm_smoke/src/main.rs` — the Phase-14.5 skeleton (lifecycle OK;
  `vcpu_run` returns `VM_UNSUPPORTED` on the host-gated SVM arm).
- `kernel/src/vm.rs` — `VcpuBackendState::Svm` arm returns
  `UnsupportedBackendFeature("SVM vmrun is host-gated in A3")` at HEAD;
  `kernel/src/arch/x86_64/svm.rs` — NRIPS refusal
  (`MissingCapability("nrips")`, "no TCG byte-advance fallback"),
  `svm_vmrun_stub`, the frozen in-kernel smoke paths
  (`hypervisor-smoke`/`hypervisor-linux-smoke`/`guest-control`).
- `PLAN-ROADMAP-PHASES-28-42.md` (R-RM-1, evidence classes H/T/K/HW,
  the Phase-29..42 sequence, DQ-RM-1 answer) and the roadmap branch's
  `PLAN-PHASE28.md`/`PLAN-PHASE29.md`/`PLAN-PHASE32.md` drafts +
  `conformance/blk*/` + `tools/run-blk-conf-tcg.sh` — the port sources.
- `REVIEW-INTERNAL-PHASE28-2026-09-20.md` + PLAN-PHASE28 ledger —
  carried findings this phase inherits (28.6 deferrals (a)/(b), the
  documented door/sentinel bounds).
- `tools/run-r28-svc-tcg.sh` — the milestone runner the BLK-CONF TCG
  leg wraps; `tools/run-qemu-linux-kvm.sh` — the K-leg profile pattern.

## Rulings

| ID | Ruling (RATIFIED — architect) |
|---|---|
| P29-R1 | Enter only on the Phase-28 closure base `cf7216e` or later; P27-R1..R3/P28-R3 carry verbatim: contracts normative, `d3_contract.rs`/`slot_layout.rs`/`ddenv.rs` additive-only, no hardware claims, TCG proves the emulated path only. `docs/ring0/` normative text is not edited; the RING0_ROADMAP status-tail append in 29.6 is bookkeeping, not contract text. |
| P29-R2 | One commit per step, sidecar per step (`kernel/logs/solo-integration/r29-*-*.cmd.txt`), ledger rows here only. No `cargo fmt --all`. No PR/merge — the lane branch is the deliverable. |
| P29-R3 | The ARCH-DECISION-3 text is authored by the planning lane and ratified by the architect; once ratified its R-LDD-1..9 bind every implementation lane (incl. R-LDD-1: no new native device drivers — `virtio_blk_driver` and the `e1000` stub are conformance fixtures). Implementation lanes never edit it. |
| P29-R4 | BLK-CONF is a *client* of the published D3 wire, pinned against `d3_contract.rs`, not against driver behaviour: no new wire op, no provider internals. Where the two disagree the contract wins and the divergence is a finding (roadmap-lane P28-R4 carried). On the merged provider the STORE_CHUNK ack is contract-conformant (`D3_OP_ACK` on the door wire) — the roadmap branch's F-28-1 divergence is absent here and the ported harness expects the ACK. |
| P29-R5 | **NRIPS is a hard precondition** for the SVM arm of `VcpuObject::run` (roadmap-lane P29-R3 carried): `svm_nrips == false` → typed refusal before any guest state is touched; currency records stay untouched (§9.5). No byte-advance, shadow-paging, or instruction-decode fallback is ever built to widen T coverage. The TCG hypervisor leg is **PASS-by-refusal** — a pinned named error, never a runtime claim. |
| P29-R6 | **One `vmrun` implementation** (carried): the Ring-3 arm reuses `svm_vmrun_stub` + the existing VMCB/hsave/NPT plumbing; no second entry/exit path is written, and the in-kernel smoke paths stay frozen (charter §3 — removal is Phase 39). **Exit translation is total and closed** (carried): every SVM `EXITCODE` maps to exactly one `VmExit` variant; unmapped codes → `Unknown{code}`, never panic, never silent resume; one mapping function + a host enumeration test. |
| P29-R7 | The guest blob is data, not a driver: a hand-assembled `[u8; 4096]` checked into `vmm_smoke/payload/` beside its assembly listing; no assembler dependency joins the build (carried). |
| P29-R8 | Evidence classes are stated per step and never promoted: a K result is never written as T or HW; a parked K leg is marked **K-pending (box provisioning — user-owned)**, not absent. Phase-29 exit requires the H+T legs green and the K legs landed-in-code where architecture permits (the Ring-3 arm may merge behind evidence: refusal T-provable, runtime path code-complete and pinned by H model tests, awaiting K execution). The architect may instead hold the phase open — DQ-29-5. |
| P29-R9 | The BLK-CONF TCG client is a *claims-free domain* on this tree — it rides `spawn_driver_domain` with `requests=&[]` (28.1 pattern) and the `DOMAIN_SERVICE_*` band (registry EP@96, self EP@97, client EP@99), never `spawn_agent`: the harness must not depend on the defective agent frame band (29.5). The single-opener door (DQ-28-9a) means the conf profile runs exactly one client — the profile stages the client *instead of* the vfs domain, not beside it. |
| P29-R10 | The kernel gains no device model, no instruction decoder, no boot protocol for the LDD or this phase (charter §3). A-29-1 (`SYS_VCPU_REGS`, proposed row 71 per the roadmap's cross-phase allocation table) is an amendment the architect owns — the planning lane proposes, never allocates. |

## Steps

| Step | Description | Doability | Depends on |
|---|---|---|---|
| 29.1 | **LDD charter (doc step, 28.1-style).** Port `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` from `devin/1789847903-roadmap-phases-28-42`, adapted to the merged tree: "from Phase 28" → Phase 28 closed the service machinery and Phase 29 is the pivot point; BLK-CONF references point at 29.2 (not a prior phase); fixture reclassification names the merged `DRIVER_DOMAINS` reality (vblk provider domain + e1000 stub + vfs claims-free domain); R-LDD-2's "same DOMAIN_SERVICE_* band" now cites the shipped 27.3/28.1 plumbing; R-LDD-9 evidence classes align to §10. Rulings R-LDD-1..9 + open questions DQ-LDD-1..4 stand for the architect. Cross-reference: one "refined by ARCH-DECISION-3" line appended to ARCH-DECISION-2's status header — body untouched. Evidence: the doc itself + a host pin that every `SYS_*` name it cites exists in `shared` (no phantom doors). | doc + host | — |
| 29.2 | **BLK-CONF v1 oracle port.** Port `conformance/blk/` (cases/link/table/loopback/tests/`bin/blk-conf.rs`/`expected/loopback-host.txt`) verbatim where the contract allows; adapt `link.rs`'s Ring-3 side into `conformance/blk-tcg-client` for the *reply-bound domain wire*: `SYS_CALL` on the provider door (the roadmap client predates reply-binding — its `ipc_send`+deposit leg is replaced by the `call_words` discipline 28.x standardized), OP_LOOKUP on `DOMAIN_SERVICE_REGISTRY_SLOT`@96, HELLO depositing `CLIENT_ENDPOINT_SLOT`@99 (cap-deposit reply path proven by 27.4/28.2), stream pull via `D3_OP_NEXT`. Case list unchanged (no-hello / hello / load-single / load-max / load-zero / load-oversized / store-readback / store-chunk-oversized / unknown-op / device-io); on the merged provider `fresh_provider: true` is now honest — the door_probe no longer HELLOs (28.8 F-6) so `no-hello` is a live case, not a SKIP. Store-ACK expectation follows the contract (P29-R4). Host leg: in-process loopback, `expected/loopback-host.txt` pinned; TCG leg: `tools/run-blk-conf-tcg.sh` re-based on `run-r28-svc-tcg.sh` (not r26 — the merged profile), staging the client ELF **as** `vfs_server.elf` in a dedicated conf profile (rides the existing claims-free spec — zero spec-table change; real `vfs` absent is fine: nothing on that profile consumes it) **or** a sixth claims-free spec — DQ-29-2. Verdict table extracted from `[BLK-CONF]` markers; `conformance/blk/expected/native-tcg.txt` pinned. N=3 × `--intremap {0,1}`. Evidence: host verdict table green + TCG table green + `[BLK-CONF] verdict=PASS`. | host + TCG | 29.1 (charter names the oracle; landable in parallel) |
| 29.3 | **DQ-29-1 — TCG capability probe (answered).** Verify on *this* box (QEMU 6.2.0) whether TCG exposes SVM **with NPT and nRIP-save** to guests; record the answer verbatim + the probe transcript as a `kernel/logs/r29-dq/NOTES.md`-style artifact. Planning-lane pre-run already executed on this session's box: QMP `query-cpu-model-expansion` under `-accel tcg` → `svm=true, npt=true, nrip-save=false`, `vmx=false`, every `vmx-*` false; `-cpu qemu64,+svm,+npt` accepted under TCG — consistent with the roadmap lane's `/proc/cpuinfo` probes on 6.2 AND 9.2. Kernel-side check: `svm.rs` refuses SVM guests without NRIPS (`MissingCapability("nrips")`) — the standing no-byte-advance ruling. **Answer: Ring-3 `vmrun` evidence is class K; TCG contributes the fail-closed refusal leg only** (P29-R5). The phase records it; no shadow-paging/decoder work is scheduled. | doc (probe executed this lane) + host pin on the NRIPS gate | — |
| 29.4 | **vmm_smoke bare-payload runner — T/H legs.** (i) Refusal path first (carried 29.1-shape): NRIPS/NP precondition check in the SVM arm of `VcpuObject::run` producing the typed `nrips` refusal *before* state is touched (P29-R5); a TCG profile staging `vmm_smoke.elf` (kernel `hypervisor-svm` + milestone triple) prints the pinned refusal marker and exits clean — PASS-by-refusal; H unit test on the precondition. (ii) Payload + translation table: the hand-assembled 4 KiB 16-bit blob (`CPUID` → `OUT 0xE9` → `RDMSR`/`WRMSR` on an intercepted MSR → load from an unmapped GPA → `HLT`) checked in with its listing (P29-R7); the total EXITCODE→`VmExit` mapping function + enumeration test (P29-R6); `vmm_smoke` loader legs (`GMEM_MAP` GPA 0/0x1000, `VCPU_RUN` arm) coded complete behind the refusal so the K legs run unmodified. (iii) A-29-1 amendment text drafted (`SYS_VCPU_REGS`, proposed row 71 — the RDX/R8/R9 exit encoding cannot return `CPUID`/`IN` results or advance RIP without a register door; architect assigns). No `Vm`-family row otherwise touched. | host + TCG (refusal leg only) | 29.3 |
| 29.5 | **F-28-2 disposition on the merged tree + agent-band guard.** Verify and pin: (i) the merged 5-spec `DRIVER_DOMAINS` overflows nothing — domain spawns stage through explicit `stage_slot` windows (600..639 vfs, 342..399 vblk, 282..299 e1000, 465.. tcg, 420.. vmm_smoke), all audited disjoint and < 4096 by the r28_1 audit pins — the defect is unreachable on the domain path and the BLK-CONF client never rides it (P29-R9); (ii) the latent defect on the `spawn_agent` path is real at base: `agent_idx ≥ 4` ⇒ frame band ≥ 4500 > radix-12 root CNode ⇒ `SYS_RETYPE` out-of-range (the roadmap branch's live repro on `vfs_server.elf`-as-agent-4), and the idx-3 band (3500+) runs through the worker TCB/notif bands at `3500+idx*32`/`3600+idx*32`. Fix shape (DQ-29-6): a fail-closed bound in `spawn_agent` — `agent_idx > AGENT_MAX_IDX` ⇒ named `[loader] agent spawn refused: idx bound` marker before any retype — plus a host pin asserting the declared agent set stays inside both bounds. Evidence: host pin + (if cheap) a TCG run staging a 5th agent name showing refusal-by-name, not silent absence. | host (+ optional TCG) | — |
| 29.6 | **K-parked runtime legs + carries sweep + roadmap tail (doc).** (i) Record the parked K legs precisely: real `vmrun` exit matrix, host-tick `ExternalInterrupt` preemption pin, live pause/teardown — all written as **K-pending (AMD box provisioning — user-owned)** with the exact `tools/run-qemu-linux-kvm.sh`-style invocation and log destination (`kernel/logs/r29-k/`) ready for the box's first session; on availability these execute as a `29-k` evidence step without re-planning. (ii) Carries sweep: re-affirm DQ-28-7's deferral (e1000/BAR-authoring rulings stay OPEN and are *decided at the passthrough phase's planning*, not here — DQ-29-7); F-15 (non-colliding IRQ posture) and F-13 carried open; the 28.6 deferrals (push_send/push_recv guard→link TOCTOU; ai_daemon migrate-to-offline-core) carried; F-22-9 wrapper check for the Vm-family rows this phase touches. (iii) RING0_ROADMAP status tail: Phase-28 row appended (claims-free service domain + IPC corrections closed) + Phase-29 direction paragraph (LDD pivot; DQ-29-1 answer; K pending). (iv) `HYPERVISOR_STATE.md` one-paragraph note: Ring-3 VMM track reopened; TCG = svm+npt/no-nrips; SVM runtime rows stay "host-gated (K)" verbatim — status text only, VMX rows unchanged. | doc + host | 29.1–29.4 |
| 29-rev | Internal adversarial + fidelity review of the phase (24.7/25-rev/26-rev/27-rev/28-rev precedent): BLK-CONF verdict table vs `d3_contract.rs` text (P29-R4); charter vs ARCH-DECISION-2 (no contradiction); every 29.3/29.4 evidence class; the 29.5 bound pins. | review | all |

Step numbering is provisional — the architect may re-scope. Lane
discipline: disjoint file ownership (29.1 `kernel/docs/` + pin file;
29.2 `conformance/` + `tools/` + `kernel/logs/r29-2/`; 29.3
`kernel/logs/` only; 29.4 `kernel/src/vm.rs` + minimal `svm.rs`
visibility + `vmm_smoke/` + `shared/` additive constants if A-29-1 is
ratified — sequence after 29.3 anyway for review hygiene; 29.5
`init/src/loader.rs` + pin; 29.6 docs cross-cutting, lands last before
review), `git pull --rebase` before push, ledger rows appended at table
end.

## Carries — open deferrals + findings dispositioned

| Deferral / finding | Origin | Disposition |
|---|---|---|
| ARCH-DECISION-3 exists only on the roadmap branch (PROPOSED) | `devin/1789847903-roadmap-phases-28-42` | **29.1** — ported, adapted, presented for ratification |
| BLK-CONF harness + `run-blk-conf-tcg.sh` + `blk-tcg-client` exist only on the roadmap branch, on the pre-reply-bound wire | same | **29.2** — ported + adapted; the executable CRIT-DECAY (d) oracle |
| R0_5 §7.5 host-gated SVM rows (`vmrun`, real exits) | P11.5/P14 | **29.4 T-leg + K-parked legs** — refusal path evidenced on T; runtime evidence awaits the AMD box (DQ-29-1) |
| R0_5 §7.5 host-gated VMX rows | P14 | **Left open** — Phase 41 (Intel matrix) |
| **F-28-2** `spawn_agent` frame band overflows radix-12 at `agent_idx ≥ 4` (idx-3 band also threads worker bands) | roadmap-lane 28.2b live repro | **29.5** — unreachable on the merged domain path; latent defect gets the fail-closed bound + pin |
| F-28-1 `D3_OP_ACK` doc/wire divergence | roadmap-lane BLK-CONF | **Absent on this tree** — door wire replies ACK; closed by 29.2's contract-pinned table |
| 28.6 deferral (a): `push_send`/`push_recv` dying-guard check-then-link TOCTOU (stale send-queue entries survive `SYS_TCB_DELETE`) | 28-rev F-5 | **Left open** — structural; the documented guard→link-window-closing sketch stands; next residuals sweep or an IPC hardening step. Swept at 29.6 (2026-09-20): carried, not scheduled |
| 28.6 deferral (b): ai_daemon imbalance migrates to an offline core under `-smp 1` → `smp.rs` frozen-topology panic | 28-rev F-10 | **Left open** — init-territory guard candidate; recorded, not scheduled. Swept at 29.6 (2026-09-20): carried, not scheduled |
| Forced-exit doorbell / async VMM channel / exit deadline | R0_8 §7.1 item 4 + §11 | **Left open** — roadmap Phase 36 (`SYS_VCPU_KICK`, A-36-1) |
| MSI/MSI-X door; IRQ trigger/polarity/destination; shared-IRQ semantics; Shared-access shapes (§1.5); SharedFrame (§7.3); `Failed` hardware-reset | contract §11 | **Left open** — amendment-class (Phase 36) / hardware-gated (Phase 37) / post-1.0 |
| F-13 IRQ-driven fault drain; F-15 IRQ bind/ack leg unexecuted (every authored line IsaCollides/PinAbsent on q35) | 25-rev / 27-rev | **Left open** — the non-colliding-line posture is an authoring-tools item re-evaluated at the IRQ-door phase. Swept at 29.6 (2026-09-20): carried open, unchanged |
| Raw-MMIO e1000 domain + real-inventory authoring remainder (BAR/class codes) | §11 + DQ-26-6 + DQ-28-7 | **Deferred to the passthrough phase** (roadmap 32) — DQ-29-7 re-affirms: the BAR authoring-point + G3-scope rulings stay OPEN and are decided where a BAR window is actually guest-mapped. Swept at 29.6 (2026-09-20): re-affirmed verbatim — DQ-28-7/DQ-29-7 rulings stay OPEN, decided at the passthrough phase's planning (roadmap 32); no pre-decision this phase |
| `SYS_VIRTIO_*` OwningRoot check on use-verbs | DQ-26-3 ratified no | **Left open** — binding-table confinement stands |
| DQ-27-8 framebuffer console dead under TCG | 26-rev note — architect-owned | **Left open** — unchanged |
| REGISTRY wedge workaround (Phase-11.4); registry stays an agent | carried / DQ-28-8 | **Watch item** — unchanged |
| 25.12 real-hardware run; 24.7 formal external review | user-owned | **Left open** — user-owned |
| In-kernel Linux-smoke device models (`hypervisor-*-smoke`, `guest-control`, embedded payload) | P7 legacy | **Frozen** (charter §3 once ratified) — removal is Phase 39 |
| I.3B multi-AP KVM HOLD | RING0_ROADMAP | **Unchanged** — the same missing K substrate as 29.4's parked legs |
| F-22-12 gs-relative residual; F-22-1 register-only replies | P22 | **Left open** — roadmap Phase 39 |
| F-22-9 `libveridian` wrapper coverage | ABI §9 | **Done at 29.6** — all Vm-family rows this phase touched (50–59, the `vmm_smoke` set) have `libveridian` wrappers; missing: none. Coverage table in `kernel/logs/r29-k/NOTES.md`; A-29-1's `SYS_VCPU_REGS` wrapper lands with the amendment lane (row unallocated) |
| G-19-1 reclaim thread; G-19-2b EPT/NPT shootdown | P19/P20 | **Left open** — roadmap Phases 35 / 37-41 |

## Design questions (provisional — evidence may revise)

- **DQ-29-1 TCG SVM/NPT capability — ANSWERED (this lane's pre-run):**
  QEMU 6.2.0 TCG advertises `svm`+`npt` but not `nrip-save` (QMP
  expansion; consistent with the roadmap lane's `/proc/cpuinfo` probes
  on 6.2 and 9.2); `svm.rs` refuses SVM guests without NRIPS (no
  byte-advance fallback — standing ruling). Consequence: every Ring-3
  runtime leg is **K**; TCG carries the refusal leg + all
  non-hypervisor legs. K is **not yet available** (AMD nested-KVM box
  provisioning is user-owned) — the K legs are scheduled and parked,
  not dropped (P29-R8).
- **DQ-29-2 BLK-CONF TCG client vehicle.** (a) Stage the client ELF as
  `vfs_server.elf` in a dedicated conf profile — rides the existing
  claims-free spec, zero spec-table change (recommended for v1:
  same trick the roadmap branch used, now domain-shaped so F-28-2 is
  unreachable by construction); (b) a sixth claims-free
  `DRIVER_DOMAINS` spec with its own audited stride (cleaner naming,
  real spec-table cost); (c) repair the agent band and keep the agent
  vehicle (rejected — spends the 29.5 fix on a fixture and keeps
  evidence off the domain path).
- **DQ-29-3 Conf-profile composition.** The door is single-opener
  (DQ-28-9a): the conf run stages the client *instead of* the vfs
  domain and drops `vfs`-dependent chains from that profile's
  expectations. `fresh_provider: true` — the `no-hello` case runs
  live (door_probe no longer HELLOs). `expected/native-tcg.txt` is
  pinned fresh on this tree; the roadmap branch's unpinned table is
  not inherited.
- **DQ-29-4 Exit payload packing.** `R8`=NRIP for `Io`/`Msr`/`Cpuid`/
  `Halt`; `R9`=exit-specific (port|size|dir / MSR index / fault GPA /
  vector) — additive text on R0_E1 row 52's `VCPU_RUN_EXIT_*` note,
  filed with A-29-1 (carried from the roadmap 29.2 spec).
- **DQ-29-5 Phase exit vs K availability.** Options: (a) close the
  phase at H+T with K legs code-landed and parked (recommended — the
  roadmap's evidence-honesty rule is satisfied because the phase
  claims T for the refusal leg only, and `29-k` executes the parked
  legs the first session the box exists); (b) hold the phase open
  until K evidence lands (rejected as default — it gates the
  charter/oracle milestone on user-owned logistics). Architect
  decides at sign-off.
- **DQ-29-6 Agent-band fix shape.** (a) Fail-closed bound +
  `AGENT_MAX_IDX` pin (recommended — honest, cheap, documents the
  ≤4-agent bound); (b) re-band `spawn_agent` to explicit audited
  windows like `DRIVER_DOMAINS` (real init work — only if the
  architect wants agents to scale); (c) leave latent (rejected —
  silent spawn failure is how F-28-2 surprised the roadmap lane).
- **DQ-29-7 e1000/raw-MMIO deferral — recorded evaluation (DQ-28-7
  carried).** The raw-MMIO NIC needs (i) a post-probe BAR authoring
  point vs INV-DD-11's boot-frozen inventory, (ii) the 26.5
  window-size restrict revisited (e1000 BAR0 = 128 KiB), (iii) a
  G3-scope ruling for ring DMA, (iv) a non-colliding IRQ posture. Its
  TCG ceiling is register-read evidence — thin for a headline — and
  under R-LDD-1 its only remaining role is *passthrough fixture* at
  the Phase-32 mechanism phase, where the BAR authoring ruling becomes
  concrete (`SYS_GMEM_MAP_IOMEM` guests a window). **Recommend:
  deferred again** — the rulings are named for Phase-32 entry, and
  this phase's only e1000-adjacent work is keeping the stub spec
  un-obliterated. If the architect wants P29 to pre-decide the
  authoring point, the decision record lands in 29.6 without a step.
- **DQ-29-8 Host-tick exit class (carried).** The host scheduler tick
  arriving during guest execution surfaces as `ExternalInterrupt`
  (physical vector), not `VmExit::Timer` — `Timer` stays reserved for
  a guest-visible timer intercept (Phase 36). The K-parked tick pin
  asserts `ExternalInterrupt`.

## Out of scope

Linux boot / any device model / any in-guest code (Phase 30+); real
`vmrun` evidence itself (K-parked — scheduled, not produced this
phase); VMX runtime (Phase 41); multi-vcpu; NPT shootdown evidence;
MSI/MSI-X and IRQ trigger/polarity (Phase 36); passthrough and any
`GMEM_MAP_IOMEM` door (Phase 32); e1000 datapath (DQ-29-7);
`docs/ring0/` normative text (status-tail appends in 29.6 excepted);
`D3_OP_*` wire changes; new native drivers (R-LDD-1 once ratified);
`cargo fmt --all`; ledger rows.

## Ledger

| Step | Description | Status | Commit |
|---|---|---|---|
| — | (plan draft — no implementation rows; the planning lane records no ledger row) | — | — |
| 29.1 | **LDD charter (doc step).** `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` ported from `devin/1789847903-roadmap-phases-28-42` and adapted to the merged tree: §1 thesis — Phase 28 closed the service machinery (claim'd `blk` provider domain, claims-free `vfs` domain, domain↔domain IPC, single-opener doors), Phase 29 is the pivot; BLK-CONF references point at step 29.2; R-LDD-1's fixture table names the merged `DRIVER_DOMAINS` reality (`virtio_blk_driver.elf` provider / `e1000_claim_stub.elf` claim-only / `vfs_server.elf` claims-free); R-LDD-2 cites the shipped 27.3/28.1 `DOMAIN_SERVICE_*` band (96..102); R-LDD-9 aligns to R0_8 §10 classes (H/T/K-pending-inside-hardware-gated/HW). Rulings R-LDD-1..9 + DQ-LDD-1..4 stand **PROPOSED** — the architect ratifies by editing the status header. §3 future doors named by amendment suffix (`GMEM_MAP_IOMEM`/A-32-1, `VCPU_KICK`/A-36-1, A-36-2, Phase-38 leaves) — never the `SYS_` prefix (allocation is the amendment's, P29-R10). ARCH-DECISION-2 status header gained the single "Refined by ARCH-DECISION-3" line; body untouched. Pins `r29_1` (7 tests): every `SYS_*` the charter cites resolves to a `pub const` in `shared/` (no phantom doors), future-door suffix+phase-tag shape, R-LDD/DQ lists, PROPOSED header, the AD2 refined-by line + body-untouched pin. Host 1721/0/19 +19 doctests (lane-local — this lane's tree; cumulative count is the merged ledger's); `cargo check` green (kernel default). Sidecar `r29-1-charter`. | done (doc + host) | `phase29 29.1:` |
| 29.2 | **BLK-CONF v1 oracle port.** `conformance/blk/` ported verbatim (cases/link/table/tests/bin + host pin); loopback adapted to the contract — HELLO + STORE_CHUNK emit `D3_OP_ACK` (P29-R4; F-28-1 absent) with a `NoAckOnStoreChunk` mutation case keeping store-readback honest. `conformance/blk-tcg-client` rewritten for the reply-bound door wire: `OP_LOOKUP` on `DOMAIN_SERVICE_REGISTRY_SLOT`@96, HELLO depositing `CLIENT_ENDPOINT_SLOT`@99 via cap_transfer, deadline-armed `SYS_CALL` per op, `D3_OP_NEXT` per-word pull; `fresh_provider: true` live (`no-hello` runs on the wire — DQ-29-3). TCG vehicle per DQ-29-2a: client staged as `vfs_server.elf` on the claims-free spec under `init --features blk-conf-profile` (svc choreo suppressed — zero spec-table change); `tools/run-blk-conf-tcg.sh` re-based on the r28-5 runner with `[BLK-CONF]` table extraction + pinned `expected/native-tcg.txt`. Pins `r29_2` (7 tests). Host: blk-conf 5/0, r01a-host 1721/0/19 +19 doctests (lane-local — this lane's tree; 1714 base + this step's 7 pins); `cargo check` green (kernel default + milestone triple; init both profiles). TCG: N=3 × `--intremap {0,1}` — 6/6 `chains=ARBVCP`, `blkconf_table=pinned_match`, `verdict=PASS`, `marker_chains=all_present_in_order`. Contract divergences: none. Residual (preexisting, not 29.2): post-verdict AI-DAEMON imbalance IPI panic at -smp 1 (same signature as r28-6/r28-8 logs); serial-tear flake on the vfs-plumb print — chain marker matched on tear-proof prefix. Sidecar `r29-2-blkconf`; logs `kernel/logs/r29-2/intremap-{0,1}/`. | done (host + TCG) | `phase29 29.2:` ab4ae3f + 91facf6 |
| 29.5 | **F-28-2 disposition + agent-band fail-closed guard.** Bound computed: the radix-12 root CNode caps `spawn_agent` at `AGENT_MAX_IDX = 3` — the frame-band base `500 + idx*1000` is the bound that bites first (idx 4 → 4500 out-of-range; worker bands hold to idx 15, cnode/tcb strides to 379). Guard: `agent_idx > AGENT_MAX_IDX` ⇒ `[loader] agent spawn refused: idx bound` before any retype — refusal by name, no partial spawn. The idx-3 residual is quantified: band floor 3500 = worker-band floor; vs the declared set (Llm@1) the budget is 32 pages to the worker TCBs / 596 to the radix top — the vfs fallback's ~13-slot footprint sits inside it. Domain-path non-overflow pinned: the five-spec `DRIVER_DOMAINS` footprints stay < 4096 and pairwise disjoint; `spawn_driver_domain` never computes the agent band (P29-R9 — the defect is unreachable there). Optional TCG 5th-agent leg not taken (needs a tools/ runner edit — another lane's file; the host pins carry the disposition). Pins `r29_5` (6 tests); sidecar `kernel/logs/solo-integration/r29-5-agentband.cmd.txt`; host **1720/0/19** + 19 doctests (lane-local — 1714 base + this step's 6 pins). | done (host) | `phase29 29.5:` |
| 29.3 | DQ-29-1 probe artifact `kernel/logs/r29-dq/` (QMP expansion verbatim on this box — `qemu64,+svm,+npt`: svm=true, npt=true, nrip-save=false, vmx=false; class K conclusion) + NRIPS-gate host pin `r29_3` | T (TCG probe verbatim) + H (4 pins green) — no K claim | `phase29 29.3` |
| 29.4 | `vmm_smoke` bare-payload runner: `payload/blob.bin` + `blob.asm` (P29-R7 data, no assembler dep); total SVM `EXITCODE→VmExit` table + Vm-owned `SvmInterceptBitmaps` + `svm_vcpu_run` arm with NRIPS precondition before any guest state (P29-R5/R6); A-29-1 row-71 `SYS_VCPU_REGS` draft at `vmm_smoke/A-29-1-DRAFT.md`; TCG refusal profile `tools/run-r29-4-tcg.sh` + `kernel/logs/r29-4/` | T (TCG PASS-by-refusal — `[VM] SYS_VCPU_RUN: nrips` / `[VMM] VCPU_RUN refused: nrips`, 12-marker chain in order) + H (5 `r29_4` pins green) — exit matrix K-pending (AMD nested-KVM box, user-owned) | `phase29 29.4` |
| 29.6 | **K-parked legs + carries sweep + roadmap tail (doc-only + host pins).** `kernel/logs/r29-k/NOTES.md` records the four parked legs — K-1 the 29.4 refusal leg re-run under KVM (gate must not fire on NRIPS), K-2 the real `vmrun` exit matrix (blob traversal bounded by the absent A-29-1 register door — recorded verbatim), K-3 the host-tick `ExternalInterrupt` pin (DQ-29-8), K-4 live pause/teardown — each **K-pending (AMD box provisioning — user-owned)** with the AMD preflight, the `run-qemu-linux-kvm.sh` accel/cpu profile on the r29-4 runner shape, an exact build+launch block, and the `kernel/logs/r29-k/` destination. Carries swept: DQ-28-7/DQ-29-7 re-affirmed verbatim (e1000/BAR rulings OPEN, decided at passthrough-phase planning); F-13/F-15 carried open unchanged; 28.6 deferrals (a)+(b) carried, not scheduled; F-22-9 discharged — all 10 Vm-family rows (50–59) have `libveridian` wrappers, missing: none. `RING0_ROADMAP.md` status tail gained the Phase-28 row + Phase-29 direction paragraph (P29-R1 bookkeeping — no normative text); `HYPERVISOR_STATE.md` gained the Phase-29 note (Ring-3 VMM track reopened; SVM runtime rows stay "host-gated (K)" verbatim; VMX unchanged). Pins `r29_6` (5 tests); sidecar `r29-6-carries`; host **1748/0/19** + 19 doctests; `cargo check` green (kernel default + milestone triple + shared/init/libveridian/vmm_smoke/vfs_server). | done (doc + host) — K legs K-pending | `phase29 29.6:` |
| 29-rev | **Internal adversarial + fidelity review — REVISE (0 critical / 1 major / 2 minor / 4 notes).** Fidelity: every merged claim verified against the tree — BLK-CONF case set vs `d3_contract.rs` (10/10 on the door wire, all 6 extracted tables byte-identical to `native-tcg.txt`), charter AD3↔AD2 consistent, every 29.3/29.4 evidence class labeled honestly (T verbatim QMP + 12-marker refusal chain; H pins exercise the real table via `#[path]` mount), `AGENT_MAX_IDX=3` derivation recomputed (frame band bites first), r29-k invocations executable-shaped, F-22-9 spot-checked true, host **1748/0/19** + `blk-conf` 5/0 re-run on the lane tree. **F-29-01 (major):** `set_guest_boot_real_mode` writes guest `EFER=0` — `EFER.SVME` clear fails the VMRUN consistency check, so the parked Ring-3 run arm would produce `VMEXIT_INVALID`→`Unknown{raw}` on the AMD box, not the recorded exit matrix; every pre-existing guest-state path sets SVME (`svm.rs:1606/1665/2537/2830`), the new path zeroes it (`svm.rs:1226`). Latent only (the nrips gate refuses first on TCG — no T evidence tainted), but the "code-landed and parked / executes unmodified" claim is overclaimed. Minors: door-wire BLK-CONF assertions partly adapter-synthesized (chunk offset/zero-padding/extra-message vacuous; load cases never check payload content — store-readback is the only content check); `spawn_agent` bound limits index not footprint (in-band >32-page agent still collides with the Llm@1 worker band — quantified by the pin, not closed). Notes: ledger host counts are lane-local not cumulative (final 1748 reconciles 1714+34); AD2 "PROPOSED at Phase 29.1" reads stale post-ratification; `guest exit matrix observed (K-class)` prints for any exit sequence incl. all-UNKNOWN; r29-2 serial interleave artifact recorded. Dead axes: refusal ordering, table totality, boundary refusal at idx 4, session-binding attacks, stream-shape attacks, bitmap bounds, LAPIC read legality, `encode` totality. Report `REVIEW-INTERNAL-PHASE29-2026-09-20.md`; sidecar `solo-integration/r29-rev.cmd.txt`. | done (review) | `phase29 29-rev:` |

| 29.7 | **29-rev corrective sweep — all findings closed (0c/1M/2m → fixed; 4n → 3 fixed + 1 recorded).** `phase29 29.7a` F-29-01: `set_guest_boot_real_mode` arms guest `EFER_SVME` (was `0` — VMRUN's APM §15.5.1 consistency check would exit `VMEXIT_INVALID` before the first guest instruction on the AMD box); audit mechanized — all 5 `set_guest_efer` call sites keep SVME armed (`r29_7` pin). `phase29 29.7b` F-29-02: `D3Link::observability` — unobservable door-wire cells render `n/a-wire:<cells>` (chunk-offset/pad/term-payload/post-term) instead of vacuous PASS; load cases check payload (D1 LBA-0 prefix + non-zero body on TCG; byte-exact vs loopback image host-side); `expected/native-tcg.txt` re-pinned; TCG re-run `--intremap 0` AND `1` — `pinned_match`, `verdict=PASS`, order pairs honored both; `DoorWireSim` host tests pin the cell map + a wrong-payload FAIL. `phase29 29.7c` F-29-03: `spawn_agent` computes `agent_staged_pages` (PT_LOAD spans + safetensors + stack) and refuses `band budget` pre-retype when demand exceeds `agent_frame_budget` (nearest populated-or-reserved claimant — populated Llm worker bands via `LLM_BANDS_POPULATED`, next band floor, domain stage windows, virtio window, radix top). `phase29 29.7d` notes: F-29-04 lane-local counts marked (rows 29.1/29.2/29.5); F-29-05 AD2 refined-by → `RATIFIED at Phase 29.1`; F-29-06 `(K-class)` matrix marker now requires ≥1 named exit (all-UNKNOWN gets its own marker); F-29-07 recorded (honest already; reproduced under 29.7b re-runs). 29.4 row verified: `executes unmodified` honest again post-F-29-01. Pins `r29_7` (8 tests) + `r29_5` extension; sidecars `r29-7a/b/c/d`; host counts recorded in sidecar (lane-local). Dispositions table appended to `REVIEW-INTERNAL-PHASE29-2026-09-20.md`; evidence `kernel/logs/r29-7/`. | done (host + TCG) — K legs still K-pending, now honest | `phase29 29.7:` |
## Sign-off

| Role | Sign-off |
|---|---|
| PLANNING lane (this draft) | `phase29: PLAN-PHASE29 draft` |
| ARCHITECT (rulings + step acceptance) | **RATIFIED** — P29-R1..R10 confirmed; steps as drafted (29.3 folded into 29.4's lane — the probe answered in planning, the artifact lands with it). DQ dispositions: DQ-29-1→answered, recorded; DQ-29-2→(a) client staged as `vfs_server.elf` in the dedicated conf profile (zero spec-table cost, F-28-2 unreachable by construction); DQ-29-3→`fresh_provider: true` pinned fresh, vfs-dependent chains dropped from the conf profile; DQ-29-4→exit packing R8/R9 as drafted, filed with A-29-1 (row 71 allocated by me at amendment time); DQ-29-5→(a) close at H+T, K legs code-landed + parked; DQ-29-6→(a) fail-closed `AGENT_MAX_IDX` bound + pin; DQ-29-7→e1000 rulings stay OPEN, decided at the Phase-32 (passthrough) planning — recorded, no P29 step; DQ-29-8→host tick surfaces as `ExternalInterrupt`, `Timer` reserved for Phase 36 |
| ARCHITECT (rulings + step acceptance) | (provisional — architect owns) |
| RE-REVIEWER | — |
