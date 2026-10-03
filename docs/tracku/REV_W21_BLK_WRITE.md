# rev-w21-blk-write -- lane doc

Hostile independent review of `feat/w21-blk-write` (impl PR
#287 against `wave1/integration`, base `49fcee820`, impl
head `04112d722` -- reviewed on the fused tree
`rev/w21-blk-write` @ `ed53f6392`). Every load-bearing
claim was re-derived from the committed artifacts -- the
118,449-line carrier log (sha256 `086432891e59dd4ce5f3749ac
fff79c832b40190d427c4527216b51695871681`), the blk/queue
model code, the guest init source -- never from the impl
lane's narration.

## Verdict

**SOUND -- 0c/0M/0m/2n.**

The write path is real end-to-end: the guest's O_DIRECT
4 KiB `W21BLKWR` pwrite lands as a genuine indirect chain
(`descs=4` = shell+hdr+data+status), the model DMAs payload
bytes guest->device per sector, writes `S_OK` at the last
byte of the last desc, posts the used entry before the
index, and injects the blk MSI-X vector once per chain; the
fsync lands a spec-gated zero-data REQ_FLUSH; the in-boot
re-read returns the pattern off the W11Disk slice backing
(no cache shortcut exists). The `dsc` census is strictly
append-only and mirrors the net census convention. Charges
are two narration notes only -- a wrong roster endpoint
cite and a TRACK-U typo.

Report: `kernel/logs/rev-w21-blk-write/REVIEW-W21-BLK-WRITE.md`
Pin file: `kernel/tests/r01a-host/src/r_rev_w21_blk_write.rs`
Sidecar: `kernel/logs/solo-integration/rev-w21-blk-write.cmd.txt`

## What re-derives SOUND

- Write signature verbatim: `:61947` `w11 svc type=1
  sector=0x10 bytes=4096 status=0 descs=4`; `:63539`
  `type=4 ... bytes=0 descs=3` REQ_FLUSH; two `type=0
  sector=0x10` reads (:59933 baseline, :64790 read-back);
  scan `:41421`; five `w14 irq inject addr=0xfee00000
  data=0x22` + two rng `data=0x21`; teardown census with
  `dsc=19`; `msi=5,0,0,0,0,0`; `msi_delivered=7
  msi_seen=7 latched=7`; `facc=0x130000200` (FLUSH bit 9 +
  INDIRECT bit 28 negotiated).
- Guest markers verbatim: `mounts=0`, `pci2
  driver=virtio-pci`, `blk=vda`, `vda dev=253:0 size=16384
  ro=0`, `open od=1` (O_DIRECT accepted; the EINVAL
  fallback did not fire), `cap bytes=8388608 blksz=512`,
  `pre ... first=0000000000000000`, `wr ... rc=4096`,
  `fsync rc=0`, `rd ... first=573231424c4b5752` ==
  "W21BLKWR" byte-for-byte, `match=1` over the full 4 KiB,
  `/sys/block/vda/stat` (3 rd ios/24 sec, 2 wr-class ios/8
  sec, flush_ios=1).
- Accounting honest: `BlkChain.descs = chain.len` includes
  the indirect shell; `request_descs` strips exactly it;
  whole-chain direction gates precede any byte movement;
  `mem.copy_out` -> `backend.write` per filled sector;
  `dsc=19` = 4+4+4+3+4; ` irq=` counts Inject decisions.
- Spec semantics: status byte at `tail.addr + tail.len - 1`;
  used.len = 1 (OUT/FLUSH) / bytes+1 (IN/GET_ID); used
  entry posted before idx; REQ_FLUSH gated on negotiated
  VIRTIO_BLK_F_FLUSH + zero data descs.
- Persistence honest: W11Disk slice backing, bounds-checked
  both directions, zeroed frames + only sector-0/1 tags at
  init (sectors 16..23 provably zero); the read-back is a
  fresh REQ_IN chain, not a cache hit; in-boot bound named,
  host-file write-back named successor.
- `dsc` append-only mirroring the net census (same field
  name, same accumulation, same print token; every w14
  sibling field verbatim).
- Paired suite diff EXACTLY +8/-0 matching impl's
  EXPECTED-RED classes (census drift + corr npf1 vs legit
  `dok=1 txk=0` + six head-relative self-purity pins);
  `r_rev_w15_halt_wake` red at base too (pre-existing);
  impl pins 5/5 green; abi-freeze PASS; vmm_smoke check
  clean; rustfmt +0 drift hunks on linux_leg.rs (128->128);
  authored files US-ASCII. PR CI: 18 failures all
  ~3s/`runner_id: null`/billing annotation -- jobs never
  ran, account-level block, not a signal on this change.

## Findings

- **F-W21BW-REV-1 (n)**: impl doc :92-93 cites the
  `/sys/block` roster as `:47728..:55894` ending `blk=vda`;
  the committed roster spans :47728..:55898, last entry
  `blk=loop3` (:55898), `blk=vda` second-to-last (:54874),
  and :55894 is a HYP VM-exit line. Pin
  `defect_n_w21bw_rev1_roster_endpoint`.
- **F-W21BW-REV-2 (n)**: the `| w21-blk-write |` TRACK-U
  row carries "baseline-preas" (preads/pre-reads). Pin
  `defect_n_w21bw_rev2_tracku_preas`.
