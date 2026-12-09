# Lane 1 wave31: boot-time VFS reachability audit and seam spec

Verdict: Outcome B. No filesystem door exists at guest submit time.
The conditional ls/cat notice bypasses nothing, because no real
filesystem service is reachable from the shell through any existing
syscall or IPC door. This note records the census and specifies the
exact seam a future wiring change must close. No transport is
invented here; pins only, no guest code change.

## Census from bodies (init/src/main.rs, init/src/vfs_boot.rs)

Started components:

- "_start" tx path (initramfs present) spawns the registry agent
  (index 0, naming server), the llm agent (index 1, with the
  safetensors blob when staged), and the vision agent (index 2).
  The ring-3 virtio-blk driver (index 3) spawns only when its ELF
  was staged into the image (G3 profiles). None of these is a
  filesystem service for the shell: each agent runs in its own
  vspace/cspace, the registry endpoint lives in the init root
  cspace with no shell slot, and the virtio driver holds a block
  device capability in its own cnode only.
- sender_loop validation phases spawn test and helper threads
  (keyboard driver, shared-memory service, console server, shell,
  AI daemon test thread, echo test service). The console and shell
  threads are deleted again by validation cleanup (below).

VFS boot state:

- "boot_vfs_server" runs after console/shell validation and never
  halts boot. It retypes the VFS endpoint (slot 2101), initializes
  the heap, constructs and configures a VfsServer (namespace,
  process bind, mock driver, mount, shell credentials), and then
  drops the server at the end of the construction step.
- The spawn, grant and ready steps are hard seam-blocked
  (StepOutcome::SeamBlocked arm). The boot state therefore stops in
  Fallback(SpawnTask), guest_route stays Conditional, and boot
  prints the explicit fallback lines. No TCB is ever created for
  the VFS slot 2100, no server loop receives on the endpoint, and
  the shell grant slot 12 is never referenced in main.rs.

Shell doors and lifetime:

- The shell payload section holds exactly four syscall call sites
  through shell_syscall: SYS_PRINT, SYS_WAIT, SYS_SIGNAL, SYS_YIELD.
  There is no SYS_SEND, SYS_CALL, SYS_RECV or SYS_REPLY_RECV in the
  shell section, and execute_command holds no IPC call edge at all.
- validate_console_and_shell starts the console and shell threads,
  exchanges simulated help/mem commands, then runs cleanup that
  suspends and deletes both TCBs and revokes their cspaces,
  notifications and frames. The VFS boot step runs after that
  cleanup, so even a grant step would find no live shell cspace.

Dispatch shape:

- Both ls branches in execute_command parse for real
  (shell_filecmds::parse_ls / parse_cat), then call
  write_conditional with the literal verb on success or write_error
  with the literal verb and the typed arg token on failure
  (wave-30). run_ls / run_cat are never called from guest code.
- Host capability is proven separately: the same parse plus
  orchestration over the real VfsClient stack lists and reads
  seeded files (shell_filecmds_vfs_tests ShellFs). The gap is
  reachability only: no task, no transport, no grant, no live shell.

Transport inventory (crates/veridian-vfs-core):

- InProcessVfsTransport: same address space, pointers resolved by
  MockUserMemory. Cannot cross guest vspaces.
- BlockVfsTransport: client-side sector reader. Not a server door.
- MockVfsTransport and test doubles: host only.
- WireLoopbackTransport over wire_codec: host-side only by its own
  contract; touches no syscall and no guest endpoint. It proves
  the <=8-word frame encodings end to end inside one process.
- GUEST_TRANSPORT_PRESENT stays false and
  GUEST_SERVER_CONSTRUCTIBLE is true (B1 cleared). Guest IPC in
  init moves at most 8 words per send (runtime send_words rejects
  more), with extra words passed by a usercopy pointer that is
  valid only in the sender address space. Raw PathRef/BufferRef
  pointers in typed requests therefore cannot cross as-is.

## Seam spec (what a future wiring change must add)

