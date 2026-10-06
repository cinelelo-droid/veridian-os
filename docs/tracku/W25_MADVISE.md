# W25-MADVISE -- first madvise(2) end-to-end in the guest:
# DONTNEED zero-fill, the advisory doors, MADV_FREE, the
# shared-vs-private distinction, and the -EINVAL/-ENOMEM
# refusal doors

This lane lands the first **madvise(2)** path in the guest:
`madvise` (syscall 28) exercised natively by the guest kernel
for its own caller across the whole advisory surface -- the
MADV_DONTNEED discard proof, the MADV_WILLNEED/RANDOM/
SEQUENTIAL/NORMAL hint doors, MADV_FREE, and every refusal
door. The guest already proves the mapping surfaces the
advice rides on
(w25-mmap-fault's demand-faulted anon map, w25-file-mmap's
file-backed VMAs, w25-mremap's resize loop) -- but no madvise
mark existed anywhere in the tree: the advisory surface was
unexercised until this persona.

The persona is the w25-family shape: one static `-nostdlib`
binary packed as a standalone initramfs (no busybox), the
whole-line COM1 emits built by the shared `w25-proc-uart.h`
helpers plus this lane's `w25-madvise-uart.h` door header
(mmap 9 / munmap 11 / madvise 28 / fsync 74, the PROT_/MAP_
words, MADV_NORMAL 0 / RANDOM 1 / SEQUENTIAL 2 / WILLNEED 3 /
DONTNEED 4 / FREE 8, the ENOMEM/EINVAL errnos, and the
six-argument syscall form mmap needs).

Prefix divergence, disclosed: the dispatch's `w25ma` wire
prefix is owned by w25-mount-api's census arms (`w25ma
<stage>` is already counted on this wire), so the lane rides
`w25mad` -- the w25efd eventfd precedent: neither census can
alias the other.

The lane proves the whole contract honestly:

- **The private DONTNEED zero-fill.** An 8 KiB private
  anonymous RW map is filled with a pattern whose FNV-1a
  checksum lands on the wire; `madvise(map, 8K,
  MADV_DONTNEED)` returns 0 and the range re-reads
  zero-fill (`z=1`) on the next touch -- the discard
  semantics verbatim.
- **Refill + repeat.** The discarded range takes a second
  pattern (`rfi`), then a second DONTNEED (`dn2`) again
  earns rc 0 + zero-fill -- the repeated-call leg.
- **The advisory doors.** WILLNEED, RANDOM, SEQUENTIAL,
  NORMAL each return rc 0 with the 0x11-salt contents
  preserved byte-exact (`pv=1`). These are hint-only doors:
  the wire records acceptance + no observable semantic
  change, not a kernel-internal readahead state.
- **MADV_FREE.** Accepted (rc 0); `zp=` records the
  observed post-state verbatim (0 = retained on the guest
  kernel's build) and is NOT asserted -- FREE's post-state
  is unspecified by the contract.
- **The shared-vs-private distinction.** A scratch file on
  the writable rootfs (pattern A via write+fsync), mapped
  MAP_SHARED and rewritten through the map (pattern B);
  `madvise(shm, 8K, DONTNEED)` returns 0 but the range is
  NOT zeroed (`z=0`): the shared page cache keeps the dirty
  map-writes (`mb=1`, `fb=0`) -- private-anon pages drop,
  shared file pages do not.
- **Refusal doors, each pinned verbatim.** Unknown advice
  `99` earns `-EINVAL`; an unaligned `addr` earns `-EINVAL`;
  DONTNEED on the never-mapped `0x700000000000` earns
  `-ENOMEM`.
- **Teardown.** Both maps munmap rc 0 (`u=2`), the call
  ledger records `mv=11 mm=2 um=2`.

Marks ride the whole-line COM1 ledger: `w25mad <stage>
<fields> ok=N`, emitted AFTER each stage's own rc check
(failures emit `w25mad fail <stage>` and park, so no census
needle can alias them), the `w25rz` hush preamble stays
uncounted, and the `cnt` mark carries the per-syscall
ledger (mv= madvise calls, mm= mmaps, um= munmaps).

The carrier's `w25mad done:` census counts the nineteen
stage markers plus the ledger fields -- all 1s on the
wire, ledger `mv=11 mm=2 um=2`:

    [guest] w25mad ini pid=1 ppid=0 ok=1
    [guest] w25mad map ptr=00007f76f6b73000 ok=1
    [guest] w25mad fil ck=9dd1080e82d90383 ok=1
    [guest] w25mad dnt rc=0 z=1 ok=1
    [guest] w25mad rfi ck=b9eb167590f38383 ok=1
    [guest] w25mad dn2 rc=0 z=1 ok=1
    [guest] w25mad wil rc=0 pv=1 ok=1
    [guest] w25mad rnd rc=0 pv=1 ok=1
    [guest] w25mad seq rc=0 pv=1 ok=1
    [guest] w25mad nrm rc=0 pv=1 ok=1
    [guest] w25mad fre rc=0 zp=0 ok=1
    [guest] w25mad shm fd=3 w=8192 fs=0
           ptr=00007f76f6b71000 b=1 ok=1
    [guest] w25mad sdn rc=0 z=0 mb=1 fb=0 ok=1
    [guest] w25mad eib rc=-22 ok=1
    [guest] w25mad eiu rc=-22 ok=1
    [guest] w25mad enm rc=-12 ok=1
    [guest] w25mad unm u=2 ok=1
    [guest] w25mad cnt mv=11 mm=2 um=2 ok=1
    [guest] w25mad all ini=1 map=1 fil=1 dnt=1 rfi=1
           dn2=1 wil=1 rnd=1 seq=1 nrm=1 fre=1 shm=1 sdn=1
           eib=1 eiu=1 enm=1 unm=1 ok=1
    [vmm_smoke] w25mad done: ini=1 map=1 fil=1 dnt=1
            rfi=1 dn2=1 wil=1 rnd=1 seq=1 nrm=1 fre=1
            shm=1 sdn=1 eib=1 eiu=1 enm=1 unm=1 cnt=1
            all=1 mv=11 mm=2 um=2
    [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT

Evidence: `kernel/logs/w25-madvise/carrier-release.
host-smp1-m768.log` (+ `.cmd.txt`), sidecar
`kernel/logs/solo-integration/w25-madvise.cmd.txt`, host
pins `kernel/tests/r01a-host/src/r_w25_madvise.rs`.
stage_span: `init/src/loader.rs` mega-line
`/* Re-aim (w25-madvise union, FEATURED re-measure) */` --
the nineteen w25mad census arms + the mv/mm/um ledger
parses + `w25mad done` print unioned on top of the
w25-mremap union tip grew the FEATURED union ELF one page
(first LOAD 136 -> 137; agent.ld-linked, readelf
per-segment ceil(filesz/4096) + 16 stack + DDENV): 164
PT_LOAD pages (137+16+11) = demand 181, band 3888..4069,
`limit: 4068 -> 4069`, merged-tip ELF sha256
86cafc0bb167b0c53e96ebc4beaece1aef02047fb90167535b91bcc79b1426ec.
