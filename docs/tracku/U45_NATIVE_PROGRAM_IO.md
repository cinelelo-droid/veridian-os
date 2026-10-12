# U45: Native program output and file utilities

Branch `feat/u45-native-program-io`, stacked on published U44 at
`36a5201e42da50f1a725f315fbdcf423eca2f62b`, carrying U41-U44 from
integration `c1c46da607a1bdfb5a3d015860be15412c201089`.

## Native commands

```
run cat blk:hello.txt
run cksum blk:binary.bin
echo abc >tmp:sample
run cat tmp:sample
run cksum tmp:sample
```

These are new in-repo Ring3 programs, admitted through the ordinary
manifest and delegated program pack. They receive DDENV argv and exit
through the existing kernel-carried status. They are separate from
shell builtins; each takes exactly one file. Invalid usage returns 2,
a read/output failure returns 1, and complete acknowledged work returns
0. Paths are `tmp:`, `blk:` or bare (block-backed VFS), with the existing
flat wire-name grammar. No Linux executable or guest is involved.

`cat` forwards binary bytes unchanged to the console. `cksum` computes
the POSIX CRC/length form, including the little-endian length suffix
and final complement, and prints `CRC LENGTH NAME`. It emits its result
only after the reader has finished and acknowledged cleanup. A partial
`cat` or failed terminal write can leave visible bytes; neither program
retries an ambiguous output append.

## Console authority

ADR-0017 adds endpoint-scoped OUTPUT 0x69 alongside the original
console wire. A holder of send authority may emit 1..48 bytes without
HELLO or acquiring the input epoch. The console validates both length
and the declared message extent before its existing bounded UART TX
loop. It revokes all deposited caps before dispatch. Success is the
exact byte-count ACK; TX failure is the existing FAULT reply.

OUTPUT never changes the shell's input owner, reads or drains RX,
closes an epoch, or grants a device claim. Prior READ, WRITE, FLUSH,
CLOSE and HELLO ownership rules remain. Dispatcher calls serialize,
but terminal echo and independent writes can interleave. No whole-line
atomicity, inherited stdin, process pipes, or capture of child output
by shell redirection is introduced.

## Reusable native library

`userland_rt::services::{read_file,write_stdout}` connects production
codecs to real registry lookup, deadline IPC, scheduler time and CNode
cleanup. Registry resolution is one bounded request and accepts exactly
one nonzero endpoint slot; refused deposits are revoked. SDK reads
have a process-local atomic guard per provider: nested/concurrent SDK
reads of the same provider refuse Busy before lookup/HELLO. Legacy raw
clients must not use the same caller epoch during an SDK read.

The reader uses descriptor FSTAT, exact tagged READ/NEXT windows and
final EOF. Files are limited to 64KiB, windows to 512 bytes, calls to one
scheduler second and each read/output operation to 60 scheduler seconds.
Cursor-consuming operations are never retried after a lapse. FD CLOSE,
epoch CLOSE and endpoint revoke are attempted on ordinary error paths,
even after the total read deadline. A successful read requires all
cleanup results. Cleanup failure following an earlier error retains
that primary error; cleanup is attempted, not guaranteed. An explicitly
refused HELLO does not close another caller's session.

This is a bounded stream, not a source snapshot. Length changes are
checked against FSTAT and final EOF; equal-length rewrites may affect
the content read. The reusable `file_apps` cores supply streaming cat
and the single-file checksum without allocation or formatting crates.

## Verification boundary

`tools/check-u45-host.py` executes the actual console dispatch and UART
polling function, native registry/IPC adapter, file-stream codecs,
both program command bodies, production tmpfs storage/dispatch, and
the actual block dispatch/VfsClient/BlockVfsTransport. IPC, time,
port I/O and disk sectors are host hooks. Independent host `cksum`
fixtures verify CRCs, including binary sentinels and a whole 64KiB file.
Host checks do not prove real capability delivery, child creation or
device execution.

The native image build includes both programs and checks their ELF
staging and the whole delegated pack against the unchanged limits.
Gate counts and reproducible receipts live in `kernel/logs/u45/` and
`kernel/logs/solo-integration/u45.cmd.txt`.

Final gates: **92 production-body behavioral cases**, **57 carried U43
cases** (35 overlap; 114 distinct cases), **278 selected regressions**
including five U45 integration pins, and eight observer tests pass.
The initial unfiltered selection was 277/30. The one newly failing
runtime census was retargeted for the three module exports. The other
29 inherited source-pin failures reproduce with the SAME final compiled
binary against current and pre-U45 source roots. The full suite is not
claimed green. Required default/featured Cargo checks, native image,
source/image hash verification and the formal ABI guard pass.

Both programs use six LOAD pages plus four stack pages and DDENV:
11/29 slots each. The 13-program delegated pack is 352768 tar bytes,
88/192 frames including its header. Console demand is 10/24; shell
99/100 (one spare), tmpfs 37/59, VFS 21/43 and pm 34/128. All limits
and init bands are unchanged. Source/image receipts bind the validated
bytes to the final implementation.

**TCG verdict: BOUND.** QEMU 10.0.13, TCG/max/smp1, fixed instruction
clock shift3. The native prompt and `help` complete. The new command
`run cat blk:hello.txt` is fully echoed and parsed (`[SHELL] cmd=run`),
but no subsequent prompt appears within 120 seconds. Neither new
program completes in this trace; no new OUTPUT/file-stream traffic
is established, and no kernel cause is assigned. Complete native
program execution remains unconfirmed. Raw UART/QMP evidence is kept;
no KVM or hardware claim is made.
