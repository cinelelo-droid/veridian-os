# REVIEW w25-userfaultfd (hostile review lane)

Scope: the merged `w25-userfaultfd` chain (userland lane 46 -- the
first `userfaultfd(2)` e2e leg: UFFDIO_API/REGISTER/COPY/UNREGISTER
with a cloned faulting thread, blocking reads, and a verbatim
-ENOENT out-of-range refusal; census `w25uf`). Merge point:
`a64f71e2e` on `wave1/integration`; review tree: `a64f71e2e` itself
(the tip at review time IS the reviewed merge). Review-only: no
`vmm_smoke`, `kernel/src`, `init/src`, `tools`, or impl-pin edits
were made by this lane.

VERDICT: **REVISE -- 1C/0M/1m/2nn**

One critical finding (the lane's stage_span "merged-tip re-measure"
is falsified -- the recorded sha is byte-for-byte the LANE-TIP
ELF's, and the armed band it "re-aimed" under-covers the true
merged-tip demand by one slot, which is a fail-closed spawn denial
for vmm_smoke), one minor (pack script mode 100644), two nits.
Every other load-bearing claim re-derived clean: all sixteen stage
marks verbatim at their own line numbers, every field decode
matches x86_64 uapi and the box's real headers, emit-after-check
holds line by line, the blocking-read proof is real (host strace
shows the read unfinish then resume on the child's fault), the
-ENOENT range arg is verbatim, the persona rebuild is byte-exact,
and the merge scope is the declared 14 files.

## Verified (re-derived, not trusted)

1. **Carrier identity.** `kernel/logs/w25-userfaultfd/carrier-
   release.host-smp1-m768.log`: 120,124 lines, sha256
   `56769240bfb9e6ad5060e7b920004f34bcd8fad5756c69106b1d20bc8074a8ec`
   == its `.cmd.txt` `iter1_log_sha256`; teardown :120124
   `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT`;
   `iter1_terminal_marker=observed`, `marker_misses=0`, exit 0. The
   `BUG`/`fault` substring hits are `[TIMER DEBUG]` boot ticks and
   the disclosed mid-run gpa note at :9438 -- zero real fault
   lines.
2. **All sixteen stage marks, byte-exact at their own line
   numbers, in wire order**: :46532 ini -> :48332 ffd -> :50741
   api -> :52563 map -> :54363 reg -> :55792 thr -> :58373 ev1 ->
   :59752 cp1 -> :62333 ev2 -> :63733 cp2 -> :65533 bnd -> :68017
   obs -> :69178 unr -> :70621 clo -> :71989 cnt -> :75611 all ->
   :120117 `w25uf done:` census -> :120124 teardown. Every mark is
   a singleton; the `w25nz` hush/mounts marks (:44144 echo-off,
   :45133 mounts=4) and the lone `w25uf fail stk` abort class are
   uncounted by construction (no census arm matches either).
3. **Field decodes.** ini pid=1 ppid=0; ffd fd=3
   fl=0x0000000000080001 (O_CLOEXEC|UFFD_USER_MODE_ONLY, and the
   *absence* of O_NONBLOCK is what makes the read a real blocking
   one); api rc=0 io=0x8000000000000003 (REGISTER|UNREGISTER|API
   bits 0/1/63) ft=0x000000000001ffff (THREAD_ID 0x100 inside);
   map a=0x7f1c874c7000 n=8192; reg rc=0 io=0x13c
   (WAKE|COPY|ZEROPAGE|MOVE|POISON); thr tid=46 rc=46; ev1
   ev=0x12 a=0x..c7000 fl=0 pt=46; cp1 rc=0 cp=4096; ev2
   a=0x..c8000 pt=46; cp2 cp=4096; bnd a=0x..c9000 (= base+0x2000,
   one page past the range end) rc=-2 (-ENOENT verbatim); obs
   tid=46 v0=0x4746454443424140 v1=0x4f4e4d4c4b4a4948 (the
   child's own post-copy read-backs, byte-exact LE pattern words);
   unr rc=0; clo rc=0 m1=0 m2=0; cnt ev=2 cp=8192; all all-ones.
   The `w25uf done:` line mirrors every counter plus ev=2/cp=8192.
4. **Census machinery** (`vmm_smoke/src/linux_leg.rs`): 18 counter
   decls (16 stage + `w25uf_ev`/`w25uf_cp` leg ledgers) at
   :13619-13639; 16 unguarded `contains("w25uf <stage> ")` arms at
   the completed-line drain :18253-18301 AND a byte-identical set
   in the tail-flush pending-line mirror :23999-24045 (32 arms
   total, disjoint by construction); `w25uf_dec_field` at :11060
   feeds the ev/cp leg ledgers off the `w25uf cnt ` mark at both
   sites; `w25uf done:` print at :26582 sits after `w25xa done:`
   :26521 in source order (chronological append). No counter is
   armed to anything but the real UART-line path.
5. **Emit-after-check, line by line** (`w25-userfaultfd-init.c`):
   every stage computes its `*_ok` verdict from the syscall result
   before the mark flushes (`ffd_ok`, `api_ok` requiring the
   REGISTER+UNREGISTER+API bits, `map_ok`, `reg_ok` requiring the
   COPY bit, `thr_ok` requiring tid_word store, `ev1_ok`/`ev2_ok`
   requiring the full 32-byte PAGEFAULT decode with the expected
   address + no write flag, `cp1_ok`/`cp2_ok` requiring rc=0 AND
   cpy.copy==4096, `bnd_ok`, `obs_ok` requiring tid+v0+v1+phase==2,
   `unr_ok`, `clo_ok`, `cnt_ok` requiring ev==2 && cp==8192); each
   `if (!*_ok) park()` keeps a failed stage's later marks absent,
   so the census cannot mint a false ledger. The one pre-mark
   abort (`w25uf fail stk` on the stack mmap) is uncounted.
6. **Real blocking-read proof.** The uffd fd is minted with
   `O_CLOEXEC|UFFD_USER_MODE_ONLY` only -- fl=0x80001, no
   O_NONBLOCK anywhere. Host strace of the built persona
   (`kernel/logs/rev-w25-userfaultfd/host-strace.txt`) shows the
   monitor's `read(3, <unfinished ...>` parked at :26 and `<...
   read resumed>"\22\0\0..." = 32` only after the child's fault
   queued the event -- the 32-byte uffd_msg payload decodes
   event 0x12 + pf address + ptid=the child verbatim. The wire
   order ev1->cp1->ev2->cp2 is the same causal chain.
7. **The -ENOENT range arg.** `cpy.dst = base + W25UF_LEN` points
   one page past the registered end; the carrier mark records
   rc=-2 and the host strace reproduces `UFFDIO_COPY {dst=
   0x76c795d6e000, ...} = -1 ENOENT` verbatim.
8. **uapi constants** -- all correct vs the box's real headers
   (compiled probe output committed in `source-audit.log`):
   UFFDIO_API=0xc018aa3f, UFFDIO_REGISTER=0xc020aa00,
   UFFDIO_UNREGISTER=0x8010aa01, UFFDIO_WAKE=0x8010aa02,
   UFFDIO_COPY=0xc028aa03, UFFDIO_ZEROPAGE=0xc020aa04,
   sizeof(uffd_msg)=32 (probe-verified layout: ev u8 @0, pf_addr
   @16, pf_ptid @24), UFFD_API=0xaa, UFFD_EVENT_PAGEFAULT=0x12,
   MODE_MISSING=1, FEATURE_THREAD_ID=0x100, USER_MODE_ONLY=1;
   syscall nrs 323/16/9/11/56/60/186/202/0/1/231/165/173 all match
   x86_64 uapi.
9. **Persona + pack re-run.** `bash tools/linux-guest/pack-
   w25-userfaultfd-initramfs.sh` reproduces both recorded sha256s
   byte-identically: init ELF sha
   `16aaf12564720980808fe5819ef5c174425ab83287a20f9ab49995a0b02154a0`,
   initramfs.cpio sha
   `3f32e58fcb23f9e2cb8bfbc0f721f5da35225bdbe1323203d64a5858f7fd372d`.
10. **Merge scope**: `git diff --name-only d2196a406..a64f71e2e` is
    exactly the declared 14 files (`.gitignore`, TRACK-U,
    `W25_USERFAULTFD.md`, `init/src/loader.rs`, lane sidecar,
    carrier log+cmd, lib.rs, `r_w25_userfaultfd.rs`,
    `linux.fragment`, pack script, init.c, uart.h,
    `linux_leg.rs`) -- zero kernel/src/shared/libveridian/pm
    bytes.
11. **stage_span BASE armature byte-exact**: this review rebuilt
    the `d2196a406` union ELF and got sha256
    `97f0477c1c8099c74e3a56f8b12f84ea27466957a5868b62e9f8302e2b3aabcc`
    -- byte-for-byte the w25-xattr union clause's recorded sha.
    The toolchain is proven faithful, which is what makes the
    head-side finding stick.

## Findings

### F-W25UF-REV-1 (critical): the stage_span "merged-tip re-measure" is falsified and the armed band under-covers true demand by one slot

The lane's clause (`init/src/loader.rs:2804` tail) records:

> "Re-aim (w25-userfaultfd union, FEATURED re-measure): the sixteen
> w25uf census arms + `w25uf done` print grew the union ELF one
> page (first LOAD 131 -> 132) -- FEATURED union ELF re-measured on
> this tree (agent.ld-linked, readelf per-segment ceil(filesz/4096)
> page-span + 16 stack + DDENV): 158 PT_LOAD pages (132+15+11) =
> demand 175, band 3888..4063 inside fence headroom 4063..4096;
> limit 4062 -> 4063; merged-tip ELF sha256
> 24a4828ec76bddd603b324332b1071159c6e7b04caeb3b3c82baf08b19850da0"

Three falsities, each re-derived:

- **The recorded "merged-tip" sha is the LANE-TIP ELF's.** This
  review rebuilt the union ELF at `a64f71e2e` with the recorded
  recipe (agent.ld link, `--features w22-virtio-console`, the
  runner's own RUSTFLAGS): sha256
  `57ea3bd01396864b4c8680cf82172d72f049d1d041da046d25d428268b2da56c`,
  PT_LOAD ceil spans 0x85000/0xef08/0xa9c8 = 133+15+11 = **159
  pages = demand 176**. Rebuilding at the lane tip `d51c2ecc1`
  reproduces the recorded `24a4828e..` sha byte-for-byte (132+15+11
  = 158 = demand 175) -- the lane measured its own tree. The
  merged tip carries 270 linux_leg.rs lines its lane tip lacked
  (`git diff d51c2ecc1 a64f71e2e`), which grew the first LOAD one
  more page (132 -> 133).
- **The "limit 4062 -> 4063" provenance is false at the merge.**
  The base literal at `d2196a406` was already `limit: 4063` (armed
  by the w25-xattr union, its recorded sha `97f0477c..` reproduced
  byte-exact above); the ufd merge diff changes no digit -- it
  only appends the clause.
- **The direction is UNSAFE.** `stage_demand_fits` is `base +
  demand <= limit` semantics enforced fail-closed at consumption
  (`stage >= spec.stage_span.limit` -> "staging overran declared
  span; denied" -> `spawn_unwind`). Armed band 3888..4063 covers
  175 slots; true demand is 176 (159 PT_LOAD + 16 stack + 1 DDENV).
  The DDENV page is the 176th consumer -- denied at stage 4063, the
  vmm_smoke spawn is refused, and the linux-guest carrier profile
  cannot boot at `a64f71e2e`. This is the same class as rev-pidfd
  F-M-1's falsified stage_span re-measure pushed past M precisely
  because a denial occurs (pidfd's was M *because* its direction
  was safe).

FIXED state the corr lane must land: `limit: 4064` (176 slots,
fence headroom 4064..4096 still holds) and a clause recording the
true merged-tip numbers (159 PT_LOAD 133+15+11, demand 176, sha
57ea3bd0..) with honest provenance (xattr armed 4063; this union
needed one more slot).

### F-W25UF-REV-2 (minor): the pack script is committed mode 100644

`git ls-files -s tools/linux-guest/pack-w25-userfaultfd-initramfs.sh`
= 100644; `./pack-w25-userfaultfd-initramfs.sh` fails
`Permission denied`. Every `pack-w25-*` sibling in the index is
100755 (the `pack-ext-*` outlier class aside). The `bash <script>`
replay reproduces both sha256s byte-identically, so evidence is
unaffected -- the recorded carrier-build recipe convention is just
not replayable by path. Same class as F-W25TF-REV-1. FIXED: index
mode 100755, blob byte-identical.

### F-W25UF-REV-3 (nn): `bnd_ok = rc < 0` accepts any refusal errno

`w25-userfaultfd-init.c:436` -- the `bnd` verdict is `rc < 0`, so
the mark prints `ok=1` for -EINTR/-ENOMEM as happily as -ENOENT;
only the wire's own `rc=-2` field carries the real errno. The claim
"the out-of-range COPY refusal earns -ENOENT verbatim" is therefore
under-pinned at the check (the recorded wire is honest -- it did
earn -2). FIXED: `bnd_ok = rc == -W25_ENOENT` (or equivalent).

### F-W25UF-REV-4 (nn): `ev_seen++` counts issued reads, not validated events

`ev_seen++` runs immediately after each `w25_read` return, before
the event payload is validated (`ev1_ok`/`ev2_ok` are computed the
line above but the counter does not consult them). The `w25uf cnt`
ledger's `ev=` field thus counts read attempts, kept honest only
because a failed check parks before `cnt`. FIXED: tally validated
events (`ev_seen += ev1_ok` / `ev_seen += ev2_ok` style).

## Non-findings (checked and cleared)

- The `cnt_ok` predicate binds both counters (`ev_seen == 2 &&
  cp_bytes == 2 * W25UF_PG`) and `all` derives every field from a
  recorded stage -- no minting path.
- The `w25uf done:` print's `cp=8192` is byte-count verbatim from
  the persona's own `cnt` mark (not an independent recount) -- the
  same verbatim-mirror convention siblings use.
- `w25uf fail stk` is the lone abort-mark class and matches no
  census arm; `w25nz` is a real distinct prefix.
- `thr` mark's `rc=` field prints the clone return (the tid) --
  odd name, correct value, documented in the source.
- The sidecar's host-strace tid (`clone=6`, `ptid=6`) is that
  box's own artifact; the mechanism claim is the syscall chain,
  which this review reproduced verbatim (tid 30411 here).
- Merge `.gitignore` tail is clean -- zero conflict-marker lines
  (the F-W25CAP-REV-4 class does not repeat).
- TRACK-U row does not claim a `0755` pack mode (honest absence;
  the mode defect is F-2's).

## Gate state

- `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml
  --lib` paired base-vs-head: see
  `kernel/logs/rev-w25-userfaultfd/{base,head}-failed.txt` +
  `suite-comm.txt`. Head-only reds = this review's four
  `defect_*` pins plus the ambient committed-delta expected-red
  family (foreign stage_span/bookkeeping/scope pins). Zero
  `r_w25_userfaultfd::tests::*` reds; zero base-only.
- `bash tools/check-abi-freeze.sh`: PASS.
- Union ELF re-measure both tips (the F-1 evidence):
  `kernel/logs/rev-w25-userfaultfd/stage-span-measure.txt`.
- US-ASCII: all authored files scan zero non-ASCII bytes.

Expected-red pins this lane adds: `defect_C_w25uf_rev1_
stage_span_under_armed`, `defect_m_w25uf_rev2_pack_script_mode`,
`defect_n_w25uf_rev3_bnd_errno_underpinned`,
`defect_n_w25uf_rev4_ev_seen_counts_attempts` -- all asserting the
FIXED states above, red until the corrective lane lands them.

## Corrective addendum (corr-w25-userfaultfd)

Corrective lane `corr/w25-userfaultfd` closing the four
findings, branched off `origin/wave1/integration` tip
`af692a823` -- this review's own merge, which already
carried the integrator's loader.rs heal for F-1. The
remaining lane-side edits are verdict-semantics and
record surfaces only; every committed wire byte and the
runtime evidence stand. Zero edits to the findings
above.

| id | status | closure |
| --- | --- | --- |
| F-W25UF-REV-1 (critical) | CLOSED | Healed integrator-side on this review's merge: the loader mega-line carries `heal (integrator, rev-w25-userfaultfd F-W25UF-REV-1)` recording the true merged-tip measure verbatim (159 PT_LOAD pages 133+15+11, demand 176, ELF sha256 57ea3bd01396864b4c8680cf82172d72f049d1d041da046d25d428268b2da56c) and the armed literal is `limit: 4064` -- band 3888..4064 covers demand 176 inside fence headroom 4064..4096; the falsified lane clause stays as verbatim history and `limit: 4063` no longer stands armed. Lane-side residual closed on this lane: the TRACK-U `w25-userfaultfd` impl row's stage_span cell echoed the lane-tip numbers under a merged-tip label -- it now records the merged-tip measure and the lane-tip numbers (158 PT_LOAD 132+15+11, demand 175, band 3888..4063, sha 24a4828e) ride an explicit lane-tip label disclosing the prior mislabel. |
| F-W25UF-REV-2 (minor) | CLOSED | `git ls-files -s tools/linux-guest/pack-w25-userfaultfd-initramfs.sh` now reports mode 100755 (the sibling pack convention) with blob `e38beb394e16efc230b091a09cb3b3b6c39b8a2a` byte-identical -- a mode-only change, zero content delta; the by-path invocation this review proved Permission denied now honors the exec bit. |
| F-W25UF-REV-3 (nn) | CLOSED | init.c binds the pinned errno: `bnd_ok = rc == -W25_ENOENT;` replaces the any-refusal `bnd_ok = rc < 0;` predicate (the `cpy.dst = (unsigned long)base + W25UF_LEN;` premise stands). The door header gains the sibling-convention alias `#define W25_ENOENT W25UF_ENOENT` over `W25UF_ENOENT 2`. Re-derived against the frozen carrier's `w25uf bnd ... rc=-2`: -2 == -W25_ENOENT still yields ok=1, while a foreign refusal (e.g. -4 EINTR) now fails the verdict. |
| F-W25UF-REV-4 (nn) | CLOSED | init.c tallies validated events: `ev_seen += ev1_ok` and `ev_seen += ev2_ok` replace the two bare `ev_seen++;` sites, each directly fed by its event's ok verdict (read -> verdict -> tally); no `ev_seen++` remains. The `w25uf cnt ev=` ledger now counts validated PAGEFAULTs, matching the frozen carrier's `cnt ev=2` -- both issued reads did carry a validated event, so the recorded wire stays honest. |

Defect pins: `defect_C_w25uf_rev1_stage_span_under_armed`,
`defect_m_w25uf_rev2_pack_script_mode`,
`defect_n_w25uf_rev3_bnd_errno_underpinned`,
`defect_n_w25uf_rev4_ev_seen_counts_attempts` (all
flipped green by this lane's fixes) in the frozen
`kernel/tests/r01a-host/src/r_rev_w25_userfaultfd.rs`.
The corr module
`kernel/tests/r01a-host/src/r_corr_w25_userfaultfd.rs`
re-derives the healed states host-side.
