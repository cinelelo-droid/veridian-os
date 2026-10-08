# CORR-W25-RESTART-SYSCALL -- corrective leg of rev-w25-restart-syscall

The corrective leg closing the findings of
`docs/tracku/reviews/w25-restart-syscall.md` (VERDICT REVISE --
1C/2M/2m/1nn; review merged at `6d879ecec` onto
`wave1/integration`, the tip this lane branched off; rev pin
`kernel/tests/r01a-host/src/r_rev_w25_restart_syscall.rs`,
review evidence `kernel/logs/rev-w25-restart-syscall/`). The
five `defect_F_w25rs_rev{1..5}_*` pins assert the FIXED states;
this lane lands the remedies with zero edits to the review
pin, the review doc's findings, the review sidecar, and the
review evidence -- closure rides the corr pin
`kernel/tests/r01a-host/src/r_corr_w25_restart_syscall.rs`,
this doc, and the append-only `## Corrective addendum
(corr-w25-restart-syscall)` at the END of the review doc.

No `/dev/kvm` on the corr box (6.8.0-1061-aws, /dev/kvm
present but no rw): host-side re-probe evidence is the
accepted substitute per the brief's F-W25FV-REV-2 class
precedent -- the envelope is disclosed verbatim in
`kernel/logs/corr-w25-restart-syscall/corr-reprobe.txt` and
the `kernel/logs/w25-restart-syscall/host-probe.log` CORR
ADDENDUM.

## F-W25RS-REV-1 (C) -- union fence breach -- ALREADY CLOSED integrator-side

Commit `b1b2f4102` ("radix-12 repartition (F-W25RS-REV-1)")
re-based the armed `stage_span` 3888..4096 -> 3840..4096 (256
declared slots) and grafted the loader clause carrying the
merged-tip truth: 191 PT_LOAD (162+18+11) = demand 210,
sha256 `9391fc60..`. The defect pin is GREEN at this lane's
base (verified: the clause contains the merged-tip literals
and `base 3840 + demand 210 <= limit 4096` holds with 46
slots headroom). This lane touches zero loader bytes.

Radix-12 fence report (required): the FEATURED build was
re-measured on the merged tree at this lane's healed head
with the verbatim RUSTFLAGS recipe (`-Tagent.ld
--entry=_start -z max-page-size=4096 relocation-model=static
code-model=small -static --no-dynamic-linker`, nightly
2026-09-02, `-p vmm_smoke --target x86_64-unknown-none
--release --features w22-virtio-console`):

    LOAD R E  vaddr 0x400000 filesz 0xa2000 -> 162 pages
    LOAD R    vaddr 0x4a2000 filesz 0x11020 ->  18 pages
    LOAD RW   vaddr 0x4b4000 filesz 0xafb0  ->  11 pages
    PT_LOAD total 191; +18 stack +1 DDENV = demand 210
    sha256 9391fc604c3e774a433ad9fbb59d52c6193324355ec33a47d969b7dbf4361fb5

ZERO-GROWTH vs the rev's merged-tip measure -- the corr
heals are comment/doc/evidence-only plus two u16->u64
narration words in linux_leg comments, so the binary is
byte-identical to the rev's merged-tip measure.
Receipt: `kernel/logs/corr-w25-restart-syscall/elf-remeasure.txt`.

## F-W25RS-REV-2 (M) -- the armed block IS replayable inside the delivered-handler window -- CLOSED

