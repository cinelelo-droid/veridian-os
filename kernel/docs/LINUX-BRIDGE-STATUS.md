# Linux bridge — interface status for application execution

Lane 5 (`alpha/l5-linux-bridge`), baseline `3ccab05b9` (Kernel 1.0 +
Track U closed). Scope: **the host↔Linux-domain communication contract
needed to execute an application through the Linux domain**, i.e. the
`vmm` (Ring-3, accepter **A** of `VBRIDGE-CONTRACT.md`) driving a
program inside the LDD and learning how it ended.

Everything below was read off this tree. Evidence classes are AD3
R-LDD-9's: **H** = host-provable (compiled + host tests), **T** = TCG,
**K** = nested-KVM, **HW** = bare metal. No row in this document is
above H except where a prior phase's recorded evidence is cited
verbatim as theirs.

## 1. Status table

### 1.1 Exit delivery (guest → host)

| # | Interface | Status | Evidence |
|---|---|---|---|
| 1 | SVM `EXITCODE` → typed `VmExit` (total, refusals carry the raw code) | **EXISTS** | `kernel/src/vm.rs:3158` `svm_exitcode_to_vmexit`; malformed IOIO/string attribute words → `VmExit::Unknown{raw}` at `:3178`, `:3196` |
| 2 | VMX `exit_reason` → typed `VmExit` (frozen contract parity, never executed) | **EXISTS** | `kernel/src/vm.rs:3399` `vmx_exit_reason_to_vmexit`; reason consts `:3286`–`:3326` |
| 3 | typed `VmExit` → `SYS_VCPU_RUN` return triple (`kind`, `a`, `b`) | **EXISTS** | `kernel/src/vm.rs:569` `VmExit::encode`; e.g. `:572` `Halt => (VCPU_RUN_EXIT_HALT, 0, 0)` |
| 4 | Closed Ring-3 exit-class space (17 codes) | **EXISTS** | `shared/src/syscall_abi.rs:1153`–`:1167`, `:1172` (`VCPU_RUN_EXIT_KICK` = 16); kernel twin `kernel/src/syscall/abi.rs:737`+ |
| 5 | **Typed decode of the Ring-3 exit class into a named host duty** (one function, refusal for out-of-space codes) | **PARTIAL** | the class is consumed by hand-rolled arms — `vmm_smoke/src/linux_leg.rs:24036` (`HALT \| PAUSE`), `vmm_smoke/src/main.rs:222` `describe_exit` (string table only, `_ =>` catch-all). There is no single typed decoder/host-duty table; the "what the host owes at each exit" knowledge is spread across ~34 k lines of `linux_leg.rs`. |

### 1.2 Doorbell (host → guest vCPU)

| # | Interface | Status | Evidence |
|---|---|---|---|
| 6 | `SYS_VCPU_KICK` door (row 76, A-36-1) — async vCPU interrupt | **EXISTS** | ABI `shared/src/syscall_abi.rs:586`; dispatch `kernel/src/syscall/mod.rs:8214`, `:8228`; client `libveridian/src/syscalls.rs:818`; consuming run reports `VCPU_RUN_EXIT_KICK` (`shared/src/syscall_abi.rs:1172`) |
| 7 | Kick staging/coalescing state machine | **EXISTS** | `vmm_smoke/src/event_injection.rs:245` `kick`, `:220` `kick_pending`, `:224` `stage`, `:271` `prepare`, `:327` `finish` |
| 8 | `SYS_VM_INJECT_INTERRUPT` (synchronous vector injection) | **EXISTS** | ABI `shared/src/syscall_abi.rs:378`; dispatch `kernel/src/syscall/mod.rs:8058`; client `libveridian/src/syscalls.rs:1031` |
| 9 | Kick-under-run semantics recorded (no latency bound) | **EXISTS (H/T/K)** | `docs/ring0/HYPERVISOR_STATE.md:352`–`:368` (coalescing, refused kicks write no record, K-36-1/K-36-2 legs) |

### 1.3 Shared-memory handoff

