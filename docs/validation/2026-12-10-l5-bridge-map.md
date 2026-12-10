# L5 — bridge path map in integration-next (Task 5.1)

Lane `orch3/lane5-bridge`, base `origin/integration-next` `5eb7e7b75`.
Evidence class for this map: **IMPLEMENTED** (documented from inspected
source). No build and no boot ran in this round (see "Disk" below), so
nothing here is BUILT, TESTED or BOOTED by this lane; host-test results
cited from the prior lane are marked as theirs.

## Verdict in three lines

1. There are **two different paths** people call "the bridge".
   Path A (VM-exit → host duty) is wired end to end inside the
   `vmm_smoke` Linux leg. Path B (the VB1 wire, guest `vbridge` ↔ `vmm`)
   is a frozen contract plus a host harness; it is **not** wired to the
   virtio-vsock device model and has **no guest daemon**.
2. The real consumer of the VB1 contract today is test code only:
   the `r31_5` / `r_l5_bridge` host pins and the `n1_vb_wire` fuzz
   harness, both driving the in-process pipe. Nothing in the runnable
   `vmm_smoke` linux leg consumes VB1.
3. The `alpha/l5-linux-bridge` work is already in `integration-next`:
   that branch tip `efd2a2274` is an ancestor of integration-next
   (0 commits ahead, 311 behind at round start). Its bridge commits are
   `70808b20d` (PROC v2 candidate), `a7a995c19` (exit-duty decoder,
   INV-SYM checker, ADR-0016), `c4db033a3` (decoder applied in the
   dispatch) and `0ee17552e` (deferral note).

## Path A — guest exit → host duty (wired)

```text
Linux guest exits vCPU
  -> kernel SVM/VMX decode        kernel/src/vm.rs:3180 svm_exitcode_to_vmexit
                                  kernel/src/vm.rs:3421 vmx_exit_reason_to_vmexit (dead_code, host-pinned)
  -> VmExit::encode (kind,a,b)    kernel/src/vm.rs:569
  -> SYS_VCPU_RUN exit class 1..16 shared/src/syscall_abi.rs:1153-1172
  -> run_exit_duty::decode        shared/src/run_exit_duty.rs:144 (refusal at :167)
  -> match duty in linux leg      vmm_smoke/src/linux_leg.rs:17750-17755
       EmulatePort arm            vmm_smoke/src/linux_leg.rs:17756
       Unhandled|refused catch-all vmm_smoke/src/linux_leg.rs:25642
  -> vmm_smoke ELF + payload      tools/run-qemu-linux-kvm.sh:314-321
                                  (carrier tar: vmm_smoke.elf + bzImage + initramfs.cpio)
Spawn side (how the vmm domain itself starts):
  init loader                    init/src/loader.rs:4105 spawn_driver_domain
```

Notes, each read in source this round:

- Malformed SVM IOIO records become `VmExit::Unknown{raw}` rather than
  a guessed scalar access (`kernel/src/vm.rs:3196`, `:3207`).
- The decoder is total over `u64`: sixteen classes map to `HostDuty`
  (`shared/src/run_exit_duty.rs:96`), everything else is
  `Refusal::OutOfSpace` (`:167`). In the leg, a refusal (`Err(_)`)
  becomes `None` and joins the old catch-all body
  (`vmm_smoke/src/linux_leg.rs:17750-17755`, catch-all at `:25642`),
  so classification cannot widen silently.
- Path A is host-verified only. The deferral record states no guest
  ever executed on a reachable host and gives the pass condition for a
  KVM host (`kernel/docs/DEFERRAL-LDD-NATIVE-ALPHA-DEPENDENCY.md:3-4`,
  `:85-110`). That record is the prior lane's evidence, not re-run here.

## Path B — VB1 wire, guest `vbridge` (C) ↔ `vmm` (A) (not wired)

Intended shape, from the ratified contract
(`kernel/docs/VBRIDGE-CONTRACT.md:57-61`): AF_VSOCK `SOCK_STREAM` over
virtio-vsock; guest CID 3 connects to host CID 2, port 1024.

```text
vbridge daemon (guest, role C)          MISSING — no crate in tree
  |  HELLO {vmin,vmax,features}         shared/src/vbridge_contract.rs:76
  v                                     constants: port/CIDs :20-24, magic :30
accepter Session (host, role A)         vmm_smoke/src/vb1/session.rs:96 accept
  |  on_frame validation §7 order       vmm_smoke/src/vb1/session.rs:176
  |  on_hello -> HELLO_ACK + epoch      vmm_smoke/src/vb1/session.rs:383
  |  EXPORT gate: BLK/NET only          vmm_smoke/src/vb1/session.rs:419
  |  ATTACH / FUNC_REQ senders          vmm_smoke/src/vb1/session.rs:566, :589
  v
codec / stream pump                     vmm_smoke/src/vb1/codec.rs:33 try_decode
                                          vmm_smoke/src/vb1/codec.rs:455 pump_frames
  v  - - - BREAK 1 - - -                pipe.rs:4-5: real AF_VSOCK binding "K-parked";
                                          harness rides in-process Q pair (pipe.rs:101 Wire::pump)
virtio-vsock device model               vmm_smoke/src/virtio/vsock.rs:70 VSOCK_GUEST_CID=3
  |  endpoint trait (dormant)           vmm_smoke/src/virtio/vsock.rs:645-652
  |  NullEndpoint refuses all           vmm_smoke/src/virtio/vsock.rs:658-663
  |  conn verbs recv/send exist         vmm_smoke/src/virtio/vsock.rs:573, :588
  v  - - - BREAK 2 - - -                vsock.rs:637-639: "vmm_smoke never constructs
                                          a real one this phase"; linux_leg.rs has no
                                          vsock reference at all (search this round)
Linux guest                             payload via tools/linux-guest/ (L4/L16);
                                          /init marker never observed (deferral :58-61)
```

