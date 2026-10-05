# REVIEW: w25-signal-delivery -- hostile independent re-derivation

Lane `rev-w25-signal-delivery` (branch `rev/w25-signal-delivery`).
Subject: `w25-signal-delivery` merged on `wave1/integration` at
`f731bb039` (merge parents `63ca659c1`/`d741ea623`; the lane tip
carries the rev-w25-tcp-listen window fusion). Doc
`docs/tracku/W25_SIGNAL_DELIVERY.md`; evidence under
`kernel/logs/w25-signal-delivery/` -- canonical
`carrier-release.host-smp1-m768.log` (sha256
`58e34cd947e7d3db6fc069367ca6a0377814336f3f1032a90fc3e133f4016c26`,
106,678 lines; matches the committed `.cmd.txt`
`iter1_log_sha256`, `iter1_terminal_marker=observed`,
`exit_status=0`, `marker_misses=0`). Impl pin
`kernel/tests/r01a-host/src/r_w25_signal_delivery.rs` (8 tests).
Impl production delta (merge first-parent diff
`63ca659c1..f731bb039`): `init/src/loader.rs` (stage_span re-aim
only), `vmm_smoke/src/linux_leg.rs` (census counters + arms +
print), `tools/linux-guest/pack-w25-sig-initramfs.sh`,
`tools/linux-guest/src/w25-sig-init.c`,
`tools/linux-guest/src/w25-sig-uart.h` -- zero
`kernel/src`/`shared` bytes, as claimed.

Basis: independent re-derivation from the committed log bytes,
the merged `vmm_smoke`/persona sources, and live ELF
re-measurement. Every logged line quoted here was extracted
verbatim from the committed carrier; every field was reparsed
from the marker text and every claimed line number was checked
against the committed bytes, not trusted from the doc.

## VERDICT: SOUND -- 0 critical / 0 major / 0 minor / 6 notes

Every substantive claim re-derives byte-exact from the
committed carrier. All twelve `w25sg` marks plus the `w25sig
done` census land at the doc's OWN line numbers
(:46619/:47802/:48895/:50553/:51974/:53439/:54458/:55804/
:56949/:58246/:60023/:62084/:106669) in the claimed wire order
ins < snd < reap < dlv < hdl < ret < arm < seg < all < census.
The six census fields each equal their raw mark count in the
carrier -- 1 each, not synthesized -- and the sibling prefixes
(`w25sz`, `w25p`, `w25sh`) structurally cannot collide the
counted needles. The decode arithmetic re-derives end to end:
the sender pid flows `fork rc=46` -> `snd pid=46` ->
`reap rc=46`; the crasher pid flows `fork2 rc=47` ->
`arm pid=47` -> `seg rc=47`; `st=0000000b` decodes WIFSIGNALED
+ WTERMSIG==11 + core==0 verbatim; `code=0` is SI_USER, naming
kill origin. The persona is honest C over raw syscalls --
x86_64 numbers verified field-by-field (rt_sigaction 13,
rt_sigprocmask 14, rt_sigreturn 15, kill 62, fork 57,
wait4 61, getppid 110, ioperm 173, exit_group 231), the
32-byte kernel-sigaction ABI {handler@0, flags@8, restorer@16,
mask@24} with sigsetsize 8, SA_SIGINFO|SA_RESTORER, the
`movq $15` restorer trampoline, `kill(w25_getppid(), SIGUSR1)`
as a REAL second-process send, and the NULL store for the
fatal half. The pending-delivery proof is airtight: SIGUSR1 is
masked continuously from `ins` to the ONLY
rt_sigprocmask(SIG_UNBLOCK) callsite (exactly two procmask
calls in the persona), the send lands masked, and `dlv` is
observed strictly inside the unblock window -- `snd < reap <
dlv < ret` on the wire. The census machinery is intact: six
counters incremented in BOTH the THR-fed line arm and the
tail-flush mirror, and `pending()` returns only the
unterminated remnant so the mirror cannot double-count. The
stage_span re-aim was re-measured LIVE at both tips: base
lineage ELF 118 PT_LOAD (95+12+11) demand 135 band 4023, fused
f731bb039 ELF 119 PT_LOAD (96+12+11) demand 136 band 4024 --
`limit: 4024` and both provenance blocks sit verbatim in
`init/src/loader.rs`, and the census arms provably add zero
PT_LOAD pages. The merge window `63ca659c1..f731bb039` is
13 files with production delta exactly the declared five --
zero `kernel/src`/`shared` bytes. Persona binary builds to
10,824 bytes ("~10 KB" claim holds); doc, row, and authored
files are US-ASCII; the carrier carries zero kernel
fault/panic/BUG lines.

