# U67 — Native productivity tools

Three user-facing implementations share the existing native console, provider-owned models and reply-first compositor. They introduce no syscall, wire format, delegated device authority, device mapping or worker thread. Ordinary ELF frames remain inside the existing console reservation.

## Terminal history

The terminal retains 64 additional rows in a fixed ring, in addition to its live 25-row screen. PageUp/PageDown and the title buttons **Acima / Abaixo / Direto** browse older output. New output retains the reader's position until the oldest rows are evicted. Typing returns to live output. Theme changes and switching applications preserve history. The existing clear-screen command clears both live cells and retained history. History is session-only and ASCII, as is the existing terminal.

## Notes: search and replace

**Ctrl+R** opens a two-field panel. Tab changes the active field. Enter or **Substituir** replaces the next occurrence and wraps once; **Todas** or Ctrl+R replaces all non-overlapping occurrences, ignoring ASCII case. An empty replacement deletes matches. Inserted text is never searched again in that operation. Escape closes the panel.

The whole resulting length is checked before any mutation. A refused operation preserves document bytes, cursor, selection, revision and undo history. One successful batch uses one undo step; Ctrl+Z/Y after closing the panel undoes/redoes the entire batch. The **Substituir** button beside the editor footer also opens the panel. Each document retains its own fields. Limits remain 1024 document bytes and 32 bytes per field.

## Files: complete copies to RAM

Select a regular file and choose **Copiar p/ RAM** or **Ctrl+D**. Enter a fresh destination name and confirm. Copies accept complete files up to **4096 bytes**, including binary data and data beyond the preview's 1024-byte prefix. Both disk and RAM can be sources; the destination is RAM and disappears on restart.

The existing I/O worker reads and closes the entire source before exclusively creating the destination. A changed size, failed source read/cleanup, malformed path or oversize input prevents destination creation. Existing names are never overwritten. Creation/write uncertainty retains its original provenance, reports that a partial destination may exist and is never retried or deleted automatically. Accepted completion updates Files and records one Activity notice, including after switching applications.

## Validation and limits

Production-model tests exercise wrap/eviction, retained views, modal routing, exact repaint equivalence, replacement capacity and history, binary boundaries, complete read cleanup, exclusive creation, stamped completion and duplicate rejection. `tools/check-u67-host.py` also carries the U53–U66 production gates. `tools/run-u67-tcg.py` drives all three implementations in one real QEMU/Bochs boot and verifies original screenshots with font and pointer masks. Evidence and final gate counts are recorded in `kernel/logs/u67/validation.json` and `kernel/logs/solo-integration/u67.cmd.txt`.

The U66 finding of one missing character in a fast eight-character mixed-key burst remains unlocalized. This observer explicitly sends at most four logical characters per presentation checkpoint; passing it does not establish that the original burst issue is fixed. Native evidence is QEMU TCG only, with no hardware/KVM claim. Resource demand is measured from the actual linked image against the unchanged console reservation before boot.

Original QEMU captures: [replace all](../kernel/logs/u67/tcg/notes-replace-all.png), [whole-batch undo/redo](../kernel/logs/u67/tcg/notes-replacement-undone-redone.png), [terminal history](../kernel/logs/u67/tcg/terminal-history.png), [complete binary file copy](../kernel/logs/u67/tcg/files-binary-copy-complete.png).

Delivered validation: 183 production GUI tests (16 new), 178 SDK tests, 71 process tests, 113 launch tests and 686 selected source checks passed. The same compiled source-test binary reproduced all 43 inherited exclusions against both current and pre-U67 sources. Native TCG replay passed all three workflows with four original captures and seven independently checked text masks; binary copy checksum `3453661188`, length `2051`, native PID `8` exited `0`. Actual console demand is `58/60` slots. The initial observer-method failure and the preboot initialization-stack finding remain in the evidence bundle.
