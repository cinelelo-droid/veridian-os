# REVIEW-INTERNAL-PHASE38 — internal adversarial + fidelity review (P38-R8)

Lane `p38/rev` off `hoplite/parion-f1e092d0` (head `0978ca22` at review
open — all of 38.1–38.8 + 38.2b merged; the interleaved `ai g-corr`
pins merge `8c0ed114` and the phase-39 planning rows also in range).
Review is read+pin only: report + pins, nothing else. Pins in
`kernel/tests/r01a-host/src/r38_rev.rs` (×8), registered `lib.rs` :7687.

**Verdict: SOUND — 0 critical / 0 major / 2 minor / 2 notes.**

Every TCG evidence claim in the 38.2/38.2b ledger rows reproduces
verbatim from the committed raw logs under `kernel/logs/r38-2/` and
`kernel/logs/r38-2b/`. Every pinned source site was re-read at this
head. The milestone is honest: QEMU's virtio-gpu/keyboard/tablet
attached for real, MSI-X armed at `mc=0x80000000` with `vectors=3`
read back out of the device's own table-size field, the IRTE band
exhausted exactly where the ledger says it would, and every did
quiesced and detached cleanly under the teardown plan.

## Findings

### Minor

**m-38-1 — the TCG-exercise prose attaches the host-pinned 128×2 MiB
chunk arithmetic to a run that minted 4 KiB chunks and zero PS leaves.**
`docs/ring0/HYPERVISOR_STATE.md`:445-448, under "Exercised under TCG on
the ptgpu set (38.2)", says the gpu's BAR4 `leaves=4` is "the 256 MiB
`max_hostmem` window minting as 128 × 2 MiB chunks under
`MAX_CLAIM_IOMEM_MINTS=192` (never `size_bits=28`, never 256 per-page
caps)". The committed log contradicts the attribution:
`pt gpu ddenv corroborated dev=0x2000 gen=3 mmio=5 136@0xc10c7000
137@0x800004000 138@0x800005000 139@0x800006000 140@0x800007000`
(`r38-2b/ptgpu-ir1/r38-2-pttcg.r1.log`:518) — the TCG claim minted
**5 chunk caps, all 4 KiB** (1× common_cfg window + 4× BAR4's 16 KiB
extent); `leaves=1`/`leaves=4` (:620/:627) are 4 KiB NPT leaf installs,
and no log across the whole `ptgpu-ir1` set carries an `NPT map leaf`
line — the PS machinery was never exercised on TCG at all. The
128×2 MiB enumeration is real — but it is the `r38_3` host-oracle
evidence (greatest-admitted-member table, `remaining < 1 GiB` → 21),
not TCG output; the paragraph cites it in the next breath as
"Host-pinned: `r38_3` ×22", so the truth is present — the sentence
order just reads the TCG line as the source of the arithmetic.
`docs/ring0/IOMMU_STATE.md`:393 has the adjacency too: on a row titled
"Folhas PS-bit (NPT/EPT)" the T-cell reads "gpu bar4 = 4 chunks →
`leaves=4` via barmirror" — literally true (4 chunks × 4 KiB = 16 KiB
→ 4 × 4 KiB leaves) while the row's surface text describes PD-PS
2 MiB / PDPTE-PS 1 GiB machinery that TCG never installed.
Disposition: prose-only doc correction on a later doc touch — the
mechanism claims in both docs are accurate; only the exercised-under-
TCG attribution overstates. Review-lane rules: report, never fix.

