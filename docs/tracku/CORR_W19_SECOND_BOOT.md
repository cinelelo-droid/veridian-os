# CORR-W19 Second Boot -- corrective leg

Lane `corr-w19-second-boot` (corr/w19-second-boot off
origin/wave1/integration @3f32e35fa) closing all five findings
of the hostile review `rev-w19-second-boot`
(`kernel/logs/rev-w19-second-boot/REVIEW-W19-SECOND-BOOT.md`,
verdict REVISE 0c/1M/2m/2n, merged via PR #272). Zero edits to
the review pin file
(`kernel/tests/r01a-host/src/r_rev_w19_second_boot.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum) -- the defect pins flip green via a
vmm_smoke-only fix plus doc/evidence honesty on the impl
lane's own report machinery: `docs/tracku/W19_SECOND_BOOT.md`,
the impl sidecar
`kernel/logs/solo-integration/w19-second-boot.cmd.txt`, and
the impl TRACK-U row. Zero `kernel/src`/`shared`/`tools`/
`init` bytes.

A corrective carrier re-run on the fixed tree is committed at
`kernel/logs/corr-w19-second-boot/carrier-release.host-smp1-m768.log`
(same carrier flags as the canonical run: `--cpu host --smp 1
--memory 768 --release`, ext-reset trigger initramfs rebuilt
from `tools/linux-guest/src/ext-reset-init.S`, Alpine
6.6.14-0-virt bzImage). The reviewed canonical log at
`kernel/logs/w19-second-boot/` is byte-identical -- the frozen
review pins verify it verbatim.

## Finding -> fix map

**F-W19SB-REV-1 (M) -- `w19sb_walk` indexed each level with
the parent level's bits.** The shift was `12 + lvl * 9`, which
reads bits [56:48] for the top level instead of [47:39]; every
linear->physical resolution failed open, so every
`gdt@LIN>PHYS=` line in the reviewed log printed the linear
address twice (the identity fallback) and zero `w19sb va=`
lines existed in 130,277 lines. The walk now uses
`12 + 9 * (lvl - 1)` -- the same form the sibling
`w19_dump_walk` uses -- so each level indexes its own 9-bit
field (39/30/21/12). `corr_rev1` re-derives the indexing
arithmetically on a synthetic VA (the corrected shifts recover
the canonical index fields; the parent-level shift differs at
every level) and counts real `w19sb va=` resolutions in the
committed corr carrier log.

**F-W19SB-REV-2 (m) -- `stage=userspace` was a tautology.**
The latch fired on `saw_hi && rip < 0x8000_0000` -- a 2 GiB
band that admits the re-entered entry stub and member text,
with `saw_hi` global-monotone from boot 1. The latch now
reads the sampled exit's CS selector (`VCPU_SREG_CS_SEL`) and
requires `cs & 3 == 3`: the first post-commit ring-3 exit
flips the stage, not any low post-commit rip. The impl doc
scopes the field as a monotone post-commit maximum and
attributes per-boot ring-3 reach to the `cpl=3` exits and the
per-boot `PID: 1 Comm: init` panic dumps. `corr_rev2`
re-reads the latch region for the discriminator and checks
the corr log still reaches `stage=userspace` on real cpl=3
evidence.

**F-W19SB-REV-3 (m) -- boot 3's cycle was overstated.** The
doc/sidecar/TRACK-U row said "panic -> triple -> reset
commit"; the committed log shows `w19 bound: triple past
reset door` at `w17r_commit == W17R_MAX_RESETS` (2) -- the
third triple is refused by design and no third commit exists.
All three surfaces now name the bound. `corr_rev3`
re-derives it from the canonical log itself (the bound line
follows the third `w19 dlvry v=0xe -> triple`; `commit n=3`
is absent) and checks the doc, impl sidecar, and the
`| w19-second-boot |` row for the naming.

**F-W19SB-REV-4 (n) -- dev-run citations and a phantom byte
decode.** The doc cited probe lines (`rip=0x100264`,
`gdtr=0x15b20d0`, `rip=0x1422f8`) that appear in zero
committed artifacts -- `corr_rev4` re-greps the canonical
log for all three needles (0 hits each) -- and phrased the
ltr-scrub gate as a byte decode through the member page-0
hole that can never carry bytes. The doc now marks the
citations uncommitted dev-run output and restates the gate
as what it checks: the selector + descriptor signature
(ltr's target slot carries a TSS descriptor), with the
page-0 hole named.

**F-W19SB-REV-5 (n) -- dead probe fields and an inverted
span list.** `staged head=`, `ltrsite=`, and `page0=` print
empty by construction: member page 0 is the cptr-unresolvable
window hole and `w19sb_gread` refuses it, so those fields can
never carry bytes. The doc now names them empty by
construction instead of advertising them as forensics. The
`tss@`, `stk@`, and `ripb@` reads took linear addresses as
GPAs; all three now resolve through the fixed `w19sb_walk`
before dereferencing (`tss@<lin>><gpa>=`,
`stk@<rsp>><gpa>=`, `ripb@<gpa>=` in the corr log). The doc's
`zero_runs` parenthetical named the authored spans (zpage,
gdt, acpi band, kernel tail, initrd) -- the complement of
what is wiped; it now names the wiped set: the gaps between
the authored spans, which is what `con::zero_runs(&plan)`
computes and `ram wiped=` scrubs.

## Discipline kept

- `vmm_smoke/` bytes only in the walk indexing, the stage
  latch, and the linear-addressed probe reads; zero
  `kernel/src`, `shared/`, `tools/`, `init/` bytes.
- The review pin file and the review doc's findings carry
  zero edits; closure is the append-only addendum (marked
  `corr (w19-second-boot):`).
- The impl pin file needed no edits: the pinned print
  literals (`w19sb staged head=`, ` ltrsite=`, ` tss@`,
  `w19sb probe rip=`) survive verbatim -- the dead fields are
  kept as prints and named honest in the doc rather than
  deleted.
- The pre-corr canonical log is untouched; the corr lane's
  evidence lives in the new
  `kernel/logs/corr-w19-second-boot/` directory so frozen
  pins keep verifying the reviewed artifact byte-identical.
- US-ASCII on every new/edited file.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<repo> cargo test --manifest-path
  <repo>/kernel/tests/r01a-host/Cargo.toml --lib` --
  serial suite; this lane's 7 pins green, all five
  `defect_*_w19sb_rev*` flipped green; paired FAILED-name
  diff vs the 3f32e35fa worktree = +2/-5 (the two new reds
  are the sanctioned head-relative self-purity class --
  `r_rev_w16_nohz_broadcast::zero_production_bytes` and
  `r_rev_w16_unsafe_docs::bookkeeping` trip on any lane
  whose mandated delta touches vmm_smoke/docs.tracku;
  integrator-owned, verbatim in the sidecar).
- `bash tools/check-abi-freeze.sh` -- PASS (no gated
  surface touched).
- `cargo check -p vmm_smoke --target x86_64-unknown-none`
  -- PASS.
- `rustfmt --check` on the pin file; the linux_leg hunks
  conform against a formatted copy of the file.
