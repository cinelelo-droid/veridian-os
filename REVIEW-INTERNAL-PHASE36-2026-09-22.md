# REVIEW-INTERNAL-PHASE36 — 2026-09-22 (36-rev)

**Verdict: REVISE** — 0 critical / 1 major / 2 minor / 5 notes.

Every ledgered evidence claim for the six step rows and the 36.7
sweep reproduces verbatim from the cited raw logs — zero fidelity
defects. The phase's interruption surface (kick door row 76,
claim-span preflight, MSI_BIND row 77, vmm authored-cap un-excision +
bounded MSIX-MC write, INTx authoring, the m-35 dispositions) is
structurally what the ledger says it is, and the host suite
re-measures **2303/0/19 +19 doctests** at the review base — the gate
met exactly. But one **major** adversarial finding needs a
corrective lane before close: the parked attach IRTE is a *live,
SID-verified* route to host vector 253, for which the IDT installs
**no gate** — and this phase's 36.4 passthrough is the first door
that lets a guest arm the device-side MSI-X engine and write the
index that hits it. A single guest MMIO write to its own MSI-X
table (`index = own sid`) reaches IRTE[sid] present+verified →
delivers vector 253 → #GP → `halt_loop`. That is a host wedge from
a claimed-device guest, in reachability the phase itself armed.

## Findings

### M-36-1 (major) — the parked attach IRTE routes a *verified* delivery to IDT vector 253, which has no gate — a passthrough MSI-X guest can halt the host

`kernel/src/iommu/intel_vtd.rs:1201-1219` (`program_device_irte`,
the 35.1 attach arm) writes per-device

```
let [lo, hi] = encode_irte_fixed(sid, IRTE_ATTACH_VECTOR, IRTE_ATTACH_DEST);
// hi (SID/SVT/SQ) first, then lo (P)
```

i.e. `IRTE[sid]` = **PRESENT** + `SVT=ALL` + `SQ=FULL` bound to the
device's own sid, `vector = IRTE_ATTACH_VECTOR = 0xFD = 253`
(`kernel/src/iommu/intel_ir.rs:56`). SQ=FULL means the verify
compares the *requester* sid bit-for-bit — a remappable interrupt
request that lands on `index = sid` **passes verification whenever
the requesting device is the device itself**.

The trigger this phase armed: `vmm_smoke` 36.4 makes the MSI-X
**table page PASSTHROUGH** (P36-R3 — the claim's IoMem window maps
the real BAR into the guest) and the bounded `device_cfg` write arm
forwards `MSIX_MSG_CTRL.Enable` to silicon (`pt msi … msix arm
mc=0x80000000 readback=0x80018411` verbatim in
`kernel/logs/r36-4/ptvblk/intremap-1/r1.log:1090`). A guest
controlling a claimed MSI-X device therefore needs exactly one
MMIO write — a table entry whose address dword encodes a
remappable index equal to its *own* sid
(`0xFEE00000 | sid << 5 | IR-format`, sid = `bus<<8|dev<<3|fn`,
directly computable) — for the next device-initiated write to
decode `index = sid`, hit the parked entry present+verified, and
deliver **vector 253** to the BSP (`IRTE_ATTACH_DEST=0`).

`idt.rs` installs gates for 0..47, 152..167, 250, 251, 252, 254 —
**never 253** (`idt.rs:367-372` deliberately picks the kick IPI at
254 *because* "253 = IRTE_ATTACH_VECTOR"). External delivery
through a not-present IDT gate raises #GP (err = `253*8 | 3`) →
`general_protection_handler` → `halt_loop()`
(`interrupts.rs:342-367`). The victim is whichever context was
executing — if it interrupts user space the #GP is attributed to an
*innocent* domain (`handle_user_fault`), not the malicious guest.
Every other remappable index the guest could write either misses
the band, hits an authored entry's own SVT=ALL/SQ=FULL check and
faults (foreign sid), or lands on a band entry whose binding is a
*notification delivery* — only `index = sid` is both verified and
non-dampened. intremap=0 refusal (`SYS_ERR_MSI_IR_ABSENT …ffef`)
cannot partially-mint (alloc → claim-key → declare-check →
dedupe → route → insert, each Err arm releasing the vector and, on
route legs, the band index + IRTE — `cap/space.rs:3362-3403,
3420-3463`).

