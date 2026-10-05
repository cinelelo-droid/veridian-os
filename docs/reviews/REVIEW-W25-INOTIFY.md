# REVIEW: w25-inotify (hostile independent review)

Lane reviewed: `feat/w25-inotify`, merged onto
`wave1/integration` at merge `4c43367c9` (parents `5ec8ba0fb`
main-side + `f9ae6c133` lane-side over recorded base
`436673d2b`; the lane tip is `cac50b713` + `f9ae6c133`).
Integrator heals folded INTO the merge: stage_span
`limit: 4034 -> 4036` (FEATURED union re-measure 131 PT_LOAD
pages, demand 148), loader arm `5_260 held`, and the eleven
pin-file literal re-aims the merge message enumerates. This
review lane cut AT the merge tip: `4c43367c9` is also the live
`origin/wave1/integration` head, so every anchor below is
verified against the tree a PR merges into today.

Carrier:
`kernel/logs/w25-inotify/carrier-release.host-smp1-m768.log`
(sha256 `d2844843578377c5ebf07c50592c1920eb143430ab5aad6647b9c0dcac0e4325`,
114,271 lines -- recomputed on this tree, byte-identical to the
sidecar's `iter1_log_sha256` claim and to the carrier's own
embedded `.cmd.txt` record), invocation
`kernel/logs/solo-integration/w25-inotify.cmd.txt`.

Method: every claim re-derived from the committed carrier bytes
and the merged source, never from the lane's own report or
pins. Each of the 15 `w25in` wire marks + the two `w25iz` hush
marks was re-extracted at its own line number and traced to its
emitter literal in the committed `w25-inotify-init.c`. The
persona's syscall numbers and ABI constants were re-checked
against the x86_64 syscall table (`/usr/include/asm/
unistd_64.h`) rather than trusted. The drain was read line by
line for what it actually verifies versus what the records say
it verifies. The 15 census arms were audited at both uart scan
sites with their `<stage> fail` exclusions. The init binary
was rebuilt byte-for-byte from the committed sources (sha256
matched `cdd6642591...`); the fs image was repacked twice on
one box to re-derive the "byte-deterministic" claim. The merge
window `5ec8ba0fb..4c43367c9` was enumerated file-by-file for
production bytes.

## Verdict: REVISE -- 0 critical / 0 major / 1 minor / 3 notes

The substantive claim is TRUE and pinned: the first inotify
end-to-end ran inside the real guest -- an
`inotify_init1(NONBLOCK|CLOEXEC)` instance (nr 294, correct),
`inotify_add_watch` binding wd 1 to the real dentry `/tmp/w25in`
on the RW-mounted ext2 image, and the packed `inotify_event`
queue draining verbatim -- IN_CREATE on the O_CREAT child,
IN_MODIFY on write, IN_ATTRIB on chmod, the rename's
IN_MOVED_FROM -> IN_MOVED_TO pair under ONE nonzero cookie,
IN_DELETE on unlink, bare -EAGAIN on the drained queue,
IN_IGNORED queued by `inotify_rm_watch`, and post-removal
suppression. The census machinery honestly recounts the raw
marks at both uart scan sites. One minor defect (a
"byte-deterministic disk.img" claim the pack script cannot
deliver) and three record imprecisions are filed as `defect_*`
pins asserting the FIXED state (expected-red until a corr
lane).

## Claim-by-claim re-derivation

### Claim 1: the wire marks are verbatim and emitter-consistent

All fifteen persona marks re-extracted from the committed
carrier, each at its own line, in wire order:

```
46906  init pid=1 ppid=0
47969  pw tries=0
49651  mnt rc=0 dev=vda1 fstype=ext4
50643  mkd rc=0
51663  ino fd=3
53084  adw wd=1 mask=000083c6
54831  cre n=1 ev=00000100 nm=w25ina ok=1
56610  mod n=1 ev=00000002 nm=w25ina ok=1
58388  att n=1 ev=00000004 nm=w25ina ok=1
60634  mov n=2 f=00000040 t=00000080 ck=00000001 eq=1 ok=1
62381  del n=1 ev=00000200 nm=w25inb ok=1
63618  ega rc=-11 ok=1
65221  rmw rc=0 n=1 ev=00008000 ok=1
66426  sup rc=-11 ok=1
69668  all pw=1 mnt=1 mkd=1 ino=1 adw=1 cre=1 mod=1 att=1
       mov=1 del=1 ega=1 rmw=1 sup=1 ok=1
```

