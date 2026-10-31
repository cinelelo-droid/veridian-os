# REVIEW: w19-rng-bind (hostile independent review)

Lane: `rev-w19-rng-bind` (branch `rev/w19-rng-bind`)
Subject: `feat/w19-rng-bind`, PR #264, merged at
`8c47187e5b38c522c88566f3b657ca53a8a8c9ee` (lane commit
`b0f936826` over its branch base `1c85d13fc`; merge fused with
`f6dcccba1` = the w19-second-boot tip -- `domain_stack_pages`
unioned at 16, `stage_span` at 4001)
Doc under review: `docs/tracku/W19_RNG_BIND.md`
Canonical log under review:
`kernel/logs/w19-rng-bind/carrier-release.host-smp1-m768.log`
(re-hashed sha256
`3c198836ffa5a13080092efdf173570a775ef59809922bc99a42699f958a0a7b`,
301,327 lines -- matches the cmd.txt sidecar's citation;
**not** the doc's citation, see F-W19RB-REV-3)
Cross-review logs:
`kernel/logs/w17-userspace-bind/carrier-release.host-smp1-m768.log`
(the `acb2fecc9`-era GOOD run) and
`kernel/logs/w19-net-traffic/carrier-release.host-smp1-m768.log`
(the wedge-era run)
Companion evidence doc: `docs/review/REVIEW-W19-RNG-BIND-EVIDENCE.md`;
verbatim slices committed at `kernel/logs/rev-w19-rng-bind/evidence-slices.log`
Scope: read-only on production files and lane files; every claim
re-derived independently from the committed artifacts, the
vmm_smoke model source, the upstream virtio-pci driver source,
and the paired FAILED-list diffs (two pairings: the lane's own
`1c85d13fc -> b0f936826` and the integration merge
`f6dcccba1 -> 8c47187e5`).

Verdict: **REVISE** -- 0 critical / 0 major / 4 minor / 1 note.

The headline claim re-derives SOUND: `virtio-pci` binds
`00:04.0` (device id `0x1044`), `virtio_rng` binds on the virtio
bus (`status=0x0000000f` = DRIVER_OK), `virtio_rng.0` registers
as `rng_current`, the gated `rngprobe` userspace read on
`/dev/hwrng` returns 64 bytes served byte-exact on the
requestq, and the completions interrupt over MSI-X
(`data=0x21` x4 rng + `data=0x22` x1 blk; `dec=4,0,0,0
msi=4,0,0,0,0,0`; `msi_delivered=5 msi_seen=5 latched=5`;
`req=4` drains). All three stacked fixes are real and
architecturally right: the old `_CRS` `DWordMemory
[0x100000,0x3FFFFFFF]` did overlap e820 RAM structurally, the
new `[0x40000000,0xEFFFFFFF]` window is inside the kernel's own
computed PCI gap and is exercised end-to-end (all six BARs
`: assigned` inside it); the 8->12 stack arm is honest tuning
and the merge union at 16 covers it; the length-0 `DEVICE_CFG`
cap genuinely is invalid per spec (upstream
`vp_modern_map_capability` rejects `length <= start` with the
verbatim-quoted `bad capability len` message) and the omission
is spec-legal, chain-truncation correct, and proven by the
guest accepting the shortened chain e2e. Config delta is the
minimal two lines; the payload is the recipe-built 7.1.13
buildroot image, not the committed Alpine artifact. Zero
`kernel/src`/`shared`/`tools`-outside-linux-guest bytes in the
merge delta.

The findings are all precision/citation defects, not code
defects: the doc's causal story for F-W19RB-1 is provably
incomplete against the `acb2fecc9` counterexample (the same
overlapping `_CRS` did not stop MEM BAR assignment then -- the
kernel's e820-fallback windowing covered it), so the fix may be
partially masking an un-isolated wedge trigger rather than
closing it (the claim-5 interaction); the `req=4` attribution
("three pool fills at bind, one the gated read") is wrong on
the drain timeline; the doc's evidence stamp cites a sha and
line count that match neither the committed log nor the lane's
own sidecar; and the "adds 26 names" expected-red claim
over-counts -- a clean-tree re-derivation of the exact claimed
pairing adds 21 (all in the named list), the other five being
dirty-worktree artifacts misclassified as moved literals.

## Verified claims (independent re-derivation)

### C-1 The virtio_rng bind chain is verbatim -- SOUND

Guest-side chain, committed carrier log:

    :47428 [rngprobe] ... w19 rngprobe begin
    :47869 [rngprobe] wait=0
    :49553 [rngprobe] pci 00:04.0 vendor=0x1af4 device=0x1044
           driver=virtio-pci
    :51339 [rngprobe] virtio virtio2 id=0x0004 status=0x0000000f
           driver=virtio_rng
    :52913 [rngprobe] hwrng avail=virtio_rng.0 none
           cur=virtio_rng.0 name=
    :56859 [rngprobe] dd rc=64 bytes=64 hex=c78ba3cd9abd352b...

`0x1044` is the transitional virtio-pci device id for RNG
(base 0x1040 + device type 4); `virtio2 id=0x0004` on the
virtio bus is the same device-type id; `status=0xf` =
ACKNOWLEDGE|DRIVER|FEATURES_OK|DRIVER_OK; `rng_current
virtio_rng.0` means the hwrng core registered it and it is the
current entropy source. Model side agrees:
`w13 virtio-rng present: pci 00:04.0 id 0x1044` (:12404) and
the guest reads the same ids out of the IO-window common cfg
(`w17 rng cfg rd off=0 n=4 v=0x10441af4` :22838/:32694,
`off=2 n=2 v=0x1044` :23298). The cmdline token that arms the
gate is verbatim in the guest's own command line (:16820,
`... pfprobe loglevel=3 nohz=off rngprobe`).

### C-2 `req=4` drains and `msi_delivered=5` re-derive -- SOUND with an attribution defect

Four identical requestq services, each `head=0 descs=1
bytes=64`, each immediately preceded by an MSI-X inject
`addr=0xfee00000`:

    :41942/:41943  data=0x21 -> drain 1
    :41974/:41975  data=0x21 -> drain 2
    :42659         data=0x22              (blk, not rng)
    :52925/:52926  data=0x21 -> drain 3
    :192181/:192182 data=0x21 -> drain 4

Final census verbatim: `w13 done: rng_present=1 rng_fills=4
rng_bytes=256 rng_needs_reset=0 rng_notify=1 req=4` (:301299);
`w14 rng done: cfg=192,28 bar=6,10 capwr=2 en=1 fm=0
vec=0x0,0x1,0xffff vprog=2 tblwr=10 tblrd=4 pba=0
dec=4,0,0,0 msi=4,0,0,0,0,0` (:301304); `w14 done:
msi_delivered=5 msi_seen=5 latched=5` (:301305); `w17 rng done:
cfg=192,28 io=18,34 dfeat=12 acc=4 st=13 dok=1 fok=2 qpgm=19
qen=1 vecw=4 isr=0 dcfg=0 bell=1` (:301314). Every number the
doc and TRACK-U quote is present verbatim: req=4, msi=4+1=5,
dec=4, dok=1, fok=2, qpgm=19, qen=1, vecw=4, isr=0, dcfg=0,
bell=1, io=18,34.

The doc's mechanism attribution does NOT survive re-derivation:
it claims "three kernel-side hwrng pool fills at bind, one the
gated read". The log ordering disproves the 3+1 split: drains
1-2 (:41943/:41975) precede `rngprobe begin` (:47428) -- they
are kernel-side pool fills during bind/boot. Drain 3 (:52926)
lands between the probe's `hwrng` print (:52913) and its `dd`
print (:56859) -- that is the gated read's service (a read
must be served before it can print its bytes). Drain 4
(:192182) post-dates the completed read by ~135k lines, inside
the dmesg-replay window -- a later kernel-side pull, not the
read and not "at bind". Re-derived attribution: **2 bind-time
fills + 1 gated read + 1 post-read kernel pull** -- same
aggregate (4), different split. Charged at F-W19RB-REV-2.