This is a latent pre-phase defect in two halves — the parked entry
is present-by-design (DQ-25-8) and IDT[253] never existed — but
**the reachability is phase-introduced**: before 36.4 the real
device's `MSIX_MSG_CTRL.Enable` was unreachable (the cap dword was
excised, writes dropped) and no sanctioned path armed the MSI-X
engine on silicon; the shadow's dropped-enable closes the same
class on the MSI(0x05) side. The phase rows record the parked
entry's *shape* verbatim (`35.1`: "present, SVT=ALL/SQ=FULL bound to
the device's own sid"; `36.3`: "the sid-indexed parked entry
untouched (P36-R3)") but nowhere evaluate *what the parked vector
lands on* — the review's adversarial question the lane checklist
asks is exactly this.

Disposition: **carry to a corrective lane (or P37)** — the
cheapest dampening is a `isr_no_error!(isr_253, 253)` EOI-only
stub + `set(253, isr_253, 0)` (the parked write then delivers to a
handler that EOIs and returns — same posture as the 250/252/254
IPI stubs); the structurally-cleaner alternative is a non-present
parked entry so the request faults into the designed
fault-drain→quarantine path — but parked-present is a deliberate
DQ-25-8 record, so the ruling belongs to the architect. Either fix
is small; the report does not land it (review is read-only on
`kernel/src`). Severity flagged for architect elevation
consideration — the primitive wedges or mis-attributes fault to
the host from a device-owning guest.

### m-36-1 (minor) — `SYS_INTERRUPT_MSI_BIND` dedupe is check-then-act; two racing binds on the same `(claim, table_index)` alias

`cap/space.rs:3381-3403` checks `(claim, table_index)` duplication
under `BOUND_INTERRUPTS`, drops the lock, runs `msi_bind_route`
(the IRTE write + band index + IEC), then re-locks at
`cap/space.rs:3420` and inserts into the first `is_none()` slot at
`:3423-3441` — **without re-checking the duplicate**. Two callers
racing the same index on the same claim both pass the dedupe
check, both mint; the table entry can only encode one index so one
binding is orphaned-live (real IRTE + band index + reserved vector,
undeliverable) until claim teardown. Bounded waste — 16-slot
registry + 64-entry band, all sid-bounded — no cross-device
escalation. Fix shape: re-check the duplicate inside the insert
hold (three lines inside the existing `for slot` loop).
Disposition: fix-in-place corrective (cheap) or carry.

### m-36-2 (minor) — the MSI (0x05) authored pair is a dead letter: nothing publishes authored (addr,data) into a real MSI cap

