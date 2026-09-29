# W4 lane: the Linux bzImage consumer (KI-2)

Lane `feat/w4-bzimage-consumer`, base `wave1/integration` @ `255f702b`.

## What landed

The literal KI-2 leg: a domain-side bzImage consumer inside
`vmm_smoke`. `target/linux-guest/bzImage` (10,342,208 B, Alpine
linux-virt 6.6.14) + `initramfs.cpio` (817,664 B) no longer ride the
vmm_smoke tar as inert members — init stages them into a consumer
payload window and `vmm_smoke::linux_leg` boots the kernel.

Status: reviewed REVISE (0c/0M/1m/5n) at `rev/w4-bzimage-consumer`
(docs/reviews/REVIEW_W4_BZIMAGE_CONSUMER.md); all six findings closed
by the corrective lane `corr/w4-bzimage-consumer` — see
docs/tracku/CORR_W4_BZIMAGE_CONSUMER.md. The statements below describe
the impl head; the corrected head carries the enforced u16 CDT bound,
the completed info-page bounds + normalized `setup_sects` staging, the
code-derived GDTR/IDTR pair (0x9000/0x27, 0/0), the propagating
CR-access arm, the EFER.LMA-gated PDPT[0] repair, and the bound
`plan_layout` budget.

### The contract (init side — `init/src/loader.rs`)

- `DriverDomainSpec` gains `payload: Option<DomainPayload>` +
  `untyped_grants: Option<DomainUntypedGrants>`; every spec literal
  names `None` except the vmm_smoke entry.
- `stage_domain_payload` runs at spawn when the carrier profile's tar
  carries both members: the bzImage member's `BzSetupSects` skip drops
  `(setup_sects+1)*512` so the staged bytes ARE the protected-mode
  image; members stream into a retyped radix-12 CNode window
  (child slot 200) page-by-page through a staging frame; the
  `DomainPayloadInfo` page (magic `0x5749_4E44_5041_594C`, version 1,
  member records = first_slot/page_count/byte_len/skip + name) maps
  RO at `0x6000_0000_0000` and file page 0 of member 0 (every boot-
  protocol header field) RO at `0x6000_0000_1000`.
- The grant band: 24 pools × 4 MiB = 96 MiB of untyped copied into
  the child's cnode at slots 208..232 — the honest budget for guest
  RAM; the r30-2 gmem window (960 frames ≈ 3.75 MiB) is not involved.
- Absent members on a non-carrier profile stage nothing and the spec
  still spawns; Failed is loud (`PayloadStage` enum). Non-Staged
  profiles map a zeroed info page so the consumer's probe reads a
  null magic and returns silently — non-carrier serials are
  byte-identical.

### The consumer (vmm_smoke side — `linux_leg.rs` + `boot/consumer.rs`)

1. **Probe** — `parse_info_page` validates magic/version/member
   bounds; absent or malformed returns without printing.
2. **Parse** — `BzImage::parse_prefix(hdr_page, file_len)` reads the
   2.15 header from file page 0 alone (the pinned image:
   protocol 0x020f, setup_sects 29 → protected offset 0x3C00,
   code32_start 0x100000, pref_address 0x1000000, init_size
   0x20D1000, cmdline_size 0x7FF, initrd_addr_max 0x7FFFFFFF).
3. **Plan** — `plan_layout` sizes RAM honestly:
   `max(pref_address + init_size, KERNEL_GPA + kernel_pages*4096) +
   initrd_pages*4096`, 4 MiB-aligned → **52 MiB** for the pinned pair
   (kernel 2522 pages, initrd 200 pages). The initrd band is
   **2 MiB-leaf-aligned**: `initrd_gpa = (ram − initrd_end_len) &
   !(0x200000−1)` → `[0x3200000, 0x3400000)` ending exactly at the
   RAM top, with the ~312-page pad `[0x32C8000,0x3400000)` left
   unmapped (never read — the guest stops at `ramdisk_size`). A grant
   band that can't cover the plan refuses by name — the honest-bound
   arm.
4. **Zero fill** — every non-authored guest page gets a freshly
   retyped zero frame, but split by alignment: interior runs that are
   2 MiB-aligned and ≥512 pages take a single 2 MiB frame cap +
   PD-PS `gmem_map` leaf (19 huge leaves for the pinned plan); the
   edges take batched 4K mints (546 across the four runs
   [0,0x7000), [0xA000,0xF0000), [0xF1000,0x100000),
   [0xADA000,0x3200000) — 10,274 pages covered). The 4K mints stage
   through at most four radix-12 window cnodes (radix covers 16 MiB
   each; a RAM plan past the four-window budget names the bound and
   refuses). The 2 MiB alignment on the initrd is what makes the huge
   leg possible — it cut ~384 4K mints and is part of the CDT-arena
   cost record below.
5. **Stage** — the payload window commits at `KERNEL_GPA` (RWX) and
   the initrd span (RW) via `gmem_map_range`'s contiguous-phys prefix
   loop.
6. **Authored pages** — zero page (`zeropage::build` over the copied
   setup header: ram_size, cmdline ptr+len, initrd gpa+size, RSDP),
   cmdline page
   (`console=ttyS0,115200 earlyprintk=serial,0x3f8,115200 nokaslr`),
   GDT page carrying the flat pair plus a busy-32 TSS descriptor at
   index 1 with the TSS image at 0x9800, ACPI image page at 0xF0000,
   and a zero LAPIC stub page at 0xFEE00000 for the legacy probe.
