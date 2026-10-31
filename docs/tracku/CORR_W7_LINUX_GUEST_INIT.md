# CORR lane: Linux-guest-init corrective (rev-w7-linux-guest-init)

Lane `corr/w7-linux-guest-init`, base `rev/w7-linux-guest-init` merged
on top of `origin/wave1/integration` @96a39d3e (the w7-iommu-multi-device
+ w7-sf-dma-unbind chains fused in; the review's 208-file reproduction
resolved with the union convention — every marker line stripped,
including the nested Temporary-merge/merged-common-ancestors variants;
unique rows unioned; no marker line inside a quoted needle). PR into
`wave1/integration`. Closes all five findings of
`docs/reviews/REVIEW_W7_LINUX_GUEST_INIT.md` (**REVISE —
2c/2M/1m/0n**).

## What landed

- **F-W7LGI-REV-1 (c) — carrier accommodations committed.**
  `vmm_smoke/src/linux_leg.rs` now carries every leg the lane's
  dirty-tree bound depended on, reconstructed against the committed
  evidence log (`carrier-release.host-smp1-m512.log`, 322k lines):
  - the cmdline is `earlycon=uart,io,0x3f8,115200 nokaslr` — the
    committed `earlyprintk=vga` produced **zero** `[guest]` bytes in
    the review's first-hand re-run (earlyprintk is a decon-stage leg
    the Alpine 6.6.14-0-virt payload does not light up); earlycon on
    the 16550 door is what the serial captures actually showed;
  - the EFER door-write swallow: `VCPU_SREG_EFER` writes print
    `w7 efer write swallowed` and shadow the authored word into the
    carrier's guest-truth cache (rdmsr still reads `0x500`), instead
    of the verbatim `vcpu_sreg_write(vcpu_cptr, VCPU_SREG_EFER, p1)`
    pass-through that pushed `0x901` into the VMCS field;
  - PIT channel 2: `in 0x61` toggles bit5 on each OUT-side arm, and
    `in 0x42` returns a rolling `pit_count` byte — the ch2 poll the
    guest's decompression loop spins on;
  - the 16550 surface beyond LSR/DL: `+7` SCR read/write behind
    `uart_scratch`, `+2` IIR answers `0x01` (no interrupt pending),
    `+6` MSR answers `0xB0` (CTS|DSR|DCD-class bits the kernel's
    serial drain consults);
  - `dump_guest_state(vcpu_cptr)` fires on the p0=0x1c compose
    transitions and prints the `w7 state cr0-pg:`/`w7 seg` dumps the
    bound evidence carries;
  - the `0x8000_0021` entry-failure flap-skip leg (belt-and-braces —
    see F-3) skips the exit counter and prints the flap image rather
    than wedging the run;
  - `vmm_smoke/src/boot/consumer.rs` leaf-7 EBX no longer advertises
    INVPCID (`(1<<0)|(1<<3)|(1<<7)|(1<<8)`, bit 10 dropped) — KVM's
    nested check refuses a feature the L1 hypervisor claims but the
    carrier cannot emulate.
- **F-W7LGI-REV-2 (c) — suite claim honest.** The lane's own
  `carrier_accommodations_present` pin passes on the committed tree;
  the "fully green" claim is no longer false at the pin level.
