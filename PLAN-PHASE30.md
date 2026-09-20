# PLAN-PHASE30 — the pre-K contract+mechanism phase: every Ring-3-VMM prerequisite that is host/TCG-provable lands now; every guest-instruction leg stays K-parked (adopted roadmap, reconciled to the merged tree)

**Base:** `hoplite/parion-f1e092d0` @ `478203d` (post-merge of the full
Phase-29 wave — the LDD charter ratified, BLK-CONF v1 green on H+T, the
`vmm_smoke` NRIPS refusal leg proven on TCG, the K legs parked at
`kernel/logs/r29-k/` — and the 29-rev REVISE verdict: the 29.7
corrective lane (F-29-01 `EFER.SVME`, F-29-02 wire-assertion tightening,
F-29-03 idx-3 budget) may still be in flight at entry; Phase-30 lanes
rebase onto its merge and never duplicate its scope — P30-R1).
**Track:** R0.8 Track-E / Track-B (hypervisor, Ring-3 only) — the third
phase of `PLAN-ROADMAP-PHASES-28-42.md` on this tree. The roadmap's own
Phase-30 deliverable (Linux→`/init` under a Ring-3 VMM) is unmeetable
without the AMD nested-KVM box — DQ-29-1 answered: QEMU TCG advertises
`svm`+`npt` but not `nrip-save`, and the K substrate is user-owned and
still provisioning. This phase is shaped so the box's first session is
*execution*, not design.

**Why now:** the roadmap sequence puts the `/init` milestone next, but
every runtime leg of it is class K — claiming a boot milestone this
phase would violate the evidence-honesty rule (a phase never claims a
class above what it produced). What *is* reachable on this box is the
full pre-K dependency chain, and leaving it unbuilt spends the box's
first session on code that could have been pinned months earlier: the
A-29-1 register door (without it the first K run observes exits it
cannot answer — the blob never advances past the first intercepting
instruction), the A-30-2 bulk guest-RAM door (the planning lane's read
found the real blocker: the §2.3 `mappings` tracker caps at
`MAX_GMEM_MAPPINGS=16` — 128 MiB of guest RAM is a tracker ruling, not
a loop), the `vbridge` wire contract (DQ-LDD-1 is already dispositioned
*frozen at R0.12* — drafting it now buys soak time before the freeze),
the guest-boot protocol artifacts (the Alpine `bzImage` is checked in —
the loader is host-testable against the real header today), and
BLK-CONF's hardening pass *before* it becomes the gate an LDD provider
must pass unchanged (R-LDD-7 step 1 ordering: the suite precedes the
second provider).

