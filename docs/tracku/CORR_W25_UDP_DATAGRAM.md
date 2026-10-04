# CORR-W25 UDP-DATAGRAM -- corrective leg

Lane `corr-w25-udp-datagram` (corr/w25-udp-datagram off
origin/wave1/integration @22d761b78, the tip carrying the
review's merge) closing the three note findings of the
hostile review `rev-w25-udp-datagram`
(`docs/reviews/REVIEW-W25-UDP-DATAGRAM.md`, verdict SOUND
-- 0c/0M/0m/3n). Zero edits to the review pin file's
`defect_*` assertions and zero edits to the review doc's
findings (append-only corrective addendum). Zero
`kernel/src`/`shared`/`libveridian` bytes; the `vmm_smoke`
delta is exactly the comment correction in
`vmm_smoke/src/linux_leg.rs`; the `tools` delta is exactly
the measured tx mark in `tools/linux-guest/src/net-init.c`;
the `init` delta is exactly the `init/src/loader.rs`
stage_span re-aim (the union moved it: the rebuilt ELF
measured demand 138 at lane tip -> band 3888..4026, then
the mount-fs/fileio/mmap merge union re-measured the fused
ELF at demand 140 -> band 3888..4028, arm recount
5_173 -> 5_218).

The F-REV-3 fix changes the persona's emitted program, so
the carrier was re-emitted on the merged tip
(`tools/run-w3-linux-guest-r2.sh --linux-guest-carrier
--cpu host --smp 1 --memory 768 --release --timeout 3600`,
same invocation family as the lane's own record): the
committed `kernel/logs/w25-udp-datagram/
carrier-release.host-smp1-m768.log` is the corrected
binary's own run, iter1 fields regenerated in its cmd.txt,
and every pin and surface that hashed the reviewed carrier
verbatim was re-aimed to the new emission -- never
weakened. The new carrier is sha256
`3999ab7a6cd97886a4676215bec19d38aaeb6d01e938c7eb6344cbe1d5fc3417`,
485,931 lines; the emitted mark reads `w25ud tx
nonce=0x25da1e05 len=10 lport=45209 rc=10 errno=0` --
the measured fields print the same values the literals
froze (the `lport` delta is the auto-bound ephemeral,
different on every run) -- what changed is that each
field is now measured, not authored.

## The rev2/rev3 pin-shape caveat (read first)

`defect_n_w25ud_rev2_nonce_template_overclaim` and
`defect_n_w25ud_rev3_tx_mark_literal_fields` cannot pass
under any honest tree state. Each carries re-anchors that
needle the defect evidence itself on the same surface its
FIXED assert cleans: rev2 requires
`leg.contains("template could never carry the guest's
drawn value")` while its FIXED assert requires
`!leg.contains("could never carry the guest's drawn
value")` -- the first string literally contains the
second; rev3 requires
`init.contains("\"nonce=0x25da1e05 len=%u lport=%u \"")`
while its FIXED assert requires
`!init.contains("nonce=0x25da1e05 len=%u")` -- again the
anchored string contains the forbidden substring (its
`(unsigned)sizeof req` re-anchor is the same removed
literal). The four conditions per pin are mutually
exclusive, so rev2 and rev3 fail their re-anchors at head
where they failed the FIXED assert at base: red-by-shape.
The semantic obligations -- honest mechanism wording, no
compile-time literals among measured fields -- are met by
real change below and re-derived in
`corr_rev2_ans_comment_names_echo` and
`corr_rev3_tx_mark_measured`; re-aiming the re-anchors is
an integrator-owned heal on the frozen review file (the
corr lane never edits `defect_*` assertions). The class is
named in the addendum, the TRACK-U corr row, and the
sidecar's EXPECTED-RED list.

## Finding -> fix map

**F-W25UD-REV-1 (n) -- the TRACK-U row claimed "11 tests";
the pin file carries 10.** `TRACK-U-NATIVE-USERLAND.md`'s
`| w25-udp-datagram |` row ended its host-pins cell with
"11 tests" while
`kernel/tests/r01a-host/src/r_w25_udp_datagram.rs` carries
exactly 10 `#[test]` functions (the lane's own sidecar
recorded "own 9/10 green"). CLOSED: the cell now names the
real count (`; 10 tests |`) and the row's Re-aim cell
carries the correction provenance naming the merged claim
verbatim (`the merged row claimed 11 tests`) -- the
defect pin's `row.contains("11 tests")` re-anchor keeps an
honest anchor while its FIXED assert
(`row.contains("10 tests")`) holds on the corrected count,
so `defect_n_w25ud_rev1_tracku_pin_count_off_by_one` flips
green by real change. Re-derived in
`corr_rev1_tracku_count_corrected` (the count recomputed
from the pin file, the cell terminator checked, the
provenance label verified).

**F-W25UD-REV-2 (n) -- the `W25UD_ANS` comment overclaimed
nonce unpredictability.** "a staged template could never
carry the guest's drawn value" was false two ways: the
nonce is not drawn at runtime (it is the compile-time
constant `0x25da1e05` baked into the persona's `req[]`),
and a staged template authored in the same tree could
trivially carry it. CLOSED in
`vmm_smoke/src/linux_leg.rs`: the comment now names the
real mechanism -- the dispatch arm reads the nonce out of
the request's own bytes (`m[W25UD_REQ.len()..]`) and
copies it into the reply, and the guest memcmp's the echo
against its own `req + 6` -- bound by extract-and-echo,
not by nonce secrecy (the constant is disclosed
explicitly). The sibling `W25UD_REQ` comment's
"guest-drawn nonce" wording is corrected to "the lane
nonce". Re-derived in `corr_rev2_ans_comment_names_echo`
(overclaim gone, mechanism named, the arm's extraction
site `m[W25UD_REQ.len() + 3]` and the guest's
`memcmp(rb + 11, req + 6, 4)` re-read from source).

**F-W25UD-REV-3 (n) -- `w25ud tx` printed compile-time
literals among measured fields.** The persona's tx mark
printed `nonce=0x25da1e05 len=%u` where both fields were
constants (the format literal and `sizeof req`); a stubbed
or doubled send would print identical numbers. CLOSED in
`tools/linux-guest/src/net-init.c`: the mark now prints
`nonce=0x%08x len=%zd lport=%u rc=%zd errno=%d` where
`nonce` is extracted from `req[6..10]` BE32 (a buffer
rewrite or a different request would change it) and `len`
is `sr`, the sendto() result itself (a short or failed
send prints itself). `lport`/`rc`/`errno` were measured
already. The emitted text prints the same values on this
run (`nonce=0x25da1e05 len=10`, the `lport` field the
run's own auto-bound ephemeral 45209). The impl pin's
`guest_init_wired` needles were re-aimed to the derived
format (`nonce=0x%08x`, `(unsigned)req[6] << 24`), never
weakened. Re-derived in `corr_rev3_tx_mark_measured` (the
literal gone, the derivation re-read operand-by-operand,
the carrier mark decoded field-by-field: the printed
nonce equals the request payload's own nonce bytes and
`len` equals `rc`).

## Carrier re-emit + re-aim map

- `kernel/logs/w25-udp-datagram/
  carrier-release.host-smp1-m768.log` -- re-emitted on the
  merged tip by the recorded invocation family
  (nested-VMX KVM backend this run); sha256
  `3999ab7a6cd97886a4676215bec19d38aaeb6d01e938c7eb6344cbe1d5fc3417`,
  485,931 lines, all ten w25ud marks re-verified verbatim
  (req :418443 -> staged :418444 -> tx :420351 ->
  req=hex :421607 -> rx+peer :422951 -> ans=hex :424439
  -> ok :425519 -> udpdump row `:B099` :432765 -> close
  :436807 -> census :485905; the early all-zeros
  emission :35874). Its `*.cmd.txt` iter1 fields
  (`iter1_log_sha256`, `iter1_terminal_marker=observed`,
  `marker_misses=0`, `exit_status=0`) are regenerated by
  the runner itself.
- `kernel/tests/r01a-host/src/r_rev_w25_udp_datagram.rs`
  -- the non-defect asserts re-aimed to the new emission:
  `carrier_identity` (sha + 485,931 + iter1 needle),
  `datagram_chain_verbatim` (`sport=45209`, `lport=45209`),
  `guest_stack_ledger` (`45_209`, `00000000:B099`),
  `loader_arm_and_stage_span` (merged-union 4028 band +
  `=> 5_218` recount); defect_* fns untouched.
- `kernel/tests/r01a-host/src/r_w25_udp_datagram.rs` --
  `guest_init_wired`'s source needle re-aimed to the
  derived mark format (stronger: it now pins the measured
  shape).
- `kernel/logs/solo-integration/w25-udp-datagram.cmd.txt`
  -- the committed-log sha/line claims updated with
  re-aim provenance.
- TRACK-U rows -- the impl row carries the F-1 count
  correction + provenance and the `B0FA`/`45306`
  ephemeral re-aimed to `B099`/`45209`; the rev row's
  carrier sha/line cites/ephemeral/loader claims
  re-aimed to the new emission with provenance.
- `init/src/loader.rs` -- the rebuilt union ELF measured
  demand 138 at lane tip (121 PT_LOAD = 97+13+11, the second
  LOAD one page over the recorded 120): `stage_span` limit
  4025 -> 4026 with a corr re-aim provenance block. The
  mount-fs + fileio + mmap merge then unioned the lanes'
  provenance blocks and re-measured the fused union ELF at
  demand 140 (123 PT_LOAD = 99+13+11) -> `limit: 4028` with
  the union re-aim comment, census arm `=> 5_173` ->
  `=> 5_218` live recount. The lane's vmm_smoke delta is
  comment-only and the persona rides the initramfs (not the
  ELF's PT_LOADs), so the lane-tip +1 page was rebuild
  drift and the unioned +2 LOAD1 pages are the merged
  lanes' own growth, honestly named. The lib.rs
  expected_count arm and the rev pin's non-defect
  `loader_arm_and_stage_span` were re-aimed to the merged
  band + recount.
- `docs/reviews/REVIEW-W25-UDP-DATAGRAM.md` -- findings
  untouched; the corrective addendum records the re-emit.

## Discipline kept

- Zero `kernel/src`/`shared`/`libveridian` bytes; `init`
  delta is exactly `init/src/loader.rs` stage_span re-aim
  (the union moved it: demand 137 -> 138 at lane tip ->
  140 on the merged-union ELF, band 3888..4028, arm recount
  5_173 -> 5_218).
- Zero edits to `defect_*` assertions or the review doc's
  findings; the addendum is append-only and marked.
- Emitted mark fields measure the same values on this
  run (only the auto-bound ephemeral differs); the
  re-emit proves the corrected binary produces the
  pinned exchange.
- Re-aims are provenance-tagged (`Re-aim
  (corr-w25-udp-datagram): ...`), never weaken.
- Sibling pins that trip on this lane's own append or the
  re-emitted carrier are classified EXPECTED-RED in the
  sidecar, never chased.
- US-ASCII throughout.

## Gates

- Paired pin suite base (`22d761b78` detached worktree)
  vs head: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib`, sorted
  FAILED-name comm diff -- the defect flips and any new
  reds are classified.
- `bash tools/check-abi-freeze.sh` -- real exit code
  recorded.
- `cargo build -p vmm_smoke --target x86_64-unknown-none
  --release --features w22-virtio-console` (the carrier
  run rebuilds it too).
- `gcc -static -O2 -fsyntax-only tools/linux-guest/src/
  net-init.c` -- clean.
- `rustfmt --edition 2021` on the touched .rs files.
- Loader census arm: `init/src/loader.rs` live recount vs
  the `=> 5_173` arm (re-aimed only if the union moved
  it).
- Carrier re-emit: `tools/linux-guest/build.sh` +
  `tools/linux-guest/pack-net-initramfs.sh` +
  `tools/run-w3-linux-guest-r2.sh --linux-guest-carrier
  --cpu host --smp 1 --memory 768 --release --timeout
  3600` -> new carrier + regenerated iter1 fields.
- Verbatim tails + EXPECTED-RED in
  `kernel/logs/solo-integration/corr-w25-udp-datagram.cmd.txt`;
  gate logs under `kernel/logs/corr-w25-udp-datagram/`.
