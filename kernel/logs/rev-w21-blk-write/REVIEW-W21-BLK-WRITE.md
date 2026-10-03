# REVIEW: w21-blk-write (hostile independent review)

Lane: `rev-w21-blk-write` (branch `rev/w21-blk-write`)
Subject: `feat/w21-blk-write`, PR #287 against
`wave1/integration` (impl head `04112d722`, base
`49fcee820`; reviewed on the fused tree
`rev/w21-blk-write` @ `ed53f6392` = merge(base,
impl) -- the impl was NOT merged at review time, so the
fuse carries the impl's bytes and the verdict binds them).
Docs under review: `docs/tracku/W21_BLK_WRITE.md`, the
`| w21-blk-write |` TRACK-U row, sidecar
`kernel/logs/solo-integration/w21-blk-write.cmd.txt`, pin
file `kernel/tests/r01a-host/src/r_w21_blk_write.rs`, the
`vmm_smoke/src/linux_leg.rs` census hunks (+16 lines), and
the `tools/linux-guest/` additions.
Canonical artifact under review (re-derived verbatim):
`kernel/logs/w21-blk-write/carrier-release.host-smp1-m768.log`
-- 118,449 lines, sha256
`086432891e59dd4ce5f3749acfff79c832b40190d427c4527216b51695871681`
(matches the sidecar's pinned digest).
Scope: read-only on production and lane files; every claim
re-derived independently from source and committed
artifacts.

## Verdict: SOUND -- 0 critical / 0 major / 0 minor / 2 notes

Every load-bearing claim re-derives. The virtio_blk WRITE
path is real end-to-end: the guest's O_DIRECT 4 KiB
`W21BLKWR` pwrite reaches the device model as a genuine
indirect chain (`descs=4` = shell+hdr+data+status), the
model DMAs the payload out of guest memory per sector
(`mem.copy_out` -> `backend.write`), writes `S_OK` at the
last byte of the chain's last desc, posts the used entry
before the index, and raises the blk MSI-X vector
(`addr=0xfee00000 data=0x22`, five times, one per chain);
the fsync lands a zero-data REQ_FLUSH (`type=4 descs=3`)
gated on the negotiated FLUSH feature; and a second in-boot
REQ_IN re-read returns the pattern (`first=573231424c4b5752`
= "W21BLKWR", `match=1`) off the W11Disk slice backing --
persistence proven within the named bound (in-VM scratch,
not host-file write-back; the lane names the bound itself).
The `dsc` descriptor census is strictly append-only and
mirrors the net census convention verbatim. Charges are two
narration notes only: a wrong roster endpoint cite and a
TRACK-U typo.

## Verified claims (independent re-derivation)

### C-1 Write signature verbatim in the committed log -- SOUND

Grepped the committed 118,449-line log directly, not the
impl's paraphrases. The chain quintuple:

- `:41421` `w11 svc type=0 sector=0x0 bytes=4096 status=0
  descs=4` -- the driver's partition-table scan (sector 0
  during boot, before init runs).
- `:59933` `w11 svc type=0 sector=0x10 bytes=4096 status=0
  descs=4` -- the baseline pread of the write window.
- `:61947` `w11 svc type=1 sector=0x10 bytes=4096 status=0
  descs=4` -- THE write chain: `type=1` is REQ_OUT, sector
  0x10 = 16, bytes 4096 = sectors 16..23. `status=0` is the
  posted `VIRTIO_BLK_S_OK` value.
- `:63539` `w11 svc type=4 sector=0x0 bytes=0 status=0
  descs=3` -- REQ_FLUSH (guest fsync): shell+hdr+status,
  zero data descs, sector field = wire 0.
- `:64790` `w11 svc type=0 sector=0x10 bytes=4096 status=0
  descs=4` -- the read-back: a second, fresh REQ_IN chain.

Interrupt chain: exactly 5 `w14 irq inject addr=0xfee00000
data=0x22` lines (:41420, :59932, :61946, :63538, :64789 --
each one svc line above its chain, i.e. one Inject decision
per completed chain) plus 2 rng injects `data=0x21`
(:40703/:40735). `0xfee00000` is the LAPIC base; `0x22` the
blk MSI-X vector, `0x21` the rng vector.

Teardown at :118425 verbatim:
`w14 done: q_live=1 maps=1 bell=1 chains=5 empty=17647 in=3
out=1 flush=1 getid=0 other=0 rsec=24 wsec=8 ok=5 ioerr=0
irq=5 held=0 serr=0 rxq=0 dsc=19 reset=0`
then :118427 `w14 blk done: ... msi=5,0,0,0,0,0` (all five
deliveries on MSI-X table entry 0 = the queue vector),
:118430 `msi_delivered=7 msi_seen=7 latched=7` (5 blk + 2
rng), and :118449 `exiting; teardown via SYS_PROCESS_EXIT`.
Negotiation `facc=0x130000200` carries bit 9 (FLUSH) and
bit 28 (INDIRECT_DESC) -- both features the claimed shapes
depend on are negotiated.

### C-2 Guest init is real guest work -- SOUND

`tools/linux-guest/src/w21-blk-init.c` is a static
`/init` doing real syscalls: devtmpfs/proc/sysfs/tmpfs
mounts (`mounts=0` :45341), sysfs driver bind evidence
(`pci2 driver=virtio-pci` :46684), `/sys/block` roster
scan reaching `blk=vda` (:54874), `vda dev=253:0
size=16384 ro=0` (:57417 -- the real devtmpfs dev_t; the
packed `254:0` node is only an mknod fallback in the
packer), `open od=1` (:58441 -- `O_RDWR|O_DIRECT`
accepted, with an `EINVAL`-fallback to cached `od=0`
that did NOT fire), capacity probes
(`cap bytes=8388608 blksz=512` :59905 --
BLKGETSIZE64/BLKSSZGET), baseline `pre ... first=
0000000000000000` (:61923), `wr ... rc=4096 errno=0`,
`fsync rc=0` (:64777), `rd ... first=573231424c4b5752`
(:66743), `match=1` (:67723 -- a full-4096-byte memcmp,
not a prefix check; the code compares `PROBE_LEN` bytes
only when `rc == PROBE_LEN`), and `/sys/block/vda/stat`
verbatim. The read-back's first8 `573231424c4b5752`
decodes byte-for-byte to ASCII "W21BLKWR".

### C-3 Descriptor-chain accounting is honest -- SOUND

`descs=4` decomposes exactly as claimed: the queue engine's
validated walk counts the indirect table's outer shell as a
desc (`BlkChain.descs = chain.len`, `virtio/blk.rs:277`),
and `request_descs` (:675) strips precisely that shell --
the last `Direct` desc iff any `Indirect` desc exists --
leaving hdr+data+status = 3 real descs for data chains and
hdr+status = 2 for the flush. `dsc=19` is the arithmetic
truth: 4 (scan) + 4 (pre) + 4 (write) + 3 (flush) + 4
(read-back). Direction gates (`blk.rs:452`) check the WHOLE
chain before a byte moves: REQ_OUT data descs must all be
non-writable (guest->device), REQ_IN's writable -- a
violation fails the chain, no partial transfer. The write
payload genuinely moves: `mem.copy_out(d.addr + at, &mut
buf[soff..soff+n])` per sub-sector chunk, `backend.write
(sec, &buf)` on each filled 512-byte sector, capacity-bound
(`SectorOutOfCapacity`) before touching the backend. Data
bytes are not zero-filled: if the copy_out had produced
zeros the re-read would have returned zeros and the guest's
memcmp would print `match=0`.

### C-4 Status writeback, completion, and flush semantics match the spec -- SOUND

Status lands at `tail.addr + tail.len - 1` (`blk.rs:595`)
-- the last byte of the chain's last descriptor, which the
spec reserves for the status byte; the earlier `StatusBad`
gate demands that tail be writable and non-empty.
`used.len` (the `written` reported) is `1` for REQ_OUT /
REQ_FLUSH and `bytes + 1` for REQ_IN / REQ_GET_ID
(`blk.rs:598-602`) -- exactly the spec's "device wrote N
bytes plus status" convention (writes/flushes report 1,
reads report payload+1). `queue.rs` `complete()` writes the
used entry `{id:head, len:written}` at `used_base + 4 +
slot*8` and only then publishes `used.idx` at
`used_base + 2` -- entry-before-index order, matching the
device-side ordering requirement. REQ_FLUSH is gated on
`features_accepted() & VIRTIO_BLK_F_FLUSH != 0` and zero
data descs (`FlushWithData` otherwise); with
`facc=0x130000200` negotiated the guest's flush was legal.
`serr` is honestly the named-engine-error count (Err arm of
service(), linux_leg.rs:4141) -- serr=0 consistent with
ok=5. `irq=5` is `cen.irq_inject` -- Inject decisions only
(Held/bounds excluded), one per chain.

