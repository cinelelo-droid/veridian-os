# AUDIT-USERLAND-RT — hostile audit of `userland_rt` (post-Wave-C)

Lane: `audit/userland-rt` · Base: `4d0698b0` (`origin/hoplite/parion-f1e092d0`)
Scope: `userland_rt` as a unit — `src/lib.rs` (1242 LoC: `domain_entry!`
weak-`_start` trampoline, `ENTRY_RDI` capture + DDENV corroborate, mem
libcalls, `call_deadline_us`/`call_words*`/`recv_out`/`reply_one` legs,
NEXT pull machinery, lookup/register, run-hold epoch tables, door helpers,
`spawn_wait`), `src/toolcall.rs` (3948 LoC: `assist_turn`, `tool_loop`,
`exec` alphabet + `ConfirmGate`), `src/d3_len.rs` (46 LoC). Consumer
cross-check: `shell` (17,007 LoC) plus the shared tables it reads
(`shared/src/d3_contract.rs`, `shared/src/spawn_contract.rs`,
`registry/src/main.rs` wire, `libveridian` syscall ABI, kernel entry/
fault paths).

**Verdict: 0 critical / 0 Major / 4 minor / 10 nit.** The crate's hot
legs are honest — every deadline leg is armed, every pull is bounded or
typed-ambiguous, every buffer append is floor-guarded, every panic-site
is deliberate (panic-site-free `print_dec`, libcall byte-loops). The
defects are in the *cold* surface the U2 lift left behind: the register
helper's frozen pre-Wave-C wire, the pm row decoder that predates
ADR-0013's `state|code<<32` pack, the `DoorEpoch` rebind that hides the
reap it performs, and an off-by-8 stack-alignment violation baked into
the `_start` trampoline every domain links.

## Surfaces

| Surface | Mechanism read | Result |
|---|---|---|
| `domain_entry!` trampoline (lib.rs:65-91) | `.weak _start` → `mov [rip+slot], rdi` → `jmp rust_entry`; weak so a domain's own strong `_start` wins (vfs_server:108-129 byte-identical) | F-AURT-4 — tail-jmp inherits kernel's rsp≡0 mod-16, SysV callee expects ≡8 (latent ABI) |
| `ENTRY_RDI` corroborate (lib.rs:49-129) | `static mut` written by asm before Rust runs; `corroborate_ddenv_zero`/`ddenv_args` deref `u64` VA → `*const Ddenv` | A-AURT-8, A-AURT-13 |
| mem libcalls (lib.rs:200-273) | byte loops for memcpy/memmove/memset/memcmp/bcmp — memmove overlap direction verified correct | clean |
| `call_deadline_us` / `call_words*` (lib.rs:293-377) | rax=33 SYS_CALL; `extra_count = length.saturating_sub(1)`; kernel refuses `>MAX_MSG_WORDS-1` pre-copy (mod.rs:221,3487); `cap_transfer` window refuses `None`-holes pre-syscall (F-INIT-1-1) | A-AURT-6 — refused call leaves `cap_slots[0]` echoing the caller's stack pointer |
| `recv_out` / `reply_one` (lib.rs:383-432) | rax=2/34; r15 deadline / block-forever by contract | clean |
| `pull_bounded` / `d3_pull_bounded` / `vfs_read_bulk` (lib.rs:550-658) | `want`-armed or `usize::MAX` can't-know; verdict map Done/Ambiguous/Overrun/Lapsed; store bounded by `get_mut` | clean at mechanism; A-AURT-14 records the no-ceiling can't-know arm |
| `lookup_service` / `register_service` (lib.rs:666-716) | length-5 messages; lookup gates ret==0 AND `words[0]==0 && extra_caps_count>0` | F-AURT-1 — register helper can't express post-Wave-C scope/member words; A-AURT-11 dead recheck |
| run-hold epoch tables (lib.rs:745-894) | `D3_EP_TRACK_MAX=12`, `D3_HELD_MAX=2`, 16-byte truncated names; untracked epoch consults holds fail-closed | A-AURT-10 truncation/depth coupling (fail-safe direction) |
| door helpers (lib.rs:910-1138) | `door_request`/`door_revoke_deposits`/`door_tid_dead`/`door_probe_armed`/`DoorEpoch`/`DoorPull` | F-AURT-3 — `admit_hello` hides the reap `gate` exposes; A-AURT-12 unadopted |
| `spawn_wait` (lib.rs:1189-1241) | 256 polls × (STATUS + armed one-row pull); masks `row[1] & 0xFFFF_FFFF` correctly | A-AURT-5 — `row: [u64; 6]` literal couples to `SPAWN_ROW_WORDS` |
| `assist_turn` (toolcall.rs:231-421) | armed pull `bound = out.staged`; `(bound - pulled).min(8)` per chunk; lapse only classified on the `!armed` window | F-URT-1-4 fix verified in place; A-AURT-7 records the payload-opaque armed-window trade (m-WAVE4-1) |
| `tool_loop` (toolcall.rs:3194-3948) | TOOL_BUDGET/TOOL_RUN_MAX/MULTI_MAX/`MULTI_CTX_MAX` bounds; `Confirm` re-parse requires `cl == line` verbatim; `NoConfirm` refuses all mutation arms | clean; gate is consent-side only, as documented |
| `exec_*` alphabet (toolcall.rs:594-2990) | every door leg binds→probes→pulls-bounded→releases; refusal classes typed, can't-know tails `+? more` | F-AURT-2 — pm row decode compares the packed word whole |
| `park`/`halt` (lib.rs:136-149) | `park` = schedulable yield loop; `halt` = ring-3 `hlt` → #GP → `handle_user_fault` (interrupts.rs:625) → `ThreadState::Faulted` | A-AURT-9 — terminal by construction |
| `print`/`print_dec`/`print_hex` (lib.rs:155-185) | SYS_PRINT bounds 4096B kernel-side (mod.rs:2249-2290); panic-site-free by design | clean |
| Consumer cross-check: shell | `vfs_bye` (:1054-1064) held→mark+skip-CLOSE else CLOSE then `d3_epoch_forget` always; `fs_open` notes epoch post-HELLO (:1090-1104); `source` hold→scan→unhold→release ordering (:14097-14234); `pm_row_print` masks correctly (:816) | ordering verified; F-AURT-2 is the crate's own split-brain |

