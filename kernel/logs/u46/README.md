# U46 evidence

The sidecar is `../solo-integration/u46.cmd.txt`. `validation.json`
records gate results, final content commit and raw/saved artifact hashes,
byte counts and LF counts. Readable logs are normalized; `tcg/serial.b64`
recovers the complete original UART bytes.

Host behavior executes actual provider dispatch/storage, metadata
decoder, native SDK adapter and ls/stat command bodies, along with
carried binary/read/output/exec tests. IPC, registry delivery, clock,
UART port I/O and disk sectors are hooks. Native capability delivery,
program creation and hardware execution are not inferred from H.
The real block-transport fixture exercises names 5/7 and sizes 53/55;
those cases are not represented as completed TCG evidence.

Regression records retain the initial unfiltered selection, exact
commands, final selection and comparison against pre-U46 source.
The same preserved compiled pin binary is re-rooted to both sources,
not a separately compiled baseline crate. A lean git archive includes
all consulted source and sidecar anchors. Missing anchors are not
accepted as evidence of inherited failures. Full-suite green is not
claimed. Prior audit reports and log receipts remain unchanged.

Native image receipts include both new ELFs, all roster members,
staging measurements and the complete delegated pack. Final hashes
bind the tested image/behavioral sources to the content commit; the
TCG session's dirty parent HEAD alone is not an attestation.

TCG is **BOUND**, QEMU 10.0.13, max/smp1/q35, fixed icount shift3.
The native prompt and help complete. `run ls -l blk:` is fully echoed
and parsed, but no next prompt appears within 120 seconds. Neither
new program completes; no new metadata-op traffic is established
and no kernel cause is assigned. Complete UART/QMP receipts are kept.
No firmware, disk, ELF or compiled host binary is committed.
