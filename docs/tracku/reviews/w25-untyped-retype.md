# w25-untyped-retype -- untyped retype + object creation audit (records only)

Lane `w25-audit-untyped-retype` at wave1/integration merge base
`7a7fc467e`. Companion audit doc: `docs/audits/AUDIT-UNTYPED-RETYPE-W1.md`
(funnel map, focus-area analysis, coverage windows). Pin module:
`kernel/tests/r01a-host/src/r_audit_untyped_retype.rs`. Scope: the
`SYS_RETYPE` door, `cap/space.rs::retype_into_slot` funnel,
`cap/untyped.rs` watermark carve, `retype_alloc`, CDT edge creation,
the free-side peers (`free_untyped_object`, `free_frame_object`,
`cap_owns_phys`, `has_live_child_with_parent`), `cap/cdt.rs`
(retype-side only), `cap/mod.rs` doors, `syscall/helpers.rs`,
`cap/cnode.rs` pool, `cap/capability.rs` rights, `mm/pmm.rs`
alloc/free, and `MmioWindow`.

## Coverage table

| set | files | lines |
|---|---|---|
| `kernel/src/cap/untyped.rs` | 1 | 263 |
| `kernel/src/cap/cdt.rs` | 1 | 532 |
| `kernel/src/cap/mod.rs` | 1 | 178 |
| `kernel/src/cap/cnode.rs` | 1 | 248 |
| `kernel/src/cap/capability.rs` | 1 | 685 |
| `kernel/src/syscall/helpers.rs` | 1 | 658 |
| `kernel/src/mm/pmm.rs` | 1 | 1,246 |
| `kernel/src/cap/space.rs` (windows :95-344/:2199-2551/:2723-3353/:5786-5941/:14576-14603/:14697-14731/:15787-15914/:16514-16655) | 1 | 1,723 |
| `kernel/src/syscall/mod.rs` (windows :1803-1864/:1898-2010/:6561-6700) | 1 | 315 |
| `kernel/src/platform/device_tree.rs` (:100-160) | 1 | 61 |
| **total** | **10** | **5,909** |

## Lexical totals (recounted live at the pin point)

Needle counts over the joined scope text (whole files + enumerated
windows).

| needle | count |
|---|---|
| **lines** | **5909** |
| `retype` | 81 |
| `watermark` | 47 |
| `write_bytes` | 2 |
| `zero` | 17 |
| `zeroed` | 1 |
| `unsafe {` | 21 |
| `.expect(` | 17 |
| `.unwrap()` | 10 |
| `panic!` | 0 |
| `unreachable!` | 1 |
| `checked_add` | 19 |
| `saturating_` | 4 |
| ` as u64` | 23 |
| `size_bits` | 88 |
| `cdt_node` | 27 |
| `ParentRef` | 15 |
| `phys_base` | 19 |
| `in_usable` | 5 |
| `generation` | 147 |
| `revoke` | 41 |
| `CAP_SPACE` | 19 |
| `PhysAddr` | 45 |
| `provenance` | 10 |
| `alloc_` | 65 |
| `Err(` | 131 |
| `Ok(` | 69 |
| `let ` | 402 |

## Findings

