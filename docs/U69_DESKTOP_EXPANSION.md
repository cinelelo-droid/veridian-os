# U69 — Five native desktop implementations

The existing console/provider and I/O worker gain five features. Each model is independent of device access and presentation. No kernel, syscall ABI, device grant, staging reservation or worker is added.

## Calculator

F12, the dock or the global launcher opens Calculator. It accepts checked signed 64-bit integer expressions with unary signs, parentheses (eight levels), `+ - * / %` and normal precedence. Division truncates towards zero. Syntax, zero divisors and overflow have explicit errors; an error clears the displayed result. Input holds64 bytes. Four successful calculations remain available for reuse by click. Typing an operator after a result continues from that value. AC clears the current expression, retaining session history.

## Notes tools

Ctrl+G or **Ferramentas** opens logical-line navigation, word/line/byte counts, block indent/outdent and upper/lower case conversion. Indentation preflights the entire result before mutation. A selection ending at the start of another line excludes that next line. Each transformation is one undo step; a refusal preserves text and revision. Case changes target the selection or current logical line. Jumping uses hard newlines rather than soft wraps and does not dirty the document. The existing1024-byte, four-document and32-step history bounds are retained.

## Terminal capture

**Nota** in the Terminal header copies up to the last ten rows of the visible page into a new dirty Notes tab. It trims trailing cell padding and omits trailing empty screen rows. Earlier scrolled output can be captured without substituting hidden live rows. The maximum10×93=930 bytes fits a note without truncation. Existing drafts and the shell's partial command remain intact. A full notebook refuses the operation.

## Favourite and recent files

Files has **Favoritos** and **Recentes** session lists. **Favoritar** or Ctrl+B toggles the selected or successfully previewed file. Eight favourites and eight unique recent references hold only root/name metadata. Enter opens a selected reference through the existing filesystem reader; cached preview contents are never substituted. Root changes discard stale directory rows. Successful stamped previews alone update recents. Delete in Favourites removes the reference, with no filesystem mutation. These lists are volatile.

## Accent colours

Preferences → Appearance offers six accent choices. C cycles them;0 restores the theme's default. A selected accent survives light/dark theme changes, using variants with at least4.5:1 contrast against each theme's paper. The Theme choice preserves the existing catalogue accent (the inherited light default measures4.4527:1). High contrast retains its own accessible palette; the custom choice stays selected for when high contrast is disabled. Catalogue descriptors remain immutable.

## Capacity and ownership

Previews, checksums and copies share one non-inlined streaming-reader bridge, and debug text uses one non-inlined transport wrapper. Both preserve the existing syscall/API and byte ordering. Only three inactive drafts need resident storage; logical tab identities map to those cells while Notes owns the live draft. Checked16-bit history offsets retain full1024-byte snapshots and all32 steps.

Capacity trials and the actual final ELF page count are retained in `kernel/logs/u69/`. The console still must fit its60-slot loader reservation. No capacity failure is bypassed by moving another domain's memory band. Alternative linker/profile experiments are not production changes.

## Validation

Production model tests carry U53–U68 and add U69 behavior and pixel checks. The native observer exercises all five features through actual keyboard/mouse events, verifies original VGA pixels, and additionally checks the shared reader through previews, properties and a complete binary copy.

Native evidence is QEMU TCG/Bochs only. The inherited U66 fast mixed-key burst loss remains open. The observer paces at most four logical UI characters per checkpoint; this is not a fix. Final results and original captures are in `kernel/logs/u69/validation.json`; reproduction and exact bounds are in `kernel/logs/solo-integration/u69.cmd.txt`.
