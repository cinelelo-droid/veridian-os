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

## Wave33 delta: dispatch census, API gap spec (pins only, no wiring)

Question for this wave: can the retained task entry assemble
8-word frames, decode them, dispatch through an existing
message-level server entry, and send encoded replies to the
requesting sender? Answer from bodies: no. No message-level
server entry exists, and the kernel reply door cannot carry a
multi-word frame. This wave lands pins and this spec only; no
guest code changes, because wiring dispatch in init would invent
the missing protocol glue.

Entry census (init/src/main.rs, whole body): the entry probes
retention into a discarded binding (let _retained ... is_some()),
then loops on recv_word(CPTR_VFS_ENDPOINT) into a fresh
RecvOutput, discards the recv result, and yields. It reads no
RecvOutput field (words, badge, sender_tid, label, length all
unused), reaches no send door, no codec, and no server handler.
So a message sent today would be silently dropped by the server
task, but no client can send (no grant, seam B4), and there is
no acknowledgement either: the discard is total, never a fake
success. RecvOutput itself already carries the reply inputs
(sender_tid, label, length, badge, words[8]; libveridian
types.rs). The retained slot holds a bare VfsServer: no
transport, no mock memory.

API census (crates/veridian-vfs-core):

- server.rs: 18 per-op typed handlers only
  (handle_open/handle_read take byte slices; the rest take typed
  request structs and return typed responses). Zero mentions of
  DecodedWireRequest; no opcode dispatch, no reply serialization.
- inprocess_transport.rs: InProcessVfsTransport
  send_* typed-entry surface over a MockUserMemory; paths and
  buffers are staged through mock address tokens. The retained
  guest server owns no MockUserMemory, so this entry cannot run
  in the server task as-is.
- wire_transport.rs: WireLoopbackTransport is
  typed-entry too (VfsTransport send_*). Its codec round trip
  (wire_round_trip), reply finishing (reply_round_trip and the
  per-op finish_* helpers), and the expected_reply_payload_len
  table are private, and reconstruction from DecodedWireRequest
  to typed requests happens inside each send_* using the
  original typed request mock tokens. Module contract says
  host-side only, no syscall, no guest endpoint.
- wire_codec.rs plus reply framing: the pure pieces
  are public and re-exported at the crate root: decode_request,
  frame_to_words, words_to_frame, encode_reply/decode_reply, and
  the data trailer encode_data/decode_data. init already depends
  on this crate (init/Cargo.toml), so framing is visible to the
  guest entry. Only the decode-to-reply glue is missing.

Reply-routing census (kernel ABI): SYS_REPLY_RECV replies carry
word0 plus label only. libveridian ipc_reply_recv fails closed
for length greater than 1, and the kernel handler returns an
error for reply extra words. An 8-word reply frame therefore has
no targeted reply door today. runtime send_words is a plain
SYS_SEND to an endpoint: untargeted, delivered to the next
receiver on that endpoint, which today is the server task
itself. The client half exists (SYS_CALL via ipc_call blocks on
a reply target), but no server-side multi-word reply path does.

Exact API gap (future lane adds in veridian-vfs-core, beside
encode_reply in wire_transport.rs; no init-side invention):

    pub struct WireServeOutcome {
        pub reply_len: usize,
        pub data_len: usize,
    }

    pub fn serve_wire_request(
        server: &mut VfsServer,
        dec: &DecodedWireRequest<'_>,
        write_data: Option<&[u8]>,
        data_out: &mut [u8],
        reply_out: &mut [u8],
    ) -> VfsResult<WireServeOutcome>

Obligations of that entry:

1. Match every VfsOpcode (including the six handle-move ops).
   Unknown or malformed combinations return a typed error reply
   encoded with the existing encode_reply framing, never a
   panic, never a dropped dispatch with a success header.
2. Rebuild each typed request header from dec (opcode,
   request_id, pid) and take path bytes from dec.path and
   dec.second_path directly. No PathRef or BufferRef token is
   dereferenced; mock memory never enters the server path.
3. Use aux semantics exactly as the loopback send_* rebuilds
   define them today (Open flags and mode, Seek offset bits and
   whence, Read and Write byte counts, Rename second path).
   Those rebuilds are the normative wire contract; the new entry
   must share, not copy-diverge from, that mapping.
4. Dispatch to the existing handle_* methods unchanged. Write
   source bytes come from write_data (decoded data trailer);
   Read destination is data_out staging, returned via data_len
   so the caller frames it with encode_data.
