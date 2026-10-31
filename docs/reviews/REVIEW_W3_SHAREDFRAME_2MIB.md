# REVIEW — `w3-sharedframe-2mib` (A-D1-2 SharedFrame 2 MiB installs)

- **Lane under review:** `feat/w3-sharedframe-2mib` @ `f2ff6127` (PR #43, base `wave1/integration`)
- **Review branch:** `rev/w3-sharedframe-2mib` — read-only on production files and the lane's own files; findings pinned expected-red in `kernel/tests/r01a-host/src/r_rev_w3_sharedframe_2mib.rs`
- **Verdict: REVISE — 0c/0M/1m/2n**

## Method

Independent re-derivation of every committed claim, no reliance on the lane's own pins or sidecar:

1. **Contiguity claim** — audited `sharedframe_map`'s huge leg (space.rs): the extent gate (`page_index + HUGE_PAGES <= len_pages`), both 2 MiB alignment gates, and the contiguity loop. Verified at source AND in-model: the loop is a real 511-iteration re-resolve — `resolve(gpa + i·4096)` must equal `first + i·4096` per page through the CURRENT interval table with the `!iv.uc` skip — not a claim taken from the interval table. In-model exercises confirm refusal for a hole, a UC interval, a committed-but-disjoint two-interval run, and a 4 KiB-backed base, each BEFORE any leaf commits.
2. **`map_huge_page` contract** — audited vmm.rs: refuses a present PD-PS-occupying PDE (PT or leaf — `"2 MiB region already mapped"`), refuses a present PDPT-PS 1 GiB leaf, checks both alignments and the user-half guard (`pml4_index >= 256` with USER refuses), W^X panics, and the batched shootdown rolls the leaf back via `unmap_page_no_flush` + invlpg on failure. `PAGE_TABLE_EDIT_LOCK` held across the walk — but only for the duration of THAT call.
3. **Bit-3 door-scoping** — twin consts at `1 << 3` on both ABI files; `FRAME_MAP_KNOWN_BITS` unchanged (`WRITE|EXEC|WC`); every sibling flag door refuses unknown bits at source (`SYS_FRAME_MAP` mod.rs:2970, `SYS_VSPACE_MAP_ANON` mod.rs:5440, `decode_frame_page_flags` helpers.rs:99) — no silent ignore-and-install-4 KiB. `SYS_FRAME_UNMAP`/`SYS_FRAME_PROTECT` keep their `size_bits != FRAME_OBJECT_SIZE_BITS_4K` gates, so a 2 MiB frame's records are unreachable from the frame doors by design.
4. **Unwind + sweep** — record-failure arms unwind in the right order (add_mapping failure → `unmap_page`; add_install failure → `unmap_page` + `remove_mapping_exact`); capacity pre-checks (`has_mapping_capacity`/`has_install_capacity`) precede the leaf commit, verified in-model (fifth install of the same frame refuses unmapped). Sweep/unmap/teardown consults are leaf-granularity-agnostic: `translate` resolves leaf base + offset, `unmap_page` on the base clears the whole PDE — verified in-model (interior translates post-install, whole leaf gone post-sweep, both records dropped).
5. **Amendment hygiene** — manifest diff is exactly the two `SHAREDFRAME_MAP_HUGE: u64 = 1 << 3` const rows (public + `pub(crate)`) + the §13 row + the decisions-doc hash; `arms = 81`/`members = 84` unchanged; no `SYS_SHAREDFRAME_MAP2` const; freeze §13 row present; amendment RECORDED; R0_E1 deferred ledger re-scoped to A-D1-2.
6. **Census honesty** — kernel/src LoC recounted: 152_360; `cap/` 14_007 (+88), `syscall/` 9_693 (+9), libveridian `syscalls.rs` 1_901 (+4), space.rs `CapRights::ALL` 13→14 — all match the lane's claimed cells.
7. **Adversarial sweep** — the lane's own pins were treated as claims, not evidence: every green assertion above was re-checked from source or re-executed against the host model with independently-built fixtures.

## Findings

### F-W3SF2M-REV-1 — record-keyed huge leaf is not defended against non-CAP_SPACE 4 KiB installs (severity: m)

`sharedframe_map` commits the PD-PS leaf + the paired records inside one CAP_SPACE hold, which correctly serializes it against `SYS_FRAME_MAP`/`SYS_VSPACE_MAP_FRAME`/`SYS_SHAREDFRAME_MAP`/`SYS_SHAREDFRAME_UNMAP`. But two 4 KiB install doors never take CAP_SPACE: `SYS_VSPACE_MAP_ANON` (mod.rs) consults occupancy via `vmm.translate` WITHOUT holding `PAGE_TABLE_EDIT_LOCK` (translate takes no lock at all), and `SYS_TCB_CONFIGURE` auto-stack provisioning calls `map_page` with **no occupancy consult whatsoever**. Both reach `map_page_no_flush`, whose `PageTable::pte_huge` arm **silently splits a present PD-PS leaf into 512 PTEs preserving phys+flags**, then unconditionally writes the target PTE.

Race/consequence: a same-vspace 4 KiB install landing in the leaf's span (between the door's consult and the record commit, or any time after) splits the leaf — records still claim ONE leaf over a table that now holds 512 PTEs. The sweep consult `translate(base) == phys_base` still matches post-split (base PTE preserved), so `sharedframe_unmap`/frame teardown calls `unmap_page(base)` which clears **one** PTE — up to 511 stale interior user translations survive a record drop onto phys the frame teardown then frees: dangling writable user translations onto freed phys (UAF-class remnant). The host-model `map_page` admits the same divergence class via coexistence (an interior 4 KiB entry survives the whole-leaf unmap); the defect pin asserts the fixed shape — after the record drop, **no interior translation may survive** — and is expected-red on this head.

