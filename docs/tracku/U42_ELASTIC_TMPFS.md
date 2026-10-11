# U42 - elastic native RAM files

Branch `feat/u42-elastic-tmpfs`, stacked on the published U41 commit
`aa2a268ebe23863c8561737b72e52495211a77c7`. The native writable
filesystem remains the R-U-4 tmpfs provider on the existing D3 wire.

Previously each of eight files owned a fixed 8 KiB slice. A ninth
kilobyte refused even with the other seven slices empty. U42 keeps
eight file records and the same 64 KiB of data RAM, but shares sixteen
4 KiB pages among the files. A file can reach 64 KiB when space permits.
Empty files reserve no data page; every nonempty tail consumes a full
page. Eight one-byte files therefore consume 32 KiB of the pool.

The existing `cp`/`mv` client ceiling follows the new 64 KiB per-file
limit. For example, a 12 KiB source can be copied into tmpfs with room
for both extents; a 48 KiB RAM source cannot fit a second complete
copy in this pool. The latter reports the existing typed `no-space`
error. The client attempts to delete the partial destination, closes
both handles and leaves the source intact. This is bounded copy
cleanup, not an atomic multi-operation transaction or rename.

## Storage behavior

- `CREATE` still creates or truncates then opens a file. Truncation
  releases all its pages and resets its execute grant to zero. The
  existing open-handle limit and generation/tombstone behavior remain.
- Each `WRITE` carries at most 40 bytes. Required growth is checked
  in full before allocation or copying. A refused WRITE changes no
  data, length, page ownership or fd cursor. Overwrites need no new
  pages and work even when the pool is full.
- Writes past 64 KiB return `file-too-large`; lack of global free
  pages below that limit returns `no-space`. A ninth file still
  returns `too-many-files`. Sparse writes stay malformed.
- READ and READ_BULK traverse the file's logical page map; SEEK,
  STAT and LS retain the existing logical-length and cursor semantics.
  Different sessions keep their own handles/cursors and pull stages.
- DELETE/truncation erases every owned page, including padding past
  the old visible length, before releasing it. Slot reuse cannot make
  an old fd refer to the next file: the existing generation check stays.
- Metadata costs 200 additional bytes on x86_64. The all-zero page-map
  encoding keeps the arena in BSS; no heap or extra data reservation.

`mounts` names the shared-page policy. `df`/`du` still report logical
file byte totals; they do not report physical page occupancy. Other
shell utilities retain their own stated input/output bounds. This
phase adds no directories, disk writes, executable-image loader,
service wire, syscall, device driver or Ring-0 code.

## Validation and reproduction

```sh
python3 tools/check-u42-host.py --output-dir /tmp/veridian-u42-host
```

The driver compiles the actual storage, provider tables/dispatcher,
session table, contract, ServiceName codec, shell copy helpers and
runtime bounded bulk-read implementation. The IPC boundary is a host
`call_words` hook with pre-bound real sessions; registry, HELLO
transport, capabilities and hardware are not emulated. **31 tests
pass**: 13 storage tests (including a 1,200-step independent byte-vector
comparison), 13 native dispatcher/copy tests and five session tests.
Coverage includes large-file copy, full-pool overwrite, no-space
admission without partial mutation, cleanup/reuse, session isolation,
stale handles, size/slot bounds and execute-grant rules.

The host pin library imports those same 13 storage tests as `r_u42`.
Existing current-state pins follow the new per-file ceiling and the
actual full-page release primitive. Historical reports remain intact.
The selected regressions and exclusions are recorded in the sidecar;
the full host suite is not claimed green. Thirteen unrelated failures
in the initial broad selection also fail when that compiled pin binary
is re-rooted onto the U41 base source archive. This is an exact named
comparison, not a separate compilation of the full baseline crate.

```sh
python3 tools/run-u42-tcg.py --run-root /tmp/veridian-u42 \
  --target-dir /tmp/veridian-u42-target --build-only
python3 tools/run-u42-tcg.py --run-root /tmp/veridian-u42 --skip-build
```

The runner uses the U41 image/console observer with a U42 drive and
explicit tmpfs source hashes. It builds native UEFI/kernel/init and
19 tar members, omitting the optional assistant. It measures and
checks both staging bands: tmpfs has **31 PT_LOAD pages + 4 stack +
1 DDENV = 36 slots** inside **1140..1199** (59 reserved, 23 headroom);
shell remains 96 inside 1340..1436. Loader slot reservations stay fixed.
The preceding U41 tmpfs image measured 30 LOAD + 5 = 35 slots.

The scripted session checks mounts, grows a 16,640-byte RAM file,
copies it, exhausts the shared pool, checks failed-copy cleanup,
reuses released pages and truncates a large file. Checks inspect only
console response after the echoed input, not expected text in input.
`--qemu`, `--qemu-data-dir`, `--ovmf-code`, `--ovmf-vars` and
`--icount auto|3` support the same recorded emulation profiles as U41.

The final fixed-shift-3 TCG/max/smp1 image reached native U3WIRE and
`veridian> `, but the first `m` of `mounts` produced no echo within
the 30-second observer bound. No complete command was sent/completed;
the session verdict is **BOUND**. The filesystem has host/compile
evidence, no new-operation TCG pass, KVM/SMP/performance/inference or
hardware claim. Raw/saved serial receipts and read-only QMP diagnosis
are retained with image/source hashes under `kernel/logs/u42/`.

## Integration boundary

The latest fetched `wave1-integration` head
`398b816a5175f19b7d9cf429d5619f26b0d4a203` still fails the required ABI
guard on upstream `D3Session.pull_stage`, absent from the frozen
manifest and amendment record. The read-only detached-head check is
retained. U42 therefore continues on the published, validated U41
base; its full ABI guard passes. Integrating onto that newer head
requires the inherited freeze finding to be resolved first.

Commands, selected regressions, gates, receipts and scope are recorded
in `kernel/logs/solo-integration/u42.cmd.txt`.