**What Phase 30 produces:**
1. `SYS_VCPU_REGS` implemented behind architect ratification of A-29-1
   (row 71 — the roadmap's cross-phase allocation): the register
   read/write/NRIP/RIP-advance door over `SvmExitFrame` + VMCB state the
   kernel already holds, its ABI mechanics TCG-evidenced on a
   created-but-refused vcpu (the VMCB is kernel memory — the door needs
   no `vmrun`), the `libveridian` wrapper, host pins on the closed
   reg-id space. Values-reaching-real-guest-state is K-parked.
2. `SYS_GMEM_MAP_RANGE` (row 73, A-30-2) or its recorded fallback: a
   bulk-map door walking a caller-owned second-level CNode of 4 KiB
   Frame caps over `Npt::map_range_4k` (exists — `svm.rs:596`), gated on
   the mappings-tracker ruling (DQ-30-5); the TCG leg maps the largest
   contiguous range the domain's bootstrap untyped covers.
3. The guest-boot artifacts as host-pinned builders + spec: a `bzImage`
   setup-header parser validated byte-for-byte against the checked-in
   Alpine `linux-virt` 6.6.14 payload (verified this lane: protocol
   `0x20f`, `code32_start=0x100000`, `xloadflags=0x3b`,
   `setup_sects=29`), the zero-page/e820/GDT/ACPI-as-data builders, the
   initrd staging spec, and the LDD domain-spec shape record.
4. `VBRIDGE-CONTRACT` — the versioned, frozen-at-R0.12 guest↔`vmm`
   wire drafted for architect ratification per DQ-LDD-1, backed by a
   `shared/` additive consts file + round-trip pins.
5. BLK-CONF v2 — strictly additive hardening over the pinned v1 tables:
   content-pinned loads (expected bytes derivable from
   `tools/build_d1_disk.py`), reconnect/epoch, adversarial client legs,
   the torn-STORE visibility question pinned to contract text.
6. `kernel/logs/r30-k/NOTES.md` — the first-K-session record extended
   (K-1..K-4 verbatim carry-over plus the A-29-1 full-traversal variant
   and the map-range live-map sanity leg), the Vm-family door sweep on
   TCG including the `SYS_VM_INJECT_INTERRUPT` callable leg (the F-22-9
   "not on this leg" gap), the carries sweep, and the
   RING0_ROADMAP/HYPERVISOR_STATE status tails.

Rulings are marked **RATIFIED** — architect signed at merge `a530397`+ratification commit.

**Milestone selection (the evaluation the task asked for):**
- **(a) the contract+mechanism milestone — CHOSEN.** Everything the
  Ring-3 VMM needs *before* a guest instruction exists is host- or
  TCG-provable now: two ABI doors (register access; bulk guest-RAM),
  the frozen-wire design, the boot builders pinned against the real
  payload, the oracle hardened ahead of its second consumer. Landing
  them converts the box's first session from implementation to
  evidence-collection — and does it without one guest instruction ever
  claiming to have run.
- **(b) the roadmap's Linux→`/init` milestone — not claimable this
  phase.** Every runtime leg is class K (DQ-29-1, carried). The phase
  does not hold open waiting on the box (DQ-29-5(a) precedent — user
  logistics never gate a phase), and does not smuggle K work into T
  claims: the boot milestone re-sequences to the first K-capable phase
  (DQ-30-8). What this phase *does* land is the code-complete substrate
  the boot needs — register door, bulk map, boot builders — each pinned
  at the class it can honestly reach.
- **(c) a `vmm/` component + domain-spawn milestone — deferred to a
  DQ.** The spawn path it would prove is already proven — `vmm_smoke`
  is a `DRIVER_DOMAINS` spec claiming `VM_HOSTING` (cptr 32) and
  spawning green under TCG. An empty `vmm/` crate this phase is dead
  code parked; the real crate arrives with the boot milestone it exists
  for. DQ-30-3.
- **(d) defect/residual sweep — not the milestone.** The 29-rev REVISE
  findings belong to the in-flight 29.7 corrective lane; this phase
  carries them, orders around them, and sweeps the rest at 30.6.

## Normative inputs (binding)

- `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` — **RATIFIED**:
  R-LDD-1 (no new native drivers), R-LDD-2 (INV-SYM literal — `vmm` is
  an ordinary driver domain), R-LDD-3 (stock Linux; `vbridge` the only
  guest-side code), R-LDD-4 (guest is hostile input — EN-03), R-LDD-5
  (INV-PT-1), R-LDD-7 (F-CONF before any second provider), R-LDD-9
  (evidence classes H/T/K/HW; parked legs recorded pending, never
  absent), §3 (the kernel gains no device model / boot protocol /
  decoder — every door is an amendment).
- `kernel/docs/ARCH-DECISION-2.md` — INV-SYM, CRIT-DECAY (a)–(d),
  INV-POSIX, F-16 fail-closed.
- `docs/ring0/R0_8_DRIVER_DOMAINS.md` — §7.1 (VCPU_RUN blocks; `Npf`
  carries no instruction length — "intentional"), §7.3 (guest-RAM TCB),
  §10 (evidence classes), §11 (named deferrals).
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — rows 50–59 (Vm family;
  row 52's `RDX/R8/R9` exit encoding), row 70, the Provisional 71–79
  block (never allocated without an A-20-1-class amendment); the
  roadmap's cross-phase allocation table proposes 71=`SYS_VCPU_REGS`
  (A-29-1), 72=`SYS_VCPU_SREGS` (A-30-1), 73=`SYS_GMEM_MAP_RANGE`
  (A-30-2), 74/75 (A-32-x), 76=`SYS_VCPU_KICK` (A-36-1), 77–79
  reserved.
- `docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md` — §2 object model,
  §9/§9.4/§9.5 teardown + currency records (successful entries only).
- `vmm_smoke/A-29-1-DRAFT.md` — the row-71 draft text this phase
  consumes: ops 0–3 (read/write/set-RIP/read-NRIP), closed reg-id
  space, scalars-in/scalars-out encoding recommended (note the
  divergence from the roadmap allocation-table sketch's user-ptr
  `VcpuRegs` — DQ-30-2).
- `kernel/src/vm.rs` — `svm_vcpu_run` gates (caps → `np` → `nrips` →
  `ncr3` → `cpu!=0` → hsave → `set_guest_boot_real_mode` at first entry
  → control fields), `svm_exitcode_to_vmexit` (total, closed),
  `GuestMemoryObject::map_4k`/`unmap_4k` and the `MAX_GMEM_MAPPINGS=16`
  §2.3 tracker (the A-30-2 blocker — DQ-30-5), `record_run_cpu`/
  `run_cpu_history` §9.5 surfaces.
- `kernel/src/arch/x86_64/svm.rs` — `VmcbPage` field accessors,
  `set_guest_boot_real_mode` (the F-29-01 site — 29.7 owns its fix;
  30.1's ordering depends on it, DQ-30-1), `Npt::map_range_4k`,
  `SvmInterceptBitmaps`, the frozen in-kernel smoke paths.
- `shared/src/slot_layout.rs` (`DOMAIN_SERVICE_*` 96..102,
  `CHILD_CSPACE_*`, `DOMAIN_DMA_EVIDENCE_SLOT`=69 — additive-only),
  `shared/src/d3_contract.rs` (frozen wire), `shared/src/ddenv.rs`
  (zero-entry authoring, INV-DD-11).
- `init/src/loader.rs` — `DRIVER_DOMAINS` (5 specs; `vmm_smoke` claims
  `VM_HOSTING` ns=2/id=0 → cptr 32, `stage_slot` 420 window),
  `spawn_driver_domain`, `spawn_agent` + `AGENT_MAX_IDX=3` guard
  (29.5), `spawn_unwind`.
- `conformance/blk/` + `conformance/blk-tcg-client/` +
  `tools/run-blk-conf-tcg.sh` + `expected/{loopback-host,native-tcg}.txt`
  — the v1 oracle 30.5 extends additively.
- `kernel/logs/r29-k/NOTES.md` — the parked K legs (K-1..K-4) and the
  AMD preflight; `kernel/logs/r29-dq/` — the verbatim QMP transcript;
  `kernel/logs/r29-4/` — the TCG refusal chain.
- `REVIEW-INTERNAL-PHASE29-2026-09-20.md` — the REVISE findings this
  phase orders around (F-29-01..07) without duplicating 29.7's scope.
- `tools/run-r29-4-tcg.sh` — the refusal-leg runner the 30.x TCG legs
  re-base on; `tools/run-qemu-linux-kvm.sh` — the K-leg profile
  pattern.
- `PLAN-ROADMAP-PHASES-28-42.md` + the roadmap branch's
  `PLAN-PHASE30.md`/`PLAN-PHASE32.md` drafts — port sources; the
  draft's K-front-loaded entry ruling (its P30-R1: "A-29-1 ratified
  and K-evidenced") is unmeetable pre-box and is superseded by this
  plan's entry rule.
- `kernel/payloads/linux/{bzImage,initramfs.cpio}` — the checked-in
  Alpine `linux-virt` 6.6.14 payload 30.3 pins against (verified this
  lane; the roadmap's Buildroot wording is wrong — carry, 30.6).

## Rulings

| ID | Ruling (PROPOSED — architect ratifies) |
|---|---|
| P30-R1 | Enter only on the Phase-29 closure base `478203d` or later; when the 29.7 corrective lane merges (F-29-01 `EFER.SVME` cold-boot fix, F-29-02 BLK-CONF wire-assertion tightening, F-29-03 idx-3 in-band budget), Phase-30 lanes rebase onto it — its scope is never duplicated inside a 30.x step. P27-R1..R3/P28-R3/P29-R1 carry verbatim: contracts normative; `d3_contract.rs`/`slot_layout.rs`/`ddenv.rs` additive-only; no hardware claims; TCG proves the emulated path only; `docs/ring0/` normative text is not edited (status-tail appends in 30.6 are bookkeeping, not contract text). |
| P30-R2 | One commit per step, sidecar per step (`kernel/logs/solo-integration/r30-*-*.cmd.txt`), ledger rows here only. No `cargo fmt --all`. No PR/merge — the lane branch is the deliverable. |
| P30-R3 | **Evidence classes are stated per step and never promoted.** No step in this phase executes a guest instruction: every `SYS_VCPU_RUN` runtime leg stays **K-pending (AMD box provisioning — user-owned)**, recorded verbatim in `r30-k/NOTES.md`, never absent. TCG door legs prove ABI mechanics only — a `SYS_VCPU_REGS` round-trip on TCG proves the door, never that the state reached hardware (that clause is K-parked). Phase-30 exit = H+T legs green + K legs recorded; the phase does not wait on the box (DQ-29-5(a) carried). |
| P30-R4 | **A-29-1 is amendment-gated.** The lane implements `SYS_VCPU_REGS` only after the architect allocates row 71 and ratifies the text; the planning lane proposes, never allocates. Encoding follows the merged-tree draft's recommendation (register-shaped: op 0/3 return `RDX`, op 1/2 take `R10`, no user pointer) unless the architect rules otherwise — DQ-30-2 names the divergence from the roadmap sketch. The door writes only state the kernel already holds (`SvmExitFrame` + VMCB fields); it creates no kernel state and no boot protocol (AD3 §3). |
| P30-R5 | **A-30-2 is amendment-gated, and the tracker ruling comes first.** `MAX_GMEM_MAPPINGS=16` (heapless, static) cannot track a 32 768-frame map — before any door lands the architect dispositions DQ-30-5 (interval-compact tracker / backend-managed elision / other); growing the tracker to a static 32 768-entry reservation is rejected outright (per-`GuestMemory` RAM cost). Preferred door shape if ratified: `SYS_GMEM_MAP_RANGE` walking a caller-owned second-level CNode of 4 KiB Frame caps over `Npt::map_range_4k`, perms checked once up front, partial failure unwinds the mapped prefix. Fallback (iii) — the per-frame call loop against the same CNode — is accepted evidence with an honesty row, slower but zero ABI cost. |
| P30-R6 | **The kernel gains no device model, no instruction decoder, no Linux boot protocol** (AD3 §3, carried verbatim) — every new door this phase is mechanism usable by any VMM domain. `vmm_smoke` remains the vehicle crate: no empty `vmm/` crate is created this phase (DQ-30-3). The in-kernel smoke paths stay frozen; `docs/ring0/` and the frozen `svm.rs` smoke paths are untouched. |
| P30-R7 | **BLK-CONF v2 is strictly additive over v1.** New cases may only add assertions; no v1 pinned row is weakened or re-speced. Repair of the wire-vacuous subset (F-29-02) belongs to 29.7 — v2 closes the *observability* gap with new cases (content-pinned load, reconnect, adversarial legs, torn-STORE visibility per contract text), never edits the v1 rows. |
| P30-R8 | **The `vbridge` wire is drafted as the frozen-at-R0.12 versioned contract** per DQ-LDD-1's recorded disposition — versioned from v1, ERR taxonomy + EN-03 hostility in both directions, epoch/reconnect semantics where the door rules apply. Presented PROPOSED for architect ratification (the AD3 pattern); no kernel consumer this phase. |
| P30-R9 | The phase's exit gate is **30-rev** — the internal adversarial + fidelity review row (24.7/…/29-rev precedent). Phase close requires the review signed *and* the H+T legs green; K legs pending never block close. |

## Amendments named by this plan (ratification required before the step that consumes them)

| ID | Consumed by | Content |
|---|---|---|
| **A-29-1 — `SYS_VCPU_REGS`** (row 71 per the roadmap allocation table) | 30.1 | The draft text at `vmm_smoke/A-29-1-DRAFT.md` stands: ops 0=read / 1=write / 2=set-RIP / 3=read-NRIP over a closed reg-id space (`SvmExitFrame` GPRs + `RIP`/`RFLAGS`/`NRIP`), scalars-in/scalars-out. Open sub-questions filed as DQ-30-1 (authoring model: first-entry auto-boot vs create-time defaults) and DQ-30-2 (encoding vs the roadmap sketch). |
| **A-30-2 — `SYS_GMEM_MAP_RANGE`** (row 73) | 30.2 | Bulk 4 KiB map walking a caller-owned second-level CNode; blocker is the §2.3 tracker cap, not the NPT (`map_range_4k` exists). DQ-30-5 disposition precedes implementation. Fallback: per-frame loop, no amendment, honesty row. |
| **A-30-1 — `SYS_VCPU_SREGS`** (row 72) | *named, not consumed* | The protected-mode-entry door (segments/GDTR/IDTR/CR0/CR3/CR4/EFER) belongs to the Linux-entry phase — it is only needed where a VMM programs pre-first-entry sregs. 30.1's reg-id enum is shaped closed-extensible so row 72 adds the sreg block without renumbering. Recorded so the allocation table stays whole; no step spends it. |

## Steps

| Step | Description | Doability | Depends on |
|---|---|---|---|
| 30.1 | **A-29-1 register door — `SYS_VCPU_REGS` (row 71).** Kernel: closed reg-id enum + op dispatch in `vm.rs` (the host-mountable surface — pins exercise the real decode), thin VMCB field accessors added in `svm.rs` (the dark corner is named: `svm.rs` is not host-mountable, so field-write correctness is TCG/K's class, host pins cover the dispatch+bounds layer only). Scalars-in/scalars-out per the draft; run-latch and destroyed-vcpu refusal shapes; §9.5 currency records untouched by door ops. `shared/src/syscall_abi.rs` additive consts + `libveridian` wrapper. `vmm_smoke` leg: after the refusal print, the created vcpu's door is exercised — write `RAX`→read-back equal, write `RIP`→read-back, invalid reg-id→`SYS_ERR_VM_INVALID`, op bounds — pinned marker chain on the 29.4-profile-shaped runner (`tools/run-r30-1-tcg.sh`, new file). The door's semantics *before* first entry follow the DQ-30-1 ruling. Evidence: host pins `r30_1` + TCG door-chain markers; "state reached real hardware" is K-parked into `r30-k`. | host + TCG | architect ratification of A-29-1; 29.7 merge sequencing (the door touches the `svm.rs` cold-boot area) |
| 30.2 | **A-30-2 bulk guest-RAM map — `SYS_GMEM_MAP_RANGE` (row 73) or the recorded fallback.** Prereq: the DQ-30-5 tracker ruling (P30-R5). Door walks a caller-owned second-level CNode of 4 KiB Frame caps → `Npt::map_range_4k`; perms validated once up front; failure unwinds the mapped prefix in map-reverse order. `vmm_smoke` mints the second-level CNode from its bootstrap untyped (cap model supports nested CNode cptrs — `cptr_has_remaining_bits` path exists) and maps the largest contiguous range the grant covers — the TCG leg's size is pinned at implementation (128 MiB is the roadmap target; the `-m 256` profile's real budget decides the TCG ceiling, the delta recorded as an honesty row). Fallback (iii): the per-frame call loop over the same CNode — same evidence class, slower. Host pins `r30_2` (window arithmetic, gpa overflow, overlap refusal, perms, partial-unwind ordering). | host + TCG | architect ratification of A-30-2 or fallback ruling; 30.1 sequenced first (shared `vm.rs`/`svm.rs` surface, review hygiene) |
| 30.3 | **Guest-boot artifacts — spec + host-pinned builders.** `vmm_smoke` grows a `boot` module set (crate placement per DQ-30-3/DQ-30-7) of pure `no_std` builders, host-mounted by `r30_3` pins: (i) `bzImage` setup-header parser — validated byte-for-byte against `kernel/payloads/linux/bzImage` (this lane re-verified the roadmap's claims on the merged tree: Alpine `linux-virt` 6.6.14, protocol `0x20f`, `code32_start=0x100000`, `xloadflags=0x3b`, `setup_sects=29`); (ii) zero-page builder for the 32-bit protected-mode entry — setup-header copy, `type_of_loader=0xFF`, `loadflags|=CAN_USE_HEAP|KEEP_SEGMENTS`, e820 = one RAM entry + reserved `[0xF0000,0x100000)` ACPI band, cmdline + `ramdisk_image/size` pointers, `RSI=zero-page GPA`, CR0.PE=1 — the no-BIOS fork the roadmap's P30-R4 correction picked; (iii) flat GDT image builder; (iv) ACPI-as-data emitters (RSDP/XSDT/FADT HW-reduced/MADT x2APIC-only/no-IOAPIC/DSDT-minimal) — pure byte builders with checksum+structure pins; (v) the initrd staging spec (`bzImage`+`initramfs.cpio` as initramfs/ESP members — the r29-k staging shape) and the LDD domain-spec shape record (the `vmm_smoke` `VM_HOSTING`-claim spec as template). Builders are evidence-pinned code, not parked text. | host | 30.1 (vehicle-crate placement per DQ-30-3) |
| 30.4 | **`vbridge` frozen wire contract (doc + pins).** `kernel/docs/VBRIDGE-CONTRACT.md` (name provisional) drafted for ratification per DQ-LDD-1 — the wire is a versioned contract frozen at R0.12, never a `vmm`-private protocol. Content: framing over a reliable-ordered-stream abstraction with the AF_VSOCK-over-virtio-vsock binding named (roadmap R-31-1/R-31-2 stand); op set v1 — HELLO/version-negotiate, function EXPORT/ATTACH, framed FUNC_REQ/FUNC_RESP with request-ids, ERR taxonomy, teardown/epoch close; EN-03 hostility both directions (typed errors, no silent success, no raw pointers — R-LDD-4). `shared/src/vbridge_contract.rs` additive consts + host round-trip pins (`r30_4`, the `d3_contract` pin pattern — every name cited resolves, encode/decode totality). | doc + host | — |
| 30.5 | **BLK-CONF v2 — additive hardening.** New cases only (P30-R7): (i) content-pinned load — expected bytes derived from `tools/build_d1_disk.py`'s image layout, closing the v1 hole where the wire leg verified framing but never payload content (F-29-02's *observability* half — assertion repair stays 29.7's); (ii) reconnect/session-epoch — close→re-HELLO→serve on the same door, foreign-tid on the fresh epoch; (iii) adversarial client legs — NEXT-without-stream, ops-after-terminal-DONE/ERR, malformed/oversized HELLO, interleaved op families; (iv) torn-STORE — STORE_RANGE failing mid-stream, partial-store visibility pinned to whatever `d3_contract.rs` says (a finding either way). Host loopback + TCG re-run N=3 × `--intremap {0,1}`; `expected/` gains v2 rows additively; verdict table pinned fresh. | host + TCG | 29.7 boundary per DQ-30-4 (rebase expectations if its wire-tightening lands) |
| 30.6 | **Vm-family door sweep + K-readiness + carries + tails (doc + T).** (i) TCG sweep on the refusal path's objects: `SYS_VM_INJECT_INTERRUPT` callable leg — the F-22-9 "not on this leg" gap discharged (acceptance/ordering evidence only; runtime effect K-parked); `SYS_VCPU_PAUSE` on a never-entered vcpu; `GMEM_UNMAP` ordering; §9 teardown of a never-entered Vm; §9.5 currency cleanliness after refused entries extends the P29-R5 pin (refused RUN + refused lifecycle ops write no records). Rides `tools/run-r30-6-tcg.sh` (new) on the 29.4 profile shape. (ii) `kernel/logs/r30-k/NOTES.md` — K-1..K-4 verbatim invocations carried over from r29-k, plus the A-29-1 full-traversal variant (`Cpuid→Io→Msr→Msr→Npf→Halt` now answerable through the door) and the map-range live-map sanity leg; the F-29-06 marker gate pinned (`guest exit matrix observed` requires ≥1 named exit kind — an all-`UNKNOWN` stream fails). (iii) Carries sweep per the table below; `RING0_ROADMAP` status tail gains the Phase-29 closure row + Phase-30 direction paragraph (bookkeeping — P30-R1); `HYPERVISOR_STATE.md` gains the Phase-30 paragraph (register door + bulk map T-evidenced; SVM runtime rows stay "host-gated (K)" verbatim; VMX rows unchanged). Pins `r30_6`. | doc + host + TCG | 30.1, 30.2, 30.5 |
| 30-rev | **Internal adversarial + fidelity review** (24.7/25-rev/26-rev/27-rev/28-rev/29-rev precedent): every door's TCG evidence vs its claim class; the v2 table vs `d3_contract.rs` text; boot builders vs `Documentation/arch/x86/boot.rst` + ACPI 6.x; every evidence class honest; the K-record invocations executable-shaped; the P30-R2 grep gate (`git diff` kernel surface vs plan scope). **Phase close is gated on this row.** | review | all |

Step numbering is provisional — the architect may re-scope. Lane
discipline: disjoint file ownership (30.1 `kernel/src/vm.rs` + thin
`svm.rs` accessors + `shared/` + `libveridian/` + `vmm_smoke/` +
`tools/run-r30-1-tcg.sh` + `kernel/logs/r30-1/`; 30.2 same kernel
surface — sequenced after 30.1 anyway — plus init slot-band audit
additives; 30.3 `vmm_smoke/` boot modules + spec doc; 30.4
`kernel/docs/` + `shared/src/vbridge_contract.rs` + pins; 30.5
`conformance/blk*/` + `tools/run-blk-conf-tcg.sh` +
`kernel/logs/r30-5/`; 30.6 `vmm_smoke/` sweep leg + `tools/run-r30-6-*`
+ `kernel/logs/r30-k/` + docs cross-cutting, lands last before
review), `git pull --rebase` before push, ledger rows appended at table
end.

## Carries — open deferrals + findings dispositioned

| Deferral / finding | Origin | Disposition |
|---|---|---|
| **29.7 corrective lane** — F-29-01 `set_guest_boot_real_mode` writes `EFER=0` (`SVME` clear → `VMEXIT_INVALID` on real hardware); F-29-02 wire-vacuous assertion subset; F-29-03 idx-3 in-band footprint residual | 29-rev REVISE | **In flight at planning time** — Phase-30 lanes rebase onto its merge and never duplicate scope (P30-R1); 30.1's door work carries SVME-correct default-state semantics under either DQ-30-1 disposition. Swept at 30.6 (2026-09-20): **merged** — 29.7a–d landed ahead of this phase's lanes; 30.5 absorbed the wire tightening per DQ-30-4 (re-pinned against `ad03e04`) |
| K legs K-1..K-4 (refusal re-run under KVM, exit matrix, host-tick `ExternalInterrupt` pin, live pause/teardown) | 29.6 `r29-k/NOTES.md` | **Done at 30.6** — `kernel/logs/r30-k/NOTES.md` carries K-1..K-4 verbatim plus the A-29-1 full-traversal variant (answerable through row 71) and the K-5 map-range live-map sanity leg; **K-pending** — execute without re-planning when the box lands |
| The roadmap branch's `PLAN-PHASE30.md` draft (K-front-loaded entry ruling, R-30-1..R-30-5 design rulings, steps 30.1–30.7) | `devin/1789847903-roadmap-phases-28-42` | **Superseded by this plan** — its P30-R1 entry requirement (A-29-1 K-evidenced) is unmeetable pre-box. R-30-1..R-30-5 (x2APIC-only, TSC-deadline timer, port-I/O models, 32-bit entry, two threads) carry forward to the K-capable boot phase's planning; the parts 30.3 pins (x2APIC-only MADT/CPUID profile, 32-bit-entry zero-page shape) are absorbed into the boot artifacts |
| A-29-1 draft text (`vmm_smoke/A-29-1-DRAFT.md`) | 29.4 | **Consumed by 30.1** — row 71 allocated, TCG-evidenced, merged (`c86f640`); the RUN-repacking half of the draft stays residual to the K phase (recorded in `r30-k/NOTES.md` + the draft) |
| A-30-1 `SYS_VCPU_SREGS` (row 72) | roadmap allocation table | **Named, not consumed** — the Linux-entry phase spends it; 30.1 keeps the reg-id space closed-extensible |
| A-32-1 `GMEM_MAP_IOMEM` (74), A-32-4 `DEVICE_CFG` (75), A-36-1 `VCPU_KICK` (76), rows 77–79 | roadmap allocation table | **Untouched** — allocation stands |
| DQ-28-7/DQ-29-7 e1000/raw-MMIO rulings (post-probe BAR authoring vs INV-DD-11; G3-scope ring DMA; window-size restrict; non-colliding IRQ posture) | 26-rev/28-rev/29.6 | **OPEN** — decided at the passthrough phase's planning (roadmap 32), verbatim re-affirmation; no pre-decision this phase. Swept at 30.6 (2026-09-20): re-affirmed verbatim — stays **OPEN** at the passthrough phase's planning (roadmap Phase 32, where a BAR window is actually guest-mapped) |
| F-13 IRQ-driven fault drain; F-15 IRQ bind/ack leg unexecuted | 25-rev/27-rev | **Left open** — carried unchanged. Swept at 30.6 (2026-09-20): unchanged |
| 28.6 deferrals (a) `push_send`/`push_recv` dying-guard TOCTOU; (b) ai_daemon migrate-to-offline-core `-smp 1` panic (the post-verdict `smp.rs:2328` artifact in r29-2/r29-4 logs) | 28-rev F-5/F-10 | **Left open** — carried, not scheduled. Swept at 30.6 (2026-09-20): unchanged — (b) did not fire inside the r30-6 evidence window (timeout cut before tick ~240); the artifact remains known-post-window wherever it appears |
| F-29-04 ledger lane-local counts; F-29-05 AD2 refined-by line reads stale; F-29-07 serial interleave artifact | 29-rev notes | Swept at 30.6 (2026-09-20): **discharged upstream** — the 29.7 corrective lane marked F-29-04's lane-local counts, refined F-29-05's AD2 line (RATIFIED at Phase 29.1), and recorded F-29-07's interleave artifact; the lane-local-count convention is adopted in this plan's ledger rows. Nothing rides the 30.6 doc tail |
| F-29-06 `guest exit matrix observed` prints for any nonempty exit stream | 29-rev note | **Discharged at 30.6** — the gate is implemented (29.7d): `named_exit` requires ≥1 non-`VCPU_RUN_EXIT_UNKNOWN` kind for the matrix marker and an all-UNKNOWN stream prints its own `guest exits all-UNKNOWN — consistency check?` marker instead — no further `vmm_smoke` change was needed; `kernel/logs/r30-k/NOTES.md` pins the gate on the K record |
| F-22-9 `libveridian` wrapper coverage | ABI §9 | **Discharged** — 30.1 landed the row-71 `vcpu_regs` wrappers and 30.2 row-73 `gmem_map_range`; **30.6** discharged the `SYS_VM_INJECT_INTERRUPT` usage gap (`vm_inject_interrupt` exercised on the TCG sweep — accepted on the Vm cap, refused VM_DENIED on the vcpu cap). `vmm_smoke` exercises every allocated Vm-family row; updated coverage table in `kernel/logs/r30-k/NOTES.md` |
| Forced-exit doorbell / async VMM channel / exit deadline; MSI/MSI-X; IRQ trigger/polarity; IOAPIC-vs-MSI INTx question | R0_8 §7.1/§11 | **Left open** — Phase 36 (`SYS_VCPU_KICK`/A-36-1, A-36-2) |
| `SYS_VIRTIO_*` OwningRoot check on use-verbs; DQ-27-8 framebuffer console; REGISTRY wedge workaround; `SYS_VSPACE_DESTROY`/spawn_unwind residual (DQ-28-4) | prior DQs | **Left open** — unchanged |
| In-kernel Linux-smoke device models (`hypervisor-*-smoke`, `guest-control`, embedded payload) | P7 legacy / AD3 §3 | **Frozen** — removal is Phase 39 |
| I.3B multi-AP KVM HOLD; 25.12 real-hardware run; 24.7 formal external review | RING0_ROADMAP / user-owned | **Unchanged** — I.3B is the same missing K substrate |
| "Buildroot pair" wording (roadmap + `docs/phase-11_5-*`) | roadmap draft | **Corrected at 30.6** — the payload is Alpine `linux-virt` 6.6.14 + hand-made initramfs (`init` only — verified this lane); the `-virt` flavour already carries virtio-pci/vsock (Phase-31 prerequisite — confirmed via kernel release string, config check deferred to the boot phase). Recorded in the RING0_ROADMAP Phase-30 paragraph + a correction note on `docs/phase-11_5-linux-guest-payload.md`; the ratified AD-3 text stands as historical record |
| F-22-12 gs-relative residual; F-22-1 register-only replies; G-19-1 reclaim thread; G-19-2b NPT shootdown | P22/P19 | **Left open** — roadmap Phases 39 / 35 / 37–41 as before |
| F-30-05-1 post-device-error recovery absent + nondeterministic (TCG observes two modes: probe unanswered = wedged, or sticky `device-io` ERR to a valid load; loopback green) | 30.5 BLK-CONF v2 | **Left open — recorded, not fixed** — driver-side defect in provider svc (outside the contract lane's ownership); the `FAIL: recovery load not served` pins stand as the record; corrective belongs to a provider-svc lane, not the wire contract |
| F-30-05-2 pull-cursor lifetime contract-silent (reset only on `LOAD_RANGE`) | 30.5 | **Flagged for architect** — contract ambiguity; the BLK contract text is the disposition site (30.4's doc or a later amendment); BLK-CONF orders NEXT probes before arm-leaving legs meanwhile |
| F-30-05-3 LBA5 unpinnable (provider svc rewrites it) | 30.5 | **Left open — recorded** — content pins keep LBA5 unpinned by construction; no corrective this phase |
| F-30-05-4 no close op on the wire | 30.5 | **Contract gap — flagged for architect** — a close/teardown verb belongs to the wire contract's next amendment (with F-30-05-2's cursor lifetime); v2 leaves the gap documented |
| F-30-05-5 loopback `image_byte` period-256 blinds stage-source bugs | 30.5 | **Recorded — corrective when the loopback next extends** — TCG's real disk image caught the bug class (torn legs stage from lba0); a wider `image_byte` alphabet lands with the next loopback row |
| F-30-06-1 `destroy_cspace` 256-candidate preflight overflows when a domain exits holding a bulk-mapped window (~1 Ki live frame caps under the DQ-30-6 TCG ceiling) → `SYS_PROCESS_EXIT` refuses teardown | 30.6 sweep (first run) | **Worked around in-band + recorded for architect** — the runner revokes the transient window CNode before exit (Phase A unconditional; orphan graph drains under the R-19-3 sweeps) so the §9 teardown leg runs inside the bound; a candidate-table sizing or drain-into-revoke contract note belongs to Phase-31+ dispositions |

## Design questions (provisional — evidence may revise)

- **DQ-30-1 Guest-state authoring model.** The draft's implicit model
  writes `set_guest_boot_real_mode` inside `svm_vcpu_run` at *first
  entry* — a door write before the first run is silently clobbered, and
  the future Linux entry (A-30-1, `code32_start`) *requires* pre-entry
  programming. Options: (a) keep auto-boot at first entry, door is
  post-entry only (minimal change; the Linux entry then needs a second
  mechanism for pre-entry sregs — a shape the roadmap draft never
  resolved); (b) move `set_guest_boot_real_mode` to vcpu-create as
  *defaults* — door writes then stick, blob and Linux paths unify, and
  `VCPU_RUN` stops touching guest state entirely (recommended — the
  clobber hazard disappears by construction; interacts with 29.7:
  whichever order the lanes land, the `EFER_SVME` write rides the moved
  call site — if 29.7 lands first this lane relocates the fixed call,
  if 30.1 lands first the relocating lane must carry the SVME line).
- **DQ-30-2 Row-71 encoding.** The merged-tree draft is
  register-shaped (ops, reg-id, scalars in/out — no user pointer); the
  roadmap allocation-table sketch says `RDX=user ptr VcpuRegs`, one row
  both directions. Recommend: **the draft controls** — scalars match
  the Vm-family convention and avoid a new kernel→user copyout surface;
  the sketch was written before the draft existed.
- **DQ-30-3 `vmm` vehicle.** (a) grow `vmm_smoke` — it already owns the
  domain spec, the `VM_HOSTING` claim, the blob, the door legs; it
  becomes the Linux runner when K lands (recommended — an empty `vmm/`
  crate this phase is dead code parked, and the rename decision belongs
  to the phase with something to run); (b) create `vmm/` + a sixth
  `DRIVER_DOMAINS` spec now (real spec-table/slot-audit cost, zero new
  evidence — the spawn path is proven).
- **DQ-30-4 BLK-CONF v2 vs 29.7 boundary.** 29.7 owns repair of v1's
  wire-vacuous assertions (F-29-02); v2 adds cases only (P30-R7).
  Recommend: proceed additively; if 29.7's tightening lands mid-phase,
  `expected/` re-pins absorb it.
- **DQ-30-5 The `mappings` tracker under bulk maps.** 32 768 4-KiB
  entries do not fit `MAX_GMEM_MAPPINGS=16`. Options: (a) interval-
  compact tracking (the tracker stores ranges, unmap splits them —
  moderate vm.rs work, keeps §2.3 observable); (b) backend-managed
  elision — real backends (NPT) own teardown ordering, the abstract
  tracker covers `ModelOnly` host tests only (least code; loses the
  kernel-side mapping list §9 teardown consults — verify teardown's
  actual consumer set at implementation); (c) static growth to 32 768 —
  **rejected** (~768 KiB per `GuestMemory`). Recommend (a) if teardown
  consumes the list per-gpa, else (b); the implementing lane names the
  consumer set first.
- **DQ-30-6 TCG map size.** The domain's bootstrap untyped on the
  `-m 256` profile may not cover 128 MiB of 4 KiB frames. Recommend:
  pin the largest provable contiguous range at implementation (a
  named floor — e.g. ≥ 32 MiB — so the leg can't silently shrink to a
  trivial map); the full 128 MiB map is recorded as the K-run target.
- **DQ-30-7 Boot-artifact location.** `vmm_smoke/src/boot/*` +
  `vmm_smoke/BOOT-SPEC.md` (recommended — keeps `kernel/docs/` for
  ratified charters/ADs, and the builders ship in the crate that will
  consume them) vs a new `vmm/` crate (coupled to DQ-30-3) vs
  `kernel/docs/` spec placement.
- **DQ-30-8 Phase numbering vs the roadmap.** The roadmap's Phase-30
  deliverable (Linux→`/init`) re-sequences to the first K-capable
  phase. Recommend: keep phase numbers stable — Phase 31 on this tree
  opens with the boot milestone ahead of virtio transport (the roadmap
  already gates 31's legs on the boot existing); if the box lands
  mid-phase the parked legs execute as `30-k`-style evidence steps
  without re-planning (the 29-k convention).

## Out of scope

Any real `vmrun` evidence, Linux boot, exit-matrix traversal, or
in-guest code (all K — recorded pending, never claimed); `vmm` device
models and the boot milestone itself (first K-capable phase); virtio
transport/`vbridge` implementation (roadmap 31 — 30.4 is the contract
only); passthrough and `GMEM_MAP_IOMEM` (roadmap 32); VMX runtime
(Phase 41); multi-vcpu; `SYS_VCPU_KICK`/MSI/MSI-X (Phase 36); the 29.7
corrective's scope; `docs/ring0/` normative text (status tails
excepted); `D3_OP_*` wire changes; new native drivers (R-LDD-1);
`cargo fmt --all`; ledger rows in PLAN-PHASE29 (that phase is closed
pending 29.7).

## Ledger

| Step | Description | Status | Commit |
|---|---|---|---|
| — | (plan draft — no implementation rows; the planning lane records no ledger row) | — | — |
| 30.4 | **`vbridge` VB1 frozen wire contract (doc + consts + pins).** `kernel/docs/VBRIDGE-CONTRACT.md` drafted **PROPOSED** for architect ratification (P30-R8, DQ-LDD-1's recorded disposition — versioned from v1, frozen at R0.12, never a `vmm`-private protocol): reliable-ordered-stream framing with the AF_VSOCK-over-virtio-vsock binding named (roadmap R-31-1/R-31-2 stand — guest CID 3 → host CID 2, port 1024, SOCK_STREAM only); 16-byte LE header `{magic "VB1\0", len, class, op, tag}` + payload ≤ 64 KiB; closed v1 op set — HELLO/HELLO_ACK version-negotiate, EXPORT/ATTACH/DETACH function handles, FUNC_REQ/FUNC_RESP envelope with per-direction request-id tags, ERR, PING/PONG, BYE teardown with epoch-scoped handle death + reconnect rules; closed 11-code ERR taxonomy; EN-03 hostility in both directions (typed errors, no silent success, no raw pointers — R-LDD-4). `shared/src/vbridge_contract.rs` — additive consts + total codec (`decode_header`/`validate_frame`/`op_min_payload` total over u16² with typed ERR returns; `negotiate_version`/`negotiate_features`; `VB_OPS_V1` closed table); `no_std`, dependency-free — `vmm` and the guest's `vbridge` include the same file. Host pins `r30_4` (10 tests): every `SYS_*`/`VB_*` the doc cites resolves in `shared/` (no phantom doors), codec round-trip totality over the op table, ERR doc↔code bijection, version-negotiate unknown→typed ERR. Open sub-questions flagged for the architect: DQ-VB-1..5 (FUNC envelope vs per-family classes; attachment cardinality; PING/PONG membership; epoch on the wire; reserved-field strictness). Host **1761/0/19** + 19 doctests (base 1748 + 13 new); `cargo check` green (kernel default + milestone triple + shared/init/libveridian/vmm_smoke). Sidecar `r30-4-vbridge`. | done (doc + host) | `phase30 30.4:` |
| 30.1 | **A-29-1 register door `SYS_VCPU_REGS` (row 71) + DQ-30-1(b) relocation.** Row 71 allocated per the architect ratification (`SYS_DEVICE_RESERVED_71` name stays pinned in both ABI twins — dense-numbering gates dedup the shared value). Encoding is the ratified draft (P30-R4/DQ-30-2 — scalars in/out, no user pointer): `RDI`=vcpu CPtr (WRITE), `RSI`=op, `RDX`=reg_id in / value out (ops 0/3), `R10`=value (ops 1/2), `RAX`=0/err. Ops `VCPU_REGS_OP_{READ,WRITE,SET_RIP,READ_NRIP}`=0–3 (ops 2/3 name the register — `reg_id` ignored); closed reg-id space `VCPU_REG_*`=0–18 in `SvmExitFrame` order + VMCB-held `RSP`/`RIP`/`RFLAGS`/`NRIP` (read-only), `VCPU_REG_END`=19 = closed-extensible append point for A-30-1's sreg block. Kernel: `VcpuReg` closed enum + total decode + `VcpuObject::regs` op dispatch on the host-mountable vm.rs surface (`ModelOnly` grows the door-visible `regs[VCPU_REG_IMAGE_LEN]` image with create-time `RFLAGS=2`); `CapabilitySpace::vcpu_regs` (cap→latch→dying/non-`Parked`→dispatch, §9.5 untouched); `SYS_VCPU_REGS` arm (RDX carries the read value out); thin `VmcbPage` `read_guest_rsp`/`read_guest_rflags` in svm.rs. **DQ-30-1(b):** `set_guest_boot_real_mode` (with the 29.7 `EFER.SVME` arming) relocated to `provision_vcpu_state` — create authors defaults, `VCPU_RUN` never touches guest state, `booted` plumbing removed; `frame.rax` entry load kept. Refusals: dying→`VcpuDying`, `Entered`→`VcpuNotParked`, bad op/id & NRIP write→`InvalidArgument`→`SYS_ERR_VM_INVALID`. libveridian: `vcpu_regs` (r10 `inout` per the r27_8 pin) + typed conveniences (`vcpu_reg_read`/`_write`/`vcpu_set_rip`/`vcpu_read_nrip`). vmm_smoke leg on the created-but-refused vcpu + `tools/run-r30-1-tcg.sh`; `A-29-1-DRAFT.md` status → consumed/ratified (RUN-repacking half flagged residual; normative `R0_E1` table append deferred to the architect's 30.6 doc pass). Host pins `r30_1` (10 tests — closed/dense space, dispatch bounds, pre/post-entry stickiness = the DQ-30-1(b) ruling pin, refusal shapes, §9.5-untouched, relocation source pins). Host **1780/0/19** (base 1770); `cargo check` green (default + milestone triple + `hypervisor-svm` + triple|svm; shared/init/libveridian/vmm_smoke/vfs_server). TCG **PASS** — 18-marker chain: refusal pair prints identically, door chain (rax/rip write+read-back, nrip read, three typed-invalid refusals) runs before pause/teardown. K-class (door write survives a real `vmrun` entry; NRIP under real exits) K-parked. Sidecar `r30-1-tcg`; logs `kernel/logs/r30-1/`. | done (host + TCG) | `phase30 30.1:`/`30.1b:` |
| 30.3 | **Guest-boot artifacts — spec + host-pinned builders (DQ-30-3(a) `vmm_smoke` vehicle, DQ-30-7 location).** Pure `no_std` domain-side emitters in `vmm_smoke/src/boot/*` (P30-R6 — nothing in the kernel): `bzimage.rs` setup-header parser (all boot.rst 2.15 offsets, typed `BzError` refusals, `setup_header_bytes()`/`protected_kernel()` extents); `zeropage.rs` `boot_params` builder (verbatim hdr copy + loader overrides `type_of_loader=0xFF`, `loadflags|=CAN_USE_HEAP|KEEP_SEGMENTS`, `heap_end_ptr`, cmdline/ramdisk pointers; e820 = one RAM entry + reserved `[0xF0000,0x100000)` ACPI band; sentinel kernel-owned); `gdt.rs` 32-byte 4-descriptor flat image + `gdtr32` (`__BOOT_CS`0x10/`__BOOT_DS`0x18); `acpi.rs` RSDP-v2/XSDT/FADT-276(HW_REDUCED)/MADT-rev3(x2APIC-only, PCAT_COMPAT=0)/DSDT-minimal with checksums + 16B-aligned band layout; `entry.rs` `EntryState` record (RIP=`code32_start`, RSI=zpage, CR0=PE, RFLAGS=2, flat selectors, cleared rbx/rbp/rdi); `mod.rs` GPA layout consts + `initrd_gpa` (top-of-RAM 4K-aligned-down). `vmm_smoke/BOOT-SPEC.md` records payload provenance (every field vs the checked-in Alpine linux-virt 6.6.14 bytes), the §2 GPA layout, §3 initramfs/ESP staging shape (r29-k + two members), §5 entry contract, §6 device-free machine, §7 LDD domain-spec template (VM_HOSTING claim). Host pins `r30_3` (12 tests — real-payload field pins, zero-page field-by-field, GDT decode, ACPI sig/checksum/bounds, refusals, doc/wiring pins; module mounted via `#[path]`). Host **1792/0/19** + 19 doctests (base 1780 + 12 new); `cargo check` green (kernel default + milestone triple + `hypervisor-svm` + triple|svm; shared/init/libveridian/vmm_smoke/vfs_server). Payload discrepancy note: `byte@0x0201=0x6A` → hdr_end `0x26C` (not the 0x220 floor some docs imply); `kernel_version` raw field is `0x37E0` (string offset, not semver). All execution claims K-parked. Sidecar `r30-3-boot`. | done (host) | `phase30 30.3:` |
| 30.2 | **A-30-2 bulk guest-RAM map `SYS_GMEM_MAP_RANGE` (row 73).** **DQ-30-5 consumer-set verdict — disposition (a) taken:** the §9 teardown consumer set is `unmap_frame_translations` (space.rs), which walks `gmem.mappings` **per-gpa** during frame reclaim (frame death → `gmem.unmap_4k(gpa)`); `free_gmem`/`GuestMemoryObject::teardown` consult only `flush_cpu_mask`. Per-gpa consumer ⇒ interval-compact tracker: `heapless::Vec<GmemMapping{gpa_base,hpa_base,len_pages,perms},16>` with `covers_gpa`/`covers_hpa`; frame-death consult translates `phys∈[hpa_base,hpa_end)` → `gpa_base+(phys−hpa_base)`; bulk unmap splits interior intervals (preflight refuses on full tracker BEFORE backend unmap). **Encoding:** `RDI`=gmem CPtr, `RSI`=window CNode CPtr, `RDX`=gpa_base in / committed-pages out, `R10`=perms, `R8`=page_count, `R9`=slot_base; `RAX`=0/err. **Semantics — prefix-commit deviation (flagged for architect):** strict whole-window contiguity is unmeetable on the shared bootstrap untyped — `init` mints `CPTR_BOOTSTRAP_UNTYPED` into every driver domain, so foreign retypes interleave the window's phys run (916 frames → 43 runs observed). Door instead commits the maximal contiguous-phys PREFIX run per call (perms validated once up front; the committed run unwinds in map-reverse order on partial failure; per-call commit ≤1 tracker interval); caller re-issues `slot_base+=ret, gpa+=ret*4K`. Contiguous input = the ratified single-shot path unchanged. Kernel: `CapabilitySpace::gmem_map_range` (gmem→WRITE, window CNode read, cap-liveness + 4KiB-size checks per frame, contiguous-prefix detection, `Npt::map_range_4k` on SVM / `ModelOnly` grows the interval ops host-visible), thin `svm.rs` accessor, `SYS_GMEM_MAP_RANGE` arm writes `frame.rdx`=pages on success (SYS_VCPU_REGS out-reg shape). libveridian `gmem_map_range` returns `Ok(pages)` (r10/r8/r9/r12–r15 `inout` per the r27_8 pin). Host pins `r30_2` (12 tests): window arithmetic, gpa overflow, overlap refusal incl. interior-split, perms validation, FAIL_AFTER unwind ordering (`GMEM_UNWIND_TRACE` map-reverse), interval semantics under (a), prefix-commit on a phys gap, stale/missing/non-frame window slots. Host **1804/0/19** post-rebase (merged base 1792 = 1780 + r30_3's 12; this lane +12 r30_2); `cargo check` green (default + milestone triple + shared/init/libveridian/vmm_smoke/vfs_server). vmm_smoke mints the window CNode (radix 10) from its domain untyped, fills it by retype+`cnode_move` until untyped exhaustion, then prefix-commit loops the door. TCG **PASS** — 23-marker chain: `window frames=976`, `gmem_map_range mapped=976 intervals=2`, overlap refused, `unmap head+tail+interior ok`; `SYS_VCPU_RUN`/`SYS_VCPU_REGS` legs unchanged. **Honesty rows:** (i) TCG ceiling **976 pages ≈ 3.81 MiB**, below the DQ-30-6 ≥32 MiB floor — the domain untyped is 4 MiB (`BOOTSTRAP_UNTYPED_ORDER=10`) and is shared, so neither floor nor the 128 MiB target is TCG-reachable; 128 MiB remains the K-run target (NPT table pages `MAX_NPT_TABLE_PAGES=192` suffice: ≤2 new level-2 tables on this box). (ii) Exit-time `destroy_cspace` overflows the 256-candidate bound with ~985 objects (`cspace destroy: cspace object overflow` — teardown degrades to retained/orphan path; pre-existing cap, first exercised by this leg). Normative ABI-table row-73 append flagged for the 30.6 doc pass. Sidecar `r30-2-tcg`; logs `kernel/logs/r30-2/`; runner `tools/run-r30-2-tcg.sh`. | done (host + TCG) | `phase30 30.2:`/`30.2b:`/`30.2c:` |
| 30.5 | **BLK-CONF v2 — additive hardening on the post-29.7b tree (P30-R7; DQ-30-4 exercised: rebased onto `ad03e04`, `expected/` re-pinned against the honest `n/a-wire` table).** +11 cases (v1's 10 rows byte-identical incl. 29.7b's `n/a-wire` cells; v2 rows append after `device-io`): `load-content-pinned` (extends 29.7b's LBA-0 prefix check to more LBAs + bytes — multisector body, immutable marker, zero-fill; 96 B/48 B prefix pins on TCG, whole sectors on loopback; LBA5 unpinned — provider svc rewrites it); `reconnect-re-hello` + `foreign-tid-hello` (same-door re-HELLO serves; foreign tid on the fresh epoch → typed `reason=busy` ERR — moved out of the runner's fail-pattern absence list into a count gate, ×1); `adv-next-idle` / `adv-ops-after-terminal` / `adv-hello-malformed` / `adv-interleave-restages`; torn-STORE trio (partial = staged-prefix commit; oversized commit → ERR stage intact; mid-stream failed-chunk → ERR ditto); `device-err-recovery` bounded `send_once` probe. **Findings (recorded, not papered):** F-30-05-1 post-device-error recovery is absent and nondeterministic — TCG observes two modes run-to-run (probe unanswered = wedged; or typed `device-io` ERR to a valid load = sticky device fault), both pinned as `FAIL: recovery load not served`, loopback green (driver outside ownership → architect); F-30-05-2 pull-cursor lifetime contract-silent (reset only on LOAD_RANGE; NEXT probes ordered before arm-leaving legs); F-30-05-3 LBA5 unpinnable; F-30-05-4 no close op on the wire; F-30-05-5 loopback `image_byte` period-256 blinds stage-source bugs (TCG caught one — torn legs stage from lba0). `link.rs` += `recv_unsolicited`/`abandon_stream`/`send_once`/`foreign_hello`; loopback gains session-tid binding + NEXT arm + `StrictHello`/`NoBusyOnForeignHello`/`CorruptPayload` mutations; `DoorWireSim` impls the new methods. Host: blk-conf 10/0 tests, loopback table 21/21 PASS; r01a suite green. TCG N=3 × `--intremap {0,1}`: all 6 tables `pinned_match` @ 20 PASS + 1 pinned FAIL, chains A/Ar/B/CONF/C in order, `reason=busy` ×1 (`marker_chains=BROKEN` folds the verdict). Deviation: `kernel/tests/r01a-host/src/r29_2.rs` pins updated additively to 21 (outside file ownership). Sidecar `r30-5-blkconf`; logs `kernel/logs/r30-5/`. | T (pinned FAIL verdict IS the recorded finding) + H | `phase30 30.5:` |
| 30.6 | **Vm-family door sweep + K-readiness + carries + status tails (doc + T).** `tools/run-r30-6-tcg.sh` (on the 30.2 runner shape, 35-marker ordered chain): `SYS_VM_INJECT_INTERRUPT` callable leg — `accepted vector=0x40` on the Vm cap, refused on the vcpu cap; acceptance/ordering evidence only, the runtime effect stays K-parked — **discharges the F-22-9 "not on this leg" gap** (`vmm_smoke` now exercises every allocated Vm-family row; updated coverage table in `r30-k/NOTES.md`); `SYS_VCPU_PAUSE` on the never-entered vcpu (+ refused on non-vcpu); ordered `GMEM_UNMAP` on the mapped range (0x0 ok → 0x1000 ok → re-unmap refused `SYS_ERR_VM_INVALID`); §9 teardown of the never-entered Vm — `[TEARDOWN] vCPU 1 freed ever_entered=false` → `Vm 1 freed run_cpu_mask=0x0` → `GuestMemory 1 flush_cpu_mask=0x0` → the expected host-gated SVM gmem-flush quarantine → `[A3] process exit` in rank order; §9.5 currency cleanliness — refused RUN (`MissingCapability("nrips")`) + refused lifecycle ops write NO records (extends the P29-R5 pin; the runner fail-gates any non-zero mask). Kernel-side additive only: three `[TEARDOWN]` serial prints in `space.rs` (`free_vcpu`/`free_vm`/`free_gmem`) — the sole mechanism for §9/§9.5 serial evidence (kernel/src was outside the listed lane files; flagged). TCG **PASS** — 35/35 markers in order over N=1 on the 30.2 profile; panic-window + all-UNKNOWN + §9 gates held. Finding **F-30-06-1**: the `destroy_cspace` 256-candidate preflight overflows on exit while the ~1 Ki-cap window CNode is live → `SYS_PROCESS_EXIT` refused (`cspace destroy: cspace object overflow`); worked around in-band — `cnode_revoke(WIN_CN_SLOT)` before exit (Phase-A unconditional, observed rc=0, full reclaim via the R-19-3 sweeps); recorded for architect (candidate sizing / drain-into-revoke at Phase-31+; same bound first noted at 30.2). `kernel/logs/r30-k/NOTES.md`: K-1..K-4 carried verbatim (+ merged-tree deltas), the A-29-1 full traversal `Cpuid→Io→Msr→Msr→Npf→Halt` now answerable through row 71 (a repeated-CPUID stream on the box is now a finding), K-5 map-range live-map sanity, §9.5 record, F-29-06 named-exit gate pinned (29.7d's `named_exit` verified — no further `vmm_smoke` change), F-22-9 table updated (row 56 discharged; rows 71/73 present). Carries swept: 29.7 lane → merged; K legs → recorded at 30.6; A-29-1 → row 71 TCG-evidenced; DQ-28-7/DQ-29-7 verbatim re-affirmed OPEN at roadmap-32 planning; F-13/F-15 + 28.6 unchanged; F-29-04/05/07 → discharged upstream; F-22-9 → discharged; Buildroot→Alpine → corrected; **F-30-05-1..5 + F-30-06-1 disposition rows added**. Status tails: RING0_ROADMAP Phase-29 closure + Phase-30 paragraph; HYPERVISOR_STATE Phase-30 note (SVM runtime rows stay `host-gated (K)` verbatim; VMX unchanged); ABI contract rows 71/73 appended ALLOCATED (72 named-reserved for A-30-1) — the architect-delegated normative append, no prose edits; `docs/phase-11_5-*` correction note. Host pins `r30_6` (8 tests — refused-ops currency, `is_ok` gate source pin, never-entered rank-order teardown, structural pins). Host **1812/0/19** + 19 doctests (base 1804 + 8 new); `cargo check` green (kernel default + milestone triple + triple|`hypervisor-svm`; shared/init/libveridian/vmm_smoke/vfs_server). Sidecar `r30-6-sweep`; logs `kernel/logs/r30-6/` + `r30-k/`. | done (T + doc + host; K legs parked per design) | `phase30 30.6:`–`30.6e:` |
| 30-rev | **Internal adversarial + fidelity review — SOUND (0 critical / 0 major / 0 minor / 10 notes).** Fidelity: every merged claim verified against the tree and the recorded evidence — doors' TCG evidence vs claim class honest (`r30-1/NOTES.md` "never claim hardware evidence"; both runners carry the anti-overclaim gate: `guest exit matrix observed` under TCG is a FAIL); A-29-1 door semantics match the draft (ops 0–3, closed-dense reg-ids 0–18 with `VCPU_REG_END`=19 append point, scalars-only per P30-R4/DQ-30-2); DQ-30-1(b) relocation verified end-to-end (`EFER.SVME` arm rode the move intact — `svm.rs:1243` inside `set_guest_boot_real_mode` ← `provision_vcpu_state` `vm.rs:1500` ← `vcpu_create` `space.rs:4746` ordered after all capacity checks; `svm_vcpu_run` touches control fields + the `set_guest_rax(frame.rax)` load path only; `booted` removal clean); A-30-2 interval tracker audited adversarial (checked_add overflow bounds, half-open overlap refusal, `is_full` preflight BEFORE backend writes, interior+full refuse-before-backend pinned, map-reverse unwind host-pinned, hpa→gpa frame-death translation correct, fail-closed retain on push-overflow/unmap-failure); BLK-CONF v2 additive-only (v1 rows byte-identical incl. `n/a-wire` cells, pinned FAIL honest, new cases evidenced on the wire, `busy_gate=exactly_once`, F-30-05-1..5 verbatim, `r29_2` update additive); boot builders byte-verified vs `boot.rst` 2.15 + the real payload (every field re-derived; ACPI checksums/sigs/HW_REDUCED/x2APIC-only all correct); VBRIDGE doc↔code every const/op/ERR identical, pins genuinely bijective + codec-total; 29.7 corrective standing (SVME armed, `n/a-wire` cells intact, band budget intact, `named_exit` live); 30.6 honest (r30-k executable-shaped, carries complete, ABI append allocated-rows only, named-exit gate real, F-30-06-1 recorded verbatim); P30-R2 grep gate passes (`kernel/src/` delta = exactly the five listed files). **Notes (none actionable this phase):** N1 "14 frame-held GPRs" miscount — `SvmExitFrame` carries 15 (`abi.rs:313`, `syscall_abi.rs:414`, `vm.rs:1844`, `vm.rs:1892`); N2 VBRIDGE header attributes signature to PROPOSED merge `4daad66` (ratification is `e1887bf`); N3 `vbridge_contract.rs` header still reads "PROPOSED"; N4 BLK-CONF table banner still prints `v1` for the 21-case table; N5 `vcpu_regs` wrapper doc says writes return "unchanged reg_id" — kernel returns RDX=0; N6 interior `unmap_4k` under a full tracker refuses (pinned) → a dying frame interior to a saturated interval is retained — bounded fail-closed leak, Phase-31+ carry candidate paired with F-30-06-1; N7 `BzImage::parse` accepts ≥2.00 while accessors assume the 2.15 layout (payload pinned 2.15 — no live consequence); N8 `r30_4` token-bijection pins don't bind the doc table's numeric values/min-payload column (manually verified identical); N9 AD3 DQ-LDD-4 still says Buildroot — payload is Alpine; correction recorded (ROADMAP + phase-11_5 note), ratified doc awaits architect amendment per P30-R1; N10 cosmetic serial interleave mid-marker in `r30-2` log (prefix match still lands). Dead axes: refusal ordering, tracker-overflow arithmetic, prefix-commit livelock, dying/entered door ops, refused-op currency writes, hpa-snapshot bijection, expected-file staleness, boundary refusal shapes. Report `REVIEW-INTERNAL-PHASE30-2026-09-20.md`; sidecar `solo-integration/r30-rev.cmd.txt`. Gates re-run green: `cargo check -p veridian-kernel --target x86_64-unknown-none`; host suite **1812/0/19** + doctests. Read-only — nothing fixed. | done (review — SOUND; phase close gate satisfied) | `phase30 30-rev:` |

## Sign-off

| Role | Sign-off |
|---|---|
| PLANNING lane (this draft) | `phase30: PLAN-PHASE30 draft` |
| ARCHITECT (rulings + step acceptance) | **RATIFIED** — P30-R1..R9 signed. DQ dispositions: DQ-30-1 → **(b)** `set_guest_boot_real_mode` moves to vcpu-create as defaults — door writes stick, blob/Linux unify, VCPU_RUN stops touching guest state; whichever of 29.7/30.1 lands second carries the SVME line. DQ-30-2 → **the draft controls** — scalars-in/scalars-out, no user pointer. DQ-30-3 → **(a)** grow `vmm_smoke`; no empty `vmm/` crate. DQ-30-4 → **additive proceed**; re-pin if 29.7 lands mid-phase. DQ-30-5 → **conditional accepted** — the 30.2 lane names the §9 teardown consumer set first: per-gpa consumer ⇒ (a) interval-compact tracker; no consumer ⇒ (b) backend-managed elision; (c) static 32 768-entry growth remains rejected. DQ-30-6 → **floor ≥ 32 MiB contiguous or the leg records the real ceiling** as an honesty row — never silently shrink. DQ-30-7 → **`vmm_smoke/src/boot/*` + `vmm_smoke/BOOT-SPEC.md`**. DQ-30-8 → **phase numbers stable**; Phase 31 opens with the boot milestone when K lands; parked legs execute as `30-k` steps without re-planning. Amendments: **A-29-1 row 71 ratified** for 30.1 (architect allocation per DQ-29-4 stands); **A-30-2 row 73 allocated**, implementation gated on the DQ-30-5 consumer-set finding; A-30-1 row 72 named-not-consumed. |
| RE-REVIEWER | — |
| ARCHITECT in-flight dispositions | **30.2 landed**: DQ-30-5 → (a) interval-compact tracker confirmed (per-gpa consumer `unmap_frame_translations` found); DQ-30-6 → TCG achieved 976 pages ≈ 3.81 MiB, below the 32 MiB floor — **accepted**: cause is bootstrap-untyped capacity (4 MiB shared), not the door; recorded as honesty row, 128 MiB stays the K target. **Prefix-commit semantics ratified**: `SYS_GMEM_MAP_RANGE` commits the maximal contiguous-phys prefix and returns pages in RDX; caller re-issues. Contiguous input = single-shot path unchanged; never silently holes. |
