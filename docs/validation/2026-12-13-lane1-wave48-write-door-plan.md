# Lane 1 wave48 prep — write-door implementation plan

Design only. No code changed. Base: `orch47/lane1` at `cce85c3c1`
(wave47 freeze). Source spec: wave45 next-door spec (a)–(f) in
`kernel/tests/r01a-host/src/lane8_wave45_shell_pins.rs` header.
Status of everything below: **planned, not implemented, not BOOTED.**
Guest behaviour remains code-proven at best until a real boot.

## 1. What exists today (evidence)

- **Server dispatch is ready and unfed.** `serve_wire_request`
  (`crates/veridian-vfs-core/src/wire_transport.rs`, Write arm)
  refuses `aux0 > WIRE_DATA_MAX_LEN` (4096) with `FileTooLarge`,
  requires `write_data == Some(d)` with `d.len() == aux0`
  (`None` accepted only when `aux0 == 0`, else
  `InvalidMessageSize`), reconstructs the typed `WriteRequest`,
  calls `handle_write`, replies frame-only with a u64 bytes
  payload (`serve_finish(..., data_len = 0)`). **Nothing
  server-side in `serve_wire_request` needs to change.**
- **Send door has no data leg (spec c missing).**
  `shell_vfs_try_send` (`init/src/main.rs:5185`) frames one
  `WireRequest` only: `aux1: 0`, path bytes only, zero
  `encode_data` calls, frames sent via `shell_vfs_send_frame`
  to `SHELL_VFS_ENDPOINT_SLOT` with label `SHELL_VFS_REQUEST_ID`
  (constant 1). Call census in `execute_command`: 4
  (ls ReadDir, cat Open/Read/Close).
- **Server receive leg passes no write data (spec d missing).**
  `vfs_server_serve_one` (`init/src/main.rs:2211`) reassembles
  ≤ `VFS_SERVER_MAX_FRAMES` (130) request frames, decodes, stages
  only Read into `VFS_SERVER_DATA_BUF` (non-Read gets zero-length
  `no_data`), and calls `serve_wire_request(srv, &dec, None,
  data_out, reply_buf)` unconditionally. A Write with `aux0 > 0`
  is therefore refused `InvalidMessageSize` pre-dispatch today;
  `aux0 == 0` writes nothing. Read trailer leg (wave40) is the
  mirror pattern: after reply frames, one `encode_data` trailer
  to the reply endpoint, same request-id label, only on Ok.
- **Reply door needs no trailer drain for Write (spec e).**
  `shell_vfs_try_recv` drains reply frames, then a trailer only
  for successful Read. Write replies are frame-only. **But** the
  `Decoded` outcome does not surface the u64 bytes payload for
  Write: it carries `result_code`, `entry_name*`, `data_len`
  (Read trailer), `open_handle` (Open). Spec (f) requires
  comparing bytes-written payload, so the outcome must grow a
  field (see §4).
- **Shell surface:** verbs help/echo/mem/ps/cap/ls/cat only;
  `parse_ls`/`parse_cat` + `check_path` (rejects bytes < 0x20,
  mirroring server `normalize_inner`) in
  `init/src/shell_filecmds.rs`; host orchestration
  `run_ls`/`run_cat` over `LsBackend`/`CatBackend`, bounded by
  `LS_MAX_ENTRIES`/`CAT_MAX_READS` = 2048. Line cap
  `LINE_MAX = 128` (`shell_lineedit.rs`), so one typed line can
  carry at most ~110 payload bytes — always one wire chunk.
- **OpenFlags** (`crates/veridian-vfs-core/src/types.rs`):
  `RDONLY 0x0001`, `WRONLY 0x0002`, `CREATE 0x0004`,
  `TRUNC 0x0010`, `APPEND 0x0020` all exist.
- **Queue transport is the reference client/server pair:**
  `data_round_trip` in `wire_transport.rs` encodes, round-trips
  frames, `decode_data`s and verifies exact bytes before
  dispatch; Lane 2 wave47 pinned malformed-frame refusal,
  trailer/aux0 mismatch both directions, and recovery with no
  desync at that layer. The guest legs must mirror it.

## 2. Verb syntax (decision D1)