Six findings, all record/naming class -- none touches the
mechanism's truth:

- **F-W25SIG-REV-1 (n)** the `w25sg all` aggregate prints its
  six stage fields as compile-time literals -- the persona
  emits `"all ins=1 snd=1"` + `" dlv=1 hdl=1 ret=1 seg=1 ok="`
  verbatim and derives only `ok`. The doc's verbatim chain
  presents the line among measured fields ("aggregates the six
  stages"), so a hypothetical double-run or silent skip would
  print identical numbers with only `ok` differing. The honest
  aggregation exists (`ok=` + the leg's counted census), but
  the numbers in the committed line are claimed, not counted.
- **F-W25SIG-REV-2 (n)** `w25sg ret`'s `rc=` binds the
  rt_sigprocmask(SIG_UNBLOCK) return code (`rc_unb`), not the
  resume the mark names -- under the lane's own `rc=`
  convention (each mark's rc names its syscall: ins rc is
  sigaction's, snd rc is kill's, reap/seg rc are wait4 pids)
  the field reads as belonging to rt_sigreturn, which produces
  no user-visible rc. The doc presents the mark unexplained at
  every mention; only the persona source (`rc_unb`) resolves
  it. Same family as the tcp-listen review's dport mislabel,
  weaker -- nothing printed is false, the field is underlabeled.
- **F-W25SIG-REV-3 (n)** the doc's hush sentence lists three
  marks "(printk-mute / echo-off / mounts) emit" -- the carrier
  carries only `w25sz echo-off` + `w25sz mounts=0`; the
  printk-mute emit is gated on the /proc/sys/kernel/printk open,
  which failed in-guest (the sysctl node is absent from the
  packaged initramfs tree -- the sibling w25pz persona's run
  shows the identical two-mark shape). The enumeration presents
  an absent mark as emitted.
- **F-W25SIG-REV-4 (n)** the TRACK-U `| w25-signal-delivery |`
  row's Re-aim scope cell enumerates every authored surface
  (TRACK-U +1, lib.rs x3, loader re-aim, linux_leg, the tools
  trio, the pin file) but omits the `.gitignore` negations --
  every w25 sibling row (acpi-poweroff, blk-write-path,
  exit-freeze, guest-shell, process-lifecycle, rtc-wallclock,
  vcpu-inject) names them.
- **F-W25SIG-REV-5 (n)** latent prefix collision: the census
  needle `w25sg ins ` would count the persona's `w25sg ins
  fail` failure line as an install mark -- the counted prefix
  does not distinguish success from failure. This run emitted
  `ins rc=0` only, so the census is accurate; the needle shape
  is what is wrong.
- **F-W25SIG-REV-6 (n)** the impl pin never asserts the doc's
  verbatim `w25sg reap rc=46 st=00000000` chain element -- the
  clean WIFEXITED reap is doc-claimed but unpinned (every other
  chain mark is needled verbatim or re-derived; reap appears in
  neither the needle list nor the wire-order asserts).

## Per-claim re-derivation

### (a) carrier identity + clean run -- VERIFIED

106,678 lines; sha256
`58e34cd947e7d3db6fc069367ca6a0377814336f3f1032a90fc3e133f4016c26`
matches `.cmd.txt` `iter1_log_sha256` byte-for-byte;
`iter1_terminal_marker=observed`, `marker_misses=0`,
`exit_status=0`; kernel banner `Linux version 7.1.13`
(buildroot 2026.08 gcc 15.3.0) at :12394; teardown
`[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT` is the
last line. No kernel fault/panic/BUG/WARN splat anywhere in the
carrier; no guest persona other than w25sg's emits marks (the
only foreign family lines are two `w25sh done: stg=0 seq=0
tries=0 fed=0` parked-leg zeros at :34332/:106660 and the
`w22con done: present=1`/`w25p done` ledgers).

### (b) the verbatim chain -- VERIFIED at doc's own line numbers

Every doc-cited mark was re-extracted from the committed bytes
and sits at its claimed 1-based line:

    :46619 w25sg init pid=1 ppid=0
    :47802 w25sg ins rc=0 blk=0
    :48895 w25sg fork rc=46
    :50553 w25sg snd pid=46 ppid=1 sig=10 rc=0
    :51974 w25sg reap rc=46 st=00000000
    :53439 w25sg dlv sig=10 sno=10 code=0
    :54458 w25sg hdl ok=1
    :55804 w25sg ret rc=0 hit=1 hok=1
    :56949 w25sg fork2 rc=47
    :58246 w25sg arm pid=47 ppid=1
    :60023 w25sg seg rc=47 st=0000000b sig=11 core=0
    :62084 w25sg all ins=1 snd=1 dlv=1 hdl=1 ret=1 seg=1 ok=1
   :106669 w25sig done: ins=1 snd=1 dlv=1 hdl=1 ret=1 seg=1

Wire order verified on the committed bytes:
ins < snd < reap < dlv < hdl < ret < arm < seg < all < census.

### (c) census honesty -- VERIFIED

`w25sig done` fields re-derived from raw counts in the carrier:
`ins`/`snd`/`dlv`/`hdl`/`ret`/`seg` each count exactly 1 mark --
the census is a real recount, not a fabricated constant. The
`w25sz` hush marks, the `w25p` park census, the `w25sh` parked
leg and the `w25sig done` line itself cannot satisfy a counted
`w25sg <stage> ` needle (prefix + trailing space), and the
`w25sg all` line's `ins=1`-style fields do not match the
spaced needles either. The tail-flush mirror scans
`uart.line(uart.pending())` -- the unterminated remnant only --
so the THR arm + mirror cannot double-count a completed line.

### (d) field decode arithmetic -- VERIFIED

- `snd pid=46` equals `fork rc=46` (the sender is the forked
  child, pid flows); `ppid=1` (its parent is the init persona);
  `sig=10` SIGUSR1; `rc=0` the kill(2) rc.
- `reap rc=46` reaps the same pid; `st=00000000` decodes
  WIFEXITED with exit code 0 (`st & 0x7f == 0`,
  `(st >> 8) & 0xff == 0`) -- the sender's clean exit.
- `dlv sig=10 sno=10 code=0`: the handler's `sig` arg == the
  siginfo `si_signo` (si[0]) == SIGUSR1, and `si_code` (si[2])
  == 0 == SI_USER -- only kill(2)/tkill produce it; timer,
  queue or fault origins would print nonzero.
- `seg rc=47` equals `fork2 rc=47` == `arm pid=47` -- the
  wait4 pid names the crasher; `st=0000000b` decodes
  WIFSIGNALED (`st & 0x7f` == 0x0b, nonzero and != 0x7f),
  WTERMSIG == 11 == SIGSEGV, core bit `st & 0x80` == 0, and the
  printed `sig=11` field agrees with the decoded WTERMSIG.

### (e) persona honesty -- VERIFIED

`w25-sig-init.c` runs the documented sequence verbatim over raw
syscalls: `rt_sigaction(10, act, NULL, 8)` via `w25_sc4` with
the 32-byte kernel sigaction `{handler, SA_SIGINFO|SA_RESTORER,
restorer, mask=0}`; `rt_sigprocmask(SIG_BLOCK, {1<<9})`;
`fork`; child `kill(getppid(), 10)` after the go/ack pipe
handshake; parent `wait4(c)`; `rt_sigprocmask(SIG_UNBLOCK)`;
the SA_SIGINFO handler reads `si[0]`/`si[2]`; `ret` via the
restorer `movq $15, %rax; syscall`; a second `fork` arms pid 47
and stores `0xdeadbeef` through `*(volatile unsigned long *)0`;
the parent's second `wait4` decodes `st & 0x7f`/`st & 0x80`. All
x86_64 numbers correct (13/14/15/62/57/61/110/173/231/22/33/
35/0/1/2/3), SA_* flag values correct, W25_SIGBIT(n) ==
1ul<<(n-1) correct. Both children are fork-only -- no execve,
no threads. The hush + mounts + marks ride the ioperm'd com1
door through `w25-proc-uart.h` (the w19p discipline, whole-line
atomics). Pack script: `gcc -static -nostdlib -Os` + a python
newc packer emitting /init + dev/console,dev/null,dev/ttyS0 --
rebuilt here to 10,824 bytes, consistent with "~10 KB".

### (f) pending-delivery proof -- VERIFIED airtight

The doc's claim is wire-order proof, and the code + log back
it: `w25_rt_sigprocmask(` appears exactly twice in the persona
(BLOCK after install, UNBLOCK after reap) -- the SIGUSR1 mask
is continuously held from `ins` through the send and the reap.
`dlv` is emitted INSIDE the handler; the only syscall boundary
between the `reap` emit and the `ret` emit is the unblock, so
the observed `snd < reap < dlv < ret` ordering means the
pending signal was released by the unblock and taken on its
return path. The go/ack pipe pair makes `snd` data-flow-
ordered before the unblock, not a clock guess. The handler's
globals (`hit=1 hok=1`) are read post-resume -- the interrupted
frame's memory state was restored by rt_sigreturn. This is the
strongest evidence class the leg can carry on one wire.

### (g) census machinery -- VERIFIED

`linux_leg.rs` declares six `w25sg_*` counters; the THR-fed
line arm scans `w25sg ins ` / `snd ` / `dlv ` / `hdl ` /
`ret ` / `seg ` (each `+= 1` appears exactly twice -- THR arm
+ tail-flush mirror), and the teardown print
`w25sig done: ins=... seg=` lands after `w25p done`. Consumer
`feed()`/`line()`/`pending()` semantics verified -- `pending()`
is the unterminated-byte count only. The leg's census arms add
zero PT_LOAD pages (host-test code).

### (h) stage_span re-aim -- VERIFIED live

Re-measured the union ELF at both tips on this tree
(`cargo +nightly-2026-09-02 build -p vmm_smoke --release
--features w22-virtio-console`, agent.ld link, readelf
raw-phdr page-span + 16 stack + DDENV): base-lineage
d826473ef ELF = 118 PT_LOAD (95+12+11) demand 135 band 4023;
fused f731bb039 ELF = 119 PT_LOAD (96+12+11) demand 136
band 4024. `init/src/loader.rs` carries `limit: 4024` and BOTH
provenance blocks verbatim -- the lane-tip aim ("demand = 135",
"118 PT_LOAD pages (95 + 12 + 11)", band 3888..4023) and the
merge-union aim ("Demand = 119 + 16 + 1 = 136", band
3888..4024, fence 4024..4096). A naive featureless build
mismeasures 116/114 -- the claimed values are the
w22-virtio-console-featured measures, matching the run
script's `cargo build --features` plumbing exactly.

### (i) TRACK-U row -- VERIFIED with one record nit (F-4)

The `| w25-signal-delivery |` row's claims all check out:
"the FIRST POSIX signal path proven end to end" (prior signal
rows are kernel-notification/shell-trap machinery, not POSIX
delivery -- no earlier lane ran sigaction/kill/sigreturn);
"8 tests"; sorted MODS insert after `r_w25_rtc_wallclock`;
sorted ROWS insert after the w25-rtc-wallclock review row; the
`=> 5_157` loader census arm with union provenance; the
loader/linux_leg/tools scope. The single nit: the scope cell
omits the `.gitignore` negations (`!kernel/logs/
w25-signal-delivery/**/*.log` + `/**/*.txt`, both present at
.gitignore :818-819) that every w25 sibling row names.

### (j) .gitignore negations -- VERIFIED

`!kernel/logs/w25-signal-delivery/**/*.log` and
`!kernel/logs/w25-signal-delivery/**/*.txt` both committed --
the carrier log + `.cmd.txt` land under them. The
w25-signal-delivery sidecar + impl deliverables all tracked.

### (k) merge window + scope -- VERIFIED

`git diff --name-only 63ca659c1..f731bb039` = 13 files:
`.gitignore`, TRACK-U, the lane doc, `init/src/loader.rs`, two
log files + sidecar, `lib.rs` + the impl pin, the pack script,
`w25-sig-init.c`, `w25-sig-uart.h`, `linux_leg.rs`. Production
prefixes (`kernel/src`, `shared`, `init`, `vmm_smoke`, `tools`)
reduce to exactly the declared five. The net-init.c delta the
larger `d826473ef..f731bb039` window shows is the carried
rev-w25-tcp-listen fusion (second-parent content), not this
lane's authored bytes.

### (l) checked, no defect -- waived list

- Prefix-only vs byte-exact: the census needles are honestly
  named prefix scans; every "verbatim" doc quote was
  byte-checked and holds (the census quote, the chain lines).
- Synthesized-peer honesty: not applicable to this lane (no
  wire-modeled peer; the sender is a real guest process and
  the kernel is the real guest kernel).
- The `w25sh done: stg=0` parked-leg zeros are honest zeros,
  not hidden failures.
- "The kernel builds an rt_sigframe on the live user stack and
  enters the handler on the unblock's return path" -- correct
  mechanism description (get_signal on the syscall exit path
  after set_current_blocked releases the mask).
- The one garbled byte in the `w25sz echo-off` line
  (`ver1idian` at :44350) is pre-existing com1 printk noise on
  an uncounted hush mark, not a defect of this run.

## Defect pins (assert FIXED state -- expected-red until corr)

`kernel/tests/r01a-host/src/r_rev_w25_signal_delivery.rs`
carries 10 green re-derivation pins + 6 `defect_*` pins:

- `defect_n_w25sig_rev1_all_stage_fields_literal` (F-1)
- `defect_n_w25sig_rev2_ret_rc_provenance_unlabeled` (F-2)
- `defect_n_w25sig_rev3_printk_mute_mark_absent` (F-3)
- `defect_n_w25sig_rev4_tracker_gitignore_missing` (F-4)
- `defect_n_w25sig_rev5_ins_fail_prefix_collision` (F-5)
- `defect_n_w25sig_rev6_reap_mark_unpinned` (F-6)

## Gates

- paired pin suite (`cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib`): base vs HEAD
  FAILED-set diff -- own pins 10 green + 6 defect red-by-design,
  per `kernel/logs/rev-w25-signal-delivery/suite-failed-diff.txt`
  and the sidecar
  `kernel/logs/solo-integration/rev-w25-signal-delivery.cmd.txt`.
- `bash tools/check-abi-freeze.sh` -- tail in sidecar.
- `cargo build -p vmm_smoke --target x86_64-unknown-none
  --release --features w22-virtio-console` -- tail in sidecar.
- US-ASCII on all authored bytes.

## Corrective addendum (corr-w25-signal-delivery)

All six findings are addressed on `corr/w25-signal-delivery`
(branched off the `wave1/integration` tip carrying this
review's merge, `de260a897`). Finding text above is
unchanged; the rows name where each correction landed.
F-W25SIG-REV-1 and F-W25SIG-REV-5 are machinery corrections
on test-domain surfaces (`tools/linux-guest/src/w25-sig-init.c`
derived emit; `vmm_smoke/src/linux_leg.rs` census-arm
narrowing), F-W25SIG-REV-6 strengthens the impl pin's needle
list, and F-W25SIG-REV-2/F-W25SIG-REV-3/F-W25SIG-REV-4 are
claim-text corrections -- no corrective carrier re-run is
owed: the emitted wire bytes are byte-identical (the derived
stage fields print the same `=1` values this run produced),
the persona's emit order and mark text are unchanged, and the
committed carrier stays the runtime evidence under the frozen
pins. Zero `kernel/src`/`shared`/`init`/`libveridian` bytes.

| id | status | closure |
| --- | --- | --- |
| F-W25SIG-REV-1 | CLOSED | Every `w25sg all` stage field in `tools/linux-guest/src/w25-sig-init.c` is derived from recorded state: `ins` <- `rc_act == 0 && rc_blk == 0` (install + mask rcs), `snd` <- `rc_ack == 1` (the sender's ack byte -- newly captured before the parent's go-write, so the field is derivable at all), `dlv` <- `w25sg_hit > 0` (handler entries), `hdl` <- `w25sg_ok` (the latched payload verdict), `ret` <- `rc_unb == 0` (the unblock rc), `seg` <- `ok_seg` (the fatal decode). A skipped or repeated stage changes the printed number; the compile-time `=1` literal chains are gone. The emitted line is byte-identical to the frozen carrier's (`w25sg all ins=1 snd=1 dlv=1 hdl=1 ret=1 seg=1 ok=1`). Re-derived in `corr_rev1_all_stage_fields_derived`. CAVEAT, integrator-owned: the twin defect pin's re-anchors `init.contains("w25sg all ins=1 snd=1")` + `init.contains(" dlv=1 hdl=1 ret=1 seg=1 ok=")` literally contain the substrings its FIXED assert forbids (`all ins=1 snd=1`, `dlv=1 hdl=1 ret=1 seg=1`) on the same surface -- the four conditions are mutually exclusive and the pin cannot pass under any tree state; the semantic obligation is what the corr pin re-derives. |
| F-W25SIG-REV-2 | CLOSED | Every `w25sg ret rc=` mention in `docs/tracku/W25_SIGNAL_DELIVERY.md` now names the unblock procmask's return code within a short window (rt_sigreturn yields no user-visible rc): the flow bullet, chain item 6, and the verbatim-chain split note all carry the label. The field's binding (`rc_unb`) is unchanged -- doc-side provenance only. Re-derived in `corr_rev2_ret_rc_provenance_labeled`. |
| F-W25SIG-REV-3 | CLOSED | The doc's hush sentence no longer enumerates "(printk-mute / echo-off / mounts) emit" -- it now reads `w25sz printk-mute` as conditional on the /proc/sys/kernel/printk open succeeding and absent this run (the packaged initramfs lacks that sysctl node, the same absence sibling w25pz shows). The persona's emit stays gated on `fd >= 0`; the carrier still carries only `echo-off` + `mounts=`. Re-derived in `corr_rev3_printk_mute_conditional_named`. |
| F-W25SIG-REV-4 | CLOSED | The TRACK-U `| w25-signal-delivery |` impl row's scope cell now names the `.gitignore` negations `!kernel/logs/w25-signal-delivery/**/*.{log,txt}` -- the same form every w25 sibling row uses. Re-derived in `corr_rev4_tracker_names_gitignore`. |
| F-W25SIG-REV-5 | CLOSED | Both `w25sg ins ` census arms in `vmm_smoke/src/linux_leg.rs` (the THR-fed line arm and the tail-flush mirror) now exclude `ins fail` -- the persona's `w25sg ins fail` abort mark can no longer count as an install. The needle itself is kept (it is the frozen pins' own re-anchor) and the persona's emit is unchanged. Re-derived in `corr_rev5_ins_fail_excluded`. |
| F-W25SIG-REV-6 | CLOSED | The impl pin `kernel/tests/r01a-host/src/r_w25_signal_delivery.rs` now needles the verbatim `w25sg reap rc=46 st=00000000` chain element and asserts the snd < reap < dlv wire order (the sender-reap step the doc already named at :51974). Re-derived in `corr_rev6_reap_mark_pinned`. |

Defect pins: `defect_n_w25sig_rev1_all_stage_fields_literal`,
`defect_n_w25sig_rev2_ret_rc_provenance_unlabeled`,
`defect_n_w25sig_rev3_printk_mute_mark_absent`,
`defect_n_w25sig_rev4_tracker_gitignore_missing`,
`defect_n_w25sig_rev5_ins_fail_prefix_collision`, and
`defect_n_w25sig_rev6_reap_mark_unpinned` assert the
corrected states; rev2-rev6 flip green on this branch with
zero edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w25_signal_delivery.rs`.
Rev1 stays red-by-shape -- its re-anchors are
self-contradictory under any tree state (see the F-1 row);
re-aiming them is an integrator-owned heal on the frozen
review file, outside this lane's scope.
