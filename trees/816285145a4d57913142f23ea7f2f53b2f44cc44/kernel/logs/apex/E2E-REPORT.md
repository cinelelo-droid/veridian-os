# VeridianOS — default profile end-to-end

**Result: YES for the tested default profile on apex/e2e.** QEMU TCG, q35, qemu64,+nx, 256 MiB and SMP1 reached registry health, both agents and the persistent shell. Scripted COM1 input produced help, echo hi, mem, ps and cap replies followed by fresh prompts. The complete raw log contains zero receiver-slot reuse, unhandled-fault or FATAL matches. This is scripted evidence, not manual interaction or hardware qualification.

No merge into an integration branch or remote publication was performed. Work continued from the user's pushed apex/e2e commit 856b5bf82c228a1bd985cafb1071684238a78e37, in the explicitly requested isolated worktree /workspace/veridian-wt/apex. Original /workspace/veridian-os source remained unchanged. Commits remain local; fresh-task restoration has not been validated.

## IMPLEMENTED

The pushed branch already contained endpoint lifetime protection, timeout queue cleanup, an 8192-node CDT, spawn preflight and legal release_provisioned cleanup. Those changes were retained and exercised.

This continuation separates destructive init diagnostics into boot-self-tests, keeping their assertions and running that profile explicitly. Normal startup blocks the supervisor on a private notification and leaves the persistent services active. Spawn markers are assembled before one SYS_PRINT; console lines/prompts are also printed as complete buffers, avoiding interleaving and calls outside the isolated payload.

ELF/scratch/stack frames use the existing dedicated frame untyped, preserving bootstrap space for CNodes, TCBs and grant tanks. A sixth 4 MiB agent block provides 24 MiB for LLM, vision, VFS and worker stacks; teardown tests still require every owned block to be returned. Chained CALL delivery now pairs the caller with its reply server while preserving the existing authentication predicate.

The Linux serial gate records only guest bytes, requires the ordered boot chain and each actual reply, rejects faults, preserves failure status in diagnostic mode, checks image hashes before/after, and stops only its QEMU PID. Storage fixtures now match their documented lengths. VFS accepts the padded final chunk of a sector, verifies contiguous offsets and complete reception, and rejects gaps, duplicates, short packets and premature DONE.

## BUILT

Per-crate freestanding checks for kernel/init passed; checks for init with boot-self-tests and vfs_server passed. Default kernel, UEFI bootloader, init, registry, llm_agent and vision_agent built and were staged. The storage profile also built its kernel, release VirtIO driver and release VFS server. Rust nightly-2026-09-02 and lockfiles were preserved; no assertion or verification setting was disabled.

## TESTED(host)

| Run | Passed | Failed | Ignored |
|---|---:|---:|---:|
| Pushed-base unit suite | 1268 | 0 | 19 |
| Final unit suite | 1276 | 0 | 19 |
| Final executed doctests | 19 | 0 | 0 |
| Separate ignored doctest section | 0 | 0 | 1 |
| **Final total, without counting repeated runs** | **1295** | **0** | **20** |

The eight added tests cover complete spawn reports (including bounded/UTF-8 failure output), sector-tail reception and invalid offsets/early DONE, and caller/server reply authentication. Existing endpoint tests remained present. Tests ran from /tmp with RUST_MIN_STACK=33554432 and one test thread. Compile-fail doctests passed according to Rust; zero-test sections were not counted as validation.

[Full final host output](host-final.txt).

## BOOTED(serial markers)

Source revision for the successful default gate: `1a57d37dbdd2a849478a5b54a27ba512d7d227e2`.
Gate verdict: PASS. Completed script steps: blank-line synchronization, help, echo hi, mem, ps, cap. Image hashes stayed unchanged. Elapsed time: 17.97 seconds (excluding any separate installation/build work).

Verbatim excerpts and their line numbers in [the complete default serial log](default-boot.serial.log):

```text
3: [ INFO]: bootloader/src/main.rs@064: [BOOT] VeridianOS Bootloader v0.1.0
18: [KERN] VeridianOS boot
70: [PMM] All self-tests passed ✓
119: [init] Initramfs loaded successfully at ring 3!
127: [INIT] registry up
143: [INIT] agent llm_agent spawned
200: [INIT] agent vision_agent spawned
1133: veridian> [registry] Received IPC! op=OP_LOOKUP
1143: Available commands:
1153: echo hi
1160: System Telemetry Statistics:
1172: Active system threads:
1188: Shell Process Capability Slots Layout:
```

