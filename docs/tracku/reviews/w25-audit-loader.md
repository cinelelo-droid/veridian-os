# w25-audit-loader -- hostile record-only audit of `kernel/src/loader/`

Lane: `w25-audit-loader` (branch `feat/audit-loader`, base
`wave1-integration` tip `a8940050c`). RECORD-ONLY: zero production
bytes changed; findings are minted for a future fix lane. This is the
SECOND loader audit -- F-LD-1..5 (PR #735), F-LDR-1..2, and the
spawn-side F-LS-1..7 (PR #779) already landed and are NOT re-reported;
every claim below is a new mechanism verified verbatim at the pinned
base.

## Scope

Deep-walked, line by line:

* `kernel/src/loader/elf.rs` (466 lines) -- ELF64 header gates,
  program-header table bounds, per-segment vaddr/flags/copy legs,
  reserved-window check, W^X merge, entry-in-exec gate.
* `kernel/src/loader/mod.rs` (477 lines) -- PML4 mint, SystemManager
  CSpace root, vspace record, telemetry + inventory + stack + initramfs
  map legs, thread creation loop, `unwind_init_spawn`.
* `kernel/src/loader/inventory.rs` (89) + `inventory_fill.rs` (158) --
  the boot-frozen inventory page mint.
* `kernel/src/component/consumer.rs` spawn interior -- `unwind_spawn`,
  `spawn_component`, `consume_and_spawn`,
  `consume_collection_and_spawn`, `install_booted_components`,
  `teardown_booted_component`, `rollback_spawned`.
* `kernel/src/component/ustar.rs` + `collection.rs` -- the initramfs
  member and collection-frame walks feeding `load_elf`.
* Call-boundary legs consulted: `kernel/src/main.rs` (1874-1981, both
  spawn legs), `kernel/src/sched/scheduler.rs`
  `create_user_thread`/`delete_thread`, `kernel/src/mm/vmm.rs`
  `map_page` journal/`unmap_page`, `kernel/src/syscall/telemetry.rs`
  `init_telemetry_page`.

Total: 4 loader files / 1,190 lines primary + 3 component-parse files
+ call-boundary legs.

## Verdict

**0c / 0M / 2m / 3n** -- F-LD2-1..F-LD2-5, all Status `| OPEN |`, fix
lane `pending`.

### F-LD2-1 (m) -- initramfs phys window has no provenance/ownership check

`spawn_user_process` maps the BootInfo-declared initramfs phys range
into init's user vspace with only these guards
(`kernel/src/loader/mod.rs:329-341`):

```text
let len = size.checked_add(PAGE_SIZE - 1)? / PAGE_SIZE * PAGE_SIZE;
let phys_end = phys_start.checked_add(len)?;
let va_end = INITRAMFS_USER_VA.checked_add(len)?;
if phys_end <= (1u64 << 52) && va_end <= window_top { Some(len) } else { None }
```

The only phys bound is the architected width `2^52`; nothing checks
that `phys_start..phys_end` is actually the initramfs reservation and
not PMM-managed free pool or kernel-resident memory. Each page is then
installed `PRESENT|USER|NO_EXECUTE` (`mod.rs:349-360`). A BootInfo
declaring an overlapping range hands the SystemManager a read-only
alias of frames the PMM still hands out (or of kernel text/data):
their later contents leak to userspace. F-LD-1 healed the arithmetic
bounds of this same "device-supplied" value; the provenance leg of the
class is still open.

### F-LD2-2 (n) -- no user-VA lower bound: PT_LOAD can claim VA 0 (and any low VA)

Every vaddr gate in `load_elf` is upper-only. `start_vaddr >=
USER_SPACE_LIMIT` refuses (elf.rs:271-274) and `end_vaddr >
USER_SPACE_LIMIT` refuses (:277-280); `vaddr_overlaps_reserved`
(:299) covers only the high reserved bands (telemetry `0x7FFF_FF00_0000`,
inventory, `INITRAMFS_USER_VA = 0x6000_0000_0000`, stack tops
`0x7000_000x_0000`, component band `0x7FFF_FFFF_B000..F000`). A PT_LOAD
with `p_vaddr = 0` (or any low address) clears every gate and maps the
user NULL page; `e_entry = 0` inside its `PF_X` byte range arms
`entry_in_exec_segment` (:314-319) and passes the upper-only entry
gate `e_entry < USER_SPACE_LIMIT` (:448-451). Consequence class: the
process's page 0 exists -- a null-pointer bug in loaded userland reads
mapped bytes instead of faulting (fail-loud -> fail-silent), and the
conventional empty low-VA ABI region is no longer guaranteed.

### F-LD2-3 (m) -- both spawn call boundaries trust BootInfo initramfs geometry

Inside the loader, `initramfs_size` is explicitly "device-supplied"
(F-LD-1). The two call legs that BUILD the slices still trust it:

* component-manifest leg, `kernel/src/main.rs:1876-1881`:
  `(start as u64).checked_add(DIRECT_MAP_OFFSET)
  .expect("[CM] initramfs physical address overflow")` -- panic on a
  BootInfo-declared phys base; then `from_raw_parts(base, size)` with
  `size` unvalidated (no honest_len equivalent) -- an inflated size
  extends the ustar/collection parse window beyond the real archive
  into arbitrary direct-mapped phys.
* legacy leg, `kernel/src/main.rs:1958-1967`: identical
  `panic!("[KERN] initrd physical address overflow with direct map
  offset")`, and `initrd_data = from_raw_parts(direct_ptr,
  initrd_size)` becomes `elf_data` -- an inflated `initrd_size`
  extends `load_elf`'s `elf_data.len()` ground truth into non-initrd
  phys (the parser's every bound then covers bytes that were never
  the initrd).

Panic-on-untrusted-input plus an unbounded provenance-free slice --
the same class F-LD-1 healed inside the loader, still open at both
call boundaries.

### F-LD2-4 (n) -- `install_booted_components` refusal orphans live+armed components

`install_booted_components` returns `Err(set)` when a registry already
exists (`consumer.rs:152-159`). The boot caller prints
`"[CM] component registry install refused"` and drops the returned set
(`main.rs:1906-1915`) -- every component inside stays scheduled and
armed (thread, cspace root, registered vspace) but is absent from the
registry, so `booted_component_by_*` / domain teardown can never reach
it: live+armed+orphaned partial-init residue with no teardown on the
refusal arm. Unreachable today (install-once, single caller) -- latent
divergence, n-class by the F-LS-2 dead-policy precedent.

### F-LD2-5 (n) -- `find_file` compares only the ustar name field (prefix-blind)

`ustar.rs:69-74` computes `name_len` over `header[0..100]` and compares
`&header[0..name_len] == name.as_bytes()`; the ustar prefix field
`header[345..500]` is never consulted. A member stored as
`prefix="sub"` + `name="manifest.vcmf"` (i.e. `sub/manifest.vcmf`)
matches a top-level `"manifest.vcmf"` lookup; a top-level twin then
makes the archive ambiguous and `find_file` returns `None` (over-
refusal); the pin-hash gate on component ELFs contains the over-match
for code identity, but the manifest collection itself is resolved by
this same call.

## Honest negatives (verified, not findings)

* `load_elf` table/entry/file bounds: `checked_mul`/`checked_add`
  everywhere; `p_filesz > p_memsz`, `p_memsz == 0`, `p_flags == 0`,
  `phdr_size < sizeof(Phdr)` all refused; per-entry slice bounds.
* W^X strict at mint (`segment_page_flags`) and at merge
  (`merge_page_flags`); exec can never be downgraded to NX.
* Entry gate is byte-range inside a `PF_X` segment (F-LD-4), not page
  granularity; `loaded_pages` capacity checked BEFORE alloc (F-LO-1-4).
* Reserved-window check covers telemetry / inventory / initramfs /
  all `USER_STACK_TOPS` bands / the component stack band (feature
  gated) -- the single `window_top` bound on the initramfs leg is
  sufficient because band 0's base is the lowest reserved VA above
  `INITRAMFS_USER_VA`.
* `unwind_init_spawn` / `unwind_spawn` / `teardown_booted_component`
  are transaction-complete per F-LS-4 / F-COMP-1-1 conventions;
  `map_page` Err restores the pre-install tree via InstallJournal.
* `initramfs_size` exported to init is the conservative declared size;
  the over-reserved ELF window for a lying size is fail-closed.
* `init_telemetry_page` panics on OOM before the loader runs --
  `TELEMETRY_PHYS_FRAME == 0` cannot reach the map leg.
* `resolve_binary_with_pins`: pin allowlist + constant-time SHA-256;
  `walk_collection` strictly-increasing offsets, per-frame magic,
  `count`/`root_index` gates; `spawn_component` refuses any
  declared-but-unimplementable policy (F-LS-2).
* `PINNED_COMPONENT_HASHES` gate: no component reaches `load_elf` via
  the manifest path without a hash-verified ELF slice.

## Coverage / limitations

Hostile static audit only -- no dynamic repro (record-only lane).
Feature-gated legs (`component-manifest`, `r01c2-smp-migration`,
`r01b-runtime-ipc`) were read under all cfg combinations that compile
in this tree; the SMP third-thread arm and `r01b` role naming are the
same code shape. The audit treats BootInfo-supplied values and the
initrd bytes as device-supplied/untrusted, matching the F-LD-1/4/5
threat notes already in the sources.

## Recommended fix order

1. F-LD2-3 -- add an honest_len-style validated window at both
   `main.rs` legs and delete the two `.expect`/`panic!` legs on
   BootInfo geometry (panic-on-untrusted-input; widest blast radius).
2. F-LD2-1 -- check the initramfs phys range against the PMM/memory-map
   reservation before mapping it user-readable.
3. F-LD2-2 -- add a minimum user-VA bound to `load_elf` (and mirror it
   in the entry gate).
4. F-LD2-4 -- teardown the refused `Err(set)` arm.
5. F-LD2-5 -- compare `prefix/name` in `find_file` (or reject
   prefix-bearing members).

## Gates

* `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=/tmp/<iso> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib r_audit_loader2` --
  own pins green (defect pins expected-red until the fix lane).
* `bash tools/check-abi-freeze.sh` -- PASS.
* `rustfmt --edition 2021` on the own pin file only.
* Marker scan `^(<{7}|>{7}|\|{7})` empty on touched files.
* US-ASCII on every authored file.

Naming deviation, disclosed: the house pin/doc seats `r_audit_loader`
/ `w25-loader` / `## w25-audit-loader findings` are already occupied by
the first loader audit (PR #733), so this wave lands as pin
`r_audit_loader2`, doc `w25-audit-loader`, findings tag `F-LD2-N`,
ledger section `### audit-w25-loader findings`, TRACK-U row
`| audit-w25-loader |`, evidence `kernel/logs/audit-loader/`.

## Corrective addendum (corr-w25-ld2-bootinfo)

Findings closed by the corrective lane `corr-w25-ld2-bootinfo`
(branched off the `wave1-integration` tip `5a3889006` that carries
this review's merge). The findings above stand verbatim; this
section is append-only.

| id | status | closure |
| --- | --- | --- |
| F-LD2-1 | CLOSED | `loader/mod.rs` gains `declared_ramdisk_window_base` (:127-175): the BootInfo-declared `(start, size)` pair must hold a page-aligned declared span that (a) sits entirely inside the bootloader's explicit `reserved_ranges` allocation journal (union-coverage walk over `reserved_count` entries), (b) is disjoint from the declared kernel-image span, and (c) is disjoint from every frame the PMM free pool can still issue (`PMM.lock().free_list_overlaps`). `honest_len` now requires the gate inside its closure before the map leg installs `PRESENT|USER|NO_EXECUTE` into the SystemManager vspace -- a BootInfo-declared phys range overlapping PMM-managed or kernel-resident memory is refused the same absent-initramfs 0/0 shape a malformed one gets, rather than aliased user-readable. The `(1u64 << 52)` phys bound is retained as the arithmetic leg inside the same gate. |
| F-LD2-3 | CLOSED | Both spawn call boundaries now bound the BootInfo geometry before any direct-map slice exists: `initrd_len` usize-converts the declared size and requires `start + len <= u64::MAX - DIRECT_MAP_OFFSET` (the physmap top), then the same `declared_ramdisk_window_base` provenance gate supplies the direct-map base. The component-manifest leg drops `.expect("[CM] initramfs physical address overflow")` -- a refused window parses as an empty archive and reaches the `[CM] rejected reason=cm-manifest-missing` arm (the absent shape) instead of panicking; the legacy leg drops `panic!("[KERN] initrd physical address overflow with direct map offset")` -- a refused initrd window prints `[KERN] WARNING: initrd phys window refused (untrusted geometry). System will idle.` and skips the spawn. Both `from_raw_parts` slices now span provenance-gated windows only; an inflated declared size can no longer extend the ustar/`load_elf` parse window into arbitrary phys. |

Defect pins: `r_audit_loader2::defect_ld2_1` (PMM/reserved literal inside the `honest_len` window) and `r_audit_loader2::defect_ld2_3` (both BootInfo-geometry panic/expect literals and the unvalidated legacy slice gone) assert the healed state and are expected green at this lane's head (integrator re-verifies post-merge); `defect_ld2_2`/`defect_ld2_4`/`defect_ld2_5` stay armed red for the sibling corrective lane. The corr pin `r_corr_w25_ld2_bootinfo` re-derives the healed literals host-side (helper + honest_len provenance leg + both spawn-leg rewrites) and recounts the live census cells at its tip.

## Corrective addendum (corr-w25-ld2-residues)

Findings closed by the corrective lane `corr-w25-ld2-residues`
(branched off the `wave1-integration` tip `bed02437b` that
carries this review's merge). The findings above stand
verbatim; this section is append-only.

| id | status | closure |
| --- | --- | --- |
| F-LD2-2 | CLOSED | `kernel/src/loader/elf.rs` gains `MIN_USER_VA: u64 = 0x400000` (:59) -- the user-VA floor every shipped userland image links at (each `*.ld` carries `. = 0x400000`) -- joined to both `load_elf` vaddr gates: a PT_LOAD start below the floor refuses (`if start_vaddr < MIN_USER_VA`, :281) before the ceiling check, and an `e_entry` below it refuses (`if header.e_entry < MIN_USER_VA`, :466) even inside a surviving PF_X byte range. The user NULL page can no longer be armed by a `p_vaddr = 0` segment, and `e_entry = 0` no longer passes every gate. |
| F-LD2-4 | CLOSED | The `install_booted_components` refusal arm in `kernel/src/main.rs` now unwinds the armed residue instead of dropping it: `Err(returned)` runs `crate::component::consumer::rollback_spawned(&returned)` (:1945) -- the shared per-component `teardown_booted_component` loop every other consume path rides, promoted `pub(crate)` (consumer.rs:941) so the arm can reach it -- before printing `"[CM] component registry install refused"`. A refused install no longer leaves live+armed components orphaned from the registry. |
| F-LD2-5 | CLOSED | `find_file` in `kernel/src/component/ustar.rs` consults the ustar prefix field inside the name-match arm: `let prefix_len = header[345..500].iter().position(|&b| b == 0).unwrap_or(155)` (:75) and the match requires `prefix_len == 0` (:80), so a member stored as `sub/manifest.vcmf` can neither alias a top-level `"manifest.vcmf"` lookup nor duplicate-count against a real top-level twin. The frozen `if &header[0..name_len] == name.as_bytes() {` compare stands verbatim. |

Defect pins: `r_audit_loader2::defect_ld2_2` (MIN_USER_VA or
`start_vaddr < ` present), `r_audit_loader2::defect_ld2_4` (the
+-500/+200 window around the refused literal carries
`teardown`/`rollback` or no `Err(_) =>` drop arm) and
`r_audit_loader2::defect_ld2_5` (`header[345` present) assert
the healed state and are expected green at this lane's head
(integrator re-verifies post-merge). The corr pin
`r_corr_w25_ld2_residues` re-derives the healed literals
host-side (floor gates + refusal-arm unwind + prefix consult)
and recounts the live census cells at its tip.