### C-3 F-W19RB-1 (_CRS window overlap) -- the defect and fix are REAL; the causal story is incomplete

Base state verified at byte level: the pre-merge
`vmm_smoke/src/boot/acpi.rs` `DSDT_AML` decodes the second
`DWordMemory` as gran=0, min=`0x100000`, max=`0x3FFFFFFF`,
trans=0, len=`0x3FF00000` -- and the zeropage e820 emits
`RAM [0, ram_size)` with `ram_size >= 256 MiB` (GUEST_RAM_FLOOR
in consumer.rs), so `[0x100000, 0x3FFFFFFF]` intersect
`[0, 0x10000000)` is structural, not incidental: for every
memory profile above 1 MiB the window's low 255 MiB collide
with System RAM. The old window was a genuine conflict.

New state verified the same way: `DWordMemory`
`[0x40000000, 0xEFFFFFFF]`, len `0xB0000000` -- inside the
guest's own computed PCI gap (`[gap 0x10000000-0xffffffff]
available for PCI devices` in the replay), disjoint from all
four e820 entries, and below the LAPIC/IOAPIC/HPET band
(0xFEC00000+). Guest-side acceptance is verbatim:
`pci_bus 0000:00: root bus resource [mem
0x40000000-0xefffffff window]` (:145915), then all six BARs
enumerate and assign inside it -- BAR1s at 0x40000000 /
0x40002000 / 0x40005000, BAR3s at 0x40003000 / 0x40004000 /
0x40006000, IO BARs 0x1000/0x1400/0x1800 (`: assigned`
:189991-208277), the model commits them (`w11/w12/w13 bar3
committed gpa=0x40003000/0x40004000/0x40006000` :35095-35207),
and all three `virtio-pci ... enabling device (0000 -> 0003)`
lines print (:223046/:225225/:227404). The fix is
architecturally right, not shifted-to-silence.

The incomplete part is the causal claim: the doc states the
kernel "dropped the whole MEM window ... every virtio MEM BAR
failed `can't assign; no space`". The `acb2fecc9`-era committed
log disproves the conflict alone as the mechanism: that era
carried the **identical** overlapping `_CRS` (same
`DSDT_AML`) against a *simpler* e820 map (no w17r payload RSV
entries: `RAM [0x100000, 0xfffffff]` continuous, w17 log
:18621/:19505/:20338) and the guest still assigned every MEM
BAR -- `w11/w12/w13 bar3 committed gpa=0x10003000/0x10004000/
0x10006000` (:34125/:34146/:34237), i.e. just above the 256 MiB
RAM top, inside the e820-derived fallback window the kernel
builds when it drops a conflicting `_CRS` (`PCI: Using E820
reservations for host bridge windows`). Since the same conflict
with a working fallback assigned BARs then, the wedge-era
failure to assign them needs at least one more trigger -- and
no committed wedge-era log shows a `can't assign` line or any
dmesg replay (the w19-net-traffic log has neither; its census
shows `b1=0x0`). Charged at F-W19RB-REV-1 / interaction, below.

