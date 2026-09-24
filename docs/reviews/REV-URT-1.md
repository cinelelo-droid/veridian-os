# REV-URT-1 — adversarial + fidelity review of a-urt-corr

Lane `review/urt-1` (cut from `hoplite/parion-f1e092d0` tip `f7beefc6` —
the merged tree carrying `a-urt-corr` at `9aa4d89b` plus the U19 merge
`832e7751`/`87a2ce86`, which landed between the corrective's cut
`82db44f6` and its merge). Reviewed corrective:
`docs/corr/URT-1-CORRECTIVE.md` (discharges
`docs/audits/AUDIT-REPORT-URT-1.md`, verdict `findings-filed`
0c/0M/1m/3n + 9 notes). Review lane: findings are reported, never
fixed — the only edits are this lane's own pins
(`kernel/tests/r01a-host/src/r_urt_rev1.rs`), this report, one
`## U-ledger` row, and the sidecar
(`kernel/logs/solo-integration/urt-rev-1.cmd.txt`).

Verdict: **REVISE** — 0c/0M/2m/1n (0 critical / 0 major / 2 minor / 1 nit)

Every corrective claim verifies mechanically against the merged source:
all four findings FIXED at the claimed shape or stronger, all nine notes
dispositioned, the 12-site `u14_parent_check` census exact, the
`[[tool:*]]` lane charset-locked below the gated grammar, and U19's
export/set/env composition clean (own name grammar; `$`-expansion lands
pre-dispatch so a minted `/` still hits the gate). The merged recount
re-derived byte-exact (248 / 146,488 / 570 / 135). The REVISE rests on
merged-truth fidelity gaps, all outside the corrective's own scope at
cut: the relocation's stated premise (demand 63 over the 60-slot U8
window) is lane-cut truth — U19's `opt-level="z"` shrinks merged
shell.elf demand to 54, so the vacated window still fits and the move is
dead ceremony wrt its stated reason (F-URT-REV-1-1 — kept because the
new band is genuinely vacant and the move revives the Phase-5 vm-pager
leg dead since U8); `u5_spawn`'s `SHELL_STAGE_LIMIT = 3760` literal and
"3700 stage base" prose were missed by the `3700` census
(F-URT-REV-1-2); and the fold doc's "every consumer carries `n < want`"
contract is falsified tree-wide by `assistant::stream_fetch`'s re-arm on
the unknowable cursor (F-URT-REV-1-3 — the r_urt_corr census pin scopes
to shell/ only, so the overclaim can never trip it).

## Findings

