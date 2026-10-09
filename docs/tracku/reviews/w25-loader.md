# w25-audit-loader -- kernel loader / component-spawn hostile audit

Branch `lane/w25-audit-loader` -- pinned at wave1/integration tip
`a98ea2543d233031a58caedf7c68d1422f0129c7` (merge base; the lane's authored
window above it is records-only).
RECORD-ONLY lane: zero production edits; findings recorded, not healed.

## Scope

Kernel-side loader + component-spawn surface: ELF parsing, manifest parse +
validate, collection/ustar framing, pinned-hash resolution, spawn-time VSpace /
CSpace / inventory staging, canonical serializers, lifecycle delta, policy and
update-assessment helpers. 62 files / 18,981 lines under
`kernel/src/loader/` + `kernel/src/component/` (nested `tests.rs` submodules
included in the census).

| set | files | lines |
|-----|------:|------:|
| kernel/src/loader/* | 4 | 931 |
| kernel/src/component/{collection,consumer,ustar,validator,mod}.rs | 5 | 2402 |
| kernel/src/component/parse/* | 4 | 3039 |
| kernel/src/component/types/* | 21 | 5667 |
| kernel/src/component/validate/* | 8 | 1977 |
| kernel/src/component/canonical/* | 12 | 2534 |
| kernel/src/component/lifecycle/* | 2 | 1355 |
| kernel/src/component/policy/* | 1 | 205 |
| kernel/src/component/update_assessment/* | 5 | 871 |
| **total** | **62** | **18981** |

Callers: `main.rs:1689-1775` -- `component-manifest` feature arm feeds
`ustar::find_file(initramfs,"manifest.vcmf")` into
`consumer::consume_collection_and_spawn`; legacy arm calls
`loader::spawn_user_process(initrd_data, None, initramfs_info)`.
`platform/broker/*`, `platform/query.rs`, `platform/wiring.rs` consume the
parsed declarations; spawn entry points audited to `tcb.rs` /
`scheduler::create_user_thread`.

## Method

Every file under scope read line-by-line (nested `tests.rs` included as code,
not as evidence). The userland twin of this surface (`init/src/loader.rs`,
`init/src/tar.rs`, `bootloader/src/main.rs`) is carried: F-BOOT-1, F-ELF-1,
F-SPAWN-1, F-SPAWN-2, F-TAR-1, F-VIRTIO-1 are MERGED @27978c05b
(w25-loader-harden) and are NOT re-reported. Kernel-side heals F-LO-1-1..7,
F-COMP-*, F-CS-*, F-VD-*, F-MG2-*, F-HA20-*, F-CVU-REV-*, F-BDB-REV-1 are
verified present and not re-reported. Arithmetic, bounds, unsafe blocks,
expect/unwrap sites, flag computation, error-path ordering, and trust-boundary
fields were walked end to end.

## Lexical totals (62 files)

`unsafe {` 10 | `.unwrap()` 281 | `.expect(` 37 | `panic!` 40 | `unreachable!` 2
| `checked_add` 38 | `checked_sub` 2 | `checked_mul` 9 | `wrapping_` 2 |
`saturating_` 53 | ` as u64` 25 | ` as u32` 50 | ` as u16` 111 | ` as usize`
247 | ` as u8` 24 | `copy_nonoverlapping` 2 | `read_unaligned` 3 |
`copy_from_slice` 30 | `from_utf8` 19 | `map_page` 10 | `let _ =` 10 |
`.get(` 96. All 10 `unsafe {}` sites audited: header/phdr `read_unaligned`
(elf.rs:167,232-234) are post-bounds-check; `copy_nonoverlapping` (elf.rs:354,
395) bounded by `filesz <= memsz` + `entry_end <= elf_data.len()`; `write_bytes`
(inventory.rs:38, mod.rs:67,105,121) zero/fill owned frames at `InventoryPage`/
page size. The bulk of `.unwrap()`/`.expect(` sits in `#[cfg(test)]` code or on
validated-type invariants (ASCII UTF-8 after charset validation); production
panic sites are enumerated below.

## Findings

| id | severity | claim | evidence | verdict |
|----|----------|-------|----------|---------|
| F-LD-1 | low (n, P3) | Initramfs map leg: `(size as usize + PAGE_SIZE - 1) / PAGE_SIZE` wraps on `initramfs_size > usize::MAX - 4095` -> maps ~0 pages while `initramfs_user_va` is still exported (init reads an unmapped window -> user #PF); for huge-but-nonwrapping sizes the `map_page(..).expect("Failed to map initramfs page")` loop runs until PMM OOM -> boot panic. `initramfs_size` is a BootInfo-declared field trusted to shape an unbounded map loop; the ELF-side reserved window uses `saturating_add` rounding (elf.rs:87-91) while this leg wraps -- asymmetric treatment of the same untrusted field. | kernel/src/loader/mod.rs:187 (pages), :192-208 (loop + expects at :201,:204,:207) | CONFIRMED (record-only; boot-time availability, cross-boundary field) |
| F-LD-2 | low (n, P3) | Initramfs and inventory user windows are R+X: `tar_flags = PRESENT | USER` and inventory map `PRESENT | USER` omit `NO_EXECUTE`, deviating from the tree's own n-WAVE5-4 convention (read-only user data must be NX -- the telemetry map carries it, mod.rs:157). Executable-data staging windows inside the roottask VSpace; no primitive beyond the roottask image's own authority since the image is already self-trusted code, but the invariant "writable-vs-executable separation" is unevenly applied across sibling maps in the same function. | kernel/src/loader/mod.rs:192; kernel/src/loader/inventory.rs:45-46 | CONFIRMED (record-only; convention deviation) |
| F-LD-3 | low (n, P4) | `spawn_component` hands `STACK_TOP` (0x7FFF_FFFF_F000, %16 == 0) verbatim as the component's initial RSP, while the roottask path subtracts 8 to meet the SysV entry invariant (`stack_top.0 - 8`, "ABI expects RSP % 16 == 8 on function entry"). `CpuContext::new_user` stores `rsp: stack_top` verbatim, so manifest-spawned components enter with a misaligned ABI stack frame. | kernel/src/component/consumer.rs:655 (:474 STACK_TOP); kernel/src/loader/mod.rs:259; kernel/src/sched/tcb.rs:209 | CONFIRMED (record-only; user-visible ABI deviation) |
| F-LD-4 | low (n, P4) | PT_LOAD `p_flags = 0` maps user-readable (segment_page_flags returns `USER | PRESENT | NO_EXECUTE` for flags==0, a documented F-LO-1-8 widening of ELF "no access"); `e_entry` is validated only as "inside a page already loaded" (page-granular) -- an entry into an NX page, a W page, or the alignment-slack zero region before `p_vaddr` is accepted and only faults at first fetch. Fail-closed, spec-deviation class. | kernel/src/loader/elf.rs:113-127 (:120-123), :405-424 | CONFIRMED (record-only; availability) |
| F-LD-5 | low (n, SUSPECT) | `.expect` panic-on-alloc/map sites inside `load_elf` (remap :329, frame alloc :347, map :360) are reachable while parsing unauthenticated initrd bytes on the roottask path (no hash pin, unlike the pinned-component path). Panic class is F-SYS2-4-shaped; mechanism CONFIRMED but the trigger needs genuine physmem exhaustion inside the 512-pages-per-segment bound rather than a pure input value -> SUSPECT. | kernel/src/loader/elf.rs:329-330,347-348,360-361 | SUSPECT (record-only) |

## Checked-and-clean surfaces (honest negatives)

- **ELF header gate** (elf.rs:184-214): magic/class/data/version/type, `dyn`
  reject, `e_ehsize`/`e_phnum`/`e_shnum`/`sh_size` rejects, offset+size bound
  before any deref. F-LO-1-7 verified.
- **phdr arithmetic** (elf.rs:216-260): `entry_end` checked-add vs
  `elf_data.len()`; `vaddr + filesz`/`vaddr + memsz` wrap -> None; `filesz >
  memsz` -> None (F-LO-1-6); `p_align > 4096` and non-power-of-two reject.
- **Reserved-range overlap** (elf.rs:41-107): `vaddr_in_user` +
  `vaddr_overlaps_reserved` cover the guard band, telemetry 0x7FFF_FF00_0000,
  inventory, initramfs window (initramfs_size-rounded, saturating), user stack
  bands (0x7000_0000_0000..3 tops), consumer STACK_TOP band, per-CPU kernel
  stacks, per-segment bounds for both page-aligned and natural-alignment legs.
  F-LO-1-1/3 verified.
- **Segment build** (elf.rs:262-403): bound-before-alloc (F-LO-1-4),
  merge_page_flags W^X deny (F-LO-1-2), 512 pages/segment cap, existing-mapping
  overlap detection, filesz copy bounded by `elf_data` slice.
- **Entry gate** (elf.rs:405-424): entry must land inside a mapped page
  (F-LO-1-5); alignment/output aligned (mod.rs:139-142).
- **`spawn_user_process` ordering** (mod.rs:80-270): PML4 alloc+zero+upper-256
  copy; ELF load before any user-visible map; telemetry NX; `map_user_stack`
  4x4KiB frames under a single PMM lock, NX|USER, checked_sub on vaddrs;
  `create_root_cspace(SystemManager)` is the documented widest profile
  (ADR-0005) handed only to the roottask; `register_vspace_record` gen-0;
  `create_user_thread` per top with -8 ABI fix.
- **`walk_collection`** (collection.rs): "VCMC" magic, count 1..=32 = array
  bound, `abi == COMPONENT_ABI_V1`, `root_index != 0` reject (frame0 must be
  RootTask), strictly-increasing LE offset table with checked bounds, each
  frame >= 6 bytes + VCMF magic.
- **`ustar::find_file`** (ustar.rs:40-118): 512-header walk, `ustar\0` magic,
  `parse_octal` checked_mul/add, `data_off + size` checked vs `archive.len()`
  (so `size + 511` in the padding step can never wrap -- size <= len - 512),
  regular-file gate, name exact-match, first-match-wins, `off + padded`
  checked_add terminates the walk.
- **Text manifest parser** (parse/parser.rs, 2625 lines): hard caps 32768B
  source / 1024B line / 32 statements; line-oriented scanner with CRLF
  handling; `manifest_version` must be first statement; arrays bounded per
  field (provided 8 / required 8 / caps 16); duplicate-field bitmask; strict
  value grammar (no escapes, no literal strings, no inline tables, no dotted
  keys); integer accumulation via `checked_mul(10).checked_add(d)` per digit
  with located overflow; all SourceLocation math saturating; `#![forbid(unsafe_code)]`.
- **Types**: `ComponentId` segments `[a-z0-9-]` dot-separated <= 128;
  `NativeSymbol` `[A-Za-z_][A-Za-z0-9_]*` <= 64 -- no `/` or `.` so the
  USTAR entrypoint lookup cannot traverse the archive; `LinuxExecutable` <= 192
  bounded; `DisplayName` <= 96 with control/line-break rejection; version
  `u32` triad + prerelease <= 32 ASCII. All `as_str()` unwraps ride on
  validated-ASCII invariants.
- **validate/**: bounded `Option` entry arrays with index<len gets;
  self-dependency, intra-component dedup, provided-vs-required disjointness,
  service-op binding checks; `capability_request_to_rights` outputs are a
  subset of `RIGHTS_READ | RIGHTS_WRITE` (no widen on mint).
- **consumer preflight/spawn** (consumer.rs:927-1440): PREFLIGHT validates +
  pin-verifies + dedups all frames into `seen_names[32]` (count already <= 32
  from walk_collection) before any spawn; `root_count == 1` enforced;
  `validate_component_count`; SHA-256 pin via `resolve_binary_with_pins` (V3
  Native only, ustar find_file by entrypoint, constant-time
  `verify_hash_match`); `unwind_spawn` frees unmapped frames -> destroys vspace
  (reclaiming mapped frames) -> destroys cspace handle; `rollback_spawned`
  unwinds earlier components on any Err; stack frames alloc-under-one-PMM-lock
  then map; PMM OOM -> Err(InternalInvariant), never panic; generation is
  re-derived on teardown (F-MEM-REV-1-4 pattern). `consume_and_spawn`
  single-component helper is dead code today (comment-documented, no callers)
  -- recorded, no defect.
- **inventory_fill**: pure DeviceTree->InventoryPage serialization; compile-time
  capacity asserts; overflow bumps `dropped_*` counters and `resolve()` fails
  closed.
- **canonical/update_assessment/lifecycle/policy**: fixed-buffer serializers
  and pure comparisons; length-prefix arithmetic bounded by type invariants;
  `#![forbid(unsafe_code)]` on lifecycle/canonical/policy/parse roots.
- **Unsafe audit**: all 10 `unsafe {}` sites enumerated above; every
  `read_unaligned`/`copy_nonoverlapping` is downstream of bounds+size checks;
  `write_bytes` targets owned frames.

## Self-audit

10 verdicts re-drawn at random from the rows above -- 0 downgrades; all
file:line cites re-verified against the lane tree (mod.rs:187,192,201,204,207;
inventory.rs:38,45-46; consumer.rs:474,578,655; tcb.rs:209; ustar.rs offset
loop; collection.rs bounds). No carried finding re-reported; F-LO-1-* heals
confirmed in place.

## Records

Pin module: `kernel/tests/r01a-host/src/r_audit_loader.rs` (self-verifying
census + defect-state pins). TRACK-U row appended (END). Logs under
`kernel/logs/w25-audit-loader/`; sidecar `kernel/logs/solo-integration/w25-audit-loader.cmd.txt`.
