# Lane 8 wave-24 verification — repaint sanitize binding, FACS print shape, Frame-mint and push_recv census recounts

Base: `e64619a43` (solo-integration tip, wave-24 integrated).
Wave range under test: `c80d67fe9..e64619a43`. Branch:
`orch2/lane8-verify24`. Scope: tests/docs only (one pin module +
this doc + its `lib.rs` registration); no production code changed,
no production defect demonstrated in any item, so no failing-pin
fix was needed. Host-only: QEMU is absent, nothing here was booted.
Evidence grade: **TESTED only**.

## Verdict

**Item 1 REQUEST-CHANGES (test binding only; production PASS);
items 2–4 PASS.** The repaint sanitize is column-exact and
failure-equivalent to the old bulk write, but Lane 1's host pin
binds the guest mirror by token presence only — branch-swapped or
off-by-one guest drift passes it silently (counterexamples below);
the new structure pin closes the gap without touching Lane 1's
file. The FACS print shape holds under an independent python probe
(all five falsification shapes behave as claimed) and the pattern
census is unchanged at 22. Both census recounts reproduce
independently: Frame-mint 1/0/2 in the named files (one LOW
wording note: a boot self-test dummy is a second global textual
site, non-escaping), and push_recv stays at exactly 3 arch sites
with site B's Err-arm drops confirmed in place.

| Item | Verdict |
|---|---|
| (1) Repaint sanitize (Lane 1) | Production PASS; **REQUEST-CHANGES** on mirror pin strength |
| (2) FACS print (Lane 4) | PASS (dual-route: Rust source pin + python probe) |
| (3) Frame-mint census (Lane 3) | PASS 1/0/2; LOW wording note (self-test dummy) |
| (4) push_recv census (Lane 7) | PASS — 3 arch sites, site B drops verified |

## (1) Repaint sanitize — production PASS, mirror binding REQUEST-CHANGES

Fix site re-read (`init/src/main.rs:4772-4801`, commit
`acb3a0698`): `shell_repaint_line` now walks the stored line per
byte, emitting the byte itself when `0x20 <= c <= 0x7E` (:4783-4784)
and `'?'` otherwise (:4786), then the unchanged tail-erase
(`while tail < prev_len`, :4791) and cursor reposition (second
prompt + `while col < editor.cursor()`, :4795-4800). The stored
line is never written back; `LineEditor::line()` is
`&line[..len]` with `cursor` a byte offset (`shell_lineedit.rs:174-191`).

Column math: every stored byte emits exactly one terminal column
(printable or `'?'`), so byte index equals column offset even when
the cursor sits past a sanitized byte — tail count
(`prev_len - len`) and final column (`11 + cursor`) stay exact.
Pinned behaviorally through the real editor: fallback-stored TAB
and `0x80` before the cursor, emitted length equals stored length,
column walk lands on prompt+cursor at both `prev_len == len` and
`prev_len == len + 3`, stored bytes unchanged after display
(`lane8_wave24_repaint_sanitize_column_math_pin`).

Partial-failure divergence hunt: none exists to diverge. The old
bulk path, `shell_write_str` (:4748-4756), was always a per-char
loop delegating to `shell_write_char` (:4738-4744: blocking
push-with-yield retry, then discarded-result signal); the new loop
calls the same helper once per byte. Repaint contains no
`shell_shmem_push`, `return`, or `break` — a full queue
yields-and-retries identically, a signal failure is ignored
identically (`lane8_wave24_repaint_write_path_failure_equivalence_pin`).

**Mirror-binding attack (the REQUEST-CHANGES).** Lane 1's source
pin (`wave24_repaint_source_sanitizes_stored_line`,
`shell_lineedit_tests.rs`) asserts only that the repaint body
*contains* `b'?'`, `0x20`, `0x7E`, and lacks the bulk-write string.
It therefore passes silently under at least two guest drifts that
break the host mirror `repaint_emitted_line`: (a) swapped branches
(printables emitted as `'?'`, controls emitted raw — all three
tokens still present, no bulk write), and (b) `c > 0x20` in place
of `c >= 0x20` (space renders `'?'`, token `0x20` still present).
The pin binds that *a* sanitize exists, not *which* bytes it
passes. Fix (tests only, landed here):
`lane8_wave24_repaint_branch_structure_binding_pin` requires the
exact gate text, the exact `if`-pass / `else`-`'?'` order with
each emit site occurring once, and the len/cursor loop forms —
all three drift shapes above now fail. Lane 1's behavioral mirror
pins themselves are correct against the current guest text; only
the binding strength is graded down. No production change.

## (2) FACS print — PASS

