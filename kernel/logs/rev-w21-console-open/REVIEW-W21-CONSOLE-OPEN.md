# REVIEW: w21-console-open (hostile independent review)

Lane: `rev-w21-console-open` (branch `rev/w21-console-open`)
Subject: `feat/w21-console-open`, PR #285 against
`wave1/integration`, fused onto tip `49fcee820` at merge
`2f942e5de` (review head = the fused tree, not the impl
branch alone; the impl branched at `291acd510` and its diff
carried stale-base deletes of five pin files that the fusion
restored -- union artifacts, not defects).
Docs under review: `docs/tracku/W21_CONSOLE_OPEN.md`, the
`| w21-console-open |` TRACK-U row, sidecar
`kernel/logs/solo-integration/w21-console-open.cmd.txt`, pin
file `kernel/tests/r01a-host/src/r_w21_console_open.rs`, the
`vmm_smoke`/`tools/linux-guest` diff, and the committed
carrier log.
Canonical artifact under review (re-derived verbatim):
`kernel/logs/w21-console-open/carrier-release.host-smp1-m768.log`
(sha256 `7e4bcaab947a`, 142,351 lines).
Upstream sources re-fetched for verification: Linux 7.1.13
`drivers/tty/serial/8250/8250_port.c`, `8250.h`,
`serial_core.c`, `include/linux/serial_core.h`,
`kernel/irq/{autoprobe,chip,manage}.c`,
`arch/x86/include/asm/serial.h`, `arch/x86/kernel/i8259.c`
(kernel.googlesource.com +show refs/tags/v7.1.13).
Scope: read-only on production files and lane files; every
claim re-derived independently from source and committed
artifacts.

## Verdict: REVISE -- 0 critical / 0 major / 3 minor / 3 notes

The fix itself is SOUND and re-derives in full: the THRE
interrupt-class generation is semantically correct 16550
level semantics, the staged-door gate is correctly gated and
paced, the FIFO ordering holds, the e2e evidence is real, no
staged byte was lost or duplicated, COM2-4 are untouched, and
all cited host-side needles exist verbatim at the claimed
lines. The charges are two mechanism/honesty defects in the
docs (a fabricated upstream causal claim; an overstated byte
count), one live structural hazard the impl missed in its own
gate (transient-RDAI feed window vs the driver's IIR/RBR
flush), and three label/count nits.

## Verified claims (independent re-derivation)

### C-1 pending_iid() THRE class is real 16550 semantics -- SOUND

`vmm_smoke/src/boot/uart16550.rs` `pending_iid()`:

    RLS  (lsr & LSR_OE != 0 && ier & IER_RLSI) -> IIR 0x06
    RDA  (rbr_full && ier & IER_RDAI)         -> IIR 0x04
    THRE (ier & IER_THREI)                    -> IIR 0x02
    else None

Priority RLS > RDA > THRE and the IIR encodings match the
architected 16550 register map (IIR[3:1]: 011/010/001). The
THRE term is level-true: the model drains THR at write (the
transmitter shift is instantaneous in this model), so the
class pends whenever IER.THREI is set -- exactly what real
level-sensitive hardware does (on silicon THRE re-pends when
THR empties; the driver re-primes by writing THR or clearing
THREI, which the model also handles: IER write -> refresh_irq
-> pending_iid re-eval). The real consumers re-derived from
upstream: `autoconfig_irq` (8250_port.c:1252 `serial_out(up,
UART_TX, 0xFF)` under IER=ALL_INTR+MCR.OUT2) and
`serial8250_iir_txen_test` (8250_port.c:2211), plus the
backup-timer `serial8250_timeout` IIR/LSR poll. The
`refresh_irq()` gate (`mcr & MCR_OUT2 != 0 &&
pending_iid().is_some()`) is the PC-AT OUT2 gate, and
`take_irq_edge()` latches one edge per 0->1 -- level
correct, edge counted. The ONE live IRQ4 assertion in the
committed log proves the chain end-to-end:
`w13 irq4 out=3` (MaskedDrop) at line 41431 -- the driver's
probe-window IER=ALL+THR-poke raised the class, the edge
fired, and RTE[4] was masked, so the ioapic dropped it.