## Findings

| ID | Sev | Surface | Defect |
|---|---|---|---|
| F-AURT-1 | m | `register_service` (lib.rs:689-716) | post-Wave-C scope/member extension inexpressible — emits length-5 unscoped claims only |
| F-AURT-2 | m | `pm_row_line` + `exec_sysinfo` (toolcall.rs:860-868, 2877-2883) | whole-word compare against bare `SPAWN_STATE_*` on a `state\|code<<32` packed word; FAULTED unarmored |
| F-AURT-3 | m | `DoorEpoch::admit_hello` (lib.rs:1025-1028) | reap-and-rebind returns indistinguishable `Bound`; `gate` exposes the same transition as `Reap` |
| F-AURT-4 | m, latent | `domain_entry_asm!` (lib.rs:83-89) | `jmp` into SysV callee on rsp≡0 mod-16; ABI wants ≡8 at entry |

### F-AURT-1 (m) — `register_service` mints only pre-Wave-C claims

**Stream** `REGISTER` on the registry door. **Reach** every badge-0 domain
that registers through the helper (shell:16911, tmpfs:168, console:445,
assistant:1928) plus any future service. **Bound** bounded retry loop,
typed wire.

The helper writes `reg_msg.words[0]=OP_REGISTER`, `words[1..5]=name`,
`info.length=5` — the full pre-Wave-C claim. The post-Wave-C wire the
registry now decodes (registry/src/main.rs:415-449) extends it:
`words[5]` carries the resolve scope (`REGISTER_SCOPE_BOOT_CLASS`),
`words[6..8]` the 16-byte member pin, declared by length 6 or 8. The
helper has no parameter for either, so a caller that needs a scoped or
membered row cannot express it — the two live scoped registrants
(llm_agent:789, vision_agent:58) bypass the helper and hand-roll the
same message. Consequence: the shared primitive silently produces the
weaker row class; a respawned scoped service that switched to the helper
would mint an *unscoped* row and `true`-return on it — or, against a
scoped tombstone, spin `retries` call_deadlines into the
`TOMBSTONE_SCOPE` refusal the helper can't have provoked but also can't
distinguish. The fix shape is a `scope`/`member`-aware sibling (or
parameters) emitting length 6/8.

