# INIT-R1-CORR — corrective for R-INIT-REV-1-1 (unchecked BootInfo-derived adds in `mm`)

Lane: `init-r1-corr` · branch `corr/init-r1` · one commit
`init r1 corr: ×N` · cut from `hoplite/parion-f1e092d0` at tip
`d47a53dc` (post-u31 merge). Subject: the init-rev-1 discharge
(`docs/init-rev-1.md`) — `calculate_total_physical`
(`kernel/src/mm/mod.rs`) kept two UNCHECKED `+` on the same
crafted-BootInfo input class that pmm's region-end sites handle
with `checked_add`, ordered BEFORE them on the same path. A
wrapping `start + size` under-maps the direct map —
availability-bound, not the pmm under-reservation class — but
the arithmetic must be honest. Writes: `kernel/src/mm/mod.rs` +
`kernel/src/mm/pmm.rs` (the conversions + the census comment —
the ONLY kernel/src change), host pins
`kernel/tests/r01a-host/src/r_init_r1_corr.rs` (+`pub mod
r_init_r1_corr;` at lib.rs END), this report, the sidecar, the
`| init-r1-corr |` row at U-ledger END, and equal-or-greater
re-aim repairs in `kernel/tests`.

## R-INIT-REV-1-1 (nit → FIXED)

The review found `calculate_total_physical` summing
`region.start + region.size` and rounding `max_addr` up via
`max_addr + (1 << 30) - 1` — both unchecked on values the
bootloader delivers verbatim (`BootInfo::is_valid` bounds the
framebuffer arm and field presence but never the region fields).
Both now ride the file's sibling refusal idiom:

```rust
let end = region.start.checked_add(region.size)
    .expect("[MM] region end overflow — refusing to boot (R-INIT-REV-1-1 fail-closed)");
let gib = (max_addr.checked_add((1 << 30) - 1)
    .expect("[MM] total-physical round-up overflow — refusing to boot (R-INIT-REV-1-1 fail-closed)")
    >> 30).max(1);
```

Refusal semantics match the pmm precedent exactly — `.expect`
with the `R-INIT-REV-1-1 fail-closed` marker: boot halts on a
crafted wrap rather than mapping a truncated window.

## CENSUS — every unchecked `+` on BootInfo-derived values

Scope: `init/src` + `kernel/src/mm`. A `+` is in the
crafted-input class iff an operand is loaded from (or one-step
derived from — clip/mask) a `BootInfo` field and a crafted value
can wrap it.

### Closed this lane (crafted-input class — 8 sites)

| Site | Add | Conversion |
|---|---|---|
| `mm/mod.rs` `calculate_total_physical` (~:363) | `region.start + region.size` | `checked_add` + `[MM] region end overflow` fail-closed |
| `mm/mod.rs` same fn (~:372) | `max_addr + (1 << 30) - 1` | `checked_add` + `[MM] total-physical round-up overflow` fail-closed |
| `mm/mod.rs` `mm::init` (~:118) | `initrd_start + initrd_size` reserve arm | `checked_add` + `[MM] initrd end overflow` fail-closed |
| `mm/mod.rs` `mm::init` (~:125) | `initramfs_start + initramfs_size` reserve arm | `checked_add` + `[MM] initramfs end overflow` fail-closed |
| `pmm.rs` (~:456) | `region_start + (PAGE_SIZE - 1)` align round-up | `checked_add` + `[PMM] region-start align overflow` fail-closed |
| `pmm.rs` (~:475) | `raw_end + (PAGE_SIZE - 1)` reservation round-up | `checked_add` + `[PMM] reservation end overflow` fail-closed |
| `pmm.rs` `add_region` (~:554, ~:568) | `start + size` free-block end, ×2 | `checked_add` + `[PMM] free-block end overflow` fail-closed |

The `add_region` pair was reachable beyond the init path:
phase-2 `import_above_identity_window` passes `window_hi =
u64::MAX`, so a crafted `start + size` wraps inside a kernel
caller's own bound arithmetic — the review's "availability-bound"
qualification was about the *downstream* bound, not the add.

### Documented, not converted (constants / upstream-bounded / internal)