Recommended: **`write <path> <text...>`**

- `parse_write(line) -> Result<(&[u8] path, &[u8] text),
  FileCmdError>` in `shell_filecmds.rs`. Unlike `split_args`
  (max 2 tokens, `Usage` on a third), write needs: verb, path
  token, then the **verbatim remainder** after the single space
  following the path (echo-payload precedent: interior/trailing
  spaces are payload; line editor already strips leading spaces
  and, except for `echo `, trailing spaces — see D2).
- `write` alone → `MissingPath`; `write <path>` with no text →
  **`Usage`** (decision D3, architect ruling per Lane 2
  §11.6: empty write = `Usage`, never a legal zero-byte
  write — an accidental truncate must be impossible; empty
  file creation waits for a `touch` verb or `--` convention).
  Nothing is opened, truncated or sent on this path.
- `check_path` applied to path exactly as ls/cat (control bytes
  → `InvalidPath`, distinct line, never sent).
- Text bytes: typed line only, so no NUL/control except what
  the line editor admits; payload is sent verbatim, never
  display-sanitized (file data, like cat output).
- Help: `HELP_WRITE` constant beside `HELP_LS`/`HELP_CAT`,
  e.g. `  write <path> <text>  Write text to file (VFS conditional)\r\n`,
  emitted in help arm via `.len()` like the other two.
  Usage line `usage_write()`: `Usage: write <path> <text>\r\n`;
  `write_error` Usage/MissingPath arms must learn `b"write"`
  (today Usage defaults to ls for any non-cat cmd — that
  default becomes a bug the moment a third verb exists; make
  the match exhaustive per verb).

Decisions to flag for integrator/product:
- **D1** verb name/syntax: `write` vs `echo > path` redirection
  vs `put`. Recommendation `write`; redirection parsing in a
  128-byte line editor with verbatim echo payload is a trap.
- **D2** trailing spaces in text: line editor strips trailing
  spaces except on `echo ` lines (wave47). Either extend the
  exception to `write ` lines (payload verbatim, consistent)
  or accept stripped payload. Recommendation: extend
  exception, pin it; surprise data loss is worse.
- **D3** empty text = `Usage` (above; architect ruling,
  Lane 2 §11.6 — supersedes this plan's earlier legal
  zero-byte-write recommendation).
- **D4** Open flags: `WRONLY|CREATE|TRUNC` (replace file,
  create if missing — least surprising for a shell write verb)
  vs `WRONLY|CREATE|APPEND` vs `WRONLY` alone (fail if
  missing). Recommendation `WRONLY|CREATE|TRUNC` for v1;
  append can be a later `append` verb or flag. This is the
  spec (b) product choice, still open.
- **D5** success output: silent (Unix-like) vs `wrote N bytes`.
  Recommendation: silent on full success; conditional/error
  lines otherwise. Silence must mean Decoded-ok **and**
  bytes payload == text len (spec f).

## 3. Spec (a) host layer — `shell_filecmds.rs`

Mirror ls/cat exactly:

- `WriteBackend` trait: `open_write(path)`, `write_chunk(&[u8])
  -> Result<usize, FileCmdError>`, `close()`.
- `run_write<B: WriteBackend>(backend, path, text, emit)`:
  open, write in `WRITE_CHUNK` slices (recommend reuse
  `CAT_CHUNK = 128` or a named alias; guest line ≤128 so one
  chunk in practice, host mirror must still loop for tests),
  bounded by a new `WRITE_MAX_CHUNKS = 2048` analogue of
  `CAT_MAX_READS` (dishonest backend returning short writes
  forever must terminate; zero-progress write → `Io` error,
  never spin). Always close, including on error (run_cat
  precedent). Short write reported by backend: continue with
  remainder or fail — decision D6, recommendation continue
  until bound, total must equal text len else `Io`.
- No emit on success (D5); errors returned typed for
  `write_error(&mut emit, b"write", shown, e)`.
- Host tests bind `WriteBackend` to real `VfsClient` over
  in-process mock FS (existing `shell_filecmds_vfs_tests.rs`
  pattern): write-then-cat roundtrip, overwrite truncates,
  create missing, write to directory → `IsDirectory`,
  missing parent → `NotFound`, dishonest always-short backend
  terminates at bound, zero-progress backend errors.