5. Serialize each typed response with the same payload layouts
   and payload_size table the loopback finish_* helpers use
   (expected_reply_payload_len must become shared), then encode
   with encode_reply into reply_out.

Entry-loop obligations once the API and a reply door exist:
assemble frames until frame 0 frame_count is satisfied (all
frames of one message must carry the same badge and sender_tid,
else abort the message), bound reassembly by
WIRE_REQUEST_BUF_BYTES, decode with decode_request, run the
data-trailer stage for Write (its length comes from the trailer
chunk headers; the loopback path knows it from the typed
request, the server path must parse it), call serve_wire_request
on the retained server, then send reply frames (plus the Read
data trailer) with frame_to_words. Undecodable frames get no
reply: without a trustworthy header there is no request_id to
answer to, matching the current no-ack discard.

Blocking decision before that loop can complete a round trip:
pick the multi-word reply door. Options: (a) kernel widens
SYS_REPLY_RECV with an extra-words channel, (b) a client-owned
reply endpoint whose cap the server holds (needs a field or
registration step the wire format does not have yet), or
(c) a shared reply frame. Until one lands, even a correct
serve entry cannot deliver a frame to a SYS_CALL client.

Wave-33 pins appended to shell_filecmds_vfs_tests.rs fix the
discard shape (recv result and retained probe dropped, no send,
no codec, no handler, no RecvOutput field read), the absence of
any message-level entry in server.rs and wire_transport.rs
beside the public framing pieces, and the RecvOutput fields plus
the ipc_reply_recv single-word constraint. A change that lands
serve_wire_request or the dispatch loop must update these pins
deliberately in the same commit.

Wave-34 delta (B4 lifetime, retention half): the SUCCESS-path
question is now answered in code. validate_console_and_shell
still deletes both TCBs through the shared cleanup helper on
every con_fail path, but its success tail now passes every shell
argument as retained (shell_tcb, shell_cspace, shell_notif,
shell_shmem false; shell_code and shell_rodata counts zero), so
the shell task and its cspace stay live when the function
returns true and boot_vfs_server runs next in sender_loop. The
console scaffolding is still torn down on the success path.
B4 is therefore cleared as a lifetime blocker; the vfs_boot.rs
B4 paragraph is superseded by this note (that file is read-only
this wave). GrantShellCap stays SeamBlocked: census found the
existing cnode_mint helper already mints send-only endpoint caps
into child cspaces in main.rs (echo service slots), so a mint
into shell slot 12 needs no new kernel door, but the shell
payload holds only print/wait/signal/yield doors (wave31 pin),
so a grant alone would be unusable. The grant step lands with
the shell-side SYS_SEND door in the shell section, out of scope
for wave34. Wave34 pins fix the retained success shape, the
unchanged failure-path deletion, the validate-then-boot call
order, and the still-blocked grant.

Wave-35 delta (shell client send door, send side only): the shell
payload in the init shell section now holds a confined send door.
execute_command routes ls parse success through a ReadDir wire
request and cat parse success through an Open wire request
(aux0 carries OpenFlags RDONLY, matching the wire transport
reconstruction), framed with the real veridian-vfs-proto codec
(encode_request, then frame_to_words per 64-byte frame) and sent
one frame per SYS_SEND to the endpoint cap slot single-sourced as
SHELL_VFS_ENDPOINT_SLOT in vfs_boot.rs, through a new seven-arg
shell_syscall7 wrapper living in the shell section (the six-arg
shell_syscall cannot carry the caps-pointer register and is
untouched). The outcome is the typed ShellVfsSendOutcome: Sent
with the frame count, Unavailable when the kernel refuses a send
(the u64::MAX sentinel; an empty slot fails the typed endpoint
lookup synchronously, so today, with GrantShellCap still
SeamBlocked, the first frame fails closed), or EncodeFailed when
framing rejects the path and nothing is sent. Dispatch discards
the outcome and keeps the identical conditional notice in all
cases this wave, because the reply door is still undecided: even
a Sent request has nowhere to receive its reply yet, cat content
needs the Open reply handle before any Read, and the server task
entry still discards received words without dispatch (wave33).
Request id is the constant 1 (no reply matching exists yet; the
receive wave owns uniqueness). GUEST_TRANSPORT_PRESENT in
vfs_boot.rs stays false. Wave35 pins fix the door shape, the
send-then-conditional dispatch order in both branches, the
unchanged parse-error arms, and the absence of any receive door
in the shell section; the wave31/32/34 slot-census assertions
flip deliberately to name the slot reference. Canonical build
disassembly check (wave35): the shell section is 6334 bytes (2 of
the 10 allowed pages) and both codec calls inline into
shell_vfs_try_send inside the section, so the door adds no new
call out of the payload; the pre-existing escapes from payload
code (parse_ls, parse_cat, history navigation, bounds-check
panics) predate this wave and are unchanged. Known limits for
the follow-up waves: multi-frame partial sends if a later frame
is refused, and blocking sends once a cap exists but the server
task is not receiving.

