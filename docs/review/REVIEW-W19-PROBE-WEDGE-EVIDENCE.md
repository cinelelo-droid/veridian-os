# REVIEW-W19-PROBE-WEDGE -- evidence

Hostile-review evidence for `rev-w19-probe-wedge` (the w19-probe-wedge
delivery, PR #265, lane head `c2c9096fc`, merged `4a02bf576` into the
w19-rng-bind tip `8c47187e5`). Every line below was re-derived from
committed bytes at the union tip, not trusted from the lane docs.
Companion findings doc: `REVIEW-W19-PROBE-WEDGE.md`.
Verdict: **REVISE** -- 0c/1M/2m/2n (F-W19PW-REV-1 .. F-W19PW-REV-5).

## Artifacts under review

- Union tip: `4a02bf576` (merge of wedge `c2c9096fc` into rng `8c47187e5`).
- Fix: `vmm_smoke/src/boot/acpi.rs` (`emit_dsdt`/`emit_all` take
  `crs_mem_min`; last DWordMemory `_MIN`/`_LEN` patched per boot).
- Canonical post-fix log:
  `kernel/logs/w19-probe-wedge/carrier-release.host-smp1-m768.log`
  -- 100,583 lines, sha256 `a511a46e20ee130bd07682a80d81cccdc6825cc998ef07b371b1df94330cd4f8`.
- Wedged (pre-fix) log:
  `kernel/logs/w19-net-traffic/carrier-release.host-smp1-m768.log`
  -- 84,691 lines, sha256 `9f2d4291247f74af96903c6ff131c81ca3358db8ea1d637bab4e48836944896b`.
- Lane doc: `docs/tracku/W19_PROBE_WEDGE.md`; sidecar
  `kernel/logs/solo-integration/w19-probe-wedge.cmd.txt`.
- Slice copies of the verbatim evidence live under
  `kernel/logs/rev-w19-probe-wedge/*.log`.

## VERIFY-1 -- the mechanism (e820 reserves overlap the _CRS window)

Code (`vmm_smoke/src/linux_leg.rs:2951-2967`): `w17r_reserve_payload`
appends two `E820_TYPE_RESERVED` entries onto `zeropage::build`'s
stock two-entry table (`[0,ram_size)` RAM + `[0xF0000,0x100000)` ACPI
band) and writes `e820_entries=4`:

    put(2, KERNEL_GPA as u64, kernel_end_gpa - KERNEL_GPA as u64);
    put(3, initrd_gpa, initrd_end_gpa - initrd_gpa);

The host's own plan line (verbatim in both committed logs, wedged
:12174 / post-fix :12177) pins every address:

    [vmm_smoke] w4 plan: ram=0x10000000 kernel=[0x100000,0xed3000) initrd=[0xfe00000,0x10000000)

so `kernel_end_gpa=0xed3000` and `initrd_end_gpa=0x10000000 ==
ram_size` on this profile -- the doc's stated initrd span
`[initrd_gpa,ram_size)` (`W19_PROBE_WEDGE.md:26`) is the code's
`[initrd_gpa,initrd_end_gpa)` evaluated on this plan. Accurate.

Guest-side e820 map, verbatim in the wedged committed log
(`kernel/logs/rev-w19-probe-wedge/wedged-e820-map.log`; canonical
lines 18618/19502/20336/21220):

    BIOS-e820: [mem 0x0000000000000000-0x00000000000effff]  System RAM
    BIOS-e820: [mem 0x00000000000f0000-0x0000000000ed2fff]  device reserved
    BIOS-e820: [mem 0x0000000000ed3000-0x0000000000fdfffff]  System RAM
    BIOS-e820: [mem 0x000000000fe00000-0x000000000fffffff]  device reserved

