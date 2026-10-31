# Changelog

VeridianOS release notes. The versioning convention is the tag name; the
honesty convention is the project's own — every claim carries a source
anchor, and **"supported" means supported-under-emulation (QEMU TCG)
only**: demonstrated end-to-end under `-accel tcg -cpu max -smp 1` plus
host-side pins, never a hardware, performance, or SMP claim
(`docs/ring0/R0_14_BOUNDARY_1.0.md` §1–§2, ruling P42-R6).

## [r0_14-kernel-1.0] - 2026-09-23

The first tagged kernel release. 1.0 is the gated contract — the
three-list boundary (supported / gated-experimental / refused-absent)
published in `docs/ring0/R0_14_BOUNDARY_1.0.md` — not a claim of
production readiness or hardware validation.

### Highlights

- **x86_64 capability-based microkernel** (`no_std` Rust): capabilities
  and CSpace/CDT derivation trees, synchronous rendezvous IPC with cap
  transfer, capability-typed memory management (W^X enforced), and a
  priority scheduler — a ring-0 TCB of 248 `.rs` files / 140,766 LoC /
  556 lexical unsafe sites / 132 `asm!` sites, ring-0 device knowledge
  whitelisted to PCI ECAM, IOMMU, APIC/IOAPIC, timers, and serial debug
  plus five named deltas (`docs/ring0/R0_14_TCB_STATEMENT.md` §2–§4).
- **Native service-domain userland**: `init` (pm-owner) plus services
  `registry`, `virtio_blk_driver`, `vfs_server`, `tmpfs`, `console`,
  `shell`, `assistant` (optional member) plus ten spawnable programs —
  the manifest's 18-member set at tag
  (`manifest/userland.toml`; boundary cell S-2).
- **Assistant service**: the claims-free `assistant` domain loads a real
  GGUF (stories260k-class, ~300 K-param llama-arch model) and answers
  prompts end-to-end under TCG on the ASSIST v1/v2 wire; the
  client-executed tool machinery is proven on the scripted emitter —
  with the honest bound that the staged model emits prose, never a
  well-formed tool tag (boundary cell S-5).
- **Reproducible release set**: `tools/release.sh` builds the
  TCG-bootable ESP (bootloader + kernel.bin + init.elf + a deterministic
  ustar initramfs of every manifest member), the D1 VRD1FS disk,
  `vmm_smoke.elf`, and the linux-guest recipe pair, then emits
  `MANIFEST.sha256` over every shipped artefact under an input-pins
  header (toolchain, Cargo.lock, OVMF sha256, QEMU version, source
  commit). `tools/release.sh --verify` rebuilds from the pinned inputs
  and diffs — byte-identical artefacts are the reproducibility proof.
  Cryptographic signing is a named bound (no key infrastructure exists);
  the manifest is the artefact a future key signs
  (`docs/ring0/RELEASE-1.0.md` §1–§5).
- **Frozen 74-row syscall ABI**: implemented rows 0–66, 70, 71, 73–77
  frozen verbatim; reserved-typed rows 67–69 (`SYS_ERR_DMA_UNSUPPORTED`);
  reserved-unknown rows 72, 78, 79; A-30-1 (`SYS_VCPU_SREGS` @72) and
  A-37-1 (`SYS_DMA_DOMAIN_SET_NOTIFY` @67) named-not-consumed. Guarded
  in CI by `tools/check-abi-freeze.sh` diffing the machine-derived
  surface against `conformance/abi-freeze-1.0.manifest.txt`
  (`docs/ring0/ABI-FREEZE-1.0.md` §2, §8).
- **Boot in one command** (TCG):
  `tools/run-userland-tcg.sh --log kernel/logs/track-u10-boot.log --esp /tmp/veridian-esp`
  — OVMF → kernel → init → the manifest's domains → a live `veridian>`
  prompt, marker-chain verified (`docs/QUICKSTART.md`).

### What works — supported under emulation only

The supported list, verbatim from `docs/ring0/R0_14_BOUNDARY_1.0.md` §3
(the six cells carry the resolvable `path :: needle` evidence cites):

