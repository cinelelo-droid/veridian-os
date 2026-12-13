# Lane 1 wave48 prep 2 — typed guest error distinction plan

Design only. No code changed. Base: `orch47/lane1` at `76c1d53a0`
(write-door plan). Companion to
`2026-12-13-lane1-wave48-write-door-plan.md` §6.5, which deferred
this gap for ls/cat/write together. Status: **planned, not
implemented, not BOOTED.**

## 1. What exists today (evidence)

- The reply door already surfaces the typed code:
  `ShellVfsRecvOutcome::Decoded { result_code: VfsResultCode, .. }`
  (`init/src/main.rs:5324`), populated from `dec.result` in
  `shell_vfs_try_recv`. No door change is needed to *obtain* the
  code; it is discarded by the arms.
- Both guest arms test only `result_code.raw() == 0` (ls
  `main.rs:5970`, cat Open `:6028`, cat Read `read_code.raw() == 0`
  `:6045`). Every other outcome — server typed refusal
  (NotFound/IsDirectory/Denied/…), send `Unavailable`, recv
  `Unavailable`, `DecodeFailed`, `EncodeFailed` — collapses into
  the identical `write_conditional` notice
  (`<cmd>: VFS unavailable in this build (guest end-to-end is
  conditional).`). A user who cats a missing file on a working
  VFS would be told the VFS is unavailable. That is the gap.
- Two success shapes also collapse, worse: **empty directory**
  (ls Decoded ok, `entry_name_len == 0` → `printed` stays false →
  conditional notice) and **empty file** (cat Read `data_len == 0`
  breaks with `printed` false → conditional notice). Typed
  distinction must fix success-empty at the same time, or the
  new error lines sit beside a still-lying success path.
- Host side already has the typed vocabulary:
  `FileCmdError { Usage, MissingPath, InvalidPath, NotFound,
  NotDirectory, IsDirectory, Denied, Io }` and
  `write_error(emit, cmd, path, err)` rendering
  `<cmd>: <path>: <reason>\r\n` display-sanitized
  (`init/src/shell_filecmds.rs`). Parse errors already render
  typed lines in guest. Only server refusals do not.
- Host test binding maps `VfsError -> FileCmdError` in
  `map_err` (`shell_filecmds_vfs_tests.rs:131`): NotFound /
  NotDirectory / IsDirectory / PermissionDenied→Denied /
  InvalidPath|InvalidInput|InvalidBuffer→InvalidPath / rest→Io.
  That mapping is test-only today; guest has no equivalent.
- Wire codes are stable and total: `VfsError` discriminants
  `-1..-25, -30..-48, -99` with `from_result_code` returning
  `None` for 0, positives, and unknown negatives
  (`crates/veridian-vfs-core/src/error.rs`). `shell_filecmds.rs`
  deliberately has **no VFS crate dependency** (pure core, host
  `#[path]` import), so the guest mapping must key on raw `i32`
  or live in `main.rs` where `veridian_vfs_proto` is available.

## 2. Core distinction: transport failure vs server refusal

The conditional notice is honest for exactly one class and must
be kept for it:

| Outcome class | Meaning | Render |
|---|---|---|
| Send `Unavailable`/`EncodeFailed`, recv `Unavailable`/`DecodeFailed` | No server answer was obtained (grant absent, slot empty, framing broken) | `write_conditional` — unchanged, byte-identical |
| Decoded, `result_code == 0` | Server answered success | Content, or nothing for empty dir/file (§5) |
| Decoded, `result_code < 0` known | Server answered typed refusal | `write_error(cmd, shown, mapped)` |
| Decoded, code positive or unknown negative | Server answered nonsense | `write_error(cmd, shown, Io)` — distinct from conditional; a replying-but-broken server is not "unavailable" |

This preserves the wave43–45 pinned fallback semantics where
they are true (no grant → conditional) and stops claiming
unavailability when the server demonstrably replied.

## 3. Mapping: result_code → FileCmdError → message

Extend `FileCmdError` only where a shell user can act on the
distinction; group the rest. Proposed new variants:
`AlreadyExists`, `NoSpace`, `FileTooLarge`, `ReadOnly`.
Everything else folds into existing variants. Mapping function
(pure, in `shell_filecmds.rs`, raw-code keyed to keep the
no-dependency property):

```rust
pub fn file_cmd_error_from_result_code(raw: i32) -> FileCmdError
```

