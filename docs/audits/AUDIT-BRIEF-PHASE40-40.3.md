# AUDIT BRIEF — Phase 40.3: the libveridian wrapper-fidelity audit v2 (H)

| | |
|---|---|
| **Auditor** | Devin (lane `p40/3-wrapperaudit`) |
| **Repo** | `~/repos/veridian-os` |
| **Pinned HEAD** | `a529ed64` (hoplite/parion-f1e092d0 at lane start — the freeze-landed head) |
| **Date** | 2026-09-22 |
| **Cycle state** | Phase 40 (R0.12) — the ABI/wire freeze phase. Row 40.3 asks whether the userland face (`libveridian`) faithfully exposes what 40.2 froze. |
| **Normative anchors** | `docs/ring0/ABI-FREEZE-1.0.md` (the freeze — 74 implemented rows), `libveridian/` (the wrapper crate), `shared/src/syscall_abi.rs` (the const truth), `init/src/runtime.rs` (the consumer that bypasses the lib), `PLAN-PHASE40.md` row 40.3 + rulings |

---

## 1. Mission

Answer one question against the landed freeze: **does `libveridian`
faithfully expose the frozen ABI?** Three sub-questions, verbatim from
row 40.3 — coverage (every frozen row: does a wrapper exist?), shape
fidelity (register/arg shape + error decode + cap-slot conventions vs
the freeze's per-row fields — a silent divergence is a finding at
major), and the trap (wrappers emitting a non-frozen surface or a stale
row). Plus the F-22-9 closure the row carries: land the first
executable fidelity pins — per-wrapper doctests or a
`wrapper_fidelity` host-pin module, whichever the code actually
permits — so wrapper-fidelity coverage exists *and is pinned*.

The audit reports findings; a trivial mechanical fix may land in-lane;
a semantic divergence is a FINDING only — never silently "fixed"
inside an audit (P40-R6).

## 2. The review (verbatim scope)

> F-22-9's coverage deferral closed: every allocated row 0–79 audited
> to (wrapper exists, signature matches R0_E1 verbatim, doctest
> exercises an honest call sequence). The base is honest: wrappers
> cover the allocated set (r38-k 'Missing wrappers: none'), **zero
> doctests today** — the leg's real work is the doctest surface plus
> the row-by-row fidelity verdict table. Gaps land as
> wrappers/doctests authored inside `libveridian/` only — never a
> syscall change, never `assert!(true)` filler (P40-R6).

Every row below was re-derived from `libveridian/src/syscalls.rs`
source against `docs/ring0/ABI-FREEZE-1.0.md` §3.1–3.7 per-row fields —
not from prior NOTES tables.

## 3. Orientation — what the audit walked

- **The wrapper surface.** `libveridian/src/syscalls.rs` (1499 lines)
  carries 91 `pub fn`: 2 raw helpers (`syscall` 5-arg / `syscall7`
  7-arg), custom `asm!` wrappers for the IPC block (rows 1/2/33/34),
  `vcpu_run`, `vcpu_regs`, `gmem_map_range`, `device_claim`,
  `device_cfg`, `interrupt_msi_bind`, `dma_domain_getfault`, and
  convenience/`syscall()`-based wrappers for everything else.
  `syscall()` zeroes R9 and R12–R15 on every call (the F-22-10
  fail-closed hygiene); `syscall7()` puts arg6→R9, arg7→R12.
- **The truth.** `docs/ring0/ABI-FREEZE-1.0.md` §3 per-row fields are
  normative: Args(in) registers, Out registers, Errors, Authority.
- **The executable constraint (why pins, not doctests).** Verified
  live in-lane: `cargo test -p libveridian --doc` cannot run — the
  workspace `.cargo/config.toml` pins `[unstable] build-std`, so the
  doctest harness builds a duplicate `core` and dies on E0152. Even
  if it linked, `libveridian/src/allocator.rs` holds
  `#[global_allocator]` + `#[alloc_error_handler]` — lang items that
  would seize any host binary's allocator. **The code permits the
  `wrapper_fidelity` host-pin module, not doctests** — the plan's
  own escape clause resolves to the module.

## 4. Coverage matrix — every frozen row classified

Method: machine-derived — every `SYS_*` const appearing in a
syscall-number position (`inout("rax") SYS_X =>` or `syscall(`/
`syscall7(` first arg) was enumerated and joined to its enclosing
`pub fn`. Result, verbatim:

