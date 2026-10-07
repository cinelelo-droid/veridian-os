# CORR-W25 CLOSE-RANGE -- corrective leg

Lane `corr-w25-close-range` (branch `corr/w25-close-range`):
the corrective leg closing the three findings of the hostile
review `rev-w25-close-range` (report
`docs/tracku/reviews/w25-close-range.md`, verdict REVISE --
0C/0M/0m/3nn). This lane branched off
`origin/wave1/integration` tip `e6d787b1d` -- the review's
own merge -- so no rebase was needed.

All three findings are narrative/record-surface class (nn) --
no kernel bytes, no census changes, no carrier re-run, no ELF
rebuild (the union measure was always honest). The heals land
on exactly the surfaces the defect pins flat-check:

- `docs/tracku/W25_CLOSE_RANGE.md` -- the `fok` bullet
  re-narrated mark-not-kill;
- `TRACK-U-NATIVE-USERLAND.md` -- the `| w25-close-range |`
  impl row re-narrated (fok mark + the true 188/207
  baseline) and this lane's `| corr-w25-close-range |` END
  row appended;
- `kernel/tests/r01a-host/src/r_w25_close_range.rs` -- the
  `//!` header's "combo kill" re-narrated to "combo mark".
  The impl pin header is F-1's own named surface (the
  review's defect pin flat-checks `!pin.contains("combo
  kill")`), so this is the one sanctioned impl-pin touch --
  `//!` comment lines only, zero test/assertion bytes move;
- `init/src/loader.rs` -- the `limit: 4096` mega-line's
  w25-close-range Re-aim clause re-narrated to the true
  188/207 baseline (clause-text only; the armed literal and
  every foreign clause byte-identical -- no limit re-aim,
  the band was already right);
- `kernel/logs/solo-integration/w25-close-range.cmd.txt` --
  the fence paragraph records the true baseline + an
  explicit `heal (corr-w25-close-range, F-W25CR-REV-2)`
  note;
- `kernel/logs/w25-close-range/host-probe.log` -- the fok
  verdict line, the post-exec marked-pair line, the
  usf-only opens attribution, and the fence story;
- `tools/linux-guest/pack-w25-close-range-initramfs.sh` --
  the pack header's coined "UNMARKED" flag name replaced
  with the real bit-0/bit-3/bit-31 words;
- `kernel/tests/r01a-host/src/lib.rs` -- the corr admits
  (sorted MODS + pair-adjacent ROWS + END decl).

## Finding -> fix map

**F-W25CR-REV-1 -- `fok` narrated as a kill.** Four surfaces
read "kills fd 9" / "UNSHARE|CLOEXEC kill" / "combo kill" /
"fd9 dead" while the wire says the opposite: UNSHARE|CLOEXEC
is a legal flag combination that unshares the fd table and
marks fd 9 FD_CLOEXEC (`fok rc=0 g9=1` -- the fd stays open
on the now-unshared table); the mark only bites at exec,
where `exc`'s instance bitmap `m=0000043f` shows both marked
fds (fd8 `cem`, fd9 `fok`) dropping. CLOSED: all four
surfaces now narrate the mark semantics; the falsified
phrasings are gone (`defect_F_w25cr_rev1_fok_kill_narrative`
green at head).

**F-W25CR-REV-2 -- falsified fence baseline.** The lane
recorded "baseline 184 PT_LOAD (157+17+10) demand 203" at the
named commit `2dcf8d5df` and an invented "LOAD1 157 -> 160 /
LOAD3 10 -> 11" union delta. The review's byte-exact rebuild
at that commit measures 188 PT_LOAD (160+17+11) + 18 stack +
1 DDENV = demand 207, sha256 `bfbd4049..` -- the identical
ELF rev-w25-mempolicy recorded there -- and the lane union
reproduces byte-exact at 188/207 (sha256 `5447221a..`): ZERO
PT_LOAD growth vs the true baseline, the census machinery
absorbed in existing slack, band 3888..4096 HELD
fence-exact. CLOSED on all four surfaces: the loader.rs
`limit: 4096` mega-line's w25-close-range clause now records
the true baseline + the zero-growth union measure (with an
inline `/* heal (corr-w25-close-range, F-W25CR-REV-2) */`
provenance note -- clause-text only, the armed literal
untouched), the impl sidecar fence paragraph + heal note,
the TRACK-U impl row, and host-probe.log's union-ELF
section.

BORN-BROKEN DISCLOSURE: the defect pin
`defect_F_w25cr_rev2_baseline_falsified` cannot flip green.
Its loader.rs re-anchors `!loader.contains("184 PT_LOAD")`
and `!loader.contains("demand 203")` needle literals that
foreign lanes' own honest provenance clauses legitimately
carry -- the ext-cfgspace union's true 184 PT_LOAD / demand
203 measure, the w25-aio and w25-perf-event demand-203
records, and the corr-w25-perf-event F-7 heal note. Removing
them would falsify those lanes' true records, so the pin
stays red at both ends by construction -- integrator-owned,
the same class as corr-w25-acct's `!leg.contains("w25sh")`
re-anchor (which needles the w25-guest-shell machinery's own
wire tokens). The finding's sanctioned surfaces are verified
cured and every surviving occurrence is re-derived as
foreign-lane in `corr_rev2_true_baseline_healed`; the paired
comm shows the pin red at BOTH legs, never a head-only red.

**F-W25CR-REV-3 -- evidence slips.** Three small record
slips on the probe/pack surfaces. CLOSED: host-probe.log's
post-exec line now names both marked fds ("the CLOEXEC-
marked pair fd8 (cem) and fd9 (fok) is gone" -- the earlier
text named fd8 only while both drop from the 0x43f bitmap);
the opens accounting re-attributes the 2 extra opens to the
usf leg alone (the strace shows both in usf: f1=5 f2=6; exc
contributes zero opens); and the pack header names the real
staged flag words 0x1/0x8/0x80000000 (bit-0/bit-3/bit-31)
instead of coining "UNMARKED" (`defect_F_w25cr_rev3_
evidence_slips` green at head).

## Defect-pin dispositions

| defect pin | at base | at head |
|---|---|---|
| `defect_F_w25cr_rev1_fok_kill_narrative` | red (expected) | GREEN -- all four surfaces healed |
| `defect_F_w25cr_rev2_baseline_falsified` | red | red -- born-broken (foreign-lane literals), integrator-owned; sanctioned surfaces verified cured |
| `defect_F_w25cr_rev3_evidence_slips` | red (expected) | GREEN -- all three sub-surfaces healed |

## Gates

- Paired base-vs-head suite: base worktree @`e6d787b1d`
  (detached) vs this lane's committed head; verbatim tails +
  comm diff under `kernel/logs/corr-w25-close-range/`. The
  FAILED-set comm shows the two defect flips (rev1, rev3)
  plus this pin's new greens; `defect_F_w25cr_rev2_*` is red
  at BOTH legs (born-broken, not a head-only red); any other
  head-only reds are the sanctioned ambient classes.
- `bash tools/check-abi-freeze.sh` PASS.
- `rustfmt --edition 2021` on the authored pin file;
  US-ASCII on every authored file/line.
- FENCE held: zero census bytes -- union PT_LOAD delta 0
  (188 == 188), no carrier re-run, no ELF rebuild.

PR base `wave1/integration`, non-draft.
