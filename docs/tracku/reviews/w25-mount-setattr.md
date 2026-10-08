# rev-w25-mount-setattr -- hostile review of merge `00cd0e573`

Merge `00cd0e57398fcbdd6badf9759f555fba51f81b47` -- "merge
feat/w25-mount-setattr into wave1/integration (chronological
union; verbatim graft concat)". Parents `63e8ef7ba` +
`4b529c9a8`, merge-base `b88e66b1c`. Reviewed surface: the
first mount_setattr(2) leg (nr 442) -- wire `w25sb` (dispatch
tag `w25sa` collided with w25-sched-affinity's census,
divergence disclosed on every surface), persona
`tools/linux-guest/src/w25-mount-setattr-init.c`, census
graft in `vmm_smoke/src/linux_leg.rs`.

**VERDICT: REVISE -- 0C/0M/2m/0nn.**

Every load-bearing claim re-derived TRUE from first
principles. Two minor (m) record defects: a fabricated
carrier multiplicity claim, and a stale/fabricated grafted
ELF sha256 recorded on three surfaces. Neither touches the
wire, the census, or the fence demand.

## Re-derived TRUE (independent, nothing trusted)

- **Merge identity**: `git rev-list --parents` ==
  `00cd0e573` = `63e8ef7ba` + `4b529c9a8`; `git merge-base`
  == `b88e66b1c`. Two-parent union merge as recorded.
- **Impl pins 8/8 GREEN at the merged tip**
  (`cargo test --lib r_w25_mount_setattr`: 8 passed; 0
  failed; 13429 filtered -- verbatim tail in
  `impl-pins.txt`).
- **Carrier recount verbatim**: the committed
  `carrier-release.host-smp1-m768.log` is 125,929 lines;
  every `w25sb <stage>` mark a singleton `ok=1` for all 38
  wire stages; `w25sb cnt sa=63 st=33 rf=30 mt=16 ch=2
  ok=1` at :75521 with sa == st+rf exact; `w25sb all`
  :78032 + `all+` :80410; `w25sb done:` :125918 strictly
  after `w25cs done:` :125917; zero `w25sb fail`.
- **Ledger semantics source-verified**: `w25sb_n_sa` =
  nr-442 doors, `n_st` = rc==0, `n_rf` = rc<0
  (init.c:97-100, 156-161); mt=16 decomposes as hush+3,
  uns+1, mnt+4, att+1, otr+1, sub+4, um2+2 (init.c:213,
  280, 325, 350, 761, 938, 1016-1018); ch=2 = the two
  child checks (:796, :994). `dry-run.strace` recounts 64
  mount_setattr calls = 63 parent + 1 child -- door-for-
  door vs `sa=63`.
- **FEATURED ELF re-measure on FOUR trees** (verbatim
  RUSTFLAGS recipe, isolated target dirs, nightly
  2026-09-02): lane merge-base `b88e66b1c` sha256
  `1ed43acae26629301e65b779af61e5b978400a71ae330fdd768465a0a1c0598f`
  == recorded baseline **byte-exact**; merge^1 `63e8ef7ba`
  sha256 `8f7cfa44..` 191 pages; lane tip `4b529c9a8`
  sha256 `41daf4ca36e21bcfb8e44f5c43c0f8ca9232b7dd62b1f134514c943efb44529e`
  = 192 PT_LOAD (162+18+12, LOAD3 0xafe0->0xb010 = +48B
  over the 32B tail slack); merged tip `00cd0e573` sha256
  `7e520db465205976deab322bcb9ee0d951d00915d190ea944ad8227daab2e83e`
  = 192 PT_LOAD (LOAD3 0xb318). PT_LOAD delta +1 TRUE on
  both grafted candidates; the "150B blob + ~18B literals
  inside LOAD2's slack" claim reproduces exactly (+0xa8 =
  168B on the lane tip).
- **Armed span live-parsed**: `init/src/loader.rs:2837`
  base 3840 limit 4096 (256 slots);
  `domain_stack_pages(vmm_smoke.elf)` = 18; grafted demand
  192+18+1 = 211 <= 256.
