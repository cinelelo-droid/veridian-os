//! Optional display/keyboard provisioning for the existing console service.
use crate::loader::DriverDomainSpec;
use crate::runtime::*;
use veridian_shared::boot_info::*;
use veridian_shared::ddenv::{DDENV_CLASS_DISPLAY, Ddenv};
use veridian_shared::inventory::{INVENTORY_MAP_VADDR, InventoryPage, ResolvedClaim};
use veridian_shared::slot_layout::SlotSpan;
use veridian_shared::syscall_abi::*;

/// Surveyed init-root slot between console's anchor899 and stage910.
pub(super) const INFO_FRAME: u64 = 900;
const SCRATCH: u64 = 0x7000_0000_0000;

/// AQ02 (option b, docs/aqua/AQ02.md): init-root park slot for the console
/// compositor's RAM arena frame (next to INFO_FRAME, same surveyed gap).
/// Init keeps the original for the domain's lifetime (retention model of
/// INFO_FRAME); the console receives a RW copy at
/// [`AQUA_ARENA_RAM_SLOT`] and maps it itself.
pub(super) const AQUA_ARENA_FRAME: u64 = 901;
/// Console-local slot of the RAM arena copy: right after the console's own
/// VRAM-arena slot 44 (DISPLAY_CONSOLE_FRAME_SLOT + 1), outside the
/// declared claim span 32..44 and the service band 96..102. Mirrored by
/// `console/src/graphics.rs::AQUA_ARENA_RAM_SLOT`.
pub(super) const AQUA_ARENA_RAM_SLOT: u64 = 45;

/// AQ02 option b: grant the console one ordinary 2 MiB RAM frame for its
/// off-screen compositor arena (window surface, shadow tiles, Dock
/// material, AQ01 raster scratch, AQ10/AQ11 thumbnails). Needed because
/// the framebuffer Untyped is sized by the GOP mode (F-CNODE-1-4, kept):
/// at 800x600 it is exactly the visible 2 MiB and has no VRAM tail.
/// Only issued after the display claim succeeded; failure is non-fatal
/// (the console keeps direct composition).
///
/// Pool: the reserved FRAME Untyped (slot 23), never the shared 4 MiB
/// bootstrap pool `spec.untyped_source` — a 2 MiB-aligned frame there
/// drained it to free=0 and the console's own INFO_FRAME / spawn
/// machinery retypes then failed ("console graphics handoff failed;
/// spawn denied", runs-a6/arena2). The FRAME pool's only other drawer
/// is the bootcheck choreo domain (inert under blk-conf-profile, which
/// suppresses the svc choreo); when the pool cannot fit the frame the
/// retype is refused and the console keeps direct composition.
fn aqua_arena(spec: &DriverDomainSpec) {
    if retype_frame_2m_from_into(CPTR_FRAME_UNTYPED, AQUA_ARENA_FRAME) == u64::MAX {
        print("[loader] console aqua arena unavailable: ram retype refused\n");
        return;
    }
    if cnode_mint(
        AQUA_ARENA_FRAME,
        spec.cnode_slot,
        AQUA_ARENA_RAM_SLOT,
        // REVOKE is the kernel's cross-root share right: a Frame owned by
        // init's CSpace maps into the console's VSpace only with it
        // (SYS_VSPACE_MAP_FRAME, "frame mapping across CSpace roots
        // requires REVOKE share right"; arena3 refused the map without).
        CAP_RIGHT_READ | CAP_RIGHT_WRITE | CAP_RIGHT_REVOKE,
        0,
    ) == u64::MAX
    {
        print("[loader] console aqua arena unavailable: grant refused\n");
        return;
    }
    print("[loader] console aqua arena granted ram=2MiB\n");
}

pub(super) fn backing_admitted(info: &DisplayBootInfo) -> bool {
    let Some(fb) = info.framebuffer() else {
        return false;
    };
    info.magic == DISPLAY_BOOT_INFO_MAGIC
        && info.version == DISPLAY_BOOT_INFO_VERSION
        && info.present == 1
        && fb.address != 0
        && fb.address % (1 << 21) == 0
        && fb.size >= 1 << 21
        && fb.bytes_per_pixel == 4
        && fb.width != 0
        && fb.height != 0
        && fb.stride >= fb.width
        && u64::from(fb.stride)
            .checked_mul(u64::from(fb.height))
            .and_then(|pixels| pixels.checked_mul(4))
            .is_some_and(|bytes| bytes <= fb.size)
        && fb.address.checked_add(fb.size).is_some()
}

