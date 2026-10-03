# rev-w21-console-open -- lane doc

Hostile independent review of `feat/w21-console-open` (impl PR
#285 against `wave1/integration`), reviewed on the fused tree
(`origin/wave1/integration` tip `49fcee820` +
`feat/w21-console-open` `0e5960baf`, merge `2f942e5de`).
Every load-bearing claim was re-derived from the committed
carrier log (`kernel/logs/w21-console-open/
carrier-release.host-smp1-m768.log`, sha256 `7e4bcaab947a`,
142,351 lines), the `vmm_smoke`/`tools/linux-guest` diff, and
re-fetched upstream Linux 7.1.13 sources (8250_port.c,
serial_core.c, kernel/irq/{autoprobe,chip,manage}.c,
arch/x86 serial.h, i8259.c) -- never from the impl lane's
narration.

## Verdict

**REVISE -- 0c/0M/3m/3n.**

The fix is SOUND: the THRE interrupt class in
`uart16550::pending_iid()` is real level-semantics 16550
behavior (RLS > RDA > THRE, IIR 0x06/0x04/0x02, level-true
while IER.THREI set -- exactly what autoconfig_irq's THR
poke and the backup-timer poll observe; proven live by the
one `w13 irq4 out=3` MaskedDrop edge at :41431). The
staged-door gate is correctly re-armed on `rdai_armed()` +
wire-idle pacing (one byte per receiver drain, single-byte
RBR cannot overrun) and strict cursor-guarded FIFO
w13->w14->w15->w20->w17 holds across both feed sites. irq=0
is verified as the guest's correct outcome -- the
`8250_port.c:1264` unconditional write is verbatim and the
config path is live (DETECT_IRQ=y -> UPF_AUTO_IRQ ->
autoconfig_irq). Zero staged bytes lost or duplicated
(scq=186/rxq=232 exact); COM2-4 untouched (comx=0,0,0);
e2e w13 armed n=1, dd echo verbatim, reboot -f -> w17r
gen=1, second boot re-ran drains. All 8 impl pins green;
abi-freeze PASS.

Charges: one fabricated upstream mechanism (the "ISA irqs
noprobe" claim -- real cause is masked delivery paths), one
byte-counting overclaim (572/~508/64, not "~596 entire"),
one live structural hazard in the new gate (transient-RDAI
window vs the driver's IIR/RBR flushes), and three label /
count / citation nits.

Report: `kernel/logs/rev-w21-console-open/REVIEW-W21-CONSOLE-OPEN.md`
Pin file: `kernel/tests/r01a-host/src/r_rev_w21_console_open.rs`
Sidecar: `kernel/logs/solo-integration/rev-w21-console-open.cmd.txt`

## What re-derives SOUND

- THRE class: pending_iid priority RLS > RDA > THRE with
  architected IIR encodings; level-true pend on IER.THREI;
  edge latched under MCR.OUT2 PC-AT gate; consumed live by
  autoconfig_irq (:1250-1252) and iir_txen_test (:2211).
- Staged-door gate: identical at serviced (:6880) + park
  (:787) sites; one byte per drain; FIFO via cursor guards
  (each feed requires its predecessor's cursor complete);
  `queue_staged(` sites exactly 9; w13 keeps `queue_input`.
- irq=0: :1264 verbatim; config chain live; serinfo
  `type=2 line=0 port=3f8 irq=0` (:92697/:96968),
  `rte4u=0 rte4m=1`, `irq4=0 inj4=0` -- all verbatim in the
  committed log; OUT2 skipped under irq==0 (:2194).
- Byte integrity: every counted script's census equals its
  const length (186/232/1); guest echoed the staged dd
  verbatim (:120221); FIFO-terminal reboot -f committed
  (:121705-8); second boot re-ran drains (:142332-4).
- No lost/dup bytes possible by construction (feed requires
  wire_pending()==0 && RBR-read); w17 miss markers absent
  by design (primary door fired first).
- Re-aim doctrine: all sibling pins keep their contracts;
  `r_rev_w14_console_echo::same_arm_zero_doors_and_pacing_rederived`
  HEALED green by the new gate needles.
- Gates: abi-freeze PASS; `cargo check -p vmm_smoke` clean;
  paired base/head FAILED diff = +14 new reds (8 sanctioned
  expected-red: 6x self-purity + frozen CMDLINE + frozen
  `w20_ier_log < 48`; + 6 defect_* red by design), -1
  healed; no unexplained flips.

## Findings

- **F-W21CO-REV-1 (m)**: doc/TRACK-U/sidecar claim "the
  ENTIRE ~596-byte staged stream drained" -- the scripted
  total is 572 (12+232+186+52+90), ~508 provably drained
  (`reboot -f` ends at offset 508), and the trailing 64 w17
  fallback-door bytes never reached the guest by design. Pin
  `defect_m_w21co_rev1_stream_total_honest`.
- **F-W21CO-REV-2 (m)**: the irq=0 mechanism "x86 ISA irqs
  are noprobe to probe_irq_on" is fabricated -- 7.1.13 has no
  noprobe marking for ISA descs (chip.c:1008 chained +
  manage.c:781 depth-1 only). Verified mechanism: irq4 was
  armed/probeable, the leg asserted it once (:41431
  MaskedDrop), but PIC was guest-disabled (:149) and RTE[4]
  masked -> probe_irq_off 0 -> :1264. Propagated into the
  uart16550.rs header + linux_leg.rs comments + 2
  pin-file comments. Pin
  `defect_m_w21co_rev2_irq0_mechanism_named`.
- **F-W21CO-REV-3 (m)**: transient-RDAI hazard -- the gate
  arms on rdai_armed(), which is also true inside
  autoconfig_irq's IER=ALL_INTR probe window (:1250) and the
  startup RBR flushes (:2278/:2312); a byte landing in RBR
  there is silently discarded (0 observed this run;
  structural). Pin `defect_m_w21co_rev3_transient_rdai_window`.
- **F-W21CO-REV-4 (n)**: park-leg w13 feed prints `w15
  script armed n=` (linux_leg.rs:796) -- mislabeled tag,
  inherited pre-existing, carried through the rewrite. Pin
  `defect_n_w21co_rev4_park_arm_label`.
- **F-W21CO-REV-5 (n)**: "9 sibling pin files" re-aimed --
  actual 11. Pin `defect_n_w21co_rev5_reaim_count`.
- **F-W21CO-REV-6 (n)**: `serial_8250 bound 4:64-95
  (77283-77975)` cited verbatim-shaped but exists only
  deinterleaved (`s1erial3_825-0` :77283); the claim is true,
  the citation form implies greppability it does not have.
  Pin `defect_n_w21co_rev6_bound_cite_form`.

## Discipline kept

Zero production bytes (rev lane): merge-range diff on
kernel/src, shared, vmm_smoke/src, init/src, tools is empty
-- deliverables are this lane's docs, pin file, sidecar,
lib.rs/TRACK-U/.gitignore admits only. US-ASCII throughout.
Paired FAILED-name diff used (never totals). QEMU zombies
reaped per convention (none spawned -- no carrier re-run
owed; the committed log was re-derived in place).
