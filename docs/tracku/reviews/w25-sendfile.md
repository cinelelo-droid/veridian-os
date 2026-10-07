# REVIEW w25-sendfile (hostile review lane)

Scope: the merged `w25-sendfile` chain (the first sendfile(2)
nr-40 zero-copy transfer e2e leg: file->pipe and
file->socketpair transfers of 8192 bytes each through the
kernel's own copy path, the offset in/out semantics (*offset
100->2100 with the fd position untouched), the NULL-offset
file-position advance (0->8192), EOF-short partial accounting
(req 8192 at pos 6144 -> rc 2048), the NONBLOCK-full -EAGAIN
ring, and the six-shape refusal taxonomy
-EAGAIN/-ESPIPE/-EINVALx3/-EPIPE/-EBADF/-EFAULT; census
`w25snd`). Merge point: `d051faa9a` on `wave1/integration`
(parents `58a78787d` integration / `cbec9e301` lane tip; the
lane's own content rides the single-window delta
`3e585d6c6..cbec9e301`, 13 files). Review tree: merged tip
`2d3e75557` (the merge plus integrator heals `7fcb5faa6` +
`2d3e75557`). Review-only: this lane authored the review doc,
the `r_rev_w25_sendfile` pin module + its lib.rs x3 admits,
the TRACK-U END row, the `.gitignore` negations, the
`kernel/logs/rev-w25-sendfile/` evidence dir, and the
`kernel/logs/solo-integration/rev-w25-sendfile.cmd.txt`
sidecar. ZERO kernel/src/shared/libveridian/vmm_smoke/init/src
bytes written.

VERDICT: **REVISE -- 0C/0M/0m/4nn**

