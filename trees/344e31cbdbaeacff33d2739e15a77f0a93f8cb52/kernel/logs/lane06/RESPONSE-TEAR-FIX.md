# Lane-06 r2: scripted-shell response-literal tear tolerance

**Commit context:** extends `tools/ci-boot-smoke.ps1` scripted-shell matching
to tolerate response-literal bisection — one layer deeper than the prompt
bisection fixed in `3a42bd3`. Same serial-mux family: the guest emits every
byte of the expected response, but racing kernel/service printks (or the
host's own injection-annotation lines) interleave and split the literal on
the wire, so strict contiguous `IndexOf` burns the whole QEMU bound on a
real response.

## Documented failures this covers

| failure | artifact | tear |
|---|---|---|
| residual-premerge-N10 run03 (mine) | `determinism/residual-premerge-N10/run03/boot-smoke.serial.log` | `Available comma` + 15 printk lines (942 B) + `nds:` — no intact `Available commands:` after the injection offset -> step 1/11 'help' BOOT_TIMEOUT |
| orchestrator default gate | `_integration/target/ci/boot-smoke.serial.log` + `boot-smoke.commands.txt` | `run no_such_component` injected @117,430s (commands.txt line 32): echo torn by `[spawn-srv]` records (`run no_such_com`/`ponent`), response cut mid-`hint:` at the 120s kill — same bisection family |

## Fix design (tools/ci-boot-smoke.ps1)

1. **`ConvertTo-ShellReplyView`** — matching-only normalization of the
   post-injection window (`$text.Substring($shellOffset)`):
   - strip every `\r` (Windows chardev-logfile `\r\r\n` quirk, as before);
   - remove **complete** interleaved noise records, glued or line-anchored:
     - `[TAG] ...` kernel/service printk lines
       (`\[[ A-Za-z#][A-Za-z0-9#_ ./+-]{0,31}\][^\n]*\n` — covers every
       observed tag: `[init]`, `[init-tx]`, `[init-ioport]`, `[SCHED]`,
       `[SYSCALL]`, `[spawn-srv]`, `[registry]`, `[PMM init]`,
       `[TIMER DEBUG]`, `[#PF DEBUG]`, `[ INFO]` ...);
     - host injection annotations
       (`\d{1,3}(?::\d{1,3})*[.,]\d{1,3}s: [^\n]*\n` — the
       `117,430s: run nosuch` / `32:117,430s: ...` commands-log shape).
   - A record is removed **only through its terminating `\n`**: an
     unterminated tail may be the expected text resuming, so partial
     records are left for the split fallback / next poll (fail-closed on
     in-flight data).
   - Reject-marker scanning still runs on the RAW `$text` — stripping is
     match-only and can never mask a crash.
2. **`Find-ShellResponseEnd`** — returns offset just past Expected, or -1:
   - contiguous `IndexOf` fast path (strict contract unchanged);
   - else a **single bounded bisection** (same technique as
     `Test-ShellPrompt`): split at any interior point where **both
     fragments are >= 3 chars**, gap <= 1024 B, and every interposed byte
     satisfies `Test-NoiseOnlyGap` (whitespace/newlines, `[tag]` runs
     — trailing `\n` optional, covering printk records that landed
     unterminated — and `N,Ns:` annotations). A gap carrying real shell
     text is not a tear -> rejected. Not substring-anywhere: every
     expected byte must appear, in order.
3. `Test-ShellPrompt` unchanged, now runs on the normalized view —
   complete noise records glued mid-prompt rejoin contiguously, and its
   own 1 KiB bisection still covers unterminated splits.

## Proof (tools/test-shell-reply-match.ps1, AST-extracted real functions)

`kernel/logs/lane06/determinism/responsetear-matcher-replay.txt` — 16/16:

- **Fixture A** replays run03's actual torn window verbatim (1551 B slice
  12846..14397): old matcher misses (`IndexOf` fails), new matcher rejoins
  `Available commands:` and finds the glued `initramfsveridian>` prompt.
- **Fixture B** reproduces the orchestrator tear: BOTH candidate copies of
  `not found in initramfs registry` torn (`[spawn-srv]` line split by the
  `32:117,430s:` annotation; `initramf`+`[SCHED]`+`s registry`) -> old
  fails, new matches, prompt found.
- **Fixture C** lane06-local `not found` torn by an `[init-tx]` record.
- **D/E** torn-prompt paths (complete record -> contiguous rejoin;
  unterminated record -> `Test-ShellPrompt` fallback).
- **N1–N5** negatives: absent response, truncated response
  (`initramf` + prompt, suffix never lands), non-noise gap
  (`not f`/`ound` coincidence across `around bound` rejected), >1024 B
  unterminated-noise gap rejected (bound held), out-of-order fragments
  rejected.
- **N6/N6b** fail-closed on in-flight data: unterminated `[init] WARNING`
  glued mid-literal does not match until the record completes and `nds:`
  lands.

## Gate regression

`determinism/postfix3-responsetear/` — default profile `-Smp 4
-ScriptedShell`, N=3: **3/3 PASS**, 13/13 markers + 12 shell steps each,
0 inversions, UNKNOWN-reply count flat 5/run (unchanged baseline noise).

## Notes

- Dual-view file wart recurred: `read`/`edit` tool writes to
  `tools/test-shell-reply-match.ps1` were not visible to spawned
  `powershell`/`sed` (the file on disk lagged one revision). Fixed by
  patching via python in a spawned shell; verified by md5/grep on the
  process view.
- Test file kept pure-ASCII: BOM-less UTF-8 em-dashes inside strings
  decode as U+201D smart-quote delimiters under PS5.1 `-File` ANSI
  fallback -> phantom brace errors. Comments are inert; strings are not.
- PSParser::Tokenize clean on both files (0 errors).
