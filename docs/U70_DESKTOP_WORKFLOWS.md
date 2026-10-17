# U70 — Five native desktop workflows

This phase extends the existing ring-3 console/provider and its existing I/O worker. It adds no application domain, kernel change, wire, grant, worker or loader reservation.

## Input backpressure

Before consuming another physical PS/2 byte, the input owner checks downstream room. Two UI slots cover a pending pointer motion followed by its keyboard/button edge; the terminal ring must also have room. When blocked, bytes stay in the controller until provider progress and subsequent polling/IRQ drains resume the stream. The existing 15-intent queue, producer lease and make/break decoder are retained.

The production queue/decoder test delivers 80 characters across repeated saturation and wrap. Its negative control, without admission control, retains 15 and refuses 65. This proves the downstream queue behavior, not an arbitrary physical-input guarantee.

The first native observer injected all 39 mixed characters in one QMP input-send-event request and timed out at five accepted characters. The original BOUND is retained. QEMU 10.0.13 upstream `hw/input/ps 2.c` declares a 16-byte PS/2 queue; Set-2 make/break and Shift bytes consume that budget before controller translation. The corrected observer injects at most two logical characters per request (at most 12 Set-2 bytes), waiting for model acceptance between batches. The earlier full replay verifies all 39 resulting characters against original VGA pixels; the final replay uses an eight-character mixed sample and checks it again. This pacing is an observer constraint, not a fix for the inherited U66 unpaced physical-key loss. That broader finding remains open.

## File navigation

The two arrows beside Locais, or Alt+Left/Right, navigate up to eight session destinations: roots, favourite/recent lists and opened files. Repeated refreshes do not erase forward navigation. A new destination truncates the forward branch; a full trail evicts the oldest reference.

Only metadata is retained. Revisiting a file produces a new filesystem read; revisiting a root requests a new directory listing. Existing stamped completions reject superseded operations. History never replays a filesystem mutation or substitutes cached file contents. Names are qualified by root. This is volatile navigation history, not filesystem persistence.

## Notes structure and tasks

Ctrl+O or Estrutura opens an index of `#` through `######` headings and `- [ ]` / `* [x]` tasks. Optional indentation is accepted. The index scans the current document rather than storing another text copy. Arrow keys navigate; PageUp/PageDown move eight entries; Enter or a row click goes to the corresponding logical line. Navigation clears the selection without dirtying the document.

Space or Alternar tarefa changes the selected task's checkbox. It is one undoable edit; Ctrl+Z/Y restores/reapplies it. Headings are not toggled. The modal shares the existing pointer eligibility guard, so a row click cannot start a selection in the document underneath. Tab changes and undo naturally change the next index because it is derived from the current text.

## Calculator memory and keyboard history

M+, M-, MR, MC and Ans provide a checked signed 64-bit memory register and the last successful answer. Keyboard equivalents are M, N, R, K and A. Overflow refuses accumulation and retains the register. Missing results produce an explicit status. AC and evaluation errors retain the last successful answer and memory. Negative recalled values are parenthesized; insertion capacity is checked before changing the expression.

Up recalls the newest calculation and continues towards older ones. Down moves towards newer ones, then restores the original partial expression, caret, result and error. Editing a recalled expression begins a new draft. Existing four-entry calculation history and 64-character expression bounds remain.

## Searchable Help

Help now has six sections, preserving the first four in order and adding Files and Calculator. Ctrl+F or typing searches section names and all instruction lines, ignoring ASCII case. Arrows/Tab cycle matching sections; Enter ends field editing; Escape clears a search before another Escape returns to Terminal. No matches and the 32-character field limit are visible. Existing application-launch buttons remain available.

Instructions include current Notes tools/structure, file navigation, copy semantics, calculator memory and the volatile nature of session data.

## Capacity and maintenance

