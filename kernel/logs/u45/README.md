# U45 evidence

The sidecar is `../solo-integration/u45.cmd.txt`; `validation.json`
records the final content commit, gate results and every retained
artifact's raw/saved hash, byte count and LF count. Logs are normalized
for repository hygiene. `tcg/serial.b64` recovers the complete original
UART bytes, independently of the readable normalized `serial.log`.

Host behavior runs actual console dispatch/UART polling, stream codecs,
native SDK adapter, cat/cksum command bodies, tmpfs storage/dispatch,
and block dispatch/VfsClient/BlockVfsTransport. IPC, port I/O, scheduler
time and disk sectors are hooks; capability delivery, program creation
and hardware execution are not inferred from these tests. `cksum`
reference values come from an independent host POSIX implementation.
The case-set receipt records overlap with carried U43 tests.

Regression receipts retain the initial unfiltered selection, final
selection, exact argv/environment and comparison to pre-U45 source.
The comparison uses the same preserved compiled test binary re-rooted
to both source trees, not a separately compiled baseline crate. A lean
git archive includes all consulted source/sidecar anchors; no missing
anchor is treated as evidence of an inherited failure. The complete
repository suite is not claimed green.

The native image receipt includes all manifest members, both new
programs, staging demand and delegated pack demand within unchanged
limits. The final source/image receipt checks the tested bytes against
the published implementation; the TCG report's parent HEAD alone is
not a content attestation.

TCG is **BOUND**, QEMU 10.0.13, max/smp1/q35, fixed icount shift3.
The UART prompt and help complete. `run cat blk:hello.txt` is echoed
and parsed, with no following prompt within 120 seconds. Neither new
utility completes, no new OUTPUT/file-stream traffic is established,
and no kernel cause is assigned. QMP state and the complete UART trace
are retained. No firmware, disk, ELF or compiled host binary is committed.