| ID | sev | site | what the review verified | disposition |
|----|-----|------|--------------------------|-------------|
| F-URT-REV-1-1 | minor | `init/src/loader.rs:2432-2460` (shell `stage_span: SlotSpan { base: 1065, limit: 1128 }` + the "demand 63 … zero headroom" comment at :2417-2431), `kernel/tests/r01a-host/src/r29_5.rs:399-410`, `r36_2.rs:447-460`, `r28_1.rs:376`, `docs/corr/URT-1-CORRECTIVE.md:69-87` | **The relocation's stated premise is lane-cut truth, not merged truth.** At the lane's cut `82db44f6` the claim was honest: shell.elf measured 63 slots (58 PT_LOAD + 4 stack + 1 DDENV) over the declared `3700..3760` (60), and `3760..3888` is fenced by the U11 pool. But U19 (`u/19-shell-vars`, merged `832e7751`/`87a2ce86` — between the lane's cut and its merge) gave `userland_rt` package-scoped `opt-level="z"` (workspace `Cargo.toml:70-71`), and the merged-tree shell.elf build measures **54** staging slots (49 PT_LOAD pages + 4 stack + 1 DDENV — counted off `cargo build --release -p shell --target x86_64-unknown-none` at this tip): the vacated `3700..3760` window still fits with 6 slots to spare, and even the old `944..999` band (55) would have fit. So in merged truth the move is dead ceremony wrt the stated reason — the demand never outgrew the U8 window post-U19. **Kept, not reverted**: `[1065,1128)` is genuinely vacant (surveyed — door territory `1059..1064` below; tmpfs pair `1130..1199` above; agent-mem untypeds `1040..1058`; console rodata `1030..1039`; agent bands' budgets fence on `spec.stage_span.base` dynamically and vfs's `600` already binds band 0 tighter than 1065, so no budget regression), it buys 9 slots of demand headroom, and it carries an unclaimed upside: the vm-pager's transient init-image window `VM_PAGER_INIT_IMAGE_FRAME_BASE = 3700` (`init/src/main.rs:41`) mints 69 pages `3700..3768` inside `validate_vm_pager_exception_ipc`, which runs in `sender_loop` AFTER the `DRIVER_DOMAINS` spawn — under the U8..U11 geometry those slots collided with the live shell stage frames (`SYS_RETYPE` refuses an occupied destination) and the leg died every boot: `kernel/logs/solo-integration/track-u11-userland.log:1021` shows `VM Pager: failed to retype init image frame` with no later Phase markers (the persona parked in `loop { yield_now() }` — TCG legs passed anyway because they grep shell-domain markers, not the init-tx persona). With `3700..3759` vacated and the pool's band-0 slots `3760..3768` unminted until RUN, the leg revives — a real merged-truth improvement the corrective never claimed. | architect — the mechanism is sound and the placement is a strict improvement; what wants correcting is the record: the "demand 63 / zero headroom" cells in the loader comment + the three re-aimed pins' comment cells assert cut-truth against merged-truth code. A corrective should restate the cells to merged demand 54 (or name the premise as cut-truth verbatim) — the span itself needs no move. |
| F-URT-REV-1-2 | nit | `kernel/tests/r01a-host/src/u5_spawn.rs:155` (`const SHELL_STAGE_LIMIT: u64 = 3760; // loader.rs shell.elf stage_span.limit`), :21 ("the agent frame bands' contiguous claim bound at the 3700 stage base"), :14-17 ("abutting the shell's relocated staging window") | **The `3700` census missed a pin file.** The corrective re-aimed `r29_5`, `r36_2`, and `r28_1` at the same strength (verified), but `u5_spawn` still carries `SHELL_STAGE_LIMIT = 3760` documented as "loader.rs shell.elf stage_span.limit" — the real limit is `1128`. The assert `SPAWN_POOL_BASE >= SHELL_STAGE_LIMIT` stays green tautologically (3760 ≥ 3760) while the documented relation ("begins exactly where the shell's relocated staging window ends") is dead — the shell window now ends at 1128 and the pool abuts nothing it names. Same documented-stale-literal class prior reviews filed; the pin can never trip until a corrective re-aims it. | corrective owner — re-aim the literal to `1128` (or better, pin it to the real constant's documentation) and restate the "abutting the shell's … window" prose; the assert's intent survives under any relation. |
| F-URT-REV-1-3 | minor | `userland_rt/src/lib.rs:591-603` (the fold doc's "(every consumer carries `n < want`; the convention is typed-enforced, not advisory)"), `assistant/src/main.rs:3046-3053` (`stream_fetch`, `#[cfg(feature = "weights-stream")]`), `user/bulkread/src/main.rs:426` | **The caller-recheck contract is universal in the doc, partial in the tree.** The doc that A-URT-1-1's FIXED-DOC disposition hangs on claims every `vfs_read_bulk` consumer carries the `n < want` recheck. The shell census holds (0 of 7 delinquent, verified), but `assistant::stream_fetch` accepts `Ok(got)` short reads and re-arms `vfs_read_bulk` on the same fd — under a `Lapsed` fold the cursor is unknowable, so the next pull reads from wherever the transport drifted and a wrapped blob can assemble without any single pull failing (the `Ok(0) => Err` arm only catches a zero-yield, never a drifted short read). The contract the doc calls load-bearing is exactly the one this consumer lacks — and it's feature-gated, so the delinquency is invisible to the default build. `user/bulkread`'s smoke binary takes the short `Ok` with no recheck too, but it only reports `served=n` — benign. | corrective owner — either narrow the doc's "every consumer" to the gated set (honest scope), or bound `stream_fetch`'s re-arm (`got < want` on a lapsed fold is the unknowable-cursor class the doc names; the SEEK-pinned-cursor doc at :3030-3034 argues `off` re-anchors, but a lapsed pull mid-window leaves the *served* extent unknowable regardless). The `bulkread` leg is a note at most. |

## Adversarial axes

| axis | verdict |
|------|---------|
| Each claim's mechanism on merged source | **All six verified.** head/wc carry `if n < n_want { … D3_VFS_ERR_IO; refused = true; break; }` (`shell/src/main.rs:2388-2400`, `:2547+`) with the `refused` flag gating the success tail and `Ok(0) => break` deleted — semantic classification, not text presence (a sentinel-fold short-`Ok` surfaces `err io`, never a whole-file answer; `VFS_READ_WINDOW`/`HEAD_MAX_BYTES` keep `n_want ≥ 1` in-loop so the `n == 0` fold is caught). `u14_parent_check` (:2093-2100: `/`-carrier → synthesized `err not-found`) gates all ten mutating verbs at exactly 12 call sites — write :1260, append :1326, rm :1392, cp :1671-1672 (both args), mv :1768-1769 (both), mkdir :2128, touch :2192, rmdir :2260, echo :3868, sed :4187 — every one post-`fs_open`/`u14_write_gate`, pre-mutation, with the `vfs epoch released` cleanup. `exec_write`'s WRITE reply routes `err_code_or_io` (`userland_rt/src/toolcall.rs:1281`); no unguarded `d3_vfs_err_code` under `fs_is_err` remains in the file. `assist_turn` captures `min(8, bound - pulled)` at :321-329 (`bound = out.staged` armed / `u64::MAX` lapsed — lapsed pulls still take the whole word, documented). 9 notes dispositioned verbatim (A-1 FIXED-DOC names `Lapsed` + the contract :591-603; A-3 `fs_is_err(ty)` in both twins :1507/:3334; A-9 all-helper decodes in `mem_collect`; A-2/A-4/A-5/A-7 inert shapes stand; A-6 frozen under the shared/ gate; A-8 documented-absent — see axes below for the U19 drift the pin already names). Relocation: `[1065,1128)` vacant and correctly re-declared — premise stale, see F-URT-REV-1-1. |
| Span-relocation scrutiny | **Vacant, consistent, ceremony — with an unclaimed upside.** Vacancy surveyed exhaustively (findings table). The `3700` census: `init/src/main.rs:41` real (revived window), `spawn_pool.rs:13/:31/:61/:92/:101-102` updated prose, `loader.rs:836` still-true transient-window doc, `loader.rs:2421` the move record, `r29_5`/`r36_2`/`r28_1` re-aimed at equal strength, `r_urt_corr` asserts the old span absent — **missed: `u5_spawn.rs`** (F-URT-REV-1-2). Frozen docs (`TRACK-U` U8/U19 rows, REVIEW-INTERNAL, logs) correctly untouched. Dead-ceremony verdict in F-URT-REV-1-1 — including the Phase-5/6 revival evidence. |
| Cross-lane composition (U19) | **Clean.** `export`/`set`/`env`/`unset` route through `u19_assign`/`u19_name_shape`/`u19_unset` (:4621-4675) — never `u14_parent_check`; `NAME=VAL` isn't wrongly gated. `u19_expand` runs per-segment inside `dispatch_line` (:4418) BEFORE `dispatch`'s token split (:4442 → :5901): a `/` minted by `$X` lands in the parent gate verbatim; `$$`/`${}`/`$?`/`$NAME` grammar untouched. A-8's "no expansion machinery" is dead under U19 — the lane's own pin `notes_a6_a8_frozen_and_absent` honestly flips the assert (`sh.contains("export")` + "the absence claim is dead" comment); the disposition text stays frozen as filed — cut-truth convention covers it. |
| Semantic-evasion census | **Closed except the doc overclaim.** Dispatch table (:5945-6007) carries no alias verb to an ungated mutation path (`true`/`:`/`help`/`?`/`ps`/`domains`/`quit`/`exit` aliases are read-only/parked). The `[[tool:write]]` lane is charset-locked — `mem_name_ok` (`shared/src/assist_toolcall.rs:638-647`) admits only `assist_mem_` + `[a-z0-9_]`; no `/` reachable. Bulk-read census beyond the shell's 8: `assistant::stream_fetch` (re-arms on unknowable cursor — F-URT-REV-1-3), `user/bulkread` (benign smoke), `init`/providers don't consume `vfs_read_bulk`. `head`/`wc` readers of fs names take `u14_write_gate`/`resolve_ns` paths — the gate's `/`-refusal is for mutations; readers legitimately reach `blk:`/nested served paths. |
| Fidelity | **Pins match merged code.** `r_urt_corr` needles re-derived live (12-site census, `fs_is_err(ty)` both twins, `err_code_or_io` ×4 in `mem_collect`, `sink(&b[..take])`, fold-doc arm shape, report/ledger/sidecar fields, recount walk = files+loc only). `r_urt_audit1` re-aims verified line-by-line — every flipped assert lands on post-fix truth at equal-or-greater strength (LoC cells TOOLCALL 2151 / URT_LIB 682; the merge itself re-aimed `SHELL` to merged truth 6131 — "U19 vars machinery (6,032) + a-urt-corr fixes (+99)" — the architect's merge-time fix-up, verified in-tree). No vacuous or over-sliced cells found: `fn_body` slices bound at column-0 fn boundaries on every pin I exercised; the only census-scope gap is deliberate (shell-only, F-URT-REV-1-3). Recount cells mechanically re-derived: **248 files / 146,488 LoC / 570 unsafe (`unsafe {`+`unsafe fn`+`unsafe impl`) / 135 `asm!`** — the corrective's doc cell (145,933) is cut-truth; its own pin already asserts the merged cell. |

## Per-finding verdicts on the corrective's dispositions

| finding | corrective claim | review verdict |
|---------|------------------|----------------|
| F-URT-1-1 (m) — head/wc missing `n < want` | FIXED | **VERIFIED** — the `n < n_want` → io-class + `refused` flag arm is verbatim the sibling convention; `Ok(0) => break` gone at both sites; 0-of-7 delinquent census re-derived (tail probe = A-4's documented-inert 1-B leg). |
| F-URT-1-2 (n) — `/`-name grammar divergence | FIXED | **VERIFIED** — one grammar, all ten verbs, 12 call sites, cp/mv dual-arg, post-open/pre-mutation order + epoch cleanup byte-identical to the gated five. |
| F-URT-1-3 (n) — unguarded `d3_vfs_err_code` in `exec_write` | FIXED | **VERIFIED** — `err_code_or_io(r)` under `fs_is_err(r)`; zero unguarded decodes left in `toolcall.rs`. |
| F-URT-1-4 (n) — whole-word capture past TOKEN len | FIXED | **VERIFIED** — `take = (bound - out.pulled).min(8)` bounds `sink` + capture loop; pulled stays word-granular; lapsed pulls whole-word per doc. |
| A-URT-1-1 — Lapsed fold undocumented | FIXED-DOC | **VERIFIED** with residual — the doc names the arm + contract, but "every consumer" overclaims the tree (F-URT-REV-1-3). |
| A-URT-1-2 — `call_deadline_us` zeroing | DOCUMENTED-INERT | **VERIFIED** — `out.badge=0`/`out.sender_tid=0` stand; structurally-bound rationale consistent. |
| A-URT-1-3 — STAT twins' unchecked `ty` | FIXED | **VERIFIED** — `else if fs_is_err(ty) { Err(ty) }` in both `fs_stat_typed`/`fs_stat_pair`. |
| A-URT-1-4 — tail 1-B `Ok(_)` probe | DOCUMENTED-INERT | **VERIFIED** — `Ok(0)` fold → `probe[0]==0` → `skip_first=true` is the safe arm; marker-bounded. |
| A-URT-1-5 — `flen - pos` underflow | DOCUMENTED-LATENT | **VERIFIED** — no second writer on the flat fabric; wrapped windows land typed-refusal arms; `saturating_sub` legs in `cmd_tail`. |
| A-URT-1-6 — `16 KiB` stale comment | DEFERRED | **VERIFIED** — `shared/` byte-identical under the freeze gate; pin asserts the stale comment visible. |
| A-URT-1-7 — can't-know `usize::MAX` legs | DOCUMENTED-INERT | **VERIFIED** — `ls_rows`/`mem_drain`/`exec_cat`/`read_window` keep MAX arms, deadline-armed per NEXT. |
| A-URT-1-8 — no expansion machinery | DOCUMENTED-ABSENT | **VERIFIED at cut, dead at merge** — U19 landed `export`/`set`/`env`/`unset` + `u19_expand`; the lane's pin already asserts the tombstone (`export` present). Cut-truth convention; the pin comments name it. |
| A-URT-1-9 — `mem_collect` unguarded decodes | FIXED | **VERIFIED** — `err_code_or_io` at all four marker sites (`fd`/`r2`/`r3`/`tail`); no `d3_vfs_err_code(` or raw `u64::MAX` print in the fn. |

## Gate sufficiency

The pins the corrective landed + re-aimed are sufficient for its claims;
this lane adds the review's own: the claim mechanisms re-derived at
merged truth (refused-flag semantics, census counts, the `bound - pulled`
trim), the relocation's vacancy cells + `agent_frame_budget`'s dynamic
fence, the U19 non-regression (u19 verbs never take `u14_parent_check`;
expansion-before-dispatch ordering), the tool-lane charset lock, and the
two REVISE residuals pinned **present** so a corrective sees them break
(F-URT-REV-1-2's stale literal, F-URT-REV-1-3's overclaim text + the
delinquent `filled += got` shape). Census-scope honesty: `r_urt_corr`'s
consumer census is shell-only by design — the tree-wide delinquency it
can't see is exactly F-URT-REV-1-3's finding.

## Whitelist fallout (expected, verbatim)

The `| urt-rev-1 |` row lands at `## U-ledger` END under the canonical
`| u` family — pins carrying the expanded whitelist pass
(`r_urt_audit1`, `r_iommu_r1_corr`, `r_lo_audit1`, and the `| u`-bearing
canonical sets); pins carrying older 18-family sets trip: `r_urt_corr`'s
`ledger_row_at_end_and_sidecar_fields` and `r_iommu_corr`'s FAMILIES row
check lack `| u`. Additionally `r_iommu_r1_corr`'s lib.rs successor
whitelist (`SUCCESSORS = [r_urt_corr, r_lo_corr]`) trips on
`pub mod r_urt_rev1;` at END. Same fallout class every review lane
records — the architect's next corrective re-aims; this lane does not
re-aim other lanes' pins. Exact failure names recorded verbatim in the
sidecar's GATES section.

## Gates

Sidecar: `kernel/logs/solo-integration/urt-rev-1.cmd.txt`.

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — see sidecar for the verbatim tail.
- `tools/check-abi-freeze.sh` — PASS byte-identical (`shared/` untouched by this lane; the lane is read-only on source by mandate).

Reviewed-at tip: `f7beefc6` (`hoplite/parion-f1e092d0`).
