# REVIEW W25-BLK-WRITE-PATH -- hostile independent review of
#   feat/w25-blk-write-path merged @68a5f5ce6 onto wave1/integration

Lane `rev-w25-blk-write-path` (branch `rev/w25-blk-write-path`
cut at `origin/wave1-integration` tip `68a5f5ce6` -- the impl
merge itself; merge P1 `ee44fefe5`, P2 = impl tip `cf88d0cc1`;
impl lane's own base / branch point `3553b3468`; impl commits
`6202c9d46`, `f83d8ad46`, `cf88d0cc1`).

Under review: TRACK-U row `| w25-blk-write-path |` (:1172),
`docs/tracku/W25_BLK_WRITE_PATH.md` (176 lines), evidence
`kernel/logs/w25-blk-write-path/` (canonical
`carrier-release.host-smp1-m768.log`, sha256
`2c33001466336cedf3a8ad9f0ad9e77a94c991283212240574bca5060a297925`,
132,159 lines -- byte-exact vs the committed `.cmd.txt`),
`kernel/tests/r01a-host/src/r_w25_blk_write_path.rs` (8
`#[test]` fns), the `vmm_smoke/src/linux_leg.rs` w25 census
delta (`W25_WIN_LO=64`/`HI=72`, `w25_pattern_byte`,
`w25_pattern_sector`, the `w25 done` print), and the
`init/src/loader.rs` stage_span re-aim (`4018 -> 4020`).

Basis: every claim below was re-derived verbatim from the
committed carrier and merged source; line numbers are 1-based
as cited by the lane.

## VERDICT: REVISE -- 0 critical / 0 major / 1 minor / 4 notes

The mechanism survives every REFUSE probe: the write DID reach
the image-backed frames (teardown writeback dumps all 8
diverged sectors verbatim and only those 8), the status byte
is honest (`S_OK` is written only on backend success; the
`fail()` latch that would serve `IOERR`/`NEEDS_RESET` is never
taken on this run), the read-back is a true re-read through
the device (per-sector `backend.read` of the same live frames,
`O_DIRECT` guest-side, shifted window defeats a same-offset
echo), and every malformed descriptor-chain shape lands on a
named routed error -- nothing silently wrong. What fails is
bookkeeping, not evidence: the lane's novelty premise is
falsified by the merged w21-blk-write record on five carrying
surfaces (m), and the sidecar/TRACK-U carry four
citation-level misquotes (n). Every log line the lane doc
cites resolves byte-exact.

### Claim 1 -- carrier identity: the committed log is the
###          artifact under review -- VERIFIED

* Live sha256 of `carrier-release.host-smp1-m768.log` =
  `2c33001466336cedf3a8ad9f0ad9e77a94c991283212240574bca5060a297925`,
  132,159 lines -- matches `iter1_log_sha256` in the committed
  `.cmd.txt`, which also records `iter1_terminal_marker=
  observed`, `marker_misses=0`, `exit_status=0`; the sidecar
  carries the same sha + count.
* Terminal state honest: `w25 blkinit done ok=1` (:87476),
  `w15 post-userspace bound: 8192 kernel exits` (:132015),
  `exiting; teardown via SYS_PROCESS_EXIT` (:132159).

### Claim 2 -- the REQ_OUT chain is a real guest write, served
###          before pwrite returned -- VERIFIED

* Ordering chain, all cites verified verbatim: `:72698 pre
  sec=64 n=4096 rc=4096 first=0000000000000000 zero=1` (the
  window was pristine) -> `:72710 w14 irq inject
  addr=0xfee00000 data=0x25` -> `:72711 w11 svc type=1
  sector=0x40 bytes=4096 status=0 descs=4` -> `:74571 wr
  sec=64 n=4096 rc=4096 errno=0`. The model completed the
  chain -- used-ring entry + status byte + blk MSI -- BEFORE
  the guest's pwrite printed its return.
* `out=1` in the final census means this is the ONLY REQ_OUT
  in the whole run; `sector=0x40` = the window head. The svc
  line IS the pwrite's chain -- there is no other candidate
  writer (vda carries no filesystem; nothing mounts it).

### Claim 3 -- the write reaches the backing store, not a
###          shadow copy -- VERIFIED

* `W11Disk::write` (linux_leg.rs :4265+) is
  `copy_nonoverlapping(src, self.off(sector) as *mut u8)` where
  `off(sector) = va + sector*512` and `va = W11_DISK_VA` --
  the same frames `W11Disk::read` serves and the same frames
  the `w22 img` machinery diffs at teardown. There is no
  second backing a write could land in: `BlkBackend` has no
  cache/overlay layer and `W11Disk` holds exactly one `va`.