### F-AURT-2 (m) — pm row decode splits the ADR-0013 pack

**Stream** pm `LIST`/`STATUS` pull rows `[pid, state|code<<32, name0..3]`
(pm/src/proc_table.rs:144-155 publishes the pack). **Reach** `ps`,
`status`, `sysinfo` tool arms. **Bound** armed pull, typed verdicts —
the *decode* is what's wrong.

`pm_row_line` (toolcall.rs:860-868) and the `exec_sysinfo` census
(:2877-2883) compare `row[1]` *whole* against bare `SPAWN_STATE_LIVE`/
`EXITED`/`KILLED`. ADR-0013 packs `state | code<<32` — any terminal row
with a nonzero code (`run bye 5` — user/bye:103 exits with the caller's
argument; KILL/FAULT carry the kernel reason word) matches no arm:
`pm_row_line` renders `?`, and `exec_sysinfo` drops the row from all
three buckets — the `procs live=L exit=E kill=K` census silently
undercounts while the layout claims a tally. `SPAWN_STATE_FAULTED` (4)
has no arm in `pm_row_line` at all. The same crate's `spawn_wait`
(lib.rs:1221-1230) and the consumer's own `pm_row_print`
(shell/src/main.rs:816-842) both mask `& 0xFFFF_FFFF` and carry the
faulted arm — the toolcall decoders are pre-amendment leftovers. The fix
shape: `state = row[1] & 0xFFFF_FFFF`, `code = row[1] >> 32`, plus the
FAULTED arm.

### F-AURT-3 (m) — `admit_hello` hides the reap it performs

**Stream** HELLO admission on a door epoch. **Reach** latent today —
the helper is unadopted (assistant hand-rolls its own epoch, :3511-3518)
— but it is the contract shape other doors are expected to ride.

`admit_hello` (lib.rs:1017-1030): owner re-HELLO → `Bound`; free epoch →
`Bound`; foreign tid *over a probe-dead owner* → rebind + `Bound`. Three
semantically different transitions — a fresh bind, an idempotent re-HELLO,
and a **reap-and-rebind** — all return the same `DoorHello::Bound`. A
door adopting the helper cannot observe that the new owner's HELLO
replaced a dead owner, so whatever session residue the dead owner left
behind (fds, the staged pull cursor, any tid-keyed session row the
caller keeps) survives the rebind invisible to the code that must clean
it. `gate` exposes the identical transition explicitly as
`DoorGate::Reap` (lib.rs:1043-1044) — the visibility the admit arm needs
exists one method over and is deliberately withheld there. The fix
shape: a third `DoorHello` variant (e.g. `Rebound`) for the
reap-and-rebind leg, so adopters can run dead-owner teardown before
serving the new epoch.

### F-AURT-4 (m, latent) — `_start` trampoline enters the callee off-by-8

**Stream** ELF entry of every domain/user program. **Reach** every
binary linking `domain_entry!` — plus vfs_server's strong `_start`,
which copies the same shape byte-identical. **Bound** two instructions;
the hazard is downstream.

The kernel seeds the user stack 16-aligned (`STACK_TOP =
0x7FFF_FFFF_F000`, consumer.rs:474; `validate_user_stack_top` enforces
`raw_rsp & 0xF == 0`, helpers.rs:143-155) — correct for the process-entry
contract, where rsp itself is 16-aligned at `_start`. The trampoline then
`jmp`s to `rust_entry` (lib.rs:86) preserving rsp≡0 — but `rust_entry`
is a normal SysV `extern "C"` function, whose entry contract is
`rsp ≡ 8 (mod 16)` (i.e. `rsp+8` is 16-aligned, as a `call` push would
leave it). Every domain's Rust entry thus runs on a stack misaligned by
8 versus the ABI. Today no domain emits an instruction that faults —
there is no aligned-SSE spill (`movaps [rsp+off]`-class) in any entry
path — so the violation is latent. The first codegen drift that places a
16-byte-aligned spill in `rust_entry`'s frame is a ring-3 #GP at domain
entry: `handle_user_fault` parks it `Faulted`, and the failing class is
"every domain or every spawned program" depending on which entry emits
it. The fix shape is `sub rsp, 8; call {entry}` (or an `and rsp, -16;
sub rsp, 8` normalize) inside the macro — one asm line, all consumers.

