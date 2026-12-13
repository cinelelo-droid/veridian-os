# Lane 1 wave47 (Shell & Interactive UX): freeze summary

Base: `b7e0cbf0c` (wave46 tip, solo-integration). Branch:
`orch47/lane1`, 8 commits, HEAD `6069ae401`. Status: **TESTED
only** — host-filtered r01a runs per commit, nothing BOOTED or
INTERACTIVELY VALIDATED; guest behaviour is code-proven. Full r01a
suite not run by this lane (integrator gate). Total diff vs base:
6 files, +657/−50. No authority increase: no new mint/grant/
retype/configure anywhere in the lane diff (independently
confirmed by Lane 8 verification).

## Commits (production vs test)

All 8 commits mix production and tests; none is test-only.
Production scope is `init/src/` only (`main.rs`,
`shell_filecmds.rs`, `shell_lineedit.rs`, `shell_verify.rs`);
tests land in `kernel/tests/r01a-host/src/shell_lineedit_tests.rs`
(+7 tests) and `shell_filecmds_vfs_tests.rs`, plus in-module tests
in `shell_filecmds.rs` (+4).

1. `80df2c377` — bound cat Read loop with `CAT_MAX_READS = 2048`.
   Closes the wave43 residual: a dishonest always-full VFS server
   can no longer loop the shell forever. Host `run_cat` returns
   `FileCmdError::Io` on budget exhaustion and still closes the
   backend; guest loop breaks into the existing Close/drain.
   2048 reads is far above any honest file the current VFS can
   hold (mock cap 4096 B), so no honest cat truncates.
2. `ef7e326a2` — bound ls entry loop with `LS_MAX_ENTRIES = 2048`,
   same pattern. Guest `ls` issues a single ReadDir (no loop) and
   was correctly left untouched; the constant guards the host
   orchestration and any future guest streaming binding.
3. `c05fc4c0c` — strip leading spaces at submit. `"  help"` /
   `"  ls"` previously fell to Unknown in the guest exact-byte
   dispatch; a spaces-only line echoed as Unknown and polluted
   history. Now stripped before submit/history; interior and
   trailing spacing preserved verbatim (echo payload intact).
4. `a1871d8c3` — strip trailing spaces at submit, mirror fix:
   `"help "`/`"mem "`/`"ps "`/`"cap "` fell to Unknown. Stripping
   happens at submit, not in `execute_command`, so census anchors
   on the `raw_eq` arms are untouched. Trailing spaces on an
   `echo ` line are payload and stay verbatim.
5. `79f2ecab2` — help accuracy: the 7 listed verbs (help, echo,
   mem, ps, cap, ls, cat) are exactly the dispatchable verbs, no
   hidden verbs; `echo <msg>` corrected to `echo [msg]` (bare
   echo dispatches), same length, census anchor intact. Pin
   enumerates help lines verbatim vs dispatch outcomes.
6. `dd6eff60d` — ps/cap honesty. `ps` printed invented TID/PRIO
   rows as live data; no live source exists (no thread-enumeration
   ABI among the 53 `SYS_*`, shell cspace holds no other threads'
   TCB caps, spawned-task knowledge lives in init-tx with no
   channel to the shell). `ps` now labels a static expected
   layout and documents the ABI gap. `cap` corrected: slot 11 is
   the console signal notification (not "Endpoint"), VFS grant
   slots 12/13 added; labelled init-known layout, not a live
   probe. `mem` is genuinely live (telemetry page counters) and
   was left unchanged. Write-call counts per arm preserved.
7. `e23a9c28b` — mem telemetry robustness: `TELEMETRY_USER_VA`
   single definition (was a duplicated literal in 3 readers) plus
   compile-time layout asserts (size 64, align 8, field offsets
   0/8/16/24/32) so layout drift breaks the guest build. Torn
   reads are not a hazard (aligned u64 loads); cross-counter skew
   documented. `shell_print_u64` 20-byte buffer is exactly tight
   for `u64::MAX`, now pinned. Guest `cargo check -p init
   --target x86_64-unknown-none` rc=0 at this commit.
8. `6069ae401` — control-byte paths refuse distinctly.
   `check_path` only refused NUL, but the VFS server refuses every
   ASCII control byte `< 0x20`; a tab/ESC/C0 in an ls/cat path
   parsed, was server-refused, and collapsed into the misleading
   conditional "VFS unavailable" notice. `check_path` now mirrors
   the server rule and renders a distinct sanitized
   `ls: /a?b: Invalid path` line. DEL/high bytes stay parseable,
   matching the server. `main.rs` untouched.

Known bound semantics (Lane 8 note): an honest file/dir with
exactly 2048 reads/entries followed by EOF also errors `Io`
(the terminating call falls outside the budget) — irrelevant
against real caps (4096 B / 6 entries), recorded here.

## Pin flips owed by the integrator

This lane did not edit pin files outside its scope. Two flips:

1. **Cat break census 4→5** (from `80df2c377`):
   `lane8_wave44_sec_strand_paths_cat_breaks_pin` counts breaks in
   the guest cat arm; the new bound-exit break makes it 5. This
   was the sole failure in the filtered shell/cat runs.
2. **Wave30 shown-token pin** (from `6069ae401`):
   `lane8_wave30_pins::lane8_wave30_shown_token_vs_split_args_pin`
   assumes ls/cat refusals are only Usage/MissingPath; tab-bearing
   lines (`ls \t/x`, `cat /a\tb`) now refuse `InvalidPath`.

r01a total rises by the lane's new tests (+7 lineedit, +4
filecmds in-module, plus per-commit additions); measure at
integration, do not assume.

## Remaining gaps (not closed this wave)

- **Guest typed-error distinction.** Server-typed errors in the
  guest (NotFound/Denied/IsDirectory via result_code) still
  collapse into the conditional notice, by pinned wave43–45
  design. Distinguishing them means touching the guest arms plus
  lane8 census flips — integrator/wave48 work.
- **Write-door spec unimplemented.** The wave45 write-door spec
  (a)–(f) in `lane8_wave45_shell_pins.rs` still has no write
  verb; it requires send/recv door changes (c)+(d) landing
  together — larger and cross-cutting, deliberately not taken
  as a light task.
- **ps live data needs an ABI.** Either a capability-gated thread
  query (tid, name, priority, state) or a telemetry-page thread
  table (the `mem` telemetry channel proves the mechanism) would
  let `ps` become live. Documented at the ps arm for Lane 3.
  Same for `cap`: no cap-inspection ABI exists, so the layout
  listing is init-known only.
- **Runtime unobserved.** Every change above is host-tested and
  code-proven only; first TCG boot (Lane 6) is the evidence that
  would move shell behaviour to BOOTED / INTERACTIVELY VALIDATED.