### C-5 Persistence + O_DIRECT + neighbors -- SOUND

`W11Disk` (linux_leg.rs:3161) is a slice-backed scratch:
`read`/`write` are bounds-checked `copy_nonoverlapping` on
`va + sector*512`, `flush()` is `Ok(())` because the
backing is guest-window RAM (non-volatile within a boot but
not a host image -- the bound the lane itself names). Disk
init (:5439) zeroes every grant-band frame then writes only
bytes 510/511 (0x55AA) and the `VERIDIAN-W11-PTVBLK` tag at
offset 512 -- so sectors 16..23 are provably all-zero until
the guest writes them (baseline `first=0000000000000000`
confirms). Neighbor-sector safety is structural: the model
never writes outside `sec`..`sec+sectors` and the capacity
check rejects overruns; sectors 0-15 and 24+ are untouched
by construction. O_DIRECT is real evidence, not a flag the
guest ignored: the re-read produced a SECOND REQ_IN chain
through the model (:64790) -- a page-cached read would have
returned the write data without reaching the device at all.
The named bound is honest: persistence is proven within one
boot on the model's backing store; host-file write-back is
explicitly named successor work, not claimed.

### C-6 `dsc` census growth is append-only and mirrors net -- SOUND

`W14BlkCensus.dsc` (linux_leg.rs:3890) is added at the
struct's end, accumulated as `cen.dsc += c.descs as u64`
(:4102) right beside `cen.chains += 1` -- identical shape
to the net census's `cen.dsc += c.descs as u64` sites
(:4258, :4335) and its ` dsc=` print (:4609). The ` dsc=`
field is printed at :3966 ahead of ` reset=` and the
per-chain ` descs=` prints trailing ` status=` on the
`*log < 16`-capped `w11 svc` line (:4131). Every
pre-existing w14 field needle survives verbatim on the
teardown line -- no sibling pin broke; the impl's claimed
append-only property re-derives.

