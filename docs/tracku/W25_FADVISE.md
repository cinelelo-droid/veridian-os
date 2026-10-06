# W25-FADVISE -- first posix_fadvise(2)/fadvise64(2) end-to-end
# in the guest: the six advisory doors on a real file, ranged +
# whole-file drops, the -EINVAL/-EBADF/-ESPIPE refusal doors,
# and the O_WRONLY acceptance the ABI actually makes

This lane lands the first **fadvise64(2)** path in the guest:
`fadvise64` (syscall 221 -- the `posix_fadvise` door) exercised
natively by the guest kernel for its own caller across the
whole advisory surface -- POSIX_FADV_NORMAL /
POSIX_FADV_RANDOM / POSIX_FADV_SEQUENTIAL /
POSIX_FADV_WILLNEED / POSIX_FADV_DONTNEED /
POSIX_FADV_NOREUSE on a real file, the
ranged offset+len doors, the whole-file len-0 doors, and every
refusal door the ABI admits. The guest already proves the file
surfaces the advice rides on (w25-fileio-persist's write+
re-open loop, w25-file-mmap's file-backed VMAs, w25-mmap-fault's
demand-faulted anon map) -- but no fadvise mark existed
anywhere in the tree: the file-advisory surface was
unexercised until this persona.

The persona is the w25-family shape: one static `-nostdlib`
binary packed as a standalone initramfs (no busybox), the
whole-line COM1 emits built by the shared `w25-proc-uart.h`
helpers plus this lane's `w25-fadvise-uart.h` door header
(pread64 17 / fadvise64 221, the POSIX_FADV_NORMAL 0 /
POSIX_FADV_RANDOM 1 / POSIX_FADV_SEQUENTIAL 2 /
POSIX_FADV_WILLNEED 3 / POSIX_FADV_DONTNEED 4 /
POSIX_FADV_NOREUSE 5 advice words, the EBADF/EINVAL/ESPIPE
errnos, and the four-argument syscall form fadvise64's
fd/offset/len/advice rides).

The lane proves the whole contract honestly:

- **The real file.** `open("/w25fa.tmp",
  O_RDWR|O_CREAT|O_TRUNC)` on the writable rootfs, a 16 KiB
  pattern write (`w=16384`), and the whole-file `pread64`
  baseline whose FNV-1a checksum (`ck=`) every re-read
  proof compares byte-exact (`rd0`).
- **The advisory doors.** WILLNEED, RANDOM, SEQUENTIAL,
  NORMAL, NOREUSE each return rc 0 with the byte stream
  re-read identical (`pv=1`). Advisory is
  semantic-preserving: the wire records acceptance +
  byte-exact preservation, not a kernel-internal
  readahead state.
- **The ranged doors.** `fadvise64(fd, 4096, 8192,
  WILLNEED)` and the same-range DONTNEED each return rc 0
  with the [4096,12288) slice re-read byte-identical
  (`rng`, `dnt`).
- **The whole-file drop.** `fadvise64(fd, 0, 0,
  DONTNEED)` -- len 0 means "to EOF" -- returns rc 0 and
  the full file re-reads byte-identical (`wdn`). On the
  ramfs rootfs the page-cache pages ARE the file, so the
  drop can only return the same bytes; the
  semantic-preservation claim is exactly what the
  re-read proves.
- **Refusal doors, each pinned verbatim.** Unknown advice
  `99` earns `-EINVAL` (`eib`); a closed fd earns
  `-EBADF` (`ebf`); a pipe end -- no `i_mapping` -- earns
  `-ESPIPE` (`esp`).
- **The O_WRONLY door, disclosed.** POSIX's wording
  suggests EBADF for a descriptor not open for reading;
  the Linux ABI does not make that distinction --
  `vfs_fadvise` carries no FMODE_READ gate, so the
  O_WRONLY fadvise returns rc 0 verbatim (`wro`,
  host-probed on 6.8 before the guest run, identical on
  the guest's 6.6.14 payload kernel).
- **Teardown + ledger.** The scratch fd's close returns
  rc 0 (`cls u=1`), and the `cnt` mark carries the
  per-syscall ledger `fv=12 op=3 wr=1 pr=9 cl=5`.

Marks ride the whole-line COM1 ledger: `w25fa <stage>
<fields> ok=N`, emitted AFTER each stage's own rc check
(failures emit `w25fa fail <stage>` and park, so no census
needle can alias them), the `w25rz` hush preamble stays
uncounted, and the `cnt` mark carries the per-syscall
ledger (fv= fadvise64 calls, op= opens, wr= writes,
pr= preads, cl= closes).

The carrier's `w25fa done:` census counts the eighteen
stage markers plus the ledger fields -- all 1s on the
wire, ledger `fv=12 op=3 wr=1 pr=9 cl=5`:

    [guest] w25fa ini pid=1 ppid=0 ok=1
    [guest] w25fa opn fd=3 w=16384 ok=1
    [guest] w25fa rd0 rd=16384 ck=f548178a92150383 ok=1
    [guest] w25fa wil rc=0 pv=1 ok=1
    [guest] w25fa rnd rc=0 pv=1 ok=1
    [guest] w25fa seq rc=0 pv=1 ok=1
    [guest] w25fa nrm rc=0 pv=1 ok=1
    [guest] w25fa nrs rc=0 pv=1 ok=1
    [guest] w25fa rng rc=0 pv=1 ok=1
    [guest] w25fa dnt rc=0 pv=1 ok=1
    [guest] w25fa wdn rc=0 pv=1 ok=1
    [guest] w25fa eib rc=-22 ok=1
    [guest] w25fa ebf rc=-9 ok=1
    [guest] w25fa wro fd=4 rc=0 ok=1
    [guest] w25fa esp rc=-29 ok=1
    [guest] w25fa cls u=1 ok=1
    [guest] w25fa cnt fv=12 op=3 wr=1 pr=9 cl=5 ok=1
    [guest] w25fa all ini=1 opn=1 rd0=1 wil=1 rnd=1
           seq=1 nrm=1 nrs=1 rng=1 dnt=1 wdn=1 eib=1
           ebf=1 wro=1 esp=1 cls=1 ok=1
    [vmm_smoke] w25fa done: ini=1 opn=1 rd0=1 wil=1
            rnd=1 seq=1 nrm=1 nrs=1 rng=1 dnt=1 wdn=1
            eib=1 ebf=1 wro=1 esp=1 cls=1 cnt=1 all=1
            fv=12 op=3 wr=1 pr=9 cl=5
    [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT

Evidence: `kernel/logs/w25-fadvise/carrier-release.
host-smp1-m768.log` (+ `.cmd.txt`), sidecar
`kernel/logs/solo-integration/w25-fadvise.cmd.txt`, host
pins `kernel/tests/r01a-host/src/r_w25_fadvise.rs`.
stage_span: `init/src/loader.rs` mega-line
`/* Re-aim (w25-fadvise union, FEATURED re-measure) */` --
the eighteen w25fa census arms + the fv/op/wr/pr/cl ledger
parses + `w25fa done` print unioned on top of the
w25-madvise union tip grew the FEATURED union ELF two
pages (first LOAD 137 -> 139; agent.ld-linked, readelf
per-segment ceil(filesz/4096) + 16 stack + DDENV): 166
PT_LOAD pages (139+16+11) = demand 183, band 3888..4071,
`limit: 4069 -> 4071`, merged-tip ELF sha256
f95cacf43e41e2be6dbfdfb59a3d51f4c8285436a7d6fa17816ddf28766253bd.
