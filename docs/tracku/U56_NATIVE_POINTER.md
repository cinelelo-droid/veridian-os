# U56: Native pointer and desktop clicks

The graphical desktop now has a PS/2 mouse pointer. Left-click a dock item
to run the same real action as its function key: Terminal, Files, Processes
or Help. Clicking the F5/theme label switches light/dark without submitting
the partial input line. Keyboard and serial input remain available.

The window stays fixed and its coloured frame markers remain decorative.
This phase adds pointer movement and left-click controls, without a window
manager, file-browser application, dragging, wheel scrolling or persistent
settings. Files still invokes the actual native `ls`; Processes invokes the
actual PM listing, shown in the terminal.

## Use it

```sh
tools/run-userland-tcg.sh --run-root /tmp/veridian-graphical \
    --no-assistant --interactive --show-display
```

Move the mouse over an icon and left-click. A held button does not repeat
the action when moved. F1–F4 and F5 work as before. Mouse initialization
failure reports its reason and retains keyboard/serial service.

## Input and ownership

`console/src/mouse.rs` owns bounded auxiliary setup and standard three-byte
decoding. The existing per-TCB controller data/control port grants are
used. Initialization preserves keyboard/translation bits, disables IRQ12,
resets the auxiliary device, checks its self-test/ID0 and enables reporting.
Failure attempts bounded auxiliary disable while preserving keyboard bits.
There is no new interrupt binding, capability grant, kernel loop or ABI row.

Console READ polls auxiliary input using the existing controller drain.
The INPUT_DRAIN guard serializes both decoders. Source/parity/timeout flags
separate mouse and keyboard bytes; malformed partial mouse packets are reset.
Motion uses the nine-bit signs, inverts device Y and clips to800x600.
Overflow packets cannot move or activate a control. Button hold state
advances even on overflow, preventing a later held packet from inventing
a fresh click. Only a left-button press edge activates a hit region.

`actions.rs` derives hit regions from the same catalog and dock geometry
used for painting. Keyboard and clicks share one delivery function: input
packets reserve the entire existing256-byte ring or refuse, while theme
intent publishes no shell input. Motion itself only publishes an atomic
position. There is no renderer access from the input worker.

The mouse is polled during console READ. Motion while a command is waiting
without reading input is observed when READ resumes; no independent desktop
event thread or continuous frame-rate guarantee is introduced.

## Pointer composition

`pointer.rs` owns an original14x20 arrow mask and a1120-byte background
patch, without a full-screen backbuffer or heap allocation. Only opaque
pointer pixels are saved/restored. Raster edges clip both reads and stores.
Its colours follow the selected semantic palette.

The sole graphics provider removes the old overlay before scene/text
mutation, performs the existing at-most24-row composition and dispatch,
then samples/draws the pointer before reply/receive IPC. Consequently,
text written beneath the pointer and later exposed retains its newest
pixels. Theme changes also preserve the terminal model. Reads use the same
already mapped RW cap-backed framebuffer as stores; no raw physical mapping
or additional aperture is introduced. The console fits the existing24-slot
staging band; exact demand is retained with the native image receipt.

## Verification

```sh
python3 tools/check-u56-host.py --output-dir /tmp/veridian-u56-host
python3 tools/run-u56-tcg.py --run-root /tmp/veridian-u56 --icount 3
```

The host gate executes51 production-body cases:44 carried checks plus
auxiliary setup/refusals, signed motion, corrupt/overflow/hold handling,
catalog hit regions, overlay edge clipping and live-write/theme restoration.
Controller registers, capability syscalls and mapped handoff inputs remain
host hooks, with no native I/O credit from those tests.

The native observer carries the keyboard/theme scenario, then sends actual
QMP relative/button events to the emulated PS/2 device. It exercises every
dock action, hold-plus-motion, real `ls` exit, pointer movement over live
output and theme clicks halfway through a typed command. Actual VGA PNGs
verify both pointer masks and font coverage. Snapshots pause the guest;
bounded retries retain mid-frame erase/redraw samples instead of treating
them as successful overlay evidence. Captures are unmodified.

Source/image hashes, raw UART, unsuccessful trials and final gates are
retained in [the sidecar](../../kernel/logs/solo-integration/u56.cmd.txt)
and [kernel/logs/u56](../../kernel/logs/u56/). The documented
`tools/run-u53-tcg.py` command selects the current U56 observer as well.
Evidence remains QEMU TCG/max/smp1 with the Bochs backend. Other mouse
protocols, alternate GPUs and hardware/KVM are outside this evidence.
