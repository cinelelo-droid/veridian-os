# REVIEW -- w25-getrandom (rev-w25-getrandom)

Hostile independent review of the merged `feat/w25-getrandom` lane:
merge `3980afc3a` ("Merge remote-tracking branch
'origin/wave1/integration' into feat/w25-getrandom"), parents
`f845926f4` (the lane tip; lane branched off
`origin/wave1/integration` `fb7086b80`) and `d17523acd` (the
integration side: rev-w25-landlock merge carrying the w25-openat2
union). Reviewed tree: `review/w25-getrandom` cut at tip
`4a3e3123e` (the rev-w25-openat2 merge on top). Every claim below
was re-derived from committed bytes and the carrier log -- none of
the lane's recorded numbers were trusted.

**VERDICT: REVISE -- 0C/0M/1m/1nn.**

## Re-derived TRUE (the lane's substantive claims all hold)

- **Carrier identity + clean run.** `kernel/logs/w25-getrandom/
  carrier-release.host-smp1-m768.log` is 114,545 lines, sha256
  `20f8ac946373f9a2313ffd891f69db7ad325f27e0250bc4e57a288c2fcb7d1b6`
  (byte-identical to TRACK-U + `.cmd.txt` `iter1_log_sha256`), tail
  `:114545` = `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT`,
  `iter1_terminal_marker=observed`, `marker_misses=0`,
  `exit_status=0`, `timeout_s=3600`, `smp=1`/`memory_mib=768`, and
  the verbatim qemu command line (`-accel kvm -cpu host -m 768M
  -smp 1`). Zero real panic/BUG/Oops lines (the three `grep -c`
  hits are "[TIMER DEBUG]" substring false-positives at
  :206/:208/:210; zero `vec=0xd` records).
- **All thirteen census marks byte-exact at recorded offsets, in
  wire order, singleton.** `w25gr ini pid=1 ppid=0 clk=0` :46792 ->
  `ins rc=16 nz=1 hd=a956d6aca022db18 ok=1` :48711 ->
  `nbk rc=16 nz=1 hd=f4f6d284a8022db8 ok=1` :50631 ->
  `blk rc=16 nz=1 hd=1970deabea5cac96 dt=0 ok=1` :52660 ->
  `gnr a=16 b=16 diff=1 nz=1 hd1=1c9a83bd34885245
  hd2=e68a28e6609ffc04 ok=1` :55523 ->
  `bnd z=0 ef=-14 ei=-22 ok=1` :57082 ->
  `urd rc=16 nz=1 hd=8da4381dfe81c0bc ok=1` :59002 ->
  `rnd rc=16 nz=1 hd=17b59b37c6ff3179 dt=0 ok=1` :61062 ->
  `dev diff=1 ok=1` :62267 ->
  `grn rc=16 nz=1 hd=8d723d73022c529f dt=0 ok=1` :64328 ->
  `big req=512 rc=512 ok=1` :65771 ->
  `src gb=640 ok=1` :66976 ->
  `all ins=1 nbk=1 blk=1 gnr=1 bnd=1 urd=1 rnd=1 dev=1 grn=1
  big=1 src=1 ok=1` :69914 -> census
  `w25gr done: ini=1 ins=1 nbk=1 blk=1 gnr=1 bnd=1 urd=1 rnd=1
  dev=1 grn=1 big=1 src=1 all=1 rqf=2 rqb=128 rqq=2` :114537.
  Every `w25gr <stage> ` needle is a singleton; zero `w25gr fail`
  marks exist anywhere (the persona has no fail-mark emitter at
  all -- each mark carries its verbatim rc and a per-stage ok).
- **Field-exact decodes.** `nbk rc=16` -- NOT -EAGAIN: the pool
  was seeded when the syscall leg ran (the pin allows `16|-11`;
  the wire shows 16). `blk rc=16 dt=0`, `rnd rc=16 dt=0`,
  `grn rc=16 dt=0`: the first blocking call and both device-source
  legs answered inside one racing-guest-ms -- the pool was already
  seeded (a `-EAGAIN` under flags=0 would be a real model defect;
  none occurred). `gnr a=16 b=16 diff=1`: hd1 != hd2, both
  nonzero -- the byte-compare pair really differs (equality or
  all-zero would be fabrication). `bnd z=0 ef=-14 ei=-22`: len-0
  returns 0, `(void *)1` answers -EFAULT, flags `0xffffffff`
  answers -EINVAL -- the kernel's real refusal semantics verbatim.
  `big req=512 rc=512`: the >256-byte urandom-path request filled
  whole (the real kernel bound, recorded). `dev diff=1`: the
  /dev/urandom and /dev/random reads differ byte-wise. `src
  gb=640` = 16*8 + 512 = the sum of the positive rcs (ins+nbk+blk
  +gna+gnb+urd+rnd+grn+big) -- the guest-side consumption figure
  the census cross-check binds.
- **Entropy cross-check binds.** None of the eight guest hd=
  16-hex fingerprints equals either device-side fp=
  (`cf2e19c3d0f8df08` :39657 / `c78ba3cd9abd352b` :39690, the two
  `w13 rng head=0 descs=1 bytes=64` fills -- 64*2 = 128 bytes).
  The census tail `rqf=2 rqb=128 rqq=2` binds the w13 census
  `rng_fills=2 rng_bytes=128 rng_needs_reset=0 rng_notify=1 req=2`
  at :114465: the device datapath served 128 bytes across 2 fills
  / 2 requests before the persona's first mark (:39657/:39690 <
  :46792) -- the guest's bytes COULD have come through the rng
  virtqueue and are provably NOT copies of the raw device bytes
  (the kernel remixes).
