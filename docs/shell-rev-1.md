# SHELL-REV-1 — adversarial review of corr/shell-1 (a-shell-corr)

Lane: `shell-rev-1` · branch `rev/shell-1` · one commit `rev shell-1: ×1` ·
cut from `hoplite/parion-f1e092d0` merge `a9a750c0` (the a-shell-corr
merge — corrective commit `5a92843a`, second parent `86c87ba9`).
Subject under review: the a-shell-corr corrective for the shell
audit (`docs/audit-shell-1.md`, verdict `findings-filed` 0c/2M/6m/8n)
— claims F-SHELL-1-1..8 all FIXED (F-SHELL-1-1, F-SHELL-1-2,
F-SHELL-1-3, F-SHELL-1-4, F-SHELL-1-5, F-SHELL-1-6, F-SHELL-1-7,
F-SHELL-1-8): F-1 `con_read_line` typed-refuses
over-cap input (usize::MAX verdict + echo-erase + 4-caller guards);
F-7 rc scan line-cap + RC_MAX_LINES console refusals; F-2 run-held
provider sessions (d3_epoch_note/hold table + D3_OP_CLOSE suppression
+ `session busy`); F-3 provider-boundary sanitize; F-4 `cut -f`
checked fold; F-5 pm_budget bounded pushes; F-6 unified
delete-partial; F-8 non-UTF8 arg single refusal. Claims source:
`docs/a-shell-corr.md` + `docs/audit-shell-1.md`.

Verdict: **findings-filed — 0c/0M/0m/5n**. Every corrective claim
verified at mechanism level at merge HEAD — the usize::MAX verdict
reaches all four call sites, the echo-erase only ever erases echoed
bytes, the epoch/hold tables fail closed and release on every exit,
the sanitize fires before dispatch, the delete-partial census is
total, and the escape census finds zero new minted authority. Five
note-class residuals are recorded (stale comments, an unreachable
table-saturation edge, a `+0 more` cosmetic, the assist-path sentinel
posture, a doc-vs-merged stage_span drift).

REVIEW — never fix: zero `kernel/src` bytes changed by this lane
(recount 246 files / 147,824 LoC — the a-shell-corr merge itself
touched shell/, userland_rt/, kernel/tests only; `git diff
5a92843a^ 5a92843a -- kernel/src shared/src` is empty).

## Per-claim verification

### Item 1 — F-SHELL-1-1: usize::MAX verdict + echo-erase + 4-caller guards: **VERIFIED**

`shell/src/main.rs` `con_read_line` (:261-329) at merge HEAD:

| mechanism | code | verdict |
|---|---|---|
| over flag | `let mut over = false;` :267 | present |
| arm | `0x20..=0x7e` arm's `else`: `over = true; let _ = con_write(con, b"\x08 \x08");` :302-304 | the refused byte is echo-erased |
| disarm | `0x08 | 0x7f` arm: `if len > 0 { len -= 1; over = false;` :296 | erase gated on a stored byte |
| verdict | `b'\r' | b'\n' => { if over { refuse_line(con, "line too long"); return usize::MAX; } return len; }` :280 | typed refusal, never a minted prefix |
| silent drop | none — the `else` no longer discards | the pre-fix silent clip is gone |

The four call sites all gate on the verdict before consuming:

| site | guard | effect |
|---|---|---|
| REPL :11053-11059 | `if len == usize::MAX { continue }` | re-prompts; `u28_record` never sees the prefix |
| confirm :8185 | `n == 1 && ans[0] == b'y'` | usize::MAX → Deny (refusal-side, correct) |
| ed cmd :8836-8840 | `if len == usize::MAX { continue 'repl }` | the truncated prefix never parses as a command |
| ed input :8912-8916 | `if ilen == usize::MAX { continue }` | nothing staged |

