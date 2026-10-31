# REVIEW — w3-sharedframe-dma-bind (A-D1-3, SYS_SHAREDFRAME_DMA_BIND)

Hostile independent review of `feat/w3-sharedframe-dma-bind` @ `ca940f28`
(PR #45 → `wave1/integration`). Read-only on production files and the
lane's own files. Evidence class: host-model only — door bodies run
verbatim inside `CapabilitySpace`; no hardware claim is made or
verified.

**Verdict: REVISE — 0c/0M/1m/3n**

## Claims re-derived

| Claim | Verdict | Evidence |
|---|---|---|
| Row 79 armed on both ABI twins, reserved alias kept | Verified | `SYS_SHAREDFRAME_DMA_BIND: u64 = 79` + `SYS_DEVICE_RESERVED_79: u64 = 79` in `kernel/src/syscall/abi.rs` and `shared/src/syscall_abi.rs`; dispatch arm `sharedframe_dma_bind(caller_root, frame.rdi, frame.rsi)` real in `kernel/src/syscall/mod.rs`; `SYS_DEVICE_RESERVED_78` stands alone (78\|79 alternation gone); `SYS_DMA_RESERVED_67\|68\|69` arm intact → `SYS_ERR_DMA_UNSUPPORTED`. |
| sf-cap WRITE + domain-cap WRITE door | Verified | `sharedframe_dma_bind`: CNode-root liveness → `CapType::SharedFrame` + `CapRights::WRITE` + `require_valid_cdt` + `cap_names_live_object` → `CapType::DmaDomain` + `WRITE` + CDT + live. A16-D-5 GRANT-only refusal shape holds. |
| Sticky generation-exact binding | Verified | `dma_binding: Option<ObjectHandle>` stores the domain's {id, generation}; consult is `slot_matches_handle(CapType::DmaDomain, handle)` — generation-exact, so a recycled slot (gen+1) fails the same as a dead one (pinned at runtime). Same-domain re-bind is idempotent (`existing == domain_handle → Ok`, precedes the installs-live refusal); different-live refused `InvalidMapping("…already bound to a live dma domain")`; dead binding is replaceable. |
| Bind precedes install | Verified | Live-install windows refuse the bind — the wedge prevents mid-stream binding changes. |
| Bound map plants `{iova=GPA, R|W}` + `dma_ref_count` in one hold | Verified with reservation | All five refusal arms (dead/recycled, lifecycle ∉ {Created,Active}, iommu-stamped, table full, iova overlap) land strictly before `vmm.map_page`; the plant + bump commit after the frame record and unwind fully on `add_install` failure. `iova = gpa` is the installed page's GPA — honest for the domain's address space. **See F-W3SFDB-1 for the `R|W` reservation.** |
| Unmap/destroy cascades release exactly the planted rows | Verified | `drop_shared_dma_record` consults the domain slot generation-exactly and removes by exact tuple `position(|m| *m == dma.mapping)`; the decrement fires only `if removed` — a row pulled domain-side makes the install's release a no-op (no double-release). `SYS_DMA_UNMAP` and `free_dma_domain` each decrement per row removed — whoever pulls the row pays the count. |
| Pin invariant / `!frame_live` sweep bypass | Verified | A live domain row ⇒ `dma_ref_count ≥ 1` ⇒ `free_sharedframe`'s count gate refuses the free ⇒ a row cannot outlive its frame ⇒ the `!frame_live` arm's direct `remove_install_exact` never strands a row under a dead frame. Consistent. |
| Reserved census `[67,68,69,78]` | Verified | Manifest `arms = 82`, `members = 84` (net-0: row 79 left the reserved table, reserved 79 alias kept as declared row); reserved rows 67/68/69/78 present; the ~140 `Re-aim` cells touch only census cells — no other lane's cells modified. |
| Suite 7016 | Verified | Independent re-run at the lane head: **7016 passed, 0 failed, 19 ignored**. |

## Findings

### F-W3SFDB-1 (m) — bound installs plant unconditional `R|W`

`sharedframe_map` plants `DmaMapping { perms: DMA_PERM_READ | DMA_PERM_WRITE }`
for every bound install, regardless of the install's `map_flags` and
regardless of the sf cap's rights. A `map_flags = 0` (non-writable)
install — which the door admits on a READ-held window cap — still
mints a device-writable claim row on the domain ledger.

`dma_domain_map` enforces `perms ⊆ frame_cap.rights` explicitly
(`NoAuthority` when `(perms & WRITE) != 0 && !frame_cap.has_right(WRITE)`);
the bound path consults neither source of rights. When these rows feed
hardware SLPT programming in a later slice, the planted `W` grants the
device write authority the installer never presented — rights
amplification, fail-open, unlike every other refusal in this door.

The amendment names "perms configuration (always R|W)" as out-of-scope
future headroom — disclosed, but the asymmetry vs the sibling door is
a real defect, not just missing config.

*Fixed shape*: derive the WRITE bit from `map_flags & FRAME_MAP_WRITE`
(the map door already requires sf-cap WRITE for that flag — authority
and perms then coincide). Expected-red pin:
`defect_m_w3sfdb1_readonly_install_plants_write`.

### F-W3SFDB-2 (n) — bound installs never advance `Created → Active`

`dma_domain_map` transitions `domain.lifecycle` `Created → Active` on
the first committed map; the bound plant does not. A domain whose only
rows come from bound-window installs reports `Created` — "no mapping
or device attached yet" — forever, while carrying a non-empty claim
ledger. Cosmetic dishonesty, fails toward conservative (quiesce still
works); consistency fix.

*Fixed shape*: mirror the `Created → Active` bump after the push.
Expected-red pin: `defect_n_w3sfdb2_lifecycle_stuck_created`.

### F-W3SFDB-3 (n) — bound installs skip the claim `Bound → Active` edge

`dma_domain_map` captures `domain.claim_binding` and calls
`ownership::mark_claim_active` on commit — R0.8 §4's "a successful map
is delivered-cap use". The bound plant never consults
`claim_binding`: a domain created under a claim whose first real DMA
claim is a bound-window install leaves the claim at `Bound` forever —
the delivered-use edge never fires.

*Fixed shape*: `mark_claim_active` (or equivalent `claim_binding`
consult) inside `sharedframe_map`'s bound path. Expected-red pin:
`defect_n_w3sfdb3_claim_edge_not_marked`.

### F-W3SFDB-4 (n) — `dma_ref_count += 1` is a bare add

The bound plant bumps with `frame.dma_ref_count += 1`; both sibling
bump sites (`dma_domain_map` 4889, the gmem DMA path) use
`checked_add(1).unwrap_or(u32::MAX)`. In practice the count is bounded
by the domain table, but the shared pin-invariant should share the
overflow discipline.

*Fixed shape*: `checked_add`/`saturating_add`. Expected-red pin:
`defect_n_w3sfdb4_unchecked_refcount_add`.

### Documented bound (not a defect)

A bound window cannot install the same page into a second vspace/VA
under the same domain: the iova-overlap consult treats the second
install as a collision and refuses (`adversarial_same_gpa_second_install_fails_closed`
pins the fail-closed shape). iova is the installed GPA — one page, one
claim row. Unbound windows can multi-install. The amendment does not
name this bound; recorded here as a design disclosure.

## Attack surface — adjudicated

| Surface | Result |
|---|---|
| Ref-count over/under-release | Balanced across all orderings: window-unmap, window-destroy, domain-side `SYS_DMA_UNMAP` pull, domain free — each payer decrements exactly the rows it removes; absent row ⇒ no-op (exact-tuple position). Two-domain parity pinned runtime: 2→1→0 under mixed payers. |
| Generation-exact binding (stale cap / recycled slot) | `slot_matches_handle` is generation-exact; a freed-then-reallocated domain slot (gen+1) refuses installs and leaks nothing onto the recycled ledger; re-bind replaces the stale generation. Pinned runtime. |
| Idempotence / different-live atomicity | Same-domain re-bind is a no-op consult before the installs refusal (no count touch); different-live refuses before any mutation. |
| iova = GPA honesty | Honest — the claim row's iova is the installed page's GPA; per-domain ledgers don't collide for distinct GPAs; same-GPA duplicates refuse fail-closed. |
| Rights translation | **Fails the audit** — unconditional `R|W`; see F-W3SFDB-1. |
| Amendment/census honesty | Verified — arms 82 / members 84 net-0, reserved `[67,68,69,78]`, §8 + §13 + manifest rebake consistent; re-aim cells touch only census cells. |

## Gates

- Host suite: `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=$HOME/repos/veridian-os cargo test --manifest-path $HOME/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib` — green at lane head (7016/0/19) + this review's 11 verified/adversarial pins green, 4 `defect_*` pins expected-red.
- `bash tools/check-abi-freeze.sh` — PASS.
- `cargo check -p veridian-kernel --target x86_64-unknown-none` — clean.

Review pins: `kernel/tests/r01a-host/src/r_rev_w3_sharedframe_dma_bind.rs`
(15 tests). Sidecar:
`kernel/logs/solo-integration/rev-w3-sharedframe-dma-bind.cmd.txt`.

## Corrective addendum — `corr/w3-sharedframe-dma-bind`

Per-finding closure on this corrective head:

| Finding | Closure |
|---|---|
| F-W3SFDB-1 (m) | **Closed at source.** `sharedframe_map`'s bound plant no longer stamps `perms: DMA_PERM_READ \| DMA_PERM_WRITE` — the row's WRITE bit now derives from `map_flags & FRAME_MAP_WRITE`, the same flag the door already gates on sf-cap WRITE (space.rs:7313-7316), so the planted claim is `perms ⊆ install's effective rights` — `dma_domain_map`'s `perms ⊆ frame_cap.rights` discipline transposed (authority and perms coincide by construction). A `map_flags = 0` install mints a READ-only row; a `FRAME_MAP_WRITE` install on the WRITE-held window still mints R\|W. Expected-red pin `defect_m_w3sfdb1_readonly_install_plants_write` goes green; the impl lane's own `bound_install_plants_domain_record` needle was re-aimed to the translated READ-only truth (its fixture installs with `map_flags = 0`). |
| F-W3SFDB-2 (n) | **Closed at source.** The plant now bumps `domain.lifecycle` `Created → Active` when the row commits (space.rs:7335-7337) — the same edge `dma_domain_map` fires at :4881-4883. A bound-only domain reports `Active`, never "no mapping or device attached yet" with a non-empty ledger. Expected-red pin `defect_n_w3sfdb2_lifecycle_stuck_created` goes green. |
| F-W3SFDB-3 (n) | **Closed at source.** The plant captures `domain.claim_binding` while it holds the domain (space.rs:7338) and calls `ownership::mark_claim_active` after the row + `dma_ref_count` commit (:7363-7365) — R0.8 §4's "a successful map is delivered-cap use" now fires for bound-window installs too, mirroring the native door's mark-after-commit placement. Expected-red pin `defect_n_w3sfdb3_claim_edge_not_marked` goes green. |
| F-W3SFDB-4 (n) | **Closed at source.** The bump is `frame.dma_ref_count = frame.dma_ref_count.checked_add(1).unwrap_or(u32::MAX)` (space.rs:7359) — the same overflow discipline both sibling sites carry (`dma_domain_map` :4889, the gmem DMA path). Expected-red pin `defect_n_w3sfdb4_unchecked_refcount_add` goes green. |

Corr conventions: pins at `kernel/tests/r01a-host/src/r_corr_w3_sharedframe_dma_bind.rs` (7 tests); `pub mod r_corr_w3_sharedframe_dma_bind;` at lib.rs END; MODS/ROWS sorted inserts; TRACK-U END row (census 461→462) + the impl/rev rows' Evidence cells amended to note the correction; sidecar `kernel/logs/solo-integration/corr-w3-sharedframe-dma-bind.cmd.txt`; lane doc `docs/tracku/CORR_W3_SHAREDFRAME_DMA_BIND.md`. Kernel diff is `kernel/src/cap/space.rs` only (+rights translation, +lifecycle/claim edges, +checked_add — ~30 LoC); no ABI drift (`tools/check-abi-freeze.sh` PASS — the A-D1-3 surface is identical).