pub(super) fn provision(
    spec: &DriverDomainSpec,
    vspace: u64,
    env: &mut Ddenv,
    claimed: &mut usize,
) -> bool {
    // SAFETY: kernel always maps this initialized readonly page for init.
    let original = unsafe { *(DISPLAY_BOOT_INFO_VADDR as *const DisplayBootInfo) };
    let mut delivered = DisplayBootInfo::absent();
    // SAFETY: inventory is likewise the kernel's readonly bootstrap page.
    let inventory = unsafe { &*(INVENTORY_MAP_VADDR as *const InventoryPage) };
    if backing_admitted(&original)
        && spec.requests.is_empty()
        && *claimed == 0
        && inventory.magic == veridian_shared::inventory::INVENTORY_MAGIC
        && inventory.version == veridian_shared::inventory::INVENTORY_VERSION
    {
        if let Some(resolved @ ResolvedClaim::Device { index, window_len }) =
            inventory.resolve(DEVICE_NS_PLATFORM as u8, 1, DDENV_CLASS_DISPLAY, 0)
        {
            let rec = inventory.devices[index];
            let display = SlotSpan {
                base: DISPLAY_CONSOLE_CLAIM_BASE,
                limit: DISPLAY_CONSOLE_CLAIM_BASE + u64::from(window_len),
            };
            let reserved = crate::loader::claim_span::ReservedSpans::build(
                None,
                spec.service.is_some(),
                spec.reserved_slot,
            );
            let others = [
                SlotSpan {
                    base: 32,
                    limit: 34,
                },
                SlotSpan {
                    base: 35,
                    limit: 40,
                },
            ];
            let coherent = (2..=3).contains(&window_len)
                && rec.mmio_count == 1
                && rec.mmio[0].phys == original.address
                && rec.mmio[0].len == 4096
                && crate::loader::claim_span::check_window(
                    display,
                    spec.claim_span,
                    &reserved,
                    &others,
                )
                .is_ok();
            if coherent {
                match libveridian::syscalls::device_claim(
                    libveridian::syscalls::device_claim_target(DEVICE_NS_PLATFORM as u64, 1),
                    spec.cnode_slot,
                    DISPLAY_CONSOLE_CLAIM_BASE,
                    CLAIM_ACCESS_EXCLUSIVE as u64,
                    spec.anchor_base,
                ) {
                    Ok(generation) if generation != 0 && generation <= u64::from(u32::MAX) => {
                        *claimed = 1;
                        env.device_count = 1;
                        env.corroborate(
                            0,
                            inventory,
                            resolved,
                            DEVICE_NS_PLATFORM as u8,
                            1,
                            DDENV_CLASS_DISPLAY,
                            CLAIM_ACCESS_EXCLUSIVE as u8,
                            DISPLAY_CONSOLE_CLAIM_BASE as u16,
                            generation as u32,
                        );
                        let rw = CAP_RIGHT_READ | CAP_RIGHT_WRITE;
                        for (source, dest, rights, badge) in [
                            (21, DISPLAY_CONSOLE_UNTYPED_SLOT, rw | CAP_RIGHT_GRANT, 0),
                            (
                                CSPACE_IOPORT_SLOT,
                                DISPLAY_CONSOLE_VBE_IO_SLOT,
                                rw,
                                0x1ce | (0x1d1 << 16),
                            ),
                            (
                                CSPACE_IOPORT_SLOT,
                                DISPLAY_CONSOLE_KB_DATA_SLOT,
                                rw,
                                0x60 | (0x61 << 16),
                            ),
                            (
                                CSPACE_IOPORT_SLOT,
                                DISPLAY_CONSOLE_KB_CONTROL_SLOT,
                                rw,
                                0x64 | (0x65 << 16),
                            ),
                            (
                                CSPACE_INTERRUPT_SLOT,
                                DISPLAY_CONSOLE_KB_IRQ_SLOT,
                                rw,
                                1 | (1 << 16),
                            ),
                        ] {
                            if cnode_mint(source, spec.cnode_slot, dest, rights, badge) == u64::MAX
                            {
                                print("[loader] console graphics capability grant failed\n");
                                return false;
                            }
                        }
                        delivered = original;
                        print("[loader] console display/keyboard grant corroborated\n");
                        aqua_arena(spec);
                    }
                    Ok(_) => {
                        *claimed = 1;
                        return false;
                    }
                    Err(_) => {
                        print("[loader] console graphics unavailable: display claim refused\n")
                    }
                }
            } else {
                print("[loader] console graphics unavailable: display shape refused\n");
            }
        }
    }
    // The empty metadata page is also mapped: serial fallback never probes
    // an absent address. It stays readonly/NX and live in INFO_FRAME.
    if retype_frame_4k_from_into(spec.untyped_source, INFO_FRAME) == u64::MAX
        || frame_map(INFO_FRAME, SCRATCH, FRAME_MAP_WRITE) == u64::MAX
    {
        return false;
    }
    // SAFETY: this freshly mapped staging page is exclusive to init.
    unsafe {
        core::ptr::write_bytes(SCRATCH as *mut u8, 0, 4096);
        core::ptr::write(SCRATCH as *mut DisplayBootInfo, delivered);
    }
    frame_unmap(INFO_FRAME) != u64::MAX
        && vspace_map_frame(INFO_FRAME, vspace, DISPLAY_BOOT_INFO_VADDR, 0) != u64::MAX
}
