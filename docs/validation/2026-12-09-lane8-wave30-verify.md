# Lane 8 wave-30 verification — OFT admission versus allocate, shown token versus split_args, range-cap preflight versus Phase 3, boot-params offset recount, detach clear census

Base: 912014c44 (solo-integration tip, wave-30 integrated).
Branch: orch2/lane8-verify30. Scope: tests/docs only (one pin
module, this doc, and its lib.rs registration lines); no production
code changed. No defect demonstrated in items 1 to 5; the notes
in items 1 and 2 are graded observations, not fixes. Host-only:
QEMU is absent, nothing here was booted. Evidence grade: TESTED only.

## Verdict

PASS on all five items. The OFT pre-check refuses exactly the
cases allocate refuses post-driver, with one documented exception
class (zero counter, free slot: InternalError pre-driver versus
InvalidInput post-driver). The shown token equals the split_args
second token on every edge line tested, including a 1365-line
exhaustive sweep. The range-cap preflight count equals the Phase-3
collection count on named rows, cap boundary rows, and 3000
generated scenarios. The boot-params offset table recomputes
exactly from source constants and the synthetic page rows match
byte for byte. The detach census recounts 3 func clears and 7
ping-None assignments in production code, with exported and
export_id standing untouched by the detach arm.

| Item | Verdict |
|---|---|
| (1) OFT check_admission vs allocate | PASS, zero-counter divergence is the only exception (4 of 35 grid cells) |
| (2) Shown token vs split_args | PASS, second-token equality on 18 edge rows plus 1365 sweep lines |
| (3) Range-cap preflight vs Phase 3 | PASS, counts equal on named, cap-boundary, and 3000 generated scenarios |
| (4) Boot-params offset recount | PASS, 6 offsets recomputed; synthetic page rows match incl. NUL |
| (5) Detach clear census | PASS, 3 func clears, 7 ping-None sites, exported/export_id stand |

## (1) OFT check_admission versus allocate — PASS with documented zero divergence

Fresh mirrors in lane8_wave30_oft_admission_vs_allocate_pin over
35 cells (capacities 0, 1, 3 crossed with occupancy 0..capacity
crossed with counters 0, 1, 2, MAX-1, MAX). check_admission order
is slot, zero, checked. allocate order is slot, handle mint from
the raw counter, checked. Agreements: full table refuses
TooManyOpenFilesGlobal in both bodies at every counter including
0 and MAX (15 cells, slot first in both); exhausted counter with
a free slot refuses InternalError in both (4 cells); healthy
cells admit in both (12 cells). The sole divergence class is
zero counter with a free slot (4 cells): the pre-check refuses
InternalError before any driver mutation, while allocate mints
an INVALID handle, installs the entry, and returns Ok, and the
handler then converts INVALID to InvalidInput after closing the
driver handle. That is exactly the precedence change the lane-2
doc comment states, and the mirror confirms it is the only
divergence: pre-check refusals match post-driver handler
refusals cell for cell everywhere else, typed errors included.

Source census in server.rs: check_admission holds one
TooManyOpenFilesGlobal and two InternalError sites (zero plus
checked); allocate holds one TooMany and one Internal (checked
only) and carries no zero refusal at all. Both handlers
(handle_open, handle_create) run check_admission before the
driver call, then allocate, then the INVALID-to-InvalidInput
conversion, each exactly once; the pre-check call census is 2.

Graded notes (INFO, outside the admission contract). First, the
open handler comment says the INVALID conversion is unreachable
because allocation rejects a zero counter; allocate itself does
not reject zero (that is prepare_allocation, the adjacent body,
whose order is zero, slot, checked). On the two handler paths
the pre-check now refuses zero first, so the conversion is
unreachable there for the pre-check reason, not the stated one.
Second, prepare_allocation refuses a full-plus-zero table with
InternalError where check_admission and allocate refuse
TooManyOpenFilesGlobal; census-pinned here, no caller in the
open/create scope uses that body. No reachable defect was
demonstrated: driver mutation is refused before it happens on
both handler paths.

## (2) Shown token versus split_args — PASS

Mirrors in lane8_wave30_shown_token_vs_split_args_pin: the guest
shown extraction (init/src/main.rs, ls and cat arms) and
split_args (init/src/shell_filecmds.rs) share the same first two
tokens of a space-split with empty tokens filtered; split_args
adds a third-token Usage refusal. Second-token equality holds
on all 18 hand rows: leading spaces, multiple spaces, no
argument (shown empty, split None), trailing spaces (including
a trailing-spaces-only remainder, which filters to no third
token), tabs (not separators: a tab-joined line is one token,
shown empty; a tab inside the second token is preserved
byte-exact), and third-token lines (shown still the second
token while the parser refuses Usage). Each row is grounded
against the real parse_ls and parse_cat: every Ok argument
equals the shown token, and every Err is the predicted Usage
or MissingPath kind. An exhaustive sweep over {l, s, space, tab}
lines up to length 5 (1365 lines) shows shown equals the split
second token on every line, with third-token lines reached.

Source census: the shown extraction block appears exactly twice
in init/src/main.rs; the shared split line appears once in each
tokenizer body. Graded note (INFO): the guest dispatch gates
(exact verb or verb-plus-space prefix) mean leading-space and
tab-joined lines never reach the extraction in the guest, so
equality there is a pure-tokenizer fact; and on the Usage and
MissingPath error legs write_error ignores the shown path
entirely, so the token is display-visible only on generic error
legs such as InvalidPath. No mismatch was demonstrated.