| Class | Count | Rows |
|---|---|---|
| **wrapped** | **74** | every implemented row: 0–66, 70, 71, 73–77 |
| **not-wrapped-by-audience** | **6** | 67–69 (reserved-typed → `SYS_ERR_DMA_UNSUPPORTED`), 72 (`SYS_VCPU_SREGS`, A-30-1 named-not-consumed — merged into row 71), 78/79 (reserved-unknown) |
| **not-wrapped-gap** | **0** | none |

- Multi-wrapper rows: 2 (`ipc_receive` + `ipc_receive_zero_copy`),
  30 (`vspace_map_frame` + `vspace_map_frame_into`), 27
  (`tcb_fault_reply` + 4 action sugar fns), 71 (`vcpu_regs` + 4 reg
  sugar fns), 39 (`vspace_map_anon` → `request_heap`), 75
  (`device_cfg` + read/write sugar). 91 pub fns total over the 74
  rows — richer than 1:1.
- The six reserved rows correctly carry no wrapper — the lib has no
  door for a row that returns `SYS_ERR_DMA_UNSUPPORTED`/`u64::MAX`
  unconditionally. Classified *by-audience*, not gap.

**Verdict: 74/74 frozen rows wrapped; 0 gaps.**

## 5. Shape fidelity — per-row verdicts

Every wrapped row was checked against its freeze per-row fields:
arg→register placement, out-register decode, cap-slot conventions,
and the reserved-zero/fail-closed surface. The full
row×register×verdict table lives in §10's method note + the r40_3
pin table; divergences and narrowings are called out below.

### 5.1 Register/arg maps — verified faithful (68 rows clean)

- **IPC block (1, 2, 33, 34).** `ipc_send` emits RDI=ep, RSI=word0,
  RDX=label, R10=extra_words, R8=extra_ptr, R9=extra_caps,
  R12=cptrs_ptr — the frozen map verbatim, including the
  Option<Capability>→flat `[u64;3]` cptr extraction. `ipc_receive`/
  `ipc_receive_zero_copy` put R14=out_ptr (the F-22-2 corrected
  convention — the stale RSI out channel is gone). `ipc_call` emits
  SEND regs + R14=out + R13/R15 zeroed, and correctly does **not**
  map RDI/RSI into reply badge/sender_tid (reply carries
  RAX/RDX/R9/R12 only — the stale-echo bug is fixed and pinned).
  `ipc_reply_recv` emits R10=0 and **fails closed locally**
  (`length > 1 → u64::MAX` before the boundary) — ADR-0010 verbatim.
- **VM family (50–59, 71, 73, 74, 76).** `vcpu_run` captures the
  exit triple via lateout RDX/R8/R9. `vcpu_regs` keeps RDX/R10 inout
  (the r27_8 kernel-write-visible pin). `gmem_map_range` inout RDX
  (gpa in → pages out), R10=perms, R8=page_count, R9=slot_base.
  `gmem_map_iomem` matches the A-32-1 normative text (RDI=gmem,
  RSI=iomem, RDX=gpa, R10=perms). `vm_inject_interrupt`,
  `vm_set_{msr,io}_intercept` map cleanly.
- **DMA domain (60–66).** `dma_domain_create` exposes the full
  three-arg surface. **`dma_map` emits the ratified RSI=iova /
  RDX=frame_cptr order** (the abi_gates-pinned swap). Attach/detach
  carry the device in **R8**. `dma_domain_getfault` lateouts
  RSI=reason, RDX=iova, R10=attachment id. `dma_domain_quiesce`,
  `dma_unmap` clean.
- **Device/broker (70, 75, 77).** `device_claim` emits the
  fail-closed reserved-zero surface verbatim (R9/R12–R15 = 0,
  `SYS_ERR_CLAIM_INVALID` guarded) and returns RDX=generation.
  `device_cfg` inout RDX (dir in → dword out). `interrupt_msi_bind`
  inout RDX (notification in → msg addr out) + lateout R8→data +
  R10=badge + R9=out_slot. `device_claim_target` packs
  `ns<<56 | (id & 0xFF_FFFF_FFFF)` — bits 55:48 stay zero.
- **Core (0–49 remainder).** `tcb_fault_reply` spreads five
  per-action args RDX/R10/R8/R9/R12 via `syscall7` in frozen order.
  `virtio_setup_queue` spreads queue_size/desc/avail/used over
  RDX/R10/R8/R9 via `syscall7`. **`virtio_bind` correctly places
  `device_handle` in R10** (the unused RDX slot is zero-padded —
  the classic wrong-register trap shape is handled).
  `tcb_fault_get_snapshot` puts RSI=out_ptr with RDX/R10/R8/R9/R12
  zeroed. Retype/copy/mint/move/revoke, frame/vspace, tcb
  lifecycle, signal/wait, policy/migrate/affinity/ioport/interrupt
  rows all emit the frozen arg order.

