# Lane 1 (Shell & Interactive UX) — wave47/48 prep freeze index

Frozen 2026-12-13 on branch `orch47/lane1` at `4ab8243fe`
(base `b7e0cbf0c`, wave46 tip). This index is the reading map
for the integrator/architect; the linked docs are the evidence.
Nothing here is merged or pushed; the integrator merges.

Honest status at freeze: wave47 shell work is **TESTED**
(host-filtered r01a per commit) and the shell task is
**BOOTED** (started in Lane 6's first TCG boot, serial
`[shell] online`). Nothing is **INTERACTIVELY VALIDATED**:
no driven-input run exists yet. Wave48 prep below is design
only — no write verb, no typed guest errors, no serial
mirror implemented.

## Documents

| Doc | Commit | Lines | Scope |
|---|---|---|---|
| [wave47 shell summary](2026-12-13-lane1-wave47-shell-summary.md) | `cce85c3c1` | 116 | 8 production commits, pin flips owed, remaining gaps |
| [wave48 write-door plan](2026-12-13-lane1-wave48-write-door-plan.md) | `76c1d53a0`, D3 corrected `4ab8243fe` | 368 | `write <path> <text...>` staged implementation (a)–(f) |
| [wave48 typed guest errors plan](2026-12-13-lane1-wave48-typed-guest-errors-plan.md) | `d5310667d` | 262 | result_code → typed `FileCmdError` rendering, ls/cat/write arms |
| [wave48 interactive validation procedure](2026-12-13-lane1-wave48-interactive-validation-procedure.md) | `96d4edeb8`, decisions `4ab8243fe` | 282 | Route A/B driving, scripted variants, evidence criteria |

Reading order for the architect: summary → typed errors →
write-door → interactive procedure. Typed errors land before
or with the write arm so write is born typed (typed plan §8
stage 5); interactive Variant 2 is the Native Alpha script
and depends on the write door.

## Wave47 delivered (summary doc)

8 commits, production scope `init/src/` only, no authority
increase (Lane 8 confirmed):

- `80df2c377` cat bound `CAT_MAX_READS = 2048`;
  `ef7e326a2` ls bound `LS_MAX_ENTRIES = 2048` (host loop;
  guest ls is a single ReadDir).
- `c05fc4c0c` leading-space strip at submit;
  `a1871d8c3` trailing-space strip, `echo ` payload verbatim.
- `79f2ecab2` help accuracy: 7 verbs help/echo/mem/ps/cap/
  ls/cat exactly dispatchable, `echo [msg]`.
- `dd6eff60d` ps/cap honesty: static layout labelled, no
  invented live TID/PRIO; cap slot 11 = console signal
  notification, VFS slots 12/13 added. `mem` is genuinely
  live telemetry.
- `e23a9c28b` `TELEMETRY_USER_VA` single definition +
  compile-time layout asserts (64 B, align 8, offsets
  0/8/16/24/32).
- `6069ae401` control-byte paths refuse as distinct
  sanitized `Invalid path`, not the conditional notice.

Pin flips owed by the integrator (not edited by this lane):
cat break census 4→5
(`lane8_wave44_sec_strand_paths_cat_breaks_pin`) and wave30
shown-token pin (`lane8_wave30_shown_token_vs_split_args_pin`,
tab lines now `InvalidPath`). r01a total delta measured at
integration, not assumed.

## Wave48 prep — what each plan decides

**Write-door** (server Write arm exists but is unfed; send
door needs a data leg, server `write_data=None` must receive
the trailer): verb `write <path> <text...>`,
`WRITE_MAX_CHUNKS = 2048`, staged host layer → server
receive leg (highest desync risk, land before send leg) →
send-door data leg → guest arm last, never before both legs.
Decisions D1–D9 in plan §10.

**Typed guest errors** (reply `Decoded` already surfaces
`result_code`; arms collapse it into the conditional notice):
invariant "conditional iff no Decoded answer", mapping codes
-1..-48,-99, new variants AlreadyExists/NoSpace/
FileTooLarge/ReadOnly, success-empty fixed too. Decisions
D1–D5 in plan §9 (fold Busy/Revoked/… into Io v1, empty
ls/cat silent success, cat mid-stream `\r\n` separator,
help suffix removal deferred to real E2E, unknown code
renders Io never conditional).

**Interactive validation** (shell is not serial: PS/2 input,
framebuffer output; only serial line is `[shell] online`;
keyboard charset has no slash/dot/dash, so scripted paths
are relative bare names): Variant 1 current verbs =
shell-interactivity only, Variant 2 post-write-door =
Native Alpha script, Variant 3 two-boot persistence =
separate claim. Evidence criteria §6: retained artifacts +
hashes, anchored matching, prompt before/after every
command, nonce only where echo/cat must produce it, negative
controls with shell surviving, no forbidden serial lines,
two consecutive passing runs same SHA/profile, claim scoped
by accel/route/variant/verbs.

## Architect decisions recorded (2026-12-13)

1. **Route A first:** QEMU monitor `sendkey`+`screendump`
   with the full §6 anti-forgery set carries the first
   INTERACTIVELY VALIDATED claim; no guest change, proves
   PS/2→console→shell→FB.
2. **Route B later:** serial mirror/input only after Lane 7
   authority review (profile flag, console-server entry,
   off in release unless explicitly enabled,
   sidecar-labelled); not a precondition for the first claim.
3. **Variant 1 label = shell-interactivity only:** no VFS
   file-operations claim from Variant 1; VFS interactivity
   claimed separately at Variant 2.
4. **Empty write text = `Usage`** (Lane 2 ruling §11.6):
   never a legal zero-byte write or accidental truncate;
   nothing opened/truncated/sent; empty-file creation waits
   for a `touch` verb or `--` convention. Write-door plan
   D3 corrected everywhere in `4ab8243fe`.
5. Per-command timeouts/key-delay defaults remain as
   suggested (procedure §4); tune from first real run.

Cross-lane dependencies noted, not owned here: live `ps`
needs Lane 3's curated READ-grant `SYS_TCB_QUERY` design;
write durability/mock-mode warning semantics are Lane 2's
sector-RPC design; interactive run needs init IPC bootstrap
past `setup_bootstrap_ipc_endpoint` (Lane 6 SYS_RETYPE fix).

## Freeze statement

Prep is design evidence only. Next actions in order:
integrator lands wave47 pin flips; typed-error host layer;
write-door stages (a)→(d)→(c)→(b)+(f); Route A interactive
run once bootstrap passes. Until a §6-satisfying run exists,
shell status stays TESTED + BOOTED, not INTERACTIVELY
VALIDATED.