Echo-erase correctness (adversarial point): the erase emit
`b"\x08 \x08"` fires ONLY in the printable arm's `else` — i.e. only
after a byte was refused. `console/src/main.rs` `uart_drain_rx`
(:147-159) echoes EVERY inbound byte unconditionally (`rx_push` +
`uart_write_byte`), so each refused printable byte arrived at the
terminal as a visible glyph before the shell saw it — the erase is
exactly balanced (1 emitted backspace-pair per 1 echoed refused
glyph). Erasing an unwritten byte is impossible: `over` can only be
armed once `len == buf.len()`, and the backspace arm erases only
under `len > 0`. The host reproducer pin drives the verbatim arm
logic: a 129-byte line ⇒ verdict usize::MAX, `len == 128`, erased ==
refused count; a backspace then disarms `over` and Enter returns the
in-cap length.

### Item 2 — F-SHELL-1-2: epoch/hold table — forgery, bounds, fail-closed, release-on-all-exits: **VERIFIED**

`userland_rt/src/lib.rs` :687-862:

- **Epoch forgery — no vector.** `d3_epoch_forget` is consulted on
  every teardown path: fs_open HELLO-fail (:912-913), fs_open ACK
  re-notes fresh (:916), vfs_bye unconditional (:876), toolcall
  vfs_bind fail (:423) / vfs_release (:443). A stale note cannot
  survive teardown: every ep exit forgets first, and every new
  session re-notes on ACK. A forged ep (untracked, never noted) under
  an armed hold fails CLOSED — `d3_ep_provider_held`'s tail returns
  `true` for untracked eps when any hold is armed (:842) — the close
  suppresses+marks rather than tearing down a stranger's session.
- **D3_HELD_MAX is counted, not clamped:** `d3_hold_provider`
  `saturating_add`s on a name match (nested same-provider runs stack
  — the inner run's own release suppresses+marks, the tid-shared
  session survives) and fills a free slot otherwise; `D3_HELD_MAX ==
  SOURCE_DEPTH_MAX == 2` — parity by construction (see R-SH-1-3 for
  the unreachable table-full edge).
- **Release on every exit:** `u26_run_file` (:9443-9658) arms the
  hold at :9514 AFTER the too-deep refuse (:9446-9458 — no hold, no
  epoch, nothing to release). Every post-hold exit funnels through
  :9643-9645: `SOURCE_DEPTH -= 1; d3_unhold_provider(svc);
  u17_release(ep, Some(fd))` — the unhold precedes the release so the
  run's own close consults only OTHER runs' holds (pin-ordered).
- **Both close sites gated:** `vfs_bye` :873-876 (`if
  d3_ep_provider_held(ep) { d3_held_close_mark(); } else {
  D3_OP_CLOSE }; d3_epoch_forget(ep)` unconditional) and toolcall
  `vfs_release` :437-442 — `d3::D3_OP_CLOSE` occurs exactly once in
  toolcall (:443, inside the else) and once in shell (vfs_bye).

### Item 3 — `session busy` drains the row; a held run cannot starve a sibling: **VERIFIED**

`u26_dispatch_row` :9397-9431: after `dispatch_line` runs the row, a
nonzero `d3_held_close_take()` parses the row's own verb
(`line[start..end]` → `u17_verb`) and emits `<verb>: session busy`
via `u26_refuse` (`con_write` + `refuse_line` → `fail()` marked —
correct: the row's own teardown was suppressed, a real verdict for
that row) falling back to the run's verb when illegible. The drain
is once per row and resets the counter — a held run suppresses only
teardown while fd-level work completes: `vfs_bye` still closes the
fd (:869-870 `D3_VFS_CLOSE` lands first; only the epoch close is
deferred). The sibling verb inside the run refuses typed — never
wedges, never starves: suppression requires an ARMED hold, and holds
release at the run's single funnel. The `quit` suppression on rc
startup (`startup` gate :9407) is the documented sole silence.

### Item 4 — F-SHELL-1-3: sanitize before dispatch + `bad name` + third path: **VERIFIED**