**m-38-2 — DDENV corroborate and the claim plan disagree on the
dma-slot precondition for an uncovered-but-dma-scoped PCI record, so
occupancy can name a slot the claim never minted.**
`kernel/src/cap/space.rs`:2909 mints `ClaimSlot::Authority(DeviceDma)`
iff `resources.dma_scope().is_some() && dma_covered` (resolve-time
`Covered` for PCI; unconditional for Platform). `shared/src/ddenv.rs`:
351-355 emits `dma_authority_slot = slot; slot += 1` keyed on
`rec.has_dma_scope != 0` alone — and `inventory.rs::resolve()`'s
`window_len` (`shared/src/inventory.rs`:267-271) counts the dma slot
the same way. For a PCI record whose scope resolves **uncovered**
(fence-deny posture, or a record authored before coverage), the kernel
mints `handle` at slot S (skipping the dma slot) while DDENV reports
`dma_authority_slot = S` — the handle's real slot — and
`handle_slot = S+1` — an empty slot. A domain that reads occupancy
sees a dma-authority cap where the handle lives and a dangling handle
slot one past the minted run: occupancy lies by a one-slot swap.
Contained: the divergence requires an uncovered-but-dma-scoped record,
which the TCG set never produces (every scoped device resolves
Covered), and every downstream consumer of a misplaced slot fails
closed (`ddenv-window-incomplete` at `vmm_smoke/src/pt_leg.rs`:984;
the attach door's `VirtioDevice` type + READ + `entry.active` lattice
at `space.rs`:4824-4854). The `has_dma_scope` keying is pre-existing
DDENV-v1 shape — A-38-1's v2 rework preserved it rather than fixing
it. Disposition: worth a named corrective row in a future lane — the
fix is a one-line gate (`has_dma_scope && resolve == Covered`) on the
corroborate/window_len side, not the claim side, which is stricter.

### Notes

**n-38-1 — a stale `MAX_CLAIM_IOMEM_PAGES` name survives in an r33_3
doc comment.** `kernel/tests/r01a-host/src/r33_3.rs`:336 narrates the
retired 72-mint per-page constant while the body correctly re-pins the
chunk math ({21,21}+256×12 = 258 > 192). Test honest; comment stale.

**n-38-2 — `is_address_in_usable_ram`'s unchecked `phys+size` is the
same shape 38.8 already surfaced verbatim.** `kernel/src/cap/space.rs`
:7700 — re-checked: every caller bounds `size` by the object's own
`size_bits` (≤ 2^30) and `phys < 2^52` is belted before the add, so the
wrap is unreachable on x86_64; a phys that would wrap is refused
earlier. Observation, not a contract violation — agrees with 38.8's
own disposition, record-only.

## Row-by-row verdicts

1. **Chunk enumeration honesty — verified, pinned.** One enumerator
   serves every consumer: `iomem_chunk_size_bits` picks the greatest
   admitted granule dividing `phys` and fitting `remaining`
   (`shared/src/ddenv.rs`:88-98 — table `{30,21,12}`, 28 is not in the
   set), and `window_chunk_count` (:103-112) walks the same cursor the
   claim mint loop advances (`space.rs`:2876-2896,
   `cursor += 1u64 << size_bits`). Occupancy can never diverge from
   mints by construction — the DDENV entry's `chunk_count` and the
   minted cap run are the same number twice. A crafted spec cannot
   mint holes: the cursor is unconditional and always advances inside
   the window; the `MmioWindow::new` 4 KiB-alignment invariant
   (`device_tree.rs`:122-133, re-checked at :2869) keeps the walk
   total. The pinned claims hold: 256 MiB @ 1 GiB-aligned phys yields
   `size_bits=21` since `remaining < 1 GiB` (128×2 MiB — never 28, a
   value absent from the table), the budget is `MAX_CLAIM_IOMEM_MINTS`
   =192 counted in chunks and refuses `Failed` at mint 193 rather than
   truncating, and the TCG corroboration consumed real chunk counts
   (e1000 mmio=68: 33+35-chunk windows of 4 KiB — the 16 MiB e1000 BAR
   window has a 4 KiB-aligned-but-not-2 MiB edge, honest).
   Pin: `r38_rev_single_chunk_enumerator`.
