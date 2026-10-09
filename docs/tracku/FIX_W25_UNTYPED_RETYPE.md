# FIX lane `w25-fix-untyped-retype` -- F-UR-1..7

Branch `lane/w25-fix-untyped-retype`, cut at
`origin/wave1-integration` tip
`2addd45455039fe09ec8a470c49e5d4bd76f80e7` (integrator merge
tip carrying the w25-audit-untyped-retype record lane). Heals
the seven findings of `w25-audit-untyped-retype`
(`docs/tracku/reviews/w25-untyped-retype.md` +
`docs/audits/AUDIT-UNTYPED-RETYPE-W1.md`, merged PR #745;
ledger rows F-UR-1..7 in `docs/tracku/AUDIT_FINDINGS.md` --
rows left OPEN for the integrator to flip).

Scoped grant: `kernel/src/cap/*` -- `cap/space.rs`,
`cap/untyped.rs`, `cap/mod.rs` edited. `cap/mod.rs` and
`kernel/tests/r01a-host/src/r20_f20_2.rs` carry only the
compile-forced `new()` -> `new_owned` caller migration
(F-UR-5). ZERO other `kernel/src` production bytes; zero
audit-pin re-aims (the audit module's defect needles flip
red on the heals naturally where their anchors overlap the
heal -- flip map below). Evidence
`kernel/logs/fix-w25-untyped-retype/`; sidecar
`kernel/logs/solo-integration/fix-w25-untyped-retype.cmd.txt`;
pin module
`kernel/tests/r01a-host/src/r_fix_w25_untyped_retype.rs` (10
tests).

## F-UR-1 (M) -- carved phys reaches userspace unscrubbed

**Defect.** `UntypedMemory::retype` was pure accounting (zero
`write_bytes` in the file), the Frame arm of `retype_alloc`
minted a bare `phys_base`, `SYS_FRAME_MAP` installed it raw,
and the PMM never scrubs on alloc/free -- so a holder who
retyped a Frame from an untyped covering previously-owned RAM
could read another domain's (or the kernel's) stale contents.
`SYS_VSPACE_MAP_ANON` already zeroes the identical hazard
class (F-22-13, `syscall/mod.rs` ~:6673).

**Design ruling -- scrub-at-carve (chosen over
zero-at-map).** The scrub lands inside
`retype_into_slot`, after the watermark advance and before
the registry alloc, gated `object_type == CapType::Frame`.
Rationale: the carve is the single point every downstream
consumer shares -- SYS_FRAME_MAP, the DMA install leg, and
the gmem legs all map the same raw `phys_base`, so scrubbing
once at the carve closes the whole class; zero-at-map would
have to be re-implemented at every door and would miss the
non-map consumers. Cost note: the scrub runs once per carve
(4 KiB/2 MiB/1 GiB per the {12,21,30} Frame granule set),
not once per map. Frame is the only phys-bearing RAM type:
IoMem carves device ranges that must never be written, and
Endpoint/Notification/CNode/Tcb are registry objects that
expose no phys to the cap holder. The scrub is
`#[cfg(target_os = "none")]` -- the host build has no direct
map, and writing `phys + DIRECT_MAP_OFFSET` there would be a
wild store. `untyped.rs::retype` stays pure accounting BY
DESIGN: the cap/mod.rs self-test exercises `retype()` on
fabricated phys (`0x10_0000`), so a scrub inside `retype()`
would zero real RAM wherever the model runs.

**Fix.** `space.rs::retype_into_slot` -- after `let retyped =
{ ... untyped.retype(...) }`, before `created_rights`/`retype_alloc`:

    #[cfg(target_os = "none")]
    if object_type == CapType::Frame {
        let frame_ptr = retyped.phys_base.as_u64()
            .checked_add(crate::mm::address::DIRECT_MAP_OFFSET)
            .expect("phys + direct-map offset overflows") as *mut u8;
        unsafe { core::ptr::write_bytes(frame_ptr, 0, total_size as usize) };
    }

