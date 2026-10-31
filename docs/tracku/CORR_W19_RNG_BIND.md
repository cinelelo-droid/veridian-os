# CORR-W19 Rng Bind -- corrective leg

Lane `corr-w19-rng-bind` (corr/w19-rng-bind off
origin/wave1/integration @904bd0ce9) closing all five
findings of the hostile review `rev-w19-rng-bind`
(`docs/review/REVIEW-W19-RNG-BIND.md`, verdict REVISE
0c/0M/4m/1n, merged via PR #268). Zero edits to the review
pin file (`kernel/tests/r01a-host/src/r_rev_w19_rng_bind.rs`)
and zero edits to the review doc's findings (append-only
corrective addendum) -- the defect pins flip green via
doc/evidence-honesty fixes on the impl lane's own report
machinery: `docs/tracku/W19_RNG_BIND.md`, the impl sidecar
`kernel/logs/solo-integration/w19-rng-bind.cmd.txt`, and the
impl TRACK-U row. Zero `kernel/src`/`shared`/`tools`/
`vmm_smoke`/`init` bytes.

## Finding -> fix map

**F-W19RB-REV-1 (m) -- the F-W19RB-1 causal chain is
incomplete.** The doc presented `_CRS` overlap -> window
drop -> every MEM BAR `can't assign` as the wedge's full
mechanism. The committed `acb2fecc9`-era w17 log is the
counterexample: it ran the identical overlapping
`DWordMemory [0x100000,0x3FFFFFFF]` and still committed
every BAR3 at 0x10003000/0x10004000/0x10006000 -- just
above the 256 MiB e820 RAM top -- via the kernel's
e820-derived fallback windowing. So the wedge era
additionally lost the fallback path (or another stage); no
committed wedge-era log isolates it (no `can't assign`
line, no dmesg replay -- re-derived in `corr_rev1` against
the w19-net-traffic log: `b1=0x0`, zero `can't assign`).
The doc's F-W19RB-1 caveat and the sidecar's F-W19RB-1
entry now name the counterexample and the residual: the
fix is verified (valid window accepted, every BAR assigns
inside it) but it bypasses the fallback path entirely, so
if the second trigger persists it is masked, not removed.

**F-W19RB-REV-2 (m) -- the `req=4` attribution was wrong.**
The drain timeline is re-derived live in `corr_rev2`:
drains 1-2 (:41943/:41975) precede `rngprobe begin`
(:47428) = two bind/boot fills; drain 3 (:52926) lands
between the `hwrng` print (:52913) and the `dd` print
(:56859) = the gated read's own service; drain 4 (:192182)
post-dates the completed read ~135k lines inside the
dmesg-replay window = a later kernel-side pull. The doc
now states the re-derived split (2 bind fills + 1 gated
read + 1 post-read pull) and the "three kernel-side hwrng
pool fills at bind" claim is gone; the sidecar's BOUNDS
bullet carries the same corrected split (its "(3 fills)"
wording is gone).

**F-W19RB-REV-3 (m) -- the evidence stamp matched
nothing.** The doc's Evidence header cited sha256
`082d3cbfe3471f19` / 301,312 lines; the committed artifact
is sha256 `3c198836ffa5a13080092efdf173570a775ef59809922bc99a
42699f958a0a7b` / 301,327 lines -- the same identity the
lane's own carrier `cmd.txt` records. `corr_rev3`
recomputes the digest + line count live and checks the doc
cites them (the stale stamp is gone).

**F-W19RB-REV-4 (m) -- "adds 26 names" over-counted.** On
clean worktrees the lane's own pairing adds 21 FAILED
names (all in the sidecar's named list, all moved-literal
classes); the integration-merge pairing adds exactly 2
(the two r_rev_w17_userspace_bind CRS literals). The five
extras were artifacts of a suite run taken mid-edit on a
dirty worktree: the four `review_bookkeeping` pins on
r_rev_w18_starve_bound / r_rev_w18_syscall_census /
r_rev_w19_reset_trampoline / r_rev_w19_vm_reset_op (each
asserts `git diff ... HEAD` worktree cleanliness over
production paths -- verified per-file in `corr_rev4`,
flipping only on a dirty tree) plus the rng-absence pin
before its `Re-aim (w19-rng-bind)` edit landed (the pin
now asserts presence -- verified). The sidecar now names
the clean-tree 21-name diff + the 2-name integration
delta and calls the five what they are: pre-commit
run-environment artifacts, not literals the lane's code
edits moved.

**F-W19RB-REV-5 (n) -- bookkeeping drift.** (a) The impl
TRACK-U row said "11 tests"; the impl pin file carries 12
`#[test]` fns (counted live in `corr_rev5`) -- the row now
says 12. (b) The row narrated the lane-internal 8->12 /
3994 numbers without naming the merged-union outcome; row
+ doc now name it: `domain_stack_pages` arm 16 pages and
`stage_span` 3888..4001 at the integration tip (the
w19-second-boot re-aim carried by the merge union covers
the lane's measured 12). (c) The two bring-up citations
(`cr2=0x7ffffffe7fc0` USERFAULT, `virtio_pci: bad
capability len 0 (>0 expected)`) are now marked
uncommitted in doc + sidecar -- the failing/rejecting runs
were never committed; the mechanisms stand on the
w14-userfault-thread7 precedent and upstream
`vp_modern_map_capability` + the post-fix bind. (d) The
latent nit -- the fixed 0x40000000 window floor would
re-overlap e820 RAM for a >1 GiB guest profile -- stays a
doc-level bound note: the current 768 MiB profile is safe
by >256 MiB of margin, and the review's own bounds
paragraph already scopes the claim to the demand-fed
model; no code change is owed by a doc-side corr lane.

## Discipline kept

- Zero `kernel/src`, `shared/`, `tools/`, `vmm_smoke/`,
  `init/` bytes -- every finding was a
  doc/evidence-honesty item; no leg change was owed or
  made.
- The review pin file and the review doc's findings carry
  zero edits; closure is the append-only addendum
  (marked `corr (w19-rng-bind):`).
- The impl pin file needed no edits: its 12 tests assert
  present evidence only and none of the corrected
  literals.
- US-ASCII on every new/edited file.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<repo> cargo test --manifest-path
  <repo>/kernel/tests/r01a-host/Cargo.toml --lib` --
  serial suite; this lane's 7 pins green, all five
  `defect_*_w19rb_rev*` flip green via the fixes; paired
  base/HEAD FAILED-name diff in the sidecar.
- `bash tools/check-abi-freeze.sh` -- PASS (no gated
  surface touched).
- `cargo check -p vmm_smoke --target x86_64-unknown-none`
  -- PASS.
- `rustfmt --check` on the pin file.