7. **vcpu authoring** — flat-32 protected-mode entry: CS 0x10/AR
   0xC09B, data 0x18/0xC093, LDTR unusable, TR 0x08 on the authored
   TSS (base 0x9800, limit 0x67, AR 0x008B), GDTR 0x9000/0x27
   (5-entry GDT — 0x1F would leave the TSS descriptor unreachable),
   IDTR 0/0, CR0=PE(1) (the door's clamps add NE), CR3/CR4/EFER=0,
   RIP=0x100000, RSI=0x7000, RFLAGS=2, all GPRs 0.
8. **Run loop** — `vcpu_run` exits are consumed: IO `out` to 0x3F8
   feeds a line buffer printed with `[guest]`; `in` replies model
   COM1's LSR as always-ready and float a 1s-filled bus elsewhere;
   CPUID answers from the fixed table (GenuineIntel vendor, the LM/NX/
   SYSCALL/RDTSCP 64-bit contract, phys48/virt40 sizing); MSR writes
   bind EFER/FS/GS through the sreg door and KGS/STAR/LSTAR/SFMASK
   count + log as `unsupported_msr` (≤4 logged); MSR reads answer the
   shadow values; EPT/NPF violations log their GPA (≤16, repeat cap
   1024); HALT/PAUSE/EXT/TIMER resume; SHUTDOWN/INVALID end the leg.
   A 4M-exit cap bounds the loop.
9. **Teardown** — the payload window cnode, every zero-window cnode,
   and the authored frame slots are revoked so the §9 destroy pass
   stays inside its candidate bound.

## The named wedge (honest bounds)

- **The settled bound — nested-KVM IA32e L2 composition**: on
  `-accel kvm -cpu host` the L0's VMCS02 composition does not carry
  IA32e (64-bit) guest mode for the L2. Verbatim from the K-leg
  serial: the guest launches, executes its decompressor setup, enters
  the long-mode transition, `lret` lands at 0x100200, runs ~10 bytes,
  and triple-faults — `[vmm_smoke] w4 guest shutdown after exits=10
  rip=0x10020a`, `w4 run done: exits=10 guest_bytes=0
  unsupported_msrs=0`. This is a hardware/carrier bound, not a
  consumer bound: every consumer leg before it (staging, gmem
  commit, vcpu authoring, VMCS entry at 0x100000, exit emulation)
  is exercised and green. `/init` userspace is unreachable on this
  carrier — parked honestly, never fabricated.
- **KGS/STAR/LSTAR/SFMASK**: no door surface expresses them — the VMCS
  has no guest-KERNEL_GS_BASE field path, the MSR-store area is not
  door-exposed, and the syscall doors are abi-frozen. Even on a
  carrier that could compose IA32e, guest userspace syscall entry
  would not work without a door addition.
- **CDT arena (the sized bound, recorded per the r30-2 convention)**:
  whole-run live-node demand at consumer start measured ~3.8K
  (init payload staging 2,722 + system objects) plus the consumer's
  ~600 mints → ~4.4K against the historical 2,048 arena. Two moves
  paid it: the initrd 2 MiB-alignment above (−384 mints) and the
  u16-worklist redesign in `kernel/src/cap/cdt.rs` — revoke()
  worklists `[u16; MAX_CDT_NODES]` ×2 = 4 B/node on the 128 KiB
  kernel thread stack, pricing `MAX_CDT_NODES = 6144` at 24 KiB
  (≤ ¼ stack; structural ceiling N ≤ 8192) and +40,960 B static arena
  over the 4096 intermediate raise.
- **Zero-window budget**: four radix-12 cnodes cover 16,384 staged
  4K zero frames ≈ 64 MiB minus authored/staged pages; huge legs
  bypass the windows entirely (the frame cap moves straight into the
  window cnode). A larger-payload plan names the bound rather than
  clamping.
- **Grant band**: 24 pools = 96 MiB must cover `ram_size` + staged
  windows + object overhead; `plan_layout` refuses when it doesn't.
  (2 MiB retypes additionally burn each pool's head to alignment —
  visible as `watermark`-then-`free=0` untyped refusals while the
  cursor walks spent pools.)
- **gmem interval records**: `MAX_GMEM_MAPPINGS = 64` caps per-page
  mappings, so per-page dedup tricks (e.g. one shared zero frame
  mapped 252×) cannot fit — honest 4K/huge mints are the only
  expressible fill.

## Evidence class

Verbatim serials with sha256 in the sidecar
(`kernel/logs/solo-integration/w4-bzimage-consumer.cmd.txt`). Host
pins at `kernel/tests/r01a-host/src/r_w4_bzimage_consumer.rs` (11
tests) cover the contract literals, info-page decode + refusals, the
real payload's prefix parse, the RAM plan, zero-run coverage, the
CPUID/MSR/UART/decode tables, and the source shapes.

## Lane grammar

Pin `kernel/tests/r01a-host/src/r_w4_bzimage_consumer.rs`; `pub mod
r_w4_bzimage_consumer;` appended at lib.rs END; MODS/ROWS sorted
admits; TRACK-U END row 472; sidecar
`kernel/logs/solo-integration/w4-bzimage-consumer.cmd.txt`.