2. **DDENV v2 fidelity — verified, one divergence (m-38-2).**
   `DDENV_VERSION=2`, `DdenvMmio` 24 B with `chunk_count` at offset 18,
   corroborate advances `slot` by `chunk_count` (`saturating_add` —
   an over-u16 aggregate saturates, never wraps); the v1 gate is the
   version-equality check `ddenv.version == DDENV_VERSION`
   (`userland_rt/src/lib.rs`:99) — typed refusal. `MAX_CLAIM_WINDOWS =
   INVENTORY_MAX_MMIO = 4` bounds declared window **records**, not
   mints — the 38.2b note's semantics hold exactly: records per device
   ≤4, mints per claim ≤192, the two budgets are different objects.
   The one lie a domain can observe is m-38-2's uncovered-scope slot
   swap — fail-closed downstream, unreachable on TCG, pre-existing.
3. **ROM `0x30` probe — verified, pinned.** `ROM_BAR_ARM_VALUE =
   0xFFFF_FFFE` (`main.rs`:825) — bit 0 (decode enable) held CLEAR for
   the whole armed window, so the armed ROM BAR cannot decode even
   while probed. Order source-pinned and re-verified: COMMAND written
   with `command & !COMMAND_MSE_BME` → BARs armed `0xFFFFFFFF` + ROM
   `0xFFFF_FFFE` → masks read → ROM dword restored → BARs restored →
   COMMAND restored. There is no enabled-state window: MSE stays
   masked until after restore, and COMMAND restore is last. The
   e1000-vs-virtio divergence is genuinely covered — e1000 reports
   `rom=0xfff80000` (sized), the virtio set `rom=0x0` (absent), and the
   shadow row exposes both shapes verbatim. Pin:
   `r38_rev_rom_probe_enable_held_clear`.
4. **MSI-X on ptgpu — verified, pinned.** `MSIX_MSG_CTRL_DOOR_MASK =
   0xC000_0000` in both twins — exactly Enable + FunctionMask writable;
   the caller-side `value32 & !mask != 0` refusal (`space.rs`:3215)
   precedes the RMW `(current & !mask) | (value & mask)`
   (`ecam.rs`:424-430), which preserves cap-id/next/table-size
   verbatim. The vectors count is honest: the armed `mc=0x80000000`
   write reads back `0x80028411` — table-size 0x0002 + irq-line bits —
   i.e. `vectors=3` came out of the device's real table-size field,
   not the vmm's claim. `BandExhausted` is honest and is NOT the
   vector band: `ir_table_size_sel(251)` sizes a 256-entry table and
   `IrteBand::new(252, 256)` leaves capacity 4 (`intel_vtd.rs`:1054,
   `intel_ir.rs`); e1000 holds IRTE 255 and the gpu's three binds take
   254/253/252 (`IRTE cleared+IEC index=255/254/253/252` at teardown
   :780+), so kbd/tab hit `CapacityFull → BandExhausted` rc=…ee
   verbatim. The MSI-vector band (152..168×16) and BOUND_INTERRUPTS
   had room — the refusing resource is exactly the authored-IRTE tail
   the ledger names. Pin: `r38_rev_msix_mc_bounded_two_bits`.
5. **Attach-completion honesty — verified, pinned.**
   `register_claim_facing_virtio` (`boot_selftest.rs`:323-463) mints
   ACTIVE handoff entries, but the entry alone is never a handle: the
   attach door requires a `VirtioDevice` cap, which exists only when a
   claim on that record's own BDF mints it
   (`claim_handoff_index`→`entry_index_for_bdf`, `space.rs`:1136-1147
   — an unclaimed target mints the tagged-inert `CLAIM_HANDLE_TAG`
   handle, which refuses typed at the door's cap-type + active
   lattice). Per-BDF idempotent (`entry_index_for_bdf(dev.bdf)`
   skip). The fresh LOCAL `DeviceBroker::new(&broker_manifest)` per
   device (`:436`) dies with the call — `PHASE2_BROKER.issued_dma`
   is untouched, and `deliver_mmio` is bounded by the inventory's
   authored window (`w.phys() <= bar_phys && bar_phys < w.end()`).
   `VIRTIO_DEVICES`=4 holds 4/4 — the accepted limitation is real
   and recorded. Pin: `r38_rev_claim_facing_registration`.
