# AUDIT-MERGE-11-W1 -- first-parent merge-fidelity audit, `74bd22af..f643e7bab`

**Lane:** audit-merge-11 (wave1 line) | **Branch:** `audit/merge-11` |
**Scope:** every merge on the first-parent chain of `wave1/integration`
between the audit-merge-10 branch cut `74bd22af` and the tip `f643e7bab` --
**104 merges** plus 82 non-merge commits (186 first-parent commits total).
Artifact suffix `-w1` disambiguates this lane from the parion-line
`audit-merge-11` lane (docs/audits/AUDIT-MERGE-11.md, `1280fc0e`'s merge is
inside this window); the parion pin `r_audit_merge11.rs` and its marker-count
pins in `r_audit_merge14.rs` (`Re-aim (audit-merge-11)` = lib.rs x3,
r_audit_merge4 x1, r_rev_door_3_l1_1 x1, r_audit_merge10 x3) are load-bearing
and untouched -- this lane's re-aim markers are `Re-aim (audit-merge-11-w1)`.

**In-window prior coverage:** the parion audit lanes already audited the
stretch `(d99fc782, cdaca26a]` on this same first-parent chain --
AUDIT-MERGE-11 (`d99fc782..ea4a246b`), AUDIT-MERGE-12 (`1280fc0e..0ec1ac02`),
AUDIT-MERGE-13 (`a6b89d80..71999dcb`), AUDIT-MERGE-14 (`71999dcb..cdaca26a`).
This audit's **deep-verification scope** is therefore the unaudited stretch
`cdaca26a..f643e7bab` (60 merges: the parion tail `66ae7a63`/`94b612ac`/
`ea088f68`/`112f667b`/`4e64a47f`/`3f6ffcf8`/`325619bb` and the entire wave1
epoch `9cfc1450..f643e7bab`), with the work order's named integrator batch --
the last 9 merges `a6cb4437c..f643e7bab` plus their paired janitorial commits
`a7ca99ea6` (merge-sweep ipc-fase3) and `72db1020e` (merge-sweep w12) --
receiving the full per-merge grammar. Every merge in the literal window
receives the mechanical census regardless. Read-only on production code.

## Method

Same machinery as AUDIT-MERGE-1..10 (parion tradition), per merge
(P1 = first parent, P2 = merged tip, B = merge-base), plus the pair rule:
a merge followed by a single-parent repair/re-aim commit is judged on the
pair -- a superseded literal re-derived at merged truth by the merge or its
paired commit is a sanctioned re-derivation, not a loss.

1. **Added-line survival** -- every line each side added over B, checked
   against the merge result; drops enumerated and classified. Window-wide:
   every dropped added-line sits inside a contested file, a
   resolve-to-one-side file, or an in-merge census re-derivation -- zero
   losses outside the sanctioned classes.
2. **Resolve-to-one-side census** -- contested files whose result is
   byte-identical to one parent: enumerated per merge (the lane-epoch
   absorb pattern; zero in the named batch -- every named-batch contest is
   a genuine fuse).
3. **File-drop census** -- files present in either parent, absent from the
   result: **zero across all 104 merges.**
4. **Uncontested fidelity** -- every lane-only file byte-identical between
   its side and the result: zero tears in the named batch; window-wide the
   only divergences are in-merge census re-derivations, all inside the
   pin/doc/ledger class (`kernel/tests/r01a-host/src/`, `docs/`,
   `kernel/logs/`, `TRACK-U-NATIVE-USERLAND.md`, `lib.rs`, `.gitignore`,
   `init/src/loader.rs`, `vmm_smoke/`) -- zero divergences outside it.
5. **Union completeness** -- every END row / `pub mod` / MODS / ROWS admit
   either side added over B must appear in the result (checked window-wide;
   three violations, F-AM11-8/9/10, all healed in-window).
6. **Committed conflict-marker scan** -- `<<<<<<<`/`>>>>>>>`/`|||||||`/
   `=======` at line-start across every merge result AND every
   intermediate first-parent commit: seven introduction events, six healed
   in-window, one standing open (F-AM11-1).
7. **Re-derivation** -- every contested result in the named batch
   re-derived against `git merge-file --diff3`: five files auto-merge
   identically to the committed result (clean); eleven carry conflicts the
   integrator resolved as unions -- every such resolution verified
   hunk-by-hunk to keep both sides' content (and, where text was
   superseded, the replacement is a union-covering re-derivation or a
   fused comment). No trust in the integrator's resolver.

## Per-merge table -- named batch (work-order scope, deep-verified)