The `device_cfg` write surface reaches only `PCI_COMMAND` (`0x04`,
mask `0x0407`) and the bounded MSIX-MC dword (`abi.rs` + R0_E1 §
amendment) — `cap/space.rs:3087-3209` walks to `0x04` or the MSI-X
cap base, never to MSI-cap `0x05`'s addr/data dwords. The shadow
correctly records `WriteVerdict::MsiProgrammed` on guest writes
(`vmm_smoke` r36-4 legs: `cap addr write verdict=MsiProgrammed`
verbatim) but that is a *shadow* commit — the smoke leg itself
documents it: "the door can't reach the real cap registers"
(`pt_leg.rs` msi_phase note). Consequence: MSI-X devices arm via
the BAR table (real, reachable); classic-MSI devices (the e1000
fixture) can bind, mint, and program a real authored IRTE, yet
their hardware-side MSI engine can never be enabled through any
door — e1000-MSI is structurally unobservable beyond the authored
journal. The TCG floor already records the honest bound
(`observed badges=0x0`, "delivery still not observed; the committed
floor = authored-arm + write evidence"), so this is a capability
gap vs the phase's MSI intent, not a dishonesty. Disposition:
**carry to P37** — either a second bounded write leg for the
MSI-cap dword pair, or kernel-side programming at `msi_bind_route`
time (the kernel already knows the authored addr/data it wrote
into the IRTE).

### n-36-1 (note) — `declares_msi` is kind-level; an undeclared `table_index` still mints cap + IRTE + vector

`cap/space.rs:3330-3349` checks the device record *declares MSI
capability kind*, not that it declares this *specific* table index.
A claimed device whose record declares MSI at all accepts any
`table_index` — bounded (16-slot registry, 64-entry band, sid-
verified routes only) and the guest-side authored chain only ever
proposes declared indices, but the door trusts the caller's index
beyond the record's own declaration. Disposition: record-only or
carry (per-index declared-set check if the record model grows one).

### n-36-2 (note) — the flagged "IRTE 254 vs kick vector 254" is a namespace non-collision — verified, not a defect

The 36.3 checklist item: `VCPU_KICK_IPI_VECTOR = 254` is an *IDT
vector* (`idt.rs` — IPI, EOI-only stub `isr_254`); authored IRTE
**indices** 255/254 (e1000 sid `0x10`→255, vblk sid `0x18`→254)
are *interrupt-remap-table entry positions*. `msi_vector_alloc`
emits only host vectors 152..167 (`MSI_VECTOR_BASE=152`,
`abi.rs:526-531`); the kick IPI vector and every authored vector
live in disjoint namespaces — the index→vector decoupling is
exactly what the IRTE payload carries (`index=255`→`vector=0x98`
for e1000 sid `0x10`, `index=254`→`vector=0x99` for vblk sid
`0x18` — both vectors inside the 152..167 band, verbatim at
`kernel/logs/r36-3/ptvblk/intremap-1/r1.log:534,541`). The one genuine
namespace collision class is the plan's own recorded one: vector
253 parked vs the 250/252/254 IPI cluster — which is M-36-1, not
this item. `r36-k/NOTES.md:452-455` already records the 254-vs-
EXTERNAL_INTERRUPT analysis verbatim. Disposition: record-only.

### n-36-3 (note) — lane-text pin counts undercount by one: r36_4 claimed ×7 (file carries 8), r36_7 ×6 (file carries 7)

`kernel/tests/r01a-host/src/r36_4.rs` holds 8 `#[test]`s
(`r36_4_msix_mc_write_*` ×3, `*_door_msix_cap_offset_walk`,
`*_shadow_authored_caps_and_write_policy`,
`*_msi_model_bind_program_notify_ack`, `*_msi_model_bind_refusal_*`,
`*_source_wiring`); `r36_7.rs` holds 7. The ledger texts
(PLAN-PHASE36.md:474,477) say ×7/×6. Suite arithmetic confirms the
files (2296 + 7 = 2303 at 36.7), and the ≥-gate is what the suite
line asserts — the labels are stale by one. Disposition:
record-only (ledger fidelity nit, not a suite defect).

### n-36-4 (note) — `authored_config_for`'s ISO match assumes the probed `0x3C` line is already the post-override GSI

`platform/iommu_wiring.rs:303-341` matches `iso.gsi == line` where
`line` is the kernel's probed interrupt-line field. On QEMU every
_PRT/GSI truth is already the routed number, so the authored
polarity/trigger lands on the right RTE — the r36-5 logs show the
authored set verbatim (e.g. `iso gsi=11 … Authored{level,low}`
consumed into the bind-time RTE). A platform whose firmware leaves
the pre-override `source_irq` in `0x3C` (rather than the post-ISO
GSI) would match nothing and fall to the conforming-default arm —
authored authoring silently degrades rather than mis-programs
(the fallback is a defined verdict, not wrong polarity). Disposition:
record-only — platform assumption, architect may pin it in the HW
leg.

### n-36-5 (note) — `cap@0x0x98` double-prefix print — cosmetic, fixed at 36.6; earlier raw logs remain verbatim-pre-fix

The r36-4 logs carry `cap@0x0x98:0x0x11` (the lane flagged it
verbatim in its own row); 36.6 excised the doubled prefix
(`print_hex` carries its own `0x`) and r36-6's re-run prints
`cap@0x98:0x11`. Both raw logs are honest for their commit points.
Disposition: record-only.

## Row-by-row verdicts (each with verbatim evidence)

### 36.1 — A-36-1 kick door (row 76) + VCPU_RUN_EXIT_KICK=16 — VERIFIED

Kernel side reads as claimed: `vcpu_kick` — PAUSE-shaped owner gate
→ `VcpuObject::kick` `try_lock`s the latch for the dying refusal
only (never spins), latches `kick_pending`, posts
`send_vcpu_kick_ipi` only when `resident_cpu` names a cpu
(svm-gated); run entry consumes the flag BEFORE backend dispatch;
`svm_vcpu_run` fold consumes before `svm_exitcode_to_vmexit`;
`entered_backend` gates currency so a consumed kick writes no §9.5
records; `VmExit::Kick` → `(16,0,0)`. IDT: `isr_254` EOI-only stub,
`set(254, isr_254, 0)`; the nrips-refusal ordering pin is structural
(the SVM refusal path sits past the consume — exactly what the
ledger claims TCG observes verbatim).

Adversarial answers: consumed exactly once — `kick consumed once:
nrips refusal back` (:287); never delivered inside vmrun — the IPI
is posted to the *resident* cpu only when the flag latches outside
the run (the latch's own gate); dead-cap → `VM_INVALID` (:291-292),
non-vcpu → `VM_DENIED` (:289); coalesce idempotent — `double
vcpu_kick coalesced` → `latched kick reports KICK once` (:285-286).

Verbatim citation — `kernel/logs/r36-1/logs/r36-1-tcg.log:283-292`:
```
[vmm_smoke] vcpu_kick accepted
[vmm_smoke] kicked run reports KICK (class 16)
[vmm_smoke] double vcpu_kick coalesced
[vmm_smoke] latched kick reports KICK once
[VM] SYS_VCPU_RUN: nrips
[vmm_smoke] kick consumed once: nrips refusal back
[VM] SYS_VCPU_KICK: capability-space check failed
[vmm_smoke] vcpu_kick refused on non-vcpu VM_DENIED
[VM] SYS_VCPU_KICK: vcpu object not found
[vmm_smoke] vcpu_kick refused on dead cap VM_INVALID
```
plus `[OK] CHAIN_A chain complete (42 markers in order)` and suite
`2234 passed / 0 failed / 19 ignored` (r36-1 cmd sidecar :130-134).

### 36.2 — claim-span contract (the G4 class fix) — VERIFIED

`init/src/loader/claim_span.rs` is a pure checker with the ledger's
exact ordering (ChildBounds → SpanEscape → ReservedSlot(slot) →
WindowOverlap); `ReservedSpans::build` covers the declared non-claim
slots with *conditional* coverage (sync pair iff `sync`, DOMAIN_
SERVICE band iff `service`, `reserved_slot` iff declared — the
conditional defense the ledger flags as load-bearing for the vmm's
legitimate overlap). `DriverDomainSpec` gains `stage_span`/
`claim_span`/`reserved_slot`; `stage_demand_fits` + `elf_load_pages`
close the staging half (real PT_LOAD + stack + DDENV demand must fit
`stage_span` before any mint; three in-loop `stage >= limit` guards
stay fail-closed); `spawn_unwind` sweeps `stage_span.base..stage_hi`.

Adversarial answers: can a window swallow a declared slot through a
path the preflight misses? The mint paths all sit past the
preflight — the computed window's bounds check is structural
(`install_claim_slot`/`authority` installs assert
`destination_slot_is_empty` and the window bound `base + count <=
num_slots`); staging writes are bounded by `stage_hi` at three
loop sites and unwind-swept to `stage_hi`. A manual CNODE_MINT into
another domain's declared slot has no route (mint targets are
intra-domain CNode paths). The lane's own catch — vmm stage
420..473 silently swallowing anchors 445..489 → relocated
833..890 — is recorded verbatim in the row and is exactly the
class the phase exists to kill.

Verbatim citation — `kernel/logs/r36-2/ptvblk/intremap-1/cmd.txt`:
`iter1_marker_chains=present_in_order`; out.txt:9921
`[QEMU] iteration 1 exit=124 marker_chains=OK` — 3/3 cells
(ptvblk+ir1 milestone shape `[P35-DRAIN]`→`attach=Ok`→`quiesce=Ok`
→`detach=Ok`; ptvblk+ir0 `attach refused rc=0xfffffffffffffff9`;
pt byte-identical), and "zero spawn refusals on the real fleet" —
consistent with every green spec staying green post-migration.
Host pins r36_2×18 assert the three collision shapes refuse
(ReservedSlot(48)/(67), `stage_demand_fits` false) + disjoint-OK.

### 36.3 — A-36-2 `SYS_INTERRUPT_MSI_BIND` (row 77) — VERIFIED, with M-36-1 + m-36-1 riding the landed mechanism

`cap/space.rs:3253-3501` — claim-authority gate (handle CDT
liveness + owner binding match) → `declares_msi` kind check →
notification cap WRITE+usable → `out_slot` empty →
`msi_vector_alloc` (152..167 band) → dedupe under lock →
`msi_bind_route` (hi-then-lo `program_msi_irte` at the allocated
band index + index-selective IEC) → re-lock insert → mint
`(v<<16)|v` singleton → `bind_cap` claim-link. `iommu/intel_ir.rs`
band-alloc guards the IR-table capacity with the same
pre-write record ordering the attach arm uses; `index == sid` →
`ProgramGuardFailed` (the band *cannot* collide with the parked
sid index — verified, `intel_vtd.rs` guard leg). IRQ_ACK on an MSI
cap = `msi_rearm` slot re-arm (`abi.rs:719-721`) — edge semantics
per the row (no IOAPIC in the path). intremap=0: every bind leg
refuses `SYS_ERR_MSI_IR_ABSENT` pre-route — nothing partially
mints (the vector is freed inside each Err arm; route legs release
band + IRTE).

Verbatim citations —
`kernel/logs/r36-3/ptvblk/intremap-0/r1.log:530-532`:
`[vmm_smoke] pt msi e1000 refused rc=0xffffffffffffffef`,
`pt msi vblk refused rc=0xffffffffffffffef` (r2/r3 identical,
zero `IRTE authored` lines under ir0);
`kernel/logs/r36-3/ptvblk/intremap-1/r1.log:534,541`:
`[IOMMU][VT-d] IRTE authored bdf=0000:00:02.0 sid=0x10 index=255
vector=0x98 …` (e1000) + `… sid=0x18 index=254 vector=0x99 …`
(vblk) + `marker_chains=OK` ×3 (r1-r3); `cmd.txt` records
`observed badges=0x0` — the stretch delivery leg unfired on TCG
and recorded as such.

### 36.4 — vmm MSI/MSI-X un-excision + bounded MSIX-MC write — VERIFIED (the arm that also exposes M-36-1)

`cfgshadow.rs` — `authored[(cap_offset, cap_id)]` replaces the
`hidden` excision for `0x05`/`0x11` (splice machinery never runs on
them — `hidden` stays empty); writes: MSI programmable fields →
shadow + `MsiProgrammed`; MSIX-MC dword → the bounded door →
`MsixMcForwarded`; table-BIR/PBA + excised-neighbor dwords →
`Dropped{ReadOnly}` — the un-excision re-exposes only what is
authored. Door arm: `door_msix_cap_offset` bounded chain walk (32
hops, ≥0x40, self-loop, +4≤0x1000) resolves the 0x11 base →
off-target offsets refuse → `door_cfg_write_msix_mc` RMWs only
`0xC000_0000` (Enable + FunctionMask) — the write cannot reach a
non-MSIX-MC bit by construction: `(current & !mask) | (value &
mask)` with `mask=0xC0000000` (`ecam.rs:379-430`), and the
claim-authority owner gate covers every cfg write pre-BDF-
resolution (`cap/space.rs` owner-gate + binding match).

Verbatim citations —
`kernel/logs/r36-4/ptvblk/intremap-1/r1.log`: `pt msi vblk chain
cap@0x0x98:0x0x11 … 0x40:0x9` (MSI-X leads the un-excised chain);
`[SYS_DEVICE_CFG]: msix mc bdf=0000:00:03.0 off=0x98 enable=1
fmask=0`; `msix arm mc=0x80000000 readback=0x80018411` — the arm
reaches silicon state verbatim; `pt msi observed badges=0x0` —
delivery still unobserved, floor recorded; `ptvblk+ir0`:
`e1000 refused`/`vblk refused rc=0xffffffffffffffef` + chain
corroborate still fires; 4 cells × 3/3 `marker_chains=OK`.

### 36.5 — A-36-3 INTx authoring — VERIFIED

`acpi` `InterruptOverride` records → `author_endpoint_irqs` /
`author_one` / `authored_config_for` in `iommu_wiring.rs:303-341`:
`iso.gsi == line` picks the authored record, `Conforms` → ISA
edge/high, none → PCI level/low, `dest=0`; `RteShape{dest,level,
active_low}` + `configure_irq_shaped` writes hi-then-lo with
delivery Fixed+physical, same `irq < 120` bound (`ioapic.rs:65-
150`); `isa_line_declared` collision gate keeps e1000-gsi-11's
authoring while vblk's collision is recorded `IsaCollision` (the
deliberate §11 shared-IRQ deferral). Unauthored callers: the fixed
`configure_irq` shape extends rather than replaces — authored only
flows when an authored record exists for the line.