Every load-bearing claim re-derives byte-exact on the merged
tree: the carrier's sha256/line-count/mark wire, the census
fields `sf=12 sg=4 rf=8`, the persona call-site ledger, the
emit-after-check discipline, the dual-sha stage_span graft
(both measures true on their own trees), the zero
production-surface bytes, and the host-probe verdict set (all
fourteen doors reproduced on this box's 6.8.0-1061-aws).
The findings are all record-surface literals: the FIRST
claim's absolute gloss ("never called anywhere in the tree")
is falsified by the tree's own committed carrier logs
(busybox-internal sendfile(40) calls observed at runtime in
three earlier lanes -- unmeasured pack content, never the
measured object), the WIRE DAMAGE disclosure miscounts the
hush marks ("one of the two" -- there are three, two garbled,
and the printk-mute garble at :43301 is omitted from the
record entirely), the foreign-census zero sweep names two
census lines that carry a non-zero `img=1` (this lane's own
staged disk.img observed by their tallies), and the union
splice cut the corr-w25-statfs `.gitignore` negations at the
merge (healed integrator-side at `7fcb5faa6`, verified
verbatim at tip).

## Verified (re-derived, not trusted)

1. **Merge identity + scope.** `d051faa9ab788...` parents
   `58a78787d` + `cbec9e301`, subject "merge w25-sendfile
   into wave1/integration". The merge-side window
   `58a78787d..d051faa9a` touches exactly 48 files -- the 13
   lane surfaces (.gitignore, TRACK-U row, lane doc,
   init/src/loader.rs armed cell, persona .c + uart .h +
   pack .sh, pin file, lib.rs, sidecar cmd.txt, carrier log
   + cmd.txt, linux_leg.rs census machinery) plus 35
   integrator heal files (the `limit: 4078 -> 4079/4080`
   armed-literal re-anchors across the pinning set). Zero
   kernel/src/shared/libveridian/pm bytes in BOTH the
   lane-authored window `3e585d6c6..cbec9e301` and the
   merge window (`git diff ... -- kernel/src shared
   libveridian pm` == 0 lines); the only init/src byte in the
   merge is the loader.rs armed cell `limit: 4079 -> 4080`
   chain-clause -- a legit lane surface. All eight
   lane-authored files are byte-identical between lane tip
   `cbec9e301` and merged tip `2d3e75557` EXCEPT
   r_w25_sendfile.rs, whose delta is exactly the integrator
   heal needle swap (`limit: 4078` -> `limit: 4080` +
   recorded heal clause) -- zero lane-byte loss.
2. **Carrier identity.** `kernel/logs/w25-sendfile/
   carrier-release.host-smp1-m768.log` sha256
   `9f2d65163b82ce4b29a6fb8b012588f7bd65ddcaf483f53281553f48d92bb723`
   = 122,180 lines; the `.cmd.txt` records
   `iter1_log_sha256` = the same sha,
   `iter1_terminal_marker=observed`, `marker_misses=0`,
   `exit_status=0`, the QEMU/OVMF invocation verbatim.
3. **Wire order + field-exactness.** Every claimed mark is a
   singleton on the wire at its recorded offset, in the
   claimed order: `w25snd ini` :46817 -> pw :47903 -> mnt
   :49606 -> mkf :51107 -> pip :52885 -> sfp :54134 rc=8192
   -> drn :55544 n=8192 eq=1 -> adv :56846 pos=8192 -> off
   :58928 rc=2000 offv=2100 pos=0 n=2000 eq=1 -> sfs :60208
   rc=8192 -> rcv :61607 n=8192 eq=1 -> prt :63779 req=8192
   rc=2048 pos=8192 drn=2048 eq=1 -> eag :65654 fill=65536
   rc=-11 drn=65536 -> esp :66881 rc=-29 -> eiv :68443
   a=-22 b=-22 c=-22 -> epi :69701 rc=-32 -> ebd :70906
   rc=-9 -> eft :72183 rc=-14 -> cnt :73670 `sf=12 sg=4
   rf=8` -> all :77649 all=1 ok=1 -> `w25snd done:` census
   :122171 (all 20 marks =1 + sf=12 sg=4 rf=8). Zero
   `w25snd fail ` occurrences.
4. **Census machinery (merged tip).**
   `vmm_smoke/src/linux_leg.rs`: `w25snd_dec_field` :11320;
   23 counter decls (20 stage + sf/sg/rf) :14406-14430; 20
   unguarded `contains("w25snd <stage> ")` arms at BOTH the
   THR-line drain (:19967-20028) and the tail-flush
   pending-line mirror (:20031-20091); the ` sf=`/` sg=`/
   ` rf=` dec_field parses inside the cnt arm at both
   sites; `w25snd done:` print :29977 strictly after
   `w25st done:` :29841 in source order -- the census tail
   position, matching the log's :122171.
5. **Persona wiring.** `tools/linux-guest/src/
   w25-sendfile-init.c` carries exactly 12 `w25_sendfile(`
   call sites (sfp :286, off :328, sfs :356, prt :387, eag
   :420, esp :448, eiv a/b/c :462/:465/:471, epi :502, ebd
   :516, eft :528), 8 `w25_lseek(`, 2 `w25_socketpair(`,
   1 `w25_pipe2(`, 1 `w25_rt_sigaction(` -- matching the
   ledger `sf=12 sg=4 rf=8` (4 byte-moving goods + 8
   refusals). Emit discipline verified line by line: every
   `w25snd <stage>` mark's `w25_ln_flush` follows its rc/
   verdict computation (e.g. `pw_ok = tries >= 0` precedes
   the mark at :203-206; abort `w25snd fail <stage>` emits
   after the counted mark, fail-token between prefix and
   stage -- alias-impossible). The `w25snz` hush marks are
   uncounted (no census arm matches them); single COM1
   writer, no fork. `w25-sendfile-uart.h` carries the real
   x86_64 nrs (lseek 8 / rt_sigaction 13 / sendfile 40 /
   socketpair 53 / pipe2 293) and errno/octal literals
   (O_CREAT 0100 / O_TRUNC 01000 / O_APPEND 02000 /
   O_CLOEXEC 0x80000; SEEK_SET 0/SEEK_CUR 1; AF_UNIX 1 /
   SOCK_STREAM 1 / SOCK_NONBLOCK 0x800; SIGPIPE 13 /
   SIG_IGN 1; EBADF 9 / EAGAIN 11 / EFAULT 14 / EINVAL 22 /
   ESPIPE 29 / EPIPE 32).
6. **stage_span dual-sha graft -- honest on both trees.**
   Three-way `RUSTFLAGS` rebuild (agent.ld-linked
   `--entry=_start`, `-z max-page-size=4096`,
   relocation-model=static, code-model=small, static,
   `--no-dynamic-linker`; `--features w22-virtio-console`):
   merge-base `3e585d6c6` -> sha
   `088a0fa90488fbcfd1c42e7ec35a5c8d7bd2ebe6d66f58fc2d8b2d0b09e38c91`
   = 172 PT_LOAD (145+16+11) = demand 189 (band
   3888..4077, the statfs-era armed cell); lane tip
   `cbec9e301` -> sha
   `4f546157a5d39a087d69e290116dd8101ffb85a274c8a9827b6333c7a1a6a90e`
   = 173 PT_LOAD (146+16+11) = demand 190 (band
   3888..4078 armed exactly); merged tip `2d3e75557` ->
   sha `94bfbd8f2d82fb8b7b15ed757ac25fa9b26ecb009780b8255beb7996f0e340cb`
   = 175 PT_LOAD (148+16+11) = demand 192 (band
   3888..4080 armed exactly). Both recorded shas
   reproduce byte-exact on their own trees; the lane's
   "the same ELF staged the carrier" claim is true of
   its own tip (the run-root re-hash was recorded
   verbatim), and the integrator's merged-tip
   supersession re-measure is honest -- the
   F-W25FA-REV-1 class does NOT recur (graft recorded
   verbatim, re-measure re-derived, not transplanted).
7. **Host-kernel probe reproduced.** On this box's
   6.8.0-1061-aws the sidecar's full door set was
   re-executed (`/tmp/w25snd-probe/probe.c`, evidence
   `kernel/logs/rev-w25-sendfile/host-probe.txt`):
   file->pipe NULL rc=8192 pos->8192; file->pipe &off
   100->2100 pos=0; file->sock rc=8192; EOF-short pos
   6144 req 8192 -> rc=2048; NONBLOCK pipe at fill
   65536 -> -EAGAIN drn=65536; pipe-in NULL -> -EINVAL
   & &off -> -ESPIPE (offset-gated); sock-in NULL ->
   -EINVAL; *offset=-5 -> -EINVAL; O_APPEND out ->
   -EINVAL; SIG_IGN then closed-peer -> -EPIPE;
   unopened in_fd -> -EBADF; unmapped off ptr ->
   -EFAULT. Every verdict field-identical to the wire.
8. **Persona + pack rebuild.** `gcc -static -nostdlib
   -ffreestanding -fno-stack-protector -fno-pie -no-pie
   -Os -Wall -Wextra` on the committed init.c reproduces
   the recorded init ELF sha256 `4651f09ff04d43f7224fad
   7e9b632d17d57f19c8cc1086e74dc13963bbbaba48` byte-exact
   (`kernel/logs/rev-w25-sendfile/pack-rerun.txt`). The
   cpio repack yields a different sha (`e81ce824..` vs
   recorded `6418383a..`) exactly as the sidecar
   discloses: the mke2fs fs.img carries a random
   hash-seed class ("reproducibly-generated, NOT
   byte-deterministic") -- confirmed nondeterministic by
   rerun (fs sha `220ab356..` vs recorded `e3f87f15..`);
   member table order/modes/geometry (disk.img tag
   VERIDIAN-W25SN-IMG @sector1, MBR 55aa, type 0x83
   @LBA128 len 256 sectors, 128 KiB ext2) all verified
   verbatim.
9. **w18 window in this carrier.** :70918 `w18 new nr=40
   ip=0x401f49 di=0x6 si=0x3 dx=0xdeadb000 r10=0x40`
   is the lane's own eft probe entry (args byte-exact to
   init.c:528 `w25_sendfile(pfd[1], sfd, 0xdeadb000, 64)`:
   di=6 pipe-w, si=3 sfd, dx=badptr, r10=64); :122065/
   :122178 `w18 live nr=40 ... ax=0xffffffffffffffda
   hits=2` is the sampler's end-of-run tally (entry-side
   count =2 at exit boundaries; the persona ledger's one
   call per site is what sf=12 counts). The HYP trace
   shows the -EFAULT path's page fault on 0xdeadb000
   (:70917 qual=0xdeadb000 vector 0xe) -- independent
   witness. Disclosed verbatim in the sidecar.