### C-2 staged-door gate re-derived -- SOUND (with one missed hazard, F-REV-3)

Both feed sites (`linux_leg.rs` ~:6880 serviced, ~:787 park)
carry the identical gate:

    <script_off> < <SCRIPT>.len()
    && uart_rx.rdai_armed()          // IER.RDAI observed set
    && uart_rx.wire_pending() == 0   // wire queue empty
    && uart_rx.lsr() & LSR_DR == 0   // RBR was guest-read

One byte per qualifying drain -- the single-byte RBR can
never overrun: a byte is queued only after the previous one
has been read (LSR.DR clear implies the driver's RBR read
retired). Strict FIFO is enforced by cursor guards, not
ordering luck: the w14 site requires `w13_script_off ==
W13_SCRIPT.len()`, w15 requires w14 done, w20 requires w15,
w17 requires w20 (re-derived at the source). The serviced
and park sites share `w13_script_off`/`script_queued` (the
park leg is a cold-boot continuation of the same counters),
so FIFO ordering holds across the park boundary. The old
`!IoApic::decode_rte(4).masked` term is gone at both sites.
`queue_staged(` call sites: exactly 9 (4 serviced w14/w15/
w20/w17 + 5 park w13/w14/w15/w20/w17); serviced w13 keeps
`queue_input` single-producer style as claimed.

### C-3 irq=0 outcome -- SOUND; upstream citation :1264 verbatim

8250_port.c:1215 `autoconfig_irq`: discard pre-stirred probe
(`:1232 probe_irq_off(probe_irq_on())`), MCR=OUT1|OUT2,
`irqs = probe_irq_on()` (:1239), MCR=0, udelay(10),
MCR=DTR|RTS|OUT2, `IER=ALL_INTR` (:1250),
`serial8250_clear_interrupts` (:1251), `TX=0xFF` (:1252),
udelay(20), `irq = probe_irq_off(irqs)` (:1254), restore
MCR/IER, and `:1264 port->irq = (irq > 0) ? irq : 0;` --
the cited unconditional write is verbatim, inside
`serial8250_config_port` (:3107) on the registration path.
The guest config that reaches it re-derived:
x86_64_defconfig:178 `CONFIG_SERIAL_8250_DETECT_IRQ=y` ->
`STD_COMX_FLAGS` carries `UPF_AUTO_IRQ` (arch/x86
serial.h) -> serial_core.c:2514 `if (port->flags &
UPF_AUTO_IRQ) flags |= UART_CONFIG_IRQ` -> autoconfig_irq
runs for ttyS0-3. Committed log confirms the observed
outcome: guest's own serinfo `type=2 line=0 port=3f8 irq=0`
(:92697, :96968 -- deinterleaved but unambiguous),
`rte4u=0 rte4m=1` (:38142), `irq4=0 inj4=0` (:38141),
`comx=0,0,0` (:38142). `serial8250_init_mctrl` (:2194 `if
(port->irq) port->mctrl |= TIOCM_OUT2`) confirms OUT2 is
skipped under irq==0 -- the model's polled port is the
driver's own chosen configuration, not a defect.

### C-4 Log needles -- all verbatim or honestly deinterleaved

