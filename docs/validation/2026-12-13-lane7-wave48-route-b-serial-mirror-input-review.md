# Lane 7 (Security) — Route B serial mirror/input authority review

Analysis only. No code changed, nothing merged or pushed by this
task. Base: `orch47/lane7` at `cab6727e7`. Proposal reviewed:
Lane 1 interactive-validation procedure
(`orch47/lane1` `96d4edeb8`, architect decisions `4ab8243fe`) —
Route B, "serial mirror + serial input", to be built later, after
this review, behind a profile flag, entering through the console
server, off in release unless explicitly enabled, labelled in the
run sidecar. Route A (`sendkey` + `screendump`) carries the first
INTERACTIVELY VALIDATED claim and needs no guest change; nothing
here is a precondition for it.

## 0. Verdict

**CONDITIONAL APPROVE, split in two.** Mirror and input are
different authorities and must not ship as one flag:

1. **Serial mirror (output only): APPROVED** for a validation
   profile, subject to §4. It adds disclosure, not control. Its
   main risk is evidence forgery (§3.2), which is manageable with
   framing + claim scoping, and it is the half that actually
   improves evidence quality.
2. **Serial input: APPROVED ONLY as a validation-profile
   facility**, subject to every condition in §5, and **REJECTED
   for any release/default profile** in its proposed form. Serial
   input is unauthenticated shell access for whoever holds the
   host chardev. That is exactly what a scripted validation run
   wants and exactly what a shipped OS must not have. If a future
   product wants a serial console, it needs an authentication /
   session design of its own; this review does not bless one by
   the back door.
3. **Authority placement: the console server is the entry point,
   not the authority holder.** Bytes must enter the shell through
   the same console-owned queue and signalling as PS/2 input
   (§5.2), but the UART IoPort/IRQ authority must sit in a small
   dedicated driver thread with its own cspace root, modelled on
   the wave47 keyboard driver — **not** be added to the console
   server, which already holds the framebuffer untyped (local
   slot 21) and would become parser-exposure × framebuffer ×
   shell-input in one task. Likewise the shell itself must gain
   **no** new cap, slot, or syscall path: from the shell's side,
   Route B input must be indistinguishable from keyboard input.

Any implementation that (a) enables input at runtime rather than
compile time, (b) puts UART ports in the console or shell task,
(c) mirrors raw unsanitised bytes, or (d) can be present in a
release image without an explicit, labelled opt-in, is **not**
covered by this approval and needs a fresh review.

## 1. Ground truth in this tree

Verified by reading the code at the base SHA; the design must
fit these facts, not the other way round.

- **Shell I/O today.** Input: PS/2 IRQ1 → keyboard driver
  (dedicated root, init slot 94; locals 1 IRQ-notif wait, 2 IRQ
  ack, 3 console-notif signal; IoPort badge `0x0064_0060` =
  ports 0x60–0x64 enabled on its TCB) → kb shmem queue → console
  server forwards to shell p2c queue + signals shell notif →
  `shell_main` line editor. Output: shell c2p shmem → console
  server draws 8×16 glyphs to the GOP framebuffer. The only
  serial shell line is `[shell] online` via `SYS_PRINT`.
  (`init/src/main.rs`: `keyboard_driver_thread_entry`,
  `console_server_main`, `shell_main`; `init/src/runtime.rs`
  slot canon; Lane 1 procedure §1.)
- **Console server authority today.** Dedicated cspace root
  (init slot 1001, radix 11), locals: 0 = self-copy of root,
  10 = console notif wait, 11 = shell notif signal, 21 =
  framebuffer untyped (retyped per page into IoMem + mapped WC
  at 0x9000_0000). It is already a high-value task. Adding UART
  IoPort + IRQ4 to it concentrates three unrelated device
  authorities in the task that also parses shell output bytes.
- **Shell authority today.** Dedicated root (init slot 2001,
  radix 6), locals 0 self, 10 wait, 11 console signal, 12 VFS
  send (WRITE only), 13 VFS reply (READ only), badge 0, no
  GRANT. Whoever can type at the shell can spend exactly this:
  today `ls`/`cat` over the VFS door, and after the wave48
  write door, `write` — i.e. durable file mutation once
  persistence lands. Shell access is therefore not a toy
  authority; it is the user authority of the Native Alpha.