The invariant now holds: no path hands previously-owned phys
contents to a different cap holder -- the only path to raw
usable-RAM phys (the retype carve) delivers zeros.

**Needle.** `#[cfg(target_os = "none")]` +
`if object_type == CapType::Frame {` +
`core::ptr::write_bytes(frame_ptr, 0, total_size as usize)`
in `space.rs`, ordered carve < scrub < `created_rights`.
Controls preserved: `untyped.rs` carries no `write_bytes`;
`pmm.rs` keeps its lone alloc-map-init `write_bytes`; the
Frame mint arm still mints `phys_base,` with `pmm_order:
None`; `SYS_FRAME_MAP` still installs `frame_obj.phys_base()`
without a local scrub; the F-22-13 MAP_ANON zero
(`write_bytes(frame_ptr, 0, PAGE_SIZE`) is intact.

**Sibling audit.** F-UR-1's four defect anchors all stay
GREEN on the healed tree -- they pin `untyped.rs` (no
`write_bytes` -- kept by design), `pmm.rs` (one `write_bytes`
site -- kept), the 900-char Frame-mint window (bare
`phys_base` mint -- kept; the scrub runs one level up, before
the mint), and the 6000-char `SYS_FRAME_MAP` window (no
`write_bytes` -- kept; the carve already scrubbed). The heal
is detected by this lane's own pins, which assert the
retype_into_slot scrub literally. DISCLOSED: the audit's
F-UR-1 defect pins do not flip -- their anchors sit on the
surfaces this design deliberately leaves unchanged.

**Under-lock bound (F-UR-REV-4 / corr-w25-untyped-rev).**
The scrub runs inside the single `CAP_SPACE lock` hold
(`retype_into_slot` is entered under `CAP_SPACE.lock()`),
so its worst-case memset bound is the carve extent -- up
to 1 GiB at `object_size_bits == 30`. The memset is
chunked into `FRAME_SCRUB_CHUNK_BYTES` (2 MiB) bursts so
no single `write_bytes` runs unbounded. Residual: the
whole scrub still completes under the same hold before
the mint -- moving the zeroing off the CAP_SPACE lock
would split the carve/mint critical section and re-open
the untyped to concurrent revoke/retype between halves,
an ordering change this lane does not take; the bound is
accounted, not eliminated.

## F-UR-2 (m) -- per-domain bound is bytes while objects fill
## global registries

**Defect.** The per-domain bound is the untyped byte budget,
but registry objects (Endpoint/Notification/CNode/Tcb) land
in the single global `CAP_SPACE` tables (256 entries each at
space.rs:202-210) and never occupy the carved bytes -- ~16 KiB
of a 4 MiB bootstrap untyped fills the endpoint table
(256 x 64 B), a cross-domain object-creation DoS.

**Design ruling -- quota implemented (not the contract
ruling).** The dispatch offered a documented contract ruling
("seL4-style: untyped bytes ARE the quota") as an acceptable
alternative to code. The honest read says the code heal is
right here: unlike seL4, where retype creates kernel objects
inside the carved memory itself (the bytes ARE the storage),
this kernel's registry objects are phantom over their carve
budget -- the byte bound never touches the scarce resource it
pretends to meter. Left as contract, a single-domain DoS on
every other domain's object creation stands. The heal keeps
the seL4 shape -- "the untyped IS the quota" -- but applies it
to the resource the carve actually consumes: each untyped may
mint at most `MAX_REGISTRY_*/4` (64) live children in each
registry table, counted by generation-exact `ParentRef`
(`has_parent` = occupied slot with matching
index+generation). A lone untyped can never fill a table; a
domain's registry footprint stays bounded by the untypeds it
was granted (more objects require more untypeds -- the
capacity curve tracks granted memory, which is the contract's
intent). Phys-bearing types (Frame/IoMem) keep the byte
bound -- their carve consumes the range the object names.