`u26_run_file`'s scan applies the byte filter on the
provider-returned bytes BEFORE `u26_dispatch_row`: any byte outside
`0x20..=0x7e` (not `\n`/`\r`) sets `badbyte` and drains to the
terminator (:9574-9584), then refuses `<verb>: bad byte` — at BOTH
the \n-closed row and the unterminated tail (:9606-9610, :9637 —
pin-counted ==2). Literal 0x01-0x04 never reach `dispatch_line`'s
split/glob mints. `u27_glob` :5297-5370 refuses `bad name` for a
matched provider name carrying non-printables (`Err(BadName)` —
sentinels can't round-trip through a printed name). Third
provider-read path: the assist `run`/`toolseq` emission
(`userland_rt/src/toolcall.rs` :2500-2592) does NOT take the rc byte
filter — but `run_line_gate` (`shared/src/assist_toolcall.rs`
:1637+) replays the SAME 0x01/0x02 sentinel convention as
`dispatch_line`, so a literal 0x01 mints an identical pipe split on
both sides and every minted stage's verb is censused against the
alphabet; the line is consent-gated (literal `y` on an escaped
byte-exact display). A different-but-honest posture — recorded as
R-SH-1-5, not a finding.

### Item 5 — F-SHELL-1-6: delete-partial census of EVERY fs_write_all site: **VERIFIED**

`fs_write_all(` call census at HEAD = 9 sites; every minted/truncated
destination deletes its partial on mid-write ERR:

| site | verb | partial posture |
|---|---|---|
| :1478 | cmd_write | `fs_delete(ep, path)` :1493 |
| :4348 | cmd_echo | `minted = !append` :4289, mint arm :4299, delete-if-minted :4362 |
| :4702/:4714 | cmd_sed | `fs_delete(wep, path)` :4707/:4716 ×2 |
| :8649/:8660 | ed_write | `fs_delete(wep, path)` :8654/:8662 ×2 |
| :10047 | u28_history_to_file | `minted` flag :9978/:9988, delete :10052 |
| :1812 | fs_copy | delete :1817 (3-arm contract unchanged — pre-existing) |
| :1990 | cmd_mv | rides fs_copy's dst delete + `fs_delete(source)` :1994 |
| :1549 | cmd_append | **the documented sole exception** (:1559-1562 — a mid-append partial is genuinely appended data; NO delete arm, pin-asserted absent) |

No silent-partial survivor.

### Item 6 — F-SHELL-1-4/F-SHELL-1-5/F-SHELL-1-8 (F-4/F-5/F-8) verbatim spot checks: **VERIFIED**

- F-4 `u17_cut_fields` :7643-7664: `v.checked_mul(10).and_then(|v|
  v.checked_add((b - b'0') as u64))` — the unchecked fold is absent;
  >20-digit probe refuses usage-typed. Host reproducer:
  `…615`→`Some(u64::MAX)`, `…616`→`None`.
- F-5 `pm_budget` :727-843: `pull_bounded` sink `if i < buf.len()
  { buf[i] = w; }` :754; `staged = got.min(42)`, `got_total = got`
  :767; all composition through `push_str_lim`/`push_dec_lim` (25
  call sites); `got_total > staged` ⇒ `dropped = (got_total -
  staged) / 6` ⇒ `  +N more` :833-840.
- F-8 `dispatch` :9178-9228: name non-UTF8 → refuse :9216; arg
  non-UTF8 → `refuse_line(con, "non-utf8 input dropped")` :9223-9228
  BEFORE the cmd journal :9229 — one typed refusal, identical string,
  both arms.

### Item 7 — escape census (new minted authority / unbounded stores / wire changes): **VERIFIED — zero**

- `git diff 5a92843a^ 5a92843a -- kernel/src shared/src` is empty —
  zero wire-shape change, zero kernel/src bytes.
- `static mut` census in `shell/src/main.rs`: 30 → 30 across the
  corrective (no new mutable global). `userland_rt/src/lib.rs` gains
  exactly 3 bounded tables — `D3_EP_SVC` [;12], `D3_HELD` [;2],
  `D3_HELD_CLOSE_REFUSED` u32 — the whole new state, all
  fixed-capacity.
- No new `D3_OP_*` constant, no new syscall door, no new mint: the
  corrective reuses the existing `D3_OP_CLOSE` word and adds only
  bookkeeping.
- No unbounded store anywhere in the fix: line cap 128, RC_MAX_LINES
  64, holds 2, ep notes 12, svc names 16, pm_budget `buf[42]` +
  bounded pushes.

## Notes

1. **R-SH-1-1** — `shell/src/main.rs` :9359-9361 and :9372 comments
   still say "`rc: line cap` journal refusal"; :9527 says the cap
   refusal goes through "`u26_refuse`" — the code deliberately uses
   `con_write` + `con_line` (non-marking; `u26_refuse` marks `fail()`
   and a row-count cap is run-level bookkeeping, not a dispatched
   row's verdict — the ST6-0 `$?` posture the corrective documented).
   Comment-vs-code drift only; merged truth is right.
2. **R-SH-1-2** — `docs/a-shell-corr.md` records the shell.elf
   `stage_span` as `1340..1409` at its leg, while merged truth at HEAD
   carries `limit: 1410` (`init/src/loader.rs` :2484-2487) — the +1
   is the u29 leg's own, which the doc itself acknowledges
   ("then 1410 at u29's leg"). Doc-vs-merged delta; harmless.
3. **R-SH-1-3** — D3 table saturation edges are unreachable today:
   `d3_epoch_note` on a full 12-slot table records nothing — but an
   un-noted ep stays untracked, and untracked-under-armed-hold fails
   CLOSED in `d3_ep_provider_held`, so even the saturation edge
   suppresses rather than tears down. `d3_hold_provider` on a full
   2-slot table is a silent no-op — the run would scan unheld — but
   holds nest to `SOURCE_DEPTH_MAX == 2 == D3_HELD_MAX` by
   construction, so the table cannot fill legitimately.
4. **R-SH-1-4** — `pm_budget`'s `+N more` tail computes `dropped =
   (got_total - staged) / 6`; a 1..5-byte residue prints `+0 more`
   (the marker fires correctly on `got_total > staged`; the count is
   cosmetic, bounded, no store).
5. **R-SH-1-5** — the assist run-line path (provider-returned
   emission behind `run`/`toolseq`, consent-gated) does not take the
   rc byte filter; it instead replays the same sentinel grammar in
   `run_line_gate`, so a literal 0x01 mints the same stage split on
   gate and dispatch, each minted verb bounded by the alphabet, the
   display escaped byte-exact. Different but honest posture — no
   skipped-sanitize class.

## Re-aim inventory

Equal-or-greater re-aims (`Re-aim (shell-rev-1)` markers) at the
sites my artifacts flip — the same wave shape fp-rev-1 recorded:

- 16 SUCCESSORS/LAST_OK unions +1 member each (`"pub mod
  r_shell_rev1;"` appended, `const ...: [&str; N]` bumped): r_g17
  36→37, r_iommu_r1_corr 55→56, r_lo_rev1 48→49, r_pci_rev1 46→47,
  r_pci_rev1_corr 43→44, r_plat_rev1 42→43, r_plat_wire2 34→35,
  r_plat_wire2_rev 33→34, r_plat_wire_r1_corr 38→39,
  r_plat_wire_rev1 39→40, r_u22 37→38, r_u23 32→33, r_urt_r1_corr
  49→50, r_urt_rev1 51→52, r_llm_audit1 LAST_OK 32→33, r_fp_rev1's
  census table + size asserts re-derived.
- 16 FAMILIES row-prefix unions +1 (`"| shell-rev-1",` member +
  size bump): r_iommu_corr 29→30, r_iommu_rev1 31→32, r_llm_audit1
  31→32, r_lo_corr 32→33, r_lo_rev1 33→34, r_pci_corr 31→32,
  r_pci_rev1 34→35, r_plat_corr 31→32, r_plat_rev1 34→35,
  r_plat_wire1 31→32, r_plat_wire2 34→35, r_plat_wire2_rev 34→35,
  r_plat_wire_r1_corr 34→35, r_plat_wire_rev1 34→35, r_urt_r1_corr
  32→33, r_urt_rev1 32→33.
- 76 files' last-row disjunctions admit `| shell-rev-1 |` (77
  `starts_with` sites + 1 `contains` site in r_s_audit2).
- 27 last-mod disjunctions admit `pub mod r_shell_rev1;` (all three
  shapes: `== "..."`, `== Some("...")`, `*last_mod ==`).
- r_fp_rev1's own-mod `assert_eq!` converted to a disjunction (equal
  strength: last ∈ {r_fp_rev1, r_shell_rev1}).
