# ARCH-DECISION-5 — The Native Userland charter

Status: RATIFIED in part (architect — the TRACK-U-NATIVE-USERLAND §8
dispositions, ratified at merge `333d4c3`, are recorded here as binding
rulings R-U-1..R-U-7). The U-step spine (§4) is adopted as the Track-U
plan; each step's own plan is ratified as it lands. Refines
ARCH-DECISION-3 (records the OS-services carve-out R-LDD-6 anticipated,
extending the R-AI-1 precedent beyond the AI pillar); supersedes
nothing. Normative for Track U from U1 onward.

## 1. Context — the end-state vision

VeridianOS's end-state is an **independent OS**: a native boot plus a
native minimal userland — init, console/shell, registry, filesystem,
IPC/D3, demo programs — recognizable as an OS without Linux. The
userland is the identity, not an accessory. The Linux guest (the LDD of
ARCH-DECISION-3) is the adoption/driver bridge, never the identity:
R-LDD-6 governs *user software and drivers*, and OS services are the
pillar carve-out precedent of R-AI-1 — a native service domain is not an
application.

> The native userland is a named OS pillar — a set of claims-free
> service domains (`console`, `shell`, `spawn`/`pm`, `tmpfs`, `user/`
> programs) in the kernel's own service fabric — consuming the
> `DRIVER_DOMAINS` spawn, the `DOMAIN_SERVICE_*` band, the registry,
> and the reply-bound wire contracts verbatim. It claims nothing it has
> not evidenced.

The survey (`TRACK-U-NATIVE-USERLAND.md`, merged `0f48b92`/`333d4c3`)
inventoried what exists — an evidence userland: init as roottask/test
harness/spawn host, `registry.elf`, `vfs_server` on VRD1FS-through-blk,
claim-bearing evidence drivers, `assistant.elf` (Track G), `vmm_smoke`,
an in-init fb+PS/2 shell that speaks no IPC, `libveridian`/`shared` ABI
surface, conformance oracle harnesses — and the architect ruled on its
dispositions. This charter fixes the track's identity and binds its
rulings.

## 2. Rulings

### R-U-1 — Service-domain userland (RATIFIED)
**B** — service-domain userland; init slims to boot+spawn+bookkeeping
over time. The console, shell, and process manager extract to
`DRIVER_DOMAINS` claims-free service domains — the `vfs_server` 28.1
shape (`requests=&[]`, `service=Some{...}`, `DOMAIN_SERVICE_*` band
96..102, DDENV env channel, reply-bound wire). The registry already
proves the split works (`registry.elf` is a real ELF; `registry_srv`
was its in-init fixture). Rejected: (A) in-init userland — init is
already 6k lines of phase history holding the untyped pool; the
console arm is correct as boot-evidence scaffolding, wrong as the OS's
UI; (C) programs in the LDD — R-LDD-6 governs *apps*, and an
LDD-hosted userland is legitimate oracle only, never the identity.

### R-U-2 — Console input: native UART claim (RATIFIED)
**native UART claim** — console domain takes IOPORT_ENABLE COM1 +
IRQ-4 bind; kernel-debug sharing posture: UART is claim-owned once
bound (debug lines pre-claim stay boot-evidence only); virtio-console
claim **rejected** (R-LDD-1 letter stands — it's the guest-facing
model). The only interactive surface today is fb+PS/2 — unreachable
under the headless evidence profile (`-serial stdio -display none`);
`SYS_PRINT` is output-only and the ABI's only inbound channel is
IRQ-bind→notification. The console domain claims COM1 under the
singleton rule and binds IRQ 4; kernel-debug lines emitted before the
claim remain boot evidence and nothing more. Rejected: virtio-console
device claim — under R-LDD-1's letter a native claim is a new native
device driver, and Phase-31's `virtio/console.rs` is *guest-facing*
(hvc0 ↔ `ConsoleSink` host door), not a console input path for
VeridianOS itself; display-only acceptance — TCG evidence runs stay
headless.

### R-U-3 — Spawn authority: init-only (RATIFIED)
**init-only spawn service**; delegation revisit at U8. Spawn today
runs once at boot from the static `DRIVER_DOMAINS`/agent tables. The
`pm`/`spawn` door is owned by init — init holds the boot untyped pool
and the slot allocator, and the hand-allocated init-root slot map (the
comment budget that already produced one real collision, vfs's
600..641 span vs declared 600..639) becomes a real programmatic
allocator first. Delegated spawning — domains minting children — is
deferred; the authority/delegation model is revisited at U8 alongside
lifecycle.