### C-4 F-W19RB-2 (stack underflow) -- SOUND; the 16-page union supersedes cleanly

The lane's own head (`b0f936826`) re-aims the vmm_smoke arm of
`init/src/loader.rs::domain_stack_pages` 8 -> 12 and
`stage_span` limit 3989 -> 3994. The merge union keeps
w19-second-boot's larger re-aim: at `8c47187e5` the arm returns
**16** and `stage_span` is 3888..4001 -- the 16-page arm covers
the lane's measured 12-page bound by construction, so the union
is the correct resolution and the merge commit message says so
("stack 16 covers rng 12; stage_span 4001"). The lane's stated
mechanism (EPT-exit storm on the first BAR-touch overflowing
the 8-page stack, deterministic `[USERFAULT] thread 7` at
`cr2=0x7ffffffe7fc0` = 0x40 below the 32 KiB base) is plausible
and consistent with the w14-userfault-thread7 sizing
convention, but the failing run is not committed -- the
specific `cr2` value is unverifiable from committed artifacts
(folded into F-W19RB-REV-5). The fix direction is confirmed by
the post-fix carrier running to userspace e2e.

### C-5 F-W19RB-3 (length-0 DEVICE_CFG cap) -- SOUND; the cap was invalid, not the guest too strict

Upstream `drivers/virtio/virtio_pci_modern_dev.c`
(`vp_modern_map_capability`): `if (length <= start)` emits
`dev_err(... "virtio_pci: bad capability len %u (>%u
expected)")` -- the lane's quoted guest rejection
`bad capability len 0 (>0 expected)` matches that message
verbatim, and a `cap_len = 0` cap cannot even hold the
16-byte `virtio_pci_cap` header it points at. So the kernel's
rejection is spec-faithful and the model was wrong to emit the
cap. The fix (`vmm_smoke/src/virtio/pci.rs`): when the rng
`device_cfg` is empty the emit is skipped and the isr cap's
`next` is zeroed -- the device cap was already last in the
chain (next=0), so nothing is orphaned, and virtio spec
requires no device-cfg cap for a device with no config space.
Proven end-to-end: the guest accepts the truncated chain
(status 0xf, virtio_rng bound). The specific guest `bad
capability len 0` line is not committed (pre-fix bring-up
run), so the mechanism is verified by upstream source + the
post-fix bind, not by a committed rejection line.