## 4. Spec (c) send-door data leg — exact change

In `init/src/main.rs`, extend the send door without breaking
the four existing call shapes' semantics:

- Preferred shape: new `shell_vfs_try_send_data(opcode, path,
  handle, aux0, data: &[u8])` or add `data: Option<&[u8]>`
  parameter to `shell_vfs_try_send`. **Census cost differs:**
  a new function keeps existing literal call pins intact and
  adds naming/paren census +1 definition; a new parameter
  rewrites all 4 call literals and every pin quoting them
  (wave42/43/44/45/46 + serial fixtures). Recommendation:
  **new function**, with `shell_vfs_try_send` delegating to it
  with `None` (single framing implementation, no drift), or
  keep both bodies minimal-shared via a private framer.
- Behaviour: frame `WireRequest` exactly as today
  (`aux0 = data.len()`, empty path for Write, handle from
  Open, `aux1: 0`, request id label unchanged), send request
  frames; **then immediately** `encode_data` the payload into
  a trailer buffer and send its frames to the same
  `SHELL_VFS_ENDPOINT_SLOT` with same label, before any reply
  receive. Rendezvous IPC makes ordering deterministic: server
  receives request frames, then trailer frames, then replies.
- Bounds checked **before first frame sent**: `data.len() >
  WIRE_DATA_MAX_LEN` → `EncodeFailed`, nothing sent (never
  strand a request whose trailer cannot follow). Trailer
  buffer: reuse `SHELL_VFS_TRAILER_BUF` (8256 B,
  `WIRE_DATA_BUF_BYTES`) — shell task only, currently used
  only on Read receive; send and receive legs never overlap
  in one exchange. Document shared use, or add a dedicated
  static if census/clarity prefers (decision D7, recommend
  reuse with comment).
- Partial-send failure mid-trailer → `Unavailable`; the
  server side must tolerate a truncated trailer without
  wedging (see §5 failure table). No retry in v1.
- `aux0 == 0` never arises from the shell verb: empty text
  is refused as `Usage` at parse time (D3), before any Open
  or frame is sent, so no zero-byte Write reaches the door.
  Serve's `None if want == 0` acceptance stays as defence in
  depth for other/future clients; pin that the shell arm
  cannot emit it.

Reply outcome change (spec e/f): add `bytes_written: u64`
(or reuse `data_len` — **not recommended**, it means Read
trailer length; overloading invites the exact confusion spec
(f) warns about) to `ShellVfsRecvOutcome::Decoded`, parsed
only for successful Write replies from the 8-byte LE payload,
fail-closed `DecodeFailed` on short payload (Open-handle
precedent). All existing `Decoded { .. }` destructures use
`..` or named fields — check each; ls arm names every field
and must add the new one.

## 5. Spec (d) server receive leg — exact change

In `vfs_server_serve_one`, after `decode_request` and before
`serve_wire_request`:

- If `dec.opcode == Write && dec.aux0 > 0`:
  1. Cap first: `aux0 > WIRE_DATA_MAX_LEN` → do **not**
     receive trailer; still call serve with `None` so the
     existing typed `FileTooLarge` reply is produced
     (do not invent a silent drop — client is blocked on
     reply rendezvous; but see desync note below).
  2. Otherwise receive trailer frames into
     `VFS_SERVER_TRAILER_BUF`: first frame header gives
     `total_len` (word 0 high half) + `chunk_count` (word 1);
     validate magic `WIRE_DATA_MAGIC`, `total_len ==
     dec.aux0`, `chunk_count == ceil(total_len / 64)`,
     `data_encoded_len(total_len) <= WIRE_DATA_BUF_BYTES`
     **before receiving further frames** — byte-for-byte the
     validation `shell_vfs_try_recv` already does for the
     Read trailer (main.rs ~5449). Any refusal: yield/return
     without dispatch (no mutation), mirroring undecodable
     request handling.
  3. Reassemble remaining frames (bounded
     `SHELL_VFS_TRAILER_MAX_FRAMES` analogue, 129), each
     `recv_word(VFS_SERVER_RECV_SLOT)` length-checked.
  4. `decode_data(trailer, &mut VFS_SERVER_DATA_BUF)` →
     `Some(&data_buf[..n])` passed as `write_data`; serve's
     own length-equality refusal remains the final guard.
