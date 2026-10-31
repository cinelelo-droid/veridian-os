# SHARED-REV-1 — adversarial + fidelity review of a-shared-corr

Lane `rev/shared-1` (cut from `hoplite/parion-f1e092d0` tip
`2f12ca96` — the merged tree carrying `a-shared-corr` at merge
`2f12ca96`). Claim sources: `docs/audit-shared-1.md` (the eight
findings F-SHARED-1-1..8) and `docs/a-shared-corr.md` (the fixes).
Review lane: findings are reported, never fixed — the only edits
are this lane's own pins (`kernel/tests/r01a-host/src/r_shared_rev1.rs`),
this report, one `## U-ledger` row, the sidecar
(`kernel/logs/solo-integration/shared-rev-1.cmd.txt`), and
equal-or-greater Re-aims on the whitelist pins the lane's own
mod/row trips.

Verdict: **SOUND** — findings-filed 0c/0M/0m/4n (0 critical /
0 major / 0 minor / 4 notes)

Every fix verifies at source on the merged tree, and the major
lands structurally: `LAPSE_BAND_FLOOR` names
`SYS_ERR_IPC_CANCELLED` as a single source of truth, all four
pull sites consume `is_lapse_word` verbatim, and the kernel
emit census closes — every `return SYS_ERR_*` name resolves
in-band, `pending_send_error` mints only `u64::MAX`, and the
`_` tail keeps the generic sentinel. The F-SHARED-1-1 reach
re-derives end-to-end: SYS_TCB_SUSPEND → `suspend_thread`
arms `ipc_wait_cancelled` on BlockedOn* waiters (under the
no-committed-install guard) → the emit arm mints
`SYS_ERR_IPC_CANCELLED` → `is_lapse_word` → `PullWord::Lapsed`.
The pin-strength pass finds no vacuous pins and no weakened
re-aims; it surfaces four forward-looking notes (census-shape
evasion windows + literal-anchored truth pins + text-shaped
pins where an executed probe is stronger), each repaired in
this lane's own pin file at equal-or-greater strength.

## Findings

None filed at critical/major/minor severity — the eight fixes
verify at source; the four notes below are fidelity
observations (pin-strength and forward-evasion shapes), each
with its repair already landed in `r_shared_rev1.rs`.

## Per-claim verdicts

