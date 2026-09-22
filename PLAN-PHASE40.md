# PLAN-PHASE40 — the R0.12 ABI and wire freeze phase: the syscall-table 0–79 final review ratifying every allocated row and reserved verdict into R0_E1, the trust-boundary wire freeze (D3/D3_VFS v1+v1.1+v2, N1 named-absent, DDENV schema, slot_layout bands, vbridge v1, SPAWN [1,2], ASSIST's merged window, CONSOLE [1], INVENTORY 2, G3, component_abi, boot_info) with the compat policy landed, the libveridian wrapper-fidelity audit v2 closing F-22-9's coverage deferral (every row → wrapper + doctest), and the `ABI-FREEZE-1.0` snapshot + amendment-gated CI guard (adopted roadmap, reconciled to the merged tree)

**Base:** `hoplite/parion-f1e092d0` @ `e1b2b0d` (Track-U close
commit — the U-ledger verdict + carry ownership landed; Phase 39
substantially landed: 39.1 THREAT_MODEL LDD-as-adversary tail
`f1baca82`, 39.2 external-audit brief delivered + HOLD recorded
`4c8f27f8`, 39.3 `conformance/fuzz/` plan + committed 104-case corpus
green zero findings `fc2da910`, 39.5 the F-22 pair closed —
F-22-12 pinned host-structural, F-22-1 named at this phase's 40.2
`b448e2e0`; Phase 38 closed — 38.2b attach=Ok TCG-proven, 38.8
dispositions, 38-rev in flight; G1..G8 + G-rev + G-corr merged —
while **in flight at branch time**: the 39.4 Ring-0 removal lane
(`guest_control/`, `hypervisor/*.rs`, `kernel/Cargo.toml`,
`build.rs`, `main.rs` — its set), 39.6–39.8/39-rev pending, 38-rev,
and G9 (the ASSIST extension — `assistant/`,
`shared/src/assist_contract.rs`, `user/ask/` — its set)).
Host suite at base: **2550/0/19 + 19 doctests** (verified this
lane — the count never decreases; P40-R6 carries the P39-R3 honest
accounting of that convention under a freeze phase).

**Track:** R0.12 verbatim — "*Track: R0.12 (needs C + E:
R0.9/R0.10 closed; E complete after 33–36)*" — the thirteenth
phase of the roadmap (row 40; the file is absent at HEAD by
construction — read verbatim from `487ce77`). The C-posture
records: R0.9 CLOSED (Phase 20), R0.10 CLOSED (Phase 21); the
E-posture records: Track E complete after 33–36 — the Ring-3
driver-domain build-out that put the wire surfaces under real
service. This is the phase the roadmap itself scheduled to end
ad-hoc wire drift: RING0_ROADMAP's own R0.12 blocker column reads
"*Mudanças wire ad hoc*" — the freeze is the thing that ends it.

**Why now.** Because the roadmap's precondition is exactly the
tree's state: the syscall table reached its final allocated set in
Phase 36 (rows 76/77 ratified under A-36-1/A-36-2, the bounded
A-32-4 MSI-X extension landed); the domain wires all ratified
their served windows (SPAWN v2 window [1,2] landed U.2/U.10;
D3 v1/v1.1/v2; VB1 frozen-by-record; ASSIST v1 serving, G9's
extension in flight); every ratified contract already recorded
"frozen at R0.12" as its own standing disposition —
`kernel/docs/VBRIDGE-CONTRACT.md` verbatim "*This wire is frozen
at R0.12 and versioned from v1*"; `shared/src/slot_layout.rs`
header "*Values are FROZEN ... requires a policy note in this
file (pre-R0.12 discipline)*"; `shared/src/syscall_abi.rs`
"POLICY (pre-R0.12 discipline — ABI/wire change note)";
ARCH-DECISION-3's DQ-LDD-1 "*a frozen contract at R0.12*";
ARCH-DECISION-4's DQ-AI-1 "*frozen-at-R0.12 surface, designed
once*". The pre-R0.12 discipline is scattered across a dozen
files as self-imposed restraint; 40 converts it into one ratified
freeze with a mechanical guard. And F-22-1's deferral discharge
is owned here: 39.5 named this phase's 40.2 wire review its
venue verbatim.

**The freeze boundary is the phase's first ruling (P40-R2):**
an ABI surface is anything a second party must agree
byte-for-byte — the syscall door surface (numbers, register
convention, error taxonomy, cap types, rights, boot layout,
fault/notification/lifecycle models) plus every `shared/` wire
crossing a trust boundary — while contract-internal surfaces
(intra-domain codecs, `sched_gate`'s shared decision fn,
`d3_session`'s machinery, conformance pins, init/kernel-internal
shapes) never freeze and never pretend to. The freeze pins the
**served set**, not a promise that nothing evolves: post-freeze
change is one of exactly two shapes — an additive minor inside
the negotiated window or an explicitly negotiated new window —
each carrying an amendment file (P40-R3, DQ-40-3).

**What Phase 40 produces** (the roadmap's five rows verbatim,
reconciled to the tree):

1. **40.1** — the syscall table 0–79 final review (doc): every
   allocated row walked — the A-20-1 discriminant, the ADR-0011
   block (rows 70–79 + Authority 18 + the `SYS_ERR_DEVICE_*`
   alphabet + the §1.4 ownership gates), A-30-2's row 73,
   A-32-1's row 74 (incl. A-38-1's in-place text amendment —
   `size_bits ∈ {12,21,30}`), A-32-4's row 75 (+ the bounded
   MSI-X msg-ctrl extension — mask `0xC000_0000`), A-36-1's row
   76, A-36-2's row 77 (+ A-36-3's INTx record); the reserved
   verdicts stay verbatim (67–69 `SYS_ERR_DMA_UNSUPPORTED`, 72
   A-30-1 named-parked — DQ-31-3 trigger still unmet, 78–79
   reserved); the §9 Provisional→frozen classification ends its
   provisional era.
2. **40.2** — the wire freeze + F-22-1 discharge (doc): every
   domain wire's served version set pinned verbatim + the compat
   policy's concrete text landed (additive-only until 2.0 +
   deprecation window + amendment-file discipline) + ADR-0010's
   register-only-replies asymmetry ratified as the frozen
   contract's standing text — the deferral closes
   "ratified-as-is", never by a new door.
3. **40.3** — the `libveridian` wrapper-fidelity audit v2 (H):
   F-22-9's coverage deferral closed — every allocated row 0–79
   audited to a named wrapper + a doctest. The gap at base is
   honest: wrappers exist for the whole allocated set (r38-k's
   table, "Missing wrappers: none"), **doctests are zero** —
   the audit's real delta.
4. **40.4** — the freeze test (H): `docs/ring0/ABI-FREEZE-1.0.md`
   authored — the pinned snapshot of every ABI surface — plus the
   CI guard: a host-executable check that fails a
   signature/discriminant/wire-const change unless the change
   carries a companion amendment file. Mechanical, honest about
   its bound.
5. **40.5** — architect sign-off + `RING0_ROADMAP` R0.12 row
   CLOSED (doc) — the freeze effective from the sign-off commit.
6. **40.6** — doc tails + carries sweep (doc+H): status tails,
   every open carry re-dispositioned verbatim.
7. **40.7** — dispositions + hygiene (H+doc): minor findings
   absorbed; the in-flight rows recorded verbatim at whatever
   state the branch carries; ledger completeness; `r40_7` pins.
8. **40-rev** — internal adversarial + fidelity review (the
   exit gate per P40-R8).

## Normative inputs (binding)

- **The roadmap's Phase-40 text verbatim** — file absent at HEAD
  by construction (`git show 487ce77:PLAN-ROADMAP-PHASES-28-42.md`,
  rows 534–548):

  > **Phase 40 — R0.12: ABI and wire freeze**
  >
  > **Track:** R0.12 (needs C + E: R0.9/R0.10 closed; E complete
  > after 33–36).
  >
  > **Steps:**
  >
  > - **40.1** Syscall table 0–79 final review (amendments A-20-1,
  >   ADR-0011 block, A-32-1, A-36-1/2/3 ratified into R0_E1;
  >   reserved rows 67–69 stay reserved) — **doc**
  > - **40.2** Wire freeze (D3, N1, DDENV schema, `slot_layout`
  >   bands, vsock bridge protocol `vbridge` v1 — version fields
  >   pinned; compatibility policy `ABI_POLICY.md`: additive-only
  >   until 2.0, deprecation window) — **doc**
  > - **40.3** `libveridian` wrapper-fidelity audit v2 (F-22-9
  >   coverage deferral closed: every row has a wrapper and a
  >   doctest) — **H**
  > - **40.4** Freeze test (pinned ABI snapshot
  >   `docs/ring0/ABI-FREEZE-1.0.md` + CI check that any
  >   signature/discriminant change fails without an amendment
  >   file) — **H**
  > - **40.5** Architect sign-off + RING0_ROADMAP R0.12 row
  >   CLOSED — **doc**
  >
  > **Exit:** ABI frozen with a CI guard; wire contracts
  > versioned and frozen.

  The milestone is the roadmap's exit verbatim: *"ABI frozen
  with a CI guard; wire contracts versioned and frozen."*
- **The roadmap's 41/42 text** — the boundary read so 40 never
  swallows it: 41 is the Intel/VMX multi-platform matrix
  (K-Intel + HW-Intel legs — "*no Tier 1 claim without both
  vendors on HW*"; nothing in 40 produces a Tier claim or runs a
  guest); 42 is Kernel-1.0 readiness (gate audit, TCB statement,
  release engineering, the 1.0 boundary statement + the post-1.0
  note naming SharedFrame the first 1.x amendment candidate —
  40's freeze outputs are **input** to 42.1's gate audit, never
  a substitute for it).
- **`docs/ring0/RING0_ROADMAP.md`** — row 26 verbatim
  `| R0.12 | ABI freeze | compat policy/review | Mudanças wire
  ad hoc |` (the blocker column is the phase's purpose: ad-hoc
  wire changes end); the :39 convergência "*C+E antes de ABI
  freeze*"; the C+E posture records at :466/:492.
- **`docs/ring0/RING0_SCOPE.md`** — the scope contract: the ABI
  surface is the contract boundary itself, not a migration
  question; the guest-emulation candidates it names are 39.4's
  set, never this phase's.
- **`docs/ring0/ABI_POLICY.md`** — the compat-policy doc 40.2
  lands concretely: major = breaking change, minor = additive,
  patch = clarification; experimental surfaces marked
  explicitly; "*Novos números de syscall, novos códigos de erro
  e novos tipos de cap são emendas de ABI que exigem revisão de
  arquiteto (disciplina A-20-1 / R-22-2)*"; the stability classes
  verbatim (Stable: 0–39/49 + register convention + error
  taxonomy + cap types 0–11/13 + boot layout + fault/
  notification/lifecycle; Provisional: 40–48 virtio, 50–59 VM,
  60–66 DMA, 70–79 device/broker + Authority 18 +
  SYS_VSPACE_MAP_ANON + SYS_VIRTIO_ROUNDTRIP_RESULT; Deferred:
  SharedFrame 12, rows 67–69/72/78–79, errors MAX-19+).
