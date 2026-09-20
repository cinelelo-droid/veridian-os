# PLAN-PHASE31 — the paravirtual-transport phase, reconciled to the K-gated tree: every H-provable piece of the virtio transport + the open Phase-30 findings land now; every guest-instruction leg stays K-parked (adopted roadmap, reconciled to the merged tree)

**Base:** `hoplite/parion-f1e092d0` @ `d58a0ac` (Phase-30 closure — the
30-rev SOUND verdict merged at `e94a773` plus the N1/N2 note-fix at
`d58a0ac`; host suite baseline **1812/0/19** + 19 doctests).
**Track:** R0.8 Track-E / Track-B (hypervisor, Ring-3 only) — the fourth
phase of `PLAN-ROADMAP-PHASES-28-42.md`. The roadmap's own Phase-31
draft assumed a Phase-30 closure that never happened on this tree —
Linux→`/init` under a Ring-3 VMM is class K and the AMD nested-KVM box
is still unprovisioned (user-owned). Per DQ-30-8's ratified disposition
the boot milestone re-sequences to the first K-capable phase; this phase
takes everything in the roadmap P31 that is H-provable and adds the
findings work the 30.5/30.6/30-rev lanes surfaced.

**Why now:** the roadmap sequence puts virtio-pci + virtio-console +
virtio-vsock + the `vbridge` daemon next, gated on a guest that can run
instructions. The gate is false on this tree — but the *entire
transport substrate* is host-provable without one guest instruction:
the split-virtqueue engine and PCI model are byte-level machines over a
`GuestMem` abstraction (a test RAM image on host; the VMM's own
`VSPACE_MAP_FRAME` mappings at runtime — no new door), the hostile-input
suite is H-only by construction, the VB1 codec is a checked-in
`no_std` file both ends include verbatim, and the device models are
pure domain code. Deferring them to the K phase would repeat the
mistake Phase 30 was shaped to avoid — spending the box's first session
on code that could have been pinned months earlier. Meanwhile the phase
absorbs the open findings: F-30-05-1 is a real provider defect, the
F-30-05-2/F-30-05-4 pair is a contract gap the wire itself must close,
and N6/F-30-06-1 are the bounded-resource pair the 128 MiB K boot will
hit first.

**What Phase 31 produces:**
1. `vmm_smoke/src/virtio/` — the virtio-pci transport + split-virtqueue
   engine + `GuestMem`, host-mounted like `boot/` (DQ-30-3(a) carried:
   `vmm_smoke` is the vehicle crate; no `vmm/` crate is created —
   DQ-31-2). Everything exits only through existing doors: the transport
   consumes `SYS_VM_SET_IO_INTERCEPT` (row 58), `SYS_VM_INJECT_INTERRUPT`
   (row 56), `SYS_GMEM_MAP*` (rows 54/55/73), `SYS_VCPU_REGS` (row 71) —
   no new ABI row is allocated (A-31-0 verified against the merged tree,
   with one capacity finding dispositioned at DQ-31-1).
2. The hostile-input suite — descriptor/queue/vsock/MSI-X adversarial
   cases, every violation a typed error + `NEEDS_RESET`, VMM alive.
   This is the **gate** for the device-model steps (P31-R8).
3. virtio-console + virtio-vsock device models — H-pinned logic, their
   guest legs recorded verbatim in `kernel/logs/r31-k/NOTES.md`
   (the r30-k pattern, never absent — P31-R6).
