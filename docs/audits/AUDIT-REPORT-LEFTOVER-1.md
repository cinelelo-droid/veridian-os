# AUDIT-REPORT-LEFTOVER-1 — the twenty-third external adversarial audit cycle

**Lane:** `audit/leftover-1` (audit-leftover-1). Audited tree `87a2ce86` on
`hoplite/parion-f1e092d0`. Read-only on `kernel/src`, `user/`, `init/`,
`bootloader/`, `shared/` — this lane adds this report, the host pins
`kernel/tests/r01a-host/src/r_lo_audit1.rs`, the README tally row,
the `| audit-leftover-1 |` U-ledger row, and the lane sidecar. Conventions
replicated verbatim from the 39.2/ASSIST/INIT/SHELL/VFS/D3/CAP/LLM/
SCHED/MEM/VIRT/ARCH/BOOT/ULIB/COMP/SYSCALL/TCB/CNODE/IOMMU/VMM/URT cycles.

**Verdict:** `findings-filed` — **0c/1M/3m/6n** — F-LO-1-1..10 plus
notes A-LO-1-1..9. Host suite gate
`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml`;
`tools/check-abi-freeze.sh`; `cargo check -p veridian-kernel`.
TCG-only evidence, never hardware.

## A. Surfaces table

| surface | files | verdict |
|---|---|---|
| `kernel/src/loader/` whole — the ELF64 parser that runs before any capability check: phdr walking, bounds vs file length, PT_LOAD validity, entry derivation, spawn VA layout | `elf.rs` (306), `mod.rs` (241), `inventory.rs` (67), `inventory_fill.rs` (143) — 757 LoC | `findings-filed` — F-LO-1-1 (the `USER_SPACE_LIMIT` constant is `0x8000_0000_0000_0000` = 2^63 — the non-canonical hole `[2^47, 2^63)` passes the "user space" check while its PML4 indices 256..511 are the kernel-half slots copied verbatim from the kernel PML4 — a crafted `p_vaddr` walks into kernel-shared tables and steals a direct-map window), F-LO-1-2 (RWX PT_LOAD → `map_page` W^X `panic!`), F-LO-1-3 (ELF segments may claim the loader-reserved VAs — unconditional PTE write clobbers, `map_huge_page` refuses the same shape), F-LO-1-4..7 (bookkeeping/strictness nits); the bounds census itself is conformant (§B) |
| `kernel/src/object/` whole — commissioned as "the object trait + registry cores every cap points at" | `kernel_object.rs` (148), `mod.rs` (5) — 153 LoC | `findings-filed` — F-LO-1-9: the surface as described does not exist — a dead `#[allow(dead_code)]` shadow vocabulary (ObjectHeader/Endpoint/Notification/VSpace/FrameObject + `next_object_id`) with zero references outside the module; the real equivalents live in `kernel/src/ipc/` and `cap/space.rs` |
| `tmpfs/src/` whole — name grammar, arena allocator bounds, holds, capacity discipline, fd/session machinery, pull legs | `main.rs` (whole, 660) | `conformant-with-notes` — name grammar (`d3_wire_name_ok` interior-NUL refusal at every name-taking op), `TMPFS_FILE_CAP`/`TMPFS_WRITE_CAP`/`D3_VFS_MAX_FDS`/`D3_VFS_MAX_SESSIONS`/`D3_BULK_MAX` consulted at their sites, generation-keyed `fd_get`, HELLO dead-holder sweep, loop-top deposit revocation, stage-bounded pull legs; notes A-LO-1-2 (DELETE leaves arena bytes — unreachable) + A-LO-1-3 (`fd_alloc` writes the TFd before the fallible `add_fd` — unreachable under the mirrored bound) |
| `vision_agent/src/` whole — the pixel handoff | `main.rs` (whole, 113) | `findings-filed` — F-LO-1-10 (unbounded registry retry — no attempt bound or deadline; a status-0-no-cap reply spins forever); the commissioned pixel-dims surface does not exist (A-LO-1-6): the leg is a fixed 23-byte payload into a 32-byte bounded read — no peer-controlled dims anywhere |
| `registry/src/` remainder — lookup/shadowing, slot lifecycle, broker narrowing on the caller side | `main.rs` (whole, 215) | `findings-filed` — F-LO-1-8 (append-only table — no delete/unregister, no liveness sweep, no generation: a dead service's row + deposited cap copy serve stale binds forever, respawn bricks on NAME_TAKEN, clients' `ipc_call` blocks forever with `r15=0`); caller-side narrowing + deposit hygiene + wire-formed decode verified conformant (§B) |

## B. Surface dispositions

### `kernel/src/loader/` — findings-filed

`elf.rs` is the most privileged parser in the tree — it runs on image
bytes before any capability check. The bounds census itself is the
conformant part: `elf_data.len() < size_of::<Elf64Ehdr>` refuse,
magic+e_machine checked, `phdr_size < min_phdr_size` refuse (:120),
`table_size`/`table_end` under `checked_mul`/`checked_add` with
`table_end > elf_data.len()` refuse (:125-130), per-entry
`entry_end > elf_data.len()` refuse (:143), `seg_end_file` checked
(:156-160), page-align wrap refuse (:185-189), per-segment
`num_pages > MAX_LOADED_PAGES` refuse (:191-194), `vaddr_page`
`checked_mul`/`checked_add` (:207-209), copy legs clamped to
`file_offset + count <= elf_data.len()` (:270-292), dedup-by-
`vaddr_page` with `merge_page_flags` refusing W+X on overlap (:224).
Seven findings stand on it anyway: the `USER_SPACE_LIMIT` constant
is wrong by a factor of 2^16 (F-1 — the non-canonical hole aliases
the kernel-half PML4 slots the new vspace shares), RWX flags reach
`map_page`'s panic arm rather than the parser's own `Option` refusal
(F-2), the loader's own reserved VA windows are not excluded from
file-controlled `p_vaddr` (F-3), the cumulative capacity arm fires
after allocate+zero+map (F-4), `e_entry` is validated against the
limit but never against the loaded span set (F-5), `p_memsz <
p_filesz` is accepted (F-6), and the EI_CLASS/EI_DATA/e_type/
e_version header class is never read (F-7). `mod.rs`'s
`spawn_user_process` `.expect`s on `load_elf` at :110-111 (the
boot-critical init path — nothing to recover into) while
`spawn_component` unwinds gracefully (consumer.rs:629 +
`unwind_spawn` — A-LO-1-8). `inventory.rs`/`inventory_fill.rs` are
conformant: `INV_DEV_MMIO_TRUNCATED`/`INV_DEV_IRQ_TRUNCATED` overflow
bits published, `const _` bound assertions reconcile inventory
constants against table widths (:39-41), namespace + segment-0
filter at :58-70, saturating `dropped_*` counters.