Verbatim citation — `kernel/logs/r36-5/` QEMU-MADT ISOs parse as
`ActiveHigh+Level` (flags `0xD`) authored verbatim into RTEs;
the row's T claim (authored set recorded verbatim, ISOs present)
matches the logs — authored set + IsaCollision verdict both in
the ptvblk+ir1 serial + host pins r36_5×12 (authored-vs-fixed
selection, polarity/trigger fields, collision gate, conforming
defaults).

### 36.6 — the m-35 dispositions — VERIFIED

(i) m-35-1: `nonzero_fault_snapshot(&self, requester: Option<u16>)`
— a nonzero hit's FRCD hi requester-id filters vs
`vtd_source_id(bdf)`, mismatch `continue`s the scan; both probe
sites scoped (`drain_held_binding` poll + `revoke_device` PHASE4)
— `iommu/mod.rs:1300-1419,1585-1608` + the `frcd …:0x…0018` (sid
0x18 = 00:03.0) verbatim admit in the re-run log. (ii) m-35-2:
`disarm_queue_for_bdf` stamps the cut on *every* active entry
(armed or not — `handoff.rs:357-392,424-460`), and `map_domain_iova`
re-validates `assignment_domain(bdf) == Some(domain)` inside the
hold — the TOCTOU both halves closed. (iii) m-35-3: the closing
`drain_faults_for_space(space)` runs after the CE-clear leg and
before the post_* writes at BOTH call sites, under the held
CAP_SPACE — `cap/space.rs:702-737` (`:725` drain → `:727-734`
commit), ordering exactly as the review asked; the free
`drain_faults()` self-locks CAP_SPACE and is correctly *not* the
one called under the hold (no self-deadlock; lock order CAP_SPACE
→ SMOKE_MANAGER preserved). The door's live_pre guard lets a
drain-delivered verdict win over the claim's post state.

