# CORR-W24 INIT-PROGRESS -- corrective leg

Lane `corr-w24-init-progress` (corr/w24-init-progress off
origin/wave1/integration @8d8fa8db1, the tip carrying both
review merges) closing the three findings of the hostile review
`rev-w24-init-progress`
(`docs/reviews/REVIEW-W24-INIT-PROGRESS.md`, verdict REVISE --
0c/1M/1m/1n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w24_init_progress.rs`) and
zero edits to the review doc's findings (append-only corrective
addendum) -- all three defect pins flip green via real fixes.

F-W24IP-REV-1 (M) is a compile fix on the union's bound block
(`vmm_smoke/src/linux_leg.rs`): the seven locals `park` holds
`&mut` on are now read through `park.` verbatim -- the reborrow
itself landed on this tip via corr-w24-cpuhp-online's merge
fusion (`5d2b29a73`, carried by `8d8fa8db1`); this lane
re-derived it and pinned it. F-W24IP-REV-2 (m) and
F-W24IP-REV-3 (n) are record fixes on the impl surfaces
(`kernel/logs/solo-integration/w24-init-progress.cmd.txt`,
`docs/tracku/W24_INIT_PROGRESS.md`,
`TRACK-U-NATIVE-USERLAND.md`'s impl row). Zero
`kernel/src`/`shared`/`init`/`libveridian`/`tools`/
`vmm_smoke/src` bytes authored by this lane.

No corrective carrier re-run is owed: F-1 is proven by the tree
compiling (`cargo check -p vmm_smoke --target
x86_64-unknown-none`, both feature variants, PASS on this tip --
the pre-fix union failed with 7 borrow errors) and by the
host-side re-parse in `corr_rev1_bound_block_reborrowed`; F-2/F-3
are record corrections the defect pins read directly. The
committed carrier stays the runtime evidence under the frozen
pins.

## Finding -> fix map

**F-W24IP-REV-1 (M) -- the merged tip did not compile
vmm_smoke.** `park` (built ahead of the bound block) holds
`&mut` on `uart_rx` + `w13_script_queued` + the six
`w1x_script_off` cursors + `w20_scq`, live through
`park.uart_rx.rx_claimed()`; third-reset-bound's `w24 park:`
dump read `uart_rx.w24_park_state()` and the six offsets bare
(E0502 + E0503 x6). The review's FIXED clause: no bare use of
the seven park-borrowed locals before the last `park.` use.
Fixed by reborrow -- every read in the bound block is
`park.`-prefixed (`park.uart_rx.w24_park_state()`,
`*park.w13_script_off` .. `*park.w17_script_off`, the
`park.uart_rx.*` getters): the same values under the same live
borrows, zero semantic change. Re-derived in
`corr_rev1_bound_block_reborrowed`: the `&'a mut` field decls
and `&mut` bindings at construction proven verbatim, every
dump read asserted park-scoped, and the defect pin's bare-use
predicate re-run on the bound region.

**F-W24IP-REV-2 (m) -- the scope claim was falsified by the
lane's own bytes.** The sidecar header claimed `(vmm_smoke
only; zero kernel/src/shared/init/tools bytes)` three bullets
above its own `init/src/loader.rs` entry; the TRACK-U impl
row's claims cell carried the same zero-init phrase beside a
re-aim cell naming the loader edit; the lane doc omitted the
delta entirely. The review's FIXED clause: the claims surfaces
name the loader delta in the scope line itself. Fixed: the
sidecar header now reads `(vmm_smoke + init/src/loader.rs
stage_span re-aim; zero kernel/src/shared/tools bytes)`, the
lane doc's diagnostics section is retitled to name
`init/src/loader.rs` `stage_span` and carries the re-aim
bullet, and the TRACK-U claims cell names `init/src/loader.rs`
`stage_span` `limit` 4014->4017->4018. The falsified phrase is
gone file-wide on all three surfaces. Re-derived in
`corr_rev2_scope_surfaces_name_loader` (the init delta
re-derived from `git diff` first -- `init/src/loader.rs` is
the lane's only init touch).

**F-W24IP-REV-3 (n) -- the staging-demand citation was never
committed.** The re-aim comment cites "the loader's own denial
line on the merged tip" naming demand 129, but zero committed
logs carry `[loader] staging demand` for this lane. The
review's FIXED clause: a committed record names the
measurement (`staging demand` + the counted pages) or commits
the denial line itself. Fixed: the impl sidecar now carries
the committed provenance -- the ELF page-span re-measure
recipe (PT_LOAD vaddr+memsz page-span sum +
`domain_stack_pages` 16 + DDENV 1), demand 129 (112 PT_LOAD
pages) on the feat union and 130 (113 pages) on the patched
union -- and this lane re-measured the committed tree live:
with the runner's exact rustflags (`-Tagent.ld --entry=_start
-z max-page-size=4096 -C relocation-model=static -C
code-model=small --static --no-dynamic-linker`, release,
`--features w22-virtio-console`) the built `vmm_smoke` ELF has
3 PT_LOAD segments spanning 113 pages -> staging demand 130 ==
capacity of `limit: 4018`, band 3888..4018 inside fence
4018..4096. The lane doc names the same measurement.
Re-derived in `corr_rev3_demand_provenance_committed` (the
record asserted, the loader's denial machinery + re-aim
ledger re-anchored verbatim).

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w24_init_progress.rs` and zero edits to the review
  doc's findings -- the corrective addendum is append-only.
