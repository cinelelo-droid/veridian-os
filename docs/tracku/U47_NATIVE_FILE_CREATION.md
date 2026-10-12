# U47: Native file creation

U47 adds a reusable bounded RAM-file writer and the native genfile
program. It builds on the existing native service registry, sessions,
tmpfs storage, DDENV argv, delegated program pack, exit status and
console OUTPUT. Ring-0 mechanisms and staging bands are unchanged.

```
run genfile tmp:sample 53 abc
run stat tmp:sample
run cat tmp:sample
run cksum tmp:sample
run genfile tmp:7 55
run genfile tmp:empty 0
```

Names are exclusive: an existing destination returns exists and keeps
its bytes and EXEC attrs. Size is decimal 0..65536. With no pattern,
content repeats bytes 0..255; otherwise a nonempty argv pattern repeats
across frames. Generation does not grant EXEC. All persistent block
creation remains read-only; files in tmp: last only for this boot.

The public SDK exports services::create_file(path, bytes) and
services::create_file_with(path, len, producer). The producer fills an
exact slice of at most 40 bytes at its supplied absolute offset. The
writer checks every WRITE ACK, final descriptor size and cleanup;
it uses a 60-second scheduler budget and one-second IPC deadlines.
The shared process/provider guard refuses nested or concurrent SDK
filesystem work before HELLO. Console output can still occur separately.

Failure exposes the primary error, creation provenance, acknowledged
bytes and cleanup status. A lost creation reply can leave an empty
file; a lost WRITE reply can leave more stored bytes than acknowledged.
No automatic retry, DELETE or rollback is attempted. Readers and
foreign writers may observe partial content or change the same object
under existing provider rules. Exact final size does not prove a
content snapshot or prevent concurrent overwrites. An output failure
can follow successful creation and returns genfile status 1.

OPEN_NAMED 0x54 and CREATE_NEW_NAMED 0x55 use canonical tagged names
with an ACK-tagged descriptor. SDK reads now open through this door,
so native cat/cksum can consume metadata names 5/7 on both providers.
Legacy OPEN/CREATE/CREATE_NEW names and reply shapes stay unchanged;
legacy shell name clients do not gain these names automatically.
ADR-0019 and the section-13 gated manifest record the additive wire.

Validation and measured image limits are recorded in the
[sidecar](../../kernel/logs/solo-integration/u47.cmd.txt) and
[artifact receipts](../../kernel/logs/u47/validation.json).
The production-body host runner executes both actual providers,
writer, SDK adapter, genfile, cat and cksum command bodies; registry
delivery, IPC, clock, UART ports and disk sectors are explicit hooks.
The TCG runner starts with genfile and requires a native exit code.
Host success and native image compilation alone do not establish
native child creation, capability delivery or hardware operation.
