# AUDIT-MERGE-12-W1 -- first-parent merge-fidelity audit, `f643e7bab..1f2194da0`

**Lane:** audit-merge-12 (wave1 line) | **Branch:** `audit/merge-12` |
**Scope:** every merge on the first-parent chain of `wave1/integration`
between the audit-merge-11-w1 endpoint `f643e7bab` and the tip
`1f2194da0` -- **4 merges** plus 1 non-merge janitorial commit (5
first-parent commits total). Artifact suffix `-w1` disambiguates this
lane from the parion-line `audit-merge-12` lane
(docs/audits/AUDIT-MERGE-12.md, pin `r_audit_merge12.rs`, sidecar
`audit-merge-12.cmd.txt`, TRACK-U `| audit-merge-12 |` row at :782);
the parion pin's `Re-aim (audit-merge-12)` marker counts are
load-bearing and untouched -- this lane's re-aim markers are
`Re-aim (audit-merge-12-w1)`.

**Work-order carry list vs actual window contents.** The order names
the self-ipi chain, uart16550-rx chain, sweep-w13, ipc-fase4 chain,
ipc-fase5 impl, guest-oom chain, virtio-rng chain + assorted sweeps.
The merges actually carried: the audit-merge-11-w1 lane itself
(`eca571290`), the uart16550-rx impl+rev+corr chain (`02672b72b`),
the guest-oom impl+rev+corr chain plus its lane-side integrator sweep
(~360 re-aimed census-pin files -- the "assorted sweeps";
`e169cca0f`), and the virtio-rng impl+rev+corr chain (`1f2194da0`).
The self-ipi and ipc-fase4 chains landed inside the PRIOR window
(audit-merge-11-w1's), and ipc-fase5 impl is NOT merged at tip: no
TRACK-U rows, no pin files -- its commits `240cc1078` / `b7f5b0453` /
`4660f9f89` are not ancestors of `1f2194da0`. Recorded so the window
contents are on the ledger as measured, not as ordered.

## Method

Same machinery as AUDIT-MERGE-1..10 + AUDIT-MERGE-11-W1 (parion
tradition), per merge (P1 = first parent, P2 = merged tip,
B = merge-base), plus the pair rule: a merge followed by a
single-parent repair/re-aim commit is judged on the pair -- a
superseded literal re-derived at merged truth by the merge or its
paired commit is a sanctioned re-derivation, not a loss. The window is
small enough that every entry receives the full deep-verification
grammar (no separate mechanical-census tier needed).

1. **Added-line survival** -- every line each side added over B,
   checked against the merge result; drops enumerated and classified.
   Window-wide: the only dropped added-lines are contested-census
   literals superseded by fused-tip re-derivations (stage_span
   3970->3971, loader recounts -> 4_874) -- zero losses outside the
   sanctioned class.
2. **Resolve-to-one-side census** -- contested files whose result is
   byte-identical to one parent: **zero across the window** -- every
   contest is a genuine fuse or auto-merge.
3. **File-drop census** -- files present in either parent, absent from
   the result: **zero across all 4 merges.**
4. **Uncontested fidelity** -- every lane-only file byte-identical
   between its side and the result: exactly one divergence
   (`r_corr_w13_virtio_rng.rs` at `1f2194da0`), a sanctioned in-merge
   census re-derivation (loader cell re-aimed 4_865 -> 4_874, live
   recount verified `wc -l` = 4,874) -- zero tears outside it.
5. **Union completeness** -- every END row / `pub mod` / MODS / ROWS
   admit either side added over B must appear in the result: all 10
   in-window lane rows + all decls + admits land exactly once
   (per-lane census below). One union artifact survives --
   F-AM12-1's duplicate census arm.
6. **Committed conflict-marker scan** -- `<<<<<<<` / `>>>>>>>` /
   `|||||||` / `=======` at line-start across every merge result AND
   every intermediate first-parent commit (diff-side added lines,
   not just tip state): **zero introductions in the window**; the
   inherited F-AM11-1 leak healed in-window (F-AM12-2).
7. **Re-derivation** -- every contested result re-derived against
   `git merge-file --diff3` (B, P1, P2 extracted per file, output
   compared byte-for-byte to the committed result): `eca571290`'s
   two contested files and `1f2194da0`'s `.gitignore` /
   `vmm_smoke/src/linux_leg.rs` auto-merge identically; the eleven
   conflict blocks at `1f2194da0` were resolved by the integrator and
   each verified hunk-level below (all union-faithful except the
   census-cell arm duplication F-AM12-1).

## Per-merge table -- full window (deep-verified)

```
| merge | P1 | P2 | B | n1 | n2 | cont | rtp1/rtp2 | drops | verdict/subject |
|-------|----|----|---|----|----|------|-----------|-------|------------------|
| 9e67f542 | janitorial | -- | -- | 2 | -- | -- | -- | 0 | integrator heal F-AM11-1: drops exactly the two `||||||| 00a3772a8` lines (TRACK-U:947, lib.rs:15678); -2/+0, union content retained; nothing pairs after it |
| eca57129 | 9e67f542 | 8f4de933 | f643e7ba | 2 | 5 | 2 | 0/0 | 0 | audit-merge-11-w1 lands -- clean (fused): TRACK-U + lib.rs auto-merge IDENTICAL to result (heal deletion + P2 row/decls/admits union preserved); +1 END row (571->572) |
| 02672b72 | eca57129 | 5879a1d1 | eca57129 | 0 | 27 | 0 | 0/0 | 0 | corr/w13-uart16550-rx -- clean (trivial B==P1): result byte-identical to P2; chain lands whole (+3 END rows, 572->575) |
| e169cca0 | 02672b72 | 0e1b77da | 02672b72 | 0 | 367 | 0 | 0/0 | 0 | corr/w13-guest-oom -- clean (trivial B==P1): result byte-identical to P2; chain + lane integrator sweep lands whole (+3 END rows, 575->578) |
| 1f2194da | e169cca0 | 79a28404 | 02672b72 | 367 | 28 | 13 | 0/0 | 0 | corr/w13-virtio-rng -- F-AM12-1 (m): union verified (all 6 END rows + 6 decls land, stage_span 3888..3971 consistent, loader recount 4_874 live-true, 9 pin census cells re-derived) BUT lib.rs expected_count conflict committed BOTH `"init/src/loader.rs" =>` arms (:13005/:13006) -- duplicate key; +3 END rows (578->581) |
```

### Contested files -- manual verification

- **`eca571290` `TRACK-U-NATIVE-USERLAND.md` / `lib.rs`** -- both
  auto-merge identically to the result (`git merge-file --diff3`
  output == M byte-for-byte): the heal's two marker deletions AND the
  audit lane's +1 END row / MODS + ROWS admits / END decl all land.
- **`1f2194da0` `.gitignore`** -- auto-merge identical: union of
  P1's guest-oom carrier-log allow + P2's virtio-rng allow.
- **`1f2194da0` `TRACK-U-NATIVE-USERLAND.md`** -- 1 conflict block at
  the END rows resolved union: P1's three guest-oom rows (`:961-963`)
  then P2's three virtio-rng rows (`:964-966`), each exactly once,
  END ordering preserved.
- **`1f2194da0` `kernel/tests/r01a-host/src/lib.rs`** -- 2 conflict
  blocks: (a) the `expected_count` `"init/src/loader.rs" =>` census
  cell -- resolved by committing BOTH arms (:13005 P1's `4_874`,
  :13006 P2's `4_865`) = F-AM12-1; (b) the END decls -- union, all
  six `pub mod` decls land (`r_w13_guest_oom` / `r_rev_w13_guest_oom`
  / `r_corr_w13_guest_oom` / `r_w13_virtio_rng` /
  `r_rev_w13_virtio_rng` / `r_corr_w13_virtio_rng`), each once.
- **`1f2194da0` `init/src/loader.rs`** -- 1 conflict block resolved
  to P2's union re-measure: `stage_span { base: 3888, limit: 3971 }`,
  demand 83 = 78 PT_LOAD + 4 stack + DDENV (rng's +1 over guest-oom's
  82); P1's superseded demand-82/3970 comment block dropped --
  sanctioned census re-derivation, arithmetic self-consistent
  (3888 + 83 = 3971).
- **`1f2194da0` `r26_2.rs` / `r26_8.rs` / `r29_5.rs` / `r36_2.rs` /
  `r41_ev.rs` / `r_w12_pit_rtc_rev1.rs`** -- 1 conflict block each:
  the `stage_span:SlotSpan{base:3888,limit:...}` cells resolved to the
  fused-truth 3971 arm (P2's union-83 re-aim supersedes P1's
  union-82 re-aim); every P1 side carried a `Re-aim` comment chain,
  preserved under the winning arm.
- **`1f2194da0` `r_corr_w13_uart16550_rx.rs` /
  `r_w4_bzimage_consumer.rs`** -- 1 block each: loader-count cells
  resolved to the live recount 4_874 with a fused union re-aim
  comment covering both sides (`merge-corr-w13-virtio-rng union`).
- **`1f2194da0` `vmm_smoke/src/linux_leg.rs`** -- auto-merge
  identical: P2's 360-line virtio-rng leg block splices into P1's
  guest-oom file with zero hand edits.
- **Uncontested-divergence singleton** -- `r_corr_w13_virtio_rng.rs`
  (changed by P2 only) arrives re-aimed 4_865 -> 4_874 with the
  merge's own `Re-aim (merge-corr-w13-virtio-rng union)` comment:
  the one sanctioned in-merge census re-derivation in the window;
  live recount verified.

## Findings

**F-AM12-1 (m)** -- `1f2194da0` (corr/w13-virtio-rng merge): the
`expected_count` census-table conflict resolved union-verbatim,
committing BOTH sides' `"init/src/loader.rs" =>` arms --
`:13005` P1's guest-oom union-2 recount `4_874` and `:13006` P2's rng
re-aim `4_865`. Match-arm order means the first arm wins, so
`expected_count("init/src/loader.rs")` returns the correct fused-tip
value (live `wc -l` = 4,874); the crate compiles
(`unreachable_patterns` is warn-level here). But the second arm is a
dead duplicate key committed at the conflict junction -- the same
class the `merge wave-a-c4` comment records having healed before
("duplicate key union -- the c4 arm's cell wins"). The correct state
is a single arm at 4_874. UNHEALED at window end (tip merge, no
paired janitorial) -- corr-class owns the fix: delete the `:13006`
arm, keep the `4_874` arm. Expected-red pin
`defect_am12_1_dup_loader_arm` asserts exactly one arm AND that the
surviving arm equals the live recount, so a wrong-arm heal still
fails.

**F-AM12-2 (m)** -- inherited heal pair: F-AM11-1's two committed
diff3 base-markers `||||||| 00a3772a8` (`TRACK-U:947`,
`lib.rs:15678` at `f643e7bab`) are healed in-window by janitorial
`9e67f5425` ("integrator-janitorial: heal diff3 base-marker leak") --
diff verified minimal (-2/+0), both junctions marker-free with all
union content retained (`| ipc-fase4-corr |` + `| w13-self-ipi |`
rows, `pub mod r_corr_ipc_fase4;` + `pub mod r_w13_self_ipi;` decls
all present). Heal-id `9e67f5425`. The r01a-host crate parses again
at every commit after it.

**n-AM12-1 (n)** -- screened false positives and inherited/
drift-class observations, none a merge defect:
carrier-log memblock `|||||||` table lines (incl. the new
`kernel/logs/w13-virtio-rng/carrier-release.host-smp1-m512.log` --
data, not markers); two binary fuzz-corpus seed blobs
(`phase2-fuzz/.../b707ff58`, `phase5-vfs-fuzz/.../6f9e82a3`); the
manifest-pinned ABI-FREEZE `||||||| ee1cbf3a` (sanctioned by prior
audits); audit-doc narrative quoting markers mid-line (never at line
start). Inherited duplicates present at `f643e7bab` and carried
faithfully, not introduced: `"recount:kernel_loc" =>` multi-arm
cells; TRACK-U duplicate row labels `| Step |`, `| U2 |`, `| U4 |`,
`| U5 |`, `| audit-init-1 |`, `| audit-shell-1 |`, `| audit-vfs-1 |`,
`| tcb-r1-corr |`. Post-fuse census disagreement (expected-red drift
class, integrator re-aim owns): `r26_2` / `r29_5` carry P1's
only-side-changed `(3888, 3970)` staging-band tuple beside the
contest-resolved `3971` SlotSpan string -- the tuple is stale-by-one
census drift, the merge faithfully carried the only contested arm.
Sibling literals stale at tip by the usual class: `assert_eq!(users,
108)` cells vs live 110, `r_audit_merge11_w1`'s rows==576 literal vs
live 581 -- all integrator-owned expected-red, classified not
chased.

## TRACK-U row census walk

`f643e7bab` 571 -> `9e67f5425` 571 (heal, +0) -> `eca571290` 572 (+1
audit-merge-11-w1) -> `02672b72b` 575 (+3 uart16550-rx chain) ->
`e169cca0f` 578 (+3 guest-oom chain) -> `1f2194da0` 581 (+3
virtio-rng chain) -> **582 with this lane**. Each chain merge lands
exactly +3 END rows (impl+rev+corr); the audit lane lands +1; the
heal adds none.

## Verdict -- 0c/0M/2m/1n

The smallest integrator window in the audit tradition and nearly
clean end to end: the two chain merges land trivially (result
byte-identical to P2), the audit-merge-11-w1 landing fuses
auto-merge-identical on both contested files, and the single
contested fuse `1f2194da0` is union-faithful on every hunk except
F-AM12-1 -- a duplicate census arm whose winning value is correct,
the window's only committed defect and the first duplicate-key union
since the wave-a-c4 precedent healed it. Zero file drops, zero
resolve-to-one-side contests, zero uncontested tears outside the
sanctioned census class, zero marker introductions; the inherited
F-AM11-1 marker leak closed in-window (F-AM12-2). Zero production
edits in this lane -- audit-doc + pin + ledger row + tracku doc +
sidecar only.