Re-grepped verbatim on the committed 142,351-line log:

    :149    [KERN] Legacy 8259 PIC disabled
    :16922  cmdline `console=ttyS0,115200 ... conprobe ...`
    :37951  w13 script armed n=1
    :38141  w14 echo done: rx_in=1 irq4=0 inj4=0 rx_rd=1
            tx_echo=0 rx_lines=0 init_seen=0
    :38142  w20 done: scq=0 script=0/52 ... comx=0,0,0
            rte4u=0 rte4m=1 (urd LSR poll census 1354)
    :90483  /dev/console open `fd=3` (deinterleaved fragment)
    :92697  TIOCGSERIAL `port=3f8 irq=0` (deinterleaved)
    :96968  serinfo `type=2 ... irq=0 flags=b10000e0c0`
            (deinterleaved)
    :120221 `/dev/vda bs=512 skip=9 count=1|od` echo +
            `reboot: Restarting system`
    :121705-8 w17r reset req/commit gen=1 + re-authored
    :142332 w14 done: rsec=56 wsec=8 ok=6 rxq=232 (2nd boot)
    :142334 w15net done: scq=186 (2nd boot)
    :142330 w9 tight-loop bound rip=0x100264 (run end, not a
            wedge)

The one assertion edge `w13 irq4 out=3` at :41431 (above).
`w17-rb-miss` / `srq-miss` / sysrq markers absent -- the
`reboot -f` door fired first, so the fallback-door tail never
ran (by design; see F-REV-1 for the accounting nit).

### C-5 No staged byte lost or duplicated -- SOUND

The counted scripts match their const lengths exactly in the
second-boot census: `scq=186` == W15_SCRIPT (186 bytes),
`rxq=232` == W14_SCRIPT bytes accepted at its census (232),
w13 `rx_in=1 rx_rd=1` (first byte queued, read by guest).
The pacing (one byte per drain, wire_pending==0 required)
makes duplication impossible by construction -- a byte can
only advance after the previous was guest-read. The guest
echoed W14_SCRIPT line 4 verbatim back on the wire
(`dd if=/dev/vda bs=512 skip=9 count=1|od` at :120221), and
the FIFO-terminal `reboot -f` executed and committed
`w17r reset gen=1`.

### C-6 COM2-4 untouched; other boots unbroken -- SOUND

Only one uart model instance exists (uart_rx, COM1); the
w21_comx census prints `comx=0,0,0` -- zero PIO touches on
0x2f8/0x3e8/0x2e8. The pending_iid change affects every
uart instance, but it is semantically the architected
behavior (a THRE class that real parts generate), so a
second modeled port would still bind correctly. A boot
without serial8250 binding never sets IER.RDAI, so the gate
simply never fires -- the scripts starve harmlessly (scq=0),
same as pre-change on an irq-less port.

### C-7 Re-aims preserve sibling pin doctrine -- SOUND

All re-aimed sibling pins were re-verified on the fused
tree: the impl's 8 own pins pass (`w21` filter: 8/8 green),
and the paired base-vs-head FAILED diff shows the re-aim
collateral is exactly the sanctioned classes. One frozen
review pin actually HEALED:
`r_rev_w14_console_echo::same_arm_zero_doors_and_pacing_rederived`
was red at base (asserting the old gate needles) and is
green on the fused tree with its re-aimed needles
(`rdai_armed() && wire_pending()==0 && LSR_DR`) -- direct
in-suite evidence the new contract is what the re-aimed
siblings now assert.

### C-8 Gates -- re-run independently

    abi-freeze:  PASS (bound proof @50da743d9d5f; frozen
                 surface identical to committed manifest)
    cargo check  vmm_smoke --target x86_64-unknown-none: clean
    own pins:    8/8 green (w21 filter)
    full --lib:  8899 passed / 504 failed / 19 ignored;
                 paired vs base @49fcee820 (497 failed):
                 +14 new reds = 8 sanctioned expected-red
                 classes (below) + this lane's 6 defect_*
                 pins (red by design); -1 healed (above).