- **Kernel owns COM1.** `kernel/src/serial.rs` is a TX-only
  16550 driver at 0x3F8; `init()` disables UART interrupts
  (IER = 0), enables FIFO, and the write path busy-waits on
  THRE under a spinlock with interrupts masked
  (`serial_print!`). There is **no RX path at all** — no
  `read_byte`, no RX buffer, no consumer. IRQ4 is routed in the
  IOAPIC to vector 36 (`kernel/src/arch/x86_64/mod.rs`) but
  nothing in the tree binds or services it as a serial
  interrupt; the UART never raises it with IER = 0. Route B
  input therefore needs a new RX mechanism, not a switch flip:
  either a user-space driver with IoPort 0x3F8–0x3FF + IRQ4
  caps (preferred, §5.2), or kernel RX code (rejected, §6).
- **`SYS_PRINT` is ambient and unauthenticated.** The handler
  (`kernel/src/syscall/mod.rs`, `SYS_PRINT` arm) copies up to
  4096 bytes from user memory and prints them; it performs **no
  capability check**. Any thread in any cspace can emit arbitrary
  bytes to the serial log, including bytes that look exactly
  like boot markers, mirror frames, prompts, or a validation
  nonce. This is pre-existing (the whole serial evidence chain
  already lives with it; Lane 9 anchoring stops substring
  forgery, not source forgery), but Route B raises the stakes:
  mirrored shell output becomes claim-bearing evidence, so its
  framing must assume a hostile in-guest printer (§4.2).
- **Charset asymmetry.** The PS/2 map (`init/src/kbd_map.rs`)
  can only produce a–z, 0–9, space, `\n`, `\x08`. The line
  editor (`init/src/shell_lineedit.rs`) accepts far more:
  printable ASCII 0x20–0x7E, Ctrl-C/Ctrl-L/Ctrl-A/Ctrl-E,
  CSI/SS3 arrows and history. Serial input can therefore reach
  editor states and shell inputs (slash/dot paths, uppercase,
  escape sequences, history recall) that the physical keyboard
  path cannot produce today. That is useful for validation and
  must be a conscious, documented widening — a Route B transcript
  does **not** prove those inputs work via PS/2, and vice versa.
- **Queues are small and lossy.** kb queue, shell p2c and c2p
  are 128-entry shmem rings; push-when-full drops silently
  (`con_shmem_push` returns false, caller ignores). A serial
  sender can outrun the console/shell trivially; dropped bytes
  mid-command produce mangled commands, not errors. The
  validation script's wait-for-prompt discipline (Lane 1 §4)
  is a correctness requirement, and flood behaviour is a DoS
  surface (§3.4).
- **Profile machinery.** `init/Cargo.toml` features today:
  `default = ["experimental-multiprocess"]`, plus
  `r01c2-runtime`. There is no existing "validation profile"
  concept, no release-image gate that enumerates init features,
  and ESP/image pins are manual (Lane 9). "Off in release" is
  therefore something the implementation must *build and
  prove*, not a property it inherits (§5.1).

## 2. What Route B changes, in authority terms

| | Before | After mirror | After input |
|---|---|---|---|
| Who can read shell output | holder of the display / screendump | + holder of serial log/chardev, forever (logs persist, get pasted, get hashed into evidence) | same |
| Who can drive the shell | holder of PS/2 keyboard (QEMU monitor `sendkey`, or physical) | unchanged | + holder of serial chardev (stdio, pty, unix socket, **TCP if so configured**) |
| New caps | — | none if mirror reuses `SYS_PRINT` from console | IoPort 0x3F8–0x3FF + IRQ4 notif/ack somewhere |
| New parser exposure | — | framing/sanitiser in console | UART RX byte stream → line editor, untrusted, unauthenticated |
| Evidence value | pixels + OCR | anchored byte transcript (forgeable by in-guest printer, §3.2) | scriptable, repeatable runs |