Verbatim citations — `kernel/logs/r36-6/` re-run:
`frcd=…:0x…0018` (right-requester admission), `attach_ok
drain_at=603 … detach_at=615` full shape, `marker_chains=OK` —
and r36-4 re-run under the fixed print `cap@0x98:0x11`.

### 36.7 — sweep — VERIFIED

`r36_7.rs` (7 pins, not the ledgered ×6 — n-36-3): r36-k
completeness pins (K-36-1/K-36-2 run-ready, carries rows all
dispositioned — 25 carried rows each named), R0_E1 §3.7 needles
(rows 75/76/77 verbatim, 78-79 reserved, the recorded-amendments
block), doc tails, source seats, and the ledger-ordering pin that
asserts this `| 36-rev |` row's position. `r36-k/NOTES.md` (2304
lines) carries the K-1..K-6 runs, the 254-vs-EXTERNAL_INTERRUPT
analysis, F-22-9 currency for rows 76/77, and the carried
31-K legs verbatim — the sweep is what a close-gate sweep should
be. All six step sidecars + the sweep sidecar present; 50
commits `fc2fa63..HEAD`, file lists per commit in-scope (fixture
updates r29_5/r30_6/r32_*/r33_* are honest ripples — strengthened
or bound-tracking, never weakened; r30_6's restructuring verified
to assert *more*, not less).

