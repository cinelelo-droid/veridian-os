# Lane 8 wave-22 verification — vmx NUL ordering, fs_mock bypass hunt, arg-block recount, ESP sample, sec20 falsification

Base: `468cfdbdf` (solo-integration tip, wave-22 integrated).
Wave range under test: `320fff5a0..468cfdbdf`. Branch:
`orch2/lane8-verify22`. Scope: tests/docs only (one pin module +
this doc + its `lib.rs` registration); no production code changed.
Host-only: QEMU is absent, nothing here was booted. Evidence
grade: **TESTED only**.

## Verdict

**REQUEST-CHANGES (narrow)** — item (5) S1/S2 audit reasoning
only, plus one pre-existing LOW residual in item (2) already
queued as Lane 2 wave-23 work. No wave-22 production change is
falsified: the vmx interior-NUL refusal cannot panic on
empty/1-byte input, the fs_mock refusal holds on every mutator
path, the arg-block pins recount true, and the ESP pin matches
independently rehashed staged payloads. One minor doc citation
nit in item (4).

| Item | Verdict |
|---|---|
| (1) vmx interior-NUL ordering | PASS |
| (2) fs_mock refusal bypass hunt | PASS for wave-22; LOW residual (`name_as_bytes` panic, Lane 2 wave-23) |
| (3) Arg-block pins recount | PASS |
| (4) ESP doc command/hash sample | PASS (minor line-range nit) |
| (5) sec20 STOP S1–S5 | S1/S2 **REQUEST-CHANGES (narrow)**; S3/S4/S5 PASS (STOP holds) |

## (1) Vmx `validate_linux_cmdline` ordering — PASS

Body re-read (`kernel/src/arch/x86_64/vmx.rs:1356-1377`). The
function checks, in order: (a) `cmdline.is_empty()` → typed
`"cmdline is empty"` (:1357-1359); (b) last byte != 0 → typed
`"cmdline is not NUL terminated"` (:1360-1364); (c) wave-22
interior check `cmdline[..cmdline.len() - 1].contains(&0)` →
typed `"cmdline has interior NUL"` (:1365-1369); (d) page bound
(:1370-1372); (e) UTF-8 of the prefix (:1373-1375). Exactly three
`len() - 1` uses exist (:1360 index, :1365 slice, :1373 slice)
and **all three sit after the empty guard** — the falsification
hypothesis (empty slice panics at `cmdline[..len-1]` before the
refusal) is false: empty returns at (a) before any `len-1` use,
and a 1-byte slice reaches (c) only as the empty prefix
`&cmdline[..0]`, whose `contains(&0)` is false by construction.

Malformed shapes enumerated against that order (validator
column is reasoned from the pinned order — the fn is
kernel-private and not host-mountable; selector column is
behavioral, `linux_boot::linux_guest_cmdline` mounted in the
harness, grid pin `lane8_wave22_cmdline_selector_malformed_grid_pin`):

| Input | vmx validator | selector (behavioral) |
|---|---|---|
| `[]` | `"cmdline is empty"` | fallback (absent) |
| `[0]` | Ok (empty string) | fallback (absent) |
| `[b'a']` | not NUL terminated | typed refusal, same shape |
| `[b'a', 0]` | Ok | Ok, bytes pass through |
| `[b'a', 0, b'b', 0]` | interior NUL | typed refusal |
| `[0, 0]` | interior NUL | typed refusal |
| `[0xff, 0]` | not UTF-8 | typed refusal |
| 4096 B valid + NUL | Ok (bound is `>`) | Ok |
| 4097 B valid + NUL | exceeds one page | exceeds cmdline window |
| 4097 B with interior NUL | interior NUL (checked before page) | exceeds window (checked first) |

Order differences between the two validators (selector: window
bound at `linux_boot.rs:737` precedes terminal/interior/UTF-8
at :742/:747/:752; vmx: interior precedes page) change only
which typed message an oversized-with-interior-NUL slice gets —
both refuse typed, and `validate_linux_layout` runs before any
`load_at_gpa` (Lane 4 wave-21 pin), so no shape reaches guest
RAM. The fallback still reaches the vmx validator unvalidated
by the selector (`linux_boot.rs:731-732`), which is exactly the
gap wave-22 closed; the current 86-byte fallback carries no
interior NUL (Lane 4 pin). Pinned by
`lane8_wave22_vmx_cmdline_validator_ordering_pin` (guard order by
anchor index, three len-1 uses, all five typed messages) + the
selector grid pin (7 cases).