- Non-Write and `aux0 == 0` Write: unchanged, `None`.
- Buffers already exist and are sized exactly
  (`VFS_SERVER_DATA_BUF` 4096, `VFS_SERVER_TRAILER_BUF`
  `WIRE_DATA_BUF_BYTES`); comments saying "only on Read" must
  be updated to Read-stage / Write-receive shared use.
  Server task is single-threaded loop; no overlap.
- **Desync discipline (the hard part):** rendezvous frames
  have no resync. Cases:
  | Failure | Frames stranded | Required behaviour |
  |---|---|---|
  | Client trailer encode refused pre-send | none (checked before request) | §4 bound check |
  | Client dies/refused mid-trailer | server blocked in recv | same exposure as mid-request today; accept, document; no timeout exists in door |
  | `aux0` over cap, client sent trailer anyway | trailer frames queued as next "request" | client must never send trailer when aux0 over cap (§4); hostile shell is out of model (single trusted sender, badge 0 grant), but server cap-check-before-recv + next wakeup header validation (`frames` bound, decode refusal, no reply) already fails closed |
  | Trailer header lies (total_len ≠ aux0) | remaining trailer frames | refuse before receiving rest; stranded frames hit next-wakeup validation and are dropped frame-batch-wise; document that one exchange is sacrificed, task survives |
  | decode_data checksum/length fail | none (all frames consumed) | no dispatch, no reply or typed reply — decision D8: recommend no reply + yield (undecodable-request precedent), client conditional notice covers it |
- Authority: no new caps. Server locals 1/2 (recv READ / send
  WRITE, wave46 F1) already suffice; shell grant slots 12/13
  unchanged; write authority comes from Open flags + server
  handle rights, not new delegation. Lane 7 review point:
  shell gains write access to whatever the VFS server exposes
  to its pid — that is the feature, but confirm namespace/
  rights for `VFS_CLIENT_PID` before enabling (decision D9).

## 6. Spec (b) guest arm + (f) fallback

New arm in `execute_command` after cat, before else-Unknown:
`raw_eq "write"` or `raw_starts_with "write "`, mirroring cat
arm structure:

1. `parse_write` Err → `write_error(b"write", shown, e)`.
2. Ok → Open(path, handle 0, aux0 = chosen flags D4) via
   existing send door; gate Sent + Decoded ok + valid handle
   exactly as cat.
3. One Write send-data (text ≤ ~110 B, one chunk; loop only
   if D1 ever allows longer input — keep the bounded-loop
   shape anyway with `WRITE_MAX_CHUNKS` for symmetry).
4. Success iff Decoded ok **and** `bytes_written == text.len()`
   (spec f: partial write must not claim success). Then Close
   + drain as cat, on every path after successful Open.
5. Any other outcome → `write_conditional(&mut emit,
   b"write")`, byte-shape identical to ls/cat notices.
   Typed server errors (NotFound/IsDirectory/Denied) collapse
   into conditional in guest today for ls/cat by pinned
   design; write inherits that until the typed-error
   distinction gap (wave47 summary) is closed for all three
   together — do not special-case write.
6. `shown` token extraction copied from ls/cat arms.

## 7. Census pins affected (flip in same change, integrator-owned)

- `lane8_wave45_shell_pins.rs` — the spec file itself: arm
  inventory (9→10 arms), door-op census 4→7 sends, absence
  pins (`parse_write`/`run_write`/`WriteBackend`/`HELP_WRITE`/
  `b"write"` currently asserted absent), next-door readiness
  pin (server Write ready-but-unfed → fed), encode_data
  census in shell send window 0→1.
- `lane8_wave43_census_pins.rs` + `lane8_wave43_sec_pins.rs` —
  try_send naming/paren/call counts (5/5/4 today), definition
  window anchors (`fn shell_vfs_try_send(` …
  `fn shell_vfs_try_recv()` window must still bound the new
  function or be re-anchored).
- `lane8_wave42_cat_pins.rs` — try_send parameter censuses if
  signature changes (avoided by §4 new-function shape).