## Cross-cutting refusal-path audit

The phase's new doors unwind completely on every refusal leg:
`interrupt_msi_bind` frees the reserved vector inside every Err
arm and releases band + IRTE via `release_msi_route` on post-route
legs (`cap/space.rs:3420-3463` — the `placed==false` arm releases
route + vector before returning `BandExhausted`); claim teardown
(`unbind_irq_lines_for_claim`, `abi.rs:644-665`) releases the MSI
route + vector for `bound.msi` bindings and IOAPIC-masks INTx
bindings; `reap_dead_bound_interrupts` (`abi.rs:677-711`) does the
same for dead-notification bindings — both take the same teardown
order (registry evict → route release → vector free). The one
nested-hold spot (route release inside the BOUND_INTERRUPTS hold
in `reap_dead_bound_interrupts` at :702-706) orders BOUND →
SMOKE; no inverse SMOKE → BOUND path exists anywhere (the ISR's
dead-notif leg drops the registry before `quiesce_msi_route`,
`syscall/mod.rs:6105-6121`), so the partial order is consistent —
no 34-rev-class sever-by-refusal found; the only residual is
m-36-1's check-then-act window.

Lock-order note for the record: `trigger_hardware_interrupt`'s
comment "interrupt context cannot take SMOKE_MANAGER" is honored
— `quiesce_msi_route` writes the IRTE present-bit via the direct
table mapping, not the manager.

