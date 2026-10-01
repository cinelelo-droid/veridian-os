# W13-GUEST-OOM CORR -- corrective closure of rev-w13-guest-oom

Lane `corr/w13-guest-oom`. Closes all six findings of the
hostile review `rev-w13-guest-oom`
(`docs/reviews/REVIEW_W13_GUEST_OOM.md` -- REVISE 0c/1M/2m/3n;
review PR #166 of impl lane PR #162 @`af897e41c`, reviewed at
the fused head `39137806d`). Branched off the review head
`3db3eb33f` and fused with `origin/wave1/integration` (the
wave tip `02672b72b` was already an ancestor). Every
`defect_*_w13go_rev*` pin flips green with zero edits to
`kernel/tests/r01a-host/src/r_rev_w13_guest_oom.rs` and zero
edits to the review doc's findings (append-only corrective
addendum). The `GUEST_RAM_FLOOR` fix itself was verified sound
and is untouched -- this leg is record/doc honesty plus the
tail characterization.

## Per-finding closure

- **F-W13GO-REV-1 (M) -- the run record never paired with the
  log.** `kernel/logs/w13-guest-oom/carrier-release.host-smp1-m768.cmd.txt`
  regenerated honestly from the committed artifact:
  `iter1_log_sha256=` now carries the log's real sha256
  `6ee62d345e38...` (was `064752d9...`),
  `iter1_terminal_marker=absent` matches the marker's real 0
  hits of `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT`
  (was `observed` + `marker_misses=0` + `exit_status=0`; the
  runner's marker-miss bookkeeping is now `marker_misses=1` +
  `exit_status=1`), `command=` carries `/tmp/w13-oom-run6`
  matching the lane sidecar (was `run5`), and
  `timestamp_start`/`timestamp_end` differ (was identical).
  Fields the live session never recorded -- the true wall
  bounds -- are declared as `-- bound:` annotations with the
  recorded sidecar bound cited, not fabricated; a provenance
  `#`-header says what was regenerated and why. Re-derived by
  `corr_rev1_run_record_pairs_log` (sha recomputed, marker hits
  recounted, run root re-parsed, timestamps compared) and the
  defect pin `defect_M_w13go_rev1_carrier_record_pairs_log`
  flips.
- **F-W13GO-REV-2 (m) -- "designed HLT-exit stop"
  mischaracterized the tail.** The HALT arm
  (`vmm_smoke/src/linux_leg.rs` ~3433) is a census waypoint: on
  the first halt it prints `w4 guest halt after exits=`, runs
  `w9_halt_census`, and `continue`s -- the run ends only on
  `halt_streak >= 48`, `VCPU_RUN_EXIT_SHUTDOWN`,
  `MAX_CONSUMER_EXITS`, or the wall bound. The committed log's
  real tail is the halt print -> `[#PF-EMERG]` -> the terminal
  line `[USERFAULT] ring-3 fault, no fault_handler -- parking
  thread 7 as Faulted (vector=14 rip=0x410092)`; zero
  `w9 halt: rip=` census lines ever emitted and the runner's
  terminal marker never landed. The lane doc, ADR, sidecar and
  the TRACK-U `| w13-guest-oom |` row now say exactly that;
  "designed HLT-exit stop" survives nowhere in the four
  artifacts. Re-derived by `corr_rev2_halt_tail_recorded_verbatim`
  (order + last-line + zero-census all re-parsed off the log)
  and the defect pin.
- **F-W13GO-REV-3 (m) -- the exit-traffic citation triple-misread
  0x1e.** `reason=0x1e` is the I/O instruction exit class, not
  an EPT violation (EPT is `0x30`), the count is 31,105 not
  ~11k, and `qual >> 16` decodes the port -- not a gpa:
  29,929 COM1 0x3F8..0x3FF (0x3fd 14,803 / 0x3f8 14,655 /
  0x3f9 461 / tail regs 10), 1,114 PCI-config 0xCF8..0xCFF,
  42 RTC 0x70/0x71, 20 remaining probes (0xE9/0x87, other 8250
  pokes). The lane doc's census paragraph is rewritten to the
  verbatim census; `corr_rev3_io_exit_census_rederived`
  re-derives the whole histogram off the log and the defect
  pin's 30k..32k window passes.
