# REVIEW-W7-LINUX-GUEST-INIT — hostile independent review of lane `w7-linux-guest-init`

Date: 2026-09-29. Branch `rev/w7-linux-guest-init` off
lane head `5eeae5059` (merge-base with `wave1/integration` =
`6e3c5cb4`; integration tip `96a39d3e5`). Lane under review:
`feat/w7-linux-guest-init` (PR #99, single commit). Review lane —
findings filed, no code fixed (pin file + this report + ledger row +
sidecar only). Read-only on production files and on the lane's own
files.

Lane under review: the KI-2 literal-`/init` retry — Alpine
`vmlinuz-virt 6.6.14-0-virt` claimed booted on the real VMCS path
under nested-VMX to a **guest-software bound**: `sparse_init+0xa28`
NULL read → `paging_init` → `setup_arch` → `start_kernel` → panic →
hlt at `exits=13958` / `guest_bytes=5255`, twice. Committed
production delta: `kernel/src/arch/x86_64/vmx.rs` +100 (entry-ctl
bit9 re-glue from live `GUEST_EFER` at the controls tail, CR4
VMXE|SMXE guest-host mask + read shadow + `emulate_cr4_write` under
fixed0/fixed1 clamp, `[HYP] entry-fail image` VMCS dump) and
`kernel/src/arch/x86_64/vmxrun.rs` +110 (full qual[11:8] CR-access
GPR decode both directions, mov-to-CR4 arm, mov-from-CR shadow
serve, `w7 entry image` print). Plus the 9-test pin module, lane
doc, sidecar, TRACK-U END row, R0_14 re-aims, ~80 miscensus
re-aims, and the committed 322k-line evidence log.

Verdict: **REVISE** — `2c/2M/1m/0n` (2 critical / 2 major / 1 minor /
0 notes).

Every claim was independently re-derived from the committed diff and
the evidence leg was **re-executed first-hand** on this machine's
nested-VMX KVM (`/dev/kvm`, `nested=Y`, QEMU 6.2, release build,
`--cpu host --smp 1 --memory 512`, the lane's own runner verbatim)
at the committed lane tip `5eeae5059` — the lane's pins, doc,
sidecar, and PR description were treated as claims only. The
headline claim fails reproduction: **the carrier accommodations the
bound depends on were never committed** — every `vmm_smoke` edit
lives in the dirty working tree the evidence log was generated on.
The re-run at the committed tip livelocks in the entry-fail storm
the lane names as a *residual*, with zero guest bytes emitted; the
lane's own `carrier_accommodations_present` pin is red at its own
tip and the `7473/0` suite claim is false at the committed head.
The committed kernel-side delta itself is mechanically sound
(verified field-by-field) — except that it leaves a real compose
defect in place: door-authored `GUEST_EFER` drops hardware-derived
LMA and the lane's own sync then de-glues entry bit9
deterministically.

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|-------------------------------------------|------------------|
| F-W7LGI-REV-1 | critical | `vmm_smoke/src/linux_leg.rs:67,617`; `vmm_smoke/src/boot/consumer.rs:342` | **The carrier accommodations the bound depends on are absent from the committed tree.** Commit `5eeae5059` touches zero `vmm_smoke/` files — `linux_leg.rs` is last touched by `6c2489535` (w4-bzimage-consumer) and still carries `console=ttyS0,115200 earlyprintk=serial,0x3f8,115200 nokaslr` (:67 — no `earlycon`), still passes the guest's `IA32_EFER` door write through verbatim (:617 — no swallow), and holds no `pit_count`/`uart_scratch`/`dump_guest_state`; `consumer.rs:342` still advertises leaf-7 `EBX bit10` INVPCID. The commit message, lane doc §3, sidecar FIX SECTIONS (`linux_leg.rs +145 / consumer.rs +9`), TRACK-U row, and PR all describe these legs as delivered. First-hand re-run at the committed tip on the same nested-VMX harness: after ~5,230 lines of byte-comparable preamble (2,383 untyped-retype failures — identical count to the lane's log), the EFER MSR-write exit at `rip=0xffffffff81000239` is serviced by the pass-through and every subsequent `vmresume` fails `reason=0x80000021` at frozen `rip=0xffffffff8100023b` — **zero `[guest]` bytes across 237k lines** vs the lane log's 76 `[guest]` lines (banner @42676 → `sparse_init+0xa28` @202730 → panic @318266 → `guest halt after exits=13958`). The lane's claimed bound is a real run — of a dirty tree; it cannot be regenerated from the diff under review. | Land the carrier legs in-tree (or fold the equivalent compose into kernel/src) so the committed tree produces the claimed bound. Expected-red pin `defect_n_w7lgi_rev1_carrier_accommodations_uncommitted`. |
| F-W7LGI-REV-2 | critical | `kernel/tests/r01a-host/src/r_w7_linux_guest_init.rs:181` | **The "suite fully green (7473/0)" claim is false at the committed tip.** Re-run first-hand on this head: `r_w7_linux_guest_init::tests::carrier_accommodations_present` is red — the lane's own pin fails asserting `linux_leg.rs` contains `earlycon=uart,io,0x3f8,115200 nokaslr` (and on: `pit_count`, `uart_scratch`, `w7 efer write swallowed`, `0x8000_0021`, `fn dump_guest_state`, `INVPCID stays out`, `SERIAL_PORT` — none present). The pin was green on the dirty tree alongside the evidence. The PR cannot merge green: its own pin file asserts source needles for code the commit never carried. | Same corrective as F-1 — the pin greens when the claimed carrier code lands (or the pin/claims are honestly re-scoped). |
| F-W7LGI-REV-3 | major | `kernel/src/arch/x86_64/vmx.rs:2111,2227,2234,1347` (`sreg_effective` else-arm, `apply_sregs_to_vmcs`, `sync_ia32e_entry_bit` ×3) | **Door-authored `GUEST_EFER` drops hardware-derived LMA → deterministic entry-fail livelock.** `sreg_effective` has no EFER arm — the authored value passes verbatim; `apply_sregs_to_vmcs` writes it to `VMCS_GUEST_EFER` then calls `sync_ia32e_entry_bit(authored)`; the controls tail re-glues bit9 from live `GUEST_EFER` every resume. The guest writes `0x901` (SCE\|LME\|NXE — authored EFER *never* carries LMA; LMA is set by the CPU on long-mode transition). Result in the VMCS12: `efer=0x901` with `entry_ctls` bit9 **cleared**, while the guest is actually in IA-32e mode (CS.L=1 at `0xffffffff8100023b`) — an inconsistent pair every nested guest-state check must reject. Re-derived mechanism from my committed-tip storm log: storm iteration 1 prints `VMCS controls ok … entry=0x13fb` (live efer still `0x500` = LME\|LMA pre-apply), then `1 door fields applied` writes `0x901`, the entry fails, and the dump reads `efer=0x901 entry=0x11fb`; every later iteration prints `entry=0x11fb` — Veridian's own sync keeps bit9 cleared because the field itself no longer carries LMA. The lane's named residual "entry-fail storms (KVM bit9 flap)" misattributes this: the flap is self-inflicted per-resume — KVM legitimately rejects the inconsistent image. This defect wedges the VM unconditionally on the *first* guest EFER door write, independent of nested carrier. | Compose LMA in the EFER apply path (a `VCPU_SREG_EFER` arm in `sreg_effective` that derives LMA from the composed entry mode, not the authored word) or decline/short-circuit the door write — the lane's own uncommitted `w7 efer write swallowed` carrier leg implements the same contract on the consumer side. Expected-red pin `defect_n_w7lgi_rev3_door_efer_verbatim_drops_composed_lma`. |
| F-W7LGI-REV-4 | major | `TRACK-U-NATIVE-USERLAND.md` END row; `kernel/tests/r01a-host/src/lib.rs`; ~120 re-aimed pin files | **Merge-blocking conflict + stale re-aim census.** GitHub flags PR #99 conflicted; reproduced locally — `git merge` onto `wave1/integration @96a39d3e5` conflicts in **208 files** (every re-aimed pin cell, lib.rs MODS/ROWS/arms, TRACK-U, R0_14). The re-aimed values are correct at the lane's base (verified: kernel/src 155,559 at this head, its own claim holds) but stale vs the merged tip: `kernel_loc` arm `155_559` vs live **155,935** there; TRACK-U `507→508` vs merged **516→517**; R0_14 total `155,559`/`325` vs the integration head's census. The union lands mid-census and every live-first arm needs re-derivation at merge. | Rebase onto current `wave1/integration` and re-derive the census cells at the merged head (integrator's union). |
| F-W7LGI-REV-5 | minor | `docs/tracku/W7_LINUX_GUEST_INIT.md` §3; `kernel/logs/solo-integration/w7-linux-guest-init.cmd.txt` FIX SECTIONS; TRACK-U END row | **Bookkeeping describes the uncommitted tree.** The lane doc §3, sidecar FIX SECTIONS, and TRACK-U row enumerate `vmm_smoke/linux_leg.rs +145` / `consumer.rs +9` deltas that are not in the commit; the commit message narrates "the door write is swallowed" in delivered tense; the TRACK-U row claims the pin module carries "8 tests" — the file carries 9. | Honest bookkeeping: name the carrier legs as pending/not-in-tree (or land them), correct the test count. |

## Axis dispositions (verified, not findings)

1. **The committed compose fixes are mechanically sound.** The CR4
   `VMXE|SMXE` guest-host mask + `CR4_READ_SHADOW` + `emulate_cr4_write`
   (`(value|fixed0)&fixed1` into the field, authored into the shadow)
   mirrors the CR0.PG pattern exactly; `sreg_shadow_field` pairs CR0/CR4
   shadows on both the initial `configure_vmcs_guest_state` and the
   resume-side `apply_sregs_to_vmcs` write. The qual[11:8] GPR decode is
   complete both directions — `cr_access_source_gpr` /
   `cr_access_set_gpr` cover all 16 GPRs with id4 correctly routed to
   `regs.rsp` (the frame stash doesn't carry RSP). Both new arms sit
   *after* the shared `advance_guest_rip` + `sync_regs_from_vmcs` fold
   (vmxrun.rs:300–309) so the A-29-1 `RIP := NRIP` contract and the
   door-image restore both hold; mov-from-CR unconditionally exits so
   serving the shadow is the only correct answer.
2. **The controls-tail bit9 re-glue is correct in isolation —
   first-hand.** My committed-tip log shows it working: while the live
   `GUEST_EFER` carried the composed `0x500` (LME|LMA), the tail sync
   printed `entry=0x13fb` and the guest *ran* long-mode kernel text
   (real exits through `rip=0xffffffff81000239` — MSR write). The
   wedge begins exactly when the door-authored `0x901` lands (F-3) —
   the re-glue then faithfully de-glues, which is the sync's correct
   semantics applied to a field that should never have carried the
   authored word.
3. **The evidence log is genuine, internally consistent, and of a
   dirty tree.** 322,091 committed lines; the `w7 efer write
   swallowed` marker fires twice (lines 31946/32416 — EFER `0x100`,
   `0x901`); the serial chain banner→earlycon→e820→RAMDISK→VERIDN→
   `sparse_init+0xa28`→panic→`halt exits=13958`/`guest_bytes=5255` is
   coherent end-to-end. My committed-tip re-run's preamble is
   byte-comparable (2,383 untyped-retype failures identical), so the
   divergence is exactly the carrier delta — not fabrication.
4. **The bound naming is honest.** `/init` marker pinned
   honestly-absent; the panic is guest-software (`sparse_init` NULL
   under `paging_init` — plausible memblock/sparsemap on a 512M
   serial-only box); "no longer hypervisor-blocked" is defensible
   *of the dirty tree's run*.
5. **Zero wire drift at lane tip.** `tools/check-abi-freeze.sh` PASS
   re-run first-hand (frozen surface identical to committed manifest);
   `cargo check -p veridian-kernel --target x86_64-unknown-none`
   clean (warnings only). New VMCS consts are `pub(crate)`-internal;
   the `VMCS_GUEST_BNDCFGS` census bump (58→59) is real.
6. **Census claims honest at the lane's own base.** Re-measured at
   `5eeae5059`: kernel/src 155,559 LoC / 247 files (the lane's
   `155_401`→`155_559` re-aim verified: +158 = vmx.rs +84 /
   vmxrun.rs +74 + instrumentation), cap/ 16,236, space.rs 14,364,
   syscall/ 9,874, TRACK-U 508 rows. The merged-tip drift (155,935 /
   516) is other lanes' — the lane's own cells are true at its base;
   their staleness at merge is F-4's problem, not miscounting.

## Gates (re-run first-hand on this head)

```
cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=/tmp/rev-w7lgi \
  cargo test --manifest-path /tmp/rev-w7lgi/kernel/tests/r01a-host/Cargo.toml --lib
  → see sidecar verbatim tail (lane's own carrier pin red at tip +
    this lane's 2 expected-red defect pins + inherited census drift;
    zero behavioral failures)

bash tools/check-abi-freeze.sh
  → see sidecar verbatim tail

cargo check -p veridian-kernel --target x86_64-unknown-none
  → see sidecar verbatim tail
```

## First-hand evidence legs (the hostile re-derivation)

```
# Committed lane tip 5eeae5059, nested-VMX KVM (QEMU 6.2, cpu=host,
# smp=1, mem=512, release) — the lane's own runner, verbatim:
tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu host \
  --smp 1 --memory 512 --release \
  --run-root /tmp/rev-evidence/w7lgi-committed \
  --log   /tmp/rev-evidence/w7lgi-committed/logs/rev-carrier.log

Result (237k lines, terminated mid-storm — the wedge is infinite):
  line 5230  [HYP] VM-exit reason=0x20 (MSR write) rip=0xffffffff81000239  <- last real exit
  line 5234  [HYP] VMCS controls ok ... entry=0x13fb                       <- tail re-glue consistent (efer=0x500)
  line 5235  [HYP] vmcs guest sregs: 1 door fields applied                 <- EFER door write lands 0x901
  line 5236  [HYP] VM-exit reason=0x80000021 rip=0xffffffff8100023b        <- first nested entry-fail
  line 5237  [HYP] entry-fail image: efer=0x901 entry=0x11fb               <- de-glued pair
  …          identical fail image ×65k+ ([vmm_smoke] w4 exit 15 p0=0x80000021)
  [guest] bytes: 0  (lane log: 76 lines incl. 'Linux version 6.6.14-0-virt')
  'Linux version' / 'sparse_init' / 'Kernel panic' / 'guest halt': absent

vs the lane's committed log (kernel/logs/w7-linux-guest-init/
carrier-release.host-smp1-m512.log, dirty-tree run):
  42676  [guest] [    0.000000] Linux version 6.6.14-0-virt ...
  202730 [guest] RIP: 0010:sparse_init+0xa28/0xd00
  318266 [guest] Kernel panic - not syncing: Attempted to kill the idle task!
  322081 [vmm_smoke] w4 guest halt after exits=13958
  322086 [vmm_smoke] w4 run done: exits=13958 guest_bytes=5255 unsupported_msrs=0
```

## Corrective addendum — `corr/w7-linux-guest-init`

Per-finding closure on this corrective head (`corr/w7-linux-guest-init`
carries `rev/w7-linux-guest-init` merged on top of
`origin/wave1/integration` @96a39d3e — the 208-file conflict resolved
with the union convention; the 155,559/509 census figures in the
original findings are the rev head's — the corr re-derives at the
merged head: kernel/src **156,110** LoC / 247 files / unsafe **626** /
asm **141**, `cap/` **16,660**, `space.rs` **14,788**, TRACK-U `| `
rows **519**):

| Finding | Closure |
|---|---|
| F-W7LGI-REV-1 (c) | **CLOSED — the carrier accommodations are committed.** `vmm_smoke/src/linux_leg.rs` now carries every leg the dirty-tree run relied on, reconstructed faithfully from the committed evidence log: the `earlycon=uart,io,0x3f8,115200 nokaslr` cmdline (earlyprintk was silently dropped on this payload — the 0 guest-byte wall this finding measured), the EFER door-write swallow (`w7 efer write swallowed` + guest-truth shadow so rdmsr still reads 0x500), the PIT ch2 surface (0x61 OUT bit5 toggle + 0x42 rolling byte), the 16550 SCR read-back + IIR=0x01 + MSR=0xB0 arms, `dump_guest_state` on the p0=0x1c compose transitions, and the `0x8000_0021` flap-skip leg; `consumer.rs` leaf-7 EBX drops INVPCID (bit 10). Expected-red pin `defect_n_w7lgi_rev1_carrier_accommodations_uncommitted` greens. The KI-2 leg re-ran first-hand on nested-VMX KVM (QEMU 6.2, `--cpu host --smp 1 --memory 512 --release`, Alpine 6.6.14-0-virt payload) and the guest advances to AT LEAST the committed bound: banner → earlycon → e820 → RAMDISK → VERIDN ACPI → `sparse_init+0xa28` NULL deref → panic → `w4 guest halt after exits=13958` → teardown marker — `guest_bytes=5255`, evidence committed at `kernel/logs/w7-linux-guest-init/corr-release.host-smp1-m512.log`. |
| F-W7LGI-REV-2 (c) | **CLOSED — suite claim honest.** `carrier_accommodations_present` passes on the committed tree (the carrier code its needles asserted now exists). |
| F-W7LGI-REV-3 (M) | **CLOSED — door-EFER composes LMA.** `sreg_effective` carries the EFER arm: the composed value is authored `| EFER_LMA` iff the authored word has LME AND the just-applied CR0.PG is set (CR0 applies earlier in `SREG_VMCS_FIELDS` order, so `vmread(VMCS_GUEST_CR0)` inside the arm reads the current value), authored `& !EFER_LMA` otherwise. `configure_vmcs_guest_state`'s tail and `apply_sregs_to_vmcs` both call `sync_ia32e_entry_bit(sreg_effective(...))` on the EFER arm — authored `0x901` (SCE|LME|NXE) composes to `0xd01` and entry bit9 stays glued instead of the self-inflicted de-glue this finding named. Expected-red pin `defect_n_w7lgi_rev3_door_efer_verbatim_drops_composed_lma` greens. Re-run evidence: **zero** `p0=0x80000021` flap exits and no `0xffffffff8100023b` frozen-rip lines in the corr serial (28,349 flap exits / 65k+ fail images in the dirty-tree and rev runs) — the entry-fail storms at the frozen rip have stopped. |
| F-W7LGI-REV-4 (M) | **CLOSED — merge resolved, census re-aimed.** All 208 conflicted files were union-resolved (marker lines stripped incl. the nested Temporary-merge/merged-common-ancestors variants, unique rows unioned, no marker inside a quoted needle). Census cells re-aimed at the first-hand recounts above (this leg's projected 155,935/517 were the merge tip's — the fused union legs and this corr's deltas recount to 156,110/519). |
| F-W7LGI-REV-5 (m) | **CLOSED — bookkeeping honest.** `docs/tracku/CORR_W7_LINUX_GUEST_INIT.md` + `kernel/logs/solo-integration/corr-w7-linux-guest-init.cmd.txt` describe the committed tree and the real gate tails (suite carries the conventional integrator-owned expected-red drift, classified in the sidecar). |

Corr conventions: pins at `kernel/tests/r01a-host/src/r_corr_w7_linux_guest_init.rs` (+`pub mod` at lib.rs END, sorted MODS/ROWS), TRACK-U corr END row + impl/rev Re-aim-cell `correction landed via corr-w7-linux-guest-init` amendments, this addendum + lane doc + sidecar. **Verdict: CLOSED.**

*Written against `corr/w7-linux-guest-init`.*