The echo response is the guest's actual `hi` line, not a fabricated harness message. All five replies and subsequent prompts were checked. ps and cap retain their existing static views; the test does not claim dynamic process enumeration.

Default serial SHA-256: `5ffdcead56dbf60ee053f37c42c0fd875d3a89c9f11200a3c677dd460dacf5b2`.
[Gate result, command line and artifact hashes](default-boot.result.json).

## Storage bonus

The existing TCG storage runner, with 256 MiB, PCI programming, emulated Intel IOMMU and storage-d1, demonstrated the requested blk registration and VFS alive/mount markers. It additionally verified device-level D2 write/readback and the 768-byte D3 multisector stream. Verbatim excerpts from [the storage log](storage-boot.serial.log):

```text
341: [D3] blk provider registered
1109: [VFS] alive
1133: [D3] vfs server: mount ok
1138: [VFS] registered as vfs
7702: [D3] FAIL reason=vfs-read-chunk
```

A subsequent end-to-end client read through the VFS still failed. Full VFS I/O is not green and is not claimed. The next guard to diagnose is crates/virtio-blk-driver/src/main.rs:950 (vfs-read-chunk), with the associated server/provider transport and received result. A defensively rejected registry reply also remains visible in the storage trace; the log does not establish its cause. No protocol or reject assertion was weakened to hide either behavior.

## Explicit diagnostics and remaining limits

The separately built boot-self-tests profile was actually run. It retained frame sharing, CNode mint/move/revoke, notification, routed-fault and unrouted-UD2/snapshot/reap diagnostics; those markers passed. After loader pages moved to their dedicated pool, registry lookup, the send-only negative security check and the multi-process echo test also passed. See [the diagnostic log](diagnostic-boot.serial.log).

The full legacy gauntlet remains incomplete: demand paging stopped at `demand paging: failed to retype init image frame` (init/src/main.rs:1090), and migration attempts failed on the single-CPU profile. Those outcomes are not normal-profile failures and are not counted as passed diagnostics. KVM/hardware/SMP qualification, Linux guest virtualization and native Windows PowerShell execution are unrun on this instance. The default raw log and all required shell checks passed independently of those optional profiles.

## Per-file changes in this continuation

- init/Cargo.toml
- init/src/loader.rs
- init/src/main.rs
- init/src/spawn_report.rs
- kernel/src/cap/space.rs
- kernel/src/ipc/mod.rs
- kernel/src/ipc/reply_wait.rs
- kernel/src/syscall/mod.rs
- kernel/tests/r01a-host/src/lib.rs
- kernel/tests/r01a-host/src/r19_untyped_a2.rs
- shared/src/syscall_abi.rs
- tools/build_d1_disk.py
- tools/check-serial-shell.py
- vfs_server/src/chunk_receiver.rs
- vfs_server/src/main.rs

setup helpers, toolchains and dependency caches were placed under /workspace/.veridian-tools. install_script and start_skill were saved with backend confirmation (status=saved) around the retained apex worktree, with lock discipline, default startup/readiness checks and separate diagnostic instructions. They preserve source and lockfiles when used for future setup. Saving a configuration draft is separate from executing it, publishing the environment and validation in a fresh task.

## Commit sequence

```text
7b9f88c Add a Linux gate for scripted COM1 shell checks
987dc99 Separate destructive boot diagnostics from the interactive profile
48fdb29 Verify staged artifacts stay unchanged during serial checks
22c8377 Reserve a sixth agent memory block for the VFS heap
ccab006 Send complete shell lines and prompts to COM1
ce25fcf Keep console pointer operations inside its mapped payload
44de877 Allocate loader pages from the dedicated frame pool
a1ae1e9 Match storage fixtures to the D2 and D3 file lengths
0d3a834 Avoid iterator calls outside the console payload
8a9cc08 Accept the padded final sector chunk without gaps or overlap
1a57d37 Pair queued CALL clients with their reply server
```

**Default-profile usability criterion: satisfied by the complete COM1 transcript and PASS result.** The branch has not been merged. Broader storage I/O, the full legacy diagnostic gauntlet and hardware qualification remain separate work.
