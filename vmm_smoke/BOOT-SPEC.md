# BOOT-SPEC — the `vmm_smoke`/future-`vmm` Linux guest-boot artifact spec

**Status: H-class spec (30.3, `p30/e-boot`).** Every number here is
host-pinned by `r30_3` against the checked-in payload bytes and
`Documentation/arch/x86/{boot,zero-page}.rst` (Linux v6.6) + ACPI 6.5.
**Nothing on this page claims a guest instruction ran** — execution is
K-parked on the AMD nested-KVM box (P30-R3; `kernel/logs/r29-k/`
carries the K-leg record convention the `30-k` boot legs will reuse).

The builders are mechanism usable by any VMM domain (P30-R6 / AD3 §3):
no device model, no instruction decoder, no boot protocol in the
kernel — the kernel only ever sees `SYS_GMEM_MAP*` bytes + register
state. This spec is the domain-side record of what the `vmm` crate
writes and the register contract it enters with.

## §1 Payload provenance (pinned, never mocked)

`kernel/payloads/linux/bzImage` — Alpine `linux-virt` **6.6.14**
(`6.6.14-0-virt (buildozer@build-3-19-x86_64)` at image offset
`0x39E0`), 10 342 208 bytes. The `r30_3` pins re-derive every field
from the checked-in file:

| field | offset | value |
|---|---|---|
| `setup_sects` | `0x1F1` | `29` (setup region = 30 × 512 = `0x3C00`) |
| `boot_flag` | `0x1FE` | `0xAA55` |
| `header` | `0x202` | `"HdrS"` |
| `version` (protocol) | `0x206` | `0x020F` (2.15 — `kernel_info` present) |
| `loadflags` | `0x211` | `0x01` — `LOADED_HIGH` |
| `code32_start` | `0x214` | `0x0010_0000` |
| `heap_end_ptr` | `0x224` | `0x50E0` |
| `initrd_addr_max` | `0x22C` | `0x7FFF_FFFF` |
| `kernel_alignment` | `0x230` | `0x0100_0000` (16 MiB) |
| `relocatable_kernel` | `0x234` | `1` |
| `min_alignment` | `0x235` | `0x15` (2 MiB) |
| `xloadflags` | `0x236` | `0x003B` (`KERNEL_64`\|`CAN_BE_LOADED_ABOVE_4G`\|`EFI_HANDOVER_64`\|`EFI_KEXEC`\|`XLF_5LEVEL`) |
| `cmdline_size` | `0x238` | `2047` |
| `payload_offset`/`length` | `0x248`/`0x24C` | `0x2B9` / `0x009C_BC23` |
| `pref_address` | `0x258` | `0x0100_0000` |
| `init_size` | `0x260` | `0x020D_1000` |
| `handover_offset` | `0x264` | `0x009D_3A0A` |
| `kernel_info_offset` | `0x268` | `0x009D_7F48` |

Setup-header extent (the `boot_params.hdr` copy): file `[0x1F1,
0x0202 + image[0x0201])` = `[0x1F1, 0x26C)` — boot.rst's jump-
displacement rule. Protected-mode kernel = file `[0x3C00, EOF)`.

