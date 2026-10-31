# W19 Second Boot -- the guest survives SYS_VM_RESET and boots again

Lane: `w19-second-boot` on `feat/w19-second-boot`, base
`origin/wave1/integration`. Scope: vmm_smoke + init + linux guest
payload plumbing only -- zero `kernel/src` + `shared` bytes.

w19-reset-trampoline (merged @6d26ad891) closed the
delivery-fault wedge: a real SysRq-C panic escalates in-guest
(delivery fault -> #DF -> triple fault), the w17r reset door
latches, `SYS_VM_RESET` commits, and the re-authored vCPU enters
the flat-32 path again. Its named bound was the second boot's
`startup_32+0xfd` #GP at `rip=0x1000fd` -- parked explicitly as a
commit-domain restage question. This lane names the class, fixes
it, and drives the second boot all the way to userspace --
matching the first boot's own evidence verbatim, twice
(resets=2: boot 2 ran the full cycle through `w17r reset commit
n=2`; boot 3 re-ran banner -> init -> SysRq-C panic -> triple and
met the reset door bound: `w19 bound: triple past reset door` at
`w17r_commit == W17R_MAX_RESETS` (2) -- no third commit exists
by design).

## Root cause -- dirty member + dirty RAM, not a VMCS gap

`SYS_VM_RESET` preserves all guest RAM by contract; silicon's own
warm reset re-POSTs it. Boot 2 and boot 1 run a byte-identical
exit stream (verify_cpu CPUIDs at 0xec31c9..0xec327f, EFER rd/wr
at 0x1000eb/0x1000f1 -- verified verbatim in the trampoline
lane's log), so every divergence lives in guest memory, not in
what `author_vcpu_entry` restages. Two member-resident mutations
boot 1 left behind wedged boot 2 on the dirty bytes:

**Wall 1 -- `startup_32+0xfd` `ltr ax`** (opcode `0f 00 d8`,
selector 0x20). Boot 1's own `ltr` marked the in-image TSS
descriptor busy (byte5 `0x89` -> `0x8B`); `ltr` on a busy-TSS
descriptor is a #GP. The w17r commit restages only the five
authored pages -- the member span kept the mark, so boot 2's
identical `ltr` read the dirty descriptor and faulted.

**Wall 2 -- `startup_32+0x264` `retfq`** to CS=0x10. The kernel's
lgdt pseudo-descriptor SELF-RELOCATES: `lea rax,[rip+0x9d8e0d]`
then `add [rax+2], rax` at staged offset +0x253 -- not
idempotent. Boot 1 computed base 0x10+0xAD9060=0xAD9070; boot 2
recomputed 0xAD9070+0xAD9060=0x15B20D0, a garbage GDTR base. The
far return's descriptor fetch landed on member-image bytes
(P=1 sys-type 0xd) and #GP'd with `gdtr=0x15b20d0` in the probe.

Both are instances of one class: any member-resident byte the
guest rewrote persists across the door, and boot 2's early code
re-reads them as the file bytes they no longer are.

Not the parked stale-PDPTR kernel question: wall 1 fires with
`cr0=0x21` (paging OFF -- no translation at all), and wall 2's
faulting descriptor is the guest's own garbage base pointing at
its own image bytes. Provenance (corr-w19-second-boot): the
dev-run probe lines this lane cited as evidence (`w19sb probe
rip=0x100264 ... gdtr=0x15b20d0`, `rip=0x1422f8`) are
uncommitted -- they exist only in pre-fix dev runs where the
walls still occurred; the committed log contains zero hits for
any of them, and the fix makes them impossible. The root cause
stands on the byte-exact payload re-derivation (member offsets
verified in `kernel/payloads/linux/bzImage`) plus the file's
pristine bytes, not on those lines. The kernel-side question
stays parked where the trampoline lane left it.

## Fix -- snapshot + restore + re-POST (vmm_smoke only)

Two halves play at commit time, after `SYS_VM_RESET` commits and
before re-entry:

1. **RAM re-POST** (`w19sb_rambo`): memset the zero-cover spans
   init's own stager cleared (`con::zero_runs(&plan)`) through
   the `W11_GVA_BASE` flat window, chunked 1 MiB/call. The wiped
   set is the complement of the authored spans -- the gaps
   between them: [0, zpage), [gdt+4K, acpi), [acpi+4K, acpi band
   end), [kernel_end, initrd_gpa), and [initrd staged end,
   ram_size). This is what silicon's re-POST does to the RAM the
   reset door keeps.
2. **Member restore** (`w19sb_snap_restore`): before the FIRST
   entry, `w19sb_snap_store` copies the member's file-pristine
   bytes through the flat window into 5 grant-band 2 MiB frames
   at `W11_SNAP_VA` (the flat window frames ARE the member's EPT
   frames -- no pristine twin exists anywhere else; the stage
   band cannot carry a ~10 MiB member in .bss). At commit the
   snapshot writes back over member pages 1.. -- page 0 is the
   unresolvable cptr hole and stays untouched.

`w19sb_ltr_scrub` stays as defense-in-depth: a post-commit #GP
whose signature matches a selector-form `ltr` -- RAX holds a
GDT-indexed selector and the live GDTR descriptor at that slot
is a busy-TSS (system type 0xB/0x3) -- still clears the busy
bit and re-enters without reflecting, gated `w17r_commit != 0`,
bounded at 8. No byte-level `ltr` decode is possible: the fault
site sits in member page 0, the cptr-unresolvable hole
`w19sb_gread` refuses -- the selector + descriptor signature is
the gate. With the member restored it never fires -- the
canonical run's `scrubs=0` -- but it keeps the named bound
honest if a later wall lands on the same instruction shape.

## Forensics added

- `w19sb staged head=... ltrsite=...` -- member head + `ltr`
  site bytes at commit before re-entry. Both fields print empty
  by construction: they read member page 0, the
  cptr-unresolvable hole `w19sb_gread` refuses. `w19sb page0=`
  is empty by construction for the same reason.
- `w19sb probe rip= rsp= ripb@ tss@ gdt@<lin>><phys> stk@
  retcs@<lin>><phys> va= regs seg` -- live regs plus the fault
  bytes, GDTR descriptor, pushed-cs descriptor and stack slice,
  each resolved linear->physical through the guest's own page
  tables via `w19sb_walk` (canonical 39/30/21/12 level bits),
  on the first 8 post-commit exceptions. In the pre-corr
  canonical log every walk-dependent field was dead: the walk
  indexed each level with the PARENT level's bits, so `va=`
  never printed and `gdt@`/`retcs@`/`stk=`/`tss@`/`ripb=` fell
  back to (or read at) the raw linear address. The corr run's
  log (`kernel/logs/corr-w19-second-boot/
  carrier-release.host-smp1-m768.log`) carries the real
  resolved lines.
- `w19sb member snap=N` / `w19sb ram wiped=N` /
  `w19sb member restored=N` -- the snapshot store, the re-POST
  wipe, and the per-commit restore.
- `w19sb done: resets=N stage=<named> exits=N scrubs=N` -- the
  lane tail: a monotone stage ledger (`committed -> re-authored
  -> entered -> member-text -> ltr-scrub -> decomp-high ->
  kernel-hi -> console -> userspace`) tracking how far the
  rebooted guest climbed. `stage=userspace` latches only on a
  sampled ring-3 exit (cs RPL==3 with rip < 2 GiB post-commit);
  it reports "a ring-3 exit was observed at least once post
  commit" as a monotone max, not a per-boot attribution -- the
  per-boot ring-3 evidence is the `cpl=3` exits at rip=0x401000
  inside each boot window plus the per-boot `PID: 1 Comm: init`
  panic dumps.

## Evidence

Canonical carrier log (ext-reset trigger initramfs, SysRq-C
panic):
`kernel/logs/w19-second-boot/carrier-release.host-smp1-m768.log`

The panic -> triple -> reset -> second-boot sequence, verbatim,
twice:

```
[guest] [   17.932420] Kernel panic - not syncing: sysrq triggered crash
[vmm_smoke] w19 dlvry v=0xe -> triple
[vmm_smoke] w17r reset req triple
[vmm_smoke] w17r reset commit n=1 @exits=8326 gen=1
[vmm_smoke] w17r re-authored: flat-32 entry
[vmm_smoke] w19sb ram wiped=63007p
[vmm_smoke] w19sb member restored=2521p
[guest] [    0.000000] Linux version 6.6.14-0-virt ... #1-Alpine
[guest] [    0.000000] printk: bootconsole [uart0] enabled
[guest] [   12.902887] Kernel panic - not syncing: sysrq triggered crash
[vmm_smoke] w17r reset commit n=2 @exits=16668 gen=2
[guest] [    0.000000] Linux version 6.6.14-0-virt ... #1-Alpine
[vmm_smoke] w19sb done: resets=2 stage=userspace exits=25003 scrubs=0
```

Boot 2 and boot 3 each printed the banner, read the authored
zeropage/e820, enabled early console, ran init in userspace
(`CPU: 0 PID: 1 Comm: init`), and took their own SysRq-C panic
-> triple. Boot 2's triple committed the second reset
(`w17r reset commit n=2`); boot 3's met the reset door bound --
`w19 bound: triple past reset door`, `w17r_commit ==
W17R_MAX_RESETS` (2), no `req`/`commit n=3` -- and the leg
broke to teardown. `scrubs=0`: the restore subsumes the ltr
wall; the scrub arm never needed to fire.

## Bounds noted (not fixed, in vmm_smoke scope or out)

- The root stale-PDPTR shadow stays parked as a kernel/src
  question (w19-reset-trampoline's bound, verbatim). This lane's
  walls are provably not it (paging off at wall 1; the guest's
  own garbage base at wall 2).
- Member page 0 is the cptr-unresolvable hole in the flat
  window; the restore covers pages 1.. and page 0 stays dirty.
  Nothing in the boot flow reads it before writing it (the
  zero-page authoring is separate) -- named bound if a later
  wall lands there.
- Only the register-form `ltr` scrub is kept; a memory-operand
  `ltr` or a different post-commit #GP falls through to the w19
  deliverability cascade and names itself there.
