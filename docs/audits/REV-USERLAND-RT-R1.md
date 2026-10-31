# REV-USERLAND-RT-R1 — hostile re-review of `corr/userland-rt-r1`

**Lane:** `rev/userland-rt-r1` (branch `rev/userland-rt-r1`)
**Under review:** `corr/userland-rt-r1` — lane tip `2b725d8f`, merged at `007d8510` on `hoplite/parion-f1e092d0`; report `docs/corr/USERLAND-RT-R1.md`; target `docs/audits/AUDIT-USERLAND-RT.md` (F-AURT-1..4 + nits).
**Mode:** read-only on production files. Zero production bytes in this lane — pins + report + ledger + sidecar only.
**Verdict: SOUND — 0c / 0M / 0m / 0L / 5n.**

Every corrective claim was re-verified at mechanism level against the merged tree, and the re-derived defect pins were re-run against the pre-fix parent (`007d8510^1` = `1c5a97d1`) to prove they still fail unfixed. Merge fidelity: `git diff 2b725d8f 007d8510` restricted to every corr-touched file is **empty** — the corrective's diff is preserved byte-for-byte (the merge additionally carried one stale-census duplicate in `r_audit_door2.rs`, healed by tip commit `14542dba` — n-RURT-4).

## Attack axes

### (a) `register_service_scoped` vs the replaced hand-rolled sites — CLOSED (wire-identical)

Word-by-word compare against the parent (`1c5a97d1`) sites at `llm_agent/src/main.rs` (`register_with_naming_server`) and `vision_agent/src/main.rs`:

| wire element | parent hand-rolled | helper (`userland_rt/src/lib.rs:715`) |
|---|---|---|
| `words[0]` | `OP_REGISTER` | `OP_REGISTER` |
| `words[1..5]` | `ServiceName::from_str(name).into_words()` (32-byte LE) | identical via `RegisterRequest` |
| `words[5]` | `REGISTER_SCOPE_BOOT_CLASS` (llm, vision) | `scope` iff `scope != 0 \|\| member.is_some()`; the boot-class wrapper passes the same const |
| `words[6..8]` | `member_words()` pair (llm only) | `member_words()` pair when `Some`, length 8 |
| `info.length` | 8 (llm) / 6 (vision) | 8 / 6 by the same gates; 5 unscoped |
| `cap_transfer[0]` | `Endpoint, object_ref, ALL, badge 0` | identical literal |
| `info.extra_caps` | `1` | `1` |
| reply leg | `ipc_call` block-forever, single shot | `call_deadline` + `0..retries` + `yield_now` |

The frame bytes are identical. The only delta is the delivery discipline — deadline+retry instead of block-forever (n-RURT-3). Registry-side decode consumes exactly this shape: `length >= 6` claims `words[5]` scope, `length >= 8` claims the `words[6..8]` 16-byte LE member (UTF-8 + zero-tail validated), member-on-unscoped and half-declared-member both refuse BAD_REQUEST, duplicate names refuse NAME_TAKEN=6 (`registry/src/main.rs:365-470`). The three surviving hand-rolled OP_REGISTER sites (`pm/src/spawn_door.rs:987`, `vfs_server/src/main.rs:389`, `crates/virtio-blk-driver/src/main.rs:1289`) are unscoped length-5 claims — out of scope, still pinned.

### (b) masked `state|code<<32` decode — CLOSED (no caller broken)

The producer packs `row.state | (row.exit_status << 32)` (`pm/src/proc_table.rs:174`) with `exit_status` pre-masked into the low half at `mark_exited`/`mark_killed`. Both decoders now mask `row[1] & 0xFFFF_FFFF` and shift `row[1] >> 32` — the exact inverse, round-trip exact. **No whole-word compare survives anywhere** (`row[1] ==` is tree-absent), and no other consumer read `row[1]` whole — the only consumers are render paths (`pm_row_line`, `exec_sysinfo`) and `spawn_wait`'s readback, all updated. The `?` fallback arm for unknown classes is preserved; FAULTED renders ` fault ` and joins the `fault=` census; `procs=na` on non-`Done` drains is preserved. The pre-merge whole-word compare never produced wrong-but-plausible output by accident — it printed `?` for every coded terminal row, which is exactly why it was a defect.

### (c) `call {entry}` stack alignment — CLOSED (reasoning verified, fix correct)

