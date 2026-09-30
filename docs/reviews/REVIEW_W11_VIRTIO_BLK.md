# REVIEW — `w11-virtio-blk` (PR #129 -> `wave1/integration`)

**Verdict: REVISE** — 0 critical / 0 major / 4 minor / 2 notes.

Reviewed at the merged head: lane `feat/w11-virtio-blk` @ `115e72ec4`
(union of lane commits `0c20319a1`/`350ecee85`/`115e72ec4` over merge
`201c83824`) atop `origin/wave1/integration` @ `4a50e814587b`. Merge
verified first: `git merge-base` = `4a50e8145` — the lane merged the
base before building, as required. Every claim below was re-derived
from the merged source; nothing in the PR text was trusted.

## Scope of the claim

The lane adds a virtio-blk device model to `vmm_smoke`
(`vmm_virtio::blk`, BLK_PCI_ID `0x1042`, one requestq,
IN/OUT/FLUSH/GET_ID, routed violations -> `DEVICE_NEEDS_RESET`) wired
into `linux_leg`'s mechanism-1 CF8/CFC PCI bridge at `00:02.0`, backed
by a generated 8 MiB scratch disk, plus a flat guest-RAM VA window
(`W11_GVA_BASE + gpa`) that `GpaMap::read` is re-pointed through —
with the kernel member's nested index-0 cap (`KERNEL_GPA` page 0) an
honest one-page hole (scratch-covered, census reads short-stop,
`set_mem_gap` fails overlapping descriptors).

## Re-derivation per axis

### 1. Merge + surface — clean

- `git merge-base HEAD origin/wave1/integration` = `4a50e814587b018c5…`
  = the review's pinned base. Merge-commit `201c83824` unions
  TRACK-U END rows and lib.rs END decls; zero committed conflict
  markers anywhere in the diff (`<<<<<<<`/`>>>>>>>`/`|||||||` absent
  from every added line).
- Wire/ABI: the diff touches only `vmm_smoke/`, `kernel/tests/r01a-host/`,
  `init/src/loader.rs` (`stage_span.limit` 3954->3958 + Re-aim
  comment — the established grant-band bookkeeping arm, with the
  failed first run captured at `v1-spandeny.log`), `docs/`,
  `kernel/logs/`, `.gitignore`, `TRACK-U-NATIVE-USERLAND.md`.
  **Zero `kernel/src`, `shared/`, or syscall-surface bytes moved** —
  `tools/check-abi-freeze.sh` passes at this head (verified live).
- LAPIC untouched: zero `lapic` hits in the production-code diff
  (the only occurrences are pre-existing context lines and log/doc
  text); w10's scope is clean.

### 2. The device model (`vmm_smoke/src/virtio/blk.rs`, 733 lines) — real, not a stub

- §5.2.4 cfg image: `BLK_CFG_LEN=36`, `capacity` live, all
  feature-gated fields zero; `BLK_PCI_ID=0x1042`, `BLK_CLASS=0x01_00_00`,
  `BLK_FEATURES = VIRTIO_BLK_F_FLUSH` only; non-transitional
  (VERSION_1 in the transport set).
