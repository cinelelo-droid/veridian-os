# U46: Native directory and metadata API

Branch `feat/u46-native-directory-api`, stacked on published U45
`02aa26143a3aac4e51aca48be4e3bbc2fec4905c`, carrying U41-U45 from
integration `c1c46da607a1bdfb5a3d015860be15412c201089`.

## Native commands

```
run ls
run ls -l blk:
run ls tmp:
run stat blk:hello.txt
run stat tmp:app
```

These are new Ring3 programs under `user/`, separate from shell
builtins, admitted through the ordinary workspace/manifest and
delegated pack. `ls` lists one flat root (default `blk:`), sorted by
name bytes. `-l` reports `file bytes=N exec=yes|no NAME`. `stat` reports
one named file, e.g. `file bytes=53 exec=yes name=tmp:app`. EXEC is the
project's actual RAM file grant, not invented Unix permissions, owners
or timestamps. Display escapes nonprintable bytes and backslash as
`\xHH`, so a stored name cannot become terminal control output.

Programs receive existing DDENV argv and return kernel-carried status:
0 for complete acknowledged work, 1 for service/protocol/output failure,
2 for invalid usage. Existing argument bounds remain. Console output
uses U45's output door and preserves the shell's input epoch. A UART
failure or lost reply can leave an output prefix; no append is retried.

## Filesystem discovery

`userland_rt::services::{list_files,stat_file}` provides typed metadata
without opening a file descriptor. Listings contain at most 16 unique
rows, validated and sorted before return. The current providers are
flat: eight tmpfs file slots in the shared 64KiB RAM arena, and at most
six RO VFS fixture entries. No recursive directory tree is introduced.
The existing DIR type is reserved; these providers emit FILE only.

ADR-0018 adds LS_TAGGED 0x52 and STAT_TAGGED 0x53. They require a bound
caller epoch. Each request stages a complete metadata snapshot using
the existing per-session byte stage and tagged cursor. Rows contain
32 name bytes, u64 size/type/attrs and use four-byte tagged pulls, so
53/55-byte lengths and sentinel-valued name words cannot end a row.
Count overflow refuses rather than silently truncating. The block
provider returns zero EXEC attrs; RAM attrs are the actual stored bits.

The new canonical-name validator retains the flat name grammar but
omits raw-word collision rules. Tagged metadata can describe VFS names
`5` and `7`; legacy OPEN/name resolution and raw metadata retain their
previous refusals. The new metadata API does not make those names
readable through the older access protocol.

Each provider captures all rows in one dispatcher request. Later
mutations in another session leave that staged snapshot intact. A
second request can see changed metadata; returned entries are not
descriptors, stable path bindings, content snapshots or execution
leases, and cannot grant permissions.

## Client bounds and cleanup

The SDK rejects a wrong count/class, malformed names, duplicate names,
unknown types/attrs, a mismatched named stat, bad CHUNKs or missing final
DONE. It never exposes partial metadata. The guard is shared with U45
file reads: nested/concurrent SDK work on the same provider refuses
Busy before lookup/HELLO. Legacy raw clients must not share that caller
epoch during SDK work.

Registry lookup is one bounded request with exact one-cap validation.
Each IPC is at most one scheduler second; the snapshot has a total
60-second scheduler deadline. Consuming pulls are never retried.
Epoch CLOSE and endpoint revoke are attempted even after that deadline;
success requires both. Explicit HELLO refusal does not close foreign
sessions. An earlier error remains primary if cleanup also fails;
cleanup is attempted, not rollback or a guarantee.

## Evidence

`tools/check-u46-host.py` executes both production provider dispatchers,
RAM storage, real BlockVfsTransport/VfsClient, metadata decoder,
native SDK adapter and both program command bodies. Registry delivery,
IPC, clock, UART ports and disk sectors are H hooks. The real block
fixture includes names `5`/`7` and lengths 53/55. Host tests cover
snapshots through mutation/recreate, independent callers, sorting,
full tables, tagged validation, deadline/cleanup errors, escaped output,
input ownership and exit codes. No capability-delivery or child-creation
proof is inferred from H.

The native image stages both new ELFs and remeasures all relevant
bands and the complete delegated pack without changing init limits.
Final gate counts and the observed TCG frontier are recorded in
`kernel/logs/u46/` and `kernel/logs/solo-integration/u46.cmd.txt`.
No kernel, device claim, persistent write or hardware scope is added.

Final gates: **120 production-body cases**, including 28 new U46 cases,
and **57 carried U43 cases** pass (35 shared; 142 distinct cases).
**283 selected regressions** include five U46 integration pins, and
eight observer tests pass. The initial selection was 278/34; five
obsolete source witnesses now cover the approved metadata band and
separate raw/tagged packing without dropping legacy guards. The
remaining 29 inherited failures reproduce using the SAME final compiled
pin binary against current and pre-U46 source. The full suite is not
claimed green. Native/default/featured checks, image build, source/image
receipts and formal ABI verification pass.

Measured staging including stack and DDENV: ls 10/29, stat 9/29;
the 15-program pack is 398336 tar bytes, 99/192 frames including its
header. Console 10/24, shell 99/100 (one spare), tmpfs 38/59, VFS 21/43,
pm 34/128. All init limits/bands remain unchanged.

**TCG verdict: BOUND.** QEMU 10.0.13, TCG/max/smp1, icount shift3.
Native prompt and help complete. `run ls -l blk:` is fully echoed and
parsed (`[SHELL] cmd=run`), but no following prompt appears within 120
seconds. Neither new program completes, no new metadata-op traffic is
established, and no kernel cause is assigned. Complete native execution
remains unconfirmed; full raw UART/QMP evidence is retained. No KVM or
hardware claim.
