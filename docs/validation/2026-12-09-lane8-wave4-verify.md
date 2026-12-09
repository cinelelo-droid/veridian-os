# Lane 8 Wave-4 verification — integrated tip `dc9c8f4b7`

Fresh verification (this lane changed no L1/L2/L3 production code):
test-only additions plus this report, on branch `orch2/lane8-verify4`
from `dc9c8f4b737a82f497c2d4e01e35d29e116bad2f` in worktree
`/home/leonardo/wt/lane8w3`. Worktree was clean at start. No QEMU run
(QEMU absent); no BOOTED or INTERACTIVELY-VALIDATED claim anywhere in
this report. All gate commands ran from `/tmp` with
`CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`
(shared target) unless quoted otherwise.

Scope: the three Wave-4 changes named in the lane task —
Lane 3 spawn doors (`b9c049485`, merge `258b257ce`), Lane 1 editor
wiring (`6c824ecfb`, merge `751700a84`), Lane 2 `ControlInPath`
(`807d8bc9d`, merge `8ded5eacc`, plus integrator alignment
`bb6b1e65d`). New pins live in
`kernel/tests/r01a-host/src/lane8_wave4_pins.rs` (13 tests).

## Verdicts

| Item | Verdict |
|---|---|
| (1) Spawn-door admitted-path safety | **APPROVE** (two non-blocking observations) |
| (2) Editor fallback semantics | **APPROVE** (one P3 wiring nit, non-blocking) |
| (3) `ControlInPath` -48 exhaustiveness | **APPROVE** (no mis-handling site found) |

## (1) Spawn-door admitted-path safety — APPROVE

Wave-4 change under review: `kernel/src/sched/spawn.rs` gains
`elf_entry_and_exec_windows` + split `validate_entry_mapped` /
`validate_caps`; both production doors call them fail-closed.

### Loader (`kernel/src/loader/mod.rs`, `spawn_user_process`)

Panic-before-alloc ordering holds exactly as documented:

| Step | Site | Evidence |
|---|---|---|
| Pure ELF parse | `:73-75` | `elf_entry_and_exec_windows(elf_data).expect(...)` — malformed ELF panics |
| Entry validation | `:76-81` | `validate_entry_mapped` → `panic!` on rejection |
| First allocation | `:84-87` | PML4 frame via PMM — strictly after both checks |
| Entry equality pin | `:123` | `assert_eq!(entry_point, admission_entry)` after `load_elf` |
| Root-cap validation | `:208-210` | `validate_caps([SystemManager root])` → panic — before any thread |
| First thread creation | `:232` | `create_user_thread(...).expect(...)` — strictly after cap check |

The equality pin cannot false-fire on a well-formed image: the
admission parser reads `e_entry` at ELF offset 24 and `load_elf`
returns the same header field (`loader/elf.rs:305`, after its own
`< 2^63` user-space check; admission's `USER_CANONICAL_TOP` bound,
2^47−1, is strictly tighter, so every admitted entry also passes the
loader check). A parser disagreement would panic fail-closed.

Observation (non-blocking): the root-cap panic at `:208` sits after
the PML4/ELF/stack/initramfs/CSpace allocations, so that one panic
path leaks frames instead of rolling back. This matches the loader's
panic-only contract (no error return; every other failure there is
also `.expect`/panic), commits zero threads, and is unreachable from
ELF input — it requires broken root-cap construction (see below).
The entry-rejection panics, which ARE reachable from input, precede
all allocation.

### Consumer (`kernel/src/component/consumer.rs`, `spawn_component`)

Entry admission runs before any allocation (`:468-480`, parse +
`validate_entry_mapped` → `InternalInvariant`), so a rejected
component allocates nothing. Rollback enumeration for every failure
after the VSpace allocation (`:486`) — each path destroys what
exists, and thread creation is the last fallible step before the
`Ok(BootedComponent{...})` commit (`:595`), with no fallible
operation in between (name copy is bounded by the `:457` length
check):

| # | Failure path | Rollback |
|---|---|---|
| 1 | `create_minimal_root_cspace` Err (`:488-493`) | `destroy_vspace` only — CSpace never existed |
| 2 | `validate_caps` reject (`:500-506`) | `destroy_cspace` + `destroy_vspace` |
| 3 | Stack frame OOM (`:520-528`) | Partial frames freed under PMM lock, then both roots destroyed |
| 4 | Stack `map_page` Err (`:541-550`) | Unmapped frames freed explicitly; mapped frames + tables reclaimed by VSpace destroy (below) |
| 5 | `load_elf` None (`:557-564`) | Both roots destroyed; partial ELF mappings reclaimed by the same walk |
| 6 | Entry mismatch (`:566-570`) | Both roots destroyed |
| 7 | `create_user_thread` Err (`:585-589`) | Both roots destroyed; scheduler rolls back its own slot on every Err path (`scheduler.rs:1805` slot erase + admission end) |