| id | sev | verdict class | site | shape |
|---|---|---|---|---|
| F-UR-1 | M | CONFIRMED | untyped.rs:161-209 + space.rs:3327-3338 + syscall/mod.rs:1898-2010 vs :6664-6673 | Carved physical ranges reach userspace unscrubbed. `untyped.retype` is pure accounting (`write_bytes` count in untyped.rs = 0); `retype_alloc` mints `FrameObject{phys_base, ..}` bare; `SYS_FRAME_MAP` installs PTEs on `frame_obj.phys_base()` with no zero. PMM `allocate`/`free` (`pmm.rs:888-1046`) scrub nothing, and `free_untyped_object`/`free_frame_object` return ranges dirty. A domain holding any untyped cap retypes a Frame and maps live stale contents -- recycled pages of prior domains, freed untyped ranges, boot residue. The hazard class is known: `SYS_VSPACE_MAP_ANON` zeroes `write_bytes(frame_ptr, 0, PAGE_SIZE)` at :6664-6673 citing "PMM hands out recycled frames whose stale contents would otherwise leak" (F-22-13). Retype is the unpatched sibling. |
| F-UR-2 | m | CONFIRMED | space.rs:202-210 + :2222 | The per-domain bound is the untyped byte budget, but every object lands in the single global `CAP_SPACE` registries (`MAX_REGISTRY_ENDPOINTS/NOTIFICATIONS/CNODES/TCBS = 256`, `FRAMES = 12288`). Filling the endpoint table costs 256 x 64 B = 16 KiB of untyped budget; the bootstrap untyped (4 MiB, installed on every root profile at :2829 before the Minimal return) trivially exhausts it -> `Err("capability space table full")` for every domain until the offender's caps die. Registry objects are phantom-phys: the untyped accounting double-tracks a resource the objects never occupy while the real scarce resource (global slots) has no per-domain quota. |
| F-UR-3 | n | CONFIRMED | space.rs:3091 | The non-IoMem refusal reads `"Non-RAM/Reserved memory can only be retyped to normal kernel objects"` -- it fires when a normal object over non-RAM is REFUSED, i.e. the sentence states the permission backwards (non-RAM admits IoMem only; normal objects require usable RAM). Diagnostic-only. |
| F-UR-4 | n | CONFIRMED mechanism / CONDITIONAL trigger | space.rs:2896-2976 | Two foreign untypeds are minted with no cross-overlap check: slot-20 takes the first non-Usable region's `[start, +4KiB)` (:2904-2927) and slot-21 takes `[fb_base, +2^floor(log2 fb_size))` (:2950-2976). If the framebuffer lies inside the slot-20 window (UEFI-map conditional; also the `0xFEC00000` fallback can coincide), two independent watermarks carve the same phys page -- two live IoMem caps on identical MMIO, double device-page ownership. `MmioWindow::overlaps` (:156-160) arbitrates declared-device windows only, not untyped-vs-untyped. Reachable by SystemManager-profile roots only. |
| F-UR-5 | n | CONFIRMED (dead-flexibility) | untyped.rs:108-110 | `UntypedMemory::new` records `order = size_bits.saturating_sub(12)`. A future caller using `new` on a PMM block whose true order differs poisons `free_untyped_object`'s `PmmOwned` arm: `PMM.free(base, wrong_order)` returns NotOwned/Parked -> the untyped goes to `untypeds_pinned` (bounded, visible leak). Today only self-test callers (`:236-255`) -- `new_owned`/`new_foreign` carry the real order/provenance. |
| F-UR-6 | n | CONFIRMED / CONDITIONAL design note | space.rs:2896-2946 | The slot-20 foreign untyped covers whatever the firmware lists as the first non-Usable region; when none exists the fallback pins `0xFEC00000` (legacy LAPIC base) verbatim. Undeclared-foreign minting (INV-DD-12) then hands the SystemManager root IoMem caps over kernel-local MMIO (LAPIC/HPET/IOAPIC when they fall inside the window) -- a privileged-root design choice, recorded; only the declared-device arm consults `ownership::owner_of`. |
| F-UR-7 | n | CONFIRMED | space.rs:171-173 | `MAX_RETYPE_COVERED_DEVICES` is documented "a retype IoMem window is always exactly one 4 KiB page (size_bits=12, count=1)" -- stale since the validator admits `{12,21,30}` (:2782-2786): a single retype IoMem window can cover up to 8 declared devices across up to 1 GiB. Comment-only drift. |

**Verdict: 0C/1M/1m/5n**

## Finding details

### F-UR-1 (M, CONFIRMED) -- unscrubbed carved phys reaches userspace

Evidence chain (all sites at the pin point):
- `untyped.rs:200-201` -- `phys_base = base + aligned_watermark`;
  `watermark += total_size`. Accounting only; the file's `write_bytes`
  count is 0.
- `space.rs:3327-3338` -- `CapType::Frame` arm mints
  `FrameObject { phys_base, size_bits, owner_cspace_root, mappings, dma_ref_count: 0, pmm_order: None }`
  with no scrub of the range.