### C-6 Config delta + payload rebuild -- SOUND

`tools/linux-guest/linux.fragment` grows exactly
`CONFIG_HW_RANDOM=y` and `CONFIG_HW_RANDOM_VIRTIO=y`; nothing
else. `post-build.sh` stages the static `rng-probe` binary into
the rootfs; `rootfs-overlay/init` gates it on
`grep -qw rngprobe /proc/cmdline`, ordered before the pfprobe
block -- matching the cmdline order (`rngprobe` is the last
token). The carrier ran the recipe-built Buildroot 7.1.13
kernel (`Linux version 7.1.13 (buildroot@buildroot)`
:15314), not the committed Alpine 6.6.14 payload -- the hwrng
bind itself proves `CONFIG_HW_RANDOM_VIRTIO` was effective in
the run's image. The committed carrier `cmd.txt` sidecar
records the documented recipe verbatim
(`tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu
host --smp 1 --memory 768 --release ...`).

### C-7 Pin honesty and scope -- SOUND

`r_w19_rng_bind.rs` (610 lines, 12 `#[test]`) asserts only
present evidence: source needles, model-behavior tests
(requestq byte-exact service, MSI-X delivery decision),
config/gate/cmdline/init wiring, leg `req` census wiring, and
verbatim carrier-log evidence (bind chain, drain bytes, w17
fields, req, msi_delivered, tblwr, dmesg replay, bookkeeping).
The only `!` asserts are `!needs_reset` and `!is_empty` --
present-state checks, not absence-pinning. The re-aimed
`r_w17_userspace_bind::rng_absence_is_config_honest` now
asserts `cfg.contains("CONFIG_HW_RANDOM_VIRTIO=y")` under the
`// Re-aim (w19-rng-bind)` tag with its doc comment updated --
the honest-presence re-aim, not silent removal. Merge delta
file list matches the whitelisted set exactly:
`vmm_smoke/src/{boot/acpi.rs,linux_leg.rs,virtio/pci.rs}` +
`init/src/loader.rs` + `tools/linux-guest/{linux.fragment,
post-build.sh,rootfs-overlay/init,src/rng-probe.c}` + lane
docs/logs/pins; zero `kernel/src`, `shared`, abi bytes. The
`.gitignore` negation `!kernel/logs/w19-rng-bind/**/*.log` and
the three lib.rs admits are present.

### C-8 Expected-red classification -- re-derived: the direction is honest, the count is wrong

Two independent pairings:

* **The lane's own pairing** (`1c85d13fc -> b0f936826`,
  reproduced on clean worktrees): base `8708 passed / 472
  failed` -- matching the sidecar's base totals exactly -- vs
  head `8699 / 493` (the sidecar claims 8695/497). Sorted
  FAILED-name diff: **21 names added, 0 healed**. All 21 are in
  the sidecar's named list and all are genuine moved-literal
  classes (stage_span/domain-stack pins + the two
  r_rev_w17_userspace_bind CRS literals). The sidecar claims
  "adds 26 names, all pinning literals the lane's three code
  edits legitimately moved" -- 5 names do not reproduce: the
  four `review_bookkeeping` pins on r_rev_w18_starve_bound /
  r_rev_w18_syscall_census / r_rev_w19_reset_trampoline /
  r_rev_w19_vm_reset_op and the re-aimed rng-absence pin.
  Those bookkeeping pins assert `git diff --name-only HEAD`
  worktree cleanliness over production paths; on a clean tree
  they stay green -- they flip only if the suite ran on a
  dirty/pre-commit worktree. The re-aimed absence pin flips
  only if the suite ran before the re-aim edit landed. So the
  26-name claim is reproducible only as a dirty-tree artifact:
  21 real moved-literal flips + 4 worktree-cleanliness flips +
  1 pre-re-aim flip -- none of which are "literals the lane's
  code edits moved". Charged at F-W19RB-REV-4.