| raw | VfsError | FileCmdError | Reason text (`write_error`) |
|---|---|---|---|
| -1 | NotFound | NotFound | `No such file or directory` (exists) |
| -2 | PermissionDenied | Denied | `Permission denied` (exists) |
| -3 | AlreadyExists | AlreadyExists (new) | `File exists` |
| -4 | NotDirectory | NotDirectory | `Not a directory` (exists) |
| -5 | IsDirectory | IsDirectory | `Is a directory` (exists) |
| -6 | InvalidInput | InvalidPath | `Invalid path` (host map_err precedent) |
| -9 | FileTooLarge | FileTooLarge (new) | `File too large` |
| -10 | NoSpace | NoSpace (new) | `No space left on device` |
| -11 | ReadOnly | ReadOnly (new) | `Read-only file system` |
| -18 | InvalidPath | InvalidPath | exists |
| -44..-48 | EmptyPath/PathTooLong/NulInPath/PathEscapesRoot/ControlInPath | InvalidPath | exists (parse-side check_path already catches control/NUL pre-send; server-side arrival means path changed meaning — same user message) |
| -7 IoError, -8 Unsupported, -12..-17, -19..-25, -30..-43, -99, unknown, positive | — | Io | `I/O error` (exists) |

Notes:

- `Busy` (-42), `Revoked` (-43), `ProcessNotBound` (-39),
  `BadHandle` (-17), `TooManyOpenFiles*` (-16/-38) fold to Io
  in v1: real, but no shell-level remedy distinguishes them;
  revisit if boot evidence shows them in practice (decision D1).
- Reason strings follow the existing `write_error` shape
  (`: <Reason>\r\n`, capitalized, no period) — do not import
  `VfsError::description()` lowercase text; two message styles
  in one shell is worse than duplication. Pin every string.
- `write_error` match must become exhaustive over the enlarged
  enum (today `_ => Io` catch-all hides new variants — that
  catch-all is exactly how a variant gets added without a
  message; remove it for the reason match).

## 4. Per-arm staging

### ls (one exchange: ReadDir)

- Decoded err → `write_error(b"ls", shown, mapped)`.
- Decoded ok + entry → entry line (today).
- Decoded ok + no entry → empty directory: print nothing
  (decision D2: silent vs `(empty)` line; recommend silent,
  Unix ls precedent, and it keeps serial markers unambiguous).
- Transport failure → conditional (today).
- `printed` bool becomes a three-state outcome
  (`Reported` / `TypedError` / `Conditional`) or a second
  `reported` flag set on any Decoded answer; the
  `if !printed` gate is re-anchored accordingly (census §6).

### cat (Open → Read* → Close)

- Open Decoded err → typed line, no Read/Close attempted
  (today: no handle, nothing to close — unchanged flow).
- Open ok → Read loop as today. Read Decoded err:
  - before any byte printed → typed line (e.g. IsDirectory
    surfacing at Read rather than Open, Denied mid-file);
  - **after bytes printed** → content cannot be retracted;
    emit error line after content. Decision D3: bare
    `cat: <path>: <reason>` immediately (may glue to a final
    unterminated content line) vs leading `\r\n` separator.
    Recommend separator only in this branch, pinned; a glued
    error line is unparseable and un-anchorable for serial
    fixtures.
- Read ok `data_len == 0` first time → empty file, silent
  success (no conditional). Short read → EOF success (today).
- Bound exhaustion (`CAT_MAX_READS`) → `Io` typed line, not
  conditional: server answered 2048 times, it is not
  unavailable. Same for ls bound when guest streaming lands.
- Close reply: still drained and ignored for rendering
  (close errors after successful read are not user-actionable);
  but Close Decoded err must not resurrect the conditional
  notice after content/error already reported — `reported`
  flag governs, Close never renders.

### write (planned arm, write-door plan §6)

Inherits the same staging, no special case: Open err typed
(NotFound parent, IsDirectory, Denied, ReadOnly), Write err
typed (NoSpace, FileTooLarge, Denied), short write
(`bytes_written != text.len()`, spec f) → `Io` line, success
silent, transport failure conditional. If typed errors land
before the write arm, the arm is born correct; if after, §6.5
of the write plan (collapse into conditional) is superseded
by this plan and must be updated in that commit.

## 5. Success-empty and the `reported` flag

Introduce one `reported: bool` per arm, set when any Decoded
answer (ok or err) has been rendered, replacing `printed` as
the conditional gate. `printed` (content emitted) remains
only where D3 needs it (cat mid-stream error separator).
Invariant to pin: **conditional notice iff no Decoded answer
was obtained** — one sentence, testable per arm.

## 6. Census pins affected (flip in same change, integrator-owned)