`destroy_vspace` completeness is proven by read:
`destroy_vspace_inner` (`mm/vmm.rs:1122`) walks the user half
(PML4→PDPT→PD→PT) freeing every present leaf and table frame,
skipping only the kernel-owned telemetry frame. That backs the
consumer's "reclaimed by VSpace teardown" comments at paths 4–5.
New pins mechanically enforce the enumeration: exact destroy-site
counts (6× `destroy_cspace(root_cap.object_ref)`, 7×
`destroy_vspace(vspace)`) plus a per-site check that every
post-allocation `return Err` is preceded within its block by a
VSpace destroy. A future un-rolled-back failure path breaks both.

Observation (non-blocking, pre-existing): destroy results are
discarded (`let _ = ...`) on all rollback paths, including paths
that pre-date Wave-4. A destroy failure would leak silently; the
wave did not change this pattern.

### Root-cap ALL-rights assumption — holds

`create_root_cspace` (`cap/space.rs:555`) builds the returned root
cap once as `Capability::new(CapType::CNode, CapRights::ALL, id)`
before the Minimal/SystemManager split, so both doors validate the
same shape. `validate_caps` (`spawn.rs:201-214`) requires non-empty
set, ≤ `MAX_INIT_CAPS`, each cap non-Null with non-empty rights:
CNode≠Null and `ALL`=`0x1F`≠0 pass. Pinned behaviorally: CNode+ALL
admits; CNode+NONE and `Capability::null()` reject as `InvalidCap`.
If root construction ever downgraded rights, both doors fail closed
(loader panic / consumer rollback) rather than admit a rightless
initial set. Residual (documented by Lane 3, not re-litigated):
arg-block checks 3 remain `validate_request`-only — no door supplies
argv bytes.

## (2) Editor fallback semantics — APPROVE (P3 nit below)

Wave-4 change under review: `init/src/shell_lineedit.rs` gains
`route_byte` (the exact entry `shell_main` in `init/src/main.rs`
now calls per key byte), falling back to pre-editor legacy behavior
for bytes the model declines.

### Ground-declined-only fallback — proof holds

`route_byte` (`shell_lineedit.rs:271-292`) returns `Editor` when ANY
of: the feed produced a non-empty `KeyEvent`, an escape was pending
before the feed, an escape is pending after it, or the byte is in
the editor-handled ground set (`0x01 0x03 0x05 0x08 0x0C 0x7F \n \r
0x1B` or printable `0x20..=0x7E`). Fallback is reachable only when
all four fail, which at ground means exactly: feed returned none,
parser is at ground before and after, and the byte class is
unhandled — other C0 controls (`0x00,0x02,...,0x1F` minus handled)
and high bytes (`0x80..=0xFF`). Editor-recognized boundary no-ops
stay `Editor` via the handled set even when their `KeyEvent` is
none: Ctrl-A at column 0, Ctrl-E at end, backspace at cursor 0,
printable at `LINE_MAX`, lone ESC.

Escape traffic never falls back, including aborted CSI:
`pending_before` covers every byte fed while Esc/Csi/Ss3 is active.
The CSI-abort paths in `feed_csi` (`:450-463`) return the parser to
ground on control/high/DEL bytes, but the aborting byte itself was
fed with `pending_before = true`, so it routes `Editor` (swallowed
or reprocessed as a fresh keystroke — never fallback-appended).
One boundary precision, found by an initially-wrong lane8 trace and
now pinned: a SECOND high byte after the aborting one is ordinary
ground traffic (parser already at ground) and correctly takes the
ground fallback. The guarantee covers escape traffic, not
post-abort ground input.

New brute-force pins (all 256 byte values, no sampling): pending
matrix over Esc/Csi/Ss3 prefixes (768 editor instances, zero
fallbacks), ground-empty matrix (fallback iff declined class,
byte appended verbatim), ground-full matrix (declined →
`FallbackFull`, handled → `Editor`), fallback placement (appends at
end of line, cursor unchanged, recall detached via `detach()`),
and the aborted-CSI trace (ESC `[` 0x80 → all `Editor`, next
printable inserts normally — the editor is not trapped in CSI).

Guest wiring (`main.rs:5001-5048`) checked against the model:
`Editor(ev)` submitted → bytes to `execute_command`; clear screen
honoured before repaint; repaint gated on
`clear_screen || line_changed || aborted`; `FallbackAppended` →
repaint; `FallbackFull` → no-op. All consistent.

### P3 nit (non-blocking): clear-screen writes 6 of 7 bytes

`main.rs:5023-5027` writes `b"\x1b[2J\x1b[H"` with length **6**;
the sequence is 7 bytes, so the final `H` (cursor home) is dropped
and the terminal is left mid-CSI (`ESC[`). Impact today is nil:
`ESC[2J` (clear) is complete, and the immediately following repaint
begins with `\r`, a control byte that aborts the dangling CSI on
typical terminals before rewriting prompt + line and repositioning
the cursor. Latent only: if repaint order ever changes, the
dangling CSI could swallow a repaint byte as a final. Fix is one
character (`6` → `7`, or a `len()`-computed length). Recorded here
rather than fixed because this lane is read-mostly over L1
production code; the fallback semantics under verification are
unaffected.