- **S-1 — the TCG-proven boot chain**: one scripted serial session boots
  the whole declared userland end-to-end on `q35` + `intel-iommu`
  (`intremap=on`) + `virtio-blk-pci` + COM1 on a `-chardev pipe` pair,
  `-accel tcg -cpu max -smp 1`, 256–512 MiB; designed exit is the outer
  `timeout`.
- **S-2 — the Track-U service domains + shell + programs**: the
  manifest's member set spawns at boot and serves on the D3 wire; shell
  commands help/ls/cat/stat/tail/write/append/rm/ask/run/kill/status/
  ps/domains/mounts/hello/quit; typed refusals (`read-only`,
  `no-such-program`, `not-found`) are contract answers, never crashes.
- **S-3 — the capability / IPC / MM / scheduler machinery** at host-model
  + TCG evidence classes: capability rights/revoke/identity, endpoint
  rendezvous + CALL/REPLY_RECV + cap transfer, scheduler placement,
  vspace/W^X + shootdown-ACK — with the audit's lacunae carried verbatim
  (live SMP races never executed, scheduler never adversarially audited,
  negative-ELF tests absent, shootdown bounded to 4 CPUs).
- **S-4 — the emulated-VT-d attach/detach lifecycle** on QEMU's
  `intel-iommu` device: the door chain, typed refusals on out-of-order
  legs, the `intremap=0` IRTE gate, and the
  fault→quarantine→containment chain.
- **S-5 — the ASSIST service at its evidenced model class**: real
  stories260k-class tokens end-to-end under TCG; tool machinery proven
  on the scripted emitter; the prose-only bound recorded, never faked.
- **S-6 — the 74-row frozen ABI** (above).

### What is gated / experimental

The fifteen gated cells of `docs/ring0/R0_14_BOUNDARY_1.0.md` §4 —
every K/HW leg is run-ready and user-provisioned (DQ-RM-6); gated is a
logistics state, never a defect, and a gated cell is never silently
upgraded:

- **G-1** all SVM guest execution (36 active + 6 closed-as-moot AMD legs;
  the typed refusal is the TCG verdict — no guest executes under TCG) — K.
- **G-2** all VMX guest execution (KI-1..KI-7 authored; the 15
  `H-verified contract parity` cells are decode parity, never
  execution) — K-Intel.
- **G-3** the I.3B multi-AP production matrix — the HOLD stands verbatim;
  carries XCPU-7, L-IRQ-1, the ≤4-CPU profile bound, `LAST_SWITCHED_OUT`
  cpu≥4 — K both vendors.
- **G-4** real VT-d transitions on silicon (A-18-a/c + F-8 ride it) — K/HW.
- **G-5** real AMD-Vi transitions (the F-15 set, s5.1-ir, 36-K2) — K/HW.
- **G-6** the LDD legs — native/LDD blk, LDD net, lifecycle under a live
  Vm, IR posture on silicon, the production LDD `vmm` domain, the
  `vbridge` guest daemon (VB1 wire frozen; source absent — recorded),
  the LDD-bridge oracle — K.
- **G-7** `-smp` beyond 1 on TCG + multi-vCPU guests — a structural named
  bound (`MissingInvariantTsc` → BSP-only fallback) + K.
- **G-8** the SmolLM2-135M staging bound — a host-TCG-throughput bound
  (~110 min pull leg, `ctx=36`, `MAX_LIVE=4` contract-frozen),
  experimental; EVIDENCE_PASS-RESET posture recorded.
