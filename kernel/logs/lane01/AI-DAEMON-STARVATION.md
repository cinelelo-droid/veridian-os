# bootcheck's AI-daemon telemetry loop starves the interactive shell (run18)

Status: **observed on the merged tip, not fixed** (bootcheck is another
lane's file). This is the reason my `+? more` verification is incomplete and
why a 20-command session is unusable on `alpha/integration`.

## What happens

Right after bootcheck's phase-7 legs, the guest prints

    [init] AI Daemon spawned successfully!

and from then on, forever, a 4-line block repeats with no end:

    [AI-DAEMON] Telemetry read: cs=19502051, syscalls=22875457, page_faults=2, ticks=512
    [AI-DAEMON] Core switches: C0=19502051, C1=0, C2=0, C3=0
    [AI-DAEMON] skew only vs absent cores, migrator gated (online=1)
    [AI-DAEMON] Policy injected successfully for TID 33!

Measured in `lane01-run18-serial.log` (merged tip `a87a1028a` + my fixes):

| quantity | value |
|---|---|
| `[AI-DAEMON]` lines in a 20-minute session | 3,773 |
| serial log growth | ~66 KB/min (150 KB at prompt -> 405 KB at shutdown) |
| guest CPU | the loop runs on the guest's only vCPU (`-smp 1`; TCG cannot do SMP>1) |

## Source

`bootcheck/src/gauntlet.rs`:

    extern "C" fn ai_daemon_entry() -> ! {
        ...
        loop {                                  // line 2451 — no exit
            let cs = read_volatile(...context_switches);
            ...
            if cs >= last_switches + 10000 {    // prints every 10k switches
                print("[AI-DAEMON] Telemetry read: cs="); ...
            }
        }
    }

spawned unconditionally in the same file:

    let stack = tcb_configure(CPTR_AI_TCB, ai_daemon_entry as *const () as u64, 0, 0, 0);
    ...
    if tcb_start(CPTR_AI_TCB) == u64::MAX { ... }
    print("[init] AI Daemon spawned successfully!\n");

Because the loop also *causes* context switches (its own timer slices), the
`+10000` gate is satisfied continuously, so the print path never quiets.

## Effect on the shell (this lane's evidence)

Same image, same session, commands typed at `veridian> `:

| command | dispatched | completed | wall |
|---|---|---|---|
| `ls tmp:` (empty namespace) | 21:01:15 | 21:09:03 | **7 min 48 s** |
| `ls tmp:` (again) | 21:09:20 | by 21:14:44 | ~5 min |
| `write tmp:5 x` | 21:09:16 | **never** (>15 min, session ended) | — |
| `ls blk:` (non-empty) | 21:14:52 | **never** (session ended) | — |

`ls` gets through between daemon slices; `write` (registry + vfs + tmpfs
round-trips) does not. For comparison, on the pre-merge image with the same
shell build path, `ps` completed in **0.25 s** (run13, idle system).

## Why it was not seen in run13/run15

Both pre-merge logs contain **zero** `[AI-DAEMON]` lines and no
`[init] AI Daemon spawned successfully!` line; the merged tip contains one
spawn line and 3,773 data lines. So the daemon leg became reachable on the
integration tip (the earlier tree never got that far in phase 7).

## Suggested fix (for bootcheck's owner)

* Bound the loop — a fixed number of samples (e.g. 32) with `yield_now()`
  between, then print a single summary line and return; or
* gate the daemon behind a debug/feature flag so an interactive image does
  not run it; or
* keep the loop but print only on change, so the serial console is not the
  bottleneck (the loop itself still burns the vCPU).

Until then, any interactive session on `alpha/integration` is degraded by
roughly an order of magnitude, and criterion-8 stability runs cannot be
measured on it.
