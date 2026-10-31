# REVIEW-INTERNAL-PHASE32 — 2026-09-21 (32-rev)

**Verdict: SOUND** — 0 critical / 0 major / 2 minor / 4 notes.

Phase 32's evidence claims hold up under the committed artifacts: every
T marker spot-checked exists verbatim in the raw r32-4/r32-6 logs under
both intremap postures (N=3 each), all K legs are recorded run-ready and
self-labeled not-evidence, the H pins exist in the suite and pass
(2037/0/19 + 19 doctests re-verified this review), and the diff stays
inside the declared lanes (P32-R10). The two minors are latent
robustness defects on hostile edge inputs — neither blocks the exit
gate; both carry a corrective shape for a Phase-33 carry. The review
adds no code and changes no evidence.

## Findings

### m-32-1 (minor) — `author_bar_pages` phys+page arithmetic can wrap; the "cannot overflow" comment is false

`kernel/src/platform/iommu_wiring.rs:579-581` — the per-page loop
computes `MmioWindow::new(phys + page as u64 * 0x1000, 0x1000)` with the
comment "`phys + page*0x1000` cannot overflow once `first` is <…>".
For a probed BAR base `phys ≥ 0xFFFF_FFFF_FFFF_D000` (any 4 KiB-aligned
u64 near the top of the address space) the addition wraps **before**
`MmioWindow::new` sees it: release builds silently author a window at a
low wrapped phys (a device-tree MMIO record over RAM — subsequently
dead-ended by the IoMem retype `in_usable` refusal, but the bogus window
is journal-committed and participates in the global phys-overlap check
against *other* devices' real windows); debug builds panic on the
overflow check. The input is host/firmware-controlled BAR contents —
not reachable on QEMU's e1000 today — but the fail-open direction on a
device-probed value is exactly the class the authoring leg exists to
fail-closed on.

*Corrective shape:* `phys.checked_add(page as u64 * 0x1000)` →
`BarUnaligned` (or a new `BarRangeOverflow` verdict — the
`EndpointMmioVerdict` enum has headroom under `MAX_MMIO_VERDICTS`).
One H pin in `r32_2::unaligned_memory_bar_refuses`' family: BAR probe
with `phys = u64::MAX - 0xFFF` asserts a typed verdict, not a wrap.

### m-32-2 (minor) — `BarMirror::unmap_bar` partial failure wedges the BAR's mirror state

`vmm_smoke/src/pt/barmirror.rs:267-282` — `unmap_bar` walks pages
forward and `?`-returns on the first door refusal at page `p`, leaving
`installed[bar]` = `{old_gpa, mapped: true}` while pages `0..p` are
already unmapped door-side. Any retry restarts at page 0 — now an
unmapped GPA — and refuses again, so the BAR can never be unmapped or
reprogrammed. Unreachable in practice today (the door refuses unmap
only on absent leaves, and the mirror only unmaps leaves it installed),
but it contradicts the model's own "typed refusals, no partial commits"
doc header — a door failure here produces exactly the partial,
untracked divergence the header rules out.

*Corrective shape:* on `UnmapFailed` at page `p`, record the surviving
suffix (`installed[bar].gpa = base + p*PAGE` plus a residual-count
field, or split `Installed` into per-page bits) so a retry resumes at
`p` instead of re-walking freed leaves; or clear `installed` up front
and journal the residual for the teardown orderer.

### n-32-1 (note) — IOAPIC `eoi` matches in-flight on the *current* RTE vector; masked asserts don't latch `irr`

`vmm_smoke/src/pt/ioapic.rs` — `eoi` clears in-flight entries whose
recorded vector equals the vector decoded from the *current* RTE. A
guest that reprograms the RTE (vector, or a masked→unmasked+revector
sequence) between `notify` and `eoi` leaves the in-flight entry
stranded: every later `notify` hits the coalesce gate and the pin
wedges until `unbind`. Relatedly, `notify` returns `Masked` *before*
latching `irr`, so an edge-triggered assert arriving while masked is
dropped rather than pended (level-triggered self-heals on re-assert).
Both are model-semantics gaps on guest-shaped writers the K legs will
exercise for the first time; record verdicts verbatim there before
hardening — the flat-file layout's open item (r32-k) is the right place
to land the fix if a literal select/window surface ever materializes.

### n-32-2 (note) — straddling config writes commit in-region bytes and drop the rest uncounted

`vmm_smoke/src/pt/cfgshadow.rs` — a write that straddles the
`PCI_COMMAND` half or the walked MSI-X region commits the in-region
bytes and silently discards the remainder (verdict `CommandForwarded` /
`MsixShadowed`, no `DropClass`). The histogram doc's "every guest config
write outside the whitelist lands in `DropClass`" is precise for
wholly-refused writes; partially-honored straddles are a different,
uncounted class by construction. Defensible semantics — flag the
convention in `kernel/logs/r32-7/config-write-histogram.md` at the next
sweep so a future reader doesn't hunt for a class that cannot exist.

### n-32-3 (note) — cap-walk lower bound + read/write alignment asymmetry

`vmm_smoke/src/pt/cfgshadow.rs` — `cap_ptr_of` bounds the next pointer
against the 256 B image but not `>= 0x40`: a device image whose cap
chain points into header space is walked as caps (a header dword
misclassified as cap 0x11 would expand the MSI-X shadow window over
header bytes — mislabeling, not mis-serving; the image is
device-sourced). Separately, `read` omits the write path's `Misaligned`
gate (a size-4 read at a non-dword offset is served); harmless —
reads don't mutate — but asymmetric with the documented taxonomy.

### n-32-4 (note) — ioapic decode-only fields + cosmetic truncations

`vmm_smoke/src/pt/ioapic.rs` — `active_low`/`remote_irr` are decoded
but not authoritative (disclosed in-file); `LineOutOfRange`'s
`line as u8` truncates a >255 line in the error variant (cosmetic —
the refuse already fired). Both recorded here so the K legs know the
pins are observational, not contractual.

## Axis ledger

1. **Evidence-class fidelity — PASS.** Spot-checked the committed raw
   logs, not the report text: `r32-4/intremap-{0,1}/r32-4-pttcg.r{1,2,3}.log`
   and `r32-6/intremap-{0,1}/r32-6-teardown.r{1,2,3}.log` carry the
   claimed markers verbatim — `pt cfg dword0=0x10d38086`,
   `STATUS=0x80283` (×2: gen-1 + gen-2 read-back), `VirtioDevice entry
   not found` + `rc=0xfffffffffffffff8`, `Bound IRQ 11`,
   `Authored { line: 11 }`, `DEVICE_CLAIMED`, DDENV tokens
   (`mmio=4`, `40@0xc10a0000`, `irq=11@44`, `dma@45`, `handle@46`),
   `teardown plan steps=12`, `re-claim gen=3`, `caps dead`, `gen2 caps
   live`, and exactly one `target slot is empty` drain line per run.
   The `pt teardown order=` line exists in all six r32-6 logs
   byte-identical
   (`D@0x8000000,D@0x8001000,I@0x8004000..I@0x8007000,R@0x8000000,R@0x8001000,F@0x34,F@0x35,F@0x36`)
   and is legitimately absent from r32-4 logs (the echo landed at 32.6).
   Every `.cmd.txt` sidecar records `marker_chains=present_in_order`
   per iteration. K legs are labeled K-pending / "not evidence"
   throughout `r32-k/NOTES.md` and the histogram's T column is honestly
   zero-by-construction.
2. **Door pins vs A-32-1/A-32-4 — PASS.** Rows 74/75 implemented as
   ratified: reg binding, IoMem+WRITE+CDT+`owner_cspace_root`+global
   `covers_hpa` exclusivity, EXEC/reserved refusal, UC leaf, `GMEM_UNMAP`
   release; dual `DEVICE_CFG` resolution (working entry + tagged-inert
   PCI-only decode), `<0x1000` dword-aligned reads, PCI_COMMAND-only
   masked-RMW writes (`0x0407`, status half written 0 — RW1C safe),
   ownership under live claim generation.
3. **Authoring verdicts vs `MmioWindow` gates — PASS.** Read-only
   probes (`read_bar_dwords` only), per-page `len=0x1000` slices,
   ≤`MAX_MMIO_WINDOWS` bound, fail-closed verdicts; the GSI-11
   relocation is honest — the declared test record moved 11→5 and the
   e1000's probed INTxA→GSI-11 route mints `Authored{11}` without
   collision; the re-pins are +7-line headers over verbatim content.
4. **Attach-verdict honesty — PASS.** The recorded refusal is the real
   path: `[DMA] SYS_DMA_ATTACH_DEVICE: VirtioDevice entry not found` +
   `rc=0xfffffffffffffff8` in all six logs — the tagged-inert handle
   fails at handoff resolution upstream of §6.5; no fabricated
   `Blocked`. P32-R9 upheld.
5. **Histogram completeness — PASS (n-32-2).** All seven `DropClass`
   values are reachable and each is H-pinned; every `write()` refusal
   path calls `drops.note`. The only uncounted drops are inside
   partially-honored straddles — convention noted, no class hole.
6. **Scope vs plan (P32-R10) — PASS.** `git diff 5046b57..HEAD`: all
   non-log, non-test touches are inside the declared lanes
   (`cap/space.rs`, `vm.rs`, `svm.rs`, `vmx.rs`, `pci/ecam.rs`,
   `acpi/mcfg.rs` `Clone`-derive, `platform/*`, `main.rs`,
   `init/loader.rs` + `Cargo.toml`, `vmm_smoke/*`, `libveridian`
   shims, `tools/run-*` re-pins + the new pt runner, doc status-tails).
   The 32.1 `main.rs`/`mcfg.rs` additions are exactly the
   pre-dispositioned set. `docs/ring0/` edits are labeled status-only
   appends; no normative text changed.
7. **K-record — PASS.** `r32-k/NOTES.md` is executable-shaped with a
   verbatim build+launch block, the K-pending label on every leg,
   r31-k legs carried verbatim with deltas noted, 32-K1..32-K5
   recorded (32-K4 names this review's UC read-back check —
   `perms=0x800000000000001f` = P|W|U|PWT|PCD|NX against the
   `0x8000000000000007` WB contrast), both open items recorded
   (IOAPIC flat-vs-literal; R-LDD-5 order), and the 31-rev n-31-1(i)
   virtio-doorbell absorb appended.
8. **UC leaf — PASS.** `NptPerms::uc()` emits `NPT_PWT|NPT_PCD` on the
   IoMem arm; `NPT_PERM_MEM_UC` selector maps onto PTE bits 3|4.
   Symmetric EPT claim verified in `vmx.rs`: `EPT_PERM_MEM_UC` rides a
   bit-63 carrier stripped at leaf-write, emitting MT=0 (UC) vs WB=6.
   H-pinned via the `GMEM_BACKEND_TRACE` leaf record and asserted in
   `r32_1::iomem_map_commits_a_uc_leaf`.
9. **Adversarial hunt — PASS with findings.** Verified by construction:
   IoMem↔Frame phys classes are disjoint (retype provenance gate —
   IoMem refuses usable RAM, non-IoMem refuses non-usable phys — so no
   WB leaf can ever alias an MMIO page, and `gmem_map` rejects non-Frame
   caps outright); same-gmem alias, second-domain, and
   remap-after-unmap exclusivity all pinned; DEVICE_CFG
   offset/dir/alignment/value edges pinned; BAR-mirror hostile GPAs
   pinned incl. u64-wrap and door-side collision unwind; INV-PT-1's
   `dma == gmem_ram` equality gate refuses before any door call
   (IoMem correctly excluded — device pages aren't DMA targets);
   teardown plan is pure, witnesses precede door calls, and
   halt-on-first-refusal is pinned per-leg; the `pt` feature gate
   leaves non-pt init byte-identical (all deltas `#[cfg(feature="pt")]`,
   `pt_leg` self-detects on the DDENV line). Findings landed: m-32-1,
   m-32-2, n-32-1.
10. **31.2/31.3-style attention items on the pt surface — recorded.**
    The flat-file IOAPIC interpretation is the flagged open item;
    decode-not-authoritative fields, the eoi/vector-match wedge, and
    masked-no-pend semantics are recorded as n-32-1/n-32-4. None
    legitimize a silent behavior — all are disclosed conventions the
    K legs are already instructed to record verbatim.

## Dead axes (checked, nothing to record)

- `SYS_GMEM_MAP` WB-path bypass of IoMem leaves — impossible: IoMem phys
  can't mint Frame caps (retype provenance gate, INV-DD-12 for
  undeclared foreign ranges), and `gmem_map` type-checks `CapType::Frame`.
- Cross-root cap-copy of an IoMem cap — `owner_cspace_root` binds the
  claim minter's root; a copied cap in a foreign root fails the owner
  check.
- `unmap_4k` interval split — preserves `uc` on both halves.
- `book.attach` with empty sets — vacuous equality is consistent, and
  the door call is what the invariant exists to precede.
- Teardown `attached && !domain` shape — deliberately pinned
  (`attached_without_domain_emits_no_control_legs`), not a leak.

## Exit recommendation

Close Phase 32 at P32-R11: **SOUND**. Carry m-32-1/m-32-2 into the
Phase-33 residual list (or a 33.0 hygiene slice); the notes are
K-leg-side conventions — the box lands, the legs record, then decide.
Host suite unchanged by this review (doc-only): 2037/0/19 + 19
doctests, before and after.