## (2) fs_mock wave-22 refusal bypass hunt — PASS, LOW residual

Mutators: a fresh census of `node.name_len =` in
`crates/veridian-vfs-core/src/fs_mock.rs` finds exactly four
production stores — `make_root` (:202, constant 1), `make_dir`
(:227), `make_file` (:252), `rename` (:884); the only other hit
is the wave-22 unit test corrupting via `get_node_mut` (:3139).
Both constructors refuse `name.len() > VFS_MOCK_MAX_NAME_LEN`
(`PathTooLong`, :213/:238) before their exact copies, and
`create_dir`/`create_file` reach them only through
`find_parent_and_name`, whose final-component refusal (:976-978)
precedes `make_*`. Rename resolves `find_parent_and_name(new_path)?`
at :861 before child removal (:873-875) and the exact copy
(:883-884) — a refused rename mutates nothing (behavioral pin:
rename to a 65-byte target → `PathTooLong`, original still
resolves; create 65 → `PathTooLong`, no alias node; exactly-64
creates whole). No mutator path stores `name_len > 64`.
`get_node_mut` (:336) is `pub` by design and `MockFsNode` fields
are `pub` (:143-147) — trusted in-process holders can corrupt
any field; that is the mock's stated test surface, not a
mutator bypass.

Read paths slicing a stored length, split honestly:

- `read_dir_entry` — **now refuses**: `name_len > VFS_DIRENT_NAME_MAX`
  → `Err(InvalidInput)` (:629-632) strictly before the slice
  (:634). Behavioral pin re-confirms with `name_len = 65` set
  through `get_node_mut`.
- `name_as_bytes` (:256-258, `&self.name[..self.name_len as usize]`)
  — **still slices unguarded**. Its caller `find_child` (:922)
  backs `lookup` (:358), `lookup_authorized` and
  `find_parent_and_name` (:964), so a corrupt stored length
  panics the next lookup touching that directory. Confirmed
  behaviorally at base: `#[should_panic]` pin
  `lane8_wave22_fs_mock_corrupt_lookup_still_panics_pin` passes
  (i.e. the panic is present), exactly as tasked for Lane 2
  wave-23's fix, which must flip that pin.
- Name-free reads (`stat_node`, `get_node_security`, open/close
  counters) never slice the name — behavioral pin shows
  `stat_node` still returns Ok on the same corrupt node.

Severity, honestly: **LOW, latent**. The panic precondition is
trusted-code corruption through the public `get_node_mut` (the
server tests do this deliberately, `server.rs:7738/:8337`, then
exercise `handle_readdir`, which wave-22 now protects). No
production or wire path writes a `MockFsNode.name_len`: wire
dirent lengths are the separate `VfsDirEntry` type, guarded in
`ipc.rs` `validate` (:507) before its slice (:513). If a future
production caller ever corrupts the field, impact is a mock
server panic on next lookup in that directory — mock-process
DoS, not a kernel hole. Wave-22's change itself is sound;
Pinned by `lane8_wave22_fs_mock_name_store_recount_pin` +
the three behavioral pins above.

## (3) Arg-block pins truthfulness — PASS