New reds on the fused tree, all integrator-owned:

  - 6x head-relative self-purity pins
    (`r_rev_w15_blk_mount::zero_production_bytes`,
    `r_rev_w15_exception_delivery::zero_production_bytes_rederived`,
    `r_rev_w15_net_bind::zero_production_bytes_rederived`,
    `r_rev_w16_nohz_broadcast::zero_production_bytes`,
    `r_rev_w16_unsafe_docs::bookkeeping`,
    `r_rev_w20_pdptr_shadow::zero_unowned_production_bytes`)
    -- the impl lane legitimately touches vmm_smoke/tools,
    so the frozen "zero production bytes since their merge
    base" predicates trip. Sanctioned class, do not chase.
  - `r_audit_merge22::merge_unions_verified` -- frozen audit
    needle is the pre-conprobe CMDLINE literal; the lane's
    ` conprobe` token honestly changed it.
  - `r_corr_w20_shell_interact::corr_rev1_tracer_bounds_named`
    -- frozen corr needle `w20_ier_log < 48` broken by the
    honest cap raise to 160 in the leg rewrite.

## Findings

### F-W21CO-REV-1 (m): staged-stream byte accounting is wrong and coverage overstated

`docs/tracku/W21_CONSOLE_OPEN.md` claims "the ENTIRE
~596-byte staged stream drained" (same claim in the TRACK-U
row and the sidecar). Re-derivation from the script consts
(`linux_leg.rs` :6039-6116):

    W13  12 bytes   "echo w13-rx\n"
    W14 232 bytes   blk-probe stream
    W15 186 bytes   net-probe stream
    W20  52 bytes   shell-probe stream
    W17  90 bytes   reboot-driver stream
    ---  572 staged total -- no 596-byte total exists anywhere

Provably drained: `reboot -f\n` completes at cumulative
offset 508 and the reset committed (`w17r reset commit gen=1`
:121708). The trailing 64 w17 bytes -- `echo w17-rb-miss`,
`echo b > /proc/sysrq-trigger`, `echo w17-srq-miss` -- are
the fallback-door tail that never reached the guest (miss
markers correctly absent), BY DESIGN because the primary
door fired. So "the entire stream drained" overstates: 508
of 572 bytes reached the guest; 64 were structurally
unreachable the moment the door fired; and "~596" is a
miscount of the 572-byte stream. Corrected state: report
572 staged / ~508 drained / 64 unreachable-by-design (or
drop the absolute total) across doc + TRACK-U + sidecar.

### F-W21CO-REV-2 (m): the irq=0 MECHANISM claim is fabricated upstream