## Suite honesty

- Re-measured at the review base: **2303 passed / 0 failed / 19
  ignored** (+19 doctests) — the ≥2303 gate met exactly.
- Per-lane pin labels vs files: r36_1×10 ✓, r36_2×18 ✓, r36_3×12
  ✓, r36_5×12 ���, r36_6×4 ✓; r36_4 file=8 vs label ×7 and r36_7
  file=7 vs label ×6 — recorded at n-36-3, suite totals honest.
- Updated fixtures (r29_5 bound-tracking 420→833, r30_6
  restructured, r32_3/r33_2/r33_3 authored-cap rewrites) assert
  equal-or-more; no test weakened or deleted.
- The ledgered suite trajectory (2234 → 2242 → 2264 → 2292 →
  2246@36.5 → 2296 → 2303) is lane-merge ordering, not a
  regression — every lane's claim was true at its merge point
  and the final count is ≥ every claim.

## Diff hygiene

50 commits `fc2fa63..HEAD`; every commit's file list is in-scope
for its row (kernel arms, shared ABI twin, vmm_smoke legs, init
loader, tools runners, logs, ledger). No mass-format noise; no
`docs/ring0/` prose outside the recorded-amendments block; no
out-of-scope refactors. Force-added evidence logs per convention.

## Evidence reproduction (the greps, verbatim)