- **`docs/ring0/R0_E1_RING3_ABI_CONTRACT.md`** — the syscall
  surface itself: §1 registers (RAX in/out, RDI/RSI/RDX/R8/R9/
  R10 args, R14 receive-dir copyout), §2 error alphabet
  (typed errors in `u64::MAX-1..=MAX-18`; MAX-19 and below
  free/reserved), §3 rows 0–79 incl. §3.7 device/broker block,
  §4 cap types, §5 boot layout, §6 faults, §7 notifications,
  §8 lifecycle, §9 classes + every Recorded-amendments block
  (23.3 ADR-0011; 36-era A-32-4/A-36-x; A-38-1's text) + the
  Recorded-deferral rows — F-22-1 at :530 + the Phase-39.5
  disposition tail naming 40.2 its venue.
- **`docs/ring0/ARCH-DECISIONS` / ADR-0010 / ADR-0011** — the
  amendment-file precedent (every prior ABI change carries a
  named amendment: the model the 40.4 guard enforces) + the
  ADR-0011 block's content + ADR-0010's word-parity record
  (F-22-1's substance: register-only replies ratified at 12.5 —
  "no free register exists" verbatim).
- **`kernel/docs/VBRIDGE-CONTRACT.md`** — the ratified freeze
  precedent every wire follows ("frozen at R0.12 and versioned
  from v1"; `shared/src/vbridge_contract.rs` the single source of
  truth included verbatim by vmm + in-guest crate).
- **`kernel/docs/ARCH-DECISION-3/-4/-5`** — R-LDD-4's
  hostile-input posture (the wire boundary is exactly where the
  adversary model lives — the fuzz harnesses exercise it);
  DQ-LDD-1 + DQ-AI-1's frozen-at-R0.12 dispositions;
  ARCH-DECISION-5's "no `SYS_DEBUG_*` door" ruling
  (bookkeeping stays off the ABI — a freeze-adjacent ruling this
  phase inherits).
- **The `shared/` wire inventory verified at `e1b2b0d`** —
  the domain-wire set and its served windows verbatim:
  `d3_contract.rs` (op bands `0x30`/`0x40`; A-31-BLK v1.1 +
  A-U6-VFS v2 amendments appended; `D3_VFS_MAX_SESSIONS=4`) +
  `d3_session.rs` (session-table discipline — wire-adjacent
  machinery); `spawn_contract.rs` (`SPAWN_VERSION` window
  [1,2] — v2 KILL/BUDGET appended; ERR alphabet contiguous
  1..=15); `assist_contract.rs` (`ASSIST_VERSION=1`, window
  [1,1] — the G9 extension in flight, its set never touched);
  `console_contract.rs` (`CONSOLE_VERSION=1`, ops 0x60..0x68);
  `vbridge_contract.rs` (`VB_VERSION=1`, window [1,1]);
  `ddenv.rs` (`DDENV_VERSION=2`); `inventory.rs`
  (`INVENTORY_VERSION=2`); `slot_layout.rs` (the
  `BOOTSTRAP_ROOT_*`/`CHILD_CSPACE_*` bands — self-labeled
  FROZEN under pre-R0.12 discipline); `g3_contract.rs` (the
  driver↔broker exchange byte-for-byte); `component_abi.rs`;
  `boot_info.rs` (MAGIC "VERIDIAN"); `sched_gate.rs`
  (contract-internal shared decision fn — not a wire);
  **`n1_contract.rs` absent** — no N1 wire file exists at
  freeze time (34-K1 K-parked; DQ-40-5).
- **`libveridian` at `e1b2b0d`** — the wrapper set (~90
  `pub fn` across `syscalls.rs`/`caps.rs`/`ipc.rs`/`mem.rs`):
  the r38-k F-22-9 table records "Missing wrappers: none" over
  the allocated rows; `grep -c '/// ```'` = **0** — zero
  doctests anywhere; the audit's delta is the doctest leg plus
  the row-by-row fidelity verdict.
- **`kernel/logs/r37-k/NOTES.md` + `kernel/logs/r38-k/NOTES.md`**
  — the inherited K/HW inventory verbatim (K-1..K-5, §9.5,
  F-22-9's wrapper table, 31-K1..6, 32-K1..5, 33-K1..3, 34-K1,
  35-K1, 36-K1..4, K-36-1/2, 37-K1/2, 38-K-1..4; the 38-HW
  campaign RX 7600 + P38-R6 provisioning flag).
- **`PLAN-PHASE39.md`** — the format + the in-flight set at
  branch time: 39.4 removal lane running; 39.6–39.8/39-rev
  pending; 39.2's HOLD cycle outstanding; 39.3 zero findings;
  39.5's F-22-1 verdict naming this phase the discharge venue;
  P39-R5's boundary (39 never pre-staged the freeze itself).
- **`TRACK-U-NATIVE-USERLAND.md`** — the close record at
  `e1b2b0d` + its carried items (IPC_TIMEOUT_ARMED COM1-print
  throttle → 39.8's owner row; n-U-2 kernel debug prints over a
  claimed UART → hygiene carry; the ASSIST pull-arm
  generation/epoch tag + `ask`'s bounded-stale drain → the
  G-track contract-v2 note; `MAX_CDT_NODES=2048` → shared with
  G-track, unratified; the vfs-v2 bulk-read op → the
  sector-window workaround stands).
- **`AI-PILLAR-ASSESSMENT.md`** — the G-ledger tail (G1..G8 +
  G-rev + G-corr merged; G9 in flight) + its carried items (the
  ASSIST pull-generation tag — a candidate contract-v2 fix; the
  CDT ceiling shared with U; n-G-4's eviction leg; m-G-6
  needs a D3 size word / m-G-7 pool policy; the LDD-bridge
  conformance oracle K-parked).

## Provisional-row allocation

| Row | Current state | Phase-40 verdict |
|---|---|---|
| Syscall rows 0–39, 49 | Stable (R0_E1 §9) | Frozen verbatim — ratified as-is |
| Rows 40–48 (virtio) | Provisional | Frozen verbatim — the provisional era ends |
| Rows 50–59 (VM) | Provisional | Frozen verbatim |
| Rows 60–66 (DMA) | Provisional | Frozen verbatim |
| Rows 67–69 | Reserved (`SYS_ERR_DMA_UNSUPPORTED` — DQ-37-2(a)) | Stay reserved — zero allocation (P40-R4) |
| Row 70 (`SYS_DEVICE_CLAIM`) | Provisional — ADR-0011 block | Frozen verbatim |
| Row 71 (`SYS_VCPU_REGS`) | Provisional — A-29-1 | Frozen verbatim |
| Row 72 | Named-parked — A-30-1 `SYS_VCPU_SREGS` (DQ-31-3 trigger unmet; no K box has ever served it) | Stays named-parked — recorded verbatim, never allocated, never quietly dropped |
| Row 73 (`SYS_GMEM_MAP_RANGE`) | Provisional — A-30-2 | Frozen verbatim |
| Row 74 (`SYS_GMEM_MAP_IOMEM`) | Provisional — A-32-1 + A-38-1 text (`size_bits ∈ {12,21,30}`) | Frozen verbatim |
| Row 75 (`SYS_DEVICE_CFG`) | Provisional — A-32-4 + bounded MSI-X msg-ctrl ext (`0xC000_0000`) | Frozen verbatim |
| Row 76 (`SYS_VCPU_KICK`) | Provisional — A-36-1 | Frozen verbatim |
| Row 77 (`SYS_INTERRUPT_MSI_BIND`) | Provisional — A-36-2 | Frozen verbatim |
| Rows 78–79 | Reserved | Stay reserved — zero allocation (P40-R4) |
| Errors `MAX-1..=MAX-18` | Typed | Frozen verbatim; `MAX-19`+ stays reserved |
| Cap types 0–11/13, rights, boot layout, fault/notification/lifecycle | Stable | Frozen verbatim; 12 SharedFrame stays deferred (42.5's named 1.x candidate) |
| D3 ops (v1/v1.1/v2 bands) | Ratified + served | Frozen verbatim — window discipline carries |
| SPAWN `VERSION` window [1,2] | Ratified + served | Frozen verbatim — v1/v2 both served post-freeze |
| ASSIST `VERSION` window [1,1] (or the merged G9 window) | Ratified / in flight | Frozen verbatim at whatever the tree carries at implementation (DQ-40-3/DQ-40-8) |
| CONSOLE `VERSION` 1 | Ratified + served | Frozen verbatim |
| VB1 `VERSION` 1 | Ratified + served (frozen-by-record already) | Frozen verbatim — the freeze executes the record |
| DDENV `VERSION` 2 / INVENTORY `VERSION` 2 / `slot_layout` bands / G3 / `component_abi` / `boot_info` | Ratified | Frozen verbatim |
| N1 | **Absent** — no wire file at freeze time | Named-absent verbatim (DQ-40-5) |
| New rows / ops / codes / types | — | **Zero allocated** — the phase freezes what exists (P40-R4) |

## Rulings

| ID | Ruling (PROPOSED — architect ratifies) |
|---|---|
| **P40-R1** | **Enter on the Phase-39-substantially-landed base** (`e1b2b0d` or later — the 39.4 removal lane, 39.6–39.8/39-rev, 38-rev and G9 in flight at branch time; the base advances to whatever `hoplite/parion-f1e092d0` carries at implementation time). The P27..P39 ruling chain carries verbatim: contracts normative — the doc wins over the code on conflict; contract files additive-only, never edited to match a change; no hardware claims (TCG proves the emulated path only; QEMU/TCG evidence never reads as hardware evidence); `docs/ring0/` normative text not edited (status tails excepted); benchmark wins recorded, never claimed; park doctrine carries — though this phase authors no guest/silicon legs at all (the freeze is a host-auditable property — P40-R5). |
| **P40-R2** | **The freeze boundary is trust-boundary-exact.** An ABI surface is anything a second party must agree byte-for-byte: *(syscall-ABI)* the R0_E1 door surface — numbers, register convention, error taxonomy, cap types, rights, boot layout, fault/notification/lifecycle models; *(domain-wire)* every `shared/` wire crossing a trust boundary — D3/D3_VFS (+ `d3_session` discipline), SPAWN, ASSIST, CONSOLE, VB1, DDENV, INVENTORY, `slot_layout` bands, G3, `component_abi`, `boot_info`; *(named-absent)* N1 — no wire file exists at freeze time; *(contract-internal)* everything else — intra-domain codecs, `sched_gate`'s shared fn, conformance/test pins, `vmm_smoke`/init/kernel-internal shapes — never freezes and never gets claimed. Every surface lands a verdict row in the freeze inventory — frozen-at-vN / window [lo,hi] / named-absent / not-ABI — never a silent class assignment (DQ-40-1). |
| **P40-R3** | **Freeze pins the served set; growth is amendment-gated.** A frozen wire keeps every constant and every served version/op verbatim; post-freeze change is one of exactly two shapes — an additive minor inside the negotiated window (compat-policy legal) or an explicitly negotiated new window (major) — never an in-place edit of a frozen row. The compat text lands in 40.2 verbatim: additive-only until 2.0, the deprecation window honored, each post-freeze change carrying a companion amendment file — the R0.12 blocker column verbatim ("Mudanças wire ad hoc" is what this ends). A frozen ABI is a *process* property — the guard enforces the amendment gate, it does not pretend to prove semantic stability (DQ-40-4). |
| **P40-R4** | **Zero ABI rows allocated; zero contract text rewritten.** The phase freezes what exists — it allocates no syscall row, error code, cap type, or wire op; consumes no provisional row; rewrites no normative body in place. Rows 67–69, 72 (named-parked), 78–79 stay verbatim; cap type 12 (SharedFrame) stays deferred — its named venue is 42.5's 1.x note. If a freeze leg reaches for a new allocation it refuses and files the finding as a carry. |
| **P40-R5** | **Class honesty.** The phase is doc + H only: 40.1/40.2/40.5 review and record (doc); 40.3 the wrapper audit and 40.4 the snapshot + guard (H — host-verifiable, never claimed beyond what ran). No guest legs exist in this phase — the freeze is a host-auditable property, so nothing parks and nothing promotes; TCG/K/HW carries stay verbatim under their owners; a frozen ABI is never a working-guest claim, a Tier claim, or a hardware claim (DQ-40-7). |
| **P40-R6** | **Suite-floor + accounting honesty under freeze.** The "count never decreases" convention records — freeze work adds pins/doctests/tools (the `r40_*` pin sets, 40.3's doctests, 40.4's guard tests): the floor re-baselines upward through named rows only, P39-R3's delta-table shape carried. Doctests the audit authors are real exercised code (compile + run an honest call sequence), never `assert!(true)` filler — 40-rev verifies. |
| **P40-R7** | **Lane discipline** (the P39-R7 shape carried): one commit per step `phase40 40.X:`; sidecar per step under `kernel/logs/solo-integration/` (`r40-1-*.cmd.txt` …); ledger rows appended at this table's end only — never in other phases' plans; no `cargo fmt --all`; no PR — the lane branch is the deliverable; `git pull --rebase` before push. Disjoint file ownership: 40.1 the R0_E1 status tail + its review artifact; 40.2 the freeze doc + `shared/` header status-lines **except `assist_contract.rs`** (G9's file — recorded verbatim in the freeze table, never edited while the lane runs) + `kernel/docs/` tails + the `ABI_POLICY.md` status tail; 40.3 `libveridian/` + `r40_3` pins; 40.4 `docs/ring0/ABI-FREEZE-1.0.md` + the `tools/`/`conformance/`/`kernel/tests` guard + `r40_4` pins; 40.5 the `RING0_ROADMAP` tail + sign-off; 40.6/40.7 tails + dispositions. **Never touches the in-flight sets**: 39.4's (`kernel/src/guest_control/`, `kernel/src/arch/x86_64/hypervisor/*.rs`, `kernel/Cargo.toml`, `kernel/build.rs`, `kernel/src/main.rs`), G9's (`assistant/`, `shared/src/assist_contract.rs`, `user/ask/`), 38-rev's review set. |
| **P40-R8** | **Exit gate = 40-rev + the architect's 40.5 sign-off** — the review signed and the H legs green; K/HW legs pending never block close (none authored this phase — the freeze never mints a leg). `RING0_ROADMAP`'s R0.12 row flips CLOSED only at the 40.5 sign-off commit; the phase close-out names the freeze-effective commit. |

## Amendments named by this plan

**Zero consumed; zero drafted.** The phase consumes no
provisional row and drafts no amendment — every existing
amendment (A-20-1, A-29-1, A-30-1/2, A-31-BLK, A-32-1/4, A-36-1/2/3,
A-38-1, A-U6-VFS, ADR-0010/0011) is *ratified into* the frozen
surface verbatim, recorded by name in the 40.1/40.2 tables. Any
post-freeze change rides the amendment gate the 40.4 guard
enforces — an amendment authored *inside* the freeze phase is a
contradiction (DQ-40-3).

## Steps

| Step | Description | Evidence | Depends on |
|---|---|---|---|
| **40.1** | **Syscall table 0–79 final review (doc).** The R0_E1 door surface walked row-by-row into a review artifact: every allocated row's signature + discriminant + register shape cited verbatim (0–39, 49, 40–48 virtio, 50–59 VM, 60–66 DMA, 70 `SYS_DEVICE_CLAIM`, 71 `SYS_VCPU_REGS`, 73 `SYS_GMEM_MAP_RANGE`, 74 `SYS_GMEM_MAP_IOMEM` — `size_bits ∈ {12,21,30}` per A-38-1's in-place text, 75 `SYS_DEVICE_CFG` + the bounded MSI-X msg-ctrl mask `0xC000_0000`, 76 `SYS_VCPU_KICK`, 77 `SYS_INTERRUPT_MSI_BIND`); every amendment ratified by name (A-20-1's discriminant, the ADR-0011 block, A-30-2, A-32-1, A-32-4, A-36-1/2/3, A-38-1); the reserved verdicts verbatim (67–69 `SYS_ERR_DMA_UNSUPPORTED`, 72 A-30-1 named-parked — DQ-31-3 trigger unmet, 78–79); errors `MAX-1..=MAX-18` typed, `MAX-19`+ reserved; cap types 0–11/13, rights, boot layout, fault/notification/lifecycle — each ratified; §9's Provisional classification ends its era (the Provisional→frozen transition recorded, per DQ-40-10). | The review artifact (docs/ or kernel/docs/); `docs/ring0/R0_E1` status tail; sidecar `r40-1-*.cmd.txt` | — |
| **40.2** | **Wire freeze + F-22-1 discharge (doc).** Every domain wire's served version set pinned verbatim per P40-R2's table: D3 ops (v1 + A-31-BLK v1.1 + A-U6-VFS v2 bands + `d3_session` discipline + `D3_VFS_MAX_SESSIONS=4`), N1 named-absent (DQ-40-5), DDENV schema v2, `slot_layout` bands, VB1 v1 (the ratified "frozen at R0.12" record executed), SPAWN [1,2], ASSIST's merged window verbatim (whatever the tree carries — [1,1] or G9's window, recorded never predicted), CONSOLE [1], INVENTORY 2, G3, `component_abi`, `boot_info`. The compat policy lands its concrete text (additive-only until 2.0; deprecation window honored; each post-freeze change carries an amendment file) — `ABI_POLICY.md` gets its status tail citing the freeze artifact per DQ-40-9. **F-22-1 discharges inside this row's wire review** per 39.5's named verdict: ADR-0010's register-only-replies asymmetry ratified as the frozen contract's standing text — "ratified-as-is", no new ADR, no register repurposed (the 12.5 record: no free register exists; the receive direction's R14 copyout stays the ratified shape). | The freeze artifact's wire table + compat section; `ABI_POLICY.md` status tail; `R0_E1` deferral disposition tail (F-22-1 closed); sidecar | 40.1 |
| **40.3** | **`libveridian` wrapper-fidelity audit v2 (H).** F-22-9's coverage deferral closed: every allocated row 0–79 audited to (wrapper exists, signature matches R0_E1 verbatim, doctest exercises an honest call sequence). The base is honest: wrappers cover the allocated set (r38-k "Missing wrappers: none"), **zero doctests today** — the leg's real work is the doctest surface plus the row-by-row fidelity verdict table. Gaps land as wrappers/doctests authored inside `libveridian/` only — never a syscall change, never `assert!(true)` filler (P40-R6). | Wrapper×row audit table (sidecar); doctests in `libveridian/`; `r40_3` pin tests; ledger row | 40.1 |
| **40.4** | **Freeze test (H).** `docs/ring0/ABI-FREEZE-1.0.md` authored — the pinned snapshot: every ABI surface's frozen shape verbatim (the syscall table, discriminants, error alphabet, cap types, rights, boot layout, wire consts, served windows) + the **CI guard**: a host-executable check (a `tools/` runner + `kernel/tests`/`r40_4` pins) that fails on a signature/discriminant/wire-const delta unless the change carries a companion amendment file. Mechanical and honest about its bound — it catches un-amended drift; semantic stability is the amendment review's job, not the check's (P40-R3, DQ-40-4). The check fires on a staged signature delta and stays silent on an amended one — both halves verified and recorded. | `docs/ring0/ABI-FREEZE-1.0.md`; the guard runner + pins; a staged pass/fail pair recorded in the sidecar; ledger row | 40.1, 40.2 |
| **40.5** | **Architect sign-off + RING0_ROADMAP R0.12 CLOSED (doc).** The R0.12 row flips CLOSED at the sign-off commit; the freeze is effective from that commit — post-freeze the amendment gate is the only change path (P40-R3). | `RING0_ROADMAP` status tail; the sign-off block's ARCHITECT row ratified; ledger row | 40.1–40.4 + 40-rev |
| **40.6** | **Doc tails + carries sweep (doc+H).** `IOMMU_STATE`/`HYPERVISOR_STATE` status tails (zero rows consumed this phase; no gate flips — the freeze touched no mechanism); `RING0_ROADMAP` Phase-39 close-out + Phase-40 direction sentence; every open carry re-dispositioned verbatim (the Carries table); `r40_6` structural pins. | Status tails; the carries table updated; pins; ledger row | 40.2 |
| **40.7** | **Dispositions + hygiene (H+doc).** 40.1–40.6's minor findings absorbed; the in-flight rows (39.4, 39.6–39.8/39-rev, 38-rev, G9) recorded verbatim at whatever state the branch carries — never pre-staged; ledger completeness sweep (every row closed or carry-named); `r40_7` pins. | Ledger tail; pins; sidecar | 40.1–40.6 |
| **40-rev** | **Internal adversarial + fidelity review (review — the exit gate).** Verifies per P40-R8: the boundary's honesty (every trust-boundary surface has a verdict row; nothing trust-boundary-crossing escaped the freeze; nothing contract-internal pretended to freeze); the freeze semantics' honesty (windows pinned verbatim; growth amendment-gated only; the compat text consistent with `ABI_POLICY`); the guard's honesty (it fires on a signature delta, stays silent on an amended one — the staged pair is real); the wrapper audit's honesty (every row's wrapper + doctest real — never a stub); the carries' honesty (every open item verbatim, nothing laundered); the in-flight rows' state quoted verbatim. | Review artifact + verdict; ledger row | 40.1–40.7 |

The standing verification set applies to every implementation
row, unchanged from the P27..P39 chain: `cargo check -p
veridian-kernel --target x86_64-unknown-none` (and the
multi-crate workspace check), the milestone-triple gates per
leg, and the host suite from a neutral cwd — `cd /tmp &&
RUST_MIN_STACK=16777216 cargo test --manifest-path
~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml` —
the count never decreases (P40-R6); `*.log` files are gitignored
and force-added when they are evidence. Every row lands one
commit + one sidecar (P40-R7).

## Carries

| Deferral / finding | Origin | Disposition |
|---|---|---|
| The promoted K-leg inventory — K-1..K-5, §9.5, the F-22-9 wrapper table, 31-K1..6, 32-K1..5, 33-K1..3, 34-K1 (N1), 35-K1, 36-K1..4, K-36-1/2, 37-K1/2, 38-K-1..4 | r37-k + r38-k NOTES | **Carried verbatim.** The freeze touches no leg's subject — a frozen ABI is a doc/H property; the legs re-run under their own venues, unchanged. (Re-dispositioned at 40.7 — **carried verbatim**: no leg's subject was touched — a frozen ABI is a doc/H property; the matrix/Tier rows are Phase-41's subject, never promoted here.) |
| 38-HW campaign (38-HW-1..4 + r37-hw — RX 7600; P38-R6 provisioning flag) | 38.5 | HW-parked verbatim — untouched; a frozen ABI is never a hardware claim (P40-R5). (Re-dispositioned at 40.7 — **HW-parked verbatim**: run-ready stands; the P38-R6 provisioning flag front and center; a frozen ABI never promotes a claim.) |
| A-30-1 `SYS_VCPU_SREGS` — row 72 named-parked | Phase 30 (DQ-31-3) | **Carried verbatim** — the trigger (a K box serving sregs) is still unmet; 40.1 records the row named-parked, never allocated, never dropped. (Re-dispositioned at 40.7 — **carried verbatim, named-parked**: the trigger (a K box serving sregs) is still unmet; the freeze records the row named-parked in §4 verbatim — never allocated, never dropped.) |
| Rows 67–69 / 78–79 reserved; `MAX-19`+ error space reserved; cap type 12 SharedFrame deferred | DQ-37-2(a) / the table / §9 | Stay verbatim — **zero allocation this phase** (P40-R4); SharedFrame's named venue is 42.5's 1.x note. (Re-dispositioned at 40.7 — **landed-frozen verbatim at 40.2** (`a529ed64`): 67–69 reserved-typed `SYS_ERR_DMA_UNSUPPORTED`, 72/78–79 reserved-unknown `u64::MAX`, `MAX-19`+ free, cap type 12 deferred to 42.5's named 1.x venue — zero allocated or consumed.) |
| F-22-9 wrapper-fidelity coverage deferral | r22-k via r38-k | **Discharges this phase** — 40.3 is its named owner: every allocated row → wrapper + doctest (the roadmap's verbatim requirement). (Re-dispositioned at 40.7 — **landed-closed at 40.3** (`dee99fff`): 74/74 rows wrapped, 0 gaps; the doctest leg resolved to the `wrapper_fidelity` host-pin module per the plan's escape clause — real exercised code, never filler.) |
| F-22-1 register-only-replies asymmetry (ADR-0010) | R-22-2 → 39.5 disposition | **Discharges this phase** — 39.5 named 40.2's wire review the venue; DQ-40-2(a) closes it "ratified-as-is" — the frozen contract's standing text, no new door. (Re-dispositioned at 40.7 — **landed-closed at 40.2** (`a529ed64`): ratified-as-is verbatim at freeze §9 + the contract's Phase-40.2 dispositions block; no new door, no register repurposed.) |
| F-22-12 DMA-drain pin | Phase 39.5 | **Closed** — pinned host-structural at 39.5; recorded closed, never carried again. (Re-dispositioned at 40.7 — **still closed**: recorded, never re-carried.) |
| s5.1-ir interrupt-remap gate | Phase 25/34-era | Unchanged — no gate flips this phase. (Re-dispositioned at 40.7 — **unchanged**: no gate flips this phase; the IR-amendment question stays the HW campaign's.) |
| G-19-1 reclaim thread; G-19-2b | G-ledger | Carried unchanged — G-19-2b stays open under its own venue. (Re-dispositioned at 40.7 — **carried unchanged**: the freeze touches neither.) |
| m-36-2 MSI dead letter | Phase 36.4 | Still closed verbatim — recorded. (Re-dispositioned at 40.7 — **still closed verbatim** — recorded.) |
| MSI delivery on real silicon; F-15 AMD-Vi gap | K/HW legs | Carried verbatim — the freeze never promotes a claim. (Re-dispositioned at 40.7 — **carried verbatim**: the freeze mints no claim (DQ-40-7); both stay their legs' subjects.) |
| `SYS_VIRTIO_*` OwningRoot note; DQ-27-8; F-13; 28.6 deferrals; F-30-05-3; N9; 31.2/31.3 pins; n-31-6 `STORE_CHUNK` | earlier legs | Left open unchanged — the freeze's subject doesn't cover them. (Re-dispositioned at 40.7 — **left open unchanged**: the freeze's subject doesn't cover them; nothing laundered.) |
| Forced-exit doorbell honesty; I.3B HOLD; the 25.12 HW run; the 24.7 external review | earlier legs | Carried unchanged — venue is each carry's own. (Re-dispositioned at 40.7 — **carried unchanged**: venue is each carry's own.) |
| n-32-1/n-32-2; n-34-2 in-flight-DMA residual; claim-window/claim-span contract class | Phases 32–34 | Carried verbatim / held respectively — unchanged. (Re-dispositioned at 40.7 — **carried verbatim / held respectively**: unchanged.) |
| Navi33 policy surface | 39.7's owner row (DQ-39-5) | In flight under the 39 lane — the freeze notes it as a *policy* surface (not an ABI surface) and never freezes or preempts it. (Re-dispositioned at 40.7 — **landed-closed at 39.7** (`2b3631bc`/`eca33dd9`): relocated to `tools/navi33_candidates.py` per DQ-39-5(a); the freeze noted it a policy surface — frozen nothing, preempted nothing.) |
| vbridge daemon source absent; `VBRIDGE_ELF` staging | vbridge contract record | Carried — rides to the first K-capable phase; the **wire** freezes regardless (the contract is ratified; the daemon's absence is the K-leg's subject, not the wire's). (Re-dispositioned at 40.7 — **carried**: the VB1 wire is frozen at v1 verbatim (freeze §7); the daemon source's absence stays the K-leg's subject — rides to the first K-capable phase.) |
| fb + PS/2 shell display-profile fixture | earlier record | Carried unchanged. (Re-dispositioned at 40.7 — **carried unchanged**.) |
| The Phase-39 in-flight rows — **39.4** removal (lane running; its set: `guest_control/`, `hypervisor/*.rs`, `kernel/Cargo.toml`, `build.rs`, `main.rs`), **39.6** lifecycle fault-injection, **39.7** Navi33/doc tails, **39.8** dispositions, **39-rev** | The 39 lane | Recorded verbatim at whatever state the branch carries — **this phase never touches their sets** (P40-R7); the freeze's subject (wire/ABI) is disjoint from the kernel-internal removal set. (Re-dispositioned at 40.7 — **recorded at branch state**: **39.4** (`b0379add`/`d57be88d`/`720ca229`), **39.5** (`b448e2e0`), **39.6** (`5e5446c4`/`a85bdbbe`), **39.6-corr** (`0fb6ee84`), **39.7** (`2b3631bc`/`eca33dd9`) all landed; **39.8** + **39-rev** in flight under their own lanes — verbatim, never pre-staged (DQ-40-8(a)).) |
| **38-rev** in flight | The 38 lane | Noted not gated — a review is never a wire change. (Re-dispositioned at 40.7 — **landed-closed**: SOUND at `256bbef8` (0c/0M/2m/2n).) |
| **G9** ASSIST extension in flight (`assistant/`, `shared/src/assist_contract.rs`, `user/ask/`) | The G lane | The freeze consumes **the merged window verbatim** — whatever the tree carries at implementation time ([1,1] or the G9 extension's window) is recorded, never predicted, and the file is never touched by this lane (P40-R7, DQ-40-3/DQ-40-8). (Re-dispositioned at 40.7 — **landed at freeze**: G9 merged (`2b3a5006`); freeze §7 records the ASSIST window **[1,2]** verbatim — the file never touched by this lane; G-corr-2's lane owns the in-flight corrective set.) |
| U-track carries (TRACK-U close record `e1b2b0d`) | Track U | Carried verbatim: `IPC_TIMEOUT_ARMED` COM1-print throttle → 39.8's owner row; n-U-2 kernel debug prints over a claimed UART → hygiene carry; the ASSIST pull-arm generation/epoch tag + `ask`'s bounded-stale drain → the G-track contract-v2 note (a **post-freeze amendment class** — recorded, never authored here); `MAX_CDT_NODES=2048` → shared with G-track, unratified; the vfs-v2 bulk-read op → the sector-window workaround stands. (Re-dispositioned at 40.7 — **verbatim**: `IPC_TIMEOUT_ARMED` → 39.8's owner row (unchanged); n-U-2 → hygiene carry; the ASSIST pull-arm generation/epoch tag → the G-track contract-v2 note (a post-freeze amendment class — recorded, never authored); `MAX_CDT_NODES=2048` → shared with G-track, unratified; the vfs-v2 bulk-read op → **landed** — `D3_VFS_READ_BULK` (`0x4A`) merged at `37660186`/`9927ce27` inside the negotiated window [1,2] — the sector-window workaround's record stands verbatim.) |
| G-track carries (AI-PILLAR ledger) | Track G | Carried verbatim: the ASSIST pull-generation tag — a candidate contract-v2 fix, and the frozen versioned-window machinery is exactly what it would ride (recorded, not authored — a post-freeze amendment class); the CDT ceiling (shared with U); n-G-4's eviction leg → next G lane; m-G-6 (needs a D3 size word) / m-G-7 (pool policy) records; the LDD-bridge conformance oracle → K-parked. (Re-dispositioned at 40.7 — **verbatim**: the pull-generation tag stays a post-freeze amendment class (recorded, not authored — it would ride §8/§13); the CDT ceiling shared with U; n-G-4 → next G lane; m-G-6/m-G-7 records; the LDD-bridge oracle K-parked.) |
| 39.2 external-audit HOLD cycle | Phase 39.2 | Outstanding — the cycle's verdict is its own; the freeze never waits on it and never fabricates CONFORMANT (P39-R7's shape carries). (Re-dispositioned at 40.7 — **outstanding verbatim**: the cycle's verdict is its own; never fabricated.) |
| 39.3 fuzz findings | Phase 39.3 | **None** — the committed 104-case corpus ran green; recorded verbatim (the fuzzed surfaces are this freeze's wire set — zero findings is the freeze's honest base). (Re-dispositioned at 40.7 — **none**: the green corpus stands — zero findings is the freeze's honest base.) |
| **F-40-1-5** — `entry.window` residual (`SYS_VIRTIO_DMA_UNMAP` unmaps + flushes but never clears `virtio/handoff.rs:327`'s `get_or_insert` record) | 40.1 census (M) / freeze §10 | **Carried-to-owner — a 41.x corrective row** (row added at the 40.7 sweep): the 40.5 sign-off's verbatim assignment; the freeze pins the residual shape *as-is* (§10's known-divergence clause asserts it exists — never its resolution); the lifecycle rewrite is a post-freeze change under the §8 gate. |
| **F-40-3-1 + F-40-3-3** — `tcb_configure` can't express frozen R9=`initial_rdi` (`init`'s private `tcb_configure_rdi` bypasses); `ipc_send` `()` swallows the row-1 wake/copyout codes | 40.3 audit (2 M) | **Carried-to-owner — the amendment-or-fix lane** (row added at the 40.7 sweep): the 40.5 sign-off's verbatim name; wrapper-surface corrections — the frozen ABI pins syscall shape, not wrapper signatures, so a fix inside libveridian is contract-internal (no amendment consumed); a frozen-surface change would ride §8's gate + a §13 record. |
| **F-40-3-2/4/5/6** (L/I — dest_cnode hardwired 0 on rows 50/51/59; `print` `()` swallows MAX; R15=0 timeout inexpressible; extra_words/caps unclamped) | 40.3 audit | **Record-only / fold-in** (row added at the 40.7 sweep): -2/-4 fold into the F-40-3-1/3 fix row; -5 is deliberate C1 hardening (recorded — amendment-gated if timeouts ever land); -6 optional fail-close hardening, same class. |
| **The 40.4 gate-boundary flag** (the guard's diff surface = the derived manifest; marker sections are [amendments]+[decisions] only — §1/§2/§6/§8–§12 prose is outside the gate) | 40.4 | **Record-only** (row added at the 40.7 sweep): the bound is by design — the guard catches un-amended drift on the derived surface; semantic stability is the amendment review's job, never the check's (DQ-40-4(a)). |
| **m-38-2** — DDENV corroborate-vs-mint precondition divergence (`ddenv.rs`/`inventory.rs` key `dma_authority_slot` on `has_dma_scope` while the claim mints on `dma_scope && dma_covered`) | 38-rev | **Carried-to-owner — Phase 41** (row added at the 40.7 sweep): `PLAN-PHASE41.md` names the disposition DQ-41-3 (lands at 41.5); the mint side is 39.6-corr's `space.rs`, the corroborate-side fix is a frozen-wire question — neither direction lane-clean here. |
| **The G9-adjacent ASSIST-window record** — freeze §7 freezes ASSIST at window [1,2] (G9 merged `2b3a5006`, pre-freeze-point) | 40.2 | **Record-only** (row added at the 40.7 sweep): recorded verbatim, never predicted (DQ-40-8); G-corr-2's lane owns the in-flight set — `assistant/`, `shared/src/assist_contract.rs`, `conformance/assist/` never touched by this phase. |
| **The in-flight lanes** — **39.8** (dispositions), **39-rev**, **G-corr-2**, **41.1** | this branch | **Recorded verbatim at branch state** (row added at the 40.7 sweep): running under their own lanes — never pre-staged (DQ-40-8(a)); their sets are never touched (P40-R7). |

## Design questions

- **DQ-40-1** The ABI-surface boundary — what exactly does the
  freeze cover. **(a) Trust-boundary-exact — recommended:** the
  syscall door surface + every `shared/` wire a second party must
  agree byte-for-byte (D3/D3_VFS + `d3_session` discipline,
  SPAWN, ASSIST, CONSOLE, VB1, DDENV, INVENTORY, `slot_layout`,
  G3, `component_abi`, `boot_info`); contract-internal surfaces
  (`sched_gate`'s shared decision fn — implementation shared for
  identical behavior, not a wire; conformance pins;
  `vmm_smoke`/init/kernel-internal shapes) never freeze; every
  surface lands a verdict row — frozen-at-vN / window [lo,hi] /
  named-absent / not-ABI. **(b) Kernel-ABI-only** — rejected:
  leaves the LDD/userland trust boundaries unfrozen while the
  roadmap's own row names domain wires (D3, DDENV,
  `slot_layout`, vbridge). **(c) Everything in `shared/`
  indiscriminately** — rejected: it would freeze implementation
  detail (`sched_gate`, `d3_session` internals) as if wire — a
  freeze that over-covers breaks for the wrong reason.
- **DQ-40-2** F-22-1's discharge venue and shape. **(a)
  Discharge inside 40.2's wire review — recommended:**
  ADR-0010's register-only-replies asymmetry ratifies as the
  frozen contract's standing text — closed "ratified-as-is", no
  new ADR, no register repurposed (the 12.5 record verbatim: no
  free register exists; the receive direction's R14 copyout
  stays the ratified shape). **(b) Author the multi-word-reply
  ADR now** — rejected: an amendment at freeze time contradicts
  the freeze's purpose, and no free register exists to build on.
  **(c) Carry past the freeze** — rejected: 39.5 named this
  phase the owner row verbatim.
- **DQ-40-3** What freezes vs what stays a versioned window.
  **(a) The served version set pins verbatim — recommended:**
  SPAWN [1,2] (v2 ops exist and are served), ASSIST's merged
  window verbatim (whatever the tree carries — [1,1] or G9's),
  CONSOLE [1], VB1 [1], DDENV 2, INVENTORY 2, D3's
  v1+v1.1+v2 op set, G3/`component_abi`/`boot_info` as-is;
  post-freeze growth rides amendments inside the negotiated
  windows (compat-legal) or a new negotiated window (major).
  **(b) Literal freeze** — every byte fixed, any growth is a
  new major — rejected: kills the negotiated-window machinery
  the wires already ratified (the HELLO windows exist precisely
  so a v2 doesn't re-architect). **(c) Kernel ABI only** —
  rejected per DQ-40-1(b).
- **DQ-40-4** The freeze guard's shape. **(a) Pinned snapshot +
  amendment-gated mechanical check — recommended:**
  `docs/ring0/ABI-FREEZE-1.0.md` pins the frozen tables
  verbatim; a host-executable check fails a
  signature/discriminant/wire-const delta unless the change
  carries a companion amendment file — it catches un-amended
  drift and is honest about its bound (semantic stability is
  the amendment review's job, never the check's). **(b) Full
  semantic CI** — rejected: semantic fidelity isn't
  host-verifiable mechanically; pretending so is dishonest
  coverage. **(c) Doc-only freeze** — rejected: the roadmap's
  exit names the CI guard verbatim.
- **DQ-40-5** N1's disposition. **(a) Named-absent verbatim —
  recommended:** `shared/src/n1_contract.rs` does not exist at
  freeze time (34-K1 K-parked); the freeze table records N1
  "no wire — the VB1 FUNC-class net export is the surviving
  net-provider surface (39.3's n1-vb-wire harness subject);
  authoring N1 post-freeze is a 1.x amendment, never a silent
  add". **(b) Author N1 now** — rejected: an unexercised wire
  authored at freeze time is the DQ-30-3 dead-code shape
  verbatim; 34-K1 stays K's. **(c) Drop N1 from the table** —
  rejected: the roadmap names it; the honest record is
  absent-not-dropped.
- **DQ-40-6** Suite-floor semantics at freeze. **(a) The floor
  records upward honestly — recommended:** freeze work adds the
  `r40_*` pins + 40.3's doctests + 40.4's guard tests; the count
  moves only up, through named rows (P39-R3's delta shape — a
  frozen ABI never retires coverage). **(b) Freeze the suite
  count too** — rejected: the coverage floor isn't an ABI
  surface; pinning a test count would launder the convention.
- **DQ-40-7** Hardware-claim honesty under freeze. **(a) The
  freeze claims nothing about silicon — recommended:**
  frozen-ABI is a doc/H property; every Tier/verdict claim stays
  at its evidence class verbatim; the freeze mints no hardware
  or working-guest claim; K/HW legs stay carried verbatim.
  **(b) Provisional surfaces promote to "supported" claims at
  freeze** — rejected: stability-of-shape ≠ evidence-of-work;
  a frozen provisional is a stable *contract*, not a validated
  *mechanism*.
- **DQ-40-8** Ordering vs the in-flight rows. **(a) Nothing
  gates — recommended:** the freeze's subject (wire/ABI
  surfaces) is disjoint from 39.4's kernel-internal removal set;
  ASSIST freezes at whatever window the merged tree carries at
  implementation (G9 recorded verbatim — if it lands mid-phase
  the freeze table records the merged window; the file is never
  touched by this lane); 38-rev is a review — never a wire
  change; 39.6–39.8/39-rev are non-ABI rows; the plan never
  pre-stages their outcomes. **(b) Sequence behind the
  in-flight rows** — rejected: the freeze can't freeze a moving
  target it doesn't touch either way; recording verbatim is the
  honest shape. Flagged for the architect's confirmation since
  the lanes overlap in calendar time.
- **DQ-40-9** The freeze venue + artifact shape. **(a) A single
  normative freeze artifact — recommended:**
  `docs/ring0/ABI-FREEZE-1.0.md` carries the pinned syscall +
  wire tables verbatim; the compat policy lands as the freeze
  doc's own section plus an `ABI_POLICY.md` status tail citing
  it (the doc's own "atualizar" convention); per-file header
  status-lines append only where lane-clean — `assist_contract.rs`
  recorded-not-edited while G9 runs; `R0_E1` and the ratified
  contract bodies are never rewritten in place — the freeze
  *cites* them verbatim. **(b) Rewrite R0_E1/contract bodies to
  mark frozen inline** — rejected: the additive-only convention
  forbids in-place normative edits; a freeze that rewrites the
  thing it freezes self-invalidates. **(c) Freeze recorded only
  in this plan** — rejected: the freeze must live where a reader
  of the contract finds it — under `docs/ring0`.
- **DQ-40-10** The Provisional→frozen classification's scope.
  **(a) The full allocated set ratifies — recommended:** rows
  40–48, 50–59, 60–66, 70–77 all end their provisional era
  verbatim (the roadmap's named amendment subset — A-20-1,
  ADR-0011 block, A-32-1, A-36-1/2/3 — plus A-29-1/A-30-2/
  A-32-4/A-38-1 ratified under the same sweep; a named row never
  escapes its verdict); 72 stays named-parked; 67–69/78–79 stay
  reserved under the same rule (allocate only by amendment).
  **(b) The roadmap's literal amendment list only** — rejected:
  a review that leaves row 73 (A-30-2, allocated Phase 30)
  unclassified invents a third state the contract doesn't have.

## Out of scope

- Any guest execution — the phase authors no K legs at all (the
  freeze is host-auditable; K stays K verbatim under its owners).
- Any hardware execution — 38-HW stays parked verbatim.
- The Intel/VMX multi-platform matrix — Phase 41's subject
  (K-Intel + HW-Intel legs; "no Tier 1 claim without both
  vendors on HW" verbatim).
- Kernel-1.0 release engineering — Phase 42's subject (the gate
  audit, TCB statement, the 1.0 boundary statement, the post-1.0
  note); 40's freeze outputs are *input* to 42.1, never a
  substitute.
- New ABI surfaces — new syscall rows, new wire ops, new error
  codes, new cap types: including authoring N1 (DQ-40-5), the
  ASSIST pull-generation tag's v2 fix (a post-freeze amendment
  class — recorded, never authored), SharedFrame (42.5's named
  1.x candidate), multi-vCPU guests, audio, a second LDD.
- The removal's leftovers — 39.4's set is the parallel lane's
  verbatim (`guest_control/`, `hypervisor/*.rs`,
  `kernel/Cargo.toml`, `build.rs`, `main.rs`); this phase's
  freeze is over the *wire/contract* surface, disjoint from the
  kernel-internal removal set.
- Semver work on contract-internal surfaces — they never freeze
  (P40-R2); no version tagging, no compat policy for
  intra-domain shapes.
- `cargo fmt --all`; `docs/ring0/` normative text (status tails
  excepted); ledger rows in other phases' plans; a PR (the lane
  branch is the deliverable; the architect ratifies at merge).

## Ledger

| Step | Outcome | Status | Commit |
|---|---|---|---|
| 40-plan | **Plan draft — the R0.12 ABI and wire freeze phase.** Read order executed: the roadmap verbatim via `git show 487ce77:PLAN-ROADMAP-PHASES-28-42.md` (file absent at HEAD by construction) — Phase 40 rows 534–548 quoted verbatim in Normative inputs (40.1 syscall-table 0–79 final review doc — A-20-1/ADR-0011 block/A-32-1/A-36-1/2/3 ratified into R0_E1, reserved 67–69 stay reserved; 40.2 wire freeze doc — D3, N1, DDENV schema, `slot_layout` bands, `vbridge` v1, version fields pinned, compat policy `ABI_POLICY.md` additive-only until 2.0 + deprecation window; 40.3 `libveridian` wrapper-fidelity audit v2 H — F-22-9 coverage deferral closed, every row a wrapper and a doctest; 40.4 freeze test H — `docs/ring0/ABI-FREEZE-1.0.md` pinned snapshot + CI check failing signature/discriminant change without an amendment file; 40.5 architect sign-off + R0.12 CLOSED doc; exit "ABI frozen with a CI guard; wire contracts versioned and frozen") + Phase-41/42 rows read (the matrix and the 1.0 statement stay out); `docs/ring0/RING0_ROADMAP.md` (R0.12 row 26 verbatim — the blocker column "Mudanças wire ad hoc" is the phase's purpose; :39 convergência "C+E antes de ABI freeze"; C+E posture at :466/:492); `docs/ring0/RING0_SCOPE.md` (the scope contract); `docs/ring0/ABI_POLICY.md` (the compat text 40.2 lands — major/minor/patch, stability classes, A-20-1/R-22-2 discipline); `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` full (the syscall surface: §1 registers, §2 errors `MAX-1..=MAX-18` typed/`MAX-19`+ free, §3 rows incl. §3.7 device/broker, §4 caps, §5 boot, §6 faults, §7 notifs, §8 lifecycle, §9 classes + every recorded amendment + F-22-1 at :530 + the 39.5 disposition tail naming 40.2); `kernel/docs/VBRIDGE-CONTRACT.md` (the ratified freeze precedent — "frozen at R0.12 and versioned from v1"); `kernel/docs/ARCH-DECISION-3/-4/-5` (R-LDD-4 hostile-input; DQ-LDD-1/DQ-AI-1 frozen-at-R0.12; no `SYS_DEBUG_*` door); the `shared/` wire inventory verified at `e1b2b0d` (d3_contract `0x30`/`0x40` bands + A-31-BLK v1.1 + A-U6-VFS v2 + `D3_VFS_MAX_SESSIONS=4`; d3_session discipline; spawn_contract window [1,2] + ERR 1..=15; assist_contract `ASSIST_VERSION=1` [1,1] — G9 in flight; console_contract v1 ops `0x60..0x68`; vbridge_contract `VB_VERSION=1`; ddenv `DDENV_VERSION=2`; inventory `INVENTORY_VERSION=2`; slot_layout bands self-labeled FROZEN; g3_contract; component_abi; boot_info MAGIC "VERIDIAN"; sched_gate contract-internal; **`n1_contract.rs` absent** — 34-K1 K-parked); `libveridian` verified (~90 `pub fn` — r38-k "Missing wrappers: none"; **zero doctests** — `grep -c '/// ```'` = 0, the audit's real delta); `kernel/logs/r37-k/NOTES.md` + `r38-k/NOTES.md` (the inherited K/HW inventory verbatim + F-22-9's table); `PLAN-PHASE39.md` (the format + the in-flight set: 39.4 removal lane, 39.6–39.8/39-rev pending; 39.2 HOLD outstanding; 39.3 zero findings; 39.5's F-22-1 owner naming); `TRACK-U-NATIVE-USERLAND.md` close record at `e1b2b0d` + `AI-PILLAR-ASSESSMENT.md` G-ledger (the carried items verbatim); workspace + in-flight boundaries verified (39.4's set = `guest_control/` + `hypervisor/{backend,cpu,mod}.rs` + `kernel/Cargo.toml` + `build.rs` + `main.rs`; G9's set = `assistant/` + `shared/src/assist_contract.rs` + `user/ask/`; no p40/g9 remote branches); host suite verified this lane **2550/0/19 + 19 doctests** at `e1b2b0d`. Milestone + P40-R1..R8 + DQ-40-1..10 drafted PROPOSED. | done | `phase40 plan:` |

| 40.1 | **Syscall-table 0–79 review (H, audit) — the machine-derived census.** Walked dispatch (`mod.rs:144`, `_` arm :5472) + the twins + R0_E1 §3 three-way: **74 implemented** (0–66, 70, 71, 73–77; every allocated row armed), **3 reserved-typed** (67–69 → `SYS_ERR_DMA_UNSUPPORTED`), **3 reserved-unknown** (72/78/79 → `u64::MAX`), **0 dead**, **2 implemented-unserved orphans** (39 `VSPACE_MAP_ANON`, 46 `VIRTIO_DMA_UNMAP`), **2 named-not-consumed** (A-30-1 `SYS_VCPU_SREGS` @72, A-37-1 `SYS_DMA_DOMAIN_SET_NOTIFY` @67 — no consts). Trust set = all 74 doors cross Ring-0/Ring-3 (P40-R2) classified scalar/cap/Authority-mint; served set per-row consumers recorded (vmm_smoke-only: 50–59, 61–66, 71, 73, 76; init-only: 35, 37, 47, 70; blk-driver-only: 48). Wire-shape census: pointer surface = SEND/CALL/REPLY_RECV R8+R12 in, RECV-class R14 out, PRINT RDI; out-RDX rows 71/73 + cap-count on 2/33/34; row 49 non-returning; fail-open degrade class rows 40–44 (`virtio`-sans-`pci-program` → 0) vs fail-closed 45/48. Findings ×10 (2 M: F-40-1-4 degrade-matrix + F-40-1-5 never-cleared `entry.window`; rest doc-drift L/I) — all 40.2/40.4-owned. Deliverable `docs/audits/AUDIT-BRIEF-PHASE40-40.1.md`; `r40_1` ×8 structural pins (77-member arm set, unarmed 72/78/79, no-const named verbs, reserved-arm code, feature-gate placement, 86-name/80-row census, no-r11 frame). Host suite **2567/0/19 + 19 doctests**; both cargo checks clean. Zero ABI rows, zero contract text (P40-R4). | done | `phase40 40.1:` |

| 40.2 | **The wire freeze + F-22-1 discharge (H).** Authored `docs/ring0/ABI-FREEZE-1.0.md` — the single normative freeze artifact (DQ-40-9): **74 implemented rows** (0–66, 70, 71, 73–77) frozen verbatim with per-row freeze fields (arg/register shape, error surface, cap-authority surface, semantic contract); reserved-typed 67–69 frozen as the `SYS_ERR_DMA_UNSUPPORTED` (MAX-6) refusal; reserved-unknown 72/78/79 frozen as `u64::MAX` via `_`; A-37-1 `SYS_DMA_DOMAIN_SET_NOTIFY` @67 + A-30-1 `SYS_VCPU_SREGS` @72 recorded named-not-consumed in their slots; 0 dead rows. Boundary statement (P40-R1): syscall-ABI + `shared/` wire structures freeze — contract-internal wires (D3, ASSIST, SPAWN, CONSOLE, VB1, DDENV, INVENTORY, G3, component-ABI, slot-layout) version under their own convention (the v2 precedent); each wire's served set recorded verbatim (ASSIST window **[1,2]** — G9 merged; SPAWN/D3_VFS [1,2]; CONSOLE/VB1 [1,1]; `n1_contract.rs` named-absent, DQ-40-5; `sched_gate`/policy files not-ABI). Amendment gate stated (P40-R3): new row / changed shape / new error code / new cap type = A-NN-N amendment under `docs/ring0/decisions/`, never silent; additive-only until ABI 2.0, deprecated rows held at pinned shape, companion amendment file per change; the CI guard lands 40.4. **F-22-1 closed "ratified-as-is"** (DQ-40-2(a)) — register-only replies stand verbatim (RAX/RDX/R9/R12, R14 copyout direction, no register repurposed); recorded in the contract's additive `### Recorded dispositions (Phase 40.2)` block. Finding dispositions: F-40-1-1/2/3/10 corrected verbatim (§2 band `MAX-18`, §3.5 unallocated-number tail, §9 feature list +42/43/45, §3.2 dual-gate note); F-40-1-4 degrade matrix pinned per-row verbatim; F-40-1-5 recorded in the **known-divergence** clause (`entry.window` `get_or_insert` residual pinned as-is, flagged for a 41.x follow-up); F-40-1-8 recorded as observable wire; F-40-1-6/7 carried to 40.4; F-40-1-9 no action; orphans 39/46 frozen-as-is implemented-unserved. Census-note correction: S5's `(RDX=cap count)` shorthand resolved — R9=cap count/R12=slot0 on 33/34 wakes + RecvOutput on 2; RDX=label (delivery arms + fastpath + wrappers agree). `ABI_POLICY.md` status tail + stale enumerations corrected; `VBRIDGE-CONTRACT.md` §10 freeze-execution record. `r40_2` ×12 structural pins — every assertion is something an amendment would legitimately change (known-divergence clause pinned to EXIST, never its resolution). Host suite **2594/0/19 + 19 doctests**; both cargo checks clean. Zero ABI rows, zero contract text rewritten in place (P40-R4). | done | `phase40 40.2:` |

| 40.3 | **libveridian wrapper-fidelity audit v2 (H) — F-22-9 discharged.** Machine-derived emit census over `libveridian/src/syscalls.rs` (91 `pub fn`): coverage matrix **74 wrapped / 6 not-wrapped-by-audience (67–69, 72, 78/79 reserved) / 0 not-wrapped-gap** — every implemented row emits its frozen opcode through ≥1 named wrapper. Shape fidelity walked per-row vs `ABI-FREEZE-1.0.md` §3.1–3.7: IPC block emits frozen regs verbatim (R14=out_ptr, ADR-0010 fail-close on `length > 1`, no stale RDI/RSI reply mapping); `dma_map` ratified RSI=iova/RDX=frame; attach/detach device in R8; `device_claim` fail-closed R9/R12–R15 zeros + RDX→generation; `device_cfg`/`interrupt_msi_bind`/`vcpu_run`/`vcpu_regs`/`gmem_map_range`/`dma_domain_getfault`/`virtio_bind`/`virtio_setup_queue`/`tcb_fault_reply` inout/lateout maps all match; error decode honest (`>= SYS_ERR_VM_INVALID`/`>= SYS_ERR_DMA_INVALID` bands, `== u64::MAX`, raw-code `Result`). **Trap clean** — zero reserved/dual-named/named-not-consumed opcodes emitted. Findings ×6: **2 M** (F-40-3-1 `tcb_configure` can't express R9=`initial_rdi` — `init`'s private `tcb_configure_rdi` `:533` is a live bypass; F-40-3-3 `ipc_send` `()` swallows the row-1 wake/copyout codes), 2 L (dest_cnode hardwired 0 on rows 50/51/59; `print` `()` swallows MAX), 2 I (R15=0 timeout inexpressible — documented C1 hardening; extra_words/caps unclamped vs frozen bands). **F-22-9 closed**: doctests verified impossible in-lane (build-std E0152 + allocator lang items — probed live, reverted), so the plan's escape clause resolves to the `wrapper_fidelity` host-pin module — `r40_3` ×26 pins (6 EXECUTED over verbatim-mounted `types`/`lv_ipc`/`lv_syscalls`: `device_claim_target` packing, `CapType`/`CapRights` vs frozen alphabets, IPC/registry codecs; 20 structural: coverage matrix as code, trap, per-row maps, decode bands, divergences pinned as state). In-lane fix: r01a-host's hand-mirrored `syscall_abi` facade replaced by the real `#[path]` mount (verified lossless — all 13 consts exist verbatim) — a drift-prone copy of the frozen surface removed from the suite that pins the freeze. Deliverable `docs/audits/AUDIT-BRIEF-PHASE40-40.3.md`. Host suite **2620/0/19 + 19 doctests**; both cargo checks clean. Zero libveridian code changed (audit lane — findings reported, never fixed); zero ABI rows. | done | `phase40 40.3:` |

| 40.4 | **The amendment-gated CI guard + freeze execution (H).** The freeze is now mechanically enforced: `tools/freeze_manifest.py` derives the frozen surface deterministically (both const twins' name/type/expr, wire struct field lists, dispatch arm membership + cfg gates + cfg-block markers + sentinel stubs + per-arm tail sentinels + reserved/unknown returns, freeze-doc §3 per-row fields + §4 reserved + §5 degrade matrix + §7 wire verdicts verbatim, §13 amendment record, `decisions/` file set) → committed `conformance/abi-freeze-1.0.manifest.txt`. `tools/check-abi-freeze.sh` re-derives + diffs: identical → PASS; drift + a NEW amendment marker (new §13 row or new `docs/ring0/decisions/` file, none lost) → PASS (manifest regen is the amendment's bookkeeping); drift otherwise → FAIL exit 1; marker-section shrink/rewrite → FAIL. Wired via `.github/workflows/abi-freeze.yml` (no CI dir existed — minimal checkout+run; standalone-runnable, python3 only). **Self-test proven both directions** (verbatim legs in the sidecar): clean on HEAD → PASS; `SYS_PRINT 4→5` in a scratch worktree → FAIL with the offending diff; same drift + §13 row OR + a decisions file → PASS amendment-backed; scratch reverted + removed. **F-40-1-6/7 discharged record-class**: §3.6 row 74 now carries A-32-1 + A-38-1 arg/gate text inline (PLAN-PHASE32 remains register authority — cited not rewritten); `syscall_abi.rs` `//!` register-map ~44 → all 74 allocated rows + reserved footnote (doc-hygiene — the manifest's [consts] section is bit-identical pre/post). Both recorded in the freeze doc's new §13 Amendment record; §10 dispositions marked closed-at-40.4. `r40_4` ×4 pins assert the guard exists and is armed (manifest counts 77/75/74/6 + marker sections; extractor source anchors; script executable + CI-wired; §13 needle) — never the manifest's full content. Host suite **2636/0/19 + 19 doctests**; both cargo checks clean; guard exits 0 on HEAD. Zero ABI rows, zero contract text rewritten (P40-R4) — §13/§3.6-row-74 edits are the 40.4-owned freeze artifact itself. Flags for 40.5: marker sections = [amendments]+[decisions]; prose sections outside the gate by design; F-40-1-5 `entry.window` residual still flagged for a 41.x; F-40-3-1/3 remain amendment-or-fix-lane work. | done | `phase40 40.4:` |

| 40.5 | **Architect sign-off — R0.12 CLOSED.** All milestone rows landed and verified on the merge tip: 40.1's machine-derived census (74 implemented / 3 reserved-typed / 3 reserved-unknown / 0 dead / 2 orphans / 2 named-not-consumed), 40.2's `ABI-FREEZE-1.0.md` (74 rows frozen verbatim + reserved dispositions + contract-internal wires excluded + amendment gate + F-22-1 closed ratified-as-is), 40.3's wrapper audit (74/74 wrapped, 0 gaps, F-22-9 discharged, 2M findings to named rows), 40.4's mechanical enforcement (manifest + check + CI workflow; self-test PASS/FAIL/PASS-amendment both directions). The R0.12 milestone reads verbatim: the ABI is frozen, the wire contracts version under their own convention, and the freeze is guard-enforced — a wire change without a ratified amendment fails the gate. Outstanding items all named to owners, none blocking the milestone: F-40-1-5 → 41.x corrective row; F-40-3-1/3 → amendment-or-fix lane; Phase-39 rows still closing on their own phase. Host suite **2650/0/19 + 19 doctests** at merge `8e48e99`. | done | `phase40 40.5:` |

| 40.6 | **Doc tails (doc+H).** `RING0_ROADMAP.md` `## Phase-39 close-out and Phase-40 direction` — Phase 39 recorded at branch state (39.4 `b0379add`/`d57be88d`/`720ca229`, 39.5 `b448e2e0`, 39.6 `5e5446c4`/`a85bdbbe`, 39.6-corr `0fb6ee84`, 39.7 `2b3631bc`/`eca33dd9` landed; 39.8 + 39-rev in flight verbatim, never pre-staged per DQ-40-8(a)); **R0.12 CLOSED** recorded at freeze-effective `31dd2a84` — the milestone verbatim ("ABI frozen with a CI guard; wire contracts versioned and frozen") + the guard named (`tools/check-abi-freeze.sh` + committed manifest + `.github/workflows/abi-freeze.yml`); R0.13 direction sentence (PLAN-PHASE41 `a541909a`). `IOMMU_STATE.md` `## Atualização da Phase 40` (pt-BR per the doc's own convention; freeze landed + zero ABI rows + no gate flips — F-15 verbatim, K/HW run-ready, TCG-sandbox boundary). `HYPERVISOR_STATE.md` `## Phase-40 status note` (VM/VCPU/GMEM surface frozen-as-contract — stability-of-shape never evidence-of-work per DQ-40-7; kept post-removal mechanism untouched; SVM runtime rows K-verbatim). `HARDWARE_SUPPORT_POLICY.md` `## Phase 40` (no tier flips; support table gains no row; matrix/Tier rows are Phase-41's subject). `ABI_POLICY.md` Estado-do-freeze → post-freeze binding (guard armed; **§13 record mechanism** cited; additive-until-2.0 now executed mechanically, not self-imposed). `R0_E1_RING3_ABI_CONTRACT.md` `### Recorded dispositions (Phase 40.6)` — the amendment rule mechanically enforced, zero rows/zero contract text changed; SYSCALL_TABLE: no file exists (the 40.1 audit's G1 record stands — the served surface is the contract + dispatch). Zero normative rewrites, zero ABI rows (P40-R4/R5). Cargo checks clean; host suite recorded at 40.7. | done | `phase40 40.6:` |

| 40.7 | **Dispositions + hygiene (doc+H) — every open carry re-dispositioned verbatim.** All 24 inherited carries-table rows carry `(Re-dispositioned at 40.7 — ...)`: landed-closed = F-22-1 (40.2 `a529ed64`), F-22-9 (40.3 `dee99fff`), the reserved-rows set (frozen `a529ed64`), Navi33 (39.7 `2b3631bc`/`eca33dd9`), 38-rev (SOUND `256bbef8`), the Phase-39 in-flight set (39.4/39.5/39.6/39.6-corr/39.7 landed, shas named; 39.8 + 39-rev in flight verbatim — DQ-40-8(a)), G9 (merged `2b3a5006`, ASSIST window [1,2] verbatim), the U12 bulk-read op (`D3_VFS_READ_BULK` 0x4A merged `37660186`/`9927ce27`). Carried verbatim unchanged: the K-leg inventory, 38-HW (P38-R6 stands), A-30-1 sregs, s5.1-ir, G-19-1/2b, m-36-2, MSI/F-15, the OwningRoot/DQ-27-8/F-13/28.6/F-30-05-3/N9/31.2/31.3/n-31-6 set, forced-exit/I.3B/25.12/24.7, n-32/n-34/claim-window, vbridge daemon, fb+PS/2, the remaining U/G-track carries, 39.2's HOLD outstanding, 39.3's green corpus. Phase's own items appended ×7: F-40-1-5 `entry.window` → **carried-to-owner: a 41.x corrective row** (the 40.5 sign-off's verbatim name; freeze §10 cell updated in kind — §10 is prose outside the gate); F-40-3-1/3 → **carried-to-owner: the amendment-or-fix lane** (wrapper-surface, contract-internal fix consumes no amendment); F-40-3-2/4/5/6 → record-only/fold-in; the 40.4 gate-boundary flag → record-only (by design, DQ-40-4(a)); **m-38-2** → **carried-to-owner: Phase 41** (PLAN-PHASE41's DQ-41-3, lands at 41.5); the ASSIST-window [1,2] record → record-only (G-corr-2 owns the in-flight set); the in-flight lanes → recorded verbatim at branch state. Minor findings absorbed = the F-40-3-x L/I set folded into the record rows above; ledger completeness swept — every 40.x row carries a ledger entry (machine-checked by the pin). `r40_67` ×7 structural pins (the R0.12-closed needle, the tails' needle tokens, ledger completeness + 40.7 at END, §13 record presence, every-carries-row marked, §10 owner cell, sidecar). Sidecar `kernel/logs/solo-integration/r40-67-tails.cmd.txt`. Host suite **2657/0/19 + 19 doctests**; both cargo checks clean; `tools/check-abi-freeze.sh` exits 0 (doc edits never tripped the gate — §10 is prose; no manifest regen needed). Zero normative rewrites, zero ABI rows (P40-R4/R5). Flags for 40-rev: F-40-1-5's owner is named "41.x" not yet a numbered row; F-40-3-1/3's lane named, not yet numbered; the in-flight lanes' state moves after this lands. | done | `phase40 40.7:` |

| 40-rev | **Internal adversarial + fidelity review — the phase exit gate, SOUND (0c/0M/2m/2n).** All seven axes named: **(1)** census fidelity reproduces machine-checkably — independent reparse of `match syscall_num` (`kernel/src/syscall/mod.rs`:144) = 76 arms/78 members incl. `_` (the manifest's 75/77 + `_`, same set): 74 implemented {0–66,70,71,73–77}, 3 reserved-typed {67–69} → `SYS_ERR_DMA_UNSUPPORTED`, 3 reserved-unknown {72,78,79} → `u64::MAX`, 0 dead, 2 orphans {39,46} verified zero out-of-libveridian callers (38 `set_affinity` consumed — `init`:2066, `llm_agent`:280 — correctly not orphan-classed), 2 named-not-consumed {72 A-30-1, 67 A-37-1}; const twins 86/80/6 verbatim. **(2)** freeze completeness — §3's 74 rows = census set exactly; §4 dispositions verbatim; boundary honest (contract-internal wires genuinely excluded, ASSIST window [1,2] verified); §13 amendment gate self-consistent (all four legs live-exercised); F-22-1's ADR-0010 register set matches `ipc_reply_recv` verbatim (R14=out_ptr, fail-close `length>1`); R0_E1's four corrections landed verbatim. **(3)** wrapper fidelity — 84 distinct `SYS_*` refs in `libveridian` resolve to exactly the 74 implemented rows; F-40-3-1/2/3/5 all reproduced verbatim (`tcb_configure` R9-inexpressible + `init`'s private `tcb_configure_rdi`, RSI=0 hardwire ×3, `ipc_send`→`()`, R15=0 IPC asm). **(4)** guard honesty — manifest regenerates **byte-identical** (674 lines, current not stale); self-test reproduces both directions (clean PASS / drift FAIL / drift+marker PASS / marker-shrink FAIL); `abi-freeze.yml` valid and genuinely wired. **(5)** evasion hunt — five adversarial legs in a scratch worktree: wire-const drift and arm-body/private-field drift are **gate-blind** (the minors below); numbering spoof, const-value, cfg/member/sentinel drift all caught; prose sections outside the gate by recorded design (DQ-40-4(a)). **(6)** sign-off honesty — R0.12-CLOSED verbatim (`RING0_ROADMAP`:1015–1030, freeze-effective `31dd2a84`); all nine cited shas resolve; m-38-2's owner real and numbered (DQ-41-3 → 41.5). **(7)** reproduction — zero failed-to-reproduce across the plan, freeze doc, audit briefs, and sidecars. **Minors:** **m-40rev-1** the gate's stated wire-const coverage over-reads its watch set — §7 wire `.rs` sources are outside the derived surface (`D3_OP_LOAD_RANGE 0x31→0x3F` PASSes the gate) and `FIELD_RE` takes `pub` fields only; §8/R0_E1's "wire-const drift" phrasing vs P40-R1's own boundary — disposition: prose narrowing or manifest extension, a 41.x guard-hardening/doc row. **m-40rev-2** arm-body semantic drift is gate-blind (`frame.rdx`/`rsi` swap at `:5243`, dropped `frame.r15` conjunct at `:5360`, both PASS); `abi_gates` pins compensate (:208/:433) but the host suite is not CI-wired — same corrective owner. **Notes:** **n-40rev-1** F-40-1-5→"41.x" and F-40-3-1/3→"amendment-or-fix lane" owners are directional — PLAN-PHASE41 names no numbered row yet (self-disclosed at 40.7; absorb at 41's sweep); **n-40rev-2** F-40-1-5's cited line drifted :317→`:327`, substance verbatim. Host suite **2680/0/19 +19 doctests** at review open → **2685/0/19 +19** at gate (+5 `r40_rev` pins — report presence + verdict, 40-rev row at END, row completeness, sidecar fields, tally consistency). `tools/check-abi-freeze.sh` exits 0 before and after the lane — the report lives at repo root, outside every manifest input path. Sidecar `kernel/logs/solo-integration/r40-rev.cmd.txt`. Report `REVIEW-INTERNAL-PHASE40-2026-09-22.md`. | done | `phase40 rev:` |

| 40-rev-corr | **The 40-rev corrective — both minors discharged, both notes dispositioned verbatim.** **m-40rev-1** → ruling (a) landed: `tools/freeze_manifest.py` watch-set extension — every §7 wire `.rs` source (`d3_contract`/`d3_session`/`spawn_contract`/`assist_contract`/`console_contract`/`vbridge_contract`/`ddenv`/`inventory`/`slot_layout`/`g3_contract`/`component_abi`/`boot_info`) now emits a `[consts shared/src/<file>]` section (the manifest watches VALUES; per-wire versioning stays contract-internal per P40-R1); `FIELD_RE` watches non-`pub` fields inside `repr(C)` wire structs (a private field diffs as `name: ty (private)`); the const-declaration terminator is a depth-0 `;` outside `//` comments — the trailing-comment swallow is dead (previously-dropped core-twin consts now watched incl. `SYS_THREAD_ID`/`IPC_MAX_DATA_WORDS`/`TCB_SIZE_BITS`/`FRAME_*_SIZE_BITS`/`NOTIFICATION_SIZE_BITS`). Committed manifest regenerated 674→1014 lines (+340: 302 §7 wire-const lines + recovered core consts + §13 row + ADR filename). Self-test both directions re-run on this tree: `D3_OP_LOAD_RANGE` 0x31→0x3F **FAILs** (the review's repro is dead), a private `repr(C)` field **FAILs**, a swallowed-const mutation **FAILs**, the clean tree **PASSes**. **m-40rev-2** → `.github/workflows/abi-freeze.yml` gains the `abi-gates-pins` job (checkout + `dtolnay/rust-toolchain` honoring `rust-toolchain.toml`; `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml abi_gates::` from a neutral cwd under `RUST_MIN_STACK=16777216`) — the narrowest honest slice covering arm-body semantic drift; the bound (module filter, full suite stays locally run) is recorded in the ADR. **n-40rev-2** → citation refreshed `handoff.rs:317→:327` in freeze §10 + the carries table (substance verified at the new line: `entry.window.get_or_insert(window)` inside `record_window`). **n-40rev-1** → recorded verbatim: the F-40-1-5→"a 41.x corrective row" and F-40-3-1/3→"the amendment-or-fix lane" owners stay directional — Phase 41.5/41.6 name the numbered rows; NO ACTION per the review. Amendment record per the guard's own convention: §13 row appended + `docs/ring0/decisions/ADR-0012-ABI-FREEZE-WATCH-EXTENSION.md`. `r40_rev_corr` ×8 structural pins (watch sections present per source, verbatim member needles incl. the review's repro const, extractor carries the extension, mechanical mutation self-test on the §7 const, the CI step present, citation refreshed, §13+ADR recorded, this row at END + sidecar). Sidecar `kernel/logs/solo-integration/r40-rev-corr.cmd.txt`. Host suite **2717/0/19 +19 doctests**; `cargo check -p veridian-kernel --target x86_64-unknown-none` + the full workspace feature check clean; `tools/check-abi-freeze.sh` exits 0 post-regen (the §13 record makes the drift legal). Zero ABI rows, zero wire values changed — the same pinned surface, now mechanically watched (P40-R4/R5). | done | `phase40 rev-corr:` |

| 40-wfix-1 | **The amendment-or-fix lane — F-40-3-1 + F-40-3-3 resolved, both direction (a) wrapper-only, zero wire changes.** **F-40-3-1 (a):** freeze row 17 already carries `R9=initial_rdi(0=none)` and the dispatch arm already reads `frame.r9` (r24_8c pins the read) — libveridian is contract-internal (P40-R1), so no §13 amendment, no manifest regen: the fix is the `vspace_map_frame_into`-precedent sibling `tcb_configure_rdi` in `libveridian/src/syscalls.rs` riding `syscall7` (arg6 → R9, arg7 = 0 reserved). **Init's private arm dies** — `init/src/runtime.rs`'s `tcb_configure_rdi` keeps its name as a pure delegation to `libveridian::syscalls::tcb_configure_rdi`; `spawn_driver_domain`'s single call site (the DDENV_MAP_VADDR door) is unchanged and r24_8c's pins re-pointed at the delegation (the arm-count and dispatch pins stand). **F-40-3-3:** `ipc_send` returns the frozen row-1 out surface as raw `u64` (the IPC-class convention — `ipc_receive`/`ipc_reply_recv`/`ipc_receive_zero_copy` all hand the code back verbatim); F-40-3-4 folded in per the audit — `print` returns the row-4 code the same way. **Caller sweep:** `ipc_send` had zero in-repo call sites; every SYS_SEND consumer already reads RAX — init `send_words`/`send_words_with_caps` return the code, virtio-blk `send_words`/`send_one`/`hello_deposit` retry on nonzero, `ipc_copyout` reads `rc`, init's r01b3 arm sites test `!= u64::MAX`/`!= 0`. The one `let _ =` discard (echo_srv's registration send) lives inside the self-contained `.echo_srv.text` payload section that physically cannot call libveridian — recorded as a note, not a fix; no caller should have been checking differently. New `r40_wfix` module ×8 pins (sibling arg-order map incl. `initial_rdi,0,` R12=0, the R9=0 convenience kept, private arm gone + shim delegates + single call site, `ipc_send`/`print` return the code, caller-sweep consumers still consume RAX, freeze rows unchanged, ledger row at END + sidecar) + `r40_3`/`r24_8c`/`r40_rev_corr` state pins re-pinned at the fixed shape (40-rev-corr's "nothing follows" pin relaxed to the 40.7 only-Phase-40-tail convention). The `print`→`u64` widen forced mechanical `{ print(...); }`/`};` compat wraps in expression-position callers — vmm_smoke ×52, assistant ×2, console ×1, tcg_driver ×1, e1000_claim_stub ×1, user/ask+fetch ×1 `;` each (all-print-arm matches or `!` siblings unaffected; G11-scoped files touched only for the compile contract, zero G11 logic). Guard: `tools/check-abi-freeze.sh` exits 0 untouched — contract-internal only, zero ABI rows. | done | `phase40 wfix-1:` |

## Sign-off

| Role | Sign-off |
|---|---|
| PLANNING lane (this draft) | `phase40: PLAN-PHASE40 draft` |
| ARCHITECT (rulings P40-R1..R8, DQ-40-1..10 dispositions) | **RATIFIED** — P40-R1..R8 binding. DQ dispositions: DQ-40-1 **(a)** trust-boundary-exact freeze boundary — syscall-ABI + every `shared/` trust-boundary wire, contract-internal never freezes; DQ-40-2 **(a)** F-22-1 discharges inside 40.2 "ratified-as-is" — no new door, no register repurposed; DQ-40-3 **(a)** served version set pinned verbatim + growth only amendment-gated; DQ-40-4 **(a)** `ABI-FREEZE-1.0.md` pinned snapshot + mechanical amendment-gated guard — the check's bound recorded honestly; DQ-40-5 **(a)** N1 named-absent verbatim; DQ-40-6 **(a)** suite floor records upward through named rows only; DQ-40-7 **(a)** freeze mints no silicon/guest claims; DQ-40-8 **confirmed** — nothing gates on the in-flight rows; ASSIST's window recorded verbatim whatever it carries; DQ-40-9 **(a)** `ABI-FREEZE-1.0.md` single normative artifact + `ABI_POLICY` status tail; DQ-40-10 **(a)** full allocated set ratified, 67–69/72/78–79 + cap type 12 verbatim. |
| ARCHITECT sign-off (40.5) | **R0.12 CLOSED** — milestone verified on the merge tip; outstanding items carried to named owners (F-40-1-5 → 41.x; F-40-3-1/3 → amendment-or-fix lane). |
| RE-REVIEWER | — |
