# AUDIT_SHARED -- w25-audit-shared

Lane: w25-audit-shared (branch `lane/w25-audit-shared`)
Base: `1ad94f093` (origin/wave1-integration tip at fork)
Scope: `shared/src/` -- 20 files, 10_610 loc -- the kernel<->user
trust-boundary crate: ABI structs (component_abi.rs), protocol
contracts (d3/door/console/vb/spawn/assist + d3_session.rs), the boot
handoff (boot_info.rs), device-env records (ddenv.rs, inventory.rs),
pm_pack.rs, slot_layout.rs, r05_vm_policy.rs, sched_gate.rs and
siblings.
Method: hostile cold read of every file, then targeted verification
of every unchecked-index/bounds candidate, slice-from-parts site,
wrap-unsafe arithmetic on wire-derived fields, and discriminant gating.
Prior coverage honored: `docs/audit-shared-1.md` (audit/shared-1 at
tip 43e09855, F-SHARED-1-1..8, verdict 0c/1M/0m/7n) -- every site
re-checked at this tip; no finding re-minted.

## Verdict: 0c / 0M / 2m / 3n

| finding | sev | site | class |
| ------- | --- | ---- | ----- |
| F-SHR-1 | m | assist_contract.rs:528-540, door_contract.rs:272-286, console_contract.rs:220-229, vbridge_contract.rs:295-304 | missing domain validation -- inverted version window binds below the declared floor |
| F-SHR-2 | m | boot_info.rs:200-234 | trust-edge validator under-coverage -- no per-entry span checks |
| F-SHR-3 | n | d3_session.rs:150-153, 169-176 | boundary over-serve + universal clamp vs per-session stage bound |
| F-SHR-4 | n | ddenv.rs:102-153 | wrap-unsafe arithmetic defended only by caller ordering |
| F-SHR-5 | n | ddenv.rs:519-538 | saturating slot arithmetic writes the none-sentinel into live cap fields |

### F-SHR-1 (m) -- inverted client window binds below the floor

`assist_negotiate_version` (shared/src/assist_contract.rs:528-540):

```rust
if client_min == 0 {
    return None;
}
if client_max < ASSIST_VERSION_MIN || client_min > ASSIST_VERSION_MAX {
    return None;
}
```

`door_negotiate_version` (door_contract.rs:272-286), the canonical
helper every door shares:

```rust
if serve_max < client_min || client_max < serve_min {
    return None;
}
```

`console_negotiate_version` (console_contract.rs:220-229) and
`negotiate_version` (vbridge_contract.rs:295-304) carry the same shape.

Defect class: missing domain validation on a wire-derived pair. An
inverted client window `client_min > client_max` is never refused --
it passes the bounds checks whenever the serve window overlaps either
end, and the negotiator then binds `client_max`/`peer_max`, a version
BELOW the client's declared floor. Violated invariant: a negotiated
version must sit inside the client's declared window
`[client_min, client_max]`; an inverted window is malformed input and
must refuse, not downgrade.

Reach is live, not latent: assist serves the [1,2] window, and
`assist_negotiate_version(2, 1) == Some(1)` -- binds v1 for a client
whose declared floor was v2, silently downgrading the session. On
console/vb (serve window [1,1]) and on any door still serving [1,1]
the inverted pair happens to miss both bounds and returns None -- but
door_negotiate_version is the shared helper every door invokes with
its own serve window, so the defect fires the moment any serve window
widens. `spawn_negotiate_version` already carries the refusal
(`if client_min > client_max || ...`, spawn_contract.rs:142, the
F-PMINT-4 heal) -- the shared crate diverges from its own precedent.

Heal sketch: add `client_min > client_max` (resp. `peer_min >
peer_max`) to the refusal condition in each of the four negotiators;
assist keeps its `client_min == 0` gate alongside.

### F-SHR-2 (m) -- BootInfo::is_valid under-validates the handoff

`is_valid` (shared/src/boot_info.rs:200-234) checks magic, the two
count caps, nonzero kernel fields, initrd/initramfs Option-pair
consistency, and -- since F-INIT-1-3 -- the framebuffer raster with
`checked_add`/`checked_mul`:

```rust
self.magic == Self::MAGIC
    && self.memory_map.entry_count <= MAX_MEMORY_MAP_ENTRIES as u32
    && (self.reserved_count as usize) <= self.reserved_ranges.len()
    && self.kernel_size != 0
    ...
```

Defect class: trust-edge validator under-coverage. The validator never
inspects the covered entries it publishes: a `MemoryRegion`'s
`start + size` can wrap the address space, a zero-size region is never
refused, and a `reserved_ranges[i]` pair on the `reserved_count`
prefix can be inverted (`end <= start`) -- `add_reserved`'s
`end > start` guard (boot_info.rs:179-187) only holds on the writer
path, so a corrupt-but-magic-valid post-fill handoff publishes
wrapping/inverted/empty spans. `regions()` (boot_info.rs:76-80)
clamps the count but ships the entries raw to the PMM. Violated
invariant: the trust-edge validator performs every bound/field
consistency check the frozen layout can express -- the span checks are
expressible and absent. (Discriminant gating on `kind`/`pixel_format`
stays deferred under F-SHARED-1-5's documented raw-layout disposition:
a foreign-written enum field cannot be inspected without already being
UB -- that is a layout-robustness question, not a missing check.)

