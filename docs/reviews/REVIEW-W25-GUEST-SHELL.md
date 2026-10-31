# REVIEW: w25-guest-shell -- hostile independent re-derivation

Lane `rev-w25-guest-shell` (branch `rev/w25-guest-shell`).
Subject: `w25-guest-shell` merged on `wave1/integration` at
`d564b89cd` (merge parents `f1337f17b`/`1d201921b`; the impl
lane branched off `8c6b04b55`, lane tip `1d201921b`,
`w25-guest-shell: x2`), with two post-merge integrator heals at
`fbc4a44f1` (orphaned `|||||||` diff3-marker block removed from
`init/src/loader.rs` -- keeps the single 4022 limit) and
`848337d65` (`expected_count("init/src/loader.rs")` re-aimed
5_118 -> 5_127, live recount). Lane tip `848337d65` -- this
review's worktree HEAD.

Doc `docs/tracku/W25_GUEST_SHELL.md` (92 lines); evidence under
`kernel/logs/w25-guest-shell/` -- canonical
`carrier-release.host-smp1-m768.log` (sha256
`13de607627a02f71928bbe0a0b6a00e481532e4b01765ea8159d1d5838b7cffa`,
56,633 lines; matches the committed `.cmd.txt`
`iter1_log_sha256`),
`carrier-release.host-smp1-m768.ok-no-hvc-census.log` (56,663
lines, sha256
`32ff615b58cdffdc31ba2bf4f76f6a237820026592b55aed578a37589e317ce5`),
and `carrier-release.host-smp1-m768.denied-stage134.log` (226
lines, sha256
`a5cfc1fa9a44c7fe0303d3e4e3e81700e71e296caa6ec582191e6bef7a4e90ff`;
both alternate logs carry their sha256s in the lane sidecar, no
`.cmd.txt` siblings). Impl pin
`kernel/tests/r01a-host/src/r_w25_guest_shell.rs` (313 lines, 7
tests). Merge first-parent diff `d564b89cd^1..d564b89cd`:
`.gitignore`, `TRACK-U-NATIVE-USERLAND.md`, the lane doc,
`init/src/loader.rs` (stage_span re-aim only), the two sidecar
records, the three logs, `kernel/tests/r01a-host/src/lib.rs`,
the impl pin, `tools/linux-guest/pack-w25-guest-shell-initramfs.sh`,
`tools/linux-guest/src/w25-shell-init.c`, and
`vmm_smoke/src/linux_leg.rs` -- zero `kernel/src`/`shared`/
`libveridian`/`virtio/console.rs` bytes, as claimed ("no console
bytes are faked"). Heals touch `init/src/loader.rs` +
`lib.rs` only.

Basis: independent re-derivation from the committed log bytes,
the merged `vmm_smoke` sources (`vmm_smoke/src/linux_leg.rs`
feed/sink/census code, `vmm_smoke/src/virtio/console.rs`
`push_rx`/`service_rx`/`service_tx`), the persona C source +
pack script, `init/src/loader.rs`, and busybox getty/login
semantics -- never the lane doc's own narration. Every logged
line quoted here was extracted from the committed log bytes;
every census figure was re-counted or re-summed from the raw
transcript.

## VERDICT: SOUND -- 0 critical / 0 major / 0 minor / 3 notes

Every substantive claim re-derives byte-exact: the session
transcript is verbatim on the wire (banner -> fused
`veridian-ldd login: root` -> `# ` prompts -> `uid=0(root)
gid=0(root)` -> uname banner -> `w25sh-shell-ok` -> `# poweroff
-f` -> S5 door), the RX bytes provably crossed the real virtio
RX virtqueue (`service_rx` pops posted chains, validates
writable descriptors, `mem.copy_in`s staged bytes to guest GPA,
completes the used ring + irq; `rxb=109` = 60 staged + 49 fed,
`used=133` = `txc=127` + `rxc=6` exactly), the feed provably
follows observed output (the `tail[128]` window is written only
in `emit()` from guest TX bytes and the `mark` freshness gate
early-returns when `sink.txb == feed.mark`), the controlling-tty
claim holds (zero `can't access tty`, zero `Password:`, zero
`Login incorrect` anywhere in 56,633 lines, and `# `+`uid=0`
output cannot be injected through the input door), the drain is
honest (`w22 rx head=0 bytes=60`, all 60 staged bytes
ldisc-echoed on the wire, the persona's own hvc0 census
`drain n=60 lines=3`, `rxpend=0` at teardown, `tries=1`), and
the exit rode the S5 path (`w25 slp sts wr v=0x80` wake-status
clear + `w25 slp ctl wr v=0x0` + `w25 s5 door wr v=0x34 typ=5`
on the 0xB008 extended-sleep port, `slp_en=1 slp_typ=5
s5_exits=8159` at teardown, `exiting; teardown via
SYS_PROCESS_EXIT`).

The refutation pass turns up three notes, all narration/record
class -- none touches a claimed mechanism:

- **F-W25GS-REV-1 (n)**: the TRACK-U `| w25-guest-shell |` row's
  feed-transcript cite reads "`w25sh feed stg=1 n=5`" and
  "`stg=3 seq=1..4`". The committed log prints `w25sh feed stg=1
  seq=0 n=5` (:53300) and the seq=4 send prints at `stg=4 seq=4
  n=12` (:54475) -- the stage-3 ladder covers seq=1..3 only; a
  `stg=3 seq=4` print never occurred. The lane's own sidecar
  states it correctly (`stg=1 seq=0 n=5`, `stg=3 seq=1..3`).
  FIXED: the row cites the fields faithfully.
- **F-W25GS-REV-2 (n)**: the lane doc narrows the feed's
  doorbell trigger -- "Runs after each serviced-exit and
  doorbell `service_tx` and on the park polls" (:66-68). The
  doorbell arm runs `w25_sh_step` unconditionally after EITHER
  queue's dispatch (the q=0 `service_rx` kick included,
  linux_leg.rs :14383); the sidecar states it correctly ("step
  at serviced-exit, doorbell, and park polls"). FIXED: name the
  full trigger set (or drop the queue name).
- **F-W25GS-REV-3 (n)**: the doc (:90-91) names the `w25 s5
  door wr` line a "commit". The print records the door WRITE
  observation (`wr v=0x34 typ=5`); the commit evidence proper is
  `slp_en=1 slp_typ=5` at teardown. FIXED: name the door-write
  record (or cite the census fields).

## A. Session transcript on the wire -- VERIFIED VERBATIM

Re-derived chain, all from the committed carrier:

- :53286 `[VMM][hvc0] VeridianOS LDD guest` -- the issue banner.
- :53300 `[vmm_smoke] w25sh feed stg=1 seq=0 n=5` -- the feed's
  username push fired AFTER the `veridian-ldd login: ` prompt
  was in the tail (the prompt bytes sit unflushed in the sink's
  line buffer until the echo's newline; the wire-time order
  prompt-then-input is proven by the fused line below).
- :53343 `[VMM][hvc0] veridian-ldd login: root` -- getty's
  prompt and the echoed username fused on one flushed line
  (ldisc echo of the fed bytes; getty echoes input on hvc0).
- :53840 `w25sh feed stg=3 seq=1 n=3` -> :53885 `[VMM][hvc0] #
  id` -> :54025 `[VMM][hvc0] uid=0(root) gid=0(root)
  groups=0(root),10(wheel)`.
- :54042 `w25sh feed stg=3 seq=2 n=9` -> :54149 `[VMM][hvc0] #
  uname -a` -> :54283 `[VMM][hvc0] Linux veridian-ldd 7.1.13 #1
  SMP PREEMPT_DYNAMIC Fri Sep  4 15:16:40 UTC 2026 x86_64
  GNU/Linux`.
- :54300 `w25sh feed stg=3 seq=3 n=20` -> :54436 `[VMM][hvc0] #
  echo w25sh-shell-ok` -> :54467 `[VMM][hvc0] w25sh-shell-ok`.
- :54475 `w25sh feed stg=4 seq=4 n=12` -> :54565 `[VMM][hvc0] #
  poweroff -f` -> :56579 `[vmm_smoke] w25 s5 door wr v=0x34
  typ=5 @exits=8159`.
- :56610-2 teardown: `w22con done: present=1 st=0 bell=2 txk=1
  rxk=1 txc=127 txb=367 rxc=6 rxb=109 used=133 rxst=26 rxpend=0
  lines=14 serr=0 nrst=0` + `w24hvc0 done: cmdst=34` + `w25sh
  done: stg=4 seq=4 tries=1 fed=49`; the log ends `exiting;
  teardown via SYS_PROCESS_EXIT` (:56633 is the last line).

Every `# ` prompt is fused with its command echo (the guest's
own line discipline), every answer is a separate flushed line --
the prompt+echo+answer shape the doc describes. `uid=0(root)`
and the uname banner are byte-verbatim. The 49 fed bytes
decompose exactly: `root\n`=5 + `id\n`=3 + `uname -a\n`=9 +
`echo w25sh-shell-ok\n`=20 + `poweroff -f\n`=12.

## B. RX path -- a real virtqueue crossing, not a fabricated feed

`push_rx` (virtio/console.rs :325) only STAGES bytes into the
device's `rx_pending` FIFO (partial staging refused with
`RxPendingFull`). The crossing is `service_rx` (:365): it pops
a real posted chain off the guest's rxq, validates each
descriptor writable, `mem.copy_in`s the staged bytes into the
guest GPA, completes the used chain and raises the irq. The
census arithmetic proves the bytes rode it:

- `rxb=109` = 60 staged legacy bytes (26 greeting + 34 w24
  script) + 49 session bytes (`fed=49`) -- byte-exact.
- `rxc=6` = 1 drain chain (the 60-byte staged blob, `w22 rx
  head=0 bytes=60` :42114) + 5 session chains (one per feed
  push -- `fed=49` across exactly 5 `w25sh feed` prints).
- `used=133` = `txc=127` + `rxc=6` -- every used-ring entry is
  accounted for by a TX completion or an RX completion; nothing
  slipped through a side path.
- `rxpend=0` at teardown -- no staged byte went unserved.
- `w22 rx head=0 bytes=60` is the bound-16 service log's only
  rx-head print: the shared `w22_svc_log` budget was consumed
  exactly by 1 rx-head + 2 bell + 13 tx-head lines (the ldisc
  1-byte echoes) before the session chains ran -- the print
  gap is disclosed by the bound, not a missing service.

A fabricated feed would leave `rxb`/`rxc`/`used`/`rxpend`
inconsistent; all four fields cross-check exactly.

## C. Feed direction -- input follows observed output

The `tail[128]` window (linux_leg.rs :8646) is written only in
`emit()` (:8690), which runs exclusively on guest TX bytes via
`service_tx`; `tail_has`/`tail_ends` (:8670/:8682) read that
window. No path writes the tail from a `push_rx`. The freshness
gate (:8882) early-returns when `sink.txb == feed.mark` -- every
push requires the sink's TX byte count to have advanced since
the last push, i.e. every input is keyed on output observed
after the previous input. Wire-side confirmation: each `w25sh
feed` print is immediately preceded by the fresh trigger text
(`login:`/`# `) and each pushed line's echo lands on the wire
right after (e.g. push :53300 -> fused echo :53343). The
username-wins-once result (`tries=1`) further proves the ladder
saw the real first `login:` -- a misfire would have re-sent and
printed `Login incorrect`.