4. The VB1 codec harness — the `vmm`-side session machine over
   `shared/src/vbridge_contract.rs` (the ratified frozen wire — the
   roadmap's P31-R7 sketch is superseded, the plan cites the contract),
   a mirrored connector-side double, host round-trip + fuzz.
5. The BLK wire amendment drafted for architect ratification — the
   disposition site for F-30-05-2 (pull-cursor lifetime) and F-30-05-4
   (no close op); the provider-svc corrective lane for F-30-05-1
   (sticky device fault / wedge — `used_idx` desync site identified).
6. The bounded-resource teardown pair — N6 (interior unmap on a full
   interval tracker → fail-closed retain) and F-30-06-1 (destroy-cspace
   candidate-table overflow on bulk windows) dispositioned together
   (DQ-31-4).
7. `kernel/logs/r31-k/NOTES.md` — the K-leg record carried forward
   verbatim (r30-k legs + the Phase-31 guest legs: virtio enumeration,
   `hvc0` console, vsock connect, VB1 HELLO/PING-PONG) — executable-
   shaped invocations, self-labeled "not evidence".

Rulings are marked **RATIFIED** — architect signed at the `p31/plan` ratification commit.

## Normative inputs (binding)

- `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` — **RATIFIED**:
  R-LDD-1..R-LDD-9 stand; §3 (the kernel gains no device model, no
  instruction decoder, no boot protocol — every door is an amendment);
  R-LDD-3 (stock Linux; `vbridge` the only guest-side project code);
  R-LDD-4 (guest output is hostile input to everything outside the
  guest — EN-03 in both directions); R-LDD-9 (evidence classes
  H/T/K/HW; parked legs recorded pending, never absent).
- `kernel/docs/VBRIDGE-CONTRACT.md` — **RATIFIED at `e1887bf`**: the VB1
  wire frozen at R0.12 (16-byte LE header `{magic,len,class,op,tag}`,
  13 CTL ops + 2 FUNC ops, closed ERR taxonomy 1..=11, AF_VSOCK
  `SOCK_STREAM` guest CID 3 → host CID 2 port 1024, epoch in HELLO_ACK,
  EN-03 both directions). `shared/src/vbridge_contract.rs` is the single
  source of truth for every constant — both ends include it verbatim.
  The roadmap draft's P31-R7 framing sketch is superseded: this plan
  cites the contract, it does not re-spec the wire.
- `docs/ring0/R0_8_DRIVER_DOMAINS.md` — §7.1 (`Npf` delivers GPA +
  access kind only — no length, no data, **intentional**; `VCPU_RUN`
  blocks; no async channel/deadline — Phase 36), §7.2 (virtio-core
  obligations — EN-03, no raw pointers, typed errors on guest input, no
  silent success, PQ-00 packed-queues-gated — bind the **model crates**;
  the separate-model-domain split stays Phase-39 hardening, models run
  in-process inside `vmm_smoke` this phase), §7.3 (guest RAM via the
  VMM's own delegated frames; `SharedFrame` deferral stands), §10/§11.
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — §3.4 (Vm family rows 50–59;
  row 52's `RDX/R8/R9` exit encoding — verified on the merged tree:
  `Io` exits deliver `port|size<<16|write<<24` in R8 + value in R9,
  fully decoded; `Npf` delivers `gpa`+access kind), §3.7 (rows 71/73
  ALLOCATED; row 72 named-reserved for A-30-1; 74–79 reserved — never
  allocated without an A-20-1-class amendment).
- `PLAN-PHASE30.md` — the sign-off block (DQ dispositions — DQ-30-1(b),
  DQ-30-3(a), DQ-30-5(a), DQ-30-6 honesty row, DQ-30-8 re-sequence), the
  carries table (every open finding this phase dispositions), and the
  30-rev row convention.
- `REVIEW-INTERNAL-PHASE30-2026-09-20.md` — SOUND 0/0/0/10n; carry
  candidates **N6** (interior `unmap_4k` on a full 16-entry tracker
  refuses → downstream retain is fail-closed, correctness preserved —
  paired with F-30-06-1), **N8** (r30_4 pins bind token sets, not
  numeric values — absorbed by 31.5's value-level pins), **N7**
  (`bzimage` accessor/acceptance asymmetry — a one-line version gate),
  N1–N5/N9/N10 hygiene/owner rows (31.9 sweep absorbs the lane-scope
  ones).
- `vmm_smoke/BOOT-SPEC.md` + `vmm_smoke/src/{main,boot/*}.rs` — the
  Ring-3 agent scaffold the transport legs attach to: `VM_HOSTING` at
  cptr 32, bootstrap untyped at 1, `stage_blob`'s `VSPACE_MAP_FRAME`
  staging convention (the `GuestMem` runtime shape), the door-sweep
  marker chains, the `#[path]` host-mount pattern (`vmm_boot`).
- `docs/ring0/HYPERVISOR_STATE.md` SVM rows (all runtime rows stay
  "host-gated (K)" verbatim) + `kernel/logs/r30-k/NOTES.md` — the
  K-parked record pattern `r31-k` extends (K-1..K-5 verbatim carries +
  new legs; "Nothing in this file is evidence").
- `conformance/blk/` v2 (21-case table, additive-only per P30-R7) +
  `shared/src/d3_contract.rs` — the wire contract of truth the
  F-30-05-2/F-30-05-4 amendment edits (additive-only ruling stands:
  new ops append, doc text tightens, no v1 row re-speced).
- `kernel/src/vm.rs` — `MAX_IO_INTERCEPTS=16` per-(port≤4B)-entry
  (`vm.rs:56`, `set_io_intercept` `vm.rs:986` — **the capacity finding
  the roadmap did not see**, DQ-31-1), the interval-compact
  `mappings` tracker (`GmemMapping`, `heapless::Vec<_,16>` —
  `vm.rs:531-590`, the N6 site at `unmap_4k` `vm.rs:785`), `VmExit`
  encode/decode totality.
- `crates/virtio-blk-driver/src/main.rs` — the F-30-05-1 defect site:
  `read_sectors`/`write_sectors` return early on `PollTimeout`/
  `BadUsedGeometry`/`BlockStatus` **before** `self.used_idx =
  expected_used` (~line 393) — the device has published the used entry
  but the cursor never advances → next-request desync = the observed
  wedge; the sticky-`device-io` mode is the companion path.
- `tools/run-{r30-1,r30-2,r30-6}-tcg.sh`, `tools/run-blk-conf-tcg.sh` —
  the TCG runner shapes this phase's T legs reuse (31.7's provider
  evidence re-runs the blk-conf profile; no new door ⇒ no new door-leg
  runner — TCG proves the emulated path only).
- `kernel/payloads/linux/{bzImage,initramfs.cpio}` — the checked-in
  Alpine `linux-virt` 6.6.14 payload (the roadmap's Buildroot wording is
  a corrected carry — the `-virt` flavour already ships virtio-pci/
  vsock config, pinned at 30.6).
- The roadmap branch's `PLAN-PHASE31.md` draft — the adopted
  destination, reconciled: its P31-R1 entry ruling (`/init` on K) is
  unmeetable pre-box and superseded by this plan's entry rule; its
  P31-R7 wire sketch is superseded by the ratified contract; its
  `vmm/src/virtio/` placement becomes `vmm_smoke/src/virtio/` (DQ-31-2);
  everything else is carried.

## Rulings

| ID | Ruling (RATIFIED) |
|---|---|
| P31-R1 | Enter on the Phase-30 closure base `d58a0ac` or later. P27-R1..R3/P28-R3/P29-R1/P30-R1..R3 carry verbatim: contracts normative; `d3_contract.rs`/`slot_layout.rs`/`ddenv.rs` additive-only; no hardware claims; TCG proves the emulated path only; `docs/ring0/` normative text is not edited (status-tail appends are bookkeeping, not contract text). The roadmap draft's P31-R1 (`/init` marker on K at entry) is unmeetable — DQ-30-8 re-sequenced the boot milestone to the first K-capable phase; this phase never holds open waiting on the box (DQ-29-5(a)). |
| P31-R2 | **All virtio configuration structures live in an I/O-port BAR; the only guest MMIO the `vmm` accepts is the notification doorbell** (roadmap P31-R2 kept verbatim). Modern virtio-pci (`VIRTIO_F_VERSION_1`) allows `virtio_pci_cap.bar` to name an I/O BAR; common-cfg/ISR/device-cfg accesses therefore arrive as fully-decoded `Io` exits (port\|size\|write in R8, value in R9 — verified on the merged tree). The notify structure lives in a separate *memory* BAR whose pages are never `GMEM_MAP`ped: a guest write is an `Npf` exit whose GPA identifies the queue (`notify_off_multiplier` = one page per queue); the write value is irrelevant. Any other `Npf` stays fatal. If DQ-31-1 (capacity) or the K run falsifies the I/O-BAR assumption for Linux's modern driver, the fallback is the transitional legacy I/O interface (`virtio_pci_legacy`) — **never an instruction decoder**. |
| P31-R3 | **Interrupts are MSI-X only** (roadmap P31-R3 kept): one table entry per queue + one for config; the guest programs vectors; the `vmm` injects via `SYS_VM_INJECT_INTERRUPT` (row 56 — TCG-evidenced as callable at 30.6, runtime effect K-parked). The MSI-X table/PBA lives in a mapped RAM-backed BAR page (guest writes land in memory, no exit); the `vmm` re-reads the table on every doorbell and on `PCI_COMMAND`/MSI-X-enable config writes; masking is honoured lazily at injection time. DQ-31-5 records the observation-lag residual. |
| P31-R4 | **Split virtqueues only** (PQ-00): `VIRTIO_F_RING_PACKED` not offered; `VIRTIO_F_INDIRECT_DESC` + `VIRTIO_F_EVENT_IDX` offered. Descriptor chains are validated before any byte is copied — bounds against guest RAM, chain length ≤ queue size, no cycles, `NEXT`/`next` consistency — every violation a typed `VirtqError` that drives the device to `NEEDS_RESET` (status bit 6); never a panic, never a silent drop. |
| P31-R5 | **Guest memory access is through the VMM's own mapping of the frames it `GMEM_MAP`ped** (§7.3 stands — they are its Frames). A `GuestMem` type with `read_obj/write_obj/copy_in/copy_out` bounded by the RAM range is the only path; no raw pointer arithmetic outside it (EN-03). Device models never hold a `&mut` into guest memory across an exit. Host-mountable by construction: `GuestMem` over a test RAM image needs no exits — this is what makes 31.1 the phase's spine. |
| P31-R6 | **The K-park standing ruling.** Evidence classes are stated per step (H/T/K/HW) and never promoted. No step executes a guest instruction: every runtime leg is **K-pending (AMD box provisioning — user-owned)**, recorded verbatim in `kernel/logs/r31-k/NOTES.md` — run-ready invocations, never absent, self-labeled "not evidence". Phase-31 exit = H legs green + T legs green where a step re-touches TCG-covered surface + K legs recorded; the phase does not wait on the box. TCG stays honest: QEMU 6.2 `svm`+`npt`/no-`nrips` ⇒ door legs only, and only where a step actually adds a door — **this phase adds none** (A-31-0 verified), so no new TCG runner is created; existing profiles re-run where a corrective touches their surface (31.7 → `run-blk-conf-tcg.sh`; 31.8 → the r30-6-shaped sweep if teardown text changes). |
| P31-R7 | **The VB1 wire is the ratified contract, not a sketch.** `kernel/docs/VBRIDGE-CONTRACT.md` + `shared/src/vbridge_contract.rs` control — v1 frozen at R0.12: `VB1` header, the closed 13-CTL + 2-FUNC op set, closed ERR 1..=11, CID 3→2:1024 SOCK_STREAM, epoch on the wire, EN-03 both directions. The roadmap's P31-R7 is superseded (its minimal op set predates ratification). 31.5 pins the *values* the 30-rev's N8 note flagged unpinned (per-op codes + min-payload against the consts — the token bijection stays). |
| P31-R8 | **The hostile-input suite gates the device models.** A device-model step is not accepted until the suite covers its surface and stays green — the suite lands immediately after the transport spine (the roadmap's 31.5 ordering, moved earlier per architect guidance). Each later device model's arrival extends the suite in the same step. |
| P31-R9 | Lane discipline (P30-R2 shape carried): one commit per step `phase31 31.X:`; sidecar per step `kernel/logs/solo-integration/r31-*-*.cmd.txt`; ledger rows here only, appended at table end; no `cargo fmt --all`; no PR — the lane branch is the deliverable; `git pull --rebase` before push. |
| P31-R10 | The phase's exit gate is **31-rev** — the internal adversarial + fidelity review row (24.7/…/30-rev precedent). Phase close requires the review signed *and* the H legs green; K legs pending never block close. |

## Amendments named by this plan (ratification required before the step that consumes them)

| ID | Consumed by | Content |
|---|---|---|
| **A-31-0 — none expected** | — | Verified against the merged tree (the roadmap's claim, checked not assumed): every mechanism this phase consumes is an allocated row — exits (52), inject (56), io/msr intercepts (57/58), gmem map/unmap (54/55/73), regs door (71), IPC/Notification family, `VSPACE_MAP_FRAME`. **No new ABI row is allocated this phase.** The one kernel-surface finding — the I/O-intercept *capacity* bound, not a row — is dispositioned at DQ-31-1 (it is a behaviour-edge change on row 58 either way; the architect rules whether it needs A-31-1 text). If a lane finds it needs a kernel change beyond that, the phase **stops** on that step and records A-31-x. |
| **A-30-1 — `SYS_VCPU_SREGS` (row 72)** | *named, not consumed* (recommended — DQ-31-3) | The allocated append point at `VCPU_REG_END=19` stays reserved. Planning-lane recommendation: **park** — its encoding cannot copy row 71 verbatim (segment state is 4-field `{selector,base,limit,attrib}` records, not scalars; CR3/EFER semantics under NPT deserve the real consumer), and BOOT-SPEC §5 already enumerates the needed sreg set, so deferring costs a named trigger, not a redesign: spend it in the first K-capable phase where the Linux entry actually drives it. The `VcpuReg` space stays closed-extensible so the append never renumbers. |
| **A-31-BLK — the D3 wire amendment** | 31.6 (draft) → provider corrective (31.7) → BLK-CONF v3 (the suite delta, ordered after ratification) | **PROPOSED text, architect ratifies.** Disposition site for F-30-05-2 + F-30-05-4, additive-only (P30-R7 compatible): (i) `D3_OP_CLOSE` appended to the closed op space — the session-teardown verb the wire lacks (a `D3_OP_HELLO`-bound epoch ends only by close today → untestable at the wire level); (ii) pull-cursor lifetime text — the cursor arms on `D3_OP_CHUNK` and lapses on `DONE`/`ERR`/`CLOSE`/stream-abandon *or* any non-`NEXT` op, the ambiguity the merged provider resolves by resetting only on `LOAD_RANGE`; (iii) sticky-fault semantics — whether a device error poisons the session or clears on next op (pinned to whatever the corrective lane lands). Proposed site: `shared/src/d3_contract.rs` doc + consts (additive — a `v1.1`-style addendum block in the file header, `D3_OP_CLOSE` appended, no v1 row re-speced); the amendment summary lands in this plan's ledger. |

## Steps

| Step | Description | Evidence | Depends on |
|---|---|---|---|
| 31.1 | **virtio-pci transport + split-virtqueue engine** — `vmm_smoke/src/virtio/{guestmem,queue,pci}.rs` (crate placement per DQ-31-2): `GuestMem` (`read_obj/write_obj/copy_in/copy_out`, bounds-checked, EN-03 — P31-R5); split-virtqueue engine (`desc`/`avail`/`used` accessors, chain walk with the P31-R4 validation set — bounds, length ≤ qsize, no cycles, NEXT/next consistency; `event_idx` suppression; `INDIRECT_DESC` offered with the nested-indirect refusal); the virtio-pci device model core (config space image, capability list — common/ISR/device cfg in the I/O BAR, notify in the unmapped memory BAR, MSI-X table/PBA in the RAM-backed BAR; feature-negotiation state machine per spec §3.1.1 — `FEATURES_OK` rejected on unknown bits; `NEEDS_RESET` semantics; doorbell-dispatch = `gpa → queue` decode over `notify_off_multiplier`). Host pins `r31_1`: chain walking on well-formed + boundary descriptors, negotiation ordering, capability layout, notify-page→queue mapping, `GuestMem` bounds. Modules mount host-side via the `#[path]` pattern (`vmm_boot` precedent); in `vmm_smoke` they are dormant-compiled until K (evidence-pinned code, not parked text — the `boot/` precedent). | **H** | phase-30 base |
| 31.2 | **Hostile-input suite** (the roadmap's 31.5, moved early — P31-R8 gate): `kernel/tests/r01a-host/src/r31_2.rs` driving the 31.1 modules with hostile inputs — descriptor `addr`/`len` outside RAM, `len` wrapping past RAM end, `next` ≥ qsize, cyclic chains, chain > qsize, `avail.idx` jumps > qsize, `used` at an unmapped GPA, nested-indirect tables, notify on a never-configured queue, feature bits set after `FEATURES_OK`, MSI-X vector `0xFFFF`/masked-at-injection — every case: a named `VirtqError`/`VsockError`, device → `NEEDS_RESET`, model alive. The suite is the gate every later device model must pass — new device steps append their surface's cases in-step. | **H** | 31.1 |
| 31.3 | **virtio-console model** (spec §5.3) — `vmm_smoke/src/virtio/console.rs`: one port, no multiport feature; RX/TX queue mechanics, device cfg (cols/rows), the hvc0-mirror surface (`[VMM][hvc0]` prefix) defined as the model's output sink. Host pins `r31_3` + suite extension (console-cfg bounds, queue packet shapes). Guest leg — `console=hvc0` cmdline, `/init` arrival via hvc0 — **K-parked** verbatim into `r31-k/NOTES.md`. | **H** (K parked) | 31.1, 31.2 |
| 31.4 | **virtio-vsock model** (spec §5.10) — `vmm_smoke/src/virtio/vsock.rs`: guest CID 3 → host CID 2, RX/TX/event queues, `VIRTIO_VSOCK_TYPE_STREAM` only, `buf_alloc`/`fwd_cnt` flow control honoured, SEQPACKET/dgram not offered; the `VsockConn` surface (connect-from-guest only this phase) that the VB1 harness rides in-process. Host pins `r31_4`: connection state machine under out-of-order/duplicate `RST`/`SHUTDOWN`, `buf_alloc=0`, packet `len` > queue buffer. Guest leg — AF_VSOCK connect to CID 2:1024 — **K-parked** verbatim. | **H** (K parked) | 31.1, 31.2 |
| 31.5 | **VB1 codec harness — vmm-side + connector-double, round-trip + fuzz.** The `vmm`-side session machine over `shared/src/vbridge_contract.rs` (`vmm_smoke/src/vb1/` — CLOSED→HELLO→OPEN→CLOSING→CLOSED per §3, export/attach/detach bookkeeping, tag windows bounded by `VB_MAX_INFLIGHT`, epoch tracking) plus a mirrored connector-side test double — both ends pinned against the same consts file. Host pins `r31_5`: session-state legality matrix (pre-HELLO, second HELLO, post-BYE, direction violations → the named ERR codes), tag rules (0/reused/unmatched), value-level pins closing N8 (per-op hex + min-payload asserted against the consts — the 30-rev gap), and a deterministic fuzz leg (host-side PRNG-driven byte streams through decode+session — ≥10⁶ iterations, no panic, always a typed outcome). | **H** | — (parallel with 31.1–31.4) |
| 31.6 | **BLK wire amendment draft (A-31-BLK) — F-30-05-2 + F-30-05-4.** Additive-only edit to `shared/src/d3_contract.rs`: `D3_OP_CLOSE` appended, pull-cursor lifetime rules written, sticky-fault semantics named — PROPOSED text for architect ratification (the contract file is the disposition site; no v1 row re-speced). BLK-CONF v3 rows are scoped here but **ordered after ratification** (the suite's additive pattern — new rows append after the 21; the provider must implement the op for a real verdict). If ratification lands mid-phase the v3 rows ride 31.7's TCG evidence. | doc (+H pins on the text↔consts coherence) | — (parallel) |
| 31.7 | **F-30-05-1 provider corrective — the `blk` provider domain.** `crates/virtio-blk-driver`: the used-cursor desync — `used_idx` advances only on the success path (~`main.rs:393`); error returns (`PollTimeout`/`BadUsedGeometry`/`BlockStatus`) leave it stale though the device published the used entry → wedge; the sticky-`device-io` companion mode (device fault poisoned across subsequent valid requests) gets its named semantics from the 31.6 amendment. Corrective scope: cursor advance/reconcile on every published entry, post-error serviceability per the amended text, `device-err-recovery` row re-pinned from pinned-FAIL to the corrected verdict (both observed modes' records preserved in the ledger). Evidence: host loopback 21/21 + `run-blk-conf-tcg.sh` N=3 × `--intremap {0,1}` re-pinned; the `FAIL: recovery load not served` record transitions honestly (kept in the log history; the table records the new observed verdict). | host + **T** | 31.6 ratification for the `D3_OP_CLOSE`/cursor half; the desync fix may land earlier if the architect rules the halves separable |
| 31.8 | **Bounded-resource teardown corrective — N6 + F-30-06-1 paired** (per architect guidance; the alternative is carry-with-trigger — DQ-31-4). Proposed scope: (i) `map_range` interval coalescing — adjacent contiguous same-perms commits merge into the live interval instead of consuming a slot each (shrinks the exhaustion surface N6's refuse-on-full hits; host-pinnable on `ModelOnly`); (ii) `unmap_4k` interior-on-full — the bounded-retain path made explicit and pinned (frame retained fail-closed is the ratified semantic; the step either narrows the window via coalescing + a drain note, or lands a tracked retained-set consult — the lane names the consumer set first, the DQ-30-5 pattern); (iii) `destroy_cspace` candidate-table bound — the F-30-06-1 record: 256-candidate preflight vs ~1Ki live caps (and ~32K at the K target) — disposition = a candidate-table sizing or a drain-into-revoke contract note the architect picks; the revoke-before-exit workaround stays meanwhile. Kernel-surface edits here are flagged (vm.rs/space.rs internal bounds — not ABI text). | host + **T** (the r30-6-shaped sweep re-run if teardown text/prints change) | — (parallel; lanes never touch the same files as 31.1 simultaneously — it owns `vmm_smoke/src/virtio/`, this owns `kernel/src/{vm.rs,cap/space.rs}` internals) |
| 31.9 | **K-record + carries + doc tails sweep** (the 30.6 analog, doc-only + H pins). (i) `kernel/logs/r31-k/NOTES.md` — r30-k legs carried verbatim where unchanged (K-1..K-5 + the A-29-1 traversal; deltas noted) + the Phase-31 legs recorded run-ready: virtio-pci enumeration at CF8/CFC (the intercept program list, bounded by the DQ-31-1 disposition), hvc0 console path, vsock connect + VB1 HELLO/PING-PONG exit line, the `Npf`-only-on-notify-pages histogram gate (the P31-R2 check the K log must show). (ii) Carries sweep — every open finding's disposition updated in this plan's table. (iii) Doc tails: `RING0_ROADMAP` Phase-30 closure row + Phase-31 direction paragraph; `HYPERVISOR_STATE.md` Phase-31 paragraph (SVM runtime rows stay "host-gated (K)" verbatim; a "paravirtual transport" note names the model crates and their evidence class). (iv) Hygiene absorbs (30-rev lane-scope notes): N1 comment miscount, N3/N4 stale labels, N5 doc contradiction, N7 the one-line `bzimage` version gate — one-line edits, recorded per-file. Pins `r31_9` (structural pins on the record/carries/tails — the r30_6 pattern). | doc + **H** | all steps' file surfaces settled |
| 31-rev | **Internal adversarial + fidelity review** (30-rev precedent): every claim vs its evidence class; hostile-suite coverage vs each model's surface; the VB1 pins vs `VBRIDGE-CONTRACT.md` values; the amendment text vs `d3_contract.rs`; the corrective lanes' before/after records honest (pinned-FAIL history preserved); the P31-R9 grep gate (`git diff` vs plan scope); K-record invocations executable-shaped. **Phase close is gated on this row.** | review | all |

Step numbering keeps the roadmap's device identities (31.1 transport,
console/vsock models, the hostile suite) while re-sequencing for the
K-gated tree — the suite moved early (P31-R8), and the findings work
joins the phase per architect guidance. Lane discipline: disjoint file
ownership (31.1–31.5 `vmm_smoke/src/{virtio,vb1}/` + host pins + no
kernel surface; 31.6 `shared/src/d3_contract.rs` + `conformance/blk/`
text; 31.7 `crates/virtio-blk-driver/` + `conformance/blk` v3 rows +
blk-conf runner; 31.8 `kernel/src/{vm.rs,cap/space.rs}` + pins;
31.9 cross-cutting docs/logs — lands last before review).

**Verification gates every implementation step names** (the standing
set): `cargo check -p veridian-kernel --target x86_64-unknown-none` +
the milestone triple `r02b-i1-logical-topology,pci-program,iommu-program-confirm`
+ `-p veridian-shared -p init -p libveridian -p vmm_smoke -p vfs_server`;
host suite `cd /tmp && RUST_MIN_STACK=16777216 cargo test
--manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml`
— entry baseline **1812/0/19** at `d58a0ac`; the suite count never
decreases.

## Carries — open deferrals + findings dispositioned

| Deferral / finding | Origin | Disposition |
|---|---|---|
| K legs K-1..K-5 + the A-29-1 full traversal (`Cpuid→Io→Msr→Msr→Npf→Halt`) | `kernel/logs/r30-k/NOTES.md` | **Carried verbatim into `kernel/logs/r31-k/NOTES.md`** (31.9) plus the Phase-31 guest legs (virtio enumeration, hvc0, vsock+VB1 handshake); K-pending — execute without re-planning when the box lands |
| The roadmap branch's `PLAN-PHASE31.md` draft | `devin/1789847903-roadmap-phases-28-42` | **Superseded by this plan** — its P31-R1 entry requirement (`/init` on K) is unmeetable pre-box; P31-R2/R3/R4/R5 substance adopted as this plan's rulings; P31-R6 (`vbridge` sole guest code) stands; P31-R7 superseded by the ratified contract (P31-R7); its 31.4 `vbridge` daemon + `tools/linux-guest/` recipe carries to the first K-capable phase (authored code with no exercisable path is dead code parked — the DQ-30-3 logic) |
| A-30-1 `SYS_VCPU_SREGS` (row 72) | roadmap allocation table | **Recommended: named, not consumed** (DQ-31-3 — park until the first K-capable phase; the append point at `VCPU_REG_END=19` stays reserved and the space stays closed-extensible). If the architect rules adopt-now it becomes a step behind amendment gating |
| A-32-1 `GMEM_MAP_IOMEM` (74), A-32-4 `DEVICE_CFG` (75), A-36-1 `VCPU_KICK` (76), rows 77–79 | roadmap allocation table | **Untouched** — allocation stands |
| DQ-28-7/DQ-29-7 e1000/raw-MMIO rulings | 26-rev/28-rev/29.6/30.6 | **OPEN** — decided at the passthrough phase's planning (roadmap 32), verbatim re-affirmation; no pre-decision this phase |
| F-13 IRQ-driven fault drain; F-15 IRQ bind/ack leg unexecuted | 25-rev/27-rev | **Left open** — carried unchanged |
| 28.6 deferrals ((a) `push_send`/`push_recv` TOCTOU; (b) ai_daemon `-smp 1` panic artifact) | 28-rev | **Left open** — carried, not scheduled |
| F-30-05-1 post-device-error recovery absent + nondeterministic (wedge / sticky `device-io`) | 30.5 BLK-CONF v2 | **Adopted-now** — 31.7 provider corrective (`used_idx` desync site identified at `crates/virtio-blk-driver` ~line 343–393); the pinned-FAIL record is preserved in log history, the table re-pins the corrected verdict |
| F-30-05-2 pull-cursor lifetime contract-silent | 30.5 | **Adopted-now** — 31.6 amendment draft (A-31-BLK); BLK-CONF orders NEXT probes before arm-leaving legs meanwhile |
| F-30-05-3 LBA5 unpinnable (provider svc rewrites it) | 30.5 | **Left open — recorded** — unpinned by construction; no corrective this phase |
| F-30-05-4 no close op on the wire | 30.5 | **Adopted-now** — `D3_OP_CLOSE` in the 31.6 amendment draft |
| F-30-05-5 loopback `image_byte` period-256 blindness | 30.5 | **Carried** — a wider alphabet lands with the next loopback extension (BLK-CONF v3 is the natural site — flagged inside 31.6/31.7's scope note, not a separate step) |
| F-30-06-1 `destroy_cspace` 256-candidate preflight overflow on bulk windows | 30.6 sweep | **Landed at 31.8** — candidate-table sizing won per DQ-31-4's preference: Phase-2 sweeps into the shared `DESTROY_CANDIDATES` static (`MAX_DESTROY_CANDIDATES=16384` > the 13680-object registry population; dedup bounds fills at live objects + stale-gen duplicates), still fail-closed on true overflow — no drain-into-revoke contract note needed; the revoke-before-exit workaround stays as belt-and-suspenders |
| N6 interior `unmap_4k` on a full tracker → bounded retain | 30-rev | **Landed at 31.8** — `map_range` coalescing shrinks the exhaustion surface (abut on both axes + same perms ⇒ merge in place, mergeable commits skip the capacity preflight); the refuse-on-full stays but is now contract-explicit as transient with the two-consumer set named (the `SYS_GMEM_UNMAP` door retries; the frame-death consult retains fail-closed and the orphan sweep drains once a slot frees) — the retain semantic is unchanged, never a free under a live PTE |
| N1/N3/N4/N5 comment/doc nits; N7 `bzimage` version-accessor asymmetry; N10 serial interleave | 30-rev | **Absorbed at 31.9** — one-line hygiene edits inside the sweep's file scope (N10 recorded, no code change); N9 is architect-owned (AD-3 amendment queue) — recorded only |
| N8 r30_4 value-level pin gap | 30-rev | **Discharged by 31.5** — the codec harness asserts per-op values + min-payloads against the consts |
| Guest console as registry `console` stream | roadmap P31 carries | **Not done here** — `hvc0` mirrors to the host log; a registry console service is a lifecycle question → Phase 35 |
| `SharedFrame` deferral; in-process device models | R0.1B.4 / R0_8 §7.2–7.3 | **Stands** — models run in-process inside `vmm_smoke`; the separate-model-domain split is Phase-39 hardening |
| Forced-exit doorbell (`SYS_VCPU_KICK`), MSI/MSI-X authored IRQs, trigger/polarity, async VMM channel | R0_8 §7.1/§11 | **Phase 36** — RX injection latency is bounded by the host tick and recorded as an honesty row at 31.9 |
| PQ-00 packed queues | R0_8 §7.2 | **Gated off** (P31-R4) — no plan to enable |
| Roadmap R-31-1 "BARs are VMM-backed GMEM frames" | roadmap | **Refined by P31-R2/R3** — cfg structures I/O-decoded, notify unmapped, MSI-X table RAM-backed |
| `SYS_VIRTIO_*` OwningRoot check; DQ-27-8 framebuffer console; REGISTRY wedge workaround; `SYS_VSPACE_DESTROY`/`spawn_unwind` residual (DQ-28-4) | prior DQs | **Left open** — unchanged |
| In-kernel Linux-smoke device models | P7 legacy / AD3 §3 | **Frozen** — removal is Phase 39 |
| I.3B multi-AP KVM HOLD; 25.12 real-hardware run; 24.7 formal external review | RING0_ROADMAP / user-owned | **Unchanged** — I.3B is the same missing K substrate |
| R-30-1..R-30-5 design rulings (x2APIC-only, TSC-deadline, port-I/O models, 32-bit entry, two threads) | roadmap P30 draft | **Carry forward** to the K-capable boot phase's planning — unchanged from PLAN-PHASE30's disposition |
| F-22-12 gs-relative residual; F-22-1 register-only replies; G-19-1 reclaim thread; G-19-2b NPT shootdown | P22/P19 | **Left open** — roadmap Phases 39/35/37–41 as before |

## Design questions (provisional — evidence may revise)

- **DQ-31-1 The I/O-intercept capacity bound vs the I/O-BAR ruling.** `SYS_VM_SET_IO_INTERCEPT` (row 58) records one `(port,flags)` entry per call with access size ∈ {1,2,4} bytes, capped at `MAX_IO_INTERCEPTS=16` — **≤64 bytes of guest I/O coverage**. P31-R2 needs: CF8 (4 B) + CFC (4 B) + per-device common-cfg (56 B) + ISR + device cfg — ≈ 150 B across two devices. Options: (a) **bump `MAX_IO_INTERCEPTS` to 64** — recommended; an internal `heapless::Vec` bound on a per-Vm object (+144 B per Vm), not wire/ABI text — but it IS a behaviour edge on an allocated row (a 17th intercept call is refused today), so the architect rules whether it lands as a dispositioned internal-bound change or needs A-31-1 text; (b) defer the second device's K leg (both guest legs are parked anyway — the bound only bites at K-run time; all H work proceeds); (c) transitional legacy transport — still ~18–22 entries, over the bound. Recommend **(a)**, with (b) as the in-flight fallback so no step waits on it.
- **DQ-31-2 Model crate location.** (a) `vmm_smoke/src/virtio/` + `vmm_smoke/src/vb1/` — recommended; DQ-30-3(a) ratified `vmm_smoke` as the vehicle crate, the `boot/` module tree is the mount precedent, and an empty/near-empty `vmm/` crate is dead code parked; (b) a new `vmm/` crate + sixth `DRIVER_DOMAINS` spec — real spec-table/slot-audit cost, zero new evidence this phase.
- **DQ-31-3 A-30-1 row 72 this phase?** Recommend **park** with a named trigger (the first K-capable phase opens): row 71's dispatch proves the mechanics class, the sreg encoding needs 4-field segment records (not scalars), and BOOT-SPEC §5 already pins the needed set — deferring costs nothing the trigger can't reopen, spending it now designs a door its consumer can't yet validate. Alternative: adopt now for K-day-1 completeness — same doctrine as 30.1/30.2.
- **DQ-31-4 N6+F-30-06-1: corrective now or carried?** Recommend **corrective lane now** (31.8): both are the same bounded-resource class the K boot aggravates first (128 MiB ⇒ ~32 Ki live caps, dozens of intervals), the fixes are host-pinnable (`ModelOnly` + teardown simulation), and Phase 32's passthrough lands within the same window — cheaper on H than at K-time. Alternative: carry with the named trigger "any step needing >16 live intervals or >256 exit-time candidates" (= the first K-capable phase).
- **DQ-31-5 MSI-X table observation lag** (roadmap DQ-31-2, carried verbatim): with the table RAM-backed, a vector rewrite is observed at the next doorbell/config write; Linux programs vectors before enabling queues so the lag is theoretical for the boot path; Phase 36 may revisit (write-protected page + `Npf` on the table would need a decoder — rejected; a periodic re-read stays available).
- **DQ-31-6 vsock host CID ownership** (roadmap DQ-31-3, carried): one `vmm` this phase; multi-LDD needs per-VMM CID allocation — the model should read its CID from the spawn spec, defaulting to 2.
- **DQ-31-7 BLK amendment site.** Recommend additive consts + doc text inside `shared/src/d3_contract.rs` (a `v1.1` addendum block — compatible with the additive-only ruling; the file is the wire's source of truth) over a separate `*-AMENDMENT` doc (a second text the consts can drift from).
- **DQ-31-8 `vbridge` daemon source + payload recipe timing.** Recommend **carry to the first K-capable phase**: the daemon's whole function needs vsock + a running guest — authored now it is compiled-but-never-executed code, the DQ-30-3 dead-code shape; `BOOT-SPEC` §3 already records the staging shape. Alternative: author `tools/linux-guest/vbridge/` + `mkinitramfs.sh` now as host-compiled (`x86_64-unknown-linux-musl`) untested code.

## Out of scope

Any real `vmrun` evidence, Linux boot, `hvc0`/`vsock` guest traffic, exit
dispatch through `SYS_VCPU_RUN` (all K — recorded pending in `r31-k`,
never claimed); the `vbridge` daemon binary + `tools/linux-guest/` recipe
(K phase — DQ-31-8); a `vmm/` crate (DQ-31-2); new ABI rows (A-31-0 —
the DQ-31-1 capacity disposition is the sole kernel-surface question);
virtio-blk/net devices emulated to the guest (the guest gets real
hardware by passthrough in Phase 32); multiport console; SEQPACKET/
dgram vsock; packed queues; INTx/IOAPIC; separate device-model domains
(Phase 39); `SYS_VCPU_KICK` (Phase 36); `vmm`-owned PCI/MMIO authoring
inside the kernel (AD3 §3); `cargo fmt --all`; `docs/ring0/` normative
text (status tails excepted); BLK-CONF v1/v2 row edits (additive-only —
v3 rows append after ratification); ledger rows in PLAN-PHASE30 (closed).

## Ledger

| Step | Description | Status | Commit |
|---|---|---|---|
| 31-plan | **Plan draft — the K-gated reconciliation of the roadmap's paravirtual-transport phase.** Read order executed: PLAN-PHASE30 (sign-off DQs + carries + 30-rev row), REVIEW-INTERNAL-PHASE30 (SOUND, N6 carry), the roadmap branch's `PLAN-PHASE31.md` (adopted destination, superseded entry rule/wire sketch), AD-3, VBRIDGE-CONTRACT (ratified wire — cited not re-speced), `vmm_smoke` + BOOT-SPEC, HYPERVISOR_STATE SVM rows + `r30-k/NOTES.md`, `conformance/blk` v2 + `d3_contract.rs`, R0_8 §7.1–7.3 + R0_E1 (A-31-0 verified: exits carry fully-decoded Io + GPA-only Npf; rows 71/73 allocated, 72 named-reserved). Merged-tree findings the roadmap's assumptions miss: (i) no `/init` on K — the boot milestone re-sequences (DQ-30-8); (ii) no `vmm/` crate — DQ-30-3(a) makes `vmm_smoke` the vehicle; (iii) `MAX_IO_INTERCEPTS=16`×≤4 B cannot cover CF8/CFC + two virtio I/O BARs — DQ-31-1; (iv) VB1 is ratified-frozen, not a sketch; (v) `provider_svc` is unrelated S6 evidence — F-30-05-1's site is `crates/virtio-blk-driver` (used_idx advances only on success). Nine steps + review row; rulings P31-R1..R10 PROPOSED; DQs DQ-31-1..8 flagged. No implementation rows. | done (doc) | `phase31 plan: draft` |
| 31.6 | **A-31-BLK drafted — the additive `v1.1` block in `shared/src/d3_contract.rs` (DQ-31-7's ratified site), PROPOSED for architect ratification at merge (the 30.4 pattern); every v1 row byte-identical.** `D3_OP_CLOSE=0x39` appended to the closed provider band (0x30..=0x39 contiguous, vfs band untouched): `[op]` → `D3_OP_ACK`, lapses the armed pull, clears `session_tid`, idempotent on a dead epoch (still ACK — the re-HELLO resend rationale), foreign-tid close → `busy` ERR; fresh HELLO (any sender) opens the next epoch. Pull-cursor lifetime made normative: arms on `D3_OP_CHUNK` after `LOAD_RANGE`, lapses at the earliest of pull-end `DONE`, ANY non-`NEXT` op (abandoned stream — the arriving op dispatches on its own merits, never answered with residual words), any `D3_OP_ERR`, `D3_OP_CLOSE`, or epoch end; a lapsed cursor serves `DONE` forever, never stale bytes. Device faults named **per-op, never session-poisoning** — the provider MUST answer every subsequent op promptly (served or typed `device-io`, never silence); to hold that it MUST consume every device-published used entry on success AND on `PollTimeout`/`BadUsedGeometry`/`BlockStatus` and restore the descriptor chain on every exit — the F-30-05-1 wedge/sticky modes are the defect 31.7 removes. Pins `r31_6` (+6): flat-decl + compile-time value stability, doc↔consts bijection total over the extended set (no phantom ops, every const doc'd), ERR shape unchanged (`D3_OP_ERR` sole `*ERR*`, closed 10-name `D3_OP_*` space), PROPOSED-status + findings-named text pins, v1 module-doc byte-stable. BLK-CONF v3 scoped in `conformance/blk/README` (rows 22..28 draft: close-teardown/idempotent/lapses-armed-pull/clears-binding/foreign-busy/non-next-lapses/err-lapses; loopback gains CLOSE + lapse discipline; `device-err-recovery` re-pins under 31.7; F-30-05-5 wider `image_byte` alphabet rides the loopback extension) — nothing runs this step; the rows ride 31.7's TCG evidence after ratification. Host 1818/0/19 (+6); kernel check + milestone triple green. Sidecar `r31-6-blkamend`. | doc + H | `phase31 31.6:` |
| 31.8 | **Bounded-resource teardown corrective — N6 + F-30-06-1 landed + DQ-31-1(a).** (i) `map_range` coalesces a commit that abuts a live interval on BOTH the gpa and hpa axes under the same perms — extend-tail, prepend, and bridge-merge (the bridge frees the absorbed slot); the merge commits only after the backend walk and skips the tracker-capacity preflight, so a mergeable commit lands on a *full* 16-slot tracker — the N6 exhaustion surface is now genuinely-disjoint extents, not call count. (ii) `unmap_4k` interior-on-full unchanged in code, made contract-explicit: refuse-before-backend is *transient*; the consumer set is named (`SYS_GMEM_UNMAP` retries; `unmap_frame_translations` on the frame-death path retains the dying frame fail-closed — never a free under a live PTE — and `orphan_sweep` re-drives it once a slot frees). Residual: a tracker saturated until GuestMemory death holds the frame; GuestMemory teardown retires the tracker → the sweep drains at once. (iii) F-30-06-1 landed as **sizing** — `destroy_cspace` Phase-2 moves to the shared static `DESTROY_CANDIDATES` (`MAX_DESTROY_CANDIDATES=16384` > 13680 registry population; dedup bounds fills at live objects + stale-gen duplicates), fail-closed `cspace object overflow` on true overflow; `ReclaimScope`/`park_preflight`/`dma_domain_teardown_preflight` take slices so the 256-entry revoke trigger shares the pass. No contract note needed. (iv) `MAX_IO_INTERCEPTS` 16→64. Host pins: 10 new in `r31_8.rs` (extend/prepend/bridge merge, both-axes negative pin, merge-on-full-tracker, refuse-then-drain, frame-death retain-then-drain, destroy past 256 candidates, intercept bound, source-shape mutation pin); r30_2 reshaped twice (hpa-disjoint adjacency pin; gpa-gapped singles on the full-tracker pin). Gates: both cargo checks clean; host suite **1822/0/19** (baseline 1812 + 10). T: `run-r30-6-tcg.sh` re-run PASS — observable stream byte-identical to baseline modulo one serial interleave artifact (`mapped=974 intervals=2`, §9 markers unchanged). | done (code + pins + T) | `phase31 31.8:` |
| 31.5 | **VB1 codec harness — `vmm`-side session machine + mirrored connector double over the frozen R0.12 contract.** `vmm_smoke/src/vb1/` (codec/pipe/session/connector) mounts `shared/src/vbridge_contract.rs` verbatim via `#[path]`; `vmm_smoke` stays dep-free of veridian-shared. Accepter: CLOSED→HELLO→OPEN→CLOSING→CLOSED, §7-order validation (membership→direction→state→tags→fields), §5.2 tag windows at `VB_MAX_INFLIGHT`, epoch owned by `Accepter` (HELLO_ACK carries base+1; dead-epoch ids unknown; abandoned in-flights surface `VB_ERR_FAULT`). Connector double re-dials off CLOSED with `last_epoch` surviving (non-advancing epoch → BAD_STATE); deferred-FUNC_REQ mode makes the inbound window reachable. Byte pipe delivers a dying endpoint's last emit before teardown (BYE_ACK reaches the initiator). Host pins r31_5: **+26** — N8 discharged (per-op codes + min-payload literals vs consts and the doc §5 rows read back; no text↔consts divergence), legality matrix, tag rules, ERR 1..=11 reachable bijection, round-trip, epoch/stale-id death, fuzz. Fuzz: decode 1,000,000 iters @ `0x13579BDF2468ACE0`; session 1,000,000 iters @ `0xF00DCAFE12345678` (splitmix64) — no panic, every outcome typed. Host suite 1841/0/19 (base 1812). Gates green both targets. Caught in-lane: send_req hardcoded class CTL (FUNC_REQ misclassified → fixed to VB_CLASS_FUNC); pump killed wire before final emit (now drains to quiescence). | done (H) | `phase31 31.5: VB1 codec harness` |
| 31.1 | **virtio-pci transport + split-virtqueue engine — the phase spine (P31-R2..R5).** `vmm_smoke/src/virtio/{guestmem,queue,pci}.rs`, dormant-compiled via `mod virtio;` (`boot/` precedent), host-mounted as `vmm_virtio` (`vmm_boot` `#[path]` precedent). `GuestMem`: `forbid(unsafe_code)` `&mut [u8]` view, `checked_add` bounds, typed `MemError`, `LeScalar` u8..u64 accessors — the only guest-RAM path. `queue.rs`: `QueueLayout::compute` (pow2 ≤32768, 16/2/4 B alignment, pairwise non-overlap, in-RAM), ring accessors, `walk_chain` full P31-R4 set into caller scratch, INDIRECT one-level (nested refused), `pop_avail`/`complete`, `vring_need_event` EVENT_IDX + NO_INTERRUPT suppression. `pci.rs`: `VirtioPciDevice<NQ>` — 256 B cfg image, MSI-X cap + 4 `virtio_pci_cap`s (common/ISR/devcfg in I/O BAR0; notify 20 B cap mult=0x1000 on never-mapped 64-bit BAR1; MSI-X table/PBA on RAM-backed BAR3), BAR probe/base incl. 64-bit hi-dword, byte-exact `io_read`/`io_write` with field-touched commit, §3.1.1 negotiation (FEATURES_OK spec-rejected on unknown bits/missing VERSION_1 — no NEEDS_RESET; ordering/clear/locked violations → NEEDS_RESET), `notify_decode` page-per-queue, `service_doorbell`, lazy `msix_decide` (masked → PBA). All violations named + `NEEDS_RESET`; never panic/drop. 25 `r31_1` pins: GuestMem bounds, layout validation set, chain walk well-formed/boundary/cycle/hostile/indirect, pop+complete, EVENT_IDX truth table incl. wrap, cap-chain layout, BAR probe/decode, I/O gating, negotiation legal+rejection+ordering+reset, queue-enable rules, notify decode, doorbell end-to-end, MSI-X paths, ISR clear-on-read, devcfg reads. Suite **1837/0/19** + 19 doctests (base 1812 — +25, none removed); both cargo check gates EXIT:0. H-class only — no guest instruction ran, runtime legs K-parked. | done (host) | `phase31 31.1:` |
| 31.2 | **P31-R8 hostile-input gate — landed early as the step every later device model extends in-step.** `kernel/tests/r01a-host/src/r31_2.rs` + mod decl only; drives the real 31.1 machines at the guest-owned surfaces (I/O-BAR writes, notify-GPA doorbell, every queue-state byte in a 2 MiB `GuestMem`). Two failure classes pinned distinctly: **routed-and-illegal** = named `VirtioPciError`/`VirtqError` + `NEEDS_RESET` with status-0 reset the sole recovery; **unroutable/VMM-layer** (IoDecodeDisabled, MemDecodeDisabled, IoPortOutOfRange, NotifyGpaOutOfRange, MsixMem, CfgOffsetOutOfRange, BadAccessSize) = named error, device clean — fatality is the dispatcher's call. 14 test fns, ~65 pinned cases covering the full case list: buffer bounds incl. `addr+len` u64-wrap, next≥qsize, self/two-entry/full-table cycles (ChainTooLong beats ChainCycle at the qsize bound), avail.idx jumps + rewind + ring-entry bounds, indirect not-negotiated/NEXT-set/len-0/len%16/misaligned/off-RAM/>65536-entry/nested + per-entry violations (`TableKind::Indirect` variants), used-ring-at-unmapped-GPA + all layout misalignment/overlap/wrap at `queue_enable`, regs-while-enabled (changed-value vs identical-no-op, ordered partial commit, COMMON_LEN-straddle drop), §3.1.1 ordering double-acks, FeaturesRejected no-NR + retry, beyond-window stickiness, FeaturesLocked, NEEDS_RESET/FAILED gating + reset recovery, never-configured/post-NR doorbells, MSI-X Unmapped/Disabled/Masked-at-injection/MsixMem/BAR-unassigned corner, engine residuals (HeadIndex direct-call, mismatched GuestMem), closed-enum Display taxonomy + redaction pin, happy-path/boundary anchors (max-size 32768 queue, zero-len desc, post-reset re-serve). `r31_2::host` builders = the 31.3/31.4 reuse surface. **No defect in 31.1's modules**; observed-behaviour pins recorded for 31-rev: (i) doorbell not status-gated (post-NR still services live queues — dispatcher owns policy); (ii) combined FOK|DOK write latches `features_ok_accepted` before the DOK ordering check (partial commit; NR anyway); (iii) MSI-X BAR3 unassigned → table at GPA 0 → `Inject{0,0}`; (iv) `driver_features_beyond` sticky until reset. pending-model honestly labelled: 31.3 console cfg/packet shapes, 31.4 vsock buf_alloc=0/len>buffer/RST-SHUTDOWN/SEQPACKET; `TotalBytesOverflow`/`NotReady` unconstructible on host. Suite **1896/0/19** + 19 doctests (+14, none removed); both cargo checks EXIT:0. Sidecar `r31-2-hostile`. | done (host) | `phase31 31.2:` |
| 31.3 | **virtio-console device model (spec §5.3) — `vmm_smoke/src/virtio/console.rs` + `virtio/mod.rs` decl.** One port, no multiport: `VirtioConsole` wraps `VirtioPciDevice<2>` (PCI id `0x1043`, class `0x07_80_00`) — q0 receiveq fills guest-posted writable buffers from a fixed 4096-byte staging FIFO (`RxPendingFull` typed, never a silent drop; status-0 reset drains it with the session), q1 transmitq drains to `ConsoleSink` — the trait the K leg binds to the `[VMM][hvc0]` host-log door, a closure never a print. Port-protocol direction rules gate the engine's validation output: RX chains all-writable / TX all-readable, indirect outer shells skipped (their flags describe the table), the gate precedes every byte move; routed violations are named `ConsoleError` + `NEEDS_RESET`, unroutable accesses stay transport-clean — the r31_2 two-class split preserved. Device features = `SIZE` only (MULTIPORT/EMERG_WRITE never offered; a driver asking gets spec-rejection, no NEEDS_RESET); the §5.3.4 cfg image `{cols,rows,max_nr_ports=1,emerg_wr=0}` sits at `DEVCFG_OFF`. Pins `r31_3` (+10 fns, ~70 cases) on `r31_2::host`: §5.3.4 cfg bounds incl. past-end zero reads + write no-op, RX chunk boundaries / partial-tail fill / input spanning chains / empty-staging no-pop, TX multi-desc+indirect drains in wire order (>TX_CHUNK intact, zero-len descs, opaque bytes verbatim), feature-set pins (exact offer mask; MULTIPORT and EMERG_WRITE each rejected clean + mask-repair retry), doorbell routing (qid≥2 and in-page offset unroutable-clean; unconfigured-queue doorbell + NR), TX-WRITE / RX-non-writable direction violations incl. mid-chain (sentinels prove zero bytes written pre-gate), hostile buffer GPAs on both queues, FIFO overflow keeps the staged count, EVENT_IDX suppression through the model (Inject vs irq:None + ISR read-clear), NEEDS_RESET gating + reset path re-serving both queues. **No defect** in the 31.1 transport or the model; observed note for 31-rev: RX doorbell with staged input but no posted buffers returns chain=None while input stays staged (consume-on-post semantics, VMM loops). `kernel/logs/r31-k/NOTES.md` created — the 31-K1 console leg (`console=hvc0`, `/init` arrival via hvc0) recorded verbatim, K-pending self-labeled not evidence. Suite **1906/0/19** + 19 doctests (baseline 1896 + 10, none removed); both cargo checks EXIT:0. Sidecar `r31-3-console`. | done (host) | `phase31 31.3:` |

| 31.4 | **virtio-vsock device model — connect-from-guest stream leg over the 31.1 engine (P31-R2 shape, P31-R8 gate extended to the vsock surface).** `vmm_smoke/src/virtio/vsock.rs` (new; `pub mod vsock` in `virtio/mod.rs` — dormant-compiled, host-mounted as `vmm_virtio::vsock`): `VsockDevice` wraps `VirtioPciDevice<3>` — PCI id 0x1053, QEMU-`OTHERS` class, devcfg = `le64 guest_cid = 3`, RX/TX/event queues; `VsockHdr` 44 B LE decode/encode; fixed validation order (ShortPacket→LenMismatch→PacketTooLarge→BadDstCid→BadSrcCid→BadPort→BadType→BadOp→BadFlags→LenOnCtrl) — every violation the named `VsockError` + `NEEDS_RESET`, status-0 reset the sole recovery, the reset arms `VIRTIO_VSOCK_EVENT_TRANSPORT_RESET` into the next posted event buffer. `VsockConn` bounded state machine (connect-from-guest only): REQUEST→endpoint verdict (RESPONSE on accept / RST on refuse / RST on table-full / `DupRequest`+NR on a live tuple) → `Established`→`Closing`→freed; peer `RST`/`SHUTDOWN` absorbed-or-answered per the dead-tuple rule; `buf_alloc`/`fwd_cnt` credit accounting both directions (inbound over-window → `CreditExceeded`+NR; outbound head-of-line stall on `buf_alloc=0` → `CREDIT_UPDATE` resume; `recv` arms `CREDIT_UPDATE` emit); parked RX/event buffer rings with the descriptor-direction rule (`TxDescWritable`/`RxDescNotWritable`) and under-buffer violations (`RxBufTooSmall`/`EventBufTooSmall`) instead of truncation. `VsockEndpoint` trait (on_connect verdict + on_conn events) is the in-process surface the VB1 connector binds at K — not wired this phase (tasked). Host pins `r31_4`: **+19** — identity/cfg bytes + contract consts, features-never-offered (SEQPACKET/NO_IMPLIED/STREAM bit → `FeaturesRejected`, no NR), buffer parking + overflow-empty-complete + doorbell gating, accept/refuse/table-full/dup-request, inbound RW + credit-update emit, outbound stall+chop across the window, credit violation, the full teardown race matrix, full close, endpoint RST abort, the malformed-header battery, bogus CID/port, descriptor direction, packet-vs-buffer bounds, event-queue reset semantics incl. post-reset re-init, MSI-X `{addr,data}` through `VsockOutcome.injects`, closed-enum Display redaction taxonomy. Suite **1915/0/19** + 19 doctests (baseline 1896 — +19, none removed); both cargo checks EXIT:0. Caught in-lane: header gather read the whole chain (split into the 44 B leg); full-shut conn dropped before its SHUTDOWN queued (conn now frees in `sync_conns` post-emit). K legs recorded verbatim in `kernel/logs/r31-k/NOTES.md` (K-VS1 connect, K-VS2 VB1 HELLO/PING-PONG, K-VS3 transport reset; guest programs ride the DQ-31-8-carried linux-guest recipe). Sidecar `r31-4-vsock`. | done (H; K parked) | `phase31 31.4:` |

## Sign-off

| Role | Sign-off |
|---|---|
| PLANNING lane (this draft) | `phase31: PLAN-PHASE31 draft` |
| ARCHITECT (rulings + DQ dispositions) | **RATIFIED** — P31-R1..R10 signed. DQ dispositions: DQ-31-1 → **(a)** bump `MAX_IO_INTERCEPTS` 16→64 — dispositioned internal-capacity change on row 58 (the row's contract is "record one (port,flags) entry, refuse when full"; the bound is implementation, not ABI text — no A-31-1 row text needed, the disposition is recorded here); (b) stands as the in-flight fallback if the bump turns out structural. DQ-31-2 → **(a)** `vmm_smoke/src/{virtio,vb1}/` — DQ-30-3(a) vehicle-crate doctrine carries. DQ-31-3 → **park** A-30-1 row 72 (`SYS_VCPU_SREGS`) until the first K-capable phase; `VCPU_REG_END=19` stays reserved, the space stays closed-extensible; trigger = first K-capable phase opens. DQ-31-4 → **corrective lane now** (31.8) — both findings are the bounded-resource class the 128 MiB K boot hits first and both fixes are host-pinnable; for F-30-06-1 prefer bounded-table sizing with a fail-closed note — drain-into-revoke only if sizing proves structural. DQ-31-5 → **recorded residual**, no action (theoretical for the boot path). DQ-31-6 → **adopt** — vsock model reads host CID from spawn spec, default 2. DQ-31-7 → **adopt** — the amendment lives as an additive `v1.1` block inside `shared/src/d3_contract.rs` (consts + doc text co-located; no second doc to drift). DQ-31-8 → **carry** `vbridge` daemon + `tools/linux-guest/` recipe to the first K-capable phase — authored-but-unexecutable is the DQ-30-3 dead-code shape. Amendments: **A-31-0 verified** — no new ABI row this phase; **A-31-BLK** is drafted at 31.6 and its text is ratified at that step's merge (the 30.4 VBRIDGE pattern); A-30-1 row 72 named-not-consumed. |
| RE-REVIEWER | — |
