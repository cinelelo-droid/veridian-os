# REVIEW: W14-CONSOLE-ECHO -- hostile independent review

Lane reviewed: `feat/w14-console-echo` (PR #187) -- the guest
console echo end-to-end leg, census'd at the boot frontier.
Reviewed at fused head `b8563d097` (impl fused with the
`origin/wave1/integration` review-start tip `220ecf982`;
OURS-additive union, both sides kept sorted). Read-only on
production + lane files; this lane adds review files only.

## Verdict: REVISE -- 0c / 1M / 0m / 4n

The leg itself is honest and re-derives clean: the carrier log
is committed AND sha256-paired (the F-W14BE-REV-1 lesson held),
the PARKED-AT-FRONTIER attribution is verbatim true (halt in
`kernel_init` post-`Freeing unused kernel image` at the exact
`sti;hlt` site w15 pinned, `0xffffffff819d2a1e`), the input arm
re-derives verbatim (one `queue_input(` producer, RDAI+RTE[4]
composite gate, RXQ_CAP=32, one byte per serviced exit), the
seven-field census prints at both claimed call sites, the
diff3-conflict heal at lib.rs END was a real leaked block on the
impl's base, and the scope is zero `kernel/src`+`shared` bytes.
What does NOT hold: the "parked verbatim" rationale cites the
WRONG initramfs payload and the "no getty or `/bin/sh`" claim is
false for the artifact the carrier actually boots; `init_seen`
is a dead-by-construction census field on this payload; the
token scan covers only one of the two staged scripts; the
`.gitignore` lane negation every sibling carrier lane carries
never landed; and `tx_echo` names echo-class while measuring
post-drain TX.

## Re-derivations (zero trust, against committed artifacts)

### Claim: PARKED-AT-FRONTIER census attribution -- SOUND

`kernel/logs/w14-console-echo/carrier-release.host-smp1-m768.log`
(160,258 lines, committed, `iter1_log_sha256` pairs the committed
bytes byte-for-byte -- recomputed locally):

- `:159878` `[guest] [  454.855282] Freeing unused kernel image
  (initmem) memory: 2636K` -- the last guest line.
- `:159894` `[vmm_smoke] w4 guest halt after exits=30852`;
  `[HYP] VM-exit reason=0xc qual=0x0 rip=0xffffffff819d2a1e` --
  the same `sti;hlt` safe_halt site `r_w15_initramfs_console`
  pins by disassembly; `w9 halt: rip=0xffffffff819d2a1f` on the
  resume window.
- `[vmm_smoke] w13 script armed n=` is ABSENT from the whole
  log; `:160249` `w13 done: rx_delivered=0 rbr_reads=2 oe=0
  irq_edges=0 inj4=0 armed=0` corroborates: the composite arm
  never opened, `W13_SCRIPT` never queued, `rx_in=0` is honest.
- `rx_rd=2` is the guest 8250 probe's RBR reads (`Serial:
  8250/16550 driver` at `:149667`, `ttyS0 at I/O 0x3f8 (irq = 4
  ...) is a 16450` at `:150683`).
- The `w14 echo done:` ledger line prints at BOTH sites verbatim
  (`:160001` inside the halt arm, `:160250` after `w9 halt loop
  bound: 48`), then `:160258` `exiting; teardown via
  SYS_PROCESS_EXIT` -- the honest terminal marker.
- Run record `carrier-release.host-smp1-m768.cmd.txt` is
  runner-shaped honest (mode=linux-guest-carrier, smp=1,
  memory_mib=768, marker_misses=0, exit_status=0; same-second
  timestamps are the runner's post-run record block, adjudicated
  in the blk-e2e review).
- Nuance: the log proves the composite gate never opened; the
  census carries no rdai/RTE split, so WHICH conjunct held shut
  is not separately evidenced (consistent with the impl pin's
  own note: "the kernel halts in kernel_init before the console
  open that would arm IRQ4").

### Claim: "same arm, zero new doors, RXQ_CAP=32, one byte/exit" -- SOUND

`vmm_smoke/src/linux_leg.rs` + `vmm_smoke/src/boot/uart16550.rs`:

- `queue_input(` appears exactly once in the leg (`:3149`),
  gated on `!w13_script_queued && uart_rx.rdai_armed() &&
  !decode_rte(UART_IRQ_PIN, rte).masked` -- the pinned W13 arm.
- The staged feed (`:3160`-`3170`, base-carried from
  w14-virtio-blk-e2e) gates on the IDENTICAL arm
  (`rdai_armed() && !decode_rte(...).masked`) and pushes via
  `queue_staged`, a thin `queue_input` wrapper
  (`uart16550.rs:219`-`221`) -- the same bounded accept, not a
  second door.
- `RXQ_CAP: usize = 32` (`uart16550.rs:116`); `advance()` moves
  at most one queued byte into RBR per call (LSR.OE + drop on
  unread RBR, non-FIFO semantics) and is invoked once per
  serviced exit (`:3123`-ish, inside the `Ok(())` arm).
- The lane's own diff adds ZERO producer sites: only the census
  fn, the echo-class gate, the two line scans, and the two call
  sites. Verified by merge-base..head diff (below).
- Model-driven: `queue_input` accepts `min(len, RXQ_CAP-pending)`
  and drops the remainder; `advance` delivers one byte per call.

### Claim: w14_echo_census 7-field ledger at halt arm + end block -- SOUND

`fn w14_echo_census(u, inj4, tx_echo, rx_lines, init_seen)` prints
seven fields: `rx_in` (`u.rx_delivered()`), `irq4`
(`u.irq_edges()`), `inj4`, `rx_rd` (`u.rbr_reads()`), `tx_echo`,
`rx_lines`, `init_seen`. Two call sites: inside the
`!halt_dumped` arm AFTER `w9_halt_census(&gmap, vcpu_cptr);`
(post-window -- the sibling rev pin's `arm..arm+400` latch
window still names `w9_halt_census`) and in the end-of-run
census block. Both prints observed in the log. One field is
dead-by-construction (F-2).

### Claim: getty/pty parked verbatim -- PARTIAL (F-1, F-2)

- live-pty: SOUND. The `.cmd.txt` QEMU command is
  `qemu-system-x86_64 ... -serial stdio ...` -- the veridian
  host console's serial, not the guest's emulated UART; no
  host-stdin -> guest-RBR plumbing exists in the leg (zero
  `stdin` references) and would need `kernel/src` bytes. The
  park name is honest.
- getty/shell: the rationale cites the WRONG ARTIFACT. Docs
  claim "the committed initramfs
  (`kernel/payloads/linux/initramfs.cpio`, the w15 build) carries
  a static marker/probe `init` ELF; there is no getty or
  `/bin/sh` in it". But `tools/run-w3-linux-guest-r2.sh` stages
  `target/linux-guest/initramfs.cpio` into the boot tar
  (`guest_dir="$project_root/target/linux-guest"`; the builder
  dies without it and this run completed) -- the LDD buildroot
  payload whose `/init` is a POSIX SHELL SCRIPT
  (`tools/linux-guest/rootfs-overlay/init`) that mounts
  devtmpfs, banners `veridian-ldd guest: /init reached
  (tools/linux-guest r38-6)`, and `exec /bin/sh < /dev/console >
  /dev/console 2>&1`. With the cmdline `console=ttyS0,115200`
  (last console= wins) `/dev/console` IS the guest UART: a live
  interactive shell would sit on it. The payload DOES contain a
  getty-class reader; it is simply never REACHED (kernel_init
  halts at the pinned safe_halt site before init execs). The
  observed park is real; the structural "no shell" claim is
  fabricated by conflating the w15 payload (which the carrier
  does not boot) with the LDD payload (which it does). F-1.

### Claim: base-carried diff3 fix at lib.rs END -- SOUND

At the impl's own base `62c42561f`, `lib.rs` really carried a
leaked diff3 conflict block at END (~`:16801`-`:16905`:
`<<<<<<< HEAD` / `||||||| merged common ancestors` /
`>>>>>>>>> Temporary merge branch 2` / `=======` /
`>>>>>>> origin/corr/ipc-fase6`). The impl resolved it to the
theirs-side union (all three ipc-fase6 decls; the HEAD side was
a strict subset) before appending its own decl. The wave1 tip
independently healed the same block (`a2cd6314f`), so the fused
head carries zero uncommitted markers and one copy of each
decl. The claim was real, not invented.

### Claim: stage_span 3976->3977 + loader size cell -- SOUND

Live `init/src/loader.rs`: `stage_span = {base: 3888, limit:
3977}`; the lane's own diff is the +7-line provenance block
only (the 3977 limit arrived via the corr-w14-virtio-blk-e2e
union and the comment says so). Live `wc -l` = 4,917; the
lib.rs census arm reads `"init/src/loader.rs" => 4_917` --
consistent at the fused head (authored 4_899 -> 4_905, re-aimed
again over the fused union, chain comments honest).

### Claim: carrier log committed -- SOUND with a gap (F-4)

The 160,258-line log is tracked and sha-pairs the record. But
`.gitignore` never gained the `!kernel/logs/w14-console-echo/**`
negation every sibling carrier lane carries (`w13phb :26`,
`w14ut :28`, `w14be :30`, `w14msix :32`) -- the file is
ignored-yet-tracked (committed under `git add -f` semantics);
future lane evidence under the directory stays ignored. F-4.

### Claim: zero kernel/src + shared bytes -- SOUND

Merge-base..head diff paths: `vmm_smoke/src/linux_leg.rs`,
`init/src/loader.rs`, `kernel/tests/r01a-host/src/{lib.rs,
r_w14_console_echo.rs}`, `docs/{adr,tracku}/W14_CONSOLE_ECHO.md`,
`TRACK-U-NATIVE-USERLAND.md`, `kernel/logs/**` only. Zero bytes
under `kernel/src/**` and `shared/**`; `vmm_smoke` is
test-domain.

## Findings

### F-W14CE-REV-1 (M) -- initramfs payload conflation ("no getty or /bin/sh" is false for the booted payload)

The "parked verbatim" rationale in `docs/tracku/W14_CONSOLE_ECHO.md`
(:34-36), `docs/adr/W14_CONSOLE_ECHO.md` (:59-63), the lib.rs END
comment, and the sidecar's MISSION STATE all describe
`kernel/payloads/linux/initramfs.cpio` -- the w15 static
marker-ELF payload. The carrier boots a DIFFERENT artifact:
`tools/run-w3-linux-guest-r2.sh` stages
`target/linux-guest/initramfs.cpio` (the LDD buildroot payload,
`tools/linux-guest/build.sh`) into the boot tar and dies without
it. That payload's `/init` is the committed shell script
`tools/linux-guest/rootfs-overlay/init` which execs `/bin/sh` on
`/dev/console` -- with `console=ttyS0,115200` last on the
cmdline, an interactive shell on the guest UART. A getty-class
reader exists; the boot simply never reaches it (the halt is in
`kernel_init` pre-init-exec, at `0xffffffff819d2a1e`). The park
is temporal, not structural -- the impl's own pin comment says
it correctly ("halts ... before the console open"). As written
the docs claim the echo leg could never have fired; in truth
the shipped payload would echo + reply had the boot reached
init. Correct state: the docs name the staged payload and its
real init shape (the LDD buildroot cpio, `/init` exec'ing
`/bin/sh` on `/dev/console`).

### F-W14CE-REV-2 (n) -- `init_seen` is dead-by-construction on this carrier

The census's seventh field scans `[guest]` lines for
`VeridianOS Linux guest init reached` -- a marker that exists
only inside `kernel/payloads/linux/initramfs.cpio`'s ELF (per
`r_w15_initramfs_console`'s own pin: 817,088-byte static ELF64
carrying the string). The staged LDD init prints
`veridian-ldd guest: /init reached (tools/linux-guest r38-6)`,
a string no leg scans. On the payload this carrier boots,
`init_seen` can only ever read 0 -- a structurally dead census
field presented as live evidence (the F-2 dead-field class from
the blk-e2e review). Correct state: the needle targets a marker
the staged payload emits, or the field is dropped/named dead.

### F-W14CE-REV-3 (n) -- the round-trip token scan covers only one of the two staged scripts

`w14_rx_lines` counts `[guest]` lines containing `w13-rx`. The
same wire carries the base-carried `W14_SCRIPT` (`echo
w14-probe`, `echo w14dd`, `echo w14-done`) staged on the
identical arm -- none of its tokens are scanned, so a w14
script round-trip cannot register in the ledger even though the
field's doc calls it "the byte stream's round-trip proof". The
coverage under-runs the name; `rx_in` likewise lumps both
scripts' deliveries so the echo leg cannot isolate its own
input bytes. Correct state: scan the staged scripts' tokens
too, or scope the field/doc to the w13 token verbatim.

### F-W14CE-REV-4 (n) -- `.gitignore` lane negation absent

The log IS committed and sha-paired (F-W14BE-REV-1 honored),
but the sibling convention -- a `!kernel/logs/<lane>/**`
negation comment (w13-pci-hostbridge :26, w14-userfault-thread7
:28, w14-virtio-blk-e2e :30, w14-virtio-msix :32) -- was not
followed: `git check-ignore` still matches the log via the
blanket `*.log`. Correct state: the negation line lands.

### F-W14CE-REV-5 (n) -- `tx_echo` names echo-class but measures post-drain TX

`w14_tx_echo` counts EVERY guest THR byte after
`rx_delivered()>0 && rbr_reads()>0` first holds. Once the gate
opens it never closes: post-input kernel console output (printk
continuing past the first drain) counts as "echo" though it is
neither termios ECHO nor a reader reply. The name and docstring
("the line discipline's ECHO plus any reader reply") overclaim
the measurement -- the counter is post-drain TX, not
echo-verified (the F-4 name-vs-measurement class from blk-e2e).
Correct state: rename the field honestly (e.g. post-drain TX)
or disclose the bound in the docs/comment.

## Severity ledger

| id | sev | claim |
|----|-----|-------|
| F-W14CE-REV-1 | M | wrong initramfs payload cited; "no getty or /bin/sh" false for the shipped init (execs /bin/sh on /dev/console) |
| F-W14CE-REV-2 | n | `init_seen` needle absent from the staged payload -- structurally permanent zero |
| F-W14CE-REV-3 | n | token scan covers only the w13 script's token; w14 script tokens ride the same wire uncounted |
| F-W14CE-REV-4 | n | `.gitignore` `!kernel/logs/w14-console-echo/**` negation absent |
| F-W14CE-REV-5 | n | `tx_echo` = post-drain TX wholesale, not echo-verified |

## Corrective addendum (corr-w14-console-echo)

The corrective lane `corr/w14-console-echo` (branched off this
review's head `a4a4335bc`; the `wave1/integration` tip `220ecf982`
is already inside via the review-start fuse `b8563d097`) lands the
fix each defect pin names -- all five `defect_*_w14ce_rev*` pins
assert the correct state and flip green with zero edits to this
file's findings or the review pin file.

| id | status | closure |
| --- | --- | --- |
| F-W14CE-REV-1 | CLOSED | the ADR + lane doc now name the staged payload `target/linux-guest/initramfs.cpio` (the LDD buildroot cpio `tools/run-w3-linux-guest-r2.sh` copies into the boot tar) and its real init shape (`/init` banners `veridian-ldd guest: /init reached`, then `exec /bin/sh` on `/dev/console` = ttyS0); the park is re-framed temporal (kernel_init halts pre-init-exec), not structural; the lib.rs END comment and the impl sidecar carry the same correction |
| F-W14CE-REV-2 | CLOSED | `init_seen` re-needled to `veridian-ldd guest: /init reached` -- the marker the staged payload's `/init` actually emits -- on both scan sites (line flush + tail flush); the impl pin's needle list re-aimed (tagged) to the same string |
| F-W14CE-REV-3 | CLOSED | `rx_lines` now scans every staged script's token: `w13-rx` plus `W14_SCRIPT`'s `w14-probe`/`w14dd`/`w14-done` on both flush sites |
| F-W14CE-REV-4 | CLOSED | `.gitignore` gained `!kernel/logs/w14-console-echo/**/*.log` under the w14 lane block (after the blanket `*.log`, matching the sibling lanes) |
| F-W14CE-REV-5 | CLOSED | `w14_tx_echo` keeps its pinned field name (the committed log's seven-field census line stays verbatim) and discloses the bound on every surface -- leg comments, census doc comment, ADR, lane doc, impl sidecar + impl pin header: post-drain TX whose gate never closes once open, post-input printk counts, not echo-verified |

Defect pins: `defect_m_w14ce_rev1_initramfs_payload_conflation`,
`defect_n_w14ce_rev2_init_marker_dead`,
`defect_n_w14ce_rev3_token_scan_partial`,
`defect_n_w14ce_rev4_gitignore_negation_absent`,
`defect_n_w14ce_rev5_echo_gate_semantics` -- green on the corr
tree via the artifact fixes above.
