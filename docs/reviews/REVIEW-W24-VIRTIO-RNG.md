# REVIEW: w24-virtio-rng -- hostile independent re-derivation

Lane `rev-w24-virtio-rng` (branch `rev/w24-virtio-rng`). Subject:
`w24-virtio-rng` merged on `wave1/integration` at `c103b6857`
(impl commit `c3f431fb0`, merge parents `d7f7f2432` + feature tip).
Doc `docs/tracku/W24_VIRTIO_RNG.md`; canonical carrier
`kernel/logs/w24-virtio-rng/carrier-release.host-smp1-m768.log`;
sidecar `kernel/logs/solo-integration/w24-virtio-rng.cmd.txt`;
impl pin `kernel/tests/r01a-host/src/r_w24_virtio_rng.rs`.

Basis: independent re-derivation from the committed carrier log,
the merged `vmm_smoke`/`init`/`tools` sources, and the
predecessor lane's committed evidence -- never the lane doc's
own narration. Every logged line quoted here was extracted from
the committed log bytes (`sha256
4111b10c07f86f8b01b3e6fdcd38032c9f0925f353ba7b231da6c5eee86c84c1`,
332,494 lines -- both match the committed `.cmd.txt`).

## VERDICT: REVISE -- 0 critical / 0 major / 2 minor / 1 note

The datapath claim is SOUND end to end: the negotiation stages,
the requestq drains, the fp-ring fingerprints, the guest's
`/dev/hwrng` hex dump, and the closing censuses all re-derive
verbatim from the committed carrier, and the seeded xorshift64*
stream reproduces every printed fingerprint and the entire
64-byte read byte-for-byte. The defects are evidence-attribution
class plus one falsified superlative: (1) the MSI-X completion
citation `data=0x21` names the virtio-console rx queue's
delivery, not the rng's -- the rng's real delivered data word in
this log is `0x24` (x4, each immediately preceding its `w13 rng
head=` chain print; rng's own `msi=4` accounts for exactly
those), a stale citation carried verbatim from the w19-era doc
(where rng genuinely used `0x21` because no console was
presented), and the impl pin's `0x20 + vec_index` formula
fabricates a want-set {0x20,0x21} that passes only by matching
the console's delivery -- it never observes rng's `0x24` and
would stay green if rng delivered zero interrupts; (2) the
headline "the guest's FIRST real virtio_rng entropy read" is
falsified by the lane's own predecessor -- w19-rng-bind's
committed carrier logs the byte-identical `dd rc=64 bytes=64
hex=c78ba3cd9abd352b...` userspace read (same probe binary,
same seeded stream), which the doc's own body concedes ("w19
proved the bind+read path") while the title, TRACK-U row and
commit message repeat the unqualified FIRST; (3) "the shipped
initramfs carries the w19 probe binary" names an artifact that
is not the booted payload -- the committed
`kernel/payloads/linux/initramfs.cpio` pair contains no probe
strings at all (w15-era stock init, dev nodes only); the real
guest initramfs is the runtime-built `target/linux-guest/
initramfs.cpio` (Buildroot recipe + `post-build.sh` staging
`/usr/bin/rng-probe`), which is what the doc means and what is
unmodified -- but the naming is checkable-wrong.

## Per-claim re-derivation

### (1) rngprobe re-armed at the cmdline tail -- VERIFIED

`vmm_smoke/src/linux_leg.rs` CMDLINE ends `... nohz=off
reboot=t rngprobe\0` -- flattened `reboot=trngprobe` needle
present, `rngprobe` last, and the forbidden `nohz=off rngprobe`
adjacency absent (the merge-22 audit pin's needle stays
unmatched). The guest's own echo at carrier :17103 carries the
same ordering verbatim:

```
17103:[guest] Command line: console=ttyS0,115200 earlycon=uart,
      io,0x3f8,115200 nokaslr rdinit=/init rodata=off pfprobe
      conprobe loglevel=3 nohz=off reboot=t rngprobe
```