- **Census machinery intact at the merged tip.** Thirteen
  `let mut w25gr_* = 0u64;` decls (:13282-13294), thirteen
  `contains("w25gr <s> ") {` trailing-space unguarded arms at BOTH
  the THR-line site (:17434-17471) and the tail-flush mirror
  (:22713-22750), the `w25gr done:` print carrying all thirteen
  labels + the rqf/rqb/rqq ledger tail bound to
  `w13_entropy.fills`/`.bytes`/`w19_rng_req` (:24918-24951),
  strictly after `w25cl done:` (:24818; on the wire :114536 <
  :114537 -- the clone3 counters read all-zero, the clone3 persona
  not being this carrier's init -- correct for the single-boot
  run).
- **uapi + kernel rc semantics correct.** `W25_SYS_getrandom 318`
  (x86_64 `__NR_getrandom`), `W25_SYS_clock_gettime 228`,
  `W25_CLOCK_MONOTONIC 1`, `GRND_NONBLOCK 0x0001` /
  `GRND_RANDOM 0x0002` / `GRND_INSECURE 0x0004`
  (uapi/linux/random.h), errno table EFAULT 14 / EAGAIN 11 /
  EINVAL 22. The pack script's newc cpio carries `dev/random` rdev
  1:8 + `dev/urandom` rdev 1:9 (+ console 5:1, null 1:3, ttyS0
  4:64) -- the doors exist even if the hush's devtmpfs mount were
  refused.
- **Persona emits-after-checks, byte-exact reproducible.** Every
  `w25gr <stage>` emit follows its own rc capture and ok
  computation; `all`'s ok field is the real &&-conjunction of the
  eleven stage oks; `src_ok = gb > 0`. Rebuilt this session:
  `init` ELF 11,000 bytes sha256
  `37df45629a93c26aa6884187a12530345db8e82496cad32be3d6b540ca6178dc`,
  `initramfs.cpio` 12,288 bytes sha256
  `c59fc361f1f50914c4d02fdd8ab00980c9717ce6ad290a61f311142ab9d10fe2`
  -- both byte-exact vs the sidecar's recorded shas (the shared
  header's pre-existing unused-helper warnings reproduced
  verbatim, as disclosed).
- **Merge scope clean.** `git diff --name-only 3980afc3a^2
  3980afc3a` (lane-side) touches only the lane's own files plus
  the union surfaces (lib.rs admits, loader.rs prov line,
  linux_leg.rs census arms, TRACK-U, .gitignore); `^1..merge`
  (union-side) likewise -- zero kernel/src/shared/libveridian/pm
  bytes, init touched only at `init/src/loader.rs`.