The sanitize merged the ACPI band `[0xf0000,0x100000)` and the
adjacent kernel reserve `[0x100000,0xed3000)` into the single
`[0xf0000,0xed2fff]` Reserved span, and kept the initrd reserve as
the separate top-of-RAM band `[0xfe00000,0xfffffff]` -- both bands
sit entirely inside the pre-fix `_CRS`
`DWordMemory[0x100000,0x3FFFFFFF]`. The conflict
predicate is real: `acpi_check_resource_conflict` /
`pci_use_e820` drops a host-bridge window that overlaps a busy
`Reserved` iomem child, and the upstream kernel prints
`dev_info(&info->bridge->dev, "ignoring host bridge window %pR
(conflicts with %s %pR)")` (`arch/x86/pci/acpi.c`).

BUT -- the guest line itself is NOT in any committed artifact. Zero
hits for `ignoring host bridge` under `kernel/logs/**/*.log`; the
only committed carriers of the string are prose inside
`kernel/logs/solo-integration/w19-rng-bind.cmd.txt:40` and
`w19-probe-wedge.cmd.txt:16` (and the lane doc/pin comments quoting
it). The lane says it was "observed verbatim in the guest ring (w19p
diag initramfs, klogctl(3))" -- the tool that produced it is
committed (`tools/linux-guest/src/w19p-init.c`) but the run's output
is not. The quoted Reserved span
`[mem 0x000f0000-0x00ed2fff]` matches the committed e820 print
byte-for-byte, so the claim is corroborated, not proven
(F-W19PW-REV-3).

Corroborating committed lines on the wedged tip: the guest DID
enumerate the bus (`w13 pci done: cf8_wr=750 cf8_rd=2 cfc_wr=72
cfc_rd=675 ...` :36728), and all three virtio functions ended
`io=0,0 b1=0x0 cmd=0x1` with zero `bar3 committed` lines in the
whole 84,691-line log -- config-space probing happened, datapath io
never did, consistent with "no MEM window -> BAR1/BAR3 unassigned ->
probe errored".

## VERIFY-2 -- the wedge signature

Wedged tip, verbatim (`wedged-census-tail.log`; canonical
:36727-36733):

    [vmm_smoke] w4 guest halt after exits=4809
    [vmm_smoke] w15net done: cfg=172,18 io=0,0 ... b0=0x1400 b1=0x0 cmd=0x1 nrst=0
    [vmm_smoke] w17 blk done:  cfg=173,18 io=0,0 ... bell=0
    [vmm_smoke] w17 rng done:  cfg=172,18 io=0,0 ... bell=0

Zero `bar3 committed` lines and zero `w17r` census lines in the
wedged log (both greps empty).