The one-sentence summary for the architect: **mirror trades
confidentiality of shell I/O for evidence quality; input trades
the shell's user authority to whoever holds a host file
descriptor.** Both trades are acceptable inside a labelled
validation run on an operator-controlled VM. Neither is
acceptable silently, by default, or in a release image.

## 3. Threats

### 3.1 Unauthenticated remote shell (input)
QEMU serial chardevs are routinely exposed beyond the operator:
`-serial tcp:...,server`, shared CI logs with input echo,
pty handed to another process, `socat` bridges, cloud serial
consoles. With Route B input compiled in, any of those is a
login-free shell with VFS write authority. There is no
password, no session, no rate limit, and no audit distinction
between operator-typed and attacker-typed commands — they are
the same bytes in the same queue. Mitigation is entirely
profile/host-side (§5.1, §5.5); the guest cannot distinguish.
This is the reason input is validation-only.

### 3.2 Evidence forgery (mirror, and input echo)
Three distinct forgers, all realistic:
- **In-guest printer:** any compromised or merely buggy
  component can `SYS_PRINT` a fake mirror frame containing the
  run nonce and a prompt, without the shell doing anything.
  Anchored matching does not help; the forged line *is*
  anchored. Defence is framing that a printer cannot predict
  (§4.2) plus claim scoping that admits the residual.
- **Shell output itself:** `echo <nonce>` and `cat` of a file
  containing marker-shaped text put attacker-chosen bytes into
  the mirror stream. If mirror frames are not length-prefixed
  or escaped, shell output can break out of its frame and forge
  subsequent frames (log injection). The validation script
  deliberately echoes a nonce; a hostile file must not be able
  to echo a *second*, fake prompt.
- **Host-side:** whoever holds the chardev can inject input
  and also write to a `stdio`/pty log. Sidecar + hashes
  (Lane 1 §6) bound this to the operator; the run must record
  chardev type so a TCP-exposed run can never be presented as
  equivalent to a unix-socket run.

### 3.3 Disclosure (mirror)
Mirrored output includes file contents (`cat`), telemetry
(`mem`), capability layout (`cap`), thread layout (`ps`), and
every future verb's output, into a log that outlives the run
and is designed to be retained and shared as evidence. Today
that data is pixels on a framebuffer; after mirror it is
grep-able text in CI artifacts. For validation this is the
point. It must still be labelled, and the mirror must never be
on in a profile where shell output could contain real user
data — which, once persistence + write land, is any profile a
human actually uses.

### 3.4 Denial of service / wedging
- RX flood: IRQ4 storm or a sender blasting bytes fills the
  128-entry queues; console/shell drop bytes silently, commands
  mangle, and the driver thread can starve the console it feeds.
  The driver must drain bounded work per IRQ, ack promptly, and
  drop (counted) rather than block (§5.3).
- Mirror back-pressure: `SYS_PRINT` busy-waits on THRE under
  the kernel serial spinlock with interrupts masked. Mirroring
  every shell byte through it couples shell/console progress to
  UART TX speed and to every other serial printer; a wedged or
  absent chardev reader can stall the console server and thus
  the framebuffer path too — Route B must not be able to break
  Route A/product output. Bounded, droppable mirror writes
  only (§4.3).
- Interleaving: PS/2 and serial input racing into one line
  editor produces interleaved commands neither sender typed.
  For validation, exactly one input source must be live per
  run, or the transcript is uninterpretable (§5.4).

### 3.5 Charset / editor widening
Serial bytes reach editor features PS/2 cannot (arrows,
history, Ctrl-C abort, full printable ASCII incl. `/`, `.`,
`-`, uppercase). Risks: (a) validation claims silently
generalising from serial-reachable inputs to keyboard-reachable
ones; (b) escape-sequence parser state (CSI split across
reads) exercised by a hostile sender in ways host tests pinned
but guest wiring may not; (c) control bytes (0x03, 0x0C) with
side effects (abort, clear) injected mid-script. All bounded
by the line editor's existing invariants (no ESC/`[` in the
line buffer, LINE_MAX 128) — the driver must feed bytes through
the editor, never around it (§5.2).

