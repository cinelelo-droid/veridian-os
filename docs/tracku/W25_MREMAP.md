# W25-MREMAP -- first mremap(2) end-to-end in the guest:
# grow-in-place, MAYMOVE relocation, shrink, DONTUNMAP, and
# the -ENOMEM/-EINVAL/-EFAULT doors

This lane lands the first **mremap(2)** path in the guest:
`mremap` (syscall 25) exercised natively by the guest kernel
for its own caller across the whole resize loop -- in-place
growth, relocation, shrink, and MREMAP_DONTUNMAP's move-
without-unmap semantics. The guest already proves the
anonymous-map surfaces the remap rides on (w25-mmap-fault's
demand-faulted anon map, w25-file-mmap's file-backed VMAs,
w25-userfaultfd's missing-page machinery) -- but no mremap
mark existed anywhere in the tree: the grow/relocate/shrink/
dontunmap chain and every refusal door were unexercised
until this persona.

The persona is the w25-family shape: one static `-nostdlib`
binary packed as a standalone initramfs (no busybox), the
whole-line COM1 emits built by the shared `w25-proc-uart.h`
helpers plus this lane's `w25-mremap-uart.h` door header
(mmap 9 / munmap 11 / mremap 25 / read 0, the PROT_/MAP_
words, MREMAP_MAYMOVE 1 / MREMAP_FIXED 2 /
MREMAP_DONTUNMAP 4, the ENOMEM/EFAULT/EINVAL errnos, the
six-argument syscall form mmap needs, and the read(2)-into-
VA -EFAULT probe).

The lane proves the whole contract honestly:

- **Deterministic layout by construction.** A 4 MiB
  PROT_NONE MAP_FIXED reservation at `0x600000000000`, then
  munmap of its 1 MiB head, mints a known free hole
  `[B, B+1M)` below the surviving reservation tail -- so the
  grow-in-place verdict is decided by construction, never by
  the kernel's next-free-slot pick.
- **Grow-in-place.** `mremap(B, 8K, 16K, 0)` returns the
  SAME virtual address (the hole above admits the growth),
  the first 8 KiB checksum (`pv=1` on the FNV-1a fill
  digest), and the grown half reads zero-fill on first
  touch then takes a second pattern -- new pages fault
  zero-fill and are writable.
- **The -ENOMEM door.** With a blocker VMA parked flush at
  `map+16K`, `mremap(B, 16K, 32K, 0)` earns `-ENOMEM`
  verbatim: growth past a live VMA without MAYMOVE is
  refused.
- **Real MAYMOVE relocation.** The kernel relocates only
  when growth is actually blocked -- the same 16K -> 32K
  request with MREMAP_MAYMOVE returns a DIFFERENT VA with
  all 16 KiB byte-exact (`pv=1` against the pre-move
  checksum).
- **The old VA is unmapped.** Two `read(/dev/zero, dead_va,
  1)` probes into the old range each earn `-EFAULT` -- the
  kernel's copy_to_user refuses the dead pages. (write() to
  /dev/null never dereferences the user buffer, so the probe
  rides read(2); the guest's -EFAULT lands verbatim.)
- **Shrink.** `mremap(nva, 32K, 8K, 0)` keeps the same VA
  (the kernel never relocates a shrink), the first 8 KiB
  preserved, and the released tail `[nva+8K, nva+32K)`
  faults on the same read-probe.
- **MREMAP_DONTUNMAP.** A same-size move on a fresh 8 KiB
  anon map: the pages land at the new VA byte-exact AND the
  OLD VMA stays mapped, reads re-faulting fresh zero pages
  -- the documented Linux >= 5.7 semantics, verbatim.
- **Refusal doors, each pinned verbatim.** FIXED without
  MAYMOVE, the unknown flag bit `0x8`, an unaligned
  old_address, and DONTUNMAP on a grow (old_len != new_len)
  each earn `-EINVAL`; a never-mapped old_address earns
  `-EFAULT`.
- **Teardown.** The reservation tail, blocker, shrunk base
  map, DONTUNMAP destination, and the still-mapped
  DONTUNMAP old VMA all munmap rc 0 (`u=5`).

Marks ride the whole-line COM1 ledger: `w25mr <stage>
<fields> ok=N`, emitted AFTER each stage's own rc check
(failures emit `w25mr fail <stage>` and park, so no census
needle can alias them), the `w25rz` hush preamble stays
uncounted, and the `cnt` mark carries the per-syscall
ledger (mr= mremap calls, mm= mmaps, um= munmaps, ef= the
-EFAULT read-probes).

The carrier's `w25mr done:` census counts the twenty-two
stage markers plus the ledger fields -- all 1s on the wire,
ledger `mr=10 mm=4 um=6 ef=3`:

    :33058 [guest] w25mr ini pid=1 ppid=0 ok=1
    :34424 [guest] w25mr rsv ptr=0000600000000000 uhr=0 ok=1
    :35658 [guest] w25mr map ptr=0000600000000000 ok=1
    :36889 [guest] w25mr fil ck=9dd1080e82d90383 ok=1
    :38387 [guest] w25mr gip ptr=0000600000000000 same=1
           pv=1 ok=1
    :39832 [guest] w25mr zfi z=1 wr=1
           ck=22a58e916c7a4383 ok=1
    :41066 [guest] w25mr blk ptr=0000600000004000 ok=1
    :41991 [guest] w25mr enm rc=-12 ok=1
    :43511 [guest] w25mr mov ptr=00007fde554ec000 moved=1
           pv=1 ok=1
    :44610 [guest] w25mr old p0=-14 p1=-14 ok=1
    :46108 [guest] w25mr shr ptr=00007fde554ec000 same=1
           pv=1 ok=1
    :47022 [guest] w25mr sht p=-14 ok=1
    :48713 [guest] w25mr dmm ptr=00007fde554f2000
           ck=a507f9ed4c78c383 ok=1
    :50353 [guest] w25mr dtm ptr=00007fde554f0000 moved=1
           pv=1 zr=1 ok=1
    :51279 [guest] w25mr eif rc=-22 ok=1
    :52205 [guest] w25mr eib rc=-22 ok=1
    :53130 [guest] w25mr eiu rc=-22 ok=1
    :54056 [guest] w25mr eid rc=-22 ok=1
    :54982 [guest] w25mr eum rc=-14 ok=1
    :55841 [guest] w25mr unm u=5 ok=1
    :57075 [guest] w25mr cnt mr=10 mm=4 um=6 ef=3 ok=1
    :60488 [guest] w25mr all ini=1 rsv=1 map=1 fil=1 gip=1
           zfi=1 blk=1 enm=1 mov=1 old=1 shr=1 sht=1 dmm=1
           dtm=1 eif=1 eib=1 eiu=1 eid=1 eum=1 unm=1 ok=1
    :105961 [vmm_smoke] w25mr done: ini=1 rsv=1 map=1 fil=1
            gip=1 zfi=1 blk=1 enm=1 mov=1 old=1 shr=1 sht=1
            dmm=1 dtm=1 eif=1 eib=1 eiu=1 eid=1 eum=1 unm=1
            cnt=1 all=1 mr=10 mm=4 um=6 ef=3
    :105970 [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT

Evidence: `kernel/logs/w25-mremap/carrier-release.
host-smp1-m768.log` (+ `.cmd.txt`), sidecar
`kernel/logs/solo-integration/w25-mremap.cmd.txt`, host
pins `kernel/tests/r01a-host/src/r_w25_mremap.rs`.
stage_span: `init/src/loader.rs` mega-line
`/* Re-aim (w25-mremap union, FEATURED re-measure) */` --
the twenty-two w25mr census arms + the mr/mm/um/ef ledger
parses + `w25mr done` print unioned on top of the
w25-itimer tip grew the FEATURED union ELF one page
(first LOAD 134 -> 135; agent.ld-linked, readelf
per-segment ceil(filesz/4096) + 16 stack + DDENV): 162
PT_LOAD pages (135+16+11) = demand 179, band 3888..4067,
`limit: 4066 -> 4067`, merged-tip ELF sha256
f80e69acee18360f96858878579874885c55fb6c4c1e66f8bafba7e2c45eba9e.
