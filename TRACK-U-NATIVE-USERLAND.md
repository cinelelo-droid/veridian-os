# TRACK-U-NATIVE-USERLAND — the post-kernel native userland: current state, gaps, proposed workstream

Status: survey + proposal (read-only lane `track-u/survey`, 2026-09-21).
Doc-only; normative for nothing until the architect rules on it. Evidence
base: the merged tree at `7faf669` (`hoplite/parion-f1e092d0` head —
phase-36.1 `SYS_VCPU_KICK` merge). This is the Track-G doc's analog for
the post-kernel userland track.

The directive under assessment: VeridianOS's end-state is an
**independent OS** — native boot plus a native minimal userland: init,
console/shell, registry, filesystem, IPC/D3, demo programs — recognizable
as an OS without Linux. Linux (the LDD of
`kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md`) is the
adoption/driver bridge, not the identity. The kernel phases 28–42
(`PLAN-ROADMAP-PHASES-28-42.md` @ `487ce77` — absent at HEAD, same reach
path as prior lanes) are the foundation; Track U is the
userland/packaging track drafted in parallel.

## 1. What exists today — the honest inventory

More of an OS already exists than the "no userland" instinct suggests —
but it is an *evidence* userland: every piece exists to prove a kernel
mechanism, not to be used.

### 1.1 `init` — roottask, test harness, and the accidental userland host

`init` is the first user process: the kernel loads `init.elf` off the
ESP-staged `initramfs.tar` via `loader::spawn_user_process`
(`kernel/src/main.rs:1524`); init then parses the tar
(`init/src/tar.rs` — zero-alloc ustar reader) and spawns every other
component. `init/src/main.rs` is 6062 lines and carries every phase's
in-boot validation chains; `init/src/loader.rs` (2901 lines) is the
spawn machinery. Two spawn doors exist:

- **`spawn_agent`** (`loader.rs:614`, `AgentKind::{Registry, Llm, Vision,
  VfsServer}`) — the Phase-9-era profile: self endpoint, registry EP
  mint, scratch frame, staged heap, per-kind frame budget. The transport
  it mints is the *agent mailbox* (VFS_MBX_*/endpoint pair) that the
  28.6 diagnosis proved decays late-boot (fixed root cause; the
  reply-bound convention still stands, §6).
- **`spawn_driver_domain`** (`loader.rs:1726`) driven by the static
  `DRIVER_DOMAINS` table (`loader.rs:1350..1648`) — the Minimal-root
  shape (slot 0 self-CNode, slot 1 bootstrap Untyped), ELF pages staged
  through a per-spec slot window, DDENV authored read-only and delivered
  as `RDI=DDENV_MAP_VADDR`, per-spec claim windows (`requests`), the
  `DOMAIN_SERVICE_*` band 96..102 when `service=Some`, optional
  `mem_grant` (declared zeroed RW window from the ADR-0005 pool,
  fail-closed), optional sync notification pair, bounded `spawn_unwind`
  rollback. Entry contract: `_start` at `e_entry`, arg0 read-back door
  (`SYS_THREAD_ARG0`).

This is already a program loader — ELF64 PT_LOAD segments, kernel VSpace,
TCB create/configure/start — but it runs **once, at boot, from a static
table**, with init-root CSpace slots hand-allocated in the table's
comments (the G4 lane found a real overrun collision: vfs's real span
600..641 vs its declared 600..639 window).

### 1.2 `registry.elf` — the naming service (agent-arm)

