# SWEEP_W13_POST_MERGE — serial-suite re-aims after w10-guest-tick + w13-pic-8259 chains

Lane: `sweep/w13-post-merge` cut from `origin/wave1/integration @e45c0ca15`.
Suite: `7767 passed / 364 failed / 19 ignored` → **`8131 passed / 0 failed / 19 ignored`**.
Production code touched: **ZERO**. Pin/literal/doc-cell re-aims only, each carrying
`/* Re-aim (sweep-w13): <cause> */` (or the file's own re-aim convention).

## Merged deltas driving the drift

| Source chain | Fused delta |
|---|---|
| w10-guest-tick (impl#143/rev#145/corr#149) | kernel/src: `vmxrun.rs` +16 LoC (intr-info ty-encoding), `cap/space.rs` +1; init/src/loader.rs +6 (DRIVER_DOMAINS pic spec entries); TRACK-U +3 END rows |
| w13-pic-8259 (impl#146/rev#148/corr#151) | vmm_smoke: `pic.rs` +620 (new), `consumer.rs` +697 (Pit2 channel-arg API + count_down per-grain debit), `linux_leg.rs` +501, `acpi.rs` ±11 (PCAT_COMPAT=1); TRACK-U +3 END rows |

## Verbatim recounts (all reproduced live, not assumed)

| Census | Before pin | Recounted truth |
|---|---|---|
| TRACK-U-NATIVE-USERLAND.md `\| ` rows | 559 | **565** (+6 END rows) |
| kernel/src files | 248 | **248** (unchanged) |
| kernel/src LoC | 160_153 | **160_170** (+17: vmxrun +16, space.rs +1) |
| kernel/src unsafe | 638 | **638** (unchanged) |
| kernel/src asm | 141 | **141** (unchanged) |
| kernel/src/arch/ cluster (R0_14) | 18,182 | **18,181** (w10 claimed +17; vmxrun lands +16) |
| kernel/src/cap/ cluster (R0_14) | 18,254 | **18,255** (space.rs +1) |
| init/src total | 6_835 | **6_841** |
| init/src/loader.rs | 4_745 | **4_751** (+6 DRIVER_DOMAINS pic entries) |
| cap/space.rs | 16_324 | **16_325** |
| stage_span band | 3888..3964 / demand 76 | unchanged — no pin disagreed with the documented arithmetic |

## Per-root table

| Root class | Tests (count) | Fix | Before → after |
|---|---|---|---|
| TRACK-U census literal | ~120 pins (`559` / `rows, 559` / `554/555/561/562` lane cells) | re-aimed to `565` + sweep marker | red → green |
| kernel/src census (LoC cells) | ~110 pins (`160_153`/`160153`/`160,153`) | `160_170` + marker; census tuples keep `value + chain` adjacency — marker moved to a `// Re-aim (sweep-w13)` provenance line (b538af30e convention) | red → green |
| cap/space.rs census | r_cnode_audit1 (2 asserts) | `16_324` → `16_325` | red → green |
| init/src census | c6-style `assert_eq!(total, N,` cells + merge8 audit needles | `6_835` → `6_841` with the number kept directly before the comma (comments after it) | red → green |
| loader.rs census | init census cells | `4_745` → `4_751` | red → green |
| arch/ cluster (R0_14 + r_exp_irq) | doc cell + 1 pin | `18_182`/`18_165` → `18_181` | red → green |
| R0_14 unsafe cell | r42_2 cell-parser | w10 had moved two comments INTO the `**332**` cell, breaking `num()`; comments relocated to the notes cell, `332` restored | red → green |
| lib.rs END decl admits | ends_with OR-lists in r_ipc_fase1/2/3, r_rev_w9_nhc | appended 6 chain decls (`r_w10_guest_tick` … `r_corr_w13_pic_8259`) + marker | red → green |
| Meta-needle verbatim arms | r_u26 (r_u23 provenance), r_corr_w4_bzimage + r_corr_w5_srn (lib.rs corr arm), r_plat_rev1 (r_plat_corr arms) | value bumped inside verbatim arm copies, comment chains preserved: `160_153` → `160_170` | red → green |
| Pit2 channel-arg API | r_w8_sparse_init_null, r_rev_w8_sin, r_w12_pit_rtc_rev1, r_corr_w8_sin needles | `write_mode()`→`write_mode(p1)`, `write_data(p1)`→`write_data(1, p1)`, `read()`→`read(1)`, `read()`→`read_port_b()` (0x61 gate edge) | red → green |
| count_down per-grain debit | r_corr_w8_sin f2 needles | re-aimed to `PIT2_TICKS_PER_EXIT / PIT2_TICKS_PER_GRAIN`, `c.count = if c.periodic { c.reload } else { 0x1_0000 }`, `c.count = left - ticks;` | red → green |
| V_IRQ injection needle | r41_1 | `set_int_control(1 << 8)` → `Some(vector) => (vector as u32, 1 << 8), // V_IRQ` (vm.rs:2601 tuple arm) | red → green |
| vmxrun ty-encoding needle | r_rev_w9_nhc | re-aimed to `let ty = if vector == 2 { 2u64 } else if vector < 32 { 3 } else { 0 };` + `\| (1u64 << 31),` | red → green |
| CPUID max leaf | r_w4_bzimage_consumer | `0x15` → `0x16` (w10 added tsc-crystal + proc-freq leaves) | red → green |
| PCAT_COMPAT flags | r30_3 | `0` → `1` — w13-pic-8259 emulates the 8259/IOAPIC pair (acpi.rs writes 1) | red → green |
| currency-record offsets | r30_6 | `block[..900]` char-boundary panic → window now ends at the gate's closing `}` (`block.find("\n        }\n")`) — records at +708/+758/+807 after corr-w10's reported_exception match moved into the gate | red → green |
| disjunct-admission census | r_audit_merge2 | `25` → `26` — the write_mode disjunct gained a Re-aim marker | red → green |
| sibling census needle | r_corr_w9_iommu, r_corr_w10_ddenv | `"rows, 559"` → `"rows, 565"` | red → green |
| usize-suffix repair | r_cnode_rev1 | `16_325 /* marker */usize` → `16_325usize /* marker */` (E0423 fix) | compile |
| defect pins | defect_n_w5sn_rev1_r014_cluster_census, defect_m_w3sp_rev1_pending_orphans_live_leaf | untouched — cleared by the R0_14 fix / root fixes; still expected-red semantics | red → green |
| PoisonError cascades | ~78 | model-test statics poisoned by the true panic roots above; all cleared once roots closed | red → green |

## REAL defects

None. Every failing needle traced to a deliberate documented change in the two merged
chains. No production file received a byte; no invariant was weakened (re-aims move
pins to verbatim-recounted truth; the r30_6 window is bounded by the gate's own
closing brace — tighter than the prior fixed-width heuristic).

## Gates

| Gate | Result |
|---|---|
| serial suite (`--test-threads=1`, `/tmp` CWD) | **8131 passed / 0 failed / 19 ignored** |
| `tools/check-abi-freeze.sh` | PASS (all 62 manifest-touching transitions amendment-covered; frozen surface identical) |
| `rustfmt --check` on touched files | clean (0 diffs in the 256 touched files; residual drift only in untracked-path `#[path]` includes: `init/src/loader/claim_span.rs`, `libveridian/src/syscalls.rs` — not touched, zero bytes) |

Verbatim tails: `kernel/logs/solo-integration/sweep-w13-post-merge.cmd.txt`.