The doc/sidecar/pin-file comments assert "x86 ISA irqs are
noprobe to probe_irq_on" as the reason autoconfig_irq
returns 0. Re-fetched 7.1.13 sources refute it: nothing
marks ISA irq descs noprobe -- `irq_settings_set_noprobe`
has exactly two callers (chip.c:1008 for chained interrupt
handlers, manage.c:781 for the depth-1 re-enable path), and
`probe_irq_on` (kernel/irq/autoprobe.c) activates+startups
every `irq_settings_can_probe` desc; ISA descs are
probeable by design. The verified causal chain is
delivery-path masking, not noprobe: irq4 WAS armed and
waiting during the probe (probeable desc, activated by
:1239), the model DID assert the line once (`w13 irq4
out=3` MaskedDrop at :41431 -- the THR-poke THRE edge),
but nothing could deliver it: the guest's `Legacy 8259 PIC
disabled` (:149, early init) masks PIC input 4, and ioapic
RTE[4] was masked because `request_irq(4)` only runs on a
nonzero probe result -- circular and consistent. probe_irq_off
returned 0 -> :1264 `port->irq = 0`. The OUTCOME is right
and matches real hardware on a masked-PIC boot (IRQ4 would
pend in IRR undelivered); the stated mechanism is not real
upstream behavior. The same fabricated claim is propagated
into the `uart16550.rs` header ("the guest binds IRQ4 like
the PC-AT wiring promises" -- it never binds IRQ4 at all),
linux_leg.rs comments, and two re-aimed pin-file
comments (r_rev_w14_console_echo, r_rev_w13_uart16550_rx).
Corrected state: name the masked-delivery-path mechanism
(PIC guest-disabled pre-probe + RTE[4] masked pending a
nonzero probe) and drop the noprobe claim everywhere it was
copied.

### F-W21CO-REV-3 (m): transient-RDAI feed hazard -- staged bytes can be silently eaten

The new gate arms on `rdai_armed()` alone plus wire pacing.
`rdai_armed()` (IER.RDAI observed set) is also true inside
windows where the driver will discard RBR content: during
`autoconfig_irq` the driver writes `IER=ALL_INTR`
(8250_port.c:1250, RDAI set) for ~20+ us around
`serial8250_clear_interrupts` (:1251 -- reads IIR+RBR and
discards), and the same flush runs at `serial8250_startup`
(:2278, :2312). A staged byte that lands in RBR inside
either window is read and thrown away -- the shell then
sees a corrupted stream (e.g. `cho w13-rx`) with no
residual marker. Zero loss observed in the committed run
(`rx_in=1`, `scq=186`, `rxq=232` all exact), and the window
is narrow (~one flush read + ~20us in early boot, before
the leg's scripts are long), but the hazard is structural:
the arm condition is satisfied by the probe's own IER write
and there is no term excluding pre-open drains. This is a
defect the impl missed in its own gate -- the same class
of thing it was chartered to hunt. Corrected state: add a
term that defers feeds until the port is actually claimed
(console-open / startup complete -- e.g. an arm latch that
requires RDAI to have been continuously held, or gate on
the driver's post-startup IER), or document the accepted
hazard with its bound.

### F-W21CO-REV-4 (n): park-leg w13 feed prints a mislabeled arm tag

`linux_leg.rs:796`: the PARK site's w13 staged feed prints
`w15 script armed n=` (the serviced site at :6893 correctly
prints `w13 script armed n=`). Pre-existing at base
`49fcee820` (inherited defect), but the impl re-touched this
exact block's gate and carried the wrong tag through. A
reader mapping `w15 script armed` in the park-leg log to the
w15 stream gets a wrong attribution. Corrected state: the
park w13 feed prints `w13 script armed n=`.

### F-W21CO-REV-5 (n): re-aim blast radius is undercounted

Doc/sidecar/TRACK-U say "re-aims w/ provenance across 9
sibling pin files". Actual `Re-aim (w21-console-open)`
tagged sibling pin files: 11 (r_w13_uart16550_rx,
r_rev_w13_uart16550_rx, r_w14_virtio_blk_e2e,
r_rev_w14_virtio_blk_e2e, r_rev_w14_console_echo,
r_w15_net_bind, r_corr_w15_halt_wake, r_w16_pf_delivery,
r_audit_merge18, r_w20_shell_interact, r_rev_w17_clean_reboot
-- plus the lane's own pin file and lib.rs). Undercount is
the benign direction, but the census claim is wrong.

### F-W21CO-REV-6 (n): "serial_8250 bound 4:64-95" exists only deinterleaved -- sidecar/TRACK-U cite it verbatim-shaped

`serial_8250 bound 4:64-95` never appears verbatim in the
log; the /proc/tty/drivers region (:77283-77975) carries
only deinterleaved fragments (`s1erial3_825-0` :77283).
The lane doc handles it honestly (:101 explicitly says the
lines "deinterleave to `serial_8250 /dev/ttyS* 4:64-95
serial`"), but the sidecar and the TRACK-U row repeat
`serial_8250 bound 4:64-95 (77283-77975)` with no qualifier
-- a reader greping the cited lines finds nothing. The
claim itself is true (TIOCGSERIAL type=2 + open verdicts
prove the 8250 bound ttyS0). Corrected state: the sidecar
and TRACK-U citation carries the deinterleave qualifier the
doc already uses.

## What was verified NOT to be a problem

- THRE vs real-16550 quirks: the level-true pend matches;
  the instantaneous THR drain is a documented model
  simplification, not a semantic defect (the driver's
  iir_txen_test and tx priming behave identically).
- Pacing starvation: feeds require a guest RBR read, so the
  leg cannot monopolize the drain; other queues are not
  starved.
- "Never fires" boots: without serial8250 binding the arm
  never sets and scripts starve harmlessly (scq=0) --
  honest no-op, same as pre-change.
- The impl branch's 5 pin-file "deletions" were stale-base
  artifacts (forked at 291acd510, predating merge-22);
  restored by the fusion union -- not a defect.
- Log `No irq handler for 0.48` x14: stray LAPIC-vector
  lines, unrelated to the serial path (verified).

## Lane bookkeeping

Zero production bytes on this lane (verified by
`zero_unowned_production_bytes`: merge-range diff on
kernel/src, shared, vmm_smoke/src, init/src, tools is
empty). Deliverables: this review doc,
`docs/tracku/REV_W21_CONSOLE_OPEN.md`, pin file
`kernel/tests/r01a-host/src/r_rev_w21_console_open.rs`
(6 `defect_*` pins asserting the corrected states + green
re-derivation pins + bookkeeping), sidecar
`kernel/logs/solo-integration/rev-w21-console-open.cmd.txt`,
lib.rs x3 admits, TRACK-U END row, .gitignore negation.

## Corrective addendum (corr-w21-console-open)

The corrective lane `corr/w21-console-open` (branched off
`origin/wave1/integration` tip `17589c497`, which carries this
review's merge `dcec0e0b7`) lands the fix each defect pin names
-- all six `defect_*_w21co_rev*` pins assert the correct state
and flip green with zero edits to this file's findings or the
review pin file.

| id | status | closure |
| --- | --- | --- |
| F-W21CO-REV-1 | CLOSED | every surface reports the honest decomposition -- 572 bytes staged (12+232+186+52+90), 508 provably drained (`reboot -f` ends at stream offset 508), the 64-byte w17 fallback tail unreachable by design; corrected on the lane doc, impl sidecar, TRACK-U impl row, and the quoted claim in the review row |
| F-W21CO-REV-2 | CLOSED | the fabricated noprobe mechanism is gone from the doc, sidecar, uart16550.rs header, linux_leg.rs comments, and both re-aimed pin-file comments; all now name the verified cause -- irq4 undeliverable (PIC guest-disabled :149 + RTE[4] masked + the one probe edge MaskedDrop'd :41431) -> `probe_irq_off` 0 -> `8250_port.c:1264` `port->irq = 0` |
| F-W21CO-REV-3 | CLOSED | `rx_claimed()` gates every feed (10 sites): IER.RDAI must hold `RDAI_QUIESCE` (64) consecutive serviced exits since its last edge, so a staged byte can never land inside the IER=ALL_INTR probe window (widest observed: 20 exits) or the startup RBR flushes; `rdai_hold` resets on any RDAI edge and ticks at the top of `advance()` |
| F-W21CO-REV-4 | CLOSED | the park-leg w13 feed prints `w13 script armed n=` (two w13 arm prints total, serviced + park); no `w15 script armed` label remains |
| F-W21CO-REV-5 | CLOSED | the lane doc reports 11 sibling pin files carrying the `Re-aim (w21-console-open)` tag (filesystem-verified by the corr pin) |
| F-W21CO-REV-6 | CLOSED | every `4:64-95` citation on the impl sidecar and TRACK-U now carries the deinterleave qualifier the lane doc already used |

Defect pins: `defect_m_w21co_rev1_stream_total_honest`,
`defect_m_w21co_rev2_irq0_mechanism_named`,
`defect_m_w21co_rev3_transient_rdai_window`,
`defect_n_w21co_rev4_park_arm_label`,
`defect_n_w21co_rev5_reaim_count`,
`defect_n_w21co_rev6_bound_cite_form` -- green on the corr tree
via the artifact fixes above.
