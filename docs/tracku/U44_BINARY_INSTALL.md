# U44: Native binary transfer and installation

Branch `feat/u44-binary-install`, stacked on published U43 at
`0e3c1832c28f527dcad4f2b554b1f8f324ee96f5`, carrying U41/U42 from
the latest valid integration `c1c46da607a1bdfb5a3d015860be15412c201089`.

## Commands and behavior

```
cp blk:runtime.elf tmp:copy
install blk:runtime.elf tmp:app
run tmp:app 7
```

`cp` and `mv` now transfer arbitrary binary payloads through tagged
native reads on both tmpfs and the block-backed VFS. Values equal to
DONE, ERR or a kernel lapse are data. Four-byte tagged words preserve
all payload bits, pad only a final partial word, and carry an exact
staged-byte count. The existing raw wire remains available to prior
clients; other shell read utilities still use it.

The new FSTAT queries the open descriptor, not a second lookup by
name. Its tagged size reply also permits 53- and 55-byte files which
the legacy metadata pull refuses. CREATE_NEW checks absence and fd
capacity before creating a zero-attribute empty file. Existing names
refuse EXISTS without the old STAT-then-truncate race. Same-provider
copies use one epoch with two descriptors.

`install <src> <tmp:dst>` uses the same transfer and explicitly grants
EXEC only after exact reads/writes, final EOF and both descriptor CLOSE
acknowledgments. Ordinary copying does not preserve or grant EXEC.
The existing boot-class ATTR authority still decides permission;
installation does not bypass pm's grant check or strict ELF preflight.
An existing destination is never replaced. RAM files are volatile and
flat, with eight file slots and a shared 64KiB arena; VRD1FS stays RO.

## Bounds and failed operations

Transfers are limited to 64KiB, 512-byte client windows, 60 scheduler
seconds total and one second per IPC. No READ, NEXT, WRITE, CREATE or
ATTR is retried after an ambiguous reply. Failure after acknowledged
creation attempts at most two fd CLOSEs and one destination DELETE,
each with its own one-second deadline even if the transfer expired.

A refused cleanup reports `partial-destination may remain`. An
unacknowledged CREATE is also reported this way and is not deleted by
name, since ownership was not acknowledged. An ambiguous ATTR followed
by failed DELETE can leave an executable destination. The error is
reported and never described as rollback. `mv` deletes its source only
after a successful copy; deletion refusal retains its existing
`copied-but-not-moved` result.

This is not an atomic multi-operation transaction, source snapshot,
signature, or replacement install. Concurrent file mutations can
affect copied content or cause refusal. Length shrink/growth is
checked against FSTAT and final EOF; equal-length rewrites are not
excluded. ATTR authorizes the current named file under the project's
existing file-grant posture.

## Contract and verification

ADR-0016 and the ABI-FREEZE-1.0 section-13 row append READ_TAGGED 0x4E,
NEXT_TAGGED 0x4F, CREATE_NEW 0x50, FSTAT 0x51 and EXISTS 15. Legacy
opcodes, shapes, structs, functions and syscall ABI stay intact.
Providers use private tagged cursors over their existing per-session
stage. Mixed raw/tagged pulls refuse MALFORMED and lapse both cursors;
non-pull requests, explicit epoch CLOSE and confirmed-dead reclamation
clear tagged state.

`tools/check-u44-host.py` executes production tmpfs dispatch/storage,
the actual block-provider dispatch, VfsClient and BlockVfsTransport,
native transfer and adapter bodies, and the existing ELF validator.
IPC, scheduler time and disk sectors are host hooks. Its native ELF
fixture is the unchanged built in-repo `user-bye` program. Host tests
do not prove capability delivery, child creation or a TCG execution.

Gate counts, staging measurements and the observed TCG frontier are
recorded in `kernel/logs/u44/` and the U44 sidecar after validation.
No kernel implementation, Linux guest, device claim or hardware scope
is introduced by this lane.

Final gates: **54 U44 behavioral tests**, **57 carried U43 tests**
(they share 31 cases; 80 distinct cases), **206 selected regressions**
and eight observer tests pass. Five U44 integration pins are included.
Sixteen inherited source-pin failures reproduce with the same final
compiled pin binary against both current and pre-U44 source. The full
suite is not claimed green. Both required Cargo checks and the full
native image build pass; the formal freeze guard passes.

Measured staging demand including four stack pages and DDENV: shell
99/100 slots (one spare), tmpfs 37/59, VFS 21/43, delegated pm 34/128.
No init band changes. Source and built-image receipts still match the
TCG-tested bytes.

**TCG verdict: BOUND**, QEMU 10.0.13, TCG/max/smp1 with fixed instruction
clock shift3. Native UART prompt and help complete; `cp blk:binary.bin
tmp:bits` is fully echoed and parsed (`[SHELL] cmd=cp`), but there is
no next prompt within 120 seconds. No copy, install or runtime ELF
execution completes. No new transfer-op traffic is established by
this trace and no kernel cause is assigned. Responses remain raw;
echo pacing alone uses U43's tested diagnostic filter. The prepared
binary disk fixture intentionally includes old sentinels; binary fidelity is verified with host control-valued fixtures, not
this partial TCG run.
