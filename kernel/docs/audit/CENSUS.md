# VeridianOS Master Repository Audit — File Census (Phase 0)

- **Total Rows (deduplicated by content):** 1632
- **Total Unique File Paths:** 1577
- **Divergent Paths Across Trees:** 43
- **Total LOC (sum of unique entries):** 404,256

## Heat Legend
- `uns`: unsafe blocks / keywords
- `unw`: .unwrap()
- `exp`: .expect()
- `pan`: panic!()
- `ass`: assert!(), assert_eq!(), assert_ne!()
- `todo`: todo!(), unimplemented!()
- `smut`: static mut
- `fgt`: mem::forget()
- `trn`: transmute()
- `ptr`: ptr::read / ptr::write (non-volatile)
- `vol`: ptr::read_volatile / ptr::write_volatile
- `atm`: atomic operations / types (fetch_*, Atomic*)
- `drp`: mem::drop / drop()

## Census Table

| # | Path | SHA-256 | Lines | Trees | Heat | Audited | Verdict | Findings |
|---|------|---------|-------|-------|------|---------|---------|----------|
| 1 | `kernel/src/arch/x86_64/bootstrap_deadline.rs` | `22788d7a665421b4...` | 327 | phase6, hardening-A, hardening-B | uns:3 | yes | CLEAN | 2026-09-04 / S1 |
| 2 | `kernel/src/arch/x86_64/bootstrap_slot.rs` | `708fe05f6b1a5140...` | 1108 | phase6, hardening-A, hardening-B | uns:4 unw:1 pan:1 ass:2 atm:15 | yes | CLEAN | 2026-09-04 / S1 |
| 3 | `kernel/src/arch/x86_64/context.rs` | `0a0511eb329dd6da...` | 424 | phase6, hardening-A, hardening-B | uns:19 | yes | CLEAN | 2026-09-04 / S1 |
| 4 | `kernel/src/arch/x86_64/gdt.rs` | `1e5ffeb7647689b9...` | 280 | phase6, hardening-A, hardening-B | uns:1 smut:1 | yes | CLEAN | 2026-09-04 / S1 |
| 5 | `kernel/src/arch/x86_64/hpet_temp_enable.rs` | `5563e8fdcd81fd28...` | 818 | phase6, hardening-A, hardening-B | unw:1 exp:2 ass:3 | yes | CLEAN | 2026-09-04 / S1 |
| 6 | `kernel/src/arch/x86_64/hypervisor/backend.rs` | `7b2afa95db0ed361...` | 156 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 / S1 |
| 7 | `kernel/src/arch/x86_64/hypervisor/cpu.rs` | `dda3b5ba4c37b94f...` | 47 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 / S1 |
| 8 | `kernel/src/arch/x86_64/hypervisor/mod.rs` | `318337911e2990d0...` | 152 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 / S1 |
| 9 | `kernel/src/arch/x86_64/idt.rs` | `84e9b52472e852f1...` | 336 | phase6, hardening-A, hardening-B | uns:9 smut:1 | yes | CLEAN | 2026-09-04 / S1 |
| 10 | `kernel/src/arch/x86_64/interrupts.rs [hardening-A]` | `4eef58edcae4eea2...` | 624 | hardening-A | uns:16 | yes | FINDINGS | 2026-09-04 / S1 |
| 11 | `kernel/src/arch/x86_64/interrupts.rs [hardening-B]` | `5f7aa60c0c5db446...` | 638 | hardening-B | uns:16 | yes | FINDINGS | 2026-09-04 / S1 |
| 12 | `kernel/src/arch/x86_64/interrupts.rs [phase6]` | `c1560851acbfea3c...` | 606 | phase6 | uns:15 | yes | FINDINGS | 2026-09-04 / S1 |
| 13 | `kernel/src/arch/x86_64/ioapic.rs` | `876e319dcb299b57...` | 79 | phase6, hardening-A, hardening-B | uns:7 | yes | FINDINGS | 2026-09-04 / S1 |
| 14 | `kernel/src/arch/x86_64/mod.rs` | `608fc85a36502bd8...` | 241 | phase6, hardening-A, hardening-B | uns:12 | yes | CLEAN | 2026-09-04 / S1 |
| 15 | `kernel/src/arch/x86_64/pic.rs` | `f3e2dd141a9f8d7a...` | 27 | phase6, hardening-A, hardening-B | uns:3 | yes | CLEAN | 2026-09-04 / S1 |
| 16 | `kernel/src/arch/x86_64/pre_if_hpet.rs` | `7bdbc0328f50bc98...` | 1565 | phase6, hardening-A, hardening-B | uns:7 vol:2 atm:3 | yes | CLEAN | 2026-09-04 / S1 |
| 17 | `kernel/src/arch/x86_64/pre_if_pm_timer.rs` | `1594f774a6f620c7...` | 678 | phase6, hardening-A, hardening-B | uns:3 vol:1 atm:3 | yes | CLEAN | 2026-09-04 / S1 |
| 18 | `kernel/src/arch/x86_64/smp.rs [hardening-A, hardening-B]` | `0c0a8cebac7ca438...` | 2445 | hardening-A, hardening-B | uns:58 exp:29 pan:9 ass:2 atm:44 | yes | CLEAN | 2026-09-04 / S1 |
| 19 | `kernel/src/arch/x86_64/smp.rs [phase6]` | `680a26111f028719...` | 2391 | phase6 | uns:58 exp:29 pan:9 atm:44 | yes | CLEAN | 2026-09-04 / S1 |
| 20 | `kernel/src/arch/x86_64/smp_bootstrap_model.rs` | `b9d4d36e1b0ce6b6...` | 1178 | phase6, hardening-A, hardening-B | exp:3 | yes | CLEAN | 2026-09-04 / S1 |
| 21 | `kernel/src/arch/x86_64/svm.rs [phase6]` | `52baec1826761c13...` | 3596 | phase6 | uns:47 unw:2 exp:2 smut:1 ptr:1 drp:1 | yes | FINDINGS | 2026-09-04 / S1 |
| 22 | `kernel/src/arch/x86_64/svm.rs [hardening-A, hardening-B]` | `647f8d580c8b6546...` | 3664 | hardening-A, hardening-B | uns:47 unw:2 exp:3 smut:1 ptr:1 drp:2 | yes | FINDINGS | 2026-09-04 / S1 |
| 23 | `kernel/src/arch/x86_64/syscall.rs [hardening-B]` | `bbd2c42c388f0d68...` | 706 | hardening-B | uns:13 smut:1 drp:24 | yes | FINDINGS | 2026-09-04 / S1 |
| 24 | `kernel/src/arch/x86_64/syscall.rs [phase6]` | `da3a6fe5a86203d8...` | 682 | phase6 | uns:13 smut:1 drp:24 | yes | FINDINGS | 2026-09-04 / S1 |
| 25 | `kernel/src/arch/x86_64/syscall.rs [hardening-A]` | `efc99e41e2c7b07a...` | 696 | hardening-A | uns:13 smut:1 drp:24 | yes | FINDINGS | 2026-09-04 / S1 |
| 26 | `kernel/src/arch/x86_64/timer.rs` | `223a68079b4d4614...` | 110 | phase6, hardening-A, hardening-B | uns:4 atm:4 | yes | CLEAN | 2026-09-04 / S1 |
| 27 | `kernel/src/arch/x86_64/tsc_hpet_calibration.rs` | `b26f7747e20ffa70...` | 755 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 / S1 |
| 28 | `kernel/src/arch/x86_64/tss.rs` | `f481454fb8ed2e86...` | 147 | phase6, hardening-A, hardening-B | uns:5 smut:3 | yes | CLEAN | 2026-09-04 / S1 |
| 29 | `kernel/src/arch/x86_64/vmx.rs [hardening-A, hardening-B]` | `0d9498be09390b3d...` | 3797 | hardening-A, hardening-B | uns:109 exp:4 pan:1 smut:2 fgt:1 atm:60 drp:4 | yes | CLEAN | 2026-09-04 / S1 |
| 30 | `kernel/src/arch/x86_64/vmx.rs [phase6]` | `77b38f5ea86f302c...` | 3695 | phase6 | uns:108 exp:1 pan:1 smut:2 atm:60 drp:2 | yes | CLEAN | 2026-09-04 / S1 |
| 31 | `kernel/src/mm/address.rs [hardening-B]` | `0ee855f093cdbfdf...` | 370 | hardening-B | clean | yes | CLEAN | 2026-09-04 / S1 |
| 32 | `kernel/src/mm/address.rs [phase6, hardening-A]` | `e28eb8d5fe88cfa6...` | 313 | phase6, hardening-A | clean | yes | CLEAN | 2026-09-04 / S1 |
| 33 | `kernel/src/mm/frame.rs` | `47eaa64215e7a514...` | 150 | phase6, hardening-A, hardening-B | uns:2 ass:1 | yes | CLEAN | 2026-09-04 / S1 |
| 34 | `kernel/src/mm/mod.rs [phase6]` | `103513cceb7f76c7...` | 264 | phase6 | uns:2 exp:2 | yes | CLEAN | 2026-09-04 / S1 |
| 35 | `kernel/src/mm/mod.rs [hardening-A, hardening-B]` | `f8b61d9199f03cfe...` | 268 | hardening-A, hardening-B | uns:2 exp:5 | yes | CLEAN | 2026-09-04 / S1 |
| 36 | `kernel/src/mm/pmm.rs` | `bb3597b9e67645da...` | 680 | phase6, hardening-A, hardening-B | uns:11 exp:3 ass:4 atm:3 | yes | CLEAN | 2026-09-04 / S1 |
| 37 | `kernel/src/mm/tlb.rs [hardening-B]` | `521d1ba7da8f73aa...` | 830 | hardening-B | uns:20 exp:17 pan:3 ass:18 atm:87 drp:1 | yes | CLEAN | 2026-09-04 / S1 |
| 38 | `kernel/src/mm/tlb.rs [hardening-A]` | `56be316e62d2c4ad...` | 824 | hardening-A | uns:20 exp:17 pan:3 ass:18 atm:87 drp:1 | yes | CLEAN | 2026-09-04 / S1 |
| 39 | `kernel/src/mm/tlb.rs [phase6]` | `f07c1056df782763...` | 822 | phase6 | uns:20 exp:12 pan:3 ass:18 atm:87 drp:1 | yes | CLEAN | 2026-09-04 / S1 |
| 40 | `kernel/src/mm/tlb_protocol.rs` | `96703626e4037e83...` | 194 | phase6, hardening-A, hardening-B | exp:2 | yes | CLEAN | 2026-09-04 / S1 |
| 41 | `kernel/src/mm/tlb_targets.rs` | `6c08c4d89949090b...` | 56 | phase6, hardening-A, hardening-B | ass:2 | yes | CLEAN | 2026-09-04 / S1 |
| 42 | `kernel/src/mm/user_range.rs` | `9fdfb007e0a0e795...` | 24 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 / S1 |
| 43 | `kernel/src/mm/usercopy.rs [hardening-B]` | `284ce6935872ab4c...` | 243 | hardening-B | uns:3 | yes | FINDINGS | 2026-09-04 / S1 |
| 44 | `kernel/src/mm/usercopy.rs [phase6, hardening-A]` | `3cb560a49a0fa76d...` | 205 | phase6, hardening-A | uns:3 | yes | FINDINGS | 2026-09-04 / S1 |
| 45 | `kernel/src/mm/vmm.rs [hardening-A]` | `5e4d481e899b137f...` | 850 | hardening-A | uns:14 exp:8 pan:3 ass:3 smut:1 vol:2 | yes | FINDINGS | 2026-09-04 / S1 |
| 46 | `kernel/src/mm/vmm.rs [hardening-B]` | `b08a43c2bc6f9985...` | 936 | hardening-B | uns:14 exp:14 pan:3 ass:3 smut:1 vol:2 | yes | FINDINGS | 2026-09-04 / S1 |
| 47 | `kernel/src/mm/vmm.rs [phase6]` | `efcc198fad40679e...` | 837 | phase6 | uns:14 exp:6 pan:3 ass:3 smut:1 vol:2 | yes | FINDINGS | 2026-09-04 / S1 |
| 48 | `kernel/src/cap/capability.rs [phase6]` | `79ecdc48efc7e996...` | 274 | phase6 | clean | yes | CLEAN | CLEAN (axes A-G) |
| 49 | `kernel/src/cap/capability.rs [hardening-A, hardening-B]` | `e607f4374a024ddf...` | 333 | hardening-A, hardening-B | exp:1 ass:4 | yes | CLEAN | CLEAN (axes A-G) |
| 50 | `kernel/src/cap/cdt.rs [phase6]` | `56ad827dc22d220f...` | 261 | phase6 | clean | yes | CLEAN | CLEAN (axes A-G) |
| 51 | `kernel/src/cap/cdt.rs [hardening-A, hardening-B]` | `7a6969342d2f12d8...` | 297 | hardening-A, hardening-B | ass:4 | yes | CLEAN | CLEAN (axes A-G) |
| 52 | `kernel/src/cap/cnode.rs [phase6]` | `069aaac41cdbb35f...` | 204 | phase6 | drp:1 | yes | CLEAN | CLEAN (axes A-G) |
| 53 | `kernel/src/cap/cnode.rs [hardening-A, hardening-B]` | `cf7ea3b9b0c85825...` | 223 | hardening-A, hardening-B | ass:1 drp:1 | yes | CLEAN | CLEAN (axes A-G) |
| 54 | `kernel/src/cap/ipc_test.rs` | `73dc064229dc7ac5...` | 33 | phase6, hardening-A, hardening-B | atm:3 | yes | CLEAN | CLEAN (axes A-G) |
| 55 | `kernel/src/cap/mod.rs` | `c44bf019b8b87cab...` | 175 | phase6, hardening-A, hardening-B | unw:8 exp:1 ass:38 | yes | CLEAN | CLEAN (axes A-G) |
| 56 | `kernel/src/cap/space.rs [hardening-A]` | `7212a77b42975f42...` | 1339 | hardening-A | uns:2 exp:3 drp:1 | yes | CLEAN | FINDINGS |
| 57 | `kernel/src/cap/space.rs [hardening-B]` | `b44d31a9d2144e4f...` | 1367 | hardening-B | uns:2 exp:3 drp:1 | yes | CLEAN | FINDINGS |
| 58 | `kernel/src/cap/space.rs [phase6]` | `f4ee93c6a1f338b7...` | 1337 | phase6 | uns:2 exp:3 drp:1 | yes | CLEAN | FINDINGS |
| 59 | `kernel/src/cap/transfer_policy.rs` | `cf4a5297b165a992...` | 9 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | CLEAN (axes A-G) |
| 60 | `kernel/src/cap/untyped.rs [hardening-A, hardening-B]` | `8cf74ab7e13de6ea...` | 207 | hardening-A, hardening-B | ass:5 | yes | CLEAN | CLEAN (axes A-G) |
| 61 | `kernel/src/cap/untyped.rs [phase6]` | `fc4caa1da007efc4...` | 150 | phase6 | clean | yes | CLEAN | CLEAN (axes A-G) |
| 62 | `kernel/src/syscall/abi.rs` | `86275edef8b88a21...` | 128 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | CLEAN (axes A-G) |
| 63 | `kernel/src/syscall/helpers.rs [phase6, hardening-A]` | `027f6bda0dcc5e18...` | 423 | phase6, hardening-A | uns:4 | yes | CLEAN | CLEAN (axes A-G) |
| 64 | `kernel/src/syscall/helpers.rs [hardening-B]` | `3e0321c9cc6165f9...` | 423 | hardening-B | uns:4 | yes | CLEAN | CLEAN (axes A-G) |
| 65 | `kernel/src/syscall/mod.rs [phase6]` | `350cbb5ca21833b6...` | 3957 | phase6 | uns:28 unw:1 exp:9 ass:11 vol:14 drp:4 | yes | CLEAN | FINDINGS |
| 66 | `kernel/src/syscall/mod.rs [hardening-A]` | `c2aa6339b4f563e3...` | 3975 | hardening-A | uns:28 unw:1 exp:9 ass:11 vol:14 drp:4 | yes | CLEAN | FINDINGS |
| 67 | `kernel/src/syscall/mod.rs [hardening-B]` | `c8d01606f94e97dc...` | 4436 | hardening-B | uns:31 unw:1 exp:9 ass:11 vol:16 drp:4 | yes | CLEAN | FINDINGS |
| 68 | `kernel/src/syscall/r01b3_trace.rs` | `5bbf0899ae687614...` | 30 | phase6, hardening-A, hardening-B | atm:4 | yes | CLEAN | CLEAN (axes A-G) |
| 69 | `kernel/src/syscall/telemetry.rs` | `7087bd6a485aa247...` | 86 | phase6, hardening-A, hardening-B | uns:6 exp:1 smut:1 ptr:1 atm:13 | yes | CLEAN | CLEAN (axes A-G) |
| 70 | `bootloader/Cargo.toml` | `85ca94f1ab5de7af...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | 2026-09-04 / S1 |
| 71 | `bootloader/src/main.rs` | `123457fc3d1cae51...` | 355 | phase6, hardening-A, hardening-B | uns:11 unw:1 exp:9 ass:2 smut:1 | yes | CLEAN | 2026-09-04 / S1 |
| 72 | `bootloader/src/paging.rs` | `aa2382a87d2d0334...` | 112 | phase6, hardening-A, hardening-B | uns:10 exp:1 smut:3 | yes | CLEAN | 2026-09-04 / S1 |
| 73 | `init/.cargo/config.toml` | `3676d8ac8c15aa13...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | 2026-09-04 / S1 |
| 74 | `init/Cargo.toml` | `008c40c427a8696a...` | 13 | phase6, hardening-A, hardening-B | - | yes | CLEAN | 2026-09-04 / S1 |
| 75 | `init/linker.ld` | `7edcc90cd19b702c...` | 86 | phase6, hardening-A, hardening-B | - | yes | CLEAN | 2026-09-04 / S1 |
| 76 | `init/src/loader.rs` | `d6cb5e581acaa846...` | 549 | phase6, hardening-A, hardening-B | uns:8 | yes | FINDINGS | 2026-09-04 / S1 |
| 77 | `init/src/main.rs` | `37427aa70a068338...` | 5656 | phase6, hardening-A, hardening-B | uns:270 vol:16 atm:26 | yes | CLEAN | 2026-09-04 / S1 |
| 78 | `init/src/registry_srv.rs` | `f76c3840dd70b47a...` | 334 | phase6, hardening-A, hardening-B | uns:28 | yes | CLEAN | 2026-09-04 / S1 |
| 79 | `init/src/runtime.rs` | `a07ce7da8307b9e1...` | 546 | phase6, hardening-A, hardening-B | uns:40 | yes | CLEAN | 2026-09-04 / S1 |
| 80 | `init/src/tar.rs` | `f6564cf816fdbc6a...` | 87 | phase6, hardening-A, hardening-B | uns:1 | yes | CLEAN | 2026-09-04 / S1 |
| 81 | `kernel/src/loader/elf.rs [phase6]` | `306f644be9c12f12...` | 261 | phase6 | uns:5 unw:1 exp:1 pan:1 | yes | FINDINGS | 2026-09-04 / S1 |
| 82 | `kernel/src/loader/elf.rs [hardening-A]` | `75729c2338d0a251...` | 287 | hardening-A | uns:5 unw:1 exp:3 pan:1 | yes | FINDINGS | 2026-09-04 / S1 |
| 83 | `kernel/src/loader/elf.rs [hardening-B]` | `b15cd5ece556214e...` | 306 | hardening-B | uns:6 unw:1 exp:3 | yes | FINDINGS | 2026-09-04 / S1 |
| 84 | `kernel/src/loader/mod.rs [hardening-B]` | `00492478f10aa85c...` | 217 | hardening-B | uns:4 exp:14 | yes | FINDINGS | 2026-09-04 / S1 |
| 85 | `kernel/src/loader/mod.rs [hardening-A]` | `8019afe46bad6aea...` | 196 | hardening-A | uns:4 exp:7 | yes | FINDINGS | 2026-09-04 / S1 |
| 86 | `kernel/src/loader/mod.rs [phase6]` | `ed34961521d05bf2...` | 190 | phase6 | uns:4 exp:4 | yes | FINDINGS | 2026-09-04 / S1 |
| 87 | `kernel/src/virtio/boot_selftest.rs` | `2c32941cdbc42c86...` | 282 | phase6, hardening-A, hardening-B | atm:2 | yes | CLEAN | 2026-09-04 / S1 |
| 88 | `kernel/src/virtio/core/access.rs` | `5205ba24cf06fcd5...` | 125 | phase6, hardening-A, hardening-B | ass:5 | yes | CLEAN | 2026-09-04 / S1 |
| 89 | `kernel/src/virtio/core/address.rs` | `7115a496d78f4d0f...` | 238 | phase6, hardening-A, hardening-B | unw:6 ass:10 | yes | CLEAN | 2026-09-04 / S1 |
| 90 | `kernel/src/virtio/core/endian.rs` | `43e1467df9ac8aa0...` | 204 | phase6, hardening-A, hardening-B | ass:7 | yes | CLEAN | 2026-09-04 / S1 |
| 91 | `kernel/src/virtio/core/error.rs` | `13bdd4fb5060b763...` | 412 | phase6, hardening-A, hardening-B | unw:1 ass:1 | yes | CLEAN | 2026-09-04 / S1 |
| 92 | `kernel/src/virtio/core/features.rs` | `7fda1a90f84c9b6f...` | 781 | phase6, hardening-A, hardening-B | unw:37 ass:18 atm:3 | yes | CLEAN | 2026-09-04 / S1 |
| 93 | `kernel/src/virtio/core/memory.rs` | `131a74ca35d4ea0b...` | 135 | phase6, hardening-A, hardening-B | uns:1 atm:3 | yes | CLEAN | 2026-09-04 / S1 |
| 94 | `kernel/src/virtio/core/mod.rs` | `10a485f5f3e21eac...` | 157 | phase6, hardening-A, hardening-B | uns:2 unw:13 ass:6 | yes | CLEAN | 2026-09-04 / S1 |
| 95 | `kernel/src/virtio/core/notify.rs` | `8e850cebf2289bf2...` | 213 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 / S1 |
| 96 | `kernel/src/virtio/core/status.rs` | `da977ccfbb625673...` | 934 | phase6, hardening-A, hardening-B | unw:22 ass:28 atm:3 | yes | CLEAN | 2026-09-04 / S1 |
| 97 | `kernel/src/virtio/device/mod.rs` | `a02bb49a3b6cfaba...` | 31 | phase6, hardening-A, hardening-B | ass:4 | yes | CLEAN | 2026-09-04 / S1 |
| 98 | `kernel/src/virtio/device/queue_set.rs` | `00537b6706bbc400...` | 268 | phase6, hardening-A, hardening-B | unw:18 ass:11 | yes | CLEAN | 2026-09-04 / S1 |
| 99 | `kernel/src/virtio/handoff.rs [hardening-B]` | `3640e5af8893f664...` | 363 | hardening-B | clean | yes | CLEAN | 2026-09-04 / S1 |
| 100 | `kernel/src/virtio/handoff.rs [phase6, hardening-A]` | `f5bf135231ea5bfd...` | 355 | phase6, hardening-A | clean | yes | CLEAN | 2026-09-04 / S1 |
| 101 | `kernel/src/virtio/mod.rs` | `00db14a26e649047...` | 26 | phase6, hardening-A, hardening-B | atm:2 | yes | CLEAN | 2026-09-04 / S1 |
| 102 | `kernel/src/virtio/queue/chain.rs` | `3179042266800241...` | 1602 | phase6, hardening-A, hardening-B | uns:1 pan:2 | yes | CLEAN | 2026-09-04 / S1 |
| 103 | `kernel/src/virtio/queue/config.rs` | `36407663cee2d7c9...` | 96 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 / S1 |
| 104 | `kernel/src/virtio/queue/desc.rs` | `4dd7310b3c226843...` | 162 | phase6, hardening-A, hardening-B | unw:1 ass:6 | yes | CLEAN | 2026-09-04 / S1 |
| 105 | `kernel/src/virtio/queue/error.rs` | `b6ba47e05ff123d7...` | 238 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 / S1 |
| 106 | `kernel/src/virtio/queue/format.rs` | `cff1c17639521590...` | 130 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 / S1 |
| 107 | `kernel/src/virtio/queue/layout.rs` | `7991898878e96e68...` | 296 | phase6, hardening-A, hardening-B | unw:6 ass:10 | yes | CLEAN | 2026-09-04 / S1 |
| 108 | `kernel/src/virtio/queue/mod.rs` | `8a2a57d64d2be233...` | 122 | phase6, hardening-A, hardening-B | uns:1 ass:3 | yes | CLEAN | 2026-09-04 / S1 |
| 109 | `kernel/src/virtio/queue/packed/chain.rs` | `bb66a68ccdd615f1...` | 1951 | phase6, hardening-A, hardening-B | unw:2 drp:1 | yes | CLEAN | 2026-09-04 / S1 |
| 110 | `kernel/src/virtio/queue/packed/descriptor.rs` | `f63db9f79bee0ffa...` | 206 | phase6, hardening-A, hardening-B | unw:4 ass:17 | yes | CLEAN | 2026-09-04 / S1 |
| 111 | `kernel/src/virtio/queue/packed/event.rs` | `7202c08c400f3b92...` | 622 | phase6, hardening-A, hardening-B | unw:32 ass:23 | yes | CLEAN | 2026-09-04 / S1 |
| 112 | `kernel/src/virtio/queue/packed/flags.rs` | `d0bae9123ebde13f...` | 241 | phase6, hardening-A, hardening-B | unw:1 ass:17 | yes | CLEAN | 2026-09-04 / S1 |
| 113 | `kernel/src/virtio/queue/packed/layout.rs` | `9a5293dec8eed3ac...` | 500 | phase6, hardening-A, hardening-B | unw:5 ass:12 | yes | CLEAN | 2026-09-04 / S1 |
| 114 | `kernel/src/virtio/queue/packed/mod.rs` | `a16e61b7a8f26077...` | 68 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 / S1 |
| 115 | `kernel/src/virtio/queue/packed/notify.rs` | `524051816a2e0efa...` | 193 | phase6, hardening-A, hardening-B | unw:8 ass:10 | yes | CLEAN | 2026-09-04 / S1 |
| 116 | `kernel/src/virtio/queue/packed/position.rs` | `3c2c17df67b5704b...` | 408 | phase6, hardening-A, hardening-B | unw:10 ass:23 | yes | CLEAN | 2026-09-04 / S1 |
| 117 | `kernel/src/virtio/queue/packed/scratch.rs` | `c1f79a7c7ac149fb...` | 374 | phase6, hardening-A, hardening-B | ass:5 | yes | CLEAN | 2026-09-04 / S1 |
| 118 | `kernel/src/virtio/queue/packed/state.rs` | `fef1045481a496b7...` | 996 | phase6, hardening-A, hardening-B | unw:10 ass:16 | yes | CLEAN | 2026-09-04 / S1 |
| 119 | `kernel/src/virtio/queue/ring.rs` | `8c4db003ff5d770e...` | 1099 | phase6, hardening-A, hardening-B | ass:7 drp:1 | yes | CLEAN | 2026-09-04 / S1 |
| 120 | `kernel/src/virtio/queue/size.rs` | `3f6eb762b653a801...` | 142 | phase6, hardening-A, hardening-B | unw:3 ass:13 | yes | CLEAN | 2026-09-04 / S1 |
| 121 | `kernel/src/virtio/queue/state.rs` | `356ab0c21540000c...` | 564 | phase6, hardening-A, hardening-B | unw:40 ass:6 | yes | CLEAN | 2026-09-04 / S1 |
| 122 | `kernel/src/virtio/transport.rs [phase6, hardening-A]` | `0d5b58c4eaec35f7...` | 340 | phase6, hardening-A | uns:7 vol:7 | yes | FINDINGS | 2026-09-04 / S1 |
| 123 | `kernel/src/virtio/transport.rs [hardening-B]` | `dcc7ccc27047586d...` | 396 | hardening-B | uns:7 ass:4 vol:7 | yes | CLEAN | 2026-09-04 / S1 |
| 124 | `kernel/src/acpi/dmar.rs` | `341cddc750b13e3e...` | 272 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 125 | `kernel/src/acpi/fadt.rs` | `0b766f61ebe50141...` | 337 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 126 | `kernel/src/acpi/hpet.rs` | `8422e00631cffc3a...` | 246 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 127 | `kernel/src/acpi/ivrs.rs` | `c0c142bafb7c453d...` | 251 | phase6, hardening-A, hardening-B | clean | yes | FINDINGS | 2026-09-04 |
| 128 | `kernel/src/acpi/madt.rs` | `9968da2b5e37340e...` | 1137 | phase6, hardening-A, hardening-B | uns:3 unw:44 ass:54 | yes | CLEAN | 2026-09-04 |
| 129 | `kernel/src/acpi/mcfg.rs` | `1a2f4db90630223d...` | 95 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 130 | `kernel/src/acpi/mod.rs` | `edb44177c0286ee8...` | 239 | phase6, hardening-A, hardening-B | uns:2 | yes | CLEAN | 2026-09-04 |
| 131 | `kernel/src/acpi/rsdp.rs` | `f1fcb4521b352075...` | 85 | phase6, hardening-A, hardening-B | uns:4 | yes | CLEAN | 2026-09-04 |
| 132 | `kernel/src/acpi/sdt.rs` | `b0ea73b23bef7c83...` | 149 | phase6, hardening-A, hardening-B | uns:3 | yes | CLEAN | 2026-09-04 |
| 133 | `kernel/src/iommu/amd_encoding.rs` | `4701e8c8f6de643f...` | 204 | phase6, hardening-A, hardening-B | uns:2 | yes | CLEAN | 2026-09-04 |
| 134 | `kernel/src/iommu/amd_vi.rs [hardening-B]` | `6a32da618d52d1e5...` | 486 | hardening-B | uns:17 vol:15 | yes | CLEAN | 2026-09-04 |
| 135 | `kernel/src/iommu/amd_vi.rs [hardening-A]` | `a93c959b46d4f7a1...` | 470 | hardening-A | uns:17 vol:15 | yes | CLEAN | 2026-09-04 |
| 136 | `kernel/src/iommu/amd_vi.rs [phase6]` | `c8cf04861a77cded...` | 469 | phase6 | uns:17 vol:15 | yes | CLEAN | 2026-09-04 |
| 137 | `kernel/src/iommu/bounds.rs` | `6fb50215bc27eff2...` | 91 | hardening-B | uns:1 | yes | CLEAN | 2026-09-04 |
| 138 | `kernel/src/iommu/domain.rs` | `ece9922291fdb3f7...` | 114 | phase6, hardening-A, hardening-B | uns:1 | yes | CLEAN | 2026-09-04 |
| 139 | `kernel/src/iommu/fault.rs` | `b63b71da0d9a6b51...` | 32 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 140 | `kernel/src/iommu/intel_vtd.rs [hardening-A]` | `27ce47061dec9885...` | 576 | hardening-A | uns:15 exp:1 vol:17 | yes | FINDINGS | 2026-09-04 |
| 141 | `kernel/src/iommu/intel_vtd.rs [phase6]` | `6e122fd48b2b7049...` | 575 | phase6 | uns:15 vol:17 | yes | FINDINGS | 2026-09-04 |
| 142 | `kernel/src/iommu/intel_vtd.rs [hardening-B]` | `90b75d6ff19c8fc3...` | 592 | hardening-B | uns:15 exp:1 vol:17 | yes | FINDINGS | 2026-09-04 |
| 143 | `kernel/src/iommu/mod.rs [phase6, hardening-A]` | `066378e1a598344a...` | 1012 | phase6, hardening-A | uns:1 | yes | CLEAN | 2026-09-04 |
| 144 | `kernel/src/iommu/mod.rs [hardening-B]` | `3ae70fdb81cf6580...` | 1017 | hardening-B | uns:1 | yes | CLEAN | 2026-09-04 |
| 145 | `kernel/src/iommu/selftest.rs` | `2e9861a5486ab4d1...` | 215 | phase6, hardening-A, hardening-B | clean | yes | FINDINGS | 2026-09-04 |
| 146 | `kernel/src/iommu/tables.rs` | `590ad63af37476cb...` | 24 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 147 | `kernel/src/platform/adapters/acpi.rs` | `c9e33f9923aba805...` | 694 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 148 | `kernel/src/platform/adapters/acpi_pci_device_routing.rs` | `1ea1f3b773809012...` | 1642 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 149 | `kernel/src/platform/adapters/acpi_pci_dma.rs` | `2e7e3b7edc322ea7...` | 2170 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 150 | `kernel/src/platform/adapters/acpi_pci_msi.rs` | `eb1698c3eb341bde...` | 1245 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 151 | `kernel/src/platform/adapters/acpi_semantic.rs` | `12de4d8fc033858d...` | 2200 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 152 | `kernel/src/platform/adapters/address_space.rs` | `bacb748ca7c2df1e...` | 58 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 153 | `kernel/src/platform/adapters/composition.rs` | `98e7130fd89d1bf1...` | 1334 | phase6, hardening-A, hardening-B | unw:17 pan:4 ass:11 | yes | CLEAN | 2026-09-04 |
| 154 | `kernel/src/platform/adapters/contract.rs` | `e5b2f7bedaec7f5b...` | 110 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 155 | `kernel/src/platform/adapters/cursor.rs` | `3933c802a746d921...` | 175 | phase6, hardening-A, hardening-B | uns:1 ass:1 | yes | CLEAN | 2026-09-04 |
| 156 | `kernel/src/platform/adapters/demo.rs` | `9649bd400838d256...` | 123 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 157 | `kernel/src/platform/adapters/dtb.rs` | `2b65392daece7660...` | 1074 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 158 | `kernel/src/platform/adapters/dtb_pci_device_routing.rs` | `a5371f4cf2fb79e2...` | 522 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 159 | `kernel/src/platform/adapters/dtb_pci_dma.rs` | `a41960c4203c3c90...` | 1588 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 160 | `kernel/src/platform/adapters/dtb_pci_msi.rs` | `ba4537c9d8f5a8b0...` | 1297 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 161 | `kernel/src/platform/adapters/dtb_semantic.rs` | `fdf61ed5c9f49f51...` | 2692 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 162 | `kernel/src/platform/adapters/error.rs` | `92fa05e4821fefe4...` | 3006 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 163 | `kernel/src/platform/adapters/fragment.rs` | `6e4edda626e5c85e...` | 832 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 164 | `kernel/src/platform/adapters/input.rs` | `8dc89b184e27a370...` | 72 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 165 | `kernel/src/platform/adapters/merge.rs` | `4f7f32f148b4fbdf...` | 526 | phase6, hardening-A, hardening-B | unw:27 pan:3 ass:24 | yes | CLEAN | 2026-09-04 |
| 166 | `kernel/src/platform/adapters/mod.rs` | `d492fd7b7bf66d19...` | 202 | phase6, hardening-A, hardening-B | uns:1 | yes | CLEAN | 2026-09-04 |
| 167 | `kernel/src/platform/adapters/pci_config.rs` | `97c5ef64e042f047...` | 260 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 168 | `kernel/src/platform/adapters/pci_device_routing.rs` | `0384e5c93607e67e...` | 981 | phase6, hardening-A, hardening-B | unw:2 ass:5 | yes | CLEAN | 2026-09-04 |
| 169 | `kernel/src/platform/adapters/pci_dma.rs` | `13ee280e1c6e9595...` | 619 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 170 | `kernel/src/platform/adapters/pci_enumeration.rs` | `269236fb8625fb60...` | 2433 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 171 | `kernel/src/platform/adapters/pci_extended_capabilities.rs` | `bfd1e0274cfe6deb...` | 1130 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 172 | `kernel/src/platform/adapters/pci_msi.rs` | `d8c89631fa95115b...` | 796 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 173 | `kernel/src/platform/adapters/semantic.rs` | `36b22aaf26c73c8d...` | 973 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 174 | `kernel/src/platform/attributes.rs` | `a978eaa51b08c774...` | 348 | phase6, hardening-A, hardening-B | ass:6 | yes | CLEAN | 2026-09-04 |
| 175 | `kernel/src/platform/broker/authority.rs` | `909bd7ca39b099a8...` | 440 | phase6, hardening-A, hardening-B | uns:1 atm:3 | yes | CLEAN | 2026-09-04 |
| 176 | `kernel/src/platform/broker/broker.rs [phase6, hardening-A]` | `1d702f7c8f730b4c...` | 243 | phase6, hardening-A | unw:7 drp:1 | yes | CLEAN | 2026-09-04 |
| 177 | `kernel/src/platform/broker/broker.rs [hardening-B]` | `fd31e79bdb052dbe...` | 248 | hardening-B | unw:6 drp:1 | yes | CLEAN | 2026-09-04 |
| 178 | `kernel/src/platform/broker/error.rs [hardening-B]` | `2c823d5853f54a9f...` | 13 | hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 179 | `kernel/src/platform/broker/error.rs [phase6, hardening-A]` | `d5eed0cdb2f8eee5...` | 11 | phase6, hardening-A | clean | yes | CLEAN | 2026-09-04 |
| 180 | `kernel/src/platform/broker/lifecycle.rs` | `7fb74f50e1cd11a0...` | 27 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 181 | `kernel/src/platform/broker/mod.rs` | `d59a45b405e1a955...` | 44 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 182 | `kernel/src/platform/broker/registry.rs` | `0ac5663c8bef0847...` | 78 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 183 | `kernel/src/platform/broker/resource.rs` | `abf70abf6140371f...` | 21 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 184 | `kernel/src/platform/broker/session.rs` | `d4d272f053c7955a...` | 79 | phase6, hardening-A, hardening-B | pan:1 drp:1 | yes | CLEAN | 2026-09-04 |
| 185 | `kernel/src/platform/builder.rs` | `d0fa8ddb1c3fc6ef...` | 256 | phase6, hardening-A, hardening-B | unw:7 ass:3 | yes | CLEAN | 2026-09-04 |
| 186 | `kernel/src/platform/canonical.rs` | `af6ce7316a414ff9...` | 729 | phase6, hardening-A, hardening-B | unw:25 ass:18 | yes | CLEAN | 2026-09-04 |
| 187 | `kernel/src/platform/device_tree.rs` | `b8498cbdf405cac8...` | 418 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 188 | `kernel/src/platform/error.rs` | `0c029a9c6a0b277a...` | 195 | phase6, hardening-A, hardening-B | ass:2 | yes | CLEAN | 2026-09-04 |
| 189 | `kernel/src/platform/graph.rs` | `af2c406da9e699ab...` | 456 | phase6, hardening-A, hardening-B | uns:1 unw:8 ass:5 | yes | CLEAN | 2026-09-04 |
| 190 | `kernel/src/platform/id.rs` | `df3564a9500388a7...` | 223 | phase6, hardening-A, hardening-B | ass:14 | yes | CLEAN | 2026-09-04 |
| 191 | `kernel/src/platform/interrupt.rs` | `c7eecefaeb5b2ddb...` | 233 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 192 | `kernel/src/platform/iommu_wiring.rs` | `665402594de4a64c...` | 129 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 193 | `kernel/src/platform/memory.rs` | `872e5e674739f05e...` | 582 | phase6, hardening-A, hardening-B | unw:18 ass:38 | yes | CLEAN | 2026-09-04 |
| 194 | `kernel/src/platform/mod.rs` | `5880e2d186260264...` | 104 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 195 | `kernel/src/platform/node.rs` | `5f9ab32401eb21cf...` | 739 | phase6, hardening-A, hardening-B | ass:3 | yes | CLEAN | 2026-09-04 |
| 196 | `kernel/src/platform/provenance.rs` | `f730cb6d08373984...` | 134 | phase6, hardening-A, hardening-B | ass:2 | yes | CLEAN | 2026-09-04 |
| 197 | `kernel/src/platform/query.rs` | `908d65a577909d9d...` | 988 | phase6, hardening-A, hardening-B | unw:68 pan:1 ass:29 | yes | CLEAN | 2026-09-04 |
| 198 | `kernel/src/platform/relation.rs` | `4353e5e0ef1c240b...` | 412 | phase6, hardening-A, hardening-B | ass:14 | yes | CLEAN | 2026-09-04 |
| 199 | `kernel/src/platform/topology.rs` | `594303e2afdfa58e...` | 91 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 200 | `kernel/src/platform/validation.rs` | `3056b33c2407e8dd...` | 1321 | phase6, hardening-A, hardening-B | unw:66 exp:8 ass:35 | yes | CLEAN | 2026-09-04 |
| 201 | `kernel/src/platform/wiring.rs` | `111e0f776cb4179f...` | 379 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 202 | `kernel/src/component/canonical/binary.rs` | `a0a0c2fe6b7ddb86...` | 349 | phase6, hardening-A, hardening-B | uns:1 ass:1 | yes | CLEAN | 2026-09-04 |
| 203 | `kernel/src/component/canonical/binary_v2.rs` | `393daa81f1532cba...` | 148 | phase6, hardening-A, hardening-B | ass:1 | yes | CLEAN | 2026-09-04 |
| 204 | `kernel/src/component/canonical/binary_v3.rs` | `351db1ae1fe8aae2...` | 173 | phase6, hardening-A, hardening-B | ass:1 | yes | CLEAN | 2026-09-04 |
| 205 | `kernel/src/component/canonical/fingerprint.rs` | `b29b4e9a9679fb17...` | 95 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 206 | `kernel/src/component/canonical/fingerprint_v2.rs` | `1d3c11ece0787a35...` | 72 | phase6, hardening-A, hardening-B | ass:1 | yes | CLEAN | 2026-09-04 |
| 207 | `kernel/src/component/canonical/fingerprint_v3.rs` | `2307b7dc846451f0...` | 61 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 208 | `kernel/src/component/canonical/mod.rs` | `0827f4e7efe589f5...` | 343 | phase6, hardening-A, hardening-B | uns:1 | yes | CLEAN | 2026-09-04 |
| 209 | `kernel/src/component/canonical/tests.rs` | `2cd64c0ef09543b8...` | 420 | phase6, hardening-A, hardening-B | unw:35 pan:5 ass:72 | yes | CLEAN | 2026-09-04 |
| 210 | `kernel/src/component/canonical/v2.rs` | `bd5f159fd2abb92f...` | 240 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 211 | `kernel/src/component/canonical/v2_writer.rs` | `19709771c2f0504a...` | 186 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 212 | `kernel/src/component/canonical/v3.rs` | `4ca02714e98d42c5...` | 159 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 213 | `kernel/src/component/canonical/v3_writer.rs` | `f19b6d794529113e...` | 288 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 214 | `kernel/src/component/consumer.rs [hardening-A]` | `1e2cc39bcfab184c...` | 334 | hardening-A | pan:1 ass:11 atm:1 | yes | CLEAN | 2026-09-04 |
| 215 | `kernel/src/component/consumer.rs [phase6, hardening-B]` | `68b5b91f45499c61...` | 615 | phase6, hardening-B | unw:6 exp:2 pan:1 ass:25 atm:1 | yes | CLEAN | 2026-09-04 |
| 216 | `kernel/src/component/lifecycle/mod.rs` | `57336041cc82d78a...` | 354 | phase6, hardening-A, hardening-B | unw:3 ass:4 | yes | CLEAN | 2026-09-04 |
| 217 | `kernel/src/component/lifecycle/revision_delta.rs` | `3853038b3ced9f77...` | 1001 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 218 | `kernel/src/component/mod.rs` | `477399c745738c4b...` | 46 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 219 | `kernel/src/component/parse/error.rs` | `ccff5b7bf200a800...` | 287 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 220 | `kernel/src/component/parse/limits.rs` | `07eefd03a65b0b8a...` | 82 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 221 | `kernel/src/component/parse/mod.rs` | `a7a4a285e9e338f7...` | 45 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 222 | `kernel/src/component/parse/parser.rs` | `3abafcca09a36e08...` | 2625 | phase6, hardening-A, hardening-B | unw:12 ass:27 | yes | CLEAN | 2026-09-04 |
| 223 | `kernel/src/component/policy/mod.rs` | `0a5e7f3479dbe804...` | 205 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 224 | `kernel/src/component/types/architecture.rs` | `146c6c800ac52ae4...` | 88 | phase6, hardening-A, hardening-B | ass:10 | yes | CLEAN | 2026-09-04 |
| 225 | `kernel/src/component/types/backend.rs` | `cd6c373dc8de4479...` | 102 | phase6, hardening-A, hardening-B | unw:2 ass:9 | yes | CLEAN | 2026-09-04 |
| 226 | `kernel/src/component/types/capability.rs` | `9ab7be7e3d094890...` | 97 | phase6, hardening-A, hardening-B | ass:7 | yes | CLEAN | 2026-09-04 |
| 227 | `kernel/src/component/types/capability_request.rs` | `c1d6b0662353b534...` | 411 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 228 | `kernel/src/component/types/capability_request/tests.rs` | `5f0881217928eea4...` | 199 | phase6, hardening-A, hardening-B | unw:7 ass:40 | yes | CLEAN | 2026-09-04 |
| 229 | `kernel/src/component/types/component_model.rs` | `dc1451c4be759460...` | 496 | phase6, hardening-B | unw:12 exp:1 ass:27 | yes | CLEAN | 2026-09-04 |
| 230 | `kernel/src/component/types/dependency.rs` | `7de5a6cfd495db61...` | 77 | phase6, hardening-A, hardening-B | unw:3 ass:4 | yes | CLEAN | 2026-09-04 |
| 231 | `kernel/src/component/types/display_name.rs` | `0fd49fcfa46992b8...` | 223 | phase6, hardening-A, hardening-B | unw:1 exp:1 pan:12 ass:1 | yes | CLEAN | 2026-09-04 |
| 232 | `kernel/src/component/types/entrypoint.rs` | `47a75f9cd891144a...` | 391 | phase6, hardening-A, hardening-B | unw:2 exp:2 pan:7 ass:16 | yes | CLEAN | 2026-09-04 |
| 233 | `kernel/src/component/types/error.rs` | `61358ddac75b8bf5...` | 331 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 234 | `kernel/src/component/types/id.rs` | `a5cd7202ed4e88f4...` | 530 | phase6, hardening-A, hardening-B | unw:7 exp:2 pan:4 ass:26 | yes | CLEAN | 2026-09-04 |
| 235 | `kernel/src/component/types/limits.rs` | `0c10420648906832...` | 260 | phase6, hardening-A, hardening-B | unw:4 ass:10 | yes | CLEAN | 2026-09-04 |
| 236 | `kernel/src/component/types/mod.rs [hardening-A]` | `4e27598999624ccd...` | 102 | hardening-A | unw:2 ass:5 | yes | CLEAN | 2026-09-04 |
| 237 | `kernel/src/component/types/mod.rs [phase6, hardening-B]` | `dea1b16615de83ad...` | 109 | phase6, hardening-B | unw:2 ass:5 | yes | CLEAN | 2026-09-04 |
| 238 | `kernel/src/component/types/service_dependency.rs` | `c79582fb1d239371...` | 260 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 239 | `kernel/src/component/types/service_dependency/tests.rs` | `aa5be54298caf08e...` | 206 | phase6, hardening-A, hardening-B | unw:23 ass:39 | yes | CLEAN | 2026-09-04 |
| 240 | `kernel/src/component/types/source_manifest.rs` | `727e5d7296cf9ec6...` | 185 | phase6, hardening-A, hardening-B | unw:6 ass:4 | yes | CLEAN | 2026-09-04 |
| 241 | `kernel/src/component/types/source_manifest_v2.rs` | `fa1f3d6db92d1454...` | 242 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 242 | `kernel/src/component/types/source_manifest_v2/tests.rs` | `b6b67d8f0d9c5d8d...` | 274 | phase6, hardening-A, hardening-B | unw:31 ass:37 | yes | CLEAN | 2026-09-04 |
| 243 | `kernel/src/component/types/source_manifest_v3.rs` | `f10ca95c80f65b59...` | 147 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 244 | `kernel/src/component/types/source_manifest_v3/tests.rs` | `41e5fbcd98fbd6d3...` | 86 | phase6, hardening-A, hardening-B | unw:17 ass:7 | yes | CLEAN | 2026-09-04 |
| 245 | `kernel/src/component/types/version.rs` | `c2700b547cdfae60...` | 884 | phase6, hardening-A, hardening-B | unw:17 exp:1 pan:9 ass:42 | yes | CLEAN | 2026-09-04 |
| 246 | `kernel/src/component/update_assessment/assessment.rs` | `34c0245e300825f3...` | 83 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 247 | `kernel/src/component/update_assessment/binary_v1.rs` | `50e777f92010690b...` | 137 | phase6, hardening-A, hardening-B | ass:4 | yes | CLEAN | 2026-09-04 |
| 248 | `kernel/src/component/update_assessment/fingerprint_v1.rs` | `a92bf2c967a3e301...` | 74 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 249 | `kernel/src/component/update_assessment/mod.rs` | `9073d8c31b301cf3...` | 68 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 250 | `kernel/src/component/update_assessment/writer_v1.rs` | `e18281b083d8be87...` | 509 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 251 | `kernel/src/component/validate/capability_request.rs` | `33f11e0c877a69ab...` | 478 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 252 | `kernel/src/component/validate/capability_request/tests.rs` | `78e1a9d95a63f5bc...` | 312 | phase6, hardening-A, hardening-B | unw:12 ass:21 | yes | CLEAN | 2026-09-04 |
| 253 | `kernel/src/component/validate/manifest_v2.rs` | `6a3deef7cc680dd0...` | 321 | phase6, hardening-A, hardening-B | unw:27 ass:17 | yes | CLEAN | 2026-09-04 |
| 254 | `kernel/src/component/validate/manifest_v3.rs` | `605ac46dfdceddb9...` | 128 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 255 | `kernel/src/component/validate/manifest_v3/tests.rs` | `7f32ae27912f912f...` | 128 | phase6, hardening-A, hardening-B | unw:15 ass:12 | yes | CLEAN | 2026-09-04 |
| 256 | `kernel/src/component/validate/mod.rs` | `e80cd0443a699cb4...` | 45 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 257 | `kernel/src/component/validate/service_dependency.rs` | `3add86d77438c624...` | 250 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 258 | `kernel/src/component/validate/service_dependency/tests.rs` | `30fefe8eace8d7f5...` | 315 | phase6, hardening-A, hardening-B | unw:17 ass:32 | yes | CLEAN | 2026-09-04 |
| 259 | `kernel/src/component/validator.rs` | `68da4ab747b209ce...` | 547 | phase6, hardening-A, hardening-B | ass:35 | yes | CLEAN | 2026-09-04 |
| 260 | `kernel/src/object/kernel_object.rs [phase6, hardening-A]` | `8c545d7ceb739af9...` | 145 | phase6, hardening-A | atm:3 | yes | CLEAN | 2026-09-04 |
| 261 | `kernel/src/object/kernel_object.rs [hardening-B]` | `b9c84a0445cf4322...` | 148 | hardening-B | atm:3 | yes | CLEAN | 2026-09-04 |
| 262 | `kernel/src/object/mod.rs` | `f56c00a965e4b449...` | 5 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 263 | `kernel/src/ipc/endpoint.rs [phase6, hardening-A]` | `0bb720d8cfebd3bd...` | 343 | phase6, hardening-A | clean | yes | FINDINGS | 2026-09-04 |
| 264 | `kernel/src/ipc/endpoint.rs [hardening-B]` | `d56a6d64c25dc4d0...` | 500 | hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 265 | `kernel/src/ipc/message.rs` | `7967c310cae06ed6...` | 78 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 266 | `kernel/src/ipc/mod.rs` | `f4a8c0e82a602ddf...` | 12 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 267 | `kernel/src/ipc/notification.rs` | `5991812c2ecbf896...` | 154 | phase6, hardening-A, hardening-B | clean | yes | FINDINGS | 2026-09-04 |
| 268 | `kernel/src/sched/mod.rs [phase6, hardening-A]` | `1839958a218fef61...` | 78 | phase6, hardening-A | uns:1 ass:11 | yes | CLEAN | 2026-09-04 |
| 269 | `kernel/src/sched/mod.rs [hardening-B]` | `ccd6aa60cb0e9326...` | 107 | hardening-B | uns:1 exp:1 ass:14 | yes | CLEAN | 2026-09-04 |
| 270 | `kernel/src/sched/placement.rs` | `acd2cc8e3d747516...` | 506 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 271 | `kernel/src/sched/sc.rs` | `4fa956c7d3586421...` | 76 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | 2026-09-04 |
| 272 | `kernel/src/sched/scheduler.rs [hardening-A]` | `605181c9cdc7f5fe...` | 2868 | hardening-A | uns:20 unw:5 exp:11 ass:32 smut:2 atm:70 drp:29 | yes | FINDINGS | 2026-09-04 |
| 273 | `kernel/src/sched/scheduler.rs [hardening-B]` | `895263790d26f7d9...` | 2918 | hardening-B | uns:20 unw:5 exp:11 ass:32 smut:2 atm:70 drp:29 | yes | CLEAN | 2026-09-04 |
| 274 | `kernel/src/sched/scheduler.rs [phase6]` | `ece1761716313665...` | 2863 | phase6 | uns:20 unw:5 exp:11 ass:32 smut:2 atm:70 drp:29 | yes | FINDINGS | 2026-09-04 |
| 275 | `kernel/src/sched/tcb.rs [phase6, hardening-A]` | `6085becccc8eaee2...` | 408 | phase6, hardening-A | atm:5 | yes | FINDINGS | 2026-09-04 |
| 276 | `kernel/src/sched/tcb.rs [hardening-B]` | `6d0a553e07e9d628...` | 453 | hardening-B | atm:8 | yes | CLEAN | 2026-09-04 |
| 277 | `kernel/src/arch/mod.rs` | `b08a4bbee98e7d4e...` | 66 | phase6, hardening-A, hardening-B | uns:1 | yes | CLEAN | - |
| 278 | `kernel/src/font8x16.PROVENANCE.md` | `4a0543039fa33f36...` | 91 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 279 | `kernel/src/framebuffer.rs` | `c38f1d75ba73058d...` | 338 | phase6, hardening-A, hardening-B | uns:9 | yes | CLEAN | - |
| 280 | `kernel/src/guest_control/fuzz_harness.rs` | `4ad8a726ccf1dd32...` | 221 | phase6, hardening-A, hardening-B | ass:2 | yes | CLEAN | - |
| 281 | `kernel/src/guest_control/mod.rs` | `5374b205ced4a471...` | 20 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 282 | `kernel/src/guest_control/state.rs` | `b99c61a052165e17...` | 12010 | phase6, hardening-A, hardening-B | uns:1 unw:631 ass:380 | yes | CLEAN | - |
| 283 | `kernel/src/guest_control/wire-registry.toml` | `31e592e61b826311...` | 247 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 284 | `kernel/src/guest_control/wire.rs` | `d001b2f711b8bcd3...` | 4325 | phase6, hardening-A, hardening-B | unw:171 exp:2 ass:137 | yes | CLEAN | - |
| 285 | `kernel/src/main.rs [hardening-A, hardening-B]` | `3ed295df3eaf30d5...` | 1182 | hardening-A, hardening-B | uns:19 pan:9 ass:16 smut:5 | yes | CLEAN | - |
| 286 | `kernel/src/main.rs [phase6]` | `4b92584efb709120...` | 1177 | phase6 | uns:19 pan:8 ass:16 smut:5 | yes | CLEAN | - |
| 287 | `kernel/src/panic.rs` | `d26b5dc2789c28d3...` | 48 | phase6, hardening-A, hardening-B | uns:2 | yes | CLEAN | - |
| 288 | `kernel/src/pci/device.rs` | `a3b6680303be3698...` | 71 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 289 | `kernel/src/pci/ecam.rs [hardening-A, hardening-B]` | `7f3006482b80e74c...` | 246 | hardening-A, hardening-B | uns:2 exp:1 vol:2 | yes | CLEAN | - |
| 290 | `kernel/src/pci/ecam.rs [phase6]` | `87dc6d6c182705c8...` | 245 | phase6 | uns:2 vol:2 | yes | CLEAN | - |
| 291 | `kernel/src/pci/mod.rs` | `f51b75467618e0bc...` | 33 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 292 | `kernel/src/pci/topology.rs` | `9c4b1abb30bf6ef2...` | 159 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 293 | `kernel/src/serial.rs` | `13c29a07e45e19cb...` | 183 | phase6, hardening-A, hardening-B | uns:11 | yes | CLEAN | - |
| 294 | `kernel/src/test.rs` | `adf5c8b54590f43a...` | 3 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 295 | `kernel/tests/phase2-fuzz/Cargo.toml` | `a5c678d5997e4ac3...` | 12 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 296 | `kernel/tests/phase2-fuzz/fuzz/Cargo.toml` | `99b5c36cbe520fd3...` | 34 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 297 | `kernel/tests/phase2-fuzz/fuzz/fuzz_targets/broker_lifecycle_fuzz.rs` | `273fdd86decebaf5...` | 151 | phase6, hardening-A, hardening-B | unw:1 | yes | CLEAN | - |
| 298 | `kernel/tests/phase2-fuzz/fuzz/fuzz_targets/broker_provisioning_fuzz.rs` | `9fb9c778b4996294...` | 51 | phase6, hardening-A, hardening-B | unw:1 | yes | CLEAN | - |
| 299 | `kernel/tests/phase2-fuzz/fuzz/fuzz_targets/platform_manifest_fuzz.rs` | `716b714d04ecf393...` | 51 | phase6, hardening-A, hardening-B | unw:1 | yes | CLEAN | - |
| 300 | `kernel/tests/phase2-fuzz/src/lib.rs` | `720cb6af15344434...` | 71 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 301 | `kernel/tests/phase2-fuzz/src/platform/broker/mod.rs` | `d35566e60e79a53c...` | 39 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 302 | `kernel/tests/phase3-fuzz/Cargo.toml` | `c66387c1e82b4063...` | 14 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 303 | `kernel/tests/phase3-fuzz/fuzz/Cargo.toml` | `74f39d70ab8d3d02...` | 28 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 304 | `kernel/tests/phase3-fuzz/fuzz/fuzz_targets/dmar_ivrs_fuzz.rs` | `ac4b6a904ed32218...` | 53 | phase6, hardening-A, hardening-B | unw:1 | yes | CLEAN | - |
| 305 | `kernel/tests/phase3-fuzz/fuzz/fuzz_targets/domain_authority_fuzz.rs` | `bf8d2d99224868c2...` | 137 | phase6, hardening-A, hardening-B | ass:6 | yes | CLEAN | - |
| 306 | `kernel/tests/phase3-fuzz/src/lib.rs` | `e6c388c8a5098c27...` | 128 | phase6, hardening-A, hardening-B | uns:3 smut:2 | yes | CLEAN | - |
| 307 | `kernel/tests/phase4-fuzz/Cargo.toml` | `2d26538ac3410bf2...` | 11 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 308 | `kernel/tests/phase4-fuzz/fuzz/Cargo.toml` | `31eb6d0c12b7248d...` | 27 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 309 | `kernel/tests/phase4-fuzz/fuzz/fuzz_targets/virtio_queue_fuzz.rs` | `767c82e030dba6be...` | 45 | phase6, hardening-A, hardening-B | unw:4 | yes | CLEAN | - |
| 310 | `kernel/tests/phase4-fuzz/fuzz/fuzz_targets/virtio_transport_fuzz.rs` | `4c33c9940521e337...` | 48 | phase6, hardening-A, hardening-B | unw:2 | yes | CLEAN | - |
| 311 | `kernel/tests/phase4-fuzz/src/lib.rs` | `c20e37ed993f4871...` | 47 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 312 | `kernel/tests/phase5-component-manifest/Cargo.toml` | `e21ca235d55b0390...` | 16 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 313 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/arch_unknown_value.toml` | `1c21dbcbe5dba908...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 314 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/backend_unknown_value.toml` | `5dd9f8f5777e8fed...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 315 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/cap_access_unknown.toml` | `20453996844af12a...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 316 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/cap_arity_long.toml` | `d7a409061cae9c80...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 317 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/cap_arity_short.toml` | `ad2e5a7e804c7f6e...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 318 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/cap_array_mixed_types.toml` | `eded3714da29440d...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 319 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/cap_array_nested.toml` | `e54348d774bf57c9...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 320 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/cap_array_non_string.toml` | `591116f056057e98...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 321 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/cap_array_unclosed.toml` | `66c2926ede212f83...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 322 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/cap_array_unquoted.toml` | `6139ee81b9cd3b9e...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 323 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/cap_bad_case.toml` | `5a5f33cb51906d12...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 324 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/cap_class_unknown.toml` | `9b97825775afffd1...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 325 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/cap_colon_only.toml` | `692ec8d0908aec41...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 326 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/cap_compute_bad_class.toml` | `d5c4036fab2231e2...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 327 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/cap_device_bad_access.toml` | `c6c5f9f7e09d7d38...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 328 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/cap_device_bad_class.toml` | `85fa9f1945bb164d...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 329 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/cap_empty_string.toml` | `47ddf205c4b208ea...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 330 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/cap_filesystem_bad_access.toml` | `de4d4b46eaa6764a...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 331 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/cap_leading_colon.toml` | `5462bb475431432d...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 332 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/cap_network_bad_op.toml` | `2252f8edaf8d83d8...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 333 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/cap_network_bad_protocol.toml` | `4797a78edf98333c...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 334 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/cap_network_bad_scope.toml` | `c6634fc2a1e7200a...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 335 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/cap_qualifier_unknown.toml` | `ed8d766758fb6bf2...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 336 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/cap_service_bad_op.toml` | `1a9b56a908f082f9...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 337 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/cap_spaces_inside.toml` | `c47f52120ffbf7de...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 338 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/cap_trailing_colon.toml` | `9309caaca50399aa...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 339 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/cap_uppercase_qualifier.toml` | `9140d614edfc82d6...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 340 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/caps_over_32.toml` | `2d529e18aa81f188...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 341 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/display_97_bytes.toml` | `167b80d759ba4a55...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 342 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/display_empty_string.toml` | `31e2adcddfc53570...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 343 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/display_newline_escape.toml` | `918350b2a5d06155...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 344 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/duplicate_component_id.toml` | `35f0970c5dd63117...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 345 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/duplicate_entrypoint_table.toml` | `7aca91a74c44fde2...` | 11 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 346 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/empty_component_id.toml` | `1625258cc6550da3...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 347 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/empty_entrypoint_target.toml` | `9239db21fb06665b...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 348 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/encoding_bare_cr.toml` | `bdcf87375229429c...` | 2 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 349 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/encoding_bom_prefix.toml` | `b9cc5842afea8312...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 350 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/encoding_invalid_utf8.toml` | `d01511a7c7129f7f...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 351 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/encoding_nul_byte.toml` | `fd788d75cbbfa642...` | 2 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 352 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/encoding_utf16.toml` | `ea6629f3ae0f27b7...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 353 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/entrypoint_kind_unknown.toml` | `d0170b067efc8d96...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 354 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/entrypoint_linux_kind_native_backend.toml` | `8c0abd2ab6fb31a5...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 355 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/entrypoint_native_kind_linux_backend.toml` | `e925bd61245b9fee...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 356 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/id_empty_segment.toml` | `d4c68646771e3091...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 357 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/id_hyphen_start_segment.toml` | `68348fd7978d2160...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 358 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/id_leading_dot.toml` | `0fdc73d22c7d758e...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 359 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/id_overall_129.toml` | `d91dee4d2a67103c...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 360 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/id_segment_over_63.toml` | `334e253c524670b6...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 361 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/id_single_segment.toml` | `f06e88985b96728a...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 362 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/id_space_inside.toml` | `51edb6b61325e513...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 363 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/id_trailing_dot.toml` | `c8d7c1e730c2a64b...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 364 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/id_underscore_segment.toml` | `fe486be10058fcbc...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 365 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/id_uppercase.toml` | `dc00f9a795366216...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 366 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/limit_line_over_512.toml` | `1916f89e4d42daef...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 367 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/limit_source_over_16k.toml` | `41a2fdc8f94552c2...` | 48 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 368 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/missing_architecture.toml` | `721e2b28d6d52cd7...` | 7 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 369 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/missing_backend.toml` | `037e4d587eeeb9a6...` | 7 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 370 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/missing_component_id.toml` | `5497c47bb38cf52e...` | 7 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 371 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/missing_component_version.toml` | `54bed8708bcf4324...` | 7 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 372 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/missing_entrypoint_kind.toml` | `d09a90a1e9889978...` | 7 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 373 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/missing_entrypoint_table.toml` | `3e92a158e95bf625...` | 7 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 374 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/missing_entrypoint_target.toml` | `63204bf9949db2dd...` | 7 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 375 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/missing_manifest_version.toml` | `a3ee4d4eab73714a...` | 7 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 376 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/path_193_bytes.toml` | `ce163e81104cb269...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 377 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/prerelease_33_bytes.toml` | `c2321e25ada21be5...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 378 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/provided_empty_string.toml` | `49ae1aec5e66905f...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 379 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/provided_non_string.toml` | `4ef26a8a2d4fc181...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 380 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/provided_over_16.toml` | `8a81a397391b57ef...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 381 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/provided_uppercase.toml` | `a03a0a8a3139512e...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 382 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/provided_with_service_prefix.toml` | `7830c5827dd94fd7...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 383 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/required_empty_string.toml` | `acf2d8d2b6fd0478...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 384 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/required_missing_prefix.toml` | `b7ccf8a3b48b28d0...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 385 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/required_over_32.toml` | `1f46b352f301eb75...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 386 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/required_unknown_prefix.toml` | `08438ae7227edf3c...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 387 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/res_cpu_above_u32_max.toml` | `c8d12e265e97eff6...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 388 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/res_cpu_negative.toml` | `34e034755f53b7f6...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 389 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/res_cpu_string.toml` | `f325c0dd2091e7fd...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 390 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/res_cpu_zero.toml` | `5b4995f1ac4971a1...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 391 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/res_huge_integer.toml` | `78f55b23a31d2f06...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 392 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/res_memory_float.toml` | `d444d931bcf4b798...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 393 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/res_memory_negative.toml` | `fad5153bfbd3ebcc...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 394 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/res_memory_u64_overflow.toml` | `31dc091f5dcff278...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 395 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/res_memory_zero.toml` | `9df8768e648cbcaa...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 396 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/res_storage_u64_overflow.toml` | `1a012a157d3bbc8b...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 397 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/res_storage_zero.toml` | `60d4585f7a0409f5...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 398 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/symbol_65_bytes.toml` | `97bd1b67f114784e...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 399 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/syntax_bare_value.toml` | `09bdddf34f30d771...` | 2 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 400 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/syntax_comment_only.toml` | `703b6e99bb21925a...` | 1 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 401 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/syntax_double_equals.toml` | `e2e908cb7db59188...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 402 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/syntax_empty_file.toml` | `e3b0c44298fc1c14...` | 0 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 403 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/syntax_entrypoint_before_header_keys.toml` | `22fa029483771e88...` | 11 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 404 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/syntax_table_header_unclosed.toml` | `d883226b0e30c496...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 405 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/syntax_trailing_comma_caps.toml` | `8d2cca0a47054dd3...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 406 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/syntax_unclosed_string.toml` | `2c5734481b24dd34...` | 2 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 407 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/syntax_whitespace_only.toml` | `743b2cb5fa591d16...` | 2 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 408 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/unknown_entrypoint_key.toml` | `f54ff809faa4f2dc...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 409 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/unknown_root_key.toml` | `eea272285c63b101...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 410 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/ver_2_0.toml` | `53ccb888331ed5e8...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 411 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/ver_3_1.toml` | `29c300f8e7c30cb3...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 412 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/ver_4_0.toml` | `417d94b656408019...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 413 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/ver_bad_prerelease.toml` | `daa1dbd261f5e6fe...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 414 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/ver_component_overflow.toml` | `567188f0e7d65e63...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 415 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/ver_empty.toml` | `648f85294137e07f...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 416 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/ver_four_components.toml` | `770a04036b72a2e6...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 417 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/ver_letter_prefix.toml` | `99e3b01bae9ebefa...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 418 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/ver_non_string.toml` | `7147d00322e5f59d...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 419 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/ver_space_in.toml` | `a285443e2d762100...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 420 | `kernel/tests/phase5-component-manifest/corpus/cm7/invalid/ver_two_components.toml` | `7b412903264dbf93...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 421 | `kernel/tests/phase5-component-manifest/corpus/cm7/semantic_reject/sem_cap_exact_duplicate.toml` | `43544dd49776df2a...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 422 | `kernel/tests/phase5-component-manifest/corpus/cm7/semantic_reject/sem_compute_conflict.toml` | `441085c06e44c186...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 423 | `kernel/tests/phase5-component-manifest/corpus/cm7/semantic_reject/sem_device_conflict.toml` | `adff8d0d586221c5...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 424 | `kernel/tests/phase5-component-manifest/corpus/cm7/semantic_reject/sem_duplicate_provided.toml` | `570426cede9d65b8...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 425 | `kernel/tests/phase5-component-manifest/corpus/cm7/semantic_reject/sem_duplicate_required_dependency.toml` | `8aab6f52cbc603fe...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 426 | `kernel/tests/phase5-component-manifest/corpus/cm7/semantic_reject/sem_filesystem_conflict.toml` | `68177d5467b2ea90...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 427 | `kernel/tests/phase5-component-manifest/corpus/cm7/semantic_reject/sem_self_component_dependency.toml` | `1a8208e0e0eb80fd...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 428 | `kernel/tests/phase5-component-manifest/corpus/cm7/semantic_reject/sem_service_request_without_dependency.toml` | `614fb7f27224a71c...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 429 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/arch_aarch64.toml` | `ab426404626852d0...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 430 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/arch_independent.toml` | `da54bd5e6ff06482...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 431 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/backend_linux_guest.toml` | `c7cd7b190e74f888...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 432 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/boundary_component_id_128.toml` | `18d61c621c7b9211...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 433 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/boundary_display_96.toml` | `22a97c7232936c32...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 434 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/boundary_linux_path_192.toml` | `700e691766da555c...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 435 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/boundary_native_symbol_64.toml` | `b13f58fb2dd3ae8a...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 436 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/boundary_prerelease_32.toml` | `38559f20796fe9d2...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 437 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/boundary_service_id_128.toml` | `09b8919fe63cc50f...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 438 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_compute_dsp_shared.toml` | `a466331444affa34...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 439 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_compute_gpu_shared.toml` | `a920cab3be3c7283...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 440 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_compute_npu_shared.toml` | `8706f5639801de51...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 441 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_device_audioinput_shared.toml` | `76d2b880883e9826...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 442 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_device_audiooutput_shared.toml` | `09befe7859dd7aab...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 443 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_device_camera_shared.toml` | `8365fb00a848ed68...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 444 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_device_display_shared.toml` | `50db178e20afb51d...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 445 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_device_humaninput_shared.toml` | `7c3285eeab34aecd...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 446 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_device_removablestorage_shared.toml` | `55f4d0ba7bd7d0e2...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 447 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_filesystem_componentcache_readonly.toml` | `0690ca4858442cb1...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 448 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_filesystem_componentdata_readonly.toml` | `07ca78fafbb05a6a...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 449 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_filesystem_shareddata_readonly.toml` | `41ddc909ca2c61d1...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 450 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_filesystem_temporary_readonly.toml` | `097d9c2df71f524e...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 451 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_mixed_execution_profile.toml` | `1d71cc0641908355...` | 14 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 452 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_mixed_offline_profile.toml` | `7d9f63209b038fb2...` | 15 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 453 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_network_internet_tcp_connect.toml` | `10958d2c1efeb01b...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 454 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_network_internet_tcp_listen.toml` | `d60b0efd711fad71...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 455 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_network_internet_udp_connect.toml` | `af81ed7cc3abc00e...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 456 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_network_internet_udp_listen.toml` | `e9c8a0b37e3bbbfd...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 457 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_network_localnetwork_tcp_connect.toml` | `11d294e04108d216...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 458 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_network_localnetwork_tcp_listen.toml` | `66623f0760dfec6c...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 459 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_network_localnetwork_udp_connect.toml` | `3b7ed1060506866d...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 460 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_network_localnetwork_udp_listen.toml` | `9a3e3257dac677bc...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 461 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_network_loopback_tcp_connect.toml` | `25a34a22f4d2dc3a...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 462 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_network_loopback_tcp_listen.toml` | `e5eee8c1ae8d49cd...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 463 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_network_loopback_udp_connect.toml` | `37faf86f29b52530...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 464 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_network_loopback_udp_listen.toml` | `2b7d1b7987628843...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 465 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/cap_service_invoke_subscribe.toml` | `98fc104ffa3631f7...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 466 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/counts_caps_32.toml` | `58f1199c63c65cf6...` | 51 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 467 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/counts_provided_16.toml` | `83a6e0e8cb2718eb...` | 26 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 468 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/counts_required_32.toml` | `f1df4235685e8554...` | 42 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 469 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/deps_component_kind.toml` | `16ae22e4d3547062...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 470 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/deps_mixed_kinds.toml` | `402733d7e6cef16d...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 471 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/deps_service_kind.toml` | `0b45e698c4dc2145...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 472 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/display_utf8.toml` | `f2617ab1003fd0f8...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 473 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/limits_all_max.toml` | `8dcc11cc3d70c702...` | 11 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 474 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/limits_all_min.toml` | `2c64224522a18647...` | 11 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 475 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/limits_cpu_u32_max.toml` | `17521e20472c10dd...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 476 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/limits_memory_u64_max.toml` | `c4abca4e34f443b9...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 477 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/limits_storage_u64_max.toml` | `49f48fd18f6c6efd...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 478 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/pair01_after.toml` | `4f722d3bc1f182b8...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 479 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/pair01_before.toml` | `c4d83fc02e5fcc72...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 480 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/pair02_after.toml` | `ee8d8e06fc80fc0c...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 481 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/pair02_before.toml` | `3754d4c2e9508930...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 482 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/pair03_after.toml` | `0c2522d74c6f96b8...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 483 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/pair03_before.toml` | `f09ffb16a772a4a1...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 484 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/pair04_after.toml` | `18e47518e2fe6421...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 485 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/pair04_before.toml` | `b4fa8118097e5d5a...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 486 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/pair05_after.toml` | `63c933a3a59bca3e...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 487 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/pair05_before.toml` | `01d0fb05929c0820...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 488 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/pair06_after.toml` | `e56ccca3beba22cf...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 489 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/pair06_before.toml` | `4ea500a9039ebc43...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 490 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/pair07_after.toml` | `a92ca91ca699d57a...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 491 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/pair07_before.toml` | `23963a3a1bfac0ca...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 492 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/pair08_after.toml` | `2428ffb625a1184e...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 493 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/pair08_before.toml` | `992ff7e99846af46...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 494 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/pair09_after.toml` | `45e2e59f9aa53c32...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 495 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/pair09_before.toml` | `7fafccbe141a496a...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 496 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/pair10_after.toml` | `e95a70e3bdee95a9...` | 11 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 497 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/pair10_before.toml` | `f20a34e6cfb3adf3...` | 11 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 498 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/presentation_comments_blanks.toml` | `3bfb9c6511e3454c...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 499 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/presentation_crlf.toml` | `0ae54b3dc13172b9...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 500 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/presentation_multiline_caps.toml` | `b290e1e9e80f7e03...` | 13 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 501 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/presentation_no_final_newline.toml` | `f20236137e01afa8...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 502 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/version_component_max.toml` | `c31df2397dfa31b5...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 503 | `kernel/tests/phase5-component-manifest/corpus/cm7/valid/version_prerelease.toml` | `82ca695553e4d856...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 504 | `kernel/tests/phase5-component-manifest/corpus/invalid/array_of_tables.toml` | `9eb958ce28d49184...` | 2 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 505 | `kernel/tests/phase5-component-manifest/corpus/invalid/array_value.toml` | `d4a72183b370e2ff...` | 2 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 506 | `kernel/tests/phase5-component-manifest/corpus/invalid/backend_mismatch.toml` | `a8e19d80722e5e38...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 507 | `kernel/tests/phase5-component-manifest/corpus/invalid/bare_cr.toml` | `5f595e75f18f7c44...` | 2 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 508 | `kernel/tests/phase5-component-manifest/corpus/invalid/binary_int.toml` | `29fff738e82af99f...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 509 | `kernel/tests/phase5-component-manifest/corpus/invalid/boolean_value.toml` | `4c1873c8e1a468ee...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 510 | `kernel/tests/phase5-component-manifest/corpus/invalid/cpu_above_u32_max.toml` | `e59bd67d5658e723...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 511 | `kernel/tests/phase5-component-manifest/corpus/invalid/cpu_u64_max.toml` | `a2db9b9c112987d8...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 512 | `kernel/tests/phase5-component-manifest/corpus/invalid/cpu_u64_overflow.toml` | `cffd7c7c12ee0a93...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 513 | `kernel/tests/phase5-component-manifest/corpus/invalid/cpu_very_large_integer.toml` | `bcc63c56c2860922...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 514 | `kernel/tests/phase5-component-manifest/corpus/invalid/crcrlf.toml` | `3ea8626e568fce22...` | 2 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 515 | `kernel/tests/phase5-component-manifest/corpus/invalid/datetime.toml` | `6b58e840fd7c39df...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 516 | `kernel/tests/phase5-component-manifest/corpus/invalid/dependencies_field.toml` | `0ad4bdc16ea93a6b...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 517 | `kernel/tests/phase5-component-manifest/corpus/invalid/display_del.toml` | `c2628fc6bffd1adf...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 518 | `kernel/tests/phase5-component-manifest/corpus/invalid/display_empty.toml` | `bae74964a33d0f53...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 519 | `kernel/tests/phase5-component-manifest/corpus/invalid/display_newline.toml` | `2a883873972a83b6...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 520 | `kernel/tests/phase5-component-manifest/corpus/invalid/display_nul.toml` | `43b7c535598c995a...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 521 | `kernel/tests/phase5-component-manifest/corpus/invalid/display_oversized.toml` | `0bcf762e01731ae3...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 522 | `kernel/tests/phase5-component-manifest/corpus/invalid/display_u0085.toml` | `879a8345a257845e...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 523 | `kernel/tests/phase5-component-manifest/corpus/invalid/display_u061c.toml` | `1a5cc0cac9c13f71...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 524 | `kernel/tests/phase5-component-manifest/corpus/invalid/display_u200e.toml` | `3c000bbfe61b06ff...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 525 | `kernel/tests/phase5-component-manifest/corpus/invalid/display_u200f.toml` | `e53f52b2d9d878ae...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 526 | `kernel/tests/phase5-component-manifest/corpus/invalid/display_u2028.toml` | `1480cc9a4d25380c...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 527 | `kernel/tests/phase5-component-manifest/corpus/invalid/display_u2029.toml` | `d66daa17708ce67c...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 528 | `kernel/tests/phase5-component-manifest/corpus/invalid/display_u202a.toml` | `6fc58bb58c39cd6a...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 529 | `kernel/tests/phase5-component-manifest/corpus/invalid/display_u202e.toml` | `d5db06702baf30f1...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 530 | `kernel/tests/phase5-component-manifest/corpus/invalid/display_u2066.toml` | `70f25906ed5ab19f...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 531 | `kernel/tests/phase5-component-manifest/corpus/invalid/display_u2069.toml` | `a86a40b82d24b71a...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 532 | `kernel/tests/phase5-component-manifest/corpus/invalid/dotted_key.toml` | `4f0243c2f3990682...` | 2 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 533 | `kernel/tests/phase5-component-manifest/corpus/invalid/double_slash_path.toml` | `9dd35401806e09a1...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 534 | `kernel/tests/phase5-component-manifest/corpus/invalid/duplicate_architecture.toml` | `220760f7c9692fba...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 535 | `kernel/tests/phase5-component-manifest/corpus/invalid/duplicate_component_id.toml` | `bbfc28f4c6b9f9bc...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 536 | `kernel/tests/phase5-component-manifest/corpus/invalid/duplicate_component_version.toml` | `e9b2d642ab0be5da...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 537 | `kernel/tests/phase5-component-manifest/corpus/invalid/duplicate_cpu.toml` | `279fc9970fa4bcd3...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 538 | `kernel/tests/phase5-component-manifest/corpus/invalid/duplicate_display_name.toml` | `583d9f5f7dd25930...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 539 | `kernel/tests/phase5-component-manifest/corpus/invalid/duplicate_entrypoint_table.toml` | `8201f2e6d60ceafa...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 540 | `kernel/tests/phase5-component-manifest/corpus/invalid/duplicate_entrypoint_target.toml` | `42d968199ac84430...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 541 | `kernel/tests/phase5-component-manifest/corpus/invalid/duplicate_execution_backend.toml` | `f4b90eb9171c598d...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 542 | `kernel/tests/phase5-component-manifest/corpus/invalid/duplicate_kind.toml` | `5272f483e677d5be...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 543 | `kernel/tests/phase5-component-manifest/corpus/invalid/duplicate_manifest_version.toml` | `12919c8cef9fcc47...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 544 | `kernel/tests/phase5-component-manifest/corpus/invalid/duplicate_memory.toml` | `cd179c45c1bb1c3c...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 545 | `kernel/tests/phase5-component-manifest/corpus/invalid/duplicate_storage.toml` | `5a23c37788f4e11f...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 546 | `kernel/tests/phase5-component-manifest/corpus/invalid/empty_target.toml` | `664ba819df61963f...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 547 | `kernel/tests/phase5-component-manifest/corpus/invalid/escape_string.toml` | `ea2dc8af93ae6d01...` | 2 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 548 | `kernel/tests/phase5-component-manifest/corpus/invalid/exponent.toml` | `2f1db61de0567748...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 549 | `kernel/tests/phase5-component-manifest/corpus/invalid/float_value.toml` | `6bd9b7f2e0cd3550...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 550 | `kernel/tests/phase5-component-manifest/corpus/invalid/hex_int.toml` | `1ee67b236760d862...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 551 | `kernel/tests/phase5-component-manifest/corpus/invalid/inline_table.toml` | `435de7e00ccdcb60...` | 6 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 552 | `kernel/tests/phase5-component-manifest/corpus/invalid/invalid_component_id.toml` | `0af8662efbacbe7b...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 553 | `kernel/tests/phase5-component-manifest/corpus/invalid/invalid_component_version.toml` | `e0208f457e96f899...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 554 | `kernel/tests/phase5-component-manifest/corpus/invalid/invalid_manifest_version_format.toml` | `fac8087f531c876d...` | 1 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 555 | `kernel/tests/phase5-component-manifest/corpus/invalid/leading_zero.toml` | `8ba0d4f4b7404b67...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 556 | `kernel/tests/phase5-component-manifest/corpus/invalid/linux_backslash.toml` | `2fc63d7dac12669c...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 557 | `kernel/tests/phase5-component-manifest/corpus/invalid/linux_dot.toml` | `dfd620d144c8fde1...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 558 | `kernel/tests/phase5-component-manifest/corpus/invalid/linux_dotdot.toml` | `644ebc1a84dea948...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 559 | `kernel/tests/phase5-component-manifest/corpus/invalid/linux_native_mismatch.toml` | `16e10177d5b387aa...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 560 | `kernel/tests/phase5-component-manifest/corpus/invalid/linux_root_path.toml` | `033a07a1fc7275c8...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 561 | `kernel/tests/phase5-component-manifest/corpus/invalid/literal_string.toml` | `2a849eaaba37ac83...` | 1 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 562 | `kernel/tests/phase5-component-manifest/corpus/invalid/manifest_version_not_first.toml` | `cb1888f70b591052...` | 2 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 563 | `kernel/tests/phase5-component-manifest/corpus/invalid/missing_architecture.toml` | `e9eacaaa8c66a11c...` | 7 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 564 | `kernel/tests/phase5-component-manifest/corpus/invalid/missing_component_id.toml` | `6b52e758c15a6f28...` | 7 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 565 | `kernel/tests/phase5-component-manifest/corpus/invalid/missing_component_version.toml` | `4cde25767f14bbe1...` | 7 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 566 | `kernel/tests/phase5-component-manifest/corpus/invalid/missing_entrypoint_kind.toml` | `d80f192d250b80e9...` | 7 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 567 | `kernel/tests/phase5-component-manifest/corpus/invalid/missing_entrypoint_table.toml` | `10ab9147e0a6d9a9...` | 5 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 568 | `kernel/tests/phase5-component-manifest/corpus/invalid/missing_entrypoint_target.toml` | `f0290271d79e7b37...` | 7 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 569 | `kernel/tests/phase5-component-manifest/corpus/invalid/missing_execution_backend.toml` | `461a3dc6f4869718...` | 7 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 570 | `kernel/tests/phase5-component-manifest/corpus/invalid/missing_manifest_version.toml` | `ac037ab62882a587...` | 7 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 571 | `kernel/tests/phase5-component-manifest/corpus/invalid/multiline_basic_string.toml` | `e452edfdc7a45224...` | 4 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 572 | `kernel/tests/phase5-component-manifest/corpus/invalid/native_symbol_empty.toml` | `664ba819df61963f...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 573 | `kernel/tests/phase5-component-manifest/corpus/invalid/native_symbol_invalid_char.toml` | `a2c48819fbb363be...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 574 | `kernel/tests/phase5-component-manifest/corpus/invalid/native_symbol_oversized.toml` | `146c1483deac35c5...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 575 | `kernel/tests/phase5-component-manifest/corpus/invalid/negative_int.toml` | `91aea760406879ae...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 576 | `kernel/tests/phase5-component-manifest/corpus/invalid/octal_int.toml` | `04c5f935681c04fd...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 577 | `kernel/tests/phase5-component-manifest/corpus/invalid/path_traversal.toml` | `6f2222352906d8f1...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 578 | `kernel/tests/phase5-component-manifest/corpus/invalid/plus_prefix.toml` | `4efa03bf64b9d395...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 579 | `kernel/tests/phase5-component-manifest/corpus/invalid/quoted_dotted_key.toml` | `94f3c497489659e4...` | 2 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 580 | `kernel/tests/phase5-component-manifest/corpus/invalid/quoted_key.toml` | `0bf513471cb92ece...` | 2 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 581 | `kernel/tests/phase5-component-manifest/corpus/invalid/relative_path.toml` | `f202e0f3d8573f9f...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 582 | `kernel/tests/phase5-component-manifest/corpus/invalid/root_after_entrypoint.toml` | `5e749df0cfc930d4...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 583 | `kernel/tests/phase5-component-manifest/corpus/invalid/root_field_after_entrypoint.toml` | `3d5b4ab326dfd519...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 584 | `kernel/tests/phase5-component-manifest/corpus/invalid/trailing_garbage.toml` | `c59d8e1fdc980704...` | 1 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 585 | `kernel/tests/phase5-component-manifest/corpus/invalid/trailing_slash_path.toml` | `85fbfd653e6eec12...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 586 | `kernel/tests/phase5-component-manifest/corpus/invalid/u64_overflow.toml` | `65d7a55485b5abc4...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 587 | `kernel/tests/phase5-component-manifest/corpus/invalid/underscore_int.toml` | `0d46972fdcd41016...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 588 | `kernel/tests/phase5-component-manifest/corpus/invalid/unknown_arch.toml` | `2404a35fb135f384...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 589 | `kernel/tests/phase5-component-manifest/corpus/invalid/unknown_backend.toml` | `1dae9056a3ca4e4c...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 590 | `kernel/tests/phase5-component-manifest/corpus/invalid/unknown_entrypoint_field.toml` | `aa5030eaab5412cf...` | 7 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 591 | `kernel/tests/phase5-component-manifest/corpus/invalid/unknown_entrypoint_kind.toml` | `b54fc189663cffbd...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 592 | `kernel/tests/phase5-component-manifest/corpus/invalid/unknown_metadata.toml` | `aa035646fda95665...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 593 | `kernel/tests/phase5-component-manifest/corpus/invalid/unknown_table.toml` | `25fa06210f03bdd6...` | 2 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 594 | `kernel/tests/phase5-component-manifest/corpus/invalid/unknown_table_prefix.toml` | `15af83050df4b2eb...` | 2 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 595 | `kernel/tests/phase5-component-manifest/corpus/invalid/unsupported_schema.toml` | `8cecee80bfd28324...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 596 | `kernel/tests/phase5-component-manifest/corpus/invalid/unterminated_string.toml` | `154b16acc08dc473...` | 2 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 597 | `kernel/tests/phase5-component-manifest/corpus/invalid/zero_cpu.toml` | `2bc4031dcb987e9d...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 598 | `kernel/tests/phase5-component-manifest/corpus/invalid/zero_memory.toml` | `58c13842aba99ef2...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 599 | `kernel/tests/phase5-component-manifest/corpus/invalid/zero_storage.toml` | `0cab2619ec329699...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 600 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/array_element.toml` | `18ab2265a282b552...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 601 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/array_expected.toml` | `7188fe09216bb15b...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 602 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/array_value_close_bracket.toml` | `4811ee0512d95c17...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 603 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/assignment_inside_array.toml` | `8cc15e0c34aa6381...` | 12 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 604 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/backend_mismatch.toml` | `5ab3699ef1f6de36...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 605 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_component_id_00.toml` | `5396d82958edb55b...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 606 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_component_id_01.toml` | `d0113ce5cbb72ac8...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 607 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_component_id_02.toml` | `6fbf053cb3e5180f...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 608 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_component_id_03.toml` | `e0b29bd2b4d49350...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 609 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_component_id_04.toml` | `7f941b09e18d3315...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 610 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_component_id_05.toml` | `31d4323f7fd21088...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 611 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_component_id_06.toml` | `c00f2b36c06d8fe0...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 612 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_component_id_07.toml` | `a28e8a94c268357d...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 613 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_component_id_08.toml` | `b895a0414787f4c7...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 614 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_component_id_09.toml` | `541fcbebdcd9d91d...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 615 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_component_id_10.toml` | `5dd93fcfabc70c45...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 616 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_dep_service_id_00.toml` | `1cba3f460271e36f...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 617 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_dep_service_id_01.toml` | `8ea05bc8190ab94c...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 618 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_dep_service_id_02.toml` | `1b5cf2d40da33ca5...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 619 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_dep_service_id_03.toml` | `3736dab8f0f3f5c0...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 620 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_dep_service_id_04.toml` | `d525468b1c14c93c...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 621 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_dep_service_id_05.toml` | `16619127fc25f0c3...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 622 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_dep_service_id_06.toml` | `c5ec9e9f531134a6...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 623 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_dep_service_id_07.toml` | `620d4929a713d76b...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 624 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_dep_service_id_08.toml` | `24534d1398638509...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 625 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_dep_service_id_09.toml` | `caa51b333306d185...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 626 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_dep_service_id_10.toml` | `8fa26ad92f3c9397...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 627 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_service_id_00.toml` | `dfd180c1748c6b96...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 628 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_service_id_01.toml` | `d45b9f9dee03fcb0...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 629 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_service_id_02.toml` | `f2a82bad845bb56c...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 630 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_service_id_03.toml` | `1f240e48af117005...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 631 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_service_id_04.toml` | `eb9297e64b2f6e82...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 632 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_service_id_05.toml` | `bf0fd15cdec6a8b5...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 633 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_service_id_06.toml` | `0e56f48fb09487c0...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 634 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_service_id_07.toml` | `b928a86eae384288...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 635 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_service_id_08.toml` | `86d9c38c0c750366...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 636 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_service_id_09.toml` | `a5082f88766ec739...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 637 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bad_service_id_10.toml` | `6c224bbf9faefb5b...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 638 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/bool_element.toml` | `2e855f512fcd9db7...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 639 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/dup_provided_field.toml` | `0792535ca9c5f290...` | 11 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 640 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/dup_required_field.toml` | `6f293802557d9eb5...` | 11 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 641 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/empty_string_element.toml` | `bde48a2d4af93836...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 642 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/escape_in_provided.toml` | `2c6e7c593fffed90...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 643 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/escape_in_required.toml` | `53e8108a1af61936...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 644 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/escape_newline.toml` | `2c7c7abf5f4de088...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 645 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/extra_bad_id_00.toml` | `e4dca99d632f611a...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 646 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/extra_bad_id_01.toml` | `acffb13dcd1e4ddc...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 647 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/extra_bad_id_02.toml` | `d31f11b0360664fd...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 648 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/extra_bad_id_03.toml` | `c79affceb860d435...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 649 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/extra_bad_nested.toml` | `7346dc80ecca1251...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 650 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/extra_close_no_open.toml` | `4811ee0512d95c17...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 651 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/extra_escape_2.toml` | `8ad8720682a91042...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 652 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/extra_multiline_string_2.toml` | `167250d3ad306659...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 653 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/extra_nonstring_2.toml` | `fd083ad4ef9e42bf...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 654 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/extra_prefix_00.toml` | `a24fcf89693a0f37...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 655 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/extra_prefix_01.toml` | `45fb575e0b443513...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 656 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/extra_prefix_02.toml` | `c0bdcdebb5f52081...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 657 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/extra_prefix_03.toml` | `d1d1c2394b6de232...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 658 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/extra_prefix_04.toml` | `39837d2416df0885...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 659 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/extra_prefix_05.toml` | `f75695a868c7c551...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 660 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/extra_two_elem_required.toml` | `79820bd434e0e2f5...` | 12 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 661 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/extra_unterminated_2.toml` | `e73398157820dba5...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 662 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/field_after_entrypoint.toml` | `1f518f8238188c22...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 663 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/garbage_after_close.toml` | `2c403e8d1fde4b7f...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 664 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/garbage_after_multiline_close.toml` | `d3966b36170fe072...` | 12 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 665 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/int_element.toml` | `673007a28a072df4...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 666 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/int_element_required.toml` | `bcda3dbbc25dd362...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 667 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/literal_string.toml` | `8c669c9eb44759e6...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 668 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/lone_comma_line.toml` | `941572ea940a5d79...` | 13 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 669 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/missing_comma_multiline.toml` | `f7be6667f8843ff4...` | 12 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 670 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/missing_comma_single.toml` | `aa7450ab3fcfd943...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 671 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/missing_id_component.toml` | `9a5f09f617acb71e...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 672 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/missing_id_service.toml` | `72b4ae9c413cc2c4...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 673 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/multiline_string_element.toml` | `9887e128b29bf13a...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 674 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/no_comma_two_single.toml` | `0a3e4a70bc1665b0...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 675 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/table_inside_array.toml` | `1ed021d35a5d0e91...` | 12 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 676 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/tokens_after_comma.toml` | `f5dcb25606289853...` | 12 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 677 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/too_many_provided_17.toml` | `eb033ec983b0828e...` | 28 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 678 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/too_many_required_33.toml` | `58b798cb7b37f70f...` | 44 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 679 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/trailing_comma_single.toml` | `2474f062fcaea5b1...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 680 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/trailing_comma_single2.toml` | `2d57735805196195...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 681 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/two_elements_one_line.toml` | `94551eacfcc85b48...` | 12 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 682 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/unknown_prefix_00.toml` | `0049f99a17b0e561...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 683 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/unknown_prefix_01.toml` | `c7a3902cb91d264b...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 684 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/unknown_prefix_02.toml` | `655414a18497c0eb...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 685 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/unknown_prefix_03.toml` | `71f44cfed1022a35...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 686 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/unknown_prefix_04.toml` | `272b993f45b044d9...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 687 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/unknown_prefix_05.toml` | `60f1ac5169543808...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 688 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/unknown_prefix_06.toml` | `5d941a38ae255d21...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 689 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/unknown_prefix_07.toml` | `f0f2ba49d6ddcd65...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 690 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/unknown_prefix_08.toml` | `4286468b3e8100ba...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 691 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/unknown_prefix_09.toml` | `b60c0ab0e1bf6b00...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 692 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/unknown_prefix_10.toml` | `4ea859d351645817...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 693 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/unknown_prefix_11.toml` | `31036e1620085841...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 694 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/unknown_prefix_12.toml` | `ebba0477c09e94ca...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 695 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/unknown_prefix_13.toml` | `97bc40c1bdf70c24...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 696 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/unknown_prefix_14.toml` | `1550d361715a9ffe...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 697 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/unknown_prefix_15.toml` | `207a4cbba741d429...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 698 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/unterminated_multiline.toml` | `24f19fe454ca4eb2...` | 7 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 699 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/unterminated_provided.toml` | `0e3f5fcc24cc4cf3...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 700 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/unterminated_required.toml` | `02d240b8c404f7a9...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 701 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/v1_with_v2_field.toml` | `f81a700fcb68c37d...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 702 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/version_2_1.toml` | `22a35951d95a9449...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 703 | `kernel/tests/phase5-component-manifest/corpus/v2/invalid/version_3_0.toml` | `4c657518ed1ba5b0...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 704 | `kernel/tests/phase5-component-manifest/corpus/v2/valid/absent_arrays.toml` | `03194d6aff91d74f...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 705 | `kernel/tests/phase5-component-manifest/corpus/v2/valid/crlf.toml` | `da159c62e7248bb8...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 706 | `kernel/tests/phase5-component-manifest/corpus/v2/valid/duplicates_preserved.toml` | `4e2a1655364e9260...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 707 | `kernel/tests/phase5-component-manifest/corpus/v2/valid/empty_arrays.toml` | `9e1e99afeb91d576...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 708 | `kernel/tests/phase5-component-manifest/corpus/v2/valid/empty_multiline.toml` | `bb567b08aa6369da...` | 11 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 709 | `kernel/tests/phase5-component-manifest/corpus/v2/valid/linux_backend.toml` | `dbb02b0c8d9d5d6d...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 710 | `kernel/tests/phase5-component-manifest/corpus/v2/valid/max_16_provided.toml` | `231ecb0d6a9b0eef...` | 27 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 711 | `kernel/tests/phase5-component-manifest/corpus/v2/valid/max_32_required.toml` | `1f48c47cf4e4a72b...` | 43 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 712 | `kernel/tests/phase5-component-manifest/corpus/v2/valid/multi_provided_multiline.toml` | `91e97508e04ec9ed...` | 14 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 713 | `kernel/tests/phase5-component-manifest/corpus/v2/valid/multi_provided_single_line.toml` | `55d45fd24aab8abd...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 714 | `kernel/tests/phase5-component-manifest/corpus/v2/valid/multiline_blank_comment.toml` | `08100c1b7fd6c7a6...` | 16 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 715 | `kernel/tests/phase5-component-manifest/corpus/v2/valid/multiline_crlf.toml` | `48fe608153b5baf8...` | 13 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 716 | `kernel/tests/phase5-component-manifest/corpus/v2/valid/multiline_trailing_comment.toml` | `b17b1ab0b6b25013...` | 13 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 717 | `kernel/tests/phase5-component-manifest/corpus/v2/valid/provided_and_required_same.toml` | `6a63629c8b7e9810...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 718 | `kernel/tests/phase5-component-manifest/corpus/v2/valid/required_component.toml` | `d43230556e123c20...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 719 | `kernel/tests/phase5-component-manifest/corpus/v2/valid/required_mixed.toml` | `2e6471edf1fa0356...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 720 | `kernel/tests/phase5-component-manifest/corpus/v2/valid/required_multiline.toml` | `beb464046c381c4a...` | 13 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 721 | `kernel/tests/phase5-component-manifest/corpus/v2/valid/required_service.toml` | `0c457c165f35011d...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 722 | `kernel/tests/phase5-component-manifest/corpus/v2/valid/root_order_variant.toml` | `23f5dcb431dff758...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 723 | `kernel/tests/phase5-component-manifest/corpus/v2/valid/same_text_diff_kind.toml` | `efe58d38835f27f4...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 724 | `kernel/tests/phase5-component-manifest/corpus/v2/valid/self_dependency_preserved.toml` | `9087ee513690e94f...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 725 | `kernel/tests/phase5-component-manifest/corpus/v2/valid/single_line_trailing_comment.toml` | `54f3cf6aeea59dd9...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 726 | `kernel/tests/phase5-component-manifest/corpus/v2/valid/single_provided.toml` | `02ecbb68bae2fefc...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 727 | `kernel/tests/phase5-component-manifest/corpus/v2/valid/spaces_around.toml` | `6354ad5827b12794...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 728 | `kernel/tests/phase5-component-manifest/corpus/v2/valid/with_display_and_limits.toml` | `d5b3098bc362bca5...` | 14 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 729 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/array_syntax_01.toml` | `e006af53f7f28b87...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 730 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/array_syntax_02.toml` | `425af54c797f4c32...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 731 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/array_syntax_03.toml` | `d595d895d0f7b569...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 732 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/array_syntax_04.toml` | `7192159100042208...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 733 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/array_syntax_05.toml` | `68c9a394f4986431...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 734 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/array_syntax_06.toml` | `5ee0098566a34110...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 735 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/array_syntax_07.toml` | `e9721c077a75185a...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 736 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/array_syntax_08.toml` | `5f3795dbdbbce685...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 737 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/array_syntax_09.toml` | `0c7b6746f326ae31...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 738 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/array_syntax_10.toml` | `4fbd66d3e0eb2c27...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 739 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/array_syntax_11.toml` | `cab9ad18158409a4...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 740 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/array_syntax_12.toml` | `894d9fc065db4471...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 741 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/array_syntax_13.toml` | `49d85742104eeef5...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 742 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/array_syntax_14.toml` | `9265d911f030c18d...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 743 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/array_syntax_15.toml` | `a64d7694492d1410...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 744 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/array_syntax_16.toml` | `31d840786343eb13...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 745 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/array_syntax_17.toml` | `1b238afc36565a56...` | 11 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 746 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/array_syntax_18.toml` | `fedbf87052caf220...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 747 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/array_syntax_19.toml` | `4dea366e726009b9...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 748 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/extra_segment_01.toml` | `07c663513e3ce4e6...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 749 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/extra_segment_02.toml` | `bc0ac6449ad27bd5...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 750 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/extra_segment_03.toml` | `6bfa6b3dbf29dcc7...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 751 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/extra_segment_04.toml` | `29987d9a909c5661...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 752 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/extra_segment_05.toml` | `a075453d4d45d69e...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 753 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/extra_segment_06.toml` | `0d1e4e548e47c8d4...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 754 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/extra_segment_07.toml` | `2384cff125392c10...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 755 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/extra_segment_08.toml` | `0d98ea07b0d2c037...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 756 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/extra_segment_09.toml` | `069f424df9d4c4f8...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 757 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/extra_segment_10.toml` | `438465e3edec6357...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 758 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/extra_segment_11.toml` | `0f4e7623716d2d7d...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 759 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/extra_segment_12.toml` | `bf3906c85592bdd5...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 760 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/extra_segment_13.toml` | `55ec612636943e24...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 761 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/extra_segment_14.toml` | `ecf61b2d79b4ad9b...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 762 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/extra_segment_15.toml` | `603ceaedac894fb8...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 763 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/invalid_service_id_01.toml` | `484022a17a471c91...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 764 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/invalid_service_id_02.toml` | `b140bfc81dc0aa80...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 765 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/invalid_service_id_03.toml` | `6dccfea7cf5b3868...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 766 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/invalid_service_id_04.toml` | `cdd9b92ee176fe50...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 767 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/invalid_service_id_05.toml` | `ccb18827f292e10d...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 768 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/invalid_service_id_06.toml` | `c6c434c08cb6bfd3...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 769 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/invalid_service_id_07.toml` | `356e59d1a85e346d...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 770 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/invalid_service_id_08.toml` | `4b53c2ba7b6f0414...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 771 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/invalid_service_id_09.toml` | `700efc06319905f2...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 772 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/invalid_service_id_10.toml` | `257cb698bce2b923...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 773 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/invalid_service_id_11.toml` | `c10fc9482023fa5a...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 774 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/missing_segment_01.toml` | `49a5c97ba3d6e61a...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 775 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/missing_segment_02.toml` | `bd36f735bcd1562f...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 776 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/missing_segment_03.toml` | `1128a404aca7d4cc...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 777 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/missing_segment_04.toml` | `7aee05fd843b06fa...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 778 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/missing_segment_05.toml` | `3fc62944b3add862...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 779 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/missing_segment_06.toml` | `3bc3055faa9a57da...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 780 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/missing_segment_07.toml` | `67ea33f7561baa83...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 781 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/missing_segment_08.toml` | `88281d607a391739...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 782 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/missing_segment_09.toml` | `a1b4f2e4b6d3efd6...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 783 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/missing_segment_10.toml` | `ccfa9a2e0f4f3a53...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 784 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/missing_segment_11.toml` | `fa4832d105e803b3...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 785 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/missing_segment_12.toml` | `f2549822e554374e...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 786 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/missing_segment_13.toml` | `c3aaea6c0c4d02fc...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 787 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/missing_segment_14.toml` | `5fde82ba7d8be8ca...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 788 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/missing_segment_15.toml` | `9786c9402eac1497...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 789 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_accelerator_01.toml` | `575ce039fcd8626f...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 790 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_accelerator_02.toml` | `abf01a03492ffe85...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 791 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_accelerator_03.toml` | `25e60f2db2e0eed7...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 792 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_accelerator_04.toml` | `4f7475e483299ada...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 793 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_accelerator_05.toml` | `e433713f12384d83...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 794 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_accelerator_06.toml` | `64a965a9d7c354aa...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 795 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_class_01.toml` | `9ee27e28f0985bed...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 796 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_class_02.toml` | `fbf8509af2f26670...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 797 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_class_03.toml` | `ebd61760afb7c4f6...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 798 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_class_04.toml` | `61557980b8884b73...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 799 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_class_05.toml` | `35814d5affddf99b...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 800 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_class_06.toml` | `08e25b198d93e38c...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 801 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_class_07.toml` | `501354feebf7f444...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 802 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_class_08.toml` | `66cacc070961ab38...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 803 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_class_09.toml` | `0ec6916a7ee2bc9e...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 804 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_class_10.toml` | `2de647586b19ac1c...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 805 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_compute_access_01.toml` | `d8018c27b44ee841...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 806 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_compute_access_02.toml` | `53240c1dfa37ffe0...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 807 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_compute_access_03.toml` | `03b69c30d3053d87...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 808 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_compute_access_04.toml` | `9e6900e200a27cd6...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 809 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_compute_access_05.toml` | `d7812948527da98b...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 810 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_compute_access_06.toml` | `b5f78cce82fbb82b...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 811 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_device_access_01.toml` | `8b7f7d233765fd0f...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 812 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_device_access_02.toml` | `f29b2c7b9ddc3442...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 813 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_device_access_03.toml` | `0cd55e213f7a9e04...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 814 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_device_access_04.toml` | `ea787d4ba45b0101...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 815 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_device_access_05.toml` | `57bc0569e1997c4f...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 816 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_device_access_06.toml` | `b232461a5f8980f8...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 817 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_device_class_01.toml` | `288b9aeb003c5bee...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 818 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_device_class_02.toml` | `8bb3b2db01fc7715...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 819 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_device_class_03.toml` | `a1e87e0f83918bb7...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 820 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_device_class_04.toml` | `0543d51cac1e9b95...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 821 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_device_class_05.toml` | `4846fef05e652a8b...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 822 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_device_class_06.toml` | `bfa7a51af559cee3...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 823 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_device_class_07.toml` | `7735938ff92ff701...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 824 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_device_class_08.toml` | `4beff0564ed0bba6...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 825 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_device_class_09.toml` | `95594b8e4993f516...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 826 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_device_class_10.toml` | `6600c39154d1f7c7...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 827 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_device_class_11.toml` | `f056f00c12c471b4...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 828 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_device_class_12.toml` | `ddbc4203c35711bd...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 829 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_filesystem_access_01.toml` | `2df403c3669f9534...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 830 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_filesystem_access_02.toml` | `acd02266eea3ff6f...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 831 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_filesystem_access_03.toml` | `87caaa42412aaae4...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 832 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_filesystem_access_04.toml` | `88b139ea124435f4...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 833 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_filesystem_access_05.toml` | `5d85da4e8d6f20bc...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 834 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_filesystem_access_06.toml` | `57010914efd9515c...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 835 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_filesystem_access_07.toml` | `844a6ac5ff1ee26e...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 836 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_filesystem_access_08.toml` | `7d53b53c2d2acf4a...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 837 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_filesystem_scope_01.toml` | `c0f2dce37aaf26bd...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 838 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_filesystem_scope_02.toml` | `1414313006730407...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 839 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_filesystem_scope_03.toml` | `8066add3c5ac5b25...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 840 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_filesystem_scope_04.toml` | `fde43f83c3e0fe4c...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 841 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_filesystem_scope_05.toml` | `8b577a690ba9b9a3...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 842 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_filesystem_scope_06.toml` | `b554121c8066e80a...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 843 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_filesystem_scope_07.toml` | `a93f4193f0655098...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 844 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_filesystem_scope_08.toml` | `52296852062372e0...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 845 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_network_operation_01.toml` | `76adadb96bd753af...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 846 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_network_operation_02.toml` | `15c17b7d113d6605...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 847 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_network_operation_03.toml` | `2f5d32eb16b1c5fc...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 848 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_network_operation_04.toml` | `15a64934d55bc531...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 849 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_network_operation_05.toml` | `26f6143723ffb331...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 850 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_network_operation_06.toml` | `96a84d7adbe72c7c...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 851 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_network_protocol_01.toml` | `f426c432ba62b5e0...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 852 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_network_protocol_02.toml` | `33e878910c48a143...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 853 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_network_protocol_03.toml` | `cddde4cef2db7c13...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 854 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_network_protocol_04.toml` | `297bfccdbf86b53e...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 855 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_network_protocol_05.toml` | `1393c76054ba1573...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 856 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_network_protocol_06.toml` | `2843bb3cd5b945c8...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 857 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_network_scope_01.toml` | `bf012af7eac20d10...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 858 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_network_scope_02.toml` | `6d5dda9ee32b54c5...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 859 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_network_scope_03.toml` | `7f3e3757a0743fb7...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 860 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_network_scope_04.toml` | `2ffc7cdd0115c836...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 861 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_network_scope_05.toml` | `c65e534d2d5bd882...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 862 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_network_scope_06.toml` | `06efb6b362644a8b...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 863 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_service_operation_01.toml` | `5ae8c38fd7335dec...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 864 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_service_operation_02.toml` | `a2fc991c5c534e3e...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 865 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_service_operation_03.toml` | `d5ee4eb8445b8c3b...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 866 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_service_operation_04.toml` | `6ae618ba13ae4b7f...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 867 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_service_operation_05.toml` | `8a955f1bf8dfebc8...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 868 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/unknown_service_operation_06.toml` | `dba070ee7c81a0d6...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 869 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/version_and_field_01.toml` | `c0996355dc1a2a70...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 870 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/version_and_field_02.toml` | `bfba85f26e8ad489...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 871 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/version_and_field_03.toml` | `ae7a96d359ec9a22...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 872 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/version_and_field_04.toml` | `df3913fb7b83731f...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 873 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/version_and_field_05.toml` | `3f0512cb71e46449...` | 11 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 874 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/version_and_field_06.toml` | `a0998c0ff3b9242b...` | 11 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 875 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/version_and_field_07.toml` | `56750cf0e021e575...` | 12 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 876 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/version_and_field_08.toml` | `888062ba2193cb85...` | 13 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 877 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/version_and_field_09.toml` | `3f93912b2b0b3fbe...` | 11 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 878 | `kernel/tests/phase5-component-manifest/corpus/v3/invalid/version_and_field_10.toml` | `76de6d5c26b08ed1...` | 11 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 879 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/compute_conflict.toml` | `968e85588801f04b...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 880 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/compute_dsp.toml` | `300e4f25e8dfe055...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 881 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/compute_gpu.toml` | `43827eaaea298c8d...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 882 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/compute_npu.toml` | `4c42e1559cce63dd...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 883 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/device_audio_input.toml` | `3ce9e7c000a1081e...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 884 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/device_audio_output.toml` | `06ca86e92e026471...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 885 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/device_camera.toml` | `30fd4e1fd28ba930...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 886 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/device_conflict.toml` | `a9ff684d6c66892d...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 887 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/device_display.toml` | `77d5e98047b898d1...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 888 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/device_human_input.toml` | `d2f3704d81a447c1...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 889 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/device_removable_storage.toml` | `9050ff89967afbdd...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 890 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/duplicate_requests.toml` | `b5f91c986e34fb32...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 891 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/empty_requests.toml` | `37aec4ab2a0dc322...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 892 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/filesystem_component_cache.toml` | `79178704f04098e5...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 893 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/filesystem_component_data.toml` | `571a6e74413ff9ce...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 894 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/filesystem_redundancy.toml` | `b5f5dd6a597df801...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 895 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/filesystem_shared_data.toml` | `da10b92c1fb8d8e3...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 896 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/filesystem_temporary.toml` | `d2feb6781347f965...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 897 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/linux_backend.toml` | `c6432213a0265341...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 898 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/max_32_requests.toml` | `df70d3bcaba0b8d8...` | 42 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 899 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/minimal.toml` | `4c657518ed1ba5b0...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 900 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/missing_service_dependency.toml` | `fc29d06692605a80...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 901 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/mixed_requests.toml` | `34854b72576fafbb...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 902 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/multiline_comments.toml` | `053756278f646326...` | 14 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 903 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/network_internet_tcp.toml` | `487d0c10ea0f79b0...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 904 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/network_local_udp.toml` | `83643c90b41f1607...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 905 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/network_loopback.toml` | `65d56b2746a6bcb7...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 906 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/root_order_variant.toml` | `64c6afe516feecf9...` | 13 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 907 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/service_invoke.toml` | `69eabfe74886e019...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 908 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/service_subscribe.toml` | `05e39533d003d37e...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 909 | `kernel/tests/phase5-component-manifest/corpus/v3/valid/service_with_dependency.toml` | `aa7fe349032a4e8a...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 910 | `kernel/tests/phase5-component-manifest/corpus/valid/boundary_display_96.toml` | `cc46f093f3543f3f...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 911 | `kernel/tests/phase5-component-manifest/corpus/valid/boundary_linux_192.toml` | `01790f46e63ff113...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 912 | `kernel/tests/phase5-component-manifest/corpus/valid/boundary_native_64.toml` | `f592c5bb3a352d93...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 913 | `kernel/tests/phase5-component-manifest/corpus/valid/boundary_resource_max.toml` | `23402c2254d57cba...` | 11 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 914 | `kernel/tests/phase5-component-manifest/corpus/valid/comments_and_trailing.toml` | `68e9b8403b3eb780...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 915 | `kernel/tests/phase5-component-manifest/corpus/valid/crlf_order.toml` | `3439c560347f5ce6...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 916 | `kernel/tests/phase5-component-manifest/corpus/valid/display_hash.toml` | `00d992ce9a4a9f01...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 917 | `kernel/tests/phase5-component-manifest/corpus/valid/full_optionals.toml` | `b2f675845981fce0...` | 14 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 918 | `kernel/tests/phase5-component-manifest/corpus/valid/minimal_linux.toml` | `c0d194b72cb701fa...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 919 | `kernel/tests/phase5-component-manifest/corpus/valid/minimal_native.toml` | `3badd2a880a0d613...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 920 | `kernel/tests/phase5-component-manifest/fuzz/Cargo.toml` | `52491d2065de95ed...` | 19 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 921 | `kernel/tests/phase5-component-manifest/fuzz/src/fuzz_parse.rs` | `97da6e9765862e07...` | 36 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 922 | `kernel/tests/phase5-component-manifest/fuzz/src/fuzz_validate.rs` | `73abd7cbcdd3d47c...` | 42 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 923 | `kernel/tests/phase5-component-manifest/src/lib.rs` | `fd2e70ab8efaf114...` | 67 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 924 | `kernel/tests/phase5-component-manifest/src/test_support/campaign.rs` | `cdbd37f36e7a1cd8...` | 180 | phase6, hardening-A, hardening-B | pan:4 ass:20 | yes | CLEAN | - |
| 925 | `kernel/tests/phase5-component-manifest/src/test_support/corpus_inv.rs` | `7c84a49511a8bf30...` | 94 | phase6, hardening-A, hardening-B | ass:6 | yes | CLEAN | - |
| 926 | `kernel/tests/phase5-component-manifest/src/test_support/emit.rs` | `0651dd52276e5262...` | 699 | phase6, hardening-A, hardening-B | unw:24 exp:2 ass:23 | yes | CLEAN | - |
| 927 | `kernel/tests/phase5-component-manifest/src/test_support/gen.rs` | `a7081bdf91409a52...` | 323 | phase6, hardening-A, hardening-B | unw:13 exp:7 ass:21 | yes | CLEAN | - |
| 928 | `kernel/tests/phase5-component-manifest/src/test_support/layout.rs` | `bbd86a9153be28da...` | 484 | phase6, hardening-A, hardening-B | unw:35 exp:4 ass:31 | yes | CLEAN | - |
| 929 | `kernel/tests/phase5-component-manifest/src/test_support/location_check.rs` | `5978d34cdea249fd...` | 140 | phase6, hardening-A, hardening-B | ass:5 | yes | CLEAN | - |
| 930 | `kernel/tests/phase5-component-manifest/src/test_support/mod.rs` | `f8f8e54265deeb69...` | 72 | phase6, hardening-A, hardening-B | exp:4 | yes | CLEAN | - |
| 931 | `kernel/tests/phase5-component-manifest/src/test_support/prng.rs` | `7673cbb47aab1550...` | 87 | phase6, hardening-A, hardening-B | ass:2 | yes | CLEAN | - |
| 932 | `kernel/tests/phase5-component-manifest/tests/all_tests.rs` | `f6fd3c2d7a1526fc...` | 413 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 933 | `kernel/tests/phase5-component-manifest/tests/canonical/cm3a_determinism.rs` | `f9f58e6cf93a436c...` | 60 | phase6, hardening-A, hardening-B | unw:1 ass:2 | yes | CLEAN | - |
| 934 | `kernel/tests/phase5-component-manifest/tests/canonical/cm3a_mapping_matrix.rs` | `a2c20bf904a12c01...` | 303 | phase6, hardening-A, hardening-B | unw:30 ass:14 | yes | CLEAN | - |
| 935 | `kernel/tests/phase5-component-manifest/tests/canonical/cm3a_semantic_distinction.rs` | `15f33eb9f3188a7c...` | 179 | phase6, hardening-A, hardening-B | unw:27 ass:1 | yes | CLEAN | - |
| 936 | `kernel/tests/phase5-component-manifest/tests/canonical/cm3a_source_equivalence.rs` | `d16e76555a54e0ca...` | 121 | phase6, hardening-A, hardening-B | unw:1 pan:1 ass:3 | yes | CLEAN | - |
| 937 | `kernel/tests/phase5-component-manifest/tests/canonical/cm3a_structured_source_parity.rs` | `5480660768129b7b...` | 64 | phase6, hardening-A, hardening-B | unw:1 pan:1 ass:1 | yes | CLEAN | - |
| 938 | `kernel/tests/phase5-component-manifest/tests/canonical/cm3b_buffer_contract.rs` | `b66005661844590b...` | 169 | phase6, hardening-A, hardening-B | unw:31 ass:8 | yes | CLEAN | - |
| 939 | `kernel/tests/phase5-component-manifest/tests/canonical/cm3b_byte_equivalence.rs` | `daf55b8c025c8b2b...` | 107 | phase6, hardening-A, hardening-B | unw:2 pan:1 ass:3 | yes | CLEAN | - |
| 940 | `kernel/tests/phase5-component-manifest/tests/canonical/cm3b_determinism.rs` | `a9d3ae215c776c83...` | 71 | phase6, hardening-A, hardening-B | unw:3 ass:3 | yes | CLEAN | - |
| 941 | `kernel/tests/phase5-component-manifest/tests/canonical/cm3b_golden_vectors.rs` | `1e938836f715a9c7...` | 648 | phase6, hardening-A, hardening-B | unw:41 ass:8 | yes | CLEAN | - |
| 942 | `kernel/tests/phase5-component-manifest/tests/canonical/cm3b_max_frame.rs` | `30119650871cc21e...` | 269 | phase6, hardening-A, hardening-B | unw:12 ass:35 | yes | CLEAN | - |
| 943 | `kernel/tests/phase5-component-manifest/tests/canonical/cm3b_semantic_distinction.rs` | `d565eb97fd305778...` | 179 | phase6, hardening-A, hardening-B | unw:28 ass:1 | yes | CLEAN | - |
| 944 | `kernel/tests/phase5-component-manifest/tests/canonical/cm3b_structured_parity.rs` | `adc3f043928fc46e...` | 54 | phase6, hardening-A, hardening-B | unw:2 pan:1 ass:1 | yes | CLEAN | - |
| 945 | `kernel/tests/phase5-component-manifest/tests/canonical/cm3c_fingerprint_determinism.rs` | `62076665650d7de5...` | 74 | phase6, hardening-A, hardening-B | unw:3 ass:3 | yes | CLEAN | - |
| 946 | `kernel/tests/phase5-component-manifest/tests/canonical/cm3c_fingerprint_distinction.rs` | `52a9ba30dafab480...` | 183 | phase6, hardening-A, hardening-B | unw:28 ass:2 | yes | CLEAN | - |
| 947 | `kernel/tests/phase5-component-manifest/tests/canonical/cm3c_fingerprint_equivalence.rs` | `8936f66cad2aefb4...` | 127 | phase6, hardening-A, hardening-B | unw:2 pan:2 ass:4 | yes | CLEAN | - |
| 948 | `kernel/tests/phase5-component-manifest/tests/canonical/cm3c_fingerprint_goldens.rs` | `43a0d5613f9c15c5...` | 237 | phase6, hardening-A, hardening-B | unw:7 ass:34 | yes | CLEAN | - |
| 949 | `kernel/tests/phase5-component-manifest/tests/canonical/cm4c_v2_buffer_contract.rs` | `b0c120f3588b6a63...` | 167 | phase6, hardening-A, hardening-B | unw:31 ass:6 | yes | CLEAN | - |
| 950 | `kernel/tests/phase5-component-manifest/tests/canonical/cm4c_v2_campaigns.rs` | `26f32631c64fa779...` | 545 | phase6, hardening-A, hardening-B | unw:20 pan:1 ass:28 | yes | CLEAN | - |
| 951 | `kernel/tests/phase5-component-manifest/tests/canonical/cm4c_v2_cross_version.rs` | `4960dd9a1ef563ef...` | 138 | phase6, hardening-A, hardening-B | unw:29 ass:5 | yes | CLEAN | - |
| 952 | `kernel/tests/phase5-component-manifest/tests/canonical/cm4c_v2_frame_inspector.rs` | `ddb4539f466dcef3...` | 171 | phase6, hardening-A, hardening-B | unw:11 ass:21 | yes | CLEAN | - |
| 953 | `kernel/tests/phase5-component-manifest/tests/canonical/cm4c_v2_golden_vectors.rs` | `7cbf6cc5cff47bbf...` | 420 | phase6, hardening-A, hardening-B | unw:20 pan:1 ass:12 | yes | CLEAN | - |
| 954 | `kernel/tests/phase5-component-manifest/tests/canonical/cm4c_v2_mapping_matrix.rs` | `fc6ffb0aa1d5531a...` | 1482 | phase6, hardening-A, hardening-B | unw:60 pan:4 ass:64 | yes | CLEAN | - |
| 955 | `kernel/tests/phase5-component-manifest/tests/canonical/cm4c_v2_memory_complexity.rs` | `dc73cd03006bb083...` | 20 | phase6, hardening-A, hardening-B | ass:2 | yes | CLEAN | - |
| 956 | `kernel/tests/phase5-component-manifest/tests/canonical/cm4c_v2_rejection_campaign.rs` | `11fa3025564db0b3...` | 175 | phase6, hardening-A, hardening-B | unw:13 pan:1 ass:2 | yes | CLEAN | - |
| 957 | `kernel/tests/phase5-component-manifest/tests/canonical/cm4c_v2_semantic_distinction.rs` | `00242f5e2d2aad83...` | 814 | phase6, hardening-A, hardening-B | unw:38 ass:9 | yes | CLEAN | - |
| 958 | `kernel/tests/phase5-component-manifest/tests/canonical/cm5c_cross_version.rs` | `2652d84c4affb898...` | 294 | phase6, hardening-A, hardening-B | unw:42 ass:35 | yes | CLEAN | - |
| 959 | `kernel/tests/phase5-component-manifest/tests/canonical/cm5c_memory_complexity.rs` | `fb5205e0957f5e9c...` | 20 | phase6, hardening-A, hardening-B | ass:2 | yes | CLEAN | - |
| 960 | `kernel/tests/phase5-component-manifest/tests/canonical/cm5c_v3_binary_goldens.rs` | `9815497fc0885740...` | 186 | phase6, hardening-A, hardening-B | unw:4 pan:2 ass:12 | yes | CLEAN | - |
| 961 | `kernel/tests/phase5-component-manifest/tests/canonical/cm5c_v3_campaigns.rs` | `997ad52c1e7a18d2...` | 274 | phase6, hardening-A, hardening-B | unw:4 pan:2 ass:44 | yes | CLEAN | - |
| 962 | `kernel/tests/phase5-component-manifest/tests/canonical/cm5c_v3_contracts.rs` | `1438a8f63d0b1dea...` | 306 | phase6, hardening-A, hardening-B | unw:5 pan:1 ass:10 | yes | CLEAN | - |
| 963 | `kernel/tests/phase5-component-manifest/tests/canonical/cm5c_v3_fingerprint_goldens.rs` | `701f8c3dfc5b0bb6...` | 161 | phase6, hardening-A, hardening-B | pan:1 ass:10 | yes | CLEAN | - |
| 964 | `kernel/tests/phase5-component-manifest/tests/canonical/cm5c_v3_mapping_matrix.rs` | `1ee13023c3671a34...` | 1210 | phase6, hardening-A, hardening-B | unw:13 pan:2 ass:92 | yes | CLEAN | - |
| 965 | `kernel/tests/phase5-component-manifest/tests/canonical/cm5c_v3_semantic_distinction.rs` | `864d70f444fd1793...` | 870 | phase6, hardening-A, hardening-B | unw:35 ass:6 | yes | CLEAN | - |
| 966 | `kernel/tests/phase5-component-manifest/tests/canonical/cm7_canonical_injectivity.rs` | `80acf7a0b86920db...` | 265 | phase6, hardening-A, hardening-B | unw:21 ass:16 | yes | CLEAN | - |
| 967 | `kernel/tests/phase5-component-manifest/tests/canonical/common/cm5c_r1.rs` | `73e85f3f77bbd0ae...` | 827 | phase6, hardening-A, hardening-B | unw:62 ass:1 | yes | CLEAN | - |
| 968 | `kernel/tests/phase5-component-manifest/tests/canonical/common/mod.rs` | `3f08410695ca397f...` | 706 | phase6, hardening-A, hardening-B | unw:34 | yes | CLEAN | - |
| 969 | `kernel/tests/phase5-component-manifest/tests/canonical/goldens/cm4c_v2_frames/EXPECTED.json` | `f00c97a69b5a0f08...` | 194 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 970 | `kernel/tests/phase5-component-manifest/tests/goldens/cm4c_v2_frames/EXPECTED.json` | `f00c97a69b5a0f08...` | 194 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 971 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_expected.json` | `6178cd6e2ae73106...` | 1431 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 972 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/01_minimal_native.toml` | `e1c11f5e9359acf6...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 973 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/02_minimal_linux.toml` | `07f59e66f2703dc4...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 974 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/03_arch_aarch64.toml` | `a1589ea1da0dba46...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 975 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/04_arch_independent.toml` | `d0136cce94f68174...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 976 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/05_display_ascii.toml` | `bb418db6fa725c9a...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 977 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/06_display_utf8.toml` | `bdc01dc15de420d9...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 978 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/07_resources_absent.toml` | `e2bb2d413831384f...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 979 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/08_memory_only.toml` | `f5b14250f5c01275...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 980 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/09_cpu_only.toml` | `d550165c04ea70e5...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 981 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/10_storage_only.toml` | `959d25c19094af01...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 982 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/11_all_resources.toml` | `e6519750ea10c94c...` | 11 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 983 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/12_resources_max.toml` | `54bb665f775e74a0...` | 11 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 984 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/13_native_long_target.toml` | `4ed7dbd9c33f3562...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 985 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/14_linux_long_target.toml` | `930cf5b7e4dcb6ab...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 986 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/15_component_id_near_max.toml` | `a4662c52dfd40fe6...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 987 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/16_prerelease.toml` | `fe6b75a56b442298...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 988 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/17_provided_one.toml` | `824fd6270d671727...` | 11 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 989 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/18_provided_max.toml` | `0f282a381ee448a4...` | 26 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 990 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/19_required_service.toml` | `f7b5db0bfec7f61a...` | 14 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 991 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/20_required_component.toml` | `c061d2fb71f5d13e...` | 11 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 992 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/21_mixed_dependencies.toml` | `bdd7c521bb670b0c...` | 16 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 993 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/22_dependency_order.toml` | `d174234ef7110bcc...` | 17 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 994 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/23_filesystem_scopes.toml` | `b7f9c599f7ecf844...` | 14 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 995 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/24_network_qualifiers.toml` | `1df1bf165643fa9e...` | 22 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 996 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/25_device_classes.toml` | `05bee28107424205...` | 16 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 997 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/26_service_invoke.toml` | `6c2a314b5ec6a8a1...` | 14 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 998 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/27_service_both_operations.toml` | `3e2a01ceb4704f69...` | 15 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 999 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/28_compute_classes.toml` | `2640a69f84b340cd...` | 13 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1000 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/29_mixed_capabilities.toml` | `e737f6847a2bf552...` | 18 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1001 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/30_capability_source_permutation.toml` | `1872df2399f3c09c...` | 18 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1002 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/31_max_32_capabilities.toml` | `02dd3f2db72d690a...` | 51 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1003 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/32_max_service_capabilities.toml` | `34811ebcbccba422...` | 98 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1004 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/33_full_display_capabilities.toml` | `10678cc42f15174b...` | 25 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1005 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/34_backend_architecture.toml` | `00d04d8755c96d32...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1006 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/35_same_text_dependency_kinds.toml` | `03f82ebe01ec2b78...` | 12 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1007 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/36_max_base_dependencies.toml` | `82d7a5b064b2a08c...` | 60 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1008 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/37_near_max_one_capability.toml` | `bbeb69796b1bb224...` | 67 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1009 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/38_display_only_baseline.toml` | `5f39a1710fefa87f...` | 15 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1010 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/39_qualifier_combination.toml` | `4bc537935c1881f0...` | 18 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1011 | `kernel/tests/phase5-component-manifest/tests/goldens/cm5c_v3_sources/40_maximum_frame.toml` | `de2acd2e7f9a0936...` | 98 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1012 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_expected.json` | `8ca33e73ddbd5cb1...` | 610 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1013 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/01_identical_minimal.json` | `aa94cab387ff8e13...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1014 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/02_patch_forward.json` | `9d32196d7ed94a24...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1015 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/03_version_backward.json` | `b2c3f3276ce4cd6d...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1016 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/04_prerelease_progression.json` | `f009508a5fe2c1ae...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1017 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/05_prerelease_to_release.json` | `f09e4fd5997981ae...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1018 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/06_display_only_ascii.json` | `a185a144ab82cc3c...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1019 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/07_display_only_utf8.json` | `4362c7bede1f668b...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1020 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/08_same_version_content_drift.json` | `dd06012f0381ef40...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1021 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/09_architecture_change.json` | `9d5f7300be3d9e6b...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1022 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/10_backend_and_entrypoint.json` | `c3fbd9ac3d34346a...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1023 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/11_memory_introduced.json` | `9fbe051645c7aeb5...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1024 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/12_memory_removed.json` | `e58e7162bab9793f...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1025 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/13_memory_increased.json` | `73825a162c05b4b5...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1026 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/14_cpu_decreased.json` | `b664c933d12f1272...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1027 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/15_storage_changed.json` | `64e8ac7c4320d3b0...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1028 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/16_provided_add.json` | `28f680d1b79b96f4...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1029 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/17_provided_remove.json` | `8d224979ad59de56...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1030 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/18_provided_maximum_disjoint.json` | `c8d49b00beadad01...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1031 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/19_required_service_add.json` | `70e15c674ae6d86d...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1032 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/20_required_component_remove.json` | `af712a7e2eab6c20...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1033 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/21_same_text_dependency_kind_substitution.json` | `8eb53404daf41057...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1034 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/22_required_maximum_disjoint.json` | `56aa8fa8ee0d0b83...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1035 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/23_filesystem_qualifier.json` | `bc876538ae3bc1b0...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1036 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/24_network_qualifier.json` | `83e0c0da5a56d7d6...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1037 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/25_device_qualifier.json` | `71f38e2362527cce...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1038 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/26_service_qualifier.json` | `3c77ccabcf9836cc...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1039 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/27_compute_qualifier.json` | `5b8d7908733d3aed...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1040 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/28_capability_maximum_disjoint.json` | `4de8b4e3fb9eaa5a...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1041 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/29_all_11_change_kinds.json` | `9d39f75e0271514c...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1042 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/30_source_equivalent_empty_assessment.json` | `abc5446c4f96d6f4...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1043 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/31_maximum_length_assessment.json` | `eab281ae4dfcf3f5...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1044 | `kernel/tests/phase5-component-manifest/tests/goldens/cm6c_assessment_sources/32_long_ids_prereleases_display_entrypoints.json` | `ae37564fac19efe2...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1045 | `kernel/tests/phase5-component-manifest/tests/lifecycle/cm6a_determinism.rs` | `d92ccf7210b0aa43...` | 183 | phase6, hardening-A, hardening-B | unw:10 ass:5 | yes | CLEAN | - |
| 1046 | `kernel/tests/phase5-component-manifest/tests/lifecycle/cm6a_memory_complexity.rs` | `c4a2d77ae424df8a...` | 25 | phase6, hardening-A, hardening-B | ass:1 | yes | CLEAN | - |
| 1047 | `kernel/tests/phase5-component-manifest/tests/lifecycle/cm6a_rejection_transactionality.rs` | `197868d2778fa9f0...` | 202 | phase6, hardening-A, hardening-B | unw:11 ass:7 | yes | CLEAN | - |
| 1048 | `kernel/tests/phase5-component-manifest/tests/lifecycle/cm6a_revision_identity.rs` | `7e5212e741de631a...` | 828 | phase6, hardening-A, hardening-B | unw:21 exp:2 ass:12 | yes | CLEAN | - |
| 1049 | `kernel/tests/phase5-component-manifest/tests/lifecycle/cm6a_sequence_campaign.rs` | `9872b9e14c14562a...` | 207 | phase6, hardening-A, hardening-B | ass:11 | yes | CLEAN | - |
| 1050 | `kernel/tests/phase5-component-manifest/tests/lifecycle/cm6a_transition_matrix.rs` | `8ba404868fa576a1...` | 119 | phase6, hardening-A, hardening-B | unw:6 ass:6 | yes | CLEAN | - |
| 1051 | `kernel/tests/phase5-component-manifest/tests/lifecycle/cm6b_changed_kind_integrity.rs` | `a0e84836e7950360...` | 216 | phase6, hardening-A, hardening-B | unw:15 ass:16 | yes | CLEAN | - |
| 1052 | `kernel/tests/phase5-component-manifest/tests/lifecycle/cm6b_compatibility_facts.rs` | `2332a998af14c17a...` | 201 | phase6, hardening-A, hardening-B | unw:18 ass:24 | yes | CLEAN | - |
| 1053 | `kernel/tests/phase5-component-manifest/tests/lifecycle/cm6b_determinism.rs` | `e6eae88244903c7f...` | 218 | phase6, hardening-A, hardening-B | unw:1 ass:38 | yes | CLEAN | - |
| 1054 | `kernel/tests/phase5-component-manifest/tests/lifecycle/cm6b_display_policy_boundary.rs` | `d55af80b6002badd...` | 131 | phase6, hardening-A, hardening-B | unw:19 ass:11 | yes | CLEAN | - |
| 1055 | `kernel/tests/phase5-component-manifest/tests/lifecycle/cm6b_exact_one_dimension.rs` | `25d2d6982577fb10...` | 1215 | phase6, hardening-A, hardening-B | unw:26 pan:2 ass:13 | yes | CLEAN | - |
| 1056 | `kernel/tests/phase5-component-manifest/tests/lifecycle/cm6b_identity_mismatch.rs` | `1891e377d39f66f2...` | 58 | phase6, hardening-A, hardening-B | pan:1 ass:8 | yes | CLEAN | - |
| 1057 | `kernel/tests/phase5-component-manifest/tests/lifecycle/cm6b_inverse_metamorphic.rs` | `7b7e512ef78c95b3...` | 160 | phase6, hardening-A, hardening-B | unw:2 ass:23 | yes | CLEAN | - |
| 1058 | `kernel/tests/phase5-component-manifest/tests/lifecycle/cm6b_mapping_matrix.rs` | `8e6ab9b60aef05b3...` | 1726 | phase6, hardening-A, hardening-B | unw:30 ass:79 | yes | CLEAN | - |
| 1059 | `kernel/tests/phase5-component-manifest/tests/lifecycle/cm6b_maximum_capabilities.rs` | `4968bcdbaf91df04...` | 40 | phase6, hardening-A, hardening-B | unw:1 ass:9 | yes | CLEAN | - |
| 1060 | `kernel/tests/phase5-component-manifest/tests/lifecycle/cm6b_memory_complexity.rs` | `6cfbcbb44da2951a...` | 28 | phase6, hardening-A, hardening-B | unw:1 ass:5 | yes | CLEAN | - |
| 1061 | `kernel/tests/phase5-component-manifest/tests/lifecycle/cm6b_resource_relations.rs` | `31fa703046f68a7b...` | 141 | phase6, hardening-A, hardening-B | unw:18 ass:6 | yes | CLEAN | - |
| 1062 | `kernel/tests/phase5-component-manifest/tests/lifecycle/cm6b_same_version_drift.rs` | `5dc8139a107c1226...` | 42 | phase6, hardening-A, hardening-B | unw:2 ass:11 | yes | CLEAN | - |
| 1063 | `kernel/tests/phase5-component-manifest/tests/lifecycle/cm6b_set_delta_properties.rs` | `c4d5dc9bd37cc077...` | 598 | phase6, hardening-A, hardening-B | unw:7 ass:57 | yes | CLEAN | - |
| 1064 | `kernel/tests/phase5-component-manifest/tests/lifecycle/cm6b_source_equivalence.rs` | `7d12006954fa44c0...` | 393 | phase6, hardening-A, hardening-B | unw:4 ass:34 | yes | CLEAN | - |
| 1065 | `kernel/tests/phase5-component-manifest/tests/lifecycle/cm6b_version_relations.rs` | `1169c50348f66823...` | 91 | phase6, hardening-A, hardening-B | unw:2 ass:7 | yes | CLEAN | - |
| 1066 | `kernel/tests/phase5-component-manifest/tests/lifecycle/cm7_lifecycle_sequences.rs` | `844a7aaf5cb8d593...` | 210 | phase6, hardening-A, hardening-B | exp:1 pan:1 ass:16 | yes | CLEAN | - |
| 1067 | `kernel/tests/phase5-component-manifest/tests/lifecycle/cm7_set_reconstruction.rs` | `56dd655418fb7415...` | 318 | phase6, hardening-A, hardening-B | exp:1 ass:37 | yes | CLEAN | - |
| 1068 | `kernel/tests/phase5-component-manifest/tests/lifecycle/common/cm6b_dynamic.rs` | `43426844a71b7ab4...` | 86 | phase6, hardening-A, hardening-B | unw:16 | yes | CLEAN | - |
| 1069 | `kernel/tests/phase5-component-manifest/tests/lifecycle/common/cm6b_max.rs` | `ddbd170f48465778...` | 212 | phase6, hardening-A, hardening-B | unw:10 | yes | CLEAN | - |
| 1070 | `kernel/tests/phase5-component-manifest/tests/lifecycle/common/cm6b_oracle.rs` | `15e00621b2637a07...` | 242 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1071 | `kernel/tests/phase5-component-manifest/tests/lifecycle/common/mod.rs` | `2e8549ab0c64d3d3...` | 162 | phase6, hardening-A, hardening-B | unw:12 | yes | CLEAN | - |
| 1072 | `kernel/tests/phase5-component-manifest/tests/lifecycle/common/oracle.rs` | `56da8338295efe70...` | 123 | phase6, hardening-A, hardening-B | ass:1 | yes | CLEAN | - |
| 1073 | `kernel/tests/phase5-component-manifest/tests/parse/cm2a_r1_boundedness.rs` | `f4cc7cdf2fc7f816...` | 83 | phase6, hardening-A, hardening-B | unw:3 ass:11 | yes | CLEAN | - |
| 1074 | `kernel/tests/phase5-component-manifest/tests/parse/cm2a_r1_precedence.rs` | `d25aae46c4aa8437...` | 48 | phase6, hardening-A, hardening-B | ass:7 | yes | CLEAN | - |
| 1075 | `kernel/tests/phase5-component-manifest/tests/parse/cm2a_r1_public_domain.rs` | `02fa051b1dffd332...` | 66 | phase6, hardening-A, hardening-B | unw:8 ass:4 | yes | CLEAN | - |
| 1076 | `kernel/tests/phase5-component-manifest/tests/parse/cm2a_r2_locations.rs` | `e1551276c1f42d16...` | 811 | phase6, hardening-A, hardening-B | unw:3 exp:1 ass:14 | yes | CLEAN | - |
| 1077 | `kernel/tests/phase5-component-manifest/tests/parse/cm2a_r4_integer_domains.rs` | `e0641adc46e0b990...` | 244 | phase6, hardening-A, hardening-B | unw:1 exp:3 ass:19 | yes | CLEAN | - |
| 1078 | `kernel/tests/phase5-component-manifest/tests/parse/cm2b_fuzz_smoke.rs` | `f58a801876dd5954...` | 339 | phase6, hardening-A, hardening-B | unw:5 exp:2 ass:20 | yes | CLEAN | - |
| 1079 | `kernel/tests/phase5-component-manifest/tests/parse/cm2b_oversized_locations.rs` | `925dd7d439339ae4...` | 155 | phase6, hardening-A, hardening-B | unw:1 exp:3 pan:2 ass:16 | yes | CLEAN | - |
| 1080 | `kernel/tests/phase5-component-manifest/tests/parse/cm2b_properties.rs` | `9ab9d17272156711...` | 1157 | phase6, hardening-A, hardening-B | unw:36 exp:17 pan:2 ass:27 | yes | CLEAN | - |
| 1081 | `kernel/tests/phase5-component-manifest/tests/parse/cm2b_r3_string_boundaries.rs` | `e337dbdb23d25033...` | 386 | phase6, hardening-A, hardening-B | unw:23 exp:1 pan:2 ass:24 | yes | CLEAN | - |
| 1082 | `kernel/tests/phase5-component-manifest/tests/parse/cm4b_determinism.rs` | `04aebed6baebb2a7...` | 119 | phase6, hardening-A, hardening-B | ass:3 | yes | CLEAN | - |
| 1083 | `kernel/tests/phase5-component-manifest/tests/parse/cm4b_fuzz_smoke.rs` | `ec6f1888429dc668...` | 722 | phase6, hardening-A, hardening-B | unw:5 pan:3 ass:40 | yes | CLEAN | - |
| 1084 | `kernel/tests/phase5-component-manifest/tests/parse/cm4b_r1_v1_export.rs` | `fae5fe84a96feb1b...` | 76 | phase6, hardening-A, hardening-B | unw:5 pan:3 ass:4 | yes | CLEAN | - |
| 1085 | `kernel/tests/phase5-component-manifest/tests/parse/cm4b_source_equivalence.rs` | `c16a7399b96fd0c5...` | 82 | phase6, hardening-A, hardening-B | pan:1 ass:4 | yes | CLEAN | - |
| 1086 | `kernel/tests/phase5-component-manifest/tests/parse/cm4b_structured_parity.rs` | `33df2e8649c7e781...` | 114 | phase6, hardening-A, hardening-B | unw:10 pan:2 ass:1 | yes | CLEAN | - |
| 1087 | `kernel/tests/phase5-component-manifest/tests/parse/cm4b_v1_non_regression.rs` | `6c06e2c72e49d908...` | 133 | phase6, hardening-A, hardening-B | unw:5 pan:8 ass:11 | yes | CLEAN | - |
| 1088 | `kernel/tests/phase5-component-manifest/tests/parse/cm4b_v2_corpus.rs` | `0b93b81ce659e457...` | 253 | phase6, hardening-A, hardening-B | unw:1 pan:7 ass:8 | yes | CLEAN | - |
| 1089 | `kernel/tests/phase5-component-manifest/tests/parse/cm4b_v2_matrix.rs` | `c3b3a8734c5e388e...` | 986 | phase6, hardening-A, hardening-B | unw:4 exp:2 pan:6 ass:50 | yes | CLEAN | - |
| 1090 | `kernel/tests/phase5-component-manifest/tests/parse/cm5b_r1_export.rs` | `b88a947d0180e924...` | 69 | phase6, hardening-A, hardening-B | unw:5 ass:1 | yes | CLEAN | - |
| 1091 | `kernel/tests/phase5-component-manifest/tests/parse/cm5b_v1_v2_non_regression.rs` | `3374991cb10d17f3...` | 119 | phase6, hardening-A, hardening-B | unw:7 pan:3 ass:9 | yes | CLEAN | - |
| 1092 | `kernel/tests/phase5-component-manifest/tests/parse/cm5b_v3_corpus.rs` | `818d9d40e1415a00...` | 470 | phase6, hardening-A, hardening-B | unw:9 pan:2 ass:8 | yes | CLEAN | - |
| 1093 | `kernel/tests/phase5-component-manifest/tests/parse/cm5b_v3_determinism.rs` | `2cf7747c0d4b8632...` | 118 | phase6, hardening-A, hardening-B | ass:5 | yes | CLEAN | - |
| 1094 | `kernel/tests/phase5-component-manifest/tests/parse/cm5b_v3_equivalence.rs` | `26871cad3ba100d0...` | 586 | phase6, hardening-A, hardening-B | unw:20 pan:2 ass:7 | yes | CLEAN | - |
| 1095 | `kernel/tests/phase5-component-manifest/tests/parse/cm5b_v3_exhaustive.rs` | `a82993b6903076aa...` | 248 | phase6, hardening-A, hardening-B | ass:3 | yes | CLEAN | - |
| 1096 | `kernel/tests/phase5-component-manifest/tests/parse/cm5b_v3_matrix.rs` | `cc11d1cf2db2a19a...` | 647 | phase6, hardening-A, hardening-B | unw:21 pan:1 ass:5 | yes | CLEAN | - |
| 1097 | `kernel/tests/phase5-component-manifest/tests/parse/cm5b_v3_smoke.rs` | `80fc0d7e3cd4d889...` | 336 | phase6, hardening-A, hardening-B | unw:7 ass:18 | yes | CLEAN | - |
| 1098 | `kernel/tests/phase5-component-manifest/tests/parse/cm7_corpus_expansion.rs` | `3e3402e750a83c5f...` | 190 | phase6, hardening-A, hardening-B | unw:6 pan:4 ass:16 | yes | CLEAN | - |
| 1099 | `kernel/tests/phase5-component-manifest/tests/parse/cm7_zero_panic_parse.rs` | `b5ac95c5c1a17008...` | 229 | phase6, hardening-A, hardening-B | unw:4 ass:10 | yes | CLEAN | - |
| 1100 | `kernel/tests/phase5-component-manifest/tests/parse/common/mod.rs` | `e49e0231eaccc412...` | 302 | phase6, hardening-A, hardening-B | ass:4 | yes | CLEAN | - |
| 1101 | `kernel/tests/phase5-component-manifest/tests/parse/corpus_runner.rs` | `9332e512aff3af6d...` | 282 | phase6, hardening-A, hardening-B | unw:5 pan:3 ass:4 | yes | CLEAN | - |
| 1102 | `kernel/tests/phase5-component-manifest/tests/parse/parse_basic.rs` | `7f4a3ddd8d64c186...` | 296 | phase6, hardening-A, hardening-B | unw:7 ass:29 | yes | CLEAN | - |
| 1103 | `kernel/tests/phase5-component-manifest/tests/policy/cm5c_memory_complexity.rs` | `19139f8e470d1bbc...` | 12 | phase6, hardening-A, hardening-B | ass:1 | yes | CLEAN | - |
| 1104 | `kernel/tests/phase5-component-manifest/tests/policy/cm5c_policy_projection.rs` | `8b383a5e5a2ebb06...` | 2222 | phase6, hardening-A, hardening-B | unw:83 pan:2 ass:132 | yes | CLEAN | - |
| 1105 | `kernel/tests/phase5-component-manifest/tests/types/cm1_negative_matrix.rs` | `4dfd9556c3b3263c...` | 169 | phase6, hardening-A, hardening-B | unw:13 ass:60 | yes | CLEAN | - |
| 1106 | `kernel/tests/phase5-component-manifest/tests/types/cm1r1_adversarial.rs` | `ee98dce70f1663dc...` | 289 | phase6, hardening-A, hardening-B | unw:11 pan:11 ass:35 | yes | CLEAN | - |
| 1107 | `kernel/tests/phase5-component-manifest/tests/types/cm1r3_domain.rs` | `8594f0ff23adf6b7...` | 264 | phase6, hardening-A, hardening-B | unw:4 exp:2 pan:5 ass:27 | yes | CLEAN | - |
| 1108 | `kernel/tests/phase5-component-manifest/tests/update_assessment/cm6c_buffer_profiles.rs` | `c30048257bf14469...` | 146 | phase6, hardening-A, hardening-B | unw:2 pan:1 ass:10 | yes | CLEAN | - |
| 1109 | `kernel/tests/phase5-component-manifest/tests/update_assessment/cm6c_cross_layer_consistency.rs` | `4c659d8c38ea4fd4...` | 66 | phase6, hardening-A, hardening-B | unw:3 ass:6 | yes | CLEAN | - |
| 1110 | `kernel/tests/phase5-component-manifest/tests/update_assessment/cm6c_determinism.rs` | `78a8398b8b1b1702...` | 108 | phase6, hardening-A, hardening-B | unw:7 ass:7 | yes | CLEAN | - |
| 1111 | `kernel/tests/phase5-component-manifest/tests/update_assessment/cm6c_directionality.rs` | `b858f47cc743fcbd...` | 155 | phase6, hardening-A, hardening-B | unw:3 ass:4 | yes | CLEAN | - |
| 1112 | `kernel/tests/phase5-component-manifest/tests/update_assessment/cm6c_fact_frame_consistency.rs` | `c571a355d8ff8139...` | 95 | phase6, hardening-A, hardening-B | unw:3 ass:5 | yes | CLEAN | - |
| 1113 | `kernel/tests/phase5-component-manifest/tests/update_assessment/cm6c_fingerprint_properties.rs` | `2c64b7c003df6edb...` | 114 | phase6, hardening-A, hardening-B | unw:4 ass:16 | yes | CLEAN | - |
| 1114 | `kernel/tests/phase5-component-manifest/tests/update_assessment/cm6c_frame_injectivity.rs` | `ad88f99cddec890c...` | 55 | phase6, hardening-A, hardening-B | unw:3 ass:3 | yes | CLEAN | - |
| 1115 | `kernel/tests/phase5-component-manifest/tests/update_assessment/cm6c_golden_vectors.rs` | `a73162cb447b8724...` | 159 | phase6, hardening-A, hardening-B | unw:2 exp:2 ass:9 | yes | CLEAN | - |
| 1116 | `kernel/tests/phase5-component-manifest/tests/update_assessment/cm6c_identity_mismatch.rs` | `93df1fdc6d348d0a...` | 55 | phase6, hardening-A, hardening-B | ass:4 | yes | CLEAN | - |
| 1117 | `kernel/tests/phase5-component-manifest/tests/update_assessment/cm6c_inspector_rejections.rs` | `b5c8f4d54cabedb8...` | 530 | phase6, hardening-A, hardening-B | unw:2 ass:5 | yes | CLEAN | - |
| 1118 | `kernel/tests/phase5-component-manifest/tests/update_assessment/cm6c_mapping_matrix.rs` | `592dc357380e7671...` | 2302 | phase6, hardening-A, hardening-B | unw:3 ass:8 | yes | CLEAN | - |
| 1119 | `kernel/tests/phase5-component-manifest/tests/update_assessment/cm6c_maximum_frame.rs` | `1ec91e42ac4281a0...` | 173 | phase6, hardening-A, hardening-B | unw:10 ass:12 | yes | CLEAN | - |
| 1120 | `kernel/tests/phase5-component-manifest/tests/update_assessment/cm6c_memory_complexity.rs` | `c3a070e795977fe0...` | 34 | phase6, hardening-A, hardening-B | ass:3 | yes | CLEAN | - |
| 1121 | `kernel/tests/phase5-component-manifest/tests/update_assessment/cm6c_source_equivalence.rs` | `d3f87339f06f0991...` | 297 | phase6, hardening-A, hardening-B | unw:6 ass:7 | yes | CLEAN | - |
| 1122 | `kernel/tests/phase5-component-manifest/tests/update_assessment/cm7_corpus_pipeline.rs` | `1f5366ccd8949465...` | 129 | phase6, hardening-A, hardening-B | unw:1 exp:7 pan:3 ass:16 | yes | CLEAN | - |
| 1123 | `kernel/tests/phase5-component-manifest/tests/update_assessment/cm7_end_to_end_pipeline.rs` | `f678082cb7cf26b3...` | 279 | phase6, hardening-A, hardening-B | exp:8 ass:18 | yes | CLEAN | - |
| 1124 | `kernel/tests/phase5-component-manifest/tests/update_assessment/cm7_frame_mutation.rs` | `a3768e4a6c1d2568...` | 314 | phase6, hardening-A, hardening-B | unw:10 exp:3 ass:6 | yes | CLEAN | - |
| 1125 | `kernel/tests/phase5-component-manifest/tests/update_assessment/cm7_metamorphic_invariance.rs` | `11477e3edfc31396...` | 395 | phase6, hardening-A, hardening-B | exp:4 pan:1 ass:11 | yes | CLEAN | - |
| 1126 | `kernel/tests/phase5-component-manifest/tests/update_assessment/cm7_preflight_capacity.rs` | `1f00f1e7b2cb47ae...` | 148 | phase6, hardening-A, hardening-B | exp:4 ass:22 | yes | CLEAN | - |
| 1127 | `kernel/tests/phase5-component-manifest/tests/update_assessment/common/dynamic.rs` | `57f80d055e1644a8...` | 284 | phase6, hardening-A, hardening-B | unw:17 | yes | CLEAN | - |
| 1128 | `kernel/tests/phase5-component-manifest/tests/update_assessment/common/expect.rs` | `d9e138f8aab7d635...` | 272 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1129 | `kernel/tests/phase5-component-manifest/tests/update_assessment/common/golden_cases.rs` | `a6702a7030f7c14c...` | 820 | phase6, hardening-A, hardening-B | unw:9 pan:15 ass:1 | yes | CLEAN | - |
| 1130 | `kernel/tests/phase5-component-manifest/tests/update_assessment/common/inspector.rs` | `118a97eec7ad8805...` | 542 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1131 | `kernel/tests/phase5-component-manifest/tests/update_assessment/common/mod.rs` | `4364562792c7a869...` | 226 | phase6, hardening-A, hardening-B | unw:21 ass:5 | yes | CLEAN | - |
| 1132 | `kernel/tests/phase5-component-manifest/tests/validate/cm4a_determinism.rs` | `a06a6a7f78bb7069...` | 115 | phase6, hardening-A, hardening-B | unw:4 ass:5 | yes | CLEAN | - |
| 1133 | `kernel/tests/phase5-component-manifest/tests/validate/cm4a_exhaustive_reference.rs` | `d09f67875ec2ae81...` | 164 | phase6, hardening-A, hardening-B | unw:4 ass:3 | yes | CLEAN | - |
| 1134 | `kernel/tests/phase5-component-manifest/tests/validate/cm4a_permutation_campaign.rs` | `145f823ad26f837c...` | 112 | phase6, hardening-A, hardening-B | unw:2 exp:2 ass:2 | yes | CLEAN | - |
| 1135 | `kernel/tests/phase5-component-manifest/tests/validate/cm4a_validation_matrix.rs` | `6644ea42e9e7c6e9...` | 682 | phase6, hardening-A, hardening-B | unw:4 pan:2 ass:8 | yes | CLEAN | - |
| 1136 | `kernel/tests/phase5-component-manifest/tests/validate/cm4b_validation_separation.rs` | `da7f051ccc869c3b...` | 184 | phase6, hardening-A, hardening-B | unw:3 exp:1 pan:5 ass:16 | yes | CLEAN | - |
| 1137 | `kernel/tests/phase5-component-manifest/tests/validate/cm5a_capability_validation_matrix.rs` | `bbbd70571ebdbcea...` | 1363 | phase6, hardening-A, hardening-B | unw:8 pan:1 ass:9 | yes | CLEAN | - |
| 1138 | `kernel/tests/phase5-component-manifest/tests/validate/cm5a_determinism.rs` | `08309dcc50fd4488...` | 294 | phase6, hardening-A, hardening-B | unw:6 ass:5 | yes | CLEAN | - |
| 1139 | `kernel/tests/phase5-component-manifest/tests/validate/cm5a_error_campaigns.rs` | `2effdc1e32d223d9...` | 278 | phase6, hardening-A, hardening-B | unw:6 ass:10 | yes | CLEAN | - |
| 1140 | `kernel/tests/phase5-component-manifest/tests/validate/cm5a_exhaustive_reference.rs` | `a6cbf8737c554a63...` | 424 | phase6, hardening-A, hardening-B | unw:7 ass:2 | yes | CLEAN | - |
| 1141 | `kernel/tests/phase5-component-manifest/tests/validate/cm5a_memory_complexity.rs` | `9652294e13b64042...` | 28 | phase6, hardening-A, hardening-B | ass:3 | yes | CLEAN | - |
| 1142 | `kernel/tests/phase5-component-manifest/tests/validate/cm5a_permutation_campaign.rs` | `6d68d55ac01770c5...` | 174 | phase6, hardening-A, hardening-B | unw:8 ass:5 | yes | CLEAN | - |
| 1143 | `kernel/tests/phase5-component-manifest/tests/validate/cm5b_separation.rs` | `030a9e8f903815b9...` | 272 | phase6, hardening-A, hardening-B | unw:14 ass:14 | yes | CLEAN | - |
| 1144 | `kernel/tests/phase5-component-manifest/tests/validate/cm5b_v3_determinism.rs` | `98ce3fa51fe368e1...` | 73 | phase6, hardening-A, hardening-B | exp:1 ass:5 | yes | CLEAN | - |
| 1145 | `kernel/tests/phase5-component-manifest/tests/validate/cm5b_v3_fuzz_smoke.rs` | `8cb38f234a3e9c3c...` | 821 | phase6, hardening-A, hardening-B | unw:3 exp:12 pan:2 ass:52 | yes | CLEAN | - |
| 1146 | `kernel/tests/phase5-component-manifest/tests/validate/cm5b_validated_permutation.rs` | `0792e0b6eed8dd88...` | 192 | phase6, hardening-A, hardening-B | unw:11 pan:2 ass:7 | yes | CLEAN | - |
| 1147 | `kernel/tests/phase5-component-manifest/tests/validate/cm5c_v3_rejection_boundary.rs` | `9016f8122edcc2fe...` | 273 | phase6, hardening-A, hardening-B | unw:2 pan:1 ass:19 | yes | CLEAN | - |
| 1148 | `kernel/tests/phase5-component-manifest/tests/validate/cm7_corpus_semantic.rs` | `f32882ba88b5aad9...` | 82 | phase6, hardening-A, hardening-B | unw:5 pan:3 ass:5 | yes | CLEAN | - |
| 1149 | `kernel/tests/phase5-component-manifest/tests/validate/common/mod.rs` | `6baa16b46ae4cba2...` | 69 | phase6, hardening-A, hardening-B | unw:2 | yes | CLEAN | - |
| 1150 | `kernel/tests/phase5-fuzz/Cargo.toml` | `4ec6005a8a8334cc...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1151 | `kernel/tests/phase5-fuzz/fuzz/Cargo.toml` | `8db4bba92c2fa6f0...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1152 | `kernel/tests/phase5-fuzz/fuzz/fuzz_targets/acpi_rsdp_fuzz.rs` | `5ca3d225200cf6ed...` | 16 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1153 | `kernel/tests/phase5-fuzz/fuzz/fuzz_targets/dtb_envelope_fuzz.rs` | `6f756566062fa333...` | 16 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1154 | `kernel/tests/phase5-fuzz/fuzz/fuzz_targets/pci_config_fuzz.rs` | `94c882ffaae6ccff...` | 88 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1155 | `kernel/tests/phase5-fuzz/src/lib.rs` | `b95d5339c9d92c7f...` | 154 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1156 | `kernel/tests/phase5-platform-adapters/.cargo/config.toml` | `850d2a3307f949b9...` | 5 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1157 | `kernel/tests/phase5-platform-adapters/Cargo.toml` | `eab0375cfa5b71c1...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1158 | `kernel/tests/phase5-platform-adapters/src/common/mod.rs` | `55279f6e9ba7d2a2...` | 8 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1159 | `kernel/tests/phase5-platform-adapters/src/lib.rs` | `f818d50a46e1246e...` | 12 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1160 | `kernel/tests/phase5-platform-adapters/src/platform/adapters/mod.rs` | `d018a97167f81656...` | 84 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1161 | `kernel/tests/phase5-platform-adapters/src/platform/broker/mod.rs` | `aa5f52f8386a8330...` | 21 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1162 | `kernel/tests/phase5-platform-adapters/src/platform/mod.rs` | `3ec7bb597be9f155...` | 63 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1163 | `kernel/tests/phase5-platform-adapters/src/sandbox_tests/mod.rs` | `257765a740a60c51...` | 133 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1164 | `kernel/tests/phase5-platform-adapters/tests/corpus/README.md` | `5bd4c789b5550e6f...` | 21 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1165 | `kernel/tests/phase5-platform-adapters/tests_src/acpi_catalogue.rs` | `0a94e0990ef2c8c9...` | 1032 | phase6, hardening-A, hardening-B | unw:23 ass:55 | yes | CLEAN | - |
| 1166 | `kernel/tests/phase5-platform-adapters/tests_src/acpi_dmar.rs` | `f0fe97960fe4a2c2...` | 866 | phase6, hardening-A, hardening-B | unw:36 exp:2 ass:33 | yes | CLEAN | - |
| 1167 | `kernel/tests/phase5-platform-adapters/tests_src/acpi_interrupts.rs` | `a99609792a5dafbc...` | 595 | phase6, hardening-A, hardening-B | unw:9 exp:1 ass:47 | yes | CLEAN | - |
| 1168 | `kernel/tests/phase5-platform-adapters/tests_src/acpi_iort.rs` | `68315b884edc0add...` | 462 | phase6, hardening-A, hardening-B | unw:14 ass:21 | yes | CLEAN | - |
| 1169 | `kernel/tests/phase5-platform-adapters/tests_src/acpi_ivrs.rs` | `f5255028cb841302...` | 702 | phase6, hardening-A, hardening-B | unw:31 ass:27 | yes | CLEAN | - |
| 1170 | `kernel/tests/phase5-platform-adapters/tests_src/acpi_mcfg.rs` | `aeb7527db2dff530...` | 354 | phase6, hardening-A, hardening-B | unw:9 exp:1 ass:21 | yes | CLEAN | - |
| 1171 | `kernel/tests/phase5-platform-adapters/tests_src/acpi_numa.rs` | `0cac17b2a926cc2b...` | 565 | phase6, hardening-A, hardening-B | unw:19 exp:6 ass:28 | yes | CLEAN | - |
| 1172 | `kernel/tests/phase5-platform-adapters/tests_src/acpi_pci_device_routing.rs` | `e9c6d5f037672944...` | 2578 | phase6, hardening-A, hardening-B | unw:163 exp:1 pan:8 ass:188 | yes | CLEAN | - |
| 1173 | `kernel/tests/phase5-platform-adapters/tests_src/acpi_pci_msi.rs` | `3cfb459d858d3ce8...` | 3956 | phase6, hardening-A, hardening-B | unw:264 exp:7 pan:4 ass:84 | yes | CLEAN | - |
| 1174 | `kernel/tests/phase5-platform-adapters/tests_src/acpi_rsdp.rs` | `55945d2486f9ab34...` | 244 | phase6, hardening-A, hardening-B | unw:13 pan:1 ass:32 | yes | CLEAN | - |
| 1175 | `kernel/tests/phase5-platform-adapters/tests_src/acpi_semantic.rs` | `1b974b084f1ce9d3...` | 979 | phase6, hardening-A, hardening-B | unw:40 exp:14 pan:1 ass:50 | yes | CLEAN | - |
| 1176 | `kernel/tests/phase5-platform-adapters/tests_src/acpi_timers.rs` | `a9e6f597956132a2...` | 601 | phase6, hardening-A, hardening-B | unw:12 exp:1 ass:42 | yes | CLEAN | - |
| 1177 | `kernel/tests/phase5-platform-adapters/tests_src/adapter_contract.rs` | `2a30aa040a989125...` | 157 | phase6, hardening-A, hardening-B | unw:8 pan:1 ass:33 | yes | CLEAN | - |
| 1178 | `kernel/tests/phase5-platform-adapters/tests_src/common/mod.rs` | `1129b0761af4ebcc...` | 621 | phase6, hardening-A, hardening-B | unw:18 exp:1 | yes | CLEAN | - |
| 1179 | `kernel/tests/phase5-platform-adapters/tests_src/composition_conflicts.rs` | `55dced6ca93b6382...` | 945 | phase6, hardening-A, hardening-B | unw:159 pan:20 ass:61 | yes | CLEAN | - |
| 1180 | `kernel/tests/phase5-platform-adapters/tests_src/composition_order.rs` | `7ede007a510e920d...` | 587 | phase6, hardening-A, hardening-B | unw:94 pan:6 ass:67 | yes | CLEAN | - |
| 1181 | `kernel/tests/phase5-platform-adapters/tests_src/composition_resolution.rs` | `a92571d5c08db9b7...` | 416 | phase6, hardening-A, hardening-B | unw:68 pan:8 ass:30 | yes | CLEAN | - |
| 1182 | `kernel/tests/phase5-platform-adapters/tests_src/corpus_acceptance.rs` | `40b7198376c5399a...` | 463 | phase6, hardening-A, hardening-B | unw:8 exp:12 pan:5 ass:39 | yes | CLEAN | - |
| 1183 | `kernel/tests/phase5-platform-adapters/tests_src/cursor.rs` | `ca780354cb79d170...` | 196 | phase6, hardening-A, hardening-B | unw:24 pan:1 ass:52 | yes | CLEAN | - |
| 1184 | `kernel/tests/phase5-platform-adapters/tests_src/deterministic_mutation.rs` | `8d5cc5a5800dbead...` | 19 | phase6, hardening-A, hardening-B | ass:4 | yes | CLEAN | - |
| 1185 | `kernel/tests/phase5-platform-adapters/tests_src/dtb_header.rs` | `fb14e7d40474df94...` | 453 | phase6, hardening-A, hardening-B | unw:8 exp:1 pan:2 ass:40 | yes | CLEAN | - |
| 1186 | `kernel/tests/phase5-platform-adapters/tests_src/dtb_interrupts.rs` | `713745af9848e3d8...` | 463 | phase6, hardening-A, hardening-B | unw:4 exp:1 ass:22 | yes | CLEAN | - |
| 1187 | `kernel/tests/phase5-platform-adapters/tests_src/dtb_iommu.rs` | `614f7030bbff506d...` | 740 | phase6, hardening-A, hardening-B | unw:26 exp:2 pan:1 ass:23 | yes | CLEAN | - |
| 1188 | `kernel/tests/phase5-platform-adapters/tests_src/dtb_pci.rs` | `4df7070e7d28dc86...` | 328 | phase6, hardening-A, hardening-B | unw:7 exp:1 ass:10 | yes | CLEAN | - |
| 1189 | `kernel/tests/phase5-platform-adapters/tests_src/dtb_pci_device_routing.rs` | `1437427a96f48ae9...` | 1721 | phase6, hardening-A, hardening-B | unw:74 pan:16 ass:79 | yes | CLEAN | - |
| 1190 | `kernel/tests/phase5-platform-adapters/tests_src/dtb_pci_iommu.rs` | `43d1c7babb866cc2...` | 685 | phase6, hardening-A, hardening-B | unw:20 ass:30 | yes | CLEAN | - |
| 1191 | `kernel/tests/phase5-platform-adapters/tests_src/dtb_pci_msi.rs` | `732636ca1a0e30db...` | 1465 | phase6, hardening-A, hardening-B | unw:89 pan:2 ass:49 | yes | CLEAN | - |
| 1192 | `kernel/tests/phase5-platform-adapters/tests_src/dtb_reservations.rs` | `9278e75060f16fdb...` | 312 | phase6, hardening-A, hardening-B | unw:32 ass:36 | yes | CLEAN | - |
| 1193 | `kernel/tests/phase5-platform-adapters/tests_src/dtb_semantic.rs` | `7db973cd660aea65...` | 1512 | phase6, hardening-A, hardening-B | unw:60 exp:19 ass:58 | yes | CLEAN | - |
| 1194 | `kernel/tests/phase5-platform-adapters/tests_src/dtb_structure.rs` | `5d715a94361f18ed...` | 896 | phase6, hardening-A, hardening-B | unw:34 pan:14 ass:56 | yes | CLEAN | - |
| 1195 | `kernel/tests/phase5-platform-adapters/tests_src/dtb_timers.rs` | `91bd2bb909394e67...` | 1636 | phase6, hardening-A, hardening-B | unw:14 exp:1 ass:60 | yes | CLEAN | - |
| 1196 | `kernel/tests/phase5-platform-adapters/tests_src/fail_closed_negatives.rs` | `28bd9878d8b3cb8a...` | 214 | phase6, hardening-A, hardening-B | unw:8 ass:13 | yes | CLEAN | - |
| 1197 | `kernel/tests/phase5-platform-adapters/tests_src/final_cross_architecture_acceptance.rs` | `0949eb4fcf6909e2...` | 994 | phase6, hardening-A, hardening-B | unw:53 exp:12 ass:51 | yes | CLEAN | - |
| 1198 | `kernel/tests/phase5-platform-adapters/tests_src/fragment_cycles.rs` | `652db75cf07cd7b6...` | 216 | phase6, hardening-A, hardening-B | unw:54 pan:10 ass:7 | yes | CLEAN | - |
| 1199 | `kernel/tests/phase5-platform-adapters/tests_src/fragment_nodes.rs` | `a541369a961ae2e5...` | 407 | phase6, hardening-A, hardening-B | unw:42 exp:2 pan:3 ass:53 | yes | CLEAN | - |
| 1200 | `kernel/tests/phase5-platform-adapters/tests_src/fragment_relations.rs` | `e77d8c2f587306a8...` | 540 | phase6, hardening-A, hardening-B | unw:55 ass:25 | yes | CLEAN | - |
| 1201 | `kernel/tests/phase5-platform-adapters/tests_src/golden_vector_g3.rs` | `5a8ba75a6a090626...` | 160 | phase6, hardening-A, hardening-B | unw:11 ass:8 | yes | CLEAN | - |
| 1202 | `kernel/tests/phase5-platform-adapters/tests_src/host_mutation_campaign.rs` | `b1603e7104037a17...` | 357 | phase6, hardening-A, hardening-B | unw:8 pan:1 ass:1 | yes | CLEAN | - |
| 1203 | `kernel/tests/phase5-platform-adapters/tests_src/interrupt_timer_ids.rs` | `68c0a2d948ecb87c...` | 190 | phase6, hardening-A, hardening-B | unw:7 pan:1 ass:28 | yes | CLEAN | - |
| 1204 | `kernel/tests/phase5-platform-adapters/tests_src/interrupt_timer_reconciliation.rs` | `e589f4c772a53a7d...` | 1266 | phase6, hardening-A, hardening-B | unw:34 exp:4 pan:1 ass:98 | yes | CLEAN | - |
| 1205 | `kernel/tests/phase5-platform-adapters/tests_src/iommu_authority.rs` | `9571257c3bd67189...` | 147 | phase6, hardening-A, hardening-B | unw:23 exp:2 ass:29 | yes | CLEAN | - |
| 1206 | `kernel/tests/phase5-platform-adapters/tests_src/merge_failures.rs` | `507159ba4834cc7c...` | 542 | phase6, hardening-A, hardening-B | unw:78 pan:22 ass:18 | yes | CLEAN | - |
| 1207 | `kernel/tests/phase5-platform-adapters/tests_src/merge_relations.rs` | `3192ad61b7b10201...` | 471 | phase6, hardening-A, hardening-B | unw:54 pan:1 ass:15 | yes | CLEAN | - |
| 1208 | `kernel/tests/phase5-platform-adapters/tests_src/merge_success.rs` | `2b967265fafa163c...` | 845 | phase6, hardening-A, hardening-B | unw:115 ass:74 | yes | CLEAN | - |
| 1209 | `kernel/tests/phase5-platform-adapters/tests_src/msi_domain_authority.rs` | `8f4eaec39fc03930...` | 275 | phase6, hardening-A, hardening-B | unw:38 exp:2 pan:1 ass:41 | yes | CLEAN | - |
| 1210 | `kernel/tests/phase5-platform-adapters/tests_src/pci_bars.rs` | `484d6ec6458742e5...` | 379 | phase6, hardening-A, hardening-B | unw:23 pan:8 ass:18 atm:2 | yes | CLEAN | - |
| 1211 | `kernel/tests/phase5-platform-adapters/tests_src/pci_bridges.rs` | `32ad43200669d4b2...` | 551 | phase6, hardening-A, hardening-B | unw:66 pan:18 ass:39 | yes | CLEAN | - |
| 1212 | `kernel/tests/phase5-platform-adapters/tests_src/pci_capabilities.rs` | `3f4af266cb4dd85e...` | 414 | phase6, hardening-A, hardening-B | unw:34 pan:14 ass:24 atm:2 | yes | CLEAN | - |
| 1213 | `kernel/tests/phase5-platform-adapters/tests_src/pci_config_access.rs` | `e0ee218467b82f88...` | 248 | phase6, hardening-A, hardening-B | unw:22 pan:1 ass:22 atm:7 | yes | CLEAN | - |
| 1214 | `kernel/tests/phase5-platform-adapters/tests_src/pci_device_capabilities.rs` | `bc9751798b960954...` | 183 | phase6, hardening-A, hardening-B | unw:9 pan:2 ass:11 | yes | CLEAN | - |
| 1215 | `kernel/tests/phase5-platform-adapters/tests_src/pci_device_iommu.rs` | `753addd757547075...` | 295 | phase6, hardening-A, hardening-B | unw:24 ass:21 | yes | CLEAN | - |
| 1216 | `kernel/tests/phase5-platform-adapters/tests_src/pci_device_routing.rs` | `e5a15f1264432f76...` | 1128 | phase6, hardening-A, hardening-B | unw:86 pan:4 ass:32 | yes | CLEAN | - |
| 1217 | `kernel/tests/phase5-platform-adapters/tests_src/pci_device_routing_reconciliation.rs` | `a88428498ea68443...` | 1351 | phase6, hardening-A, hardening-B | unw:39 exp:4 pan:1 ass:61 | yes | CLEAN | - |
| 1218 | `kernel/tests/phase5-platform-adapters/tests_src/pci_enumeration.rs` | `76c777ac08fe37b5...` | 287 | phase6, hardening-A, hardening-B | unw:17 ass:23 | yes | CLEAN | - |
| 1219 | `kernel/tests/phase5-platform-adapters/tests_src/pci_enumeration_reconciliation.rs` | `6c7ce5ddac9cb771...` | 698 | phase6, hardening-A, hardening-B | unw:23 exp:5 pan:2 ass:57 | yes | CLEAN | - |
| 1220 | `kernel/tests/phase5-platform-adapters/tests_src/pci_extended_capabilities.rs` | `8a3814e75b2fad3a...` | 1602 | phase6, hardening-A, hardening-B | unw:89 pan:20 ass:102 atm:7 | yes | CLEAN | - |
| 1221 | `kernel/tests/phase5-platform-adapters/tests_src/pci_functions.rs` | `25a1234e72ec3d04...` | 599 | phase6, hardening-A, hardening-B | unw:48 pan:4 ass:55 | yes | CLEAN | - |
| 1222 | `kernel/tests/phase5-platform-adapters/tests_src/pci_host_ids.rs` | `237a35390a07375a...` | 100 | phase6, hardening-A, hardening-B | unw:17 ass:18 | yes | CLEAN | - |
| 1223 | `kernel/tests/phase5-platform-adapters/tests_src/pci_iommu_reconciliation.rs` | `3a99f0e820528fc6...` | 675 | phase6, hardening-A, hardening-B | unw:17 exp:1 ass:19 | yes | CLEAN | - |
| 1224 | `kernel/tests/phase5-platform-adapters/tests_src/pci_msi_composition.rs` | `ac886a4f8d42210b...` | 322 | phase6, hardening-A, hardening-B | unw:22 pan:1 ass:10 | yes | CLEAN | - |
| 1225 | `kernel/tests/phase5-platform-adapters/tests_src/pci_msi_reconciliation.rs` | `a7753663bece5f36...` | 1434 | phase6, hardening-A, hardening-B | unw:31 exp:11 ass:56 | yes | CLEAN | - |
| 1226 | `kernel/tests/phase5-platform-adapters/tests_src/pci_msi_routing.rs` | `f9b64a7bcfb38076...` | 245 | phase6, hardening-A, hardening-B | unw:29 pan:1 ass:27 | yes | CLEAN | - |
| 1227 | `kernel/tests/phase5-platform-adapters/tests_src/public_api_freeze.rs` | `5c4efc52b98f342d...` | 436 | phase6, hardening-A, hardening-B | unw:23 ass:13 | yes | CLEAN | - |
| 1228 | `kernel/tests/phase5-platform-adapters/tests_src/semantic_reconciliation.rs` | `3fba007b3eeb87ca...` | 566 | phase6, hardening-A, hardening-B | unw:25 exp:1 pan:2 ass:13 | yes | CLEAN | - |
| 1229 | `kernel/tests/phase5-platform-adapters/tests_src/semantic_source_objects.rs` | `658796b03fa0b6e1...` | 449 | phase6, hardening-A, hardening-B | unw:39 exp:5 pan:2 ass:43 | yes | CLEAN | - |
| 1230 | `kernel/tests/phase5-vfs-fuzz/Cargo.toml` | `e996eadde1a744e4...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1231 | `kernel/tests/phase5-vfs-fuzz/fuzz/Cargo.toml` | `48e531e61dcea0ab...` | 34 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1232 | `kernel/tests/phase5-vfs-fuzz/fuzz/fuzz_targets/fd_table_fuzz.rs` | `e9d0181741845a06...` | 63 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1233 | `kernel/tests/phase5-vfs-fuzz/fuzz/fuzz_targets/mount_fuzz.rs` | `c7fdfecc871717b6...` | 59 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1234 | `kernel/tests/phase5-vfs-fuzz/fuzz/fuzz_targets/path_fuzz.rs` | `52530cb4406e85e6...` | 29 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1235 | `kernel/tests/phase5-vfs-fuzz/src/lib.rs` | `2bf0bd145a4d9067...` | 1 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1236 | `kernel/tests/r01a-host/Cargo.toml [phase6, hardening-A]` | `117fd460ca439f26...` | 15 | phase6, hardening-A | - | yes | CLEAN | - |
| 1237 | `kernel/tests/r01a-host/Cargo.toml [hardening-B]` | `eb3124bfe803ce9a...` | 16 | hardening-B | - | yes | CLEAN | - |
| 1238 | `kernel/tests/r01a-host/src/lib.rs [phase6]` | `2f0276f8158d2b5d...` | 5241 | phase6 | uns:14 unw:317 exp:104 pan:13 ass:846 smut:2 atm:33 | yes | CLEAN | - |
| 1239 | `kernel/tests/r01a-host/src/lib.rs [hardening-B]` | `5377bf81d3a2933b...` | 5443 | hardening-B | uns:14 unw:317 exp:104 pan:13 ass:872 smut:2 atm:33 | yes | CLEAN | - |
| 1240 | `kernel/tests/r01a-host/src/lib.rs [hardening-A]` | `e7936340db7c5a42...` | 5385 | hardening-A | uns:14 unw:317 exp:104 pan:13 ass:859 smut:2 atm:33 | yes | CLEAN | - |
| 1241 | `kernel/tests/r01a-host/src/mm_s7a/mod.rs` | `f5e8619f4748a56d...` | 10 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1242 | `kernel/tests/r01a-host/src/phase2_tests.rs` | `0033b01d642a7561...` | 6 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1243 | `kernel/tests/r01a-host/src/phase2_tests/broker_negative_baseline.rs` | `e371d7d22fdcf65d...` | 46 | phase6, hardening-A, hardening-B | unw:2 exp:1 drp:1 | yes | CLEAN | - |
| 1244 | `kernel/tests/r01a-host/src/phase2_tests/golden_madt.rs` | `c0f2c54531338230...` | 181 | phase6, hardening-A, hardening-B | unw:2 pan:5 ass:21 | yes | CLEAN | - |
| 1245 | `kernel/tests/r01a-host/src/phase2_tests/manifest_immutability.rs` | `f59b96ddd20f2a0b...` | 113 | phase6, hardening-A, hardening-B | unw:10 exp:1 ass:8 drp:1 | yes | CLEAN | - |
| 1246 | `kernel/tests/r01a-host/src/phase2_tests/ownership.rs [hardening-B]` | `30a790634d40c795...` | 162 | hardening-B | unw:3 exp:6 pan:2 ass:9 | yes | CLEAN | - |
| 1247 | `kernel/tests/r01a-host/src/phase2_tests/ownership.rs [phase6, hardening-A]` | `bbe406a219a12671...` | 148 | phase6, hardening-A | unw:3 exp:4 pan:2 ass:9 | yes | CLEAN | - |
| 1248 | `kernel/tests/r01a-host/src/phase2_tests/pmm_reservation.rs` | `1661b992c4aeb235...` | 224 | phase6, hardening-A, hardening-B | uns:6 unw:6 exp:2 ass:18 | yes | CLEAN | - |
| 1249 | `kernel/tests/r01a-host/src/phase3_tests.rs [hardening-B]` | `51541fda9469d5c0...` | 8 | hardening-B | clean | yes | CLEAN | - |
| 1250 | `kernel/tests/r01a-host/src/phase3_tests.rs [phase6, hardening-A]` | `5c4c5ab134d207d8...` | 7 | phase6, hardening-A | clean | yes | CLEAN | - |
| 1251 | `kernel/tests/r01a-host/src/phase3_tests/amd_encoding.rs` | `0d7388ee6c6b1380...` | 130 | phase6, hardening-A, hardening-B | ass:30 | yes | CLEAN | - |
| 1252 | `kernel/tests/r01a-host/src/phase3_tests/authority.rs` | `5aa69684ff175824...` | 216 | phase6, hardening-A, hardening-B | exp:17 ass:21 | yes | CLEAN | - |
| 1253 | `kernel/tests/r01a-host/src/phase3_tests/authority_gate.rs` | `0594f7e2b2e62083...` | 117 | phase6, hardening-A, hardening-B | exp:6 ass:7 | yes | CLEAN | - |
| 1254 | `kernel/tests/r01a-host/src/phase3_tests/dmar_ivrs.rs` | `59a472a191c403ce...` | 407 | phase6, hardening-A, hardening-B | exp:6 pan:4 ass:57 | yes | CLEAN | - |
| 1255 | `kernel/tests/r01a-host/src/phase3_tests/iommu_bounds.rs` | `539637aa777223de...` | 123 | hardening-B | ass:17 | yes | CLEAN | - |
| 1256 | `kernel/tests/r01a-host/src/phase3_tests/ownership_iommu.rs` | `fb145a34f845750b...` | 302 | phase6, hardening-A, hardening-B | unw:6 exp:19 ass:21 | yes | CLEAN | - |
| 1257 | `kernel/tests/r01a-host/src/phase3_tests/selftest.rs` | `cc9e8a03562af782...` | 150 | phase6, hardening-A, hardening-B | exp:11 ass:13 | yes | CLEAN | - |
| 1258 | `kernel/tests/r01a-host/src/platform/broker/mod.rs` | `18f08349d6dc01ff...` | 45 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1259 | `kernel/tests/r01a-host/src/platform/broker/tests.rs [phase6, hardening-A]` | `539cfaa691e64bd5...` | 189 | phase6, hardening-A | unw:14 exp:5 ass:9 drp:1 | yes | CLEAN | - |
| 1260 | `kernel/tests/r01a-host/src/platform/broker/tests.rs [hardening-B]` | `64e501035eaef43f...` | 238 | hardening-B | unw:18 exp:6 ass:11 drp:1 | yes | CLEAN | - |
| 1261 | `kernel/tests/r01a-host/src/platform/mod.rs` | `62089c311a660029...` | 85 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1262 | `kernel/tests/r01a-host/src/platform/synthetic/acpi_like.rs` | `53adea6ebdf07ec5...` | 169 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1263 | `kernel/tests/r01a-host/src/platform/synthetic/device_tree_like.rs` | `ad9b364e4097c2e1...` | 161 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1264 | `kernel/tests/r01a-host/src/platform/synthetic/fixtures.rs` | `c00aea4462fe868d...` | 641 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1265 | `kernel/tests/r01a-host/src/platform/synthetic/mod.rs` | `2bd3f6bc034f703d...` | 12 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1266 | `kernel/tests/r01a-host/src/pm_tests.rs` | `f3ae7f01945f071f...` | 24 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1267 | `kernel/tests/r01a-host/src/pm_tests/canonical_equivalence.rs` | `b0bcd09bcf8a2de3...` | 326 | phase6, hardening-A, hardening-B | unw:42 exp:6 pan:2 ass:20 | yes | CLEAN | - |
| 1268 | `kernel/tests/r01a-host/src/pm_tests/canonical_negative.rs` | `c507a831927c2414...` | 629 | phase6, hardening-A, hardening-B | unw:1 exp:3 ass:60 | yes | CLEAN | - |
| 1269 | `kernel/tests/r01a-host/src/pm_tests/canonical_relations.rs` | `6e4f346a7176a5ec...` | 345 | phase6, hardening-A, hardening-B | unw:131 ass:23 | yes | CLEAN | - |
| 1270 | `kernel/tests/r01a-host/src/pm_tests/capacity_contract.rs` | `862b896d8f276de1...` | 119 | phase6, hardening-A, hardening-B | unw:9 exp:2 pan:4 ass:26 | yes | CLEAN | - |
| 1271 | `kernel/tests/r01a-host/src/pm_tests/capacity_limits.rs` | `b31cf5eb72c270fb...` | 86 | phase6, hardening-A, hardening-B | unw:4 ass:6 | yes | CLEAN | - |
| 1272 | `kernel/tests/r01a-host/src/pm_tests/fixtures.rs` | `a9a139a24389e9c2...` | 575 | phase6, hardening-A, hardening-B | unw:66 exp:6 ass:81 | yes | CLEAN | - |
| 1273 | `kernel/tests/r01a-host/src/pm_tests/footprint.rs` | `1c4b735055f2a7a7...` | 42 | phase6, hardening-A, hardening-B | ass:12 | yes | CLEAN | - |
| 1274 | `kernel/tests/r01a-host/src/pm_tests/graph_construction.rs` | `5778a482abc3bc56...` | 58 | phase6, hardening-A, hardening-B | unw:7 ass:5 | yes | CLEAN | - |
| 1275 | `kernel/tests/r01a-host/src/pm_tests/graph_validation.rs` | `c3abb4124918eb1f...` | 59 | phase6, hardening-A, hardening-B | unw:3 ass:3 | yes | CLEAN | - |
| 1276 | `kernel/tests/r01a-host/src/pm_tests/hierarchy_cycles.rs` | `e026a9552c046888...` | 313 | phase6, hardening-A, hardening-B | unw:12 exp:48 ass:14 | yes | CLEAN | - |
| 1277 | `kernel/tests/r01a-host/src/pm_tests/identity_and_duplicates.rs` | `7cb454fce5b817cc...` | 508 | phase6, hardening-A, hardening-B | unw:20 exp:34 pan:2 ass:40 | yes | CLEAN | - |
| 1278 | `kernel/tests/r01a-host/src/pm_tests/local_property_validation.rs` | `4606c322fe53d9e2...` | 701 | phase6, hardening-A, hardening-B | unw:38 ass:46 | yes | CLEAN | - |
| 1279 | `kernel/tests/r01a-host/src/pm_tests/malformed_inputs.rs` | `88c5b59695dd14ac...` | 23 | phase6, hardening-A, hardening-B | unw:1 ass:1 | yes | CLEAN | - |
| 1280 | `kernel/tests/r01a-host/src/pm_tests/memory_overlap.rs` | `157ffbec0adbb5cb...` | 430 | phase6, hardening-A, hardening-B | unw:57 ass:24 | yes | CLEAN | - |
| 1281 | `kernel/tests/r01a-host/src/pm_tests/pm2_interrupt_routing.rs` | `9921bf7efa97244e...` | 154 | phase6, hardening-A, hardening-B | exp:10 ass:23 | yes | CLEAN | - |
| 1282 | `kernel/tests/r01a-host/src/pm_tests/pm3_device_tree.rs` | `cba72893a0d8d566...` | 179 | phase6, hardening-A, hardening-B | exp:13 ass:17 | yes | CLEAN | - |
| 1283 | `kernel/tests/r01a-host/src/pm_tests/portability_contract.rs` | `791cc68dbedf1871...` | 23 | phase6, hardening-A, hardening-B | ass:3 | yes | CLEAN | - |
| 1284 | `kernel/tests/r01a-host/src/pm_tests/public_api.rs` | `75f783166f987dc3...` | 119 | phase6, hardening-A, hardening-B | unw:17 ass:4 | yes | CLEAN | - |
| 1285 | `kernel/tests/r01a-host/src/pm_tests/query_api.rs` | `129479fa068598f7...` | 958 | phase6, hardening-A, hardening-B | unw:124 pan:3 ass:90 | yes | CLEAN | - |
| 1286 | `kernel/tests/r01a-host/src/pm_tests/relation_cardinality.rs` | `58c26daff6c902ad...` | 566 | phase6, hardening-A, hardening-B | unw:113 ass:42 | yes | CLEAN | - |
| 1287 | `kernel/tests/r01a-host/src/pm_tests/relation_matrix.rs` | `dcb686df01bba2b9...` | 446 | phase6, hardening-A, hardening-B | unw:13 exp:2 ass:18 | yes | CLEAN | - |
| 1288 | `kernel/tests/r01a-host/src/virtio_test_support/byte_memory.rs` | `3811f81db1f3152f...` | 655 | phase6, hardening-A, hardening-B | exp:1 | yes | CLEAN | - |
| 1289 | `kernel/tests/r01a-host/src/virtio_test_support/mod.rs` | `1a52eeb55b1cbad4...` | 36 | phase6, hardening-A, hardening-B | ass:2 | yes | CLEAN | - |
| 1290 | `kernel/tests/r01a-host/src/virtio_test_support/recording_memory.rs` | `f4bbbf556faed874...` | 180 | phase6, hardening-A, hardening-B | exp:1 | yes | CLEAN | - |
| 1291 | `kernel/tests/r01a-host/src/virtio_tests/core/device_owned_status_r5.rs` | `46d87f80e6a7db80...` | 148 | phase6, hardening-A, hardening-B | unw:22 ass:17 | yes | CLEAN | - |
| 1292 | `kernel/tests/r01a-host/src/virtio_tests/core/feature_negotiation_r1.rs` | `057f53d771aaa822...` | 221 | phase6, hardening-A, hardening-B | unw:41 ass:16 | yes | CLEAN | - |
| 1293 | `kernel/tests/r01a-host/src/virtio_tests/core/feature_status_negative.rs` | `446582aec56dd75c...` | 183 | phase6, hardening-A, hardening-B | unw:31 ass:20 | yes | CLEAN | - |
| 1294 | `kernel/tests/r01a-host/src/virtio_tests/core/mod.rs` | `5cf42339f1dc42a7...` | 6 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1295 | `kernel/tests/r01a-host/src/virtio_tests/core/status_atomicity_r0.rs` | `b9069ab4ee654856...` | 169 | phase6, hardening-A, hardening-B | unw:15 ass:18 | yes | CLEAN | - |
| 1296 | `kernel/tests/r01a-host/src/virtio_tests/core/vio7a_packed_features.rs` | `e3f22cceefc4224f...` | 92 | phase6, hardening-A, hardening-B | uns:1 unw:7 ass:10 | yes | CLEAN | - |
| 1297 | `kernel/tests/r01a-host/src/virtio_tests/driver_simulation.rs` | `d0b49ac3a2b9a647...` | 138 | phase6, hardening-A, hardening-B | ass:15 | yes | CLEAN | - |
| 1298 | `kernel/tests/r01a-host/src/virtio_tests/handoff.rs` | `30b77262654da15c...` | 183 | phase6, hardening-A, hardening-B | unw:10 exp:5 ass:19 | yes | CLEAN | - |
| 1299 | `kernel/tests/r01a-host/src/virtio_tests/iommu_integration.rs` | `51e529f847f7768c...` | 130 | phase6, hardening-A, hardening-B | unw:7 ass:10 | yes | CLEAN | - |
| 1300 | `kernel/tests/r01a-host/src/virtio_tests/mod.rs` | `4fc906ef3f7450ac...` | 12 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1301 | `kernel/tests/r01a-host/src/virtio_tests/queue/mod.rs` | `3448946024b137a7...` | 14 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1302 | `kernel/tests/r01a-host/src/virtio_tests/queue/support/mod.rs` | `59a827af77dea144...` | 1 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1303 | `kernel/tests/r01a-host/src/virtio_tests/queue/support/vio7ar2_evidence_fixture.rs` | `9f3def6fc7b65fea...` | 619 | phase6, hardening-A, hardening-B | unw:23 ass:7 drp:1 | yes | CLEAN | - |
| 1304 | `kernel/tests/r01a-host/src/virtio_tests/queue/vio2_acceptance.rs` | `3f6419582594c5cd...` | 536 | phase6, hardening-A, hardening-B | unw:85 ass:56 | yes | CLEAN | - |
| 1305 | `kernel/tests/r01a-host/src/virtio_tests/queue/vio3_chains.rs` | `9693d95a7e436e2a...` | 193 | phase6, hardening-A, hardening-B | unw:17 ass:8 | yes | CLEAN | - |
| 1306 | `kernel/tests/r01a-host/src/virtio_tests/queue/vio3_r0_regressions.rs` | `25ac921797dae533...` | 404 | phase6, hardening-A, hardening-B | unw:36 pan:1 ass:19 | yes | CLEAN | - |
| 1307 | `kernel/tests/r01a-host/src/virtio_tests/queue/vio3_r1_authority.rs` | `67f1b5a9de8614e3...` | 359 | phase6, hardening-A, hardening-B | unw:47 pan:1 ass:25 todo:2 | yes | CLEAN | - |
| 1308 | `kernel/tests/r01a-host/src/virtio_tests/queue/vio4_ring.rs` | `13691ad1a1361748...` | 693 | phase6, hardening-A, hardening-B | unw:117 pan:9 ass:54 drp:2 | yes | CLEAN | - |
| 1309 | `kernel/tests/r01a-host/src/virtio_tests/queue/vio4r4_memory_domain.rs` | `34d7bca33b2648a8...` | 431 | phase6, hardening-A, hardening-B | unw:65 pan:6 ass:27 drp:3 | yes | CLEAN | - |
| 1310 | `kernel/tests/r01a-host/src/virtio_tests/queue/vio7a_packed_acceptance.rs` | `db35dc866e7c84c9...` | 1038 | phase6, hardening-A, hardening-B | uns:3 unw:77 exp:1 pan:3 ass:81 | yes | CLEAN | - |
| 1311 | `kernel/tests/r01a-host/src/virtio_tests/queue/vio7a_r1_authority.rs` | `db80c3d3d153f096...` | 968 | phase6, hardening-A, hardening-B | uns:6 unw:83 exp:15 pan:7 ass:69 fgt:2 drp:2 | yes | CLEAN | - |
| 1312 | `kernel/tests/r01a-host/src/virtio_tests/queue/vio7a_r2_format_event_debug.rs` | `33a88b86b3b568b9...` | 1015 | phase6, hardening-A, hardening-B | uns:1 unw:90 pan:2 ass:73 drp:1 | yes | CLEAN | - |
| 1313 | `kernel/tests/r01a-host/src/virtio_tests/queue/vio7b_packed_completion.rs` | `0e6c96370579e771...` | 751 | phase6, hardening-A, hardening-B | unw:63 exp:2 pan:8 ass:57 | yes | CLEAN | - |
| 1314 | `kernel/tests/r01a-host/src/virtio_tests/queue/vio7b_packed_notification.rs` | `3c80b0ee5755dab4...` | 363 | phase6, hardening-A, hardening-B | unw:43 ass:15 | yes | CLEAN | - |
| 1315 | `kernel/tests/r01a-host/src/virtio_tests/queue/vio8_api_surface.rs` | `3f194e09b49cb3af...` | 400 | phase6, hardening-A, hardening-B | uns:1 unw:51 pan:2 ass:15 | yes | CLEAN | - |
| 1316 | `kernel/tests/r01a-host/src/virtio_tests/transport.rs` | `ba52432902b8aba5...` | 175 | phase6, hardening-A, hardening-B | unw:3 exp:4 ass:33 | yes | CLEAN | - |
| 1317 | `kernel/tests/r02bi3ar2-fuzz/Cargo.toml` | `447123bf95a306e9...` | 15 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1318 | `kernel/tests/r02bi3ar2-fuzz/fuzz/Cargo.toml` | `d153712566a7f07c...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1319 | `kernel/tests/r02bi3ar2-fuzz/fuzz/fuzz_targets/madt_normalize.rs` | `3dd41d6d08f6b9dd...` | 90 | phase6, hardening-A, hardening-B | unw:2 ass:6 | yes | CLEAN | - |
| 1320 | `kernel/tests/r02bi3ar2-fuzz/fuzz/fuzz_targets/op_sequence.rs` | `71e9ae218257388c...` | 206 | phase6, hardening-A, hardening-B | uns:2 unw:1 ass:21 | yes | CLEAN | - |
| 1321 | `kernel/tests/r02bi3ar2-fuzz/fuzz/fuzz_targets/word_classifier.rs` | `a34f57848f55a2a2...` | 165 | phase6, hardening-A, hardening-B | ass:11 | yes | CLEAN | - |
| 1322 | `kernel/tests/r02bi3ar2-fuzz/src/lib.rs` | `03eabeff6cd3d4b8...` | 32 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1323 | `.cargo/config.toml` | `9f6b7f1f0613d066...` | 19 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1324 | `Cargo.toml` | `ce77d6b3b4339eec...` | 26 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1325 | `agent.ld` | `f8b696f316bf2770...` | 38 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1326 | `crates/microtensor-core/Cargo.toml` | `3c7b01993bbbaece...` | 37 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1327 | `crates/microtensor-kv-cache/Cargo.toml` | `f45f1b168eb5ce38...` | 14 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1328 | `crates/veridian-vfs-core/Cargo.toml` | `6472c521d7b2e06d...` | 20 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1329 | `crates/virtio-blk-driver/Cargo.toml` | `2f4115c0786b9e41...` | 8 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1330 | `kernel/Cargo.toml [hardening-B]` | `77bf1ca306e34f61...` | 131 | hardening-B | - | yes | CLEAN | - |
| 1331 | `kernel/Cargo.toml [phase6, hardening-A]` | `f978248fb4a12963...` | 129 | phase6, hardening-A | - | yes | CLEAN | - |
| 1332 | `kernel/linker.ld` | `e43581abf3f62d10...` | 73 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1333 | `libveridian/Cargo.toml` | `3f174d3880aff720...` | 11 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1334 | `llm_agent/Cargo.toml` | `d70995617f4aec16...` | 12 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1335 | `read_elf/Cargo.toml` | `7111e283f2e3b152...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1336 | `registry/Cargo.toml` | `664a5128b8873d47...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1337 | `rust-toolchain.toml` | `973e644b5e87baf1...` | 4 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1338 | `shared/Cargo.toml` | `a5dfd1f62bbc39ee...` | 7 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1339 | `tools/audit_iommu_cfg_split.sh` | `50f4e14d2dbbbb37...` | 222 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1340 | `tools/closure_boot_matrix.sh` | `e10910635a24689c...` | 125 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1341 | `tools/create-disk.ps1` | `914971ba5920fcb9...` | 284 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1342 | `tools/fuzz-phase3.sh` | `01e30117e788b0e1...` | 61 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1343 | `tools/fuzz-phase4.sh` | `d688826167297e97...` | 51 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1344 | `tools/fuzz-r02bi3ar2.sh` | `6a90646699d93f62...` | 65 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1345 | `tools/gen-font8x16.py` | `af52bd24b4755460...` | 242 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1346 | `tools/generate_dummy.py` | `871bd72f4ff8a466...` | 30 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1347 | `tools/phase2_boot_run.sh` | `33dc94c17f59c000...` | 140 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1348 | `tools/phase4_matrix.sh` | `3385a5414c81256d...` | 71 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1349 | `tools/phase5_matrix_recon.sh` | `cf5fc9b48b81b3e3...` | 93 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1350 | `tools/phase5_vfs_capability_negative_tests.sh` | `8512a2e7c4b7f909...` | 90 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1351 | `tools/phase5_vfs_fuzz.sh` | `a2e25bd89ac09aa8...` | 54 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1352 | `tools/phase5_vfs_ws4_canon1_matrix.sh` | `467efde488a671b5...` | 79 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1353 | `tools/phase5_ws4_canon1_matrix.sh` | `0b073d7902dbd392...` | 74 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1354 | `tools/run-iommu-kvm.sh` | `755fc472bc8852f3...` | 315 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1355 | `tools/run-phase4-virtio.sh` | `21add636980f3194...` | 334 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1356 | `tools/run-qemu-linux-kvm.sh` | `4de692ba8cd2883d...` | 510 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1357 | `tools/run-qemu.ps1` | `813f44f1da37f15b...` | 557 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1358 | `tools/run-r02b-ilc-kvm.sh` | `c1373fca8d8def07...` | 274 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1359 | `tools/run-r02bi3a-kvm.sh` | `a9a61815f3c7ae02...` | 274 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1360 | `tools/run-r02bi3af-kvm.sh` | `36f4d771e89dd799...` | 274 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1361 | `tools/run-r02bi3ar2-kvm.sh` | `d18f867c67f80a41...` | 315 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1362 | `tools/s10_matrix.sh` | `81cf3e1aa0ecf1e2...` | 71 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1363 | `tools/test-verify-r02b-ilc-log.sh` | `c4d770692ecf9d6c...` | 193 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1364 | `tools/test-verify-r02bi3af-log.sh` | `7e2382c5ee7e319c...` | 113 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1365 | `tools/test-verify-r02bi3ar2-log.sh` | `f667fa82d0b42b70...` | 177 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1366 | `tools/validate_phase1.ps1` | `7e12b22374022bd3...` | 211 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1367 | `tools/validate_phase1.sh` | `52fa240a96601e3d...` | 174 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1368 | `tools/validate_phase2.ps1` | `2f327a078f78bd60...` | 241 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1369 | `tools/validate_phase2.sh` | `e824bc6c31fa1969...` | 184 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1370 | `tools/validate_phase3.ps1` | `6eaae72e93cd5f89...` | 213 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1371 | `tools/validate_phase3.sh` | `32920f1ab1f1341e...` | 177 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1372 | `tools/validate_phase4.ps1` | `ebbea63d9adea7ea...` | 207 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1373 | `tools/validate_phase4.sh` | `d8292985567c58ed...` | 175 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1374 | `tools/validate_phase5_guest_control.ps1` | `b4c8d9255600f1ec...` | 164 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1375 | `tools/validate_phase5_guest_control.sh` | `8d13c9d5d33bf04b...` | 147 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1376 | `tools/validate_phase5_recon.ps1` | `12711f1f891482ea...` | 211 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1377 | `tools/validate_phase5_recon.sh` | `01ab22cd42f1023c...` | 179 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1378 | `tools/validate_phase5_vfs.ps1` | `59d393f965623c1d...` | 139 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1379 | `tools/validate_phase5_vfs.sh` | `b818dc094eab022b...` | 175 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1380 | `tools/verify-r01c2-log.ps1` | `aa39ed8acbbcd10d...` | 36 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1381 | `tools/verify-r01d-log.ps1` | `1cf7ef559b1a4fef...` | 55 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1382 | `tools/verify-r01e-log.ps1` | `ac4d7f3b9a499392...` | 29 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1383 | `tools/verify-r02a-log.ps1` | `f61ec27f71d38605...` | 42 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1384 | `tools/verify-r02a1-log.ps1` | `478413a64c798675...` | 47 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1385 | `tools/verify-r02b-ilc-log.sh` | `d2f0d40891b0b7e4...` | 188 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1386 | `tools/verify-r02bi2-log.ps1` | `8a7265fc1bdb5bd3...` | 40 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1387 | `tools/verify-r02bi3a-log.ps1` | `8dbbde6362fe7eaf...` | 37 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1388 | `tools/verify-r02bi3a-log.sh` | `819495a4e5781c5a...` | 107 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1389 | `tools/verify-r02bi3af-log.sh` | `575e6a54bc0395df...` | 202 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1390 | `tools/verify-r02bi3af0e-log.sh` | `d564f3b8cec0a602...` | 77 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1391 | `tools/verify-r02bi3af0w-log.sh` | `c643b0ef4f8163bb...` | 77 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1392 | `tools/verify-r02bi3ar2-log.sh` | `083f0cec22c489ad...` | 309 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1393 | `tools/verify-r02bi3ar2-production.sh` | `1c46b8d25dfd55b8...` | 121 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1394 | `vision_agent/Cargo.toml` | `6539cd741d8cbaa4...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1395 | `ARCHITECTURE.md` | `75f742be214e5914...` | 37 | phase6 | - | yes | CLEAN | - |
| 1396 | `DECISIONS.md` | `4be00361b7da0a53...` | 25 | phase6 | - | yes | CLEAN | - |
| 1397 | `HANDOFF.md` | `95fde2e6f123bcf0...` | 96 | phase6 | - | yes | CLEAN | - |
| 1398 | `PLAN-CLOSURE.md` | `39a0bb8fd21e850c...` | 724 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1399 | `PLAN-I3B.md` | `5d4f9ca50083b6da...` | 118 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1400 | `PLAN-PHASE2-IMPL.md` | `dcd8bc5eefd772da...` | 233 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1401 | `PLAN-PHASE3-IMPL.md` | `0acc5f0c563511a6...` | 213 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1402 | `PLAN-PHASE4-IMPL.md` | `b1081b0ff2d89719...` | 175 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1403 | `PLAN-PHASE4-R1R8.md` | `66592aba3127a335...` | 148 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1404 | `PLAN-PHASE6.md` | `bbc42430501742fd...` | 456 | phase6, hardening-B | - | yes | CLEAN | - |
| 1405 | `PLAN.md [phase6, hardening-A]` | `159bf63e5550da68...` | 526 | phase6, hardening-A | - | yes | CLEAN | - |
| 1406 | `PLAN.md [hardening-B]` | `cc97eb61b1325e64...` | 430 | hardening-B | - | yes | CLEAN | - |
| 1407 | `README.md` | `65a23d387c3e6b6a...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1408 | `REVIEW-I3B.md` | `9f1b6a3a130712a0...` | 297 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1409 | `REVIEW.md` | `d7897396535d71b5...` | 149 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1410 | `Relatorio-Sincronizacao-Contexto.md` | `299e5b7f6c90c056...` | 274 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1411 | `SUBMISSION-PHASE5-RECON.md` | `4582b9d882159d95...` | 159 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1412 | `docs/PUBLICATION-1.md` | `d1cfacb987c1006a...` | 58 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1413 | `docs/phase-11_5-linux-guest-payload.md` | `e3f984fa2391eec7...` | 124 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1414 | `docs/ring0/ABI_POLICY.md` | `0dc04946204f416c...` | 31 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1415 | `docs/ring0/HARDWARE_SUPPORT_POLICY.md` | `c2456e0e09528def...` | 84 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1416 | `docs/ring0/HYPERVISOR_STATE.md` | `1a2e3b28b3e0ea95...` | 55 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1417 | `docs/ring0/IOMMU_STATE.md` | `b168c6d32cc60cce...` | 44 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1418 | `docs/ring0/KERNEL_INVARIANTS.md` | `0884b584c3bceef7...` | 273 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1419 | `docs/ring0/R0_1C_1_MPMC_MAILBOX_CONTRACT.md` | `c33bd339e92c8c08...` | 89 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1420 | `docs/ring0/R0_1C_2_SMP_OWNERSHIP_CONTRACT.md` | `8e32587815fc8148...` | 87 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1421 | `docs/ring0/R0_1D_TLB_SHOOTDOWN_CONTRACT.md` | `b1785e1a835df429...` | 79 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1422 | `docs/ring0/R0_1E_BASE_BOOT_STABILIZATION.md` | `02d432e794986ddf...` | 48 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1423 | `docs/ring0/R0_2A_1_TOPOLOGY_RECONCILIATION.md` | `4d7a62a2be19c2fb...` | 70 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1424 | `docs/ring0/R0_2A_MADT_TOPOLOGY_CONTRACT.md` | `fe0928f1c55ec25e...` | 80 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1425 | `docs/ring0/R0_2B_I1_LOGICAL_CPU_INTEGRATION.md` | `cbd153ddf80caec6...` | 48 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1426 | `docs/ring0/R0_2B_I2_BOOTSTRAP_SLOT_CONTRACT.md` | `6292834ccd6d8fa6...` | 26 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1427 | `docs/ring0/R0_2B_I3AF0E_HPET_TEMPORARY_ENABLE_CONTRACT.md` | `2b8f30955ec098a5...` | 82 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1428 | `docs/ring0/R0_2B_I3AF0W_PM_TIMER_WATCHDOG_CONTRACT.md` | `c4d60209e5b546ee...` | 118 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1429 | `docs/ring0/R0_2B_I3AF0_HPET_PREREQUISITE_CONTRACT.md` | `c659204343e2d5e2...` | 217 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1430 | `docs/ring0/R0_2B_I3AF_HPET_TSC_CALIBRATION_CONTRACT.md` | `af93d9a1f6c8b676...` | 83 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1431 | `docs/ring0/R0_2B_I3AR2_LINEARIZABLE_POST_INIT_ADMISSION_HANDOFF.md` | `51b8c7a44a1ee2a7...` | 587 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1432 | `docs/ring0/R0_2B_I3AR_POST_INIT_DEADLINE_RELIABILITY_HANDOFF.md` | `215e3bd072872bcd...` | 174 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1433 | `docs/ring0/R0_2B_I3A_F_PRE_IF_TSC_CALIBRATION_HANDOFF.md` | `81032e186f4e485c...` | 116 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1434 | `docs/ring0/R0_2B_I3A_KVM_EXTERNAL_VALIDATION.md` | `1902f321d1a401b6...` | 81 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1435 | `docs/ring0/R0_2B_I3A_PRE_IF_DEADLINE_CONTRACT.md` | `c4b8e4c84d82f3e8...` | 41 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1436 | `docs/ring0/R0_2B_I3B_ENTRY_GATE_REVIEW.md` | `a291c43b219ab607...` | 116 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1437 | `docs/ring0/R0_2B_ILC_A1_SELECTED_TARGET_CARDINALITY_CONTRACT.md` | `e7528922cffbb7dd...` | 91 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1438 | `docs/ring0/R0_2B_ILC_A1_SELECTED_TARGET_CARDINALITY_HANDOFF.md` | `3882f73caae46790...` | 126 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1439 | `docs/ring0/R0_2B_ILD_LEGACY_BOOTSTRAP_DEADLINE_CORRECTIVE_HANDOFF.md` | `8425b9020199d1d6...` | 187 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1440 | `docs/ring0/R0_2B_ILD_LEGACY_RUNTIME_POLICY_HANDOFF.md` | `134f3975999ea523...` | 105 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1441 | `docs/ring0/R0_2B_SMP_BOOTSTRAP_PLAN.md` | `60f58b4759f5089a...` | 203 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1442 | `docs/ring0/R0_2B_TEST_MODEL_CONTRACT.md` | `47fd108349352e69...` | 96 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1443 | `docs/ring0/README.md` | `98431267bf1c2268...` | 36 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1444 | `docs/ring0/RING0_CHARTER.md` | `b08c1b49749cc20b...` | 30 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1445 | `docs/ring0/RING0_COMPONENT_INVENTORY.md` | `b8e6d07ffcc83597...` | 134 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1446 | `docs/ring0/RING0_ROADMAP.md` | `7b3b44dd5538cefd...` | 339 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1447 | `docs/ring0/RING0_SCOPE.md` | `6696dfe9495d48fb...` | 37 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1448 | `docs/ring0/THREAT_MODEL.md` | `97f2d582e3dd27d2...` | 189 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1449 | `docs/ring0/UNSAFE_INVENTORY.md` | `4af9336f1513ec3c...` | 59 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1450 | `docs/ring0/decisions/ADR-0001-CPTR-IDENTITY-AND-SLOT-REUSE.md` | `62759b43d1e1c12e...` | 107 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1451 | `docs/ring0/decisions/ADR-0002-SHAREDFRAME-LIFECYCLE.md` | `a92075fefd3cdbff...` | 66 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1452 | `docs/ring0/decisions/ADR-0003-MADT-DRIVEN-SMP-BOOTSTRAP.md` | `01232e7184b57ee1...` | 113 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1453 | `kernel/docs/ARCH-DECISION-2.md` | `e1b6c19334189c7d...` | 61 | phase6, hardening-B | - | yes | CLEAN | - |
| 1454 | `kernel/docs/hardening/FINDINGS-A.md` | `01feddd11e29ada5...` | 466 | hardening-A, hardening-B | - | yes | CLEAN | - |
| 1455 | `kernel/docs/hardening/FINDINGS-B.md` | `9fe08964f3fe8da5...` | 295 | hardening-B | - | yes | CLEAN | - |
| 1456 | `kernel/docs/hardening/MERGE-REPORT.md` | `e7664d437654f1d1...` | 94 | hardening-B | - | yes | CLEAN | - |
| 1457 | `kernel/docs/hardening/PLAN-A.md` | `11bb08226b6d3b5d...` | 86 | hardening-A, hardening-B | - | yes | CLEAN | - |
| 1458 | `kernel/docs/hardening/TEST-GATE.md` | `34b2d8edd8201610...` | 133 | phase6, hardening-B | - | yes | CLEAN | - |
| 1459 | `kernel/docs/phase2/MERGE-MAP.md` | `56887e73b57f6ba2...` | 167 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1460 | `kernel/docs/phase2/PHASE2-SANDBOX-PROVENANCE.md` | `b4919274b9c5d9af...` | 22 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1461 | `kernel/docs/phase4/MERGE-MAP-PHASE4.md` | `350527f7f772be71...` | 123 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1462 | `kernel/docs/phase5/component-manifest/DESIGN.md` | `ebf734b0b19bc61c...` | 452 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1463 | `kernel/docs/phase5/component-manifest/PHASE5-C4-SCOPE-DECISION.md` | `696c610a969ca97b...` | 114 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1464 | `kernel/docs/phase5/guest-control/C3-GUEST-CONTROL-REPORT.md` | `503f290e66a2232b...` | 213 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1465 | `kernel/docs/phase5/guest-control/C3-LEDGER.md` | `e7fe014b8fa58d87...` | 79 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1466 | `kernel/docs/phase5/guest-control/PLAN.md` | `f90f5ab89fb4d673...` | 1171 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1467 | `kernel/docs/phase5/guest-control/SANDBOX-DRIFT-1.md` | `10814d38c09ea53b...` | 56 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1468 | `kernel/docs/phase5/guest-control/STEP-0-REPORT.md` | `173b1debdd4605b1...` | 129 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1469 | `kernel/docs/phase5/platform-adapters/PLAN.md` | `5f1e354719d780dc...` | 247 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1470 | `kernel/docs/phase5/platform-adapters/REPORT.md` | `adce465e444a648b...` | 99 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1471 | `kernel/docs/phase5/recon/RECONCILIATION.md` | `10c70bda022984eb...` | 106 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1472 | `kernel/docs/phase5/recon/SANDBOX-DRIFT-1.md` | `2775727233c4a23e...` | 42 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1473 | `kernel/docs/phase5/vfs/FINAL-REPORT.md` | `50561ce58a4be9d6...` | 116 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1474 | `kernel/docs/phase5/vfs/PLAN.md` | `77e0cf298e24af78...` | 102 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1475 | `kernel/docs/phase5/vfs/RECONCILIATION.md` | `851f72543623a979...` | 74 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1476 | `kernel/docs/phase5/vfs/SANDBOX-DRIFT-1.md` | `dbbae9c0d176cdbc...` | 91 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1477 | `kernel/docs/ring0/decisions/ADR-0004-D5a.md` | `bfeade5a393cd4f5...` | 17 | hardening-B | - | yes | CLEAN | - |
| 1478 | `crates/microtensor-core/README.md` | `559221a5cbbc3893...` | 176 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1479 | `crates/microtensor-core/VERIDIANOS_INTEGRATION_CONTRACT.md` | `ec433966e0be6a44...` | 149 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1480 | `crates/microtensor-core/src/api.rs` | `25fe56a6780fab9c...` | 108 | phase6, hardening-A, hardening-B | ass:9 | yes | CLEAN | - |
| 1481 | `crates/microtensor-core/src/backends/avx2.rs` | `47b16733c68ee984...` | 339 | phase6, hardening-A, hardening-B | uns:15 unw:2 ass:5 | yes | CLEAN | - |
| 1482 | `crates/microtensor-core/src/backends/avx512_vnni.rs` | `faf72f1636e3d5b1...` | 206 | phase6, hardening-A, hardening-B | uns:6 | yes | CLEAN | - |
| 1483 | `crates/microtensor-core/src/backends/mod.rs` | `5ac5dd6e2752cb9a...` | 3 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1484 | `crates/microtensor-core/src/backends/x86.rs` | `ab5c7c7a933bcd5b...` | 299 | phase6, hardening-A, hardening-B | uns:1 ass:15 | yes | CLEAN | - |
| 1485 | `crates/microtensor-core/src/dispatch.rs` | `473ac8e5569551c4...` | 234 | phase6, hardening-A, hardening-B | unw:3 ass:5 | yes | CLEAN | - |
| 1486 | `crates/microtensor-core/src/error.rs` | `e43cf4d8303cb03d...` | 131 | phase6, hardening-A, hardening-B | ass:5 | yes | CLEAN | - |
| 1487 | `crates/microtensor-core/src/features.rs` | `f829ab47ec187e00...` | 156 | phase6, hardening-A, hardening-B | ass:8 | yes | CLEAN | - |
| 1488 | `crates/microtensor-core/src/kernel.rs` | `390bca5e2fad6888...` | 197 | phase6, hardening-A, hardening-B | ass:20 | yes | CLEAN | - |
| 1489 | `crates/microtensor-core/src/kernels/mod.rs` | `5c84514e3b11630d...` | 2 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1490 | `crates/microtensor-core/src/kernels/scalar.rs` | `1ceb1507db7ed898...` | 290 | phase6, hardening-A, hardening-B | unw:2 ass:4 | yes | CLEAN | - |
| 1491 | `crates/microtensor-core/src/kernels/tiled.rs` | `cf01eefadf333a41...` | 325 | phase6, hardening-A, hardening-B | unw:6 ass:6 | yes | CLEAN | - |
| 1492 | `crates/microtensor-core/src/lib.rs` | `89290d6cfd74bcf1...` | 25 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1493 | `crates/microtensor-core/src/quant/groups.rs` | `b6cc60793ebbe076...` | 27 | phase6, hardening-A, hardening-B | ass:5 | yes | CLEAN | - |
| 1494 | `crates/microtensor-core/src/quant/int4.rs` | `997409f158126b34...` | 313 | phase6, hardening-A, hardening-B | unw:2 ass:30 | yes | CLEAN | - |
| 1495 | `crates/microtensor-core/src/quant/mod.rs` | `226af830ea587547...` | 3 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1496 | `crates/microtensor-core/src/quant/vnni.rs` | `930be6f2a692fc07...` | 188 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1497 | `crates/microtensor-core/src/smoke.rs` | `e313dcd1f0133b3c...` | 107 | phase6, hardening-A, hardening-B | unw:2 ass:1 | yes | CLEAN | - |
| 1498 | `crates/microtensor-kv-cache/README.md` | `e453de22207ee035...` | 19 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1499 | `crates/microtensor-kv-cache/src/error.rs` | `8941b1629a138b97...` | 31 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1500 | `crates/microtensor-kv-cache/src/layout.rs` | `882e13449fa9b9d8...` | 117 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1501 | `crates/microtensor-kv-cache/src/lib.rs` | `dc122cecfda5ded6...` | 14 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1502 | `crates/microtensor-kv-cache/src/multi.rs` | `1066d6f39d121b4e...` | 830 | phase6, hardening-A, hardening-B | unw:1 | yes | CLEAN | - |
| 1503 | `crates/microtensor-kv-cache/src/paged.rs` | `19438643ab85243f...` | 217 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1504 | `crates/microtensor-kv-cache/src/planner.rs` | `50d467b54146e239...` | 289 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1505 | `crates/microtensor-kv-cache/src/ring.rs` | `4095eec196ce813c...` | 170 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1506 | `crates/microtensor-kv-cache/src/ring3_adapter.rs` | `5c6f79df85689175...` | 111 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1507 | `crates/microtensor-kv-cache/src/ring3_static_buffers_smoke.rs` | `39f8cee53ea6128f...` | 89 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1508 | `crates/microtensor-kv-cache/src/storage.rs` | `5f3fdf067fdceda5...` | 83 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1509 | `crates/microtensor-kv-cache/src/veridianos_ring3_kv_entry.rs` | `dc1915d147e3977b...` | 14 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1510 | `crates/veridian-vfs-core/examples/sizes.rs` | `57b3aee6a2ced4e4...` | 3 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1511 | `crates/veridian-vfs-core/src/client.rs` | `3190b678da2500ca...` | 3274 | phase6, hardening-A, hardening-B | unw:140 ass:303 | yes | CLEAN | - |
| 1512 | `crates/veridian-vfs-core/src/error.rs` | `6e26f18a8c1f18e9...` | 431 | phase6, hardening-A, hardening-B | ass:39 | yes | CLEAN | - |
| 1513 | `crates/veridian-vfs-core/src/fd_table.rs` | `8d05be0ef95c5ff1...` | 1232 | phase6, hardening-A, hardening-B | unw:54 exp:4 ass:115 | yes | CLEAN | - |
| 1514 | `crates/veridian-vfs-core/src/fs_mock.rs` | `66dfac582a31a4b0...` | 2804 | phase6, hardening-A, hardening-B | uns:1 unw:250 ass:201 | yes | CLEAN | - |
| 1515 | `crates/veridian-vfs-core/src/inprocess_transport.rs` | `92ece44d137408ff...` | 4584 | phase6, hardening-A, hardening-B | unw:566 ass:198 | yes | CLEAN | - |
| 1516 | `crates/veridian-vfs-core/src/ipc.rs` | `a0dff2f58e316858...` | 3500 | phase6, hardening-A, hardening-B | unw:1 ass:317 | yes | CLEAN | - |
| 1517 | `crates/veridian-vfs-core/src/lib.rs` | `c7cd2d406f860d4a...` | 142 | phase6, hardening-A, hardening-B | ass:1 | yes | CLEAN | - |
| 1518 | `crates/veridian-vfs-core/src/memory.rs` | `c820583673adf692...` | 519 | phase6, hardening-A, hardening-B | uns:1 unw:17 ass:27 | yes | CLEAN | - |
| 1519 | `crates/veridian-vfs-core/src/mock_transport.rs` | `a19841537fb79f31...` | 2089 | phase6, hardening-A, hardening-B | exp:3 ass:113 | yes | CLEAN | - |
| 1520 | `crates/veridian-vfs-core/src/mount.rs` | `bf6e1d04961c6e40...` | 794 | phase6, hardening-A, hardening-B | unw:27 exp:2 ass:45 | yes | CLEAN | - |
| 1521 | `crates/veridian-vfs-core/src/namespace.rs` | `768d79eb3d90542d...` | 921 | phase6, hardening-A, hardening-B | unw:80 ass:54 | yes | CLEAN | - |
| 1522 | `crates/veridian-vfs-core/src/path.rs` | `64b192ad7cf3ad54...` | 688 | phase6, hardening-A, hardening-B | unw:1 ass:43 | yes | CLEAN | - |
| 1523 | `crates/veridian-vfs-core/src/security.rs` | `b357c6c7d2cbce99...` | 2988 | phase6, hardening-A, hardening-B | uns:2 unw:76 ass:243 | yes | CLEAN | - |
| 1524 | `crates/veridian-vfs-core/src/server.rs` | `038565d8f1765daf...` | 19195 | phase6, hardening-A, hardening-B | uns:1 unw:1210 exp:36 pan:2 ass:1406 | yes | CLEAN | - |
| 1525 | `crates/veridian-vfs-core/src/types.rs` | `03d2edf91d2fb201...` | 976 | phase6, hardening-A, hardening-B | ass:115 | yes | CLEAN | - |
| 1526 | `crates/virtio-blk-driver/src/main.rs` | `968cb005a02aeb3d...` | 253 | phase6, hardening-A, hardening-B | uns:4 ass:11 smut:1 vol:3 | yes | CLEAN | - |
| 1527 | `fix_shmem.py` | `1524449d2c5869b0...` | 64 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1528 | `kernel/build.rs` | `309439f89f11361d...` | 159 | phase6, hardening-A, hardening-B | exp:1 pan:1 | yes | CLEAN | - |
| 1529 | `kernel/logs/phase2/ADDENDUM-PHASE1-MEM.md` | `40a7625cecb56fbb...` | 56 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1530 | `kernel/logs/phase2/LEDGER-PHASE2.md` | `7c6a351c7bf9e770...` | 55 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1531 | `kernel/logs/phase2/REVIEW-PHASE2-IMPL.md` | `d0113eeb4c77090b...` | 45 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1532 | `kernel/logs/phase2/SUBMISSION-PHASE2.md` | `90a729a84331261f...` | 102 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1533 | `kernel/logs/phase2/TEST-ACCOUNTING.md` | `32033fc97fad8f69...` | 64 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1534 | `kernel/logs/phase2/s10/MATRIX.md` | `336a7927057f0709...` | 23 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1535 | `kernel/logs/phase2/s11/FUZZ-STATS-PHASE2.md` | `a4fd7ce1bf34ff20...` | 25 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1536 | `kernel/logs/phase2/s3/HYGIENE.md` | `f68b8a4547dd50c7...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1537 | `kernel/logs/phase2/s3/boot-spotcheck/README.md` | `75620e6c91bd38fc...` | 6 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1538 | `kernel/logs/phase2/s7/S7-BLOCKER.md` | `b916c29e022bccb5...` | 110 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1539 | `kernel/logs/phase2/s7a/GATES.md` | `fad1d7ecca7f2cf5...` | 36 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1540 | `kernel/logs/phase2/s8/OWNERSHIP-AUDIT.md` | `6a3285244982f275...` | 84 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1541 | `kernel/logs/phase3/FEATURE-CONFIRM-1.md` | `cbf094e0cadb7664...` | 41 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1542 | `kernel/logs/phase3/FMT-CHURN-2.md` | `df4e9fb398184150...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1543 | `kernel/logs/phase3/LEDGER-PHASE3.md` | `383bf1d914a955b9...` | 6 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1544 | `kernel/logs/phase3/MANIFEST-PHASE3.md` | `6ed63feb3d9a1801...` | 76 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1545 | `kernel/logs/phase3/REVIEW-PHASE3-IMPL.md` | `ebf0bb5105b6c49a...` | 103 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1546 | `kernel/logs/phase3/TEST-ACCOUNTING.md` | `7a20e207cbadabe8...` | 14 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1547 | `kernel/logs/phase3/boots/C10.2-README.md` | `0c5cc3d119245423...` | 56 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1548 | `kernel/logs/phase3/boots/STEP9-BOOTS.md` | `3aa19f11a7166a8d...` | 57 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1549 | `kernel/logs/phase3/fuzz/FUZZ-STATS-PHASE3.md` | `b9c141d07803e2bc...` | 21 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1550 | `kernel/logs/phase3/ps1/PS1-STRUCTURAL-1.md` | `557939774f16779c...` | 17 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1551 | `kernel/logs/phase4/BASELINE-PHASE4.md` | `5b19f59d1803cf62...` | 84 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1552 | `kernel/logs/phase4/LEDGER-PHASE4.md` | `a3df9f02f5fd94ee...` | 76 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1553 | `kernel/logs/phase4/MANIFEST-PHASE4.md` | `d8efae94bcf0d86d...` | 65 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1554 | `kernel/logs/phase4/REVIEW-PHASE4-IMPL.md` | `c379b49c3b4daa70...` | 126 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1555 | `kernel/logs/phase4/S1-C12-TEST-ACCOUNTING.md` | `b13fff2088d55f07...` | 75 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1556 | `kernel/logs/phase4/SUBMISSION-PHASE4.md` | `7274f1b887851fb6...` | 65 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1557 | `kernel/logs/phase4/TEST-ACCOUNTING-PHASE4.md` | `8291e52408903145...` | 35 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1558 | `kernel/logs/phase4/fuzz/FUZZ-STATS-PHASE4.md` | `dd5585e69526c98d...` | 31 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1559 | `kernel/logs/phase5/component-manifest/FUZZ-STATS.md` | `5318fde21e047587...` | 40 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1560 | `kernel/logs/phase5/component-manifest/INVARIANT-MAP.md` | `dfec25f209e51cef...` | 80 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1561 | `kernel/logs/phase5/component-manifest/LEDGER.md` | `fbe964e94baf57c0...` | 206 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1562 | `kernel/logs/phase5/component-manifest/SANDBOX-DRIFT-1.md` | `a02e2d00cbfe3e8e...` | 100 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1563 | `kernel/logs/phase5/guest-control/C6-PROOF.md` | `c85788aee9903bbd...` | 54 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1564 | `kernel/logs/phase5/guest-control/TEST-ACCOUNTING-PHASE5-GUEST-CONTROL.md` | `9491c12b55ad5e29...` | 51 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1565 | `kernel/logs/phase5/guest-control/kernel-fuzz/FUZZ-STATS.md` | `4fb6748b33e99d08...` | 54 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1566 | `kernel/logs/phase5/guest-control/negative-tests-summary.md` | `635bdcc74d6228a7...` | 61 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1567 | `kernel/logs/phase5/recon/TEST-ACCOUNTING-PHASE5-RECON.md` | `64b413871bc3229e...` | 30 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1568 | `kernel/logs/phase5/recon/fuzz/FUZZ-STATS-PHASE5-RECON.md` | `019a31bba11f3d9c...` | 30 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1569 | `kernel/logs/phase5/vfs/step4/FUZZ-STATS.md` | `341285a84b8c7284...` | 52 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1570 | `kernel/logs/r02bi3ar2/diag/CLASSIFICATION.md` | `a470e4a0ec14b3d4...` | 83 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1571 | `kernel/logs/r02bi3ar2/faults/step14-fault-matrix.md` | `8b9dc125651290c3...` | 91 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1572 | `kernel/logs/r02bi3ar2/matrix/step13-boot-matrix.md` | `5c7260e2642fe965...` | 71 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1573 | `kernel/logs/r02bi3ar2/production/step15-production-matrix.md` | `601692e5bba6766d...` | 83 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1574 | `kernel/logs/r02bi3ar2/seal/README.md` | `e01666cf790b1ec6...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1575 | `kernel/logs/r02bi3ar2/seal/SEAL_SUMMARY.md` | `8c1840df7319cf32...` | 32 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1576 | `kernel/logs/r02bi3ar2/static/step16-static-matrix.md` | `a09b8cda2df73d75...` | 86 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1577 | `kernel/logs/r02bi3ar2/step07-bsp-r2-path.md` | `792a549369addcab...` | 59 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1578 | `kernel/logs/r02bi3ar2/step08-ap-r2-path.md` | `b958ff9d47a136df...` | 80 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1579 | `kernel/logs/r02bi3ar2/step09-kvm-runner.md` | `955b00ea723378cb...` | 54 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1580 | `kernel/logs/r02bi3ar2/step10-verifier.md` | `2fe2ad7c9ad6024c...` | 71 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1581 | `kernel/logs/r02bi3ar2/step11-synthetic-suite.md` | `5eb189883ca070d5...` | 56 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1582 | `kernel/logs/r02bi3ar2/step12-fuzz-harness.md` | `d00532ea7b2dc79c...` | 83 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1583 | `kernel/logs/r02bi3b/MANIFEST.md` | `4e572d0a846feb12...` | 81 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1584 | `kernel/logs/ws4/CANONICAL-ENV.md` | `b245cfb7c6ea6869...` | 39 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1585 | `kernel/logs/ws4/FINAL-SEAL.md` | `c6e9a4992618d77b...` | 48 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1586 | `kernel/logs/ws4/RESULTS.md` | `3e20dbefab7a2d99...` | 60 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1587 | `kernel/logs/ws4/closure/CLOSURE.md` | `f3391c238fe58aaa...` | 35 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1588 | `kernel/logs/ws4/closure/HASH-TABLE.md` | `6632ac7c9dc866e2...` | 51 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1589 | `kernel/logs/ws4/closure/LEDGER.md` | `73411e44dda05568...` | 29 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1590 | `kernel/logs/ws4/closure/REVIEW-CLOSURE.md` | `87d5a56b872af20a...` | 209 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1591 | `kernel/logs/ws4/closure/boot-matrix.md` | `1c3171cd5812f71d...` | 85 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1592 | `kernel/logs/ws4/closure/fuzz/FUZZ-STATS.md` | `3e842aaaad688799...` | 53 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1593 | `kernel/logs/ws4/closure/fuzz/seed-gen.py` | `8ee592013da44dba...` | 44 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1594 | `kernel/logs/ws4/quarantine/QUARANTINE-RECORD.md` | `b1380e04b4a21fbf...` | 27 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1595 | `libveridian/src/allocator.rs` | `ae66baaedb21c53a...` | 20 | phase6, hardening-A, hardening-B | uns:1 pan:1 | yes | CLEAN | - |
| 1596 | `libveridian/src/ipc.rs` | `0cc4c9ffcaca5477...` | 98 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1597 | `libveridian/src/lib.rs` | `79e2ac36e287c55b...` | 16 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1598 | `libveridian/src/syscalls.rs` | `f9090b189731764c...` | 464 | phase6, hardening-A, hardening-B | uns:30 | yes | CLEAN | - |
| 1599 | `libveridian/src/types.rs` | `e846caa1cc8d882f...` | 138 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1600 | `llm_agent/src/kv_cache_smoke.rs` | `79ea8e9827564b90...` | 14 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1601 | `llm_agent/src/main.rs` | `cfeac11e343a675f...` | 716 | phase6, hardening-A, hardening-B | uns:6 atm:54 | yes | CLEAN | - |
| 1602 | `llm_agent/src/microtensor.rs` | `57f213137e91824b...` | 681 | phase6, hardening-A, hardening-B | uns:22 exp:9 pan:1 ass:32 drp:1 | yes | CLEAN | - |
| 1603 | `llm_agent/src/microtensor_core_smoke.rs` | `1935db4ed1b69920...` | 14 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1604 | `lookup_symbol.py` | `8061315cb1a72608...` | 96 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1605 | `read_elf.py` | `bf78cc0432305a39...` | 44 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1606 | `read_elf/src/main.rs` | `c1aace1ed6e54df0...` | 18 | phase6, hardening-A, hardening-B | unw:2 | yes | CLEAN | - |
| 1607 | `registry/src/main.rs` | `96cd1404f6cdb5ba...` | 147 | phase6, hardening-A, hardening-B | uns:1 | yes | CLEAN | - |
| 1608 | `reviews/45d9849.md` | `ecf3625ccd5bedff...` | 93 | phase6 | - | yes | CLEAN | - |
| 1609 | `reviews/handoff-audit.md` | `da31bc8239e212f1...` | 448 | phase6 | - | yes | CLEAN | - |
| 1610 | `scratch/fix_main.py` | `9e50faa10e1d4277...` | 25 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1611 | `scratch/fix_main2.py` | `6f5a932ac39a4c6c...` | 46 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1612 | `scratch/patch_rodata.py` | `18dca0edc2d96792...` | 144 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1613 | `scratch/patch_runtime.py` | `c62c563f210565b2...` | 48 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1614 | `scratch/read_bytes.py` | `c5082ec0dfd00c28...` | 33 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1615 | `scratch/search_helper.py` | `f0803130bad67171...` | 12 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1616 | `scratch/search_policy.py` | `668d6f5b3d4d305e...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1617 | `scratch/search_syscall.py` | `34a52454c6fb803b...` | 6 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1618 | `scratch/search_vspace_map.py` | `61b4b6826bd5f238...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1619 | `scratch/view_policy_inject.py` | `1d656a011831ff89...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1620 | `scratch/view_syscall_send_recv.py` | `4f07521b727e493f...` | 10 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1621 | `scratch/view_tcb_migrate.py` | `f0f0bd55d4b0e8cc...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1622 | `scratch/view_vspace_validation.py` | `fc7e68a3ed71ff9b...` | 9 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1623 | `scratch_dump.py` | `23a6df3f3f015b15...` | 36 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1624 | `scratch_patch.py` | `14d2ccb4486f74ca...` | 164 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1625 | `scratch_patch2.py` | `b209f190d1b96a7e...` | 23 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1626 | `scratch_sym.py` | `9ff9e78c2952754b...` | 107 | phase6, hardening-A, hardening-B | - | yes | CLEAN | - |
| 1627 | `shared/src/boot_info.rs [hardening-A, hardening-B]` | `166e70e487441f08...` | 186 | hardening-A, hardening-B | ass:1 | yes | CLEAN | - |
| 1628 | `shared/src/boot_info.rs [phase6]` | `e5aa99c49eeceb17...` | 181 | phase6 | ass:1 | yes | CLEAN | - |
| 1629 | `shared/src/g3_contract.rs` | `354af6a6e949737e...` | 84 | phase6, hardening-A, hardening-B | ass:5 | yes | CLEAN | - |
| 1630 | `shared/src/lib.rs` | `74ae7853d2c4e62d...` | 12 | phase6, hardening-A, hardening-B | clean | yes | CLEAN | - |
| 1631 | `shared/src/syscall_abi.rs` | `dee3988f6a661fe4...` | 258 | phase6, hardening-A, hardening-B | atm:6 | yes | CLEAN | - |
| 1632 | `vision_agent/src/main.rs` |

## CENSUS status note

The `Audited` column in this table was pre-marked `yes` for all rows by the prior CP-8...CP-14 batch summaries and does **not** reflect the S2 per-file re-audit. The authoritative per-row audited state, re-hashes, and per-axis verdicts are in `kernel/docs/audit/LEDGER.md` under `## S2 Re-Audit Verdicts`. This CENSUS will be reconciled against the LEDGER when S2 coverage is complete. `9c9dac76da48b3d0...` | 111 | phase6, hardening-A, hardening-B | uns:2 | yes | CLEAN | - |