### 5.2 Error decode — honest (with the narrowings in §6)

Typed bands are decoded honestly where the frozen error alphabet is
wide: `vm_create`/`vcpu_create` test `>= SYS_ERR_VM_INVALID`,
`dma_domain_create`/`dma_map`/`dma_unmap`/`dma_domain_quiesce`/
`dma_attach_device`/`dma_detach_device` test `>= SYS_ERR_DMA_INVALID`,
the MAX-coded rows test `== u64::MAX`, and `Result<_,u64>` wrappers
return the raw code unmodified (MAX-9 informational passes through —
the caller can distinguish it, correctly).

### 5.3 Cap-slot conventions

- `ipc_send`/`ipc_call`/`ipc_reply_recv` extract
  `cap_transfer[i].object_ref` into a flat `[u64;3]` cptr array and
  pass `cptrs_ptr` (0 when none) — matching the kernel's
  `resolve_send_caps` convention (verified in-tree comment + the
  freeze's cap-slot field).
- Out-side cap slots: `ipc_call`/`ipc_reply_recv` map R12→
  `out.cap_slots[0]` only when `extra_caps_count > 0` — frozen
  slot0 convention.
- `device_claim`'s anchor slot and `interrupt_msi_bind`'s
  `out_slot` land in R8/R9 per the freeze.

## 6. Findings ledger

| ID | Sev | Finding | Location | Disposition |
|---|---|---|---|---|
| F-40-3-1 | **M** | `tcb_configure` cannot express the frozen **R9=`initial_rdi`** arg (row 17). It rides `syscall()`, which hardwires R9=0 — the frozen arg6 surface is simply absent. This is not theoretical: `init/src/runtime.rs:533` ships a private `tcb_configure_rdi` that hand-rolls `syscall7` to pass `initial_rdi` — a live production bypass of the lib for a real consumer need (DDENV vaddr → child's first RDI). | `libveridian/src/syscalls.rs:326` | 40.x fix row or amendment — add a `tcb_configure_rdi`-style sibling or widen the wrapper |
| F-40-3-2 | L | `vm_create`/`vcpu_create`/`vm_derive_gmem` (rows 50/51/59) hardwire **RSI=dest_cnode=0** — mint-into-root only. The freeze allows any dest CNode+WRITE; today's only consumer (`vmm_smoke`) mints into root, so the narrowing is unexercised but real. NB: `dma_domain_create` on the same pattern *does* expose dest_cnode — the surface is inconsistent. | `syscalls.rs:540,555,795` | 40.x or later — add `_into` siblings (like `vspace_map_frame_into`) |
| F-40-3-3 | M | `ipc_send` returns `()` — **RAX discarded**, so the row-1 out surface (0 \| MAX; MAX-1/MAX-10 on wake; MAX-2 post-commit copyout) is inexpressible. A silent swallowed-error per the row's rubric. | `syscalls.rs:75` | 40.x — return the code (or `Result<(),u64>`) |
| F-40-3-4 | L | `print` returns `()` — RAX (0 \| MAX) discarded. Same swallow class; graded lower only because row 4 is the debug/console path (the sole reachable error is a bad-ptr MAX from a caller bug). | `syscalls.rs:416` | fold into F-40-3-3's fix row |
| F-40-3-5 | I | IPC wrappers hardwire **R15=0** (timeout) on rows 1/2/33/34 — the frozen `R15=timeout` arg is inexpressible. Deliberate C1 hardening ("never arm a deadline from stale user r15"), documented in-source; conformant (0 = block-forever) but narrower than the frozen surface — recorded so an amendment adding timeout plumbing knows the wrappers must widen too. | `syscalls.rs` (all four IPC asm blocks) | none — deliberate; amendment-gated if timeouts ever land |
| F-40-3-6 | I | `ipc_send`/`ipc_call` pass `extra_words`/`extra_caps` counts **unclamped** against the frozen bands (0..7 / 0..3). A `MessageRegisters` with `length > 8` emits an out-of-band R10; the kernel bounds/rejects, so the wire stays safe — but the wrapper silently propagates the caller's bug rather than fail-closing locally the way `ipc_reply_recv` does for `length > 1`. | `syscalls.rs:75,151` | optional fail-close hardening, same class as ADR-0010's |

**Findings summary: 2 M (F-40-3-1, F-40-3-3), 2 L, 2 I. Zero
register-swaps, zero cap-slot errors, zero stale rows.**

## 7. The trap — non-frozen/stale surface

Enumerated every emitted opcode (§4 method): all 74 map to frozen
implemented rows. Zero wrappers emit a reserved const
(`SYS_DMA_RESERVED_67/68/69`, `SYS_DEVICE_RESERVED_71–79`), and zero
emit a named-not-consumed verb (`SYS_VCPU_SREGS`, `SYS_DMA_DOMAIN_
SET_NOTIFY`). The `SYS_DEVICE_RESERVED_*` dual-name aliases exist in
the const file but are never used as opcodes — wrappers use the real
verb names. **Trap: clean.**

## 8. F-22-9 — the discharge, and what landed

The row's closure condition is **wrapper-fidelity coverage exists and
is pinned**. Landed:

- **`kernel/tests/r01a-host/src/r40_3.rs`** — 26 pins in two layers:
  - **EXECUTED (6)** — `libveridian/src/{types,ipc,syscalls}.rs` are
    mounted verbatim into the host suite (`crate::types`, `lv_ipc`,
    `lv_syscalls`) so the pins run the real code:
    `device_claim_target` packing (incl. the 48-bit mask +
    reserved-zero band), `CapType` discriminants vs the frozen
    `CAP_TYPE_*` alphabet (19/19), `CapRights` bits vs `CAP_RIGHT_*`,
    `MessageRegisters`/`RecvOutput` payload shapes, and the registry
    (`ServiceName`/`RegisterRequest`/`LookupRequest`) codec
    round-trips incl. wrong-op fail-close.
  - **STRUCTURAL (20)** — `read_anchor` needles over the emitted
    text: the 74-row coverage matrix as code (`WRAPPED` —
    wrapper-exists + opcode-emitted per row), the trap
    (`NEVER_EMITTED`), per-row register maps and out shapes
    (IPC 1/2/33/34, FAULT_REPLY spread, VSPACE_MAP_FRAME,
    VCPU_RUN/REGS, GMEM_MAP_RANGE, DMA 62/64/65/66, DEVICE_CLAIM's
    fail-closed zeros, DEVICE_CFG, MSI_BIND, virtio extended args),
    the honest error-decode bands, the zero-doctest/allocator state,
    and the audit's known divergences pinned **as state** (a fix row
    must touch the pin — surfacing the change).
- **`kernel/tests/r01a-host/src/lib.rs`** — the hand-mirrored
  `syscall_abi` facade (13 hand-copied consts, "keep in sync"
  comment) is replaced by a `#[path]` mount of the real
  `shared/src/syscall_abi.rs` — verified lossless (all 13 consts
  exist verbatim in the real file). This removes a genuine
  drift-prone copy of the frozen surface **inside the suite that
  pins the freeze** — mechanical in-lane fix under the audit's
  trivial-fix clause (it changes no production code and only widens
  what the suite resolves).

F-22-9 is discharged: the zero-doctest state is real and now
*explained* (E0152 + allocator lang items — verified, not assumed),
the code permits exactly the `wrapper_fidelity` host-pin module the
plan names, and that module exists and runs green.

## 9. Method

Machine-derived everywhere the claim allows: emitted-opcode census
by regex over `syscalls.rs` fn bodies (74/74 verified 1:1 against the
freeze's implemented set); every flagged row's asm block read
verbatim and compared field-by-field against `ABI-FREEZE-1.0.md`
§3.1–3.7; the `initial_rdi` consumer evidence traced through
`init/src/runtime.rs`; the doctest impossibility **probed live**
(E0152 reproduced, then the probe reverted — `syscalls.rs` restored
byte-identical). No claim rests on the r38-k/r39-k NOTES tables
alone — they agreed, but this audit re-derived.

## 10. Output

- `docs/audits/AUDIT-BRIEF-PHASE40-40.3.md` — this brief.
- `kernel/tests/r01a-host/src/r40_3.rs` — 26 pins (6 executed,
  20 structural).
- `kernel/tests/r01a-host/src/lib.rs` — r40_3 registration +
  libveridian/`syscall_abi` real-file mounts.
- `kernel/logs/solo-integration/r40-3-wrapperaudit.cmd.txt` — run
  record.
- `PLAN-PHASE40.md` — one ledger row.

## 11. Rules honored

P40-R4 (freeze text untouched — this audit reads it, doesn't amend);
P40-R6 (no `assert!(true)` filler — every pin asserts real emitted
text or executes real code); lane scope (`libveridian/` read-only
this lane — zero modifications; findings reported, not fixed; the
one in-lane change is the host suite's own mirror, mechanical and
fidelity-improving); no `cargo fmt --all`; ≤2 commits
`phase40 40.3:`; parallel lanes untouched (39.6/U12/G-rev-2 files
unread-and-unmodified).