| # | Interface | Status | Evidence |
|---|---|---|---|
| 10 | `SYS_GMEM_MAP` (GPA window ← frame cap) | **EXISTS** | ABI `shared/src/syscall_abi.rs:374`; dispatch `kernel/src/syscall/mod.rs:7992` |
| 11 | `SYS_GMEM_MAP_IOMEM` (claim-minted IoMem into GPA, A-32-1) | **EXISTS** | ABI `shared/src/syscall_abi.rs:377`+; dispatch `kernel/src/syscall/mod.rs:8019` |
| 12 | GPA bounds gate (48-bit limit, range arithmetic) | **EXISTS** | `kernel/src/vm.rs:88` `GUEST_PHYS_LIMIT`, `:91` `gpa_within_limit`, `:102` `gpa_range_within_limit`, `:79` `MAX_GMEM_MAPPINGS = 192` |
| 13 | Bounds-checked guest window on the vmm side | **EXISTS** | `vmm_smoke/src/virtio/guestmem.rs:109` `check`, `:125` `check_aligned`, `:133` `copy_out`, `:142` `copy_in` — all `Result<_, MemError>` |
| 14 | Broker→CSpace VirtIO capability handoff (mint-once, DMA-authorized) | **EXISTS** | `kernel/src/virtio/handoff.rs:29` `MAX_VIRTIO_DEVICES = 4`, `:30` `MAX_DEVICE_RANGES = 16`, `:189` `register_device`, `:307` `mint_device_capability`, `:332` mint-once latch |

### 1.4 Provider symmetry (INV-SYM) and the service surface

| # | Interface | Status | Evidence |
|---|---|---|---|
| 15 | INV-SYM as a ratified requirement | **EXISTS (normative)** | `kernel/docs/ARCH-DECISION-2.md:14`; restated for the LDD `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md:53` (R-LDD-2) |
| 16 | Same spawn/claim/DDENV/service-band path for every driver domain | **EXISTS** | `init/src/loader.rs:4099` `spawn_driver_domain`; `DOMAIN_SERVICE_*` band `shared/src/slot_layout.rs:108` |
| 17 | Per-function conformance suite (**F-CONF**) for the D3 `blk` function | **EXISTS (H/T)** | `conformance/blk/` (BLK-CONF v1/v2/v3), pinned verdicts `conformance/blk/expected/{loopback-host,native-tcg}.txt` |
| 18 | **Generic provider-parity checker** (any function, native vs LDD, verdict diff) | **MISSING** | only the hand-written `blk` suite exists; no registry-published-provider parity harness, and nothing at all for the VB1 function families |
| 19 | VB1 wire, host side (accepter + codec + connector double) | **EXISTS (H)** | `shared/src/vbridge_contract.rs` (frozen, `decode_header:194`, `op_known:237`, `op_min_payload:252`, `validate_frame:276`, `negotiate_version:295`); `vmm_smoke/src/vb1/{codec.rs:33,session.rs:176,connector.rs,pipe.rs}`; host pins `kernel/tests/r01a-host/src/r31_5.rs` |
| 20 | VB1 wire, **guest side** — the `vbridge` daemon binary | **MISSING** | no crate, no source, no initramfs member anywhere in the tree (`grep -rn vbridge` yields only host-side code, docs and pins). AD3 R-LDD-3 requires it: "the only project-authored code inside the guest". Carried in the Phase-42 close-out's 31 named carries |
| 21 | `virtio-vsock` transport the wire binds to | **EXISTS (device model, T)** | `vmm_smoke/src/virtio/vsock.rs` (1865 lines), host pins `r31_4`; the AF_VSOCK **binding** itself is K-parked |
| 22 | AF_VSOCK binding (guest CID 2/3, port 1024) wired end-to-end | **MISSING (guest-gated)** | contract pins the constants (`shared/src/vbridge_contract.rs:20`–`:24`); nothing binds them to a live guest |

### 1.5 Application execution itself