| Site | Why it stands |
|---|---|
| `mm/mod.rs` :85 `stack_top - stack_size` | the ONE BootInfo-derived **subtraction** — out of this `+` census's scope; named residual (a crafted `stack_size > stack_top` underflows the boot-stack reservation — availability-bound, flagged for the architect) |
| `mm/mod.rs` :192-193 `fb_start + i*4096` (+ `DIRECT_MAP_OFFSET`) | `is_valid`'s fb arm already bounds `address + size <= 2^47` via `checked_add`; `i < page_count` bounded by the checked `fb_size.checked_add(4095)` |
| `pmm.rs` :198 `order as u64 + PAGE_SHIFT` | order ≤ MAX_ORDER internal bound |
| `pmm.rs` :221 `phys + DIRECT_MAP_OFFSET` | phys is an allocator-internal frame, entry-bounded |
| `pmm.rs` :259-262 CPUID cache `+1`s | hardware `cpuid` output on 10/12-bit masks — wrap-impossible |
| `pmm.rs` :359 `kernel_end_phys_raw + PAGE_SIZE - 1` | linker-symbol derived (`__kernel_end`), already deliberately `wrapping_*` — constant class, not BootInfo |
| `pmm.rs` :481/:495/:532/:577/:786 `+=` counters | counters over already-bounded ranges — internal transitive |
| `pmm.rs` :578 `start += size` | checked-adjacent — the `start + size <= end` bound was proven by the checked_add two lines above on the same iteration |
| `pmm.rs` :596/:639/:643/:738/:747/:764/:775/:828/:856/:893/:903/:917 | allocator-internal buddy/order/color/frame math on kernel-computed operands — no BootInfo field flows in |

### Boundary notes

* `init/src` carries **no** BootInfo-field arithmetic — the
  initramfs span arrives kernel-delivered through `_start` args;
  the init crate never reads BootInfo fields itself.
* `init/src/tar.rs` span adds (`data_start + size`,
  `offset + …`) index archive **content** — a crafted-*image*
  input class, not the crafted-*BootInfo* class this finding
  owns; documented, deliberately untouched.
* All eight conversions use the sibling `.expect("…— refusing to
  boot (R-INIT-REV-1-1 fail-closed)")` idiom — the file's
  convention for a boot-path refusal; no return type changed, no
  clamp was needed anywhere (every site's caller tolerates the
  boot halt).

## Evidence

* host suite: `cd /tmp && RUST_MIN_STACK=16777216 cargo test
  --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` —
  verbatim tail in the sidecar.
* `tools/check-abi-freeze.sh` — **PASS** (shared/ byte-identical,
  zero wire change).
* `cargo check -p veridian-kernel` — clean (warnings pre-existing).
* `kernel/tests/r01a-host/src/r_init_r1_corr.rs` — 8 tests:
  closed-form asserts on both finding sites + every census
  conversion, documented-residual holds, zero-wire census, own
  artifacts, re-aim census, recount cell.
* `r_init_rev1.rs` re-aimed at equal-or-greater — its
  residual-*presence* asserts flipped to assert the closed forms
  (the review's own comment: "a later fix closes it by deleting
  this assert").

## Re-aims at equal-or-greater (`Re-aim (init-r1-corr)` markers)

* 14 SUCCESSORS unions +1 member +1 size → 51/70/63/61/58/57/49/
  48/53/54/53/47/64/66; 16 FAMILIES unions +1 row member;
  `r_llm_audit1` LAST_OK `[&str; 46]` → 47; the pw2r nine-file
  census re-derived `[69,62,60,57,56,53,63,65,52]` →
  `[70,63,61,58,57,54,64,66,53]` (usize mirrors + 3 string
  mirrors + `(path,n)` tables in r_plat_wire2_rev ×9 /
  r_g22_r1_corr ×14 / r_g22_rev1 ×14);
* ~190 `pub mod r_init_r1_corr;` / `| init-r1-corr |`
  admissions across last-mod disjunctions, `starts_with` /
  `contains` / `==` / `Some(..)` / `rfind` variants and bare
  union members — all `Re-aim (init-r1-corr)`-marked;
* the merged kernel/src recount moved +27→**147,854 LoC**
  (mm/mod.rs +14, mm/pmm.rs +16 — comments + checked_add lines;
  +0 unsafe +0 `asm!`): every `147_824`/`147,824` cell in the
  pin tree re-derived, and the three ring0 inventory docs gained
  the `init-r1-corr recount row`.

## Verdict

**FIXED** — R-INIT-REV-1-1 closed at the finding sites and the
full sibling-class census; constants / upstream-bounded /
internal-transitive adds documented; one out-of-scope
subtraction residual named for the architect.