### `kernel/src/object/` — findings-filed (dead surface)

The commissioned description ("the object trait + registry cores
every cap points at") does not match the code: there is no trait, no
registry, and nothing points at these types — `mod object;`
(main.rs:24) is the only reference, and a content census finds zero
uses of `kernel_object` outside `kernel/src/object/`. The 153 LoC
are a shadow vocabulary duplicating live types with different shapes:
`Endpoint`/`Notification` carry fixed `[u64; 16]` queues and
`u64`-tid bookkeeping (the real endpoint machinery lives in
`kernel/src/ipc/` with queue objects and generation discipline),
`VSpace`/`FrameObject` duplicate `cap/space.rs:261`'s real frame
object, `next_object_id` is a Relaxed global counter minting IDs no
caller consumes. Every item is `#[allow(dead_code)]`. F-LO-1-9
files the dead-declaration class; the dangerous part is the module
doc's claim that "every object is accessed exclusively through
capabilities" — nothing accesses them at all, and if a future
refactor wired them in, the fixed-16 queues would silently drop
waiters.

### `tmpfs/src/` — conformant-with-notes

The provider's own internals hold: `name_from_words` + `name_len` +
`d3_wire_name_ok` (interior-NUL refused) gate every name-taking op;
`file_index` searches `used` slots by name bytes; CREATE claims a
free slot, bumps `generation` saturating (:425), and `fd_get`
requires `file.used && file.generation == tf.generation` (:348) —
the slot-reuse→stale-binding class is generation-keyed here.
`fd_alloc` writes the TFd before the fallible `sess.add_fd` (:316-
328 — A-3 names the unreachable orphan arm). WRITE refuses
`len == 0 || len > TMPFS_WRITE_CAP`, `tf.cursor > file.len`, and
`tf.cursor + len > TMPFS_FILE_CAP` (:507-526) — contiguous writes
only; READ/READ_BULK clamp `len` to `D3_VFS_SESS_STAGE`/`D3_BULK_MAX`,
`avail` under `saturating_sub`, advance `cursor += n` honestly, and
`arm_pull` is table-internal (pull_len can't exceed stage). DELETE
clears `used`/`len`/`name_len` but leaves arena bytes resident
(A-2 — unreachable by contract: `fd_get` gates on `used` and reads
never exceed `len`). SEEK is `saturating_add` + `clamp(0, flen)`.
LS stage-bounds each dirent (`wlen + need > buf.len()` break :568).
HELLO sweeps dead holders through the `tcb_bind_thread` probe before
refusing sessions-full (:226-247). Loop-top deposit hygiene revokes
every non-kept cap (`out[12] > 0 → cnode_revoke(out[13..])`,
min(3)) before dispatch (:204-209). `sess.lapse_pull(idx)` runs on
every non-NEXT dispatch (:357). Single-threaded serve — no shared-
state mutation outside the serializing hold. Notes A-2/A-3 name the
two bookkeeping-only shapes; the rest is conformant.

### `vision_agent/src/` — findings-filed (small surface)

113 LoC. The commissioned "peer-controlled pixel dims" surface does
not exist — the handoff is a fixed `b"Matriz de Visao Pronta\0"`
(23 bytes) written into a 32-byte bounded window at `SHARED_VADDR`,
and the llm-side leg (`wait_for_vision_agent`,
llm_agent:744-766) reads 32 bytes bounded, seeks the first NUL with
`position(0).unwrap_or(32)`, and `from_utf8`-checks before splicing —
there are no dims to lie about. F-LO-1-10 files the one real defect:
the registry lookup loop `loop { ipc_call; if words[0]==0 &&
extra_caps>0 break; yield_now() }` has no attempt bound and no
deadline — absent `llm_agent` or a status-0-no-cap reply spins
forever (yield-paced, so it degrades to a polling loop rather than a
hang; every sibling caller carries `LOOKUP_RETRIES`/deadline
machinery). A-LO-1-6 names the absent dims surface + the
`v.push(99)` dead store + the textual `SHARED_VADDR` collision with
llm_agent's (separate vspaces — harmless, drift bait). Map-failure
degrades to yield-forever (:69-74) — honest fail-still.

### `registry/src/` remainder — findings-filed

Beyond audit-ulib-1's badge work, the internals hold one real
finding: `Registry` is an append-only `[(ServiceName, u64); 32]`
(:14-15) — `register` refuses only a full table (:27-32), `lookup`
is first-hit (:35-43), and there is no delete/unregister op, no
liveness sweep (tmpfs's `tcb_bind_thread` HELLO probe pattern is
absent), and no generation on rows or handles. F-LO-1-8 files the
stale-binding class. The conformant side: the M-U-2a badge gate
refuses badged callers REGISTER (:89), duplicates refuse NAME_TAKEN
(:96-97), a REGISTER without a deposit gets MISSING_CAPABILITY
(:104), `is_wire_formed` decode gates `RegisterRequest`/
`LookupRequest::from_message` (libveridian ipc.rs:84-124), deposit
hygiene revokes every non-kept cap each iteration (`kept` flag,
:150-155), the LOOKUP reply mints `cap_transfer[0] = {Endpoint,
cptr, WRITE, badge:0}` with the construction-side metadata inert —
the kernel's `narrow_reply_caps` resolves the resident cap's real
type/rights (:160-190, F-ULIB-1-8 verified), and `ipc_reply_recv`
failure is tolerated with re-arm (:196-208). A-4 names the dead
`msg.info.extra_caps` copy; A-5 names the any-cap-type registration
shape (the wire's door assumption is caller-honest).

## Findings

#### F-LO-1-1 (major) — `USER_SPACE_LIMIT` is 2^63, not 2^47: the non-canonical hole passes the "user space" check and a crafted `p_vaddr` writes into kernel-shared upper-half tables — the direct map's slots can be stolen in every vspace

**surface:** `kernel/src/loader/elf.rs:165` + `:299` —
`const USER_SPACE_LIMIT: u64 = 0x8000_0000_0000_0000;` —
the copy that makes it load-bearing is `kernel/src/loader/mod.rs:96-103`
("Copy the top half of the PML4 (entries 256-511)"), the walk is
`kernel/src/mm/vmm.rs:478-497`, the shared huge split is `:498-517`,
and the write is `pt.entries[pt_idx] = ...` at `:529`.

**stream:** `load_elf` → per-segment `start_vaddr >= USER_SPACE_LIMIT`
refusal (:167) → `vspace.map_page(vaddr_page, frame, seg_flags)` →
`map_page_no_flush`'s PML4-indexed walk.

**reach:** file-controlled — `p_vaddr` is file bytes. Today every
`load_elf` caller's input is image-authored (the initramfs init image
via `spawn_user_process`, and manifest-pinned component ELFs via
`spawn_component` — hash-verified bytes, both paths); no door hands
caller-supplied ELF bytes to the parser at this head. The honest
bound is that authoring boundary — but the mechanism below corrupts
state outside the loading vspace, which is what makes it major
rather than minor.

**bound analysis:** on 4-level paging the canonical low half ends at
2^47 (`0x0000_8000_0000_0000`); the canonical high half (where the
kernel's direct map, kernel image, and LAPIC mappings live) runs
`0xFFFF_8000_0000_0000` up. The constant `0x8000_0000_0000_0000` is
2^63 — bit 63, not bit 47 — so a `p_vaddr` anywhere in the
non-canonical hole `[2^47, 2^63)` passes both `start_vaddr >=
USER_SPACE_LIMIT` (:167) and `end_vaddr > USER_SPACE_LIMIT` (:173).
For those addresses `pml4_index()` yields 256..511 — exactly the
upper-half entries `VSpace::new` copied verbatim from the kernel's
PML4 (mod.rs:96-103): those entries are **present** and point at the
kernel's shared PDPT/PD structures, so `map_page_no_flush` walks
into them (present → `table_at`, no alloc). The lowest non-canonical
VA `0x0000_8000_0000_0000` aliases `DIRECT_MAP_OFFSET`'s own slot:
pml4 idx 256, pdpt idx 0 → the direct map's PD table of 2 MiB huge
entries → `pd.entries[0]` is present+huge → the split arm
(:498-517) allocates a PT, repopulates 511 honest entries, and then
`pt.entries[0]` is overwritten with the user frame — the first 4 KiB
of the direct physical map now serves ELF-supplied bytes **in every
address space, the kernel's included**. Other non-canonical VAs
steal the direct-map 4 KiB window at phys offset `vaddr - 2^47`
(idx 256 band) or walk into whatever other kernel upper-half
structure the index selects — where the kernel slot is empty the
alloc lands in the user's private PML4 and the mapping is unusable
-but-harmless; where it is present the write is shared-table
corruption. The function's own comment states the intended invariant
("a malicious ELF could map segments into the kernel's upper-half
address space") — the constant defeats it by 2^16.

**severity + trigger sketch:** **major.** A one-word edit to any
image's ELF — `p_vaddr = 0x0000_8000_0000_0000`, `p_memsz =
0x1000` — passes every check, maps one page, and silently redirects
the kernel's `DIRECT_MAP_OFFSET + 0` window to attacker-authored
frame content system-wide (huge split + PTE steal). Stealing other
direct-map windows is a matter of choosing `vaddr = 2^47 + off`.
The entry check at :299-303 shares the wrong bound, so `e_entry`
may also sit in the hole (unusable, #GP — the lesser arm). Bound to
image-authored input today; the moment any spawn door accepts
caller bytes it is remote kernel-structure corruption.

**owner suggestion:** `const USER_SPACE_LIMIT: u64 =
0x0000_8000_0000_0000;` at both sites (:165, :299) — refuse
everything at/above the canonical-hole start — plus an in-map guard
(`pml4_index() < 256`) inside `map_page_no_flush` so no caller can
re-create the shape behind the parser. Audit lane does not fix.

#### F-LO-1-2 (minor) — an RWX `PT_LOAD` (`PF_W|PF_X`) mints WRITABLE-without-NO_EXECUTE and reaches `map_page`'s `panic!` — file-shaped flags kill the kernel where the parser's own merge path refuses the same shape via `Option`

**surface:** `kernel/src/loader/elf.rs:54-63`
(`segment_page_flags`) → `:246-248`
(`vspace.map_page(vaddr, frame, seg_flags).expect(...)`) →
`kernel/src/mm/vmm.rs:464-469` (the W^X `panic!`); the unused
discipline is `merge_page_flags` at `elf.rs:65-84` (refuses
`writable && executable` → `None`).

**stream:** `load_elf` → per-segment `segment_page_flags(p_flags)`
→ first-map `map_page` arm (the dedup path is the only place
`merge_page_flags` is consulted).

**reach:** file-controlled — `p_flags` is file bytes. Reach bound is
the same image-authored set as F-1.

**bound analysis:** `segment_page_flags` sets `WRITABLE` when
`PF_W` is present and omits `NO_EXECUTE` when `PF_X` is present —
so `PF_W|PF_X` yields `WRITABLE` + executable. `map_page`→
`map_page_no_flush` panics on exactly that shape. The parser's own
`merge_page_flags` already knows the rule (its `writable &&
executable → None` refusal is the W^X discipline in `Option` form)
but the first-map arm never runs it — the same ELF gets a graceful
`None` or a kernel panic depending only on whether a second segment
shares the page. Consequence: kernel panic at load — the whole
system dies, not just the spawn.

**severity + trigger sketch:** **minor.** Any one PT_LOAD with
`p_flags & (PF_W|PF_X) == PF_W|PF_X` → panic. Trivially craftable;
bounded to image-authored input; the panic class escalates to
availability-severe the day an ELF byte source reaches a caller-
facing door.

**owner suggestion:** run `seg_flags` through the same W^X refusal
the merge path carries (check `WRITABLE && !NO_EXECUTE` at mint
time and return `None`) — or route every first-map through
`merge_page_flags(PRESENT|USER|ACCESSED, seg_flags)`. Audit lane
does not fix.

#### F-LO-1-3 (minor) — the loader's own reserved VA windows are not excluded from `p_vaddr`: `map_page`'s unconditional PTE write lets ELF segments silently clobber the telemetry/inventory/stack/initramfs pages (or the component's own stack)

**surface:** `kernel/src/loader/mod.rs:110-184` — load order: ELF
segments first (:110-111), then telemetry `0x7FFF_FF00_0000` (:119),
inventory `0x7FFF_FE00_0000` (:136), stacks `0x7000_0000_0000`/
`0x7000_0001_0000`/`0x7000_0002_0000` four pages each (:139-149),
initramfs `0x6000_0000_0000` (:155); consumer order is reversed —
stack `STACK_TOP = 0x7FFF_FFFF_F000` band first
(`kernel/src/component/consumer.rs:476`, alloc :560-600), then ELF
(:629). The write is `pt.entries[pt_idx]` unconditional at
`vmm.rs:529`; the sibling refusal is `map_huge_page` at `:617-618`
("2 MiB region already mapped").

**stream:** `spawn_user_process` / `spawn_component` → `load_elf` →
`map_page` (no occupancy check) → later reserved-window `map_page`s
(or the earlier stack map, consumer-side).

**reach:** file-controlled `p_vaddr` — same image-authored bound as
F-1. All the reserved windows sit below 2^47, so this is the
user-half collision class — private to the loading vspace (unlike
F-1's shared-table arm).

**bound analysis:** `map_page_no_flush` writes `pt.entries[pt_idx]`
unconditionally — an existing present PTE is overwritten with no
check, no log. In `spawn_user_process` the ELF maps first, so a
segment claiming a reserved VA is clobbered when the loader maps
telemetry/inventory/stacks/initramfs over it: the ELF's frame is
orphaned (allocated, unreferenced, leaked — `loaded_pages` still
tracks it but nothing unmaps it) and the segment's bytes silently
never land — the load returns `Some(entry)` on a partially-clobbered
image. In `spawn_component` the order inverts: stack first, then
ELF — a segment claiming the stack band overwrites the stack PTE, so
the spawned thread's stack aliases ELF-supplied bytes under
`seg_flags` (an X segment mints an executable stack where `map_page`
would otherwise have panicked W^X on W+X; a W segment leaves the
stack pointing at ELF data; either way the stack-page content is
file-chosen). `map_huge_page` refuses the same shape — the
occupancy-check discipline exists in the same file and the small-page
path doesn't carry it.

**severity + trigger sketch:** **minor.** Silent success on a
bookkeeping leg (the orphaned frame) plus a mis-load (dropped
segment bytes) roottask-side; consumer-side it is a stack-content/
flags clobber — same image-authored bound. A `tmp:`-class "bytes in
a file that gets spawned" path would make it peer-controlled.

**owner suggestion:** an occupancy check in `map_page_no_flush`
(`pte_present(pt.entries[pt_idx]) → Err("already mapped")`) matching
`map_huge_page`, or an explicit reserved-window exclusion list in the
loader. Audit lane does not fix.

#### F-LO-1-4 (nit) — `loaded_pages_count >= MAX_LOADED_PAGES` fires after the frame is allocated, zeroed, and mapped — the 513th page is side-effected, then refused

**surface:** `kernel/src/loader/elf.rs:233-254` — `PMM.allocate_with_color`
+ `write_bytes` zero + `map_page().expect` (:233-248), then the
`>= MAX_LOADED_PAGES` refusal (:249-254).

**reach:** file-shaped — a segment set whose cumulative distinct
`vaddr_page`s cross 512 (each per-segment `num_pages > 512` arm
refuses earlier at :191-194, but the cumulative array bound is only
checked post-hoc here).

**bound analysis:** the refused page stays mapped in the new vspace
with its frame allocated — `load_elf` returns `None` and the residue
is reclaimed only by the caller's teardown (`unwind_spawn` destroys
the vspace on the consumer path; the init path `.expect`s to a panic
anyway). Consequence is bookkeeping-only residue plus wasted work —
no information crosses a boundary — but the check ordering is the
same consult→use inversion class the lane is commissioned to name.

**severity + trigger sketch:** **nit.** Two adjacent segments
demanding >512 combined pages → the last page mapped-then-refused.
Bounded, reclaimed, image-authored.

**owner suggestion:** hoist the capacity check above the allocation
(`loaded_pages_count >= MAX_LOADED_PAGES → return None` before the
PMM call). Audit lane does not fix.

#### F-LO-1-5 (nit) — `e_entry` is checked against `USER_SPACE_LIMIT` but never against the loaded span set — an entry pointing into unmapped VA loads "successfully"

**surface:** `kernel/src/loader/elf.rs:299-303` — `e_entry >=
USER_SPACE_LIMIT → None`, then `Some(header.e_entry)` with no test
that the entry falls inside a mapped PT_LOAD range.

**reach:** file-controlled `e_entry`. Same image-authored bound.

**bound analysis:** an entry at any unmapped user VA is accepted —
the thread's first fetch faults (#PF → thread death). The loader
already knows the mapped span set (`loaded_pages`); the check is
declared-but-absent, not enforced. Consequence is a contained
user fault — honest about it being a nit — but the silent-success
shape (malformed image → clean `Some`) is the commissioned class.

**severity + trigger sketch:** **nit.** `e_entry = 0x1000` with
segments at `0x400000` → clean load, instant #PF.

**owner suggestion:** `loaded_pages.iter().any(|p| vaddr_page
range contains e_entry)` (or a min/max span check) before
`Some(...)`. Audit lane does not fix.

#### F-LO-1-6 (nit) — `p_memsz < p_filesz` is accepted — file bytes beyond `memsz` are copied into the tail page

**surface:** `kernel/src/loader/elf.rs:156-160` (`seg_end_file`
bounds the file extent) vs the missing `phdr.p_memsz >=
phdr.p_filesz` refusal; the copy leg at `:266-292` clamps to
`segment_file_end = p_vaddr + p_filesz`, never to `memsz`.

**reach:** file-controlled. Same bound.

**bound analysis:** ELF requires `p_memsz >= p_filesz` (memsz is the
mapped footprint, filesz the initialized prefix). The parser bounds
`p_offset + p_filesz` against the file but never compares `filesz`
to `memsz`: a `filesz > memsz` segment copies file bytes past the
declared mapped end into the tail page (bounded to the page
granularity — at most the last page's slack). Consequence: a small
mis-load — bytes the program was told don't exist are present and
readable. No OOB (the page is mapped); the spec-strictness class.

**severity + trigger sketch:** **nit.** `p_memsz = 0x1000,
p_filesz = 0x1800` → the extra 0x800 land in page 1's slack.
Bounded to mapped memory, image-authored.

**owner suggestion:** `if phdr.p_filesz > phdr.p_memsz { return
None }` beside the `seg_end_file` check. Audit lane does not fix.

#### F-LO-1-7 (nit) — `EI_CLASS`/`EI_DATA`/`e_type`/`e_version` are never read — a non-ELF64 or big-endian or non-EXEC file that passes magic+machine is parsed as ELF64-LE

**surface:** `kernel/src/loader/elf.rs:97-113` — the header check
reads `e_ident[0..4]` (magic) and `e_machine == 0x3E`, then goes
straight to `e_phoff`/`e_phentsize`/`e_phnum` — `e_ident[4]`
(EI_CLASS), `[5]` (EI_DATA), `[6]` (EI_VERSION), `e_type`, and
`e_version` are never consulted.

**reach:** file-controlled. Same bound.

**bound analysis:** every value parsed onward is bounds-checked
against `elf_data.len()`, so a wrong-class file yields at worst a
mis-load or a `None` mid-way — no OOB — but the strictness the file
format's own identification field exists to provide is absent:
ELF32, ELF64-BE, ET_REL, and ET_CORE all enter the phdr walk. The
host pins can't distinguish "correctly refused" from "happened to
fail a later bound" — the drift-bait class.

**severity + trigger sketch:** **nit.** Bounded mis-load on
image-authored input.

**owner suggestion:** refuse `e_ident[4] != 2` / `[5] != 1` /
`[6] != 1` / `e_type ∉ {ET_EXEC, ET_DYN}` beside the magic check.
Audit lane does not fix.

#### F-LO-1-8 (minor) — the registry is append-only: no delete/unregister, no liveness sweep, no generation — a dead service's row serves stale binds forever and its name can never be reclaimed

**surface:** `registry/src/main.rs:14-43` — `services: [(ServiceName,
u64); MAX_SERVICES]` append-only, `register` refuses only `count >=
MAX_SERVICES` (:27-32), `lookup` first-hit (:35-43); no delete op in
the dispatch (:78-127 has OP_REGISTER + OP_LOOKUP only); the cap copy
is kept alive by `kept` (:150-155).

**stream:** OP_REGISTER → row append + deposited cap retained →
OP_LOOKUP → `cap_transfer[0]` mint to the deposited cptr.

**reach:** any service's death is the trigger — the row outlives the
service. Services today are spawn-once fabric members, so the class
fires on first service death/respawn — latent-but-structural.
`MAX_SERVICES = 32` bounds the table size; nothing bounds the
staleness.

**bound analysis:** once `register` stores `(name, cap)`, the row is
immutable until restart — a killed/exited service leaves: (a) its
name permanently NAME_TAKEN (:96-97) — a respawned replacement can
never re-register; (b) the deposited cap copy held by the registry —
the endpoint object stays alive, so LOOKUP keeps minting narrowed
copies of a door whose owner is dead; (c) clients handed the stale
cptr `ipc_call` into a dead door and block forever — `ipc_call` passes
`r15 = 0`, no deadline (`libveridian/src/syscalls.rs:144`/:204 — the
deadline machinery exists only in `userland_rt::call_deadline_us`,
which vision_agent does not use). This is the slot-reuse→stale-
binding class without the reuse: there is no reclamation to make
reuse possible. tmpfs's HELLO-armed `tcb_bind_thread` sweep
(tmpfs/src/main.rs:226-247) is the in-tree template for the missing
discipline; here HELLO doesn't exist either — the broker is
connectionless.

**severity + trigger sketch:** **minor.** Kill any registered
service → its name bricks (NAME_TAKEN on respawn), LOOKUP keeps
serving the dead door, callers wedge on `ipc_call` with no
deadline. Bounded by the 32-row cap and the spawn-once fabric;
first service death anywhere in the fabric exposes it.

**owner suggestion:** a `tcb_bind_thread`-style liveness sweep on
register/lookup (release the row + revoke the deposited copy on
proven-dead), or an OP_UNREGISTER + generation on rows. Audit lane
does not fix.

#### F-LO-1-9 (nit) — `kernel/src/object/` is a dead shadow module: 153 LoC of `#[allow(dead_code)]` types duplicating the live object vocabulary, commissioned-as-real

**surface:** `kernel/src/object/mod.rs` (5) +
`kernel/src/object/kernel_object.rs` (148); the only reference is
`mod object;` at `kernel/src/main.rs:24` — a content census finds
zero uses of `kernel_object`/`ObjectHeader`/`next_object_id`
outside the module.

**reach:** none — dead code. The consequence is doc-drift and
vocabulary hazard: the module doc claims "every object is accessed
exclusively through capabilities — there are no global handles" for
types nothing accesses; the fixed `[u64; 16]` queues would silently
drop the 17th waiter if a refactor ever wired them in; the real
`Endpoint`/`Notification` machinery lives in `kernel/src/ipc/` and
`FrameObject` in `cap/space.rs:261`.

**bound analysis:** dead declarations + doc-vs-code drift — the
boot/comp notes class, filed as a finding because the commissioning
brief described this surface as live ("the object trait + registry
cores every cap points at") and the audit's job is to name reality.

**severity + trigger sketch:** **nit.** No runtime reach; the
hazard is a future reader trusting the shadow shapes.

**owner suggestion:** delete the module or mark it as a roadmap
stub explicitly. Audit lane does not fix.

#### F-LO-1-10 (nit) — `vision_agent`'s registry lookup is an unbounded retry loop — no attempt bound, no deadline; a status-0-no-cap reply spins forever

**surface:** `vision_agent/src/main.rs:36-61` — `loop { ipc_call(REGISTRY_SLOT); if words[0]==0 && extra_caps>0 break; yield_now(); }`.

**reach:** the loop terminates only on a successful lookup reply;
every non-success shape — absent `llm_agent`, `NAME_TAKEN`-adjacent
status, a status-0-with-no-cap reply — spins. `yield_now` paces it
(yield loop, not a busy hang) — the agent never reaches the map leg.

**bound analysis:** every sibling caller carries an attempt bound or
deadline (`LOOKUP_RETRIES` in userland_rt's `lookup_service`,
`ASK_*_SPINS`/`ASK_STALE_MAX` in toolcall); this loop has neither.
Consequence is a livelock bounded to one demo agent's progress —
no authority moved, no resource burned beyond scheduler slices —
but the unbounded-retry shape is the class.

**severity + trigger sketch:** **nit.** Boot without `llm_agent`
registered (or with the registry's reply malformed) → vision_agent
yields forever at step 1.

**owner suggestion:** bound the loop (`0..LOOKUP_RETRIES`) and
print a typed refusal on exhaustion, matching the sibling callers.
Audit lane does not fix.

## Notes (A-LO-1)

- **A-LO-1-1 (n)** — `load_elf`'s resource legs panic rather than
  refuse: `PMM.allocate_with_color().expect` (elf.rs:233-236),
  `map_page().expect` (:246-248), the remap arm `.expect` (:226-228),
  and `mod.rs`'s PML4/stack/telemetry/inventory `.expect`s
  (mod.rs:76-82, :40-53, :127, :136 via inventory's internal arms)
  all panic where `load_elf` returns `Option<u64>` — the signature
  promises graceful failure. Demand is bounded (~513 mapped frames ≈
  2 MiB + tables — the F-4 arm caps it) so a crafted ELF can't make
  it arbitrarily large, but a low-PMM spawn panics the kernel where
  the consumer's own stack arm treats the same failure as
  `InternalInvariant`. Same contract violation as F-2, environment-
  driven rather than file-determined.
- **A-LO-1-2 (n)** — tmpfs `DELETE` clears `used`/`len`/`name_len`
  but leaves the arena bytes resident: dead file content persists in
  the domain's static `ARENA`. Unreachable by contract — `fd_get`
  gates on `used`, reads never exceed `len`, writes are contiguous
  from `cursor <= len` — so the residue can't be served; named for
  the record (a `strings(ARENA)`-style debug surface would expose
  it).
- **A-LO-1-3 (n)** — `fd_alloc` (tmpfs/src/main.rs:316-328) writes
  `self.tfds[idx][h] = Some(TFd{..})` before the fallible
  `sess.add_fd(idx, h+1)?` — an `add_fd` Err would leave a `Some`
  TFd slot the session doesn't own (burned forever: `fd_get` gates
  on `owns_fd`, `fd_alloc`'s scan skips non-`None`). Unreachable
  today: the session table and TFDS row share `D3_VFS_MAX_FDS`
  capacity and fill/empty symmetrically, so `add_fd` can't fail
  while a TFd slot is free.
- **A-LO-1-4 (n)** — `registry/src/main.rs:66` copies
  `out.extra_caps_count` into `msg.info.extra_caps` but no decoder
  reads it (`RegisterRequest::from_message` reads `words[1..5]` +
  `length`; the deposit leg reads `out.cap_slots`/`out.
  extra_caps_count` directly). Dead bookkeeping copy — harmless,
  drift-adjacent.
- **A-LO-1-5 (n)** — REGISTER accepts any deposited cap type as the
  "service door": the reply mint's declared `CapType::Endpoint`
  (:160-190) is construction-side metadata — the kernel's
  `narrow_reply_caps` resolves the resident cap's real type — so a
  Frame or CNode cap can be registered and minted to clients as-is
  (F-ULIB-1-8's inert-metadata reading verified). Bounded: only
  badge-0 callers (service domains) can register, and the kernel
  mints the true type — a wrong-type door fails noisily on use, not
  silently escalated.
- **A-LO-1-6 (n)** — absent surface named for the record: the
  commissioned "pixel dims" contract does not exist in vision_agent
  — the leg is a fixed 23-byte payload into a 32-byte bounded
  window; the llm-side read is `position(0).unwrap_or(32)` +
  `from_utf8` (llm_agent:744-766), no dims anywhere. Also `let mut
  v: Vec<u8> = Vec::new(); v.push(99);` (:28-29) is a dead store
  vestige, and `SHARED_VADDR = 0x6000_0000_0000` textually collides
  with llm_agent's initramfs-window constant — separate vspaces,
  harmless, but a reader could misread it as a shared contract.
- **A-LO-1-7 (n)** — `elf.rs` refuses `filesz == 0` segments whose
  `p_offset` lies beyond the file end (:152-160 — the `seg_end_file`
  check runs before the `p_memsz == 0`/`filesz == 0` distinction):
  spec-legal filesz-0 segments are refused — fail-closed direction,
  over-strict rather than permissive.
- **A-LO-1-8 (n)** — `spawn_user_process` `.expect`s on `load_elf`
  (mod.rs:110-111): a malformed init image panics the boot-critical
  path — consistent with its criticality (nothing to recover into)
  but asymmetric against `spawn_component`'s `unwind_spawn`
  (consumer.rs:629), which destroys the vspace, reclaims frames, and
  drops the cspace handle on the same `None`.
- **A-LO-1-9 (n)** — style drift: `inventory.rs:30` computes
  `frame.as_u64() + DIRECT_MAP_OFFSET` as an unchecked `as`
  pointer-cast add while `elf.rs` uses `checked_add` for the same
  translation (:240, :286); both sides are page-sized so it can't
  wrap — inconsistent discipline, no consequence today.

## C. Coverage matrix

| commissioned surface | probed | outcome |
|---|---|---|
| ELF headers — phdr walking, bounds vs file length, endian/width reads, PT_LOAD validity, entry derivation | `load_elf` walked top to bottom against every malformed class; all `checked_*`/refusal sites enumerated; `segment_page_flags`/`merge_page_flags` paired; caller census for `load_elf` | findings-filed — F-1 (USER_SPACE_LIMIT 2^63 vs 2^47 → non-canonical hole → kernel-shared-table write), F-2 (RWX→panic), F-4/5/6/7 strictness/order nits; conformant arms: header len/magic/machine, phdr table+entry bounds, seg file bounds, page-align wrap, per-segment num_pages, copy clamp to file len |
| Spawn VA layout — reserved-window discipline | `spawn_user_process` map order walked (ELF → telemetry → inventory → stacks → initramfs); `spawn_component` order (stack → ELF); `map_page` vs `map_huge_page` occupancy asymmetry | F-3 — no reserved-window exclusion; unconditional PTE write; roottask-side orphan+silent drop, consumer-side stack clobber |
| `kernel/src/object/` whole | content census for `kernel_object`/`ObjectHeader`/`next_object_id`/`FrameObject` uses | F-9 — dead shadow module, zero references; live equivalents in ipc/ + cap/space.rs |
| tmpfs internals — name grammar, allocator bounds, holds, capacity discipline, fs_copy/read_bulk legs' own bounds | every op arm walked: HELLO sweep, CREATE/generation, OPEN/fd_alloc, READ/READ_BULK, WRITE, CLOSE, LS, STAT, SEEK, DELETE, NEXT/lapse; deposit hygiene census | conformant-with-notes — all bounds consulted at site (TMPFS_FILE_CAP/WRITE_CAP/MAX_FDS/MAX_SESSIONS/SESS_STAGE/BULK_MAX), generation-keyed fd_get, serial serve; A-2 (unscrubbed arena, unreachable) + A-3 (fd_alloc ordering, unreachable) |
| vision_agent — pixel contract legs, peer-controlled dims | whole file walked; llm-side leg cross-checked (wait_for_vision_agent :744-766); SHARED_VADDR provenance | F-10 (unbounded lookup retry); A-6 (dims surface absent — fixed 23-B payload + 32-B bounded leg; dead `v.push(99)`; textual SHARED_VADDR collision) |
| registry remainder — lookup/shadowing, slot recycling/generations, caller-side narrowing | table ops + dispatch census (no delete/unregister anywhere); deposit/kept/revoke census; `cap_transfer` mint + `narrow_reply_caps` provenance; `is_wire_formed` decode; badge gate | F-8 (append-only, no sweep/generation → stale binds forever + NAME_TAKEN brick + block-forever callers); conformant: dup refusal, MISSING_CAPABILITY on no deposit, revoke hygiene, WRITE-only mint, reply re-arm, fail-closed decoders |
| Hold/consult discipline cross-cut | consult→use gaps: loaded_pages capacity arm (F-4 post-side-effect), `tf.cursor + len` re-read arms in tmpfs (single-threaded — serialized), registry table under no lock (single-threaded broker loop) | F-4 filed; tmpfs + registry are serial single-threaded — no shared-state mutation outside the serve hold |
| Error propagation on folded Ok | `load_elf` `None` propagation: consumer unwinds gracefully, init expects; tmpfs `add_fd` `?` arm (A-3); registry reply-fail tolerated+re-arm | A-3/A-8 notes; the propagation asymmetry is documented not defective |
| Dead declarations census | `kernel_object` module (F-9); `msg.info.extra_caps` copy (A-4); `v.push(99)` (A-6); `D3_VFS_ERR_NO_SPACE` reserved code (documented, never emitted — honest) | filed/named |
| Recount + doc truth | mechanical recount `find|wc` over `kernel/src` | 248 files / 146,422 LoC — matches the expected cell exactly |

## E. Findings summary

| id | severity | one-line |
|---|---|---|
| F-LO-1-1 | M | `USER_SPACE_LIMIT` is 2^63 not 2^47 — non-canonical-hole `p_vaddr` passes the check and `map_page` writes into kernel-shared upper-half tables (direct-map window steal, every vspace) |
| F-LO-1-2 | m | RWX `PT_LOAD` → `segment_page_flags` mints W+X → `map_page` W^X `panic!` — file-shaped flags panic the kernel where `merge_page_flags` refuses via `Option` |
| F-LO-1-3 | m | loader-reserved VAs (initramfs/telemetry/inventory/stacks; consumer STACK_TOP) not excluded — unconditional `pt.entries` write clobbers: roottask orphans+drops segment pages, consumer aliases the stack to ELF bytes |
| F-LO-1-4 | n | `loaded_pages_count >= MAX_LOADED_PAGES` fires after alloc+zero+map — 513th page side-effected then refused |
| F-LO-1-5 | n | `e_entry` checked vs USER_SPACE_LIMIT only — entry into unmapped VA loads clean → first-fetch #PF |
| F-LO-1-6 | n | `p_memsz < p_filesz` accepted — file bytes beyond memsz land in the tail page (bounded to mapped page) |
| F-LO-1-7 | n | EI_CLASS/EI_DATA/e_type/e_version never read — non-ELF64/BE/non-EXEC file parsed as ELF64-LE (bounded mis-load) |
| F-LO-1-8 | m | registry append-only — no delete/sweep/generation: dead service's row + cap copy serve stale binds forever, respawn bricks NAME_TAKEN, callers `ipc_call`-block forever (no deadline) |
| F-LO-1-9 | n | `kernel/src/object/` dead shadow module — 153 LoC `#[allow(dead_code)]` vocabulary duplicating live types, zero references |
| F-LO-1-10 | n | vision_agent unbounded registry retry — no attempt bound/deadline; status-0-no-cap spins forever (yield-paced livelock) |
| A-LO-1-1 | n | load_elf/mod.rs `.expect` resource-panic arms where `Option` promises graceful — env-driven, bounded ~513 frames |
| A-LO-1-2 | n | tmpfs DELETE leaves arena bytes unscrubbed — unreachable (used/len gates), debug-surface residue |
| A-LO-1-3 | n | fd_alloc writes TFd before fallible add_fd — unreachable under the mirrored MAX_FDS bound (latent orphan arm) |
| A-LO-1-4 | n | registry `msg.info.extra_caps` copy is never read — dead bookkeeping |
| A-LO-1-5 | n | REGISTER accepts any cap type as the "door" — declared `CapType::Endpoint` inert (kernel mints real type); badge-0 bound |
| A-LO-1-6 | n | vision_agent: no dims surface exists (fixed 23-B payload, 32-B bounded leg); dead `v.push(99)`; textual SHARED_VADDR collision |
| A-LO-1-7 | n | `filesz==0` + `p_offset > len` refused — over-strict (fail-closed direction) |
| A-LO-1-8 | n | init-path `.expect("Failed to load ELF binary")` vs consumer's graceful unwind_spawn — criticality asymmetry |
| A-LO-1-9 | n | `inventory.rs:30` unchecked `as` pointer add vs elf.rs `checked_add` — style drift, can't wrap |

## F. Context register

- Prior fixes verified in place, not re-reported: `merge_page_flags`'s
  W+X→None refusal (elf.rs:65-84) is the parser's own discipline —
  F-2 names the unconverted first-map arm 200 lines away, the
  F-URT-1-class sibling-divergence shape again; `map_huge_page`'s
  present-PDE refusal (vmm.rs:617-618) is the occupancy convention
  F-3's unconditional small-page write lacks; tmpfs's
  `tcb_bind_thread` HELLO sweep (:226-247) is the dead-holder
  template F-8's registry lacks; the F-ULIB-1-8 cap_transfer
  construction-side-metadata reading verified at registry's
  `reply_cap` mint (:160-190) and vision_agent's deposit (:88-94);
  the kernel-side `extra_words > 7 → u64::MAX` refusal
  (syscall/mod.rs:221-222, :3363-3366) stops libveridian's
  `extra_count` over-read shape at the boundary — caller-side
  conformant.
- `D3SessionTable::arm_pull` clamps `pull_len = len.min(D3_BULK_MAX)`
  inside the table (shared/src/d3_session.rs:150-155) — every
  provider pull arm (tmpfs READ/READ_BULK/LS/STAT) is stage-bounded
  by construction.
- `ServiceName::from_str`'s `bytes.len() <= 32` assert
  (libveridian/src/ipc.rs:20-23) + `is_wire_formed` (nonempty,
  NUL-padded, UTF-8 prefix :40-46) + `length < 5 → None`
  (:84-92/:118-124) — registry-side decode verified fail-closed.
- Reach register: every `load_elf` caller at this head supplies
  image-authored bytes — `spawn_user_process` reads the initramfs
  init image (`.expect` at mod.rs:110-111), `spawn_component` reads
  hash-verified manifest ELFs (`unwind_spawn` on `None` at
  consumer.rs:629); the pm-spawn path is init-side userland and does
  not call kernel `load_elf`. F-1/F-2/F-3/F-4/F-5/F-6/F-7 all carry
  this bound honestly — the defect class escalates the day any door
  hands caller bytes to the parser.
- Boundary note: TCG-only evidence; every finding names its reach.

## G. Gaps

- **No crafted-ELF harness exists** — the F-1/F-2/F-3/F-5/F-6/F-7
  triggers are source-derived; a host-side or initramfs-side runner
  that mints a `p_vaddr = 0x0000_8000_0000_0000` / `PF_W|PF_X` /
  colliding-VA / `memsz<filesz` ELF and feeds `load_elf` would pin
  each end-to-end (the panic/shadow-map effects are TCG-observable —
  direct-map content check pre/post spawn).
- **Service-death exercise is untested end-to-end** — F-8's chain
  (kill a registered service → LOOKUP still mints → caller blocks
  forever) is chain-of-code derived; a TCG scenario killing a
  registered door then calling LOOKUP+ipc_call would pin the stale
  bind + block-forever arms.
- **Image-authorship is the honest reach bound** — initramfs and
  manifest-pin verification are the load_elf trust anchors today;
  if a future spawn door accepts caller-supplied ELF bytes (the
  obvious next feature), F-1 becomes remote kernel-structure
  corruption and F-2 remote panic — the recommendations are sequenced
  under that assumption.
- **`kernel/src/object/` has no consumers to audit against** — F-9's
  dead module means the commissioned "cap registry core" audit
  question resolves to the live equivalents already covered by
  CAP/IPC/CNODE cycles; the shadow file itself is what this cycle
  could audit.

## H. Recommendations

1. `USER_SPACE_LIMIT` → `0x0000_8000_0000_0000` at elf.rs:165/:299,
   plus a `pml4_index() < 256` guard inside `map_page_no_flush` so the
   shape can't re-enter behind the parser (F-LO-1-1 — the single fix
   with the widest blast radius).
2. Run `seg_flags` through the W^X refusal at mint (or route
   first-maps through `merge_page_flags`) — make the panic arm
   unreachable from file bytes (F-LO-1-2).
3. `pte_present → Err` occupancy check in `map_page_no_flush`
   matching `map_huge_page` (F-LO-1-3) — or a reserved-window
   exclusion table in the loader.
4. Hoist the `MAX_LOADED_PAGES` check above the allocation
   (F-LO-1-4).
5. Refuse `e_entry` outside the loaded span set; refuse
   `p_filesz > p_memsz`; check EI_CLASS/EI_DATA/e_type/e_version
   beside the magic (F-LO-1-5..7 — one strictness pass).
6. Registry: dead-holder sweep on register/lookup via
   `tcb_bind_thread` (the tmpfs HELLO template) or OP_UNREGISTER +
   row generation (F-LO-1-8).
7. Delete or stub-label `kernel/src/object/` (F-LO-1-9).
8. Bound vision_agent's lookup loop (F-LO-1-10).

## I. Verdict command summary

    cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml
    tools/check-abi-freeze.sh
    cargo check -p veridian-kernel

Results recorded verbatim in `kernel/logs/solo-integration/audit-leftover-1.cmd.txt`.
TCG-only evidence; never claim hardware.
