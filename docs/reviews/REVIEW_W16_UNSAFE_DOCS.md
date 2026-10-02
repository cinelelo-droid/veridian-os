# REVIEW: W16-UNSAFE-DOCS -- hostile independent review

Lane reviewed: `feat/w16-unsafe-docs` (PR #222) -- the REVISAO1
**m-3** debt lane: a keyword-position census of `kernel/src`'s
unsafe surface plus `// SAFETY:` comments at every site whose
invariant is mechanically derivable, DEFERRED otherwise. Reviewed
at the merge commit `d3572da25` (impl head `cde4b086b` over lane
merge-base `5f96abb74`; the merge is the current
`wave1/integration` tip and this branch's direct base).
Read-only on production + lane files; this lane adds review
files only.

## Verdict: REVISE -- 0c / 0M / 2m / 2n

Every headline number re-derives SOUND from committed artifacts
by an independent method: the 680-site census (578 `unsafe {}` +
71 `unsafe fn` + 8 `unsafe extern "C" fn` + 3 `unsafe extern "C"
{}` + 1 `unsafe impl` + 19 `#[unsafe(...)]` over 248 files)
recounts identically under a comment/string-stripping keyword
scanner (the lane's byte-needles would have counted `unsafe`
inside comments and strings too -- none exist, so both methods
agree); the doc's 680-row inventory matches the re-counted site
set exactly (zero missing, zero extra); the 586 line-comment
marker census is exact and all six loose markers are pre-existing
at the merge base; the 559-line -> 567-site coverage arithmetic
checks (8 lane comments each cover an attr+decl pair); all 45
DEFERRED sites are genuinely marker-free at HEAD and the six
sampled defer classes (vmxrun late-binding `(*vm)`/`(*gmem)`/
`(*vcpu)` derefs, cap/space VCPU-handle latch derefs, syscall/mod
TCB-pinned frame casts, `smp.rs:314` watchdog static) honestly
require author knowledge -- no lazy false-defers found; the
zero-mechanism claim is proven at token level (559 added `//`
comment lines, zero deletions, zero insertions inside string
literals, zero non-comment bytes); and the sweep reconciliation's
headline (645 pinned at `0bb1b879` vs 650 live) recounts exactly.

Four findings: a SAFETY comment at `mm/pmm.rs:254` asserts a
max-leaf probe that does not exist on the path (the file's only
CPUID call is the site itself), and a sibling at `pmm.rs:360`
claims `__kernel_end` is "written once during init" -- a
linker-defined `unsafe extern` symbol that is never written (m);
six lane comments carry template-fill subjects that name nothing
real -- `` `4)` `` x4 (`smp.rs:2503`, `svm.rs:1759`,
`tlb.rs:170`, `tlb.rs:288`), the written VALUE
`` `0xA11C_E001_A11C_E001` `` at `tlb.rs:742`, and the stored u32
`` `value` `` at `smp.rs:2493` -- and at three of those sites
(`tlb.rs:170`, `tlb.rs:742`, `svm.rs:1759`) the nonsense marker
is the site's ONLY coverage under a safe enclosing fn, so the
lane's own "name the real adjacent guard or defer" rule was
violated (m); the inventory row `kernel/src/main.rs:342` marks
`documented` but fails the doc's own three-leg adjacency rule --
the marker at :340 covers site :341 (`addr_of!`) and code line
:341 intervenes for site :342 -- so the strict documented total
is 634, and the derived "68 pre-existing" cell is really 66 (the
635-567 subtraction folds in `amd_vi.rs:279`, which is covered by
a LANE contract, and the uncovered :342) (n); and the sweep
reconciliation's "+4 `unsafe {` and +1 `unsafe fn`" drift split
mislabels the +5 -- recount shows five `unsafe {` blocks
(vmxrun.rs +4, cap/space.rs +1 closure block at
`latched.iter().any(..)`), zero new `unsafe fn` (n).

## Re-derivations (zero trust, against committed artifacts)

### Claim 1: the 680-site census -- SOUND

Independent recount by a different method: a comment/string
stripper (`//`, nested `/* */`, `"..."`, char literals, raw
strings) plus keyword-position classification (`#[unsafe(` attr;
`unsafe extern "C" fn`; `unsafe extern "C" {`; `unsafe fn`;
`unsafe impl`; `unsafe {`) over the 249 `.rs` files under
`kernel/src` (one is UTF-16, contributes zero). Result identical:
248 files carrying 680 sites = 578 + 71 + 8 + 3 + 1 + 19. The
lane's byte-needle method (`windows(needle.len())`) also counts
`unsafe` inside comments/strings -- agreement proves there are
none (the lane's own markers spell "SAFETY" not `unsafe ...`
site-forms; `safety_markers_cite_adjacent_unsafe` keeps it so).
The doc's 680 `file:line` inventory rows match the site set
one-to-one: zero rows for non-sites, zero missing sites.

### Claim 2: 635 documented / 68 pre + 567 lane -- REVISE

Re-derived by a transparent-region walk per site (upward through
comment/attr/blank lines to the first marker; inside-block-span
leg; enclosing-`unsafe fn` contract leg -- the doc's own three
legs). At the merge head:

- 567 sites carry a LANE marker directly above (559 comment
  lines; 8 of them cover an attr+decl pair each --
  `context.rs` x4, `syscall.rs:75`, `vmx.rs` x3, `main.rs:1487`
  covering attrs :1488+:1489). The lane's "559 lines cover 567
  sites" arithmetic is exact.
- 36 sites carry a PRE-EXISTING marker directly above; none of
  the 559 lane lines stacks on a pre-existing marker.
- 28 more are covered through the enclosing `unsafe fn`'s
  attached contract (27 pre-existing `/// # Safety`/marker
  contracts -- `vm.rs` x24, `serial.rs` x2, `svm.rs`,
  `vmx.rs:1941` -- plus `amd_vi.rs:279`, whose covering contract
  at :263 IS a lane line).
- 3 more are covered inside their own block span by pre-existing
  markers (`smp.rs:1035/1063/1557` -- three of the six EXEMPT
  loose markers).
- 1 site (`main.rs:342`) is marked `documented` in the inventory
  but has NO coverage under the stated rule -- F-3.
- 45 DEFERRED verified marker-free (no marker above, none inside
  the block span, no enclosing-fn contract) -- F-honest.

Honest split under the doc's own rule: **634 documented** =
567 lane-above + 1 lane-contract (`amd_vi.rs:279`) + 66
pre-existing (36 above + 27 contract + 3 inside-span). The doc's
cells say 635 / 68 pre / 567 lane: the 635 includes the uncovered
`main.rs:342`, the 68 is the `635 - 567` remainder (conflating
the lane-covered `amd_vi.rs:279` and the uncovered `main.rs:342`
into "pre-existing"), and 567 undercounts lane coverage by one
(the lane contract at `amd_vi.rs:263` covers :279 via leg 3).

Comment-quality spot-reads: the honest supermajority name real
adjacent mechanisms -- the canonical higher-half checks
(`interrupts.rs:152/426/534`), MSR feature gates (`vmx.rs`
CPUID/`IA32_VMX_BASIC` gating), `mapped_span` debug-assert bounds
(`pre_if_hpet.rs:606/624`), per-CPU index bounds
(`interrupts.rs:342+`, `scheduler.rs:74`), the feature-probe body
(`context.rs:378`), HPET/LAPIC window bases, `cmd_tail` kept
`% PAGE_SIZE` (`amd_vi.rs:515`), write-once init statics that ARE
written once (`telemetry.rs:15`, `BOOT_INFO`, `PRE_IF_PM_..`),
linker-symbol address-only claims, `xsave` probe gates, IPC
buffer registration. The failures are enumerated in F-1/F-2.

### Claim 3: the 45 DEFERRED are honestly deferred -- SOUND

Every doc-DEFERRED row re-resolves to a real `unsafe {}` site
with no marker anywhere in its coverage region, and the per-file
tally matches the doc's table exactly (cap/space 14, syscall/mod
12, vmxrun 8, vm.rs 7, syscall.rs 3, smp 1 = 45). Sampled
deferrals need author knowledge, not mechanical derivation:
`vmxrun.rs:158/177/205/258/259/271/350/604` are `(*vm)`/
`(*gmem)`/`(*vcpu)` raw-handle derefs inside the safe
`vcpu_run`-family path (validity is a caller-protocol fact);
`cap/space.rs:11348+` are VCPU-handle interior derefs under the
latch protocol; `syscall/mod.rs:375+` is a TCB-pinned
`syscall_frame` cast; `smp.rs:314` sits beside a stale marker
whose scope the doc itself flags. No mechanically-derivable site
was found among the deferred -- the defers are honest, not lazy.

### Claim 4: zero mechanism changes -- SOUND

`git diff 5f96abb74..d3572da25 -- kernel/src`: 559 added lines,
zero deletions (the `---`/`+++` headers aside, no `-` lines at
all), every added line a `// SAFETY:` comment, none inside a
string literal or doc-test, none inside `asm!` string operands.
46 files touched, comment bytes only.

### Claim 5: sweep reconciliation 645 -> 650 -> 680 -- SOUND with F-4 wording

Byte needles `unsafe fn`/`unsafe {`/`unsafe impl`: 645 at the
sweep head `0bb1b879` (the pinned literal), 650 at the merge base
and at HEAD. The +5 drift lands where the doc says it landed:
`vmxrun.rs` 24->28 and `cap/space.rs` 16->17 `unsafe {` needles,
all added under the fused corr-nohz legs (`5e93fe122` merged via
`a3c05eddd`/`448dd1d83`). Totals verified; only the doc's
per-class split ("+4 `unsafe {` and +1 `unsafe fn`") is wrong --
the +1 in cap/space is an `unsafe {` closure block, not an
`unsafe fn` (F-4). The 680 = 650 + 11 extern + 19 attr math is
consistent.

## Findings

### F-W16UD-REV-1 (m): SAFETY comments assert guards that do not exist

Two lane comments name a guard mechanism absent from the code --
the "worse than none" class the lane's own doctrine defers
instead of guessing:

- `kernel/src/mm/pmm.rs:254` --
  `// SAFETY: CPUID leaf selection is bounded by the max-leaf
  probe on this path.` There is no max-leaf probe: the file's
  only `__cpuid`/`__cpuid_count` call IS the site itself
  (`:255`, `__cpuid_count(4, i)`); the real bounds are the
  literal `for i in 0..10` cap and the `cache_type == 0` early
  break, both unnamed. (The same template is honest at
  `bootstrap_deadline.rs:27/39` and `madt.rs:417`, which DO run
  a `__cpuid(0)`/`max_leaf` probe just above.)
- `kernel/src/mm/pmm.rs:360` --
  `// SAFETY: the static is written once during init before
  concurrent readers run.` on `&__kernel_end`: `__kernel_end` is
  a linker-defined symbol (`unsafe extern "C" { static
  __kernel_end: u8; }` at :354) that is never written anywhere;
  the real guard -- "linker/asm-provided symbol referenced by
  address only" -- is stated six lines up on the sibling extern
  block.

Both sites remain genuinely safe (the loop cap is real; taking a
linker symbol's address is sound) -- the defect is that the
named guard is fabricated, in a lane whose entire product is
trustworthy comment claims.

### F-W16UD-REV-2 (m): template-fill subjects name nothing real

Six lane comments carry a "names the window/frame mapped or
bounded above" template whose backticked subject is meaningless
or wrong:

- `` `4)` `` (a fragment of `reg as usize / 4`) at
  `kernel/src/arch/x86_64/smp.rs:2503`,
  `kernel/src/arch/x86_64/svm.rs:1759`,
  `kernel/src/mm/tlb.rs:170`, `kernel/src/mm/tlb.rs:288`.
- `` `0xA11C_E001_A11C_E001` `` -- the VALUE written, not the
  pointer -- at `kernel/src/mm/tlb.rs:742`.
- `` `value` `` -- the stored u32 parameter, not a pointer -- at
  `kernel/src/arch/x86_64/smp.rs:2493`.

At `tlb.rs:170` (`pub fn current_apic_id`), `tlb.rs:742`
(`pub fn run_r01d_runtime_smoke`) and `svm.rs:1759`
(`pub(crate) fn lapic_exit_vector`) the nonsense marker is the
site's sole coverage -- safe enclosing fns, no contract leg --
so under the lane's own rule these three sites should have been
DEFERRED; the other three are rescued only because their
enclosing `unsafe fn` carries a lane contract
(`lapic_write`/`lapic_read`, `send_tlb_shootdown_ipi_apic`).

### F-W16UD-REV-3 (n): the `main.rs:342` row says `documented` but nothing covers it

`kernel/src/main.rs:341-342`:

```rust
    // SAFETY: BSP pre-IF single-threaded; written once during F.0W establish.
    let pm_ptr = unsafe { core::ptr::addr_of!(PRE_IF_PM_TIMER_WATCHDOG) };
    let pm = unsafe { (*pm_ptr).as_ref() };
```

The marker at :340 covers site :341 through the transparent
region; code line :341 intervenes for site :342 -- no marker
above it, none inside its block, no enclosing-fn contract.
Inventory row :112 marks it `documented` anyway. The marker's
CONTENT semantically covers both sites (same static, same
write-once claim), so the site is plausibly safe -- but under
the doc's own mechanical rule the row is wrong, and it inflates
the headline: strict total 634 documented, and the derived
"documented pre-lane | 68" cell is really 66 (the `635 - 567`
remainder conflates the lane-covered `amd_vi.rs:279` and the
uncovered :342). Correct state: cover :342 with its own marker,
or correct the row and the derived cells (634 / 66 / 568).

### F-W16UD-REV-4 (n): the sweep-drift class split is mislabeled

Doc section 3 (and the TRACK-U row) says the +5 sweep drift was
"+4 `unsafe {` and +1 `unsafe fn` from the vmxrun and cap/space
legs". Per-file needle recount between `0bb1b879` and the merge
base: `vmxrun.rs` 24->28 `unsafe {` (+4) and `cap/space.rs`
16->17 `unsafe {` (+1, the `latched.iter().any(|..| unsafe {
..})` closure block) -- **+5 `unsafe {`, zero new `unsafe fn`**.
The headline 645/650/680 numbers all verified; only the
per-class attribution is wrong.

## Bookkeeping

Pin file `kernel/tests/r01a-host/src/r_rev_w16_unsafe_docs.rs`
(green re-derivation pins + 4 expected-red `defect_*` pins
asserting the correct state -- untouched by the corr lane, they
flip green when healed); TRACK-U END row; lib.rs x3 admits;
sidecar `kernel/logs/solo-integration/rev-w16-unsafe-docs.cmd.txt`.
Zero production/lane edits on this lane's own delta.

Defect pins: `defect_m_unsafedoc_rev1_guard_mechanisms_exist`,
`defect_m_unsafedoc_rev2_marker_subjects_real`,
`defect_n_unsafedoc_rev3_main342_documented_row`,
`defect_n_unsafedoc_rev4_drift_class_wording` -- red now, green
on the healed state.

## Corrective addendum (corr-w16-unsafe-docs)

The corrective lane `corr/w16-unsafe-docs` (branched off
`wave1/integration` tip `f31191a52`, which carries the merged
rev-w16-unsafe-docs review) lands the fix each defect pin names
-- all four `defect_*_unsafedoc_*` pins assert the correct state
and flip green with zero edits to this file's findings or the
review pin file.

| id | status | closure |
| --- | --- | --- |
| F-W16UD-REV-1 | CLOSED | `pmm.rs:254` no longer asserts the nonexistent max-leaf probe; the marker names the real bounds verbatim from the code (`i` under the literal `0..10` cap + the `cache_type == 0` early break). `pmm.rs:360` no longer claims `__kernel_end` is "written once during init"; the marker names the linker-symbol address-only reference (the pointer is never dereferenced) |
| F-W16UD-REV-2 | CLOSED | all six template-fill subjects rewritten with real ones: `smp.rs:2493`/`smp.rs:2503` name the direct-mapped LAPIC window at 0xFEE00000 plus the contract-bounded `reg` offset; `svm.rs:1759` names the nonzero page-aligned `base` probed just above plus the constant `0x100..0x270` ISR/IRR offsets; `tlb.rs:170` and `tlb.rs:288` name the constant-`LAPIC_BASE` window plus the constant `0x20 / 4` / `0x300 / 4`-`0x310 / 4` register offsets; `tlb.rs:742` names `frame_a`/`frame_b` as the PMM-owned frames allocated just above |
| F-W16UD-REV-3 | CLOSED | the `main.rs:342` row is honestly reclassified `uncovered` (the :340 marker covers :341; a code line intervenes) rather than covered by a new marker -- a new marker would break the frozen 586-marker census; the derived cells are corrected to 66 pre-existing / 568 lane (567 marker-adjacent + `amd_vi.rs:279` via the lane contract at :263) / 634 strict total + 1 uncovered, and the impl pin's stale literals are re-aimed with `Re-aim (corr-w16-unsafe-docs)` tags |
| F-W16UD-REV-4 | CLOSED | doc section 3 now attributes the +5 sweep drift correctly: +5 `unsafe {` blocks (vmxrun +4, cap/space +1 via the `latched.iter().any(..)` closure block), zero new `unsafe fn` |

Defect pins: `defect_m_unsafedoc_rev1_guard_mechanisms_exist`,
`defect_m_unsafedoc_rev2_marker_subjects_real`,
`defect_n_unsafedoc_rev3_main342_documented_row`,
`defect_n_unsafedoc_rev4_drift_class_wording` -- green on the
corr tree via the artifact fixes above.