## Notes (nit)

- **A-AURT-5** — `spawn_wait` stores the armed pull into `let mut row =
  [0u64; 6]` via `row[i] = w` (lib.rs:1206-1211): safe only while
  `SPAWN_ROW_WORDS == 6`; a const bump panics mid-drain. `exec_status`
  in toolcall.rs:949 uses `row.get_mut(i)` — the crate carries both
  disciplines.
- **A-AURT-6** — `call_deadline_us` copies `caps_count →
  extra_caps_count` and, when nonzero, `cap_slot → cap_slots[0]`
  (lib.rs:336-342). On a kernel *pre-delivery* refusal r9/r12 pass
  through unmodified, so a refused cap-transferring call can leave
  `cap_slots[0]` echoing the caller's stack `cptrs` pointer. In-tree
  callers gate on `ret`/`words[0]` first; a future caller that reads
  `cap_slots` on error mints a fabricated slot.
- **A-AURT-7** — the armed pull window in `assist_turn`
  (toolcall.rs:355-413) is payload-opaque by design: a lapse-band word
  inside the armed window splices as data (the m-WAVE4-1 trade — only
  the `!armed` window classifies lapses). Recorded, not a defect.
- **A-AURT-8** — `ENTRY_RDI` is a `static mut` single-writer channel
  (lib.rs:49): sound only because `_start` runs before any other thread
  exists; a second entry path would race the store.
- **A-AURT-9** — `park()` is a schedulable yield-loop by design (burns
  quanta, keeps the door observable); `halt()` is terminal via the
  ring-3 `hlt` → #GP → `handle_user_fault` → `ThreadState::Faulted`
  park — a domain fault handler that resumed the thread would re-enter
  `hlt` and re-park; fail-safe.
- **A-AURT-10** — `D3_SVC_NAME_MAX=16` truncation aliases providers
  sharing a 16-byte prefix (lib.rs:735-759): the alias direction is
  over-hold (a refused CLOSE), never under-hold — fail-safe.
  `D3_HELD_MAX=2` is hard-coupled to shell's `SOURCE_DEPTH_MAX=2`; a
  deeper-nesting consumer would silently refuse holds → refused CLOSEs.
- **A-AURT-11** — `lookup_service` re-checks `out.words[0] == 0`
  (lib.rs:678) after `call_deadline` already returned it — the second
  test reads the same value; harmless dead check.
- **A-AURT-12** — the door helpers (`door_request`,
  `door_revoke_deposits`, `door_tid_dead`, `door_probe_armed`,
  `DoorPull`) are unadopted: assistant hand-rolls equivalents
  (:3511-3518). Divergence surface — F-AURT-3 is the shape of defect
  that lands silently in a helper nobody wires.
- **A-AURT-13** — `corroborate_ddenv_zero`/`ddenv_args` take a raw `u64`
  VA and deref unconditionally (lib.rs:106-119); a wrong VA faults the
  domain at entry — fail-closed, but the API could own
  `DDENV_MAP_VADDR` itself.
- **A-AURT-14** — `pull_bounded`'s `usize::MAX` can't-know arm
  (lib.rs:550-577) has no word ceiling: each NEXT call is
  deadline-bounded, but a provider that streams data words forever
  wedges the caller — provider honesty is the terminator by contract
  (the `PULL_WORDS_CAP`-style door-side bounds hold the real bound).

## Verified-good (pinned at truth)

