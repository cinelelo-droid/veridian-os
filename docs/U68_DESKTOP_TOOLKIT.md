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

Preferences has an **Acessibilidade** page, reachable by click or by cycling pages with Tab. C toggles high contrast; B toggles an emphasized text cursor; 0 resets these settings. High contrast uses flat backgrounds, opaque dock surfaces and strong text/selection colours. The text cursor becomes four pixels wide in Notes and filename fields, with a thicker underline in the Terminal.

Settings apply across applications and survive light/dark theme changes for the session. Built-in theme descriptors stay immutable: the provider derives its own resident appearance. Files, drafts, history and command input remain unchanged.

## Extension points

| Area | Owner and extension boundary |
| --- | --- |
| Terminal | `terminal_search::Search` searches chronological rows supplied by `Scrollback`. The button painter and mouse handler share one geometry function. Search focus is captured before subsequent keyboard input reaches the shell. |
| Editor | `text_navigation` operates on `Document`; Notes owns selection, revisions and the existing undo journal. New editing actions can use that same transaction boundary. |
| Properties | `file_inspect::Scanner` consumes streaming chunks and emits a completed report. The existing worker owns file access; stamped browser state owns presentation and rejects stale completions. |
| Appearance | `accessibility::Settings` derives a session theme from a copied catalogue entry. New themes can supply their palette without sharing mutable descriptors with input handlers. |

Input routing receives the provider's existing mutable Desktop reference explicitly. It no longer obtains a second raw mutable reference to that Desktop while handling an action.

## Validation and boundaries

`tools/check-u68-host.py` mounts the real production models and carries the earlier GUI gates. New tests cover retained search/wrap/eviction, prospective focus, word boundaries/modifier release, transactional logical-line edits and exact repaint differences, independent POSIX checksum vectors through 64 KiB, cleanup failures and stale completions, and both accessible palettes. `tools/run-u68-tcg.py` drives all four features in one genuine QEMU/Bochs boot and checks original text, pointer and caret pixels.

The console's actual linked image must fit its unchanged 60-slot reservation before boot. Main I/O worker stack 16 KiB and provider automatic stack 4 KiB remain unchanged; new state is resident or small. Resource and function-prologue observations are recorded with the evidence, without claiming a whole-call-chain stack proof. Native evidence is QEMU TCG only. The U66 fast mixed-key burst finding remains unlocalized; the observer explicitly paces at most four logical UI characters per checkpoint.

Final results, captures and bounds: `kernel/logs/u68/validation.json` and `kernel/logs/solo-integration/u68.cmd.txt`.

The delivered gates comprise 204 production GUI tests (183 carried and 21 new), 178 SDK tests, 71 process tests, 113 launch tests, and 690 selected source tests (686 carried and four new). All pass. The 43 inherited source exclusions were reproduced against current and pre-U68 sources using the same compiled binary; this is not an independently compiled baseline. Both mandatory Cargo configurations, the 105-transition ABI guard, font assets, the 27-member manifest and 29 observer tests pass.

The complete native scenario preserves the shell draft `echo kept-` across a search for `seq`, then executes `echo kept-ok`. It verifies word selection and line edits with undo/redo; reads all 18,736 bytes of `runtime.elf`, obtaining POSIX checksum 2484396160; and keeps both accessibility settings across the theme change. Five captures check ten text masks, five pointer masks and the 56 pixels of the emphasized caret. All 173 native/observer source inputs match their committed input and the delivery sources.

The console uses 55 LOAD pages plus four main-stack pages and one DDENV page: **60/60 reserved slots, with no remaining page headroom**. Later implementations must account for that budget. Disk comparison permits only the existing startup test sector; inspection adds no file mutation. Native validation covers QEMU TCG/Bochs, without a hardware or KVM claim.

## Original native captures

These are original 800×600 VGA captures from QEMU, with independently checked text, pointer and emphasized-caret pixels.

- [Retained Terminal search](../kernel/logs/u68/tcg/terminal-retained-search.png)
- [Logical line editing](../kernel/logs/u68/tcg/notes-logical-line-tools.png)
- [Complete file properties](../kernel/logs/u68/tcg/files-complete-properties.png)
- [Accessible light appearance](../kernel/logs/u68/tcg/preferences-accessible-light.png)
- [Accessible dark editor](../kernel/logs/u68/tcg/notes-accessible-dark.png)

The first complete functional replay passed, but visual inspection found that the Terminal search button intersected the session title. Its original PASS and screenshot are retained. A shared geometry fix, a regression checking both window layouts and a native mouse click plus full-label pixel check cover the correction. The intermediate replay cancelled to finish mouse hit testing is retained separately and has no functional pass claim. A final spacing-only cleanup in the pointer guard produces an identical console ELF; both surrounding complete replays are retained.