- **Independent host re-probe** (this review's own raw-
  syscall-442 program
  `kernel/logs/rev-w25-mount-setattr/host-reprobe.c`, not
  the lane's; run inside `sudo -n unshare -mpf --mount-proc`
  per the box-killer fence) reproduces EVERY recorded
  verdict on 6.8.0-1061-aws: all-zero attr nop rc=0 on a
  BAD fd and on ENOENT (early-return before lookup); real
  door -EBADF; flags unknown -EINVAL / NO_AUTOMOUNT /
  all-four land; size 0/8/31 -EINVAL, 32 lands, 64-zero-
  tail lands, nonzero-tail / >page -E2BIG, bad ptr -EFAULT;
  RDONLY set -> write -EROFS, clr -> write lands; set+clr
  same bit nets SET; _ATIME enum (bare/partial/two -EINVAL,
  clr=0x70+one value lands with the right f_flags);
  propagation PRIVATE/SHARED/SLAVE/UNBINDABLE land, BIND /
  REMOUNT / two-bit -EINVAL, prop+attr lands; detached
  fsmount arm lands rdonly+prop; IDMAP grammar (>INT_MAX
  -EINVAL, bad fd -EBADF, non-userns -EINVAL, detached
  lands, second -EPERM, init userns -EPERM); IDMAP-in-clr
  -EINVAL; NOSYMFOLLOW lands; AT_RECURSIVE top+sub vs
  non-recursive top-only proven by f_flags; setuid(65534)
  child -EPERM.
- **Census graft recounted**: `static W25SB_CTRS:
  [AtomicU8; 43]` :15370; `W25SB_STAGES_B: [u8; 150]`
  :15371 -- blob re-measured exactly 150B (38x3-char names
  -1 for 2-char `rw` + 37 spaces); `w25sb_arm` bare-called
  at exactly two uart sites (:21873 `uart.line(n)`,
  :29277 `uart.line(uart.pending())`); ledger fields
  sa/st/rf/mt/ch decoded via shared `w25qc_dec_field` into
  ctrs[38..42]; `print("w25sb done:")` :33550 strictly
  after `print("w25cs done:")` :33502; the `all+` alias
  dodge (`rest.get(name.len()) == Some(&b' ')`) present.
- **bzImage kallsyms re-derived**: committed Alpine
  6.6.14-0-virt vmlinux 33,856,000B;
  `__x64_sys_mount_setattr` x1, `sys_enter_mount_setattr`
  x1, `sys_exit_mount_setattr` x1, `do_mount_setattr` x0
  (inlined) -- the door is live in the guest kernel.
- **Scope + firstness**: `git diff 63e8ef7ba..00cd0e573`
  = 22 files, 192,370 insertions, ZERO
  kernel/src/shared/libveridian/pm bytes; `mount_setattr`
  virgin at merge^1 over tools/linux-guest/src +
  vmm_smoke/src; zero diff3/conflict residue on the merged
  tree.
- **Wire tag divergence disclosed, not a defect**: probe
  prints `w25sa` (dispatch-assigned, owned by
  w25-sched-affinity); the counted wire rides `w25sb` +
  hush `w25sq`; TAG NOTE at host-probe.log:4-9 discloses.

## Findings

### F-W25SB-REV-1 (m) -- fabricated carrier multiplicity

The impl sidecar's CARRIER PROOF (:99-100) narrates "guest
iterates twice -> each appears 2x; per-boot census =1s".
Falsified: every `w25sb <stage>` mark is a **singleton** in
the committed carrier log (38/38 counted marks appear
exactly once; the carrier's own `carrier-release...cmd.txt`
records `iteration=1 of 1`; the census dump fields are all
=1). Same class as sibling F-W25CS-REV-3 -- a boilerplate
claim copied from a multi-iteration leg.

FIXED state: the sidecar no longer claims a 2x /
iterates-twice wire multiplicity.

### F-W25SB-REV-2 (m) -- stale/fabricated grafted sha256 on three surfaces

