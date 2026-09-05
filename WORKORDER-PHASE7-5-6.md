# WORKORDER-PHASE7-5-6.md — Super-detailed hand-off plan for Fases 7.5 (D1 storage) and 7.6 (E1 re-review + E2 doc)

Audience: an implementing AI session with direct repo + build + QEMU access.
Author: architect-of-record (solo phase-7 line). Status: RATIFIED for hand-off.
Everything below is verified fact unless explicitly marked otherwise. When
you discover a contradiction with this document, STOP and re-verify before
acting on either claim — do not silently pick one.

---

## 0. Base state (do not re-derive; verify once)

| Item | Value |
|---|---|
| Repository | github.com/leo7martins/veridian-os, branch `solo-integration` |
| Expected head at start | `a051c995398aaa282f22b897dc5d0a4f966d96db` (7.4/C1+C3). If the remote moved, `git log` first and re-baseline your understanding of the delta before editing. |
| PR | #1 (`solo-integration` → `phase5-reconciled`), draft, open. Do NOT merge or close it. |
| Toolchain | pinned `nightly-2026-09-02` via `rust-toolchain.toml`. Never change it. |
| Targets | `x86_64-unknown-none` (kernel) — workspace `.cargo/config.toml` sets build-std + `-C code-model=kernel -C relocation-model=static -Tkernel/linker.ld` (kernel only). |
| Hypervisor in sandbox | QEMU/TCG ONLY. **No KVM, no invtsc** (TCG refuses to expose CPUID.80000007H:EDX.invtsc). Anything requiring KVM is HOST-GATED: run-by-owner, no waiver, STOP-and-report (the WS4-CANON-1 precedent). |
| PowerShell | **absent** in the sandbox; the twin `validate_phase6.ps1` must run on the owner's Windows/WSL host (PowerShell 5.1). Same STOP-and-report rule. |
| Completed phase-7 steps | 7.0 A0 (PMM reservations), 7.1 Phase-6 S3–S7 CLOSED (see `kernel/docs/phase6/`), 7.2 A1+A2 (teardown), 7.3 A3 (`SYS_PROCESS_EXIT`), 7.4 C1+C3 (IPC timeouts + copyout contract). Read `PLAN-PHASE7.md` section "Sequencing" for the per-step records — it is the authoritative ledger. |

### Environment landmines (each one already cost a debugging cycle — respect them)

1. **Host tests must run from a NEUTRAL CWD** (`cd /`), not from inside a
   worktree: `.cargo/config.toml`'s build-std leaks E0152 otherwise.
   Canonical form:
   `cd / && RUST_MIN_STACK=16777216 cargo test --manifest-path <repo>/kernel/tests/<crate>/Cargo.toml --no-fail-fast -- --test-threads=1`