Recounted independently of the Lane 3 proc21 pins (whole-file
literal counts, own windows). In `kernel/src/syscall/mod.rs`:
`tcb.arg_block = arg_block;` ×1 and
`tcb.arg_block_len = arg_block_len;` ×1, adjacent at :2207-2208
(the post-commit Ok-arm pair; the carriage locals at
:1922-1923/:1936 are not `.arg_block` stores). In
`kernel/src/sched/scheduler.rs`: exactly one block zero
(`entry_slot.tcb.arg_block = [0; …]`, :3472) and one length
clear (`…arg_block_len = 0;`, :3473), both inside
`deliver_arg_block_at_start`; no other `.arg_block =` exists in
either file. In `kernel/src/sched/tcb.rs` the construction zero
pair (`arg_block: [0; …]` :371, `arg_block_len: 0` :372) occurs
once each, adjacent. Delivery order re-derived by anchor index:
len snapshot (:3451) < block snapshot (:3459) < copy with `?`
< frame seed < block zero < length clear. The proc21 claims
(store pair exactly once in Ok arm, Err arm stores nothing,
seed-before-clear, zero-len legacy path) all recount true.
Pinned by `lane8_wave22_arg_block_store_clear_recount_pin`.

## (4) ESP doc sample — PASS (minor nit)

Independent sample rerun (probe in `/tmp`, deleted after):
rehashed the four staged shared-target payloads under
`/home/leonardo/veridian-os/target` — registry 4,491,552 B
`4b0e95e1…`, llm_agent 5,903,608 B `78e4d060…`, vision_agent
5,270,408 B `d09cfc81…`, dummy.safetensors 1,152 B `155b2f7b…`
— all four byte-identical to `tools/esp-sha256.pin` and to the
doc §3 table prefixes/sizes; archive digest `fbf0f048…` /
15,677,440 B present in doc. Command existence for the §2
recipe rechecked: `cargo`, `python3`, `sha256sum`, `tar`, `cp`,
`mkdir` all resolve; `tools/build-esp.sh` (executable,
`--check-pin` present), `tools/generate_dummy.py` and
`tools/run-phase4-virtio.sh` exist. Runner citations verified:
`build_mode="debug"` at line 8; the three payload `cargo build`
lines under `with_rustflags … -Tagent.ld` at 143-150 (builds at
144/147/150); staging + `build-esp.sh` call at :188.
**Nit (non-blocking):** doc §2 cites "lines 143–150" for
"exactly these four payload builds", but that range covers
only the three cargo builds — `python3 tools/generate_dummy.py`
is at line 165, after the optional virtio block (:152-163).
Recommend the integrator amend the range to "143–150 and 165";
hashes unaffected. Scope: staged artifacts rehashed, not
rebuilt (rebuild evidence is Lane 1 wave-22 / Lane 9 wave-19);
pinned by `lane8_wave22_esp_pin_doc_runner_consistency_pin`.

## (5) Lane 7 sec20 STOP falsification — S1/S2 REQUEST-CHANGES (narrow), S3–S5 PASS

Census rechecked at base: 5 `with_page_table_edit_locked`
closures (`mod.rs:529/:671/:1960/:3432/:3815`) + 4
`lock_page_table_edit()` guards, unchanged. The stated bar
(sec20 audit :887-890): guard-shaped only if the lookup
completes (THREADS released) before the take with the same
snapshot, a single copy, result captured, and **no early
return in the span**. Per item, bodies re-read at base:

- **S1 `SYS_RECV` fastpath (:529) — REQUEST-CHANGES (narrow).**
  Falsified as stated. `thread_tid(sender_idx)` completes
  before the take (scoped `with_tcb_mut` in `helpers.rs:9-11`);
  the closure is exactly one self-copy,
  `write_recv_output(out_ptr, sender_tid, &message, &cap_slots, cap_count)`
  with the result captured; the `return SYS_ERR_IPC_COPYOUT;`
  (:537) sits **after** the closure — post-drop, outside the
  span the bar names. A guard swap (take, copy, `drop`, then
  the same if-let) is behavior-identical, lookup placement
  included. Sec20's own honest scope note concedes the
  take..drop window is sec17-shaped. So "no site qualifies" is
  false for S1 under its stated bar. Remedy is doc-level, not
  code: S1 qualifies formally; migration is zero-gain (the
  window is already a clean single-copy EDIT hold), so
  not migrating remains the right action — the audit should
  say that instead of disqualifying on a post-drop return.