History snapshots encode the Notes alphabet losslessly: six base-97 symbols (zero padding, newline and 95 printable ASCII characters) fit in five bytes. Each 1024-byte buffer occupies 855 stored bytes; capture/restore preserves all bytes, including padding. Live editing remains direct. All four documents,33 shared snapshots and 32 undo steps are preserved. Encoding writes directly into resident snapshot storage without another 1024-byte stack temporary.

Canvas primitives, common controls and desktop components share a surface interface instead of generating separate full copies for direct and clipped rendering. The same clip bounds, paint math, fonts, themes and geometry are used. Production pixel tests compare full and incremental rendering in both themes. The loader reserve remains 60 pages:55 LOAD pages plus four main-stack pages and one DDENV page. There is no page headroom and no enlarged authority band.

## Verification

Run `python 3 tools/check-u70-host.py --output-dir <scratch>` for the actual production models, carried GUI cases and new behavior/pixel regressions. `tools/run-u70-tcg.py --help` describes the native observer. Evidence and original screenshots are retained under `kernel/logs/u70/`; exact commands and final results are recorded in `kernel/logs/solo-integration/u70.cmd.txt`.

Native claims are limited to QEMU TCG/Bochs 800×600 with one virtual CPU. Neither hardware nor KVM support is claimed. A fresh U70 compilation of the complete source pin crate runs the 696 carried witnesses; that is not a claim that the complete test suite passed. The 43 inherited exclusions remain explicit. Mandatory Cargo configurations and the frozen ABI guard are rerun separately.

## Header layout regression

Visual inspection of the earlier full native replay found that the new Back arrow overlapped Locais and the inherited preview filename crossed the Favourite control. The arrows now leave a measured gap after the caption; the filename sits to the right of the text/binary caption below the toolbar. A geometry check and a comparison of the entire Favourite button before/after opening a preview reproduce two failures against the historical painter/coordinates. Both themes are covered. Original before images remain under findings/header-layout; final native images additionally verify the filename at its new position.

## Recorded validation

GUI 257/0 comprises 231 carried tests and 26 new regressions. It runs from a neutral directory with 103 pinned inputs. SDK 178/0, process 71/0 and launch 113/0 pass. The complete 16217-case source pin crate is freshly compiled for U70; the 696 carried witnesses pass with the same 43 inherited exclusions. The complete suite was not executed and the baseline crate was not independently compiled. Both mandatory Cargo configurations, the 105-transition ABI guard, the 27-member manifest, all 11906 font bytes and 29 observer tests pass.

The final native replay passed at 6761c6b0dcfcb87367b4ee48de4e4f95e32fc57a with a clean starting tree. All 185 native inputs match that committed head and delivered sources. Nine original accepted captures independently verify 15 text masks and nine pointer masks. Only console.elf differs among the 26 staged ELFs from the earlier full replay with the observed header defects. Final console demand remains 55 LOAD +4 main-stack +1 DDENV=60/60. The original disk differs only at the established startup service-write sector.

Original final captures:

- [Bounded mixed keyboard input](../kernel/logs/u70/tcg/notes-bounded-keyboard-input.png)
- [Live heading and task index](../kernel/logs/u70/tcg/notes-live-structure.png)
- [Task completed](../kernel/logs/u70/tcg/notes-task-completed.png)
- [Task change undone](../kernel/logs/u70/tcg/notes-task-undo.png)
- [Fresh file read through keyboard history](../kernel/logs/u70/tcg/files-history-fresh-preview.png)
- [Return across roots with the mouse](../kernel/logs/u70/tcg/files-history-pointer-back.png)
- [Calculator memory recalled into an expression](../kernel/logs/u70/tcg/calculator-memory-recall.png)
- [Last answer and restored partial draft](../kernel/logs/u70/tcg/calculator-last-answer.png)
- [Help search across sections](../kernel/logs/u70/tcg/help-search-calculator.png)

The first post-ledger delivery check exposed 48 bookkeeping failures because the cached U69 binary did not admit the U70 successor. U70 is now explicitly registered in the shared ROWS table. A fresh compilation restores all 696 selected cases without adding any exclusion or removing an assertion; the original failure log and both binary digests are retained.
