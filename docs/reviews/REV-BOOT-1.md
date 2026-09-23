# REV-BOOT-1 — review of a-boot-corr (audit-boot-1 corrective)

Lane: **boot-rev-1** — adversarial + fidelity review of merged
**a-boot-corr** (`corr/boot-1`, corrective `eb00f5d0`, merge
`3a8535b0`, reviewed at merge HEAD `3a8535b0`) against
`docs/audits/AUDIT-REPORT-BOOT-1.md`. Review lane: findings are
reported, never fixed — the only edits are this lane's own
`r_boot_rev1` pins, this report, one `## U-ledger` row, and the
sidecar. Branch `review/boot-1`; base `hoplite/parion-f1e092d0` @
`3a8535b0`.

Verdict: **REVISE** — 0 critical / 0 major / 0 minor / 2 notes
(compact `0c/0M/0m/2n`).

## Census: `_start` ordering (the F-BOOT-1-1 discharge)

Every `boot_info` access in `_start`, in program order
(`main.rs:1269-1563`):

| site | line | mode at that point |
|------|------|---------------------|
| `BOOT_INFO = Some(&*(boot_info + DIRECT_MAP_OFFSET))` | `:1283-1285` | alias stored (direct-map VA) before any reader exists |
| `boot_info.is_valid()` | `:1295` | identity — pre-teardown ✓ |
| `boot_info.framebuffer` | `:1308` | identity — pre-teardown ✓ |
| `boot_info.memory_map.regions()` | `:1328` | identity — pre-teardown ✓ |
| `mm::init(boot_info)` | `:1352` | identity — pre-teardown; direct map goes live inside (`mod.rs:161`) |
| `add rsp`/`add rbp` higher-half conversion | `:1357-1365` | stack leaves the identity window before teardown |
| `run_phase11a_probe(boot_info)` → `acpi::probe` | `:1380` | identity — pre-teardown; its `boot_resource_hints` (`:1104`) reads the *alias* — direct map already live ✓ |
| `boot_info.initrd_start/initrd_size` | `:1446` | identity — pre-teardown ✓ |
| `boot_info.initramfs_start/initramfs_size` | `:1462`, `:1512` | **last identity-mode deref** `:1512` |
| `mm::finalize_identity_teardown();` | `:1553` | — every line after this never touches `boot_info` |
| `sched::scheduler::start()` + hlt loop | `:1556` | no `boot_info` refs on that path (grep census) |

Post-teardown `crate::BOOT_INFO` readers — `main.rs:1104`
(`boot_resource_hints`, reached only from the probe chain at `:1380`
under cfg `r02b-i1-logical-topology`), `cap/space.rs:1903`,
`cap/space.rs:8222` — all consume the direct-map alias published at
`:1283-1285`; none can run before `setup_direct_map` completes. The
cfg-gated `r02a1_observe_after_init_sipi(boot_info)` call at `:1402`
still uses the identity param — legal, the window dies at `:1553`.

Teardown-site census: `pdpt.entries[1] = 0` appears exactly once
(`mm/mod.rs:279`, inside `finalize_identity_teardown` `:266-291` under
`pte_present(entries[0])`, CR3 read `:286` → write `:287` pair
preserved). No second clear survives — the old in-init step-4.5's
`enable_direct_map` half stayed in `mm::init` (:181-200), so the
`fb` console rebind still happens under the live direct map, and the
`-1` unsafe fold (mm `mod` 3→2) is mechanical truth.

## Census: every `allocate_pages` in the bootloader

| site | bound | object |
|------|-------|--------|
| `main.rs:115` | `AllocateType::Address(phys)` per page | kernel-deposit claim `[0x200000, +len)` — per-page, pre-owned pages warn + stay reserved via the unconditional `PendingReservedSink::push` `:126-129` |
| `main.rs:156` | `MaxAddress(IDENTITY_WINDOW_MAX)` | initrd |
| `main.rs:180` | `MaxAddress(IDENTITY_WINDOW_MAX)` | initramfs |
| `main.rs:214` | `MaxAddress(IDENTITY_WINDOW_MAX)` | boot stack + underflow guard |
| `main.rs:240` | `MaxAddress(IDENTITY_WINDOW_MAX)` | `BootInfo` |
| `main.rs:254` | `MaxAddress(0xF_FFFF)` `BOOT_SERVICES_CODE` | HANDOFF_STUB — last direct alloc before `exit_boot_services`; owned + pending-reserved, unreachable by any later arm |
| `paging.rs:23-27` | `MaxAddress(IDENTITY_WINDOW_MAX)` | PT frames |