- §5.2.6.4 state machine (`service`, blk.rs:395-612): chain pop →
  `request_descs` (indirect-shell filter — verified exactly right
  against queue.rs:887+819: the engine pushes the outer shell as the
  last `TableKind::Direct` entry then returns, so "last Direct iff any
  Indirect" is precise) → `nreal >= 2` → `mem_gap` overlap sweep →
  header shape (readable, >=16 B) → tail writable → type dispatch →
  direction gates → sector-window check
  (`sector.checked_add(sectors).map_or(true, |end| end > capacity)` —
  saturating, correct at the capacity edge) → 512-byte bounce-buffer
  transfer that bounds each chunk by BOTH desc tail and sector edge →
  status byte at `tail.addr + tail.len - 1` → `used.len` =
  `bytes+1` for IN/GET_ID else `1` → `complete_and_raise`.
- FLUSH is feature-gated (`features_accepted() & VIRTIO_BLK_F_FLUSH`);
  GET_ID writes the serial zero-padded to `GET_ID_LEN=100`.
- Ruling split verified: every protocol violation returns through
  `fail()` → `dev.set_needs_reset()`; backend `Err(())` completes the
  chain with `S_IOERR` (completion, not violation).
- `#![forbid(unsafe_code)]`, `no_std`, no alloc; every `try_into`
  uses `unwrap_or` (no panic path); rides `queue.rs`/`pci.rs`
  wholesale — no second virtqueue implementation (`walk_chain`,
  `pop_avail`, `complete`, `raise_queue_irq` are the engine's own).
- Write path persists: `backend.write` copies into the disk frames
  (`W11Disk::write` linux_leg.rs:606-627); IN reads return them (host
  round-trip pin green).

### 3. The leg glue (`vmm_smoke/src/linux_leg.rs`) — verified

- CF8/CFC bridge: `w11_cfg_decode` (linux_leg.rs:660-667) = enable
  bit + bus 0 + dev `W11_PCI_DEVNO=2` + fn 0, effective offset
  `(cf8 & 0xFC) + (port - 0xCFC)` — correct mech-1 decode. Dead slots
  get `bus_in_default` (all-ones) reads and dropped writes. CF8
  echoes the latched dword. BAR0 I/O range forwards to
  `io_read`/`io_write` only when `w11_present && iob != 0` and the
  port lands inside the window (dispatch :1746-1797, :1818-1867).
- Notify BAR page: `gmem_map`'d lazily on first NPF (EPT exits don't
  retire — correct diagnosis), bounded 8-try retry then named bound
  break (:2000-2039).
- Per-exit poll (:1645-1657): every serviced exit drains the queue
  when `queue_engine(Q_REQ).is_some() && !needs_reset()` — kicks are
  advisory; a missed doorbell can never stall the device. Claim true.
- Interrupt leg: `Inject{data}` → `vm_inject_interrupt(vm_cptr,
  data as u8)` (:830-832); Masked/Unmapped/Disabled drop silently
  (ISR still set — spec-conformant, see F-5 for the doc drift).
- `w11_present` gate (:1375): device exists only if the flat window
  AND the disk both committed — partial install → dead slot + census
  fallback, honest.

### 4. The flat-window claim — re-derived, CORRECT (the risky one)

- Index-0 cptr unresolvability re-derived from the kernel:
  `lookup_slot_cap`'s `cptr_has_remaining_bits` arm
  (kernel/src/cap/space.rs:2646) returns the *containing CNode's* cap
  when cptr bits exhaust — a nested index-0 leaf shares its cptr with
  the CNode and cannot be re-resolved. TRUE.
- Coverage enumeration verified page-class by page-class:
  - 2 MiB huge zero legs: minted at `CONSUMER_WORK_SLOT` (root slot),
    window-mapped **before** `cnode_move` into the zero-window CNode
    (:1000-1033). 4 KiB zero-fill: same pattern (:1066-1074).
  - Authored frames (ZPAGE/CMDLINE/GDT/ACPI/LAPIC_STUB): mint-time
    maps at root slots (:1172, :1187, :1214, :1233, :1244).
  - Payload window members (kernel + initrd): post-commit via
    `info.window_slot + ((first_slot + j) << 12)` (:1294) — every
    index except the single index-0 cap (`first_slot == 0` belongs to
    the kernel member only, by the info-page's `first_slot ==
    end_slot` chain contract). Exactly one hole: `KERNEL_GPA` page 0
    (:1287-1290).
  - Hole cover: scratch frame at `W11_GVA_BASE + hole` (:1308-1321);
    `GpaMap::read` short-stops on the hole page (:210-212 — verified:
    the hole sits at its containing rec's *start*, so spanning reads
    hit the rec boundary then the hole check; reads can't stride
    over it); `set_mem_gap(hole, hole+4096)` (:1370-1374) makes
    `service` fail overlapping descs `MemGap` (:413-419 — the sweep
    covers header/data/status descs BEFORE the header copy-out).
- `GpaMap::read` repoint (:196-225): the flat window is only the
  access path — the recs still decide which GPAs exist (unrecorded →
  break); `win_len==0` → the legacy map→copy→unmap path runs
  unchanged. The `SYS_FRAME_UNMAP`-tears-all-mappings rationale is
  verified against the syscall contract.
- MAX_MAPPINGS: every frame caps at 2 mappings (EPT + window) or 1 —
  under the `=4` ceiling. BAR3's single frame is shared by two views
  (window `ram_size` + guest GPA) — coherent because the transport's
  `msix_table_gpa()` reads the pinned base inside `win_len`.
- Honest-bound follow-through: an indirect *table* placed in the hole
  page is NOT covered by `mem_gap` (the sweep iterates chain descs,
  not table bytes) — it decodes from the zero scratch cover, and
  zeroed entries fail shape validation (`hdr.len < 16` → `HeaderBad`
  → NEEDS_RESET). Fails closed; noted, not a defect.

### 5. Evidence + bookkeeping — verbatim

- K leg (`kernel/logs/w11-virtio-blk/carrier-release.host-smp1-m512.log`):
  `w11 flat window gva=0x100000000000 len=0x3400000` (:5139),
  `w11 disk committed sectors=16384` (:5144),
  `w11 virtio-blk present: pci 00:02.0 id 0x1042` (:5145) — verbatim.
  Guest park is **w9-identical**: last guest line
  `[guest] [    0.000000] Calibrating delay loop...` (:69140) and the
  `w9 timer park census rip=0xffffffff810023ef` (:73054) matches the
  w9 lane's own log (`kernel/logs/w9-native-halt-console/…:75198`,
  same rip). Zero `w11 svc err`/`io_write err`/`bar3`/`notify` error
  lines — consistent with the guest parking before PCI enumeration.
- Honest bound verbatim: `virtio_blk`/`vda` probe line parked —
  `docs/tracku/W11_VIRTIO_BLK.md:113-117` names the w10 LAPIC-tick
  blocker explicitly; nothing fabricated.
- Sidecar `kernel/logs/solo-integration/w11-virtio-blk.cmd.txt`:
  TIMESTAMP/RUNNER/BASE/BRANCH/COMMITS/VERDICT/SCOPE/EVIDENCE/GATES
  all present; every log needle re-checked live above.
- Bookkeeping: `pub mod r_w11_virtio_blk;` at lib.rs END (after
  the ipc2 corr decl), TRACK-U `| w11-virtio-blk |` row at END
  (the missing MODS/ROWS self-admit is F-W11VB-REV-4),
  ADR names every bound (INTx-undeliverable, BAR3-internal-pin,
  gated-types-are-violations, index-0 hole, fixed capacity).
- Host pins: `r_w11_virtio_blk.rs` — 25 `#[test]` fns, all green at
  this head (re-run live: `25 passed`).

## Findings

### F-W11VB-REV-1 (m) — zero-length status desc escapes its descriptor: status byte lands at `tail.addr - 1`

`service` rules the tail desc on writability only
(`blk.rs:438` `if !tail.writable`) and never on `len`; the status
byte is then written at `tail.addr + u64::from(tail.len) - 1`
(`blk.rs:591`). A chain `[hdr, status(writable, len=0)]` passes every
gate (`nreal=2`, tail writable) and the model writes one byte at
`tail.addr - 1` — outside every offered descriptor (and still inside
the window, since `check_buffer` admits `len=0` at any
`addr <= mem.len()`). Only `tail.addr == 0` fails closed (wraps into
`Payload`). Spec-wise a status desc that cannot carry the byte is a
routed violation (`StatusBad` + NEEDS_RESET); today it silently
writes guest RAM one byte before the desc — the "every routed
violation" claim has a hole. Not covered by the 25 pins. Defect pin:
`defect_m_w11vb_rev1_zero_len_status_desc_must_rule`.

### F-W11VB-REV-2 (m) — request-type gate table misroutes the boundary values, contradicting the docs

`blk.rs:488` gates `10 | 11 | 13 | 14 | 15 | 16 | 17 | 18` as
`FeatureNotNegotiated`, falling through to `UnknownType` at :491.
Re-derived against the spec's assigned-behind-features set
(`GET_LIFETIME=9`, `DISCARD=11`, `WRITE_ZEROES=13`,
`SECURE_ERASE=14`, zoned `15..=21`):

- `GET_LIFETIME` (9) lands on `UnknownType` — yet the arm's own
  comment names it (`blk.rs:485` "GET_LIFETIME=10" — the number is
  also wrong), the `FeatureNotNegotiated` doc comment names it
  (`blk.rs:200`), and ADR §5 lists it among the gated violations.
- `10` is unassigned by spec but takes `FeatureNotNegotiated` — the
  author appears to have written 10 for GET_LIFETIME.
- `ZONE_FINISH`/`ZONE_RESET`/`ZONE_RESET_ALL` (19/20/21) — the rest
  of the zoned family the comment claims ("15..=18"; the family is
  `15..=21` in spec 1.3) — land on `UnknownType`.

Both variants latch `DEVICE_NEEDS_RESET` identically, so the
guest-visible consequence is nil — the defect is a mislabeled
violation class plus doc/code contradiction on explicitly named
types. Pins cover only 11 and 42; the boundary values are untested.
Defect pin: `defect_m_w11vb_rev2_type_table_boundaries`.

### F-W11VB-REV-3 (m) — BAR3 shadow/pin splices index the wrong byte lane when `off != CFG_BAR3_LO`

`w11_bar3_span` (linux_leg.rs:672-679) returns a range inside the
*value image* `[0, size)`, but the write splices use it as the BAR3
dword index: `sh[i] = val[i]` and `eff[i] = pin[i]` (:726-729), and
the read splice `bytes[i] = sh[i]` (:801-803). Correct only when
`off == 0x1C`. For any legal access at a different lane — a byte/word
at `0x1D`..`0x1F`, or a dword straddle from the `0x18` group —
cfg byte `off+i` maps to BAR3 byte `off+i-0x1C`, not `i`. Consequence:
the shadow accumulates lanes into wrong positions (so `guest_gpa =
shadow & !0xFFF` at :736 commits the internal page at a GPA the guest
never wrote), the forwarded `eff` splices the pin into wrong cfg
bytes (the transport stores a corrupted internal base), and cfg
read-back echoes the wrong lanes — all flatly contradicting the
ADR's "echoed bit-faithfully" claim for those access shapes.
Unreachable for spec-conformant enumeration (Linux issues aligned
dword BAR ops, verified at :711 `full` gate); reachable through legal
mech-1 lane arithmetic. Defect pin:
`defect_m_w11vb_rev3_bar3_splice_lane_index`.

### F-W11VB-REV-4 (m) — missing `successor_admits` self-admission: the lane's mod/row were never admitted into MODS/ROWS

lib.rs:10632-10634 states the shared admit-table convention verbatim:
"every pub mod declared in this crate plus every `| lane |` ledger row
label is a legal successor for last-mod / last-row pins" — each lane
admits its own names so predecessor END pins stay green when a later
lane lands on top. The w11 lane added `pub mod r_w11_virtio_blk;` and
the `| w11-virtio-blk |` row at END but never added
`"r_w11_virtio_blk"` to MODS nor `"| w11-virtio-blk |"` to ROWS —
re-checked live: neither string appears in lib.rs. Consequence: every
predecessor `own_mod_last`/`own_row_last` pin that the admit table
exists to keep green went red on this merge (a measurable slice of the
639 pre-existing census reds is this lane's own avoidable drift).
Every recent lane self-admitted (w9, w10, ipc2 — `Re-aim … admitted
sorted` markers); the gap is this lane's. Defect pin:
`defect_m_w11vb_rev4_mods_rows_self_admit`.

### F-W11VB-REV-5 (n) — BAR3 honest-bound gaps: probe-lookalike wedge, rewrite can never remap, dead NPF arm

- The probe heuristic `full && (val & !0xFFF) == 0xFFFF_F000`
  (:710-721) classifies a *real* base write whose address bits are
  all-ones-in-mask as a size-probe: `written=false`/`probe=true`
  latch, cfg echo then returns the transport's size-mask answer, and
  the gmem/window commit never runs — guest MSI-X table writes NPF
  into the generic ept-repeat bound, so the interrupt leg wedges
  while queue service continues. Guest-reachable only by choosing a
  `0xFFFFFxxx` base (ROM space real allocators never pick); the ADR
  names the RAM-collision bound but not the lookalike bound.
- A BAR3 *rewrite* can never succeed: the second commit attempts
  `vspace_map_frame` at the already-occupied `W11_GVA_BASE +
  ram_size` (:739-742) → refused → `bar3 map failed` — while the cfg
  read-back still echoes the new base; the doc doesn't name it.
- The "eager map failed" NPF arm (:2044-2058) is dead code:
  `w11_bar3_gpa` is only assigned inside the *success* branch (:753),
  so an NPF can never land on it — the real failure mode (NPF on a
  base that failed to map) falls through to the generic ept bound.
  Harmless, but the bound's text is unreachable.
Defect pin: `defect_n_w11vb_rev5_bar3_bounds_unnamed`.

### F-W11VB-REV-6 (n) — doc-vs-code drift

- ADR §3 (:52) names the leg backend `LegDisk`; the type is `W11Disk`
  (linux_leg.rs:601).
- ADR §4 (:104) says `Masked`/`Unmapped`/`Disabled` "log bounded";
  `w11_service` drops every non-`Inject` decision silently
  (:830-832 — no log exists). Tracku §2 correctly says "complete
  the chain silently" — the ADR's wording is the off one.
Defect pin: `defect_n_w11vb_rev6_adr_names_legdisk`.

## Withdrawn / verified-consistent

- *Indirect-shell ordering* (candidate: `request_descs` rposition
  could misidentify the shell in a mixed chain): withdrawn —
  `walk_chain` returns immediately after `walk_indirect`
  (queue.rs:819) and the shell is pushed `Direct` before the table
  entries (:887), so the last `Direct` is exactly the shell whenever
  any `Indirect` exists.
- *Descriptor bounds/cycles*: engine covers them — `check_buffer`
  (in-RAM), `mark_visited` (cycles), `ChainTooLong` (qsize budget
  shared across direct+indirect), `AvailIdxJump`/`AvailRingIndex`,
  nested-indirect refusal, table bounds; all engine errors ride
  `BlkError::Transport(Queue(..))` + NEEDS_RESET.
- *Writes into the BAR3 pinned page*: `win_len` extends over it, so
  descs may overlap the MSI-X table page — guest-owned fiction either
  way (the page exists only to back the guest's own BAR); noted as
  consistent-with-design, not a defect.

## Evidence

- `cargo test --lib r_w11_virtio_blk`: **25/25 green**.
- Full suite `RUST_MIN_STACK=16777216 cargo test --lib` from `/`:
  7227 pass / 639 fail / 19 ignored — every failure is a
  sibling-lane census literal (`*_census`/`*_bookkeeping` class);
  zero failures touch w11/virtio/blk. Pre-existing expected-red
  drift, classified not chased.
- `bash tools/check-abi-freeze.sh`: **PASS** (frozen surface
  identical; drift rows covered by amendments).
- `cargo check -p vmm_smoke --target x86_64-unknown-none`: clean.
- Review pin: `kernel/tests/r01a-host/src/r_rev_w11_virtio_blk.rs`
  (re-derivation pins green; the five `defect_*` pins are
  expected-red and assert the CORRECT state — they flip green only
  on a corr fix with zero downstream edits).

[Written by Devin](https://app.devin.ai/sessions/ca88806158204b22bddbbfaaccb2fbd6)