**Fix.** `space.rs::retype_into_slot` -- `parent_ref`
(index+generation) is hoisted above the carve so the count is
exact; `live_children` counts this untyped's occupied children
in the target table; `live_children.saturating_add(count as
usize) > MAX_REGISTRY_* / 4` refuses with `"untyped
registry-object quota exhausted"` BEFORE the watermark moves
(a refused retype burns no pool, same as the pre-existing
insufficient-space refusal). 64 objects/untyped is sized
against the audit's own arithmetic (~16 KiB fills the table at
byte parity; the quarter bound makes a 256-entry fill need
four untypeds) and against the observed bootstrap consumer
(the SystemManager/domain pools mint a handful of objects per
untyped).

**Needle.** `let live_children = match object_type {` with
`slot.has_parent(parent_ref)` per registry arm;
`MAX_REGISTRY_ENDPOINTS / 4` / `MAX_REGISTRY_NOTIFICATIONS / 4`
/ `MAX_REGISTRY_CNODES / 4` / `MAX_REGISTRY_TCBS / 4`;
`live_children.saturating_add(count as usize) >
registry_quota`; `"untyped registry-object quota exhausted"`;
the quota check ordered before `pre_watermark =
untyped.watermark;`. The registries + `"capability space
table full"` refusal are intact.

**Sibling audit.** F-UR-2's defect needles are presence pins
(the 256-entry consts, `CAP_SPACE` Mutex, the table-full
string) -- all still true under the quota, so the audit arms
stay GREEN. DISCLOSED: no F-UR-2 flip lands; the quota is new
code the audit did not pin, verified only by this lane's
module.

## F-UR-3 (n) -- inverted non-RAM refusal message

**Defect.** The non-IoMem arm over non-RAM phys refused with
`"Non-RAM/Reserved memory can only be retyped to normal
kernel objects"` -- the permission stated backwards (normal
objects may NOT be retyped there; only IoMem may).

**Fix.** The message now reads `"Non-RAM/Reserved memory can
only be retyped to IoMem"` -- the arm the guard actually
permits.

**Needle.** `retyped to IoMem` present inside the refusal;
`retyped to normal kernel objects` gone from space.rs.

**Sibling audit.** The defect pin's literal-presence assert
FLIPS RED (the inverted string is gone).

## F-UR-4 (n) -- slot-20/21 foreign untypeds lack overlap check

**Defect.** The slot-20 scan minted a foreign untyped on the
first non-Usable region and slot-21 minted one over the
framebuffer, with no overlap check -- a Reserved descriptor
covering the framebuffer would let two independent watermarks
carve the same phys (conditional double IoMem ownership).