- **F-W13GO-REV-4 (n) -- record literals.** Healed verbatim:
  `164,434` (the log's real `wc -l`) now in the lane sidecar,
  the TRACK-U `| w13-guest-oom |` row and the lane doc (was
  `164,430`); the lane pin header carries `2,385`
  `retype_into_slot: untyped failure` lines (was `2,386`); the
  ADR footnote re-tensed -- the `kernel/logs/w13-self-ipi/`
  directory was absent at the recorded base `00a3772a8` and
  landed on `wave1/integration` at the union base `02672b72b`
  (the log rides the fused merge's w13-self-ipi commit
  `06e1b4f11`), no "blob" phrasing; the sidecar's tail line is
  labelled "Run tail (the runner's terminal marker ... never
  landed)" not "Terminal:". Re-derived by
  `corr_rev4_record_literals_healed` (line count live-off the
  artifact).
- **F-W13GO-REV-5 (n) -- stale stage_span comment.** The last
  `// Re-aim` comment above `stage_span: SlotSpan {` in
  `init/src/loader.rs` carried the first-merge estimate
  (demand 84 / band 3972); it is re-tensed to the code's own
  union-2 measure -- demand 82 (77 PT_LOAD + 4 stack + DDENV),
  band 3888..3970 inside fence headroom (3970..4096) -- tagged
  `/* Re-aim (corr-w13-guest-oom) */`. Re-derived by
  `corr_rev5_stage_span_comment_now_live` (comment literals +
  the struct's parsed base/limit).
- **F-W13GO-REV-6 (n) -- undisclosed reflow.** Commit
  `885c07049` carries ~4.2k diff lines of rustfmt/comment-dash
  reflow across `kernel/src/cap/space.rs` (2,471),
  `kernel/src/syscall/mod.rs` (1,276), `kernel/src/vm.rs`
  (487), `vmx.rs` (8) and `shared/src/syscall_abi.rs` (32)
  around ~20 semantic lines -- now disclosed in the lane doc's
  `Kernel-diff shape (disclosure, corr-w13-guest-oom)` section
  and the lane sidecar's artifact bullet. Re-derived by
  `corr_rev6_reflow_disclosed`.

## Discipline kept

- The `GUEST_RAM_FLOOR` fix is untouched -- the review
  verified it sound; this lane heals the record around it.
- Record/doc-domain only: zero `kernel/src` + `shared/`
  semantic bytes (the reflow rode the fused commit, not this
  lane); `init/src/loader.rs` touched at a comment only.
- The corr pin file carries no census-table strings so the
  rev file's green `users == 108` census stays live-true --
  zero review-file edits is a hard bound, not a preference.
- US-ASCII throughout; parked claims named verbatim.
- Review-file defect pins byte-stable; the review doc's
  findings are byte-verbatim -- closure rides the append-only
  `## Corrective addendum (corr-w13-guest-oom)`.

## Gates

- Serial host suite (from `/tmp`, `RUST_MIN_STACK=16777216`,
  `R01A_HOST_REPO_ROOT=<repo>`): own 8 corr pins green + the
  6 `defect_*_w13go_rev*` pins flipped green; sibling drift
  listed in
  `kernel/logs/solo-integration/corr-w13-guest-oom.cmd.txt`.
- `bash tools/check-abi-freeze.sh` -- record class (log
  directory + docs only; no census-file moves).
- `cargo check -p vmm_smoke --target x86_64-unknown-none`.
- `rustfmt +nightly --edition 2021` on the new pin file.
