# Wave 47 integrated boot + Route A interactive validation

Date: 2026-12-13. Branch `solo-integration`, integrated HEAD
`b04c92fd7` (all 9 lanes merged + census flips), plus integrator
fix `61c3befe1` found by this boot (below). Profile: release,
QEMU 8.2.2 TCG (`-cpu max -machine q35 -m 256M -smp 1`), OVMF 4M.
Input: QEMU monitor `sendkey` (PS/2), output framebuffer
`screendump`. No serial input, no KVM claim.

Binaries (sha256, ESP `boot47-integrated-build/esp`):
- kernel.bin `0c16fd52eefc3224c388e0786226a9344e8563a3b2a7cbe673e8ea3629875f39`
- init.elf `37c22aa3c4fc95b3b250bbf56b5e6c5475095f1cdbd15f533f3eeef6ef2ee38a`

## Integration regression found and fixed (`61c3befe1`)

First integrated boot stopped at
`[init] KB driver: failed to build cspace root` after
`SYS_CNODE_COPY: source capability missing GRANT right`: Lane 7's
dedicated KB root copied in an IRQ cap that init had minted RW
(no GRANT) into its own root — copy requires GRANT on the source,
and minting RW|GRANT then copying would hand the driver GRANT.
Fix: mint the IRQ cap directly into the KB root
(`CSPACE_INTERRUPT_SLOT -> CPTR_KB_CSPACE_ROOT/KB_IRQ_SLOT`, RW,
badge IRQ1). Pin updated in `lane7_wave47_sec_pins`
(filtered r01a `lane7_wave47` 5/5; `check-cspace-slots.sh` PASS).

## Integrated boot (300 s timeout, exit 124 = still running)

Serial `boot47-integrated-build/logs/r02bi3ar2-smp1.log`,
4023 lines, sha256
`0dd8e0172504d1278cbec0b9273095c269f9b9fb5224d0a8de3d57e33de36903`.
Anchored markers: L311 `[KEYBOARD] User-space keyboard driver
thread online!`, L322 `[console-srv] TTY online`, L323
`[shell] online`, L340/L342 VFS server task spawned, L394
`[init-tx] sender online`. Zero `KERNEL PANIC`.

## Route A: two passing runs, same binaries

Sequence per run: wait `[shell] online` + `[init-tx] sender
online`, screendump, `echo veridian47x9`, screendump, `help`,
screendump, `ls`, screendump, `zzz`, screendump. Screendumps
visually verified: typed lines visible, nonce `veridian47x9`
printed, help listed (7 verbs), `ls` answered the conditional
notice (empty MockFs root — no directory-entry claim), `zzz`
answered `Unknown command: 'zzz'...`, prompt `veridian>`
returned after every command. Zero `KERNEL PANIC` both runs.

Run `boot47-integrated-routea1` (serial 1375 lines, sha256
`2739a754ece378e0c8b7af7c1c69cf120ff339ea32485e2915519039276d6745`;
anchored L309 KEYBOARD, L321 console TTY, L322 shell online,
L393 sender online):
- 01-before.ppm `82d296e3f8bb445cd861b193a79463000ff83fea7b1605916e9fb50d4f20c3c9`
- 02-echo.ppm `2fcdf9a413a90fb155a94b7de6ee44ee84c5c081d5dc5a52b2b27af3aad4348c`
- 03-help.ppm `c0a9ccacb4583c2437b6a68643a8275e285ad8be5277d3b03c86ccf6ea403a14`
- 04-ls.ppm `d3eaec67d429b2e630155246f73d4c9f6d623f6de5d35df5c288e2ef442e7306`
- 05-unknown.ppm `045896abc6aeb95aea354851aed363cc6d87876643c24ed950b4d409133ed257`

Run `boot47-integrated-routea2` (serial 1334 lines, sha256
`de7d99b02bff507f00926ad7c42ca50d4067b20d1e885bf6318e29165332d3ed`;
anchored L312 KEYBOARD, L324 console TTY, L325 shell online,
L394 sender online):
- 01-before.ppm `11c893a93f453cbf01c396abf7192be8d07f2f39d213afd493045410d5b592eb`
- 02-echo.ppm `d16b7b561aef022fc322c439f90970cc75110daa5896dbf84b7490e5fcc364dc`
- 03-help.ppm `0c0fb0d3eb1099cf2977a51ee6ab4a57ee15c7eecce3c4cd9496dbe3a24a5f59`
- 04-ls.ppm `9716dc202081c43909878a4475bc03675beb58cfd84a58cb87cdf8793613b691`
- 05-unknown.ppm `c50b0a1427e25b306a5addcae8fb02e36d75fc30ed891302a1a908fe77be371f`

Artifacts retained untracked: `boot47-integrated-build/`,
`boot47-integrated-routea1/`, `boot47-integrated-routea2/`
(serial logs + PPM screendumps + harness `routea.py`).

## Claim scope and residuals

INTERACTIVELY VALIDATED on the integrated line (Route A, TCG,
smp1, Variant 1 shell-interactivity), two passing runs on
identical binaries. Not claimed: VFS directory content, cat,
write/persistence, KVM, SMP, Linux guest.

Residual, material: intermittent boot fault-loop (repeated
`[#PF DEBUG] addr=0x50000000` flood, demand-paging validation)
still aborts a substantial fraction of attempts before/at shell
online — run 1 needed 4 attempts in its final loop (plus earlier
aborts), run 2 needed 2. Passing runs are clean, but boot
reliability is not yet demonstrated; root cause not isolated.
AI daemon serial flood after sender online also remains.
