# CORR-W25 SCHED-ATTR -- corrective leg

Lane `corr-w25-sched-attr` (branch `corr/w25-sched-attr`):
the corrective leg closing the four findings of the hostile
review `rev-w25-sched-attr` (report
`docs/tracku/reviews/w25-sched-attr.md`, verdict REVISE --
0C/0M/0m/4nn). This lane branched off
`origin/wave1/integration` tip `8663685da` -- the review's
own merge -- so no rebase was needed.

Dispatch context (disclosed like the corr-w25-bpf,
corr-w25-quotactl, and corr-w25-mempolicy siblings): the
referenced brief file
`/home/ubuntu/brief_corr_w25_sched_attr.txt` was not
present on this VM (the briefs live on the parent VM);
the contract was reconstructed from the dispatch text plus
the review doc's findings plus the defect pins' FIXED
assertions plus the merged corr-w25-mempolicy sibling
shape, and every fix was verified against the pins before
committing.

All four findings are narrative/provenance-surface class
(nn) -- the wire itself was never falsified. The heals land
on exactly the surfaces the defect pins flat-check:

- `docs/tracku/W25_SCHED_ATTR.md` -- the EINVAL-family
  bullets, the `cls` counter identity, the all/all+ split
  counts, the firstness phrasing, and the fence paragraph;
- `kernel/logs/solo-integration/w25-sched-attr.cmd.txt` --
  the chain narration (dlr deadline/period, the presence
  split), the firstness phrasing, and the fence story;
- `tools/linux-guest/src/w25-sched-attr-init.c` -- header
  comment heals only (rof/inh nice=-5, ekm policy kept,
  the cnt ledger decomposition);
- `init/src/loader.rs` -- the sched-attr clause inside the
  stage_span mega-line, re-narrated in place (the lone
  init byte-line, mandated by F-3);
- `kernel/tests/r01a-host/src/r_w25_sched_attr.rs` -- the
  impl pin's header comment at the exact spot F-2
  documents (the nonexistent EINVAL-family stages);
- `TRACK-U-NATIVE-USERLAND.md` -- the `| w25-sched-attr |`
  impl row healed (FENCE + firstness) and this lane's
  `| corr-w25-sched-attr |` END row appended;
- `kernel/tests/r01a-host/src/lib.rs` -- sorted MODS
  insert, pair-adjacent ROWS, END decl;
- `docs/tracku/reviews/w25-sched-attr.md` -- append-only
  `## Corrective addendum (corr-w25-sched-attr)`;
- `.gitignore` +2 negations + this file + the corr pin +
  the corr sidecar + `kernel/logs/corr-w25-sched-attr/`.

## Finding -> fix map

**F-W25AT-REV-1 -- `.gitignore` diff3 residue.** The merge
committed conflict markers (`<<<<<<<`/`|||||||`/`=======`/
`>>>>>>>` lines at :2072+:2089+:2090+:2096..EOF). The
integrator resolved it at merge: verified zero marker lines
remain at this lane's base and both lanes' gate-log
negations still function (`git check-ignore` on the corr
dir returns not-ignored). CLOSED -- integrator-healed; the
defect pin was green at base.

**F-W25AT-REV-2 -- scrambled stage narrative.** ~12 points
across five surfaces narrated stages the persona does not
run. CLOSED: doc bullets now read `sfz` FIFO prio=0 (RT
needs 1..99), `sfx` FIFO prio=100 (above the bound), `sfo`
OTHER prio=7 and `sip` IDLE prio=1 (non-RT demands 0),
`sp4` policy=4, `sp7` policy=7, `spn` policy=0xffffffff;
`cls` is the go/ack pipe-close counter (u=4). init.c
header: `rof`/`inh` carry nice=-5 (the privileged value --
probe correction #11); `ekm` reads params kept wholesale,
the policy too (readback pol 0, rbn 7). Impl sidecar: `dlr`
narrates 10ms runtime / 30ms deadline / 30ms period; the
presence split is 38/27 (`all` 38 names + `all+` 27 = the
65 enumerated, the aggregate excluding itself). Impl pin
header: the fictional "prio 99/128/130 on OTHER" EINVAL
family is replaced by the real one. The `cnt` comment now
decomposes sa=45 (9 baseline + 3 RT + 7 EINVAL-arg + 6
deadline + 5 flag/edge + 3 uclamp + 5 size/tail + 5
singles + eft/sfa raw) and ga=35 (12 get-door + 18
set-side read-backs + 3 cross-pid + eft/sfa raw) -- the
corr pin re-counts the persona's call sites to the same
totals.

**F-W25AT-REV-3 -- union-ELF provenance transposed.** The
lane recorded its own tip's measure (188/207 sha
4d2c06e0..) as the merged union's and substituted the
mempolicy parent's pair as "baseline". CLOSED: this lane
rebuilt the FEATURED union byte-exact on the reviewed
merge `0cc1cbb1d` -- 189 PT_LOAD pages (161+17+11),
demand 208, sha256
`542c439317f6bd837add5e5b900f611e682efe09e295570bf5417e804ff13261`
-- the union GREW +1 over the real merge parent
`8c36d0a9b`'s 188/207 (LOAD1 160 -> 161). The loader.rs
sched-attr clause, the impl sidecar's fence paragraph,
and the impl TRACK-U row's FENCE sentence now record that
verified pair.