### 3.6 Profile escape
The classic failure: validation flag enabled in a build that
then becomes the release/ESP image, or enabled by a boot
argument / environment / QEMU fw_cfg that an attacker or a
stale script can set. Compile-time-only, default-off,
gate-checked (§5.1) or it does not land.

### 3.7 UART hardware authority
IoPort 0x3F8–0x3FF is not just "read bytes": the holder can
reprogram baud/FIFO/modem control, enable loopback, toggle
DTR/RTS, and transmit arbitrary bytes onto the serial line —
i.e. forge kernel log output at the wire level, indistinguishable
from `serial_print!`. That is why the ports go to a dedicated
minimal driver (§5.2), never to console/shell, and why the
driver's TX use must be nil: it must not write the data
register at all. (Mirror TX stays on `SYS_PRINT` from console,
so the driver needs no transmit path; if a future design wants
driver-side TX, that is a new review.)

## 4. Mirror conditions (output)

1. **Separate flag.** `serial-mirror` (name illustrative) is
   its own init feature, not implied by input and not implying
   it. Mirror-only builds are the preferred validation
   configuration when Route A supplies input: sendkey in,
   anchored transcript out, no new input authority at all.
   The architect should consider whether input is needed at
   all once mirror exists — Route A + mirror may carry every
   claim Route B was for, at a fraction of the authority.
2. **Framing that resists forgery and injection.** Mirror
   output is emitted by the console server as it pops shell
   c2p bytes, framed per line (or per prompt-bounded chunk)
   with: a fixed prefix, a per-boot unpredictable tag (e.g.
   derived from a boot nonce the console prints once at
   startup in a labelled line — a forger who can read serial
   can still copy it, so this raises the bar for blind
   in-guest forgery, it does not create authentication; say so
   in the claim), byte length, and escaping of `\r`, `\n`,
   ESC and non-printables in the payload so shell output
   cannot terminate or fake a frame. Raw byte-for-byte mirror
   ("just SYS_PRINT what the shell printed") is **rejected**:
   it makes `cat` of a crafted file a marker-forgery primitive
   against Lane 9's anchored parsers.
3. **Bounded and droppable.** Mirror writes are capped per
   console wake (bytes and `SYS_PRINT` calls), never block the
   framebuffer path indefinitely, and drop-with-counter under
   back-pressure rather than stalling. A dropped mirror frame
   must be visible as a gap (sequence number per frame), so a
   transcript with holes cannot pass as complete.
4. **Labelled.** First mirror frame of a boot states the
   profile (`[serial-mirror] validation profile, mirror=on
   input=off|on, tag=...`); sidecar records feature set,
   chardev type, and mirror tag. A transcript without the
   label line is not Route B evidence.