10. **Impl pin module green at merged tip.** `cargo test
    --lib r_w25_sendfile` = 8 passed / 0 failed on
    `2d3e75557` (test count == sidecar "8" == TRACK-U "x1"
    pin-cell bookkeeping).

## Findings

### F-W25SND-REV-1 (nn): the FIRST claim's absolute gloss "sendfile(40) was never called anywhere in the tree" is falsified by the tree's own committed carrier logs

The lane doc (`W25_SENDFILE.md:17-24`) and TRACK-U row both
assert flatly that sendfile(40) "was never called anywhere in
the tree". The authored-source half is TRUE: zero
`sendfile`/`w25_sendfile(` call sites exist corpus-wide
outside this lane (splice/vfs-links/syncfs/... personas all
clean; grep verified). But the tree's own committed carrier
logs record sendfile(40) SYSCALLS at runtime in three earlier
lanes -- busybox-internal calls inside the pack-swapped
initramfses (the base `target/linux-guest/initramfs.cpio`
packs busybox + /init; these lanes' carriers ran it):

- `kernel/logs/w24-hvc0-input/carrier-release.host-smp1-m768.log`
  :87838 `w18 new nr=40 ip=0x483a03 di=0x1 si=0x4 dx=0x0
  r10=0x1000000` + :132490/:132538 `w18 live nr=40 ...
  ax=0xffffffffffffffda hits=4` + `w18 nr=40 seen=1`;
- `kernel/logs/w25-file-mmap/carrier-release.host-smp1-m768.log`
  :655138 `w18 new nr=40 ip=0x483a03 di=0x1 si=0x3 dx=0x0
  r10=0x1000000`;
- `kernel/logs/w25-fileio-persist/carrier-release.host-smp1-m768.log`
  :616888 same signature (+ the lane's `.marker-hvc0-bound.log`
  :336301).

All three ride ip=0x483a03 (the busybox binary inside the
packed payload -- distinct from this lane's persona stub
0x401f49) with the di=1/si=file/dx=NULL/r10=16MiB bulk-copy
signature: sendfile-to-stdout from an applet, never measured,
never a counted mark, no verdicts. The substantive novelty is
honest -- sendfile(40) was never the MEASURED OBJECT before
this lane, and the dispatch's own w18-window question
resolves: this carrier's `w18 live nr=40 hits=2` is the
lane's own eft probe (item 9), and the PRIOR logs' hits are
busybox-internal, so the "first sendfile e2e coverage" claim
stands -- but only qualified to first-as-measured-object.
The flat "never called anywhere in the tree" is a falsified
literal the committed logs themselves refute. Fix class: name
the busybox-runtime precedent (same class the statfs review
gave its prior-witness clause, and the F-W25FA-REV-2
foreign-sweep correction). Expected-red pin:
`defect_n_w25snd_rev1_first_claim_overstated`.

### F-W25SND-REV-2 (nn): the WIRE DAMAGE disclosure miscounts and omits -- three w25snz hush marks exist, two are garbled, not "one of the two"

The sidecar (`w25-sendfile.cmd.txt:105-109`) records "WIRE
DAMAGE disclosed (record-side): one of the two w25snz hush
marks carries garbled bytes on the wire -- :44495". The wire
actually carries THREE `w25snz`-family hush marks and TWO are
garbled:

- :43301 `[guest] ?veridian-ldd guest:e w25scnz
  phrintko-mut e rc=w1` -- the persona's `w25snz
  printk-mute` mark, heavily shredded (leading `?`,
  `guest:e`, `w25scnz`, `phrintko-mut e`, `rc=w1`) --
  OMITTED from the disclosure entirely and absent from the
  sidecar's own VERBATIM WIRE block (which jumps :43301-
  silent to :44495);
- :44495 `[guest] ve1ridian-ldd guest: w25snz echo-off
  rc=0` -- the disclosed one;
- :45537 `[guest] veridian-ldd guest: w25snz mounts=0` --
  clean.

So "one of the two" is wrong in both counts (two of three).
Harmless to the census: `w25snz`/`w25scnz` is the uncounted
hush prefix, no census arm matches it, and the persona emits
the marks unconditionally (printk-mute has no rc gate --
`rc=w1` is just shredded bytes of `rc=0`; the record's
verdict use of the mark class is unaffected). But the
disclosure under-counts the damage and drops a garbled line
from the record -- exactly the "named not normalized"
standard it invokes requires naming BOTH. Expected-red pin:
`defect_n_w25snd_rev2_wire_damage_underdisclosed`.

### F-W25SND-REV-3 (nn): the foreign-census zero sweep names w25fs + w25vl, whose done lines carry a non-zero `img=1`

The sidecar's FOREIGN STAGED FEEDS block (:114-124) says
"the sibling lanes' mark-driven censuses print all-zero on
this run (the `[vmm_smoke] w25** done:` lines zeroed: w25nl,
w25pv, w25kc, w25ma, w25cp, w25xa, w25uf, w25it, w25sr,
w25mr, w25mad, w25pp, w25fa, w25fsd, w25fs, w25fu, w25vl,
w25st)". Sixteen of the eighteen named lines are indeed
all-zero; but `w25fs done:` :122167 and `w25vl done:`
:122169 each carry `img=1` (plus `gen=0`): both censuses
observe THIS lane's own staged `disk.img` (the
VERIDIAN-W25SN-IMG member the virtio-blk machinery reports
as image-present) -- mark counters zero, the img flag set.
The literal "done:` lines zeroed" is falsified for the named
set (the same class the fadvise review charged its
predecessor for w25rtc/w25mf). The honest scope is "the
mark-driven counters all zero; `img=1`/`gen` ride this
lane's own staged disk image". Not shadowing a census miss:
the img field is a presence flag, not a counted mark, and
w25fs's own log field names it identically. Expected-red
pin: `defect_n_w25snd_rev3_foreign_zero_overclaim`.

### F-W25SND-REV-4 (nn, CLOSED integrator-side): the sendfile union splice cut corr-w25-statfs's .gitignore negations; healed verbatim at 7fcb5faa6

The union resolution at merge `d051faa9a` dropped the
committed `!kernel/logs/corr-w25-statfs/**/*.log` +
`*.txt` negation block (five lines + comment) from
.gitignore -- lane-loss damage authored merge-side, not by
the lane's own diff (the lane window's .gitignore delta is
its own +5-line block at EOF). Integrator heal `7fcb5faa6`
restored the block verbatim; at the merged tip both
negation sets are present (:1836-1840 corr-w25-statfs,
:1846-1850 w25-sendfile). Verified closed at this review's
base: no lane edit owed; recorded so the cascade class is
on the ledger (the F-W25VL-REV-6 integrator-healed
precedent). Green pin:
`integrator_heal_gitignore_restored` (asserts both blocks
present verbatim at tip).

