# REVIEW: W15-EXCEPTION-DELIVERY -- hostile independent review

Lane reviewed: `feat/w15-exception-delivery` (PR #202) -- the
#DF-frontier lane: the sibling w15-init-runs parked verbatim at
the first exception delivery ever (init's user-stack demand
fault -> `error_entry+0x17` on the USER VA -> `Fatal exception
in interrupt`), and this lane instruments the delivery inputs
(`w15_exc_forensics` + `w15_lin` live-CR3 TSS reads + gate/DPL
decode + `excd` lines), adds the kick watchdog for the no-exit
spin class, names the binding fault (`GpaMap.recs` 64-slot
overflow silently dropping the authored records incl.
LAPIC_STUB), fixes the MADT to emit type-0 Local-APIC records,
and lands the LAPIC MMIO door end-to-end (bound advances to a
quiet halt inside the serial8250 initcall). Reviewed at the
fused head `1b29c8c80` -- impl `807353852` + fuse `0d02a7628`
over `origin/wave1/integration` `892c9e006` (already an
ancestor -- the fuse is a no-op on this branch). Read-only on
production + lane files; this lane adds review files only.

## Verdict: REVISE -- 0c / 0M / 2m / 4n

The mechanism core re-derives SOUND: the 64-slot `recs` table
does overflow before the authored band commits (124 record
pushes re-derived from the log's own `zeros=604 (+119x2MiB)
frames in 1 windows` census -- 5 window-commit records + 119
2 MiB-huge records vs 64 slots), `push` really does drop
silently (no counter, no print, no `else`), the authored-first
push order at `GpaMap::new()` is correct and provably
sufficient for the LAPIC door (carve-out GPAs no zero run can
shadow; append-only `find` semantics make ordering the whole
fix), the run8 bound ledger verifies verbatim (`w15 stub
read=4096 nz=7`, the seven printed stub words, `lvtt=0x400ec
svr=0x1ff`, all-zero pit/hpet/rtc, `ioapic delivered=1
rte2=0x20 rte8=0x10000`, five `w8 msr w0x6e0` arms each paired
to a `w10 inject vec=0xec exits=N ok=1`, `exits=34113`,
`kernel_hi=1 user_exits=0 exc_lines=0`), the MADT type-0 record
is real code with the guest's own `x2apic: IRQ remapping
doesn't support X2APIC mode` + `APIC ... 00004A` prints, the
#DF frontier is honestly carried forward (`exc_lines=0` --
delivery remains unexercised and no doc claims otherwise), the
pid1 probe failure is honestly logged (`tasks head=0x0`,
`w15 pid1: not found in task list`), the canonical log is
committed + .gitignore-negated + sha256-paired
(`a4f27e425a8d1ee71653d0f943df43716e2d5de813c4a4e15fb5e12dabc4bb6f`),
the lane diff carries zero `kernel/src`/`shared`/`tools` bytes,
and `cargo check -p vmm_smoke --target x86_64-unknown-none` is
clean at the fused tip (re-run here). Two material defects: the
silent-drop class the lane spent a whole run diagnosing is
left armed in the same table (kernel + initrd records still
drop at this very memory size -- unfixed, uncountered,
unprinted), and the wave1/integration tip the lane fused onto
carries committed merge-conflict markers that make the base
unparseable -- the fuse healed it correctly but disclosed it
nowhere. Four notes: bound-narrative numbers are wrong or
unre-derivable, nine unexplained `No irq handler for 0.48`
deliveries are invisible to the census the doc names complete,
the "not a model miss" phrase asserts a negative the census
cannot prove, and the ROWS admit is not sorted despite the
sidecar saying so.

## Re-derivations (zero trust, against committed artifacts)

### Claim 1: `GpaMap.recs` overflows and authored records drop silently -- SOUND (numbers corrected, see F-3)

`vmm_smoke/src/linux_leg.rs` line 175: `recs: [GpaRec; 64]` --
a fixed literal array, no named constant, no headroom
arithmetic. `push` (215-225) is `if self.len < self.recs.len()
{ ... }` with no else: at capacity the record is dropped
silently -- no counter, no print, no failure path. `find`
scans `0..len`; `read`/`write` consult `find`, so a dropped
record makes its GPA read as zeros and write as swallowed.

The push sequence at guest-ram provision (impl 807353852 +
fuse): authored pushes moved to `GpaMap::new()` (2875-2879:
ZPAGE 0x7000, CMDLINE 0x8000, GDT 0x9000, ACPI 0xF0000,
LAPIC_STUB 0xFEE00000 in order -- landing `recs[0..4]`), then
the zero legs (huge-512-page legs at ~2951 and window commits
at ~3018), then kernel (~3047) and initrd (~3063) pushes.

Record arithmetic re-derived from the committed log's own
census `w4 guest zeros=604 (+119x2MiB) frames in 1 windows`
and `w4 plan: ram=0x10000000 kernel=[0x100000,0xed3000)
initrd=[0xfe00000,0x10000000)`:

- guest `ram_size` is `0x10000000` = **256 MiB** (the m768 in
  the run name is the QEMU host flag; the leg's plan floored
  at 256 MiB) -- the docs' "768 MiB guest" is the host size.
- zero pages: 604 x 4 KiB + 119 x 2 MiB = 61,532 pages
  (~240 MiB), **not** the "~150 K" the docs print.
- zero-leg RECORD count: one record per 4 KiB-leg commit run +
  one per 2 MiB-huge leg = 5 head/tail window records + 119
  huge = **124 pushes** against 64 slots. Pre-fix ordering
  (zero legs first) means slots 0..63 take the first 64 zero
  records; every later push -- the remaining ~60 zero records,
  kernel, initrd, and all five authored records including
  LAPIC_STUB -- drops silently. The overflow claim and its
  consequence verify; the magnitudes in the docs do not (F-3).
- Cross-size check: the authored-first fix holds at any memory
  size for the authored door (slots 0-4 always land). At this
  guest's 256 MiB plan the kernel + initrd records STILL drop
  post-fix (~67 pushes over capacity) -- `gmap.read` on the
  bzImage band or initrd returns zeros, same silent class the
  lane just diagnosed (F-1). The forensics' kernel-image reads
  (guest kernel text at 0x1000000+ lives inside huge-leg
  coverage, luckily) stay live, but the class is armed for the
  next lane.

### Claim 2: the authored-first push order is the right fix, no side effects -- SOUND

`GpaMap::new()` pushes the five authored records before any
zero leg; `find` is append-order scanning so ordering only
chooses WHICH records exist. No zero run covers the authored
carve-outs (the zero legs split around them -- the run list
[0,0x7000) [0xa000,0xF0000) [0xF1000,0x100000) [kernel_end,
initrd) [initrd_end, ram) provably excludes every authored
GPA), so no authored record is shadowed by an earlier zero
record. No eviction/replace path exists; `push` is append-only
and `read`'s flat-window semantics are unchanged. No sibling
pin asserts zero-legs-first ordering (the `recs[0]` asserts in
r_w3/r_w4/r_w5_sharedframe_* are on a different record type);
the only `AUTHORED_SLOT_BASE` pins (r_rev_w4_bzimage_consumer,
r_w13_guest_oom) assert the constant 245, which is unchanged.

### Claim 3: run8 bound ledger -- the LAPIC door is live -- SOUND

Verbatim from the committed log at the bound (line ~182638):

- `w10 lapic lvtt=0x400ec svr=0x1ff tmict=0 tmcct=0 pending=0`
  -- LVTT carries bit 18 (TSC-deadline mode) + vector 0xEC
  unmasked; SVR carries bit 8 (APIC software enable) + spurious
  vector 0xFF. Both are `setup_local_APIC`-consistent values.
- `w15 stub` scan: `+0x80=0x10 +0xf0=0x1ff +0x300=0x88500
  +0x320=0x400ec +0x350=0x700 +0x360=0x400 +0x370=0xfe` then
  `read=4096 nz=7` -- the whole 4 KiB stub page readable, the
  seven non-zero dwords matching the seven printed fields
  (TPR=0x10, SVR=0x1ff, ICR-low=0x88500 INIT/all-inc-self,
  LVTT=0x400ec, LINT0=0x700, LINT1=0x400, LVTERR=0xfe).
- `w15 tick` census: `pit ch0_edges=0 irq0_claimed=0 out0=0`,
  `hpet fired=0 counter=0 leg_claimed=0`, `rtc fires=0`,
  `ioapic delivered=1 pending_out=0x0 last pin=2 vec=0x20
  rte2=0x20 rte8=0x10000` -- every armed producer named; the
  lone IO-APIC delivery is the IRQ0-route record (0x20).
- Five `w8 msr w0x6e0` TSC-deadline arms each paired to a
  `w10 inject vec=0xec exits=N ok=1` (exits=18046, 18148,
  27165, 27343, 27484) -- every armed deadline fired and
  injected; the narrative "all armed deadlines delivered" is
  verbatim-true. (The docs quote the inject line as `w10
  inject vec=0xec ok=1`, dropping the `exits=N` field --
  cosmetic, F-3.)
- Tail: `w4 run done: exits=34113`, `w15 done: kernel_hi=1
  user_exits=0 init_exits=0 first_rip=0xffffffffffffffff
  @exit=0 last_rip=0x0 exc_lines=0` -- the userspace frontier
  never crossed and the forensics never fired, consistent with
  the honest #DF carry-forward.

### Claim 4: MADT type-0 LAPIC record + guest fallback -- SOUND

`vmm_smoke/src/boot/acpi.rs` `emit_madt` emits a type-0
Processor Local-APIC record `{uid, apic_id, flags=enabled}`
for every id <= 0xFE (type-9 kept for wider ids), with
`madt_entry_len`/`madt_len` named-length plumbing; PCAT_COMPAT
unchanged. Guest-side verbatim: `ACPI: APIC 0x00000000000F0400
00004A` (74 bytes = 44 + 8 + 12 + 10) and `x2apic: IRQ
remapping doesn't support X2APIC mode` followed by the working
xAPIC path -- the mechanism the lane described (type-9-only
table leaves a no-IRQ-remap guest no LAPIC to fall back to)
checks out end to end. The lane is honest that the table fix
was "a real correctness gap, just not the binding one" -- the
bound did not move on the table alone.

### Claim 5: the park narrative -- SOUND as evidenced, overclaimed in phrasing (see F-4, F-5)

The guest completes 34,113 exits through
`Serial: 8250/16550 driver`, churns ~33 K sampled exits at four
hot RIPs (top pair ~20,220 -- consistent with the "~20 K PIO
exits on io_serial_in/io_serial_out" claim modulo the
uncommitted symbol attribution, F-3), then re-halts at
`pv_native_safe_halt` with IF=1 to the 48-streak bound. The
guest-side wait-site is unproven (`tasks head=0x0`; the
BTF-measured probe anchor reads empty on this vmlinux) and the
docs say so. The clocksource trail (`refined-jiffies` 92.7 s
-> `jiffies` 179.5 s -> `tsc-early` 204.7 s) means the
198 s -> 256 s advance is real TIME on TSC, not jiffies -- the
"deeper bound" claim is sound as stated. But: nine
`No irq handler for 0.48` guest prints (~208.68 s) are
unexplained and invisible to the census that only counts the
ioapic `delivered=1` (F-4); and "not a model miss" asserts the
census's negative space -- every ARMED producer fired, but an
unarmed/unmodeled door would be invisible to the same census
(F-5).

### Claim 6: the drop was silent -- verified, and still is (F-1)

There is no loss counter on `GpaMap`: `push` drops at cap
inside `if self.len < self.recs.len()` with no else, and no
`w4 gmap` drop print exists anywhere in the leg. The run7
diagnosis had to be made by a dedicated stub scan because the
table itself says nothing. Post-fix the same class stays
armed: ~67 pushes still drop at this memory size including the
kernel and initrd records -- every future lane that reads a
dropped GPA gets silent zeros. The lane names the mechanism
correctly but leaves the instrument unbuilt; the fix commit
changes ordering only.

### Claim 7: fuse + bookkeeping honesty -- SOUND on the merge, undisclosed base damage (F-2)

`git log` shows the fuse `0d02a7628` union-merging the wave1
tip mid-lane. What the lane did not disclose: the
`origin/wave1/integration` tip itself (`892c9e006`, carried by
merge `ab436d34f` "Merge feat/w15-init-runs" and still present
at the review base) contains committed conflict markers --
`<<<<<<< HEAD` at linux_leg.rs:5587 through
`>>>>>>> origin/feat/w15-init-runs` at :5618 -- wrapping the
two competing `w15 done:` census prints. The base tip does not
parse, let alone compile. The fuse healed it correctly (union:
both `halt_entries=` and `kernel_hi=` prints kept, plus the
lane's `exc_lines=` tail; the committed log's single
`kernel_hi` line is consistent -- it was captured by the
pre-fuse binary, a legitimate artifact ordering), but no doc,
sidecar field, or TRACK-U note names the base damage. Every
downstream lane fusing wave1 inherits this silently.

Bookkeeping: TRACK-U row at the end (rows==612 at the lane
tip), lib.rs MODS admit sorted before `r_w15_halt_wake`, END
decl + lane comment present -- but the ROWS admit was appended
after `| w15-initramfs-console |` instead of its sorted slot
before `| w15-halt-wake |`, while the sidecar claims "sorted
ROWS insert" (F-6). `stage_span` 3888..3989 at loader.rs:2498
with both re-aim provenance comments live.

### Claim 8: canonical log integrity -- SOUND

`kernel/logs/w15-exception-delivery/carrier-release
.host-smp1-m768.log` committed (182,678 lines), the
.gitignore negation `!kernel/logs/w15-exception-delivery/**`
present, and the run record pairs
`iter1_log_sha256=a4f27e425a8d1ee71653d0f943df43716e2d5de813c4a4e15fb5e12dabc4bb6f`
to the committed file (recomputed here -- matches).

### Claim 9: zero production bytes -- SOUND

`git diff 4812a6eee..1b29c8c80 -- kernel/src shared tools` is
empty (merge-base re-derived). The lane touches vmm_smoke,
init loader stage_span, docs, the host pin file, lib.rs
admits, TRACK-U, .gitignore only -- as claimed.

## Findings

### F-W15ED-REV-1 (m): the silent-drop class is diagnosed but left armed

The lane's own conclusion is that a *silent* record drop cost a
whole run of forensics: `GpaMap.recs` stays a bare `[GpaRec;
64]` literal and `push` still drops with no counter and no
print. The same overflow now drops the KERNEL and INITRD
records plus ~65 zero records at this very guest size (and at
any size where the zero legs push more than ~59 records -- all
realistic guests). A future lane reading a dropped GPA gets
the same silent zeros and pays the same discovery cost; the
instrument this lane proved necessary does not exist. Correct
state: a named capacity constant plus a drop counter or print
(e.g. a `dropped` field reported at the run end), so the next
overflow announces itself instead of shadowing a door.

### F-W15ED-REV-2 (m): the fused base carried committed conflict markers; the heal is undisclosed

`origin/wave1/integration` tips `405061eb5` through
`892c9e006` carry literal `<<<<<<< HEAD` / `|||||||` /
`=======` / `>>>>>>>` markers in `vmm_smoke/src/linux_leg.rs`
(the `w15 done:` block, left by merge `ab436d34f`) -- the
integration base does not parse. The lane's fuse healed it
correctly (union kept both census prints) but the sidecar
records only "linux_leg fused" -- the unparseable-base fact is
invisible in the lane doc, the ADR, the sidecar, and TRACK-U.
Correct state: the heal disclosed in the sidecar/ADR (the base
carried committed markers, what was kept, what was dropped) so
the damage class is on record for the wave, not buried.

### F-W15ED-REV-3 (n): bound-narrative numbers are wrong or unre-derivable

- "~150 K zero pages" / "768 MiB guest" (ADR:135, doc:82/165,
  TRACK-U row, impl pin doc:219): the committed log's own
  census reads `zeros=604 (+119x2MiB)` = 61,532 pages and
  `ram=0x10000000` = 256 MiB -- m768 is the host flag, not the
  guest's. The overflow conclusion is unaffected.
- "the guest completes 33,856 exits" (ADR:88, doc:132): the
  committed run's tail is `exits=34113`; the quoted count is
  from earlier probe runs whose logs are not committed --
  unre-derivable, not wrong on its face.
- "~20 K PIO exits on `io_serial_in`/`io_serial_out`" (ADR:158,
  sidecar:152, doc:188): the committed log carries RIP samples,
  not symbols; the top sample pair (~20,220 exits) is
  magnitude-consistent but the io_serial attribution has no
  committed evidence (no vmlinux/System.map in-tree). The same
  class covers the park site itself: `pv_native_safe_halt`
  appears zero times in the committed log -- the halt RIP was
  resolved offline and the resolution is not committed either.
- Docs quote `w10 inject vec=0xec ok=1`; the committed form is
  `w10 inject vec=0xec exits=N ok=1`.

Correct state: every quantitative bound claim re-derived from
the committed log (or scoped to the uncommitted probe runs).

### F-W15ED-REV-4 (n): nine unexplained `No irq handler for 0.48` deliveries are invisible to the census

The guest prints `No irq handler for 0.32` once (the rte2
legacy-route delivery the docs name) -- and `No irq handler
for 0.48` nine times at ~208.68 s, a delivery class no census
line counts (`ioapic delivered=1` tallies only the 0x20 route).
The bound ledger is presented as complete ("names every clock
the guest armed") while a whole unhandled-vector class goes
unnamed. Correct state: the census or the bound narrative names
the 0.48 class (which door raised it, why the guest had no
handler), or the ledger's completeness claim is scoped.

### F-W15ED-REV-5 (n): "not a model miss" overclaims the negative

ADR item 8 + sidecar:160 assert the new bound "names a
guest-side scheduling artifact ... not a model miss". The
evidence supports the narrower statement: every ARMED producer
(five TSC-deadline arms) fired and injected. The census cannot
rule out an UNARMED door the model never raised -- an unprobed
NMI/MSI edge or a door the guest never programmed would be
invisible to exactly this instrumentation. The pid1 wait-site
is honestly unproven; the absolute phrase is not. Correct
state: "no armed producer missed a delivery" (or the wait site
named by a working pid1 probe).

### F-W15ED-REV-6 (n): the ROWS admit is not sorted, contra the sidecar

`kernel/tests/r01a-host/src/lib.rs` ROWS list: `|
w15-exception-delivery |` was appended after `|
w15-initramfs-console |` (line 12783) instead of the sorted
position before `| w15-halt-wake |` (12778), while the sidecar
claims "sorted MODS/ROWS union". Membership still passes
(`starts_with` contains-check) -- cosmetic, but the claim is
false. Correct state: the row pair sits in sorted order.

## What this review adds

Review files only -- zero production/lane bytes:
`docs/reviews/REVIEW_W15_EXCEPTION_DELIVERY.md` (this file),
`kernel/tests/r01a-host/src/r_rev_w15_exception_delivery.rs`
(11 green re-derivation pins + 6 expected-red `defect_*` pins
asserting the correct state), TRACK-U `|
w15-exception-delivery-rev |` END row, lib.rs x3 admits (sorted
MODS insert before `r_rev_w15_halt_wake`, ROWS insert after the
impl row, END decl), sidecar
`kernel/logs/solo-integration/rev-w15-exception-delivery.cmd.txt`.
## Corrective addendum (corr-w15-exception-delivery)

The corrective lane `corr/w15-exception-delivery` (branched off
this review's head `ba327ff82`, fused with the
`wave1/integration` tip `52d048e41` -- the rev head was already
merged, so the branch fast-forwards) lands the fix each defect
pin names -- all six `defect_*_w15ed_rev*` pins assert the
correct state and flip green with zero edits to this file's
findings or the review pin file.

| id | status | closure |
| --- | --- | --- |
| F-W15ED-REV-1 | CLOSED | `GpaMap` gains a `dropped: u64` field, `push` an `else { self.dropped += 1; }` arm, and the `w4 gmem` census prints `w4 gmem recs=... dropped=` -- the counted arm, chosen because the frozen `recs: [GpaRec; 64]` literal must stay for the green pin |
| F-W15ED-REV-2 | CLOSED | the heal disclosed in the ADR, lane doc, and impl sidecar: the fused wave1 tip carried committed merge-conflict markers in `linux_leg.rs` (merge `ab436d34f`, the `w15 done:` block -- unparseable base); the union heal kept both census prints, no line-text dropped |
| F-W15ED-REV-3 | CLOSED | every figure re-derived from the committed log: exits=34,113 (committed tail), the 61,532-page zero fill of the 256 MiB plan (`zeros=604 (+119x2MiB)` over `ram=0x10000000`); the `io_serial_*`/`serial_putc`/`pv_native_safe_halt` names scoped to offline symbol resolutions; `w10 inject vec=0xec exits=N ok=1` quoted in committed form; banned figures gone from all five named files |
| F-W15ED-REV-4 | CLOSED | the 0.48 class named: the W9 cadence's direct-inject of ISA IRQ0 vector 0x30 (decimal 48) when `ioapic.assert_line(2)` resolves no route; counted as `w15_vec30_injects` and printed `w15 tick w9inj vec=0x30 n=` at the bound |
| F-W15ED-REV-5 | CLOSED | the absolute claim qualified to "no ARMED producer missed a delivery", with the unarmed/unmodeled door scoped as invisible to this census |
| F-W15ED-REV-6 | CLOSED | the `| w15-exception-delivery |` + `-rev` pair moved to sorted position before `| w15-halt-wake |` (impl < rev < halt-wake) |

Defect pins: `defect_m_w15ed_rev1_gmap_drop_class_armed`,
`defect_m_w15ed_rev2_base_marker_heal_disclosed`,
`defect_n_w15ed_rev3_bound_numbers_rederived`,
`defect_n_w15ed_rev4_unhandled_48_named`,
`defect_n_w15ed_rev5_model_miss_scoped`,
`defect_n_w15ed_rev6_rows_admit_sorted` -- green on the corr
tree via the artifact fixes above.
