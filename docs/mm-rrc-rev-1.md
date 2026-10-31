# mm-rrc-rev-1 — adversarial review of the a-mm-rev-corr corrective

- **Lane:** `mm-rrc-rev-1` (`rev/mm-rrc`) — ADVERSARIAL REVIEW, not a
  corrective. Production code untouched.
- **Subject:** corrective `67c6aa59` (`corr mm-rev-1: ×1`) on
  `corr/mm-rev-1`, cut from review `514f20f2` (`rev/mm-1`); NOT merged
  to `hoplite/parion-f1e092d0`. Reviewed at `67c6aa59` (review HEAD).
- **Claim source:** `docs/a-mm-rev-corr.md`; prior findings in
  `docs/mm-rev-1.md` (R-MM-REV-1-1 minor, R-MM-REV-1-2 nit).
- **Method:** mechanism-level re-derivation from source at review HEAD
  — the diff (`git diff 514f20f2..67c6aa59`), census by `rg`, lock-order
  and boot-order enumeration — never the corrective's pin text.
  New-defect hunt against the 14 classes of `docs/audit-class-1.md`.
- **Verdict:** `findings-filed` — **0c/0M/1m/3n**. Both claimed
  closures hold at mechanism level (the stale-leaf hole is genuinely
  closed and the panic asymmetry is gone); four residual items follow.

## Findings

### R-MM-RRC-1-1 (minor) — `leaf_differs` can never observe an identical used leaf: hardware A/D bits defeat the gate

`PageTableManager::leaf_differs` (vmm.rs:1163-1172) computes
`desired = (phys & PTE_ADDR_MASK) | flags.bits()` and returns
`leaf != desired` — a verbatim bit-for-bit compare of the installed PTE
against the requested one. `map_ecam_page` requests
`PRESENT|WRITABLE|NO_CACHE|WRITE_THROUGH|NO_EXECUTE` — no `ACCESSED`
(bit 5), no `DIRTY` (bit 6); both constants exist (vmm.rs:45-46) and
are never OR'd in, in ecam.rs or by `map_page_no_flush`
(`pt.entries[pt_idx] = (phys & PTE_ADDR_MASK) | flags.bits()`).

