# BASELINE-PHASE4 — Step 0 evidence pack

Date: 2026-08-18 · Phase: 4 (User-space sandboxing / Ring 3 migration) · Step 0 (before any code)

## Verdict

`PHASE4_BASELINE` — all preconditions verified. Branch `phase4-user-space-sandboxing`
created from `PHASE3_CLOSURE_HEAD`; porcelain 0; seals and frozen branch resolve
byte-identical; toolchain + QEMU re-verified; VirtIO Core sandbox source confirmed at
the sealed HEAD.

## 1. Branch

| Item | Value |
|---|---|
| Base (PHASE3_CLOSURE_HEAD) | `00bc98ddf8519fb8398db988ea123a80ecf2e6a0` |
| New branch | `phase4-user-space-sandboxing` |
| Worktree | `/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-phase4-wt` |
| Worktree HEAD | `00bc98ddf8519fb8398db988ea123a80ecf2e6a0` (== base) |
| Porcelain | 0 dirty entries |

## 2. Seals (immutable, resolve identically)

| Seal | Ref | Value |
|---|---|---|
| A | `refs/seals/r02b-i3b-head` | `4d69764b517be78eac1305c93c4fa8737abf8f5a` |
| B | `refs/seals/r02b-i3ar2-evidence` | `552c5e7dcd6f4e88de99d3313360ad5a4e56df1f` |

## 3. Frozen WIP (immutable, preservation only)

| Item | Value |
|---|---|
| Ref | `refs/heads/frozen/phase4-inflight` |
| Value | `0956f7229b19813e8000e05fa6ece3698e1814a3` |

See `kernel/docs/phase4/MERGE-MAP-PHASE4.md` §0 for the frozen-WIP treatment
declaration (no design input; preservation artifact only).

## 4. Toolchain + QEMU

| Item | Version |
|---|---|
| rustc | `1.99.0-nightly (11177f223 2026-08-02)` |
| cargo | `1.99.0-nightly (7c83d4cc0 2026-07-29)` |
| QEMU | `10.2.1 (Debian 1:10.2.1+ds-1ubuntu3.1)` |

## 5. VirtIO Core sandbox (sealed adaptation source, Obj 1)

| Item | Value |
|---|---|
| Repo | `/mnt/c/Users/leo1l/veridian-virtio-core-sandbox` |
| Branch | `main` |
| HEAD (sealed) | `11b09fe335bf0b47ebd00b7849f95c634feb2f74` |
| Porcelain | 0 dirty entries |
| Workspace crates | `virtio-core`, `virtio-queue`, `virtio-device-model`, `virtio-mock` (test), `virtio-test-support` (test), `virtio-fuzz-support` (fuzz/replay) |
| Core policy | `#![no_std]`, `#![forbid(unsafe_code)]`, zero dependencies (core/queue/device-model) |

Provenance record (sealed intake, Path A): `veridian-os-phase2-verification/intake/PHASE2-SANDBOX-BASELINE.md`
§1.3 — intake PASS (build rc=0, 569 passed / 0 failed, deterministic replay
`vio6-replay`/`vio8-replay` ok). Re-verified this session: HEAD and porcelain above.

## 6. Existing kernel infrastructure inventory (read-only, not re-authored)

Confirmed present in the Phase 3 closure tree and reused as the Phase 4 substrate:

- `kernel/src/cap/` — seL4-style capability system (`Capability`, `CNode`, `CDT`,
  `UntypedMemory`, `CSpace` in `space.rs`).
- `kernel/src/syscall/` — syscall ABI (39 syscalls incl. `SYS_CNODE_MINT/MOVE/REVOKE`,
  `SYS_FRAME_MAP/UNMAP/PROTECT`, `SYS_VSPACE_*`, `SYS_IOPORT_ENABLE`).
- `kernel/src/arch/x86_64/syscall.rs` — `syscall`/`sysret` trampoline (STAR/LSTAR/FMASK/
  GS_BASE), user CS/SS in `gdt.rs` (`USER_CS=0x23`, `USER_DS=0x1B`).
- `kernel/src/loader/` — ELF loader (`load_elf` → entry point) + `spawn_user_process`
  (PML4 per process, user stack, telemetry/initramfs user mappings, process CSpace root,
  `create_user_thread`).
- `kernel/src/sched/` — TCB + scheduler (`create_user_thread`).
- `kernel/src/pci/` — PCI ECAM enumeration (`ecam.rs`, `device.rs`, `topology.rs`).
- `kernel/src/platform/broker/` — `DeviceBroker` + `DmaDomainAuthority` (authority.rs).
- `kernel/src/iommu/` — Intel VT-d + AMD-Vi with the real `DmaDomainAuthority` gate
  (Phase 3 scope, complete — no IOMMU hardware changes this phase).

Conclusion: the ring-3 launch substrate (ELF load → user address space → user thread →
sysret) and the capability system already exist; Phase 4 ports VirtIO Core, adds a
thin gated PCI-virtio transport, and extends the broker→CSpace handoff with
broker-authorized DMA/VirtIO capabilities.