## (3) Range-cap preflight versus Phase 3 — PASS

Mirrors in lane8_wave30_range_cap_preflight_vs_phase3_pin.
Preflight mirror: distinct Untyped candidates by first
occurrence, registry extent present, no outside-tree alias row
of the same type and id. Phase-3 mirror: candidates in order,
skipped when post-clear referenced (only outside-tree rows
survive Phase-2 clearing, since object_referenced then scans
slots Phase 2 already emptied in-tree), pushing when the extent
is still present and clearing the extent on push so a duplicate
pushes zero times. Named rows pin duplicates (push once),
frame-before-untyped same id (counted), missing extent (zero),
same-type outside alias (zero), different-type outside alias
(counted), in-tree alias (counted, cleared by Phase 2), and
irrelevant outside rows. Cap rows: 64 distinct releasable
ranges pass both mirrors at the cap; 65 refuse in preflight and
the 65th Phase-3 push is the overflow point. The generated grid
(3000 fixed-seed scenarios over candidate lists up to 8, alias
rows up to 4, extent subsets) shows preflight count equal to
Phase-3 pushes on every scenario, with category counters
confirming the grid reaches duplicates, missing extents,
outside aliases, in-tree aliases, and frame/untyped mixes
materially (each category well over 50 hits).

Source census in kernel/src/cap/space.rs: the cap constant 64
appears three times (definition, preflight comparison, Phase-3
Vec type); the overflow refusal string appears twice (preflight
return plus Phase-3 push defense). Preflight order is dedup,
extent, outside reference, count, cap check, all before Phase
2. Phase-3 order is referenced check, extent copy, push,
registry clear. object_referenced has two call sites in destroy
(Phase-3 untyped loop and the later loop) and
referenced_outside_tree has one call site (the preflight) plus
its definition.

## (4) Boot-params offset recount — PASS

Independent table in lane8_wave30_boot_params_offset_recount_pin,
parsed out of the linux_boot.rs source text and compared to both
the hardcoded protocol offsets and the compiled constants:
setup_sects 0x01f1, boot_flag 0x01fe, header magic 0x0202,
version 0x0206, cmd_line_ptr 0x0228, cmdline_size 0x0238 — all
six agree on all three routes. One synthetic page built with
literal offsets only (copy window 0x01f1..0x0290, boot_flag,
magic, type, loadflags, code32 and heap stamps) and populated
through the real populate_linux_boot_params_fields matches on
every checked byte row: boot_flag bytes 55 aa at 0x01fe reading
0xaa55 as u16, verbatim gap bytes before and after the flag,
magic H d r S byte by byte at 0x0202, verbatim version bytes,
cmd_line_ptr row at 0x0228, and cmdline_size row at 0x0238 for
two synthetic command lines (lengths 2 and 20). The size row
counts the terminating NUL in both cases: it equals the full
slice length and never the text length without the NUL.

Source census: boot_flag stamp lines and the HdrS copy appear
once each in the vmx writer, in boot_flag, magic, populate
order; the cmdline_size and cmd_line_ptr writes appear once
each in the populate helper. Coordinates with the wave-30 lane-4
field-map pins, which cover the full window; this recount is
the independent spot check of the three named fields only.

## (5) Detach clear census — PASS

Recount in lane8_wave30_detach_clear_census_pin over the
production region of shared/src/vb_decide.rs (before the first
cfg(test) marker). Func clearing: session.func_correlation.clear()
appears exactly 3 times (Bye arm, Detach/DetachAck arm, ByeAck
confirm arm); the self form never appears, and session methods
reset by EMPTY assignment instead (3 sites: HELLO accept, HELLO
refuse, close). Ping clearing: session.ping_outstanding = None
appears 4 times (Bye, Detach pair, matched Pong, ByeAck) and
self.ping_outstanding = None 3 times (HELLO accept, HELLO
refuse, close), 7 assignment sites in all, plus 1 init site in
VbSession::new. The detach arm itself, in order: attached
false, attach_acknowledged false, func clear, ping clear, one
each.

Standing fields: the production region holds one exported
set-true site (the export mint), one export_id mint site, no
exported = false and no export_id = 0 assignment anywhere, and
exported: false plus export_id: 0 exactly once each (the EMPTY
constant, applied at 5 sub-state reset sites: 3 self, 2
session). Inside the detach arm window, sub_state.exported,
sub_state.export_id and sub_state.tagged writes all count
zero, confirming both standing fields and tagged survive a
detach untouched while the FUNC table and ping slot are
forgotten. This matches the wave-30 lane-5 forget-semantics
matrix pinned beside it in the same file.

## Evidence

Host gate (cargo from /tmp, shared target dir, filtered runs):

    CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target \
    RUST_MIN_STACK=67108864 cargo test \
      --manifest-path kernel/tests/r01a-host/Cargo.toml lane8_wave30

Result: 5 passed, 0 failed (2059 filtered out). The wider
lane8_ filter: 274 passed, 0 failed. QEMU absent: TESTED only,
no boot claim.

Files: kernel/tests/r01a-host/src/lane8_wave30_pins.rs (new),
kernel/tests/r01a-host/src/lib.rs (registration lines only),
docs/validation/2026-12-09-lane8-wave30-verify.md (this doc).