Every line carries the `[guest] veridian-ldd guest:` persona
prefix; every mark emits exactly once; zero `w25in <stage>
fail` marks in 114,271 lines. Hush marks ride the uncounted
`w25iz` prefix (`w25iz echo-off rc=0` :44637 --
`ver1idian-ldd`, the torn hush byte the sidecar itself
discloses -- and `w25iz mounts=0` :45626). The leg census
`w25in done: ini=1 ... all=1` prints at :114264, strictly
after w25-fifo-pipe's `w25fp done: ini=` census :114263 and
before the teardown line :114271.

### Claim 2: the inotify door is the real syscall table

`w25-inotify-uart.h` binds `inotify_init1` 294 /
`inotify_add_watch` 254 / `inotify_rm_watch` 255 -- all three
verified against the x86_64 syscall table (this lane does NOT
repeat the epoll lane's nr-confusion defect: `epoll_create1`
is 291; 294 is inotify_init1). The file-op nrs are also
correct: rename 82, mkdir 83, unlink 87, chmod 90. Constants:
`IN_NONBLOCK` 0x800, `IN_CLOEXEC` 0x80000, `O_CREAT` 0100
octal, `EAGAIN` 11, watch mask `0x000083c6` (MODIFY|ATTRIB|
MOVED_FROM|MOVED_TO|CREATE|DELETE|IGNORED), and the packed
record `{s32 wd; u32 mask; u32 cookie; u32 len; char name[]}`
matches the kernel's `struct inotify_event`; the drain strides
`off += 16 + ev->len` correctly.

`inotify_init1` dispatch correctness: the persona calls
`w25_inotify_init1(W25_IN_NONBLOCK | W25_IN_CLOEXEC)` ->
`w25_sc1(294, flags)` -- the named syscall (with flags) is the
call that ran. NONBLOCK is functionally proven on the wire
(`ega`/`sup` bare reads return -11 instead of hanging);
CLOEXEC is unverifiable on this persona (pid 1 never execs)
and is noted rather than scored.

### Claim 3: the event semantics are real fsnotify posts

Each stage's op -> drain -> ok bit is code-verbatim:

- `cre`: `open(w25ina, O_WRONLY|O_CREAT)` -> n=1, ev=0x100,
  nm bound `w25ina` via `in_nm_eq` inside `cre_ok`.
- `mod`: `open(O_WRONLY) + write "x"` -> n=1, ev=0x2; `nm=`
  printed but NOT bound in `mod_ok` (see F-4).
- `att`: `chmod 0600` -> n=1, ev=0x4; `nm=` printed, not bound
  (F-4).
- `mov`: `rename w25ina->w25inb` -> n=2, f=0x40, t=0x80,
  `eq = n==2 && ck1!=0 && ck1==ck2`, both names bound in
  `mov_ok` -- the cookie pairing is genuinely proven.
- `del`: `unlink w25inb` -> n=1, ev=0x200, nm bound `w25inb`.
- `ega`: bare read on the drained NONBLOCK queue -> -11.
- `rmw`: `inotify_rm_watch(ifd, wd)` -> rc=0 AND a queued
  IN_IGNORED (0x8000) event.
- `sup`: `open(w25inc, O_CREAT)` after the watch is gone ->
  the next read still -EAGAIN: real suppression.

### Claim 4: census fields map to evidence

15 counters `w25in_{ini,pw,mnt,mkd,ino,adw,cre,mod,att,mov,
del,ega,rmw,sup,all}` declared at linux_leg.rs :12270-12284;
the THR-arm scans :15162-15217 and the tail-flush mirror
:19250-19305 each carry all 15 stage needles plus six
`!contains("<stage> fail")` exclusions (init/pw/mnt/mkd/ino/
adw -- see F-3: the init guard is dead; the persona has five
fail marks). `w25in done:` has exactly one print site (:20553)
and lands strictly after `w25fp done: ini=`. The `w25in` /
`w25iz` prefixes collide with no sibling persona.

### Claim 5: the persona reproduces; the fs image does not

