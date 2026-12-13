# Lane 7 (Security) — review of Lane 6 SYS_RETYPE provenance fix `5c1e9428b`

Reviewed against checklist `c46acb7b1`
(`2026-12-13-lane7-wave48-sys-retype-ram-check-review-checklist.md`).
Diff read in full (4 files, +274/−15), construction sites and both
predicate callers enumerated in the lane6 tree, boot log
`boot47-out4` hash re-verified
(`6477e29f…af0`, 301 lines, matches evidence doc `56f7d39a1`).
Host tests not re-run by reviewer; author-reported filtered 5/0.

## Verdict: APPROVE shape, REQUEST CHANGES before sign-off

The fix is the checklist's preferred shape and no reject-on-sight
item is present. R1 is not signed off until the three required
items below land; none requires redesign.

## What is right

- **Provenance on the object at mint.** `UntypedMemory.device`
  (private, no setter) set only by `new_device` at the three
  hand mints (slot 20, fallback `0xFEC0_0000`, framebuffer);
  PMM allocations (bootstrap, frame, agent-memory) use `new`.
  Copy/mint/IPC deposit derive caps by `object_ref`, so
  provenance follows the object (N19 shape correct). Nested
  Untyped retype still rejected by `validate_retype_request`.
- **Belt and braces, correctly ordered.** Provenance gate first
  (device→IoMem only, RAM→never IoMem), then the address
  predicate still partitions: normal requires RAM, IoMem
  requires non-RAM. Refusals precede watermark advance
  (atomic for these doors, §2.5).
- **Deny-wins predicate.** `ram_range_is_pmm_owned` is pure and
  table-tested: contained in `Usable|BootloaderReclaimable`,
  any other-label or reserved/kernel overlap refuses,
  `AcpiReclaimable` stays non-RAM, sub-1 MiB/zero/overflow
  refuse, wrapping region ends deny. Regions array is sized to
  `MAX_MEMORY_MAP_ENTRIES` (256) and reserved array to 24+1,
  so no truncation/panic path today.
- **Map door consistent.** `SYS_VSPACE_MAP_FRAME` uses the same
  predicate for Frame-vs-IoMem and cacheability (§5.6). Frame/
  IoMem caps are minted only in `retype_into_slot`, so no
  second mint path bypasses provenance.
- **Timing.** `mm::init` (PMM init + reclaim, reservation
  self-tests) runs at `main.rs:832`, root cspace creation via
  loader later; a RAM untyped can only contain PMM frames, so
  pre-reclaim retype into reclaimable frames is unreachable
  through provenance even though the predicate alone would
  classify the label RAM (N9 argument holds, unpinned).
- **Boot evidence honest.** Past `[init-tx/rx] bootstrap IPC
  endpoint ready`, no Non-RAM refusal, post-reclaim reservation
  self-test passed in-log, exit 124 recorded as timeout.
  BOOTED past bootstrap; not interactively validated.

## Required before sign-off

1. **Name the slot-20 authority delta — the commit message is
   wrong.** "Slot20/21 classification unchanged" is false for
   slot 20's *identity*: skipping `BootloaderReclaimable`
   changed the selected region in the observed boot from phys
   `0x0` (out3) to phys `0x800000` (out4). The init-root holder
   lost IoMem reach to the old page and gained IoMem reach to
   a page it could not previously name (§2.6/§5.2). Direction
   is defensible (old page was reclaimable RAM mislabelled
   device; IoMem over it was the bug), but it must be named,
   and the serial line must log the region **kind** — today
   neither reviewer nor operator can tell from the log whether
   `0x800000` is Reserved, AcpiReclaimable, KernelAndModules,
   or Mmio. Selection still accepts any non-Usable/
   non-reclaimable kind, so on another firmware map slot 20
   can hand IoMem over ACPI tables or the kernel image base.
   Restrict selection to `Mmio|Reserved` (fallback already
   exists) or write the argument for the wider set.
2. **Negative-table rows still missing as tests.** Unit table
   covers predicate rows N1–N6, N8, N10, N11, N15, N16, N20.
   Missing: N7 (slot-20 per label), N9 (pre-reclaim, pin the
   provenance argument), N12 (IoMem from RAM, both
   provenances — currently source-pin only), N13/N14
   (Frame-from-device, map-door confusion + cacheability),
   N17 (refusal atomicity/watermark), N19 (derived-cap
   forgery). Init's guest validation exercises slot20→Frame
   refusal and →IoMem success, but its prints are framebuffer,
   not serial — not evidence. Checklist §4/§6 makes these must.
3. **Construction-site census.** Pin counts `new_device` ×3 in
   the root window but does not enumerate RAM `new` sites
   (3 in `create_root_cspace`, rest tests) nor fail if a new
   unclassified site appears elsewhere (§3 preferred-shape
   review point).

## Residuals recorded, not blockers

- Predicate deny set (`reserved_ranges` + kernel image) is
  narrower than PMM's reservation set (kernel window tail,
  stack, initrd/initramfs). Safe today because provenance
  bounds retype targets to PMM frames and frame caps have no
  other mint path; if either changes, predicate must grow the
  full deny set or become a PMM-span registry.
- Framebuffer untyped size rounds up to power of two: IoMem
  reach beyond fb size within the rounded span. Pre-existing,
  not a delta of this fix.
- Error string still reads backwards ("Non-RAM/Reserved memory
  can only be retyped to normal kernel objects"); flip with
  fixtures deliberately (§5.8).
- Watermark alignment arithmetic in `retype_into_slot` remains
  unchecked (pre-existing; bounded by validated size_bits and
  watermark ≤ untyped size, but N15 asked for checked).

## Authority delta, as reviewed

Intended: normal-object retype from PMM-owned reclaimed RAM
now succeeds for any holder of a PMM-backed untyped (init
bootstrap, frame, agent-memory) — holder-agnostic, as the
predicate always was. Removed: IoMem over reclaimed RAM via
slot 20. Changed: slot-20 target identity (item 1). No DMA/
IOMMU eligibility change; `verify_reservations` passed
pre/post reclaim in the boot log. No new syscall, no rights
increase on any cap.
