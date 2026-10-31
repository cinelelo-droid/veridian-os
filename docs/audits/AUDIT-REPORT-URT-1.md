# AUDIT-REPORT-URT-1 — the twenty-second external adversarial audit cycle

**Lane:** `audit/urt-1` (audit-urt-1). Audited tree `e89192b9` on
`hoplite/parion-f1e092d0`. Read-only on `kernel/src`, `user/`, `init/`,
`bootloader/`, `shared/` — this lane adds this report, the host pins
`kernel/tests/r01a-host/src/r_urt_audit1.rs`, the README tally row,
the `| audit-urt-1 |` U-ledger row, and the lane sidecar. Conventions
replicated verbatim from the 39.2/ASSIST/INIT/SHELL/VFS/D3/CAP/LLM/
SCHED/MEM/VIRT/ARCH/BOOT/ULIB/COMP/SYSCALL/TCB/CNODE/IOMMU cycles.

**Verdict:** `findings-filed` — **0c/0M/1m/3n** — F-URT-1-1..4 plus
notes A-URT-1-1..9. Host suite gate
`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml`;
`tools/check-abi-freeze.sh`. TCG-only evidence, never hardware.

## A. Surfaces table

| surface | files | verdict |
|---|---|---|
| `[[tool:verb|args]]` grammar + parse — tag bounds, verb alphabet, arg grammar | `shared/src/assist_toolcall.rs` (whole, 812) | `findings-filed` — F-URT-1-4 sibling-class residue (the armed-length convention exists but a pad-width consumer is unconverted); closed verb alphabet, TOOL_TAG_MAX/INNER_MAX window, first-tag-wins, `write|`-arm pre-split, `parse_u64` checked-arith, split-on-second-space → Prose, `mem_name_ok` slug fence, `resolve_ns` `tmp:`/`blk:` routing, `tool_turn_within_prompt` consumed by conformance — verified conformant |
| toolcall exec surface — every `exec_*` arm: read arms, the one write arm, client-executed door machinery, pull-leg census | `userland_rt/src/toolcall.rs` (whole, 2134) | `findings-filed` — F-URT-1-3 (the WRITE-reply's `d3_vfs_err_code` decode unguarded under `fs_is_err` — the a-d3-corr `err_code_or_io` shape sits 20 lines away, unconverted), F-URT-1-4 (`assist_turn` sinks/captures the tail word whole — TOKEN's byte length bounds termination, not the capture extent); every pull leg armed-or-can't-know (exec_cat `armed.div_ceil(8)`, read_window `(win).div_ceil(8)`/`usize::MAX`, ls_rows/ls_drain/mem_drain can't-know row-boundary Ambiguous→`+? more`/refused, exec_ps `count*6`, exec_stat `STAT_WORDS`, mem_collect `cap.div_ceil(8)`), mem census-before-create with MEM_FILES_MAX, TOOL_BUDGET bind at the loop — verified conformant |
| shell verbs + dispatch — U13..U19 wave (cp/mv/grep/find/sort/uniq/du/df/mkdir/rmdir/touch/head/tail/wc/echo/redirects/chaining), dispatch table, line discipline | `shell/src/main.rs` (whole, 5641) | `findings-filed` — F-URT-1-1 (`cmd_head`/`cmd_wc` accept `vfs_read_bulk`'s folded short-`Ok` — the only two of seven call sites without `n < want → io`; a sentinel-shaped content word or a lapsed NEXT silently holes bytes mid-file where grep/cp/sort/uniq/diff/cmp/cut/sed/tr/file all refuse typed), F-URT-1-2 (`/`-in-name grammar divergence — `u14_parent_check` covers mkdir/touch/rmdir/echo>/sed while write/append/rm/cp/mv carry the same byte verbatim → `tmp:a/b` creatable but un-touchable by half the write surface); R-U-4 containment on every mutating verb, `n < want → io` at the other five legs, LINE_CAP, CHAIN_MAX, `;`/`&&`/`||` semantics, `#`-comment + quote mechanics — verified conformant |
| userland_rt core — pull_bounded machinery, door plumbing, RecvOutput/copyout, error propagation | `userland_rt/src/lib.rs` (whole, 677) | conformant-with-notes — `pull_bounded`'s Sentinel/Ambiguous/Lapsed classification verified against the four-exact provider alphabet; `vfs_read_bulk`'s `Ambiguous|Lapsed → Ok(got*8)` fold is documented and caller-rechecked everywhere but F-1's two sites (A-URT-1-1); `call_deadline_us` zeroes `out.badge`/`out.sender_tid` — SYS_CALL replies carry no provenance on this wire (A-URT-1-2); `flen - pos` underflow arm is typed-refusal-bounded (A-URT-1-5) |
| registry client calls — `lookup_service`/`register_service`, ServiceName encode, cap deposit decode | `userland_rt/src/lib.rs` (`:627-677`), `libveridian/src/types.rs` (whole, 183), `libveridian/src/ipc.rs` (whole, 137) | conformant — `lookup_service` retries bounded, requires `words[0]==0 && extra_caps>0`, returns the deposited slot; `register_service` deposits `cap_transfer[0]` with rights/badge construction-side metadata that never reaches the peer (a-ulib-corr F-ULIB-1-8); ServiceName::from_str's ≤32 assert is unreachable — every caller bounds ≤32 first (LOOKUP's parse-level bound, the `name.len() > 32` exec gates, SPAWN_MAX_NAME_BYTES=28) |
| user/* binaries — the ask tool-loop driver + side buffers | `user/ask/src/main.rs` (whole, 501), `user/bulkread/src/main.rs` (whole, 504) | conformant — const-provenance buffers (`ASSIST_MAX_OUT_BYTES`, `TOOL_RESULT_MAX`, `TOOL_CALL_MAX`, `ASSIST_MAX_PROMPT_BYTES`), Utf8Sink word-boundary reassembly honest, scripted-emitter legs drive production parse→exec→splice→pull verbatim |

## B. Surface dispositions

### `[[tool:]]` grammar — findings-filed

The grammar is a bounded two-window scan: `find_tag`
(assist_toolcall.rs:317-329) locates `[[tool:` then requires `]]`
inside `TOOL_TAG_MAX` (96) of the inner start — an unclosed or
distant close is Prose, never a partial call. `parse_inner`
(:332-447) refuses non-UTF-8, splits verb from a single-token arg
(a second space → Prose), then dispatches a CLOSED verb alphabet —
every unknown verb is Prose, never a call. The `write|` arm parses
before the single-token rule so `<text>` carries spaces verbatim;
an empty name is Prose. `lookup`'s arg carries the ≤32 ServiceName
bound at parse level; `status`'s `parse_u64` is checked-arith only.
No malformed input can produce a call — every hostile shape is
inert text (`fuzz the grammar` axis: unclosed → Prose, oversized →
window-miss → Prose, `|` inside a non-write verb → arg is verbatim
text, nested `[[tool:` in args → a path arg that refuses typed at
exec). F-URT-1-4's pad-width sink on the armed pull is the one
consumer-side residue — the armed-length convention exists, one
site reads past it.

### toolcall exec surface — findings-filed

Every pull leg in the file is armed-length bounded or explicitly
can't-know-typed: `exec_cat` learns flen via SEEK_END and pulls
`armed.div_ceil(8)` (`Done` ⟹ `got ≥ want` — all armed bytes
delivered; `Ambiguous`/`Overrun` → `refused wire-ambiguity`), the
can't-know fallback drains to the first sentinel and re-SEEKs for
the `+N more` marker; `read_window` arms `(win).div_ceil(8)` with a
`usize::MAX` leading-edge fallback; `ls_rows`/`ls_drain`/`mem_drain`
run can't-know pulls where a row-boundary terminator is the
documented `+? more` ambiguity and a MID-row sentinel is a proven
collision (`Err(0)` — armed windows are 6-word multiples); `exec_ps`
arms `count * SPAWN_ROW_WORDS` exactly; `exec_stat` arms
`STAT_WORDS`; `mem_collect` arms `cap.div_ceil(8)` per mem file.
`exec_write` fences the whole mutation surface behind
`mem_name_ok`'s slug grammar, `TOOL_WRITE_TEXT_MAX`, and the
same-epoch census before CREATE (`!exists && mem >= MEM_FILES_MAX`
→ `mem-bound`) — nothing reaches outside `assist_mem_*` on the
caller's own tmpfs door. `tool_loop` binds `calls >= TOOL_BUDGET`
before each exec and refuses the overflow typed. F-URT-1-3 is the
a-d3-corr conversion's single missed site — the WRITE reply decodes
`d3_vfs_err_code` under `fs_is_err` (which also catches
u64::MAX/u64::MAX-1 lapses) instead of the file's own
`err_code_or_io` helper minted for exactly this shape.

### shell verbs + dispatch — findings-filed

Every `vfs_read_bulk` call site was censused — seven consumer legs,
five carry the `n < want → io` recheck the shared fold's contract
demands: `fs_copy` (:1546, plus dst-delete on Err), `cmd_grep`
(:1884), `scan_lines` (:2904 — sort/uniq), `u17_read_bytes`
(:4410 — tr/file/cmp/stage), `u17_scan_lines` (:4445 — diff/cut/
sed). `cmd_head` (:2311-2343) and `cmd_wc` (:2460-2484) take
`Ok(n)` wholesale — `real = min(n, flen - consumed)` and continue
— the two unconverted sites (F-URT-1-1). Mutation containment is
uniform: `u14_write_gate` refuses bare/`blk:` names (`bare names
are read-path`), `resolve_ns` routes `tmp:`→tmpfs only, and every
mutating verb (write/append/rm/cp/mv-dst/mkdir/touch/rmdir/echo>/
echo>>/sed) funnels through it — no path reaches outside the tmpfs
namespace (`..`/`/` are literal bytes on the flat wire — the
parent-check grammar is the client-side simulation F-2 diverges
on). The dispatch table's chaining is bounded (`CHAIN_MAX=8`,
`;`/`&&`/`||` connectors with `$?`-free status threading — there is
no expansion machinery anywhere; `$x` echoes literally), quotes and
`#`-comments strip before segment split, and `LINE_CAP=128` bounds
the editor. F-URT-1-2's `/`-grammar split is the one divergence:
the `u14_parent_check` simulation covers five verbs while five
siblings carry the byte verbatim to the provider.

### userland_rt core — conformant-with-notes

`pull_bounded`/`d3_pull_bounded` classify every reply word —
`Data`/`Sentinel` (bare `D3_OP_DONE`/`D3_OP_ERR` — the
four-exact provider leg's representable class; a
sentinel-shaped staged word is the documented ambiguity)/
`Lapsed` (the kernel's `SYS_ERR_MSI_KIND_ABSENT..=u64::MAX` band,
a-d3-corr/F-D3-A-2 widened) — and the verdict map is total:
`Done{got,tail}` only at `got >= want`, `Ambiguous{got,word}`
inside, `Overrun` past, `Lapsed` on the error band.
`vfs_read_bulk`'s fold is the documented contract:
`Done`+`DONE` → full, `Done`+`ERR` → typed code, `Done`+other →
IO fault, `Ambiguous`/`Lapsed` → `Ok(got*8)` — the honest short
count the caller MUST recheck (`n < want`), `Overrun` → IO fault.
The fold's Lapsed arm is one doc line short of its Ambiguous
justification (A-URT-1-1) and `call_deadline_us` zeroes
`out.badge`/`out.sender_tid` post-copyout — SYS_CALL replies carry
no provenance on this wire, so the client decode is honest about
what the kernel delivered (A-URT-1-2).

### registry client calls — conformant

`lookup_service` (lib.rs:627-645) is retry-bounded
(`LOOKUP_RETRIES`/`retries` parameter), demands
`words[0]==0 && extra_caps_count > 0`, and returns
`out.cap_slots[0]` — the deposited door cap — or `u64::MAX` on
exhaustion. `register_service` deposits `cap_transfer[0]` with
`rights: CapRights::ALL, badge: 0` — construction-side metadata
that never reaches the peer (a-ulib-corr's F-ULIB-1-8 comment at
types.rs:115-123). `ServiceName::from_str`'s `assert!(s.len() <= 32)`
is unreachable through any audited caller — the toolcall parse
bounds `lookup` args at ≤32, every exec site checks
`name.len() > 32 || name.is_empty()` → `malformed` first, and
pm-side names cap at SPAWN_MAX_NAME_BYTES=28 < 32.

### user/* binaries — conformant

`user/ask` runs the production parse→exec→splice→pull machinery on
const-provenance buffers (`ASSIST_MAX_OUT_BYTES`=2048 emit,
`TOOL_RESULT_MAX`=896 result, `TOOL_CALL_MAX`=96 call,
`ASSIST_MAX_PROMPT_BYTES`=1024 turn — the spliced-turn relation
995 ≤ 1024 is conformance-pinned at cases.rs:1268). The Utf8Sink
resembles split UTF-8 sequences across the pull's word boundary
(the "parse and user see the same bytes" claim, m-G3-4, holds on
the ask side too). `user/bulkread` exercises every
`vfs_read_bulk` leg — its `n < want`-style verdicts all land.

## Findings

#### F-URT-1-1 (minor) — `cmd_head`/`cmd_wc` accept `vfs_read_bulk`'s folded short-`Ok` without the `n < want` recheck — a sentinel-shaped content word or a lapsed NEXT silently holes bytes mid-file, where all five sibling legs refuse typed

**surface:** shell bounded-read verbs — `shell/src/main.rs:2311-2343`
(`cmd_head`), `shell/src/main.rs:2460-2484` (`cmd_wc`), the shared
fold at `userland_rt/src/lib.rs:612-614`, the sibling checks at
`:1546`/`:1884`/`:2904`/`:4410`/`:4445`

**stream:** `vfs_read_bulk` → `pull_bounded` → per-word `next_word`
on the caller's own vfs/tmpfs door epoch

**reach:** any `head`/`wc` invocation on a file whose staged window
contains a word equal to bare `D3_OP_DONE` (0x35) or bare
`D3_OP_ERR` (0x37) at a word boundary — craftable on tmpfs (the
write arms pack arbitrary bytes from a scripted spawn; blk: files
are image-authored content) — or on ANY file when a NEXT reply
lapses (the TCG-documented orphan class: the 400ms reply deadline
fires under multi-hop pulls routinely). The window sizes make it a
per-512-B exposure (VFS_READ_WINDOW).

**bound analysis:** `vfs_read_bulk` folds `Ambiguous` and `Lapsed`
into `Ok((got*8).min(buf.len()))` — the honest byte count the
caller MUST recheck (`n < want`). `cmd_head`/`cmd_wc` take
`Ok(n)`, set `real = min(n, flen - consumed)`, scan, and advance
`consumed += real` — then loop a fresh READ_BULK whose fd cursor is
already past the ambiguous word (the provider's pull advanced —
the cursor never resends). The bytes between `got*8` and the
window's declared end are silently skipped: `wc` undercounts
lines/words/bytes (its doc-comment claims "exact while the file
fits the bound … never a silent short count" — the promise this
breaks), `head` drops a mid-file chunk with no marker. The same
input on `grep`/`cp`/`sort`/`uniq`/`diff`/`cmp`/`cut`/`sed`/`tr`/
`file` trips `n < want → io` — a typed refusal — the sibling
convention's comment at :1840 names exactly this shape ("→
`Ok(got*8)`) then trips a real `n < want` anomaly"). The Lapsed
arm is worse than the Ambiguous one: a lapsed NEXT leaves the fd
cursor unknowable (the `PullDrain::Lapsed` doc), yet the fold
presents a clean short read and the loop re-arms on it.

**severity + trigger sketch:** **minor.** `wc tmp:f` on a file
holding `0x35`/`0x37` LE at a word boundary → silent undercount —
`+? more` never fires (the loop ends at `consumed >= flen`, which
the folded reads drive true). `head tmp:f` prints a file missing a
mid-chunk with nothing naming the hole. A TCG-common lapsed NEXT
produces the same shape with no crafted content at all. Bounded to
read-verdict integrity — no write path, no authority moved — but
the verbs claim exactness and the divergence from five sibling
sites is mechanical, not designed.

**owner suggestion:** `if n < n_want { u13_err(con, verb,
D3_VFS_ERR_IO); refused = true; break; }` at both sites — the
fs_copy shape the same file carries five times. Audit lane does
not fix.

#### F-URT-1-2 (nit) — `/`-in-name grammar divergence: `u14_parent_check` refuses `/` in five mutating verbs while five siblings carry it verbatim — `tmp:a/b` is creatable but un-touchable by half the write surface

**surface:** shell name grammar — `shell/src/main.rs:2019-2026`
(`u14_parent_check`), gated callers `:2054`/`:2118`/`:2186`/
`:3769`/`:4088`, ungated `cmd_write` `:1229`, `cmd_append` `:1282`,
`cmd_rm` `:1338`, `cmd_cp` `:1579`, `cmd_mv` `:1662`

**stream:** the client-side name grammar on mutating verbs

**reach:** any `tmp:` name containing `/`.

**bound analysis:** `u14_parent_check` synthesizes `err not-found`
for a `/`-carrying wire name — "a '/'-path names a parent the
wire can't express", the comment's own invariant. But
`cmd_write`/`cmd_append`/`cmd_rm`/`cmd_cp`/`cmd_mv` never call it:
`write tmp:a/b x` CREATEs `a/b` (flat literal — tmpfs accepts any
≤32-B name), `rm tmp:a/b` DELETEs it, `cp tmp:x tmp:a/b` creates
it cross-verb. The result is a name half the write surface refuses
and half happily mints: `echo x > tmp:a/b` is `not-found` while
`write tmp:a/b x` is `ok` on the same flat provider. Containment
is unbroken — `a/b` is tmpfs-scoped either way and `..` is a
literal two-dot file name, never a traversal (the flat wire has
no directories) — the defect is grammar inconsistency: the gate's
stated invariant ("the wire can't express it") is contradicted by
the provider happily storing it via a sibling verb.

**severity + trigger sketch:** **nit.** `write tmp:a/b x` → `ok`;
`echo y > tmp:a/b` → `err not-found`; `mkdir tmp:a/b` → `err
not-found`; `rm tmp:a/b` → removed. A file exists that mkdir
pretends can't and echo won't touch — an inconsistent refusal
surface, no containment consequence.

**owner suggestion:** either drop `u14_parent_check` (the flat
wire carries `/` fine — the honest answer is "no directories") or
run it at the one gate every mutating verb shares
(`u14_write_gate`'s return path). Audit lane does not fix.

#### F-URT-1-3 (nit) — `exec_write`'s WRITE-reply decodes `d3_vfs_err_code` unguarded under `fs_is_err` — a lapsed/garbage write answer splices `refused code=4294967295` where every sibling emits the typed IO class

**surface:** the write arm's reply decode —
`userland_rt/src/toolcall.rs:1263-1268`, the shared helper the
conversion minted at `:1287-1293`, sibling sites `:513-518`/
`:565-570`/`:613-619`/`:432-439`/`:900-907`

**stream:** `D3_VFS_WRITE` reply → typed refusal text spliced into
the `t\n` tool record

**reach:** any `[[tool:write|…]]` whose WRITE reply lapses
(u64::MAX/u64::MAX-1 — inside `fs_is_err`'s band) or returns a
garbage word — the TCG lapse class, no crafted input needed.

**bound analysis:** `fs_is_err` (toolcall.rs:403-405) catches
typed ERR words AND the lapse band (`w == u64::MAX ||
w == u64::MAX - 1`). The a-d3-corr fix (`err_code` only on an
actual ERR reply — `d3_vfs_err_reply` gate) was applied at every
sibling decode in this file — exec_cat ×3, ls_rows, mem_drain,
plus the shared `err_code_or_io` helper minted at :1287 — but the
WRITE loop's `if fs_is_err(r) { let code = d3_vfs_err_code(r) }`
decodes unconditionally: a lapse yields
`d3_vfs_err_code(u64::MAX) = 0xFFFFFFFF` → `refused
code=4294967295` spliced verbatim into the transcript — a code
out of the provider's 1..=12 band where siblings emit the typed
`D3_VFS_ERR_IO` class. Cosmetic in payload (the refusal IS typed,
never silent) but the code lies about its provenance — the
audit-d3-corr report's own miscoded-lapse class, unconverted at
one site.

**severity + trigger sketch:** **nit.** A timed-out WRITE reply
splices `refused code=4294967295` into the `t\n` record — the
model reads a nonsense code, the transcript records it; every
sibling path would splice the IO fault class. The refusal path
itself stays typed — no silent success.

**owner suggestion:** `err_code_or_io(r)` — the helper the file
already carries. Audit lane does not fix.

#### F-URT-1-4 (nit) — `assist_turn`'s armed pull sinks and captures each pulled word whole — TOKEN's byte length bounds termination but not the capture extent, so a non-word-aligned stage leaks ≤7 bytes past `len` as emission content

**surface:** the armed TOKEN pull — `userland_rt/src/toolcall.rs:289-325`
(the `bound`/`pulled` loop), the contract's byte-length rule at
`shared/src/assist_contract.rs:97-105`

**stream:** `ASSIST_OP_NEXT` word → `sink(&b)` + `emit_buf` capture
→ the tool loop's `cur_len = t.captured` scan span

**reach:** every emission whose staged byte length isn't a multiple
of 8 — the common case for model text.

**bound analysis:** `bound = out.staged` is the TOKEN reply's
staged *byte* length; `out.pulled += 8` per word and the loop
breaks at `pulled >= bound` — termination is armed correctly. But
`sink(&b)` and the `emit_buf` copy run on all 8 bytes of every
word including the last: a `len = 5` stage pulls one word, sinks
8 bytes, captures 8 — 3 bytes past the staged content land as
emission text (stage-buffer residue — zeros or the previous
turn's tail — printed verbatim to the console and scanned by the
tool loop). Every sibling armed leg trims to the declared length
(`mem_collect`'s `(got*8).min(cap)`, `read_window`'s
`(g*8).min(win)`, `exec_cat`'s `armed.min(out.len())` — the
"tail word's pad never counts" comment at :1063 names the
convention this site misses). The consequence is bounded: pad ≤7
bytes can't form a `[[tool:` tag (the shortest is 11), so no
ghost-parse; the sink prints ≤7 stale bytes and `t.captured`
includes them.

**severity + trigger sketch:** **nit.** A 5-byte model answer
prints 8 bytes — 3 stale/zero tail bytes land in the console
stream and in the capture the tool loop scans. Self-inflicted
(the stale bytes are the same session's prior content), no
authority moved, but the wire's own byte-length bound is
carried and ignored at the only site that needed it for capture.

**owner suggestion:** sink/capture `min(8, bound - pulled)` bytes
per word — the same arm, trimmed at the byte edge the contract
already declares. Audit lane does not fix.

## Notes (A-URT-1)

- **A-URT-1-1 (n)** — `vfs_read_bulk` folds `Lapsed` into the same
  `Ok(got*8)` as `Ambiguous` (lib.rs:612-614): the doc-comment
  justifies the Ambiguous arm ("a shorter arm lands Ambiguous here
  as a short Ok — the honest byte count") but a Lapsed NEXT means
  the fd cursor is unknowable per `PullDrain::Lapsed`'s own doc —
  folding it to a clean short read is defensible only under the
  caller-recheck convention, which is exactly what F-1's two sites
  skip. Type the fold or recheck the callers — currently
  convention-carried, not typed.
- **A-URT-1-2 (n)** — `call_deadline_us` zeroes `out.badge` and
  `out.sender_tid` post-copyout (lib.rs:310-311): SYS_CALL replies
  carry no provenance on this wire (SYS_REPLY_RECV's reply is
  word0+words only), so the zeroing is honest — but it means the
  CLIENT side can never verify which door answered a reply;
  `lookup_service` accepts `words[0]==0 && extra_caps>0` on the
  caller's own ep (bounded — forging requires the caller's own
  endpoint write rights).
- **A-URT-1-3 (n)** — `fs_stat_typed`/`fs_stat_pair`
  (shell/src/main.rs:1448-1469, :3222-3243) check `fs_is_err(len)`
  but return the `ty` NEXT word unchecked — a sentinel/lapse-shaped
  type word flows to callers as valid type (compares ≠
  `D3_VFS_TYPE_DIR` → treated as file; the is-dir gate bypasses
  only on the lapse shape).
- **A-URT-1-4 (n)** — `cmd_tail`'s 1-byte probe
  (shell/src/main.rs:2656-2665) takes `Ok(_)` unchecked — an
  `Ok(0)` fold decides `skip_first` on `probe[0] != '\n'` — the
  `-? earlier` coverage-cut marker already bounds the consequence.
- **A-URT-1-5 (n)** — `flen - pos`/`flen - consumed` in
  `vfs_cat_body`/`read_window`/the bounded loops underflows if the
  file is concurrently truncated between SEEK_END and the read —
  a wrapped `pos` arms a huge READ_BULK whose sentinel/typed-
  refusal arms catch it (bounded; no second writer exists on the
  flat fabric today — latent).
- **A-URT-1-6 (n)** — `shared/src/d3_contract.rs` `D3_BULK_MAX`
  comment claims "16 KiB" against the `4096` const — stale doc,
  no code consequence.
- **A-URT-1-7 (n)** — every `usize::MAX` can't-know pull leg
  (ls_rows, ls_drain, mem_drain, exec_cat's fallback,
  read_window's leading fallback, exec_ps's `count*6` armed-total
  trust) is provider-termination-bounded: each NEXT is
  deadline-armed (a dead pull can't hang the caller — each call
  returns by `IPC_REPLY_TIMEOUT_US`), but a talkative
  never-terminating provider holds the drain arbitrarily. The
  recorded `+? more`/`wire-ambiguity` shapes cover the verdicts.
- **A-URT-1-8 (n)** — absent surface named for the record: no
  variable expansion machinery exists in the shell at this head —
  `$x`/`$?`/`${x}` echo literally, no `let`/`export`/`env` verbs,
  and HELP_TEXT names none. The commissioned expansion-order axis
  resolves to comment-strip → `;`/`&&`/`||` segment split →
  dispatch token split (dispatch_line :4228-4319); the editor
  admits only 0x20..0x7e + backspace (no `\n`/NUL injection
  surface). `LINE_CAP=128` drops further input silently.
- **A-URT-1-9 (n)** — `mem_collect`'s `MEM_SKIP`/`MEM_FAIL` log
  prints decode `d3_vfs_err_code` unguarded at :1045/:1055/:1093
  and `u64::MAX` at :1029 — the same unconverted class as F-3 but
  marker-log only (never spliced into the tool record).

## C. Coverage matrix

| commissioned surface | probed | outcome |
|---|---|---|
| `[[tool:verb|args]]` grammar — unclosed, nested, `|` in payload, empty verb/args, verb-not-in-alphabet, oversized args | `find_tag`/`parse_inner`/`split_verb_arg`/`find_ns`/`parse_u64` walked against every malformed class | conformant — every malformed input is Prose (inert text) or a typed exec refusal (`malformed`=1), never silent-ok, never panic, never unbounded; `write|`'s pipe grammar is the only multi-field and its name grammar fences at exec |
| Bound census — every `TOOL_*`/named bound enforced at the site it guards | all 20+ bounds traced to consumers | conformant — none declared-but-unconsulted: TOOL_TAG_MAX/INNER→find_tag, TOOL_BUDGET→tool_loop:2069, TOOL_RESULT_MAX→res_buf, TOOL_CALL_MAX→call_buf, TOOL_ROW_MAX→row arms + emit_more_rows, TOOL_WRITE_*→exec_write, MEM_FILES_MAX→exec_write:1218, MEM_INJECT_*→mem_collect/compose_prompt, TOOL_WIN_MAX→verb bufs, TOOL_HEAD_LINES→exec_head/tail, LINE_CAP/VFS_NAME_CAP/VFS_READ_WINDOW/HEAD/WC/TAIL_MAX_BYTES/CHAIN_MAX/GREP_*/COPY_MAX_BYTES→shell verbs; `tool_turn_within_prompt` consumed by conformance |
| Pull-leg totality — every READ_BULK/pull/SEEK leg armed-length bounded | census of every NEXT/pull site in toolcall.rs + shell + lib.rs | F-URT-1-1 — two unconverted `vfs_read_bulk` consumers (head/wc accept the folded short-Ok); every OTHER leg armed or can't-know-typed: exec_cat/read_window/mem_collect/exec_ps/exec_stat armed; ls_*/mem_drain/assist_turn-lapsed can't-know-typed |
| Mutation containment R-U-4 — writes land on tmpfs only | every mutating arm traced: toolcall write, shell write/append/rm/cp/mv/mkdir/touch/rmdir/echo>/echo>>/sed | conformant — exec_write binds literal "tmpfs" + `mem_name_ok` slug fence; shell verbs funnel `u14_write_gate` (bare→typed refusal, `blk:`→provider `read-only`); `..`/`/` are literal flat-wire bytes (no traversal exists); F-URT-1-2 names the residual grammar split |
| Authority — client-executed arms under CALLER's doors | `vfs_bind`/`pm_bind`/`exec_lookup` provenance traced | conformant — every arm binds via `lookup_service(REG, svc)` on the caller's own registry slot → the deposited ep is the caller's own cap; no arm mints wider rights (the write arm carries CREATE+WRITE on the caller's own tmpfs epoch); exec_lookup revokes the probed cap immediately |
| Divergence — shell vs toolcall same-ops | cat/ls/grep/find/df/file/wc/head/tail/stat paired | F-URT-1-1 (shell head/wc unconverted where toolcall's read_window carries honest `got`/`more_file`), F-URT-1-3 (toolcall's one unconverted decode where shell's u13_err is uniform), notes: toolcall's single 4096-B window vs shell's 512-B loop on the ro provider (deadline-fitting), exec_stat's `?`-per-word lapse render vs fs_stat_typed's unchecked `ty`, both `df` arms hardcode `/8`/`/65536` independently (truthful today vs TMPFS consts — drift hazard) |
| Recount + doc truth | mechanical recount `find|wc -l`, lexical `unsafe fn`/`unsafe {`/`unsafe impl`, `asm!` lines | 248 files / 145,847 LoC / 564 unsafe / 133 asm! — matches the expected cell exactly; `tmpfs` df geometry re-derived truthful (TMPFS_MAX_FILES=8, ARENA=65536); `D3_BULK_MAX=4096` vs the stale "16 KiB" comment (A-URT-1-6) |

## E. Findings summary

| id | severity | one-line |
|---|---|---|
| F-URT-1-1 | m | `cmd_head`/`cmd_wc` accept `vfs_read_bulk`'s folded short-`Ok` — no `n < want` recheck → sentinel-shaped content word or lapsed NEXT silently holes bytes mid-file; 5 sibling legs refuse `io` |
| F-URT-1-2 | n | `/`-in-name grammar divergence — `u14_parent_check` gates mkdir/touch/rmdir/echo>/sed while write/append/rm/cp/mv carry `/` verbatim → `tmp:a/b` creatable-but-half-maintainable |
| F-URT-1-3 | n | `exec_write`'s WRITE reply decodes `d3_vfs_err_code` under `fs_is_err` unguarded — lapse splices `refused code=4294967295` (out-of-band) vs siblings' typed IO |
| F-URT-1-4 | n | `assist_turn` sinks/captures whole words — TOKEN's byte len bounds termination not capture → ≤7 stage-pad bytes land as emission content on every non-8-aligned stage |
| A-URT-1-1 | n | `vfs_read_bulk` folds `Lapsed` like `Ambiguous` → `Ok(got*8)` — doc justifies Ambiguous only; lapsed ⇒ unknowable cursor — convention-carried, not typed |
| A-URT-1-2 | n | `call_deadline_us` zeroes badge/sender_tid — CALL replies carry no provenance; client can't verify the answering door (bounded — needs caller's own ep to forge) |
| A-URT-1-3 | n | `fs_stat_typed`/`fs_stat_pair` check `len` only — unchecked `ty` word passes sentinel/lapse shapes as valid type |
| A-URT-1-4 | n | `cmd_tail`'s 1-B probe takes `Ok(_)` unchecked — `Ok(0)` fold decides `skip_first` (marker-bounded consequence) |
| A-URT-1-5 | n | `flen - pos` underflow on concurrent truncate → huge armed window → typed-refusal arms catch it (latent — no second writer on the flat fabric) |
| A-URT-1-6 | n | `D3_BULK_MAX` comment says "16 KiB" vs const 4096 — stale doc |
| A-URT-1-7 | n | `usize::MAX` can't-know legs + `exec_ps`'s `count*6` are provider-termination-bounded — deadline-armed per NEXT (can't hang) but provider-honesty-bound (can hold the drain) |
| A-URT-1-8 | n | no var-expansion machinery exists at this head — `$x`/`$?`/`${x}` echo literally; expansion-order axis resolves to comment-strip → connector split → token split |
| A-URT-1-9 | n | `mem_collect` MEM_SKIP/MEM_FAIL logs decode `d3_vfs_err_code` unguarded (×3) + `u64::MAX` — F-3's class at marker-log only |

## F. Context register

- Prior fixes verified in place, not re-reported: A-G1-1's
  armed-length pull discipline is installed at every pull leg
  (exec_cat's SEEK_END-armed arm is the template — `Done` ⟹
  `got ≥ want` ⟹ all armed bytes delivered, the "ignores got"
  shape re-derived safe and dropped); the `+? more` can't-know
  marker and the `refused wire-ambiguity` typed class carried
  verbatim (m-G3-3, A-G1-1); `n-G3-2`'s bound-layering holds
  (parse refuses grammar-owned shapes, exec refuses
  provider-owned); a-d3-corr's `err_code`-only-on-actual-ERR
  applied at 8 of 9 sites (F-3 names the ninth); the
  F-ULIB-1-8 cap_transfer metadata reading verified
  (rights/badge are construction-side, never reach the peer);
  the M-G4-1 mem-census can't-know arm verified (sentinel-shaped
  dirent word0 = can't-know close, mid-row = proven collision
  refusal — the MEM_FILES_MAX gate can't read a silent
  undercount).