- The nine-file SUCCESSORS-size census re-derived +1 each:
  r_plat_wire2_rev's cases table (56/49/47/44/43/40/50/52/39) and all
  mirror literals — `[55usize, ...]` in 12 files → `[56usize, 49, 47,
  44, 43, 40, 50, 52, 39]`, `["55", ...]` in r_llm_r1_rev,
  r_llm_r2_corr, r_u29 → the new strings.
- r_fp_rev1's own re-aim census table (14 entries) re-derived +1 each
  with the llm LAST_OK assert 32→33.

## Pins

`kernel/tests/r01a-host/src/r_shell_rev1.rs` + `pub mod
r_shell_rev1;` at lib.rs END — 10 tests:

- `f1_verdict_guards_and_echo_erase` — verbatim arm needles at merge
  HEAD + all four caller guards + the erase emit + `len > 0` gate.
- `f1_over_cap_host_reproducer` — the verbatim arm driven host-side:
  129-byte line ⇒ usize::MAX + len==cap + erased==refused; backspace
  disarm ⇒ in-cap return.
- `f2_epoch_hold_census` — ep-note/forget site census (shell +3 /
  toolcall +3), the D3 consts/statics/sigs, the fail-closed tail, the
  `D3_OP_CLOSE` census (toolcall ==1), both gated close sites,
  unhold-before-release ordering.