- **F-W7LGI-REV-3 (M) — door-authored EFER composes LMA in
  production.** `sreg_effective` in `kernel/src/arch/x86_64/vmx.rs`
  gains the EFER arm: the field lands `authored | EFER_LMA` iff the
  authored word carries LME AND the just-applied `VMCS_GUEST_CR0` has
  CR0.PG set (CR0 is earlier in `SREG_VMCS_FIELDS` apply order, so the
  arm's `vmread` reads the live value), `authored & !EFER_LMA`
  otherwise. Both apply paths — `configure_vmcs_guest_state`'s
  tail-order sync and `apply_sregs_to_vmcs`'s per-field loop — feed
  the composed word to `sync_ia32e_entry_bit`, so authored `0x901`
  composes to `0xd01` and entry bit9 stays glued in IA-32e mode.
  This is the vmxrun/vmx production path, not a harness shim.
- **F-W7LGI-REV-4 (M) — merge resolved + census re-aimed.**
  All 208 conflicted files resolved by the union convention; census
  cells re-counted first-hand at this head: kernel/src **156,110**
  LoC / **247** files / unsafe **626** / asm **141**; `cap/` 8 files,
  **16,660**; `space.rs` **14,788**; TRACK-U `| ` rows **519**
  (518 fused + this row). Own-chain pin cells re-aimed in place;
  other lanes' drifted literals are integrator-owned expected-red
  (classified in the sidecar, not chased).
- **F-W7LGI-REV-5 (m) — bookkeeping honest.** This doc, the review
  addendum, the sidecar, and the corr pin describe the committed
  tree; gate tails are verbatim.

## First-hand KI-2 re-run (the evidence the findings demanded)

Nested-VMX KVM, QEMU 6.2, the lane's own runner verbatim:

```
tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu host \
  --smp 1 --memory 512 --release \
  --run-root /tmp/w7lgi-corr/run1 \
  --log kernel/logs/w7-linux-guest-init/corr-release.host-smp1-m512.log
```

Result (75,044 lines, completed run — not a terminated storm):

```
[guest] [    0.000000] Linux version 6.6.14-0-virt ...
[guest] earlycon: uart0 at I/O port 0x3f8 (options '')
... e820 map → RAMDISK → VERIDN ACPI tables → zone_sizes ...
[guest] RIP: 0010:sparse_init+0xa28/0xd00          <- committed bound
[guest] Kernel panic - not syncing: Attempted to kill the idle task!
[vmm_smoke] w7 efer write swallowed 0x100 / 0x901  <- the two door EFER writes
[vmm_smoke] w7 state cr0-pg: + 8 w7 seg lines      <- compose-transition dumps
[vmm_smoke] w4 guest halt after exits=13958
[vmm_smoke] w4 run done: exits=13958 guest_bytes=5255 unsupported_msrs=0
[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
```

- `exits=13958` / `guest_bytes=5255` — identical tallies to the
  lane's dirty-tree bound; the guest reaches AT LEAST the committed
  bound (banner → sparse_init region), honestly reproduced from the
  committed tree this time.
- **Zero `p0=0x80000021` flap exits and zero
  `0xffffffff8100023b` lines** — the dirty tree's 28,349 flaps and
  the rev leg's 65k+ identical fail images are gone: the F-3
  production fix, not the flap-skip arm, stopped the storm (the skip
  stayed armed and never fired).
- The `sparse_init+0xa28` NULL deref persists past the correct
  carrier — recorded as the honest bound; that is lane
  `w8-sparse-init-null`'s problem, running separately. `/init` is
  still not reached.

## Pins, census, gates

- Corr pin `kernel/tests/r01a-host/src/r_corr_w7_linux_guest_init.rs`
  (7 tests) + `pub mod r_corr_w7_linux_guest_init;` at lib.rs END +
  sorted MODS/ROWS inserts + `current_value` `recount:kernel_loc`
  tip arm `156_110`.
- TRACK-U corr END row; `w7-linux-guest-init` and
  `rev-w7-linux-guest-init` rows amended `correction landed via
  corr-w7-linux-guest-init`.
- Both `defect_n_w7lgi_rev*` pins flip green via production fixes —
  zero edits to the review's defect tests (the only rev-pin change
  is the corr-convention successor-hatch on its lib.rs END check +
  census re-aims in its bookkeeping cells).
- R0_14 doc cells re-aimed: `arch/` 17,791→17,808 / unsafe 325→326;
  `**total**` 155,935 (and the fused lane-side 155,559 row) →
  156,110, unsafe 613+625→626; §3.1 VMX vmx.rs 2,339→2,356 /
  unsafe 103→104 (+17, +1 — the EFER arm).
- ABI surface untouched — `tools/check-abi-freeze.sh` clean, no
  amendment row.
- Gates + verbatim tails: `kernel/logs/solo-integration/
  corr-w7-linux-guest-init.cmd.txt`.