| # | claim | verdict |
|---|-------|---------|
| 1 | F-SHARED-1-1: lapse classifier covers `SYS_ERR_IPC_CANCELLED` | **VERIFIED.** `shared/src/syscall_abi.rs:541` mints `LAPSE_BAND_FLOOR = SYS_ERR_IPC_CANCELLED` (the lowest armed refusal — deliberately non-`SYS_ERR_*`-prefixed so refusal-alphabet censuses never count it) and `:549` mints the single classifier `is_lapse_word(w) = w >= LAPSE_BAND_FLOOR`. All four pull sites consume it verbatim: `userland_rt/src/lib.rs` `d3_pull_word` + `spawn_pull_word` (two `if is_lapse_word(w) { PullWord::Lapsed }` arms + the import), `vfs_server/src/main.rs:912` (`w == D3_OP_DONE \|\| w == D3_OP_ERR \|\| is_lapse_word(w)`), `conformance/fuzz/src/harness/d3_wire.rs:109` (`crate::syscall_abi::is_lapse_word(w)`). The structural kill holds: a NEW refusal minted tomorrow lands inside the count-locked `SYS_ERR_*` census (19 names, each `u64::MAX` or `u64::MAX - N≤19`) or trips the band assert — and the evasion census (iv) covers the three mint-shapes that could slip it. No `SYS_ERR_*` path can still classify Data: kernel emit census closes — every `return SYS_ERR_*` name in `kernel/src` resolves to an armed decl (4 names ×64 sites), `pending_send_error` mints only `Some(u64::MAX)` (3 sites), the `_` tail mints bare `u64::MAX`. |
| 2 | F-SHARED-1-2: reserved doors 72/78/79 typed-refused | **VERIFIED.** `kernel/src/syscall/mod.rs:6636-6645` arms `SYS_DEVICE_RESERVED_72 \| _78 \| _79` to the sibling shape verbatim — `serial_println!` + `SYS_ERR_DMA_UNSUPPORTED` (`u64::MAX - 6`), identical to the 67–69 arm's minted code (never a divergent constant, never the `_` tail's untyped `u64::MAX`). Freeze amendment recorded in `docs/ring0/ABI-FREEZE-1.0.md` §13; `tools/check-abi-freeze.sh` PASS. |
| 3 | F-SHARED-1-3: comment states the TRUE band end | **VERIFIED — re-derived, not literal-anchored.** `console_contract.rs:116` reads "Band `0x60..` — D3 ends at 0x4A (`D3_VFS_READ_BULK`), ASSIST occupies 0x50..0x5e". Recomputed from decls: D3 op max = 0x4A (`d3_contract.rs` `pub const D3_*` census), ASSIST band = 0x50..0x5e (`assist_contract.rs` `ASSIST_OP_*` census), 0x4A < 0x50 disjoint, 0x60 next free. The stale "0x43" is absent. N1 records the corr pin's literal anchor; this lane's pin derives the max so band growth trips it. |
| 4 | F-SHARED-1-4: const families — ONE canonical + aliases | **VERIFIED.** `syscall_abi.rs:769-776`: all five `CSPACE_*_SLOT` are `crate::slot_layout::BOOTSTRAP_ROOT_*` aliases — source-shape asserts pin each decl to the canonical name (the flat view absorbs rustfmt's two-line wrap on the untyped decl), value asserts pin literal equality (0/1/2/3/30). No second independent literal survives. |
| 5 | F-SHARED-1-5: BootInfo repr(Rust) residual | **VERIFIED (as documented).** `boot_info.rs:128-135` names the repr(Rust) `Option` sub-layout residual "toolchain-consistent, NOT a foreign-writer-safe ABI" — the disposition (document, don't re-derive) matches the corr's claim. N4 records that the residual persists; the pin anchors the disclaimer. |
| 6 | F-SHARED-1-6/7: ddenv clamps + u16 wrap | **VERIFIED — EXECUTED, not text-shaped.** `ddenv.rs:329-334` clamps `mmio_n`/`irq_n` to BOTH `rec.*.len()` AND `DDENV_MAX_*` and publishes the clamped counts; `:341`/`368`/`371` use `saturating_add`. Executed against a hostile record (`mmio_count=255`, `irq_count=255`, `has_dma_scope=1`): `corroborate` publishes 4/2, every window/line is a declared one, no panic path remains. Executed against a slot program exhausting u16 (`base=u16::MAX-2` over 4 chunks + 2 irq + dma + handle): every published slot is monotone toward `u16::MAX` and the tail lands `DDENV_SLOT_NONE` — never wraps into a small aliased slot. N3 records that the corr pins were text-shaped; the repro pins land here. |
| 7 | F-SHARED-1-8: client_min=0 posture | **VERIFIED — EXECUTED.** `assist_contract.rs:502-504`: `if client_min == 0 { return None; }` is the function's FIRST check (flat-order pinned). Executed ∀max ∈ {0,1,2,3,u16::MAX} → `None` — the posture is refuse (never floor-clamp), matching the doc's claim "a hello that never declared a real floor does not negotiate". In-window arms keep their results ((1,1)→1, (1,9)→2, (3,2)→None, (1,0)→None). |
| 8 | Reach re-check on the merged tree | **VERIFIED end-to-end.** `SYS_TCB_SUSPEND` door (:1755) resolves the bound TCB cap (`bound_tcb_thread_idx`) → `suspend_thread` (`scheduler.rs:3118`) arms `entry.tcb.ipc_wait_cancelled = true` on BlockedOn* waiters only while `pending_ipc.is_none() && reply_thread.is_none()` (:3203 — a commit-shaped install stays installed, the consume side agrees by refusing) → `take_ipc_wait_cancelled()` clears-and-reads → the emit arm `if ipc_wait_cancelled() { return SYS_ERR_IPC_CANCELLED; }` mints at 14 sites → `SYS_ERR_IPC_CANCELLED == LAPSE_BAND_FLOOR` → `is_lapse_word` → `PullWord::Lapsed` at all four pull sites. Lands Lapsed, never Data. |
| 9 | Pin-strength fidelity: vacuous/weakened pins | **VERIFIED — none found.** Every `r_shared_corr` pin fails on fix-deletion: the floor census is count-locked (a band mint below floor trips both the count and the `>=`-assert), the four-site needles are verbatim + negative-needled, the negotiate pin asserts `(0,*)→None` behaviorally at the source level. Audit re-aims are equal-or-greater (disjunctions and count-locks widened, never deleted). The four thin residual windows are filed as N1–N3 + the evasion census repairs them. |

## Adversarial notes (fidelity, not findings)

- **N1** (`console_band_comment_is_true` is literal-anchored): the
  corr pin asserts the text "D3 ends at 0x4A" plus
  `D3_VFS_READ_BULK == 0x4A` — a future D3 op minted above 0x4A
  leaves BOTH needles green while the comment goes stale (the
  F-SHARED-1-3 class re-opens silently). Repaired:
  `f3_band_comment_derives_true` recomputes the band end from
  `d3_contract.rs` decls and requires the comment to cite the
  derived max — band growth now trips the pin.
- **N2** (refusal-surface census shapes — three forward evasion
  windows, all verified clean today): **E1** a kernel-twin
  `pub const SYS_ERR_*` with a rhs wrapped off-line escapes the
  line-wise `pub const … = u64::MAX - N` census (the 167-count
  holds but the decl's value goes uncounted); **E2** a refusal
  minted under a non-`SYS_ERR_`-prefixed name escapes the
  prefix census entirely; **E3** a `return u64::MAX - N≥20`
  literal or a `pending_send_error = Some(<non-MAX>)` mint
  escapes the single-needle emit census. Each mints a refusal
  every pull site classifies Data. Repaired:
  `f1_refusal_surface_evasion_census` — single-line decl
  enforcement on both abi files, a production-code `u64::MAX - N≥20`
  literal census, a no-`return`-of-band-math census, and a
  `pending_send_error`-mints-only-`u64::MAX` census.
- **N3** (ddenv + negotiate pins were text-shaped): the corr
  pins assert the fix's source text — a regression keeping the
  needles but breaking semantics (e.g. a clamp bound dropped,
  a wrap reintroduced under a different spelling) slips green.
  Repaired: `f6_ddenv_clamps_execute_on_hostile_record`,
  `f7_slot_program_saturates_never_wraps`, and
  `f8_negotiate_refuses_zero_first` run the production
  `corroborate`/`assist_negotiate_version` through the
  `#[path]`-mounted sources — the behavior is pinned, not the
  spelling.
- **N4** (F-1-5 residual persists by disposition): the
  repr(Rust) `Option` sub-layout residual is documented, not
  eliminated — `boot_info.rs` pins the disclaimer; a future
  foreign writer mapping the page raw still meets it. Honest
  disposition, recorded here so the residual stays visible.

## Whitelist fallout (Re-aims at equal-or-greater)

`pub mod r_shared_rev1;` lands at lib.rs END and
`| shared-rev-1 |` lands as `## U-ledger`'s last row — every
frozen successor whitelist predating this lane trips. Re-aims
(all admit this lane's own cells at equal-or-greater strength,
each marked `// Re-aim (shared-rev-1):`, nothing weakened):

- **15 unions** (+1 member each, sizes bumped): r_g17 22→23,
  r_iommu_r1_corr 41→42, r_llm_audit1 LAST_OK 18→19,
  r_lo_rev1 34→35, r_pci_rev1 32→33, r_pci_rev1_corr 29→30,
  r_plat_rev1 28→29, r_plat_wire2 20→21, r_plat_wire2_rev 19→20,
  r_plat_wire_r1_corr 24→25, r_plat_wire_rev1 25→26, r_u22 23→24,
  r_u23 18→19, r_urt_r1_corr 35→36, r_urt_rev1 37→38.
- **17 last-mod disjunctions** admit `pub mod r_shared_rev1;`:
  r_g18, r_g18_r1_corr, r_g18_rev1, r_g19, r_g20, r_llm_corr1,
  r_llm_r1_corr, r_llm_r1_rev, r_llm_r2_corr, r_llm_rev1, r_u22,
  r_u24, r_u25, r_u26, r_u27, r_u28, r_shared_audit1 — plus
  r_shared_corr's own `own_mod_at_lib_end`.
- **6 last-row gates** admit `| shared-rev-1 |`: r_g19, r_g20,
  r_s_audit2, r40_wfix, r_shared_audit1, r_shared_corr — every
  prior admission preserved (equal-or-greater, never replaced).
- **Union-size table re-derived +1**: r_plat_wire2_rev cases
  (41,34,32,29,28,25,35,37,24) → (42,35,33,30,29,26,36,38,25),
  and the asserting mirrors in r_llm_corr1, r_shared_corr,
  r_g18_r1_corr, r_g19, r_g20, r_llm_r1_rev, r_llm_r2_corr.
- **Recount cells unchanged** — zero kernel/src bytes: merged
  truth stays 246 .rs / 147,636 LoC / 570 lexical unsafe /
  135 `asm!` (mechanically re-derived by
  `recount_cells_merged_truth`).

## Gates

```
cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib
tools/check-abi-freeze.sh
cargo check -p veridian-kernel
cargo check -p veridian-kernel --features pci-program
cargo check -p veridian-shared
cargo check -p userland_rt
cargo check -p vfs_server
```

Verbatim outputs in `kernel/logs/solo-integration/shared-rev-1.cmd.txt`.

Read-only on `kernel/src`, `shared/`, `userland_rt/`,
`vfs_server/`, `conformance/` — reported, never fixed.
