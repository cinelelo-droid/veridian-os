# PLAN-PHASE31 — Paravirtual transport: virtio-console + virtio-vsock and the `vbridge` daemon

**Base:** Phase-30 closure commit (refreshed at entry — P31-R1).
**Track:** B/E. Fourth phase of `PLAN-ROADMAP-PHASES-28-42.md`.

**Why now:** Phase 30 gives a Linux guest that reaches `/init` and can
only talk through a polled UART. The Linux Driver Domain (ARCH-DECISION-3
§5) needs a bidirectional, framed, multiplexed channel between the guest
and the `vmm` to export device functions (Phases 33/34) — and R-LDD-4
("no Linux drivers written") forces that channel to be a **stock virtio
device** the upstream kernel already drives. Phase 31 builds the virtio
transport once, in the `vmm`, proves it with two stock devices
(`virtio-console`, `virtio-vsock`) and lands the single project-authored
program that runs inside Linux: the `vbridge` userland daemon.

**Evidence posture:** unchanged (28.4): every step that enters the guest
is **K**; the virtqueue/transport models are **H** (host unit tests with
hostile descriptors) — this phase is where the H share is largest, and
the plan is written so that 31.1/31.5 are complete on H before the first
K run.

**Produces:** `vmm/src/virtio/` (transport + split-virtqueue engine +
two device models), guest console over `hvc0`, an AF_VSOCK stream
between `vbridge` (guest, CID 3) and the `vmm` (host, CID 2), the
`vbridge` hello/version handshake on K, the payload build recipe
committed under `tools/linux-guest/`, and the hostile-input suite green.

Rulings are marked **PROPOSED** — planning lane; the architect ratifies.

## Normative inputs (binding)

- `docs/ring0/R0_8_DRIVER_DOMAINS.md` §7.1 (`Npf` carries the GPA and
  access kind only — no length, no data), §7.2 (virtio-core obligations:
  EN-03 no raw pointers, typed errors on guest input, no silent success,
  PQ-00 packed queues gated off — bind the **model crates**), §7.3
  (guest memory reached through delegated Frame caps; `SharedFrame`
  deferral stands).
- `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` §4 (stock Linux:
  configuration and userland only, no patches/modules), §5 (`vbridge`
  is the one project-authored guest program), §6 (guest output is
  hostile input to everything outside the guest).
- `PLAN-PHASE30.md` P30-R3 (no guest MMIO the VMM must *decode*) — Phase
  31 relaxes it in exactly one way (P31-R2) and nowhere else.
- Virtio 1.2 spec §4.1 (virtio over PCI), §2.7 (split virtqueues), §5.3
  (console), §5.10 (socket device). Linux `drivers/virtio/virtio_pci_*`
  and `net/vmw_vsock/virtio_transport.c` as the consumer of record.
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — no new rows are expected by
  this plan (see A-31-0 below).

## Rulings

| ID | Ruling (PROPOSED) |
|---|---|
| P31-R1 | Enter only on a Phase-30 closure base (`/init` marker on K, P30-R2 grep gate green). |
| P31-R2 | **All virtio configuration structures live in an I/O-port BAR; the *only* guest MMIO the `vmm` accepts is the notification doorbell.** virtio-pci modern (`VIRTIO_F_VERSION_1`) allows `virtio_pci_cap.bar` to name an I/O BAR (spec §4.1.4; Linux maps it via `pci_iomap_range` → `ioport_map`). Common-cfg, ISR, device-cfg reads/writes therefore arrive as fully-decoded `Io` exits (P30-R3 preserved). The notify structure is placed in a separate **memory** BAR whose pages are *not* `GMEM_MAP`ped: a guest write is an `Npf` exit whose GPA identifies the queue (`notify_off_multiplier = 4096`, one page per queue) and whose data is irrelevant (§4.1.5.2: the written value is the queue index the offset already encodes). Any other `Npf` stays fatal. If DQ-31-1 falsifies the I/O-BAR assumption for the Linux modern driver, the fallback is the **transitional legacy I/O interface** (§4.1.4.8, `virtio_pci_legacy`) — never an instruction decoder. |
| P31-R3 | **Interrupts are MSI-X only.** The device exposes an MSI-X capability with one table entry per queue + one for config; the guest programs vectors; the `vmm` injects via `SYS_VM_INJECT_INTERRUPT(vector)`. No INTx, no IOAPIC (matches P30-R3). MSI-X mandates a *memory* BAR for the table/PBA, so it cannot join the I/O-decoded space of P31-R2, and an unmapped table would only yield data-less `Npf` exits. Resolution: the `vmm` exposes the MSI-X table in a *mapped* RAM-backed BAR page (guest writes land in memory, no exit) and re-reads the table on every doorbell/notify and on `PCI_COMMAND`/MSI-X-enable config writes (which are `Io` via CF8/CFC). Masking is honoured lazily at injection time. DQ-31-2 records the residual (vector change without a subsequent doorbell is observed late). |
| P31-R4 | **Split virtqueues only** (PQ-00): `VIRTIO_F_RING_PACKED` not offered; `VIRTIO_F_INDIRECT_DESC` and `VIRTIO_F_EVENT_IDX` offered (Linux uses both). Descriptor chains are validated before any byte is copied: bounds against guest RAM, chain length ≤ queue size, no cycles, `NEXT` flag/`next` index consistency; every violation is a typed `VirtqError` that marks the device `NEEDS_RESET` (status bit 6) — never a panic, never a silent drop. |
| P31-R5 | **Guest memory access is through the VMM's own mapping of the frames it `GMEM_MAP`ped** (they are its Frames — §7.3). A `GuestMem` type with `read_obj/write_obj/copy_in/copy_out` bounded by the RAM range is the only path; no raw pointer arithmetic outside it (EN-03). Device models never hold a `&mut` into guest memory across an exit. |
| P31-R6 | **`vbridge` is the only guest-side project code.** Static musl binary, no kernel modules, no patches; it opens `AF_VSOCK` port 1024 to CID 2 and speaks the framed **VB1** protocol (P31-R7). The guest image is stock Alpine `linux-virt` + a hand-made initramfs whose build recipe (`tools/linux-guest/`: kernel config fragment check, package list, `mkinitramfs.sh`) is committed and reproducible; the resulting `bzImage`/`initramfs.cpio` are committed as binaries with their SHA-256 in the recipe. |
| P31-R7 | **VB1 framing.** Little-endian header `{magic:u32 "VB1\0", len:u32, class:u16, op:u16, tag:u32}` + payload ≤ 64 KiB; class 0 = control (`HELLO{version, features}`, `HELLO_ACK`, `PING/PONG`, `ERR{code}`); classes for blk/net are *reserved* here and defined in Phases 33/34. Both ends treat the peer as hostile: unknown class/op → `ERR`, oversized `len` → connection reset. |
| P31-R8 | Evidence classes stated per step; 31.5 is H-only by construction and is a **gate** for 31.2/31.3 K runs; a K result is never written as T or HW. |