- **stage_span prov chain verified byte-exact on this tree.** The
  armed `base: 3888, limit: 4055` is the honest union
  supersession. This review rebuilt BOTH recorded members:
  lane tip `f845926f4` -> sha256 `5e714f64...` byte-exact, 149
  PT_LOAD (123+15+11) + 16 stack + DDENV = demand 166; this
  merged tip -> sha256 `763ea17a6ad86338593a8fe3ec24ab35c39a54652c
  6d10ef65f5dd5ea8041da0` byte-exact, 150 PT_LOAD (124+15+11) =
  demand 167 -- 3888+167 = 4055 = the armed limit, inside the
  fence headroom ..4096. The limit's arrival here HEALS the prior
  review's critical: `r_rev_w25_openat2::tests::
  defect_C_w25o2_rev1_stage_span_band` is green on this tree
  (its FIXED state -- `limit >= 4055` + prov chain naming the
  real union numbers -- is exactly what this merge landed).
- **Novelty claim true.** No `getrandom`/`SYS_getrandom`/`w25gr`
  mark exists in any other persona source, any other committed
  carrier log, or any other TRACK-U row -- the only tree hits are
  this lane's own files and the w13-virtio-rng rev pin's
  forbidden-literal list (which stays clean: zero
  `urandom`/`/dev/random`/`rand::`/`thread_rng`/`getentropy`
  hits in `linux_leg.rs`/`virtio/rng.rs`). The w24-virtio-rng
  lane (TRACK-U :1126) proved the device datapath only -- the
  guest-side syscall leg was genuinely unexercised before this
  lane.
- **Early-wire class honestly disclosed.** The first hush mark
  `w25gz printk-mute rc=` is absent from the wire (lost, source
  order confirmed printk-mute first), `w25gz echo-off rc=0`
  arrived garbled as `ver1idian-ldd` at :44382, `w25gz mounts=0`
  intact at :45371 -- all under the uncounted `w25gz` prefix
  before `ini`. The foreign staged feed `w24 hvc0in staged n=34`
  :9522 is inert: the persona opens /dev/ttyS0
  `O_RDWR|O_NOCTTY|O_NONBLOCK` only for the TCGETS/TCSETS
  echo-off, never reads it.

## Findings

### F-W25GR-REV-1 (nn): the sidecar's ini gloss mislabels `clk=` as a clock reading

`kernel/logs/solo-integration/w25-getrandom.cmd.txt` glosses the
ini mark: "clock_gettime(CLOCK_MONOTONIC) reads 0 ms at wire time
(clk=0 -- guest monotonic clock epoch; recorded, never
asserted)". The `clk=` field carries the syscall RETURN CODE, not
a time value: `w25-getrandom-init.c` binds `long crc =
w25_clock_gettime(W25_CLOCK_MONOTONIC, &t0)` and prints `clk=` +
`crc` -- the persona's own comment names it "a CLOCK_MONOTONIC
read rc" and the impl pin decodes the field as `clock_gettime rc`
(`sfield(ini, "clk=") == 0`). The recorded byte is honest (rc 0 =
the syscall answered); only the sidecar's gloss of what the field
records is wrong -- a description nit, no evidence corrupted.

FIXED state: the sidecar's ini bullet names `clk=` the
clock_gettime return code (the "reads 0 ms" time-reading gloss
removed). Pin: `r_rev_w25_getrandom::tests::
defect_n_w25gr_rev1_sidecar_clk_gloss` (expected-red until corr).

### F-W25GR-REV-2 (m): the union prov clause misattributes the first-LOAD growth to this lane

The getrandom union clause reads: "the thirteen w25gr census arms
+ `w25gr done` print unioned on top of the openat2 union grew the
first LOAD one more page (123 -> 124)". Falsified on this tree:

- The openat2 union (merge `e0c18f769`, inside `d17523acd` via
  the rev-w25-landlock merge) was ALREADY 124 first-LOAD /
  150 PT_LOAD / demand 167 -- rev-w25-openat2 measured exactly
  that on `e0c18f769` (sha `ed3951da..`); its F-W25O2-REV-1
  critical was precisely the armed-4054 band missing that real
  union demand. The w25gr union added ZERO pages: this lane's
  own-tip clause records the same arms "fit inside the existing
  first PT_LOAD page" (123 -> 123 at the lane tip), and this
  review's byte-exact merged-tip rebuild (763ea17a..) measures
  124 first-LOAD -- identical to the parent union, so the w25gr
  arms' real delta is 124 -> 124.
- The +1 page the clause attributes to the w25gr arms is the
  landlock+openat2 unions' own growth at `e0c18f769` (clone3-era
  123 -> 124 there); the clause conflates the lane-tip's 123
  pre-image with the parent union's already-124.

Every operative number in the clause re-derives TRUE (150
PT_LOAD = 124+15+11, demand 167, `limit: 4054 -> 4055`, sha
763ea17a verbatim); only the causal attribution is wrong --
over-stating this lane's headroom consumption in the provenance
record future union re-measures read.

FIXED state: a later prov clause records the w25gr union's real
delta (the w25gr arms fit inside the openat2 union's existing
124th page -- first LOAD 124 -> 124, zero growth; the +1 vs the
lane tip's 123 is the openat2 union's own). Pin:
`r_rev_w25_getrandom::tests::defect_m_w25gr_rev2_union_prov_growth`
(expected-red until corr).

## Verdict

REVISE -- 0C/0M/1m/1nn. The evidence claims are complete and
true: all thirteen marks byte-exact at their offsets in wire
order, every field decode honest (nbk rc=16 naming the seeded
pool, the refusal doors verbatim, the 512-byte fill), the
entropy cross-check binding real, the census machinery intact,
the persona byte-reproducible, the merge scope clean, the
novelty claim true, and the armed stage_span band honest with
both recorded members reproduced byte-exact (which also heals
the prior review's C finding). The findings are record-surface
falsities: a sidecar field gloss (nn) and a prov-chain causal
attribution (m) -- not evidence defects.

## Own-lane record

- Pins: `kernel/tests/r01a-host/src/r_rev_w25_getrandom.rs` --
  19 tests (17 green incl. own bookkeeping, + 2 expected-red
  defect pins).
- TRACK-U `| w25-getrandom-rev |` END row; lib.rs x3 (sorted
  MODS insert between `r_rev_w25_fork_exec` and
  `r_rev_w25_guest_shell`, pair-adjacent ROWS insert after
  `| w25-getrandom |`, END decl append); `.gitignore` +2
  `!kernel/logs/rev-w25-getrandom/**/*.{log,txt}`.
- Sidecar `kernel/logs/solo-integration/rev-w25-getrandom.cmd.txt`;
  evidence `kernel/logs/rev-w25-getrandom/{evidence-slices.log,
  source-audit.log,suite-comm.txt,suite-base.log,suite-head.log,
  base-failed.txt,head-failed.txt,suite-failed-diff.txt}`.
- Paired suite: base = detached `4a3e3123e` (the wave1/integration
  tip this branch was cut at), head = this lane's tip; head-only
  reds = the two defect pins + the ambient committed-delta
  expected-red family; zero base-only.
- Zero kernel/src/shared/libveridian/vmm_smoke/init/tools bytes
  authored by this review. US-ASCII throughout.

## Corrective addendum (corr-w25-getrandom)

| id | status | closure |
| --- | --- | --- |
| F-W25GR-REV-1 | CLOSED | the lane sidecar's ini gloss names `clk=` the clock_gettime syscall return code (`clk=0` = rc 0 recorded verbatim; the "reads 0 ms" clock-reading wording is gone) |
| F-W25GR-REV-2 | CLOSED | the `init/src/loader.rs` union prov clause records the w25gr union's real first-LOAD delta `124 -> 124` (zero growth) inside the same mega-line; the +1 vs the lane tip's 123 is the openat2 union `e0c18f769`'s own growth folded in via `d17523acd`; every operative number verbatim, `limit: 4056` untouched |

Defect pins: `r_rev_w25_getrandom::tests::defect_n_w25gr_rev1_sidecar_clk_gloss` and `r_rev_w25_getrandom::tests::defect_m_w25gr_rev2_union_prov_growth` assert the FIXED states and read green on this lane's head (corr-w25-getrandom; paired-suite record in `kernel/logs/solo-integration/corr-w25-getrandom.cmd.txt` + `kernel/logs/corr-w25-getrandom/`).