Breaks, in the order a guest frame would meet them:

- **Break 1 (binding):** the accepter session is only ever fed from
  the in-process pipe (`vmm_smoke/src/vb1/pipe.rs:101`) or from tests.
  The module is dormant-compiled in `vmm_smoke`
  (`vmm_smoke/src/main.rs:42-47`: "the live wire arrives with the
  K-phase vsock binding"). No `VsockEndpoint` implementation binds a
  `VsockConn` to a vb1 `Session`; the only in-tree endpoint is
  `NullEndpoint`, which refuses every connect
  (`vmm_smoke/src/virtio/vsock.rs:658-663`).
- **Break 2 (guest daemon):** no `vbridge` crate exists for
  `x86_64-unknown-linux-musl`. The payload builder records the absence
  instead of staging a binary (`tools/linux-guest/build.sh:130`,
  `tools/linux-guest/post-build.sh:68`). The connector in
  `vmm_smoke/src/vb1/connector.rs:58` is a host test double ("the
  guest-side `vbridge` double"), HELLO handling at `:339`.
- **Break 3 (function family):** v1 serves only `VB_FUNC_CLASS_BLK`
  and `_NET` (`shared/src/vbridge_contract.rs:121-123`); EXPORT of any
  other class is refused (`vmm_smoke/src/vb1/session.rs:419`). The
  application-execution family `PROC` exists only as the PROPOSED,
  inert v2 candidate `shared/src/ldd_app_contract.rs:68`
  (`LDA_VERSION = 2`, class 3 at `:76`, `LDA_OP_EXEC` at `:82`);
  ADR-0016 is UNRATIFIED and the deferral says do not build on it
  (`kernel/docs/DEFERRAL-LDD-NATIVE-ALPHA-DEPENDENCY.md:26`, `:158`).

## Who consumes what today

| Consumer | Path | Evidence (inspected) |
|---|---|---|
| `vmm_smoke` linux leg | A: `run_exit_duty::decode` | `vmm_smoke/src/linux_leg.rs:17750` |
| vb1 harness (accepter + connector double) | B, in-process pipe only | `vmm_smoke/src/vb1/mod.rs:23-29`; dormant at `vmm_smoke/src/main.rs:47` |
| Host pins `r31_5`, `r_l5_bridge` | B + LDA + decoder, host-side | `vmm_smoke/src/vb1/mod.rs:20-21` ("host pins r31_5 mount this tree verbatim"); prior lane: 27 pins green (`kernel/docs/LINUX-BRIDGE-STATUS.md:144-151`) — theirs, not re-run |
| Fuzz harness `n1_vb_wire` | B contract + both machines | `conformance/fuzz/src/harness/n1_vb_wire.rs:34-35,71,81,99-114` |
| virtio-vsock device model | transport only, no VB1 binding | trait dormant `vmm_smoke/src/virtio/vsock.rs:645`; instantiated only outside the linux leg |
| Linux guest | neither path end-to-end | no guest daemon (above); no `/init` observed (deferral) |

Solo note (R4): `solo-integration`'s `shared/src/vbridge_contract.rs`
differs from the frozen file here (311 lines there, 357 here, by
`git diff --stat` this round; solo body not ported and not inspected
line by line). With no guest consumer on either line, there is no
observed defect for a port to fix; `vb_decide` stays excluded per
plano v1 L5. Recommendation: **do not port** until Break 1 or 2 is
being closed by a named task.

## Disk / runtime gate this round

Free space on `/` fell from 27 GB at lane start to about 1.6 GB
(`df -h /`, 98% used; six lane worktrees at ~4.9 GB each). Below
5 GB the rules say stop builds and boots (plano-v2 s0.6), so:

- no cargo build ran (target dir `target-linux` unused this round);
- no QEMU boot ran (slot 2 unused);
- a full worktree checkout failed (`unable to write file` on large
  `kernel/logs/*.log` files, then index reset failure), so this lane
  works in a **sparse** worktree (about 51 MB: `docs`, `shared`,
  `kernel/docs`, `kernel/src`, `vmm_smoke`, `init`,
  `tools/linux-guest`, `conformance/fuzz`). The architect should free
  disk (plano passo 0 target was at least 30 GB free) before asking
  for a full checkout, a build, or a boot from any lane.
- This change is documentation only, so the runtime gate (R1) is not
  engaged; the pushed SHA is recorded for CI tcg-smoke, which could
  not be fetched from this host (no `gh` CLI): **CI-unverified**,
  TCG-local not run, KVM-local not run.

## Next (5.2 entry conditions, with L4)

Task 5.2 needs Linux at `/init` first (L4/L16). The bridge-side work
list, in order, once a guest runs: (1) author the guest `vbridge`
daemon crate against the frozen contract (closes Break 2);
(2) implement a real `VsockEndpoint` in `vmm_smoke` that accepts
port 1024 and pumps `VsockConn::recv`/`send`
(`vmm_smoke/src/virtio/vsock.rs:573`, `:588`) into a vb1 `Session`
(closes Break 1); (3) only then HELLO round-trip evidence both sides
for 5.3. `PROC` ratification (ADR-0016) stays an architect ruling and
is not needed for a HELLO/EXPORT/ATTACH round trip at v1.