* **The integration pairing** (`f6dcccba1 -> 8c47187e5`, what
  the merge actually changed on wave1/integration): adds
  exactly **2** names -- `r_rev_w17_userspace_bind::
  dsdt_pci0_hand_decoded` and `::named_bounds_verified`, both
  review-frozen literals the lane predicted (the moved `_CRS`
  window literal and the rng-bound-truth literal). The other
  ~19 names on the lane's list already stand red at
  `f6dcccba1` courtesy of the w19-second-boot merge (stack 16 /
  stage_span 4001 landed there first; the union left them
  unmoved), so the merge's own delta is exactly the 2
  CRS-window pins. Every name in the lane's 26-name list is a
  real expected-red class; nothing untagged flipped; nothing
  healed.

### C-9 Interaction with w19-probe-wedge -- partially addresses; may partially mask

Named plainly: the `_CRS` fix **partially addresses** the
wedge's surface failure (MEM BARs now assign and the blk + rng
datapaths run end to end) and **may partially mask** the
wedge's true mechanism -- under committed evidence the
conflict alone never caused the assignment failure
(C-3 counterexample), so the wedge-era failure had a second
trigger somewhere in the e820-fallback/assignment path that
the valid `_CRS` window now bypasses entirely. If that trigger
still exists, the fix routes around it; it is not proven to
remove it. The net residual (`virtio_net` probe `-12` on
`bad notification offset 1 (x 4096) for queue 1 > 4`
:237914/:240577/:243251 -> `probe ... failed with error -12`
:245793) is a separate, shallower model defect -- the notify
cap's BAR window fits queue 0 only -- owned by
w19-net-traffic and unchanged by this lane.

## Findings

### F-W19RB-REV-1 (m) -- the F-W19RB-1 causal chain is provably incomplete; the fix may mask the wedge's un-isolated trigger

The doc asserts the wedge-era mechanism end to end: `_CRS`
overlap -> "kernel dropped the whole MEM window" -> "every
virtio MEM BAR failed `can't assign; no space`". The committed
`acb2fecc9`-era log is a live counterexample: the identical
overlapping window was emitted and the kernel's e820-fallback
windowing still assigned every BAR3 (at 0x10003xxx, just above
the 256 MiB RAM top). So "conflict -> window dropped -> no BAR
assignment" was not, by itself, sufficient -- the wedge era
must additionally have lost the fallback path (or some other
stage), and the committed wedge-era log contains no dmesg
replay or `can't assign` line to isolate it (consistent with
the w19-net-traffic bisect ending `(acb2fecc9..f4cf74778]`
un-isolated). The `_CRS` fix is still correct and verified --
the window is accepted and every BAR assigns inside it -- but
because the valid window now bypasses the fallback path, the
fix **routes around a possibly-still-present trigger**; the
delivery documents it as closed-with-mechanism rather than
fixed-with-ambiguity-named. Corrected state: the doc names the
counterexample (same conflict, fallback covered it) and the
residual ambiguity -- "fix verified, wedge mechanism isolation
incomplete; if the fallback-path trigger persists it is now
masked, not removed" -- or commits wedge-era `can't assign`
evidence that makes the single-cause claim provable.

### F-W19RB-REV-2 (m) -- the `req=4` attribution is wrong on the drain timeline

