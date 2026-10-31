# Lane-09 r7 — `SYS_VSPACE_MAP_ANON` audit and the quota seam at the map site

Scope: the `SYS_VSPACE_MAP_ANON` (39) arm in `kernel/src/syscall/mod.rs`,
the `vspace-map-anon` kernel feature (default OFF), and the per-row
256-page memory budget that spawn-time quota (`frameut::ROW_QUOTA_PAGES`)
enforces for `run` children.

## Verdict

**Feature stays OFF by default; the accounting seam is now staged at the
map site itself.** The r6 caveat — *"if `vspace-map-anon` is ever
enabled, the quota gate must move to the mapping site"* — is now
pre-empted: the dev-gated arm enforces a per-VSpace leaf budget derived
from the live page tables BEFORE its first allocation, so a future flip
cannot silently create an unaccounted post-spawn growth path. The init
side gained the matching policy ledger (`DynRow::charged_pages` +
`try_charge`/`uncharge`) that `mem` now renders.

## What the arm does today (feature-gated build)

1. Validates `map_flags` against `MAP_ANON_KNOWN_BITS` (WRITE|EXEC);
   unknown bits refuse.
2. Requires nonzero page-aligned `size`; bounds `vaddr + size` inside
   the user canonical half.
3. Resolves the caller's own VSpace root (the running thread's CR3 —
   live by construction; no walk pin needed).
4. **r7:** counts the VSpace's present user-half leaf PTEs
   (`mm::vmm::count_user_leaf_pages`) and refuses
   `num_pages > MAP_ANON_VSPACE_BUDGET - mapped` with
   `u64::MAX` + `[MM] map-anon quota refused` — before any allocation.
5. Per page: duplicate-VA refusal → PMM `allocate(0)` → **r7:** scrubs
   the frame through the direct map (`write_bytes`) → `map_page`.
6. Any mid-loop failure (dup VA, PMM OOM, page-table OOM, shootdown
   failure) rolls the whole call back via
   `rollback_anon_user_pages` — unmap-before-free, `cap_owns_phys`
   retention, fail-closed. `destroy_vspace` reclaims surviving
   non-cap-owned leaves at teardown.

Feature-off (production): the arm logs
`[SYSCALL] SYS_VSPACE_MAP_ANON: feature disabled` and returns
`u64::MAX`.

## Why it is disabled — and what was still missing

`PLAN-PHASE7.md` removed MAP_ANON from the canonical payload set and
`ADR-0005` keeps spawned children mint-limited (no untyped, no system
authority). The syscall is a **direct PMM-backed growth path**: it
draws global page memory, not the slot-19 spawn pool, and the child
needs no capability to call it. Enabling it for `run` children without
accounting would let a row grow past the 256-page fair share after the
spawn gate already passed.

Two concrete gaps fixed in r7 *inside the gated arm*:

- **No accounting at the map site.** The spawn quota lived in
  `loader.rs`'s preflight — useless against post-spawn calls. Now the
  arm refuses past `MAP_ANON_VSPACE_BUDGET` (=256, kernel mirror of
  `ROW_QUOTA_PAGES`) using a leaf count derived from the tables, so
  spawn-installed pages, cap-mapped frames and earlier anon growth all
  count and no shadow ledger can drift.
- **Unscrubbed recycled frames (info-leak).** The spawn path zeroes
  pages through init's scratch window; the anon path had no such
  window, so a recycled PMM frame could expose a previous owner's
  contents to the mapper. Each frame is now zeroed through
  `DIRECT_MAP_OFFSET` before `map_page` installs it.

## The seam (what r7 added)

| Layer | Piece | File |
|---|---|---|
| kernel | `MAP_ANON_VSPACE_BUDGET = 256` mirror | `kernel/src/syscall/abi.rs` |
| kernel | `count_user_leaf_pages` walker (cfg `vspace-map-anon`) | `kernel/src/mm/vmm.rs` |
| kernel | quota gate + `[MM] map-anon quota refused` before first alloc; frame scrub before `map_page` | `kernel/src/syscall/mod.rs` |
| init | `DynRow.charged_pages` seeded by `note_mapped`, `try_charge`/`uncharge`, `charged_pages()` | `init/src/dynrows.rs` |
| init | `mem` renders the charge ledger (`mapped=N/256` unchanged) | `init/src/main.rs` |
| probe | `memhog2` — post-spawn one-page map loop to refusal | `memhog2/` |
| driver | `tools/lane09-map-anon-evidence.py` (`--expect feature-off|feature-on`) | `tools/` |

## What still blocks a production flip (the honest remainder)

- **Row identity ↔ VSpace association.** Init's `charged_pages` is
  per-ROW policy; the kernel's gate is per-VSPACE enforcement. They
  agree today only because anon-map is the sole post-spawn source and
  `note_mapped` seeds the spawn footprint. A production design needs
  either a query verb (child asks its row charge before mapping) or a
  mediated grant routed through init (`try_charge` then a privileged
  map), so the row ledger stays authoritative for any *other* future
  grant path too.
- **Typed refusal.** The arm returns `u64::MAX` like every other
  failure; the only quota signal is the `[MM]` serial line. A flip
  should carry a typed refusal the caller can distinguish (the r6
  spawn path has `SpawnFail::QuotaExceeded` / reply 20 — no userland
  equivalent exists for syscall 39).
- **Pool vs PMM provenance.** Spawn pages are carved from the bounded
  slot-19 pool; MAP_ANON draws the global PMM. Per-VSpace caps bound a
  row, not aggregate pressure — the pending untyped-debit design is
  the ratified shape (`abi.rs` comment).
- **Foreign-mapper margin.** `count_user_leaf_pages` reads live
  tables; a REVOKE-shared Frame cap mapped into the caller's VSpace
  mid-syscall could add leaves after the check — a bounded
  over-admit margin, acceptable for the dev gate but named here.
- **No unmap verb.** Charges release only at teardown; growth is
  monotonic within a generation (consistent with `try_charge`'s
  LIVE-only, `uncharge`-on-rollback contract).

## PF diagnostics

No new `PfCause` was needed: an anon page is an ordinary
`PRESENT|USER|WRITABLE` leaf, so a P=1 fault into it decodes through
the leaf-permission classes (`WriteToReadOnly` / `ExecNx` /
`PresentProtection`) and a refused/never-mapped VA decodes
`UnmappedRead`/`UnmappedWrite` — the two signatures are disjoint
(`kernel/tests/r01a-host/src/lane09_pf_decode.rs`, r7 cases). A fault
one page below the grown-heap edge additionally reads
`BelowMappingGuard` — the "touched just past what quota granted"
signature.

## Evidence map

- Host models + source pins: `kernel/tests/r01a-host/src/mm_map_anon_quota.rs`
  (7 tests), `lane09_row_quota.rs` r7 pins (2 tests),
  `lane09_pf_decode.rs` (3 tests);
  `init/tests/exec-loader-host` `map_anon_charge_tests` (6 tests).
- QEMU: `tools/lane09-map-anon-evidence.py` — feature-off run proves
  the typed disabled refusal; feature-on run proves the map-site
  `[MM] map-anon quota refused` (kernel leaf count at the cap; the
  row's `mem` ledger stays at its spawn footprint — the divergent-
  ledgers limitation named above is visible in the log).

*Software-model + serial evidence; the leaf-walk itself is not
host-executable (direct-map derefs are kernel-only).*
