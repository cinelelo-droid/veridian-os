# W16-UNSAFE-DOCS -- closes REVIEW-REVISAO1's **m-3** debt class:
the kernel's `unsafe` surface carried no systematic SAFETY-comment
inventory. This lane enumerates every `unsafe` site in `kernel/src`,
writes a `// SAFETY:` justification at each site where the invariant is
mechanically derivable from the adjacent code, and marks the remainder
DEFERRED where the invariant needs author knowledge -- a wrong SAFETY
comment is worse than none. Zero mechanism changes: the only
`kernel/src` diff is comment lines.

## 1. Census method

Sites are enumerated by keyword position in every `kernel/src/**/*.rs`
file (UTF-16 tolerant; `kernel/src/test.rs` is UTF-16 and contributes
zero sites): `unsafe {}` block openers, `unsafe fn` declarations,
`unsafe extern "C" fn` declarations, `unsafe extern "C" {}` blocks,
`unsafe impl` declarations, and `#[unsafe(...)]` attributes
(`naked`/`no_mangle`/`link_section` -- unsafe by their Rust-2024
attribute-unsafe form).

A site counts as **documented** when a SAFETY marker
(`// SAFETY:` / `// Safety:` / `# Safety`) sits in the comment-or-
attribute region directly above it, or inside its own block span
before the first nested `unsafe`, or -- for `unsafe {}` blocks inside
an `unsafe fn` -- the enclosing function carries an attached Safety
contract comment.

| metric | count |
|---|---|
| `kernel/src` files | 248 |
| `unsafe {}` blocks | 578 |
| `unsafe fn` | 71 |
| `unsafe extern "C" fn` | 8 |
| `unsafe extern "C" {}` blocks | 3 |
| `unsafe impl` | 1 |
| `#[unsafe(...)]` attrs | 19 |
| **total sites** | **680** |

## 2. Documented vs undocumented split

| status | count |
|---|---|
| documented pre-lane | 66 |
| documented by this lane's `// SAFETY:` comments | 568 |
| **documented total** | **634** |
| DEFERRED | 45 |
| uncovered under the adjacency rule | 1 |

The lane wrote 559 `// SAFETY:` comment lines covering 567 sites: each
comment sits directly above its site's line (above the `#[unsafe(...)]`
attribute line when a `#[unsafe(naked)]`-style attribute attaches to an
`unsafe fn`, so one comment covers the attr and the decl together).

The honest split under the adjacency rule (corrected by
corr-w16-unsafe-docs per review F-W16UD-REV-3): 568 lane-covered sites
= the 567 marker-adjacent sites plus `kernel/src/iommu/amd_vi.rs:279`,
which is covered through the lane-written contract at `amd_vi.rs:263`;
66 pre-existing (36 marker-adjacent + 27 enclosing-fn contracts + 3
inside-block-span); and one site, `kernel/src/main.rs:342`, is
uncovered -- the :340 marker covers :341 and a code line intervenes.

Every written comment names a mechanically derivable guard drawn from
the code itself -- an adjacent bounds/mask/alignment check, a
PMM-owned direct-map frame named by the expression, a declared caller
contract on an `unsafe fn`/`asm!` (privileged op, operands/options
declare the effects), a callee contract visible at the call site, or a
linker/asm-provided symbol referenced by address only. Comments were
inserted at line granularity only; `git diff -- kernel/src` shows
insertions only, all `// SAFETY:`.

## 3. Reconciliation vs the sweep census cell (645)

The sweep pin `r_sweep_w16_census.rs` counts byte needles --
`unsafe fn` + `unsafe {` + `unsafe impl` -- over `kernel/src`: 645 at
its sweep head `0bb1b879`. Against this lane's tree the same needles
return **650** (+5 `unsafe {` blocks from the vmxrun (+4) and
cap/space (+1 -- the `latched.iter().any(..)` closure block) legs fused
under merge `a3c05eddd` while the sweep was in flight; the drift is
zero new `unsafe fn`; the pin's literal stayed 645 -- a
pre-existing integrator-side census drift this lane does not chase). Keyword-position census adds
the forms the sweep needle cannot see -- `unsafe extern "C" fn`/`{}`
(11), `#[unsafe(...)]` attrs (19) -- netting 680 = 650 + 11 + 19 (the
needle's 71 `unsafe fn` and 578 `unsafe {` and 1 `unsafe impl` are
identical under both methods). This lane's own comments introduce zero
`unsafe`/`asm!` needle bytes, so no sweep-adjacent pin arm moves.

## 4. DEFERRED classes (45 sites)

Every DEFERRED site is an `unsafe {}` block in one of six files; each
needs an invariant only the author can supply:

| file | sites | reason class |
|---|---|---|
| `kernel/src/cap/space.rs` | 14 | capability-space VCPU-handle interior mutability (`vcpu_ptr` latch derefs + `VcpuObject` methods) |
| `kernel/src/syscall/mod.rs` | 12 | TCB-pinned `SyscallFrame` raw-pointer casts + `VcpuObject::run` backend call |
| `kernel/src/arch/x86_64/vmxrun.rs` | 8 | `(*vm)`/`(*gmem)`/`(*vcpu)` late-binding handle derefs + shared-state writes |
| `kernel/src/vm.rs` | 7 | `(*vm)`/`(*vcpu)` late-binding handle derefs (backend state, irq injection, pending flags) |
| `kernel/src/arch/x86_64/syscall.rs` | 3 | TCB-pinned `SyscallFrame` raw-pointer casts (frame-address fields) |
| `kernel/src/arch/x86_64/smp.rs` | 1 | `PRE_IF_PM_TIMER` watchdog `Option` static beside a stale marker -- BSP-serialization intent |

## 5. Inventory

All 680 sites, `file:line`, kind, status. `documented` marks a site
covered by a SAFETY marker at HEAD (66 pre-existing, 568 by this
lane); `DEFERRED` marks a site requiring author knowledge -- no
comment written; `uncovered` marks the one site with no covering
marker under the adjacency rule (corrected by corr-w16-unsafe-docs).

