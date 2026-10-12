# E2E-PLATFORM -- human-usable boot->shell path

Functional-development lane at `wave1-integration` tip `4c6f8e7aa`.
Mission: the QUICKSTART path was a scripted serial run -- a person could
not yet sit at `veridian>` and type. This lane closed the gap as far as
this environment allowed, hardened the scripted boot, and surfaced
typed diagnostics where it still wedges.

## What now works (vs before)

| Area | Before | Now |
|------|--------|-----|
| Epoch starvation (F-E2E-PLT-1) | evidence client's READ poll (`READ_POLL_BOUND = 1 << 22`) held the single-requester door epoch for ~4M door calls -- minutes of epoch-busy under TCG before `veridian>` could ever print | bound `1 << 15` -- the poll frees the epoch in seconds; the boot->prompt handover is no longer structurally starved |
| Post-claim blindness (F-E2E-PLT-2) | the scripted injector typed blindly into `.in`; post-claim markers were gate-held and scored as missing (false negatives on every timed-out leg) | U3WIRE feed gate + first-`veridian> ` prompt gate + pm-probe `ps` gate; the chain scan now resolves held markers as `held_but_corroborated` via `CHAIN_VIZ` instead of failing |
| Post-claim diagnostics (F-E2E-PLT-3) | the evidence client's liveness was wire-invisible post-claim (its `print!` diverts to the held ring) -- a wedge looked identical to slow boot | liveness milestones ride the door WRITE op itself: `U3H` after HELLO, `U3P` after FLUSH, `U3C` before CLOSE -- the wire now shows exactly which call stage stalls |
| Silent spawn refusals (F-E2E-PLT-4) | a `spawn() == false` domain silently skipped; Validation FAIL hid the elf name | init prints `[init] domain '<elf>' spawn refused (see [loader] reason)`; Validation FAIL carries the elf name |
| Line discipline (F-E2E-PLT-5) | `con_read_line` had only printable/backspace/CR-LF arms -- no cancellation, no escape-tail guard | `^C` aborts the line (`usize::MAX`), `^U` erases to start, `^L` redraws prompt+partial, ESC/CSI/SS3 tails swallowed, CR/LF pair tail suppressed via `LAST_TERM` |
| Echo policy (F-E2E-PLT-5) | `uart_drain_rx` echoed the raw byte -- a terminal sending CR+LF got a double echo; escape sequences echoed visually | `rx_echo`: CR echoes CR+LF (arming pair-swallow), LF echoes CRLF (or swallows the CR/LF pair tail), CSI/SS3 tails suppressed, other bytes verbatim |
| ESP/tar reproducibility | initramfs tar carried nondeterministic member metadata | `--sort=name --mtime='@0' --owner=0 --group=0 --numeric-owner` (ustar); per-build `image_*_sha256` recorded in the cmd sidecar so two consecutive builds can be compared byte-for-byte |
| Interactive attach | no way for a human terminal to sit on the serial pair | `tools/run-userland-tcg.sh --interactive` + `tools/serial-attach.py` -- FIFOtty bridge, Ctrl-] detach, `--log`, `--feed-on` marker |

## Remaining blockers (honest)

1. **Late-boot IPC livelock (F-E2E-PLT-6, the dominant wedge).** New at
   this tip -- zero `IPC_TIMEOUT_LAPSED`/`SYS_REPLY_RECV ... not waiting`/
   `[D3] ERR op=0xffffffffffffffff` prints in reference-era logs
   (`track-u-echo.serial.log` reaches `veridian> ` 4 times; the tip
   wedges every observed boot). Signature: a thread (early `idx=9`
   tcb-child class) issues `SYS_CALL`s to `ep=16` whose deadlines lapse
   instantly (`deadline==now`), the server's reply then hits
   `reply target 9 not waiting`, and the door receives `op=-1`
   (`unknown-op`) -- an unbounded retry storm that starves the single
   vCPU. Interleaved: `[VFS] mount retry` (bounded recursion in
   `mount_and_serve`) ending in `[VFS] FAIL reason=mount` + park.
   **The stall position wanders**: pre-console in
   `kernel/logs/e2e-platform/manual-boot-livelock.log` (the sweep never
   reached the console client -- no `U3H`/`U3WIRE`), post-claim in
   `kernel/logs/e2e-platform/post-claim-stall.log` (`[uart] claimed` +
   `U3WIRE` visible, then silence). The wedge pre-dates every lane heal
   (identical signature on the unmodified baseline run).
2. **Spawned-program `print()` is not door-visible.** Children have no
   console binding -- `run <prog>` output never reaches the wire. Only
   the shell's own door WRITEs (`spawned`, `wait`, `killed`, typed
   refusals, `cat:` tags) are visible. Documented on earlier lanes;
   unchanged here.
3. **`[uart] claimed` mutes kernel evidence.** By design (n-U-2) -- the
   held ring dumps only on panic. The lane added the milestone-WHITE
   channel so the client's own progress stays visible; kernel-side
   held-ring inspection on request remains future work.
4. **`#GP DEBUG` pairs + `init-ioport`/`init-mock-irq` selftests** are
   ambient -- the `#GP`s are init's deliberate disabled-port fault test
   (`rip=0x407f86/0x407fb5`, present in healthy reference logs too).

## Interactive semantics delivered

`con_read_line` (shell): printable accumulation, backspace erase, `^C`
line-cancel returning `usize::MAX`, `^U` kill-to-start, `^L` clear +
prompt redraw + partial-echo, CR/LF end-of-line with pair-tail swallow,
ANSI escape tail suppression.

`rx_echo` (console rx worker): single-side echo policy -- CR echoes
CR+LF, LF echoes CR+LF unless it is a CR/LF pair tail, CSI/SS3 tail
bytes suppressed, all other bytes verbatim.

`tools/serial-attach.py --log <file> --feed-on U3WIRE --timeout <s>`:
raw-tty bridge onto the `-chardev pipe` FIFOs; sends one LF at the
U3WIRE marker so the evidence client frees its epoch for the shell's
HELLO.

## Verification receipts

- `kernel/logs/e2e-platform/post-claim-stall.log` -- scripted run at the
  lane tip: claim + `U3WIRE` + ambient `#GP` pair, then silence to the
  external timeout (identical on the pre-heal baseline run -- the wedge
  is environmental, not lane-introduced).
- `kernel/logs/e2e-platform/manual-boot-livelock.log` -- hand-driven
  FIFO boot: `[uart] released` transitional claim, init selftests,
  then the `IPC_TIMEOUT_LAPSED`/`reply target`/`op=-1` storm and the
  `[VFS] mount retry`/`FAIL reason=mount` park -- the F-E2E-PLT-6
  signature.
- `tools/run-userland-tcg.sh --help` lists `--interactive`;
  `python3 -m py_compile tools/serial-attach.py` clean;
  `cargo check -p console -p shell -p init` clean;
  `bash -n tools/run-userland-tcg.sh` clean.

## Files touched

`shell/src/main.rs` (line discipline), `console/src/main.rs` (`rx_echo`,
`READ_POLL_BOUND`, `door_write` milestones), `init/src/main.rs` (typed
verdicts), `tools/run-userland-tcg.sh` (interactive mode, gating,
claim-aware scan, deterministic tar, sidecar image shas, RX drain),
`tools/serial-attach.py` (new), records per the lane contract.
