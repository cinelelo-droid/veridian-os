# U53: A usable native graphical console

VeridianOS now boots into an800x600 graphical terminal. It accepts the
emulated machine's keyboard, shows command/program output, scrolls and
supports the shell's text editing. F1 opens help, F2 lists block files
through the native ls program, and F3 shows the real process list.
The screen names the US keyboard layout and shows its shortcuts.

## Try it

With the prerequisites in [QUICKSTART](../QUICKSTART.md), a local machine
with a graphical display can use the existing interactive runner:

```sh
tools/run-userland-tcg.sh --run-root /tmp/veridian-graphical \
    --no-assistant --interactive --show-display
```

Wait for the terminal prompt in the QEMU window, then type commands there.
Try F1, F2, F3, `echo Hello`, `run cat blk:hello.txt` and `run bye 7`.
Backspace edits text, Ctrl-U clears the line and Ctrl-L clears the terminal.
The host terminal still receives serial diagnostics and can also submit
commands. Ctrl-] in that host terminal detaches and ends the runner.
The runner's timeout also bounds the interactive session.

The automated native path works without a host display:

```sh
python3 tools/run-u53-tcg.py --run-root /tmp/veridian-u53 --icount 3
```

It needs Python Pillow in addition to QEMU/OVMF and the pinned Rust tools;
QEMU, firmware and target paths are configurable through --help. It builds
the real image, types through native PS/2 key events, checks actual service
output/exit codes, and saves unmodified800x600 VGA PNGs. It also reads glyph
pixels from the captures to require visible terminal output. The local
window launch is provided by the existing interactive runner; automated
evidence is the headless native path, not a host GUI toolkit session.

## Implementation

[ADR-0023](../ring0/decisions/ADR-0023-GRAPHICAL-CONSOLE-HANDOFF.md)
adds a56-byte readonly display handoff. The kernel publishes firmware
metadata; init corroborates the exclusive Display claim and grants exact
video/keyboard rights to the existing console service. Rendering, mode
selection, keyboard decoding and input handling stay in ring3. Existing
syscalls, framebuffer/boot structures, inventory shapes and global
resource limits retain their definitions.

The console verifies the Bochs DISPI backend and selects800x600x32 inside
the existing2MiB framebuffer grant. It checks mode readback and restores
the prior mode on failure. Unsupported or unavailable graphics reports
the reason and preserves serial service. The fixed92x25 terminal uses
the repository's existing font and its [provenance](../../kernel/src/font8x16.PROVENANCE.md).
Boot wire-test text stays on serial; the visual terminal receives the
existing shell/provider traffic once the startup client releases input.

The actual PS/2 controller is initialized under bounded waits, IRQ1 is
bound to the existing console notification, and a stateful Set1 decoder
handles US ASCII/modifiers/control keys. Its input ring reserves complete
shortcut commands atomically. F1/F2/F3 first clear a partly typed line via
the existing shell's Ctrl-U. Files, processes and program output come
from the same native PM/VFS/console services used by serial users.

## Validation and limits

The production-body host gate, carried process/launch gates, mandatory
Cargo checks, selected regression pins and ABI amendment guard are
recorded in [the sidecar](../../kernel/logs/solo-integration/u53.cmd.txt).
Native input, raw serial, image/source hashes and actual screenshots are
retained in [kernel/logs/u53](../../kernel/logs/u53/).

The final native boot passed nine commands, including native function keys,
backspace correction, partial-line cancellation and Ctrl-L, with five
actual VGA captures. Production-body graphics tests passed33/0, carried
process/launch tests71/0 and113/0, and selected integration regressions
631/0. Both required Cargo checks passed. The43 inherited regression
exclusions are individually compared at current and pre-U53 source roots
using the same compiled binary; this is not a full-suite claim.

This phase provides a keyboard-driven graphical terminal. Mouse control,
multiple windows, Unicode text, other video backends, hardware and KVM
are future work. PS/2 input uses US/ASCII. Unsupported layouts should
use that mapping or serial. The assistant is absent from the evidence
profile, block storage remains read-only, and bootstrap allocation is
finite as described by U52. No unlimited-launch or persistence claim.
