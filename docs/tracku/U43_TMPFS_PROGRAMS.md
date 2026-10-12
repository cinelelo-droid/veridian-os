# U43: Native programs installed in tmpfs

Branch: `feat/u43-tmpfs-programs`. Integration base:
`c1c46da607a1bdfb5a3d015860be15412c201089`, carrying the rebased
U41 process controller and U42 shared tmpfs arena. Native services
implement Wave B2 and the explicit permission in ruling 5 of
`docs/plans/PLAN-TRACKU-NEXT.md`.

## Use

```
cp blk:runtime.elf tmp:app
run tmp:app
# not-executable
chmod +x tmp:app
export EXAMPLE=value
run tmp:app 7
run --bare tmp:app
chmod -x tmp:app
```

The example disk file is staged by `tools/run-u43-tcg.py` from the
actual in-repo `user-bye.elf`. That program validates DDENV and
reports its argv-controlled exit code and exported environment.
The normal image need not contain `runtime.elf`. `app` is absent
from the pm pack: it can execute only through the tmpfs path.
Existing `run <name>` still resolves only `user-<name>.elf` in the
delegated pack. Background jobs and timeout use the same run path.

## Native path and authority

Shell sends the v4 RUN_TMP/RUN_TMPV header with the flat file name.
RUN_TMPV uses the existing ARG sequence. The final ARG resolves
the current file; header acceptance does not promise file existence,
permission or a valid image. Caller admission uses pm's existing
kernel-delivered sender tid, spawned-tid table and designated boot
service name. A normal spawned program cannot request either op.

pm obtains its own tmpfs door through the delegated registry cap.
The received cap moves into pm-root slot 945, a reserved gap above
the retired probe and below the door. It is revoked when the reader
ends. No tmpfs door or spawn authority is passed to the child.

The provider's EXEC_OPEN atomically verifies ATTR_EXEC and allocates
a generation-bound read lease. While a lease exists, WRITE, truncate,
DELETE and mutating ATTR return typed BUSY, including mutations from
previously-open normal handles and other sessions. Read-only queries
remain available. Last handle CLOSE, epoch CLOSE or the existing
confirmed-dead session sweep releases all affected leases. Locks
derive from live-generation handles rather than a separate counter.

EXEC_READ returns four data bytes inside a CHUNK-tagged reply, with
zero padding only at the final tail and exact DONE at EOF. Arbitrary
ELF bytes cannot alias raw-pull terminators or deadline errors.
pm copies into a private aligned 64KiB buffer, closes the fd and
epoch, then validates before calling the existing loader/pool leg.
The buffer is scrubbed after both staging and every refusal.

Writing does not grant execution. ATTR grants remain boot-class;
CREATE/truncate resets them as before. The existing grant authorizes
a file, not a signature or immutable content digest. Writes outside
an exec lease retain the earlier permission semantics. Authorization
is checked for the snapshot read, not continuously after staging.

## Bounds and typed refusals

- 64KiB ELF file, 16 program headers, existing 24 PT_LOAD pages plus
  four stack pages and one DDENV page within a 29-slot program band.
- Static ELF64 x86_64 little-endian ET_EXEC; valid table/file extents,
  disjoint user-space page ranges, executable file-backed entry,
  no dynamic linker, writable executable mappings, or collisions with
  child stack, telemetry or DDENV. No child objects before preflight.
- Snapshot read: 30 scheduler-clock seconds, one second per IPC,
  at most 16,385 EXEC_READ requests, plus two bounded cleanup calls.
  A lost read ACK never retries an uncertain cursor; it refuses.
- New pm errors: `not-executable`, `filesystem-unavailable`,
  `filesystem-busy`, `filesystem-io`; existing malformed, missing,
  too-large, pool/table-full and loader-failure classes remain.
- The file name is at most 28 bytes. With argv, `tmp:` plus the
  file name must fit the existing 31-byte string-entry bound.

The new ops and version are a formal additive contract amendment:
`docs/ring0/decisions/ADR-0015-TMPFS-NATIVE-EXEC.md` and the section
13 row. No syscall, shared struct or kernel implementation changed.
Existing version windows 1, 2 and 3 still negotiate exactly those
versions; the new runtime ops require version 4.

## Verification and limits

`tools/check-u43-host.py` executes the actual tmpfs dispatcher,
storage/session tables, binary reader, strict preflight, caller-class
admission, ARG staging and shell client. Its registry, clock, reaper
and final object-allocation/loader boundary are host hooks. These
tests do not create real threads. **57 behavioral tests and 201
selected regression pins pass**, with five own pins included in
the latter count. Eight observer tests pass. Sixteen inherited
source-pin failures reproduce against the pre-U43 source snapshot;
the same current pin binary is re-rooted, not separately recompiled.
The full host suite is not claimed green.

**TCG verdict: BOUND.** The corrected observer confirms `help`;
the following packaged `run app` reaches the shell dispatcher but
no next prompt appears within 120 seconds. No copy or tmpfs ELF
execution command completes. The default-clock leg stops before
U3WIRE within its 120-second boot bound. The prepared script would
install the actual ELF through VFS/tmpfs, observe its own output and
kernel-carried status, then exercise revoke/truncate/malformed cases.
Those runtime execution assertions remain unverified. Complete raw
response bytes are retained; diagnostic filtering applies only to
the echo pacing/boundary view. Logs are in `kernel/logs/u43/`.

Existing generic `cp` and raw NEXT keep their documented sentinel
ambiguity. The runner checks the unchanged compiled ELF is suitable
for that copy wire; it never edits ELF bytes to obtain a pass.
The new exec reader itself is binary safe, including all old sentinel
words. RAM files remain volatile and flat; VRD1FS is read-only.
No Linux guest, disk writes, device claim, KVM or hardware evidence.