2. **RUST_MIN_STACK=16777216** is mandatory for the host suites (large
   on-stack structs in debug builds; without it you get phantom stack
   overflows — historical ledger #15).
3. **Identity checks are fresh-vs-fresh ONLY.** Any incremental target dir
   produces misleadingly small diffs. Use a dedicated, freshly `rm -rf`ed
   target dir per comparison, and never let a feature build overwrite the
   default binary you are inspecting (this exact false-FAIL bit the author
   twice; `tools/validate_phase6.sh` CHECK-10 carries the fix).
4. **`cargo fmt` on the kernel crate reformats ~76 files (CRLF)** — never
   run it broadly. Format only the hunks you touched, by hand.
5. **Interpreter heredocs are blocked** by the platform's source-control
   guard. Build binary fixtures with `printf` octal escapes or script
   FILES, not `python3 - <<EOF`.
6. **sha2 must keep `features=["force-soft"]`** in `kernel/Cargo.toml`
   (upstream SHA-NI codegen regression on the soft-float target; the
   force-soft software path is the correct choice for boot-time hashing
   anyway).
7. Lock-order law (inviolable): `CAP_SPACE→CDT`, `CAP_SPACE→THREADS`,
   never hold `THREADS`/`CORE_QUEUES` across VMM edits, never take
   `CAP_SPACE` under a `CORE_QUEUES` lock (the A3 reaper and
   `delete_thread` show the sanctioned drop-then-act patterns).
8. Fail-closed over panic on any syscall-reachable path (TLB-1 rule).
9. **Never weaken/skip/delete a test to make a gate pass.** Fix causes.
   The pmm_reservation gate went from 4 skips to 0 that way.

### The evidence/commit protocol (every step, no exceptions)

1. Implement → self-review → fix → re-review, until a review pass finds
   nothing (the owner's standing methodology; 7.0 needed 3 passes, 7.3
   found two real defects in review-by-boot).
2. Gates per kernel-touching step:
   - `cargo check -p veridian-kernel --target x86_64-unknown-none` rc=0
   - `cargo check/build -p veridian-kernel --target x86_64-unknown-none --features <the step's profile>` rc=0
   - host suites: r01a-host (expect 931/0/19 at base; new tests raise the
     count), phase5-component-manifest (lib 268+…/0, integration 453/0;
     consumer+collection subset is fine for inner loops), phase5-platform-adapters (1109/0)
   - QEMU boot smoke for the touched profile with the marker grep
   - default-identity sanity ONLY if you touched default-reachable code:
     fresh target dir, `llvm-objcopy -O binary`, compare vs the G2-era
     baseline `kernel-g2fresh.bin` if you have it, else symbol-level:
     `llvm-nm | diff` against the previous head's build; zero NEW symbols
     unless your change is legitimately core-ABI (the A3/A4 precedent:
     new syscalls are core ABI and may add symbols; opt-in
     `component-manifest` wiring may not).
3. Evidence artifact: `kernel/logs/solo-integration/<step>-<name>.cmd.txt`
   — the repo gitignores `*.log` except whitelists; `.cmd.txt` sidecars
   ARE the durable evidence form (timestamp, runner, features, backend,
   commands, markers with LINE NUMBERS, root-cause narratives for every
   FAIL you diagnosed, gates). Read two existing ones first:
   `roottask-boot.cmd.txt` and `process-exit-a3.cmd.txt` are the style.
4. Update `PLAN-PHASE7.md`'s Sequencing section for your step (DONE +
   one-paragraph record + evidence pointer), then commit with a message
   in the established style (read `git log --oneline -12` first).