Zero `AnyPages` remain (grep census). `IDENTITY_WINDOW_MAX =
0xFFFF_FFFF` (`main.rs:57`), kernel-side mirror `IDENTITY_WINDOW_TOP =
1<<32` (`mm/address.rs`).

## Census: HANDOFF_STUB contract

- Stub bytes `main.rs:64-69`: `mov cr3, rcx` / `mov rsp, rdx` /
  `mov rdi, r8` / `jmp r9` — 13 bytes, terminates in an unconditional
  `jmp` (`0x41 0xFF 0xE1`): no fall-through is possible.
- Call site `main.rs:364-372`: `asm!("call {stub}", stub = in(reg)
  stub_phys, in("rcx") pml4, in("rdx") stack_top, in("r8") boot_info,
  in("r9") KERNEL_VIRT_BASE, options(noreturn))` — Win64 arg registers
  match the stub's reads one-for-one; the single `call` site is the
  only consumer; runs after `exit_boot_services` succeeded, so the
  stub page can't be reclaimed by firmware mid-call.
- The stub page is claimed `BOOT_SERVICES_CODE` (execution-capable —
  data-type pages get firmware NX), labeled `BootloaderReclaimable` in
  the handed map, and pending-reserved — belt-and-suspenders, neither
  alone relied upon.

## Evasion hunt (the corrective's own diff, grep census)

| class | result |
|-------|--------|
| `let _ =` on new error paths | none in `eb00f5d0` |
| `unwrap`/`expect` on firmware-controlled values | all `.expect` sites are alloc/map-protocol failures → `panic!` — fail-closed; `phys_slice` uses `checked_add(..).unwrap_or(u64::MAX)` (saturate-then-refuse, not a panic) |
| descriptor-derived arithmetic without `checked_*` | **one real hit — F-BOOT-REV-1-1** (fb contract multiply) |
| `as u32`/`as u16` on phys/firmware values | `width as u32`/`height as u32`/`stride as u32` at `main.rs:488-490` — fold of F-BOOT-REV-1-1; `file_size() as usize`, `entry_count as usize` are widening/no-op on x86_64 |
| `unsafe` blocks that lost SAFETY comments | none — every new unsafe (`main.rs:262` stub copy, `mod.rs:242/:267`, `vmm.rs:1090/:1106/:1111`, `pmm.rs:257`) carries one |
| cfg-gated arms bypassing the new gates | `IDENTITY_GATE_TOP` is `1<<32` iff `all(target_os="none", target_arch="x86_64")`, else `u64::MAX` (host fake-phys) — compile-time, cannot leak onto hardware |
| `.first()`/silent drops | `PendingReservedSink` 24-slot overflow drops silently — **harmless**: every pushed page is already claimed (non-`Usable` label) so the reservation is defense-in-depth, not load-bearing; ~7 pushes against 24 slots today |

## Recount

Mechanical recount of `kernel/src` on this tree (files / LoC-newlines /
`unsafe fn|{|impl` / `asm!` lines): **248 / 143,725 / 559 / 133** —
exactly the merge-published truth, reproduced in-pin by
`r42_6::recount` and this lane's `rev1_recount_mechanical`.

Hop (xvii) arithmetic: the *delta* `+209` net and the *carry*
`143,516 → 143,725` are exact (`numstat`: `mm/` +175 net — `address`
+6, `mod` +36, `pmm` +114, `vmm` +19 — plus `acpi` +10, `framebuffer`
+18, `main` +6; `−1` unsafe = mm `mod` 3→2 ✓). The narrative's
per-file cells do not sum — filed F-BOOT-REV-1-2.

## TCG evidence (`-m 4096` leg re-run)