- `f3_sanitize_before_dispatch` — badbyte arm, `bad byte` ×2,
  BadName/`bad name`, sentinel mints unchanged, and the assist gate's
  identical 0x01 convention (third-path posture pinned).
- `f4_checked_fold` — checked-fold needle + host Option-fold
  reproducer over the overflow edge.
- `f5_bounded_composition` — `pull_bounded` sink, `staged`/`got_total`
  split, `+trunc` + `+N more` arms, worst-case fit asserts.
- `f6_delete_partial_census` — `fs_write_all(` site census ==9 calls,
  per-verb delete needles, `cmd_append` absence, `cmd_mv`
  copy+delete-source.
- `f8_non_utf8_once` — twin refuse needles, order-before-journal.
- `own_artifacts` — report cells, ledger row is last, sidecar fields,
  `pub mod r_shell_rev1;` last-and-unique.
- `re_aims_and_kernel_src_zero_drift` — the wave census (SUCCESSORS
  unions, FAMILIES, last-mod/last-row disjunctions, mirror tables,
  marker census ≥80 files) + kernel/src recount (246 files /
  147,824 LoC unchanged).

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib` GREEN;
`tools/check-abi-freeze.sh` PASS (no docs/ring0 touch — no §13 row);
`cargo check -p veridian-kernel` clean. Verbatim tails in the sidecar
`kernel/logs/solo-integration/shell-rev-1.cmd.txt`. TCG legs not run
(host-side review surfaces — audit-evid-1 / fp-rev-1 precedent).