- All three defect pins assert the corrected state and flip
  green by real fixes, not by re-aiming the assertions.
- Zero `kernel/src`/`shared`/`init`/`libveridian`/`tools`/
  `vmm_smoke/src` production bytes authored by this lane --
  the F-1 reborrow predates it on the base tip (carried via
  corr-w24-cpuhp-online's fusion); the lane's delta is
  records + pins only.
- The needle discipline holds: every source string the frozen
  pins assert (`demand: 129`, `129 + 1 = demand 130`,
  `limit: 4018`, `stage_demand`, `exceeds declared span`,
  `park.uart_rx.*`, `w21_blk_ring_dump(&w11_blk`,
  `w16_task_census(&gmap, vcpu_cptr)` ordering, ...) is
  byte-identical -- the fixes build around them.
- US-ASCII on every authored/corrected file.
- No `.gitignore` change -- this lane authors no log files.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own pins
  green; `defect_m_w24ip_rev1_bound_block_borrow_conflict`,
  `defect_m_w24ip_rev2_scope_claim_names_loader`, and
  `defect_n_w24ip_rev3_demand_provenance_committed` flip green
  on the committed tree; paired base-vs-head FAILED-name diff
  recorded verbatim in the sidecar.
- `cargo check -p vmm_smoke --target x86_64-unknown-none`
  and `--features w22-virtio-console` -- both clean (the F-1
  defect itself closed).
- `bash tools/check-abi-freeze.sh` -- PASS (zero kernel/src,
  zero shared/ touch).
- `rustfmt +nightly-2026-09-02 --edition 2021` on the
  authored pin file; lib.rs is NOT rustfmt-normalized (the
  crate tree is not rustfmt-clean at tip; authored hunks
  follow file house style).
- US-ASCII verified on all authored + corrected files.

## Expected-red (classified, not chased)

- The three defect pins were red at base by design and flip
  green on this branch -- the lane's purpose.
- Sibling census-literal drift from the +1 TRACK-U END row,
  the +1 lib.rs decl, and the +1 MODS/ROWS admit (TRACK-U row
  counters, decl-count censuses, `successor_admits`-class
  last-row/last-mod pins on other lanes, including
  `r_ext_smp_ipi::lane_admissions_are_at_end_and_evidence_is_ascii`)
  -- integrator-owned, re-aimed at the next fuse.
- Head-relative self-purity pins on prior lanes reading this
  lane's docs/TRACK-U/lib.rs edits as a touch inside their
  frozen scopes -- the same class every later lane records;
  integrator-owned, green again at the next fuse.
