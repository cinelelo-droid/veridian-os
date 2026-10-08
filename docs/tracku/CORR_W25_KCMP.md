# CORR-W25-KCMP -- corrective leg closing the five rev-w25-kcmp findings

Lane: `corr/w25-kcmp` off `origin/wave1/integration` tip
`c7bbb9b83` (the rev-w25-kcmp heal merge itself, so no fuse
was needed). Review: `docs/tracku/reviews/w25-kcmp.md`
(verdict REVISE -- 0C/2M/3m/0nn). The five
`defect_F_w25kp_rev{1..5}_*` pins in
`kernel/tests/r01a-host/src/r_rev_w25_kcmp.rs` assert the
corrected states; the closures land with zero edits to the
review pin file, zero edits to the review doc's findings
(an append-only `## Corrective addendum (corr-w25-kcmp)`
section closes the report), and zero
kernel/src/shared/libveridian/pm/vmm_smoke bytes.

## F-W25KP-REV-1 [M] -- `[AtomicU64; 36]` claimed, code is `[AtomicU16; 36]`

`vmm_smoke/src/linux_leg.rs` declares
`static W25KP_CTRS: [AtomicU16; 36]`. The width was not a
cosmetic slip: 36 x u16 = 72B, and that is exactly why the
127B `W25KP_STAGES` blob + 72B counters + pad fit LOAD3's
216B post-diet headroom -- U64 counters alone would cost
288B and not fit.

CLOSED: `docs/tracku/W25_KCMP.md` (census paragraph) and
the TRACK-U `| w25-kcmp |` row now state `[AtomicU16; 36]`,
and the doc's byte-budget sentence re-derived honestly (the
narrower width is the reason the census fit).

## F-W25KP-REV-2 [m] -- `slf` narrated as the all-eight-types sweep

`tools/linux-guest/src/w25-kcmp-init.c` runs
`for (i = 0; i < 7; i++)`: `slf` sweeps types 0..6
(FILE..SYSVSEM). The eighth type's NULL-slot -EFAULT case
is `epz` (init.c:768), not `slf`; EPOLL_TFD's live-type
coverage lives in the `eph..epz` door family.

CLOSED: `docs/tracku/W25_KCMP.md` (slf bullet) narrates the
7-type sweep and attributes the EPOLL_TFD/NULL case to
`epz`; the impl sidecar
`kernel/logs/solo-integration/w25-kcmp.cmd.txt` reads
"7-type rc=0 (t=0000000)" instead of "rc=0 x8"; the TRACK-U
impl row already reads "7-type rc=0" after the F-1/F-5
heals.

## F-W25KP-REV-3 [m] -- strace decomposition falsified (ded 2 + EPOLL_TFD 8)

Re-derived from the regenerated unfiltered
`kernel/logs/w25-kcmp/dry-run.strace` (grep -c 'kcmp(' =
37; -c KCMP_EPOLL_TFD = 9): dck 1 + slf 7 + fork family 6
(fvm/fif/ffs/fsh/fio/fsv) + clone family 6 (cvm/cif/cfs/
csh/cio/csv) + fdl 3 (pf/d0/ci) + ded 1 + bty 2 + bix 2 +
EPOLL_TFD 9 (eph/epm/ept/epn/epc/epb/epe/epx/epz) = 37.
The old "slf 8 + ded 2 + EPOLL_TFD 8" decomposition
double-counted `slf` and `ded` by inventing an eighth slf
call that never happens.

CLOSED: `kernel/logs/w25-kcmp/host-probe.log` strace-ledger
block now carries the re-derived decomposition.

## F-W25KP-REV-4 [M] -- committed strace post-filtered; probe log narrated absent lines + fabricated op=2

Heal taken: **regenerate the strace unfiltered** (the
sanctioned branch). Same host kernel (6.8.0-1061-aws), same
documented dry patch (w25_com1_raw -> dup2(1,300) +
w25_write(300,...)), same documented strace envelope
(`strace -f -e trace=kcmp,epoll_create1,epoll_ctl,openat,
open,clone,fork,dup2,pipe,wait4,write,exit_group` under
`unshare --fork --pid --mount-proc`). The new committed
`dry-run.strace` is the raw capture: `open("/dev/null")=7`
(frk d0) and `=8` (fdl pf) and the child's `=4` (raw
`w25_open` at init.c:399), `open("/dev/ttyS0")=3`, the
printk-mute `write(3,"0")`, `dup2(1,300)`, all 35
`write(300,...)` mark emits, the pipe-protocol bytes, and
`exit_group(0)`. `dry-run.out` re-captured from the same
run (ordering rcs rotate 1<->2 per boot as the doc already
discloses).

op=2 re-derivation (init.c): `w25kp_open` fires only at
init.c:384 (the frk d0 /dev/null pre-open) and init.c:509
(the fdl pf /dev/null) -> op=2. The fdl child's served open
is a raw `w25_open` at init.c:399, correctly untallied --
the child runs outside the w25kp_ instrumentation path.

CLOSED: `kernel/logs/w25-kcmp/dry-run.strace` +
`dry-run.out` replaced by the unfiltered re-capture;
`host-probe.log` gains a re-capture note, drops the "the
/dev/null lines include" + "epe non-epoll door"
fabrications, and narrates the real three-open picture and
the true op attribution (init.c:384 + :509 tallied, :399
untallied).

## F-W25KP-REV-5 [m] -- `epc` misnarrated as an epoll_ctl cooperation proof

The TRACK-U impl row called `epc` a cross-pid epoll_ctl
cooperation proof. In truth `epc` (init.c:683) is a pure
`w25kp_kc(sp, self, EPOLL_TFD, tp[0], &sl)` kcmp compare --
no epoll call runs at `epc` at all. `w25kp_ectl` fires
exactly once, at `eph` (init.c:637). `epc` asks the
CLONE_FILES sibling whether its idx1 view resolves the fd
that `eph` registered on the shared fd table; it returns
rc=0/st=0 -- a cross-pid *kcmp* cooperation proof.

CLOSED: the TRACK-U `| w25-kcmp |` row re-narrates `epc`
as the pure kcmp compare; `docs/tracku/W25_KCMP.md` (epc
bullet) drops the "parent adds the fd to the sibling's
epoll instance via epoll_ctl" story; the impl pin's `//!`
header comment (which carried the same falsified phrase)
re-narrated -- comment-only, zero test bytes.

## Verdict of the corrective pass

All five falsified surfaces rewritten to the re-derived
truth; every defect pin's `!contains` re-anchor now holds
on the healed surfaces and the `contains` needles land on
the truthful literals. Zero kernel/src/shared/libveridian/
pm/vmm_smoke bytes; zero init/src bytes; review pin
byte-identical; review doc append-only.