## D. Controlling-tty -- VERIFIED

The doc's discriminator against w24's `dup2` session is honest:
the w24 carrier itself carries `[VMM][hvc0] sh: can't access
tty; job control turned off` (:87455 of
`kernel/logs/w24-hvc0-input/carrier-release.host-smp1-m768.log`),
while this carrier has ZERO occurrences of `can't access tty`,
`Password:`, or `Login incorrect`. The `# ` prompt + `uid=0`
output are producible only by getty->login->sh owning hvc0 as
controlling tty (the `login:` prompt emits via the getty/login
path, `/bin/sh` prints `# ` because stdin is a tty it controls,
and `id`'s `uid=0(root) gid=0(root) groups=0(root),10(wheel)`
is /bin/id's own output -- none of it can be injected through
`push_rx`, which lands bytes in the tty's input queue, not on
the wire). `groups=...10(wheel)` is busybox's own `id` format
for the stock buildroot /etc/group -- a second unforgeable
detail. Guest cmdline (:17365) carries `console=ttyS0` only --
/dev/console is the UART, so the session on hvc0 is a second,
real controlling-tty path, not the boot console.

## E. Drain honesty -- VERIFIED

`w22 rx head=0 bytes=60` (:42114) is the persona's bounded
open+drain consuming exactly one posted chain. All three staged
lines appear as ldisc echoes on the wire -- `w22-con-rx
e2e-mark-0x022` (:48205), `echo w24hvc0-ok` (:48302), `cat
/proc/version` (:48658) -- i.e. the staged input echoed but
never executed (no `w24hvc0-ok` output line exists; the persona
drained the script as input text, exactly as claimed). The
persona's own census `w25 shellinit drain n=60 lines=3` was
emitted on hvc0 itself (:51561) -- the canonical wire carries it
verbatim -- while its `mark()` twin rode COM1+/dev/console and
shows on `[guest]` byte-interleaved (:51542), the garble the
sidecar honestly names. The drain bound (`600 x 100ms`, `lines
< 3`, `quiet >= 20`) is real code (:129-143 of the persona
source), not a fixed sleep. `rxpend=0` + `tries=1` close it:
nothing staged survived to corrupt getty's username read.