Reproduced the fixed-tree leg live on this branch (debug build, ESP at
`/tmp/bootleg-esp`, `qemu-system-x86_64 -accel tcg -cpu max -machine
q35 -m 4096` + OVMF 4M + fat ESP, serial captured): `678/2228 kernel
deposit pages pre-owned` (deposit claim ran; count differs from the
sidecar's `677/2227` only because this kernel.bin is one page larger),
`Reserved ranges recorded: 15`, memory map shows `Usable` regions
`0x100000000-0x140000000` and `0x14003b000-0x180000000` (>4 GiB),
`[PMM] reservation self-test passed post->4GiB import (19 ranges)`,
`[VMM] Direct Physical Map: 6144 MiB mapped (1 PDPT entries)`,
`[MM] identity window above 1 GiB retired
(finalize_identity_teardown)`, scheduler + userspace threads run
afterwards — no post-teardown fault. The A leg (baseline `#PF` at
`RIP=0x140006A1B`) was not re-run — the pre-fix tree requires a second
full build; its mechanism is verified by code inspection (unbounded
`AnyPages` + inline `mov cr3` pre-fix) and the recorded RIP sits
inside the documented ≥4 GiB loader placement class.

## Findings

| id | severity | anchors | finding | fix direction |
|----|----------|---------|---------|----------------|
| F-BOOT-REV-1-1 | note | `bootloader/src/main.rs:479` (`stride_px * height as u64 * 4 > fb_size`), `:488-490` (`width/height/stride as u32` truncating stores); kernel mirror `kernel/src/framebuffer.rs:126-129` (`u64::from(stride) * u64::from(height) * u64::from(bpp) <= info.size`) | **The F-BOOT-1-7 contract bound is wrappable: GOP `resolution()`/`stride()` are firmware-controlled `usize` values; `stride_px * height * 4` is a bare u64 multiply that wraps for inputs like stride=height≥~2^31 (and the u32-space mirror `(2^32−1)²·4 ≈ 2^66` wraps on the kernel side too) — a hostile-mode report can make the product land small and pass both checks.** The `as u32` stores compound it: a >u32 `width`/`height` narrows silently after the `usize`-space `== 0`/`stride < width` checks ran on the untruncated values. Consequence is bounded — the kernel's framebuffer slice is still `size`-long and consumers are bounds-checked (out-of-range writes panic, not corrupt) — but the claimed `stride*height ≤ size` bound is unsound as written: it is a multiply, not a proof. | corrective owner — `checked_mul` chains (or division-form `stride <= size / (height*bpp)`) on both sides, and `u32::try_from` (or an explicit `<= u32::MAX` gate) before the truncating stores so >u32 geometry refuses instead of narrowing. |
| F-BOOT-REV-1-2 | note | `docs/ring0/R0_14_TCB_STATEMENT.md:156-159` — hop (xvii) claims "`main.rs` +24" (actual `kernel/src/main.rs` delta is **+6**; `bootloader/src/main.rs` is +135 net and uncounted in `kernel/src` totals either way) and attributes bootloader-side "`paging.rs` bounded PT frames" inside the `mm/` +175 line while `acpi` +10 and `framebuffer` +18 go unattributed (175+24+0 = 199 ≠ the correct +209); `TRACK-U-NATIVE-USERLAND.md` `a-boot-corr` row — "29 `r_boot_audit1` defect pins re-aimed" — mechanical count is **32** `Re-aim` markers across the 12 touched per-finding test bodies (24 asserts removed / 62 added; 17 tests both sides) | **Published recount prose drifts from mechanical truth.** Every pinned cell verifies exactly — 248/143,725/559/133, hop `+209`, `143,516→143,725`, `−1` unsafe (mm `mod` 3→2), `asm!` 133 — but the hop narrative's per-file attribution and the ledger row's re-aim count reproduce no mechanical number. Same class as the lane-cut recount drift past reviews filed; n-level because the errors are in prose, not in asserted cells. | architect/corrective owner — recount and restate the two cells: `main.rs` +6 (+ `acpi` +10, `framebuffer` +18, `mm/` +175 decomposition) and the re-aim count (32 markers, or state the convention it counts). |

## Per-fix verdicts

| audit fix | verdict | evidence |
|-----------|---------|----------|
| F-BOOT-1-1 (critical — identity teardown inside `mm::init` under the live identity window) | **VERIFIED** | `mm::finalize_identity_teardown()` `mm/mod.rs:266-291` is the sole teardown site (`entries[1..3]` clear appears once in the tree); called at `main.rs:1553` — after `add rsp`/`add rbp` (`:1357-1365`) and after the last identity `boot_info` deref (`:1512`, initramfs arm); the clearing semantics and CR3 read→write flush pair are byte-identical to the old step-4.5; `enable_direct_map` stayed behind at `mod.rs:181-200` so the console rebind still happens under the live map. `BOOT_INFO` alias published `:1283-1285` before any reader can exist; all three `crate::BOOT_INFO` consumer sites run only where the direct map is live. The `add rsp` conversion preceding teardown means the stack itself is never identity-dereferenced post-clear. Ordering pinned in-source by `r_boot_corr`'s call-sequence test and re-pinned here. |
| F-BOOT-1-2 (major — unbounded `AnyPages` + inline `mov cr3`) | **VERIFIED** | Seven `allocate_pages` sites censused — zero `AnyPages`: five bounded `MaxAddress(IDENTITY_WINDOW_MAX)` (initrd, initramfs, stack+guard, BootInfo, PT frames via `paging.rs`), one per-page `Address` claim (kernel deposit), one `MaxAddress(0xF_FFFF)` `BOOT_SERVICES_CODE` (the stub). The `mov cr3/rsp/rdi/jmp` switch is a 13-byte stub in the claimed page, called via fixed-register `asm!` — the loader image's own placement is now irrelevant to the switch. `noreturn` + terminal `jmp r9`: no fall-through path exists. |
| F-BOOT-1-3 (major — identity-mode derefs of ≥4 GiB managed phys) | **VERIFIED** | `phys_to_ptr` (`pmm.rs`) gates `DIRECT_MAP_READY \|\| phys >= IDENTITY_GATE_TOP` — `1<<32` on-target, `u64::MAX` off-target compile-time; `push_free` header writes and `setup_direct_map`'s `as_u64()` derefs all route through it; `import_above_identity_window` (`mod.rs:209-222`) runs strictly after `setup_direct_map` (`:161`) and before `set_direct_map_ready` (`:227`) — the identity window still covers the <4 GiB free-list walk while >4 GiB headers go through the direct map; `finalize_detector` runs inside `set_direct_map_ready` so the bitmap's `[span_base, span_end)` spans both phases; verify re-run fail-closed at `:217`. |
| F-BOOT-1-4 (minor — unclaimed 0x200000 deposit) | **VERIFIED** | `main.rs:113-129`: per-page `AllocateType::Address` claim (pre-owned pages warn, never silently overlap — a rejected page is owned and unreachable by later allocs) + unconditional `PendingReservedSink::push` of the whole span. TCG leg shows the mechanism live: `678/2228 kernel deposit pages pre-owned`. |
| F-BOOT-1-5 (minor — silent 256-entry map truncation) | **VERIFIED** | `main.rs:345-348` fails closed (`entry_count > MAX_MEMORY_MAP_ENTRIES` → panic with a marker); the cap itself is unchanged. |
| F-BOOT-1-6 (minor — no overlap check + fail-open verify) | **VERIFIED** | `pmm.rs` carries the `Usable`-overlap O(n²) assert at import time; `verify_reservations` panics at `mod.rs:144` (phase-1) and `:217` (post-phase-2) — fail-closed, not advisory. |
| F-BOOT-1-7 (minor — fb contract unvalidated) | **VERIFIED with F-BOOT-REV-1-1** | Both sides land the claimed checks: loader decodes `Bitmask` via `pixel_bitmask()`, refuses `BltOnly`, checks `fb_base != 0`, non-zero dims, `stride ≥ width`, `stride*height*4 ≤ size` (`main.rs:441-483`); kernel mirror asserts `bpp == 4`, `stride ≥ width`, `stride*height*bpp ≤ size` (`framebuffer.rs:123-131`). Residue: the multiply itself is wrappable and the `as u32` stores truncate unchecked — filed F-BOOT-REV-1-1. |
| F-BOOT-1-8 (minor — `file.read` count discarded) | **VERIFIED** | `load_file` `main.rs:385-419` uses `data.truncate(read)` and warns on short read — zero-tail impossible. Deliberate downgrade from the old hard `verify_eq` to warn-and-proceed is honest semantics: `Ok(read < size)` means the file was genuinely smaller than `FileInfo` advertised (media errors arrive as `Err`); the file is truncated to what exists rather than booting a tail of stale pages. Considered, not filed. |
| F-BOOT-1-9 (minor — `.first()` SFS-handle lottery) | **VERIFIED** | `load_file` iterates every handle returned by `get_handle_for_protocol` and matches `kernel.efi` by name (`main.rs:390-419`) — no positional lottery remains. |
| F-BOOT-1-10 (nit — magic-only handshake) | **VERIFIED-AT-CLAIMED-SHAPE (carried)** | Wire stays frozen (`check-abi-freeze.sh` PASS — no `repr(C)` change, per the disposition); `is_valid()` (`shared/src/boot_info.rs:185-210`) strengthened in-field: magic + `entry_count`/`reserved_count` caps + non-zero kernel size/stack + initrd/initramfs Option-pairing + fb geometry coherence. The version/length carry is correctly recorded as needing a §8 amendment cycle. |
| F-BOOT-1-11 (nit — `phys_slice` unbounded) | **VERIFIED** | `acpi/mod.rs:222-229`: `phys.checked_add(len).unwrap_or(u64::MAX)` then `end > direct_map_phys_extent()` → `AddressOverflow` — fail-closed, and every caller (`rsdp.rs:27/42/62/77`, `sdt.rs:80/86/100`) propagates the `Result` with `?`/`.ok()?`. Extent is the `gib_to_map`-rounded direct-map span published before the CR3 flush (`vmm.rs`). |
| F-BOOT-1-12 (nit — stride doc) | **VERIFIED** | `shared/src/boot_info.rs:102-104` now documents stride as "pixel elements per scan line" — the pixel reality matches both consumers. |
| 6 audit notes | **VERIFIED dispositioned** | Unchecked map arithmetic (benign direction), uefi-rs 0.33 exit protocol conformance, `paging.rs` residual caps/alias/NX, first-match RSDP + GOP lottery, `free=0`/DetectorOffline neighbor, 0x8000 map-consult + initrd slice-end + PMM↔RMRR — each dispositioned in the ledger row; the 1 MiB floor keeping `pdpt.entries[0]` intact (so `0x8000` survives teardown) verified consistent with the SMP conformant note. |
| Re-aimed `r_boot_audit1` pins | **VERIFIED equal-or-greater** | 17 tests both sides; diff shows only re-pointing (position asserts retained, negative containments added — e.g. the stub/bound census asserts on top of the old defect-presence greps); `Re-aim (a-boot-corr)` markers ×32. No pin weakened to `any()` — the position+family asserts survived verbatim. |
| Recount cells | **VERIFIED** | `r_mem_rev1`/`r42_2`/`r42_6` and the doc tails publish 248 / 143,725 / 559 / 133 — mechanically re-derived identical. Hop (xvii) delta and carry exact; per-file narrative filed F-BOOT-REV-1-2. |
| Evasion hunt | **1 hit** | F-BOOT-REV-1-1 (fb-contract multiply). All other named classes clean (table above). |
| TCG evidence | **VERIFIED (B leg re-run)** | `-m 4096` leg reproduced on this tree — the >4 GiB import, post-import verify, direct-map bring-up, and `finalize_identity_teardown` markers all fire verbatim; kernel reaches scheduler + userspace. A leg not re-run (needs a second full baseline build); mechanism verified by inspection. |

## Residuals carried forward (pre-existing, corrective-adjacent)

Recorded for the ledger — none introduced by this corrective:

- `PendingReservedSink` (24 slots) silently drops overflow — benign
  because every pushed page is already label-claimed; the audit's own
  disposition noted the map label does the load-bearing work.
- `data.truncate(read)` turns a short-read firmware lie into a warn +
  proceed where the old code refused outright — semantically correct
  (EOF genuinely shortens the file) but a fail-open regression in
  spirit on truncated initrd/initramfs; noted, not filed.
- The framebuffer contract check is multiply-based both sides —
  F-BOOT-REV-1-1 files the wrap class.
- The hop-narrative per-file cells and the ledger re-aim count —
  F-BOOT-REV-1-2 files the precision drift.

## Evidence record

- Host suite on `review/boot-1` @ `3a8535b0` pre-commit:
  `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml` → **3569 passed / 0 failed /
  19 ignored**. Expected fallout once `| boot-rev-1 |` lands at END:
  every predecessor `ledger_row_at_end` pin whose successor whitelist
  lacks `| boot-` (e.g. `r_arch_rev1`, `r_boot_audit1`,
  `r_boot_corr`) goes red — review-lane convention; recorded verbatim
  in the sidecar, predecessor files untouched.
- `tools/check-abi-freeze.sh` → PASS (F-BOOT-1-10 carried, wire frozen).
- TCG leg B re-run verbatim in this lane's session
  (`/tmp/bootleg-fixed-m4096.log` — serial tail in the sidecar).
- Mechanical recount: 248 / 143,725 / 559 / 133 (in-pin re-derive).
- Merge `3a8535b0` diff-numstat for hop (xvii): `acpi` +10/−0,
  `framebuffer` +20/−2, `main` +6/−0, `mm/address` +6/−0,
  `mm/mod` +72/−36, `mm/pmm` +161/−47, `mm/vmm` +28/−9 → +209 net.