6. **Re-claim/generation fidelity — verified, pinned.** The RECLAIMED
   word packs exactly the claimed lanes: `reclaim_bits = gen2 << 8`
   (e1000, `loader.rs`:3675) then `|= g << (16 + 8 * rpos)` (:3775) —
   gpu at bit 16, kbd at 24, tab at 32 — signalled once via
   `PT_I2D_RECLAIMED | reclaim_bits` (:3784) and decoded per-lane by
   the vmm (`PT_GEN_SHIFT=8`, `pt_leg.rs`:211). Gen-2 claims mint at
   `anchor_base + len + idx`; `gen2 live gen=7/8/9` reproduced at
   teardown. Stale-gen attach is dead by construction — gen-1 caps
   die with the anchor revoke (`[init-pt] anchor revoked` … `SYS_CNODE_REVOKE:
   target slot is empty` tail verbatim). Pin:
   `r38_rev_reclaimed_gens_packed`.
7. **NPT/EPT mirror fidelity — verified machinery, doc overstatement
   (m-38-1).** A mis-sized leaf is unconstructable: the leaf granule
   is the frame object's own `size_bits` — the vm.rs door admits only
   `{12,21,30}` (`IOMEM_CHUNK_SIZE_BITS.contains(&size_bits)`,
   `vm.rs`:711/:5892), `map_ps_leaf` requires both ends leaf-aligned
   and refuses on any live slot at the leaf level (`svm.rs`:626-704 —
   never orphans a table pointer or a covering leaf), `unmap_4k`
   refuses PS leaves, `unmap_leaf` is leaf-atomic at all three levels,
   `translate` terminates early on PS at PDPT/PD, and the tracker
   coalesce predicate carries `granule_bits` + `uc` so a 4 KiB leaf
   never fuses into a 2 MiB reach. But the TCG evidence is 4 KiB-
   leaf-only — zero `NPT map leaf` lines in the whole r38-2b set —
   and HYPERVISOR_STATE attaches the host-pinned 2 MiB arithmetic to
   the exercised-under-TCG sentence: m-38-1.
   Pin: `r38_rev_ps_leaf_machinery`.
