# REVIEW -- w25-keyctl (rev-w25-keyctl)

Hostile independent review of the merged `feat/w25-keyctl` lane:
merge `5b54774c5` ("Merge remote-tracking branch
'origin/feat/w25-keyctl' into wave1/integration"), parents
`947f07bbf` (the integration side: the w25-process-vm merge,
also the lane's recorded suite base) and `5ca957cec` (the lane
tip, itself the mid-PR fusion; lane branched off
`origin/wave1/integration` `6a03d73a6`). Reviewed tree:
`review/w25-keyctl` cut at `5b54774c5` itself -- the
wave1/integration tip. Every claim below was re-derived from
committed bytes and the carrier log -- none of the lane's
recorded numbers were trusted.

**VERDICT: REVISE -- 0C/0M/0m/5nn.**

## Re-derived TRUE (the lane's substantive claims all hold)

- **Carrier identity + clean run.** `kernel/logs/w25-keyctl/
  carrier-release.host-smp1-m768.log` is 116,078 lines, sha256
  `e8c4c8ce7d4ea3e1be32093409c9075ff10f58149c5b796b65c780218f764f8a`
  (byte-identical to `.cmd.txt` `iter1_log_sha256`), tail :116078
  = `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT`,
  `iter1_terminal_marker=observed`, `marker_misses=0`,
  `exit_status=0`, `timeout_s=3600`, `smp=1`/`memory_mib=768`,
  the verbatim qemu command line (`-accel kvm -cpu host -m 768M
  -smp 1`). Zero real panic/BUG:/Oops/`vec=0xd` lines (the three
  `BUG` substring hits are `[TIMER DEBUG]` at :207/:209/:211).
- **All sixteen census marks byte-exact at their own line
  numbers, in wire order, singleton.** `w25kc ini pid=1 ppid=0
  clk=0` :46536 -> `adk rc=120361348 ok=1` :47935 -> `ad2
  rc=120361348 same=1 ok=1` :49519 -> `sea rc=120361348 enk=-126
  ok=1` :51178 -> `red rc=19 bok=1 srd=19 tch=0 ok=1` :52903 ->
  `dsc rc=30 txt=user;0;0;3f010000;w25kc-alpha ok=1` :55083 ->
  `upd rc=0 rr=17 ok=1` :56407 -> `req rc=120361348 absc=-2
  ok=1` :58013 -> `adb rc=889210947 ok=1` :59412 -> `lnk rc=0
  ok=1` :60573 -> `unl rc=0 re=-2 ok=1` :61897 -> `inv rc=0
  re=-126 ok=1` :63297 -> `bad rc=-95 ok=1` :64502 -> `cls rc=0
  ok=1` :65663 -> `cnt adds=3 srch=2 reads=3 upds=1 reqs=2
  ring=6 ok=1` :67908 -> `all ini=1 ... cnt=1 ok=1` :71530 ->
  census `w25kc done: ini=1 ... all=1 adds=3 srch=2 reads=3`
  :116071. Every `w25kc <stage> ` needle is a singleton; no
  fail-mark class exists anywhere (every mark emits after its
  own rc check).
- **Field-exact decodes, all the kernel's real verdicts.** `ini`:
  pid 1 / ppid 0; `clk=0` is the clock_gettime SYSCALL RC (the
  persona's variable is `crc`; see F-1). `adk`: the session-ring
  add_key returned kernel-assigned serial 120361348. `ad2`: the
  same-desc second add returned the SAME serial (`same=1`) --
  honest update-in-place, verified against the kernel's
  key_create_or_update path. `sea`: KEYCTL_SEARCH returned the
  serial; the bogus-desc probe answered -ENOKEY (-126)
  verbatim. `red`: KEYCTL_READ returned plen=19 byte-identical
  (`bok=1`); the short-buffer probe -- buflen `kc_len(P2)-1` =
  18, buffer primed 0xa5 -- returned `srd=19` (datalen) and
  touched nothing (`tch=0`), the honest `ret > buflen` bound in
  `keyctl_read_key`. `dsc`: KEYCTL_DESCRIBE returned 30 = the
  29-char `type;uid;gid;perm;desc` string + NUL, verbatim
  `user;0;0;3f010000;w25kc-alpha`. `upd`: KEYCTL_UPDATE rc 0;
  the re-read returned rr=17 (P3's len). `req`: request_key
  found the resident serial; the absent desc WITH callout
  answered `absc=-2` (-ENOENT -- no /sbin/request-key in this
  initramfs). `adb`: second desc's serial 889210947, distinct.
  `lnk rc=0`; `unl rc=0` + repeat -ENOENT; `inv rc=0` + repeat
  -ENOKEY; `bad rc=-95` (-EOPNOTSUPP, the op-table default);
  `cls rc=0`. `cnt`: the persona's own ledger adds=3
  (adk+ad2+adb), srch=2, reads=3 (full + short + post-update
  re-read), upds=1, reqs=2, ring=6 (lnk + unl x2 + inv x2 +
  cls) -- and the `w25kc done:` census binds exactly those
  fields.
- **Census machinery intact at the merged tip.** Sixteen
  `let mut w25kc_<s> = 0u64;` stage decls plus three ledger
  decls (adds/srch/reads) after the w25pv block; sixteen
  unguarded `contains("w25kc <s> ") {` trailing-space arms at
  BOTH the THR-line drain (:17805+) and the tail-flush mirror
  (:23290+); `w25kc_dec_field` parses the `w25kc cnt ` mark's
  fields at both sites; the `w25kc done:` print (:25673) sits
  strictly after `w25nl done:` (:25591) and `w25pv done:`
  (:25636) in source order -- chronological lane order.
- **uapi re-check clean.** add_key 248 / request_key 249 /
  keyctl 250 / clock_gettime 228; KEYCTL_UPDATE 2, DESCRIBE 6,
  CLEAR 7, LINK 8, UNLINK 9, SEARCH 10, READ 11, INVALIDATE 21;
  KEY_SPEC PROCESS -2 / SESSION -3 / USER -4; errnos EPERM 1,
  ENOENT 2, EACCES 13, EINVAL 22, ENOSYS 38, EOPNOTSUPP 95,
  ENOKEY 126.
- **stage_span re-aim verified byte-exact this review.** This
  review rebuilt the merged-tip vmm_smoke ELF with the verbatim
  agent.ld RUSTFLAGS + `--features w22-virtio-console`: sha256
  `67bf908f588229ffabfb019cda6cda5b6cac2ba4dcf0437f5bc2b92341bdab16`
  BYTE-EXACT vs the recorded sha; readelf per-segment page-span
  129+15+11 = 155 PT_LOAD pages + 16 stack + DDENV = demand
  172; armed band 3888..4060; `limit: 4059 -> 4060` is the
  single literal on the mega-line. The union-supersession
  clause (lane-tip 154/171/4059 kept verbatim alongside) is
  honest; the chain netlink 152/169/4057 -> process-vm
  154/171/4059 -> keyctl 155/172/4060 is internally consistent.
  The lane's sanctioned re-anchors on `r_w25_netlink_route`
  and `r_w25_process_vm` are single-literal swaps asserting
  only the superseded armed value -- byte-honest.
- **Persona byte-reproducible.** Rebuilt `w25-keyctl-init.c`
  with the pack script's verbatim gcc recipe: init ELF 11,328
  bytes sha256 `a308e85d1f8a1a3ca2729e7c4587a4d523627e8c9f8c9a
  e1649408524fd786d6`, initramfs.cpio (newc) 12,288 bytes
  sha256 `1ba2b4fb5548c48ac8e3dea01936271d674a248a9a2f58332109
  bb62a6e21ef7` -- both byte-exact vs the sidecar records.
  Pack script mode 100755. gcc warnings were the pre-existing
  shared `w25-proc-uart.h` unused helpers only. The cpio packs
  no /sys dir, so the persona's sysfs mount answers -ENOENT and
  `mounts=4` is the honest count.
- **Novelty true.** Zero `w25kc ` stage marks, zero
  add_key/request_key/keyctl machinery on the parent tree --
  the first kernel-keyring e2e (the one `w25kcz` substring in
  an old sibling log is the shared hush prefix, not a keyctl
  mark).
- **Merge scope clean.** `git diff --name-only 947f07bbf..
  5b54774c5` = the declared 15 files; zero
  kernel/src/shared/libveridian/pm bytes; numstat matches the
  lane's claims (+220/0 linux_leg, +681 pin, +27 lib.rs, 1/1
  loader, +5 .gitignore, +2 TRACK-U).
- **Lane bookkeeping honest.** TRACK-U `| w25-keyctl |` END row
  records "8 tests" matching the impl pin file's eight
  `#[test]`s (the self-corrected literal is the true count);
  lib.rs sorted MODS (`r_w25_io_uring` < `r_w25_keyctl` <
  `r_w25_landlock`) + ROWS + END decl with the hatch comment;
  `.gitignore` +2 negations; all authored files US-ASCII.
- **The log's own evidence is clean.** The sidecar's 21 quoted
  wire lines are byte-exact at their recorded line numbers; the
  early-wire `w25kcz` hush garble (:42954) + `ver1idian`
  echo-off (:44126) + `mounts=4` (:45115) disclosures are all
  verbatim. The census line is the last lane line before
  teardown.
- **Stale-carrier state honest on the wire (undisclosed in the
  sidecar -- F-5).** The run predates the w25-process-vm
  fusion: `w25pv done:` is absent and the `w25nl done:` census
  prints all-zeros (:116070) -- the family's
  delivered-but-unexercised class, plus the inert w24 hvc0in
  staged feed (:9577).

## FINDINGS

Five record-surface falsities, all nn -- the wire evidence and
the code are honest throughout; the defects are in how the lane
wrote them down.

### F-W25KC-REV-1 (nn): the sidecar glosses `clk=` as a clock
reading

The lane sidecar's ini bullet (:56-59) reads
"clock_gettime(CLOCK_MONOTONIC) reads 0 ms at wire time (clk=0
-- guest monotonic clock epoch; recorded, never asserted)".
`clk=` is not a clock reading: the persona stores the
`clock_gettime` syscall's return code in `crc` and prints it
(`init.c` :205/:212); the lane's own doc records `clk=<rc>` and
its own pin's assert message names it "clock_gettime rc". The
gloss invents a 0 ms reading at a "guest monotonic clock epoch"
that never existed -- the exact class charged on
rev-w25-getrandom's own `clk=` gloss.

FIXED state: the sidecar's ini bullet names `clk=` the
clock_gettime syscall rc (and drops the "0 ms"/"epoch" gloss).
Pin:
`r_rev_w25_keyctl::tests::defect_n_w25kc_rev1_sidecar_clk_gloss`
(expected-red until corr).

### F-W25KC-REV-2 (nn): the sidecar fabricates the READ buffer
size

The red bullet (:72) records `keyctl(KEYCTL_READ=11, k1, buf,
4096)`. The committed call reads `rbuf` with `sizeof(rbuf)` =
**256** (`init.c` :181 `static char rbuf[256], sbuf[64];`,
:280). 4096 is fabricated -- no 4096-byte buffer exists in the
persona.

FIXED state: the red bullet records the real 256-byte buffer
(`rbuf`, 256 / `sizeof(rbuf)`). Pin:
`r_rev_w25_keyctl::tests::defect_n_w25kc_rev2_sidecar_read_buflen`
(expected-red until corr).

### F-W25KC-REV-3 (nn): the sidecar fabricates the short-buffer
probe buflen

The same red bullet (:74-75) records "the poisoned
short-buffer probe (buflen 4, buffer primed 0xa5)". The
committed probe buflen is `kc_len(P2) - 1` = **18** (`init.c`
:286) -- one short of datalen 19, which is what makes it the
`ret > buflen` probe at all. The primed-buffer detail is true;
the buflen literal is fabricated.

FIXED state: the bullet records the real buflen (18 /
`kc_len(P2)-1`). Pin:
`r_rev_w25_keyctl::tests::defect_n_w25kc_rev3_sidecar_short_buflen`
(expected-red until corr).

### F-W25KC-REV-4 (nn): the "+34 newly-red" member list names a
pin that was red at base

The lane's PR body discloses "+34 newly-red, all the sanctioned
committed-delta classes" and names
`r_audit_merge40::mods_rows_sortedness_documented` ("END-tail
census") a member. That pin asserts `pub mod r_audit_merge40;`
inside `lib.lines().rev().take(16)` -- and at the suite's
recorded base `947f07bbf` the decl sat at line 25312 of 25406,
**94 lines before EOF**: the pin was already red at base, so it
can never appear in a head-only comm diff (red-at-both-ends
cancels out of the paired record entirely). Naming it a
head-only member is a record falsity -- the
rev-w25-netlink-route F-4 member-list class. The arithmetic
itself is consistent (base 11069p/844f, head 11043p/878f at
11863 -> 11871 tests, +8 = the lane's own pin count); only the
named member is wrong. The claim lives only in the uncommitted
PR body, so the durable committed surface for the correction is
the sidecar's SECOND PASS section -- which does not exist (F-5).

FIXED state: the sidecar's SECOND PASS binds a committed
head-only diff record and names no red-at-base pin a member.
Pin:
`r_rev_w25_keyctl::tests::defect_n_w25kc_rev4_disclosed_red_members`
(expected-red until corr).

### F-W25KC-REV-5 (nn): the sidecar lacks the family's committed
gate/attribution sections

The lane's TRACK-U gate cell claims "verbatim tails + gate
records" live in `kernel/logs/solo-integration/w25-keyctl.cmd.txt`
-- the file carries none of the family's three committed
sections that both merged siblings (`w25-netlink-route`,
`w25-process-vm`) and every rev sidecar carry: no FOREIGN
STAGED FEEDS (the w24 hvc0in feed :9577, the `w25nl done:`
all-zero census :116070, and the absent `w25pv done:` on this
pre-fusion run all undisclosed), no GATES (emit-gate, US-ASCII,
scope), no SECOND PASS (the paired base-vs-head comm diff --
the record F-4's member list needs). The gate evidence exists
only in the uncommitted PR body, so the TRACK-U locator claim
is falsified.

FIXED state: the sidecar carries FOREIGN STAGED FEEDS, GATES,
and SECOND PASS sections. Pin:
`r_rev_w25_keyctl::tests::defect_n_w25kc_rev5_sidecar_gate_sections`
(expected-red until corr).

## Verdict

REVISE -- 0C/0M/0m/5nn. The evidence claims are complete and
true: all sixteen marks byte-exact at their own line numbers in
wire order with every field decode the kernel's real verdict
(same-serial update-in-place, -ENOKEY search/refusal, the
returns-datalen-no-copy short-read bound, -ENOENT absent-callout,
-EOPNOTSUPP out-of-table opcode), the census machinery intact at
both arm sites with the ledger parse and the chronological done
print, the uapi table correct end to end, the stage_span
merged-tip ELF rebuilt byte-exact/number-exact by this review,
the persona byte-reproducible, the merge scope clean, and the
novelty claim true. The five findings are all record-surface
falsities (one field gloss, two fabricated buffer literals, one
falsified paired-attribution member, one missing committed
gate/attribution record) -- none touching evidence, so the
corr lane is a record fix, not an evidence fix.

## Own-lane record

- Pins: `kernel/tests/r01a-host/src/r_rev_w25_keyctl.rs`
  -- 22 tests (17 green incl. own bookkeeping, + 5 expected-red
  defect pins).
- TRACK-U `| w25-keyctl-rev |` END row; lib.rs x3 (sorted MODS
  insert between `r_rev_w25_ipv6` and `r_rev_w25_landlock`,
  pair-adjacent ROWS insert after `| w25-keyctl |`, END decl
  append); `.gitignore` +2
  `!kernel/logs/rev-w25-keyctl/**/*.{log,txt}`.
- Sidecar `kernel/logs/solo-integration/rev-w25-keyctl.cmd.txt`;
  evidence `kernel/logs/rev-w25-keyctl/{evidence-slices.log,
  source-audit.log,suite-comm.txt,suite-base.log,suite-head.log,
  base-failed.txt,head-failed.txt,suite-failed-diff.txt}`.
- Paired suite (serial, cd /tmp, RUST_MIN_STACK=16777216,
  per-leg CARGO_TARGET_DIR): base = detached `5b54774c5`
  (the merge under review / wave1-integration tip, also the
  lane's recorded suite base) `test result: FAILED. 11105
  passed; 850 failed; 19 ignored` (55.74s); head = this
  lane's tip `test result: FAILED. 11122 passed; 855 failed;
  19 ignored` (55.23s). Head-only (comm -13) = exactly the
  five defect_* pins, EXPECTED-RED asserting FIXED states;
  base-only = zero. Every ambient committed-delta
  expected-red (corr_scope_* foreign-lane guards,
  r_rev_w16_unsafe_docs::bookkeeping, superseded
  stage_span/band literals, audit defect-state drift) is red
  on BOTH legs and cancels out of the comm.
- Other gates: `bash tools/check-abi-freeze.sh` rc=0 (the
  ambient 240cc1078e09 marker nit is pre-existing, same class
  as every sibling); `cargo check -p vmm_smoke --target
  x86_64-unknown-none --features w22-virtio-console` clean;
  persona repack byte-exact (init sha a308e85d.., cpio sha
  1ba2b4fb..); rustfmt --edition 2021 on the pin file clean;
  all authored bytes US-ASCII.
- Zero kernel/src/shared/libveridian/vmm_smoke/init/tools bytes
  authored by this review. US-ASCII throughout.

## Corrective addendum (corr-w25-keyctl)

Corrective lane `corr/w25-keyctl` closing the five
findings, branched off `origin/wave1/integration` tip
`880db3f87` (this review's merge plus the integrator
heal). All five record falsities are fixed on this
lane's surfaces; every committed wire byte and the
runtime evidence stand. Zero edits to the findings
above.

| id | status | closure |
| --- | --- | --- |
| F-W25KC-REV-1 (nn) | CLOSED | The lane sidecar's ini bullet now names `clk=0` the `clock_gettime(CLOCK_MONOTONIC)` syscall's return code verbatim (the persona stores the rc in `crc`, init.c :205, and prints it, :212) -- the "0 ms" reading and the "guest monotonic clock epoch" gloss are gone. |
| F-W25KC-REV-2 (nn) | CLOSED | The red bullet records the shipped call verbatim -- `keyctl(KEYCTL_READ=11, k1, rbuf, sizeof(rbuf))` against the persona's `rbuf[256]` (init.c :181 decl, :280 call); the fabricated `buf, 4096` is gone. |
| F-W25KC-REV-3 (nn) | CLOSED | The same bullet records the real short-buffer probe buflen `kc_len(P2)-1` = 18 (init.c :286 -- one short of datalen 19, which is what makes it the `ret > buflen` probe); the fabricated `buflen 4` is gone. |
| F-W25KC-REV-4 (nn) | CLOSED | The sidecar's SECOND PASS now binds the committed `kernel/logs/w25-keyctl/comm-head-only.txt` (re-derived on this lane over the recorded pairing base `947f07bbf` vs head `5b54774c5`) and names no red-at-base pin a member -- the `r_audit_merge40` END-tail-census pin was red at the suite base (its decl sat 94 lines before EOF, outside its `take(16)` window) and can never appear in a head-only comm diff. |
| F-W25KC-REV-5 (nn) | CLOSED | The sidecar carries the family's three committed sections verbatim -- FOREIGN STAGED FEEDS (the w24 hvc0in feed :9577, the all-zero sibling censuses :116068-:116070, the absent `w25pv done:` on this pre-fusion run), GATES (emit-gate + staged-feeds + US-ASCII + zero-production), and SECOND PASS -- so the TRACK-U gate cell's locator claim now holds on the committed file. |

Defect pins: `defect_n_w25kc_rev1_sidecar_clk_gloss`,
`defect_n_w25kc_rev2_sidecar_read_buflen`,
`defect_n_w25kc_rev3_sidecar_short_buflen`,
`defect_n_w25kc_rev4_disclosed_red_members`,
`defect_n_w25kc_rev5_sidecar_gate_sections` (all
flipped green by this lane's fixes) in the frozen
`kernel/tests/r01a-host/src/r_rev_w25_keyctl.rs`.
The corr module
`kernel/tests/r01a-host/src/r_corr_w25_keyctl.rs`
re-derives the healed states host-side.
