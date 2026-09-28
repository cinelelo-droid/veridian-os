# USERLAND-RT-R1-CORRECTIVE — `corr/userland-rt-r1`

Corrective for `docs/audits/AUDIT-USERLAND-RT.md` (`audit/userland-rt`,
verdict **0c/0M/4m/10n**), closing all four minors and the four cheap
nits by mechanism. Production scope: `userland_rt/src/lib.rs` (+75),
`userland_rt/src/toolcall.rs` (+18), `llm_agent/src/main.rs` (−21),
`vision_agent/src/main.rs` (−18), `assistant/src/main.rs` (−8),
plus the same-line `jmp {entry}` → `call {entry}` in
`vfs_server/src/main.rs`, `tcg_driver/src/main.rs`,
`crates/e1000-claim-stub/src/main.rs`, `crates/virtio-blk-driver/src/main.rs`.
Zero wire/ABI drift — no contract ordinal, op, or word moved; the
scoped REGISTER extension words were already wire-decoded by the
registry (registry/src/main.rs:415-449), this lane only makes the
shared helper emit them.

## F-AURT-1 (m) — scoped REGISTER claims — CLOSED

The defect: `register_service` emitted length-5 unscoped claims only;
the post-Wave-C scope/member extension (`words[5]` scope class,
`words[6..8]` member pair) was inexpressible, so the two scoped
claimants hand-rolled the whole `MessageRegisters` frame
(llm_agent:789, vision_agent:58).

The fix: `register_service_scoped(registry, name, service_ep, scope,
member, retries)` is the single marshal — it writes the name at
`words[1..5]`, declares `words[5]` and bumps `length` to 6 when
`scope != 0 || member.is_some()`, and packs `member_words()` into
`words[6..8]` with `length = 8` for `Some(member)`. The cap transfer
(cap_slots[0], Endpoint/ALL, `extra_caps = 1`) and the
`call_deadline` retry loop are shared. `register_service` delegates
at `(0, None)` — the unscoped wire shape is unchanged byte-for-byte.
`register_service_boot_class` wraps at `REGISTER_SCOPE_BOOT_CLASS`.

Migration: llm_agent's membered claim now calls
`register_service_boot_class(registry, "llm_agent", ep,
Some("vision_agent"), REGISTER_RETRIES)` — the member pair the
registry's tidpin gate requires is emitted by the shared marshal.
vision_agent's self-claim calls the same helper with `None`. Both
agents' hand-rolled `MessageRegisters` frames, `OP_REGISTER` writes,
and `ipc_call` legs are deleted (−21 / −18 LoC); both gain a
`userland_rt` dep in Cargo.toml.

## F-AURT-2 (m) — packed `state | code<<32` row decode — CLOSED

The defect: `pm_row_line` and `exec_sysinfo`'s procs census compared
the packed row word whole against bare `SPAWN_STATE_*` constants —
a coded terminal row (`state | code<<32`, nonzero code) misclassed to
`?` and dropped out of the census; `SPAWN_STATE_FAULTED` rows were
unarmored entirely (reachable via `run bye 5`).

The fix, matching ADR-0013 and the shell's `pm_row_print` reference:
`let state = row[1] & 0xFFFF_FFFF;` / `let code = row[1] >> 32;` in
`pm_row_line`, plus a `b" fault "` render arm and a ` code=N` suffix
after the name when `code != 0`. `exec_sysinfo` decodes
`row[1] & 0xFFFF_FFFF` per row, counts `fault` beside live/exit/kill,
and prints `fault=` in the `procs` line; the `procs=na` can't-know
shape on a non-Done drain is preserved.

## F-AURT-3 (m, latent) — reap-and-rebind distinction — CLOSED

The defect: `DoorEpoch::admit_hello` folded the `DoorGate::Reap` arm
into an indistinguishable `DoorHello::Bound` even though `gate`
already exposes `Reap` — a rebind over a proven-dead owner was
invisible to adopters.

The fix: `DoorHello::Rebound` joins the enum (documented: the reap
leg `gate` names `Reap` ran inside HELLO admission), and the
`DoorGate::Reap` arm in `admit_hello` returns `Rebound` instead of
`Bound`. `Bound` now means only a clean bind.

## F-AURT-4 (m, latent) — SysV entry-stack alignment — CLOSED

The defect: `domain_entry_asm!` issued `jmp {entry}`, landing the
SysV callee on the kernel-forced rsp≡0 mod-16; the ABI requires
rsp≡8 at function entry. One aligned-SSE spill short of a ring-3
#GP at every domain entry.

