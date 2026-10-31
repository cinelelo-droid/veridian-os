# audit-shared-1 — external audit of `shared/` (the wire crate)

**Lane**: `audit/shared-1` off `hoplite/parion-f1e092d0` tip `43e09855`
(merge g19: assistant memsearch verb).
**Cycle**: the 27th dedicated external audit cycle — every prior cycle
crossed `shared/` but never cycled it.
**Scope**: `shared/src/` — the whole crate (12 modules): the syscall ABI
(`syscall_abi.rs` — 80 door numbers + 19 `SYS_ERR_*` codes + every
`pub const` the kernel's twin carries), the assist wire
(`assist_contract.rs`, `assist_toolcall.rs` — `TOOL_VERBS`,
`TOOL_RUN_VERBS`, the parse tables every G/U lane mints against), the
contract codecs (`spawn_contract.rs`, `console_contract.rs`,
`d3_contract.rs`, `d3_session.rs`, `vbridge_contract.rs`), the boot
handoff (`boot_info.rs`), device-env (`ddenv.rs`), inventory
(`inventory.rs`), slot layout (`slot_layout.rs`), sched gate
(`sched_gate.rs`), and the g3 contract (`g3_contract.rs`).

**Verdict**: `findings-filed` — **0c/1M/0m/7n** (8 findings).

| class | count |
|---|---|
| critical | 0 |
| major | 1 (F-SHARED-1-1) |
| minor | 0 |
| notes | 7 (F-SHARED-1-2 .. F-SHARED-1-8) |

## Adversary

The wire's peer is the model's own output (assist grammar) and every
spawned server (D3/CONSOLE/SPAWN/VB frame space) — all peer-controlled
bytes. Every caller that feeds a shared parse table or decodes a reply
word is a hostile-input source. For constants, the adversary is drift:
a literal whose semantic claim diverged from the kernel's twin or the
dispatch table mints the wrong refusal silently.

## Method

Adversarial+fidelity: each claim cites file:line + code shape; every
MAJ shows reach (which caller supplies the hostile input). Censuses
(door parity, error alphabet, verb alphabet, twin-const parity) are
derived live from `shared/` and `kernel/src/` and pinned verbatim in
`kernel/tests/r01a-host/src/r_shared_audit1.rs` at `lib.rs` END —
drift fails the host suite. Closed classes from the last 26 cycles were
checked before filing (the USER_SPACE_LIMIT literal class is CLOSED
since a-lo-corr; the frame-mapping/vspace classes are mem-cycle
territory — neither re-filed).

## Filed-class index cross-check

`docs/audits/` + the per-cycle reports re-read for the classes that
could overlap this surface: F-D3-A-2 (lapse band, filed minor at
`AUDIT-REPORT-D3-SESSION-1.md`) was the band-widening fix for
peer-death reach — F-SHARED-1-1 carries new reach (ordinary
`SYS_TCB_SUSPEND`) and is filed as the same class with new reach.
F-BOOT-1-10 (BootInfo repr discipline) was deferred pending the
bootloader handshake — F-SHARED-1-5 records the remaining repr(Rust)
sub-layout risk without re-filing the deferred class.

## Census results (verified, then pinned)

- **Door numbers**: `shared/src/syscall_abi.rs` declares doors `0..=79`
  contiguous. The kernel's dispatch (`kernel/src/syscall/mod.rs`) arms
  74 names — `0..=66` plus `70..=77` — and routes `67..=69` to a typed
  `SYS_ERR_DMA_UNSUPPORTED` arm (:6624-6631) and `72`, `78`, `79` to
  the `_` tail (:6745-6748 → `u64::MAX`). Six deliberate dual names
  (`DEVICE_RESERVED_71 == VCPU_REGS`, `_73 == GMEM_MAP_RANGE`,
  `_74 == GMEM_MAP_IOMEM`, `_75 == DEVICE_CFG`, `_76 == VCPU_KICK`,
  `_77 == INTERRUPT_MSI_BIND`) — the reserve rename convention, all
  literal-equal. No number is reused or shadowed.
- **Error alphabet**: 19 `SYS_ERR_*` codes contiguous
  `u64::MAX-1` (`IPC_TIMEOUT`) .. `u64::MAX-19` (`IPC_CANCELLED`)
  (syscall_abi.rs:466-529) plus the generic `u64::MAX` sentinel —
  strictly descending, no reuse, no gap. The kernel twin
  (`kernel/src/syscall/abi.rs`) carries 167 `pub const` — all inside
  shared's 219 with identical literals (strict subset, zero mismatch);
  the 52 shared-only names are the userland-facing half.
- **Verb alphabets**: `TOOL_VERBS` (assist_toolcall.rs:260) — 16 verbs
  `["ls","cat","lookup","ps","status","write","df","find","grep","wc",
  "head","tail","stat","file","mem","memsearch"]`;
  `TOOL_RUN_VERBS` (:277) — 9 run-side verbs; exactly `"write"` is
  shared between the two alphabets (deliberate — the write verb is both
  read-returning and run-gated). `userland_rt/src/toolcall.rs` exec
  arms all 16 `ToolCall` variants + `Run`/`Confirm` → typed
  `confirm-required` refusal; the conformance alphabet-tail
  (`conformance/assist/src/cases.rs`) matches member-for-member.
- **Encode/decode symmetry**: every codec round-trips — `spawn_reply`
  `class | payload<<32` / `spawn_reply_split` `&0xffff_ffff`/`>>32`
  (spawn_contract.rs:199-206); `console_reply`/`console_reply_split`
  (u32 payload); `d3_vfs_err`/`d3_vfs_err_code`/`d3_vfs_is_err`/
  `d3_vfs_err_reply` and `d3_vfs_val`/`d3_vfs_val_payload`; the 16-byte
  LE `VbHeader{len,class,op,tag}` `encode_header`/`decode_header`
  (magic checked inside decode, `VB_ERR_MALFORMED`/`VB_ERR_OVERSIZE`
  typed, never a panic); `assist_negotiate_version` max-of-intersection
  (`(0,9)→Some(2)`, `(1,1)→Some(1)`). No width asymmetries.
- **Op bands**: D3 `0x30..=0x4A` (21 ops), ASSIST `0x50..=0x5e`,
  CONSOLE `0x60..=0x68`, SPAWN `0x70..=0x7A` — pairwise disjoint, and
  `console_op_known` is request-only (replies refused as unknown).
- **Bound literals**: `TOOL_TAG_*`, `TOOL_BUDGET`, `TOOL_*_MAX`,
  `MEMSEARCH_*_MAX` — all `usize` literals consistent; zero `unsafe`
  tokens anywhere in `shared/`.
- **Generation discipline**: `(root, generation)` is consistent —
  `claim_generation: u32` in `ownership.rs`/`ddenv.rs`; `NEXT_TID`/
  `NEXT_GENERATION` `fetch_add(1, Relaxed)` in `tcb.rs`:470,:481 —
  monotonic, never recycled. No door carries a truncated generation.

## F-SHARED-1-1 (major) — `SYS_ERR_IPC_CANCELLED` lands below the lapse-band floor

The lapse classifier's floor is `SYS_ERR_MSI_KIND_ABSENT`
(`u64::MAX-18`, shared/src/syscall_abi.rs:522) — at all four pull-word
sites a word `>=` the floor is `Lapsed`, else `Data`:

- `userland_rt/src/lib.rs:465` (`d3_pull_word`) and :479
  (`spawn_pull_word`) — `if w >= SYS_ERR_MSI_KIND_ABSENT {`
- `vfs_server/src/main.rs:912` — `w == D3_OP_DONE || w == D3_OP_ERR
  || w >= SYS_ERR_MSI_KIND_ABSENT`
- `conformance/fuzz/src/harness/d3_wire.rs:106` — `w >=
  crate::syscall_abi::SYS_ERR_MSI_KIND_ABSENT`

`SYS_ERR_IPC_CANCELLED = u64::MAX - 19` (syscall_abi.rs:529) was minted
AFTER the band was drawn (the F-D3-A-2 widening stopped at the MSI
codes) and sits **below** the floor: it classifies `PullWord::Data` and
lands in the staged window — a typed kernel refusal is silently
re-interpreted as a data payload by every pull path.

**Reach** (ordinary capability, no privilege): `SYS_TCB_SUSPEND` on an
ordinary TCB cap → `suspend_thread` sets `ipc_wait_cancelled`
(`kernel/src/sched/tcb.rs:284`) → the resumed blocking syscall arm
returns `SYS_ERR_IPC_CANCELLED` (~15 emit sites, e.g.
`kernel/src/syscall/mod.rs:652` `if ipc_wait_cancelled() { return
SYS_ERR_IPC_CANCELLED; }`) → the user-side pull classifies the refusal
as a staged data word. The adversary holding the victim's TCB cap
steers refusal→data across every D3/SPAWN pull site; the staged word
is then consumed where a lapse was expected — silent divergence of the
wire class. Same class as F-D3-A-2 (band floor incomplete), new
adversary-steerable reach → filed, not re-filed.

## Notes (F-SHARED-1-2 .. F-SHARED-1-8)

- **F-SHARED-1-2** — reserved doors refuse untyped: `72`/`78`/`79`
  fall to the `_` tail → `u64::MAX` (mod.rs:6745-6748) while `67..=69`
  get the typed `SYS_ERR_DMA_UNSUPPORTED` arm (:6624-6631). Same
  semantic claim ("declared but not implemented"), two refusal shapes —
  a caller distinguishing typed refusals mis-reads `_`-armed reserves.
- **F-SHARED-1-3** — stale comment, `console_contract.rs:116`: "D3
  ends at 0x43" — D3's v2 band reaches `0x4A` (`D3_VFS_READ_BULK`).
  Comment-only, but it is the band-disjointness claim a future op
  allocation will read.
- **F-SHARED-1-4** — duplicated constant families: `CSPACE_*_SLOT` in
  `syscall_abi.rs` vs `BOOTSTRAP_ROOT_*` in `slot_layout.rs` carry the
  same bootstrap slot literals under two names — value-equal today,
  driftable tomorrow (each family is independently edited).
- **F-SHARED-1-5** — `BootInfo` is `repr(C)` but carries repr(Rust)
  `Option<FramebufferInfo>` / `Option<u64>` sub-layouts — layout is
  same-toolchain consistent (F-BOOT-1-10's deferred handshake), so the
  ABI is honest *as generated*; the residual risk is a foreign writer
  (a future C bootloader) obeying only the `repr(C)` outer claim.
- **F-SHARED-1-6** — `ddenv.rs:327`/`344` slice
  `rec.mmio[..rec.mmio_count]` / `rec.irq_lines[..rec.irq_count]`
  unclamped — panic if count exceeds 4/2; `inventory.rs:269` clamps the
  same record class with `.min(INVENTORY_MAX_MMIO)`. The parse is
  inconsistent with its sibling and panic-exposed on record count.
- **F-SHARED-1-7** — `ddenv.rs:342` `slot =
  slot.saturating_add(chunk_count)` then `slot += 1` (:350/:354) — a
  `u16` slot at `u16::MAX` wraps on the `+=` after the saturating add
  saturated. Edge-only; the record stream would have to exhaust the
  slot space first.
- **F-SHARED-1-8** — `assist_negotiate_version` accepts `0` as a
  client minimum (`(0,9)→Some(2)`): a client claiming support "from 0"
  negotiates the highest mutual version — benign (the window is
  clamped to `[1,ASSIST_VERSION]`) but the `0`-as-min input is never
  validated, so a malformed hello can negotiate without ever declaring
  a real floor.

## Pins

`kernel/tests/r01a-host/src/r_shared_audit1.rs` at `lib.rs` END — the
censuses as live code-verbatim pins: door parity (74 armed + typed vs
untyped reserves + dual-name equality + sorted-no-dup), error alphabet
contiguity, twin-const parity (kernel ⊆ shared, literal-equal), verb
alphabet membership + exec-arm census, marshal round-trips, bound
literals, op-band disjointness, zero-unsafe census, BootInfo/generation
anchors, and the F-SHARED-1-1 floor arithmetic + four site needles +
kernel emit-arm census. Prior-lane pins re-aimed at equal-or-greater
where the tree moved (`// Re-aim (audit-shared-1):` markers): 14
`SUCCESSORS` unions +1 member, 15 last-mod disjunctions + arm,
`r_llm_audit1` `LAST_OK` +1, three ledger last-row pins admit
`| audit-shared-1 |`, and the per-file size tables renumbered.

## Gates

- host suite from `/tmp`: `RUST_MIN_STACK=16777216 cargo test
  --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — green.
- `tools/check-abi-freeze.sh` — PASS (pins move zero kernel/src bytes).
- `cargo check -p veridian-kernel` (default + `--features pci-program`)
  — clean.
