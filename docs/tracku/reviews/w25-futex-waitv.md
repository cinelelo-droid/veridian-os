# rev-w25-futex-waitv -- hostile review of the w25-futex-waitv merge

VERDICT: **REVISE -- 1C / 1M / 1m / 1nn**.

Merge under review: `3eb23469d` (parents `c224467a2` +
`9e97529b3`, PR #648). Lane claim: FIRST dedicated
futex_waitv(2) surface (nr 449) -- guest persona
`tools/linux-guest/src/w25-futex-waitv-init.c` emitting 42
counted `w25fv` marks under the vmm_smoke KVM carrier; compact
census in `vmm_smoke/src/linux_leg.rs` (fn-scoped
`W25FV_CTRS [AtomicU64;47]` + packed `static mut [u8;167]`
stage blob in .data + prefix-scan arms x2 + `w25qc_dec_field`
reuse + loop-driven done print after w25pk's); 8 host pins;
doc `docs/tracku/W25_FUTEX_WAITV.md`; evidence
`kernel/logs/w25-futex-waitv/`. Radix-12 context: armed span
`{base:3888, limit:4096}` INTEGRATOR-FROZEN after two GpaMap
diets (256->240->224); clause claims "graft re-measures 189
PT_LOAD (161+17+11) = demand 208 = the healed baseline sha
7bc1571e reproduced byte-exact, PT_LOAD delta 0, band
3888..4096 held fence-exact, graft sha256 5cdeed63..".

## Re-derived TRUE (independently re-measured on the merged tree)

1. **Carrier wire**: `carrier-release.host-smp1-m768.log`
   sha256 2cfe3dbef81ef987bccecb116023ac8d14c0a0a1bbc1b1ee99b
   9fcfd7348b363 == sidecar `.cmd.txt` `iter1_log_sha256`.
   Recounted all `w25fv` marks: 42 distinct stage names, every
   one `ok=1`, order matches the packed blob's canonical order
   (`ini smk eag tin nul nr0 nrb nrm flg f8n ckr ckm ckb ckx
   ckn bwa bua bup wfv rsv w3p tm0 tmp tms tma tmn tmb map crt
   sig swk vec v0w vmm dup frk frn fni unm cls cnt all`); the
   `cnt` ledger `wv=36 wk=7 tm=18 ch=4 sg=1` matches the wire;
   `all`/`all+` presence split emits all 42 names + `ini`
   present (guest pid=1); `w25fv done:` prints strictly after
   `w25pk done:` (loop-driven at linux_leg.rs ~:33239-33257).
2. **Strace ledger**: `dry-run.strace` counts -- 37
   `futex_waitv` invocations (36 logical + 1 ERESTARTSYS
   re-entry), 7 `futex(FUTEX_WAKE)`, 18 `clock_gettime`, 4
   clone/fork, 1 `tgkill` == the `cnt` 36/7/18/4/1 ledger
   door-for-door. The kernel-level verdicts the strace records
   are genuine.
3. **Host-probe verdicts**: `host-probe.log` (136 lines)
   verdict rows verified against the persona's exercised doors
   -- waiters flags REQUIRED=FUTEX_32, NULL waiters -EINVAL
   (not -EFAULT), wild/unaligned uaddr -EINVAL (key
   derivation), nr 0/>128/flags -EINVAL, PROT_NONE waiters /
   wild timeout ptr -EFAULT, clockid gate only when timeout
   non-NULL, absolute timeout on clockid (instant-expiry
   semantic), negative -EINVAL, SA_RESTORER mandatory for the
   sig leg. nr 449 signature `{uaddr,val,flags,reserved}[]`,
   nr_waiters, flags, clockid, `struct timespec *` matches the
   ABI the persona exercises.
4. **Firstness**: `git grep futex_waitv` at first parent
   `c224467a2` = zero hits in the corpus -- first dedicated
   waitv surface claim TRUE.
5. **bzImage kallsyms**: gzip stream at byte 16057 of the
   committed `kernel/payloads/linux/bzImage` decompresses to
   33,856,000 B and contains `__x64_sys_futex_waitv` exactly
   once -- kernel config delta NONE, the wire records the live
   family (smk/eag still carry eno arms for honesty).
6. **Census honesty**: W25FV_CTRS fn-scoped [AtomicU64;47]
   (42 stages + 5 ledger), `static mut W25FV_STAGES [u8;167]`
   packed blob in .data, two prefix-scan arms keyed on
   name+' ' terminator (`uart.line(n)` + `uart.line(pending)`
   sites), ledger decode via shared `w25qc_dec_field` on
   `" wv="/" wk="/" tm="/" ch="/" sg="` fields -- matches the
   doc's compact-form narration.
7. **swk disclosure**: `carrier-release.host-smp1-m768.
   wake-op-fail.log` shows the genuine first-run failure
   `w25fv swk rc=-110 wkr=-11 ok=0` -- the stale op-0 wake
   emission the doc discloses is real, corrected and re-run
   (the shipped log has `swk rc=...-11 ok=1`).
8. **Bookkeeping**: `pub mod r_w25_futex_waitv;` at lib.rs END
   (~:27869) + sorted MODS row + TRACK-U row :1496 +
   `.gitignore` :2156-2160 negations; persona packs via
   `pack-w25-futex-waitv-initramfs.sh` (100755, newc cpio);
   expected_count arm 5_292 unchanged (fold-in-line
   convention).

## Findings

### F-W25FV-REV-1 (C) -- armed band breached on the merged tree; clause records the LANE-TIP measure as "graft" truth

Three-way FEATURED ELF re-measure (agent.ld-linked,
`--features w22-virtio-console`, run from repo root;
sidecar `elf-remeasure.txt`):

| tree | PT_LOAD (pages) | demand | sha256 |
|---|---|---|---|
| merge tip 3eb23469d | 192 (162+18+12) | **211** | 98246861aa39.. |
| first parent c224467a2 | 189 (161+17+11) | 208 | 65bf9c7852aa.. |
| lane tip 9e97529b3 | 189 (161+17+11) | 208 | **5cdeed63eed1..** |

The clause's "graft sha256 5cdeed63.." IS the lane-tip sha
(reproduced byte-exact) -- the recorded "graft union ELF"
measure was taken on the lane branch, never on the merged
tree. The clause's "baseline sha 7bc1571e reproduced
byte-exact" also does not reproduce at the first parent
(65bf9c78.. at the same 189/208 counts -- the page counts are
the healed-baseline's, the sha is a stale stash-build
reference). On the merged tree the union splice grew LOAD1
+1p and LOAD2 +1p and LOAD3 +1p: 162+18+12 = 192 PT_LOAD,
demand 211 > the frozen band's 208 capacity
(3888+208=4096=limit). `stage_demand_fits` refuses the domain
spawn -- the C-class spawn-refusal precedent
(F-W25PK-REV-1). TRACK-U row :1496 and the doc repeat the
falsified "PT_LOAD delta 0 / band HELD 3888..4096
fence-exact" prose. Heal demand-side per precedent (the
armed geometry is integrator-frozen; a further census/GpaMap
diet is the corr lane's call, not a re-arm).

Pin: `defect_F_w25fv_rev1_fence_breach` (expected-red).

### F-W25FV-REV-2 (M) -- host dry-run evidence is provenance-impossible: merged persona emits COM1-raw only

The merged emit path is `w25_mark` -> `w25_com1_raw` ->
`ioperm(0x3f8)` ONLY (w25-proc-uart.h:253-271; "COM1-raw
ONLY: mirroring to /dev/console doubles the byte stream" --
the header is inherited unchanged from w25-process-lifecycle
3632add9d, present at BOTH the lane tip and first parent).
On a host, `ioperm` returns -EPERM and `com1_raw` returns
early: the committed source emits ZERO marks to fd 1.

The committed `dry-run.strace` records 45 `write(1,
"veridian-ldd guest: w25fv ...")` syscalls and `dry-run.out`
carries 46 mark lines -- an emit path the committed source
does not have. Re-derived on the same kernel
(6.8.0-1061-aws): a fresh build of the merged persona under
`timeout 13 strace -f ./init` produces 43 futex_waitv calls,
45 `ioperm(0x3f8) = -1 EPERM`, and ZERO `write(1,` marks --
sidecar `host-reprobe.{out,strace,txt}`. The committed
.out/.strace were captured from a build whose `w25_mark`
wrote fd 1 -- a source state that exists nowhere in this
history. The host-side persona truth the merge leans on
("host dry-run 42/42 ok=1, strace ledger" in TRACK-U :1496;
"dry twin" in the doc) is stale/foreign-build evidence; a
faithful host re-run of the committed source is unobservable
by construction. (The kernel verdicts inside the strace are
still real syscall observations; the defect is the artifact
provenance and the host-observability hole.)

Pin: `defect_F_w25fv_rev2_dry_run_provenance` (expected-red).

### F-W25FV-REV-3 (m) -- strace envelope narration falsified ("unshare-envelope dry twin")

Doc :125-126 calls the committed strace "the unshare-envelope
dry twin" of the pidns run (`sudo -n unshare --fork --pid
--mount-proc -Urn`). The strace itself records a PLAIN,
non-namespaced run: real host pids 36046-36051, si_uid=1000,
mount/printk/ttyS0 all refused (EPERM/ENOENT/EACCES), and the
captured `all` line omits `ini` (pid != 1 outside a pid
namespace). Two different execution envelopes are conflated
into one "dry twin" claim; the strace is not a capture of
the narrated envelope.

Pin: `defect_F_w25fv_rev3_strace_envelope` (expected-red).

### F-W25FV-REV-4 (nn) -- `all` is presence-conditional; env-dependent `ini` absence unrecorded

`w25fv_all` emits a name iff its observed value is nonzero
(init.c :299-305: `if (!v) return;`) -- `all` is a
presence-list aggregate, not a fixed roster. On the guest,
`ini` is present (pid=1); on the host envelope `ini` fails
and `all` silently omits it (visible at the committed
strace's tail). The doc's "all`/`all+` presence split"
narration (:89-90) never flags that `all`'s content is
environment-dependent -- a reader recounting the host-side
`all` against the guest roster sees a phantom missing mark.
One line of doc prose heals it; marked nn since the carrier
wire itself is unaffected.

Pin: `defect_F_w25fv_rev4_all_presence_conditional`
(expected-red).

## Non-defects checked and cleared

- Carrier sha256 vs sidecar (re-derived, byte-exact).
- All 42 marks `ok=1`; order == blob canonical order;
  `w25fv done` strictly after `w25pk done`.
- `cnt` ledger == strace recount (36/7/18/4/1, incl. the
  +1 ERESTARTSYS raw line).
- host-probe.log verdict rows internally consistent with the
  exercised doors; ops-{0,1} inversion disclosure in
  `.cmd.txt` is honest (host artifact, door emits true
  FUTEX_WAKE).
- `w25fv fail <s>` abort path keeps `fail` between prefix and
  stage -- alias-impossible claim TRUE.
- `.gitignore` negations, lib.rs MODS/ROWS/END decls, TRACK-U
  row presence, expected_count 5_292 arm -- all landed.
- Persona stage logic (tm0/tmp/tms/tma/tmn/tmb absolute-clock
  semantics, sig -EINTR, swk/vec/v0w/vmm/dup vector returns,
  frk/frn/fni fork legs, unm/cls teardown) matches the
  strace's syscall skeleton.
- `cargo check -p vmm_smoke --target x86_64-unknown-none
  --features w22-virtio-console` and `tools/check-abi-freeze.sh`
  both clean on the merged tree.
- US-ASCII + rustfmt on the lane's own committed files clean.

## Evidence tree

`kernel/logs/rev-w25-futex-waitv/` -- `elf-remeasure.txt`
(three-way readelf+sha256), `host-reprobe.out`/`.strace`/
`.txt` (merged-persona host re-run: 45x ioperm EPERM, 0
write(1), 43 futex_waitv), `source-audit.log`, `failed-base.txt`,
`failed-head.txt`, `headonly-comm.txt`, `baseonly-comm.txt`,
`paired-suite-base.log`, `paired-suite-head.log`; command
transcript `kernel/logs/solo-integration/rev-w25-futex-waitv.cmd.txt`.

## Paired suite

Base = first parent `c224467a2` detached; head = this rev
branch. `comm -13` / `comm -23` on the two failed lists in
the sidecar. Sibling-pin drift is ambient expected-red
(classified, not chased).

## Corrective addendum (corr-w25-futex-waitv)

| id | status | closure |
|----|--------|---------|
| F-W25FV-REV-1 | CLOSED (integrator + records) | The integrator's third demand-side diet (heal commit `28d0d7dda`: GpaMap 224 -> 200 recs + census-code dedup + done-banner literal pooling) re-measures the union at 189 PT_LOAD = demand 208, and the loader clause records the merged-tip truth (192 PT_LOAD 162+18+12 = demand 211 over the armed band before the heal); `defect_F_w25fv_rev1` verified green on the merged tree at base + head. This lane adds the residual records heal on the two falsified prose surfaces (lane doc fence paragraph + the TRACK-U impl row's graft clause + the impl pin's `//!` header sentence -- comment-only); no re-diet, zero loader/init bytes. |
| F-W25FV-REV-2 | CLOSED | The lane doc + impl sidecar + TRACK-U impl row + host-probe.log corrective note admit the committed dry-run marks rode fd 1 -- 45 `write(1,` emits in the strace, 46 lines in the .out -- captured from a host-probe build; the committed `w25_mark` is COM1-raw/ioperm ONLY (w25-proc-uart.h:253-271) and a faithful host re-run emits ZERO marks (this review's `host-reprobe.*` evidence stands). |
| F-W25FV-REV-3 | CLOSED | The strace is re-narrated as the plain non-namespaced run it records (host pids 36046-36051, si_uid=1000, mount/printk/ttyS0 refused) -- not the probe's unshare envelope, and not even the same run as the .out (whose `ini` claims pid=1 while the strace's `ini` records the host pid failing ok=0). The artifact's syscall-level verdicts remain genuine. |
| F-W25FV-REV-4 | CLOSED | `all` flagged presence-conditional on the doc + impl row + probe note: `w25fv_all` emits a name iff its verdict bit held (init.c:299-305 `if (!v) return;`), so `ini` drops out of `all` wherever pid != 1 -- the strace's `all` line demonstrates it. |

Defect pins: `defect_F_w25fv_rev{2,3,4}_*` in
`kernel/tests/r01a-host/src/r_rev_w25_futex_waitv.rs` flip
green by the healed record surfaces -- zero edits to the
review pin file, zero edits to this doc's findings (this
addendum is append-only), zero
kernel/src/shared/libveridian/pm/vmm_smoke/init/tools
bytes. `defect_F_w25fv_rev1` was healed integrator-side
(the loader clause records the merged-tip truth) and is
verified green at both ends. Corr pin:
`kernel/tests/r01a-host/src/r_corr_w25_futex_waitv.rs`;
corr doc: `docs/tracku/CORR_W25_FUTEX_WAITV.md`.