Same divergence class technically preexists for `SYS_VSPACE_MAP_FRAME` 2 MiB installs (record-keyed leaves in the same consult shape), but this slice newly reaches it through the SharedFrame door. Fix directions for the corrective lane: refuse a 4 KiB install into a present huge PDE (make `map_page_no_flush`'s `pte_huge` arm refuse like `map_huge_page`'s `pte_present` arm does), or make the recorded uninstall granularity-aware (clear the whole 2 MiB span the leaf covered).

### F-W3SF2M-REV-2 — `sharedframe_map`'s own doc comment still refuses 2 MiB backing (severity: n)

The doc comment immediately above `fn sharedframe_map` still reads "the `phys_base` of a live 4 KiB `FrameObject` (2 MiB-backed and UC/IoMem intervals are outside this slice — refuse)" — dead contract text ~30 lines above the leg that lands 2 MiB backing. Every other doc surface was re-aimed (both ABI twins, R0_E1, the §13 row, the amendment); the door's own contract was not. The pin asserts the stale sentence is gone.

### F-W3SF2M-REV-3 — frame fixtures share a phys base; PMM-impossible co-residency (severity: n)

`test_create_frame` mints phys `0x1_0000_0000 + slot·4 KiB`; `test_create_frame_2m` mints `0x1_0000_0000 + slot·2 MiB` — same base, so 4 KiB slot `512·n` physically overlaps 2 MiB slot `n`. PMM disjointness makes that co-residency impossible in production, but fixtures mint it freely: a test can fabricate the same phys being claimed by a 4 KiB record AND a 2 MiB record — an aliased install no kernel state admits — which is exactly the aliasing surface this slice's record integrity depends on (and which F-W3SF2M-REV-1 shows is load-bearing). The pin asserts the helpers draw from disjoint bases.

## Verified sound (no findings)

- 512-page contiguity is verified per-page against the CURRENT table — not trusted from the interval table — and is exercised at holes, UC, disjoint runs, and wrong-granularity backing.
- The leaf commit refuses present PDEs and PDPT-PS leaves; the shootdown rolls the PDE back; alignment/kernel-half/W^X contracts hold.
- Bit 3 is refused by every sibling door at source — no silent 4 KiB fallback.
- Both unwind arms free the leaf (and the frame record on the install arm) in the right order; capacities refuse before the leaf; UNMAP's 512-page handling is not a leak — the PDE clears whole.
- Amendment + manifest + census are honest; no drift beyond row 82's flags field (arms/members unchanged, reserved row 67 untouched).

## Pins & gates

- Pins: `kernel/tests/r01a-host/src/r_rev_w3_sharedframe_2mib.rs` — 11 verified-good pins + 3 `defect_*` expected-red pins (the fixed shapes above) + bookkeeping (own mod at END, own row at ledger END with verdict, census 461).
- Gates: host suite `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` (expected-red on the three defect pins), `bash tools/check-abi-freeze.sh`, `cargo check -p veridian-kernel --target x86_64-unknown-none` — verbatim tails in `kernel/logs/solo-integration/rev-w3-sharedframe-2mib.cmd.txt`.
- Corrective lane: `corr/w3-sharedframe-2mib` should close F-W3SF2M-REV-1 (prefer the leaf-preserving refusal in `map_page_no_flush`) and both nits; all three defect pins then flip green.

## Corrective addendum

Closed by lane `corr-w3-sharedframe-2mib` (branch
`corr/w3-sharedframe-2mib` off rev tip `3934947f`, PR into
`wave1/integration`; lane doc `docs/tracku/CORR_W3_SHAREDFRAME_2MIB.md`):

- **F-W3SF2M-REV-1 — FIXED.** `map_page_no_flush`'s `pte_huge` arm now
  refuses a 4 KiB install interior to a present **user-half** PD-PS leaf
  (`virt.pml4_index() < 256` → `Err("2 MiB region already mapped")`)
  before allocating or splitting — the leaf-preserving refusal this
  review recommended. Every record-keyed leaf is user-half by
  construction, so the record set can no longer desynchronize; the
  preexisting `SYS_VSPACE_MAP_FRAME` 2 MiB instance closes in the same
  arm (no carried residual). Kernel-half direct-map/MMIO leaves keep
  splitting — unrecorded, load-bearing for `map_mmio_region`. The host
  model's `map_page` mirrors the refusal; the defect pin now observes
  `interior_after == None` because the install never lands.
- **F-W3SF2M-REV-2 — FIXED.** The stale "outside this slice — refuse"
  sentence is gone from `sharedframe_map`'s doc comment; it names the
  A-D1-2 4 KiB/huge legs (UC/IoMem still refuses).
- **F-W3SF2M-REV-3 — FIXED.** `test_create_frame_2m` draws from
  `0x2_0000_0000`, disjoint from `test_create_frame`'s `0x1_0000_0000`;
  the F2M_PHYS constants re-aimed in both pin files.

All three `defect_*` pins flipped green; pins at
`kernel/tests/r01a-host/src/r_corr_w3_sharedframe_2mib.rs` (8 tests).