Print site re-read (`kernel/src/arch/x86_64/vmx.rs:1728`, commit
`89c242005`): format ends `acpi_dsdt={:#x} acpi_facs={:#x}"` with
`layout.acpi_dsdt_gpa` then final `layout.acpi_facs_gpa` arg
(:1741-1742); struct field at :1502, populated at :1694. Markers
pattern (`tools/serial_log_markers.py:197-205`) requires the full
chain in order with `acpi_facs=0x…[ \t]*$` anchored end-of-line.
The integrator flip (`fc9c6db2a`) updated the wave15/16/17/20/21
literal pins to the facs-ending shape; spot-checked consistent.

Independent python probe (pattern imported from
`serial_log_markers.py`, shapes built by hand — not via Lane 4's
test fixtures), run this session, temp file removed after:

```
PASS: dsdt-ending (wave21 stale): match=False want=False
PASS: facs-without-dsdt: match=False want=False
PASS: reordered facs-before-dsdt: match=False want=False
PASS: facs-then-junk: match=False want=False
PASS: full facs line: match=True want=True
PASS: full + trailing space: match=True want=True
PASS: full + trailing tab+spaces: match=True want=True
MARKER_PATTERNS=3 BOOT_STEP_PATTERNS=22
ALL PASS
```

Census recount: `MARKER_PATTERNS` = 3, `BOOT_STEP_PATTERNS` = 22 —
wave-24 tightened one pattern's tail and added none. Lane 4's own
suite still passes (`tools/test_serial_log_markers.py`: 33 tests,
OK). Rust side pinned by
`lane8_wave24_facs_print_source_shape_pin` (literal end, arg order,
`vmx.rs:1728` cite still exact) and
`lane8_wave24_markers_pattern_census_pin` (3/22 re.compiles).

## (3) Frame-mint census recount — PASS (1/0/2), LOW wording note

Independent grep recount at `e64619a43` (commit `937faaff9`
claims): `Capability::new(CapType::Frame` — `cap/space.rs` **1**
(:772, retype arm, sharing `frame_id` with the IoMem mint :781),
`syscall/mod.rs` **0**, `loader/mod.rs` **0**, `component/
consumer.rs` **0** (also `init/src/loader.rs` 0);
`alloc_frame(FrameObject {` — `cap/space.rs` **2** (:766 Frame,
:775 IoMem; single `fn alloc_frame` definition :238), 0 elsewhere.
Claim confirmed exactly as pinned.

LOW wording note (not a defect): Lane 3's prose says "exactly one
Frame capability construction exists in production code". Kernel-
wide textual grep finds one more site, `kernel/src/cap/mod.rs:60`
in `test_cnode()`, reached at boot via `cap::self_test()`
(`kernel/src/main.rs:113`). It builds a dummy cap (literal ref
`0x1000`) into a stack-local `CNode::new(4, 0, 0)` that is dropped
at function end; `cap/mod.rs` contains no `insert_cap_slot` and no
`alloc_frame`, so it can never enter a live cspace or name a
provisioned page. The pinned claim (scoped to the four named
files) is true; the global prose should read "one production mint
plus one non-escaping self-test dummy". Pinned as observed by
`lane8_wave24_frame_mint_census_recount_pin`.

## (4) push_recv census recount — PASS

Independent recount in `kernel/src/arch/x86_64/syscall.rs`
(commit `668ae9971` claims census 3): `ep.push_recv(` occurs
exactly **3** times in `try_fastpath_lookup` — site A
`push_recv(receiver_idx)` SYS_CALL Err arm (:458), sites B/C
`push_recv(current_idx)` (:656, :703). Site B spot-check (the
REPLY_RECV Err arm, :653-657): `drop(client_lock);`
`drop(current_thread_lock);` immediately precede the push, in
that order, with no `current_entry`/`client_entry` borrow touched
after the drops; guards held across are only CAP_SPACE +
CORE_QUEUES (Lane 7's table stands). Endpoint side unchanged: one
`pub fn push_recv` definition and one internal `receive()`
requeue (`kernel/src/ipc/endpoint.rs:138`, `:482`). Pinned by
`lane8_wave24_push_recv_census_and_site_b_pin`.

## Gates

- `lane8_wave24` filter: **7 passed** (1939 lib tests total in
  crate; 1932 filtered out) — after `rustfmt` on the new file,
  re-run green.
- `lane8_` filter: **237 passed**, 0 failed.
- `python3 tools/test_serial_log_markers.py`: 33 tests, OK; plus
  the independent shape probe above (all PASS, census 3/22).
- No production code changed; no QEMU run (absent on host);
  evidence ceiling TESTED.

Files: `kernel/tests/r01a-host/src/lane8_wave24_pins.rs` (new),
`kernel/tests/r01a-host/src/lib.rs` (registration only), this doc.