Three surfaces record grafted sha256
`88178f6ee093803f897c5c471eb0a14bdbb140275e5e23e4f17d43cd5331358a`:
the impl sidecar (:112), the TRACK-U impl row, and the
loader.rs clause ("FEATURED union ELF re-measured on this
tree"). This review rebuilt the ELF deterministically on
every committed candidate: lane merge-base `b88e66b1c` ->
`1ed43aca..` (matches the recorded baseline byte-exact,
proving recipe determinism); lane tip `4b529c9a8` ->
`41daf4ca..`; merged tip `00cd0e573` -> `7e520db4..`;
merge^1 `63e8ef7ba` -> `8f7cfa44..`. The recorded grafted
sha reproduces on **no committed tree** -- a stale measure
(pre-final graft state) or a fabricated literal. The
load-bearing claim is TRUE regardless: PT_LOAD delta +1 =
192 pages via LOAD3's 32B tail-slack crossing reproduces
verbatim on both grafted candidates.

FIXED state: no impl surface records `88178f6e` as the
grafted sha256 (the true grafted-on-base sha is
`41daf4ca..`; the true merged-tip sha is `7e520db4..`).

## Expected-red defect pins

`kernel/tests/r01a-host/src/r_rev_w25_mount_setattr.rs`
carries `defect_F_w25sb_rev1_mark_multiplicity_2x` and
`defect_F_w25sb_rev2_grafted_sha_stale`, each asserting the
FIXED state (red until a corr lane or integrator graft
heals the record).

## Evidence

`kernel/logs/rev-w25-mount-setattr/` --
`merge-id.txt`, `carrier-recount.txt`, `elf-remeasure.txt`,
`host-reprobe.c` / `host-reprobe.out` /
`host-reprobe-envelope.txt`, `kallsyms.txt`,
`census-recount.txt`, `dry-run-recount.txt`, `scope.txt`,
`bookkeeping.txt`, `impl-pins.txt`, `findings.txt`.
Sidecar `kernel/logs/solo-integration/rev-w25-mount-setattr.cmd.txt`.

## Corrective addendum (corr-w25-mount-setattr)

Corrective lane `corr/w25-mount-setattr` closing the two
findings, branched off `origin/wave1/integration` tip
`9dbfa5809` (this review's own merge). Both record
falsities are fixed verbatim on their surfaces; every
committed wire byte and the runtime evidence stand. Zero
edits to the findings above.

| id | status | closure |
| --- | --- | --- |
| F-W25SB-REV-1 (m) | CLOSED | The impl sidecar's CARRIER PROOF now describes the singleton wire honestly: every one of the 38 counted marks appears exactly once on the one-boot 125,929-line wire (carrier cmd.txt `iteration=1 of 1`, the `w25sb done:` census carries all `=1`s). The "2x"/"iterates twice" multiplicity claim is gone. |
| F-W25SB-REV-2 (m) | CLOSED | The stale grafted sha `88178f6e..` is off every impl surface: the sidecar's FEATURED ELF re-measure now records the true lane-tip grafted sha `41daf4ca36e21bcfb8e44f5c43c0f8ca9232b7dd62b1f134514c943efb44529e`, and the loader.rs w25-mount-setattr clause records the true merged-tip union ELF `7e520db465205976deab322bcb9ee0d951d00915d190ea944ad8227daab2e83e` (in-place swap inside the mega-line; armed `limit:` untouched). The TRACK-U impl row carries no sha literal (that arm was green at base). The +1 PT_LOAD delta claim stays TRUE on both grafted candidates. |

Defect pins: `defect_F_w25sb_rev1_mark_multiplicity_2x` and
`defect_F_w25sb_rev2_grafted_sha_stale` (both flipped green
by this lane's heals) in the frozen
`kernel/tests/r01a-host/src/r_rev_w25_mount_setattr.rs`. The
corr module
`kernel/tests/r01a-host/src/r_corr_w25_mount_setattr.rs`
re-derives the healed states host-side.