### R-U-4 — fs write policy: tmpfs provider (RATIFIED)
**tmpfs provider** on the same D3 wire — DQ-RM-4's RO ruling stays for
VRD1FS-on-blk; native writes go to RAM. VRD1FS is a fixed-layout RO
fixture (≤6 entries, flat names, one masked-write scratch sector the
wire never exposes); a native userland still needs scratch space. A
RAM-backed `tmpfs` domain serves the same `D3_VFS` wire — zero
kernel/contract change, honest about RAM bounds. Rejected: VRD1FS
masked-write amendment (DQ-RM-4 stands — the Linux side is where files
are written); RO-forever for native (contradicts a usable native
userland).

### R-U-5 — Userland lives in-repo (RATIFIED)
**in-repo** `user/` + workspace members — evidence runs stage from one
tree. New userland programs are workspace members under `user/` on the
shared `userland_rt` template (U2 lifts the `_start`/RDI/arg0/panic
boilerplate and the `call_words`/`call_deadline`/NEXT-pull client
stubs out of `vfs_server`/`assistant`/`blk-tcg-client`). Rejected: a
sibling repo — evidence runs stage from one tree; a sibling repo
fractures the T-class proofs.

### R-U-6 — Introspection is init bookkeeping (RATIFIED)
**init bookkeeping** — no SYS_DEBUG_* door. `ps`/`cap` are hardcoded
today because nothing enumerates threads/domains; init spawned them
and can keep the process table itself — a truthful `ps`/`domains` is
init bookkeeping, zero kernel surface. Rejected: a `SYS_DEBUG_*`
enumeration door — it collides with the R0.12 freeze direction.

### R-U-7 — Registry lease sweep deferred (RATIFIED)
**deferred** — stale doors fail typed; lease sweep is a later hygiene
item. The registry's 32 flat slots carry no TTL/withdrawal — a dead
provider's entry persists until re-REGISTER. The limitation is
documented, not fixed: a stale door fails typed on CALL anyway, and
the sweep is out of Track-U scope.

## 3. The honesty boundary — adopted

The survey's §7 boundary is binding on every Track-U step and every
status line, on the same terms as R-AI-3/R-LDD-9:

- Userland components carry the same H/T/K discipline: H host-pinned,
  T TCG-evidenced, K nested-KVM parked (never absent), HW bare metal.
- **"Recognizable OS" is claimed only when U10's scripted TCG
  milestone lands** (T minimum) — one scripted boot: banner →
  `veridian>` on serial → `help`/`ps`/`ls`/`cat`/`run`/`ask` all live,
  marker-chained. No claim precedes evidence.
- TCG evidence is never hardware evidence; K legs stay K-parked until
  the nested-KVM box exists; no Track-U leg should ever need K to call
  the native userland real — that is the track's point.
- Service wires stay reply-bound, deadline-armed, idempotent, single-
  or declared-multi-session — a shell that multiplies requesters
  respects the existing typed-ERR boundaries, not dodges them.
- Nothing in this charter amends DQ-RM-4, R-LDD-1, or the R0.12
  freeze; where a Track-U step brushes them, it records the tension
  and the ruling, it does not implement around them.

## 4. The U-step spine — adopted

The U-step map U1..U10 is adopted as the Track-U spine (verbatim from
the survey; K legs parked, never absent):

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

Placement: U2 is pure host work schedulable now; U3/U4 unblock the
*usable* surface on TCG with no kernel dependency beyond these
rulings; U5 is the track's center of gravity (the spawn contract);
U6's write half is answered by R-U-4 (tmpfs); U9 stays K-parked; U10
is the exit criterion the "recognizable OS" phrase actually means.

## Architect dispositions (ratified — binding, recorded at merge `333d4c3`)

- **R-U-1 → B** — service-domain userland; init slims to
  boot+spawn+bookkeeping over time.
- **R-U-2 → native UART claim** — console domain takes IOPORT_ENABLE
  COM1 + IRQ-4 bind; UART claim-owned once bound (debug lines
  pre-claim stay boot-evidence only); virtio-console claim rejected
  (R-LDD-1 letter stands — guest-facing model).
- **R-U-3 → init-only spawn service**; delegation revisit at U8.
- **R-U-4 → tmpfs provider** on the same D3 wire — DQ-RM-4's RO ruling
  stays for VRD1FS-on-blk; native writes go to RAM.
- **R-U-5 → in-repo** `user/` + workspace members — evidence runs
  stage from one tree.
- **R-U-6 → init bookkeeping** — no SYS_DEBUG_* door.
- **R-U-7 → deferred** — stale doors fail typed; lease sweep is a
  later hygiene item.
- The U-step map U1..U10 is adopted as the Track-U spine.

U1 closed by this commit. Next Track-U work item: **U2 `userland_rt`
crate + program template** — pure host work, schedulable when a lane
slot frees; it must not starve kernel phases.

**ARCHITECT addendum (binding):** the console wire contract is
**D3-patterned** — the `console` domain serves a byte-stream contract
cloned from the D3 epoch/reply-bound discipline (new ops family
inside the existing D3 envelope, not a new wire machinery). The
surveyor's "architect rules at U1" pick is resolved here.
