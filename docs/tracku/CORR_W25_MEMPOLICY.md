# CORR-W25 MEMPOLICY -- corrective leg

Lane `corr-w25-mempolicy` (branch `corr/w25-mempolicy`):
the corrective leg closing the five findings of the hostile
review `rev-w25-mempolicy` (report
`docs/tracku/reviews/w25-mempolicy.md`, verdict REVISE --
0C/0M/0m/5nn). This lane branched off
`origin/wave1/integration` tip `755ac52c9` -- the review's
own merge -- so no rebase was needed.

Dispatch context (disclosed like the corr-w25-bpf and
corr-w25-quotactl siblings): the referenced brief file was
not present on this VM (the briefs live on the parent VM);
the contract was reconstructed from the dispatch text plus
the review doc's findings plus the defect pins' FIXED
assertions plus the sibling corr shape, and every fix was
verified against the pins before committing.

All five findings are provenance/narrative-surface class
(nn) -- no kernel bytes, no persona syscall-site changes.
The heals land on exactly the surfaces the defect pins
flat-check:

- `docs/tracku/W25_MEMPOLICY.md` -- provenance + the ~17
  scrambled stage bullets rewritten;
- `kernel/logs/solo-integration/w25-mempolicy.cmd.txt` --
  provenance + stage chain rewritten;
- `tools/linux-guest/src/w25-mempolicy-init.c` -- header
  provenance comment, mbd capture fix, mfl flag comment;
- `tools/linux-guest/src/w25-mempolicy-uart.h` -- stale
  refusal-bound prose;
- `kernel/logs/w25-mempolicy/host-probe.log` -- guest
  provenance + the bit-8 flag name;
- `TRACK-U-NATIVE-USERLAND.md` -- the `| w25-mempolicy |`
  impl row re-narrated (+65 -> +63 numstat) and this lane's
  `| corr-w25-mempolicy |` END row appended;
- `kernel/tests/r01a-host/src/lib.rs` -- the mempolicy
  family re-seated out of the memfd-seal trio and the corr
  admits (sorted MODS + ROWS + END decl).

## Finding -> fix map

**F-W25MP-REV-1 -- guest-kernel provenance.** The four
surfaces claimed two contradictory wrong kernels: the doc
x2 + sidecar said "Alpine 7.1.13", init.c + the probe log
x2 said "buildroot 7.1.13". The wire's committed-payload
uname is `6.6.14-0-virt #1-Alpine` -- the stock Alpine
linux-virt bzImage the repo carries, not the block-device
lanes' buildroot kernel. CLOSED: all four surfaces now name
the committed Alpine 6.6.14-0-virt payload (no
CONFIG_NUMA, kallsyms-verified absence of mempolicy
internals -- the -ENOSYS family).

**F-W25MP-REV-2 -- scrambled stage narratives.** ~17 of the
43 stage bullets in the doc (echoed in the sidecar and the
TRACK-U impl row) described stages other than what the
committed persona runs. CLOSED: every bullet now names the
true verdict -- `gnz` MEMS_ALLOWED at maxnode=1 (the
zero-bit window, mask canary survives), `gpu` F_ADDR over
unmapped space (-EFAULT), `gpx` over-bound maxnode 1<<40
(-EINVAL), `gpe` faulting nodemask (-EFAULT), `spi`
MPOL_PREFERRED{node0} pol 1, `sil` MPOL_INTERLEAVE{node0}
pol 3, `sbl` BIND NULL-mask refusal, `mb0` MPOL_DEFAULT
clears the vma policy, `mny` MPOL_PREFERRED_MANY{node0}
pol 5, `ml0` len-0 no-op, `mbs` MF_STRICT over an unmapped
range (-EFAULT), `mem` mode 6 (>= MPOL_MAX), `mfl`
kernel-internal flag bit 8 (1<<8), `mmv` MF_MOVE|MF_STRICT
over the lane's own pages, `mef` nodemask-pointer fault
(-EFAULT).

**F-W25MP-REV-3 -- ROWS seat.** `| w25-mempolicy |` sat
between `| w25-memfd-seal-rev |` and
`| corr-w25-memfd-seal |` -- wedged inside another family's
impl->rev->corr trio. CLOSED: the mempolicy family's own
contiguous impl->rev->corr block now seats after the seal
trio (before `| w25-mincore |`), impl -> rev -> corr
pair-adjacent.

**F-W25MP-REV-4 -- uart.h stale prose.** The header claimed
"(>= 5 is -EINVAL)" while defining MPOL_PREFERRED_MANY=5
and MPOL_MAX=6 in the same breath. CLOSED: the bound prose
now reads ">= MPOL_MAX=6 is -EINVAL".

**F-W25MP-REV-5 -- mbd capture + flag name + numstat.**
init.c's mbd ok-expression read `w25mp_pol` after the
F_NODE readback overwrote it -- the BIND-mode assertion was
dead code; and "MPOL_MF_LAZY" misnamed bit 8 (the uapi has
no such flag). TRACK-U's impl row claimed linux_leg.rs
"+65/-0" where numstat measures +63/-0. CLOSED: `long pv =
w25mp_pol` is captured between the F_ADDR and F_NODE calls
and `pv == W25MP_MPOL_BIND` is conjuncted into `ok` on the
live family; bit 8 is described as kernel-internal/unnamed
on every lane surface (init.c mfl comment + verdict table,
host-probe.log flag list); TRACK-U reads +63/-0.

## The defect pins

`kernel/tests/r01a-host/src/r_rev_w25_mempolicy.rs` --
untouched. The five defect pins assert the FIXED state and
flip green at head:

- `defect_F_w25mp_rev1_guest_provenance`
- `defect_F_w25mp_rev2_stage_narrative`
- `defect_F_w25mp_rev3_rows_seat`
- `defect_F_w25mp_rev4_uart_stale_prose`
- `defect_F_w25mp_rev5_persona_and_tracker`

## Discipline kept

- Zero edits to `r_rev_w25_mempolicy.rs` (the defect pins'
  assertions stand verbatim -- `corr_defect_pins_verbatim`
  re-asserts each needle).
- Zero edits to the review doc's findings: closure is the
  append-only `## Corrective addendum (corr-w25-mempolicy)`
  section (CLOSED x5 table + defect-pin list).
- Zero kernel/src/shared/libveridian/pm/vmm_smoke/init
  committed bytes; the tools delta is exactly the two
  sanctioned files (init.c comments + the mbd pv-capture;
  uart.h bound prose).
- The frozen impl pin `r_w25_mempolicy.rs` is untouched --
  its own falsified prologue narrative is pinned history and
  stays; the wire bytes it guards are unchanged (the mbd
  fix captures `pv` inside an existing readback block and
  emits the same marks).
- The honest probe record `MOVE_ALL            rc=-EPERM` in
  host-probe.log (rev green pin's needle) is kept verbatim.
- US-ASCII everywhere this lane authors; em-dashes render
  as `--`.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=<isolated>
  cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- paired
  base (`755ac52c9` detached worktree) vs head; the
  base-vs-head FAILED diff is the five defect flips plus
  the classified integrator-owned head-only reds
  (records-domain/bookkeeping classes every lane trips).
  Verbatim tails in `kernel/logs/corr-w25-mempolicy/`.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt --edition 2021` on the authored pin file;
  US-ASCII on every authored file/line.
- EXPECTED-RED classification in
  `kernel/logs/solo-integration/corr-w25-mempolicy.cmd.txt`.

PR base `wave1/integration`, non-draft.