- The G11..G16 waves' doc-truth holds: TOOL_BUDGET=4 binds at the
  loop, `tool_turn_within_prompt()`'s 995 ≤ 1024 relation is
  conformance-pinned (cases.rs:1268 — not a dead declaration),
  `assist_mem_*` files cap at MEM_FILES_MAX=2 under tmpfs's own
  8-file bound.
- Threat posture: the commissioned adversary is the emitted tag
  stream plus file content — a hostile model emission can mint
  any `[[tool:…]]` string (closed alphabet — the verbs the caller
  could already run), file bytes are attacker-chosen (the
  sentinel-without-armed-length class's content arm), and every
  door answer on TCG can lapse the 400 ms reply deadline. F-1 is
  reachable in exactly that posture (craftable file + lapse),
  F-3/F-4 on lapse/non-aligned replies alone.
- Boundary note: TCG-only evidence; the shell's user-facing text
  is COM1-transcript evidence — every finding names its reach.
  The `+? more`/typed-refusal shapes are the wire's own honesty
  vocabulary, not defects.

## G. Gaps

- **No fuzz harness drives the shell verbs on crafted file
  content** — the F-1 trigger (a staged `0x35`/`0x37` LE word
  inside a file) is source-derived; a scripted spawn that
  `write`s sentinel-shaped bytes then `wc`/`head`s them would pin
  it end-to-end on TCG. The existing runners don't craft
  sentinel-content files.
- **Provider-honesty bounds are out of adversary scope** — the
  can't-know legs and `exec_ps`'s count-arm trust a cooperative
  provider; a hostile vfs/tmpfs is outside this fabric's threat
  model (the providers are trusted components). A-7 names the
  bound shape for the record.
- **The prompt-stream's provenance is the model's own** —
  `[[tool:…]]` tags ride model emissions; the client-executed
  design means a hostile model CAN drive the verb set, but every
  verb is one the caller already owns (the axis-5 authority arm
  verifies no widening).
- **`fs_stat_typed`'s `ty` arm is TCG-unreachable on the flat
  providers** — STAT always reports `D3_VFS_TYPE_FILE`; the
  unchecked-`ty` note (A-3) is pin-verified structurally like the
  U14 row's `is-dir` legs.

## H. Recommendations

1. `if n < n_want { …io }` at `cmd_head`/`cmd_wc` — the fs_copy
   arm the same file carries five times. (F-URT-1-1)
2. Fold `u14_parent_check` into `u14_write_gate` (one gate for all
   nine mutating verbs) or drop it — the flat wire carries `/`
   fine. (F-URT-1-2)
3. `err_code_or_io(r)` at the exec_write WRITE reply — the file's
   own helper, minted for this class. (F-URT-1-3; the
   `mem_collect` marker logs are the same shape at A-9)
4. Sink/capture `min(8, bound - pulled)` per word in
   `assist_turn` — trim the tail word at the declared byte edge.
   (F-URT-1-4)
5. Recheck or type `vfs_read_bulk`'s `Lapsed` fold — either
   `n < want` everywhere it lands (F-1 closes the two delinquent
   sites) or a distinct `Err(io)` on the lapsed arm so the
   unknowable-cursor shape can't present as a clean short read.
   (A-URT-1-1)
6. `fs_is_err(ty)` next to `fs_is_err(len)` in the STAT twins, or
   document `ty ∈ {FILE, DIR}` is provider-trusted. (A-URT-1-3)
7. Fix the `D3_BULK_MAX` comment to `4 KiB`. (A-URT-1-6)

## I. Verdict command summary

    cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml
    tools/check-abi-freeze.sh

Results recorded verbatim in `kernel/logs/solo-integration/audit-urt-1.cmd.txt`.
TCG-only evidence; never claim hardware.
