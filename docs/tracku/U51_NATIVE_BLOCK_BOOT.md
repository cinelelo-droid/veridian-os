# U51: Native block boot and binary-safe disk reads

The native block driver now obtains its declared device, mounts VRD1FS
and supplies complete binary files to the VFS. The shell can copy an
executable from disk to RAM, explicitly grant EXEC, and run that native
program with arguments and environment.

## Implementation

The no-network QEMU runner previously auto-placed the block device at
00:02.0, while the driver spec required 00:03.0. Both native runners now
attach it explicitly to pcie.0/0x3. The optional INTx capability makes
this inventory shape eight slots wide. Rebasing this one child claim
from 64 to 63 keeps it below sync 71/72 and evidence 73; inventory and
reserved-span checks still refuse mismatches. No extra authority or
frozen slot-layout change was needed.

After mounting, native binary checksums exposed the older block-door
raw NEXT restriction: payload words equal to DONE/ERR or a kernel
error pattern could not cross it. The additive
[ADR-0021](../ring0/decisions/ADR-0021-TAGGED-BLOCK-READS.md) supplies
LOAD_RANGE_TAGGED 0x57 and NEXT_RANGE_TAGGED 0x58. Each four-byte payload
has a separate status class. The VFS checks the exact range length and
EOF, drains even a short caller buffer, and restarts a whole immutable
range after a lost advancing pull. Legacy raw operations remain served.
The actual registered-door dispatcher applies its original HELLO,
opener and recorded-probe-tid gates before both new operations.

The final tmpfs launch call includes PM's bounded private ELF read.
It now receives 35 seconds of confirmation budget after successful
staging. Staging remains bounded to 5 seconds with 400 ms calls;
packaged commits retain 400 ms. A timed command's original deadline
clips the longer commit. Lost replies still mean possible child,
without automatic retry or an invented PID.

## Evidence

Two QEMU TCG/max/smp1 boots completed 33 commands (16 disk, 17 install).
They verify PCI/claim/IRQ-read/publication/mount and use real native
programs and exit statuses. The binary fixture includes all byte values
and older control/error words.

| Native outcome | Evidence |
|---|---|
| Directory, size and text read through the block VFS | disk session |
| 2051-byte binary CRC 3453661188, 18736-byte ELF CRC 2484396160 | native cksum versus GNU cksum references |
| Block-to-RAM and RAM-to-RAM copies preserve bytes | both RAM checksums match binary reference |
| Explicit EXEC install and real exit7 with U51=installed | install session, PID9 |
| Plain copy cannot execute; disk mutation refuses | exec=no, not-executable, read-only diagnostics and exit1 |
| RAM cleanup and prompt recovery | rm followed by stat:not-found in both sessions |

The actual production-body host gate passed 34 tests, including sender
scope, cursor lifetime, lost replies, malformed EOF/extent, IRQ-present
and absent geometry, and commit budgets. The carried launch gate passed
113. Selected integration regressions passed 550 with 38 individually
reproduced inherited exclusions. Three current read/classifier witnesses
were updated to the new controller and unchanged raw SDK alphabet;
no newly failing production case was excluded. Both mandatory Cargo
checks and the amendment-backed ABI guard passed.

Exact commands, raw UART, source/image hashes, earlier unsuccessful
trials and verification limits are in
[the sidecar](../../kernel/logs/solo-integration/u51.cmd.txt) and
[kernel/logs/u51/](../../kernel/logs/u51/).

## Remaining limits

The PM table retains terminal records within PROC_TABLE_MAX=20. A longer
combined trial exhausted it after thirteen program entries in this
boot composition. These are two independent boot proofs; sustained
process-table reuse remains unresolved.

NEXT retains the named unarmed wait PULL_TIMEOUT_US=0: sixteen attempts
and at most 514 IPC calls per maximum range bound request count, not
aggregate time. The native runner supplies observation timeouts.
No maximum-size ELF speed, hardware, KVM, SMP or inference claim is made.

Filesystem writes stay read-only. The pre-existing driver startup D2
proof still writes its one scratch sector; before/after comparison
confines all 501 changed bytes to that sector. Both boot images match.
Optional assistant is absent. Ring0 and the parked retention task remain
unchanged; the sole normative addition is ADR-0021 and its section13 row.