## F. S5 exit path -- VERIFIED

The `poweroff -f` syscall walked the real ACPICA extended-sleep
door: `w25 slp sts wr v=0x80` (:56572, the WAKE_STATUS clear),
`w25 slp ctl wr v=0x0` (:56573), then `w25 s5 door wr v=0x34
typ=5 @exits=8159` (:56579) -- `0x34 = (SLP_TYP 5 << 2) |
SLP_EN 0x20` on the 0xB008 port, the `acpi_hw_extended_sleep`
write shape. Teardown records `xslp_w=2 slp_en=1 slp_typ=5
s5_exits=8159` (:56618) -- the two control-port writes plus the
decided type, and `s5_exits` equals the door's own exit number.
The process ended `exiting; teardown via SYS_PROCESS_EXIT` --
the clean park, not a timeout kill.

## G. Census fields vs print sites -- VERIFIED EXACT

`w25sh done:` prints `stg/seq/tries/fed` from the W25ShFeed
ledger (:8946) and exists at all three `w22con_done` sites --
halt (:14461), park (:16003), closing (:16581) -- matching the
doc's census-site claim. The `w22con done` fields re-derive:
`txc=127 txb=367` is byte-exact (each logged `[VMM][hvc0]`
line's content = guest `text` + `\r` + the door's `\n`->`\r\n`
translation `\r`; summing the 14 logged contents plus the 3
staged-byte echoes reproduces 367 exactly, and
`lines=14` equals the count of `[VMM][hvc0]` lines in the log);
`used=133`, `rxb=109`, `rxc=6`, `rxpend=0` cross-check per
section B; `bell=2` = the two q=0/q=1 notify prints; `serr=0`,
`nrst=0` honest zeros. The early halt census (:37495-7) prints
`rxst=26 rxpend=60 lines=0 ... stg=0 seq=0 tries=0 fed=0` --
a pre-session snapshot, consistent (60 staged, none yet
drained or fed).

## H. Guest image swap -- VERIFIED

`pack-w25-guest-shell-initramfs.sh` does a python newc-cpio
member-level swap: `/init` and `/etc/inittab` are replaced;
every other member (busybox, dev nodes, passwd/shadow, issue,
hostname) rides through byte-verbatim. The packed inittab is
verbatim `hvc0::respawn:/sbin/getty -L hvc0 0 vt100` plus
sysinit hostname / shutdown umount / ctrlaltdel reboot lines --
the hvc0 getty is required because CMDLINE carries
`console=ttyS0` only (stock would bind the UART). Root's shadow
field is empty upstream (no password demand -- consistent with
zero `Password:` on the wire) and no `/etc/securetty` ships.
The persona (`w25-shell-init.c`) mounts
devtmpfs/proc/sysfs/tmpfs/devpts, mknods hvc0 (229,0) as a
fallback, opens `O_RDWR|O_NOCTTY|O_NONBLOCK` bounded
600x100ms, drains byte-wise (`lines<3`, `quiet>=20`,
`tries<600`), emits the drain census on BOTH the serial door
(`mark()`, byte-interleaved) and hvc0 itself, closes the port,
and `execl("/sbin/init")` -- no `dup2`, so init/getty own their
own stdio. The persona's own comments say exactly this.

## I. Feature gating -- VERIFIED

Every new leg symbol is `w22-virtio-console`-gated:
`W25_SH_{USER,PASS,SCRIPT}` consts (:8610-24), the `tail`
field + helpers + `emit` write path, `W25ShFeed`/`w25_sh_step`/
`w25sh_done`, the `con_feed` Params field (:1285), the
`w25_sh_feed` local (:9944), and all three step callsites sit
inside `#[cfg(feature = "w22-virtio-console")]` regions
(the serviced-exit arm is inside the cfg'd block at :11874+;
the doorbell step at :14383 runs inside the cfg'd dispatch;
the park poll at :1582+ likewise). Feature-off builds drop the
whole feed -- "the feature-off build is unchanged" holds
structurally; the sidecar records `cargo check` PASS in both
directions.

