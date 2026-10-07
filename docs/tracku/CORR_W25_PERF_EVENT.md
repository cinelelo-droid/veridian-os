# CORR-W25-PERF-EVENT -- corrective leg of `review/w25-perf-event`

Branch `corr/w25-perf-event` off `origin/wave1/integration` tip
`33f451b28` -- the tip carrying this review's own merge (`33f451b28`),
so no fuse was needed; the review verdict is REVISE -- 0C/0M/0m/7nn
(`docs/tracku/reviews/w25-perf-event.md`). All seven findings are
record-surface falsifications -- nothing in the measured contract was
falsified: the 22 `w25pe` marks at their recorded offsets, the `pe=13
ioc=5 rd=5` ledger, the armed `limit: 4091`, and the sha-exact
`4ae386ad..` union ELF all stand verbatim on the committed carrier
`kernel/logs/w25-perf-event/carrier-release.host-smp1-m768.log`. The
defect pins (`defect_n_w25pe_rev*` in
`kernel/tests/r01a-host/src/r_rev_w25_perf_event.rs`) stand VERBATIM and
flip green by the real fixes below; the review doc's findings stand
verbatim and close via the append-only
`## Corrective addendum (corr-w25-perf-event)` section.

Dispatch note: the dispatched brief file
`/home/ubuntu/brief_corr_w25_perf_event.txt` is absent on this box
(lives on the parent session's VM). Per convention the dispatch message
is the authoritative spec; this contract was reconstructed from the
dispatch + the review doc's FIXED clauses + the frozen defect pins +
the merged sibling corr shape (CORR_W25_RSEQ.md et al), and is noted
here + in the sidecar + PR.

## Findings closed

### F-W25PE-REV-1 (nn) -- CLOSED: `typ` records the armed `0xdeadbeef`

`docs/tracku/W25_PERF_EVENT.md` (:53) and the impl sidecar (:117)
recorded "attr.type 0x7fffffff misses the PMU idr". The persona arms
`0xdeadbeef` (`w25-perf-event-init.c` :278; the door header comment
:24). Same door either way -- idr miss -> -ENOENT, wire `typ rc=-2`
:35775 unaffected -- but the recorded literal was wrong.

Fix: both surfaces now name `0xdeadbeef`.

### F-W25PE-REV-2 (nn) -- CLOSED: `gfb` records `group_fd 9999`

The doc (:58) and the sidecar (:123) recorded `group_fd 77`; the
persona passes `9999` (`w25pe_pe(w25pe_attr, 0, -1, 9999, 0)` :335).
Same door, same -9 on the wire (`gfb rc=-9` :39455).

Fix: both surfaces now name `9999`.

### F-W25PE-REV-3 (nn) -- CLOSED: the phantom bad-descriptor ioctl retracted

The doc (:66-68), the sidecar (:135-137), and the `| w25-perf-event |`
TRACK-U row all described "a bad-fd ioctl -> -EBADF folded into the
same stage's own checked calls". The persona issues exactly five
ioctls -- `PERF_EVENT_IOC_ID` (idr), the bogus `0x2460` (ioc),
ENABLE (ena), DISABLE (dis), RESET (rst) -- matching the wire's
`ioc=5` (:53329 + census). A folded sixth would have read ioc=6. The
host probe's extra `iocg rc=-9` is a probe-only call that never shipped
in the persona.

Fix: all three surfaces retract the phantom call and attribute the
extra bad-descriptor ioctl to the probe where it lives.

### F-W25PE-REV-4 (nn) -- CLOSED: pe=13 names `cex`, the invented grp call dropped

The doc (:85-89), the sidecar (:157-158), and the impl pin's own `//`
comment (:283-287) decomposed pe=13 as "szl szb typ flg pcc cpb gfb gnp
swn opn + grp leader/child/straggler". There is no straggler open in
the persona: the 13th `w25pe_pe(` call is `cex`'s PERF_FLAG_FD_CLOEXEC
open at init.c:427 -- a stage every record's wire-order listing prints
(`cex fd=4 cx=1` :45363) but the call ledgers never named.

Fix: the doc + sidecar + impl-pin comment now name cex and drop the
invented third grp call.

### F-W25PE-REV-5 (nn) -- CLOSED: the pin count reads 8

The doc (:153) and the TRACK-U row recorded "9 tests"; the committed
`r_w25_perf_event.rs` carries 8 `#[test]` fns (the lane's own sidecar
always said 8). F-W25BWP-REV-4 class.

Fix: both surfaces record 8.

### F-W25PE-REV-6 (nn) -- CLOSED: `mmp` names the main fd

The sidecar (:159-160) recorded "mmap(9 pages ...) on the leader fd".
The code mmaps the MAIN fd (`w25_mmap(0, W25PE_MMAP_PAGES*4096, 3,
0x01, fd, 0)` :565) after the grp leader `gl` was already closed
in-stage (:538); the lane doc was already right ("on the counter fd"
:81).

Fix: the sidecar now names the main fd and notes the leader's in-stage
close.

### F-W25PE-REV-7 (nn) -- CLOSED: the stage_span clause records the true measure

The loader clause (`init/src/loader.rs` mega-line), the doc (:147-149),
the sidecar (:188-194), and the TRACK-U row all recorded "186 PT_LOAD
pages (157+18+11) = demand 203" plus a "second LOAD 17 -> 18" growth.
The ELF is sha-byte-exact (`4ae386ad..` reproduced on `1a721ca83`), but
under elf_load_pages' own per-segment arithmetic
(align_up(vaddr+memsz) - align_down(vaddr)) the byte-identical binary
measures **185 (157+17+11) = demand 202**: the second LOAD grew +320
bytes inside its existing 17-page span (17 -> 17), and the real growth
is the first LOAD's +2 (155 -> 157). The armed `limit: 4091` is one
slot above the true minimum 4090 -- inside fence headroom 4091..4096,
still strictly over-covering the real demand, so the production byte is
safe; only the derivation record was falsified. Mirror-image of
F-W25FA-REV-1 (critical there because it under-armed).

Fix: the loader clause's own record is corrected in place and a
`/* heal (corr-w25-perf-event, F-7) */` clause is grafted onto the same
mega-line recording the true measure + the over-measure disclosure; the
armed cell `limit: 4091` is NOT re-armed and no second `limit:` was
added. The doc, the sidecar (both the FEATURED-ELF block and the
ordering paragraph's "demand 203" mention), the TRACK-U impl row, and
the impl pin's `stage_span_reaimed` assert (tagged
`/* Re-aim (corr-w25-perf-event, F-7) */`) all record the true
measure.

## Discipline kept

- Record surfaces only: the doc, the impl sidecar, the `|
  w25-perf-event |` TRACK-U row, the loader mega-line comment clause,
  and the impl pin (`//` comment + one tagged assert re-aim). ZERO
  kernel/src/shared/libveridian/vmm_smoke/pm bytes; the only init/
  delta is the loader.rs comment clause (the armed literal `limit:
  4091` unchanged, never duplicated).
- Review doc findings verbatim; the corrective addendum is append-only.
  Review pin file `r_rev_w25_perf_event.rs` byte-identical; the frozen
  carrier pair, the rev sidecar, and `kernel/logs/rev-w25-perf-event/`
  byte-identical.
- The defect pins assert the healed states; all seven flip green in the
  paired base-vs-head comm (evidence under
  `kernel/logs/corr-w25-perf-event/`).
- Corr pin `kernel/tests/r01a-host/src/r_corr_w25_perf_event.rs`
  re-derives each healed state host-side (premise re-read on the
  committed carrier/persona + healed surfaces), verifies the defect
  pins + finding ids stand verbatim, guards the declared scope, and
  checks this lane's own bookkeeping.
- lib.rs x3 admits: sorted MODS `r_corr_w25_perf_event` between
  `r_corr_w25_netlink_route`/`r_corr_w25_posix_mq`, ROWS
  `| w25-perf-event-corr |` pair-adjacent between `| w25-perf-event |`
  and `| w25-perf-event-rev |`, `pub mod r_corr_w25_perf_event;` at END
  with the lane comment block.
- TRACK-U +1 END row `| w25-perf-event-corr |`; `.gitignore` +2
  negations `!kernel/logs/corr-w25-perf-event/**/*.{log,txt}`.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=<isolated> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` paired base-vs-head
  FAILED comm diff: the seven `defect_n_w25pe_rev*` pins flip green
  (base-only); head-only reds are the sanctioned sibling-scope cascade
  classes; own `r_corr_w25_perf_event::*` pins green -- verbatim in
  `kernel/logs/solo-integration/corr-w25-perf-event.cmd.txt`.
- `bash tools/check-abi-freeze.sh` -- record surfaces carry no ABI
  bytes.
- `rustfmt --edition 2021` on the authored pin file only (never cargo
  fmt).
- US-ASCII: every authored/appended surface scans clean (pin file, corr
  doc, sidecar, review addendum, lane doc, lane sidecar; TRACKER +
  lib.rs + .gitignore added lines all ASCII).