`pfprobe`/`conprobe` remain on the cmdline (the doc's claim is
ordering, not removal): `tools/linux-guest/rootfs-overlay/init`
:34-36 gates `rngprobe` ahead of the `pfprobe` block, and the
log confirms `w21 conprobe done` :331649 after `w19 rngprobe
end` :269981. The probe is `tools/linux-guest/src/rng-probe.c`
(`dd rc=%d` print at :215, `w19 rngprobe begin`/end marks at
:121/:258), staged by `post-build.sh` into `/usr/bin/rng-probe`.

### (2) Shipped initramfs unmodified -- VERIFIED-AS-INTENDED (F-3)

The impl delta touches zero `tools/linux-guest` bytes and zero
payload bytes (`git diff d7f7f2432..c103b6857` production set =
`{init/src/loader.rs, vmm_smoke/src/linux_leg.rs}` only). But
"the shipped initramfs" is the wrong artifact name: the
committed `kernel/payloads/linux/initramfs.cpio` (w15-era stock
pair, last touched by `1488cf786`) is a single 817,088-byte
glibc static `init` plus dev nodes -- it contains NO `rngprobe`,
`/dev/hwrng`, `dd rc=`, `pfprobe`, or `conprobe` strings and is
NOT what this carrier boots (the pack scripts state it
verbatim: "the committed kernel/payloads/linux pair is not
modified"; the carrier consumes `target/linux-guest/
initramfs.cpio`). The log itself is the proof the booted
initramfs carried the probe -- the `[rngprobe]` bytes exist.
F-3 is naming precision, not substance: zero userspace bytes
authored and the w19 probe binary both hold.

### (3) virtio_rng bind chain + negotiation -- VERIFIED

Guest-side bind (COM1 ordered subsequences; the shared UART
interleaves the probe's ioperm bytes with other writers
mid-line -- correctly pinned as subsequences, named honest):

```
[rngprobe] pci 00:04.0 vendor=0x1af4 device=0x1044 driver=virtio-pci
[rngprobe] virtio virtio2 id=0x0004 status=0x0000000f driver=virtio_rng
[rngprobe] hwrng avail=virtio_rng.0 none cur=virtio_rng.0 name=
```

Host-side negotiation verbatim (status-register writes):

```
36328: w17 rng io wr off=20 n=1 v=0x0      (reset)
36372: w17 rng io wr off=20 n=1 v=0x1      (ACKNOWLEDGE)
41812: w17 rng io wr off=20 n=1 v=0x3      (DRIVER)
42028: w17 rng io wr off=20 n=1 v=0xb      (FEATURES_OK)
```

plus the driver's table/config writes (`off=0/8/12` feature and
msix-address registers between :41824-:42004) and the final
census latching DRIVER_OK: `w17 rng done: cfg=192,28 io=18,34
dfeat=12 acc=4 st=13 dok=1 fok=2 qpgm=19 qen=1 vecw=4 isr=0
dcfg=0 bell=1` (:332476). Device inventory needles present:
`w13 virtio-rng present: pci 00:04.0 id 0x1044` (:12496),
`w11 virtio-blk present: pci 00:02.0 id 0x1042`, `w22
virtio-console present: pci 00:05.0 id 0x1043`.

### (4) Ring traffic + fp ring + byte-exact stream -- VERIFIED

Four `w13 rng head=` chain prints, each `descs=1 bytes=64`:

```
42432: w13 rng head=0 descs=1 bytes=64 fp=cf2e19c3d0f8df08
42464: w13 rng head=0 descs=1 bytes=64 fp=c78ba3cd9abd352b
53678: w13 rng head=0 descs=1 bytes=64 fp=43d4841baf68b654
258925: w13 rng head=0 descs=1 bytes=64 fp=0becbc29e372f98b
```

Re-derived the xorshift64* stream independently (seed
`0x57135EEDD11CE47E`; per 8-byte block: `s ^= s>>12; s ^= s<<25;
s ^= s>>27; emit (s * 0x2545F4914F6CDD1D) LE` -- the
`W13Entropy::fill` shape at `vmm_smoke/src/linux_leg.rs`
:6070-6093). Every printed fp lands exactly:

```
fp cf2e19c3d0f8df08 == stream[0..8]      (chain 0, pos 0)
fp c78ba3cd9abd352b == stream[64..72]    (chain 1, pos 64)
fp 43d4841baf68b654 == stream[128..136]  (chain 2, pos 128)
fp 0becbc29e372f98b == stream[192..200]  (chain 3, pos 192)
```

All four pairwise distinct. The guest's `dd` hex (COM1
subsequence at :58487, interleaved against another writer)
equals stream[64..128] verbatim -- chain 1's full fill, an
earlier-completed pool buffer, with the chain-1 print (:42464)
preceding the dd line:

```
stream[64..128] =
c78ba3cd9abd352b1093f67b0f0acb6de5f77ee71b8a4ba3
2717f7380e5898b7421c067b8dba0f26f6d3aeb85a81e1
65add8af4eb2c58c46e157c8e099b9290d
```

`w13 done: rng_present=1 rng_fills=4 rng_bytes=256
rng_needs_reset=0 rng_notify=1 req=4` (:332456) -- fills,
bytes, and request count all agree with the printed chains
(4 x 64 = 256). Print bound `*log < 16` confirmed in source.
fp ring mechanics verified in the diff: `fp: [[u8; 8]; 16]` on
`W13Entropy`, `print_fp8`, `f0 = entropy.fills` snapshot +
`fp=` print when `entropy.fills > f0`.

### (5) Model unchanged + production scope -- VERIFIED

`vmm_smoke/src/virtio/rng.rs` carries zero diff (`git diff
d7f7f2432..c103b6857 -- vmm_smoke/src/virtio/rng.rs` empty);
`CHUNK=512` per-descriptor fill slicing confirmed at rng.rs
:78,:325-330. The impl's full production delta is exactly
`vmm_smoke/src/linux_leg.rs` (cmdline tail + fp ring + leg
prints) and `init/src/loader.rs` (`stage_span` `base: 3888,
limit: 4010`, demand 122 = 105 PT_LOAD + 16 stack + DDENV --
the named sanctioned re-aim class; the run-1 denial at
`3888..4008` is recorded in the sidecar). Zero
kernel/src/shared/tools/linux-guest bytes, as claimed.

### (6) MSI-X completion -- VERIFIED-IN-SUBSTANCE, MISATTRIBUTED-IN-CITATION (F-1)

The claim that a real completion interrupt was delivered (not
just polled) holds: `w14 rng done: ... en=1 vec=0x0,0x1,0xffff
vprog=2 tblwr=10 tblrd=4 pba=0 dec=4,0,0,0 msi=4,0,0,0,0,0`
(:332462) and four `w14 irq inject addr=0xfee00000 data=0x24`
lines sit each exactly one line ahead of each `w13 rng head=`
print:

```
42431: w14 irq inject addr=0xfee00000 data=0x24  -> 42432 chain0
42463: w14 irq inject addr=0xfee00000 data=0x24  -> 42464 chain1
53677: w14 irq inject addr=0xfee00000 data=0x24  -> 53678 chain2
258924: w14 irq inject addr=0xfee00000 data=0x24 -> 258925 chain3
```

But the cited vector is wrong. `data=0x21` appears exactly once
in the whole log, at :41763, followed by `w22 rx head=0
bytes=26` and `w17 door ipi=0x0x21 held if=0` -- it is the
virtio-console rx queue's delivery. Attribution table for all
35 `w14 irq inject` lines:

```
data=0x21 x1  -> w22 rx head=0          (console rxq)
data=0x22 x28 -> w22 tx / con txq       (console txq)
data=0x24 x4  -> w13 rng head=          (rng requestq)
data=0x25 x2  -> w11 svc                (blk)
```

and the per-device census agrees exactly: con `msi=29`
(1+28), rng `msi=4`, blk `msi=2`, net `msi=0` -- sum 35 =
`w14 done: msi_seen=35 latched=35 msi_delivered=9`. The
w19-era doc legitimately cited `data=0x21` because that
carrier presented no console and the guest's vector allocator
gave rng's table entry the data word 0x21; the w24 surfaces
carried the citation forward unchanged into a run whose
console claims 0x21/0x22 first.

The impl pin's check compounds it: `want.push(0x20 + v)` maps
the vec= TABLE-ENTRY INDICES {0x0,0x1} to a fabricated
want-set {0x20,0x21} -- `data=0x20` has no inject at all --
then `hit` passes on the console's single `0x21`. The check
never observes `0x24`; it stays green if the rng queue
delivers zero interrupts. `vec=` prints the programmed table
indices (verified via `msix_decide` at pci.rs :1356 -- the
vector selects the TABLE ENTRY whose (addr,data) the guest
wrote), not data words.

### (7) "FIRST real virtio_rng userspace read" -- FALSIFIED (F-2)

`kernel/logs/w19-rng-bind/carrier-release.host-smp1-m768.log`
:56859 already committed:

```
[guest] [rngprobe] dd rc=64 bytes=64 hex=c78ba3cd9abd352b1093
        f67b0f0acb6d...
```

-- the same probe binary, the same `dd bs=64`, the identical
seeded bytes (the stream is deterministic). The w19 review
(`docs/review/REVIEW-W19-RNG-BIND.md`) re-derived it as "the
gated rngprobe userspace read" and re-scored the chain split.
The w24 doc's own line 6 concedes "w19 proved the bind+read
path under its own gate", yet the title (:1), the TRACK-U row
("no guest data path through it had ever been proven"), and
the impl commit subject all repeat the unqualified FIRST.
What is genuinely new here: the byte-exact fp-ring
verification (stream re-derived and matched) and the first
read on the current cmdline since w20 dropped the `rngprobe`
token -- the honest framing. F-2.

### (8) Regression legs + teardown -- VERIFIED

Same boot: `w17 blk done ... dok=1 fok=2 dcfg=2 bell=1`
(:332475), `w17 con done ... dok=1 fok=2 dcfg=2` (:332478),
`w22con done: present=1 st=15 bell=2 txk=1 rxk=1 txc=28
txb=35 rxc=1 rxb=26` (:332477), net presented but never
fired (`w14 net done ... msi=0` -- consistent: no net traffic
was claimed). Clean teardown: `exiting; teardown via
SYS_PROCESS_EXIT` is the final line (:332494).

## Findings

### F-W24VR-REV-1 (m) -- MSI-X data vector misattributed across every surface

The lane doc (:57-59, :101-102), sidecar ("`data=0x21` -- the
rng queue's MSI-X delivery (guest-programmed table entry 0x1 ->
vector 0x21)"), impl commit subject line, and TRACK-U row all
cite `w14 irq inject addr=0xfee00000 data=0x21` as the rng
completion. In this log `data=0x21` is the virtio-console rx
queue's single delivery (:41763, followed by `w22 rx head=0`);
rng's delivered data word is `0x24` (x4, each one line before
its `w13 rng head=`; rng `msi=4` accounts for exactly those).
The citation is stale from the w19-era doc where rng genuinely
used `0x21` (no console presented). The impl pin
`carrier_log_msix_completion` fabricates the want-set:
`0x20 + vec_index` turns table indices {0x0,0x1} into
{0x20,0x21} (there is no `data=0x20` inject at all) and passes
on the console's delivery -- the rng queue's real vector is
never checked, so the test cannot detect rng delivering zero
interrupts. The substantive claim (a real MSI-X completion, not
polled) is verified independently via the `0x24` pairing.
FIXED: the pin asserts the rng requestq's actual delivered
data word -- the `data=0x24` injects adjacent to the `w13 rng
head=` prints -- and the doc/sidecar/TRACK-U name `0x24` (or
name the derivation honestly) instead of the stale `0x21`.

### F-W24VR-REV-2 (m) -- "the guest's FIRST real virtio_rng entropy read" falsified by the lane's own predecessor

w19-rng-bind's committed carrier logs the byte-identical
`dd rc=64 bytes=64 hex=c78ba3cd9abd352b...` userspace read at
:56859 -- same probe binary, same seeded stream -- and the w19
review re-derived it as the gated rngprobe read. The doc body
concedes this (:6) while the title, TRACK-U row, and commit
subject claim FIRST (the row even asserts "no guest data path
through it had ever been proven"). The honest novelty is the
byte-exact fp-ring verification plus the re-armed read on the
current shipped cmdline after w20's drop. FIXED: the title
line, TRACK-U claim cell, and commit-history surfaces name
that (e.g. first byte-exact-verified read / first read since
w19 under the current cmdline), not an unqualified FIRST.

### F-W24VR-REV-3 (n) -- "the shipped initramfs" names the wrong artifact

`docs/tracku/W24_VIRTIO_RNG.md` :18 says "The shipped
initramfs carries the w19 probe binary as-is". The only
committed initramfs, `kernel/payloads/linux/initramfs.cpio`,
is the w15-era stock pair (single glibc init + dev nodes) and
contains zero probe strings -- a reader verifying the named
artifact finds the claim false. The payload this carrier
boots is the runtime-built `target/linux-guest/initramfs.cpio`
(Buildroot recipe; `post-build.sh` stages
`/usr/bin/rng-probe`; the pack scripts note verbatim "the
committed kernel/payloads/linux pair is not modified"). Zero
userspace bytes authored and probe-as-shipped both hold; only
the artifact name is wrong. FIXED: the doc names the real
artifact (`target/linux-guest/initramfs.cpio` / the
tools/linux-guest payload recipe).

## Checked and waived

- COM1 interleave: every `[rngprobe]`/`dd` guest marker is
  pinned as an ordered subsequence of the `[guest] ` relay
  stream, and every expected byte is present in order -- the
  garbled mid-line bytes belong to the racing init/con-probe
  writers. Named bound; verified the extraction directly.
- `msi=` vs `msi_delivered`: the per-device `msi=<n>,...`
  field is the inject-side (latched-into-LAPIC) counter --
  rng=4 matches its four `data=0x24` injects -- while
  `msi_delivered=9` of `msi_seen=35` counts vectors the LAPIC
  drain consumed; per-vector consumption attribution is not
  printable (the bounded `w23 inj` trace filled with early
  `due`/`refl` entries). The claim "delivered, not polled" is
  still proven: the dd read completing is guest-side evidence,
  and every ledgers' sum is self-consistent (29+4+2=35). Named
  bound; no finding.
- `want` empty-check in the impl pin is trivially dead
  (vec= always carries non-0xffff entries) -- folded into F-1,
  not separate.
- Chain-2 attribution: `w13 rng head=` :53677-53678 sits
  between the `hwrng` print and the `dd` print -- the gated
  read's own service per the w19 split; :258924's chain is the
  post-read kernel pull. The doc does not over-attribute
  (bind fills + repost); consistent.
- Run-1 stage-span denial (4008) is a sidecar-recorded earlier
  run; the committed log is the passing run and the source
  carries the re-aim. Named.
- `w14 irq inject addr=0xfee00000` is the standard LAPIC
  message-address broadcast for every MSI-X message; the data
  word is the per-table-entry discriminator, not the addr.
- Merge hygiene at tip: single decl/MODS/ROWS/TRACK-U admit
  set, sorted positions verified, `.gitignore` negation
  `!kernel/logs/w24-virtio-rng/**/*.log` present (:523), zero
  committed conflict markers, authored bytes US-ASCII.

## Defect pins (expected-red until a corr lane heals)

- `defect_m_w24vr_rev1_msix_data_vector_misattributed` (F-1)
- `defect_m_w24vr_rev2_first_read_claim_falsified` (F-2)
- `defect_n_w24vr_rev3_shipped_initramfs_artifact` (F-3)

Reviewer: Devin (lane rev/w24-virtio-rng). Basis: independent
re-derivation only; zero production bytes authored; zero edits
to impl pins.
## Corrective addendum (corr-w24-virtio-rng)

All three findings are addressed on `corr/w24-virtio-rng`
(branched off the `wave1/integration` tip carrying this
review's merge, `e537abc0c`). Finding text above is
unchanged; each row names where the correction landed.
Every fix is doc/record-side -- the impl lane doc, the impl
sidecar, the impl TRACK-U row, the impl pin file's
extraction + comments, and the lib.rs END-decl comment --
with zero `kernel/src`/`shared`/`init`/`tools`/`vmm_smoke`
bytes. No corrective carrier re-run is owed: every finding
is an evidence-attribution or claim defect against
already-committed artifacts, and the committed canonical
log stays the runtime evidence under the frozen pins. The
merged impl commit subject (`w24-virtio-rng: guest's
first real virtio_rng entropy read e2e`) and its verbatim
quotes (the sidecar's `PR:` field) are immutable history;
every live claim surface now names the honest novelty.

| id | status | closure |
| --- | --- | --- |
| F-W24VR-REV-1 | CLOSED | The lane doc (mechanism bullet + evidence needles), the impl sidecar (VERDICT + EVIDENCE + SCOPE lines), the TRACK-U `| w24-virtio-rng |` row, and the impl pin's `carrier_log_msix_completion` all now name the rng requestq's real delivered data word `0x24` with the queue-attribution proof: four injects, each one line before its `w13 rng head=` chain print, rng `msi=4` accounting for exactly those; the console rx/tx queues own `0x21`/`0x22` and blk `0x25` in this run's allocation. The pin no longer fabricates a want-set from `vec=` TABLE-ENTRY indices: it extracts rng's own deliveries (every inject whose next device print is a `w13 rng head=`) and asserts each data word == `0x24` with the count == the `msi` census -- it now fails if rng delivers zero interrupts. Re-derived in `corr_rev1_msix_vector_attributed`. |
| F-W24VR-REV-2 | CLOSED | The doc title line, the TRACK-U claim cell, the impl pin header, and the lib.rs END-decl comment now name the honest novelty: the guest's first byte-exact-verified virtio_rng entropy read and the first userspace read on the shipped cmdline since w19's own gated proof -- the unqualified FIRST headline and the "no guest data path through it had ever been proven" phrasing are gone. Re-derived in `corr_rev2_first_claim_retitled` (w19's byte-identical committed `dd` read is re-matched live off its own log). |
| F-W24VR-REV-3 | CLOSED | The lane doc (`## The path`), the impl pin comments (header + bind-evidence note), the sidecar SCOPE note, and the lib.rs END-decl comment now name the booted artifact: the runtime-built `target/linux-guest/initramfs.cpio` of the tools/linux-guest Buildroot recipe (`post-build.sh` stages `/usr/bin/rng-probe`); the committed `kernel/payloads/linux/` pair is unmodified. Re-derived in `corr_rev3_initramfs_artifact_named` (the committed cpio is re-scanned for probe strings -- zero -- and the staging recipe re-read). |

Defect pins:
`defect_m_w24vr_rev1_msix_data_vector_misattributed`,
`defect_m_w24vr_rev2_first_read_claim_falsified`, and
`defect_n_w24vr_rev3_shipped_initramfs_artifact` assert the
corrected states and flip green on this branch with zero
edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w24_virtio_rng.rs`.
