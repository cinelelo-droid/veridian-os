# CORR-W25 FORK-EXEC -- corrective leg

Lane `corr-w25-fork-exec` (corr/w25-fork-exec off
origin/wave1/integration @38b43822b, the tip carrying the
review's merge) closing the five findings of the hostile
review `rev-w25-fork-exec`
(`docs/reviews/REVIEW-W25-FORK-EXEC.md`, verdict REVISE --
0c/0M/1m/4n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_fork_exec.rs`)
and zero edits to the review doc's findings (append-only
corrective addendum). Zero `kernel/src`/`shared`/`init`/
`libveridian` bytes; the `vmm_smoke` delta is exactly the
census-arm narrowing in `vmm_smoke/src/linux_leg.rs`; the
`tools` delta is exactly the w25-fx persona pair
(`tools/linux-guest/src/w25-fx-init.c` +
`w25-fx-child.c`).

No corrective carrier re-run is owed: every change lands on
surfaces the committed carrier does not record byte-wise
new output -- F-REV-1's derived emit prints the identical
line this run produced (`w25fx all frk=1 cwr=1 exe=1 wat=1
ech=1 cow=1 ok=1`, every recorded stage fired exactly
once), F-REV-3's checked rcs and F-REV-1's st2 ledger are
pipe bytes that ride the kernel channel, never the UART
door (the persona's emitted mark text and wire order are
unchanged; the `gof` fail-loud marks only appear on paths
this run never took), F-REV-2's exclusion only narrows
which lines a census arm counts, and F-REV-4/F-REV-5 are
claim-text. The committed carrier
(`kernel/logs/w25-fork-exec/
carrier-release.host-smp1-m768.log`, sha256 `d8f2447b...`)
stays the runtime evidence under the frozen pins, and each
fix's obligation is re-derived host-side by
`r_corr_w25_fork_exec.rs`.

## The F-W25FX-REV-1 + F-W25FX-REV-3 pin-shape caveats (read first)

`defect_n_w25fx_rev1_all_stage_fields_literal` cannot pass
under any tree state. Its re-anchors require the source to
contain `"w25fx all frk=1 cwr=1"` and
`" exe=1 wat=1 ech=1 cow=1 ok="` while its FIXED assert
requires the same source to NOT contain `"all frk=1 cwr=1"`
or `"exe=1 wat=1 ech=1 cow=1"` -- each re-anchored string
literally contains a forbidden substring, so the four
conditions are mutually exclusive.

`defect_n_w25fx_rev3_go_pipe_gate_rcs_unchecked` is the
same shape: its re-anchors require the source to contain
`"w25_dup2(go1[0], W25_FD_GO);"` and
`"w25_read(W25_FD_GO, &byte, 1);"` while its FIXED assert
requires the source to NOT contain exactly those two
bare-statement strings -- checking an rc inside an
expression necessarily removes the `;`-terminated form.

Each finding's semantic obligation -- no compile-time `=1`
stage literals; every gate rc checked -- is met by the real
fixes below and re-derived in
`corr_rev1_all_stage_fields_derived` /
`corr_rev3_gate_rcs_checked`; the pin-shape contradictions
are integrator-owned (the review pin file is frozen) and
are named explicitly in the addendum, the TRACK-U corr row,
and the sidecar's EXPECTED-RED class.

## Finding -> fix map

**F-W25FX-REV-1 (n) -- the aggregate printed compile-time
`=1` literals.** The `w25fx all` line emitted `frk=1 cwr=1
exe=1 wat=1 ech=1 cow=1` as compile-time text inside a
chain whose `ok=` bit IS derived. CLOSED in
`tools/linux-guest/src/w25-fx-init.c` +
`w25-fx-child.c`: every stage field is derived from
recorded state -- `frk` <- `(c > 0)` (fork rc), `wat` <-
`(w > 0)` (reap rc), `ech` <- `(e == -10)` (-ECHILD rc),
`cow` <- `(fx_canary == 0x1111)` (separation read), and
`cwr`/`exe` count real stage-confirm bytes on a new
child->parent status pipe `st2`: the pre-exec image
dup2's its write end onto fd 8 (`W25_FD_ST`) and pushes
`'C'` after the `cwr` emit; the exec'd image pushes `'E'`
after the `exe` emit -- the byte lands through an fd that
survived execve (no CLOEXEC), itself fd-persistence-across-
exec evidence. The parent closes its own st2 write end at
release and drains post-reap: `w == c` gates the drain, so
every writer fd is already closed and the read hits EOF --
the drain cannot hang. `ok` now requires `n_cwr == 1 &&
n_exe == 1` alongside the prior conjuncts. A skipped stage
reads 0 and a doubled one reads 2; the emitted line is
byte-identical to the frozen carrier's.

**F-W25FX-REV-2 (n) -- `w25fx frk ` census needle collided
the `frk fail` abort mark.** CLOSED in
`vmm_smoke/src/linux_leg.rs`: both counting sites (the
THR-fed line arm and the tail-flush mirror) now exclude
`frk fail`, the same shape the sibling `w25sg ins fail`
exclusion uses. The persona's emit text and the needle
itself are unchanged -- the frozen pins' re-anchors all
still find their strings.

**F-W25FX-REV-3 (n) -- the go-pipe gate's rcs were
unchecked.** The child's serializer path discarded both
`w25_dup2(go1[0], W25_FD_GO)` and `w25_read(W25_FD_GO,
&byte, 1)` results -- a failed dup2 or a 0/-errno read
would let `cwr` precede `frk` undetected. CLOSED in
`tools/linux-guest/src/w25-fx-init.c`: every gate rc is
checked -- the go-dup2 must land fd 7 (`!= W25_FD_GO` ->
`w25fx gof d` + `_exit(125)`), the ledger dup2 must land
fd 8 (`!= W25_FD_ST` -> `w25fx gof s` + `_exit(124)`),
and the go-byte read must return 1 (`!= 1` -> `w25fx
gof r` + `_exit(123)`); the parent's release write is
checked too (`!= 1` -> `w25fx gof p`). The wire-order
guarantee is now fail-loud instead of assumed.

**F-W25FX-REV-4 (m) -- payload provenance mislabeled.**
The doc's Evidence paragraph and the impl sidecar both
attributed the executed kernel to
`tools/linux-guest/build.sh` ("buildroot payload"), but
the carrier's own banner is Alpine `6.6.14-0-virt` --
matching the committed stock `kernel/payloads/linux/
bzImage` verbatim (build.sh produces a pinned-Buildroot
pair and was never invoked). CLOSED on both surfaces:
the doc's Evidence paragraph now names the stock Alpine
6.6.14-0-virt `kernel/payloads/linux/bzImage` and carries
a provenance correction labeling the prior attribution a
mislabel; the impl sidecar's payload cell names the same
provenance the same way. The frozen carrier banner and
the stock-payload grep are untouched.

**F-W25FX-REV-5 (n) -- TRACK-U row omitted the .gitignore
negations.** The `| w25-fork-exec |` impl row's scope cell
enumerated the lane's authored surfaces but never named
its `.gitignore` negations the way every w25 sibling row
does. CLOSED: the cell now names
`!kernel/logs/w25-fork-exec/**/*.{log,txt}` with a
correction tag.

## Defect-pin status

`defect_n_w25fx_rev2_frk_fail_prefix_collision`,
`defect_m_w25fx_rev4_payload_provenance_mislabeled`, and
`defect_n_w25fx_rev5_tracker_gitignore_missing` flip green
on this branch -- real fixes only, zero edits to the
frozen review pin file. `defect_n_w25fx_rev1_*` and
`defect_n_w25fx_rev3_*` stay red-by-shape (the caveats
above); their semantic obligations are re-derived by the
corr pins named in each row.

## Gates

- paired pin suite (base `38b43822b` vs this head,
  FAILED-set comm) -- verbatim in
  `kernel/logs/solo-integration/corr-w25-fork-exec.cmd.txt`
- `bash tools/check-abi-freeze.sh` -- tail in sidecar,
  `kernel/logs/corr-w25-fork-exec/abi-freeze.log`
- `cargo build -p vmm_smoke --target x86_64-unknown-none
  --release --features w22-virtio-console` -- tail in
  `kernel/logs/corr-w25-fork-exec/vmm-build.log`
- `gcc -fsyntax-only` + `gcc -static -nostdlib` on both
  persona files -- `kernel/logs/corr-w25-fork-exec/
  gcc-persona.log`
- `rustfmt` on the owned rust files; US-ASCII on all
  authored bytes.