The hardware sets PTE.A on every page walk that uses the entry (and
PTE.D on a write), irrespective of caching mode. The very first
`read_dword_phys`/`write_dword_phys` volatile access through a freshly
installed leaf sets A=1; the NEXT `map_ecam_page` call on the same page
therefore reads `leaf = desired|A(|D)` → `leaf_differs` → `true` →
re-installs the identical base PTE (clearing A/D) and pays the full
acknowledged `flush_kernel_mappings_batched` broadcast — **every**
ECAM access. The identical-leaf branch the claim advertises
("an identical re-install — the steady state for a stable MCFG window —
writes nothing and pays no shootdown") is unreachable after the first
use of each leaf.

Consequences, honestly bounded:
- Soundness is preserved — the gate fails toward invalidating, so
  R-MM-REV-1-1's closure is real; this is not a stale-translation
  hole. It is a defect of the opposite sign: the intended optimization
  is dead code, and the shipped behavior is one broadcast shootdown
  per config dword.
- Cost: at boot the target mask is initiator-only (`online_mask` is
  empty pre-SMP), so `enumerate_into`/capchain/dump traffic pays a
  local invlpg + atomic dance per access — measurable but bounded.
  Post-boot, `SYS_DEVICE_CFG` (`cap::space::device_cfg`,
  `door_msix_cap_offset`'s ≤32-hop chain walk) runs on SMP: every dword
  read broadcasts an IPI to all online tracked CPUs and spins for
  acks.
- Coupling to R-MM-RRC-1-3: because every access shoots down, every
  access can *transiently* fail (`TimedOut` on a slow/wedged acker
  inside `TLB_ACK_SPIN_LIMIT` = 2,000,000), and the door's `.ok()?`
  flattening reports that as capability-absent rather than retryable.

Reach bound: in-tree, every ECAM access after a leaf's first use —
unconditional, not hypothetical. The damage is perf/spurious-refusal,
not correctness.

Closure proposal: mask hardware-managed bits out of the comparison —
compare `(leaf & !(ACCESSED|DIRTY))` against `desired` (or OR
`ACCESSED` into `desired`) — so an already-correct leaf actually skips
the shootdown; keep the mismatch path verbatim.

### R-MM-RRC-1-2 (nit, latent) — `map_ecam_page`'s check→install→shootdown→rollback rests on ambient caller serialization, undocumented

The sequence is `leaf_differs` under `VMM.lock` → install under the
same hold → drop the guard → `flush_kernel_mappings_batched` → on
timeout re-acquire `VMM.lock` and `unmap_page_no_flush` + local
`invlpg`. Nothing inside ecam.rs serializes two callers on the same
VA: if two unserialized callers raced the same page, caller B's gate
can observe A's just-installed leaf while A's shootdown is still
in-flight and return `Ok` having skipped its own shootdown (B's CPU
may then touch the VA through a stale translation inside A's ack
window), and A's timeout rollback can unmap a leaf B legitimately
re-installed. `map_page`'s F-20-9 arm avoids exactly this by holding
`PAGE_TABLE_EDIT_LOCK` across install+shootdown+rollback; the ecam
arm deliberately drops `VMM` before the shootdown ("a remote walker
never blocks on the install") and carries no comment stating the
serialization precondition it depends on.

Reach bound (honest): nil in-tree today. Every post-boot caller enters
through `SYS_DEVICE_CFG` → `space.device_cfg` under
`CAP_SPACE.lock()` (space.rs:3347; syscall/mod.rs:6756-6778), which
serializes all door traffic globally; every other consumer
(`enumerate_into`, `read_intx_route`, `read_bar_dwords`, capchain
`probe_endpoint`, virtio `boot_selftest`) runs inside
`run_phase11a_probe` on the BSP before AP bring-up and before
`IntCtrl::init`, i.e. single-CPU. The defect shape only becomes live
if a future caller reaches `map_ecam_page` outside those two covers —
hence nit, latent.

Closure proposal: state the precondition on `map_ecam_page` ("callers
must be externally serialized — CAP_SPACE or the pre-SMP window"), or
hold `PAGE_TABLE_EDIT_LOCK` across gate+install+shootdown+rollback so
the atomicity is intrinsic.

### R-MM-RRC-1-3 (nit) — `PciError::EcamOverflow` conflates refusal with absence at three consumer shapes

`map_ecam_page` now maps every map failure — page-table OOM refusal
and shootdown timeout alike — onto `PciError::EcamOverflow`, the
variant that already means "address won't fit". Downstream consumers
flatten it differently and inconsistently:

- `read_config_dump` (ecam.rs:394-405): `Err(_) => continue` leaves
  the dword zero-filled — a failed map reads as a zeroed capability
  dword, which terminates capability walks (`next == 0`) or reads as
  a benign empty field. Capability-absent, not capability-unreadable.
- `door_msix_cap_offset` (ecam.rs:485-509): `door_cfg_read(..).ok()?`
  → `None` — a transient shootdown timeout mid-chain returns the same
  `None` as "function declares no MSI-X cap", so
  `cap::space::device_cfg` refuses the write as invalid rather than
  unreachable; a retry would succeed, but the verdict gives the caller
  no way to tell.
- `enumerate_into` propagation: one map failure aborts the whole
  enumeration — `pci::probe` fails and every downstream collector sees
  an empty topology, indistinguishable from a genuinely empty bus.
  Fail-closed and defensible, but the refusal is silent
  (serial-only log) and conflated with absence.

Note for fairness: `capchain::walk_extended_caps`'s `.ok()?` → `None`
is the *correct* conservative shape — its contract explicitly says
`None` means "capability state NOT proven absent" and the caller
marks the endpoint `Unprobed` rather than empty. The sites above lack
that distinction.

Reach bound: `EcamOverflow` from the new paths needs a page-table OOM
or a shootdown timeout — i.e. a wedged remote CPU inside the bounded
spin, or `UnsupportedCpu` (cpu index ≥ 4 — only the legacy
non-logical-topology build with a high-APIC-id BSP). Boot paths are
single-CPU and can't time out; the door path is where a transient
timeout now reads as absence.

Closure proposal: carry a distinct variant (e.g.
`PciError::EcamMapFailed`) or surface `TlbShootdownError` — anything
that keeps "we refused" separate from "the device says no".

### R-MM-RRC-1-4 (nit) — `map_mmio_region` rolls back only the failing chunk: a partial install survives `Err`

On an install error or a shootdown timeout at chunk *k*, the function
unmaps+invlpgs `batch[..n]` — the current chunk — and returns `Err`
(vmm.rs:238-258, 268-289). Pages committed by chunks *0..k-1* stay
installed. That is the C6 class ("mid-range partial installs on
`Err`") appearing inside the newly-failed code path: the caller
observes a refusal while a prefix of the region remains mapped. The
prior review folded this into the panic contract as moot ("fail-stop"
made the residue unreachable); the corrective made it reachable again
by replacing the panic with a survivable `Err`, so it now deserves its
own line.

Why only nit: the surviving leaves map exactly the requested BAR phys
with NC|WT — they are *correct* mappings, each earlier chunk having
passed its own acknowledged shootdown, and a retry's
`map_page_no_flush` re-installs them identically. The in-tree callers
are boot-only (`run_boot_test` returns, leaving the transport
unprovisioned; `register_claim_facing_virtio` skips the entry), so no
stale window is ever touched.

Closure proposal: either walk back all installed chunks on failure
(track the completed ranges and unmap+invlpg them), or promote the
comment's chunk-granularity into the public contract text so callers
know `Err` can leave a prefix mapped.

## Confirmed closures (mechanism-reproduced at review HEAD)

### R-MM-REV-1-1 — `map_ecam_page` invalidation (VERIFIED closed, residual filed)

- The gate: `leaf_differs` under `VMM.lock` consults the ACTIVE-PML4
  leaf via `inspect_page` (walks `self.pml4_phys` — the kernel
  manager's own root, correct since the direct-map upper half is
  shared by every VSpace); a real change installs via
  `map_page_no_flush` and then pays ONE acknowledged
  `flush_kernel_mappings_batched` labelled by `root_phys()` — the
  correct stale set (`shared_kernel_shootdown_targets` = all online
  tracked CPUs, not a CR3-matched subset) for the shared half.
  `root_phys` over `active_pml4()` is the right label: a door on a
  CPU running a process vspace must not mislabel kernel-half work.
  (The vacuity of the *skip* branch is R-MM-RRC-1-1 — the shootdown
  path itself is sound.)
- The timeout arm is the F-20-9 shape: `unmap_page_no_flush` (now
  `pub(crate)`, minimal visibility) + local `invlpg` +
  `Err(PciError::EcamOverflow)`, propagated by `read_dword_phys` /
  `write_dword_phys` via `?`.
- Shootdown context safety verified: `TLB_COORDINATOR` serializes
  initiators; `handle_tlb_shootdown_ipi` takes no locks (publish →
  `mov cr3,cr3` → ack), so a door caller holding `CAP_SPACE` cannot
  deadlock the ack — the IPI lands in interrupt context regardless.
  The spin is bounded (`TLB_ACK_SPIN_LIMIT`), so the failure mode is
  refusal, never a hang. Boot callers run pre-SMP where
  `online_mask` is empty → `shared_kernel_shootdown_targets` returns
  initiator-only → `local_invalidate` + no IPIs — safe before APs/IDT
  exist; the LAPIC MMIO page `current_cpu_index` reads is wired at
  `mm::init` (mm/mod.rs:175) before any ECAM use (phase-11a :1591).
  IRQ-disabled spins cannot deadlock (handler is lock-free) and at
  worst produce a bounded `TimedOut` → refusal.
- The rollback is not itself shot down remotely (local `invlpg`
  only): remote CPUs that acked the Map shootdown reloaded CR3 and
  hold no stale entry for the leaf; the only un-acked CPU is the
  wedged target the timeout itself models — the same posture the
  F-20-9 siblings carry. Consistent, noted for completeness.

### R-MM-REV-1-2 — `map_mmio_region` refusal (VERIFIED closed, residual filed)

- Signature `Result<(), &'static str>`; zero-length returns `Ok`,
  overflowed/unrepresentable ranges return `Err` instead of the old
  silent `return`; install failure rolls `batch[..n]` back and
  refuses; shootdown timeout does the same with the verbatim refusal
  text. No `.expect` remains in the body — parity with `map_page`'s
  F-20-9 arm (single-leaf vs chunk-granular; the granularity gap is
  R-MM-RRC-1-4).
- Caller census re-derived: exactly two call sites —
  `virtio/boot_selftest.rs:114` (`is_err() → return`, transport
  unprovisioned, documented in-line) and `:420` (`is_err() →
  continue`, entry skipped). No other caller, no feature-gated third
  site: `rg 'map_mmio_region' kernel/src` shows the definition plus
  these two. Both handle the result without panic.

### Census — `map_page_no_flush` sites (VERIFIED: exactly 8)

Re-derived by `rg -n '\.map_page_no_flush\(' kernel/src`: mm/mod.rs:175
(LAPIC) + :180 (IOAPIC) + :334 (HPET, cfg `r02b-i3af0-hpet`|
`r02b-i3af0w-pm-timer`), vmm.rs:240 (`map_mmio_region` chunk install),
vmm.rs:642 (`map_page` arm), ecam.rs:319, iommu/intel_vtd.rs:1679,
iommu/amd_vi.rs:565. Each carries its invalidation contract:
map_page → `flush_vspace_invalidations_batched` + rollback;
map_mmio_region → per-chunk `flush_kernel_mappings_batched` +
per-chunk rollback; the three mm/mod.rs installs are pre-SMP boot
windows (fresh VA, no stale translation possible — LAPIC precedes
every `current_cpu_index` reader); both IOMMU sites run a per-page
local `invlpg` under F-IOMMU-1-15's only-the-mapping-core argument;
ecam → gated acknowledged broadcast. The pinned count of 8 is exact.

### Recount (VERIFIED)

`kernel/src`: 246 `.rs` files / 148,352 LoC / 574 lexical unsafe lines
(`unsafe fn`|`unsafe {`|`unsafe impl` per the 42.2 convention) / 138
`asm!` lines — matches `docs/ring0/R0_14_TCB_STATEMENT.md` and the
re-aimed cells ((246, 148_352, 574, 138)); delta vs the review-HEAD
cell 148,238/571/135 = +114 LoC, +3 unsafe, +3 asm, all in the touched
functions.

### Re-aimed pins (VERIFIED: equal-or-greater)

The corrective's re-aims are disjunct admits — e.g.
`last == Some("pub mod r_mm_rev1;")` and
`last_row.starts_with("| a-mm-rev-corr |")` added as `||` arms with
`// Re-aim (a-mm-rev-corr)` markers (74 last-mod sites, 109 last-row /
successor-family sites enumerated by `rg`, spot-verified non-vacuous
in r42_6.rs, r_u32.rs, r_fp_rev1.rs, r_g22_r1_corr.rs, r_g19.rs,
r_g21.rs, r_mm_corr1.rs, r_g22_r2_corr_rev1.rs, r_shared_rev1.rs,
r_llm_audit1.rs, r_boot_audit1.rs, r_ulib_audit1.rs — every one keeps
its original check and adds the successor). No whitelist widened, no
check weakened: the suite is green at review HEAD with `r_mm_rev1`
still the lib.rs END mod, so the admitted-but-absent disjuncts are
dormant, not broken. `r_pci_audit1`'s A-4 admits the `map_err`
refusal — OOM still refuses, now as `Err` not panic.

### ABI freeze (VERIFIED)

`tools/check-abi-freeze.sh` PASS at review HEAD — the frozen dispatch
surface is identical to `conformance/abi-freeze-1.0.manifest.txt`.
Neither `map_ecam_page` nor `map_mmio_region` participates in the §8
frozen row set; no dispatch body drifted, no §13 row required. Tail in
the sidecar.

## New-defects scan (14 classes, on the corrective diff)

C1 — n/a shape (no fast/slow path split added). C2 — census complete
(8 sites re-derived; the pin's needles match the live sites). C3 — no
staged-vs-dispatch drift. C4 — no sentinel packing. C5 — no
`try_lock`. **C6 — filed** (R-MM-RRC-1-4, chunk-granular rollback).
C7 — `MMIO_SHOOTDOWN_CHUNK`, `PTE_ADDR_MASK` named; no new literals.
C8 — `config_phys` bounds offset/alignment and checked-adds the BDF
fold; **carried note**: `map_ecam_page`'s `page_phys + DIRECT_MAP_OFFSET`
is an unchecked add where the read path `checked_add`s — a phys ≥ 2^47
(MCFG base, firmware-derived) wraps to a low canonical VA and installs
an inert no-USER leaf while the read refuses — pre-existing arithmetic
(identical pre-corrective), latent on real firmware. C9 — same site;
`page.checked_add(PAGE_SIZE)` inside the loop is now refusal-shaped.
C10 — my pins assert live text (see module); the corrective's census
pin was executed against the re-derived count. **C11 — filed**
(R-MM-RRC-1-3, `.ok()?`-minted absence). C12 — `let _ =
vmm.unmap_page_no_flush(virt)` is a rollback-class discard (leaf
absent is unreachable in-tree under serialization; at most a second
unmap of an already-absent leaf). **C13/C14 — filed** (R-MM-RRC-1-1:
the gate's A/D asymmetry makes the documented steady-state unreachable
— code/doc drift on the claim's own words; and R-MM-RRC-1-2's
undocumented serialization precondition is the latent ordering shape).

## Pin re-aims

`pub mod r_mm_rrc_rev1;` at lib.rs END and the `| mm-rrc-rev-1 |`
ledger row trip the standing last-mod, last-row and successor-family
pins; each admits the successor marked `// Re-aim (mm-rrc-rev-1)` —
equal-or-greater (`||` disjuncts; nothing weakened, no whitelist
widened, the recount cells untouched since kernel/src did not change).

## Artifacts

- Report: `docs/mm-rrc-rev-1.md` (this file)
- Host pins: `kernel/tests/r01a-host/src/r_mm_rrc_rev1.rs`
  (+ `pub mod r_mm_rrc_rev1;` at lib.rs END)
- Sidecar: `kernel/logs/solo-integration/mm-rrc-rev-1.cmd.txt`
- Ledger row: `| mm-rrc-rev-1 |` at END of `TRACK-U-NATIVE-USERLAND.md`
- Commit: `rev mm-rrc: ×4` on `rev/mm-rrc` (push only — no PR)