Heal sketch: inside `is_valid`, walk `self.memory_map.entries[..count]`
asserting `r.size != 0 && r.start.checked_add(r.size).is_some()`, and
walk `self.reserved_ranges[..reserved_count]` asserting `end > start`.

### F-SHR-3 (n) -- d3_session pull serves past the armed length

`pull_next` (shared/src/d3_session.rs:169-176) advances
`s.pull_off += 8` under the guard `pull_off < pull_len`, and the serve
side slices `stage[off..off+8]` (comment at :147-149). On a
non-8-aligned `pull_len` the last NEXT serves up to 7 bytes past the
armed length -- stale stage bytes onto the wire.

`arm_pull` (d3_session.rs:150-153) clamps `len.min(D3_BULK_MAX)` =
4096 regardless of the session's own stage bound; READ sessions stage
at `D3_VFS_SESS_STAGE` = 512. An arm above the real stage leaves
`pull_len > stage.len()` and the serve slice panics on the provider
bug the clamp was meant to absorb. The in-table comment claims the
`pull_len <= stage.len()` convention was moved into the table so it
"can never be violated" -- true only when `stage.len() ==
D3_BULK_MAX`.

Heal sketch: clamp at the session's own stage bound (pass the bound
into arm_pull or look it up from the op class), and bound the served
word at `pull_len` -- `stage[off..min(off + 8, pull_len)]` or a
partial-word serve.

### F-SHR-4 (n) -- ddenv chunk helpers rely on caller ordering

`window_chunk_count` (shared/src/ddenv.rs:117-126) computes
`iomem_chunk_size_bits(phys + cursor, len - cursor)` -- `phys +
cursor` is an unchecked add on a record-derived span.
`iomem_chunk_size_bits` (ddenv.rs:102-112) tests 1GiB/2MiB/4KiB
alignment and silently falls through to 4KiB chunks on a
non-4KiB-aligned `phys`.

Inside this crate every caller is safe because `mint_precondition`
(ddenv.rs:189-215) runs `window_mintable` (`phys % 4096 == 0 &&
len % 4096 == 0 && phys.checked_add(len).is_some()`, :173-175) before
any chunk walk. But the helpers are `pub` on the trust-boundary crate:
a caller feeding raw record spans straight to `window_chunk_count` or
`device_window_len` (ddenv.rs:139-153) skips the guard entirely --
wrap gives a wrong count, mis-alignment mints chunks the A-38-1 plan
never covers, and `mints`/`chunk_count` accounting diverges from the
real mint walk. The guard lives in the callers' ordering, not in the
contract.

Heal sketch: have `window_chunk_count` refuse (return 0 / assert)
spans `window_mintable` would reject, or check `phys +
cursor`/`phys % 4096` internally; or make `device_window_len` invoke
the precondition itself.

### F-SHR-5 (n) -- corroborate's saturating slot run aliases the none-sentinel

`corroborate` (shared/src/ddenv.rs:~485-538) numbers the slot run with
`slot = slot.saturating_add(chunk_count)` / `saturating_add(1)` and
writes the u16 `cap_slot`, `dma_authority_slot`, `handle_slot`
fields directly. At saturation the written value is `0xFFFF` ==
`DDENV_SLOT_NONE` (:52): a slot run crossing the u16 ceiling silently
writes the none-sentinel into live cap fields -- or, one step earlier,
aliases two distinct caps onto a single index. `resolve` sizes the
window with `device_window_len`, but nothing in the crate bounds
`base_slot`'s own headroom, so the saturation path is reachable from
a kernel-emitted page. The F-SHARED-1-7 heal removed the wrap but kept
the silent-sentinel path; a slot run should refuse (checked_add +
bail, or resolve fails the record), not saturate into the sentinel.

## Honest negatives -- audited and NOT found

- No `unsafe`, no `transmute`, anywhere in the crate -- no
  deserialize-by-transmute decode path exists on the boundary.
- `ComponentRole`/manifest decode is by position, not by wire
  discriminant (kernel/src/component/collection.rs:110-112 assigns
  RootTask/Service from the root index).
- F-SHARED-1-1 stays healed: `LAPSE_BAND_FLOOR =
  SYS_ERR_NOTIFICATION_UNBADGED` (u64::MAX - 27) sits below
  `SYS_ERR_IPC_CANCELLED` (MAX - 19).
- F-SHARED-1-6/1-7 stay healed: `corroborate` clamps `mmio_n`/`irq_n`
  to the array bounds before slicing; the slot run saturates rather
  than wraps (see F-SHR-5 for the residue).