Doc: "Four requestq chains drained: three kernel-side hwrng
pool fills at bind, one the gated `read`." Re-derived: drains
1-2 at :41943/:41975 precede `rngprobe begin` (:47428) = two
bind/boot fills; drain 3 at :52926 between the `hwrng` print
(:52913) and the `dd` print (:56859) = the gated read's
service; drain 4 at :192182 post-dates the completed read
(mid-dmesg-replay) = a later kernel-side pull. So the true
split is 2 bind fills + 1 read + 1 post-bind pull, not 3+1 --
the aggregate is right, the timeline attribution is not.
Corrected state: the doc states the re-derived split (or drops
the per-drain attribution to the provable "kernel fills + the
gated read = 4").

### F-W19RB-REV-3 (m) -- the doc's evidence stamp matches neither the committed artifact nor the lane's own sidecar

Doc section "Evidence" cites `sha256 082d3cbfe3471f19` and
`301,312` lines. The committed log is sha256
`3c198836ffa5a13080092efdf173570a775ef59809922bc99a42699f958a0a7b`,
301,327 lines -- and the lane's own carrier `cmd.txt` sidecar
records that same real sha and `iter1_terminal_marker` +
`exit_status=0`. The doc stamp is a stale bring-up value: a
15-line difference is consistent with the log being
re-captured or the stamp copied from a draft run. Every quoted
line re-derives verbatim against the committed artifact, so
the evidence content stands; the citation does not. Corrected
state: the doc cites the committed artifact's real sha
(`3c198836ffa5a130...a0a7b`) and line count (301,327).

### F-W19RB-REV-4 (m) -- the "adds 26 names" expected-red claim over-counts; 5 names are dirty-tree artifacts

Re-derived on clean worktrees, the lane's own pairing adds 21
FAILED names, not 26 -- and all 21 are in the sidecar's list.
The 5 non-reproducing names are not literals the lane's edits
moved: four `review_bookkeeping` pins that assert `git diff
HEAD` cleanliness (they flip iff the suite ran on a dirty
worktree) and the re-aimed `rng_absence_is_config_honest` pin
(which flips iff the suite ran before the re-aim was written).
A suite run taken mid-edit -- after the code changes, before
the re-aim + commits -- produces exactly the claimed shape
(21 + 4 + 1 = 26, head totals 8695/497 vs my 8699/493).
Over-reporting is the safer direction and every real drift is
honestly classified, but the sidecar presents worktree-state
artifacts as lane-moved literals and the count does not
reproduce on the committed tree. Corrected state: the sidecar
names the clean-tree 21-name diff (and, as context, the
integration-level delta of exactly 2) and calls the extra five
what they are -- artifacts of a pre-commit suite run, not
code-moved literals.

### F-W19RB-REV-5 (n) -- bookkeeping drift and uncommitted bring-up citations

(a) TRACK-U row says "11 tests"; the pin file has 12 `#[test]`
fns. (b) The row narrates the lane-internal numbers (stack
8->12, stage_span 3994) without noting the merged-union
outcome (16, 4001) a reader sees at the integration tip.
(c) Two quoted bring-up artifacts are not committed: the
deterministic `cr2=0x7ffffffe7fc0` USERFAULT line (the failing
run was never committed -- mechanism plausible, value
unverifiable) and the `virtio_pci: bad capability len 0
(>0 expected)` guest line (same era; mechanism verified via
upstream source, line unverifiable in committed evidence).
(d) Latent model nit: the new `_CRS` window floor is fixed at
0x40000000 while `ram_size` is `max(need, 256 MiB)` -- a
>1 GiB guest profile would re-overlap the window's low end;
the current 768 MiB profile is safe by >256 MiB of margin.
Corrected state: the row says 12, names the union outcome,
and the doc marks the two bring-up citations as uncommitted.

## Deliverables

* Review doc (this file) + verbatim evidence:
  `docs/review/REVIEW-W19-RNG-BIND-EVIDENCE.md` and
  `kernel/logs/rev-w19-rng-bind/evidence-slices.log`
  (line-numbered extracts; the `.gitignore` negation
  `!kernel/logs/rev-w19-rng-bind/**/*.log` covers the dir).
* Pin file `kernel/tests/r01a-host/src/r_rev_w19_rng_bind.rs`:
  green re-derivation pins (log identity, bind chain, drain/MSI
  census, `_CRS` decode both states, stack union, cap-chain
  fix, config delta + gate, pin honesty/scope, counterexample
  evidence) + `defect_m_w19rb_rev1..4` + `defect_n_w19rb_rev5`
  asserting the corrected state of each finding (expected-red
  until a corr lane flips them) + `review_bookkeeping`.
* Sidecar `kernel/logs/solo-integration/rev-w19-rng-bind.cmd.txt`
  with the paired-diff protocol and gate commands.
* TRACK-U `| w19-rng-bind-rev |` END row; lib.rs x3 admits
  (sorted MODS insert, sorted ROWS insert pair-adjacent to the
  impl row, END `pub mod` decl); `.gitignore` +1 negation.
* Zero production bytes: review doc + evidence + pins +
  bookkeeping only.

## Corrective addendum (corr-w19-rng-bind)

All five findings are addressed on `corr/w19-rng-bind`
(branched off the wave1/integration tip carrying this
review's merge plus the corr-w19-net-traffic union,
904bd0ce9). Finding text above is unchanged; each row names
where the correction landed. corr (w19-rng-bind):
doc/evidence-honesty closures on the impl lane's own doc +
sidecar + TRACK-U row -- zero production bytes, zero edits
to the review pin file.

| id | status | closure |
| --- | --- | --- |
| F-W19RB-REV-1 | CLOSED | `docs/tracku/W19_RNG_BIND.md` (F-W19RB-1 caveat) + `kernel/logs/solo-integration/w19-rng-bind.cmd.txt` now name the counterexample and the residual: the committed `acb2fecc9`-era w17 log ran the identical overlapping `_CRS` and still committed every BAR3 at 0x1000x000 via the kernel's e820-derived fallback windowing, so the wedge era additionally lost the fallback path (no committed wedge-era log isolates it -- no `can't assign` line, no dmesg replay). The wording is now fix-verified with the ambiguity named: the valid window bypasses the fallback path, so a persisting second trigger is masked, not removed. |
| F-W19RB-REV-2 | CLOSED | the doc's per-drain attribution now matches the re-derived order -- two bind/boot fills (drains 1-2 precede `rngprobe begin`), one the gated read's own service (drain 3 between the `hwrng` and `dd` prints), one post-read kernel-side pull (drain 4 ~135k lines later inside the dmesg-replay window). The "three kernel-side hwrng pool fills at bind" claim is gone from doc and sidecar (the sidecar's BOUNDS bullet carries the same corrected split). |
| F-W19RB-REV-3 | CLOSED | the doc's Evidence stamp now cites the committed artifact: sha256 `3c198836ffa5a13080092efdf173570a775ef59809922bc99a42699f958a0a7b`, 301,327 lines -- matching the lane's own carrier `cmd.txt` record; the stale `082d3cbfe3471f19`/301,312 stamp is gone. |
| F-W19RB-REV-4 | CLOSED | the impl sidecar now names the clean-tree 21-name paired diff (all in the named list) and, as context, the integration-merge delta of exactly 2 (the two `r_rev_w17_userspace_bind` CRS literals); the extra five are called what they are -- four `review_bookkeeping` worktree-cleanliness flips plus the pre-re-aim rng-absence flip, artifacts of a suite run taken mid-edit on a dirty worktree, not literals the lane's code edits moved. |
| F-W19RB-REV-5 | CLOSED | the `| w19-rng-bind |` TRACK-U row now says 12 tests and names the merged-union outcome (arm 16 pages + stage_span 4001, the w19-second-boot re-aim covering the lane's measured 12); the doc names the union the same way and marks both bring-up citations (`cr2=0x7ffffffe7fc0`, `virtio_pci: bad capability len 0`) as uncommitted -- verified by upstream source + post-fix bind instead. |

Defect pins: `defect_m_w19rb_rev1_crs_causal_incomplete`,
`defect_m_w19rb_rev2_req4_attribution`,
`defect_m_w19rb_rev3_evidence_stamp_mismatch`,
`defect_m_w19rb_rev4_expected_red_overcount`, and
`defect_n_w19rb_rev5_bookkeeping_drift` assert the corrected
state and flip green on this branch with zero edits to
`r_rev_w19_rng_bind.rs`. Addendum edits are marked
`corr (w19-rng-bind):`.
