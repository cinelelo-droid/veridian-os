# U54: A lighter native desktop

The VeridianOS desktop now has a pastel wallpaper, a light rounded
terminal window, soft shadows, a compact menu bar and an icon dock.
Proportional interface text and monospace terminal text use grayscale
coverage for smoother edges. The design takes cues from macOS while
keeping VeridianOS branding and the actual native console/services.

## Use it

The local graphical launch command is unchanged:

```sh
tools/run-userland-tcg.sh --run-root /tmp/veridian-graphical \
    --no-assistant --interactive --show-display
```

The dock shows its keyboard controls: F1 help, F2 files, F3 processes,
and F4 terminal. F4 cancels the partial line and clears/redraws the
terminal through the existing Ctrl-U/Ctrl-L discipline; it does not
launch a child or close the console epoch. Menu/window titles and the
dock indicator follow the selected action. Typing resumes terminal mode.
The window is fixed; its three coloured frame markers are decorative.
Mouse interaction and a movable multi-window desktop are outside this
phase. Keyboard input remains US/ASCII and serial stays available.

## Native implementation

All rendering and input remain in the console's ring3 provider. The
framebuffer, capability grants,800x600 mode,92x25 terminal and frozen
wires retain their U53 definitions. No new Ring0, init, PM, syscall,
global slot layout, framebuffer aperture or resource limit is introduced.
The final console fits20 of the existing24 staging slots.

The integer canvas clips rectangles, antialiased rounded corners,
strokes and glyph masks to the viewport. Shadows skip covered interiors,
and opaque surfaces skip unnecessary backdrop composition. The two
immutable font atlases total11906 bytes; their original font hashes,
license and reproducible generation are in [console/assets](../../console/assets/README.md).
Normal builds consume the committed masks without Pillow, font loading,
a TrueType interpreter or heap allocation in the guest.

Device initialization/keyboard/service publication precede the initial
full composition. The provider paints at most24 scanlines before each
door request, completing600 scanlines in25 strips. Each primitive
respects the strip; live terminal cells, selected action and readiness
are restored from the provider's current model. No reference survives
the following IPC operation. This avoids putting the entire initial
desktop inside the first client's400ms reply deadline. The native
observer waits for actual full composition before reading screenshots.

## Validation

```sh
python3 tools/check-u54-host.py --output-dir /tmp/veridian-u54-host
python3 tools/run-u54-tcg.py --run-root /tmp/veridian-u54 --icount 3
python3 tools/build-u54-fonts.py --check
```

The first two use the pinned Rust tools; the native observer needs
QEMU/OVMF and Pillow as described by [U53](U53_GRAPHICAL_CONSOLE.md).
The optional font regeneration check also needs the recorded DejaVu
font inputs and Pillow/FreeType versions. Its outputs are already committed.

The graphics host gate runs33 carried production-body cases plus six
font/alpha/clipping/F4/strip checks. The strip check compares the actual
complete painting with25 separately clipped calls and rejects writes
outside each strip. Native evidence exercises real PS/2 keys, editing,
help, files, processes, program exit codes, F4 and continued serial
input. Six unmodified VGA captures are read back against the actual
coverage masks, including the proportional menu typeface.

Gates, commands, source/image hashes and unsuccessful initial startup
trials are retained in [the sidecar](../../kernel/logs/solo-integration/u54.cmd.txt)
and [kernel/logs/u54](../../kernel/logs/u54/). The initial design delayed
console publication; deferring the whole paint to the first WRITE then
exceeded its existing deadline. Final composition uses bounded strips;
those earlier failures are not relabelled as successful boots.

Evidence remains QEMU TCG/max/smp1 with the Bochs backend. This is a
visual and startup refinement of the native terminal. It does not
claim mouse/window management, Unicode, hardware/KVM, persistence,
inference or unlimited process launches; the U52 allocation frontier
and other existing service bounds remain.