## J. Evidence provenance -- VERIFIED

- Carrier `.cmd.txt`: `iter1_log_sha256` == live sha256 of the
  committed log; `iter1_terminal_marker=observed`;
  `exit_status=0`; `marker_misses=0`. The
  `timestamp_start`==`timestamp_end` shape is the runner's
  convention (identical across sibling `.cmd.txt` files).
- `denied-stage134.log` (226 lines): the live loader denial at
  :216 -- `[loader] staging demand 134 exceeds declared span
  3888..4021; denied` -- the verbatim line the sidecar quotes;
  sha256 matches the sidecar's record. Its `.cmd.txt` sibling
  is absent but the sha is recorded in the lane sidecar -- the
  F-W25RTC-REV-4/F-W25PL-REV-7 precedent's fix, already applied.
- `ok-no-hvc-census.log` (56,663 lines): the same session
  proven before the persona's hvc0 census emit existed -- 13
  `[VMM][hvc0]` lines (no `drain n=60` emit), census `txc=125
  txb=333 used=131 lines=13`; the deltas (-1 line / -34 txb /
  -2 txc) are exactly the census emit's own footprint. Sha256
  matches the sidecar's record.
- `init/src/loader.rs` carries the post-heal stage_span `base:
  3888, limit: 4022` and is exactly 5,127 lines -- the heal
  arm's re-aim (5_118 -> 5_127) is the live count.

## Checked and waived

- The fused `veridian-ldd login: root` line: not a fabrication
  -- getty's ldisc echoes fed bytes on the same line as its own
  unflushed prompt; the flush is one write. Wire-time order is
  proven by the feed print preceding the flush.
- `w25sh feed` prints are `[vmm_smoke]` host-side lines, not
  `[VMM][hvc0]` guest lines -- correctly attributed.
- `st=1` (device ACKNOWLEDGE) at the early halt census vs
  `st=0` at teardown: consistent with the device-status byte
  reset across the S5 teardown; neither is claimed.
- `rxst=26` counts the w22 greeting staging only (the w24
  script staging is the `cmdst=34` ledger) -- consistent with
  `rxpend=60` = 26+34 queued at the halt census.
- The `w22 rx head` bound-16 print budget consumed by
  1 rx + 2 bell + 13 tx-head lines before session chains --
  disclosed bound behavior, not missing service (rxc=6 census
  proves the chains ran).
- `xslp_w=2` = the `ctl wr v=0x0` + `door wr v=0x34` writes;
  `sts wr v=0x80` is the status register, not counted in
  `xslp_w` -- consistent.
- The `Password:` arm of the ladder is armed-but-unfired by
  design (empty root shadow); the code exists and the arm
  correctly never fired.
- The `ok-no-hvc-census` intermediate log's session output is
  byte-identical modulo the census emit -- deterministic
  emulation, honestly disclosed as the pre-census run.
- `.gitignore`/`lib.rs` admits in the merge diff are the
  lane's own bookkeeping; heals fbc4a44f1+848337d65 are
  integrator-owned loader/lib repairs, zero product bytes.

## Findings census

| id | class | finding | defect pin |
|----|-------|---------|------------|
| F-W25GS-REV-1 | n | TRACK-U `| w25-guest-shell |` row's feed-transcript cite drops `seq=0` (`stg=1 n=5`) and asserts a `stg=3 seq=4` print that never occurred (seq=4 prints at `stg=4`); the sidecar states it correctly | `defect_n_w25gs_rev1_tracku_feed_transcript` |
| F-W25GS-REV-2 | n | lane doc narrows the step's doorbell trigger to `service_tx`; the code steps after EITHER doorbell queue dispatch (q=0 `service_rx` included) | `defect_n_w25gs_rev2_doorbell_trigger` |
| F-W25GS-REV-3 | n | doc names the `w25 s5 door wr` record a "commit"; it is the door-write observation -- the commit evidence is `slp_en=1 slp_typ=5` at teardown | `defect_n_w25gs_rev3_s5_commit_wording` |

c=0 M=0 m=0 n=3 --> verdict SOUND.

Defect pins: `defect_n_w25gs_rev1_tracku_feed_transcript`,
`defect_n_w25gs_rev2_doorbell_trigger`, and
`defect_n_w25gs_rev3_s5_commit_wording` assert the FIXED states
and stay expected-red until a corr lane heals the row/doc
surfaces.
