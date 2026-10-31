# REV-LO-1 — adversarial + fidelity review of corr a-lo-corr

Lane `review/lo-1` (cut from `hoplite/parion-f1e092d0` tip `df3a8f6b`
— the merged tree carrying `a-lo-corr` at corrective `ed75cd27`,
merge `0cfda761`, plus the interleaved `review/urt-1` and
`audit/plat-1` merges). Reviewed corrective:
`docs/corr/LEFTOVER-1-CORRECTIVE.md` (discharges
`docs/audits/AUDIT-REPORT-LEFTOVER-1.md`, verdict `findings-filed`
0c/1M/4m/5n + 9 notes). Review lane: findings are reported, never
fixed — the only edits are this lane's own pins
(`kernel/tests/r01a-host/src/r_lo_rev1.rs`), this report, one
`## U-ledger` row, and the sidecar
(`kernel/logs/solo-integration/lo-rev-1.cmd.txt`).

Verdict: **SOUND** — 0c/0M/0m/0n (0 critical / 0 major / 0 minor / 0 nits)

Every corrective claim verifies mechanically against the merged
source: all ten findings FIXED at the claimed shape or stronger, all
nine notes dispositioned honestly (A-4 removed, A-9 checked_add, the
rest won't-fix/verified — each matching the audit's own owner
suggestions), the kernel-wide literal census exact (one
`0x0000_7FFF_FFFF_FFFF` site, zero `0x8000_0000_0000_0000`, surviving
`1 << 63` tokens are hardware bitfields), the `object/` deletion is
clean (zero dangling refs), and the spawned-ESP TCG legs cover both
bound arms with verbatim markers. The merged recount re-derived
byte-exact (246 / 146,500 / 570 / 135). No findings filed.

## Findings

None. The corrective's claims all survive adversarial re-derivation
on merged truth.

## Adversarial axes

