# U57: Native graphical file browser

F2 or the Files dock icon opens a graphical view of the real native filesystem.
Choose Disco (`blk:`) or RAM (`tmp:`), select a row to inspect its name and
execution attribute, and use Atualizar or R to reread the provider. Sixteen
entries fit on two eight-row pages. Empty locations and typed service failures
have explicit states. Filenames are clipped to their column with an ellipsis.

F4, the Terminal dock icon or Esc returns to the terminal with its draft and
output preserved. Ctrl+L clears the terminal explicitly. F5/theme clicks apply
to both views. Ordinary keyboard typing while Files has focus stays in that
view; serial input returns to the terminal. F1/Help and F3/Processes retain
their existing native commands. Selecting a row does not execute a file.

```sh
tools/run-userland-tcg.sh --run-root /tmp/veridian-files \
    --no-assistant --interactive --show-display
```

## Architecture and extension

`files.rs` owns the flat-root model, shared painted/hit geometry and a semantic
palette-based component. `actions.rs` distinguishes Files/Terminal view intents
from shell input and theme intents. `desktop_events.rs` transfers at most15
intents in FIFO order; contention/full admission refuses explicitly. At most15
are processed per provider request. The terminal model continues accepting
output while hidden and is composed again on return.

The startup client's existing main TCB becomes `file_worker.rs` after its
successful console CLOSE. The existing readiness notification wakes it for
work. `file_exchange.rs` transfers bounded snapshots under short copy-only
leases; no lease or renderer reference survives IPC. Generation tokens reject
stale/duplicate completions. Requests can coalesce to the latest root/refresh
while a provider operation is pending. Each SDK listing has the existing60s
total bound and1s call/cleanup bounds. Input/rendering stays on the console
provider's request loop and the worker never calls the console output service.

The existing SDK `services::list_files` validates tagged metadata, row count,
names, types, attributes and uniqueness, sorts entries and requires DONE plus
session/capability cleanup before exposing a snapshot. The view admits the
existing16-row maximum. No partial rows escape on errors. The roots are flat;
there is no directory traversal, preview, execution, delete or create control.
Changes made through native file tools appear on the next refresh/open.

The console release package uses size optimization, following the existing
shell/vmm_smoke precedent. This brings the image inside its original24-slot
staging band. The aperture remains2MiB and composition remains at most24
scanlines per request. Pointer painting stays exclusively on the provider.
Mouse input remains READ-polled; operations that stop reading input still
defer physical interaction until READ resumes. No independent refresh rate
or hardware/KVM evidence is claimed.

## Verification

```sh
python3 tools/check-u57-host.py --output-dir /tmp/veridian-u57-host
python3 tools/run-u57-tcg.py --run-root /tmp/veridian-u57 --icount 3
```

The host gate executes60 cases:51 carried desktop cases (three action tests
updated for the deliberate F2/F4 view semantics), plus pending hidden echo/output, stale completions,
error/oversize/empty snapshots, all16 rows, hit geometry, mailbox generations,
bounded FIFO wraps, real host-thread transfers and strip/theme equivalence.
Device/capability hooks remain host-only. Separate SDK/process/launch gates
exercise their production bodies as recorded in the sidecar.

The native observer carries real command launches, keyboard edits and themes,
then opens actual VFS/tmpfs snapshots. It creates/removes real RAM files through
native tools, rereads them, selects real rows, switches roots/themes, preserves
an actual partial command and verifies pointer/live-output/dock behavior.
It checks original font coverage at file-name positions in unmodified QEMU VGA
PNGs as well as real UART responses and source/image hashes. Pagination and
service error states have production-body host evidence; they are not credited
as native scenarios. The documented `tools/run-u53-tcg.py` also selects U57.

Completed results, trials, exact commands and bounds are retained in
[the sidecar](../../kernel/logs/solo-integration/u57.cmd.txt) and
[kernel/logs/u57](../../kernel/logs/u57/).