AMBIENT DRIFT the same re-measure surfaced: the pkeys
union landing (`b0b3b029c`, after the review's measure
point) grew the third LOAD one page -- this lane's
merge-base re-measure gives 190 PT_LOAD, demand 209,
sha256 `cba80d2e..`; the armed span 3888..4096 is OVER by
1 page (`stage_demand_fits`: 3888+209 > 4096 would deny
the spawn). This lane's hard rules add no census bytes
and the span literals are pinned live by two green pins
-- the fence re-aim is the integrator's call (the same
class as the ambient F-W25MP-1 overshoot the integrator
settled with the 18-stack/4096-limit re-aim). Recorded
on all surfaces + `kernel/logs/corr-w25-sched-attr/
elf-remeasure.txt` (all three tree measures, verbatim
shas, the live-check reference).

**F-W25AT-REV-4 -- "zero hits" firstness phrasing.** The
door names occur mention-level pre-merge
(`w25-sched-uart.h:61` names the sched_attr 314/315 door;
`W25_SCHED.md` :202/:204/:232 references it) -- but nrs
314/315 were never CALLED anywhere in the corpus. CLOSED:
doc + impl sidecar + impl TRACK-U row now read "zero
call-sites" (and the doc names the mention-level
occurrences explicitly).

## The defect pins

`kernel/tests/r01a-host/src/r_rev_w25_sched_attr.rs` --
untouched. The four defect pins assert the FIXED state and
flip green at head:

- `defect_F_w25at_rev1_gitignore_residue`
- `defect_F_w25at_rev2_stage_narrative`
- `defect_F_w25at_rev3_union_elf_provenance`
- `defect_F_w25at_rev4_firstness_phrasing`

## Discipline kept

- Zero edits to `r_rev_w25_sched_attr.rs` (the defect pins'
  assertions stand verbatim -- `corr_defect_pins_verbatim`
  re-asserts each needle).
- Zero edits to the review doc's findings: closure is the
  append-only `## Corrective addendum
  (corr-w25-sched-attr)` section (CLOSED x4 table +
  defect-pin list).
- Zero kernel/src/shared/libveridian/pm/vmm_smoke committed
  bytes; the init delta is exactly the loader.rs
  sched-attr clause's one mega-line (the F-3-mandated
  heal); the tools delta is exactly init.c comment lines
  (every removed line is a comment).
- The impl pin `r_w25_sched_attr.rs` was touched only at
  its header comment, at the spot F-2 documents -- no
  assertion moved.
- The rev-side `union_elf_remeasure_held` evidence needles
  (`kernel/logs/rev-w25-sched-attr/elf-remeasure.txt`) are
  pinned history and stay; the corr-side record is this
  lane's own `kernel/logs/corr-w25-sched-attr/elf-remeasure.txt`.
- US-ASCII everywhere this lane authors; em-dashes render
  as `--`.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=<isolated>
  cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib sched_attr`
  -- paired base (`8663685da` detached worktree) vs head;
  the base-vs-head FAILED diff is the four defect flips
  plus the classified integrator-owned head-only reds.
  Verbatim tails in `kernel/logs/corr-w25-sched-attr/`.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt --edition 2021` on the authored pin file;
  US-ASCII on every authored file/line.
- EXPECTED-RED classification in
  `kernel/logs/solo-integration/corr-w25-sched-attr.cmd.txt`.

PR base `wave1/integration`, non-draft.