- Conditional-notice call census: ls 1 / cat 1 in
  `lane8_wave25_pins.rs:252`, `wave35:141-154`, `wave36:125`,
  `wave42_cat:95`, `wave43_sec:213`, `wave44_cat:77`,
  `wave44_census:140-143` (incl. literal
  `if !printed {\n write_conditional(cat)` anchor — breaks by
  design when the gate becomes `reported`),
  `wave44_sec:171,190`, `wave45_shell:207,210`,
  `vfs_boot_wiring_tests.rs:374`, `shell_filecmds_vfs_tests.rs:952,1294,1393`,
  `shell_lineedit_tests.rs:1614`. Call sites may stay 1-per-arm
  if the conditional branch keeps its shape — ordering pins
  (recv/print/Close-drain before notice) must be re-derived,
  not just renumbered.
- Notice literal census (`emit(b": VFS unavailable…")` count 1):
  `wave43_sec:207`, `wave44_sec:197`, `wave45_shell:255` —
  unchanged if `write_conditional` itself is untouched
  (recommended: do not touch it; it remains the transport-
  failure render).
- `result_code.raw() == 0` gate pins: any census quoting the
  ls/cat success gates (wave38/42/43/44/45 windows) — gates
  become three-way matches; re-anchor.
- `FileCmdError` variant census / `write_error` window pins:
  wave25/26/45 presence lists, `shell_lineedit_tests.rs:1581`
  fn-presence list gains `file_cmd_error_from_result_code`.
- Host render tests: `shell_filecmds_vfs_tests.rs` error-shape
  assertions gain new variants; its `map_err` should be
  replaced by the production mapping (single source, drift
  guard) — that edit changes test-file census.
- `tools/test_serial_log_markers.py`: conditional call counts
  and ordering (`:1808-1873`), fallback log lines
  (`:75,189,198` — init boot fallback text mentions ls/cat
  reporting unavailable; still true pre-grant, keep), new
  typed lines must be line-anchored literals (Lane 9 anchored
  discipline), serial census total flips.
- Help text: `(VFS conditional)` suffixes in `HELP_LS`/
  `HELP_CAT` become stale once typed errors + empty success
  render honestly — decision D4: drop suffix when grant/boot
  E2E is real, not in this change; help-verbs pin flips then.
- Owed wave47 flips first (cat breaks 4→5, wave30
  shown-token), per write-door plan §7, to keep deltas
  attributable. If write arm lands first, its conditional
  census (ls/cat/write triples) flips again here — order
  typed-errors **before** write arm if scheduling allows.

## 7. Test strategy

1. **Host unit** (`shell_filecmds` tests): mapping table
   exhaustive over `-1..-48, -99`, 0/positive/unknown → Io;
   every new reason string byte-exact via `write_error`;
   sanitization of cmd/path unchanged.
2. **Host VFS binding**: replace `map_err` with production
   mapping; existing NotFound/NotDirectory/IsDirectory renders
   unchanged byte-for-byte (regression anchor).
3. **Arm-shape pins** (r01a source census): conditional iff
   no Decoded; typed branch renders `write_error` with mapped
   code; Close never renders; bound exhaustion renders Io;
   empty-success renders nothing.
4. **Serial fixtures**: typed lines anchored; forged-marker
   refusal; conditional lines still anchored for transport
   failure.
5. **Gates**: r01a filtered shell, full r01a, check-all,
   init bare-metal check. Interactive/boot validation only
   with real boot — until then TESTED only; do not claim a
   user has seen these lines.

## 8. Staged order

1. Owed wave47 pin flips (attributable deltas).
2. Host layer: enum variants + mapping fn + exhaustive
   `write_error` + unit tests + `map_err` unification.
   No guest behaviour change. Safe alone.
3. ls arm: three-state outcome, typed + empty-success.
   Smallest arm, proves the `reported` invariant.
4. cat arm: Open/Read staging, D3 separator, bound → Io.
5. Write arm born typed, or retrofit if it landed first;
   update write-door plan §6.5 accordingly.
6. Pin flips (§6) in the same commits as the code they pin;
   serial fixtures last; dashboard entry, honest status.

Each stage: filtered tests green, no authority change (render
only; no new caps, no new sends), commit on lane branch,
integrator merges.

## 9. Decisions summary

D1 fold Busy/Revoked/ProcessNotBound/BadHandle/TooManyOpen*
into Io for v1 · D2 empty ls/cat silent success · D3 cat
mid-stream error separator `\r\n` before error line · D4 help
`(VFS conditional)` suffix removal deferred to real E2E ·
D5 unknown/positive code renders Io, never conditional.
All recommendations; none implemented or approved by this
document.