- `call_deadline_us`'s register contract matches `libveridian::syscalls::
  ipc_call` exactly except the deadline arm (r15); `extra_count =
  length.saturating_sub(1)` cannot over-declare (kernel refuses
  `extra_words > MAX_MSG_WORDS-1` pre-copy); `decode_cap_transfer_window`
  refuses `None`-holes before the syscall (F-INIT-1-1 closed).
- `register_service`'s `call_deadline == 0` test **does** read the
  status — SYS_CALL's rax return is the reply's word0, which the
  registry writes as `status` (registry:623); refused registrations
  (NAME_TAKEN/REGISTRY_FULL/TOMBSTONE_SCOPE/REGISTER_DENIED) all drive
  `false`. The `retries` loop is for transport lapses only.
- `pull_bounded`'s verdict map is total (Done/Ambiguous/Overrun/Lapsed —
  every tail typed); `d3_pull_bounded`'s byte store is `get_mut`-bounded
  and the pull still drains after the sink fills (honest cursor);
  `vfs_read_bulk`'s short-`Ok` is defensible only under the callers'
  `n < want` recheck contract — held at every call site.
- `spawn_pull_word`/`d3_pull_word` classify the lapse band
  (`LAPSE_BAND_FLOOR ..= u64::MAX`) before sentinels, and use the exact
  `==` compare the four-exact leg requires — a sentinel-shaped data word
  can't shadow.
- `pm_bind`/`vfs_bind`/`vfs_release` epoch hygiene: HELLO-retry +
  epoch-note + held-CLOSE refusal marking + revoke-on-every-path.
  `mem_collect`/`exec_memsearch`/`exec_diff`/`stage_lines`/`search_hit`
  are all floor/table-bounded; `mem_collect`'s `offs[n]`/`lens[n]` index
  only ever up to `MEM_NAMES_MAX` entries (`take(found)` ≤ 8).
- `print_dec`/`print_hex`/`push_str`/`push_dec`/`emit_more_*` are
  panic-site-free or floor-guarded; no reachable panic site in the
  tool arms' output paths.
- `RecvOutput` layout (sender_tid, label, length, badge, words[8],
  caps_count, cap_slots[3]) matches `door_contract`'s DOOR_ENV indices
  verbatim; SYS_RECV's r14 `out` ptr + r15 deadline match
  `libveridian::syscalls::ipc_receive`.
- `Shell` cross-check: `vfs_bye`/`fs_open`/`source`-hold ordering
  correct (note-before-close, forget-always, unhold-before-release);
  `pm_row_print` masks the pack — the assumption the crate bakes in
  that *broke* is exactly the one its own `spawn_wait` doesn't make.

## Gaps / non-goals

- No TCG run this lane (host-side audit; `./tools/check-boot-smoke.sh`
  is the only sanctioned TCG gate and wasn't required — the findings
  are mechanism-level, the entry-alignment defect is latent so a smoke
  boot would not surface it).
- `d3_len.rs` is trivial (46 LoC, checked-inline helpers) — read in
  full, no findings.
- The toolcall parse layer (`shared/src/assist_toolcall.rs`) is a
  shared-crate surface — outside this lane; the exec side of its parsed
  verbs is what was read here.

## Recommendations (fix order)

1. F-AURT-4 first: one asm line in the macro (`sub rsp, 8` + `call`)
   removes the latent all-domains fault class before a codegen drift
   picks it up.
2. F-AURT-2: mask the packed row word in `pm_row_line`/`exec_sysinfo`
   and add the FAULTED arm — the decode exists correct three functions
   away.
3. F-AURT-1: extend `register_service` (or add a scoped sibling) so the
   post-Wave-C wire is expressible by shared code; today every scoped
   registrant hand-rolls.
4. F-AURT-3: give `admit_hello` a reap-distinguishing variant before any
   door adopts it.

## Verdict & gates

`cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo test
--manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib` — **the
suite is expected RED**: `r_audit_userlandrt::tests::defect_pins` asserts
the fix shapes and fails on the unfixed tree by design (plus the two
pre-existing defect-pin failures on the base). `bash
tools/check-abi-freeze.sh`, the `cargo check` matrix, and crate tests all
green — verbatim tails in
`kernel/logs/solo-integration/audit-userland-rt.cmd.txt`.