5. Publish to `solo-integration` only (never touch `phase5-reconciled` or
   `main`; PR #1 stays open).

### The component payload pipeline (needed for any new ring-3 evidence)

Established pattern — copy it exactly (see `roottask/`, `provider_svc/`,
`roottask_exit/`, `ipc_timeout/` crates and `kernel/payloads/<name>/`):

1. New workspace member crate at the repo ROOT (e.g. `storage_d1/`):
   `#![no_std] #![no_main]`, own linker script `<crate>.ld`
   (ENTRY(_start), `. = 0x400000`, PHDRS text r-x / rodata r-- / data rw-,
   /DISCARD/ eh_frame+notes). NO g3_dma section unless you are the G3
   driver (that section is `agent.ld`-specific).
2. Build:
   `RUSTFLAGS="-C link-arg=-T<crate>/<crate>.ld -C relocation-model=static" CARGO_TARGET_DIR=<fresh dir> cargo build --release -p <crate> --target x86_64-unknown-none`
3. `sha256sum` the ELF → add the pin to
   `kernel/src/component/consumer.rs::PINNED_COMPONENT_HASHES` (the array
   of `("name", [u8;32])`).
4. Manifest `manifest.vcmf` = VCMC container:
   `VCMC` + count(u8) + abi_major=1 + abi_minor=0 + root_index=0 +
   u32-LE offset table (frame starts at 8+4*count) + frame(s).
   Each frame = `VCMF\n` + source text:
   `manifest_version = "3.0"`, `component_id = "org.veridian.<nonunderscore>"`,
   `component_version = "1.0.0"`, `architecture = "x86_64"`,
   `execution_backend = "native"`, `[entrypoint]`, `kind = "native_symbol"`,
   `target = "<tar member name>"`.
   Build with `printf` octal escapes (offset table bytes!); verify with
   `od -A d -t x1` (offset 0: `56 43 4d 43 01 01 00 00 …`).
5. Initramfs: extract the members of the reference tar
   (`/tmp`… your boot ESP) and re-tar with
   `tar --format=ustar -cf new.tar <members…> <payload> manifest.vcmf`.
   ustar magic at offset 257 MUST be `75 73 74 61 72 00` ("ustar\0") —
   plain GNU tar writes "ustar  " and the kernel walker will reject it.
6. Boot kernel profile `--features component-manifest` (+ anything else
   the step needs) and grep the markers.
7. Pin/archive the ELF + manifest under `kernel/payloads/<name>/` and
   commit them (pin reproducibility).

**Charset rules (all learned from live rejections):**
- Tar member name / pin key / entrypoint target: `[A-Za-z0-9_]` only —
  NO dots (`roottask.elf` was rejected cm-manifest-truncated).
- `component_id` segments: dots OK, underscores FORBIDDEN
  (`org.veridian.provider_svc` rejected; use `providersvc`).
- Array fields (`capability_requests = ["service:<id>:<invoke>`) must
  come BEFORE `[entrypoint]`; elements are COLON-separated.
- `SYS_RETYPE` of an Endpoint requires `size_bits=6`
  (ENDPOINT_OBJECT_SIZE_BITS) and count=1; Frame is `size_bits=12`.

**Boot command (the working QEMU invocation):**
```
timeout --foreground <n> qemu-system-x86_64 -accel tcg -cpu max -machine q35 \
  -m 256M -smp 1 -serial stdio -no-reboot -no-shutdown -display none \
  -drive format=raw,file=fat:rw:<esp-dir> \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,file=<ovmf-vars-copy>
```
The ESP holds `EFI/veridian/{kernel.bin, init.elf, initramfs.tar}`.
Early boot (PMM/ACPI/etc.) is slow under TCG: give 200–240s timeouts and
judge by the log, not the wall clock. Fresh OVMF vars copy per boot.
The kernel entry is `kprintf`-rich: every subsystem prints; a hang is
always diagnosable from the last printed line (that is how the PMM
self-deadlock and the idle-CR3 defect were found).

---

## 1. STEP 7.5 — D1: virtio-blk → VFS end-to-end real file read (Track D)

**Objective (the exit gate, verbatim from PLAN-PHASE7):**
> a userspace process reads a file from a virtio-blk-backed VFS mount in QEMU.

That means, in one boot: QEMU presents a RAW DISK IMAGE on a
`virtio-blk-pci` device → the kernel's broker/S6 machinery grants it → a
ring-3 process issues REAL virtio-blk READ requests through the
T6-hardened DMA windows → veridian-vfs-core mounts a block-backed
filesystem → the process opens a path and reads bytes that verifiably
came off the disk image.

**Read these first (in this order):**
1. `PLAN-PHASE7.md` Track D + the 7.2/7.3 records (teardown + exit exist
   and MUST be respected in lifecycle design).
2. `kernel/src/virtio/boot_selftest.rs` — the EXISTING runtime pattern:
   ECAM enumeration, `[PHASE4]` markers, broker provisioning (now with
   the S6 MMIOGrant path), handoff registration, queue setup, the G3
   roundtrip fixture. Your driver flow is this pattern, promoted to ring-3
   block requests.
3. `crates/virtio-blk-driver/src/main.rs` (253 lines) — the existing
   ring-3 driver skeleton: `.g3_dma` window at `G3_DMA_VADDR_BASE`
   (linker section, NOLOAD), `virtio_dma_map` with perms=3, request
   header at `OFF_REQ_HDR`. It currently does the roundtrip fixture only.
4. `libveridian/src/syscalls.rs` — the user-side wrappers
   (`virtio_setup_queue/notify/read_isr/get_status/set_status/dma_map/
   dma_unmap/bind`, `print`, `yield_now`), lines ~365–470.
5. `crates/veridian-vfs-core/src/` — `client.rs` (VfsClient::open/read/
   close over `VfsTransport`), `mount.rs`, `fd_table.rs`, `types.rs`,
   the transports (`mock_transport.rs`, `inprocess_transport.rs`,
   `ipc.rs`). `server.rs` is huge (19k lines) — skim its mount/block
   model only as needed.
6. `kernel/src/syscall/mod.rs` SYS_VIRTIO_* arms (40–48) — the kernel
   side of every wrapper, including the T6 validation on DMA_MAP
   (`validate_dma_window`: page alignment + per-page translate +
   contiguity; do not try to bypass it — it is a security boundary).
7. `kernel/src/virtio/handoff.rs` — device table, `mint_device_capability`
   (single handoff), `authorize_range`, `mark_queue_armed`,
   `revoke_device`. And `kernel/src/platform/broker/` for the S6 grant
   path (`deliver_mmio` → MMIOGrant; the boot selftest shows the wiring).
8. `kernel/logs/solo-integration/provider-swap-boot.cmd.txt` +
   `roottask-boot.cmd.txt` — the payload pipeline in practice.

**Mandatory pre-flight audit — AUD-078 (verified TRUE by the architect,
2026-09-05):** `crates/virtio-blk-driver/src/main.rs` mixes volatile and
non-volatile accesses to the DMA ring/window (`&mut` aliasing with the
device). Under the audit model this is UB-adjacent and MUST be repaired
BEFORE building the real-request path on top of it: every device-shared
field access goes through `read_volatile`/`write_volatile` (or a
volatile-cell wrapper), no `&mut` aliasing into the window. This is part
of the step, not optional hygiene. Also verify the ring indices and
virtio-blk request layout against the virtio 1.0 spec
(type=0 READ, reserved, sector, addr, len, status) — the fixture path
never exercised a real request header, so treat the existing constants
as unverified until they round-trip against QEMU.

**Sub-steps (strict order; one commit each is fine; stop-on-red):**

- **D1.0 — Disk image + host-side content (no kernel change).**
  Create `tools/`-hosted tooling (a script, committed) that builds a
  small raw disk image (e.g. 4–16 MiB) with a FIXED-LAYOUT filesystem
  you define in a tiny spec doc: LBA 0 = superblock/dir table (magic +
  N entries of {name[64], lba_start, byte_len}), LBAs 1.. = file
  contents. Bake in 2–3 files with known, greppable content (e.g.
  `"VERIDIAN-D1-FILE-CONTENT-0 <32 bytes>"`). This honest fixed-layout
  "FS" is deliberately NOT POSIX — it is a block-backed VFS source; the
  VFS layer above it stays capability-shaped. Record the image's sha256.
  Attach in QEMU: `-drive file=<img>,format=raw,if=none,id=blk0 -device
  virtio-blk-pci,drive=blk0` (verify the device appears on the ECAM scan
  line `[PCI] device bdf=… vendor=1af4 device=…`: QEMU's default
  non-transitional blk device presents **0x1042**
  (`VIRTIO_PCI_DEVICE_ID_BLOCK`); `transitional=on` yields 0x1001
  (`…_BLOCK_TRANSITIONAL`). The existing walker in
  `kernel/src/virtio/transport.rs:121` matches BOTH — no filter change
  should be needed, but VERIFY the boot log shows the id you expect
  before debugging anything downstream).

- **D1.1 — Kernel: device selection + grant for the blk device.**
  The existing `[PHASE4]` boot flow targets the roundtrip device; under
  the D1 profile it must provision THE BLK device (broker manifest
  entry, MMIO grant, handoff registration, `authorize_range` for the
  driver DMA window). Reuse the S6/S4-tail machinery verbatim — the
  broker path is proven; do not invent a parallel one. If the existing
  selection is hardcoded to one device, make the D1 profile's selection
  explicit and feature-gated; keep default/roundtrip behavior identical
  (identity gate!).

- **D1.2 — Ring-3 driver: real virtio-blk READ.**
  Extend `crates/virtio-blk-driver` (or a new pinned payload component
  — your call; if a new component, follow the payload pipeline in §0):
  negotiate status (ACK|DRIVER|FEATURES_OK|DRIVER_OK), setup queue 0,
  DMA-map the window (perms=3), then submit a REAL READ request for the
  superblock LBA, notify, poll ISR/`virtio_roundtrip_result`-style
  completion, and print the superblock magic via `print`. Then read a
  file's LBAs and print its CONTENT bytes. Markers, e.g.
  `[D1] blk status ok`, `[D1] superblock magic <…>`, `[D1] file
  "hello.txt" content <…>`. VOLATILITY FIRST (AUD-078 repair precedes
  this). Expect the first attempts to fail on virtio-blq queue geometry
  (queue size, alignment 512, descriptor chains) — diagnose from the
  device status/ISR prints; QEMU's virtio-blk is strict but debuggable
  via the ISR + status bytes.

- **D1.3 — VFS block backend + mount.**
  Add to `veridian-vfs-core` a `block_transport.rs` (a `VfsTransport`
  impl) whose open/read resolve paths via the fixed-layout dir table and
  issue reads through a caller-provided block-read closure (the driver's
  READ primitive). Mount = construct the client over the transport.
  Host tests FIRST (the crate has extensive mock/inprocess precedents —
  mirror their test style): the transport resolves the baked file and
  returns the exact bytes, using a mock block closure. The kernel-side
  integration only needs the types to compile `no_std` — keep the
  transport core pure and testable.

- **D1.4 — End-to-end boot (the exit gate).**
  One boot: D1 profile + the driver payload (pinned component or the
  driver path your chose) + the disk attached. Sequence of markers:
  device found → broker grant → driver alive → status ok → superblock
  magic → VFS mount → `[D1] VFS read "hello.txt" = <content>` with the
  content matching the host-built image byte-for-byte. THAT is the gate.
  Record everything in `kernel/logs/solo-integration/storage-d1.cmd.txt`
  (image sha256, QEMU flags, all markers with line numbers, every
  intermediate FAIL + its root cause).

- **D1.5 — Gates + ledger.**
  Full gate protocol from §0 (including phase5-platform-adapters 1109/0
  — the virtio model tests live there and are sensitive to transport
  changes). Update `PLAN-PHASE7.md` (7.5 DONE + record). Commit+publish.
  If any part proves impossible in TCG (e.g. the device never appears),
  STOP-and-report with the log — do not fake the gate.

**Landmines specific to D1:**
- The DMA window is ONE fixed region (`G3_DMA_VADDR_BASE`,
  `.g3_dma` NOLOAD). Request header + data buffers must live inside it;
  keep the window-len linker assert (`window_size_ok`).
- `virtio_dma_map` validates alignment+contiguity+translation (T6) —
  map the WHOLE window once at driver start, not per-request.
- Broker `deliver_mmio` has global non-overlap — the blk BAR must not
  collide with another granted BAR (single device here; fine).
- The handoff table is 4 slots; revoke-on-exit via the A3 machinery if
  your driver exits (nice-to-have: demonstrates the full lifecycle; the
  A3 reaper + S6 revocation compose).
- If you need a SECOND process (VFS server + client), you now have
  SYS_PROCESS_EXIT + C1 timeouts + IPC — the stack exists; but the
  in-process transport is the honest minimal D1 (IPC-linked server is
  D2+/R0.8 territory).

---

## 2. STEP 7.6 — E1 (I.3B entry-gate re-review) + E2 (R0.5 ABI design doc)

### E1 — I.3B entry-gate re-review on the R2 baseline

**What this is:** the I.3B work (firmware-derived logical-topology
bootstrap) was REJECTED from starting when its entry gate was last
reviewed, because the baseline lacked R2. R2 (linearizable post-INIT
admission, `r02b-i3ar2-linearizable`) is now implemented and merged.
E1 re-runs the entry-gate criteria against the CURRENT baseline and
issues a START or HOLD decision memo with evidence. **E1 produces a
DECISION + EVIDENCE, not code.** If (and only if) the verdict is START,
merging/implementing I.3B is a SEPARATE, later engagement — do not start
it inside 7.6.

**Read first, in order:**
1. `docs/ring0/R0_2B_I3B_ENTRY_GATE_REVIEW.md` — the original rejection:
  its exact criteria and the wording of what was missing. Your memo must
  answer THOSE criteria, point by point, with today's evidence.
2. `docs/ring0/RING0_ROADMAP.md` — the R0.2B step ladder (I.3A done,
  I.3B topology, I.3C+) and the "NOT STARTED / not authorized" markers
  you may need to update if the verdict is START (update ONLY on a
  START verdict, and only the I.3B line).
3. `PLAN-I3B.md` + `REVIEW-I3B.md` — the I.3B implementation EXISTS
  code-complete on branch `r02b-i3b-logical-topology` (sealed refs, 226
  host invariants, reviewer-approved). Understand what would be merged
  on START.
4. `kernel/logs/r02bi3b/MANIFEST.md` — the sealed I.3B evidence bundle.
5. The R2 chain in-tree: search `r02b-i3ar2` features +
  `kernel/logs/solo-integration/storm-tcg-attempts.cmd.txt` — the R2
  admission chain (`OnlineAuthorized → A1EffectsPublished →
  TlbEffectsPublished → OnlineCommitted`) and its TCG fail-safe
  behavior (`MissingInvariantTsc` → BSP-only).

**Re-run matrix (E1's evidence set):**
- Regression gates on the CURRENT head: default + R2-profile builds,
  the host suites, and the boot smoke with
  `--features r02b-i3ar2-linearizable` observing the (correct)
  BSP-only fail-safe under TCG.
- The KVM-only pieces (the actual multi-AP R2 chain execution, WS4-CANON
  23/23) are HOST-GATED: list them as open evidence items for the
  owner's KVM host, exactly like the existing ledger does. The memo must
  be honest about which criteria are satisfiable sandbox-side.
- Re-derive each original rejection criterion against today's tree;
  cite file:line for every claim.

**Deliverable:** `docs/ring0/R0_2B_I3B_ENTRY_GATE_REVIEW_R2_BASELINE.md`
— structure: original criteria table → per-criterion current evidence →
sandbox-verifiable vs host-gated split → verdict START/HOLD with the
exact remaining blockers if HOLD. Update `PLAN-PHASE7.md` (7.6/E1 DONE)
+ evidence sidecar for every gate run you performed. Commit+publish.
A HOLD verdict with honest evidence is a fully successful E1 — do not
bend the criteria to reach START.

### E2 — R0.5 common-virtualization ABI: DESIGN DOC ONLY

**What this is:** one design document unifying VM/vCPU/memory across the
VMX and SVM backends. NO implementation, no code movement, no feature
gates — text only.

**Grounding (read before writing):**
- `kernel/src/arch/x86_64/vmx.rs` (~3.7k lines) and `svm.rs` (~3.6k):
  the launch/configure/run paths of both backends. The architect's
  two-pass hypervisor audit (2026-09-04, MERGE-REPORT solo sections)
  found the exit surfaces CLEAN with invariant comments added — use
  those invariants as the doc's safety properties.
- `kernel/docs/ARCH-DECISION-2.md` — the target architecture: VMM as a
  component-consumer, provider symmetry (INV-SYM), Linux as scaffolding.
- `docs/ring0/RING0_ROADMAP.md` R0.5 section for the original mandate.
- The existing ADRs (`docs/ring0/decisions/` if present, else
  `kernel/docs/`) for the decision-record style.

**Required document content (minimum):**
1. Object model: `Vm`, `Vcpu`, `GuestMemory` — ownership, capability
   mediation (which caps gate which operations — consistent with
   ADR-0005 least-privilege and the S6 delivery surface), lifecycle
   states, and the teardown story (must compose with A1/A2/A3 — the
   destroy ordering law: vCPUs → VM → memory mappings).
2. The common operation set: create/destroy/run/pause, memory map/unmap
   (EPT vs NPT unified), interrupt injection, exit handling — with a
   per-operation table mapping the abstraction onto BOTH backends'
   concrete mechanisms (VMCS fields vs VMCB offsets, EPTP vs NCR3, etc.).
3. Exit taxonomy: the unified exit classes both backends must report,
   mapped to their VMX/SVM encodings; the routing to the component
   handler (the ABI's consumer model).
4. What stays backend-private (and why): anything without a clean
   two-backend mapping stays behind the backend trait — the doc must
   list these explicitly to prevent scope creep in a future
   implementation.
5. Explicitly out of scope: implementation, migration, device models.
6. A "ratification checklist" — the doc ends UNRATIFIED; the owner
   ratifies before any implementation engagement (the C2 precedent:
   design-doc-first, implementation only after ratification).

**Deliverable:** `docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md`,
cross-referenced from `PLAN-PHASE7.md` (7.6/E2 DONE, doc-only). No
kernel code changes. Gates: none beyond the doc existing + the plan
ledger updated. Commit+publish.

---

## 3. Track F fold-ins (do the adjacent ones inside 7.5/7.6; do not spawn a separate step)

- **F3 gate-definitions doc**: while writing D1's evidence you will
  re-derive the canonical gate commands — fold them into
  `kernel/docs/phase7/GATE-DEFINITIONS.md` (builds, host suites from
  neutral CWD with RUST_MIN_STACK, boot invocations, identity-check
  methodology incl. the fresh-vs-fresh rule and the dedicated-target-dir
  rule, the KVM/host-gated list with their owner-side commands).
- **F4 ADR hygiene**: if D1 or E1 forces a decision worth recording
  (e.g. the fixed-layout FS decision), write it as a short ADR in the
  repo's ADR location — do not leave decisions only in commit messages.
- **F5 threat-model refresh**: after 7.6, append a dated section to the
  threat-model doc (find it under `kernel/docs/`) recording the NEW
  verified boundaries: teardown (A1/A2), process exit (A3), IPC
  timeouts (C1), copyout contract (C3), and D1's storage path; update
  the remaining-gaps list (C2 PI still design-only; AUD-055 old-side
  switch window and AUD-050 zero-perm authorize are KNOWN-OPEN — see
  the architect's verification report of 2026-09-05 — do not re-audit
  them from scratch, but do not claim them fixed either).

**Known-open defects (verified TRUE 2026-09-05, NOT yet fixed — do not
let 7.5/7.6 work silently depend on them being fixed):**
- AUD-055: context-switch window — the OLD thread is marked Ready and
  enqueued before `switch_to` saves its context; a racing cap'd
  TCB_DELETE can free the slot mid-save (the NEW side is protected:
  `Running` is set under lock in `do_switch_inner`). Fix belongs to a
  scheduler-focused step; D1/E1 must simply not delete running threads.
- AUD-050: `DmaDomainAuthority::authorize` accepts
  `DmaPermissions{false,false}` (empty set ⊆ anything). D1's driver
  must pass real perms (3 = R|W) — it does today; keep it that way.
- AUD-047: AMD `flush_domain` returns after the FIRST AMD unit
  (multi-unit stale IOTLB). Single-unit in all current boots; irrelevant
  to D1/E1 but do not "discover" it as new.

**Owner-side (host-gated) open items — list them in your final report,
do not attempt them in-sandbox:**
1. WS4-CANON-1 23/23 KVM matrix:
   `tools/run-r02bi3ar2-kvm.sh --features r02b-i3ar2-linearizable,bringup-self-tests,r01s-alloc-storm --smp 4`
   expecting `[R01S] alloc storm: PASS cpus=4 claims=32 all distinct`
   (3×smp1 + 10×smp2 + 10×smp4).
2. `tools/validate_phase6.ps1` native execution + `cmp` vs the bash
   output (PowerShell 5.1 on the owner's Windows/WSL host).
3. T1 storm verdict (same KVM run as 1).
4. E1's host-gated evidence pieces (if HOLD lists any).

---

## 4. Order of execution and budgeting

Run 7.5 fully first (it is the higher-risk, higher-value step and its
evidence boot infrastructure is shared with 7.6's E1 regression runs),
then 7.6. Inside 7.5, the AUD-078 repair and the D1.0 image tooling are
the two things that can be done with zero kernel risk — start there to
bank progress, then the kernel profile, then the driver, then VFS, then
the end-to-end gate. Stop-on-red at every sub-step boundary; a red D1.2
with an undiagnosable device state is a STOP-and-report, not a workaround
opportunity.

Final deliverable of the whole engagement: both steps' commits pushed to
`solo-integration`, PLAN-PHASE7.md ledger current, evidence sidecars for
every gate, and a closing report that lists: what landed, what is
host-gated open, and any place you had to deviate from this work order
(with the evidence that forced the deviation).