1. Server task (SpawnTask step). Retain the configured VfsServer
   instead of dropping it, and run it on a long-lived thread in
   slot CPTR_VFS_TCB following the keyboard-driver pattern (init
   vspace/cspace inherited, no payload copy). The thread blocks
   receiving on CPTR_VFS_ENDPOINT and dispatches decoded requests
   to the retained server. Plan order stays readiness last.
2. Guest transport (clears B2). A VfsTransport client impl in the
   shell payload and a matching server-side loop, moving whole
   messages as chunked <=8-word frames over the endpoint pair
   (SYS_SEND / SYS_REPLY_RECV or SYS_CALL). Path bytes travel
   inline and file bytes travel as chunked data or through a
   shared frame; typed requests must never carry raw cross-space
   pointers. Flip GUEST_TRANSPORT_PRESENT only when both halves
   land and are exercised in guest boot.
3. Shell cap grant (GrantShellCap step). Mint a send-only endpoint
   capability (VFS_SHELL_GRANT_RIGHTS) into the shell cspace at
   SHELL_VFS_ENDPOINT_SLOT (12), after the server task is running.
4. Shell lifetime (clears B4 precondition). The shell must become
   a long-lived production task: validation cleanup must stop
   deleting the shell TCB/cspace on the production path, and boot
   ordering must spawn and grant before any teardown that could
   revoke the grant. The grant step targets the shell cspace, so
   spawn, grant and readiness must be sequenced against a live
   shell.
5. Readiness and dispatch (MarkReady step). Publish readiness only
   after task, transport and grant are in place. execute_command
   then consults the routing decision (vfs_boot::route) or a cap
   probe on slot 12, and on the Server route drives run_ls /
   run_cat through a guest LsBackend/CatBackend over the client;
   every other state keeps the explicit conditional notice.

Host-side pieces the seam accepts unchanged:

- The VfsServer configure sequence already in boot_vfs_server
  (namespace bind, driver registration, mount, credentials).
- wire_codec encode/decode plus frame_to_words / words_to_frame
  slicing, and the wire_transport reply framing and data trailer
  formats, reused byte-for-byte by the guest transport.
- The shell_filecmds orchestration (run_ls / run_cat, writers,
  display sanitize) and the LsBackend/CatBackend traits.
- The ShellFs host stack mapping (open / readdir / read / close,
  error mapping, fd discipline) as the client template.

## Pins

Wave-31 tests appended to shell_filecmds_vfs_tests.rs fix this
census: started agents with no VFS task, shell doors limited to
print/wait/signal/yield, shell deletion before the VFS boot step,
and the parse-then-writers dispatch shape with no backend or IPC
edge. A wiring change that lands any seam step must update these
pins deliberately in the same commit.

## Wave32 delta: retained server task spawn landed

The SpawnTask step now runs for real in boot_vfs_server. The
configured server is retained instead of dropped (static slot
VFS_SERVER_RETAINED), a TCB is retyped, created and configured on
CPTR_VFS_TCB (2100) following the keyboard-driver pattern (init
vspace/cspace inherited, no payload copy, existing helpers only),
and started before any later step. The entry blocks receiving on
CPTR_VFS_ENDPOINT (2101). No dispatch happens yet: with no guest
transport and no shell grant, no client can send, so the task only
retains the server and waits.

Unchanged by design: GrantShellCap and MarkReady stay seam-blocked
(the shell thread is deleted by validation cleanup before the VFS
boot step, so no live shell cspace exists to grant into), the shell
grant slot 12 stays unreferenced in guest source, readiness is
never marked, and routing stays Conditional. Remaining seam steps,
in order: guest transport plus server-side dispatch loop (B2),
long-lived shell plus slot-12 grant (B4), then readiness last.

Wave-32 pins appended to shell_filecmds_vfs_tests.rs fix the
retained-task shape (retention on the success path, spawn call
shape, task start before the blocked ready step, entry receiving
on the endpoint), and the wave-31 boot census pin was updated
deliberately in the same commit.