| site | kind | status |
|---|---|---|
| `kernel/src/framebuffer.rs:110` | `unsafe impl` | documented |
| `kernel/src/framebuffer.rs:122` | `unsafe fn` | documented |
| `kernel/src/framebuffer.rs:163` | `unsafe {}` block | documented |
| `kernel/src/framebuffer.rs:203` | `unsafe {}` block | documented |
| `kernel/src/framebuffer.rs:224` | `unsafe {}` block | documented |
| `kernel/src/framebuffer.rs:238` | `unsafe {}` block | documented |
| `kernel/src/framebuffer.rs:321` | `unsafe {}` block | documented |
| `kernel/src/framebuffer.rs:327` | `unsafe {}` block | documented |
| `kernel/src/framebuffer.rs:336` | `unsafe {}` block | documented |
| `kernel/src/main.rs:52` | `unsafe {}` block | documented |
| `kernel/src/main.rs:271` | `unsafe {}` block | documented |
| `kernel/src/main.rs:295` | `unsafe {}` block | documented |
| `kernel/src/main.rs:341` | `unsafe {}` block | documented |
| `kernel/src/main.rs:342` | `unsafe {}` block | uncovered -- the :340 marker covers :341; a code line intervenes |
| `kernel/src/main.rs:363` | `unsafe {}` block | documented |
| `kernel/src/main.rs:387` | `unsafe {}` block | documented |
| `kernel/src/main.rs:1323` | `unsafe {}` block | documented |
| `kernel/src/main.rs:1488` | `#[unsafe(...)]` attr | documented |
| `kernel/src/main.rs:1489` | `#[unsafe(...)]` attr | documented |
| `kernel/src/main.rs:1493` | `unsafe {}` block | documented |
| `kernel/src/main.rs:1495` | `unsafe extern "C" {}` block | documented |
| `kernel/src/main.rs:1506` | `unsafe {}` block | documented |
| `kernel/src/main.rs:1542` | `unsafe {}` block | documented |
| `kernel/src/main.rs:1572` | `unsafe {}` block | documented |
| `kernel/src/main.rs:1584` | `unsafe {}` block | documented |
| `kernel/src/main.rs:1696` | `unsafe {}` block | documented |
| `kernel/src/main.rs:1766` | `unsafe {}` block | documented |
| `kernel/src/main.rs:1798` | `unsafe {}` block | documented |
| `kernel/src/main.rs:1817` | `unsafe {}` block | documented |
| `kernel/src/panic.rs:15` | `unsafe {}` block | documented |
| `kernel/src/panic.rs:52` | `unsafe {}` block | documented |
| `kernel/src/serial.rs:54` | `unsafe {}` block | documented |
| `kernel/src/serial.rs:95` | `unsafe {}` block | documented |
| `kernel/src/serial.rs:370` | `unsafe fn` | documented |
| `kernel/src/serial.rs:371` | `unsafe {}` block | documented |
| `kernel/src/serial.rs:386` | `unsafe fn` | documented |
| `kernel/src/serial.rs:388` | `unsafe {}` block | documented |
| `kernel/src/serial.rs:408` | `unsafe {}` block | documented |
| `kernel/src/serial.rs:414` | `unsafe {}` block | documented |
| `kernel/src/serial.rs:421` | `unsafe {}` block | documented |
| `kernel/src/vm.rs:1593` | `unsafe fn` | documented |
| `kernel/src/vm.rs:1603` | `unsafe {}` block | documented |
| `kernel/src/vm.rs:1631` | `unsafe {}` block | documented |
| `kernel/src/vm.rs:1632` | `unsafe {}` block | documented |
| `kernel/src/vm.rs:1638` | `unsafe {}` block | documented |
| `kernel/src/vm.rs:1643` | `unsafe {}` block | documented |
| `kernel/src/vm.rs:1644` | `unsafe {}` block | documented |
| `kernel/src/vm.rs:1650` | `unsafe {}` block | documented |
| `kernel/src/vm.rs:1657` | `unsafe {}` block | documented |
| `kernel/src/vm.rs:1660` | `unsafe {}` block | documented |
| `kernel/src/vm.rs:1664` | `unsafe {}` block | documented |
| `kernel/src/vm.rs:1667` | `unsafe {}` block | documented |
| `kernel/src/vm.rs:1674` | `unsafe {}` block | documented |
| `kernel/src/vm.rs:1677` | `unsafe {}` block | documented |
| `kernel/src/vm.rs:1685` | `unsafe {}` block | documented |
| `kernel/src/vm.rs:1688` | `unsafe {}` block | documented |
| `kernel/src/vm.rs:1727` | `unsafe {}` block | documented |
| `kernel/src/vm.rs:1749` | `unsafe {}` block | documented |
| `kernel/src/vm.rs:1760` | `unsafe fn` | documented |
| `kernel/src/vm.rs:1761` | `unsafe {}` block | documented |
| `kernel/src/vm.rs:1763` | `unsafe {}` block | documented |
| `kernel/src/vm.rs:1802` | `unsafe fn` | documented |
| `kernel/src/vm.rs:1803` | `unsafe {}` block | documented |
| `kernel/src/vm.rs:1819` | `unsafe {}` block | documented |
| `kernel/src/vm.rs:1882` | `unsafe {}` block | documented |
| `kernel/src/vm.rs:2640` | `unsafe {}` block | DEFERRED -- `(*vm)`/`(*vcpu)` late-binding handle deref (backend state, irq injection, pending flags) -- the borrow/mutation protocol needs author knowledge |
| `kernel/src/vm.rs:2650` | `unsafe {}` block | DEFERRED -- `(*vm)`/`(*vcpu)` late-binding handle deref (backend state, irq injection, pending flags) -- the borrow/mutation protocol needs author knowledge |
| `kernel/src/vm.rs:2687` | `unsafe {}` block | DEFERRED -- `(*vm)`/`(*vcpu)` late-binding handle deref (backend state, irq injection, pending flags) -- the borrow/mutation protocol needs author knowledge |
| `kernel/src/vm.rs:2688` | `unsafe {}` block | DEFERRED -- `(*vm)`/`(*vcpu)` late-binding handle deref (backend state, irq injection, pending flags) -- the borrow/mutation protocol needs author knowledge |
| `kernel/src/vm.rs:2699` | `unsafe {}` block | DEFERRED -- `(*vm)`/`(*vcpu)` late-binding handle deref (backend state, irq injection, pending flags) -- the borrow/mutation protocol needs author knowledge |
| `kernel/src/vm.rs:2700` | `unsafe {}` block | DEFERRED -- `(*vm)`/`(*vcpu)` late-binding handle deref (backend state, irq injection, pending flags) -- the borrow/mutation protocol needs author knowledge |
| `kernel/src/vm.rs:2709` | `unsafe {}` block | documented |
| `kernel/src/vm.rs:2745` | `unsafe {}` block | DEFERRED -- `(*vm)`/`(*vcpu)` late-binding handle deref (backend state, irq injection, pending flags) -- the borrow/mutation protocol needs author knowledge |
| `kernel/src/vm.rs:3199` | `unsafe fn` | documented |
| `kernel/src/vm.rs:3206` | `unsafe {}` block | documented |
| `kernel/src/vm.rs:3342` | `unsafe fn` | documented |
| `kernel/src/vm.rs:3349` | `unsafe {}` block | documented |
| `kernel/src/arch/mod.rs:37` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/bootstrap_deadline.rs:28` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/bootstrap_deadline.rs:40` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/bootstrap_deadline.rs:320` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/bootstrap_slot.rs:144` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/bootstrap_slot.rs:166` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/bootstrap_slot.rs:753` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/bootstrap_slot.rs:802` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/context.rs:58` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/context.rs:117` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/context.rs:152` | `#[unsafe(...)]` attr | documented |
| `kernel/src/arch/x86_64/context.rs:153` | `unsafe extern "C" fn` | documented |
| `kernel/src/arch/x86_64/context.rs:206` | `#[unsafe(...)]` attr | documented |
| `kernel/src/arch/x86_64/context.rs:207` | `unsafe extern "C" fn` | documented |
| `kernel/src/arch/x86_64/context.rs:221` | `#[unsafe(...)]` attr | documented |
| `kernel/src/arch/x86_64/context.rs:222` | `unsafe extern "C" fn` | documented |
| `kernel/src/arch/x86_64/context.rs:297` | `#[unsafe(...)]` attr | documented |
| `kernel/src/arch/x86_64/context.rs:298` | `unsafe extern "C" fn` | documented |
| `kernel/src/arch/x86_64/context.rs:329` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/context.rs:334` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/context.rs:379` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/context.rs:381` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/context.rs:401` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/context.rs:403` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/context.rs:420` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/context.rs:422` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/context.rs:440` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/context.rs:452` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/gdt.rs:234` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/idt.rs:65` | `#[unsafe(...)]` attr | documented |
| `kernel/src/arch/x86_64/idt.rs:81` | `#[unsafe(...)]` attr | documented |
| `kernel/src/arch/x86_64/idt.rs:94` | `#[unsafe(...)]` attr | documented |
| `kernel/src/arch/x86_64/idt.rs:193` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/idt.rs:206` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/idt.rs:215` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/idt.rs:227` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/idt.rs:236` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/idt.rs:256` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/idt.rs:267` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/idt.rs:463` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/idt.rs:551` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/interrupts.rs:154` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/interrupts.rs:179` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/interrupts.rs:193` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/interrupts.rs:201` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/interrupts.rs:205` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/interrupts.rs:221` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/interrupts.rs:321` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/interrupts.rs:342` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/interrupts.rs:347` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/interrupts.rs:364` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/interrupts.rs:367` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/interrupts.rs:398` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/interrupts.rs:428` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/interrupts.rs:442` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/interrupts.rs:481` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/interrupts.rs:509` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/interrupts.rs:536` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/interrupts.rs:800` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/interrupts.rs:815` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/interrupts.rs:822` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/interrupts.rs:834` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/ioapic.rs:52` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/ioapic.rs:62` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/ioapic.rs:162` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/ioapic.rs:181` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/ioapic.rs:200` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/mod.rs:84` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/mod.rs:86` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/mod.rs:91` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/mod.rs:96` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/mod.rs:101` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/mod.rs:120` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/mod.rs:137` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/mod.rs:142` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/mod.rs:166` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/mod.rs:178` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/mod.rs:204` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/mod.rs:255` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/pic.rs:16` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/pic.rs:18` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/pic.rs:26` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/pre_if_hpet.rs:607` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/pre_if_hpet.rs:612` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/pre_if_hpet.rs:625` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/pre_if_hpet.rs:629` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/pre_if_hpet.rs:711` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/pre_if_hpet.rs:1010` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/pre_if_pm_timer.rs:401` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/pre_if_pm_timer.rs:418` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/pre_if_pm_timer.rs:441` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:40` | `unsafe extern "C" {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:309` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:314` | `unsafe {}` block | DEFERRED -- `PRE_IF_PM_TIMER` watchdog `Option` static next to a stale marker (smp.rs:307) -- the BSP-serialization intent needs author confirmation |
| `kernel/src/arch/x86_64/smp.rs:699` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/smp.rs:701` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:708` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/smp.rs:711` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:720` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:756` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:773` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:787` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:921` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:930` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:945` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:997` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:1035` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:1063` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:1078` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:1101` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:1118` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:1241` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:1489` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:1497` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:1507` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:1529` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:1557` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:1583` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:1592` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:1602` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:1815` | `#[unsafe(...)]` attr | documented |
| `kernel/src/arch/x86_64/smp.rs:1819` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:1850` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:1867` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:1871` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:1941` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:1976` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:2011` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:2061` | `#[unsafe(...)]` attr | documented |
| `kernel/src/arch/x86_64/smp.rs:2065` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:2087` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:2099` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:2103` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:2183` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:2211` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:2235` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:2382` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/smp.rs:2389` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:2399` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:2421` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/smp.rs:2427` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:2433` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:2445` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/smp.rs:2449` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:2455` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:2470` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/smp.rs:2479` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:2491` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/smp.rs:2494` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:2501` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/smp.rs:2504` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/smp.rs:2511` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:380` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:511` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:592` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:648` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:763` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:800` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:842` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:907` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:929` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/svm.rs:934` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:964` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:973` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:981` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:989` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:997` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:1005` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:1012` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:1019` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:1026` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:1485` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:1505` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/svm.rs:1509` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:1523` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/svm.rs:1525` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:1537` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/svm.rs:1540` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:1547` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/svm.rs:1550` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:1557` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/svm.rs:1560` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:1568` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:1573` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:1578` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:1591` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:1593` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:1613` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/svm.rs:1625` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:1751` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:1760` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:1823` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/svm.rs:1867` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/syscall.rs:26` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/syscall.rs:76` | `#[unsafe(...)]` attr | documented |
| `kernel/src/arch/x86_64/syscall.rs:77` | `unsafe extern "C" fn` | documented |
| `kernel/src/arch/x86_64/syscall.rs:310` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/syscall.rs:392` | `#[unsafe(...)]` attr | documented |
| `kernel/src/arch/x86_64/syscall.rs:504` | `unsafe {}` block | DEFERRED -- TCB-pinned `SyscallFrame` raw-pointer cast (frame-address fields) -- frame provenance and pin lifetime need author knowledge |
| `kernel/src/arch/x86_64/syscall.rs:566` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/syscall.rs:609` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/syscall.rs:655` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/syscall.rs:783` | `unsafe {}` block | DEFERRED -- TCB-pinned `SyscallFrame` raw-pointer cast (frame-address fields) -- frame provenance and pin lifetime need author knowledge |
| `kernel/src/arch/x86_64/syscall.rs:871` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/syscall.rs:913` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/syscall.rs:943` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/syscall.rs:1011` | `unsafe {}` block | DEFERRED -- TCB-pinned `SyscallFrame` raw-pointer cast (frame-address fields) -- frame provenance and pin lifetime need author knowledge |
| `kernel/src/arch/x86_64/syscall.rs:1209` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/timer.rs:28` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/timer.rs:30` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/timer.rs:38` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/timer.rs:84` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/tss.rs:92` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/tss.rs:118` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/tss.rs:126` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/tss.rs:137` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/tss.rs:148` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:39` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:47` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:579` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:583` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:619` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:644` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:732` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:811` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:860` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:912` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:990` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1029` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1061` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/vmx.rs:1115` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1120` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1122` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1124` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1126` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1128` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1130` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1161` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1170` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1175` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1183` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1243` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1262` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1273` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1282` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1284` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1296` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1298` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1300` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1302` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1304` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1306` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1324` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1333` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1350` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1352` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1366` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1464` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1544` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1547` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1569` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1599` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1609` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1643` | `#[unsafe(...)]` attr | documented |
| `kernel/src/arch/x86_64/vmx.rs:1667` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1685` | `#[unsafe(...)]` attr | documented |
| `kernel/src/arch/x86_64/vmx.rs:1686` | `unsafe extern "C" fn` | documented |
| `kernel/src/arch/x86_64/vmx.rs:1754` | `#[unsafe(...)]` attr | documented |
| `kernel/src/arch/x86_64/vmx.rs:1755` | `unsafe extern "C" fn` | documented |
| `kernel/src/arch/x86_64/vmx.rs:1800` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1818` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1835` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1845` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1863` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1876` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1919` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1936` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/vmx.rs:1941` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1951` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/vmx.rs:1954` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1961` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/vmx.rs:1964` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1971` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/vmx.rs:1975` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:1988` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/vmx.rs:1990` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2002` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/vmx.rs:2005` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2012` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/vmx.rs:2014` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2020` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/vmx.rs:2023` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2030` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/vmx.rs:2033` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2040` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/vmx.rs:2042` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2048` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/vmx.rs:2052` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2071` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/vmx.rs:2074` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2086` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2093` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/vmx.rs:2097` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2116` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/vmx.rs:2120` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2139` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/vmx.rs:2142` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2158` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2167` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/vmx.rs:2174` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/vmx.rs:2179` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/vmx.rs:2183` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2205` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/vmx.rs:2207` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2225` | `unsafe fn` | documented |
| `kernel/src/arch/x86_64/vmx.rs:2227` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2288` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2383` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2402` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2424` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2426` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2428` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2450` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2452` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2456` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2458` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2485` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2530` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2580` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2600` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2613` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2632` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2647` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2666` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmx.rs:2683` | `#[unsafe(...)]` attr | documented |
| `kernel/src/arch/x86_64/vmx.rs:2684` | `unsafe extern "C" fn` | documented |
| `kernel/src/arch/x86_64/vmxrun.rs:158` | `unsafe {}` block | DEFERRED -- `(*vm)`/`(*gmem)`/`(*vcpu)` late-binding handle deref or shared VM-state field write -- the borrow/mutation protocol needs author knowledge |
| `kernel/src/arch/x86_64/vmxrun.rs:177` | `unsafe {}` block | DEFERRED -- `(*vm)`/`(*gmem)`/`(*vcpu)` late-binding handle deref or shared VM-state field write -- the borrow/mutation protocol needs author knowledge |
| `kernel/src/arch/x86_64/vmxrun.rs:205` | `unsafe {}` block | DEFERRED -- `(*vm)`/`(*gmem)`/`(*vcpu)` late-binding handle deref or shared VM-state field write -- the borrow/mutation protocol needs author knowledge |
| `kernel/src/arch/x86_64/vmxrun.rs:258` | `unsafe {}` block | DEFERRED -- `(*vm)`/`(*gmem)`/`(*vcpu)` late-binding handle deref or shared VM-state field write -- the borrow/mutation protocol needs author knowledge |
| `kernel/src/arch/x86_64/vmxrun.rs:259` | `unsafe {}` block | DEFERRED -- `(*vm)`/`(*gmem)`/`(*vcpu)` late-binding handle deref or shared VM-state field write -- the borrow/mutation protocol needs author knowledge |
| `kernel/src/arch/x86_64/vmxrun.rs:271` | `unsafe {}` block | DEFERRED -- `(*vm)`/`(*gmem)`/`(*vcpu)` late-binding handle deref or shared VM-state field write -- the borrow/mutation protocol needs author knowledge |
| `kernel/src/arch/x86_64/vmxrun.rs:319` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmxrun.rs:350` | `unsafe {}` block | DEFERRED -- `(*vm)`/`(*gmem)`/`(*vcpu)` late-binding handle deref or shared VM-state field write -- the borrow/mutation protocol needs author knowledge |
| `kernel/src/arch/x86_64/vmxrun.rs:376` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmxrun.rs:384` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmxrun.rs:392` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmxrun.rs:406` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmxrun.rs:415` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmxrun.rs:422` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmxrun.rs:499` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmxrun.rs:503` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmxrun.rs:508` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmxrun.rs:523` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmxrun.rs:527` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmxrun.rs:535` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmxrun.rs:540` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmxrun.rs:553` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmxrun.rs:555` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmxrun.rs:557` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmxrun.rs:559` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmxrun.rs:561` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmxrun.rs:589` | `unsafe {}` block | documented |
| `kernel/src/arch/x86_64/vmxrun.rs:604` | `unsafe {}` block | DEFERRED -- `(*vm)`/`(*gmem)`/`(*vcpu)` late-binding handle deref or shared VM-state field write -- the borrow/mutation protocol needs author knowledge |
| `kernel/src/loader/elf.rs:167` | `unsafe {}` block | documented |
| `kernel/src/loader/elf.rs:232` | `unsafe {}` block | documented |
| `kernel/src/loader/elf.rs:234` | `unsafe {}` block | documented |
| `kernel/src/loader/elf.rs:354` | `unsafe {}` block | documented |
| `kernel/src/loader/elf.rs:395` | `unsafe {}` block | documented |
| `kernel/src/loader/inventory.rs:38` | `unsafe {}` block | documented |
| `kernel/src/loader/mod.rs:67` | `unsafe {}` block | documented |
| `kernel/src/loader/mod.rs:105` | `unsafe {}` block | documented |
| `kernel/src/loader/mod.rs:121` | `unsafe {}` block | documented |
| `kernel/src/loader/mod.rs:154` | `unsafe {}` block | documented |
| `kernel/src/cap/space.rs:1747` | `unsafe {}` block | documented |
| `kernel/src/cap/space.rs:2865` | `unsafe {}` block | documented |
| `kernel/src/cap/space.rs:11348` | `unsafe {}` block | DEFERRED -- capability-space VCPU-handle interior mutability (`vcpu_ptr` latch derefs + `VcpuObject` methods) -- the handle provenance and pin/alias protocol need author knowledge |
| `kernel/src/cap/space.rs:11349` | `unsafe {}` block | DEFERRED -- capability-space VCPU-handle interior mutability (`vcpu_ptr` latch derefs + `VcpuObject` methods) -- the handle provenance and pin/alias protocol need author knowledge |
| `kernel/src/cap/space.rs:11372` | `unsafe {}` block | DEFERRED -- capability-space VCPU-handle interior mutability (`vcpu_ptr` latch derefs + `VcpuObject` methods) -- the handle provenance and pin/alias protocol need author knowledge |
| `kernel/src/cap/space.rs:11384` | `unsafe {}` block | DEFERRED -- capability-space VCPU-handle interior mutability (`vcpu_ptr` latch derefs + `VcpuObject` methods) -- the handle provenance and pin/alias protocol need author knowledge |
| `kernel/src/cap/space.rs:11506` | `unsafe {}` block | DEFERRED -- capability-space VCPU-handle interior mutability (`vcpu_ptr` latch derefs + `VcpuObject` methods) -- the handle provenance and pin/alias protocol need author knowledge |
| `kernel/src/cap/space.rs:11507` | `unsafe {}` block | DEFERRED -- capability-space VCPU-handle interior mutability (`vcpu_ptr` latch derefs + `VcpuObject` methods) -- the handle provenance and pin/alias protocol need author knowledge |
| `kernel/src/cap/space.rs:11511` | `unsafe {}` block | DEFERRED -- capability-space VCPU-handle interior mutability (`vcpu_ptr` latch derefs + `VcpuObject` methods) -- the handle provenance and pin/alias protocol need author knowledge |
| `kernel/src/cap/space.rs:11545` | `unsafe {}` block | DEFERRED -- capability-space VCPU-handle interior mutability (`vcpu_ptr` latch derefs + `VcpuObject` methods) -- the handle provenance and pin/alias protocol need author knowledge |
| `kernel/src/cap/space.rs:11584` | `unsafe {}` block | DEFERRED -- capability-space VCPU-handle interior mutability (`vcpu_ptr` latch derefs + `VcpuObject` methods) -- the handle provenance and pin/alias protocol need author knowledge |
| `kernel/src/cap/space.rs:11585` | `unsafe {}` block | DEFERRED -- capability-space VCPU-handle interior mutability (`vcpu_ptr` latch derefs + `VcpuObject` methods) -- the handle provenance and pin/alias protocol need author knowledge |
| `kernel/src/cap/space.rs:11592` | `unsafe {}` block | DEFERRED -- capability-space VCPU-handle interior mutability (`vcpu_ptr` latch derefs + `VcpuObject` methods) -- the handle provenance and pin/alias protocol need author knowledge |
| `kernel/src/cap/space.rs:11630` | `unsafe {}` block | DEFERRED -- capability-space VCPU-handle interior mutability (`vcpu_ptr` latch derefs + `VcpuObject` methods) -- the handle provenance and pin/alias protocol need author knowledge |
| `kernel/src/cap/space.rs:11631` | `unsafe {}` block | DEFERRED -- capability-space VCPU-handle interior mutability (`vcpu_ptr` latch derefs + `VcpuObject` methods) -- the handle provenance and pin/alias protocol need author knowledge |
| `kernel/src/cap/space.rs:11638` | `unsafe {}` block | DEFERRED -- capability-space VCPU-handle interior mutability (`vcpu_ptr` latch derefs + `VcpuObject` methods) -- the handle provenance and pin/alias protocol need author knowledge |
| `kernel/src/cap/space.rs:14183` | `unsafe {}` block | documented |
| `kernel/src/iommu/amd_vi.rs:248` | `unsafe {}` block | documented |
| `kernel/src/iommu/amd_vi.rs:264` | `unsafe fn` | documented |
| `kernel/src/iommu/amd_vi.rs:278` | `unsafe {}` block | documented |
| `kernel/src/iommu/amd_vi.rs:279` | `unsafe {}` block | documented |
| `kernel/src/iommu/amd_vi.rs:284` | `unsafe {}` block | documented |
| `kernel/src/iommu/amd_vi.rs:292` | `unsafe {}` block | documented |
| `kernel/src/iommu/amd_vi.rs:301` | `unsafe fn` | documented |
| `kernel/src/iommu/amd_vi.rs:310` | `unsafe {}` block | documented |
| `kernel/src/iommu/amd_vi.rs:318` | `unsafe {}` block | documented |
| `kernel/src/iommu/amd_vi.rs:331` | `unsafe {}` block | documented |
| `kernel/src/iommu/amd_vi.rs:334` | `unsafe {}` block | documented |
| `kernel/src/iommu/amd_vi.rs:413` | `unsafe {}` block | documented |
| `kernel/src/iommu/amd_vi.rs:415` | `unsafe {}` block | documented |
| `kernel/src/iommu/amd_vi.rs:433` | `unsafe {}` block | documented |
| `kernel/src/iommu/amd_vi.rs:441` | `unsafe {}` block | documented |
| `kernel/src/iommu/amd_vi.rs:500` | `unsafe {}` block | documented |
| `kernel/src/iommu/amd_vi.rs:504` | `unsafe {}` block | documented |
| `kernel/src/iommu/amd_vi.rs:522` | `unsafe {}` block | documented |
| `kernel/src/iommu/amd_vi.rs:588` | `unsafe {}` block | documented |
| `kernel/src/iommu/amd_vi.rs:609` | `unsafe {}` block | documented |
| `kernel/src/iommu/amd_vi.rs:614` | `unsafe {}` block | documented |
| `kernel/src/iommu/intel_vtd.rs:464` | `unsafe {}` block | documented |
| `kernel/src/iommu/intel_vtd.rs:521` | `unsafe fn` | documented |
| `kernel/src/iommu/intel_vtd.rs:525` | `unsafe {}` block | documented |
| `kernel/src/iommu/intel_vtd.rs:686` | `unsafe fn` | documented |
| `kernel/src/iommu/intel_vtd.rs:719` | `unsafe fn` | documented |
| `kernel/src/iommu/intel_vtd.rs:753` | `unsafe {}` block | documented |
| `kernel/src/iommu/intel_vtd.rs:756` | `unsafe {}` block | documented |
| `kernel/src/iommu/intel_vtd.rs:851` | `unsafe {}` block | documented |
| `kernel/src/iommu/intel_vtd.rs:853` | `unsafe {}` block | documented |
| `kernel/src/iommu/intel_vtd.rs:876` | `unsafe {}` block | documented |
| `kernel/src/iommu/intel_vtd.rs:883` | `unsafe {}` block | documented |
| `kernel/src/iommu/intel_vtd.rs:932` | `unsafe {}` block | documented |
| `kernel/src/iommu/intel_vtd.rs:1189` | `unsafe {}` block | documented |
| `kernel/src/iommu/intel_vtd.rs:1211` | `unsafe {}` block | documented |
| `kernel/src/iommu/intel_vtd.rs:1305` | `unsafe {}` block | documented |
| `kernel/src/iommu/intel_vtd.rs:1354` | `unsafe {}` block | documented |
| `kernel/src/iommu/intel_vtd.rs:1416` | `unsafe {}` block | documented |
| `kernel/src/iommu/intel_vtd.rs:1452` | `unsafe {}` block | documented |
| `kernel/src/iommu/intel_vtd.rs:1705` | `unsafe {}` block | documented |
| `kernel/src/iommu/intel_vtd.rs:1741` | `unsafe {}` block | documented |
| `kernel/src/iommu/intel_vtd.rs:1746` | `unsafe {}` block | documented |
| `kernel/src/iommu/intel_vtd.rs:1751` | `unsafe {}` block | documented |
| `kernel/src/iommu/intel_vtd.rs:1756` | `unsafe {}` block | documented |
| `kernel/src/iommu/intel_vtd.rs:1782` | `unsafe {}` block | documented |
| `kernel/src/iommu/mod.rs:1021` | `unsafe {}` block | documented |
| `kernel/src/iommu/mod.rs:2709` | `unsafe {}` block | documented |
| `kernel/src/acpi/madt.rs:418` | `unsafe {}` block | documented |
| `kernel/src/acpi/mod.rs:223` | `unsafe fn` | documented |
| `kernel/src/acpi/mod.rs:233` | `unsafe {}` block | documented |
| `kernel/src/acpi/rsdp.rs:28` | `unsafe {}` block | documented |
| `kernel/src/acpi/rsdp.rs:44` | `unsafe {}` block | documented |
| `kernel/src/acpi/rsdp.rs:64` | `unsafe {}` block | documented |
| `kernel/src/acpi/rsdp.rs:81` | `unsafe {}` block | documented |
| `kernel/src/acpi/sdt.rs:81` | `unsafe {}` block | documented |
| `kernel/src/acpi/sdt.rs:88` | `unsafe {}` block | documented |
| `kernel/src/acpi/sdt.rs:103` | `unsafe {}` block | documented |
| `kernel/src/sched/mod.rs:62` | `unsafe {}` block | documented |
| `kernel/src/sched/scheduler.rs:75` | `unsafe {}` block | documented |
| `kernel/src/sched/scheduler.rs:83` | `unsafe fn` | documented |
| `kernel/src/sched/scheduler.rs:85` | `unsafe {}` block | documented |
| `kernel/src/sched/scheduler.rs:272` | `unsafe {}` block | documented |
| `kernel/src/sched/scheduler.rs:414` | `unsafe {}` block | documented |
| `kernel/src/sched/scheduler.rs:1106` | `unsafe {}` block | documented |
| `kernel/src/sched/scheduler.rs:1921` | `unsafe {}` block | documented |
| `kernel/src/sched/scheduler.rs:3313` | `unsafe {}` block | documented |
| `kernel/src/sched/scheduler.rs:3846` | `unsafe {}` block | documented |
| `kernel/src/sched/scheduler.rs:4913` | `unsafe {}` block | documented |
| `kernel/src/sched/scheduler.rs:4951` | `unsafe {}` block | documented |
| `kernel/src/sched/scheduler.rs:4962` | `unsafe {}` block | documented |
| `kernel/src/sched/scheduler.rs:4990` | `unsafe {}` block | documented |
| `kernel/src/sched/scheduler.rs:5431` | `#[unsafe(...)]` attr | documented |
| `kernel/src/sched/scheduler.rs:5443` | `unsafe {}` block | documented |
| `kernel/src/sched/scheduler.rs:5666` | `unsafe {}` block | documented |
| `kernel/src/sched/scheduler.rs:5716` | `unsafe {}` block | documented |
| `kernel/src/sched/scheduler.rs:5726` | `unsafe {}` block | documented |
| `kernel/src/sched/scheduler.rs:5737` | `unsafe {}` block | documented |
| `kernel/src/sched/scheduler.rs:5748` | `unsafe {}` block | documented |
| `kernel/src/virtio/transport.rs:275` | `unsafe {}` block | documented |
| `kernel/src/virtio/transport.rs:283` | `unsafe {}` block | documented |
| `kernel/src/virtio/transport.rs:292` | `unsafe {}` block | documented |
| `kernel/src/virtio/transport.rs:300` | `unsafe {}` block | documented |
| `kernel/src/virtio/transport.rs:309` | `unsafe {}` block | documented |
| `kernel/src/virtio/transport.rs:317` | `unsafe {}` block | documented |
| `kernel/src/virtio/transport.rs:409` | `unsafe {}` block | documented |
| `kernel/src/pci/ecam.rs:243` | `unsafe {}` block | documented |
| `kernel/src/pci/ecam.rs:253` | `unsafe {}` block | documented |
| `kernel/src/pci/ecam.rs:345` | `unsafe {}` block | documented |
| `kernel/src/syscall/helpers.rs:431` | `unsafe {}` block | documented |
| `kernel/src/syscall/helpers.rs:517` | `unsafe {}` block | documented |
| `kernel/src/syscall/helpers.rs:550` | `unsafe {}` block | documented |
| `kernel/src/syscall/helpers.rs:583` | `unsafe {}` block | documented |
| `kernel/src/syscall/helpers.rs:614` | `unsafe {}` block | documented |
| `kernel/src/syscall/mod.rs:39` | `#[unsafe(...)]` attr | documented |
| `kernel/src/syscall/mod.rs:230` | `unsafe {}` block | documented |
| `kernel/src/syscall/mod.rs:375` | `unsafe {}` block | DEFERRED -- TCB-pinned `SyscallFrame` raw-pointer cast (`syscall_frame`/`f_addr`/`rx_frame_addr`/`tx_frame_addr`/`next_frame_addr`) or `VcpuObject` backend call -- frame provenance and pin lifetime need author knowledge |
| `kernel/src/syscall/mod.rs:426` | `unsafe {}` block | DEFERRED -- TCB-pinned `SyscallFrame` raw-pointer cast (`syscall_frame`/`f_addr`/`rx_frame_addr`/`tx_frame_addr`/`next_frame_addr`) or `VcpuObject` backend call -- frame provenance and pin lifetime need author knowledge |
| `kernel/src/syscall/mod.rs:451` | `unsafe {}` block | DEFERRED -- TCB-pinned `SyscallFrame` raw-pointer cast (`syscall_frame`/`f_addr`/`rx_frame_addr`/`tx_frame_addr`/`next_frame_addr`) or `VcpuObject` backend call -- frame provenance and pin lifetime need author knowledge |
| `kernel/src/syscall/mod.rs:664` | `unsafe {}` block | documented |
| `kernel/src/syscall/mod.rs:904` | `unsafe {}` block | documented |
| `kernel/src/syscall/mod.rs:915` | `unsafe {}` block | documented |
| `kernel/src/syscall/mod.rs:1087` | `unsafe {}` block | DEFERRED -- TCB-pinned `SyscallFrame` raw-pointer cast (`syscall_frame`/`f_addr`/`rx_frame_addr`/`tx_frame_addr`/`next_frame_addr`) or `VcpuObject` backend call -- frame provenance and pin lifetime need author knowledge |
| `kernel/src/syscall/mod.rs:1273` | `unsafe {}` block | documented |
| `kernel/src/syscall/mod.rs:1388` | `unsafe {}` block | documented |
| `kernel/src/syscall/mod.rs:1690` | `unsafe {}` block | DEFERRED -- TCB-pinned `SyscallFrame` raw-pointer cast (`syscall_frame`/`f_addr`/`rx_frame_addr`/`tx_frame_addr`/`next_frame_addr`) or `VcpuObject` backend call -- frame provenance and pin lifetime need author knowledge |
| `kernel/src/syscall/mod.rs:3314` | `unsafe {}` block | documented |
| `kernel/src/syscall/mod.rs:4806` | `unsafe {}` block | documented |
| `kernel/src/syscall/mod.rs:4917` | `unsafe {}` block | documented |
| `kernel/src/syscall/mod.rs:4928` | `unsafe {}` block | DEFERRED -- TCB-pinned `SyscallFrame` raw-pointer cast (`syscall_frame`/`f_addr`/`rx_frame_addr`/`tx_frame_addr`/`next_frame_addr`) or `VcpuObject` backend call -- frame provenance and pin lifetime need author knowledge |
| `kernel/src/syscall/mod.rs:5013` | `unsafe {}` block | documented |
| `kernel/src/syscall/mod.rs:5044` | `unsafe {}` block | DEFERRED -- TCB-pinned `SyscallFrame` raw-pointer cast (`syscall_frame`/`f_addr`/`rx_frame_addr`/`tx_frame_addr`/`next_frame_addr`) or `VcpuObject` backend call -- frame provenance and pin lifetime need author knowledge |
| `kernel/src/syscall/mod.rs:5059` | `unsafe {}` block | DEFERRED -- TCB-pinned `SyscallFrame` raw-pointer cast (`syscall_frame`/`f_addr`/`rx_frame_addr`/`tx_frame_addr`/`next_frame_addr`) or `VcpuObject` backend call -- frame provenance and pin lifetime need author knowledge |
| `kernel/src/syscall/mod.rs:5172` | `unsafe {}` block | documented |
| `kernel/src/syscall/mod.rs:5219` | `unsafe {}` block | documented |
| `kernel/src/syscall/mod.rs:5283` | `unsafe {}` block | documented |
| `kernel/src/syscall/mod.rs:5330` | `unsafe {}` block | documented |
| `kernel/src/syscall/mod.rs:5372` | `unsafe {}` block | documented |
| `kernel/src/syscall/mod.rs:5394` | `unsafe {}` block | documented |
| `kernel/src/syscall/mod.rs:5573` | `unsafe {}` block | DEFERRED -- TCB-pinned `SyscallFrame` raw-pointer cast (`syscall_frame`/`f_addr`/`rx_frame_addr`/`tx_frame_addr`/`next_frame_addr`) or `VcpuObject` backend call -- frame provenance and pin lifetime need author knowledge |
| `kernel/src/syscall/mod.rs:5587` | `unsafe {}` block | DEFERRED -- TCB-pinned `SyscallFrame` raw-pointer cast (`syscall_frame`/`f_addr`/`rx_frame_addr`/`tx_frame_addr`/`next_frame_addr`) or `VcpuObject` backend call -- frame provenance and pin lifetime need author knowledge |
| `kernel/src/syscall/mod.rs:5826` | `unsafe {}` block | documented |
| `kernel/src/syscall/mod.rs:5931` | `unsafe {}` block | DEFERRED -- TCB-pinned `SyscallFrame` raw-pointer cast (`syscall_frame`/`f_addr`/`rx_frame_addr`/`tx_frame_addr`/`next_frame_addr`) or `VcpuObject` backend call -- frame provenance and pin lifetime need author knowledge |
| `kernel/src/syscall/mod.rs:6110` | `unsafe {}` block | documented |
| `kernel/src/syscall/mod.rs:6544` | `unsafe {}` block | documented |
| `kernel/src/syscall/mod.rs:7549` | `unsafe {}` block | DEFERRED -- TCB-pinned `SyscallFrame` raw-pointer cast (`syscall_frame`/`f_addr`/`rx_frame_addr`/`tx_frame_addr`/`next_frame_addr`) or `VcpuObject` backend call -- frame provenance and pin lifetime need author knowledge |
| `kernel/src/syscall/mod.rs:8577` | `unsafe {}` block | documented |
| `kernel/src/syscall/mod.rs:8586` | `unsafe {}` block | documented |
| `kernel/src/syscall/mod.rs:8805` | `unsafe {}` block | documented |
| `kernel/src/syscall/mod.rs:8807` | `unsafe {}` block | documented |
| `kernel/src/syscall/mod.rs:8809` | `unsafe {}` block | documented |
| `kernel/src/syscall/mod.rs:9111` | `unsafe {}` block | documented |
| `kernel/src/syscall/telemetry.rs:10` | `unsafe {}` block | documented |
| `kernel/src/syscall/telemetry.rs:42` | `unsafe {}` block | documented |
| `kernel/src/syscall/telemetry.rs:49` | `unsafe {}` block | documented |
| `kernel/src/syscall/telemetry.rs:68` | `unsafe {}` block | documented |
| `kernel/src/syscall/telemetry.rs:82` | `unsafe {}` block | documented |
| `kernel/src/syscall/telemetry.rs:94` | `unsafe {}` block | documented |
| `kernel/src/syscall/telemetry.rs:106` | `unsafe {}` block | documented |
| `kernel/src/syscall/telemetry.rs:124` | `unsafe {}` block | documented |
| `kernel/src/syscall/telemetry.rs:140` | `unsafe {}` block | documented |
| `kernel/src/mm/frame.rs:138` | `unsafe fn` | documented |
| `kernel/src/mm/frame.rs:149` | `unsafe fn` | documented |
| `kernel/src/mm/mod.rs:89` | `unsafe {}` block | documented |
| `kernel/src/mm/mod.rs:272` | `unsafe {}` block | documented |
| `kernel/src/mm/pmm.rs:255` | `unsafe {}` block | documented |
| `kernel/src/mm/pmm.rs:353` | `unsafe extern "C" {}` block | documented |
| `kernel/src/mm/pmm.rs:360` | `unsafe {}` block | documented |
| `kernel/src/mm/pmm.rs:620` | `unsafe {}` block | documented |
| `kernel/src/mm/pmm.rs:651` | `unsafe {}` block | documented |
| `kernel/src/mm/pmm.rs:674` | `unsafe {}` block | documented |
| `kernel/src/mm/pmm.rs:689` | `unsafe {}` block | documented |
| `kernel/src/mm/pmm.rs:707` | `unsafe {}` block | documented |
| `kernel/src/mm/pmm.rs:718` | `unsafe {}` block | documented |
| `kernel/src/mm/pmm.rs:759` | `unsafe {}` block | documented |
| `kernel/src/mm/pmm.rs:777` | `unsafe {}` block | documented |
| `kernel/src/mm/pmm.rs:855` | `unsafe {}` block | documented |
| `kernel/src/mm/pmm.rs:874` | `unsafe {}` block | documented |
| `kernel/src/mm/pmm.rs:1107` | `unsafe {}` block | documented |
| `kernel/src/mm/pmm.rs:1140` | `unsafe fn` | documented |
| `kernel/src/mm/pmm.rs:1163` | `unsafe fn` | documented |
| `kernel/src/mm/tlb.rs:171` | `unsafe {}` block | documented |
| `kernel/src/mm/tlb.rs:256` | `unsafe {}` block | documented |
| `kernel/src/mm/tlb.rs:286` | `unsafe fn` | documented |
| `kernel/src/mm/tlb.rs:289` | `unsafe {}` block | documented |
| `kernel/src/mm/tlb.rs:300` | `unsafe fn` | documented |
| `kernel/src/mm/tlb.rs:304` | `unsafe {}` block | documented |
| `kernel/src/mm/tlb.rs:311` | `unsafe fn` | documented |
| `kernel/src/mm/tlb.rs:313` | `unsafe {}` block | documented |
| `kernel/src/mm/tlb.rs:483` | `unsafe {}` block | documented |
| `kernel/src/mm/tlb.rs:487` | `unsafe {}` block | documented |
| `kernel/src/mm/tlb.rs:566` | `unsafe {}` block | documented |
| `kernel/src/mm/tlb.rs:590` | `unsafe {}` block | documented |
| `kernel/src/mm/tlb.rs:708` | `unsafe {}` block | documented |
| `kernel/src/mm/tlb.rs:743` | `unsafe {}` block | documented |
| `kernel/src/mm/tlb.rs:782` | `unsafe {}` block | documented |
| `kernel/src/mm/tlb.rs:807` | `unsafe {}` block | documented |
| `kernel/src/mm/tlb.rs:816` | `unsafe {}` block | documented |
| `kernel/src/mm/tlb.rs:883` | `unsafe {}` block | documented |
| `kernel/src/mm/usercopy.rs:70` | `unsafe {}` block | documented |
| `kernel/src/mm/usercopy.rs:139` | `unsafe {}` block | documented |
| `kernel/src/mm/usercopy.rs:254` | `unsafe {}` block | documented |
| `kernel/src/mm/vmm.rs:312` | `unsafe {}` block | documented |
| `kernel/src/mm/vmm.rs:324` | `unsafe {}` block | documented |
| `kernel/src/mm/vmm.rs:417` | `unsafe {}` block | documented |
| `kernel/src/mm/vmm.rs:429` | `unsafe fn` | documented |
| `kernel/src/mm/vmm.rs:438` | `unsafe {}` block | documented |
| `kernel/src/mm/vmm.rs:474` | `unsafe {}` block | documented |
| `kernel/src/mm/vmm.rs:626` | `unsafe {}` block | documented |
| `kernel/src/mm/vmm.rs:715` | `unsafe {}` block | documented |
| `kernel/src/mm/vmm.rs:764` | `unsafe {}` block | documented |
| `kernel/src/mm/vmm.rs:805` | `unsafe {}` block | documented |
| `kernel/src/mm/vmm.rs:853` | `unsafe {}` block | documented |
| `kernel/src/mm/vmm.rs:882` | `unsafe {}` block | documented |
| `kernel/src/mm/vmm.rs:923` | `unsafe {}` block | documented |
| `kernel/src/mm/vmm.rs:1005` | `unsafe {}` block | documented |
| `kernel/src/mm/vmm.rs:1093` | `unsafe {}` block | documented |
| `kernel/src/mm/vmm.rs:1166` | `unsafe {}` block | documented |
| `kernel/src/mm/vmm.rs:1219` | `unsafe {}` block | documented |
| `kernel/src/mm/vmm.rs:1348` | `unsafe {}` block | documented |
| `kernel/src/mm/vmm.rs:1399` | `unsafe {}` block | documented |
| `kernel/src/mm/vmm.rs:1416` | `unsafe {}` block | documented |
| `kernel/src/mm/vmm.rs:1439` | `unsafe {}` block | documented |
| `kernel/src/mm/vmm.rs:1451` | `unsafe {}` block | documented |
| `kernel/src/mm/vmm.rs:1503` | `unsafe {}` block | documented |
| `kernel/src/mm/vmm.rs:1568` | `unsafe {}` block | documented |
| `kernel/src/mm/vmm.rs:2036` | `unsafe {}` block | documented |
| `kernel/src/mm/vmm.rs:2156` | `unsafe {}` block | documented |
| `kernel/src/ipc/buffer.rs:105` | `unsafe {}` block | documented |
| `kernel/src/ipc/buffer.rs:127` | `unsafe {}` block | documented |
| `kernel/src/ipc/buffer.rs:141` | `unsafe {}` block | documented |
| `kernel/src/ipc/buffer.rs:163` | `unsafe {}` block | documented |
| `kernel/src/ipc/buffer.rs:186` | `unsafe {}` block | documented |


## 6. Gates

Serial host suite, `tools/check-abi-freeze.sh`,
`cargo check -p vmm_smoke --target x86_64-unknown-none`, and rustfmt
parity on touched files (zero new diffs vs base) -- verbatim tails and
the expected-red classification live in
`kernel/logs/solo-integration/w16-unsafe-docs.cmd.txt`. Host pins:
`kernel/tests/r01a-host/src/r_w16_unsafe_docs.rs`.