- `lane8_wave41_pins.rs` — server `encode_data(` census (1,
  Read trailer) unchanged if receive leg only decodes;
  `decode_data(` census in serve window 0→1; reply-before-
  trailer ordering assertions unaffected.
- `lane8_wave44/45/46_*_pins.rs`, `lane8_wave35/36/38_pins.rs`
  — any execute_command window, arm-order, help-window,
  Decoded-field, or door census quoting the above.
- `shell_lineedit_tests.rs` help-verbs pin
  (`wave47_help_lists_exactly_the_dispatchable_verbs`) — verb
  list 7→8, HELP_WRITE verbatim line; dispatch mirror must
  learn write arm. Trailing-space tests if D2 extends the
  echo exception.
- `tools/test_serial_log_markers.py` — write_conditional /
  write_error call-site counts and ordering (ls/cat pairs
  become triples), help markers if pinned, serial census
  total flips. Anchored-marker discipline (wave47 Lane 9):
  new notices must be line-anchored literals, never
  substring-forgeable.
- Already-owed flips from wave47 (cat breaks 4→5, wave30
  shown-token) should land **before** this work to keep
  census deltas attributable.

## 8. Test strategy

1. **Host unit** (`shell_filecmds` tests): parse_write matrix
   (bare, missing path, empty text → `Usage` with no
   Open/frames sent, verbatim interior/trailing
   spaces per D2, control-byte path → InvalidPath, text with
   spaces), run_write dishonest backends (short-write,
   zero-progress, always-full bound), error rendering.
2. **Host VFS binding** (`shell_filecmds_vfs_tests.rs`):
   write→cat roundtrip byte-exact, trunc overwrite, create,
   IsDirectory/NotFound/Denied mapping, close-always.
3. **Wire/queue** (Lane 2 territory, coordinate): guest-shaped
   exchange through QueueServeTransport — Open WRONLY|CREATE|
   TRUNC, Write+trailer, reply bytes == len, Close, reopen
   RDONLY readback; aux0/trailer mismatch already pinned
   wave47, reuse.
4. **Source pins**: flip §7 censuses; add wave48 pins for
   send-data leg ordering (bound check before first frame,
   trailer after request, same label/slot), server leg
   ordering (cap/magic/total_len validation before receiving
   rest, decode before serve, Some only for Write aux0>0),
   arm gating (bytes payload comparison, Close always).
5. **Serial fixtures**: write conditional/error notices
   anchored; forged-marker refusal for new lines.
6. **Gates**: r01a filtered shell/write, full r01a, vfs-proto
   suite, check-all 9 gates, init bare-metal check
   (`cargo check -p init --target x86_64-unknown-none`).
   Boot/interactive validation only when QEMU boot exists —
   until then TESTED only, never claim guest write works.

## 9. Staged order

1. Land owed wave47 pin flips first (attributable deltas).
2. (a) Host layer: parse_write/run_write/WriteBackend/help/
   usage + host tests. No guest behaviour change; arm absent.
   Safe alone.
3. (d) Server receive leg alone: no sender exists yet, so
   behaviour unchanged for ls/cat; pins flip decode census.
   Safe alone, reviewable in isolation. **This is the
   highest-risk leg (desync); land and pin it before (c).**
4. (c) Send-door data leg + Decoded bytes_written field:
   still no caller; census flips contained to door windows.
5. (b)+(f) Guest arm + help line + line-editor D2 exception:
   feature becomes reachable. (c)+(d) both present, per spec
   "do not ship the arm before both legs".
6. Pin flips (§7) in the same commits as the code they pin,
   serial fixtures last, dashboard entry with honest status.

Each stage: filtered tests green, no authority increase
beyond D9 review, commit on lane branch, integrator merges.

## 10. Decisions summary

D1 verb syntax `write <path> <text...>` · D2 trailing-space
payload exception · D3 empty text = `Usage` (architect
ruling, Lane 2 §11.6) · D4 flags
`WRONLY|CREATE|TRUNC` · D5 silent success · D6 short-write
continue-to-bound · D7 reuse trailer buffer · D8 decode-fail
no-reply · D9 VFS rights review for shell pid before enable.
All recommendations above; none are implemented or approved
by this document.
