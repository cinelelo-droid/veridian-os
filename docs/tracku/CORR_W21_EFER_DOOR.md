# CORR: w21-efer-door -- corrective lane

Lane `corr-w21-efer-door` closes all five findings of the
hostile review `rev-w21-efer-door` (`kernel/logs/
rev-w21-efer-door/REVIEW-W21-EFER-DOOR.md`, verdict REVISE --
0c/0M/2m/3n; review merged at `4f029f06b`, this lane branched
off that tip). The mechanism itself was verified SOUND; the
charges were narration/bookkeeping plus one polarity note.

## Per-finding closure

- **F-W21ED-REV-1 (m) -- "BOTH boots" overclaim.** The
  committed carrier log carries ONE boot with two
  `machine_restart` traversals: `w17r done: ... gen=0` (no
  generation ever commits through the reset door), monotonic
  guest timestamps (72.57s, 154.02s, 158.35s, 160.85s,
  239.88s -- the clock never re-arms), exactly one clean
  `[    0.000000] Linux version` banner, and a terminal
  `Fixing recursive fault but reboot is needed!` before the
  harness exits. The `||||X|||` block is the w9 logbuf replay
  of that same boot's ring buffer, bounded between
  `w9 logbuf hit` and `w9 logbuf end` -- a dump artifact.
  CLOSED: `docs/tracku/W21_EFER_DOOR.md` now names one boot +
  two restart traversals + no completed reboot; the impl
  sidecar's CARRIER-FIXED line ("one per boot" -> "one per
  machine_restart traversal of the same boot" + the gen=0
  evidence), the TRACK-U impl row ("SECOND boot refuses
  identically" -> "second machine_restart traversal of the
  same boot refuses identically"), and the impl pin file's
  stale comments carry the corrected framing. The
  permanent-illegal verdict stands as the honest one: the
  guest loops the restart path and re-faults the identical
  trampoline write each traversal. Re-derived in
  `corr_rev1_one_boot_two_traversals`.

- **F-W21ED-REV-2 (m) -- sidecar EXPECTED-RED named phantoms.**
  The impl sidecar's EXPECTED-RED listed eight
  `r_rev_w18_*`/`r_rev_w19_*::review_bookkeeping` pins that
  assert their own lanes' artifacts and never fired at either
  tip. CLOSED: the sidecar now names the observed +9 --
  `r_rev_w15_blk_mount::zero_production_bytes`,
  `r_rev_w15_exception_delivery::zero_production_bytes_rederived`,
  `r_rev_w15_init_runs::zero_production_bytes_rederived`,
  `r_rev_w15_net_bind::zero_production_bytes_rederived`,
  `r_rev_w16_nohz_broadcast::zero_production_bytes`,
  `r_rev_w20_pdptr_shadow::zero_unowned_production_bytes`
  (the kernel/src byte recount family),
  `r_rev_w16_unsafe_docs::bookkeeping` (reviewed-lane byte
  touched), `r_audit_merge22::merge_unions_verified`
  (TRACK-U row census), and
  `r_rev_w4_bzimage_consumer::exit_evidence_honesty`
  (fold-advance needle carries `!w21_efer_gp`) -- with the
  correction provenance marked in place. Every named pin is
  re-derived as a real test in its file in
  `corr_rev2_sidecar_names_observed_reds`.

- **F-W21ED-REV-3 (n) -- unnamed LMA=1/LME=0 residual.**
  `emulate_cr0_write` (vmx.rs) forces `EFER.LMA=1` on any CR0
  write landing PG=1 regardless of `EFER.LME` -- a legal
  sequence (PG=0,LME=0 -> CR0.PG=1) composes `LMA=1` with
  `LME=0`, a silicon-impossible EFER (`LMA` reads `LME && PG`
  on hardware). CLOSED: the doc's headline claim is bounded
  to the named wedge ("cannot compose through the guest's
  WRMSR path") and the residual bound section names the
  `emulate_cr0_write` path explicitly. Named, not chased --
  the w21 fold closes the WRMSR composition path only.
  Re-derived in `corr_rev3_cr0_lma_residual_named`.

- **F-W21ED-REV-4 (n) -- fail-open legality gate.** The fold
  gate's `.unwrap_or(false)` (vmxrun.rs) failed OPEN on a
  vmread error -- an illegal write would have passed.
  CLOSED: `.unwrap_or(true)` -- a vmread error cannot prove
  legality, so the gate refuses (delivers #GP) rather than
  passes. Dead-defensive today (the VMCS is guaranteed
  current in the fold), but the polarity is now correct by
  construction. This is the lane's single production token;
  the review explicitly scoped it ("may flip the fail-open
  polarity"). Re-derived in `corr_rev4_legality_fails_closed`.

- **F-W21ED-REV-5 (n) -- bare END decl.** `pub mod
  r_w21_efer_door;` carried no lane comment block. CLOSED:
  the sibling-convention block (lane description + doc/pin/
  sidecar refs + the successor_admits hatch closer) is in
  place, marked `Re-aim (corr-w21-efer-door)`. The truncated
  `r_rev_w21_efer_door` decl head (its description lines were
  never authored) is completed in the same pass, marked
  `heal (corr-w21-efer-door)`. Re-derived in
  `corr_rev5_decl_comment_blocks`.

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/r_rev_w21_efer_door.rs`
  and zero edits to the review doc's findings -- the four
  `defect_*_w21ed_rev*` pins flip green on this tree; the
  review doc gains only the append-only corrective addendum.
- Zero `shared/` bytes, zero `init/`/`tools/` bytes, zero ABI
  drift. Production diff = exactly one token in
  `kernel/src/arch/x86_64/vmxrun.rs`
  (`.unwrap_or(false)` -> `.unwrap_or(true)`, F-W21ED-REV-4)
  plus a comment clause -- the SDM predicate, fold placement,
  RIP hold, and exit remap the review verified SOUND are
  untouched; `vmm_smoke/src/linux_leg.rs` untouched.
- Every census literal re-derived from the committed
  artifacts; no pin weakened to pass.
- US-ASCII on all authored lines (em-dash as `--`).

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/
  Cargo.toml --lib` -- paired base-vs-head FAILED-name diff;
  verbatim tail + classification in
  `kernel/logs/solo-integration/corr-w21-efer-door.cmd.txt`.
- `bash tools/check-abi-freeze.sh` -- PASS expected.
- `cargo check -p veridian-kernel -p vmm_smoke --target
  x86_64-unknown-none` -- the one vmxrun.rs token is type-
  transparent (`bool` either way).
- `rustfmt --check` on touched files -- the vmxrun.rs hunk
  shortens one line; hunk counts vs base unchanged.
- Pin file `kernel/tests/r01a-host/src/r_corr_w21_efer_door.rs`
  (7 tests): per-finding live re-derivations +
  `corr_defect_pins_verbatim` + `corr_bookkeeping`.