## (3) `ControlInPath` -48 exhaustiveness — APPROVE

Wave-4 change under review: additive `VfsError::ControlInPath = -48`
(`error.rs:165`); resolve view maps `PathFault::Control` to it
(`path.rs:338` via `to_resolve_error`), legacy
`normalize_path_bytes` view unchanged (`to_legacy_error` still folds
every fault to `InvalidPath`, `path.rs:327-330`).

### Exhaustive-match sweep — clean

Tree-wide grep over `crates/`, `kernel/src/`, `init/src/`:

- **No `VfsError::Variant =>` match arm exists outside `error.rs`**
  (zero hits). Matches elsewhere are on `Result`/`Option` (variant-
  agnostic `?` propagation), `SeekWhence`/`FileType` (`types.rs`),
  or test-only enums (`walk.rs`). An exhaustive-without-wildcard
  match anywhere would also fail compilation — the workspace builds
  green at the tip, so none exists.
- Inside `error.rs`, both exhaustive matches gained the arm:
  `description()` (`:271`) and `from_result_code` (`:220`, `-48 =>
  Some(ControlInPath)`); `to_result_code` uses the discriminant
  directly (`:172`), so the encoding is automatic. `Display` routes
  through `description()`. `size_of::<VfsError>() == 1` pin still
  holds at the tip.
- **No equality dispatch**: zero `== VfsError::` / `matches!(..)`
  variant comparisons outside tests; no `-48` numeric literals or
  error tables anywhere outside `error.rs` (neighbours -44..-47
  likewise only referenced as variants). `virtio-blk-driver` only
  constructs `IoError` (`main.rs:463`), no matching.
- New pin enforces this mechanically: a whole-crate sweep asserting
  no VfsError *pattern* arm (variant path before `=>` with pattern
  characters between) in any `veridian-vfs-core` file except
  `error.rs`, which must carry both new arms.

### Conversions — all preserve -48

| Site | Handling |
|---|---|
| `client.rs:1095` `error_from_result_code` | `from_result_code(..).unwrap_or(InternalError)` — -48 now decodes, no longer folds |
| `ipc.rs:352` reply validation | `from_result_code(..).is_none()` → `InvalidResultCode` — -48 accepted as a known code |
| `block_transport.rs:789` `error(header)` | `from_result_code(header.result)` — -48 preserved |

Server side unchanged by design: every handler re-normalizes with
the legacy view (`normalize_path_bytes`, 7 call sites in
`server.rs`), so wire replies for control paths still carry
`InvalidPath` (-18); -48 is produced client-side by
`resolve_path_bytes` before any transport. Both codes decode on
every client path above, so either origin is handled. Pinned
behaviorally: resolve view gives `ControlInPath` for Tab/0x01/0x1F
(including control-before-NUL scan order), NUL keeps distinct
`NulInPath` -46 (NUL-before-control order), legacy view folds both
to `InvalidPath`, and -48 round-trips with its description string.

Integrator fix `bb6b1e65d` (lane8 wave-3 escape test aligned to the
resolve mapping) verified consistent with the two-view split.

## Gates executed

All from `/tmp`, shared target, `CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`. Filtered runs
per lane disk policy; full-matrix execution is Lane 9's gate.

| Gate | Result |
|---|---|
| `cargo test --manifest-path /home/leonardo/wt/lane8w3/kernel/tests/r01a-host/Cargo.toml lane8_wave4` | **13 passed, 0 failed** (1376 filtered out) |
| `cargo test --manifest-path /home/leonardo/wt/lane8w3/kernel/tests/r01a-host/Cargo.toml --lib -- spawn_validation_tests shell_lineedit_tests` | **57 passed, 0 failed** (neighbour suites unaffected) |
| `cargo test --manifest-path /home/leonardo/wt/lane8w3/crates/veridian-vfs-core/Cargo.toml --lib -- resolve error` | **70 passed, 0 failed** (1160 filtered out) |

Not run: full r01a suite (Lane 9 matrix; this diff is test-only
over byte-identical production sources, and the harness compiles
the production `spawn.rs`/`shell_lineedit.rs`/vfs-core sources it
pins) and kernel none-target build (no production change; the
loader/consumer doors cannot execute on the host and are verified
by source-order pins plus read audit, as in the Lane 3 door pins).
No QEMU in this environment.

## Files changed (test-only + this report)

- `kernel/tests/r01a-host/src/lane8_wave4_pins.rs` (new, 13 tests)
- `kernel/tests/r01a-host/src/lib.rs` (module registration)
- `docs/validation/2026-12-09-lane8-wave4-verify.md` (this report)

No L1/L2/L3 production code changed. Branch
`orch2/lane8-verify4`, not pushed.
