# CORR-W23 Second Pass -- corrective leg

Lane `corr-w23-second-pass` (corr/w23-second-pass off
origin/wave1/integration @3e5e01b2b, the tip carrying the
review's merge) closing all four findings of the hostile review
`rev-w23-second-pass` (`docs/reviews/REVIEW-W23-SECOND-PASS.md`,
verdict REVISE -- 0c/0M/1m/3n). Zero edits to the review pin
file (`kernel/tests/r01a-host/src/r_rev_w23_second_pass.rs`) and
zero edits to the review doc's findings (append-only corrective
addendum) -- the defect pins flip green via real fixes: one
print fix plus documentation on `vmm_smoke/src/linux_leg.rs`
(the only production-scope file touched) and narration/record
corrections on the impl lane's own surfaces (impl doc, impl pin
comments, impl sidecar, impl TRACK-U row). Zero
`kernel/src`/`shared`/`init`/`tools` bytes.

No corrective carrier re-run is owed: REV-1/REV-2 are
narration/record defects, REV-3 is a census-print marker under
an always-refused read path, and REV-4 is documentation -- the
committed canonical logs stay the runtime evidence under the
frozen pins. Each fix's behavioral obligation is re-derived
host-side by `r_corr_w23_second_pass.rs` instead.

## Finding -> fix map

**F-W23SP-REV-1 (m) -- the "residual anomaly 0x102066" was a
fabricated byte.** `print_hex` emits `0x%x` unpadded per byte
(vmm_smoke/src/main.rs:186), so the committed census
`stk@0x3a0eff0=0x660x20x100x0...` tokenizes uniquely to bytes
`0x66 0x02 0x10` -- the pushed-rip cell IS the lea result
0x100266 verbatim (the adjacent regs census carries
rax=0x100266) and the pushed cs cell 0x10 is __KERNEL_CS,
decoding to sel=0x10 -> GDT[2] at gdtr 0x1da6010 + 0x10 =
0x1da6020. The frame the guest pushed is exactly correct; no
stale qword exists. The phantom figure is purged from every
impl surface -- `docs/tracku/W23_SECOND_PASS.md` (intro frame
now `[0x100266, cs=0x10]` and a "Residual re-decoded" block
replacing the stale-qword claim), the impl TRACK-U row,
`kernel/logs/solo-integration/w23-second-pass.cmd.txt`, and
`kernel/tests/r01a-host/src/r_w23_second_pass.rs` comments --
and the "the model did not write" provenance is withdrawn.
Re-derived live in `corr_rev1_rip_cell_redecodes_to_lea_result`
(the committed dump is re-tokenized byte-wise, the two pushed
qwords recomputed, and the phantom figure proven absent from
every committed log).

**F-W23SP-REV-2 (n) -- "Inject(3) forever" mislabeled the
reflected vector.** The arm reflects the REPORTED stage vec:
the armed exception bitmap bounces each generated delivery
fault back as its own exit, so the vec reaching the arm is the
escalated #GP 0xd -- the lane's own census prints
`w19 dlvry v=0xd -> triple`. `Inject(3)` is purged from the
same four surfaces; narration now names `Inject(vec)` on the
reported vec. Re-derived in
`corr_rev2_reflected_vec_is_reported` (the Ok arm's
`return W19Dlvry::Inject(vec)` is re-parsed from the leg and
the v=0xd census re-read from the committed post-commit log).

**F-W23SP-REV-3 (n) -- `w19sb staged head= ltrsite=` printed
unconditionally-empty fields.** `w19sb_gread` refuses member
page 0 by design (`gpa >= mem_base && gpa < mem_base + 4096`,
mem_base = KERNEL_GPA), and under this member layout both probe
GPAs (KERNEL_GPA +0 and +0xf0) land inside that page -- the
line could only ever print empty fields, reading as "the probe
returned nothing" rather than "the probe was refused". The
at_commit arm in `vmm_smoke/src/linux_leg.rs` now emits a
per-field refusal marker: `w19sb staged head=refused
ltrsite=refused` when the reads decline, and the hex dump when
they do not. vmm_smoke-side print fix only; the refusal itself
is the designed behavior and stays. Re-derived in
`corr_rev3_commit_probe_emits_marker` (the refusal clause, the
mem_base binding, and both probe-GPA call sites are re-parsed;
0xf0 < 4096 proves both reads always refuse under this layout).

**F-W23SP-REV-4 (n) -- `W19Gate::Ok` certified reachability,
not deliverability.** The gate's TYPE and DPL stay unchecked --
a present but type-invalid gate re-faults inside the guest on
delivery and converges through the armed exception bitmap on
the next exit, so the cascade re-runs either way; silicon
defers the check. Documented in the `w19_gate_state` doc
comment and at both callsites: the `// Scope:` block above the
LMA gate consult and the comment above the `vec_gate` arm.
Re-derived in `corr_rev4_gate_ok_defers_type` (the 400-byte
head above the fn is re-read for type/dpl and both callsite
notes are re-located).

## Discipline kept

- Zero edits to `r_rev_w23_second_pass.rs` -- the
  `defect_*_w23sp_rev*` pins assert the corrected states and
  flip green on this branch; `corr_defect_pins_verbatim`
  re-checks all four names verbatim plus the review doc's
  finding ids and the addendum CLOSED count (exactly 4).
- Zero edits to the review doc's findings -- the closure is an
  append-only `## Corrective addendum (corr-w23-second-pass)`
  with `| id | status | closure |` rows and a Defect pins
  paragraph.
- Mechanism-file edits bounded to `vmm_smoke/src/linux_leg.rs`
  (REV-3 print markers + REV-4 comment blocks): zero
  `kernel/src`/`shared`/`init`/`tools` bytes. Frozen needles
  preserved verbatim: the pinned probe arm
  `if cpl0 && w22_push_dead(gmap, cr0, cr3, cr4, efer, rsp)` and
  its +-1600/+600 window (`if efer & 0x400 != 0`,
  `W19Dlvry::Triple`, `W19Dlvry::Inject(vec)`, no
  `unwrap_or(true)`, ist/vec!=8 scope note), the flattened
  `w19_gate_state(...)==W19Gate::Ok{if let Ok(rsp)=...` arm,
  and the `"[vmm_smoke] w19sb staged head="` literal the w19
  impl pin requires (kept in the else branch).
- Every correction was re-derived from committed artifacts, not
  the review's paraphrase: the census dump is re-tokenized and
  the qwords recomputed, the reported-vec census re-read from
  the post-commit log, the refusal span re-parsed from the leg
  source, and the gate comment + callsite notes re-located.

## Gates

- serial r01a-host suite (paired clean trees, run from /tmp):
  this lane's 6 pins green; all four `defect_*_w23sp_rev*` pins
  flipped green; residual red classified in the sidecar
  `kernel/logs/solo-integration/corr-w23-second-pass.cmd.txt`
  (paired base-vs-head FAILED-name comm).
- `bash tools/check-abi-freeze.sh`: PASS (zero kernel/src +
  shared bytes).
- `cargo check -p vmm_smoke --target x86_64-unknown-none`:
  clean (the edited leg compiles).
- rustfmt: this lane's pin file formatted + clean; the
  `vmm_smoke/src/linux_leg.rs` hunks hand-wrapped to the
  file's ~64-col comment style with every green-pin byte
  window re-verified; lib.rs never formatted wholesale
  (mod-declaring file -- own lines match sibling style).
- US-ASCII: all lane-authored + corrected files clean
  (linux_leg.rs keeps its 233 pre-existing non-ASCII lines --
  the lane's hunk adds none).
