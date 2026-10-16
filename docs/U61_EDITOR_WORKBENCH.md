# U61 — Native editor tools

F7 Notes now has selection, a session clipboard, a bounded undo/redo history and
in-document search. The visible toolbar and keyboard shortcuts use the same
editor actions. Existing exclusive RAM saves and retained application state remain.

## Use

- Shift+Left/Right, Home/End, Up/Down and PageUp/PageDown extend the selection.
  Ctrl+A selects all; ordinary arrows or a body click return to cursor movement.
- Ctrl+C copies; Ctrl+X cuts; Ctrl+V pastes or replaces selected text. The clipboard
  belongs to Notes in this session and survives new/imported drafts. It is not
  shared with the host or the terminal. Capacity is 1024 ASCII bytes.
- Ctrl+Z undoes and Ctrl+Y redoes. The latest 32 edits are retained, each accepted
  keystroke/cut/paste is one step. A new edit after undo discards the redo branch.
  Undo/redo restores cursor, scrolling and content revision. New/imported drafts
  start a new history; application and theme switches keep it.
- F1 now includes a **Notas** help tab explaining the editor shortcuts.
- Ctrl+F or **Pesquisar** opens a 32-byte case-insensitive ASCII query. Results
  select the actual document range and scroll into view. The count includes
  overlapping matches. Enter selects the next result and returns typing to the
  document, so typing replaces it. Ctrl+G, **Anterior** and **Seguinte** navigate
  with wraparound. Click the query to edit it; Ctrl+U clears it. Esc or **Fechar**
  closes search, preserving the document. A second Esc returns to the terminal.
- Failed over-capacity pastes leave document, selection, revision and redo intact.
  Undo to a successfully saved revision restores “Sem alteracoes”, including when
  the save completed after later edits. Revision allocation never reuses an
  abandoned redo branch during ordinary session operation.

## Design and limits

`edit_history.rs` owns a fixed ring of 33 resident snapshots (current + 32
earlier/later versions), copied directly to/from resident document storage.
`text_search.rs` owns
bounded byte matching, counts and wraparound. `document.rs` supplies atomic range
replacement and visual cursor layout. `notes.rs` coordinates selection, clipboard,
commands and theme-aware painting; `workspace.rs` routes intents and modals.
None of these models performs IPC or accesses the framebuffer directly.

No document-sized clipboard/history temporary is created on the provider stack.
The existing console I/O worker still handles saves, and reply-before-paint
ordering stays unchanged. No kernel, ABI, thread, SDK or staging-band change is
required. The staged console uses 44/60 reserved slots (39 load pages + four
stack pages + one DDENV page). Measured prologues are retained as observations,
not a complete static stack proof. Document capacity remains 1024 ASCII bytes.
Save As creates a new
`tmp:` file; RAM files disappear on reboot. Unicode, persistent writing, overwrite,
mouse drag selection and a system-wide clipboard are outside this phase.

## Reproduce

```sh
python3 -B tools/check-u61-host.py --output-dir /tmp/u61-host
```

`tools/run-u61-tcg.py` accepts the QEMU/OVMF arguments of the U60 runner. It runs a
focused native scenario: graphical-to-serial reply boundaries, actual Shift/Ctrl
keyboard input, mouse undo/redo, search and replacement, both themes, saved-revision
recovery, and native `cat` verification of saved bytes. Screenshots are original
QEMU VGA PNGs checked against the production font masks. This does not rerun all
older U53–U60 native scenarios; the host gate carries their production model tests.

The lane sidecar and `kernel/logs/u61/validation.json` record exact source pins,
results, resource measurements and evidence scope. TCG only, no hardware or
performance claim.

Original native captures: [selection](../kernel/logs/u61/tcg/final/editor-selected-light.png),
[search](../kernel/logs/u61/tcg/final/editor-search-light.png),
[dark theme](../kernel/logs/u61/tcg/final/editor-dark.png).