8. **Suite/delta integrity — verified.** 2515 (38.8's floor) → 2530
   at this head: +15 = `r38_8` ×3 + the interleaved `ai g-corr` merge
   `8c0ed114` ×12 — arithmetic re-derived from `git log`. No test
   asserts a removed/renamed symbol: the only `MAX_CLAIM_IOMEM_PAGES`
   reference left is n-38-1's stale comment. Three 38.8 dispositions
   spot-checked honest: (a) `vbridge` carried — `VBRIDGE_ELF` staged
   with the absence recorded verbatim, never fabricated; (b) the
   MSI(`0x05`) dead letter sealed — the exercised set authored MSI-X
   `0x11` only (`authored=0x0x98:0x11` on all three shadow builds), no
   `0x05` cap exists to write through; (c) `IPC_TIMEOUT_ARMED`
   carried-to-39.8 — a debug print, correctly out of scope for this
   structural sweep. Ledger completeness: every 38 row Status=done +
   commit recorded; append order preserved; this row lands at END.
9. **Reproduction — verified verbatim.** Every claim re-derived from
   `kernel/logs/r38-2b/ptgpu-ir1/r38-2-pttcg.r1.log` and the sibling
   cells; see the evidence appendix.

## Suite honesty

`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
kernel/tests/r01a-host/Cargo.toml`
→ `test result: ok. 2538 passed; 0 failed; 19 ignored; 0 measured; 0
filtered out` (+19 doctests) at gate — 2530 at review open + 8
`r38_rev` pins. Never decreased.

## Diff hygiene

`git log -25` — the phase range is inside lane ownership (ddenv.rs,
inventory.rs, space.rs, svm.rs/vmx.rs, vm.rs, main.rs ROM probe,
ecam.rs, boot_selftest.rs, cfgshadow/barmirror/msi/pt_leg, loader.rs,
tools/, docs tails, kernel/logs, plan) plus the interleaved
`ai g-corr` merge (own ledger) and the phase-39 planning rows
(own files). No `cargo fmt --all` damage: no mass-whitespace hunks in
the phase range. Review branch adds only: this report, `r38_rev.rs`,
the `pub mod r38_rev;` line, the sidecar, the ledger row — plus the
one stale-pin refresh in `r38_8.rs` per the 37.6 convention (its END
assertion predates this review's row: `38.8` closes the
implementation rows, `38-rev` is last).

## Evidence reproduction (the greps, verbatim)

```
$ grep -nE "ddenv corroborated|leaves=|attach=|detach=|vectors=|bound idx|arm mc=|refused|QUIESCE|IRTE cleared" \
    kernel/logs/r38-2b/ptgpu-ir1/r38-2-pttcg.r1.log
518:pt gpu  ddenv corroborated dev=0x2000 gen=3 mmio=5 136@0xc10c7000 137@0x800004000 … 140@0x800007000 irq=10@141 dma@142 handle@143
519:pt inp kbd ddenv corroborated dev=0x2800 gen=4 mmio=5 144@0xc10c6000 … 148@0x80000b000 dma@149 handle@150
520:pt inp tab ddenv corroborated dev=0x3000 gen=5 mmio=5 152@0xc10c5000 … 156@0x80000f000 dma@157 handle@158
620:pt gpu mirror bar1 mapped leaves=1 gpa=0x8200000
627:pt gpu mirror bar4 mapped leaves=4 gpa=0x8201000
645:pt gpu attach=Ok
646:pt gpu msi chain cap@0x98:0x11 cap@0x84:0x9 cap@0x70:0x9 cap@0x60:0x9 cap@0x50:0x9 cap@0x40:0x9
647:pt gpu msi vectors=3
650/654/658:pt gpu msi bound idx={0,1,2} addr=0xfee01f{d0,b0,90} data=0x0
660:[SYSCALL] SYS_DEVICE_CFG: msix mc bdf=0000:00:04.0 off=0x98 enable=1 fmask=0
661:pt gpu msi arm mc=0x80000000 readback=0x80028411
662:pt gpu msi doorbell refused
663:pt gpu teardown plan steps=14      665:[P35-QUIESCE] did=2 cleared=1
670:pt gpu detach=Ok
713/728:pt inp kbd attach=Ok … detach=Ok   (717/719: msi refused idx={0,1} rc=0xffffffffffffffee; QUIESCE did=3)
tab: attach=Ok … detach=Ok               (msi refused rc=…ee verbatim; QUIESCE did=4)
780-793:[init-pt] anchor revoked ×3; IRTE cleared+IEC index=255/254/253/252
```

```
$ grep -rn "NPT map leaf" kernel/logs/r38-2b/ptgpu-ir1/        → 0 hits (zero PS installs on TCG)
$ grep -n "attach refused" kernel/logs/r38-2b/ptgpu-ir0/*.log  → pre-drain rc=0xfffffffffffffff9 verbatim
$ grep -n "attach refused Door rc=0xfffffffffffffff8" …r1.log:581  (e1000 — never registered, honest)
```

## Exit recommendation

Phase 38's claim stands: the chunk-granular claim machinery is honest
end-to-end (one enumerator, one budget, chunk-counted), the ptgpu TCG
milestone is verbatim-reproducible, the attach completion is
authority-gated exactly as claimed, and the MSI-X/ROM/PS surfaces are
bounded as pinned. Two minors worth later rows: m-38-1's doc
attribution (TCG line wearing host-pin arithmetic — fix the prose,
the mechanism claims are all true) and m-38-2's DDENV/claim
dma-slot precondition divergence (fail-closed, unreachable on TCG,
pre-existing — the one-line corroborate gate belongs to a future
lane). The two notes are record-only. **SOUND.**