- **S2 `SYS_RECV` blocked-resume (:671) — REQUEST-CHANGES
  (narrow).** Same structure. `sender_tid` lookup completes
  before the take; `COPYOUT_BEGIN` (:660-665) precedes the
  take and `COPYOUT_END` (:688-693) follows the post-drop
  error return (:685) — both trace events are outside the
  span in closure and guard forms alike, so the swap
  preserves the BEGIN/END pairing and the deliberate
  early-return-before-END semantics exactly. Same disposition
  as S1.
- **S3 `SYS_TCB_CONFIGURE` copy-in (:1960) — PASS (STOP holds).**
  `scheduler::with_tcb_mut(caller_idx, …)` opens *inside* the
  EDIT closure (:1961); the caller root is read inside it
  (:1963) and the copy is conditional (:1964-1974) through
  three out-vars (:1957-1959), with three post-drop
  serial+return arms. The proc12 comment (:1940-1945) pins
  this exact EDIT→caller-THREADS span deliberately. A
  pre-take root snapshot changes the pinned span and still
  fails conditionality, captured-result, and early-return on
  three counts.
- **S4 `SYS_CALL` peer copy (:3432) — PASS.** Peer lock inside
  the span (:3433); generation/frame/`rax` checks bail inside
  before any copy (:3435/:3439/:3445); the copy exists only
  under `rx_out_ptr != 0 && rx_vspace != ZERO` (:3449-3464);
  frame writes (:3466-3480) and the Ready publish (:3486)
  commit under the same peer lock per the T5 comments
  (:3400-3401, :3421-3428). Hoisting a snapshot and releasing
  `THREADS[rx_idx]` across the copy loses the stale-peer skip
  (copy-first delivers to a dead or reused root) and splits
  the atomic publish; EDIT alone does not exclude
  `destroy_vspace`, whose scan the held THREADS lock blocks.
  Lock semantics change — fails the bar, no hoist.
- **S5 `SYS_REPLY_RECV` peer copy (:3815) — PASS.** Same
  shape: `with_tcb_mut(tx_idx)` inside (:3816), pre-copy
  bails (:3821/:3824), copy only in the `tx_frame.rax != SYS_CALL`
  sub-branch under `tx_out_ptr != 0` (:3829-3846), frame
  writes in both sub-branches (:3847-3863), Ready publish
  under the same lock (:3867). Same objections as S4, plus
  conditionality on a field read under the peer lock.

Pinned by `lane8_wave22_sec20_s1_s2_window_shape_pin` (census,
lookup-before-take, single-copy/no-lock windows, post-drop
return ×2 file-wide, BEGIN<take<return<END) and
`lane8_wave22_sec20_s3_s4_s5_lock_inside_span_pin` (lock/root/
publish inside each span). Recommended disposition: Lane 7
corrects the sec20 S1/S2 sentences to "qualifies formally, not
migrated (no benefit)"; no production migration is requested
for any site. (The wave-22 `copy_to_user` doc fix itself was
re-read and is accurate: fastpath try-take `syscall.rs:334-337`,
drop after the peer copy, no internal EDIT.)

## Gates run (from `/tmp` via `--manifest-path`, `CARGO_BUILD_JOBS=3`, `CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`, `RUST_MIN_STACK=67108864`)

- `cargo test … lane8_wave22` — 10/10 pass (new pins).
- `cargo test … lane8_` — 222/222 pass.
- ESP probe (python, `/tmp`, deleted): 4/4 staged payload
  hashes match pin + doc table; runner citations checked.

## Scope limits

- Item (1): vmx validator is kernel-private; its no-panic claim
  rests on the pinned source order, with the malformed grid
  executed against the mounted selector sibling. No guest RAM
  load was run (no QEMU).
- Item (2): behavioral corruptions use the public
  `get_node_mut` exactly as the server tests do; no wire-level
  corruption path was constructed (none exists for
  `MockFsNode` fields).
- Item (4): staged artifacts rehashed, not rebuilt this wave.
- Item (5): source inspection + pins only; sec20's migration
  question is socratic — no site was migrated here.
- No production code was changed in this wave (tests/docs
  only). Fixes belong to: Lane 7 (sec20 S1/S2 doc wording),
  Lane 2 wave-23 (`name_as_bytes` guard + flip the
  `should_panic` pin), integrator (ESP §2 line-range nit).