## Amendments named by this plan

| ID | Consumed by | Content |
|---|---|---|
| **A-31-0 — none expected** | — | Everything in this phase is Ring-3 policy over existing rows (`GMEM_MAP/UNMAP`, `VM_INJECT_INTERRUPT`, `VCPU_RUN` exits, IPC). If 31.1 finds it needs a kernel change, the phase **stops** and the need is recorded as A-31-x for ratification — P30-R2 applies unchanged. |

## Steps

| Step | Description | Doability | Depends on |
|---|---|---|---|
| 31.1 | **virtio-pci transport + virtqueue engine** in `vmm/src/virtio/{pci,queue,guestmem}.rs`: PCI config space for one function per device (vendor `0x1AF4`, modern device IDs `0x1043` console / `0x1053` vsock, revision 1, capability list: common/notify/ISR/device cfg in BAR0 (I/O), MSI-X in BAR1 (RAM-backed)), feature negotiation state machine (status bits ordering per §3.1.1, reject `FEATURES_OK` on unknown feature bits), split-queue engine (`avail`/`used`/`desc` accessors over `GuestMem`, event-idx suppression), typed errors. Host tests: descriptor chain walking with hostile inputs (see 31.5), negotiation ordering, notify-page → queue mapping. | **H** | Phase-30 base |
| 31.2 | **virtio-console** (§5.3): one port, no multiport feature; RX from the `vmm` control thread, TX mirrored to the host serial log with `[VMM][hvc0]` prefix. Guest cmdline gains `console=hvc0` (UART kept as `earlyprintk` only). K exit: `/init` marker arrives via `hvc0`, not the UART. | K (models H) | 31.1, 31.5 |
| 31.3 | **virtio-vsock** (§5.10): guest CID 3, host CID 2, RX/TX/event queues, stream sockets only (`VIRTIO_VSOCK_TYPE_STREAM`), flow control via `buf_alloc/fwd_cnt` honoured, `SEQPACKET`/dgram features not offered. `vmm` side exposes a `VsockConn` type to the rest of the VMM (connect-from-guest only in this phase). Host tests: connection state machine with out-of-order/duplicate `RST`/`SHUTDOWN` packets. | H + K | 31.1, 31.5 |
| 31.4 | **`vbridge` + payload recipe.** `tools/linux-guest/vbridge/` (Rust, `x86_64-unknown-linux-musl`, no deps beyond `libc`), `tools/linux-guest/mkinitramfs.sh`, `tools/linux-guest/README.md` (Alpine `linux-virt` version pin, required `CONFIG_*` asserted from `/proc/config.gz` at first boot: `VIRTIO_PCI`, `VIRTIO_CONSOLE`, `VSOCKETS`, `VIRTIO_VSOCKETS`, `PCI_MSI`, `X86_X2APIC`). `/init` starts `vbridge`, which connects to CID 2:1024 and sends `HELLO{version=1}`; the `vmm` replies `HELLO_ACK` and logs `[VMM][vbridge] hello v1 features=…`. K exit: that line + a `PING/PONG` round trip with measured latency. | K (H for the VB1 codec tests) | 31.3 |
| 31.5 | **Hostile-input suite** (`vmm/tests/virtio_hostile.rs`, H): descriptor `addr/len` outside RAM, `len` overflow wrapping past RAM end, `next` beyond queue size, cyclic chains, chain longer than queue, `avail.idx` jumping by more than queue size, `used` ring write when guest moved `used` to an unmapped GPA, indirect table with a nested indirect, notify on a never-configured queue, feature bits set after `FEATURES_OK`, MSI-X vector `0xFFFF`/masked at injection time, vsock `buf_alloc=0`, vsock packet `len` > queue buffer. Every case: a named `VirtqError`/`VsockError`, device → `NEEDS_RESET`, VMM alive. Suite is a **gate** for 31.2/31.3 (P31-R8). | **H** | 31.1 |
| 31.6 | **Evidence + docs.** K logs under `kernel/logs/r31-*` (hvc0 console log, vsock handshake, exit histogram showing `Npf` only on notify pages); `HYPERVISOR_STATE.md` gains a "paravirtual transport" section; `ARCH-DECISION-3` §5 `vbridge` paragraph updated from "proposed" to "landed v1"; R0_8 §7.2 consumer contract cross-referenced to the model crates. | doc | 31.2–31.5 |
| 31-rev | Review: feature-bit table vs spec §6; every `Npf` in the K histogram is on a notify page (P31-R2 gate); `git diff --stat kernel/` doc-only (P30-R2); VB1 header fuzz (host) 10⁶ iterations without panic. | — | 31.6 |