- `syscall/mod.rs:1898-2010` -- `SYS_FRAME_MAP` calls
  `map_page`/`map_huge_page` on `frame_obj.phys_base()`; the window's
  `write_bytes` count is 0.
- `pmm.rs:888-1046` -- buddy `allocate` and `free` contain no scrubbing
  (only the `0xFF` alloc-map bitmap init at :856).
- `space.rs:15794-15845` -- `free_untyped_object` returns the PMM range
  unscrubbed; `:15903-15914` same for frames on the `ParentRef::None`
  arm.
- Control: `syscall/mod.rs:6664-6673` -- `SYS_VSPACE_MAP_ANON` does
  `write_bytes(frame_ptr, 0, PAGE_SIZE)` with the F-22-13 comment
  ("anonymous frames must be zeroed before mapping -- PMM hands out
  recycled frames whose stale contents would otherwise leak").

Failure sequence: (1) domain A's frames or untyped ranges are freed to
the PMM dirty (teardown, revoke paths); (2) the PMM allocates that
range as domain B's bootstrap or agent-pool untyped; (3) B calls
`SYS_RETYPE` Frame -> bare `phys_base`; (4) B calls `SYS_FRAME_MAP` ->
a live PTE on the dirty page; (5) B reads whatever the range last held
-- prior-domain user pages, freed kernel allocations, boot residue. The
same gap applies on the gmem install direction (`space.rs:7670+`),
where a carved frame's stale contents become guest RAM legs.

Confidence: high -- every hop verified on the static read; the only
assumption is that PMM-recycled memory is interesting, which the
kernel's own MAP_ANON comment states verbatim. seL4's reference
implementation scrubs untyped regions at retype for this exact reason.

### F-UR-2 (m, CONFIRMED) -- shared global registry exhaustion

The untyped cap's `size_bits` bounds BYTES carved; the objects' real
scarce resource is the shared registry slot. Costs at the pin point:
Endpoint 64 B/slot x 256 = 16 KiB; Notification 64 B x 256 = 16 KiB;
Tcb 2 KiB x 256 = 512 KiB; CNode up to 4 KiB x 256 = 1 MiB. A single
4 MiB bootstrap untyped can exhaust the endpoint, notification, TCB,
and CNode tables simultaneously with >2 MiB of budget to spare. On
table-full, `alloc_object` returns `"capability space table full"`
(:2222) and `abort_retype` restores the watermark -- the attacker loses
nothing by trying, and every other domain's object creation fails until
the offender is torn down. Cross-domain availability hit, bounded and
revocation-recoverable; confidence high (mechanism is a shared static
table, verified at :997-1010 + :202-210).

### F-UR-3 (n, CONFIRMED) -- inverted refusal message

space.rs:3089-3093: the else-arm refuses non-IoMem retypes over
non-usable ranges with a message that reads as if non-RAM were
reserved for normal objects -- the guard does the opposite
(IoMem-only over non-RAM, normal-only over RAM). Wrong words, right
check.

### F-UR-4 (n, conditional) -- foreign untyped overlap

`create_root_cspace` mints foreign untypeds at slots 20/21 from two
independent sources (first non-Usable region, fb window) with no
`MmioWindow::overlaps`-style check between them. If the fb is nested in
the slot-20 region's first page (or the `0xFEC00000` fallback overlaps
it), both untypeds can mint IoMem caps over the same phys page from
independent watermarks -- the carve-side disjointness argument
("monotone watermark => no overlap") holds only WITHIN one untyped.
Conditional on firmware map layout; reachable only by SystemManager
roots (slots 20/21 exist past the Minimal early-return).

### F-UR-5 (n, CONFIRMED) -- `new()` order guess

`untyped.rs:108-110` derives `order = size_bits.saturating_sub(12)`.
The `PmmOwned` free arm trusts the recorded order
(`PMM.free(base, order)` :15845); a wrong-order record degrades the
free into a PMM refusal and a bounded pinned leak. Self-test callers
only today; recorded as dead-flexibility hazard.