`registry/src/main.rs` (159 lines): `spawn_agent` idx 0. OP_REGISTER
(deposits the provider's door cap) / OP_LOOKUP (cap-deposit reply), 32
flat slots, `ServiceName` = 32-byte wire names, reply-failure-tolerant
loop (C1 hardening — a vanished reply target re-arms the receive). The
init-embedded `registry_srv` (link_section `.registry_srv.text`) is an
early-phase *test* fixture on the init-tx chain, not the live naming
server. Honest limits: flat namespace, no TTL/withdrawal sweep (a dead
provider's entry persists until re-REGISTER), no access control.

### 1.3 `vfs_server.elf` — the claims-free service template + a real fs

`vfs_server/src/main.rs` (892 lines): the 28.1 `DRIVER_DOMAINS` shape —
`requests=&[]`, `service=Some{name:"vfs"}`, DDENV zero corroboration,
`blk` resolved by OP_LOOKUP on DOMAIN_SERVICE_REGISTRY_SLOT@96, mounted
through the provider, `vfs` self-registered, served on the door EP@97 on
the main thread. The wire is the `D3_VFS_*` family
(`shared/src/d3_contract.rs`: HELLO 0x40 / OPEN 0x41 / READ 0x42 /
CLOSE 0x43 over the reply-bound CALL + armed `D3_OP_NEXT` pull). The
mounted fs is **VRD1FS** (`tools/build_d1_disk.py`): fixed-layout image —
superblock + ≤6 entries, flat names, one writable-masked scratch entry
(`scratch.bin` write-in-place at the block layer; no VFS write op
exposes it). Single-requester contract (DQ-28-9a): second HELLO → typed
`busy`; ops before HELLO → `no-session`; streams bounded at 2048 B per
READ with per-word NEXT pulls. `veridian-vfs-core` (the proto crate)
already carries the *wider* semantics a real fs wants — MountTable,
NamespaceTable/View, FdTable, normalized paths, ABI-versioned envelopes
— as host-tested mocks the wire doesn't serve yet.

### 1.4 Claim-bearing domains — the evidence drivers

`virtio_blk_driver.elf` (the claim'd `blk` provider: DEVICE_CLAIM on
00:03.0 → IoMem + Authority(DEVICE_DMA) + authored Interrupt → D3
LOAD_RANGE/STORE_RANGE/HELLO/CLOSE service on the 96..102 band),
`tcg_driver.elf` (the 24.6b claim-path demo + revoke/re-claim choreo),
`e1000_claim_stub.elf` (claim/coexistence fixture, no datapath). Under
R-LDD-1 these are conformance fixtures and the no-Linux recovery path,
not the start of a driver zoo — but they are also the only existing
proof that a *device-backed* service works end to end.

### 1.5 `assistant.elf` — the pillar service (Track G, landed G3–G5)

Claims-free service domain, `mem_grant` 4 MiB at `0x6000_…`, serves
ASSIST v1 (`shared/src/assist_contract.rs`: HELLO/PROMPT/PROMPT_CHUNK/
PROMPT_COMMIT/NEXT/ABORT/RESET/CLOSE, ops 0x50..0x57, session caps
4×LRU/1 KiB in/2 KiB out/256 tokens). Since the `0e1e60d` merge it loads
a **real** GGUF (`stories260k` llama-arch, ~1.2 MB) staged through the
vfs door into the grant, runs `GgufModel` + `SpmTokenizer` + greedy
decode, and returns detokenized text on the NEXT pull — T-evidenced on
TCG. Caveats carried from its own lane: the TCG evidence session is
in-domain (the 27.5 notification-mailbox transport); a *second-ELF door
client* does not yet exist — the shell `ask` command G5 named is
exactly that missing client.

### 1.6 `vmm_smoke` — the de-facto largest userland program

The Ring-3 VMM domain (VM_HOSTING claim@32; under `pt`/`ptvblk` the
e1000 40..110 window and vblk@120): boot protocol + ACPI + zeropage,
passthrough machinery (`pt/`: barmirror, bookkeep INV-PT-1 gate,
cfgshadow excision, ioapic INTx chain, teardown order), the Phase-31
virtio-pci transport + split-virtqueue engine + **virtio-console** and
**virtio-vsock** device models, and the vb1 session/connector. All
`no_std`, `forbid(unsafe_code)`, dormant-compiled H-pinned — the
guest-facing legs are K-parked (`kernel/logs/r3N-k/NOTES.md`).
Important for Track U: its `virtio/console.rs` is a *device model the
VMM presents to the guest* (guest hvc0 ↔ `ConsoleSink` host door) —
**not** a console input path for VeridianOS itself (see G-U2, §3).

### 1.7 The in-init console/shell stack — a real shell nobody can reach

Three Ring-3 threads whose code is link-section payloads inside
`init.elf` (`.console_srv.text`, `.shell.text`), spawned into their own
VSpaces/CSpace objects from init's root (`validate_console_and_shell`,
`init/src/main.rs:5578`):

- `keyboard_driver` (`main.rs:3879`): IRQ 1 → notification → PS/2
  scancode decode → `KbSharedBuffer` queue (0x8100_0000).
- `console_server` (`main.rs:4760`): retypes the UEFI framebuffer as
  IoMem (1000 pages), draws an 8×16 font, scrolls; bridges kb-queue →
  shell's p2c and shell's c2p → glyphs.
- `shell` (`main.rs:5295`): `veridian>` prompt, line editing (128 B,
  backspace), `execute_command` (`main.rs:5115`) — **`help`, `echo`,
  `mem` (real telemetry page counters), `ps` (a *hardcoded* thread
  table), `cap` (hardcoded slots)**. Speaks no IPC; cannot reach any
  service; cannot start a program.

And it is unreachable where it matters: every TCG runner defaults
`-display none -serial stdio`, so the only interactive surface is a
framebuffer+PS/2 path that evidence runs never drive ( `--show-display`
exists but no scripted leg uses it). There is **no serial input door**:
`SYS_PRINT` (row 4) is output-only; the ABI's only inbound channel is
IRQ-bind→notification.

### 1.8 `libveridian` + `shared` — the ABI surface userland gets

`libveridian/src/syscalls.rs` (1434 lines) wraps the ratified table:
IPC (`send`/`recv`/`call`/`reply_recv` + zero-copy variant), cap ops
(copy/mint/move/revoke), TCB lifecycle (create/configure/start/
suspend/resume/delete/fault-handler/snapshot/reply family), VSpace +
frames (map/unmap/protect/anon — dev-gated), notifications
(signal/wait), scheduling (priority/affinity/migrate/policy-inject),
IOPORT_ENABLE, INTERRUPT_BIND/IRQ_ACK, the legacy `SYS_VIRTIO_*` door
family (40–48), `SYS_PROCESS_EXIT` (49), VM/VCPU/GMEM (50–59, 71/73/74/
76), DMA domains (60–66), DEVICE_CLAIM/CFG (70/75). `shared/` carries
the wire contracts: `d3_contract`, `assist_contract`, `ddenv`,
`slot_layout`, `inventory`, `vbridge_contract`, `component_abi`,
`boot_info`. Missing as a *library*: a runtime-0 crate for new programs
(the `_start`/RDI capture/arg0/panic boilerplate each domain hand-copies
— vfs and assistant both carry it verbatim), a print/num formatting
helper, and the service-client stubs (today every client re-implements
`call_words`/`call_deadline` and the NEXT pull).

### 1.9 `conformance/` — the oracle harnesses (and the only client ELF)

`conformance/blk` (BLK-CONF v1: cases/link/table, host loopback +
`D3Link`), `conformance/blk-tcg-client` — the one existing
*second-domain client*: a claims-free ELF staged under the conf profile
that OP_LOOKUPs `blk`, HELLOs, runs the verdict table over the real
door (the exact shape a shell client rides). `conformance/assist`
(ASSIST-CONF v1, 25-leg model table + mutation legs). These prove the
service-wire client pattern works from a non-init ELF; they are test
harnesses, not user programs.

### 1.10 Build/boot packaging today

Per-runner assembly, not a build system: each `tools/run-*-tcg.sh`
cargo-builds `veridian-bootloader` (UEFI target), the kernel (feature
triple), `init` (init-features like `blk-conf-profile`), and whichever
domain ELFs the leg needs (`-T agent.ld --entry=_start -static`),
`tars` them into `initramfs.tar` on a generated ESP
(`EFI/veridian/{init.elf,initramfs.tar}`), builds the D1 image with
`tools/build_d1_disk.py`, and boots OVMF pflash + `-serial stdio
-display none` on QEMU 6.2 TCG (a ≥9.x local build exists for IR/NPT
legs). Nothing user-facing: no single `make run`, no image artifact a
user downloads, no manifest describing the composition — the profile
*is* the runner script.

## 2. The gap table — the honest distance to "recognizable OS"

| Need | Today | Required |
|---|---|---|
| Interactive console | In-init fb+PS/2 shell exists; unreachable under `-display none` (every evidence run); no serial input door | A headless-console path — serial (COM1 in/out) or a claimed virtio-console — serving a real shell on TCG stdio (G-U1/U2) |
| Shell as a client | `execute_command` prints canned strings; `ps`/`cap` are hardcoded; zero IPC | Shell domain speaking registry/vfs/assistant wires (reply-bound door client — the blk-tcg-client shape); `ps`/`mem` real via init bookkeeping or an introspection door |
| Program loading | ELF load exists — once, at boot, from the static DRIVER_DOMAINS/agent tables | A runtime spawn service + `run <path>` (vfs → ELF → domain) with an authority ruling (G-U4) |
| Filesystem | VRD1FS fixed-layout ≤6 entries, RO wire, single-requester | `ls`/`stat` ops, a multi-requester contract, and a writes ruling (D2 masked-write vs declared tmpfs vs RO-forever) |
| Service fabric | registry 32 slots flat; D3 + ASSIST wires; single-requester doors | Versioned "fabric crate" for clients; multi-session discipline where user-facing |
| Demo programs | Evidence legs (tcg_driver chain, conformance clients, assistant self-session) | User-invokable programs (`hello`, `fetch`, `ask`, `bench`) wired into the shell |
| Packaging | Per-runner ESP+initramfs+D1 assembly | One composition manifest → image; userland crate template + doc |
| Process model | Domains exist; exit=SYS_PROCESS_EXIT park; no enumerate/kill/reap | init-owned process table (it spawned them — bookkeeping, no kernel change) + a lifecycle wire |

## 3. Gap list (ranked)

- **G-U1 — No reachable interactive surface.** The system's only UI a
  human can touch requires `--show-display` + PS/2, and even then runs
  canned commands. On the evidence profile (headless TCG) there is no
  input path at all — `SYS_PRINT` is one-way, and IRQ-driven input needs
  a device to bind (PS/2 is GUI-coupled; COM1 is the kernel's own debug
  UART). Options, all needing an architect ruling (§5, R-U-*) —
  (a) native serial console: a `console` domain claims the UART
  (IOPORT_ENABLE on COM1 + INTERRUPT_BIND IRQ 4 — singleton rule and the
  kernel-debug-sharing question are the ruling); (b) a virtio-console
  *device claim* by a native console domain — fits QEMU's transport but
  collides with R-LDD-1's letter (new native device driver) unless ruled
  an OS-pillar carve-out like R-AI-1; (c) keep fb+PS/2 and accept
  display-only interaction (rejected for evidence runs — TCG stays
  headless). Phase-31's `virtio/console.rs` is *guest-facing* — it does
  not give VeridianOS input; the honest near-term answer is (a).
- **G-U2 — No client, no program model.** The fabric has providers
  (blk, vfs, assistant) and exactly one proof client
  (`blk-tcg-client`). There is no `run`/`exec`, no shell-side
  OP_LOOKUP+D3/ASSIST call path, no second-ELF client for `assistant`
  (its own lane deferred exactly this). A spawn/exec contract is the
  largest kernel-adjacent item: who may mint CNode/VSpace/TCB for an
  arbitrary program (today only init, and only at boot, from the static
  tables). Pure-init implementation is possible (init owns the boot
  untyped pool and the slot allocator) but the authority/delegation
  model — can a spawned program itself spawn? what budget does a
  user-invoked program get? — is architect territory, and the
  hand-allocated init-root slot map (the comment-budget that already
  produced one real collision) must become a real allocator first.
- **G-U3 — fs semantics vs "files".** VRD1FS is a fixture fs (6 fixed
  entries, flat, one masked-write scratch sector). The D3_VFS wire has
  OPEN/READ/CLOSE only — no LS/STAT/SEEK/WRITE; single-requester
  (DQ-28-9a) means a shell `cat` and a program's read can't coexist.
  `veridian-vfs-core` already models the upgrade path (mounts,
  namespaces, fd tables, ABI-versioned envelopes) — none of it is on the
  wire. Write policy is a ruling: DQ-RM-4 declared VFS RO ("the Linux
  side is where files are written"), which contradicts a *native*
  userland that needs scratch space — options: keep VRD1FS RO + a native
  tmpfs service (in-RAM fs, no device), amend the D1 writable-mask into
  a real VFS_WRITE, or accept RO-forever for native (doc ruling).
- **G-U4 — Packaging/discovery surface.** Adding a program today means:
  new workspace member + copy-paste `_start`/RDI boilerplate + linker
  flag duplication + initramfs staging in a runner + hand-allocated
  CSpace/DDENV/slot math. There is no `user/` or template crate, no
  composition manifest, no docs. This is cheap-but-broad engineering —
  the difference between "evidence components" and "userland" is mostly
  this.
- **G-U5 — Process lifecycle observability.** `ps` is hardcoded because
  nothing enumerates threads/domains. init knows what it spawned (the
  DRIVER_DOMAINS table + agent spawns + sync channels) — a truthful
  `ps`/`domains` is init bookkeeping, zero kernel surface. A richer
  introspection door (SYS_DEBUG_*) collides with the R0.12 freeze
  direction — prefer bookkeeping.

## 4. Architecture options for the userland host

| Option | Shape | Verdict |
|---|---|---|
| **A — in-init userland (status quo)** | Shell/console stay link-section payloads inside init; programs stay boot-staged | Rejected for the target — init is already 6k lines of phase history and holds the untyped pool; the console arm is *correct* as boot-evidence scaffolding, wrong as the OS's UI |
| **B — service-domain userland (vfs template)** | `shell.elf`, `console.elf`, `spawn`/process-manager domain as ordinary `DRIVER_DOMAINS` claims-free services; `run` via the spawn service's door | **Recommended** — rides the proven fabric verbatim (28.1 spec shape + DOMAIN_SERVICE band + reply-bound wire + DDENV env channel); every piece H/T-provable; the shell becomes just another service client, and `ps`/`ls`/`cat`/`ask` are client calls, not canned text |
| **C — programs in the LDD** | Userland lives in the Linux guest, exported over vsock | Rejected as the identity (R-LDD-6 governs *apps*; the pillar carve-out precedent covers OS services); legitimate *oracle* only — and K-gated anyway |

Recommended shape: **B** — with init slimmed over time to boot + spawn +
bookkeeping, and the console/shell extracted as their own domains (the
registry already proves the split works: `registry.elf` is a real ELF,
`registry_srv` was its in-init fixture).

## 5. Proposed workstream — Track U (native userland)

Parallel track, not a number on the R0.x spine (28–42 are claimed);
Track U steps number `U1…` and cite evidence classes per R-LDD-9 (H host
/ T TCG / K nested-KVM / HW bare metal; K legs parked, never absent).
Placement mirrors Track G: doc + host work now, TCG legs on the
milestone runners, nothing touching kernel phases.

| Step | Deliverable | Class | Depends on |
|---|---|---|---|
| U1 | **Track-U charter doc** (`kernel/docs/ARCH-DECISION-5-NATIVE-USERLAND.md` candidate): the R-U-* rulings below — console device posture vs R-LDD-1, shell/process-manager split, write policy, spawn authority, userland in-repo ruling; honesty boundary adoption. | doc | architect |
| U2 | **`userland_rt` crate + program template (H):** lift the `_start`/ENTRY_RDI/arg0/panic/print boilerplate + `call_words`/`call_deadline`/NEXT-pull client stubs out of `vfs_server`/`assistant`/`blk-tcg-client` into a shared no_std crate; `user/` template + `docs/USERLAND.md` (how to add a program: crate, spec entry, staging, slot rules). | H | — |
| U3 | **Console service domain — output + input on serial (H→T):** `console.elf` claims-free service; output = serial (SYS_PRINT path or IOPORT'd COM1 write), input per the U1 ruling (UART IOPORT_ENABLE + IRQ-4 notification bind, singleton-rule verdict recorded); wire = a byte-stream service contract (new `console` family or D3-patterned — architect rules at U1); evidence = scripted input over `-serial stdio` drives a real command, marker-chained on TCG. | H+T | U1 |
| U4 | **`shell.elf` domain + real command set (T):** OP_LOOKUP-driven commands — `help`, `ls`/`cat` (vfs), `ps`/`domains` (init bookkeeping door or the registry walk), `mounts`, `run <path>`, `ask` (ASSIST — closes G5's deferred second-client leg), `echo`; line discipline stays minimal (the 128 B + backspace contract ports fine). Replaces the in-init shell; the fb console path is retained as the display-profile fixture. | T | U2+U3 |
| U5 | **Spawn service + `run` (H→T):** a `pm`/`spawn` door owned by init (or a claims-free domain): OPEN the ELF via vfs → parse PT_LOAD → allocate CNode/VSpace/TCB/frames from a *programmatic* slot budget (the comment-budget becomes a real allocator inside init) → DDENV/env channel → start → register in the process table. Spawn authority + delegation model per U1 ruling. | H+T | U1, U4 |
| U6 | **VFS growth to contract (T):** D3_VFS v2 additive ops — `LS`/`STAT`/`SEEK`, multi-requester sessions (per-session binding already exists on D3 — the single-requester pin is a vfs *policy*, lifted as an amendment when more than one client needs files), write policy per U1 (VRD1FS masked-write leg or a `tmpfs` in-RAM provider serving the same wire — a domain, zero kernel change). | H+T | U5 |
| U7 | **Demo suite + composition manifest (H+T):** `user/` programs (`hello`, `fetch`, `ask`, `bench` — all service clients); a `manifest.toml`-style composition the runner consumes (one image recipe instead of per-script staging lists); `tools/run-userland-tcg.sh` as the single evidence entry point. | H+T | U4..U6 |
| U8 | **Lifecycle + observability (T):** init-owned process table surfaced as a `proc` service (ps/kill/exit-status across SYS_PROCESS_EXIT + TCB_DELETE reaping — the 28.7 contract), spawn-budget accounting (untyped watermark visibility — the e1000-stub exhaustion ledger is the precedent). | T | U5 |
| U9 (K-parked) | **LDD-mediated legs:** console-over-vsock from a running guest, Linux-side `veridian-shell` parity client — oracle legs only, never the identity; parked behind Phase-33/34 K prerequisites. | K | LDD legs + box |
| U10 | **"Recognizable OS" milestone (T):** one scripted TCG boot — banner → `veridian>` on serial → `help`/`ps`/`ls`/`cat hello.txt`/`run fetch`/`ask …` all live, marker-chained; the run script is the quickstart doc's core. | T | U3..U8 |

Placement: U1 is architect-blocked; U2 is pure host work starting now;
U3/U4 unblock the *usable* surface on TCG immediately (no kernel
dependency beyond the U1 rulings); U5 is the track's center of gravity
(spawn contract); U6's write half is policy-gated; U9 stays K-parked;
U10 is the exit criterion the "recognizable OS" phrase actually means.

## 6. "Done before GitHub" checklist — mapping

| Item | Today | Gap |
|---|---|---|
| README | Exists (33 lines): alpha disclaimer, phase-status line, seal verification, license | No "what it is / architecture / boot it / screenshot" intro — a visitor cannot tell this is a microkernel OS from the README |
| Quickstart | Absent | No single command boots the OS; runners are per-phase evidence scripts. U7's composition manifest + a `run-userland-tcg.sh` is the quickstart |
| CI | Absent — no `.github/`; the host suite is a manual command (`r01a-host`, 2157/0/19 at P35 head) | Minimum: a check+test workflow on the host suite + `cargo check` matrix over the feature triples the runners pin |
| Examples/demos | `conformance/` + `tools/` fill the role for engineers | No `user/`-facing examples or a guided tour doc (U2/U7) |
| Limitations/honesty | Per-doc boundaries everywhere (R-AI-3, R-LDD-9, DQ honesty rows) | No consolidated user-facing "what works / what doesn't" — a LIMITATIONS.md or README section (TCG-only evidence, no HW claims, RO fs, `-smp 1` fixture, 256 MiB profile) |
| License/seals | LICENSE + `refs/seals/*` + PUBLICATION-1 ledger | Present |
| Contributing/security/issue templates | Absent | Optional for a research repo; note if wanted |

## 7. Honesty boundary (standing — same terms as R-AI-3/R-LDD-9)

- Nothing here makes VeridianOS a usable OS *today*: the only shell is
  in-init scaffolding with canned commands behind a GUI-only input path;
  the only program-loading contract is the boot-time manifest; the only
  client ELF is a conformance harness. Track-U claims start when a
  scripted serial session drives real commands on TCG (T minimum) —
  never before.
- TCG evidence is never hardware evidence; K legs stay K-parked until
  the nested-KVM box exists; no Track-U leg should ever need K to call
  the native userland real — that is the track's point.
- The reply-bound/notification discipline stays the wire convention:
  the 28.6 endpoint-decay defect is *fixed* (root cause: unconditional
  sender-unblock re-pushing queue-linked threads) but two residuals are
  recorded-deferred (stale send-queue entries surviving TCB_DELETE;
  `-smp 1` ai_daemon migrate panic). Service wires remain
  deadline-armed, idempotent, single- or declared-multi-session —
  a shell that multiplies requesters must respect the existing
  typed-ERR boundaries, not dodge them.
- R-LDD-1/R-LDD-6 tension is real and flagged, not resolved here:
  native userland programs are *OS components*, not "applications in the
  LDD" — but the console-input leg brushes the "no new native driver"
  letter. §8 names the rulings; nothing in this lane implements around
  them.
- VFS write posture per DQ-RM-4 is RO; U6 lists options and names the
  contradiction with a native userland, and the architect rules —
  this doc does not amend it.

## 8. Architect rulings requested (the R-U set)

| DQ | Question | Planning-lane default |
|---|---|---|
| R-U-1 | Shell/process host: extract console+shell to `DRIVER_DOMAINS` service domains (B above), or keep in-init? | B — domains; init slims to boot+spawn+bookkeeping |
| R-U-2 | Console input device: native UART claim (IOPORT+IRQ4, kernel-debug-sharing policy), virtio-console claim (R-LDD-1 carve-out needed), or display-only acceptance? | Native UART claim; virtio-console rejected (it's the *guest-facing* model today and a native claim is a driver under the charter's letter) |
| R-U-3 | Spawn authority: init-only spawn service (centralized PM) vs delegated spawning (domains mint children)? | init-only spawn service; delegation revisit at U8 |
| R-U-4 | fs write policy: RO-forever (DQ-RM-4 stands) vs VRD1FS masked-write amendment vs a native tmpfs provider on the same wire? | tmpfs provider — zero kernel/contract change, honest about RAM bounds |
| R-U-5 | Userland code location: in-repo `user/` + workspace members, or a sibling repo? | In-repo — evidence runs stage from one tree; a sibling repo fractures the T-class proofs |
| R-U-6 | `ps`/introspection: init bookkeeping service vs a SYS_DEBUG_* enumeration door (R0.12-freeze-adjacent)? | Bookkeeping — zero new kernel surface |
| R-U-7 | Registry upgrade: is a withdrawal/lease sweep (dead-provider reaping) in Track-U scope or deferred? | Deferred — document the limitation; a stale door fails typed on CALL anyway |

**ARCHITECT dispositions (ratified — binding):** R-U-1 **B** — service-domain userland; init slims to boot+spawn+bookkeeping over time. R-U-2 **native UART claim** — console domain takes IOPORT_ENABLE COM1 + IRQ-4 bind; kernel-debug sharing posture: UART is claim-owned once bound (debug lines pre-claim stay boot-evidence only); virtio-console claim **rejected** (R-LDD-1 letter stands — it's the guest-facing model). R-U-3 **init-only spawn service**; delegation revisit at U8. R-U-4 **tmpfs provider** on the same D3 wire — DQ-RM-4's RO ruling stays for VRD1FS-on-blk; native writes go to RAM. R-U-5 **in-repo** `user/` + workspace members — evidence runs stage from one tree. R-U-6 **init bookkeeping** — no SYS_DEBUG_* door. R-U-7 **deferred** — stale doors fail typed; lease sweep is a later hygiene item. The U-step map U1..U10 is adopted as the Track-U spine; U1 charter lands next.

**Track-U disposition:** the U1 charter landed as `kernel/docs/ARCH-DECISION-5-NATIVE-USERLAND.md` (this commit) — R-U-1..7 recorded as binding rulings verbatim, the honesty boundary adopted, the U1..U10 spine carried verbatim. The rulings are normative via the charter; this section stays the survey's own record.

## 9. Top-line answers

- **What exists:** a real boot+spawn+service fabric (init →
  DRIVER_DOMAINS/spawn_agent → registry/vfs/assistant/vmm on
  DOMAIN_SERVICE bands over reply-bound D3/ASSIST wires), a working
  but unreachable fb+PS/2 shell, a fixed-layout RO filesystem mounted
  through a claimed blk provider, a real-model assistant domain, and a
  conformance client that proves second-ELF service clients work.
- **Recommended shape:** in-repo service-domain userland (option B) —
  `console`+`shell`+`spawn` as claims-free services on the existing
  fabric; `run`/`ls`/`cat`/`ps`/`ask` as real clients; init slimmed to
  boot + spawn + bookkeeping.
- **Top 3 gaps:** (G-U1) no reachable interactive surface — no serial
  input door, shell GUI-bound; (G-U2) no client/program model — no
  `run`, one proof client, static boot-only spawn tables; (G-U3) fs
  semantics vs "files" — 6-entry RO fixture, single-requester wire, and
  a write-policy ruling owed.
- **Placement:** U1 is architect-blocked (rulings R-U-1..7); U2 starts
  now on host; U3/U4 make the OS *usable on TCG* with no kernel
  dependency; U5 is the center of gravity; U9 K-parked; U10 = the
  "recognizable OS" TCG milestone.
- **What this doc does not do:** touch `docs/ring0/`, amend a ratified
  contract, write implementation code, or claim any evidence class it
  did not run (this lane is document-only — no cargo builds, no TCG
  runs were executed or claimed).

## U-ledger

| Step | Branch | Head | Evidence | Pins | Notes |
|------|--------|------|----------|------|-------|
| —    | —      | —    | —        | —    | Track U chartered by survey only; first row lands with U1 |
| U1 charter | `track-u/1-charter` | _see commits_ | doc-only: `kernel/docs/ARCH-DECISION-5-NATIVE-USERLAND.md` — R-U-1..7 verbatim as binding rulings, honesty boundary adopted, U1..U10 spine verbatim; Track-U disposition line appended to survey §8 | doc-only lane — no cargo, no TCG run executed or claimed; markdown parses, links resolve | charter matches ARCH-DECISION-4 conventions; next item U2 `userland_rt` + `user/` template |
| U2 runtime | `track-u/2-userlandrt` | _see commits_ | `userland_rt/` (domain_entry! weak-`_start` trampoline + ENTRY_RDI + corroborate + call/recv/reply legs + lookup/register + park/halt + print), `user/hello` template, `docs/USERLAND.md`; assistant + blk-conf-tcg-client + vfs_server now consume it | host suite 2234/2234 held; kernel + scoped workspace checks clean; TCG: blk-conf 28-leg verdict PASS through the moved client; g3-assist chainS wedged on HEAD (preexisting G4 lookup-loop bound) | vfs keeps pin-frozen copies (r28_*); r27_8 AUDITED excludes conformance crates; `cargo check --workspace` broken at base (scroll E0152); spawn wiring deferred to U5 — sidecar `kernel/logs/solo-integration/track-u2.cmd.txt` |
| U3 console | `track-u/3-console` | _see commits_ | `console/` domain crate on `userland_rt` (registers `console`, serves `shared/src/console_contract.rs` ops 0x60..0x68 — HELLO/WRITE/READ-byte-or-none/FLUSH/CLOSE, cloned D3 epoch + closed ERR space); `DriverDomainSpec` += `platform_claim` (IoPort 0x3F8..0x400@32 + Interrupt IRQ-4@33 mints, claim_span preflight) + `aux_tcb` (rx worker TCB@34); 16550 init + IRQ-4→notif→READ path; WRITE→UART TX direct (recorded choice) | host suite 2260/2260 held; scoped cargo checks clean; TCG `run-u3-console-tcg.sh` all chains in order — injected `~K~` over COM1 pipe fires IRQ-4, rx drains n=3 + echoes, door serves `read byte=0x7e`; blk-conf regression verdict in sidecar | TCG-only evidence, never hardware; `platform_claim`/`aux_tcb` are new spec fields (inventory can't express ISA UARTs — architect call); kernel-debug lines pre-claim stay boot-evidence only; sidecar `kernel/logs/solo-integration/track-u3.cmd.txt`, verbatim log `kernel/logs/track-u3/` |
| U4 shell | `track-u/4-shell` | _see commits_ | `shell/` domain crate on `userland_rt` (registers `shell`, binds console epoch, line discipline over COM1 pipe); commands v1: help, echo, hello, ls/cat (per-command vfs epoch, byte-verbatim out, `approx-bytes=` for the 8B tail pad), ask (ASSIST second-client leg — prompt-lapse settle + bounded-stale NEXT drain, real tokens emitted), ps/domains/mounts (bounded registry probes — no SYS_DEBUG door per R-U-6), quit (epoch CLOSE + park, not a shutdown claim); vfs gains ratified D3_OP_CLOSE epoch release (owner-only, idempotent); assistant CLOSEs vfs at all staging exits; vfs READ windows shrink to 512B (TCG NEXT-pull latency vs 400ms reply deadline; lapsed reads are unrecoverable — cursor advances on orphaned replies); `DriverDomainSpec` += shell.elf 8th (cnode 935, tcb 936, service 937..942, anchor 943 never-minted, stage_span 944..999 — demand 50) | host suite 2291/2291 held; scoped cargo checks clean; TCG `run-u4-shell-tcg.sh` all chains A/R/B/V/G/C/P/X/S in order + order pairs honored — scripted `help/echo/ps/mounts/ls/cat/ask 'Once upon a time'/quit` over the COM1 pipe produced `commands: help echo ls cat ask ps domains mounts hello quit`, `u4 shell live`, `VERIDIAN-D1-FILE-CONTENT-0 hello from virtio-blk`, `generated emitted=32 bytes=91`, `shell: console epoch released, parking (not a shutdown)`; U3 console runner non-regression green | TCG-only evidence, never hardware; vfs D3_OP_CLOSE + sequential-requester shape needs architect ratification; 400ms IPC deadline vs TCG multi-hop pull legs (sector-window fix + settle are workarounds, not contract changes); shell self-throttles idle READ polls (per-call kernel COM1 prints); in-init fb+PS/2 shell stays as display-profile fixture; sidecar `kernel/logs/solo-integration/track-u4.cmd.txt`, verbatim log `kernel/logs/track-u4/` |
| U5 spawn | `track-u/5-spawn` | _see commits_ | `pm` spawn door inside init (R-U-3 door-variant — a dedicated server thread in init's own VSpace/CSpace: endpoint@1059, TCB@1060, staged 4-page stack@1061..1065 VA 0x9400_0000); contract `shared/src/spawn_contract.rs` ops 0x70..0x78 (HELLO/RUN/LIST/STATUS/NEXT/CLOSE → ACK/ERR/DONE, `class|payload<<32`, closed 10-code ERR alphabet, D3 wire discipline — HELLO epoch + next-pull + CLOSE release + deposited-cap revoke); programmatic `SpawnPool` (`init/src/loader/spawn_pool.rs` — 2 bands × 32 slots at 1065..1129, acquire typed `pool-exhausted`, release = failed-spawn rollback only); proc table (`init/src/proc_table.rs` — 20 rows, monotonic pids, `.elf`-strip, 32B names, 6-word wire rows); `DriverDomainSpec` += `registry_door` (registry-endpoint-only mint at child slot 96 — claims-free service-client shape, service/registry_door preflight-exclusive); shell `run <name>` + `ps`/`domains` prefer pm LIST pull with the U4 registry-probe fallback kept | host suite 2311/2311 held (+12 `u5_*` pins: contract band/ERR alphabet/codec/row+name geometry, pool door+band layout/disjointness/refusal lattice/stage fit, proc-table record/truncate/full/wire words); scoped cargo checks clean; TCG `run-u5-spawn-tcg.sh` — scripted `help / run missing / run hello / ps / run hello / run hello / run hello / ps / quit` over the COM1 pipe produced `[SPAWN] door thread armed` + `[SPAWN] registered as pm` + `no-such-program` + bands 0,1 `[HELLO] alive/done` + `state=live` ×2 + `pool-exhausted` ×2 + `processes (pm door LIST):` with 7→8 live rows incl `hello`; u4 runner non-regression | TCG-only evidence, never hardware; `MAX_SPAWNED_PROGRAMS=2` is CDT-arena-bound, NOT untyped-bound — `MAX_CDT_NODES=2048` is the kernel's live-cap edge budget and the full U4 fabric leaves ~2 spawned domains' headroom (the pool-4 draft proved program 3 dies inside `SYS_RETYPE` root-node allocation — draft log `kernel/logs/track-u5/track-u5-cdt-bound-draft.log`); raising the arena is a kernel-side knob → **architect disposition needed**; ELF via in-image stage channel (door re-opens the boot initramfs tar — vfs declined: single-requester + unrecoverable lapsed reads + 400ms deadline; bulk-read carry stays vfs-v2); spawned programs print via SYS_PRINT kernel debug (console-bind arm deferred — recorded); the in-init `console-srv` framebuffer retype CDT failure preexists on u4's baseline — arena was already at the edge; sidecar `kernel/logs/solo-integration/track-u5.cmd.txt`, verbatim log `kernel/logs/track-u5/` |
| U-rev review | `track-u/review` | _see commits_ | `REVIEW-INTERNAL-TRACK-U-2026-09-22.md` — internal adversarial+fidelity review of U2..U5; pins: `kernel/tests/r01a-host/src/u_rev.rs` (12 tests — console contract D3-shape + band disjointness + codec parity, R-U-3 init-only spawn, R-U-6 no-SYS_DEBUG surface, RUN charset/traversal guard, pool.release rollback-only, HELLO deposit-revoke presence, registry_door/service exclusivity, aux_tcb↔reserved_slot table consistency); `shared/src/console_contract.rs` mounted in host harness | host suite 2344/2344 (+17 over HEAD's 2327 = 12 u_rev + 5 console_contract in-file tests newly mounted; cited base 2318 is +9 stale from later pin lanes); all ledgered TCG claims reproduced verbatim from raw logs — U3 IRQ-4 bind+~K~ rx leg, U4 command alphabet+ASSIST tokens+park, U5 spawn chain+pool-exhausted×2+LIST 7→8; U2 sidecar-transcribed only (no committed raw log) | VERDICT **REVISE** — 0 critical / 2 major / 7 minor / 9 notes: M-U-1 RUN resolves whole initramfs (service ELFs spawnable) + no post-spawn band reap → two dead runs wedge the 2-band pool permanently while ps reports live; M-U-2 spawned programs minted registry WRITE EP + full bootstrap untyped ALL-rights (permanent name-squat, 32-row exhaustion, CDT-arena drain); corrective lane before U6/U7 merge — report at repo root, sidecar `kernel/logs/solo-integration/track-u-review.cmd.txt` |
| U-rev corrective | `track-u/rev-corrective` | _see commits_ | M-U-1a — RUN operand bound to `user-<name>.elf` (the `user-*.elf` initramfs member class IS the declared program manifest — no stricter manifest table exists in init: `DRIVER_DOMAINS` is the service table, not a program manifest); `run registry`/`run vfs_server` resolve to absent `user-*.elf` members → typed `no-such-program`, never a service spawn. M-U-1b — RUN is the recorded lazy-sweep entry point: `reap_dead_bands()` probes each used band's domain TCB with a same-priority `SYS_TCB_SET_PRIORITY` (kernel early-Ok no-op on a live thread; `bound_tcb_thread_idx` fails once the 28.7 exit path's post-switch reaper erased the thread → `u64::MAX` = dead) → `tcb_delete` + per-slot `cnode_revoke` + proc row → `SPAWN_STATE_EXITED` + `pool.release` (`[SPAWN] reaped band N`); new `user/bye` crate exits via `SYS_PROCESS_EXIT` — the wedge program. M-U-2a — spawned registry EP mint stays WRITE but carries badge `DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE`=1 and the registry refuses `OP_REGISTER` from a badged caller (status 5 `REGISTER_DENIED`) — lookup stays open to both classes, the badge is unforgeable without GRANT. M-U-2b — `grant_untyped: false`: no bootstrap untyped mint at all (the honest minimal for a lookup-only program — no sub-range split needed). m-U-1 — cap-deposit revoke hoisted ahead of dispatch on every reply-bound door (spawn, console, vfs, assistant) + every registry refusal path (kept = cap_slots[0] on successful REGISTER only). m-U-2 — console rx thread drains once more post-`irq_ack`, pinning the IRQ-4 edge window closed. m-U-3 — `aux_tcb.child_slot` must equal `spec.reserved_slot`, refused at loader preflight. m-U-4 — console HELLO empty version window → `unsupported-version` (stray bits stay `malformed`). m-U-5 — shell `con_read` returns three-way `ConRead`; ERR/BUSY surfaces once per streak on the debug channel, never "no byte". m-U-6 — vfs staged read bytes cleared on HELLO-bind and `D3_OP_CLOSE` (epoch-scoped). m-U-7 — `D3_VFS_CLOSE` replies `D3_OP_ACK` | host suite 2357/2357 held (base 2344 +13 = 5 new u_rev pins + 8 from landed-fix pinning); both cargo gates clean; TCG `run-u5-spawn-tcg.sh` — wedge verbatim: `run bye` → `[SPAWN] run bye -> band 0` + `[BYE] alive/exit` → second `run bye` → `[SPAWN] reaped band 0` + `[SPAWN] run bye -> band 0` again; `run registry` → `no-such-program` typed refusal; `run hello` end-to-end on the narrowed mints (`[HELLO] alive/corroborated/registry blk=/done`); `pool-exhausted` ×2 on the live bands; ps rows print ` exit bye`; u4 runner non-regression | TCG-only evidence, never hardware; sidecar `kernel/logs/solo-integration/track-u-corrective.cmd.txt`, verbatim logs `kernel/logs/track-u-corrective/`; u_rev.rs pins rewritten for the landed fixes (release=2 bounded callsites, revoke coverage, aux preflight, narrowed mints, post-ACK drain, epoch staging, ConRead) + bye on the pinned surfaces; carries recorded in the dispositions block below (n-U-2 hygiene row, n-U-4 → ASSIST hazard note, n-U-3/n-U-6 resolved, n-U-7 already-fixed) |
| U8 proc | `track-u/8-proc` | _see commits_ | pm contract v2 — the additive append the architect ruled for (no second domain): `SPAWN_OP_KILL`=0x79 + `SPAWN_OP_BUDGET`=0x7A land past the reply alphabet (0x76..0x78 untouched; every v1 wire shape frozen — `SPAWN_REQUEST_OPS_V2`/`SPAWN_ERR_CODES_V2` adjoin the v1 tables); `SPAWN_VERSION` 1→2 with `SPAWN_VERSION_MIN`=1/`MAX`=2 + `spawn_negotiate_version` (VB1 max-of-intersection on the HELLO's [min,max] window; the epoch carries `epoch_ver`, v2 ops refuse typed `unsupported-version` on a v1 epoch); `SPAWN_STATE_KILLED`=3; ERR alphabet stays contiguous 1..=13 (`NOT_SPAWNED`=11/`ALREADY_EXITED`=12/`KILL_FAILED`=13 — `NO_SUCH_PID`=9 predates v2); `SPAWN_BUDGET_ROW_WORDS`=6. Exit status IS the row's `state` word — `SYS_PROCESS_EXIT` takes no arguments (the kernel's arm ignores message registers), so `exited` (sweep-observed) / `killed` (door-initiated) is the whole honest record and no code is fabricated — the limit is named verbatim in the contract's own amendment block. KILL rides the shared `reap_dead_band`/`revoke_band` machinery: sweep entry (same rule as RUN/STATUS) → live-check → `band_index_of` (cnode-slot-only — service/agent anchors never alias the pool) → `is_used` → same-priority probe → checked `TCB_DELETE` → revoke → `mark_killed` → `pool.release` → `[SPAWN] killed band N` before the ACK; the typed lattice is `no-such-pid`/`already-exited`/`not-spawned`/`kill-failed` — R-U-3 holds (spawned bands only, never services). BUDGET arms a pull of `1+MAX_SPAWNED_PROGRAMS` rows (totals `[max,live,stride,stage_slots,pool_base,pool_limit]` + per-band `[index,used,cnode,tcb,stage_base,stage_limit]`) — band occupancy IS the honest figure; the kernel's untyped watermark is an internal monotone retype counter with NO init-readable surface (named verbatim, R-U-6 — no debug door). Shell `kill <pid>`/`status <pid>` (`killed pid=`/` pid=` ride ONE con_write each so the scripted grep survives the SCHED interleave), `ps` gains the `kill` row glyph + the budget footer (`spawn bands used=L/T stage=N-slots region=B..L`, per-band used/free rows, `untyped watermark: kernel-internal (no init-readable surface)`); shell staging relocated 944..999 → 3700..3760 — the U8 surface grew the ELF's measured stage demand to 59 (over the 55-slot CPTR-adjacent band; the top root-map band sits clear of every declared span, agent/LLM band, and static row — the old band's pins moved with it, `r29_5`/`r36_2` restated); `u5_spawn`/`u_rev` pins updated for the legitimately moved invariants (VERSION→2 window, V2 disjointness, release paths 2→3) | host suite **2411 passed; 0 failed** (base 2401 +10 `track_u8` pins: v2 ops continue the sequence past replies, VB1 version window, contiguous ERR alphabet, killed-state + budget row shape, no-fabricated-exit-code grep-shape, KILL refusal lattice wired, `band_index_of` cnode-slot bounds, watermark documented-not-figured, STATUS sweeps like RUN, minimal shell surface); both cargo gates clean; TCG `run-u5-spawn-tcg.sh` U8 leg — `status <bye>` → `exit` row; `kill <svc pid>` → `not-spawned`; `kill <live hello>` → `[SPAWN] killed band` + `killed pid=`; `ps` → `kill hello` row + `bands used=` + `untyped watermark` limit line; `status <killed>` → `kill` row; `status 999` → `no-such-pid`; `kill <dead>` → `already-exited`; all prior chains green | TCG-only evidence, never hardware; the exit-status record is `exited`/`killed` only — no exit code exists on the 28.7 wire (SYS_PROCESS_EXIT carries no status word) — named verbatim; the budget figure is band-occupancy only — the watermark has no init-readable surface (R-U-6); flagged carry for architect disposition: a NEXT-pull row word misclassifies as ERR/DONE when its low 32 equal 0x77/0x78 — reachable only by pid 119/120 (table caps at 20) or a 1-char `w`/`x` program name (charset permits, manifest holds none) — latent today, same fix class as the pull-arm hazard; sidecar `kernel/logs/solo-integration/track-u8.cmd.txt` |

| U6 vfs2 | `track-u/6-vfs2` | _see commits_ | D3_VFS v2 additive ops band (contract doc A-U6-VFS amendment, v1 ops 0x40..0x43 byte-stable): `LS=0x44` (flat-root enumeration — 6-word dirent rows `[name0..3, byte_len, type]` staged through the session pull), `STAT=0x45` (2-word stage — honest exists+size), `SEEK=0x46` (whence SET:1/CUR:2/END:3 — 0 malformed; ACK carries new cursor), `CREATE=0x47`/`WRITE=0x48`/`DELETE=0x49` served by the write provider only — blk stays RO forever as the typed `read-only` refusal on the wire (R-U-4); typed ERR replies `D3_OP_ERR|code<<32` (v1 readers still see low `D3_OP_ERR`) over the closed 12-code alphabet; **multi-requester amendment**: the single-requester vfs policy is lifted — `shared/src/d3_session.rs` `D3SessionTable` binds ≤4 per-tid sessions at HELLO (idempotent re-bind, `sessions-full` typed), every non-HELLO op resolves `find(tid)` → `no-session`, `D3_OP_CLOSE` releases only the caller's session + owned fds (idempotent ACK), pulls are per-session (lapse on non-NEXT, a foreign session's traffic never lapses yours); vfs_server serves the table + `SESS_STAGE[4×512]` (same 2048B total stage); **tmpfs provider** (`tmpfs/` claims-free domain on `userland_rt`, registers `tmpfs`, `requests:&[]`, slots 1130/1131 + service 1132..1137 + stage 1140..1199 — above the spawn pool, below the rodata window, BEFORE the shell row): same D3_VFS wire over a bounded RAM arena `TMPFS_ARENA_BYTES=64KiB`/`TMPFS_MAX_FILES=8`/`TMPFS_FILE_CAP=8KiB`/`TMPFS_WRITE_CAP=40B` — CREATE/WRITE/READ/LS/STAT/SEEK/DELETE with typed `too-many-files`/`file-too-large`/`bad-handle`/`not-found`; shell gains `tmp:`/`blk:` namespace routing (bare = blk read-path, writes demand the prefix), commands `write`/`append`/`rm`/`stat`/`tail` + `mounts` 3-provider row + bare `ls` enumerating both namespaces; `user/filereader` is the spawned second-requester evidence program | host suite 2407/2407 held (+30 `u6_*` pins over the merged U-rev head's 2377: v2 ops-band additive + err codec/alphabet + wire shapes + whence-never-0 + session bounds/bind/find/release/fd-ownership/per-session-pulls + vfs serve multi-requester shape + blk RO-forever + tmpfs bounds/serve-write-path/claims-free row + shared-table + shell namespace split; rebased onto `p37/5-doctails` — m-U-1 revoke is the loop-top blanket, m-U-6 staging is stage-zero-on-release, m-U-7 CLOSE→ACK, `run` resolves `user-*.elf` only); scoped cargo checks clean; TCG `run-u6-vfs2-tcg.sh` all 11 chains A/R/B/V/G/C/P/X/T/F/S in order — scripted `mounts/ls/write tmp:hello.tmp AABBCCDD/cat/append EEFFGGHH/cat/stat/write blk:ro.tmp/tail multisector.bin/run filereader/cat hello.txt/ls tmp:/rm/cat/quit` produced `arena bytes=65536 files=8 cap=8192` + `ls ns=vfs entries=5` + `AABBCCDD`+`EEFFGGHH` byte-verbatim + `write err code=8 tag=read-only` + `seek-off=256` + `[FR] bound vfs=1 tmpfs=1` + `[FR] vfs hello.txt bytes=56` (concurrent) + `exhaust write err code=11 at-bytes=8192` (file-too-large) + `exhaust create err code=9 at-count=6` (too-many-files at the 8-slot table incl. shell files) + `ls ns=tmpfs entries=8` while `[FR] parking epochs-held vfs+tmpfs` + `cat err code=5 tag=not-found` post-rm; u4+u5 runners non-regression | TCG-only evidence, never hardware; blk RO forever — write-path ops reach only the RAM provider (contract-side, never a kernel gate); session cap 4 is the honest bound (arena + stage sizing — a 5th requester earns `sessions-full`, by design); `userland_rt` carries strong-symbol `memcpy`/`memmove`/`memset`/`memcmp`/`bcmp` (compiler_builtins fat-CGU pull removed every domain — filereader ~5 PT_LOAD pages ≤24 spawn cap, vfs ~8 ≤43, shell ~12 ≤55, tmpfs ~17 ≤60); spawned clients keep SYS_PRINT evidence channel (console-bind arm still the deferred carry); sidecar `kernel/logs/solo-integration/track-u6.cmd.txt`, verbatim log `kernel/logs/track-u6/` |
| U7 demos | `track-u/7-demos` | _see commits_ | `manifest/userland.toml` — the declared image composition: restricted TOML (schema `userland-1`; `[[member]]` tables of string-valued keys only — no serde, grammar documented in-file; parser `tools/manifest.py` is host-side only, `members`/`check` verbs) declaring all 14 members — init (ESP-staged `init` kind) + registry/virtio_blk_driver/vfs_server/tmpfs/console/shell/assistant services (assistant `optional`, model.gguf via D1 disk) + hello/bye/filereader/fetch/ask/bench programs (`user-<run>.elf`, M-U-1a declaratively bound); `tools/run-userland-tcg.sh` — THE single evidence entry point: the tar member list is `manifest.py members`' output (no per-script staging list — additive consolidation, u4/u5/u6 runners untouched), scripted `help/ls/cat hello.txt/run fetch/run ask/run bench/ps/write tmp:hello.tmp AABBCCDD/cat/write blk:ro.tmp/run missing/cat nosuch.txt/quit` over the COM1 pipe, every leg marker- or cmd-gated never wall-clock; `user/fetch` — D3_VFS client (vfs-primary, tmpfs-fallback), `[FETCH] ns=vfs path=hello.txt bytes=56` + verbatim `VERIDIAN-D1-FILE-CONTENT-0` content, a second requester reading while the shell holds its own; `user/ask` — ASSIST client (HELLO→sid→PROMPT inline→NEXT pull→CLOSE + 65536-yield settle + bounded-stale drain), `[ASK] sid=3` → `prompt-lapsed` → `emitted=96 bytes=96`, model not asserted; `user/bench` — bounded 8×8-MAC loop `[BENCH] iters=4096 check=11400714825385622549` deterministic across runs (tsc print information-only, never a perf verdict); all three exit via `SYS_PROCESS_EXIT`, bands reaped by the RUN lazy sweep (spawned_run_count=3) | host suite 2452/2452 (+5 `u7_*` pins: restricted-TOML roster parse incl. `user-<run>.elf` binding + init-ESP rule, the three crates as workspace members on userland_rt/libveridian/veridian-shared, spawned-program shape + per-demo wire legs, runner manifest-driven + command order + demo chains + run-sequencing edges, parser host-side/no-serde); scoped cargo checks clean (`veridian-kernel`, `tmpfs`, `fetch`, `ask`, `bench`, `hello`, `bye`, `filereader`); TCG `tools/run-userland-tcg.sh` green ×1 — all 13 chains A/R/B/V/G/C/P/X/T/S/D1/D2/D3 present in order + 12 order pairs honored + 20/20 details found + refusals typed ×1 each (`read-only`/`no-such-program`/`not-found`) + exit_status=0, timeout-124 designed, ~25min wall (assistant ~1.2MB staging dominates); u4/u5/u6 shared members byte-identical (no edits) | TCG-only evidence, never hardware; `run ask` gates on `[ASSIST] serving door=97` — the assistant registers only after its model stages over the blk wire (minutes at TCG; a lookup before serving earns the typed `assistant-absent` leg, kept as the honest refusal); CHAIN_D1 drops the verbatim-content needle from the order chain (the D1 mount probe prints the same bytes at boot — content is detail-scanned, first-occurrence can't order there); CHAIN_A uses `console.elf` not `console.elf'...` (a registry print can splice the `'...` tail — observed); crate names are bare `fetch`/`ask`/`bench` per the hello/bye/filereader convention, staged `user-<name>.elf`; manifest location recorded: `manifest/` (not `tools/` — it declares the image, tools consume it); this runner is the quickstart's spine (U10 consumes it verbatim); sidecar `kernel/logs/solo-integration/track-u7.cmd.txt`, verbatim log `kernel/logs/track-u7/` |
| U-rev2 review | `track-u/rev2` | _see commits_ | `REVIEW-INTERNAL-TRACK-U-2-2026-09-22.md` — second internal adversarial+fidelity gate over merged U6 (`5168b1c` vfs v2 + D3SessionTable + tmpfs), U7 (`b3db29a` user/{fetch,ask,bench} + manifest + 13-chain runner), U8 (`36539c7` pm v2 KILL/BUDGET + lifecycle): **REVISE — 3 major / 6 minor / 7 notes**; every ledgered marker reproduced verbatim from `kernel/logs/track-u6|track-u7|solo-integration/track-u8` (chains all present_in_order, order_pairs all_honored, zero fail-patterns); M-U2-1 pm epoch death-blind (`bound_tid` clears only on owner CLOSE — dead requester bricks pm forever), M-U2-2 D3 session tables death-blind (slot frees only on owner `D3_OP_CLOSE`; filereader's parked zombie + KILL'd programs leak permanently — 4 leaks `sessions-full` the userland fs incl. shell epochs), M-U2-3 spawned programs unscoped `pm` clients (HELLO binds any tid — RUN/KILL/epoch-squat reachable; R-U-3 delegation never gated on the wire); minors: SEEK clamp parity (blk no-clamp vs tmpfs), tmpfs fd aliasing on DELETE→CREATE, tmpfs fd-close bare `0` reply, tmpfs deposit-blanket gap, `--no-assistant` unreachable verdict, proc-table-full `pid=0` unkillable spawns | scoped suite **2502/0/19 +19 doctests** verified live; no `track_u_rev2` pins added (dead-epoch/session surfaces are behavioral, not pin-shapes; convention did not require) | corrective scope named in the report: pm caller-class gate (badge-delegated EPs), pm dead-epoch liveness revalidation, D3 session lease-or-notify amendment; sidecar `kernel/logs/solo-integration/track-u-rev2.cmd.txt`; TCG-only evidence, never hardware |

| U10 milestone | `track-u/10-milestone` | _see commits_ | the "Recognizable OS" exit — `tools/run-userland-tcg.sh` extended into the milestone session: scripted `help / ls / cat hello.txt / run fetch / run ask / run bench / ask 'Once upon a time' / ps / write tmp:hello.tmp AABBCCDD + cat / write blk:ro.tmp / run missing / run registry / cat nosuch.txt / run bye / run filereader / run hello / ps / kill <pid> / ps / quit` over the COM1 pipe — every declared manifest member chain-covered (boot spines A/R/B/V/G/C/P/X/T; spawned demos D1/D2/D3; new Y/F/H bands for bye/filereader/hello; K for the kill lifecycle; order-pairs pinning `[ASK] exit`→`cmd=ask`→`ask done` and `[HELLO] done`→`killed pid=`→`cmd=quit`→`parked`); the pool reaches `bands used=2/2` with filereader(band0)+hello(band1) both live before `kill 13` → `[SPAWN] killed band 1` → `killed pid=13` → `  pid 13 kill hello` row beside the still-parked band → `bands used=1/2` → `[SHELL] parked`; `docs/QUICKSTART.md` authored (prerequisites incl. nightly-2026-09-02 + rust-src/llvm-tools/rustfmt/clippy + x86_64-unknown-none/-uefi targets + qemu-system-x86_64 TCG-only + OVMF 4M + staged stories260k.gguf; the one command with verbatim output shapes; `[[member]]` program recipe; honest T-class boundary — scripted serial input, no human typing, K stays K); README gains the one-line OS identity (capability microkernel + native service-domain userland) + `## Boot it`; **in-lane fixes** (2): (1) stale `bound_thread_idx` aliasing — the `SYS_PROCESS_EXIT` reaper erased the scheduler table entry but never cleared the cap-space TCB object's binding, so once the index was reused (assistant provider took fetch's idx 20) `bound_tcb_thread_idx` silently resolved the stale cap onto the new live thread — fetch's band-0 probe reported live forever, the lazy sweep never reaped it, and `run hello` earned `pool-exhausted` with a band free; `delete_thread` now captures the bound object's registry id before the scheduler locks and clears the binding by object identity after the erase (`cap::space::tcb_object_bound_to_thread` + `unbind_tcb_object_if_bound_to` — the index alone can't discriminate post-reuse; CAP_SPACE kept outside THREADS/CORE_QUEUES per the documented lock rule); `SYS_TCB_DELETE`'s post-delete clear tolerates the already-torn-down `None` — a stale TCB cap could previously commandeer a stranger thread (priority-set at minimum, delete at worst), wider than the pool leak it surfaced through. (2) runner scan deinterleave — kernel + userland prints splice mid-line on COM1 (n-U-2), splitting markers across lines (`[loader] domain service 'tmpfs` … `' plumbed` cut by `[SCHED]` + `[CONSOLE]` inserts); `scan_chain`/`scan_order_pair`/details/counts now run on a reconstructed view (`<name>.scan.log` — a trailing `[TAG]…` insert is emitted on its own line and the interrupted fragment rejoins at the next non-`[` line; whitespace-tail fragments like `veridian> ` stay own-line so verbatim counts hold); the raw verbatim log, fail-pattern scan, and sha256 are unchanged | host suite 2467+19/0-fail (+5 `track_u10` pins: runner exists/executable; quickstart names the runner path verbatim incl. channel/targets/T-class boundary; all 14 manifest members referenced by runner chains; milestone legs scripted in order; README Boot section resolves); both scoped cargo gates clean; TCG `run-userland-tcg.sh` — verbatim log `kernel/logs/solo-integration/track-u10.log`, sidecar `kernel/logs/solo-integration/track-u10.cmd.txt` | TCG-only evidence, never hardware — T-class scripted serial input; the `bound_thread_idx` fix is the named in-lane repair the milestone's "merged tree runs it" clause required; the COM1 interleave is now evidence-survivable on the scan side (n-U-2 hygiene carry stands — the kernel print itself is unchanged); K items stay K (U9 vsock/parity client parked) |
| U-corr2 death-blind doors | `track-u/corr2` | _see commits_ | the three U-rev-2 majors closed on the review's own probe class: **liveness = a scratch retyped TCB per door** — `SYS_TCB_BIND_THREAD` on `SPAWN_DOOR_PROBE_TCB_SLOT`=944 (init) / `DOMAIN_SERVICE_PROBE_TCB_SLOT`=103 (vfs+tmpfs, self-retyped from child slot-1 untyped) fails iff the tid→thread table has no entry; the retype's default priority 128 makes its priority-apply on a live thread the same-priority no-op the M-U-1b band probe established. **M-U2-1** pm HELLO-vs-`bound_tid` collision probes first: proven-dead frees the epoch + admits the caller, journaled `pm epoch reclaimed dead-tid`; a parked-but-alive holder stays `busy` — a legitimate lease (dying-but-not-reaped still reads live, caught on the next probe — the band-reap convergence class). **M-U2-2** both providers' sessions-full admission sweeps `sess.bound_tid(idx)` the same way: proven-dead releases exactly like owner `D3_OP_CLOSE` (slot + owned fds + armed pull + stage clear), journaled `d3 session reaped`; admission retries once — still-full means every holder is alive. Contract ruling verbatim: *a session slot is reclaimed only when its owning tid is proven dead by the liveness probe; a parked-but-alive holder is a legitimate lease — parking is not death*. **M-U2-3** caller-class gate is structural, never a name and never a cap-carried badge: RUN records the spawned thread's `SYS_TCB_CREATE`-returned **tid** on its pool band (`SpawnPool::record_tid`, cleared on every release); the door matches the kernel-delivered `sender_tid` (caller-authored nowhere — kernel-written into the message) against the live-band map, so RUN/KILL/BUDGET from a spawned program take typed `forbidden`=14 while services/shell/agents never match. A badged cap mint was tried and dropped with evidence: IPC transfer requires GRANT on the deposited cap (`SYS_REPLY_RECV: capability missing GRANT right for IPC transfer`), and any GRANT-bearing cap is re-mintable in-domain — a cap-carried badge is always forgeable; the tid class is not. Epoch-lifecycle + read/pull ops stay open — a bound spawned-program holder is a bounded read lease, reclaimed on death by M-U2-1. **m-U2** fix-in-lane: -1 vfs SEEK clamps into 0..=len like tmpfs (stat+re-seek converge — the contract's documented behavior); -2 tmpfs fd generation nonce kills DELETE→CREATE aliasing (`TFd.generation` must match `TFile.generation`, bumped on free-slot claim); -3 tmpfs fd-CLOSE replies `D3_OP_ACK` (vfs m-U-7 parity); -4 tmpfs deposit revoke hoisted loop-top (≤3 caps every message); -5 recorded/carried (U10's ORDER_PAIRS unreachable on `--no-assistant` — same known-limit class); -6 `record`==0 rolls the spawn back typed `proc-table-full`=15 (tcb_delete+revoke+release — never a pid-less unkillable domain). n-U2-1..7 record/carry (fidelity-level; n-U2-7 folded into the pull-hazard carry). ERR alphabet stays closed+contiguous 1..=15 | evidence programs `user/{pmprobe,fsbind,fsprobe}` (spawned-program gate caller + dead pm epoch, dead D3 leaseholder, post-sweep readout) + `tools/run-u-corr2-tcg.sh` (legs a–d: reclaim-under-`ps`, sweep under 4/4 pressure, `code=14`×3, parked-alive survives 2 sweeps); host suite **2511/0/19 +19 doctests** (+9 over 2502 — `u_corr2` pins + updated V2/release-count pins); scoped cargo checks clean; TCG-only evidence, never hardware; sidecar `kernel/logs/solo-integration/track-u-corr2.cmd.txt` | origin/track-u/corr2

ARCHITECT dispositions — U4 (merge `473639e`): (1) vfs `D3_OP_CLOSE` epoch release RATIFIED — owner-only on the open epoch, idempotent ACK on a dead one, ahead of the no-session gate; sequential requesters were not representable without it and the contract stays bounded. (2) Lapsed vfs READs are unrecoverable (server completes + advances cursor on orphaned replies): sector-window reads (512B) + settle-then-drain are the committed workarounds; a bulk-read op is a named carry to the U5/vfs-v2 contract. (3) ASSIST NEXT during synchronous generate serving orphaned pulls → named hazard: contract note lands with the next ASSIST touch; a generation/epoch tag on pulls is the candidate v2 fix (carry, G-track). (4) Kernel `IPC_TIMEOUT_ARMED` COM1 print throttling TCG IPC: hygiene carry — gate or drop the print in a future sweep; shell-side RX_POLL self-throttle committed meanwhile.

ARCHITECT dispositions — U5 (merge): (1) `MAX_CDT_NODES=2048` is the real spawn bound — ACCEPT 2 concurrent spawned domains; the CDT ceiling is a named carry shared with the G-track (the G8 hugepage-grant ruling addresses frame granularity, not node count — a node-count raise stays unratified). The `console-srv` framebuffer retype failure at the arena edge is a hygiene carry. (2) ELF via in-image stage channel ACCEPTED as committed shape — vfs declined on honest grounds (single-requester, unrecoverable lapsed reads, 400ms deadline); bulk-read op stays the vfs-v2 carry. (3) Spawned programs print via SYS_PRINT; the console-bind arm is deferred to U6/U7 (compose step). (4) Grant markers assert leg-fired (`bytes=`), not artifact size — accepted.

ARCHITECT-facing carries — U-rev corrective (`track-u/rev-corrective`, the REVISE dispositions lane): (1) n-U-2 — kernel SYS_PRINT keeps writing COM1 after the domain's UART claim ("claim-owned once bound" is not TX-exclusive) → named HYGIENE CARRY: gate or throttle kernel debug prints once a domain claims the UART; left to the architect — the interleave is also the current TCG evidence channel, so a blanket gate costs legibility. (2) n-U-4 — `ask`'s bounded-stale NEXT drain breaks silently at >64 stale replies while `!lapsed`, leaving the pull arm hot on the ASSIST epoch → CARRIED to the ASSIST-contract hazard note (U4 disposition (3) above: the generation/epoch tag on pulls is the same fix class — a pull arm that survives a silent break is the in-epoch twin of an orphaned pull). (3) n-U-7 recorded as already-fixed by the U-rev lane (`console_contract`'s dead `dedup()` line + module mount — its 5 in-file tests run in the counted suite). (4) n-U-3 resolved by M-U-1b: proc rows flip to `SPAWN_STATE_EXITED` on the RUN-time sweep's reap — `live` remains optimistic only between an exit and the next RUN, documented as such. (5) n-U-6 resolved by M-U-2b: spawned programs hold no bootstrap untyped at all — the CDT-arena drain shape is closed, not bounded.

ARCHITECT dispositions — Track-U close (ratified `fbb68be` + `e8ae3eb`): **TRACK U CLOSED** — the exit criterion landed at U10 ("Recognizable OS" — scripted TCG boot to a live `veridian>` session, QUICKSTART.md + README Boot-it, suite-floor non-regression). U-rev-2's REVISE verdict is fully discharged by U-corr2 (`86058f30`/`c423e1df`, merged `fbb68be`): death-blind doors now reclaim on the kernel-verified liveness probe (dead ≠ parked verbatim), the caller-class gate is tid-class structural — a cap-carried badge was proven forgeable under the IPC GRANT rule and dropped with evidence; the kernel-delivered `sender_tid` cannot be caller-authored. Carries that outlive the track (owned verbatim): (1) `IPC_TIMEOUT_ARMED` COM1 print throttle → **39.8** (functional change, not this track's); (2) n-U-2 kernel debug prints over a claimed UART → hygiene carry, gate-or-throttle when a legibility-preserving split exists (the interleave is the TCG evidence channel today); (3) the ASSIST pull-arm generation/epoch tag + `ask`'s bounded-stale drain → **G-track contract v2 note** (the in-epoch twin hazard); (4) `MAX_CDT_NODES=2048` node-count ceiling → shared with G-track, unratified pending a real ceiling need (G8's hugepage ruling addressed frame granularity, not nodes); (5) vfs-v2 bulk-read op → the sector-window workaround stands until the contract revisits. Suite floor at close: **2549 + pin refresh `e8ae3eb`** (u10 roster → 17 members bound to the corr2 runner's chains).

| U.11 spawn-band territory | `track-u/11-bands` | _see commits_ | **reopen-row** (the Track-U closed verdict stands — a bounded extension recorded per the corr convention): architect's raise accepted — `SpawnPool` relocated to the radix-top free span, `SPAWN_POOL_BASE`=3760 / `MAX_SPAWNED_PROGRAMS`=4 / `SPAWN_POOL_LIMIT`=3888, the fence now `INIT_ROOT_SLOTS`=4096 itself (`pool_limit ≤ next_fence` preserved with 208 slots of headroom — structural, not a neighbour's contract); the honest path relocates init's own RUN-time pool territory (minted per-RUN, a contract with nobody), never a live domain's slots — tmpfs@1130 untouched and the U5-vintage 1065..1129 window freed+recorded; shell `pm_budget` pull buffer 24→42 words (totals + 4 band rows = 30 words at 6-word rows — the U8-era 24 would have silently truncated band 3); TCG `run-u5-spawn-tcg.sh` chains ARBVGCPXSO all in order — `[SPAWN] run hello -> band` ×4 (bands 0..3 all live), `pool-exhausted` ×2 at the N+1/N+2 RUNs, ps footer `bands used=4/4 stage=29-slots region=3760..3888` with per-band `band N used stage=3763..3792/3795..3824/3827..3856/3859..3888` rows, `kill 12` → `[SPAWN] killed band 3` → `bands used=3/4`, refusal lattice whole (no-such-program/not-spawned/no-such-pid/already-exited); `run-userland-tcg.sh` non-regression chains ARBVGCPXTSD1D2D3YFHKO all in order — `bands used=2/4` → `kill 13` → `bands used=1/4` | host suite **2565/0/19** (≥2565 gate met — refreshed pins `g10_spawn_bound_is_band_territory` + `u5_pool_door_and_band_layout` assert the 4-band count, the 3760/3888 span, and `SPAWN_POOL_LIMIT ≤ INIT_ROOT_SLOTS`, the retired `1065+2×32=1129 ≤ tmpfs@1130` arithmetic kept as the named U5-vintage record; r28_1 occupied-table + track_u8 `band_index_of` bounds ride the consts generically); both scoped cargo gates clean | TCG-only evidence, never hardware; pool capacity is now a declared constant set (band count + fence invariant + the retired 1130 boundary recorded), never the implicit magic pair; the lone `reason=malformed` fail-pattern hit is the assistant's own T13 typed-refusal leg — preexisting scanner artifact on the u5-g10 runs too; sidecars `kernel/logs/solo-integration/track-u11.cmd.txt` + `track-u11-userland.cmd.txt` |
| U.12 vfs bulk-read | `track-u/12-bulkread` | _see commits_ | **reopen-row** (the Track-U closed verdict stands — a bounded extension recorded per the corr convention): U6's named carry discharged verbatim — `D3_VFS_READ_BULK`=`0x4A` in the vfs band (contract-internal extension recorded as amendment block `A-U12-BULK` status PROPOSED in `d3_contract.rs` — same class as the ASSIST v2 bump, not an ABI row); one request arms a per-session reply band of up to `D3_BULK_MAX`=4096 staged bytes — the honest measured bound: the D3 wire carries one u64 per `D3_OP_NEXT` reply, so the band drains word-by-word but the per-window request round-trips collapse (8 READ rendezvous → 1 READ_BULK on a 4 KiB file; bound = 8× the 512 B pull window = 2× blk's real four-sector `g3` load hop of 2048 B); providers vfs_server + tmpfs both serve the op on OPEN fd state (`SESS_STAGE` resized `[[u8; D3_BULK_MAX]; D3_VFS_MAX_SESSIONS]` — chunked READ keeps the 512 B `D3_VFS_SESS_STAGE` clamp); typed verdicts per contract rules: len=0 → `malformed`=1, bad fd → `bad-handle`=6, len>bound clamps to 4096 (declared clamp-verdict), non-bulk provider → typed `unknown-op` on vfs/tmpfs and the raw blk door's own untyped ERR — a refusal on the wire, never silent; `userland_rt::vfs_read_bulk` drains NEXT→DONE with `err_code` surfacing; `shell cat` runs bulk-first, falls back to chunked only on `unknown-op`, prints `bulk_reads=N chunked_equiv=M`; evidence program `user/bulkread` exercises every leg — pre-session refusal code=3, bound+fill 4096, len0/bad-handle refusals, same-fd interleave one honest position (`chunked=64 bulk=448 verified=1` — 512 B chunked then 3.5 KiB bulk continuing at off 512), armed-pull pause with a second requester's `cat` inside it proving independent windows (`pull-armed half=256` → shell `bulk_reads=1 chunked_equiv=8` → `resumed-pull words=256 verified=1`), clamp leg (`requested=8192 served=4096 verified=1`), blk-door refusal (`hello=0` — the mounted vfs provider holds the blk session — plus `code=0` untyped ERR), epochs released before parking | host suite **2582/0/19** (≥2565 floor held; +8 `u12_bulkread` pins: additive op band, honest bound arithmetic incl. `D3_BULK_MAX == 2*g3_sectors*512`, amendment block, per-provider arms + stage resize + chunked-path preservation + wildcard typed ERR, rt drain contract, shell bulk-first/fallback/print order, program+workspace+manifest declaration, runner staging + interleave order-pairs; `track_u10` roster pin amended 17→18 members incl. this runner); both scoped cargo gates clean (`--target x86_64-unknown-none` + the r02b/pci/iommu/hypervisor feature set) | TCG-only evidence, never hardware; `tools/run-u12-bulkread-tcg.sh` chains **ARBVGCPXTUFS** all present_in_order + all 14 order-pairs honored incl. `pull-armed half=256 → chunked_equiv=8 → resumed-pull` and `parked → filereader alive`; round-trip reduction on the wire verbatim `[SHELL] cat bulk_reads=1 chunked_equiv=8` (4 KiB file), `bulk_reads=1 chunked_equiv=2` on the 1 KiB multisector file, `chunked_fallback_count=0`; sole fail-scan hit `reason=malformed` = the assistant's own T13 typed-refusal leg (preexisting artifact, named in the U.11 row); sidecar `kernel/logs/solo-integration/track-u12.cmd.txt` |
||||||| parent of 0f1edbf3 (phase39 39.8: the doc+structural half — DQ-39-9(a) re-point records appended verbatim at r37-k/r38-k END (6 moot / 11+12 re-pointed per inventory, every leg named at its surviving carrier); carries sweep — all 28 rows re-dispositioned at 39.8 + 8 phase-new rows (F-40-1-5→41.x, F-40-3-1/3→post-freeze amendment-or-fix lane, m-38-2→post-freeze DDENV-schema corrective, FINDING-39-6-1/2 closed 0fb6ee8, m-38-1 record-only); phase-close tails (RING0_ROADMAP close-out naming 39-rev + IOMMU/HYPERVISOR_STATE tails + TRACK-U discharge note); r39_8 x7 structural pins; r28-svc TCG evidence (attributed ARMED lines on the scripted leg); ledger row at END; sidecar r39-8-dispositions.cmd.txt)
| U13 file-utils | `track/u13-utils` | _see commits_ | **reopen-row** (the Track-U closed verdict stands — a bounded extension recorded per the corr convention): client-side `cp`/`mv`/`grep` run entirely on the D3 ops the shell already carries — `READ_BULK` (U12), CREATE/WRITE/DELETE/STAT/OPEN (U6) — zero wire changes: no `0x4B` minted, `D3_VFS_READ_BULK` stays the vfs band's top op, `check-abi-freeze.sh` byte-identical. New shell region between `cmd_rm`/`cmd_stat` (consts + `CopyVerdict` + `fs_stat_typed`/`fs_close_fd`/`fs_copy`/`con_write_utf8`/`grep_row` helpers + `cmd_cp`/`cmd_mv`/`cmd_grep`) and three dispatch arms + help rows — G12's regions untouched (union-merge). Refusal lattice verbatim on TCG: `cp: no-such-file` (OPEN code=5) / `cp: exists` (no clobber, ever — the client STAT exists-check precedes CREATE because tmpfs's CREATE truncates in place; `fs_stat_typed` written because `fs_stat` discards the first word's typed code) / `mv: moved` / `mv: copied-but-not-moved read-only` (the src DELETE's own wire verdict code=8 — never a silent partial) / `grep: no-match` / `grep: pattern exceeds the 64-byte bound` / `grep: err not-found` / the shared 32-B name grammar / the write-path bare-name gate (`cp tmp:c.txt c.txt` → `bare names are read-path` client-side; explicit `blk:` rides to the wire's `read-only` code=8). Bounds honest: `COPY_MAX_BYTES`=8192 = `TMPFS_FILE_CAP` verbatim (`cp model.gguf` → `file-too-large` code=11 before dst touched); `GREP_ROW_MAX`=16 + the m-G3-3 `+N more` idiom; `GREP_PAT_MAX`=64 straddle-safe across `D3_BULK_MAX` windows via the rolling tail; `<nutf8>` per undecodable unit via shell-local `con_write_utf8` (the shell's `cat` writes raw undecoded bytes — the Utf8Sink class ported local, G12's `user/ask` copy untouched); byte-exact copies bound each write by `want=min(D3_BULK_MAX, flen−copied)` so the staged pull's ≤7-B pad never lands, and any mid-copy refusal deletes the partial dst before the verdict. Per-command door epochs on all three verbs (fresh `fs_open` + `vfs_bye` + `cnode_revoke` on every arm; cross-provider copies hold both epochs). TCG `tools/run-u13-tcg.sh` — 32 cmd-gated legs, chains **ARBVGCPXT** all present_in_order + all 9 order-pairs honored: `write tmp:a.txt hello`→`cp`→`cat` = `hello` verbatim, `mv`→`cat` = `hello` + `cat: err not-found` on the moved src, `grep ell` prints `hello`, `grep zzz` = `no-match`, the full refusal lattice verbatim, `cp hello.txt tmp:` (49-B cross-provider vfs-ro → tmpfs) read back as `VERIDIAN-D1-FILE-CONTENT-0`, `mv hello.txt tmp:` = `copied-but-not-moved read-only`, `grep E` on the 768-B binary rows carrying `<nutf8>`+` +trunc`, tmpfs-full `code=9` on write/cp/mv at the 9th file | host suite **2966/0/19** (+11 `r_u13` pins: verb arms+help surface, refusal lattice verbatim, bounds' honest arithmetic incl. `TMPFS_FILE_CAP`=8192, no-clobber+short-copy delete, mv end-state honesty, per-command door epochs, zero wire changes, is_err idiom, utf8 sink+straddle tail+`+N more` structure, ledger-row-at-END+sidecar fields, runner shape); both scoped cargo gates clean (`--target x86_64-unknown-none` + r02b/pci/iommu feature set) | TCG-only evidence, never hardware; the model.gguf `+N more` leg is TCG-unreachable on this box — the 1.18-MB drain (~289 bulk windows ≈148k NEXT-pulls) lapses mid-scan under QEMU-TCG pacing (u64::MAX sentinel, the U4-documented orphan class; 2/2 runs) and propagates the typed verdict honestly: ` refused` + `grep: err` code=4294967295, never wedged — `+N more` is pin-verified structurally (`matched>shown` → `+`+`more`); fail-scan hits `reason=malformed`/`reason=fault` are the assistant's own preexisting T13 legs (named in the U.11 row); sidecar `kernel/logs/solo-integration/u13-utils.cmd.txt`, verbatim log `kernel/logs/solo-integration/u13-utils.log` |

ARCHITECT-facing status note — Phase 39.8 (PLAN-PHASE39's closing sweep): **U4 disposition (4) + Track-U close carry (1) DISCHARGED** — the `IPC_TIMEOUT_ARMED` COM1 print throttle landed at `1b09b7e1`: the armed line emits once per door at the IPC door's own boundary carrying `door=<name> ep=<cptr> domain=<vspace-root>` verbatim (named-honest — the domain's name is init-side, R-U-6); TCG-proven on the scripted r28-svc leg (`kernel/logs/r39-8/`); REFUSED stays per-event; the shell-side RX_POLL self-throttle record stands. Carries (2)–(4) of the close block unchanged — the n-U-2 hygiene carry, the G-track contract v2 note, the CDT ceiling keep their verbatim owners; carry (5) — the vfs-v2 bulk-read op — landed at U.12 (`37660186`/`9927ce27`, the U.12 ledger row above).

| audit-init-1 | `audit/init-1` | `9fd94ac0` | `docs/audits/AUDIT-REPORT-INIT-TRACK-1.md` — the third external adversarial audit cycle (conventions replicated verbatim from the 39.2 + ASSIST reports), read-only on source, anchors re-derived at `9fd94ac0`: init/loader spawn-lifecycle surface — spawn authority + ELF staging, the 4-band pool (`3760..3888`, `STRIDE=32`, `stage=29`), KILL lattice + reaper + liveness probes, TCB `initial_rdi` handoff, door/anchor lifecycle, caller-class gate; U-corr2's death-blind fixes verified holding (dead≠parked via monotonic-tid probe resolution, sessions-full sweeps, tid-class gate `forbidden`×3 evidenced). Verdict `findings-filed` — **0c/1M/2m/3n**: **A-I1-1 major** — `delete_thread` unbinds only the FIRST registry-found bound TCB object (`tcb_object_bound_to_thread` first-hit); the corrective's own probes (pm `SPAWN_DOOR_PROBE_TCB_SLOT`=944, vfs/tmpfs `DOMAIN_SERVICE_PROBE_TCB_SLOT`=103) legitimately create second bindings to a live spawned thread, so post-exit the band TCB keeps a stale `bound_thread_idx`; `alloc_slot`'s lowest-first recycle lands an innocent thread on it → the dead band reads live forever (permanent pool wedge + lying `live` row) and `op_kill`'s `tcb_delete` terminates the recycled thread — a cross-domain kill ACK'd as the stale pid (REVOKE-always mints let init's cap cross roots; the U10 single-binding fix verified, this is its multi-binding sibling). **A-I1-2 minor** — `spawn_driver_domain`'s PT_LOAD stager never bounds `p_offset`/`p_filesz`/`p_memsz` vs the member length (the :1115 agent loop's `<= elf_data.len()` clamp never applied) → OOB read staged into the child or init fault → roottask death; static-only (image-author content). **A-I1-3 minor** — 4 stack pages + the DDENV page tail stage uninitialized → ~20 KB residual physical bytes into every spawned VSpace (retype is watermark-only, never zeroes). **A-I1-4/5/6 notes** — liveness probes write the probing TCB's stored priority onto live threads (no-op only at the 128 default); registry LOOKUP mints ALL-rights EP copies to every resolver → READ lets a spawned program steal calls + spoof replies on pm/vfs/etc (bounded, racy, no authority objects move); parked-live pm epoch starves all other pm clients for the holder's lifetime (contract-recorded residual re-verified). Verified CONFORMANT: spawn init-only by construction (`grant_untyped:false` + the door EP never minted), tid-class gate unforgeable (kernel-authored `sender_tid` at commit + monotonic tids + the FIFO door closing the `record_tid` race), stage_span double-bounded preflight+consumption, KILL confined to pool bands (`band_index_of` cnode-slot geometry), RDI=arg0=`DDENV_MAP_VADDR` fresh per spawn | host suite **3014/0/19** (+14 `r_i_audit1` pins: report shape + sections + verdict; finding field blocks ×6; A-I1-1 mechanism chain + host-side stale-binding reproducer; A-I1-2 file-bounds + sibling-clamp + absent-bound asserts; A-I1-3 uninit stack/DDENV legs; A-I1-4 probe priority-write; A-I1-5 ALL-rights mint + EP READ/WRITE gates; A-I1-6 epoch lease; U-corr2 correctives hold; spawn-authority + pool geometry + handoff conformant anchors; coverage-matrix stage rows; ledger-row-END + sidecar fields); `tools/check-abi-freeze.sh` PASS | TCG-only evidence, never hardware; A-I1-1 proved by mechanism chain + host reproducer — no TCG leg exists for the probe-bound→exit→recycle→kill sequence (named gap); `pool-exhausted` refusal code-verified unobserved; parallel lanes a-g1-corr/42-rev read-only to this lane; sidecar `kernel/logs/solo-integration/audit-init-1.cmd.txt` |
| a-i1-corr | `corr/a-i1` | _see commits_ | **the audit-init-1 corrective** — the architect's dispositions on `docs/audits/AUDIT-REPORT-INIT-TRACK-1.md` landed: **A-I1-1** — `delete_thread`'s first-hit find became `tcb_objects_bound_to_thread` (full scan into `[u64; MAX_REGISTRY_TCBS]` under CAP_SPACE, no scheduler locks) + `unbind_all_tcb_objects_bound_to` (identity-scoped clear post-erase); `SYS_TCB_BIND_THREAD` refuses a `dying`/gone target inside the CAP_SPACE hold (THREADS nests under it — the banned order is the inverse; check+write atomic against mark→capture→clear); `op_kill` binds the probe to the band's recorded spawn tid (`SpawnPool::band_tid`) and a dead recorded tid under a live-resolving band cap answers `kill: stale-binding` typed (`SPAWN_ERR_STALE_BINDING`=16) — refuse, never delete the wrong thread, never reap. **A-I1-2** — the PT_LOAD validator in BOTH `elf_load_pages` and the staging loop: `p_filesz ≤ p_memsz`, `p_offset + p_filesz ≤ member_len`, `p_vaddr + p_memsz(+0xFFF)` no wrap, checked arithmetic → `malformed`-typed refusal + the byte-copy member belt. **A-I1-3** — the 4 stack pages + the DDENV page zero via `write_bytes(SCRATCH, 0, 4096)` before staging (~20KB residual dead). **A-I1-4** — contract line pinned: `128` is THE sanctioned probe-priority. **A-I1-5** — registry LOOKUP mint ALL → WRITE (resolver need = SEND; wider rights become a registration field). **A-I1-6** — live-epoch parking recorded as sanctioned residual (bounded + gated, context-register carry). Sibling first-match sweep: only read-only `bound_thread_idx` scans remain (reclaim_pins census, caller_has_tcb_write_cap_for_vspace) — named audited-and-safe. Amendment-class surface flagged: the ONE wire change is the additive ERR code 16 + `SPAWN_ERR_CODES_V2` →[u64; 6] + ABI-FREEZE §13 row + regenerated manifest — `check-abi-freeze.sh` PASS | host suite **3023+/0/19** gate — +10 `r_i1_corr` pins (unbind-all anchors + ordering, dying refusal, stale-binding verbatim, phdr validator counts, zero-fill arms, priority-128 line, WRITE mint, A-I1-6 record, amendment+ABI record, re-aimed audit pins, ledger+sidecar) + `r_i_audit1` re-aimed post-fix (plural fns, reproducer asserts the fix, A-I1-2/3/5 flips, END row) + `u_corr2`/`track_u8` alphabet 5→6; cargo checks clean (kernel ±iommu-program, shared, init, libveridian, registry, vmm_smoke); `pi-inheritance` feature fails at BASE identically (missing `pi_selftest` module — pre-existing, not this lane) | commits `corr a-i1:` ×≤2; TCG-only evidence, never hardware — host suite only per lane charter; parallel lanes G-rev-4 + 42-rev read-only; sidecar `kernel/logs/solo-integration/a-i1-corr.cmd.txt` |
| i-rev-1 | `i/rev-1` | `i-rev-1: ×1` | **REVISE** (`0c/1M/2m/4n`) — the internal adversarial + fidelity review of a-i1-corr (`docs/audits/REVIEW-INTERNAL-I1-2026-09-23.md`, merge `6b045a41`): the serialized mark→capture→gates→erase→sweep ordering is SOUND for a single deleter and A-I1-2/3/4/5/6 dispositions verify clean, but **M-I1-1** — `dying` is non-monotonic: `delete_thread`'s three fail-closed gates write `entry.tcb.dying = false` unconditionally (:3486/:3496/:3506) against a mark `SYS_PROCESS_EXIT` also authors (:1271); kill×exit strands a never-reaped corpse (reaper `ready`=`dying&&Inactive` never refires → band reads live, `ps` lies, pending-exit record + recorded VSpace stranded — `delete_thread` has no `release_pending_exit` arm; ×8 → the 8-slot table exhausts process exit system-wide) and a triple-actor choreography reopens a post-capture/pre-erase bind window (probe-class survivors only — band TCBs bind at create, never rebind); a second arm needs no clobber: kill inside the unreaped `Inactive`-window strands the record anyway. **m-I1-1** — BIND_THREAD's `thread_idx_by_tid` resolves outside the CAP_SPACE hold the atomicity claim rests on (check reads one occupant's flag, write binds a recycled idx). **m-I1-2** — `agent_staged_pages` keeps unchecked `p_vaddr+p_memsz+0xFFF` (fail-closed demand count). Notes: `file_off_base` unchecked-but-unreachable add; `stale-binding` verdict folds stale/dying/never-bound (typed+retry-legal); WRITE-only mint faithful — ambient-WRITE is the sanctioned residual; the re-aimed reproducer models one deleter only. Axis verdicts: 1 FINDINGS-FILED, 2 SOUND+n, 3 FINDINGS-FILED, 4-6 SOUND+n | host suite **3068/0/19** (+9 `r_i_rev1` pins: defect anchors ×3-undo + record-leak shape, bind-resolution ordering, stale-identity verbatim + monotonic tids + placeholder refusal, phdr totality + unchecked survivors, WRITE mint, amendment verbatim, report fields, ledger END row, sidecar fields, tally consistency); `tools/check-abi-freeze.sh` PASS | review lane — zero functional edits; TCG-single-CPU can't express the ≥2-CPU interleavings (mechanism-pinned at source, same class as the audit's own chain); discharge matrix per M-I1-1: restore-`was_dying` undo + pending-record release on the erase path + second-deleter reproducer arm; sidecar `kernel/logs/solo-integration/i-rev-1.cmd.txt` |