5. **No new disclosure beyond shell output.** Mirror emits
   shell c2p bytes only — not kb input echo beyond what the
   shell itself repaints, not console internals, not other
   tasks' output. Input bytes are never mirrored by the driver
   (echo, if any, is the shell's own repaint, already in c2p).

## 5. Input conditions

### 5.1 Profile discipline (the release-off requirement, made checkable)
- Compile-time init feature (illustrative name
  `serial-input-validation`), **not** in `default`, not
  enabled by any other feature, not runtime/boot-arg/fw_cfg
  switchable. Enabling it must require rebuilding init.
- A gate (Lane 9 check-all or pre-push tier) proves the
  negative: default/release init artifact contains no serial
  driver entry symbol / label string, and the feature list of
  the shipped ESP payload is recorded. "Off in release" that
  no gate checks is a hope, not a property.
- Validation images are named/labelled as such in sidecar and
  boot log first lines; a validation-profile boot must be
  recognisable from its serial log alone, before any shell
  interaction.
- Input feature implies mirror labelling (§4.4) even if
  mirror framing is off, so an input-capable boot can never
  masquerade as a product boot in a retained log.

### 5.2 Entry point and authority placement
- **Logical entry: console server queue.** Serial bytes enter
  the kb→console→shell p2c path exactly as PS/2 chars do:
  same queue, same console forwarding, same shell signalling,
  same line editor. No second queue into the shell, no direct
  driver→shell channel, no shell cap/slot/syscall change.
  Shell cspace canon (0/10/11/12/13) is untouched; slot-canon
  gate must pass unchanged for shell and console.
- **Physical authority: dedicated driver thread.** Modelled
  on the keyboard driver: own radix-6 root, locals = IRQ4
  notif wait, IRQ ack, console notif signal, and nothing else.
  IoPort cap badge exactly 0x3F8–0x3FF (start/end encoding as
  KB's `0x0064_0060`), enabled on the driver TCB only via
  `SYS_IOPORT_ENABLE` at spawn, fail-closed: any mint/copy/
  enable failure aborts driver spawn and logs, never falls
  back to console-held ports or polling from init.
- **Console gains nothing.** No IoPort, no IRQ cap, no new
  local slots in the console root. If the implementation finds
  itself copying a cap into `CPTR_CON_CSPACE_ROOT`, it has
  departed from this review.
- **Driver minimality.** The driver reads LSR/RBR, pushes
  bytes to the kb queue, signals console, acks IRQ. It never
  writes the UART data register (§3.7), never interprets
  bytes beyond the charset filter (§5.3), holds no VFS/registry/
  endpoint caps, and shares no writable frame with the shell.
  Its only shared writable state is the kb queue frame it
  already shares with the KB driver/console by design.
- **Kernel unchanged.** No kernel RX buffer, no new syscall,
  no `SYS_PRINT` change. If IRQ4 binding needs kernel work
  beyond existing IRQ cap mint/bind/ack machinery, that work
  is reviewed separately; do not grow the kernel for a
  validation facility.

### 5.3 Byte discipline
- **Charset filter in the driver**, defaulting to the editor's
  safe set: printable ASCII, `\n`, `\r` (normalised to `\n`
  or dropped — pick one, pin it; CRLF must not double-submit),
  `\x08`/`0x7F` backspace. Everything else — other C0 controls
  incl. Ctrl-C/Ctrl-L, ESC sequences, high bytes — is dropped
  and counted **unless** a script explicitly needs it, in
  which case the widening is named in the run sidecar and the
  claim. Rationale: validation scripts need commands, not
  terminal control; every admitted control byte is editor
  surface a hostile sender also gets.
- **Bounded drain:** at most N bytes (suggest ≤128, one queue
  depth) per IRQ wake, then ack and re-wait; queue-full drops
  are counted and the count is printable in the boot/run log
  on demand or at driver start/stop markers. No unbounded
  loop on LSR data-ready.
- **No echo, no prompt, no banner from the driver.** Anything
  the operator reads back came from shell→console→mirror, so
  the transcript proves the shell path, not the driver.

### 5.4 Single-source runs
A validation run declares its input source (PS/2 via sendkey,
or serial) in the sidecar; the other source is quiesced
(no sendkey during serial runs; serial sender silent during
Route A runs). Interleaved-source transcripts are invalid
evidence. If both drivers are live in one build, that is fine;
both *used* in one claimed run is not.

### 5.5 Host-side requirements (runner, Lane 6/9 scope)
- Chardev must be operator-private: unix socket with
  restrictive permissions or stdio/pty owned by the runner.
  TCP chardev in a claimed run invalidates the claim unless
  the report explicitly scopes it as network-exposed.
- Runner records chardev type/path, feature set, image SHA,
  mirror tag, nonce, and input source in the sidecar
  (extends Lane 1 §6.1). Serial log + transcript hashed as
  before; anchored judging unchanged.
- Runner must not auto-send input before the labelled
  mirror/profile line and shell prompt are observed
  (Lane 1 §3 prompt discipline applies unchanged).

## 6. Alternatives considered and rejected

- **Kernel serial RX + syscall to console/shell.** Grows the
  TCB and the ABI for a validation facility; kernel byte
  queue becomes a permanent input authority every future
  profile inherits. Rejected.
- **Console server holds UART ports directly.** Fewer moving
  parts, wrong concentration (§1, §3.7): framebuffer untyped
  + shell-output parser + UART + IRQ in one task, and console
  wake loop (wait on notif) does not fit IRQ-driven RX without
  restructuring the product path. Rejected.
- **Shell reads serial itself** (new cap/slot in shell root).
  Changes the shell's authority canon for a test harness and
  creates a second input path bypassing console queueing and
  the editor's single entry. Rejected outright.
- **Runtime toggle** (boot arg, fw_cfg, syscall, registry
  flag). Anything switchable at runtime is switchable by
  whoever controls boot/host config, and invisible in the
  artifact. Rejected; compile-time only.
- **Raw mirror.** Rejected in §4.2 (log injection).
- **Mirror+input as one flag.** Rejected in §0: mirror-only
  is strictly safer and may suffice with Route A input.

## 7. Required pins / evidence before first claimed Route B run

Host pins (r01a or fixture, per Lane 8/9 discipline):
1. Default init build: no serial driver symbol/label; gate
   fails if the validation feature leaks into default/release.
2. Slot canon: shell and console locals unchanged; driver
   root locals exactly {wait, ack, console-signal}; IoPort
   badge exactly 0x3F8–0x3FF; no GRANT on any new cap.
3. Charset filter table: admitted/dropped per byte class,
   CRLF single-submit, ESC/control/high-byte drops counted.
4. Mirror framing: payload containing `\n`, prefix-shaped
   text, nonce-shaped text, ESC, and 4096+ bytes cannot forge
   or split a frame; sequence gaps detectable; length cap.
5. Bounded drain + queue-full drop counter; driver never
   writes UART data register (census/wiring pin on port
   writes, KB-driver style).
6. Fail-closed spawn: mint/copy/enable failure ⇒ no driver,
   labelled log line, console/shell unaffected.

Guest evidence (per Lane 1 §6, plus):
7. Boot log shows validation-profile label + mirror tag
   before prompt; sidecar matches (features, chardev, source).
8. Two consecutive passing runs, same SHA/profile, nonce and
   prompt-count discipline as Route A; claim scoped
   "(accel, route B, mirror on/off, input source, variant)".
9. Negative control: with input feature compiled out (same
   tree), serial bytes sent to the chardev produce **no**
   shell action — the release-off property observed in guest,
   not just asserted in build config.
10. Flood control: a burst larger than queue depth mangles
    at most the current line, shell survives, drop counter
    moves, subsequent clean command succeeds.

## 8. Residuals accepted under this approval

- In-guest `SYS_PRINT` forgery of mirror frames remains
  possible for a component that can read the boot tag from
  serial or guess framing; framing + nonce + prompt counting
  make blind forgery hard and detected-inconsistency likely,
  not impossible. Route B evidence is therefore *operator-
  trusted*, same class as all current serial evidence. Fixing
  `SYS_PRINT` ambient authority is a separate, larger item
  (cap-gated print or per-task prefix enforced in kernel) —
  recommended for the threat-model backlog, not a Route B
  blocker.
- Operator/host compromise is out of scope: whoever holds
  the chardev and the image can fake a run. Sidecar + hashes
  + two-run discipline are the bound.
- Charset widening vs PS/2 (§3.5) means Route B claims must
  never be worded as keyboard-path claims.
- Mirror disclosure (§3.3) is accepted for validation
  profiles only; any future always-on mirror in a product
  profile needs its own review.

## 9. Decision summary for the architect

1. Split flags: mirror and input separately gated; prefer
   mirror-only + Route A input if it carries the claims.
2. Input is validation-profile-only, compile-time, default
   off, gate-proven absent from release; no runtime toggle.
3. Bytes enter via console queue; authority sits in a
   dedicated minimal driver (own root, IoPort 0x3F8–0x3FF,
   IRQ4, console signal, no TX); console and shell gain
   nothing.
4. Mirror is framed/escaped/sequenced/labelled, bounded and
   droppable; raw mirror rejected.
5. Charset-filtered, bounded-drain, counted drops; single
   input source per claimed run; private chardev only.
6. Pins §7.1–7.6 and guest evidence §7.7–7.10 before the
   first Route B claim; claim wording scoped per Lane 1 §6.7.

Honest status: review of a design, against code read at
`cab6727e7`. Route B does not exist in this tree; nothing here
is implemented, built, booted, or interactively validated.