The falsified claim ("the armed block is NOT user-replayable
/ never a user door / every user-invoked nr-219 answers
-EINTR on every reachable surface") is removed on every
surface and the in-handler replay leg is committed:

- `docs/tracku/W25_RESTART_SYSCALL.md` -- the intro
  paragraph and the `ars`/`ar2` bullet re-narrated: post-
  handler the armed block is gone for the user door, but
  INSIDE the delivered handler (pre-rt_sigreturn) a raw
  nr-219 DOES replay the block (~1920ms -> 0).
- `tools/linux-guest/src/w25-restart-syscall-uart.h` -- the
  header comment re-narrated: the post-handler -EINTR
  window and the in-handler replay are both recorded.
- `kernel/tests/r01a-host/src/r_w25_restart_syscall.rs` --
  the `//!` docstring records the handler-window replay
  truth.
- Evidence: `kernel/logs/corr-w25-restart-syscall/
  corr-probe-inhandler.c` installs a SIGALRM handler that
  calls raw nr-219 twice before rt_sigreturn;
  `corr-probe-inhandler.out` records the measured replay
  (`in-handler: rst1=0 elapsed=1919ms rst2=0`, post-handler
  `raw219=-4`); `corr-reprobe.txt` discloses the envelope.
  The `host-probe.log` CORR ADDENDUM carries the
  `in-handler` token + the verbatim transcript.

## F-W25RS-REV-3 (M) -- the ax=219 rewind is user-stageable via a blocked signal -- CLOSED

- `tools/linux-guest/src/w25-restart-syscall-uart.h` drops
  "the freezer/ptrace/jobctl-internal resume path" and
  `docs/tracku/W25_RESTART_SYSCALL.md` drops "the
  freezer/ptrace/jobctl-internal path"; both now record
  that the no-deliverable condition is user-stageable.
- Evidence: `kernel/logs/corr-w25-restart-syscall/
  corr-probe-blocked.c` masks SIGALRM (SIG_BLOCK), starts a
  2000ms nanosleep, fires the kill mid-sleep, then unblocks.
  `corr-probe-blocked.strace` records the kernel-internal
  replay completing: `rt_sigprocmask(SIG_BLOCK, [ALRM],
  NULL, 8) = 0`, the mid-sleep SIGALRM kill, then
  `restart_syscall(<... resuming interrupted clock_nanosleep
  ...>) = 0` -- the sleep completes rc=0 (el=2000ms,
  rm=1919ms) and the pending SIGALRM delivers post-expiry
  (hit_at=2000ms). The host-probe.log CORR ADDENDUM carries
  `restart_syscall(...) = 0` + `SIG_BLOCK`.
- Field-variance note: this leg's nanosleep populated rmtp
  (rm=1919ms) where the rev's probe3 measured rm=0 -- the
  invariant is the `restart_syscall` rc=0 dispatch, not the
  rmtp copyout; disclosed in `corr-reprobe.txt`.

## F-W25RS-REV-4 (m) -- stale u16 narration on three surfaces -- CLOSED

The committed code is `static W25RS_CTRS: [AtomicU64; 23]`
(184B .bss; u64 is FORCED by the healed shared helpers'
`&[AtomicU64]` signature -- correct code, wrong narration).
All three surfaces now narrate u64:

- `vmm_smoke/src/linux_leg.rs` -- the W25RS graft comment
  narrates `[AtomicU64; 23]` (184B .bss). NOTE: the defect
  pin's `!leg.contains("door-call tallies -- u16")` is
  file-flat, so the two SIBLING census comments (w25kp
  `[AtomicU16; 36]`, w25ms `[AtomicU16; 38]` -- their
  counters really are u16) were re-worded "in u16 counters"
  to drop the colliding literal while preserving the true
  narration. Comment-only edits; zero code bytes.
- `kernel/tests/r01a-host/src/r_w25_restart_syscall.rs` --
  the `//!` docstring narrates `[AtomicU64; 23]`.
- TRACK-U impl row `| w25-restart-syscall |` names
  `[AtomicU64;23]`.

## F-W25RS-REV-5 (m) -- impl pin staging numbers -- CLOSED

The docstring now records the measured envelope: the
signaler-child kill fires ~80ms into the 2000ms nanosleep ->
rmtp ~=1915-1920ms (host re-probe rm=1919; committed
dry-run rm=1915). The literals "60ms" and "rmtp~220ms" are
gone from the impl pin.

## F-W25RS-REV-6 (nn) -- record corrections -- CLOSED (record-only)

Narrated in the review addendum (append-only) and here; no
frozen surface touched:

- "strictly after w25ms's" is lane-vintage: on the merged
  tree the w25mre census runs between w25ms's done print
  and w25rs's.
- The rev sidecar cites carrier marks :32904/:38194 where
  the committed carrier log carries :32920/:38232 (the
  :97293 `w25rs done:` cite is correct).
- The dispatch's second-parent tag `72067a7d2` names a
  w25-process-mrelease merge; the real second parent of the
  reviewed merge `da2d1b9f7` is lane tip `94d4b7731`
  (parents `7ac2d94b4` + `94d4b7731`), already recorded
  verbatim in the rev pin docstring.

## Scope + gates

Corr pin `kernel/tests/r01a-host/src/r_corr_w25_restart_syscall.rs`
(one pin per finding + defect-pin-verbatim + declared-scope +
heal-confinement + bookkeeping); lib.rs x3 (sorted MODS +
pair-adjacent ROWS + END decl). Sidecar
`kernel/logs/solo-integration/corr-w25-restart-syscall.cmd.txt`
records the verbatim gates: filtered pin runs
(`r_corr_w25_restart_syscall`, `r_rev_w25_restart_syscall`),
the paired suite (base `6d879ecec` detached vs head) with the
FAILED-list comm and EXPECTED-RED -> GREEN attribution, and
`bash tools/check-abi-freeze.sh` PASS. Evidence +
suite tails under `kernel/logs/corr-w25-restart-syscall/`
(.gitignore negations: .log/.txt/.strace/.out/.c). US-ASCII
throughout; rustfmt applied to the pin file.

ZERO bytes in kernel/, shared/, libveridian/, pm/, init/src;
the only non-comment production-adjacent surfaces are the
`vmm_smoke/src/linux_leg.rs` comments and the
`tools/linux-guest` uart.h comment. The review pin file, the
review doc's findings text, the review sidecar, and the rev
evidence dir are byte-frozen (`corr_defect_pins_verbatim`
asserts the pin's base bytes).