Post-fix, verbatim (`postfix-bar3-commits.log`,
`postfix-census-tail.log`; canonical :35188/:35210/:35302,
:100550-100583):

    [vmm_smoke] w11 bar3 committed gpa=0x10003000 (internal=0x10000000)
    [vmm_smoke] w12 bar3 committed gpa=0x10004000 (internal=0x10001000)
    [vmm_smoke] w13 bar3 committed gpa=0x10006000 (internal=0x10002000)
    [vmm_smoke] w4 run done: exits=16293 guest_bytes=1713 unsupported_msrs=0
    [vmm_smoke] w13 pci done: cf8_wr=908 cf8_rd=2 cfc_wr=109 cfc_rd=796 hb=85 blk=237 net=268 rng=223 ...
    [vmm_smoke] w15net done: cfg=228,40 io=57,113 ... b0=0x1400 b1=0x10000000 cmd=0x7 nrst=0
    [vmm_smoke] w17 blk done: cfg=209,28 io=21,34 dfeat=12 acc=4 st=14 dok=1 fok=2 qpgm=19 qen=1 vecw=4 isr=0 dcfg=2 bell=1
    [vmm_smoke] w17r done: reqs=0 kbd=0 cf9=0 triple=0 commit=0 defer=0 refused=0 gen=0 pending=0 script=0/90
    [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT

Signature lands exactly as claimed: `io=0,0` -> `io=57,113` net +
`io=21,34` blk, bar3 x3, `b1=0x10000000`, `cmd=0x1` -> `cmd=0x7`,
`dok=1` + `bell=1` on blk, clean `SYS_PROCESS_EXIT` teardown. The
post-fix log also carries the first-boot census (:37937
`cf8_wr=855 cfc_wr=91`, :37940-37941 `io=2,2`) followed by the
reset-commit second boot's fuller census (:100556 `cf8_wr=908
cfc_wr=109` = the w17 good-run shape verbatim).

## VERIFY-3 -- the exoneration

The claim: "probe errored not slept; drain/park machinery
exonerated, `w17r done: reqs=0`".

- `reqs=0` exists ONLY in the post-fix log (:100573). The wedged log
  carries NO `w17r` census line at all -- the run parked at the w4
  halt before that census. The lane doc attributes the line to the
  wedged tip twice (`W19_PROBE_WEDGE.md:62-63` "the wedge log
  records `w17r done: reqs=0`" and :99-101 "vs the wedged tip ...
  `w17r done: reqs=0`") -- both citations are wrong
  (F-W19PW-REV-2).
- The substance is otherwise earned: the wedged guest reached
  userspace (`[guest] veridian-ldd guest: w16 pfprobe continued`
  :50941), ran the PCI enumeration (cf8/cfc census), and every
  virtio probe stopped at `io=0,0` -- an errored probe, not a
  sleeping context. No reset door ever fired on either run, which
  is what actually exonerates the drain/park machinery (the
  post-fix `reqs=0` plus the wedged run's absence of any reset
  commit).
- The interrupt claims verify verbatim: 48 `w16 inj v=0xe` +
  8 `w16 inject defer vec=0x40` = 56 `w16 inj` lines, zero `w16
  ref` on the wedged tip; the 0x40 contract-probe arm defers
  identically post-fix (x8 on both logs). The doc's parenthetical
  "`w16 inj v=0xe` x8" miscites the count by 6x -- the x8 is the
  v=0x40 defer count (F-W19PW-REV-5).

## VERIFY-4 -- fix correctness (offsets re-derived by parsing the AML)

`DSDT_AML` (155 bytes, `vmm_smoke/src/boot/acpi.rs:82-93`) hand-
decoded at the union tip: `Scope(\_SB_)` { `Device(PCI0)` { _HID
PNP0A03, _UID/_BBN/_SEG=0, _CRS Buffer } } -- no _PRT. The `_CRS`
resource data carries five descriptors:

    WordBusNumber [0x0,0xFF]      (lead 0x88 len 13 @54)
    WordIO        [0x0,0xCF7]     (lead 0x88 len 13 @70)
    WordIO        [0xD00,0xFFFF]  (lead 0x88 len 13 @86)
    DWordMemory   [0xA0000,0xBFFFF] VGA (lead 0x87 len 23 @101)
    DWordMemory   last @127 (lead 0x87 len 23), payload @130..152

Last descriptor payload layout (verified against the spec field
order): res-type @130, general-flags @131, type-flags @132,
`_GRA` u32 @133-136, `_MIN` u32 @**137-140**, `_MAX` u32 @141-144,
`_TRA` u32 @145-148, `_LEN` u32 @**149-152**; EndTag @153-154.

So `CRS_MEM_WIN_MIN_OFF=137` and `CRS_MEM_WIN_LEN_OFF=149` point
exactly at `_MIN`/`_LEN`. Correct.

At the union tip the template stores `_MIN=0x40000000`,
`_MAX=0xEFFFFFFF`, `_LEN=0xB0000000` -- the rng-bind static window,
self-consistent (`MIN+LEN-1 == MAX`). `emit_dsdt` rewrites `_MIN`
(caller floor) and `_LEN` (`(0x3FFFFFFF+1) - floor`) but never
touches `_MAX` -- so every emitted descriptor reads
`MIN=floor, MAX=0xEFFFFFFF, LEN=0x40000000-floor`, and
`MIN+LEN-1 == 0x3FFFFFFF != 0xEFFFFFFF` for EVERY floor. The
emitted descriptor is permanently internally inconsistent at the
union (decode-correct under Linux, which computes the end from
`_LEN`; byte-level lie for any consumer honoring `_MAX`). The
source comment `// The window's fixed ceiling -- matches the byte
template's _MAX.` (`acpi.rs:98`) is also stale at the union -- the
template's `_MAX` is 0xEFFFFFFF, not 0x3FFFFFFF
(F-W19PW-REV-4).

`emit_all(..., crs_mem_min)` is called with `plan.ram_size` at both
sites (`linux_leg.rs:5197` first-stage band page, `:6095-6099`
reset-commit restage slot 3). `plan.ram_size` = 0x10000000 on this
profile (the committed e820 RAM entry tops at 0xfdfffff + the
0xfe00000..0xfffffff reserved band inside `[0,0x10000000)`), so the
emitted window is `[0x10000000,0x3FFFFFFF]` via `_LEN` -- entirely
above every e820 Reserved span. Correct.

## VERIFY-5 -- union coherence

- `emit_dsdt` has exactly one caller: `emit_all` (`acpi.rs:451`).
- `DSDT_AML` is referenced only inside `acpi.rs` (no other file
  reads the raw template bytes).
- `acpi::emit_all(` has exactly two call sites in the leg, both
  passing `plan.ram_size` (verified verbatim above).
- No second DSDT emitter exists anywhere (`kernel/src`'s acpi
  adapter parses tables only; nothing else emits `_CRS`).
- Therefore NO path can emit the rng template window
  `[0x40000000,0xEFFFFFFF]` to a guest -- the raw template can never
  reach the wire. In fact the template is un-emittable at ANY
  floor: reproducing it would need `LEN=0xB0000000` at
  `floor=0x40000000`, but the patcher writes
  `LEN=0x40000000-floor=0`. The union is coherent -- wedge's
  patched window is the only thing a guest can ever see.

## VERIFY-6 -- pins + suite delta honesty

Paired serial run at base `8c47187e5` (worktree) vs union tip
`4a02bf576`, identical invocation from /tmp
(`RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo> cargo test
--manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml --lib`):

- base: 8726 passed / 492 failed / 19 ignored
- head: 8730 passed / 494 failed / 19 ignored
- sorted FAILED-list diff: exactly TWO newly-red, ZERO newly-green:

      r30_3::tests::acpi_tables_signatures_checksums_structure
      r_w19_probe_wedge::tests::emitted_window_tracks_the_floor

Both assert `&dsdt[36..] == &acpi::DSDT_AML` after emitting at
floor `0x10_0000` -- a round-trip that was true only against the
wedge branch's own template (`MIN=0x100000`) and is unreachable at
the union for ANY floor (see VERIFY-5). The lane's committed
sidecar claims "Lane module r_w19_probe_wedge::* -- 6/6 GREEN" --
stale at the merge tip (5/6), and `r30_3` is red beside it, with
no committed classification covering either. The doc's claim
"emit with floor=0x100000 round-trips byte-identical"
(`W19_PROBE_WEDGE.md:71-73`) is likewise false at the union; its
companion claim "the r_rev_w17 decode pins are untouched" stays
red via the rng template swap (already classified expected-red by
the rng lane's sidecar). `emitted_window_tracks_the_floor`'s own
`max == 0x3FFF_FFFF` assert is also un-satisfiable at the union --
`_MAX` is never patched, so it always reads the rng template's
0xEFFFFFFF (F-W19PW-REV-1).

`defect_*` pins: this review lane adds its own under
`kernel/tests/r01a-host/src/r_rev_w19_probe_wedge.rs`; no sibling
lane's defect pins were touched (working-tree diff gate in the
bookkeeping pin).

## Gate results at the union tip

- `bash tools/check-abi-freeze.sh` -> PASS ("PASS (bound proof @
  50da743d9d5f) (amendment-backed drift): 2 drifted row(s) covered
  by 1 new marker(s) / PASS: no manifest-touching commits since
  latest gated manifest commit 50da743d9d5f / PASS: frozen surface
  identical to committed manifest").
- Host suite: see VERIFY-6 (paired diff, +2/-0 reds).