Rebuilt `tools/linux-guest/src/w25-inotify-init.c` with the
pack's own gcc flags (`-static -nostdlib -ffreestanding
-fno-stack-protector -fno-pie -no-pie -Os -Wall -Wextra`):
sha256 `cdd66425915ad37d5b63d4e30faebb75f1316e7b1305e409c9eb
356440357b4e` -- byte-identical to the sidecar record; the six
`-Wunused-function` warnings in shared `w25-proc-uart.h` are
attributed correctly. The fs image repack is the finding
(F-1): it does NOT reproduce.

### Claim 6: zero production bytes in the merge

`git diff --name-only 4c43367c9^1 4c43367c9 --
kernel/src shared init vmm_smoke tools` returns exactly the
declared five files: `init/src/loader.rs` (the sanctioned
heal), `pack-w25-inotify-initramfs.sh`, `w25-inotify-init.c`,
`w25-inotify-uart.h`, `vmm_smoke/src/linux_leg.rs`. Zero
kernel/src, shared, or libveridian bytes anywhere in the
merge; this rev lane authored zero production bytes.

### Claim 7: stage_span + bookkeeping at the merge tip

`init/src/loader.rs` reads `limit: 4036` with the provenance
chain ending "Re-aim (w25-inotify union, FEATURED re-measure):
131 PT_LOAD pages (106+14+11) + 16 stack + DDENV = demand 148,
band 3888..4036 inside fence headroom 4036..4096"; lib.rs arm
`"init/src/loader.rs" => 5_260`. The impl pin's 8 tests, the
MODS/ROWS sorted inserts, the END decl, and the `.gitignore`
negations all sit as recorded. `bash tools/check-abi-freeze.sh`
at the merge tip exits PASS (73 transitions amendment-covered;
one inner FAIL line about an unresolved evidence cite in
`decision A-IPC5-1-ABSOLUTE-DEADLINE.md` is itself covered by
the transition -- recorded quirk, final PASS).

## Findings

### F-W25IN-REV-1 (m) -- "byte-deterministic disk.img" is disproven

Four surfaces claim the pack authors a byte-deterministic
disk.img: the pack script's own header comment (:47), the lane
doc (:31), the impl sidecar (:122), and the TRACK-U impl row.
The stated mechanism is `E2FSPROGS_FAKE_TIME=0` + fixed UUID.

Re-derivation disproves it. `E2FSPROGS_FAKE_TIME=0` is the
FALSY assignment: mke2fs treats 0 as unset and lands
wall-clock inode timestamps (verified experimentally: `=0`
yields wall-clock mtimes, `=1` yields epoch 1, `=1700000000`
yields that epoch). Independently, mke2fs always fills
`s_hash_seed` (16 bytes at superblock offset 0xEC, fs offset
~1260) with fresh randomness unless `-E hash_seed=` pins it.
Two same-box repacks of the committed script differ in exactly
30 bytes (16 seed + ~14 timestamp bytes across the inode
table): `af649697...` vs `c4909a69...`.

Consequence: the sidecar's recorded initramfs sha256
`302eeb378a...` is a one-draw value -- a corr or future lane
re-running the pack will NOT reproduce it. The init binary
hash DOES reproduce (claim 5). Severity (m): the lane's
evidence chain is still intact (the carrier's own `.cmd.txt`
pins the actual log sha), but the "byte-deterministic" record
describes a property the artifact does not have, and the same
claim rides four sibling pack scripts (fifo/fileio/flock/
fmmap) -- flagged as a shared class, out of scope here.

FIXED: either the pack's mke2fs invocation produces
byte-identical disk.img twice in a row (pinned faketime epoch
AND pinned/zeroized seed), or every carrying surface drops the
determinism claim and scopes the recorded hash to this build.
Pin: `defect_m_w25in_rev1_diskimg_nondeterministic` (runs the
pack's own mke2fs line twice and compares bytes).

### F-W25IN-REV-2 (n) -- sidecar invocation names `--timeout 3600`; the run record says `timeout_s=300`

The impl sidecar's REVIEW-invocation block (:141) records
`--timeout 3600`. The carrier's own committed `.cmd.txt`
records `timeout_s=300` -- the runner's default
(`tools/run-w3-linux-guest-r2.sh` :455 records
`timeout_s=$timeout_s`, default 300 at :46). The sibling
lanes' carriers record 3600 matching their sidecars, so this
lane's run either dropped the flag or the sidecar was
transplanted. The recorded invocation is not the run that
produced the committed log.

FIXED: the sidecar's invocation block names the recorded flag
(300) or drops the literal. Pin:
`defect_n_w25in_rev2_timeout_records_300`.

### F-W25IN-REV-3 (n) -- six exclusion sites, five real fail marks; the records disagree three ways

The lane doc says "the five abort-capable stages carry
`<stage> fail` exclusions" (:75-76). The impl sidecar (:154)
and TRACK-U impl row name all six arms "abort-capable ...
incl. init". The code carries SIX `!contains("<stage> fail")`
guards at both uart scan sites (init/pw/mnt/mkd/ino/adw), but
the persona emits only FIVE fail marks (`w25in
{pw,mnt,mkd,ino,adw} fail` at init.c :249/:264/:277/:288/
:301) -- there is no `w25in init fail` mark; the init stage's
mark prints unconditionally before the first fallible op, so
the `init fail` guard is dead code defending a nonexistent
line. Doc under-counts the exclusions (5 named vs 6 carried);
sidecar/TRACK-U over-claim abort-capability (init is not
abort-capable). Harmless but mutually contradictory records.

FIXED: the records state the real set -- six exclusion sites
guarding the five real fail marks. Pin:
`defect_n_w25in_rev3_six_exclusions_five_marks`.

### F-W25IN-REV-4 (n) -- "every event ... drained and verified" overstates the drain

The doc claims (:6) "every event the fs layer posts is drained
and verified" and (:21) enumerates the record `{wd, mask,
cookie, len, name}`. Reading the drain:

- `ev->wd` is never read anywhere in init.c -- `in_drain`
  captures mask/cookie/len-bounded name only; no ok bit binds
  an event's wd to the `adw wd=1` descriptor. A wrong-wd event
  would pass every check silently.
- `ev->len` is never captured as a field; it only bounds the
  15-byte name copy in `in_nmcpy` (:138-150).
- `cookie` is captured for the first two records (`a->ck1`,
  `a->ck2`) but printed and gated only on the `mov` pair; on
  cre/mod/att/del/rmw a nonzero cookie goes unnoticed.
- `mod` and `att` print `nm=` verbatim but leave the name out
  of `mod_ok`/`att_ok` (`nwr == 1 && n == 1 && ev1 ==
  IN_MODIFY`; `crc == 0 && n == 1 && ev1 == IN_ATTRIB`) -- a
  wrong-name event keeps ok=1. cre/mov/del DO bind names via
  `in_nm_eq`.

The `in_acc` struct comment is honest ("the first two events'
(mask, cookie, name) verbatim"); the doc and the `all`
field-derivation claim ("every `all` field derives from a
recorded event: ... the drained event masks/names/cookies")
are the overbroad surfaces.

FIXED: the persona binds `ev->wd` into each drain's ok,
bounds cookie == 0 off the rename pair, and gates mod/att
names like the siblings; or the doc scopes "verified" to the
gated fields. Pin: `defect_n_w25in_rev4_record_fields_ungated`.

## Checked and waived

- `inotify_init1` = 294 verified against the x86_64 table --
  the named call is the call that ran (no epoll-lane nr
  confusion). All seven door nrs + IN_*/O_* constants correct.
- MOVED cookie pairing is genuinely proven (n=2, ck nonzero,
  ck1==ck2, both names bound) -- real semantics, not a staged
  print.
- rm_watch suppression is genuinely proven (rc=0, IN_IGNORED
  queued, post-removal create yields nothing -> -EAGAIN).
- IN_NONBLOCK is functionally proven (bare reads return -11,
  no hang). IN_CLOEXEC and IN_ISDIR are unverifiable on this
  persona (pid 1 never execs; no dir children created) --
  noted, not scored.
- IN_IGNORED inside WATCH_MASK is redundant-but-harmless; the
  header comment itself notes "queued by rm_watch whatever the
  mask".
- The `adw mask=000083c6` wire field echoes the requested
  W25_IN_WATCH_MASK constant, not the kernel-stored mask --
  harmless; the kernel strips request-mask bits itself.
- Torn hush mark `ver1idian-ldd` (:44637) + the missing
  printk-mute mark: disclosed in the impl sidecar; honest.
- Foreign staged feeds (w24 mount feed :9799, w25fp feed
  :107699, stq=250): disclosed and verified; inert -- the
  persona never reads the console.
- `vec=0xe` records all pre-date the persona (last :42146;
  persona starts :46906); the three "BUG" hits are
  `[TIMER DEBUG]` substrings; zero w25in fail marks.
- `in_drain`'s 15-byte name bound is safe for this persona's
  names (max 7 bytes); the `i < len` bound keeps the copy
  inside the record.
- `eb[64]` bare-read buffer: an inotify read smaller than the
  next record returns EINVAL, not truncation, so the -EAGAIN
  readouts cannot be a truncation artifact.
- Suppression scope: only the single-directory path is proven
  (IN_IGNORED is per-watch on this instance; cross-dir
  isolation is outside this persona's reach).
- stage_span heal chain: loader `4036` / `131 PT_LOAD` /
  `demand 148` / arm `5_260` all verified at the merge tip;
  the doc's `4033 -> 4034` numbers are lane-tip-scoped and the
  doc says so.
- abi-freeze at the merge tip: PASS overall (one inner
  marker-resolution FAIL line resolved under amendment
  coverage -- recorded quirk).
- init binary rebuild: byte-identical to the sidecar hash
  (`cdd6642591...`); the six shared-header unused-function
  warnings attributed correctly.
- `w25fp done:` appearing twice in the census block is two
  different census families (`img=` leg + `ini=` persona);
  `w25in done:` itself is unique.
- `smp.w25inj_probe` is w25-vcpu-inject's teardown probe; the
  name proximity to `w25in` is a coincidence, unrelated.
- The merge's first-parent heals (eleven pin re-aims + loader
  + arm) verified consistent with the merge message.

## Defect pins

`kernel/tests/r01a-host/src/r_rev_w25_inotify.rs` -- 14 tests:
10 green re-derivation pins (carrier identity + teardown,
mark chain verbatim + wire order, event semantics, MOVED
cookie pairing, rm_watch suppression, persona door +
record layout, census machinery, impl record surfaces, impl
scope zero-production, rev bookkeeping) + 4 `defect_*` pins
asserting the FIXED states above (expected-red until a corr
lane heals the impl surfaces).

## Corrective addendum (corr-w25-inotify)

Corrective lane `corr-w25-inotify` (PR `corr-w25-inotify:
x4`, base `wave1/integration`; branched off the review head
`51be454b1` fused to tip `570195f5d` -- this merge) closes
all four findings; the review doc's findings are untouched
-- this addendum is append-only.

| id | status | closure |
| --- | --- | --- |
| F-W25IN-REV-1 (m) | CLOSED | `tools/linux-guest/pack-w25-inotify-initramfs.sh`'s mke2fs logical line pins `E2FSPROGS_FAKE_TIME=1` and chains a `dd` zeroize of the superblock's 16-byte hash seed field (sb+0xEC, offset 1260) inside the same invocation -- the extracted line run twice produces byte-identical images (fs.img sha256 `90d5a79e...7abc20de`, initramfs `a4ca2034...7e630eb1`, init ELF unchanged `cdd66425...357b4e`); the lane doc, impl sidecar, and TRACK-U impl row name the corrected mechanism under the unchanged byte-deterministic claim. |
| F-W25IN-REV-2 (n) | CLOSED | `kernel/logs/solo-integration/w25-inotify.cmd.txt`'s invocation block names the recorded flag `--timeout 300` (the carrier .cmd.txt's `timeout_s=300`), not the sibling-default 3600. |
| F-W25IN-REV-3 (n) | CLOSED | The lane doc, impl sidecar, and TRACK-U impl row now state the real set -- six `<stage> fail` exclusion sites (init/pw/mnt/mkd/ino/adw at both scan arms) guarding the five real fail marks; no `w25in init fail` mark exists and the init guard is dead code. |
| F-W25IN-REV-4 (n) | CLOSED | Doc-scope path -- the persona is byte-untouched (the committed carrier stays the reviewed run's evidence) and every claiming surface scopes the derivation to the gated fields: the mask gates every stage, names gate cre/mov/del, the cookie gates the mov pair, wd/len ride the wire unbound. |

Defect pins: the four `defect_*` assertions in
`kernel/tests/r01a-host/src/r_rev_w25_inotify.rs` stand
unedited; the corr pin file
`kernel/tests/r01a-host/src/r_corr_w25_inotify.rs`
re-derives every closure (per-finding behavioral asserts,
defect-pin verbatim audit, lane-scope delta, corr
bookkeeping) -- 7 tests, all green; the paired
base-vs-head FAILED-set diff is exactly the four defect
flips (logs + sorted lists in
`kernel/logs/corr-w25-inotify/`; invocation + attribution
in `kernel/logs/solo-integration/corr-w25-inotify.cmd.txt`).
No carrier re-emit owed -- the persona is byte-untouched
and the committed `kernel/logs/w25-inotify/
carrier-release.host-smp1-m768.log` stays the runtime
evidence.
