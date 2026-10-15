# U59: Native desktop applications

The desktop now hosts five native application views: Terminal, Files,
Processes, Help and Preferences. F1 opens graphical help, F2 Files,
F3 the process monitor, F4 Terminal and F6 Preferences. F5 still cycles themes.
The dock and keyboard use one application/action catalogue. Switching views
keeps file selection, reader page, process filters and the unsubmitted terminal
line. Esc returns to Terminal; in the reader it first returns to the file list.

The process monitor reads the real PM LIST table. It shows PID, name,
reported state and exit code, with six rows per page, keyboard selection,
All/Active filters, an observation time and explicit refresh/loading/error states.
R refreshes, A shows all rows and V active rows. This is a read-only observation;
there are no CPU/memory percentage estimates, polling timer or kill controls.
The PM table reports its own states; service seed rows are not a new liveness
probe. Snapshots stay displayed until refreshed. Files also keeps its snapshot
when reopened; use R to see changes made through the terminal.

Preferences offers immediate light/dark selection, keyboard focus, reset and
an About page. Theme cards page in pairs from the existing theme catalogue;
adding descriptors does not require editing renderer branches. Preferences are
session state and return to defaults after reboot. Help has onboarding,
shortcut and terminal pages, plus controls that open the real applications.
Tab or arrow/page keys navigate its pages. Labels remain US/ASCII.

## Architecture and resources

`console/src/workspace.rs` owns application routing and models. It emits typed
effects; it does not perform IPC or touch framebuffer memory. Each application
owns its model/view module. Shared controls carry geometry, hit regions, bounded
labels and semantic theme colours. Terminal output continues updating its hidden
model. Ordered UI intents and a versioned focus request keep one provider as
renderer owner. Serial input switches back to Terminal.

`console/src/exchange.rs` supplies a copy-only stamped mailbox. Files and
Processes instantiate independent channels, so opening one cannot cancel the
other's pending request. The existing main TCB services one pending job from
each channel per pass, outside renderer references and mailbox leases. A slow
file read can delay a later process request; no independent latency guarantee
is claimed. Busy and malformed/cleanup failures are visible and discard partial
results. No TCB or permission is added.

`userland_rt/src/process_snapshot.rs` is a reusable read-only PM client over the
existing transport. It bounds the current table to20 rows, each with six wire
words, validates complete names/PIDs/states/order, and requires exact DONE,
CLOSE and capability revoke before publishing success. Bare sentinels inside
the admitted window refuse as ambiguous; typed-looking row words stay literal.
HELLO busy does not close a foreign epoch. Operations retain1s call/cleanup and
60s total transfer bounds. No new wire, launch, kill or terminal acknowledgement.

Console staging moves from[910,934) to[1440,1500), a declared60-slot reserve
between the shell's[1340,1440) reservation and the first agent band at1500.
The old console band is left vacant. The agent memory slots1065..1112 remain
owned; an initial probe proved that an old vacancy comment was stale.
The final image observer measures actual PT_LOAD demand plus four stack pages
and DDENV and refuses an over-budget image. Existing framebuffer2MiB,
800x600 geometry,24-scanline composition and READ-polled mouse remain bounded.

```sh
python3 tools/check-u59-host.py --output-dir /tmp/veridian-workspace-host
python3 tools/run-u59-tcg.py --run-root /tmp/veridian-workspace --icount 3
```

Host cases execute the production models, PM client and drawing bodies through
explicit transport/device hooks. Native evidence uses real QEMU TCG/max/smp1
keyboard, mouse, PM replies and unmodified VGA PNGs. Hardware and KVM are gated.
The completed gates and retained trials are recorded in
[the sidecar](../../kernel/logs/solo-integration/u59.cmd.txt) and
[kernel/logs/u59](../../kernel/logs/u59/).

## Native screenshots

- [Process monitor](../../kernel/logs/u59/tcg/final/workspace-monitor-light.png).
- [Appearance preferences](../../kernel/logs/u59/tcg/final/workspace-preferences-dark.png).
- [Graphical help](../../kernel/logs/u59/tcg/final/workspace-help-dark.png).

These are original QEMU VGA captures from the clean implementation commit.