## Suite records

Paired-suite base = the merge's first parent `58a78787d`
(integration-side tip the lane unioned onto). Base leg
11741 passed / 920 failed / 19 ignored; head leg 11742
passed / 944 failed / 19 ignored; comm +29/-5. Evidence
dir `kernel/logs/rev-w25-sendfile/`: `base-suite.log` +
`head-suite.log` full `--lib` runs, `base-failed.txt` /
`head-failed.txt` extracted FAILED lists,
`suite-failed-diff.txt` (head-only 29) /
`suite-healed-diff.txt` (5, all merge-side heals' own
pins), `suite-comm.txt` comm of the two lists with the
ambient-class decomposition, plus
`elf-remeasure.txt` (three-way sha/PT_LOAD evidence),
`host-probe.txt` (this box's 14-door verdicts),
`pack-rerun.txt` (persona sha + cpio/member/fssize
verification), `wire-slices.txt` (mark line-by-line +
hush marks + w18 window), `call-sites.txt` (persona
ledger recount), `foreign-census.txt` (all 72
`w25* done:` lines + zero/nonzero/img=1
classification), `scope.diffstat` (lane window 13 +
merge-side window 48 + healed-tip window 50 +
forbidden-surface zero).

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=
  <wt> CARGO_TARGET_DIR=<isolated> cargo test
  --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml
  --lib` -- paired base/head; this lane's own green pins
  pass, the three defect pins are expected-red at head
  (verbatim tails in the sidecar).
- `bash tools/check-abi-freeze.sh` -- clean (review touches
  zero frozen surfaces).
- `rustfmt --edition 2021` on the pin file; US-ASCII on all
  authored files.

## Corrective addendum (corr-w25-sendfile)

Lane `corr/w25-sendfile` (branched off
`origin/wave1/integration` tip `f424d6b93` -- the tip
carrying this review's own merge `b15d28746` plus the
integrator heal, so no fuse was needed) closes the three
open findings; F-W25SND-REV-4 was already CLOSED
integrator-side at the review merge (verified green at
base, zero lane edits owed). Every open finding was
record-surface prose drift -- nothing in the measured
contract was falsified. The frozen
`defect_n_w25snd_rev*` pins assert the healed states and
all three hold at this lane's head. Closures keyed to
the FIXED clauses verbatim.

| id | status | closure |
|----|--------|---------|
| F-W25SND-REV-1 | CLOSED | `docs/tracku/W25_SENDFILE.md` and the `| w25-sendfile |` TRACK-U row now qualify the first claim to first-as-measured-object and name the busybox-runtime precedent -- zero authored call sites and zero measured coverage corpus-wide before this lane, but NOT zero runtime calls: the three prior committed carriers record busybox-internal nr=40 inside the pack-swapped initramfses (`w24-hvc0-input` :87838 + live `hits=4`, `w25-file-mmap` :655138, `w25-fileio-persist` :616888, all `ip=0x483a03`) |
| F-W25SND-REV-2 | CLOSED | `kernel/logs/solo-integration/w25-sendfile.cmd.txt`'s WIRE DAMAGE block now names all three w25snz hush marks and both garbles verbatim -- :43301 `?veridian-ldd guest:e w25scnz phrintko-mut e rc=w1` (the printk-mute mark, heavily shredded) and :44495 `ve1ridian-ldd ... echo-off rc=0`, with :45537 `w25snz mounts=0` clean -- and the VERBATIM WIRE block carries :43301 |
| F-W25SND-REV-3 | CLOSED | the sidecar's FOREIGN STAGED FEEDS sweep now scopes to mark counters -- the eighteen `w25** done:` lines' counted-mark fields all read zero -- and names the `img=1` nuance: `w25fs done:` + `w25vl done:` observe this lane's own staged VERIDIAN-W25SN-IMG disk.img as image-present (a presence flag, not a counted mark) |
| F-W25SND-REV-4 | CLOSED | integrator-side: `.gitignore` carries both negation blocks verbatim at tip (`!kernel/logs/corr-w25-statfs/**` + `!kernel/logs/w25-sendfile/**`); `integrator_heal_gitignore_restored` green at base -- zero lane edits owed |

Defect pins:
`defect_n_w25snd_rev1_first_claim_overstated`,
`defect_n_w25snd_rev2_wire_damage_underdisclosed`,
`defect_n_w25snd_rev3_foreign_zero_overclaim` in
`kernel/tests/r01a-host/src/r_rev_w25_sendfile.rs` --
all three flip green lane-side (paired base-vs-head
suite comm, verbatim under
`kernel/logs/corr-w25-sendfile/`); the fourth finding's
green pin `integrator_heal_gitignore_restored` was
green at base and stays green.
