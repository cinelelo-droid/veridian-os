# Wave 47 Lane 6 task6 — Route A interactive shell validation

Date: 2026-12-13. Branch `orch47/lane6`, base `2cc32c8eb`.
Profile: QEMU 8.2.2 TCG (`-cpu max -machine q35 -m 256M -smp 1`),
OVMF 4M, ESP from boot47-out25 with rebuilt `kernel.bin` + `init.elf`.
Input: QEMU monitor `sendkey` (PS/2 IRQ1 -> kb driver -> shmem ->
console -> shell), output framebuffer `screendump`. No serial input.

Binaries (sha256):
- kernel.bin `bb6a32f5ce272246213d791e03163bedb2d0743941c5f1b2214b7af0a4d3d0be`
- init.elf `6103117e15b114a70c2b0687002a34dc8f29ab4de1023a28271a4e7cb9ce721a`

## Root causes fixed (ls wedge, in order found)

1. KB driver: initial `SYS_IRQ_ACK` (IOAPIC starts masked), drain up
   to 64 scancodes per wake (was one byte/wake).
2. Shell repaint erased the typed line (rewrote prompt + spaces).
3. `parse_ls`/`parse_cat`/lineedit/wire decode helpers lived in init
   `.text`, unmapped in the shell payload vspace: I-fetch #PF on `ls`.
   `#[inline(always)]` on the helpers the shell dispatch calls.
4. Shell stack: kernel auto-provisioned stack is one 4 KiB page;
   LineEditor (~2.5 KiB) + VFS buffers overflowed it. Explicit
   16 KiB shell stack (slots 2094..2098, VA 0x7FF0_0000_0000).
5. VFS server stack: `serve_wire_request` reserves a 0x82e8-byte
   frame; 4 KiB (and 32 KiB) stacks overflowed into the guard.
   Explicit 128 KiB server stack (slots 2200..2232,
   VA 0x7FF1_0000_0000).
6. Kernel IPC: SYS_RECV/SYS_REPLY_RECV resumed-pending woke the
   plain rendezvous sender if BlockedOnSend. A Delivered send
   already returned; the sender may be BlockedOnSend on its NEXT
   frame (multi-frame VFS request). Waking it stranded frame 2:
   server popped a Ready sender, refused, shell blocked on the
   reply forever. Resumed-pending paths now never wake a plain
   sender; a queued sender is woken only by the Received path
   that pops it. Pin updated in `lane6_wave47_reply_pins`.
7. R15 pinned to 0 in init/registry syscall wrappers (kernel reads
   R15 as IPC timeout; garbage could arm a spurious timeout).

## Evidence: two passing runs, same binaries

Sequence per run: wait `[shell] online` + `[init-tx] sender online`,
screendump, `echo veridian47x9`, screendump, `help`, screendump,
`ls`, screendump, `zzz` (unknown), screendump. Prompt returned
after every command in both runs; typed lines visible; echo nonce
printed; help listed; `ls` answered
`ls: VFS unavailable in this build (guest end-to-end is conditional).`
(empty MockFs root renders the conditional notice — the VFS
request/reply exchange completed and the prompt returned, but no
directory entry is claimed); `zzz` answered
`Unknown command: 'zzz'. Type 'help' for a list of commands.`
No KERNEL PANIC in either serial log.

Run boot47-out73 (serial 1355 lines,
sha256 `deafed916649389ea3b04bcaff22bb2330f5f9e8ea92064314febe4607d6b323`):
- 01-before.ppm `b0f33b2482d56e9d0c856b57b36768f3a5223d64a740218b6a9f878df66662de`
- 02-echo.ppm `8b7b906cc6372e906b9e6e5d4b856f9200ffa0063429f48e3522a341d9ac46d0`
- 03-help.ppm `6d71420df017839a193341ab3a1afd31b9c43bd6beb82ddd7269a529971936bf`
- 04-ls.ppm `4c8839f7c67e1eae37d6a9e4854e54665db927579c39af9716780dd57afe0bed`
- 05-unknown.ppm `4a17417a191294df5992364e857f71d428052b1960fbf6c251d1a46f877286a0`

Run boot47-out75 (serial 1380 lines,
sha256 `74ae69ce6ab056b39454ddef084e1765c06038b1dbaf4d5e4a0fe589368291d3`):
- 01-before.ppm `0477ca2c301bfb88952cff68af1e9039666c9fcaa3ac4f73b29d2883136c779f`
- 02-echo.ppm `7d338bc0eea4118ce41e672ade1f84f020f6fb0256fd40b9734491ceabd38d4f`
- 03-help.ppm `0c463bd78c0397761f3ff547950636e14a2a12314217b649a9f296a58437b78f`
- 04-ls.ppm `6c7ef20898218063c5e5a3e63a2c9af369a3f63bd3aeec2379c4754578dc8a2e`
- 05-unknown.ppm `3726f53eccf50c5c4d5b658dd6c40710341457e3b16492fc97df466c8baf1cf8`

Artifacts retained in the lane worktree under `boot47-out73/` and
`boot47-out75/` (serial.log + PPM screendumps, untracked).

## Claim scope

INTERACTIVELY VALIDATED (Route A, TCG, smp1, Variant 1
shell-interactivity): real PS/2 input drives echo/help/ls/unknown
with prompt return, two consecutive passing runs on the same
binaries. Not claimed: VFS directory listing content (empty
MockFs), cat, persistence, KVM, SMP.

Residuals: intermittent boot fault-loop / boot timeout still
observed on some attempts (out74 timed out between the two
passing runs); AI daemon serial flood after sender online;
kernel auto-provisioned 4 KiB stack remains a trap for other
threads (explicit stacks are per-thread workarounds).

## Tests

- `tools/check-cspace-slots.sh` PASS.
- r01a filtered `shell_filecmds` 62/62; `lane6_wave47` 6/6
  (pin updated for the never-wake-plain-sender invariant).
- veridian-vfs-core 1430/1430 (+1 doctest).
- Kernel + init release builds clean (offline, pinned toolchain).