- F-SHARED-1-8 stays healed: `assist_negotiate_version` refuses
  `client_min == 0`.
- `spawn_negotiate_version` carries the inverted-window refusal
  (F-PMINT-4) -- F-SHR-1 is the divergence, not the rule.
- `spawn_entry_pack`/`spawn_entry_decode`: >=32-byte refusal,
  printable-ASCII `0x20..=0x7e` only, in-field NUL position = length,
  clean tail required.
- `InventoryPage::resolve`: fail-closed `dropped_*` accounting, count
  clamps before every slice, `mint_precondition` gate before the
  Device arm.
- `DdenvArgs::arg`/`env`: `i >= argc/envc` gate before indexing.
- `d3_wire_name_ok`: NUL-padding, control/separator/whitespace
  refusal, per-word sentinel alphabet check.
- `vbridge`/`door` frame codecs: magic + length bound + op tables
  gated; `assist_toolcall` gates are depth-bounded (`depth != 0`
  refuses nested substitution) and budget-bounded (`TOOL_TAG_*`,
  `SCRIPT_*` caps, `clen > stage.len()` refuse before copy).
- `sched_gate`: bounded indices, guarded division.

## Record surfaces

- Pin: `kernel/tests/r01a-host/src/r_audit_shared.rs` (14 tests: 9
  green + 5 armed-RED `defect_*` asserting healed-form literals).
- Ledger: `docs/tracku/AUDIT_FINDINGS.md` -- `### w25-audit-shared
  findings` + 5 rows `| F-SHR-N | sev | ... | fix lane pending |
  OPEN |`.
- TRACK-U: +1 END row `| w25-audit-shared |`.
- lib.rs x3: sorted MODS `"r_audit_shared"` + pair-adjacent ROWS
  `"| w25-audit-shared |"` + END `pub mod r_audit_shared;` + lane
  comment.
- .gitignore: `!kernel/logs/w25-audit-shared/**/*.{log,txt}` + two
  unbraced twins + `!kernel/logs/solo-integration/w25-audit-shared.cmd.txt`.
- Evidence: `kernel/logs/w25-audit-shared/{census,sites,suite,fmt,
  us-ascii,markers}.txt`; sidecar
  `kernel/logs/solo-integration/w25-audit-shared.cmd.txt`.
- Host gate: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<clone> CARGO_TARGET_DIR=/tmp/cargo-target-<you>
  cargo test --manifest-path <clone>/kernel/tests/r01a-host/Cargo.toml
  --lib r_audit_shared` (9 green + 5 expected-red defect_* pins).

## Corrective addendum (corr-w25-shared)

| id | status | closure |
| --- | --- | --- |
| F-SHR-1 | CLOSED | `client_min > client_max` (resp. `peer_min > peer_max`) refusal landed on all four negotiators -- assist_contract.rs:535, door_contract.rs:281, console_contract.rs:224, vbridge_contract.rs:299 -- the F-PMINT-4 `spawn_negotiate_version` gate verbatim; `assist_negotiate_version(2, 1)` is now `None`. |
| F-SHR-2 | CLOSED | `BootInfo::is_valid` walks the covered entries: `memory_map.entries[..entry_count].iter().all(|r| r.size != 0 && r.start.checked_add(r.size).is_some())` + `reserved_ranges[..reserved_count].iter().all(|&(start, end)| end > start)` at boot_info.rs:242-247. |
| F-SHR-3 | CLOSED | `pull_next` advances `pull_off += 8.min(pull_len - pull_off)` (lands exactly on pull_len; partial tail word, never stale bytes); `arm_pull` clamps `len.min(s.pull_stage)` to the new per-session `pull_stage` field (default `D3_BULK_MAX`, the provider's real stage bound -- a smaller-stage provider lowers it at bind). |
| F-SHR-4 | CLOSED | `iomem_chunk_size_bits` asserts `phys % 4096 == 0` (panic refusal, never a mis-chunked floor); `window_chunk_count` runs `phys.checked_add(cursor)` + `cursor.checked_add(1u64 << bits)` -- both walks refuse the wrap. |
| F-SHR-5 | CLOSED | `corroborate`'s slot run is `checked_add`-guarded end to end with `slot == DDENV_SLOT_NONE` refused before every write; a run crossing the ceiling bails refuse-whole (zeroed counts), never saturates into the sentinel. |

Defect pins: `defect_negotiate_inverted_window`, `defect_bootinfo_region_span`, `defect_d3_pull_stage_bound`, `defect_ddenv_chunk_guard`, `defect_ddenv_slot_sentinel` in `kernel/tests/r01a-host/src/r_audit_shared.rs` all flip GREEN via real literals (never weakened). Eight sibling pins whose needles named the healed-away literals carry sanctioned `Re-aim (corr-w25-shared)` re-anchors: r_d3_corr, r_d3_audit1, r_vfs_audit1, r_audit_vfssrv (the `D3_BULK_MAX` arm literal) and r_shared_corr, r_shared_audit1, r38_rev, r_m38_2 (the saturating slot run).