Wave-36 delta (shell reply door, send/receive pair completion):
the shell cspace is radix 6 (slots 0..=63, retyped in
validate_console_and_shell); whole-body audit of that setup shows
exactly three installed caps (0 self-copy, 10 wait, 11 signal, the
CHILD_SRV pair) plus slot 12 reserved for the send endpoint, so
slot 13 is the next free slot. It is single-sourced as
SHELL_VFS_REPLY_SLOT in vfs_boot.rs beside SHELL_VFS_ENDPOINT_SLOT,
under the same non-CHILD_CSPACE_ carve-out the endpoint slot
already uses; tools/check-cspace-slots.sh needs no change and was
not touched (its CHILD_CSPACE_/CSPACE_ censuses do not cover
SHELL_* slots, and its S3 pair pins stay 10/11). Multi-word replies
need this second endpoint because a SYS_CALL reply carries only
word0 + label; the shell therefore receives with plain SYS_RECV
on the reply slot, into a #[repr(C)] ShellVfsRecvOutput mirror
matching the kernel RecvOutput layout field for field (the
kernel validates the out buffer at its own struct size). One ABI
correction versus a naive shell_syscall7 reuse: the kernel reads
the out pointer from r14, which shell_syscall7 cannot set (its
seventh argument lands in r12), so shell_vfs_try_recv mirrors the
libveridian ipc_receive register shape directly (rdi endpoint,
r14 out pointer). Dispatch calls it only after a Sent send
outcome in both ls and cat; any non-Sent outcome, and any recv
refusal (u64::MAX maps to the typed ShellVfsRecvOutcome::
Unavailable), keeps the identical conditional notice. GrantShellCap
stays SeamBlocked and GUEST_TRANSPORT_PRESENT stays false: no cap
is granted this wave, the received words are not decoded yet, and
the server entry loop that would answer on the reply endpoint
does not exist. Known limit carried into the grant wave: a
rendezvous SYS_RECV blocks, so the grant must land together with
the server loop (and reply decoding) rather than ahead of it.

Wave-40 delta (server Read data leg): vfs_server_serve_one in
init/src/main.rs now extends Read only. The trailer send shape is
proven whole-body in crates/veridian-vfs-core/src/wire_transport.rs:
serve_wire_request stages a Read into its data_out argument and
reports the count as WireServeOutcome::data_len (zero on error),
and the queue transport pump then sends the reply frames first
and, only when the decoded reply result is Ok, one encode_data
trailer over the staged bytes. The guest entry mirrors that pump
exactly: Read stages into a new static buffer sized
WIRE_DATA_MAX_LEN (the same cap serve applies and encode_data
enforces), every other opcode keeps the wave37 zero-length
staging, no write data is ever supplied so a data-carrying Write
still refuses typed before dispatch unchanged, and after the
reply frames a successful Read reply is followed by one
encode_data trailer (static buffer at WIRE_DATA_BUF_BYTES, sized
by the wire chunk rules) sent frame by frame to the same reply
endpoint with the same request-id label. Every new refusal
(decode_reply failure, encode_data failure, data_len guard, any
refused send) yields and returns; the task survives and a reply
already sent is never resent. Shell cat is unchanged this wave:
the shell reply door drains reply frames only, so a guest Read
trailer is not drained yet and strands until the shell-side
trailer drain lands in a later wave; the guest-visible cat path
stays on its Open plus zero-stage behavior until then. Wave40
pins fix the entry source shape (wire-cap statics, Read gate,
Ok-only trailer after the reply send, yield refusals) and prove
the staged serve plus trailer round trip host-side: real bytes
staged with the offset advanced, an empty successful read still
carrying its one-frame trailer, and a failed read staging
nothing.