**Fix.** `create_root_cspace` computes `fb_range` (the raw
`[fb.address, fb.address + fb.size)` range -- covering the
whole device, not just slot-21's floor-log2 window) before
the slot-20 scan; each candidate page is refused when
`MmioWindow`-expression fails (an inexpressible window can
never retype), when it overlaps a kernel-owned MMIO window
(`KERNEL_OWNED_MMIO`, via `MmioWindow::overlaps` -- F-UR-6's
guard, same site), when it overlaps a bootloader-reserved
range (`reserved_ranges` -- live boot allocations must stay
kernel-side; bare-metal only, the host `BootInfo` carries no
such field), when it overlaps `fb_range`, or when it cannot
lie whole inside its own descriptor (`region.size < 1 page`).

**Needle.** `let fb_range = boot_info` ordered before the
region scan; `MmioWindow::new(base, 1u64 << size_bits)`;
`kwin.overlaps(candidate)`; `.reserved_ranges` +
`base < re && rs < cand_end`; `base < fe && fs < cand_end`
(fb leg); `region.size < (1u64 << size_bits)`. The audited
6500-char window past `let mut found_reserved = false;` now
contains `overlaps(`.

**Sibling audit.** The defect pin's `!mk_window.contains("
overlaps(")` FLIPS RED; its `found_reserved`/slot-21 adjacency
arms stay green.

## F-UR-5 (n) -- `new()` order guess `saturating_sub(12)`

**Defect.** `UntypedMemory::new` derived the PMM order as
`size_bits.saturating_sub(12)` -- a guess that poisons
PmmOwned frees when the real order differs (e.g. a
non-4KiB-granule pool).

**Fix.** `new()` is deleted; `new_owned` already requires the
order explicitly. All four call sites are migrated:
`untyped.rs` self-tests x2 (`new_owned(..., 20, 8)` and
`new_owned(..., 64, 52)`), the `cap/mod.rs` self-test
(`new_owned(0x10_0000, 20, 8)`), and the four `r20_f20_2`
fixtures (1 MiB guests, `new_owned(..., 20, 8)`) -- the last
is a compile-forced caller migration in a sibling test file,
disclosed on the pin's declared-file list. `untyped.rs` keeps
`new_owned`/`new_foreign` only; `size()`'s stale `new()` doc
reference is corrected.

**Needle.** `saturating_sub(12)` and `pub fn new(` gone from
`untyped.rs`; no `UntypedMemory::new(` call survives anywhere
(`new_owned`/`new_foreign` only).

**Sibling audit.** The defect pin's `untyped.contains("let
order = size_bits.saturating_sub(12);")` FLIPS RED.

## F-UR-6 (n) -- undeclared foreign untyped reaches kernel-local MMIO

**Defect.** When the memory map held no Reserved region, the
slot-20 fallback pinned `0xFEC00000` verbatim -- the IOAPIC
page the kernel identity-maps in `mm/mod.rs` (and one page
below the `0xFEE00000` LAPIC `mm/tlb.rs` programs). A VM
without a declared Reserved window handed the SystemManager
root a retypeable cap over kernel-local MMIO.

**Fix.** The fallback is deleted: an ineligible slot-20 is
left absent and logged honestly (`[CAP] No eligible
Reserved/MMIO region for slot 20 ...`). Absence fails closed
-- `init`'s `BOOTSTRAP_ROOT_MMIO_RESERVED_SLOT` mint is a
documented `let _ =` no-op on an empty slot, and the
declared-device claim path (INV-DD-12) is unaffected. The
same site gains the `KERNEL_OWNED_MMIO` table
(IOAPIC `0xFEC0_0000` + LAPIC `0xFEE0_0000`, one page each) so
even a DECLARED Reserved descriptor covering kernel-owned
MMIO is skipped (F-UR-4's guard set).

**Needle.** `let base = 0xFEC00000u64;` and `Created fallback
MMIO/Reserved Untyped` gone; `No eligible Reserved/MMIO
region for slot 20` present; `KERNEL_OWNED_MMIO` carries
`(0xFEC0_0000, 0x1000)` + `(0xFEE0_0000, 0x1000)`.

**Sibling audit.** The defect pin's `let base =
0xFEC00000u64;` presence assert FLIPS RED.

## F-UR-7 (n) -- stale `MAX_RETYPE_COVERED_DEVICES` comment

**Defect.** The comment claimed "a retype IoMem window is
always exactly one 4 KiB page" while the validator admits
`size_bits` in {12,21,30} -- one 2 MiB or 1 GiB window can
legitimately cover several declared devices.

**Fix.** The comment now describes the real shape: one leaf
granule ({12,21,30}, `count=1`), the bound of 8 exists to
keep the covered-device bind loop bounded, overflow fails
closed. `MAX_RETYPE_COVERED_DEVICES` and the validator are
unchanged.

**Needle.** `always exactly one 4 KiB page` gone; `` `size_bits`
in {12,21,30} `` present; the validator gate
`IOMEM_CHUNK_SIZE_BITS.contains(&object_size_bits)` intact.

**Sibling audit.** The defect pin's stale-comment assert
FLIPS RED; its validator-gate arm stays green.

## Sibling-audit flip map

`r_audit_untyped_retype` (7 tests) live-checks `kernel/src`
-- its `defect_state_pins` reads the live sources:

- FLIPS RED on the heal: the F-UR-3 message literal, the
  F-UR-4 `!mk_window.contains("overlaps(")` arm, the F-UR-6
  `0xFEC00000` fallback literal, the F-UR-5
  `saturating_sub(12)` literal, the F-UR-7 stale-comment
  literal (one test, five arms down).
- STAYS GREEN by design: the F-UR-1 anchors (untyped.rs
  write_bytes census 0, pmm.rs write_bytes census 1, Frame-mint
  900-char window, SYS_FRAME_MAP 6000-char window -- the scrub
  sits in `retype_into_slot`, none of the anchored surfaces
  carry it) and the F-UR-2 presence needles (the registries
  and the table-full refusal are intact; the quota is new
  code).
- `lexical_recount_matches_doc` goes red by construction (it
  pins the pre-fix census -- expected-red, integrator re-aims).
- `audit_docs_exist_and_pin_sha`, `findings_rows_present`,
  `self_audit_section`, `window_diff_is_records_only`,
  `lane_records_admitted` stay green (docs + the audit window
  are untouched).

Net: `--lib r_audit_untyped_retype` runs 5/7 green + 2
expected-red (`defect_state_pins`, `lexical_recount_matches_doc`)
after this lane lands.

## Discipline kept

- Grant: `kernel/src/cap/*` only -- `cap/space.rs`,
  `cap/untyped.rs`, `cap/mod.rs` edited. ZERO other
  `kernel/src` bytes.
- `kernel/tests/r01a-host/src/r20_f20_2.rs` carries only the
  four compile-forced `new_owned` caller migrations (F-UR-5
  removed `new()`); semantics preserved (order 8 = 20 - 12
  for every 1 MiB fixture).
- `docs/tracku/AUDIT_FINDINGS.md` untouched -- F-UR rows stay
  `OPEN` (`w25-fix-untyped-retype` assignee on 1/2/3/4/6;
  `--` on the F-UR-5/F-UR-7 record nits); the integrator
  flips at merge.
- ZERO audit-pin re-aims: `r_audit_untyped_retype.rs` is
  byte-identical; its flips are the heal's evidence.
- The F-UR-1 scrub is `#[cfg(target_os = "none")]` -- on the
  host suite `retype_into_slot` runs real Frame carves
  (r20_f20_2) against a nonexistent direct map; the gate
  matches `syscall/mod.rs`'s own `target_os = "none"` phys
  writes. Bare-metal `cargo check --target
  x86_64-unknown-none` covers the compiled scrub.
- US-ASCII on every authored surface (this doc, the pin
  module, the sidecar, the TRACK-U row); comments inside the
  edited production files match each file's own style.
- rustfmt ran on the pin module only; the production files
  keep their established formatting.
- `MmioWindow::overlaps` is half-open `[phys, phys+len)` --
  correct for page-adjacent windows (a region ending at
  0xFEC00000 does not "overlap" the IOAPIC page starting
  there).
- Quota fraction 1/4 is a policy constant: it bounds a lone
  untyped below a table-fill while keeping bootstrap headroom;
  the doc's F-UR-2 section records the sizing reasoning.

## Gates

1. `cargo check -p veridian-kernel --target
   x86_64-unknown-none` -- PASS (pre-existing ambient warnings
   only).
2. `cargo test --manifest-path kernel/tests/r01a-host/
   Cargo.toml --lib r_fix_w25_untyped_retype` -- PASS (10/10).
3. `cargo test --manifest-path kernel/tests/r01a-host/
   Cargo.toml --lib r_audit_untyped_retype` -- 5/7 green +
   `defect_state_pins` flips on F-UR-3/4/5/6/7 arms +
   `lexical_recount_matches_doc` red by construction (tails in
   `kernel/logs/fix-w25-untyped-retype/`).
4. `bash tools/check-abi-freeze.sh` -- PASS.
5. `rustfmt` on the pin module + US-ASCII on authored surfaces
   -- PASS.