`kernel/payloads/linux/initramfs.cpio` — 817 664 bytes, `newc`
(`"070701"`) archive carrying the `/init` userspace (Alpine; the
roadmap's "Buildroot pair" wording is a known correction — plan §30.6).

## §2 Guest-physical layout (the boot image map)

The VMM maps guest RAM (128 MiB target — TCG ceiling recorded by the
map-range lane, DQ-30-6) and stages:

| GPA | Contents | Size |
|---|---|---|
| `0x0000_7000` | zero page (`struct boot_params`, `boot::zeropage`) | 4 KiB |
| `0x0000_8000` | cmdline, NUL-terminated | ≤ 2048 B (`cmdline_size`) |
| `0x0000_9000` | flat GDT (`boot::gdt`) | 32 B |
| `0x000F_0000` | ACPI band — `boot::acpi::emit_all` image | `0x600` B window |
| `0x0010_0000` | protected-mode kernel (`bz.protected_kernel()`) | file − `0x3C00` |
| `ram_end − len(initrd)`, 4 KiB-aligned | `initramfs.cpio` (`boot::initrd_gpa`) | 798 KiB |

The ACPI band is the e820-reserved `[0xF0000, 0x100000)` window —
the same placement real firmware uses, and out of the kernel's way:

| band offset | GPA | table |
|---|---|---|
| `+0x000` | `0xF0000` | RSDP (36 B, v2 — XSDT pointer only, no RSDT) |
| `+0x100` | `0xF0100` | XSDT (52 B — entries {FADT, MADT}) |
| `+0x200` | `0xF0200` | FADT (276 B, rev 6.5, **HW_REDUCED_ACPI**) |
| `+0x400` | `0xF0400` | MADT (44 + 16·cpu — x2APIC records only) |
| `+0x500` | `0xF0500` | DSDT-minimal (43 B — empty `\_SB_` scope) |

Everything is 16-byte aligned and below `0x100000`; `0x600` leaves the
band half-empty for later tables (e.g. a virtio-mmio MADT/IVRS story is
*not* this phase's question — virtio transport is roadmap-31, `vbridge`
contract is 30.4's).

## §3 initrd staging shape (the r29-k shape, extended)

The staging follows the proven `vmm_smoke` domain shape verbatim
(r29-k `NOTES.md` §runner-shape): the initramfs `tar` carries the
domain ELFs; the ESP (`fat:rw:` drive) carries `BOOTX64.EFI`,
`kernel.bin`, `init.elf`, `initramfs.tar`. For the Linux boot the
staging grows two initramfs members:

```
target/r3x-k-stage/
  vmm_smoke.elf          (or vmm.elf — the runner domain)
  bzImage                ← kernel/payloads/linux/bzImage verbatim
  initramfs.cpio         ← kernel/payloads/linux/initramfs.cpio verbatim
```

Init's `DRIVER_DOMAINS` spec for the domain claims **all three**
members (P26-R8 `spec_claims_elf` semantics — a spec claims its
initramfs member set, suppressing the legacy dispatch), stages them in
the domain's `stage_slot` window, and the domain maps them into guest
RAM at the §2 GPAs via `SYS_GMEM_MAP*` (30.2's `SYS_GMEM_MAP_RANGE` or
its recorded per-frame fallback — the map door is the only kernel
mechanism this spec consumes; nothing here is a new door).

The bzImage never leaves the domain unmodified-untrusted: the VMM
parses it with `boot::bzimage::BzImage::parse` (typed refusals — EN-03
on the payload too), copies `[0x3C00, EOF)` to `0x100000`, authors the
zero page per §4, emits the §2 ACPI band and GDT, then programs the
entry state per §5.

## §4 Zero-page field table (what `boot::zeropage::build` writes)

| field | offset | value |
|---|---|---|
| `acpi_rsdp_addr` | `0x070` | `0xF0000` (the emitted RSDP) |
| `e820_entries` | `0x1E8` | `2` |
| `sentinel` | `0x1EF` | `0` (kernel-owned — untouched) |
| `hdr` | `0x1F1` | file `[0x1F1,0x26C)` verbatim, then: |
| `  hdr.type_of_loader` | `0x210` | `0xFF` (undefined/special) |
| `  hdr.loadflags` | `0x211` | `|= CAN_USE_HEAP | KEEP_SEGMENTS` (bits 7/6; LOADED_HIGH preserved) |
| `  hdr.ramdisk_image` | `0x218` | initrd GPA (§3 placement) |
| `  hdr.ramdisk_size` | `0x21C` | `817664` |
| `  hdr.heap_end_ptr` | `0x224` | `0xDE00` (documented ≥2.02 shape) |
| `  hdr.cmd_line_ptr` | `0x228` | `0x8000` |
| `e820_table[0]` | `0x2D0` | `{addr 0, size 128 MiB, type RAM(1)}` |
| `e820_table[1]` | `0x2D0+20` | `{addr 0xF0000, size 0x10000, type RESERVED(2)}` |

All other bytes are zero (the builder zero-fills first — a clobbered
`sentinel` region or leftover `efi_info` byte is never shipped).

## §5 Entry contract (32-bit protected mode — the no-BIOS fork)

Per boot.rst "32-bit Boot Protocol", programmed through row 71
(`SYS_VCPU_REGS`) for GPRs and the named-but-unconsumed A-30-1
`SYS_VCPU_SREGS` (row 72) for segments/CRs/GDTR — this phase emits the
*state record* (`boot::entry::EntryState`), the door that carries it
belongs to the Linux-entry phase:

| register | value | source |
|---|---|---|
| `RIP` | `0x0010_0000` | `hdr.code32_start` (32-bit entry = loaded kernel start) |
| `RSI` | `0x0000_7000` | zero-page GPA |
| `CR0` | `0x0000_0001` | `PE=1`, `PG=0` (protected mode, no paging) |
| `EFER` | `0` | no long mode |
| `RFLAGS` | `2` | reserved bit 1; `IF=0` |
| `CS` | `0x10` (`__BOOT_CS`) | GDT index 2 — exec/read flat |
| `DS`/`ES`/`SS` | `0x18` (`__BOOT_DS`) | GDT index 3 — read/write flat |
| `GDTR` | `{base 0x9000, limit 31}` | `lgdt` over the emitted image |
| `RBX`/`RBP`/`RDI` | `0` | per boot.rst |
| `IDTR` | `{0, 0}` | no entries needed — interrupts stay masked |

64-bit alternative noted, not taken this phase: `xloadflags` bit 0
supports it (entry at `code32_start + 0x200`), but the roadmap's P30-R4
correction picked the 32-bit fork — simpler NPT/e820 story, and the
decompressor relocates itself.

## §6 The emitted device-free machine

What the guest sees: one RAM region + the reserved band (e820), one
BSP on x2APIC (MADT type 9, `PCAT_COMPAT=0` — no 8259/IOAPIC/8254), an
HW-reduced FADT (no FACS/PM/GPE/SMI), a minimal DSDT, and RSDP-v2
discovery through `boot_params.acpi_rsdp_addr`. There is **no**
PIT/RTC/HPET/VGA/serial hardware claim — console runs on the virtio
transport that Phase 31+ owns; this boot needs only to reach
`kernel_init` + `/init` from the initramfs.

## §7 LDD domain-spec shape record (the `vmm` template)

The `vmm` domain is an ordinary driver domain (R-LDD-2 INV-SYM literal)
— its `DRIVER_DOMAINS` spec is `vmm_smoke`'s, generalized:

```rust
DriverDomainSpec {
    elf_name: "vmm.elf",              // was "vmm_smoke.elf"
    cnode_slot: <band>,               // 250 today for vmm_smoke
    tcb_slot:  <band>,                // 251
    anchor_base: <band>,              // 400
    stage_slot: <band>,               // 420 — must cover elf+bzImage+initramfs
    grant_untyped: true,              // guest-RAM retype budget
    requests: &[
        // ns=2 (AUTHORITY), record 0, class_tag AUTHORITY_GRANT_VM_HOSTING
        // → VM_HOSTING Authority cap lands at child cptr 32
        //   (CHILD_CSPACE_VMM_AUTHORITY_SLOT)
        DomainDeviceRequest { namespace: DEVICE_NS_AUTHORITY, record_id: 0,
            class: DDENV_CLASS_AUTHORITY, class_tag: 1 /* VM_HOSTING */,
            access: CLAIM_ACCESS_EXCLUSIVE, base_slot: 32 },
        // …optional follow-on claims (BLK service consumption etc.)
        // ride additional records in the same shape.
    ],
    sync: None,    // until a revoke choreography exists
    service: None, // vmm provides none this phase
}
```

What the record pins: the domain never sees hardware inventory it
didn't claim; the VM_HOSTING authority is *the* device grant for the
boot path (it authorizes `SYS_VM_CREATE`→`SYS_VCPU_*`→`SYS_GMEM_*`);
payload bytes arrive as initramfs members (§3), not kernel embedding
— the roadmap's embedded-payload smoke paths stay frozen (P30-R6).

## Evidence classes

| claim | class | where |
|---|---|---|
| parser fields vs real bytes; zero-page field-by-field; GDT decode; ACPI sig/checksum/bounds; doc-code consistency | **H** (r30_3, host suite) | `kernel/tests/r01a-host/src/r30_3.rs` |
| builders compile into the domain binary | **H** | `cargo check -p vmm_smoke` |
| bytes staged through initramfs+ESP → guest RAM → `vmrun` entry → `/init` | **K-parked** | `kernel/logs/r30-k/` (30.6) |