- **G-9** TCG-timing-sensitive legs — the flaky-pin harness class
  (A-42-1-1's drain-post-marking race; recorded, never a regression).
- **G-10** the hardware campaigns per DQ-RM-6 — the RX-7600 set
  (38-HW-1..4), 37-HW-3, HWI-1/HWI-2; owner-provisioned.
- **G-11** deferred kernel mechanism legs — G-19-1 (dedicated reclaim
  thread), G-19-2b (guest EPT/NPT shootdown evidence), PI
  default-profile enablement — open.
- **G-12** the frozen-as-reserved ABI surface — reserved rows
  67–69/72/78/79 + cap type 12 `SharedFrame` (the first 1.x amendment
  candidate, DQ-42-4) — named bound.
- **G-13** open carries, owner-named — m-38-2 (the DDENV
  corroborate-vs-mint divergence), the TCG unmap→reclaim consumer, the
  prior-sweep carry sets, the Track-U residual set, the Track-G REVISE
  owners — open.
- **G-14** the 39.2 external-audit cycle — delivered `findings-filed`
  (0c/2M); both MAJOR findings landed `b6dfa430`.
- **G-15** in-flight at branch state — recorded verbatim, never
  pre-staged (the live corrective + release-machinery lanes at record
  time).

### What is refused — deliberately never built

Standing refusals from `docs/ring0/R0_14_BOUNDARY_1.0.md` §5 (normative
cites there; a refused item is a standing ruling, not a gap):

- **R-1** new native device drivers — net, storage beyond the reference
  fixture, USB, GPU, display, input, audio arrive via a Ring-3 Linux
  Driver Domain or not at all (sole exception: the CRIT-DECAY (d)
  conformance oracle + an architect ruling).
- **R-2** Linux-kernel-side code — no out-of-tree modules, no patches,
  no project-authored Linux kernel code, ever.
- **R-3** virtio-console as VeridianOS's console — the console domain
  claims COM1 natively.
- **R-4** write-path VRD1FS-on-blk — VRD1FS stays read-only; native
  writes go to `tmpfs`.
- **R-5** generic USB / native GPU datapath / native net datapath.
- **R-6** SMP topology claims beyond the bounded R0.2B profile
  (UEFI/ACPI, valid MADT, BSP xAPIC, ≤4 enabled type-0 LAPIC records,
  `apic_id ≤ 255`; type-9/x2APIC, IDs above 255, BSP x2APIC, hotplug,
  NUMA, changed routing unsupported).

### Known limitations

- **The evidence class is TCG-only.** No KVM leg has run (no KVM on the
  evidence boxes); no hardware leg has run (the silicon campaigns are
  user-provisioned). A claim reading "supported" is
  emulation-demonstrated in the recorded boot/session shape with the
  named bounds carried verbatim (`R0_14_BOUNDARY_1.0.md` §1).
- **The consolidated carry table** — `docs/ring0/R0_14_GATE_AUDIT.md` §5
  reconciles every named carry across the phase plans: 31 rows — 14
  open (each owner-named), 3 in flight, 3 named bounds, 11
  record-only/discharged. Every live carry lands verbatim inside the
  gated list (§4.3 of the boundary doc asserts the subset).
- **Honest bounds carried verbatim** — S-3's lacunae list, S-5's
  model-class bound, the scripted-serial evidence shape (command bytes
  injected by the runner, not a human typing), the TCG `-smp 1` pin.
- **"Experimental → 1.0" framing** — 1.0 ratifies the gated contract:
  what is evidenced is supported, what is run-ready-but-unprovisioned is
  gated, what was deliberately never built is refused. It is not a
  production-readiness claim; the README's alpha/research notice stands.

### Upgrading — the amendment policy

- The served syscall set is pinned verbatim. A new row, a changed arg or
  out shape, a new error code, or a new cap type is an **ABI amendment**
  — an `ARCH-DECISION`-style ratified record under
  `docs/ring0/decisions/` (the A-NN-N series), never a silent
  allocation (`docs/ring0/ABI-FREEZE-1.0.md` §8).
- **Compat policy: additive-only until ABI 2.0.** An unused or replaced
  row is deprecated — kept functional at its pinned shape for the
  deprecation window — never silently recycled. Every post-freeze
  change carries its companion amendment record naming the rows,
  fields, and shapes it touches.
- `tools/check-abi-freeze.sh` re-derives the frozen surface
  (`tools/freeze_manifest.py` → `conformance/abi-freeze-1.0.manifest.txt`)
  and fails on drift without a §13 record row or a new `decisions/`
  file; `.github/workflows/abi-freeze.yml` re-runs it in CI.
- Contract-internal wires (D3, ASSIST, SPAWN, CONSOLE, VB1, DDENV,
  INVENTORY, G3, component-ABI, slot-layout) grow inside their
  negotiated windows under their own convention; a new window or a
  reshape of a pinned set is a major amendment through the same gate.