* Host-side proof, not guest-side: `w22 img wb sec=0x40..
  0x47` (:132118-132125) dumps every diverged sector verbatim;
  `w22 img delta_sectors=8 dumped=8` (:132126) diffs live
  frames against `w22_img_ref_va` -- the pristine member
  reference kept beside the staged copy (:8949/:8985). A
  shadowed write would produce `delta_sectors=0`, not 8.
* `pat=8` is stronger still: `w25_pattern_sector` re-derives
  each window byte inside the live frames -- `i = (sec-64)*512
  + j`, `i<7 -> "W25WRIT"[i]`, else `0x40+(i&0x3f)` (:4345) --
  and counts only full 512-byte matches. A fabricated
  completion cannot produce it; the byte arithmetic reproduces
  the committed dumps exactly (sector 0x40 head
  `5732355752495447` = `W25WRIT` + 0x47; sectors 0x41..0x47
  head `404142...` = the fill at i=512+).

### Claim 4 -- status byte honest; the fsync is a real wire
###          REQ_FLUSH -- VERIFIED

* blk.rs: `status` starts `STATUS_S_OK` (:500) and flips to
  `STATUS_S_IOERR` only when `backend.write`/`read`/`flush`
  returns Err (:564/:569); the byte lands at `tail.addr +
  tail.len - 1` (:595) via `mem.copy_in` -- the chain's last
  byte, per spec, never patched after the fact. `W11Disk`'s
  `Ok(())` path means an honest success byte; every `fail()`
  arm latches `NEEDS_RESET` and returns the named error.
* All six svc lines print `status=0`; `ok=6 ioerr=0` in the
  w14 census -- no fabricated or suppressed completion.
* fsync -> REQ_FLUSH verified: `:74584 w11 svc type=4
  sector=0x0 bytes=0 status=0 descs=3` precedes the guest's
  `:76043 fsync rc=0`; a flush carrying data is refused
  (`FlushWithData`), and `type=4` does not count toward
  `out`/`wsec` (`written` credited only for REQ_OUT) --
  `out=1 wsec=8 flush=1` are three disjoint counters.

### Claim 5 -- the read-back is a true re-read, not a cached
###          alias -- VERIFIED

* REQ_IN walks `backend.read(sec, &mut buf)` + `mem.copy_in`
  per sector (:548/:553); `W11Disk::read` copies the live
  `off(sector)` frames -- the same memory the write touched,
  no cache layer anywhere in the path.
* Guest-side: `open ... od=1` (:68386) -- O_DIRECT was
  actually granted; the verify window is SHIFTED
  (`rd sec=60 n=8192` :78371 = sectors 60..75, served as two
  svc reads `:76087`/`0x3c` + `:76088`/`0x44`), so the written
  bytes sit at the window's second half -- a same-offset echo
  or a re-served stale buffer cannot yield `match=1` (:79532)
  + `imgdelta=1` (:80789, live window vs pristine member).
* `rd ... first=0000000000000000`: the window's head (untouched
  sectors 60..63) reads zeros -- consistent with a true re-read
  of a partially-written range, not a pattern-replay.

### Claim 6 -- descriptor-chain edge cases are named routed
###          errors, not silently wrong -- VERIFIED