| # | Interface | Status | Evidence |
|---|---|---|---|
| 23 | A function family that starts a program in the guest and reports its end | **MISSING at v1** | v1 allocates only `VB_FUNC_CLASS_BLK` (`shared/src/vbridge_contract.rs:121`) and `_NET` (`:123`); the accepter refuses every other class — `vmm_smoke/src/vb1/session.rs:419` `if func_class != VB_FUNC_CLASS_BLK && func_class != VB_FUNC_CLASS_NET { … VB_ERR_UNKNOWN_OP }` |
| 24 | Wire version window that could carry such a family | **CLOSED at `[1,1]`** | `shared/src/vbridge_contract.rs:36`–`:37`; growth only by negotiated successor version (§8 of `kernel/docs/VBRIDGE-CONTRACT.md`) |
| 25 | EN-03 obligations binding the family (typed errors, no silent success, no raw pointers, bounded everything) | **EXISTS as obligation** | `kernel/docs/VBRIDGE-CONTRACT.md` §7; the candidate module (§2 below) implements them for the new family |
| 26 | `/init`-only guest payload; app execution inside the guest | **guest-gated** | `docs/phase-11_5-linux-guest-payload.md` (payload contract), `tools/linux-guest/` (pack scripts); no `fork`/`execve`/`waitpid` surface exists in the tree |

## 2. What this lane added

`shared/src/ldd_app_contract.rs` — the `PROC` function family as a
**v2 candidate (PROPOSED, not ratified)**. It is additive: no v1
constant, table, codec or behaviour is touched, and the frozen file is
byte-identical (`VB_VERSION_MAX` still 1 — pinned).

- `LDA_FUNC_CLASS_PROC = 3`, `LDA_VERSION = 2`; the next free class
  after the two v1 allocations. `class_servable_at` / `export_permitted`
  state the version gate as a typed refusal.
- `LDA_OP_EXEC` / `LDA_OP_STATUS` inside the **existing**
  `VB_OP_FUNC_REQ`/`VB_OP_FUNC_RESP` envelope (no new message class).
- EXEC payload codec: absolute path ≤ 128, ≤ 8 args of ≤ 64 bytes,
  exact consumption, total decode, one refusal code per failure class.
- EXEC/STATUS responses: the guest's `status` word is echoed when it is
  inside the closed space and `MALFORMED` when it is not; a refusal
  carrying a job id is refused, an `OK` carrying none is refused.
- `wait_to_outcome`: `waitpid` status decomposition that treats the
  guest as hostile input — the stopped class (`(status & 0xff) == 0x7f`,
  stop signal in bits 15:8) and `0xffff` (continued) are **not
  terminal**, any bit above 15, a `signal` outside `1..=64`, bit 7 set
  without the stopped marker, or the core bit on an exit are
  `MALFORMED`.
- `JobTable`: the host's bounded (`LDA_JOBS_MAX = 4`), epoch-scoped
  table; refuses over the bound, never mints 0, never re-classifies a
  terminal job, and reports epoch abandonment as a **count** (the
  honest `LDA_ST_LOST` surface) instead of an invented exit code.

Everything above is `no_std`, allocation-free and `unsafe`-free.

## 3. Evidence

- **H (host)**: `shared/src/ldd_app_contract.rs` unit tests 10/10 and
  the `vbridge_contract` unit tests 3/3 pass; 17 pins in
  `kernel/tests/r01a-host/src/r_l5_bridge.rs` exercise the same
  production code through the harness, including driving the **real**
  v1 accepter to refuse a `PROC` export with `VB_ERR_UNKNOWN_OP` while
  accepting `BLK` on the same session. Raw output:
  `kernel/logs/l5-bridge/pins.txt`.
- The `r01a-host` suite is Linux-only on this baseline: three
  pre-existing pin modules use `std::os::unix`
  (`r42_3.rs:30`, `r_e2e_shell_lifecycle.rs:232`) and seven use a
  compile-time `env!("R01A_HOST_REPO_ROOT")`
  (`r_rev_w25_fix_acpi_firmware.rs:34`), so the runs above were made in
  WSL with that variable set. On Windows the hit is an environment
  error, not a pin violation.
- **Not booted.** No QEMU run, no guest, no TCG/K/HW evidence in this
  lane. Nothing here claims any.

## 4. Remaining gates

| Gate | Why it cannot be closed on the host |
|---|---|
| `PROC` family ratification | a wire addition to a frozen contract is an architect ruling (v2 window), not a lane decision |
| guest `vbridge` daemon | must be authored for `x86_64-unknown-linux-musl` and shipped in the initramfs (AD3 R-LDD-3) |
| AF_VSOCK binding | needs a booted guest with virtio-vsock (K-parked today) |
| `fork`/`execve`/`waitpid` semantics | the guest kernel's; the host can only bound-check what it reports |
| provider parity (INV-SYM, row 18) | needs a second, live provider to compare verdicts against |