| merge | P1 | P2 | B | side diffs (n1/n2) | contested | drops | resolve | verdict |
|-------|----|----|---|--------------------|-----------|-------|---------|---------|
| `a6cb4437` | `149f2e06` | `201dba6e` | `149f2e06` | 0/27 | 0 | 0 | 0/0 | clean -- trivial merge (B==P1): result byte-identical to P2; ipc-fase3 chain lands whole (+3 END rows: `ipc-fase3-corr`/`ipc-fase3-reply-symmetric`/`ipc-fase3-rev`, 550->553) |
| `a7ca99ea` | janitorial | -- | -- | 284 files | -- | 0 | -- | clean -- merge-sweep(ipc-fase3,wip): pure pin/census re-aims (832+/818-); no END rows; pairs `a6cb4437c` |
| `543a394f` | `a7ca99ea` | `f6d8cf51` | `a7ca99ea` | 0/21 | 0 | 0 | 0/0 | clean -- trivial merge (B==P1): result byte-identical to P2; w12-pit-rtc chain lands whole (+3 END rows, 553->556) |
| `1f328eda` | `543a394f` | `99437195` | `149f2e06` | 324/19 | 5 | 0 | 0/0 | clean (fused) -- w12-virtio-net chain onto w12-pit-rtc head; 5 contested, all union-faithful (below); +3 END rows (556->559) |
| `d99603af` | `1f328eda` | `4024c5d0` | `543a394f` | 19/46 | 1 | 0 | 0/0 | clean -- sweep+net fused: TRACK-U auto-merge identical to result (`git merge-file` output == M); ipc-fase3 sweep re-aims union with net rows; +0 END rows |
| `72db1020` | janitorial | -- | -- | 132 files | -- | 0 | -- | clean -- merge-sweep(w12): 148+/148- pin re-aims; claimed literals verified (TRACK-U 559, stage_span `limit: 3964`, w12 END decls all present); pairs `d99603af5` |
| `fc9d5cbb` | `72db1020` | `f5899927` | `72db1020` | 0/24 | 0 | 0 | 0/0 | clean -- trivial merge (B==P1): result byte-identical to P2; w10-guest-tick chain lands whole (+3 END rows, 559->562) |
| `e45c0ca1` | `fc9d5cbb` | `c07357a6` | `72db1020` | 24/17 | 4 | 0 | 0/0 | clean (fused) -- w13-pic-8259 chain onto w10 head; 4 contested, all union-faithful (below); +3 END rows (562->565) |
| `00a3772a` | `e45c0ca1` | `86925748` | `e45c0ca1` | 0/258 | 0 | 0 | 0/0 | clean -- trivial merge (B==P1): result byte-identical to P2 (sweep-w13-post-merge chain lands whole); +0 END rows |
| `2e1071e7` | `00a3772a` | `6d4d83ac` | `e45c0ca1` | 258/54 | 2 | 0 | 0/0 | clean (fused) -- corr/ipc-fase4 chain; 2 contested (lib.rs, r_exp_irq.rs), both union-faithful; +3 END rows (`ipc-fase4-bound-notifications`/`ipc-fase4-rev`/`ipc-fase4-corr`, 565->568) |
| `f643e7ba` | `2e1071e7` | `293b2a69` | `00a3772a` | 54/24 | 3 | 0 | 0/0 | **F-AM11-1 (M)** -- corr/w13-self-ipi chain fused with ipc-fase4: union content faithful (all 6 END rows land, stage_span `3969` preserved, badge-mint splices in) BUT two diff3 base-marker lines committed -- `TRACK-U-NATIVE-USERLAND.md:947` + `lib.rs:15678`, both `||||||| 00a3772a8`; the lib.rs instance is a bare file-scope line -> `error: expected item, found \|\|` -- **r01a-host cannot compile at tip; unhealed**; +3 END rows (568->571) |

### Named-batch contested files -- manual verification

- **`1f328eda` `.gitignore`** -- union: P1's w12-pit-rtc `!*.log` allow +
  build-dir ignores AND P2's w12-virtio-net block both present in order.
- **`1f328eda` `init/src/loader.rs`** -- sanctioned re-derivation: result
  keeps P1's w11 (`demand 72`) + w12-pit-rtc (`demand 73`) trail, replaces
  P2's standalone net re-aim with `Re-aim (merge-w12-virtio-net union)` --
  `demand 76 (73 + 3 net legs) = 71 PT_LOAD + 4 stack + DDENV`, `limit:
  3964` (base 3888 + demand 76; self-consistent with the merge commit
  message "stage_span union demand 76"). Dropped texts are exactly the two
  superseded comment blocks; no code lines lost.
- **`1f328eda` `TRACK-U-NATIVE-USERLAND.md`** -- union: all six
  w12-pit-rtc-chain rows + all three w12-virtio-net rows present, END
  ordering preserved.
- **`1f328eda` `lib.rs`** -- union: all nine P1/P2 `pub mod` decls +
  MODS/ROWS admits present; 4 auto-merge conflicts each resolved union.
- **`1f328eda` `vmm_smoke/src/linux_leg.rs`** -- union-additive: P1's
  PIT/RTC model legs (instantiation, per-exit debit block, `!pit.
  irq0_claimed()` gate, port-dispatch arms for `PIT_CH0/CH1/RTC_INDEX/
  RTC_DATA` + ch2-channel-select split) spliced into P2's file; the W12
  census print rewritten to a union comment covering BOTH device sets
  (`pit_edges= rtc_fires= rtc_seconds= pit_claimed= present= tx_chunks=`)
  -- the only superseded text is the old P2-side net-only census comment.
- **`d99603af` `TRACK-U-NATIVE-USERLAND.md`** -- clean auto-merge
  (`git merge-file` == result byte-for-byte).
- **`e45c0ca1` `.gitignore` / `TRACK-U` / `lib.rs`** -- same union shape
  verified: both sides' `!*.log` blocks (:22 w10, :229 w13), all
  w10+w13 END rows, all six decls.
- **`e45c0ca1` `vmm_smoke/src/linux_leg.rs`** -- union-additive: P1's w10
  LAPIC legs (`STAGE_WR_4K/2M` consts, `LAPIC_PAGE` static, `GpaMap::
  write`, `w10_lapic_dump`) into P2's file; clean elsewhere.