### F-UR-6 (n, conditional) -- undeclared foreign reaches kernel MMIO

The slot-20 arm maps whatever the firmware lists first; the fallback
pins `0xFEC00000` -- the legacy LAPIC -- verbatim. INV-DD-12 minting
then hands the SystemManager root a retypeable cap over kernel-owned
interrupt-controller space. Sanctioned-but-recorded: only the
declared-device path consults `ownership::owner_of`; undeclared foreign
ranges have no owner check. Conditional on which window the map yields.

### F-UR-7 (n, CONFIRMED) -- stale covered-devices comment

`space.rs:171-173` still documents the IoMem window as "always exactly
one 4 KiB page (size_bits=12, count=1)" while `validate_retype_request`
admits `{12,21,30}` -- a 1 GiB window covering up to 8 devices passes
the same arm. The bound is still fail-closed; the comment is stale.

## Checked-and-clean surfaces

- **Watermark atomicity** -- `pre_watermark` :3104 + `abort_retype`
  :3243-3257 on all five post-carve Err arms; no leaked skip, no
  overlap (monotone watermark).
- **Type discrimination** -- six-type whitelist; kernel-only classes
  unreachable; IoMem-vs-usable disjointness via full-containment
  `is_address_in_usable_ram`.
- **Revocation interplay** -- one `CAP_SPACE` hold serializes retype vs
  revoke; `is_valid_at` on the source edge; derived edges cascade.
- **CDT edge ordering** -- stamped pre-insert; minted-edge rollback in
  `insert_cap_slot`; caller-side `revoke` on derived edges.
- **Lifetime** -- `ParentRef` generation-exact pin;
  `has_live_child_with_parent` blocks the untyped's free until products
  die.
- **Door bounds** -- every parameter re-derived from the cap record or
  whitelisted; dest index confined to the caller's own root cnode.

## Honest negatives (mechanisms that did not close)

- Misaligned-huge-frame boundary escape -- PMM blocks are
  buddy-aligned to their order and `map_huge_page` refuses non-2 MiB
  phys at `vmm.rs:1116`. Withdrawn.
- Registry-full leak after watermark moved -- `abort_retype` restores
  the watermark and clears the orphan. Withdrawn (that arm is the
  F-CNODE-1-3 heal).
- Edge for a failed init -- objects are built complete before the
  derive runs. Withdrawn.
- `count > 1` multi-carve arithmetic -- the validator pins `count=1`
  for every admitted type; `untyped.retype`'s multi-count path is dead
  code but sound. Withdrawn.
- `is_address_in_usable_ram` without `BOOT_INFO` fails closed for
  non-IoMem retypes, and foreign untypeds cannot be minted without the
  map -- the no-map adversary path is unreachable. Withdrawn.
- `MmioWindow::new` failure arm unreachable from retype (carves are
  always page-aligned multiples >= 4 KiB). Defensive dead arm, not a
  defect.
- Phantom-phys budget for registry objects (Endpoint/Notification/
  CNode/Tcb carve bytes they never occupy) -- folded into F-UR-2's
  framing as the accounting asymmetry, not an independent bug.

## Self-audit (12 random verdicts re-verified)

Re-derived cells at the pin point: (1) six-type whitelist exact;
(2) `count=1` enforcement on all six; (3) abort coverage on all five
post-carve arms; (4) `is_valid_at` source-edge check present;
(5) `minted_edge` rollback present; (6) `has_live_child_with_parent`
gate on the untyped free; (7) `in_usable` full-containment
(`window_end <= region_end`); (8) `write_bytes` absent from
untyped.rs and the FRAME_MAP window; (9) `MAX_REGISTRY_*` literal
values; (10) `0xFEC00000` fallback literal; (11) `saturating_sub(12)`
order line; (12) the inverted message literal at :3091.
Withdrawals: 0 of 12.

## Limitations

Static read-only; no dynamic run. F-UR-4/F-UR-6 carry conditional
triggers (firmware map contents). `space.rs` audited in the eight
enumerated windows only. Revoke-walk internals belong to the prior
PMM/CDT audit and are not re-reported here.