| axis | verdict |
|------|---------|
| The bound is one constant | **VERIFIED.** `USER_SPACE_LIMIT = USER_CANONICAL_TOP + 1` at `kernel/src/loader/elf.rs:52` — a mechanical derivation of the paging layer's single authoritative constant `pub const USER_CANONICAL_TOP: u64 = 0x0000_7FFF_FFFF_FFFF` (`kernel/src/mm/user_range.rs:4`), imported via `use crate::mm::user_range::USER_CANONICAL_TOP` (elf.rs:8). Kernel-wide census: `0x8000_0000_0000_0000` — **0 sites**; `0x0000_7FFF_FFFF_FFFF` — **exactly 1** (user_range.rs:4). The `1 << 63` tokens that survive are hardware bitfields — `svm.rs:159` (NPT_NX), `vmx.rs:107` (EPT_PERM_MEM_UC), `intel_encoding.rs` IOMMU encodings — none in VA-bound code. Third-authority census: `syscall/abi.rs:483` is a mechanical alias (`pub(crate) const USER_CANONICAL_TOP: u64 = crate::mm::user_range::USER_CANONICAL_TOP;` — the former second literal unified); `syscall/helpers.rs:85/:133/:144` and `syscall/mod.rs:2860/:5277/:5286` all compare against the alias (the redundant `>= DIRECT_MAP_OFFSET` conjuncts at :2860/:85/:133/:144 are kernel-range rejections layered on top, not a competing user bound). Loader semantics (exclusive-end ≤ 2^47) and `validate_user_bounds` semantics (inclusive-end ≤ TOP) are the identical accepted range — no byte of daylight between them. |
| Whole-extent coverage | **VERIFIED.** In `load_elf`'s PT_LOAD loop the gate order is exactly the sanctioned chain: `p_filesz > p_memsz` refuse (:238) → `p_memsz == 0` skip (:242) → `seg_end_file = p_offset.checked_add(p_filesz)?` + `> elf_data.len()` refuse (:246-249) → `start_vaddr >= USER_SPACE_LIMIT` refuse (:256) → `end_vaddr = start_vaddr.checked_add(p_memsz)?` (:261) → `end_vaddr > USER_SPACE_LIMIT` refuse (:262) → `segment_page_flags(p_flags)?` W+X refusal at the mint (:267) → page-align wrap check `end_page < start_page` (:270-277) → `vaddr_overlaps_reserved(start_page, end_page, initramfs_size)` (:284) → `num_pages > MAX_LOADED_PAGES` (:290) → per-page dedup → `loaded_pages_count >= MAX_LOADED_PAGES` refuse **before** `allocate_with_color` (:335-343) → copy slice `checked_add` chain + `src_end > elf_data.len()` bound (:370-385). Every phdr field the loader maps is bound-gated or checked: `p_vaddr`/`p_memsz` under the exclusive-end bound (a start below 2^47 that extends past it refuses — TCG craft B exercises this arm), `p_filesz`/`p_offset` under the file-slice bound, `p_flags` through the W+X mint, `p_align` unused (ELF vaddr≡offset-mod-align constraint is a correctness note at most, admits no out-of-half extent — benign). `e_entry` is both bound-gated (`>= USER_SPACE_LIMIT` refuse, :401) and span-gated into `loaded_pages[..]` (:405-415). |
| Every consumer | **VERIFIED.** The belt sits at the leaf on **both** map paths: `map_page_no_flush` (:483-485) and `map_huge_page` (:602-604) each refuse `PageFlags::USER` at `pml4_index() >= 256` (`"user page may not map into the kernel half"` ×2) BEFORE the `pml4_idx`/`table_at` walk — so even a caller that skipped the bound cannot land a USER leaf in the kernel-shared upper half. The huge-page split path runs *inside* `map_page_no_flush` after the belt (:510-528), unreachable for USER@≥256. `map_page` delegates to `map_page_no_flush` (:547-549). The unmap/translate/inspect surfaces (`unmap_page_no_flush` :676, `unmap_page_expect` :757, `translate` :827, `inspect_page` :879) take only kernel/pre-bounded VAs — every loader vmm call is `map_page` at bounded constants (telemetry `0x7FFF_FF00_0000`, inventory `0x7FFF_FE00_0000`, initramfs `0x6000_0000_0000`, stacks `0x7000_*`, component `0x7FFF_FFFF_F000` — all < 2^47). `new_for_process` copies PML4 slots 256-511 verbatim (`add(256 * 8)`, loader/mod.rs:115-121) — which is precisely why the leaf belt is load-bearing, and it is present. |
| The object/ deletion | **VERIFIED.** `kernel/src/object/` is absent entirely; `mod object` is gone from `main.rs`; kernel-wide grep census: `kernel_object` / `ObjectHeader` / `next_object_id` / `crate::object` — **zero** references (the live `FrameObject` at `cap/space.rs:261` is a different type, untouched). No orphan exports; the removed symbols were unreachable pre-deletion. |
| Minors/nits + notes honesty | **VERIFIED.** F-LO-1-2..7 land at the sanctioned shapes: W+X `Option` mint refusal propagated by `?` (the `panic!("W^X violation")` arm survives for non-loader callers — honest); reserved-window refusal via hoisted single-truth consts (`TELEMETRY_USER_VA`/`INITRAMFS_USER_VA`/`USER_STACK_TOPS` at loader/mod.rs:21-31, `INVENTORY_MAP_VADDR` shared) consulted before any map; `MAX_LOADED_PAGES` capacity precedes side effects; entry-in-loaded-span; filesz>memsz before the memsz==0 skip; ELFCLASS64/EM_X86_64 header gates intact. F-LO-1-8 machinery verified end-to-end: `services: [(ServiceName, u64, u64)]` owner_tid rows; `sweep_dead` probes `services[i].2` via `tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, …)`; `release` = cnode_revoke + swap-remove; `lookup` probes on hit (probe_armed-gated); admission sweep before REGISTRY_FULL; `probe_armed` self-bind conservative (unarmed ⇒ no sweeps); init mints the probe WRITE\|REVOKE at child-cspace slot 11 (`202 + agent_idx*10` staging, after the band-budget refusal at :892-898 — so a refused spawn never mints it). F-LO-1-10: `LOOKUP_RETRIES = 4096` + exhaustion park in vision_agent. The 9 notes' won't-fix rationales are each honest — they match the audit's own owner suggestions verbatim (A-1 panic-before-recovery-surface is real; A-2/A-3 unreachable per the audit itself; A-5 wire-semantics change is a real objection; A-6 pinned-verified; A-7 fail-closed is what the audit called it; A-8 documented-not-defective). |
| TCG evidence honesty | **VERIFIED — covers both bound arms.** The corrective's sidecar records spawned-ESP crafted-phdr legs: craft A (`phdr[1].p_vaddr = 0x0000_8000_0000_0000`, hole start) refuses at `[ELF] PT_LOAD vaddr in kernel space` → `Failed to load ELF binary` panic → `[FATAL] System halted`; craft B (`p_vaddr = 0x0000_7FFF_FFFF_F000`, `p_memsz = 0x3000`, start in user half / extent crosses 2^47) refuses at `[ELF] PT_LOAD segment extends into kernel space` → same panic chain. An intermediate craft (filesz left at 0x2f160) is refused at the earlier F-LO-1-6 gate — confirming gate ordering under TCG. Baseline-vs-base logs identical modulo phys/timing noise, including the PREEXISTING tail #PF. **The band-budget caveat is honest**: `demand > agent_frame_budget` → `[loader] agent spawn refused: band budget` (init/src/loader.rs:892-898) is preexisting machinery (phase29 `d05e0190`, F-29-03) ordered strictly before the F-LO-1-8 probe mint (:1009-1031) — the registry spawn being refused on the debug profile is a NEW-ish preexisting bound, not a regression the caveat hides; the corrective disclosed it rather than claim a leg that never ran. The registry sweep itself is source-verified above; its runtime proof awaits a profile where registry.elf fits the budget — disclosed, not obscured. |
| Fidelity | **VERIFIED.** `r_lo_corr`'s pins were re-derived against merged code at real close: the mechanism needles (`USER_CANONICAL_TOP + 1` derivation, both belt sites, `vaddr_overlaps_reserved` before the map loop, capacity-before-alloc ordering, entry span check, deletion census, sweep machinery, bounded lookup) all land in the true fn bodies — the `fn_body` slices bound at the next `\n    fn ` marker (a mild over-slice past column-0 items in a few spots, but every asserted needle verified inside the real body — non-vacuous). The re-aimed `r_lo_audit1` pins checked line-by-line: they assert post-fix truth at equal-or-greater strength (including the PML4-copy `add(256 * 8)` and unconditional `pt.entries` write mechanism anchors). Recount cell `(246, 146_500)` mechanically re-derived — the merge `0cfda761` itself re-aimed the cell from `146_434` (lane-cut truth) to merged truth (its `+12` comment attributes only the lane's own delta; the rest came from interleaved merges — arithmetically sloppy prose, exact cell). Report/ledger/sidecar pins' asserted shapes all verified present. |