- **`2e1071e7` `lib.rs` / `r_exp_irq.rs`** -- `git merge-file` output ==
  result byte-for-byte on lib.rs; r_exp_irq result carries the P1 sweep
  re-aim values (`kernel_src_loc 160_170`, `cap 18_255`, `arch 18_181`,
  `TRACK-U rows 565`) with BOTH re-aim comment chains preserved --
  contested-census re-derivation, verified.
- **`f643e7ba` `TRACK-U`** -- union ordering correct (P1's ipc-fase4 rows
  `:943-946` then P2's w13-self-ipi rows `:949-953`), but the diff3 base
  marker `||||||| 00a3772a8` sits at `:947` -- exactly the conflict
  junction.
- **`f643e7ba` `lib.rs`** -- same junction leak at `:15678` between
  `pub mod r_corr_ipc_fase4;` and the `// Lane w13-self-ipi` comment;
  union content otherwise complete (all six decls land).
- **`f643e7ba` `init/src/loader.rs`** -- clean auto-merge
  (`git merge-file` == result): P2's `Re-aim (w13-self-ipi)` stage_span
  `limit: 3969` (demand 81, band `3888..3969`) AND P1's ipc-fase4
  badge-mint splices (pre-badged words 1/2, per-worker
  `DONE_SIGNAL_BASE` copies `1u64 << worker`) both present.

## Per-merge table -- window census (all 104 merges, mechanical)

Columns: merge | P1 | P2 | B | files changed by P1 side (over B) | files
changed by P2 side | contested | resolve-to-P1/P2 | file drops | subject.
`ubad`/added-line divergences are omitted where zero; every merge row is
clean on all five mechanical axes unless flagged under Findings. Rows are
first-parent order (newest first); merges inside prior audit windows are
marked (am11)(am11), (am12)(am12), (am13)(am13), (am14)(am14).

```
| merge | P1 | P2 | B | n1 | n2 | cont | rtp1/rtp2 | drops | verdict/subject |
|-------|----|----|---|----|----|------|-----------|-------|------------------|
| f643e7ba | 2e1071e7 | 293b2a69 | 00a3772a | 54 | 24 | 3 | 0/0 | 0 | corr/w13-self-ipi -- F-AM11-1 (M): 2 markers `||||||| 00a3772a8` committed, UNHEALED |
| 2e1071e7 | 00a3772a | 6d4d83ac | e45c0ca1 | 258 | 54 | 2 | 0/0 | 0 | corr/ipc-fase4 chain -- clean (fused unions) |
| 00a3772a | e45c0ca1 | 86925748 | e45c0ca1 | 0 | 258 | 0 | 0/0 | 0 | sweep/w13-post-merge -- clean (trivial B==P1) |
| e45c0ca1 | fc9d5cbb | c07357a6 | 72db1020 | 24 | 17 | 4 | 0/0 | 0 | w13-pic-8259 chain -- clean (fused unions) |
| fc9d5cbb | 72db1020 | f5899927 | 72db1020 | 0 | 24 | 0 | 0/0 | 0 | w10-guest-tick chain -- clean (trivial B==P1) |
| d99603af | 1f328eda | 4024c5d0 | 543a394f | 19 | 46 | 1 | 0/0 | 0 | sweep+net fused -- clean (auto-merge identical) |
| 1f328eda | 543a394f | 99437195 | 149f2e06 | 324 | 19 | 5 | 0/0 | 0 | w12-virtio-net chain -- clean (fused unions) |
| 543a394f | a7ca99ea | f6d8cf51 | a7ca99ea | 0 | 21 | 0 | 0/0 | 0 | w12-pit-rtc chain -- clean (trivial B==P1) |
| a6cb4437 | 149f2e06 | 201dba6e | 149f2e06 | 0 | 27 | 0 | 0/0 | 0 | ipc-fase3 chain -- clean (trivial B==P1) |
| 8bc62c48 | 61cfed5d | 17e7f183 | 61cfed5d | 0 | 20 | 0 | 0/0 | 0 | merge(w11-virtio-blk chain): impl#129 rev#133 corr#135 |
| 945d84c9 | 4a50e814 | 6ed5af77 | 4a50e814 | 0 | 22 | 0 | 0/0 | 0 | merge-corr-w11-hpet-ioapic: HPET+IO-APIC guest models chain onto wave1 |
| 4a50e814 | 14512ff9 | 6ef7c95c | b220e1b3 | 314 | 283 | 244 | 0/0 | 0 | corr-ipc-fase2 chain -- clean (fused) |
| bf6b41ea | fe2c5bf7 | 07ae4b13 | b220e1b3 | 294 | 21 | 3 | 0/0 | 0 | merge-corr-w10-ddenv-effective-scope: ddenv chain onto wave1 (handle_s |
| fe2c5bf7 | 71e29bc5 | bbf40cb5 | b220e1b3 | 294 | 244 | 244 | 244/0 | 0 | merge-sweep(exp-irq): absorb dangling sweep commit for provenance (con |
| b5e74307 | b220e1b3 | 47d0fe05 | b220e1b3 | 0 | 276 | 0 | 0/0 | 0 | merge-corr-w9-native-halt-console: NHC chain onto wave1 (CPUID INVPCID |
| b220e1b3 | 7da66885 | 76aaceb5 | b538af30 | 245 | 42 | 15 | 0/0 | 0 | merge-corr-exp-irq-notification: EXP-IRQ chain onto wave1 (row-88 SYS_ |
| 42b1ae87 | 4e9f9758 | b538af30 | 9d0931f7 | 242 | 280 | 230 | 0/0 | 0 | wave1 sync into corr/w9-ins (lane-side) |
| 9cb1a1b3 | 5ef428a6 | 9d0931f7 | 7243c6fd | 19 | 237 | 7 | 0/0 | 0 | wave1 sync into corr/w9-ins (lane-side) |
| 3b6d77d2 | ec103db4 | 7243c6fd | 96a39d3e | 15 | 333 | 10 | 0/0 | 0 | rev-w9-iommu-nested-shadow: merge origin/wave1/integration @7243c6fd i |
| 96a39d3e | 1220d4db | b77c8ec6 | 61854fb1 | 267 | 232 | 228 | 8/0 | 0 | merge: corr-w7-iommu-multi-device (PRs #90/#92/#97 -- F-W7IMD-REV-1..4  |
| 1220d4db | 6caad249 | 71605ea2 | 6e3c5cb4 | 245 | 24 | 3 | 0/0 | 0 | ipc-fase0 chain -- clean (in-merge re-aims) |
| 6caad249 | 52abdc1f | 6797f300 | 6e3c5cb4 | 227 | 26 | 10 | 0/0 | 0 | w7-sf-dma-unbind chain -- clean (in-merge re-aims) |
| 2fa8cc00 | 6e3c5cb4 | 61854fb1 | 82c18000 | 226 | 19 | 9 | 0/0 | 0 | w7-iommu-multi-device chain -- clean (in-merge re-aims) |
| 2c10a878 | 74f669dd | 82c18000 | 46c5319a | 218 | 226 | 205 | 0/188 | 0 | Merge remote-tracking branch 'origin/wave1/integration' into corr/w6-d |
| af9458bb | 6927d11f | 46c5319a | dd5710e3 | 211 | 278 | 204 | 194/1 | 0 | merge wave1/integration into corr/w6-dma-bind-perms |
| 69b0cad4 | 9f4d61ee | fd1b7e11 | 9f4d61ee | 0 | 141 | 0 | 0/0 | 0 | merge: w5-sharedframe-rights-narrowing chain (impl->rev->corr) |
| 59c57bd0 | ae89738a | a2f3abc2 | a4538471 | 220 | 214 | 208 | 194/0 | 0 | Merge remote-tracking branch 'origin/corr/w5-sharedframe-protect-leaf' |
| ae89738a | 77bb0afc | a4538471 | bd0b81da | 220 | 5 | 2 | 0/0 | 0 | Merge remote-tracking branch 'origin/rev/w5-sharedframe-protect-leaf'  |
| 77bb0afc | 3340e4ad | bd0b81da | 3b937ca3 | 220 | 191 | 188 | 184/0 | 0 | Merge remote-tracking branch 'origin/feat/w5-sharedframe-protect-leaf' |
| 81fbdf0e | 16de0602 | 5d20d8a0 | 8aaf0679 | 249 | 5 | 2 | 0/0 | 0 | rev/w5-sf-uc-iomem -- inherits 1 marker; healed by 3340e4ade |
| 16de0602 | 6eba9b93 | 8aaf0679 | 1a04974c | 245 | 193 | 189 | 178/0 | 0 | feat/w5-sf-uc-iomem -- F-AM11-7 (m): +1 marker `||||||| 1a04974c`; healed by janitorial 3340e4ade |
| 1fd922eb | 5e804743 | a09c90bb | 81764206 | 78 | 73 | 60 | 59/0 | 0 | corr/w5-sf-nested -- F-AM11-10 (m): dropped corr decl+row; restored by f6b3dad7 |
| 5e804743 | 590303f5 | 81764206 | d804984b | 78 | 5 | 2 | 0/0 | 0 | rev/w5-sf-nested -- clean; restores F-AM11-9's drop |
| 590303f5 | 3b937ca3 | d804984b | d7da8670 | 78 | 199 | 60 | 59/0 | 0 | feat/w5-sf-nested -- F-AM11-9 (m): dropped impl decl+row; healed by 5e804743 |
| 5444a299 | 577dba76 | 7db12971 | 39f8b39a | 222 | 17 | 2 | 0/0 | 0 | Merge remote-tracking branch 'origin/corr/w4-vcpu-sregs-live-write' in |
| 577dba76 | d03015ed | 39f8b39a | bc431d4d | 222 | 5 | 2 | 0/0 | 0 | rev/w4-vcpu-sregs-live-write -- clean |
| d03015ed | d7da8670 | bc431d4d | f032cb11 | 222 | 9 | 2 | 0/0 | 0 | Merge remote-tracking branch 'origin/feat/w4-vcpu-sregs-live-write' in |
| 69cce1ed | c38e1e54 | d41f0881 | 887b6036 | 206 | 64 | 52 | 50/0 | 0 | Merge remote-tracking branch 'origin/corr/w4-sharedframe-1gib' into wa |
| c38e1e54 | 16fa3060 | 887b6036 | fdb9a8c7 | 206 | 5 | 2 | 0/0 | 0 | Merge remote-tracking branch 'origin/rev/w4-sharedframe-1gib' into wav |
| 16fa3060 | 1a04974c | fdb9a8c7 | 255f702b | 206 | 197 | 174 | 171/0 | 0 | Merge remote-tracking branch 'origin/feat/w4-sharedframe-1gib' into wa |
| f929c423 | 63c4cc9a | 6591f3b9 | 51d94e7f | 49 | 9 | 2 | 0/0 | 0 | Merge remote-tracking branch 'origin/corr/w4-scheduler-mutex-leak' int |
| 63c4cc9a | eba0ea62 | 51d94e7f | f032cb11 | 129 | 179 | 129 | 0/0 | 0 | rev/w4-sched-mutex-leak -- clean (in-merge re-aims) |
| eba0ea62 | f032cb11 | fd006434 | 255f702b | 73 | 176 | 49 | 47/0 | 0 | Merge remote-tracking branch 'origin/feat/w4-scheduler-mutex-leak' int |
| d8d41fbc | 4bb14499 | 10dc4b7b | 884e1e6b | 223 | 9 | 2 | 0/0 | 0 | Merge remote-tracking branch 'origin/corr/w3-linux-guest-r2' into wave |
| 4bb14499 | 32344e75 | 884e1e6b | c36cde67 | 223 | 5 | 2 | 0/0 | 0 | rev/w3-linux-guest-r2 -- clean |
| 32344e75 | 255f702b | c36cde67 | 175cde45 | 223 | 17 | 2 | 0/0 | 0 | Merge remote-tracking branch 'origin/feat/w3-linux-guest-r2' into wave |
| 90c67a36 | d1666dce | 806d16bd | 35853407 | 247 | 173 | 165 | 160/0 | 0 | Merge remote-tracking branch 'origin/corr/w3-sharedframe-protect' into |
| d1666dce | 6a6f05a1 | 35853407 | 6084c43b | 247 | 5 | 2 | 0/0 | 0 | Merge remote-tracking branch 'origin/rev/w3-sharedframe-protect' into  |
| 6a6f05a1 | 674c456a | 6084c43b | 759ecd37 | 247 | 183 | 174 | 165/0 | 0 | Merge remote-tracking branch 'origin/feat/w3-sharedframe-protect' into |
| 5c1cfe37 | cd2cd33d | eaafbeec | 939cd1cc | 228 | 168 | 162 | 159/0 | 0 | corr/w3-sf-dma-bind -- clean (fused); pair heals last marker |
| b46115c1 | f3013184 | 939cd1cc | ca940f28 | 228 | 42 | 38 | 36/0 | 0 | rev/w3-sf-dma-bind -- F-AM11-6 (m): +16 markers (40 total at result); healed by cd2cd33d+5c1cfe37 |
| f3013184 | bd57b871 | ca940f28 | 759ecd37 | 228 | 179 | 169 | 163/0 | 0 | feat/w3-sf-dma-bind -- F-AM11-5 (m): +24 markers, full conflict blocks; healed by cd2cd33d+5c1cfe37 |
| fb627fe9 | 1864663d | 420f5747 | 3934947f | 83 | 169 | 40 | 35/0 | 0 | corr/w3-sf-2mib -- F-AM11-4 (m): +1 marker `||||||| 3934947f`; healed by bd57b871f |
| 1864663d | 5e35ebc8 | 3934947f | f2ff6127 | 83 | 42 | 37 | 35/0 | 0 | merge-w3-sharedframe-2mib: hostile review leg (rev/w3-sharedframe-2mib |
| 5e35ebc8 | 175cde45 | f2ff6127 | 759ecd37 | 83 | 178 | 40 | 35/0 | 0 | feat/w3-sf-2mib -- F-AM11-3 (m): +2 markers `||||||| 759ecd37`; healed by bd57b871f |
| 719bedfb | b2c6ab37 | 0d8ba50d | ce76f2a0 | 285 | 49 | 34 | 29/1 | 0 | corr/w2-choreo-pool-headroom -- clean; restores F-AM11-8's drops |
| b2c6ab37 | 759ecd37 | 7a871ff7 | a6ddd2b5 | 281 | 67 | 32 | 31/0 | 0 | rev/w2-choreo-pool-headroom -- F-AM11-8 (m): dropped 2 decls+2 admits; healed by 719bedfb |
| eb606c83 | 319b9d94 | b63ac9c1 | 05a72fd5 | 189 | 72 | 3 | 0/0 | 0 | merge(w2-i3b-kvm-intel): feat+rev+corr chain onto wave1/integration |
| 67f6fb19 | 05a72fd5 | e7af3de6 | a6ddd2b5 | 190 | 185 | 165 | 0/0 | 0 | Merge remote-tracking branch 'origin/corr/w2-sharedframe-d1' into wave |
| 830cbaf6 | a6ddd2b5 | a0343e9b | a6ddd2b5 | 0 | 50 | 0 | 0/0 | 0 | merge-w2-vcpu-sregs-72 |
| 25eb1eea | 0de3c14a | caad0524 | 83cfef9f | 195 | 26 | 2 | 0/0 | 0 | merge-w1-vmx-exec-kvm (Re-aim): MODS/ROWS sorted admissions + rev-w1-d |
| b9735798 | 30908e8d | a4533066 | 83cfef9f | 47 | 168 | 20 | 0/0 | 0 | w1-reclaim-thread (Re-aim) -- F-AM11-2 (m): +6 markers `||||||| 83cfef9f`; healed by janitorial 11d26c8e |
| cb2a44de | c27e140d | 676dac2d | 83cfef9f | 30 | 37 | 20 | 0/0 | 0 | w1-linux-guest-kvm (Re-aim) -- clean (in-merge re-aims) |
| 9cfc1450 | 83cfef9f | 2bb85697 | 83cfef9f | 0 | 12 | 0 | 0/0 | 0 | merge w1/dma-unmap-tcg (+rev SOUND) -- TCG unmap->reclaim consumer leg |
| 325619bb | 3f6ffcf8 | 24c55b12 | 4e64a47f | 16 | 21 | 13 | 0/0 | 0 | Merge corr2 runner retirement and composed census re-aims |
| 3f6ffcf8 | 4e64a47f | 780a40aa | 4e64a47f | 0 | 16 | 0 | 0/0 | 0 | Merge hostile review of TCG echo readback |
| 4e64a47f | 112f667b | d0b7d784 | 54e4a3d9 | 3 | 19 | 1 | 0/0 | 0 | Merge remote-tracking branch 'origin/feat/tcg-echo-readback' into hopl |
| 112f667b | c6ce38d4 | 7363f9fc | c6ce38d4 | 0 | 2 | 0 | 0/0 | 0 | Merge remote-tracking branch 'origin/rev/post-wavec-followups-1' into  |
| ea088f68 | 94b612ac | 56165aba | cdaca26a | 20 | 13 | 11 | 1/0 | 0 | rev/user-elf-args -- clean (in-merge re-aims) |
| 94b612ac | 66ae7a63 | 7601f7e4 | cdaca26a | 17 | 14 | 11 | 1/0 | 0 | rev/registry-2-r1: x1 |
| 66ae7a63 | 5d54f5b8 | db912a13 | cdaca26a | 14 | 14 | 11 | 0/0 | 0 | rev/probe-death-siblings: x1 |
| 5d54f5b8 | cdaca26a | ca8cc357 | cdaca26a | 0 | 14 | 0 | 0/0 | 0 | audit/merge-14: x1 |
| cdaca26a | 4348e769 | dbde5781 | 1cf87fa4 | 179 | 57 | 26 | 1/0 | 0 | corr/probe-death-siblings [am14] |
| 4348e769 | 9c880160 | d67c6c7f | 1cf87fa4 | 32 | 150 | 3 | 0/0 | 0 | corr/registry-2-r1 [am14] |
| 9c880160 | 938fc074 | 30befaa5 | 71999dcb | 25 | 12 | 9 | 0/0 | 0 | Merge remote-tracking branch 'origin/audit/merge-13' into hoplite/pari |
| 938fc074 | 71999dcb | c40166ee | 14542dba | 50 | 22 | 7 | 0/0 | 0 | Merge remote-tracking branch 'origin/feat/user-elf-args' into hoplite/ |
| 71999dcb | 1cf87fa4 | 3d462767 | 11231abe | 14 | 10 | 7 | 0/0 | 0 | merge rev/vfs-reap (SOUND): heal splices; rows=424 |
| 1cf87fa4 | ec79b4e4 | 03594662 | a2d89e40 | 23 | 9 | 7 | 0/0 | 0 | merge rev/ts2-r3 (SOUND): heal splices; rows=423 |
| ec79b4e4 | 11231abe | 6d0fbef1 | a6b89d80 | 25 | 11 | 8 | 0/0 | 0 | audit/registry-2 [am13] |
| 11231abe | a2d89e40 | f9dc9ef9 | 858ded6c | 3 | 12 | 0 | 0/0 | 0 | Merge remote-tracking branch 'origin/corr/vfs-reap' into hoplite/pario |
| a2d89e40 | 858ded6c | ee92aa73 | 858ded6c | 0 | 3 | 0 | 0/0 | 0 | Merge remote-tracking branch 'origin/corr/ts2-r3' into hoplite/parion- |
| 752a5e30 | 5df8235a | ee79b596 | 0ec1ac02 | 19 | 9 | 6 | 0/0 | 0 | Merge remote-tracking branch 'origin/audit/vfs-server' into hoplite/pa |
| b76f40f4 | a6b89d80 | cf7ea7cd | c0bd5d2f | 10 | 8 | 5 | 0/0 | 0 | Merge remote-tracking branch 'origin/rev/tcg-smoke-2-r2' into hoplite/ |
| deb594ac | c0bd5d2f | e81d725f | 0ec1ac02 | 13 | 9 | 6 | 0/1 | 0 | Merge remote-tracking branch 'origin/audit/merge-12' into hoplite/pari |
| ed4625db | 0ec1ac02 | 578f9696 | 42c65dfd | 11 | 13 | 4 | 0/2 | 0 | Merge remote-tracking branch 'origin/corr/tcg-smoke-2-r2' into hoplite |
| 13e356b5 | fef54920 | ed7b5006 | 14542dba | 11 | 8 | 5 | 0/0 | 0 | Merge remote-tracking branch 'origin/rev/shell-surface-r1' into hoplit |
| fa48eb71 | 42c65dfd | 98b4b8b8 | 14542dba | 8 | 8 | 5 | 0/0 | 0 | Merge remote-tracking branch 'origin/rev/userland-rt-r1' into hoplite/ |
| 44db32c0 | 14542dba | cee4d651 | 69a66bac | 63 | 7 | 4 | 0/0 | 0 | Merge remote-tracking branch 'origin/rev/tcg-smoke-2-r1' into hoplite/ |
| 007d8510 | 1c5a97d1 | 2b725d8f | 69a66bac | 29 | 47 | 13 | 0/0 | 0 | Merge remote-tracking branch 'origin/corr/userland-rt-r1' into hoplite |
| 326b2d55 | 69a66bac | f1f7e68e | ea4a246b | 11 | 28 | 4 | 0/0 | 0 | Merge remote-tracking branch 'origin/corr/shell-surface-r1' into hopli |
| 1280fc0e | 1251a9d8 | b7488731 | ea4a246b | 6 | 8 | 3 | 0/0 | 0 | audit/merge-11 landing [am11-adjacent] |
| 1251a9d8 | ea4a246b | e4e6be1d | 980234a8 | 20 | 6 | 3 | 0/0 | 0 | Merge remote-tracking branch 'origin/rev/pm-internals-r1' into hoplite |
| 3bd07e76 | 41e2c168 | f1b1dceb | 4d0698b0 | 42 | 8 | 5 | 0/0 | 0 | Merge remote-tracking branch 'origin/audit/userland-rt' into hoplite/p |
| 41e2c168 | 58868683 | 7d127ee7 | 4d0698b0 | 35 | 10 | 3 | 0/0 | 0 | corr/tcg-smoke-2-r1 [am11] |
| 58868683 | 980234a8 | 1343dfec | acf08f03 | 45 | 8 | 4 | 0/0 | 0 | Merge remote-tracking branch 'origin/audit/shell-surface' into hoplite |
| 980234a8 | 4d0698b0 | 6573a93c | 3829fbb8 | 9 | 31 | 3 | 0/0 | 0 | Merge remote-tracking branch 'origin/corr/pm-internals-r1' into hoplit |
| 18aaf1d5 | 3219cc5e | 40f1e97e | 3829fbb8 | 6 | 6 | 3 | 0/0 | 0 | Merge remote-tracking branch 'origin/rev/tcg-smoke-2' into hoplite/par |
| 3d817c74 | 3829fbb8 | 1b02fdb1 | a3311b65 | 16 | 5 | 2 | 0/0 | 0 | Merge remote-tracking branch 'origin/rev/tcg-ci-r1' into hoplite/pario |
| f37bdba4 | d8bd0143 | f73aeaed | eb876f49 | 31 | 7 | 4 | 0/0 | 0 | Merge remote-tracking branch 'origin/audit/pm-internals' into hoplite/ |
| b268b2ed | acf08f03 | eb06d217 | 1a48adde | 14 | 8 | 2 | 0/0 | 0 | feat/tcg-smoke-2 [am11] |
| d99fc782 | a3311b65 | 8affabc2 | 74bd22af | 13 | 7 | 4 | 0/0 | 0 | audit/merge-10 landing (boundary) |
| a3311b65 | c3282cbe | ed88b4de | c3282cbe | 0 | 7 | 0 | 0/0 | 0 | Merge remote-tracking branch 'origin/corr/tcg-ci-r1' into hoplite/pari |
| c3282cbe | 1a48adde | b36f7338 | 65d073ec | 11 | 5 | 2 | 0/0 | 0 | Merge remote-tracking branch 'origin/rev/tcg-ci-1' into hoplite/parion |
| 70db32e8 | 74bd22af | 766c2ac6 | eb876f49 | 15 | 4 | 2 | 0/0 | 0 | Merge remote-tracking branch 'origin/feat/shell-ps' into hoplite/pario |
```

## Findings

**F-AM11-1 (M)** -- `f643e7bab` (corr/w13-self-ipi merge): the union
resolver committed two diff3 base-marker lines `||||||| 00a3772a8`:
`TRACK-U-NATIVE-USERLAND.md:947` (between the `| ipc-fase4-corr |` and
`| w13-self-ipi |` END rows -- the conflict junction) and
`kernel/tests/r01a-host/src/lib.rs:15678` (bare line at file scope between
`pub mod r_corr_ipc_fase4;` and the `// Lane w13-self-ipi` comment block).
The lib.rs instance is a hard parse error -- `rustc --emit metadata` on the
tip file fails `error: expected item, found ||` at :15678 -- **the r01a-host
suite cannot build at the integration tip**; every pin is dead until a
healing commit lands. `git merge-file --diff3` on both files reproduces
exactly one conflict block each at those junctions, so the leak shape is
the resolver consuming `<<<<<<<`/`=======`/`>>>>>>>` but writing the
`||||||| <base>` line through -- the same bug class as F-AM10-1/-2, but
UNHEALED at window end (no paired janitorial commit exists after
`f643e7bab`). Union content otherwise verified faithful (six END rows,
stage_span `limit: 3969`, badge-mint splices all land). Zero production
bytes harmed -- kernel/src untouched; the defect is a merge residual in a
ledger file + the host test crate.

**F-AM11-2 (m)** -- `b97357981` (merge-w1-reclaim-thread Re-aim): result
committed six `||||||| 83cfef9f` base-marker lines (`TRACK-U:809`,
`lib.rs:10757/10889/11139/11326/13174`), absent from both parents.
Healed in-window by paired janitorial `11d26c8e8` ("fixup: drop leftover
merge base markers", P1-count 6 -> 0).

**F-AM11-3 (m)** -- `5e35ebc8a` (merge-w3-sharedframe-2mib feat leg):
result committed two `||||||| 759ecd37` lines (`TRACK-U:826`,
`lib.rs:13501`). Healed by paired janitorial `bd57b871f` ("integrator
conflict cleanup (diff3 marker + dup rows)").

**F-AM11-4 (m)** -- `fb627fe9e` (merge-w3-sharedframe-2mib corr leg):
inherited the feat leg's two markers and added a third,
`||||||| 3934947f` at `TRACK-U:829` (result 3 lines). Healed by
`bd57b871f` (result 0).

**F-AM11-5 (m)** -- `f3013184c` (merge-w3-sharedframe-dma-bind feat leg):
result committed 24 marker lines -- **full conflict regions**, not just
base markers: `TRACK-U:823` `<<<<<<< HEAD` / `:830` `||||||| 759ecd37` /
`:833-834` `<<<<<<<`+`>>>>>>> origin/feat/...` / `:835` `||||||| ca940f28`
/ `:838` `>>>>>>> origin/rev/...`; `lib.rs` `<<<<<<<`/`|||||||`/`>>>>>>>`
regions at :11054-11059, :11594-11599, :11694-11720, :13505-13592.
Uncompilable-at-commit, healed by paired janitorial `cd2cd33d7`
("integrator union resolution", 40 -> 1) then `5c1cfe37`'s corr merge
(1 -> 0).

**F-AM11-6 (m)** -- `b46115c1c` (merge-w3-sharedframe-dma-bind rev leg):
inherited 24, introduced 16 more (`lib.rs` regions :10917-10922,
:11059-11064, :11513-11518, :11604-11720, :13515-13623 + `TRACK-U`
junctions) -- 40 committed marker lines at result, the window's worst
commit. Healed by the same `cd2cd33d7` + `5c1cfe37` pair.

**F-AM11-7 (m)** -- `16de0602` (feat/w5-sharedframe-uc-iomem merge):
result committed `||||||| 1a04974c` at `lib.rs:14155`. Inherited by
`81fbdf0e0`'s rev merge; healed by paired janitorial `3340e4ade`
("wave5: ... A-D1-7-DOC-REBAKE marker + manifest rebake + census re-aim
sweep").

**F-AM11-8 (m)** -- `b2c6ab37` (merge-w2-choreo-pool-headroom review leg):
dropped P2's `pub mod r_w2_choreo_pool_headroom;` +
`pub mod r_rev_w2_choreo_pool_headroom;` decls and their MODS/ROWS admit
entries (files merged, admits lost -- dead pins at the merge). Restored by
the chain's `719bedfb4` corr leg.

**F-AM11-9 (m)** -- `590303f5` (feat/w5-sharedframe-nested merge): dropped
P2's `pub mod r_w5_sharedframe_nested;` + `| w5-sharedframe-nested |`
admit. Restored by the chain's `5e804743` rev leg.

**F-AM11-10 (m)** -- `1fd922eb` (corr/w5-sharedframe-nested merge):
dropped `pub mod r_corr_w5_sharedframe_nested;` +
`| corr-w5-sharedframe-nested |` admit. Restored by janitorial
`f6b3dad7` ("restore END decl + MODS/ROWS entries dropped by auto-merge").

**n-AM11-1 (n)** -- screened false positives in the marker scan: carrier
evidence logs carry `||||||| |||||||  DMA32 [mem ...]` lines (Linux
memblock-table output at `kernel/logs/*/carrier-release.host-smp1-m512*.log`
in every commit -- data, not markers); two binary fuzz-corpus blobs
(`kernel/tests/phase2-fuzz/.../b707ff58...`, `phase5-vfs-fuzz/.../6f9e82a3`)
match the marker byte pattern (pre-existing seeds); the manifest-pinned
ABI-FREEZE `||||||| ee1cbf3a` base-marker (`docs/ring0/ABI-FREEZE-1.0.md`)
is the sanctioned pinned instance documented by prior audits. All excluded
from findings.

## TRACK-U row census walk

`74bd22af` 398 -> `149f2e06b` 550 -> `a6cb4437c` 553 (+3 ipc-fase3) ->
`543a394fd` 556 (+3 w12-pit-rtc) -> `1f328edad` 559 (+3 w12-virtio-net) ->
`d99603af5`/`72db1020e` 559 (sweep, +0) -> `fc9d5cbb5` 562 (+3 w10) ->
`e45c0ca15`/`00a3772a8` 565 (+3 w13-pic-8259 / +0) -> `2e1071e7b` 568 (+3
ipc-fase4) -> `f643e7bab` 571 (+3 w13-self-ipi) -> **572 with this lane**.
Each chain merge lands exactly +3 END rows (impl+rev+corr); sweeps and
post-merge commits add none.

## Verdict -- 0c/1M/9m/1n

The named batch is byte-faithful end to end: zero file drops, zero
uncontested tears, zero resolve-to-one-side contests, every union
re-derived correct -- except F-AM11-1 at the window's tip merge: two
committed base-markers, one uncompilable. Window-wide the same two defect
classes repeat six and three times respectively (committed markers
F-AM11-2..7, dropped admits F-AM11-8/9/10), every one healed in-window by
a paired janitorial commit or chain successor -- the exact F-AM10 pattern.
F-AM11-1 is the first standing-open instance since that tradition began;
the corr-lane class owns its repair (delete the two `||||||| 00a3772a8`
lines -- removing them restores compilation, verified locally).

Zero production edits in this lane. `cargo check -p veridian-kernel` clean
at tip (the defect is confined to the host test crate); abi-freeze PASS.
The r01a-host serial suite cannot build at `f643e7bab` -- F-AM11-1's
consequence, not this lane's; this lane's pins are verified in the
healed-shape environment and are expected-green once the two marker lines
are removed.

## Adjacent tip-state evidence (out of audit grammar scope)

CI on this lane's PR: `tcg-boot-smoke` BOOT-FAILs with probe markers
(ls/ps/run) unanswered for 300s after the u4 shell prompt -- the same
job's check-run on the base tip `f643e7bab` is identically
`completed/failure` (the merge commit's only recorded run), so it is
base-carried, not lane-introduced (this lane adds zero production
bytes). A functional readiness wedge of that shape is rev-lane subject
matter, not a merge-fidelity defect; recorded here so the tip state is
on the ledger. `host-suite` and `abi-gates-pins` fail by construction
at the tip -- both build r01a-host, which F-AM11-1 leaves unparseable;
all other lane CI legs (14 `check`/`crate-tests`/`abi-freeze`/
`freeze-guard`) pass.
