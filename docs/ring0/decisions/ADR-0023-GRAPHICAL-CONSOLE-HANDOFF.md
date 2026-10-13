# ADR-0023: Readonly display handoff and native graphical console

Ratified by the second architect under the user's implementation
directive, 2026-10-13. ABI-FREEZE-1.0 section 13 additive amendment.

## Frozen rows added

In `shared/src/boot_info.rs`, add constants DISPLAY_BOOT_INFO_VADDR,
DISPLAY_BOOT_INFO_MAGIC, DISPLAY_BOOT_INFO_VERSION,
DISPLAY_CONSOLE_UNTYPED_SLOT, DISPLAY_CONSOLE_VBE_IO_SLOT,
DISPLAY_CONSOLE_KB_DATA_SLOT, DISPLAY_CONSOLE_KB_CONTROL_SLOT,
DISPLAY_CONSOLE_KB_IRQ_SLOT, DISPLAY_CONSOLE_CLAIM_BASE and
DISPLAY_CONSOLE_FRAME_SLOT; add the repr(C) DisplayBootInfo structure
and DisplayBootInfo::absent, DisplayBootInfo::from_framebuffer and
DisplayBootInfo::framebuffer. Add this decision hash and section13 row.
BootInfo, FramebufferInfo, PixelFormat and every older frozen declaration
retain their fields, values and signatures. No syscall, feature, global
slot-layout or inventory wire changes.

## Metadata and authority

The kernel publishes a zero-filled, readonly/user/NX page at
0x0000_7FFF_FA00_0000 in init. Its 56-byte explicit integer wire contains
magic, address, size, version, present, width, height, stride,
bytes_per_pixel, pixel_format and reserved, with no uninitialized
padding or Rust enum representation. Version1 requires reserved=0;
pixel formats0/1 decode the existing Bgr/Rgb meanings. Missing firmware
framebuffer information produces a fully initialized absent handoff.
Metadata allocation or mapping failure uses the existing init-loader
unwind path. The page conveys information, never device authority.

Init checks firmware geometry/extent/overflow and resolves the existing
platform namespace1, device1 Display inventory record. Its original
one-page MMIO record remains the ownership anchor. Init requires the
matching physical base, bounded claim window and successful exclusive
DEVICE_CLAIM with a nonzero u32 generation before any graphics grant.
The console's existing local claim span grows32..34 to32..44; reserved
RX TCB34 and the frozen service band96..102 remain disjoint. The display
claim occupies40..42 and its exact handle slot depends on the inventory's
optional IRQ. Init retains anchor899 and readonly metadata frame900.

The delegated foreign framebuffer Untyped21 goes to console35 with
READ/WRITE/GRANT. No RAM bootstrap untyped is substituted. Retyping the
first2MiB as IoMem43 and mapping it through SYS_VSPACE_MAP_FRAME still
passes the existing device ownership and cap checks. Slots36..38 receive
only video0x1ce..0x1d0, keyboard data0x60 and control0x64 IO rights;
slot39 receives only IRQ1. UART32/33 and RX TCB34 retain their roles.
Partial capability provisioning refuses console spawn and grants the
existing anchor/CNode unwind path its rollback credit. Missing or refused
display claims map an absent console handoff and retain serial service.

## Native backend and input

The ring3 console provider verifies Bochs DISPI ID0xb0c2..0xb0c5 before
mode mutation. It selects800x600x32, stride800 and zero bank/offsets,
requiring exact readback. Its1920000-byte raster fits the existing
2MiB delegated aperture. Failure restores the saved mode registers,
revokes the attempted frame and reports serial fallback. Global claim
mint budgets, binding capacity and MMIO declaration sizes do not grow.
Rendering is clipped to the admitted raster with a fixed92x25 terminal
buffer and the existing font. The kernel contains no new GUI/input loop.

The console workers enable exact per-TCB PS/2 ports and bind IRQ1 to the
existing notification with a distinct badge. Set1 decoding handles US
ASCII, shift/caps/control, releases, extended keys and Pause without
inventing characters. IRQ reception and opportunistic READ draining
serialize producers with a nonspinning atomic guard; no IPC/yield occurs
under that guard. The256-byte ring admits complete shortcut packets
atomically or reports refusal. Controller waits/drains are bounded.

F1 submits help; F2 submits run ls -l blk:; F3 submits ps --brief.
Each first submits Ctrl-U through the existing shell line discipline,
then the complete command. Shell/PM/VFS execute their existing native
operations; no separate process/filesystem model is introduced. Graphical
output begins after the console's startup wire tests, before their CLOSE,
and mirrors user WRITE/OUTPUT/READ traffic under the existing console
epoch/sender gates. Serial remains available. Backspace, Ctrl-U, Ctrl-L
and scrolling use the real shell output. Full ps retains its technical
budget report; --brief omits that footer for the graphical shortcut.

## Evidence boundary

Host tests execute the actual metadata, provisioning, mode, renderer,
keyboard and ring code with mapped-page, register and capability hooks.
Native evidence uses QEMU TCG/max/smp1/q35, real QMP PS/2 key events,
actual services/exit codes and unmodified VGA PNG captures. Pixel glyphs
are read back from those captures. This is a keyboard-driven graphical
terminal, not a window manager, mouse desktop, Unicode editor or claim
of general framebuffer/hardware support. US/ASCII and the named Bochs
backend are the current support boundary. Physical bootstrap allocation
remains finite as documented by U52.
