# U60 — Native documents

The desktop now supports a complete RAM-document workflow: **F7 Notas**, editing,
exclusive **Guardar como**, importing a complete text preview as a new draft,
file search and sorting, and confirmed removal of RAM files. F1–F6 keep their
existing applications and theme action. Drafts survive application/theme changes.

## Use

- F7 opens Notes. Type ASCII text; Enter inserts a line, Tab inserts spaces.
  Left/Right, Home/End, Up/Down and PageUp/PageDown move the cursor. Backspace and
  Delete edit text; clicking the body places the cursor. Capacity is 1024 bytes.
- Ctrl+S or **Guardar como** opens a filename field. Ctrl+U clears the field;
  arrows/Home/End edit it. Names use 1–32 ASCII letters, digits, `.`, `_`, `-`,
  excluding `.` and `..`. Enter confirms; Esc or Cancelar cancels.
- Saves create a **new `tmp:` file**. Existing names are refused without overwrite.
  RAM files disappear on restart. There is no persistent disk writer in this lane.
  Typing during a save is allowed; later changes remain marked as unsaved.
- Ctrl+N or **Novo** creates an empty note. A dirty draft requires confirmation.
  Switching applications preserves the draft and cancels an unsubmitted dialog.
- In Files, **Editar copia** imports a fully read ASCII preview. Binary data,
  truncated previews and normalization beyond 1024 bytes are refused atomically.
  Tabs expand to four-column stops; CRLF and CR normalize to LF. The original file
  remains unchanged; the copy must be saved under a new RAM filename.
- Ctrl+F or **Pesquisar** edits a case-insensitive filename filter. Enter or Esc
  exits the field, retaining the filter; Ctrl+U clears it. **Ordem** toggles name
  ascending / bytes descending with deterministic name ties. Selection uses the
  original snapshot row, including after sorting/filtering and across pages.
- Select a RAM file and use **Remover** or Delete. Confirm the displayed name to
  remove it. Disk files and directories offer no removal. A changed or uncertain
  result requires reviewing the refreshed list; operations never automatically retry.

## Structure and bounds

`buffer.rs` supplies fixed-capacity field insertion/deletion. `document.rs` owns
text normalization, wrapping and cursor layout. `notes.rs`, `dialogs.rs` and
`files.rs` present models with semantic theme colours. `workspace.rs` routes
intents and confirmations without service calls. The renderer uses existing
24-scanline strips, with no full-screen allocation or new TCB.

`document_ops.rs` has a separate one-operation channel: Idle → Pending → Running
→ Complete → Idle. Admission copies directly from resident editor storage into
resident request storage. Pending/running/unconsumed requests cannot be replaced
by another save/delete. Read-only file/monitor mailboxes remain independent.
`document_worker.rs` runs on the existing startup/I/O thread, calls the existing
exclusive-create/remove SDK and publishes typed creation/removal/cleanup provenance.
No renderer/model lease spans IPC. Completion tokens, kind, name and revision are
checked; successful save byte counts must match the admitted payload. A failed or
uncertain save keeps the draft. A subsequent edit cannot be marked clean by an
older revision's completion. Names are the filesystem operation identity; this
lane does not add an inode-conditional remove protocol.

No kernel, frozen ABI, SDK wire, provider, staging reservation, or normative Ring-0
change is required. Native console demand is measured from the staged ELF against
its existing 60-slot reservation. Native/provider automatic stacks stay bounded:
copied document requests are confined to the existing 16 KiB I/O stack; provider
submission/completion and paint use separate non-inlined frames.

## Reproduce and evidence

Host production models/raster (device and service delivery are not credited by H):

```sh
python3 -B tools/check-u60-host.py --output-dir /tmp/u60-host
```

The documented `tools/run-u53-tcg.py` command forwards to U60 and carries U53–U59
keyboard, theme, reader, PM and retained-state scenarios before the new document
workflow. Use a fresh run directory and the QEMU/OVMF paths documented in U59.
The U60 scenario verifies original VGA PNG glyphs and checks created/preserved/
removed files through actual native `cat` and `stat` children.

Evidence and exact gates are recorded in `kernel/logs/u60/validation.json` and
`kernel/logs/solo-integration/u60.cmd.txt`. TCG only; no hardware, latency,
persistence, Unicode, overwrite or general window-manager claim.

The provider also replies through the existing standalone `SYS_REPLY` before
optional scene composition. Transport receive failures are reported and followed
by a fresh receive; their sentinel words never enter the console dispatcher.
Dispatch is never replayed after a refused reply. This closes a native finding
where a graphical-to-serial transition left the old reply/receive loop treating
an error word as an operation. The production provider cycle has H hooks for
ordering and refusal recovery; the native scenario checks this transition first.

For focused reply-boundary/document feedback, `tools/run-u60-documents-tcg.py`
accepts the same QEMU arguments as the full runner. Validation retains both
sessions with separate source pins: the full carried regression and the final
focused document run. A complete receive record preserves even an error-valued
malformed opcode as a delivered request, so its typed refusal can be returned.

`tools/run-u60-removal-tcg.py` isolates final removal postconditions with unequal
file sizes: sort by bytes reverses name order, the selected copy is removed,
`stat` returns not-found/code1, and `cat` verifies the original bytes afterwards.
Known registry diagnostics may split stdout; the observer uses the established
`raw_literal` comparator. Retained sessions keep their original verdicts; separate
postvalidation never rewrites a failed observer session into a PASS.

## Recorded validation scope

| Native leg | Source pin | Original session verdict | Observations |
| --- | --- | --- | --- |
| U53–U59 regression prefix | `66158315e` | BOUND, intentional stop at Notes entry | Completed previous application scenarios; handoff offset/hash retained. |
| Document workflow | `d7d4de9bb` | BOUND, strict stdout comparator | All ten VGA captures and operations through removal; unchanged `stat` output independently proves not-found/code1 despite an interleaved diagnostic. The final `cat` was not executed in this session. |
| Final removal postconditions | `7cfa1eb25` | PASS | Actual size-order reversal, intended-file removal, not-found/code1 and original 34-byte content read after removal. Console ELF matches the document-workflow ELF byte-for-byte. |

The final observer uses the diagnostic-aware comparator. The evidence records
these scoped legs; it does not claim a full combined U60-session PASS.

Original native captures: [Notes](../kernel/logs/u60/tcg/workflow-observer-bound/documents-saved-light.png),
[search and sorting](../kernel/logs/u60/tcg/workflow-observer-bound/documents-files-search-sort.png),
[final removal](../kernel/logs/u60/tcg/final/removal-current-result.png).
