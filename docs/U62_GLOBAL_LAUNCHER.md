# U62 — Global application launcher

Ctrl+Space, F8 or **F8 Pesquisar** in the menu opens a native search panel over
the current application. Choose an application or the theme action without
memorizing every function key. Notes, file previews, terminal drafts and
unsubmitted dialogs remain available when search is cancelled.

## Use

- Search by the catalog title or an alias: `notes`, `files`, `settings`, `help`,
  `processes`, `terminal`, `dark`, `light`, and Portuguese names are supported.
  Matching is case-insensitive ASCII, up to 32 characters. The query is editable
  with arrows, Home/End, Backspace/Delete and Ctrl+U. Over-capacity input displays
  its bound. Search is for registered applications/actions, not disk content or
  shell commands.
- Up/Down and PageUp/PageDown navigate; Tab cycles. Enter or a result click
  executes the selected catalog action. An empty result cannot dispatch.
  Esc, **Fechar** or a click outside the panel closes it; that click is consumed.
- Blank search places recently visited applications first, then uses stable
  catalog order. Opening the current application does not duplicate it. F8 and
  Ctrl+Space are idempotent while the panel is already open.
- Alt+Tab or F9 returns to the last applied different application. This is an
  immediate previous-application action; holding Alt does not open a switcher
  preview. The destination is snapshotted into a typed Open event, so following
  keys have the same known destination. Repeated requests before the provider
  applies a visit may resolve to the same snapshot.
- Choosing an application cancels its predecessor's unsubmitted dialog as with
  the existing dock/F-keys. Cancelling search or choosing the theme action keeps
  that dialog and the draft. Serial input continues to select the terminal.

## Structure and bounds

`actions.rs` remains the source of titles, icons, shortcuts and effects.
`launcher.rs` discovers eligible actions directly from that catalog, adds optional
presentation descriptions/aliases, filters/ranks them and owns bounded recent
history. Capacity is 12 eligible entries with six visible rows; compile-time
admission rejects overflow. Application focus values must fit below bit7.
A new registered application with a dock icon appears automatically; aliases and
descriptions are optional additions in the launcher.

`ui_focus.rs` keeps application/overlay state in the low byte and generations
above it. The overlay captures physical keys immediately after event admission,
including when it covers the terminal. The provider's compare/exchange preserves
newer input requests. Input stays FIFO across opening, searching and dispatch.

`input_lease.rs` supplies the same nonblocking producer guard used when the
provider forwards queued keys after returning to the terminal. The event queue
checks RX space before consuming a terminal key; a blocked head remains queued.
No automatic retry duplicates a dispatched action. The lease drops before
worker notification IPC. Existing reply-before-optional-paint ordering remains.

Overlay composition uses the existing 24-scanline strips, semantic themes and
shared icon/control painters. There is no full-screen buffer, new thread, kernel,
ABI, service protocol or staging-band change. The staged console uses 45/60 slots
(40 load pages + four stack pages + one DDENV page). Function prologues are
retained as observations, not a complete static stack proof. Clipboard/draft/document bounds
from U61 still apply. This is a retained single-application workspace with an
overlay, not a floating-window manager or a dynamic installed-package launcher.

## Validate

```sh
python3 -B tools/check-u62-host.py --output-dir /tmp/u62-host
```

`tools/run-u62-tcg.py` accepts the same QEMU/OVMF arguments as U61. The focused
scenario keeps a real partial shell command, searches and opens Notes/Files,
checks the actual six-entry file snapshot, returns through Alt+Tab, cancels search,
checks no results and the theme action, and finally opens the terminal and types
the command suffix in one QMP input batch. Original VGA PNGs are checked against
production font masks. H separately proves deterministic queue backpressure and
producer-lease behavior; scheduling determines whether a native suffix byte
uses UI forwarding or the ordinary terminal RX path.

Exact gates, sources, resource measurements and artifact receipts are retained in
`kernel/logs/u62/validation.json` and the U62 sidecar. Older full U53–U61 native
scenarios are not rerun by this focused gate; their production H cases are carried.
Evidence is QEMU TCG only, with no hardware, latency or persistence claim.

The initial strict prompt observer and an unchanged U61 control both kept their
original BOUND verdicts. Their raw UART contains a real prompt split by startup
diagnostics. The U62 observer accepts complete known diagnostic gaps, excludes
prompt-looking text inside diagnostic lines, and preserves raw offsets. Separate
postvalidation proves only those literal prompt bytes; it does not rewrite either
session into a PASS. The final native scenario uses the corrected observer with
the same console ELF. Its three comparator tests include diagnostic-only and
incomplete-message refusals.

Original native captures: [launcher](../kernel/logs/u62/tcg/final/launcher-empty-light.png),
[search](../kernel/logs/u62/tcg/final/launcher-settings-light.png),
[recent apps in dark theme](../kernel/logs/u62/tcg/final/launcher-recent-dark.png).
