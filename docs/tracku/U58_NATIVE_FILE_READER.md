# U58: Native graphical file reader

F2 opens Files. Select a file and press Enter or click Ler. The desktop now
reads its real contents through the native VFS/tmpfs SDK. Printable ASCII text
uses wrapped monospaced lines, CRLF normalization and four-column tabs. Binary,
non-ASCII and terminal-control bytes use a literal hexadecimal/ASCII view.
File contents never become console input or terminal escape commands.

Up/Down select files; PageUp/PageDown move by eight entries in the list.
Inside a content view, arrows/Page keys or the footer buttons change pages.
Esc/Voltar returns to the same list selection/page. R rereads the selected file.
Disk/RAM switches roots. F4 returns directly to the terminal with its draft;
Esc from the list also returns to the terminal. F5 themes work in both views.
Empty files and typed read failures have explicit states. Directory rows do not
have a read control; the native providers still expose flat roots.

```sh
tools/run-userland-tcg.sh --run-root /tmp/veridian-reader \
    --no-assistant --interactive --show-display
```

## Bounds and ownership

The displayed sample is the first1024 bytes, in15 lines per page and68 text
columns or12 hexadecimal bytes per line. The footer identifies a truncated
sample and the actual full read length. The existing SDK admits at most64KiB;
it reads the complete admitted file, verifies tagged lengths, exact EOF and
fd/session/capability cleanup before any content is published. Errors discard
all partial captured bytes. This does not assert an atomic content snapshot
against concurrent file mutation, nor UTF-8 font coverage beyond ASCII.

The existing main-TCB file worker performs all reads. Copy-only mailbox leases
transfer typed List/Read jobs, full names, root and generation stamps. Busy
requests fail explicitly; the worker yields/rechecks mailbox contention instead
of waiting on a lost wakeup. Completion tags distinguish metadata from contents.
Back/root/refresh changes reject stale reads. No renderer reference or lease
survives service IPC. Hidden terminal echo/output still updates its own model.

The console alone paints the content component and pointer, at most24 scanlines
per request. Size optimization keeps it in the existing24-slot staging band.
The aperture remains2MiB and no new TCB, service wire, claim, filesystem operation
or resource ceiling is introduced. Reading is limited to the native read-only
view; there is no editor, arbitrary file execution or graphical mutation control.
Mouse remains READ-polled; independent refresh rate, hardware and KVM are outside
this evidence.

## Verification

```sh
python3 tools/check-u58-host.py --output-dir /tmp/veridian-u58-host
python3 tools/run-u58-tcg.py --run-root /tmp/veridian-u58 --icount 3
```

The host gate executes68 production-body cases:60 carried desktop cases plus
prefix/count bounds, cleanup/error byte discard, CRLF/tab/wrap normalization,
literal binary/control bytes, stale reads/back selection, arrow/page bounds,
concurrent full-name job copies and strip/theme equivalence for loading/error/
empty/text/hex states. The carried mailbox case is re-aimed to the typed job API.
SDK hooks, device and capability inputs remain host-only.

The native observer carries keyboard/launch/theme scenarios, then reads actual
hello.txt, binary.bin and generated RAM files. It verifies content glyphs in
unaltered VGA PNGs, page offsets, empty state, mouse/key controls, refresh, themes
and a real unsubmitted draft continued after leaving the reader. Prefix samples
and actual read totals are separate receipts. Service errors,64KiB bounds and
mailbox contention have H evidence; they are not native fault-injection credit.
The documented tools/run-u53-tcg.py also selects the current U58 observer.

Exact commands, completed results, source/image hashes, original UART/PNGs and
trials are in [the sidecar](../../kernel/logs/solo-integration/u58.cmd.txt) and
[kernel/logs/u58](../../kernel/logs/u58/).