## Carries — open deferrals + findings dispositioned

| Item | Source | Disposition here |
|---|---|---|
| Guest console as registry `console` stream | P30 DQ-30-2 | **not** done here either: `hvc0` is mirrored to the host log; a registry stream is an LDD service question → Phase 35 (lifecycle) decides whether a console service exists at all |
| `SharedFrame` deferral | R0.1B.4 / R0_8 §7.3 | stands; the `vmm` is the only domain touching guest RAM in this phase (device models are in-process — the §7.2 "separate model domains" split is Phase 39 hardening) |
| Forced-exit doorbell (`SYS_VCPU_KICK`) | R0_8 §7.1 item 4 | still deferred → Phase 36; RX injection latency is bounded by the host tick (P30-R6) and recorded as an honesty row in 31.6 |
| PQ-00 packed queues | R0_8 §7.2 | gated off (P31-R4); no plan to enable |
| Roadmap R-31-1 "BARs are VMM-backed GMEM frames" | PLAN-ROADMAP | refined by P31-R2/R3: cfg structures I/O-decoded, notify unmapped, MSI-X table RAM-backed |

## Design questions (provisional)

- **DQ-31-1 I/O-BAR for modern virtio-pci under Linux.** Hypothesis (to
  verify at entry against `drivers/virtio/virtio_pci_modern_dev.c`
  `vp_modern_map_capability`): `pci_iomap_range` handles `IORESOURCE_IO`
  BARs, so an all-I/O layout is driven by the stock modern driver. If
  false → transitional legacy interface (P31-R2 fallback), which costs
  `VIRTIO_F_VERSION_1` (vsock is still supported by Linux legacy
  transport) — recorded as an honesty row.
- **DQ-31-2 MSI-X table observation lag.** With the table RAM-backed
  (P31-R3) a vector rewrite is observed only at the next doorbell/config
  write. Linux programs MSI-X vectors before enabling the queue, so the
  lag is theoretical for the boot path; Phase 36 (interrupt door) may
  revisit with a write-protected page + `Npf` on the table (data still
  absent → would need a decoder → rejected) or with a periodic re-read.
- **DQ-31-3 vsock host CID 2 ownership.** Only one `vmm` instance exists
  in this phase; multi-LDD (Phase 34+) needs per-VMM CID allocation —
  the `vmm` should already read its CID from its spawn spec, defaulting
  to 2.
- **DQ-31-4 Payload provenance.** Alpine binaries are pinned by SHA-256;
  a fully reproducible Buildroot pipeline is deferred to Phase 40
  (freeze) unless the architect prefers it now.

## Out of scope

Any device function over VB1 (Phases 33/34); virtio-blk/net *devices*
emulated to the guest (the guest gets real hardware by passthrough in
Phase 32, not emulated storage/network); multiport console; SEQPACKET/
dgram vsock; packed queues; INTx; separate device-model domains (Phase
39); `SYS_VCPU_KICK`; TCG runtime.

## Ledger

| Step | Description | Status | Commit |
|---|---|---|---|
| — | (plan draft — no implementation rows) | — | — |

## Sign-off

| Role | Sign-off |
|---|---|
| PLANNING lane (this draft) | `phase31: PLAN-PHASE31 draft` |
| ARCHITECT (rulings, DQ-31-1 verification) | — |
| RE-REVIEWER | — |