## Per-finding verdicts on the corrective's dispositions

| finding | corrective claim | review verdict |
|---------|------------------|----------------|
| F-LO-1-1 (M) — USER_SPACE_LIMIT 2^63 bound | FIXED — derive from USER_CANONICAL_TOP, whole-extent checked, abi literal unified, leaf belt ×2 | **VERIFIED** at the claimed shape and stricter than suggested — the audit's owner suggestion was a bare `0x0000_8000_0000_0000` literal; the landed bound derives from the paging layer's own constant, so a user-half geometry change can never drift the two apart. Whole-extent under checked_add (start AND end gated). Belt at the leaf on both map paths — the fix does not trust the caller. |
| F-LO-1-2 (m) — W+X at mint | FIXED — Option + `?` | **VERIFIED** — `segment_page_flags -> Option<PageFlags>` refuses `(PF_W|PF_X)`; load path propagates; panic arm unreachable from the loader. |
| F-LO-1-3 (m) — reserved-window collision | FIXED — `vaddr_overlaps_reserved` pre-map | **VERIFIED** — all hoisted bands + cfg-gated consumer band + initramfs extent consulted before the map loop. |
| F-LO-1-4 (m) — MAX_LOADED_PAGES arm after map | FIXED — precedes side effects | **VERIFIED** — capacity check at :335 precedes `allocate_with_color` at :343. |
| F-LO-1-5..7 (n) — entry span / filesz-memsz / header gates | FIXED | **VERIFIED** — all three at sanctioned shape. |
| F-LO-1-8 (m) — registry dead-holder rows | FIXED — owner_tid + tcb_bind_thread sweep + init-minted probe | **VERIFIED** — machinery complete; probe slot 11 is free in the registry's child cspace (named band 0-10, domain band 96+; no competing mint); mint ordered after the band-budget refusal. Runtime coverage caveat: debug-profile band budget refuses the registry spawn before the mint — preexisting (`d05e0190`), disclosed. |
| F-LO-1-9/10 (n) — dead object/ deletion; vision bounded lookup | FIXED | **VERIFIED** — zero-ref deletion census; `LOOKUP_RETRIES = 4096` + park. |
| Notes A-1..A-9 | A-4/A-9 fixed; rest won't-fix/verified | **VERIFIED** — each rationale matches the audit's own assessment; nothing smuggled. |

## Whitelist fallout (recorded verbatim for the architect)

`| lo-` is a NEW ledger family and `pub mod r_lo_rev1;` lands at
lib.rs END — every prior lane's frozen successor whitelist that
predates `| lo` trips on this row. The failures are enumerated
verbatim in the sidecar's gate section (expected class — review-lane
convention: recorded, not re-aimed; the architect's merge admits the
family). This lane's own 14 pins pass.

## Gates

```
cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib
tools/check-abi-freeze.sh
```

Verbatim outputs in `kernel/logs/solo-integration/lo-rev-1.cmd.txt`.

TCG-only evidence, never hardware. Read-only on `kernel/src`,
`user/`, `init/`, `bootloader/`, `shared/` — reported, never fixed.