### C-7 Paired-diff classification is exact -- SOUND

Independently ran the suite on both trees from /tmp:
fused tree 8895 passed / 505 failed / 19 ignored (9,419
tests), base @49fcee820 8898 / 497 / 19 (9,414) -- exactly
the impl's claimed numbers. `comm -23`/`comm -13` on the
sorted unique FAILED name lists produces EXACTLY +8/-0, and
each gained name matches the impl's EXPECTED-RED classes:
`r_audit_merge22::merge_unions_verified` (TRACK-U `| `-row
census drift 698->699; the impl row is appended at END --
my review row takes it to 700), `r_corr_w20_net_traffic::
corr_rev3_npf1_marked_uncommitted` (walks every committed
log asserting `dok=1` pairs never with `txk=0` -- this
lane's log legitimately carries `w15net done ... dok=1 ...
txk=0` at :118437 because the net device bound but no tx
ran on the blk-only initramfs), `r_rev_w15_blk_mount /
w15_exception_delivery / w15_net_bind / w16_nohz_broadcast /
w16_unsafe_docs / w20_pdptr_shadow` zero-production-bytes
pins (head-relative self-purity: red while a lane branch
carries production bytes in its merge range -- the impl's
linux_leg.rs + tools bytes trigger them by design; they go
green on the integration tip). Verified:
`r_rev_w15_halt_wake::zero_production_bytes` is red at BOTH
base and fused -- pre-existing, correctly excluded from
the gained set. All 5 impl pins green on the fused tree.

### C-8 Scope + gates -- SOUND

Merge-range diff `49fcee820..04112d722` on production roots
touches `vmm_smoke/src/linux_leg.rs` (+16 census lines) and
`tools/linux-guest/{src/w21-blk-init.c, pack-blk-initramfs.
sh}` -- zero `kernel/src`/`shared/`/`init/` bytes (the
claim). Gates re-run on the fused tree: `bash tools/
check-abi-freeze.sh` PASS (all three arms -- bound proof
amendment-backed, no manifest-touching commits, frozen
surface identical to committed manifest); `cargo check -p
vmm_smoke --target x86_64-unknown-none` clean; rustfmt
hunk-count 128 on linux_leg.rs at HEAD vs 128 at base --
the impl added ZERO new drift hunks (whole-file drift is
pre-existing per lane convention); impl pin file 0 hunks;
authored files US-ASCII clean. PR CI: all 18 checks failed
in ~3s with `runner_id: null` and the billing annotation
("recent account payments have failed") -- the jobs never
executed; account-level billing block, not a signal on this
change (matches the known billing-blocked epoch).

## Findings

- **F-W21BW-REV-1 (n)** -- `docs/tracku/W21_BLK_WRITE.md`
  :92-93 mis-cites the guest's `/sys/block` roster:
  "roster at :47728..:55894 ends `blk=vda`". The committed
  log's roster actually spans :47728..:55898; the LAST
  roster entry is `blk=loop3` at :55898; `blk=vda` is
  second-to-last at :54874; and :55894 is a HYP VM-exit
  line, not a roster line at all. Trivia-class: the vda
  entry is in the roster and the bind claim itself holds.
  Pin: `defect_n_w21bw_rev1_roster_endpoint` asserts the
  corrected state (committed ordering pinned; wrong
  endpoint + `ends blk=vda` claim gone).

- **F-W21BW-REV-2 (n)** -- the `| w21-blk-write |` TRACK-U
  row carries "baseline-preas" -- a truncated
  preads/pre-reads typo in a durable ledger row. Pin:
  `defect_n_w21bw_rev2_tracku_preas` asserts the row no
  longer carries the token.

## Hunt notes (claims probed, no defect)

- Direction semantics: `in=3 out=1` counts device->guest vs
  guest->device under the same convention as the net
  census; `wsec=8` = 4096 written bytes / 512.
- `irq=5` vs `msi_delivered=7`: irq counts blk-queue Inject
  decisions only; the +2 rng deliveries land in the
  run-level msi counter. Consistent.
- `serr=0`: named engine errors (failed service() chains),
  not bad statuses -- `ioerr=0` covers the status side.
- `empty=17647` exit-polled empty drains; `dec=5,0,0,0` 5
  chains on queue 0; `rxq=0` staged-producer consumption --
  consistent with the typed-script door staying dead
  (`w20 done: scq=0 script=0/52`, `armed=0` class).
- The `w11 svc` print cap (`*log < 16`) gates PRINTING only;
  `cen.dsc`/`cen.chains` accumulate every chain --
  accounting can't silently drop past 16.
- `stat` cross-check: guest reports read_ios=3/24 sectors,
  write_ios=2 (write + flush, kernel counts REQ_OP_FLUSH
  under write ios)/8 sectors, flush_ios=1 -- matches the
  model's in=3 out=1 flush=1 wsec=8.
- The impl doc's `status=0` quote truncates the committed
  `status=0 descs=4` line -- verbatim substring, not a
  mis-quote.

## Method

Independent re-derivation only: committed-log grep for
every cited needle; code-level inspection of
`virtio/blk.rs` service()/complete_and_raise()/pop()/
request_descs() and `virtio/queue.rs` complete() against
virtio spec semantics; W11Disk + disk-init code paths; the
guest init source; paired base-vs-head host-suite run with
comm-diffed FAILED lists; abi-freeze/vmm_smoke-check/
rustfmt/US-ASCII gates re-run on the fused tree. Suite
invocation per lane convention: `cd /tmp &&
RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo> cargo
test --manifest-path <repo>/kernel/tests/r01a-host/
Cargo.toml --lib`.

## Corrective addendum (corr-w21-blk-write)

Both findings are addressed on `corr/w21-blk-write`
(branched off the wave1/integration tip carrying this
review's merge, 6191fb99c). Finding text above is
unchanged; each row names where the correction landed.
corr (w21-blk-write): this leg is doc-side only -- every
fix is a narration correction on the blk-write lane's own
report machinery (`docs/tracku/W21_BLK_WRITE.md` and the
`| w21-blk-write |` TRACK-U row). Zero
`kernel/src`/`shared`/`vmm_smoke`/`init`/`tools` bytes. No
corrective carrier re-run is owed: both findings are
narration defects, and the committed canonical log stays
the runtime evidence (byte-identical under the frozen
pins).

| id | status | closure |
| --- | --- | --- |
| F-W21BW-REV-1 | CLOSED | `docs/tracku/W21_BLK_WRITE.md` now cites the committed ordering verbatim -- the `/sys/block` roster spans :47728..:55898 ending `blk=loop3`, with `blk=vda` second-to-last at :54874; the wrong `:55894` endpoint (a `[HYP]` VMCS-controls line) and the `ends blk=vda` claim are gone. Re-derived line-by-line off the committed log in `corr_rev1`. |
| F-W21BW-REV-2 | CLOSED | the `| w21-blk-write |` TRACK-U row's `baseline-preas` is spelled `baseline-preads`; the token survived only inside this review's own frozen rows (the `| w21-blk-write-rev |` defect quote and the rev lib.rs decl comment). Re-derived in `corr_rev2`. |

Defect pins: `defect_n_w21bw_rev1_roster_endpoint` and
`defect_n_w21bw_rev2_tracku_preas` assert the corrected
state and flip green on this branch with zero edits to
this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w21_blk_write.rs`.