The fix: `call {entry}` replaces the jump in all four byte-identical
trampolines (userland_rt's `domain_entry_asm!`, vfs_server,
tcg_driver, e1000-claim-stub, virtio-blk-driver). The call pushes the
8-byte return slot, delivering the required ≡8 — the audit's literal
`sub rsp, 8 + jmp` suggestion would deliver ≡0 and re-open the
defect; `call` is the minimal honest shape (the callee is
`-> !` and never returns). No `jmp {entry}` survives in-tree.

## Nits — 4 closed, 6 deferred

Closed in place:

- **A-AURT-5** — `spawn_wait`'s row buffer is sized
  `[0u64; spawn_contract::SPAWN_ROW_WORDS]` instead of a bare 16, and
  the pull callback stores via `row.get_mut(i)` — a row-words drift
  can never index out.
- **A-AURT-6** — `lookup_service`'s deposit arm keys on the
  kernel-declared `out.extra_caps_count > 0` rather than the caller's
  `out.words[0] == 0` echo — a nonzero status reply carrying a deposit
  is no longer misdropped.
- **A-AURT-11** — `call_deadline_us` writes `cap_slots[0]` only when
  `caps_count > 0 && !is_lapse_word(ret)` — a lapsed reply can no
  longer deposit a stale slot while reporting the error word;
  `extra_caps_count = caps_count` is verbatim preserved.
- **A-AURT-12** — assistant's door loop rides the shared legs:
  `userland_rt::door_revoke_deposits(&out)` +
  `userland_rt::door_request(w0, &out)` replace the hand-rolled
  `out[12]`-keyed `cnode_revoke` loop and the
  `w.copy_from_slice(&out[4..12]); w[0] = w0` splice — byte-identical
  semantics verified against `DOOR_ENV_WORDS`/`DOOR_ENV_CAPS_COUNT`/
  `DOOR_ENV_CAP_SLOTS`/`DOOR_DEPOSIT_MAX`/`DOOR_REQUEST_WORDS`.

Deferred (documented, not defects this lane):

- **A-AURT-7** — recorded-not-a-defect in the audit itself; carried.
- **A-AURT-8** — `UnsafeCell` conversion of the statics is sound-by-
  construction today (single-threaded `_start` domains); the
  conversion ripples through every consumer's `unsafe` surface —
  a dedicated soundness lane, not a nit fix.
- **A-AURT-9** — terminal-by-design halt states; a distinction
  survives only as documentation.
- **A-AURT-10** — fail-safe direction already (a malformed claim is
  refused); reordering for earlier refusal is a no-op on semantics.
- **A-AURT-13** — fail-closed today; widening the arm is an API
  reshape on `ExecOut` that touches every producer — deferred to a
  toolcall-shape lane.
- **A-AURT-14** — the can't-know arm (`procs=na`/`+?` floors) is the
  contract bound: an arbitrary cap printed as a count would lie;
  provider-side honesty is the resolution, deferred to a pm census
  lane.

## Residual noted (not closed)

The `jmp`-trampoline defect class extends to the per-binary
`extern "C" fn _start` asm prologues that do not ride
`domain_entry_asm!` (registry, roottask/init, llm_agent,
vision_agent, and other `user/*` binaries). Their fix shape differs
(per-binary prologue alignment, not the shared macro) and is
deferred to a dedicated entry-ABI lane — documented here so the
residual is carried, not lost.

## Pins

`kernel/tests/r01a-host/src/r_userlandrt_r1_corr.rs` (7 tests):
SysV-alignment pin (call-present / jmp-absent ×5 files + tree-wide
census + doc wording), packed-word decode pin (mask + code suffix +
FAULTED arms + no whole-word compare), `DoorHello::Rebound` pin,
scoped-claim pin (helper shape + length 5/6/8 words + both
migrations + no surviving hand-roll), A-AURT-12 adoption pin,
nit-closure pin, artifact pins (report ids, ledger LAST row,
sidecar fields, lib.rs END decl + census keys).

`r_audit_userlandrt`'s defect pins were re-derived to assert the
repaired shape (they now hold); its census cells and the
A-AURT-12 unadoption observation were re-aimed at the new truth.
Every re-aim carries a `Re-aim (userland-rt-r1)` marker; no other
lane's pin was weakened — the only flips are observations whose
truth the lane changed (census cells, the assistant helper-adoption
observation, the central-table user count 89 → 90).