The kernel seeds the user rsp 16-aligned: `STACK_TOP = 0x7FFF_FFFF_F000` (`kernel/src/component/consumer.rs:474`) and `validate_user_stack_top` enforces `raw_rsp & 0xF == 0` (`kernel/src/syscall/helpers.rs:143-155`). SysV callee entry requires rsp ≡8 mod16; `call {entry}` pushes the 8-byte return slot → callee sees ≡8. Correct at **all five** trampolines: the `domain_entry_asm!` macro (`userland_rt/src/lib.rs:91`) plus the four strong-`_start` copies (`vfs_server:126`, `tcg_driver:201`, `e1000-claim-stub:173`, `virtio-blk-driver:909`). No `jmp {entry}` survives in userland (tree-wide scan pinned).

The corr's rejection of the audit's suggested fix is **correct in conclusion**: the audit's literal suggestion was `sub rsp, 8` followed by `call {entry}` — `sub` delivers ≡8, then `call` pushes another 8 → ≡0, re-opening the violation. The shipped `call`-only fix is right. (The report does misquote the rejected shape — n-RURT-1.)

### (d) defect-pin re-derivation honesty — CLOSED (discriminating)

On a worktree at the pre-fix parent `1c5a97d1`: `r_audit_userlandrt::defect_pins` **FAILS** at `F-AURT-1` (`words[5]` absent — register path could not express scope) with 6 pass / 1 fail; on merged tip it passes. The needles assert the repaired shapes (`words[5]`, `row[1] & 0xFFFF_FFFF`, `SPAWN_STATE_FAULTED`, `Rebound`, `call {entry}` / no `jmp {entry}`) — fail-on-unfixed, not vacuous. One needle's discriminating power dropped (n-RURT-5), but the distinguishing coverage for that arm lives in the corr pin file's flat whole-statement needle.

## Findings

- **n-RURT-1** (doc accuracy): `docs/corr/USERLAND-RT-R1.md`'s F-AURT-4 rationale misquotes the audit's suggested fix as "`sub rsp, 8` + `jmp`". The audit actually wrote `sub rsp, 8` + `call {entry}` — which would double-adjust to ≡0, so the rejection verdict is right for the real suggestion. The quoted `sub`+`jmp` shape would in fact have delivered ≡8 — a valid alternative fix the report wrongly calls broken. Report text only; the shipped fix is unaffected.
- **n-RURT-2** (doc accuracy): the report says "all four byte-identical trampolines" while listing five sites (macro + 4 strong copies). Count mislabel; all five verified `call`.
- **n-RURT-3** (latent behavioral edge): the migrated claims now run `call_deadline` + retry instead of a single block-forever `ipc_call`. If a claim lands but its reply lapses, the retry re-issues REGISTER → registry returns NAME_TAKEN=6 → the helper exhausts retries and reports false while the row is bound. The old code would have hung; the new one fails bounded — strictly better, but the false-fail print is a new surface. Same verdict, wrong attribution, bounded.
- **n-RURT-4** (merge hygiene): merge `007d8510` committed a stale+new duplicate `userland_rt`/`shell` census row pair in `r_audit_door2.rs` (a would-fail state — the file asserted both 1242 and 1317), healed by `14542dba` before this review's base. Same class as AUDIT-MERGE-11's F-AM11-1/2 merge-time stale asserts.
- **n-RURT-5** (pin strength): the `r_d3_audit1` re-aim asserts `ifout.extra_caps_count>0{returnout.cap_slots[0];}` — but `out.extra_caps_count > 0` is a substring of both the defective shape (`out.words[0] == 0 && out.extra_caps_count > 0`) and the repaired one, so the observation no longer discriminates on its own. The discriminating pin lives in `r_userlandrt_r1_corr`'s flat whole-statement needle, which is intact.

## Ledger

- Host pins: `kernel/tests/r01a-host/src/r_rev_urt_r1.rs` (10 tests) + `pub mod r_rev_urt_r1;` at lib.rs END.
- Re-aims `Re-aim (rev-userland-rt-r1)` marked: lib.rs ×3 (MODS/ROWS sorted inserts + END decl block), `r_audit_merge10` + `r_audit_merge11` TRACK-U row census 414→415, `r_userlandrt_r1_corr` ×2 (END-decl + ledger-row asserts gain the successor_admits hatch).
- Zero production bytes, zero `||` disjuncts (census held at 17), zero central-table additions (users held at 91).
- Gates: host suite from `/tmp`, `tools/check-abi-freeze.sh`, kernel check ×4 profiles, all userland crates, crate tests from `/tmp` — verbatim tails in `kernel/logs/solo-integration/rev-userland-rt-r1.cmd.txt`.