* `request_descs` (blk.rs :681) strips the LAST Direct desc iff
  any Indirect desc exists -- the indirect shell. `facc=
  0x130000200` (:132116) has bit 28 set: INDIRECT_DESC
  negotiated and offered. `c.descs` (printed as svc `descs=`)
  counts the raw chain including the shell -- the flush's
  `descs=3` = shell + hdr + status proves it; the write's
  `descs=4` = shell + hdr + ONE 4 KiB data desc + status (the
  sidecar's "hdr+data+data+status" enumeration is wrong -- F-3).
* queue.rs names every malformed shape and routes it through
  the same `Err`/`NEEDS_RESET` path: `ChainCycle`,
  `IndirectNotNegotiated`, `IndirectNextSet`,
  `IndirectLenZero`, `IndirectLenNotMultiple`,
  `IndirectAddrMisaligned`, `IndirectTableOutOfRange`,
  `IndirectTooLong`, `NestedIndirect` (:148-200, raised
  :641-888).
* blk.rs adds the request-shape errors: `HeaderBad`
  (`!writable && len>=16`), `StatusBad` (last desc `writable
  && len>0`), `DataDirection` (write descs must be
  device-readable, read descs device-writable), `FlushWithData`,
  `DataLenNotMultiple` (`total % 512`), `SectorOutOfCapacity`,
  `MemGap` (descs overlapping the unbacked hole) (:158-265,
  :406-526). Multi-segment data chains stream correctly:
  `mem.copy_out` into a 512 B `buf` accumulates partial sectors
  across descriptor boundaries before `backend.write` per full
  sector (:526-548). Nothing is silently serviced.
* `dsc=23` = 4+4+4+3+4+4 over the six chains -- the census
  counts every raw descriptor including shells, honestly.

### Claim 7 -- census honest field-vs-print-site; records,
###          ledger, scope clean -- VERIFIED (cites) with the
###          falsified premise carved out (F-1)

* `:132115 w14 done` re-derived against the svc prints:
  `chains=6` = six svc lines; `in=4` type-0 (partition scan
  :43351, pre :70131, shifted pair :76087/:76088); `out=1`;
  `flush=1`; `rsec=32` = 8+8+16 sectors read; `wsec=8`;
  `irq=5` = the five `w14 irq inject data=0x25` deliveries
  (:43350/:70130/:72710/:74583/:76086; the sixth chain's
  completion took a non-Inject verdict -- the guest still got
  both reads); `dsc=23`; `ok=6`; `ioerr=0`; `reset=0`;
  `held=0`; `empty=19519`; `serr=0`.
* `:132128 w25 done img=1 out=1 wsec=8 flush=1 wb=8 pat=8
  serr=0` -- each field re-derived against its print site
  (`img` from `w22_img_len`, `wb` from `delta_secs`, `pat`
  from `w25_pattern_sector`, the rest w14 run totals -- the
  leg comment says exactly that at :15095+).
  `:132127 w22 done` consistent (`sectors=2048`,
  `b2_in=4 b2_rsec=32`).
* Records: TRACK-U impl row at :1172; lib.rs MODS admit
  (:12314), ROWS admit (:13219), END decl; `.gitignore`
  `!kernel/logs/w25-blk-write-path/**/*.log`; loader re-aim
  `limit: 4018 -> 4020` + supersession comment (demand 132 =
  tip drift 131 + lane's one PT_LOAD) verified present.
* Impl scope: production delta = `vmm_smoke/src/linux_leg.rs`
  + `tools/linux-guest/{src/w25-blk-init.c,
  pack-w25-blk-initramfs.sh}` + `init/src/loader.rs` -- the
  declared test domain plus the sanctioned loader re-aim; ZERO
  kernel/src/shared bytes (verified via `git log
  3553b3468..cf88d0cc1`). This rev lane authors zero
  production bytes (verified via `git log --first-parent
  --no-merges 68a5f5ce6..HEAD` scoped to production dirs).

## Findings

* **F-W25BWP-REV-1 (m)** -- the novelty premise is falsified.
  The lane doc (:3-7), impl pin docstring (:1-8), TRACK-U row
  (:1172), lib.rs END-decl comment, and sidecar LANE line (:5)
  all carry "proven e2e for the first time" / "the guest
  itself never pushed a byte through its block layer" /
  "prior legs proved ... model-side writes only". The merged
  `w21-blk-write` record already proves that exact datapath:
  `docs/tracku/W21_BLK_WRITE.md` documents -- and its
  committed carrier shows -- a guest `/init` `O_RDWR|O_DIRECT`
  pwrite of `W21BLKWR` at sectors 16..23 served as `w11 svc
  type=1 sector=0x10 bytes=4096 status=0 descs=4`, a real
  fsync REQ_FLUSH, and a matching read-back (`match=1`) on the
  same device model. Guest-driven REQ_OUT -> status -> re-read
  was already proven end to end. What this lane's evidence
  actually adds -- and what is true: the FIRST write into the
  image-backed store (w22 machinery) with host-side writeback
  proof (`wb`/`pat`) and a shifted-window re-read. FIXED
  (fix-agnostic): each carrying surface names the prior w21
  proof or drops the first-time/never claims.
* **F-W25BWP-REV-2 (n)** -- sidecar :33 quotes the wb dump
  head as `5732355752495454` " = `W25WRIT` byte-for-byte".
  The committed dump at :132118 is `5732355752495447` --
  `W25WRIT` + 0x47, the `0x40+(i&0x3f)` fill byte at i=7;
  `...5454` would decode to `W25WRITT`. A misquote of the
  lane's own evidence. FIXED: the sidecar carries the
  committed bytes or drops the quote.
* **F-W25BWP-REV-3 (n)** -- sidecar :78 enumerates the write
  chain "(4 descs: hdr+data+data+status)" -- two data
  descriptors. Falsified by the carrier itself: the flush's
  `descs=3` (:74584, shell+hdr+status) proves `c.descs` counts
  the indirect shell, so the write's `descs=4` = shell + hdr +
  ONE 4 KiB data desc + status. FIXED: the enumeration names
  the shell (or the single data desc).
* **F-W25BWP-REV-4 (n)** -- TRACK-U :1172 records "7 tests";
  the impl pin compiles 8 `#[test]` fns (the lane's own
  sidecar :181 says 8). FIXED: the row's count equals the pin
  file's compiled count.
* **F-W25BWP-REV-5 (n)** -- sidecar :71-72 cites `w16intx
  done: vec30=0 noirq=2` at `(:132136)`; :132136 is `w16
  done: pf_exits=42` -- the cited line sits at :132138.
  FIXED: the cite names the real line (or drops it).

## Checked and waived

* `irq=5` vs `chains=6`: five `w14 irq inject data=0x25`
  decisions + five `w10 inject vec=0x25` commits; the sixth
  chain (:76088) took a non-Inject verdict (driver-side
  suppression on the last batched read) -- both shifted reads
  still completed guest-side (`rc=8192`). No claim hinges on
  the sixth delivery; waived.
* `w22 done`'s `b2_*`/`b1_*` field names are the frozen w22
  print shape used as run totals on this single-boot carrier;
  the leg comment (:15095+) says exactly that; waived.
* `empty=19519` (empty-pop polling), `rxq=232` (UART staged),
  `getid=0`/`other=0`/`held=0` -- wire-global counters not
  separately claimed; waived.
* `w10 inject` vs `w14 irq inject` are commit-vs-decision
  instruments on the same delivery; pairwise consistent.
* `w15 blk: ... vlines=1` -- one blk-token guest line (the
  pci2 driver line); the persona's `vda dev=`/`cap`/`pre`
  prints carry no `vda:`-style needle the counter counts.
* `imgdelta=1` compares the live vda window vs the pristine
  `/disk.img` member inside the guest -- honest either
  direction; on this run it differs because the write landed.
* `timestamp_start == timestamp_end` in the `.cmd.txt` is the
  runner stamp artifact, identical in committed sibling
  records; waived.
* stage_span `4018 -> 4020`: re-derived arithmetically (band
  3888..4020 = 132 slots = tip drift 131 + the lane's one
  PT_LOAD page); the loader denial line's own measurement on
  this tree was not re-run -- recorded as the lane's own
  measured claim in its sidecar; waived.
* GitHub Actions billing-block epoch: all remote checks fail
  ~2s at the platform; the lane's verification is its local
  gates, same as every sibling in this epoch.
* Sibling pin drift across earlier lanes (base reds) is
  integrator-owned and listed in the impl sidecar's paired
  diff, not chased.

## Defect pins

Expected-red until corr; each asserts the FIXED state:

* `defect_m_w25bwp_rev1_first_time_falsified` -- every surface
  carrying the first-time/never claims (lane doc, impl pin
  docstring, TRACK-U impl row, lib.rs END-decl comment,
  sidecar LANE line) names the prior w21-blk-write proof or
  drops the claims.
* `defect_n_w25bwp_rev2_wb_head_misquote` -- the sidecar no
  longer quotes `5732355752495454` as the wb head.
* `defect_n_w25bwp_rev3_descs_enumeration` -- the sidecar no
  longer enumerates the chain as `hdr+data+data+status`.
* `defect_n_w25bwp_rev4_tracker_test_count` -- the TRACK-U
  row's test count equals the impl pin's compiled `#[test]`
  count.
* `defect_n_w25bwp_rev5_w16intx_miscite` -- the sidecar no
  longer cites `w16intx done` at `:132136`.

## This lane's pins

Green re-derivation: carrier identity (live sha256 + line
count vs `.cmd.txt`/sidecar); the ordering chain
pre->svc->wr->flush->fsync->rd->match->imgdelta->done->delta->
census->bound->teardown; write reaches the image-backed frames
(`W11Disk` single-`va` read/write, `w22_img_ref_va` delta
dumps, `pat` byte arithmetic); honest status byte
(`STATUS_S_IOERR` only on backend Err, `tail.addr+len-1`
placement, `fail()` latch); true re-read (per-sector
`backend.read`, O_DIRECT, shifted window, zeroed head);
descriptor edge cases routed (queue.rs nine named indirect
errors + blk.rs seven request errors + `NEEDS_RESET`);
indirect-shell anatomy (`c.descs` counts the shell -- flush
`descs=3`, INDIRECT negotiated bit 28, `dsc=23` summed live);
census field-vs-print-site equality; records; impl + rev
scope; rev bookkeeping. Plus the 5 `defect_*` pins above.

## Corrective addendum (corr-w25-blk-write-path)

All five findings are addressed on `corr/w25-blk-write-path`
(branched off the `wave1/integration` tip carrying this
review's merge, `46efd095a`). Finding text above is unchanged;
the rows name where each correction landed. All five are
record/citation corrections on the impl lane's own surfaces --
the lane doc `docs/tracku/W25_BLK_WRITE_PATH.md`, the impl pin
docstring `kernel/tests/r01a-host/src/r_w25_blk_write_path.rs`,
the TRACK-U impl row, the lib.rs END-decl comment, and the
impl sidecar `kernel/logs/solo-integration/w25-blk-write-path.cmd.txt`;
the mechanism was never in doubt. Zero `kernel/src`/`shared`/
`init`/`libveridian`/`tools`/`vmm_smoke` bytes; the frozen
review pin file carries zero bytes in the lane delta. No
corrective carrier re-run is owed: the evidence these
findings miscited is already on the committed carrier (and
the refuting w21 record on its own committed carrier), so
those carriers stay the runtime evidence under the frozen
pins, and each fix's obligation is re-derived host-side by
`r_corr_w25_blk_write_path.rs` (the w21 record re-parsed off
its doc + carrier, this lane's carrier bytes/descs/line cites
re-asserted, the shell-strip rule re-read off blk.rs, then
the corrected surfaces re-read).

| id | status | closure |
| --- | --- | --- |
| F-W25BWP-REV-1 | CLOSED | All five carrying surfaces now name the prior `w21-blk-write` proof and claim only the true novelty -- the FIRST write into the image-backed store with host-side writeback proof (`wb`/`pat`) and a shifted-window re-read: `docs/tracku/W25_BLK_WRITE_PATH.md` (header names w21's guest REQ_OUT e2e proof), `kernel/tests/r01a-host/src/r_w25_blk_write_path.rs` (docstring names w21), the TRACK-U `| w25-blk-write-path |` row (names w21 + drops the first-time premise), the lib.rs `pub mod r_w25_blk_write_path;` END-decl comment (names w21), and `kernel/logs/solo-integration/w25-blk-write-path.cmd.txt` (LANE line names w21). Every first-time/never atom is gone from all five surfaces. Re-derived in `corr_rev1_novelty_premise_corrected` (w21 doc + carrier re-parsed for the guest REQ_OUT -> REQ_FLUSH -> `match=1` chain, then each surface re-read atom-free AND naming w21). |
| F-W25BWP-REV-2 | CLOSED | `kernel/logs/solo-integration/w25-blk-write-path.cmd.txt` now carries the committed bytes `5732355752495447` (`W25WRIT` + fill byte `0x40+(7&0x3f)` = 0x47); the `...5454` misquote is gone. Re-derived in `corr_rev2_wb_head_quote_fixed` (the committed dump re-read at `w22 img wb sec=0x40`, the head arithmetic reproduced live as `hex("W25WRIT") + 0x47`, then the sidecar re-read). |
| F-W25BWP-REV-3 | CLOSED | The sidecar now enumerates the write chain `shell+hdr+data+status` -- the indirect shell + header + ONE 4 KiB data desc + status; the two-data-desc enumeration is gone. Re-derived in `corr_rev3_descs_enumeration_fixed` (flush `descs=3` proves `c.descs` counts the shell; `facc=0x130000200` re-read; `request_descs`' shell-strip re-read off blk.rs; then the sidecar re-read). |
| F-W25BWP-REV-4 | CLOSED | The TRACK-U `| w25-blk-write-path |` row now records "8 tests", equal to the impl pin's compiled `#[test]` count. Re-derived in `corr_rev4_tracker_test_count_fixed` (the `#[test]` count recomputed live at 8, the row re-read for "8 tests" and against the stale "7 tests"). |
| F-W25BWP-REV-5 | CLOSED | The sidecar now cites `w16intx done` at `(:132138)`; the miscite `:132136` is gone. Re-derived in `corr_rev5_w16intx_cite_fixed` (carrier :132136 re-read as `w16 done: pf_exits=42`, :132138 as `w16intx done:`, then the sidecar re-read). |

Defect pins: `defect_m_w25bwp_rev1_first_time_falsified`,
`defect_n_w25bwp_rev2_wb_head_misquote`,
`defect_n_w25bwp_rev3_descs_enumeration`,
`defect_n_w25bwp_rev4_tracker_test_count`, and
`defect_n_w25bwp_rev5_w16intx_miscite` assert the corrected
states and flip green on this branch with zero edits to
this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w25_blk_write_path.rs`.