```
$ grep -n "vcpu_kick\|KICK\|consumed\|coalesced" kernel/logs/r36-1/logs/r36-1-tcg.log
283: [vmm_smoke] vcpu_kick accepted
284: [vmm_smoke] kicked run reports KICK (class 16)
285: [vmm_smoke] double vcpu_kick coalesced
286: [vmm_smoke] latched kick reports KICK once
288: [vmm_smoke] kick consumed once: nrips refusal back
290: [vmm_smoke] vcpu_kick refused on non-vcpu VM_DENIED
292: [vmm_smoke] vcpu_kick refused on dead cap VM_INVALID

$ grep -rn "marker_chains" kernel/logs/r36-2/*/intremap-*/cmd.txt
pt/intremap-1/cmd.txt:28:iter1_marker_chains=present_in_order
ptvblk/intremap-0/cmd.txt:41:iter1_marker_chains=present_in_order
ptvblk/intremap-1/cmd.txt:54:iter1_marker_chains=present_in_order

$ grep -rn "refused rc=0xffffffffffffffef\|IRTE authored" kernel/logs/r36-3/ptvblk/intremap-0/r1.log
530: [vmm_smoke] pt msi e1000 refused rc=0xffffffffffffffef
532: [vmm_smoke] pt msi vblk refused rc=0xffffffffffffffef
      (zero 'IRTE authored' under intremap=0 — r1/r2/r3)

$ grep -n "IRTE authored\|observed badges\|marker_chains" kernel/logs/r36-3/ptvblk/intremap-1/r1.log
534: [IOMMU][VT-d] IRTE authored bdf=0000:00:02.0 sid=0x10 index=255 vector=0x98 table=0x2ac0000
541: [IOMMU][VT-d] IRTE authored bdf=0000:00:03.0 sid=0x18 index=254 vector=0x99 table=0x2ac0000
     pt msi observed badges=0x0

$ grep -n "msix mc\|msix arm\|cap@0x\|observed badges" kernel/logs/r36-4/ptvblk/intremap-1/r1.log
     pt msi vblk chain cap@0x0x98:0x0x11 … 0x40:0x9
     [SYS_DEVICE_CFG]: msix mc bdf=0000:00:03.0 off=0x98 enable=1 fmask=0
     msix arm mc=0x80000000 readback=0x80018411
     pt msi observed badges=0x0

$ grep -rn "frcd\|attach_ok\|detach_at" kernel/logs/r36-6/…
     frcd=…:0x…0018 (sid 0x18 = the drained bdf)
     attach_ok drain_at=603 … detach_at=615

host suite at review base: 2303 passed / 0 failed / 19 ignored (+19 doctests)
```

## Exit recommendation

**Phase 36 may not close yet** — verdict **REVISE**. One major
(M-36-1) is a host-availability primitive whose *trigger* the
phase armed even though its components pre-date it; the protocol
says the corrective lane follows, and the fix itself is small
(an EOI-only `isr_253` stub is the minimal dampening; the parked-
present-vs-non-present shape ruling belongs to the architect). If
the architect re-dispositions M-36-1 as a boundary carry on the
DQ-25-8 record (the defect is genuinely pre-phase in origin), the
remainder of the phase — all evidence verbatim, suite at gate,
hygiene clean — closes SOUND. m-36-1 (dedupe recheck) is a
three-line fix-in-place candidate for the corrective lane; m-36-2
(MSI-cap arming) and the notes carry naturally to P37.
