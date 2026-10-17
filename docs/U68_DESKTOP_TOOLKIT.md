# U68 — Native desktop toolkit

Four implementations extend the existing native console and existing I/O worker. Pure models remain separate from device access, IPC and presentation. The syscall ABI, device authority and kernel remain unchanged.

## Search retained Terminal output

Ctrl+F or **Procurar** opens a bounded 32-byte field. Enter/Down and **Seguinte** advance; Up and **Anterior** go backwards, wrapping once. Search ignores ASCII case, includes overlapping occurrences and covers the 64 retained rows plus the live screen. It matches within display rows. The selected occurrence is highlighted and revealed.

The search field captures keyboard input without adding it to the shell's partial command. Escape closes it; typing then returns to live output. Changing applications closes the field while retaining its query. New output invalidates stale matches and recalculates them at the next composition; evicted or cleared output is never returned.

## Word navigation and logical line tools

Notes supports Ctrl+Left/Right for words, Ctrl+Home/End for the document bounds, Shift with those movements for selection, and Ctrl+Backspace/Delete for word deletion. Identifiers, punctuation runs and whitespace have explicit ASCII boundaries. Active search/replace fields protect the document from these commands.

Ctrl+D or **Duplicar** duplicates the current logical line. Ctrl+K or **Apagar** deletes it. Soft wrapping does not split logical lines. A duplicated final line receives a newline separator. Capacity is checked before mutation, and each edit uses one undo step. Existing clipboard, tabs, saved revisions and redo remain available. Notes still has a 1024-byte document limit.

## Complete file properties and checksums

Select a regular file and use **Propriedades** or Ctrl+P. The retained view shows its name, root, directory-listed size, access and existing execution authorization. The existing I/O worker streams the complete file, up to 64 KiB, through a POSIX `cksum` scanner. This read is independent of the 1024-byte preview and 4096-byte graphical copy limit.

A result is displayed only after a complete successful read and cleanup, with exact byte-count validation. Size changes are reported as a protocol failure; refresh the directory before trying again. Stamped completions reject old roots, duplicate results and replaced views. R recalculates; Escape returns to the list. Inspection never grants execution permission or changes file contents.

## Session accessibility

Preferences has an **Acessibilidade** page, reachable by click or the third step of Tab navigation. C toggles high contrast; B toggles an emphasized text cursor; 0 resets these settings. High contrast uses flat backgrounds, opaque dock surfaces and strong text/selection colours. The text cursor becomes four pixels wide in Notes and filename fields, with a thicker underline in the Terminal.

Settings apply across applications and survive light/dark theme changes for the session. Built-in theme descriptors stay immutable: the provider derives its own resident appearance. Files, drafts, history and command input remain unchanged.

## Validation and boundaries

`tools/check-u68-host.py` mounts the real production models and carries the earlier GUI gates. New tests cover retained search/wrap/eviction, prospective focus, word boundaries/modifier release, transactional logical-line edits and exact repaint differences, independent POSIX checksum vectors through 64 KiB, cleanup failures and stale completions, and both accessible palettes. `tools/run-u68-tcg.py` drives all four features in one genuine QEMU/Bochs boot and checks original text, pointer and caret pixels.

The console's actual linked image must fit its unchanged 60-slot reservation before boot. Main I/O worker stack16 KiB and provider automatic stack4 KiB remain unchanged; new state is resident or small. Resource and function-prologue observations are recorded with the evidence, without claiming a whole-call-chain stack proof. Native evidence is QEMU TCG only. The U66 fast mixed-key burst finding remains unlocalized; the observer explicitly paces at most four logical UI characters per checkpoint.

Final results, captures and bounds: `kernel/logs/u68/validation.json` and `kernel/logs/solo-integration/u68.cmd.txt`.
