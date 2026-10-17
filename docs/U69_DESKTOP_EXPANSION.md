# U69 — Five native desktop implementations

The existing console/provider and I/O worker gain five features. Each model is independent of device access and presentation. No kernel, syscall ABI, device grant, staging reservation or worker is added.

## Calculator

F12, the dock or the global launcher opens Calculator. It accepts checked signed 64-bit integer expressions with unary signs, parentheses (eight levels), `+ - * / %` and normal precedence. Division truncates towards zero. Syntax, zero divisors and overflow have explicit errors; an error clears the displayed result. Input holds 64 bytes. Four successful calculations remain available for reuse by click. Typing an operator after a result continues from that value. AC clears the current expression, retaining session history.

## Notes tools

Ctrl+G or **Ferramentas** opens logical-line navigation, word/line/byte counts, block indent/outdent and upper/lower case conversion. Indentation preflights the entire result before mutation. A selection ending at the start of another line excludes that next line. Each transformation is one undo step; a refusal preserves text and revision. Case changes target the selection or current logical line. Jumping uses hard newlines rather than soft wraps and does not dirty the document. The existing 1024-byte, four-document and 32-step history bounds are retained.

## Terminal capture

**Nota** in the Terminal header copies up to the last ten rows of the visible page into a new dirty Notes tab. It trims trailing cell padding and omits trailing empty screen rows. Earlier scrolled output can be captured without substituting hidden live rows. The maximum 10×93=930 bytes fits a note without truncation. Existing drafts and the shell's partial command remain intact. A full notebook refuses the operation.

## Favourite and recent files

Files has **Favoritos** and **Recentes** session lists. **Favoritar** or Ctrl+B toggles the selected or successfully previewed file. Eight favourites and eight unique recent references hold only root/name metadata. Enter opens a selected reference through the existing filesystem reader; cached preview contents are never substituted. Root changes discard stale directory rows. Successful stamped previews alone update recents. Delete in Favourites removes the reference, with no filesystem mutation. These lists are volatile.

## Accent colours

Preferences → Appearance offers six accent choices. C cycles them; 0 restores the theme's default. A selected accent survives light/dark theme changes, using variants with at least 4.5:1 contrast against each theme's paper. The Theme choice preserves the existing catalogue accent (the inherited light default measures 4.4527:1). High contrast retains its own accessible palette; the custom choice stays selected for when high contrast is disabled. Catalogue descriptors remain immutable.

## Capacity and ownership

Previews, checksums and copies share one non-inlined streaming-reader bridge, and debug text uses one non-inlined transport wrapper. Both preserve the existing syscall/API and byte ordering. Only three inactive drafts need resident storage; logical tab identities map to those cells while Notes owns the live draft. Checked 16-bit history offsets retain full 1024-byte snapshots and all 32 steps.

Capacity trials and the actual final ELF page count are retained in `kernel/logs/u69/`. The console still must fit its 60-slot loader reservation. No capacity failure is bypassed by moving another domain's memory band. Alternative linker/profile experiments are not production changes.

## Validation

Production model tests carry U53–U68 and add U69 behavior and pixel checks. The native observer exercises all five features through actual keyboard/mouse events, verifies original VGA pixels, and additionally checks the shared reader through previews, properties and a complete binary copy.

Native evidence is QEMU TCG/Bochs only. The inherited U66 fast mixed-key burst loss remains open. The observer paces at most four logical UI characters per checkpoint; this is not a fix. Final results and original captures are in `kernel/logs/u69/validation.json`; reproduction and exact bounds are in `kernel/logs/solo-integration/u69.cmd.txt`.

## Recorded gates and captures

Production GUI 231/0 comprises 204 carried cases and 27 new cases, including the actual modal press/release regression. SDK 178/0, process 71/0, launch 113/0 and selected source 696/0 (690 carried plus six new witnesses) pass. The 43 inherited source exclusions were reproduced against pre-U69 sources with the same compiled binary; the baseline crate was not independently compiled. Both mandatory Cargo configurations, the 105-transition ABI guard, font assets, the 27-member manifest and 29 observer tests pass.

The source-only pre-U69 export contains 5842 files. Byte-identical files shared with an earlier immutable source export are hard-linked only after SHA verification; all 5842 hashes are checked again around the read-only comparison. This storage optimization does not link any authored checkout file. Original disk-exhaustion failures and cache-cleanup receipts remain separate findings.

The first observer attempt was strengthened before the transcript stage to prove original-draft survival with real tab switches and pixels. Its controlled cancellation is retained. The next replay returned BOUND at the Notes selection pixel check: modal pointer presses started an underlying text gesture. The original verdict/UART/PNG remain. The new regression fails against the historical pointer body and passes with the modal eligibility guard. Final native evidence binds the corrected source.

Original native captures:

- [Calculator and reused history](../kernel/logs/u69/tcg/calculator-history.png)
- [Notes tools and selected transformation](../kernel/logs/u69/tcg/notes-logical-tools.png)
- [Terminal capture control](../kernel/logs/u69/tcg/terminal-capture-control.png)
- [Captured output in a new note](../kernel/logs/u69/tcg/terminal-captured-note.png)
- [Original draft restored](../kernel/logs/u69/tcg/notes-draft-restored.png)
- [Favourite files](../kernel/logs/u69/tcg/file-session-favorites.png)
- [Complete streamed properties](../kernel/logs/u69/tcg/shared-reader-properties.png)
- [Green accent in the light theme](../kernel/logs/u69/tcg/preferences-accent-green.png)
- [Same choice in the dark theme](../kernel/logs/u69/tcg/preferences-accent-dark.png)

The complete corrected native replay passed at 74e133357e83cbf0a1d86c31391691061b176438 with a clean starting tree. All 181 native inputs match the committed input and delivered sources. Nine original captures independently verify 22 text masks and nine pointer masks. Terminal capture retains the 14-byte original draft and resumes the exact partial shell command. Native POSIX checksum verifies the 2051-byte RAM copy and the 18736-byte properties read. The green accent survives the theme change. Console 55 LOAD +4 main-stack +1 DDENV=60/60 leaves no page headroom.

A preceding observer replay stopped after a successful binary copy because it invoked cksum as a builtin. The corrected observer uses `run cksum`, its standard output and the same child's native exit 0. The original BOUND remains; all 26 staged ELFs are identical between that replay and the final PASS.
