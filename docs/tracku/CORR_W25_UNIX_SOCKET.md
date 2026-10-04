# CORR-W25 UNIX-SOCKET -- corrective leg

Lane `corr-w25-unix-socket` (corr/w25-unix-socket off
origin/wave1/integration @24dd6804f -- the tip IS the
review's merge) closing the six record/latent findings of
the hostile review `rev-w25-unix-socket`
(`docs/reviews/REVIEW-W25-UNIX-SOCKET.md`, verdict REVISE --
0c/0M/2m/4n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_unix_socket.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum). Zero `kernel/src`/`shared`/`init`/
`libveridian` bytes and zero `vmm_smoke` bytes; the `tools`
delta is exactly the w25ux persona pair
(`tools/linux-guest/src/w25-unix-uart.h` +
`tools/linux-guest/src/w25-unix-init.c`).

No corrective carrier re-run is owed: every fix is a
record-text correction (doc kernel identity, doc mount-fs
comparison, sidecar A/B sameness bound) or a compile-time-only
source edit (dead-helper removal; the `w25_timeval` rename is
layout-identical to `w25_timespec` -- two longs, same {0,0}
bytes on the wire). The committed carrier
(`kernel/logs/w25-unix-socket/carrier-release.host-smp1-m768.log`,
sha256 `34a47790..f4aa`) stays the runtime evidence under the
frozen pins, and each fix's obligation is re-derived host-side
by `r_corr_w25_unix_socket.rs`.

## Finding -> fix map

**F-W25UX-REV-1 (m) -- the doc named a guest kernel that
never ran this wire.** `docs/tracku/W25_UNIX_SOCKET.md`'s
mechanism paragraph attributed the wire to the w25-mount-fs
family's Buildroot kernel; the carrier's own `Linux version`
line (:7241, `buildozer@build-3-19-x86_64`, Alpine gcc) and
the lane sidecar's CARRIER block both prove the stock Alpine
`6.6.14-0-virt` payload. CLOSED: the doc now names the
carrier-proven kernel; the evidence-true .config attribute
list (`CONFIG_UNIX=y`/`CONFIG_NET=y`/`CONFIG_PROC_FS=y`/
`CONFIG_DEVTMPFS=y`) stands. Re-derived in
`corr_rev1_doc_names_proven_guest_kernel` (carrier :7241 +
sidecar Alpine identity re-read; the doc's proven-kernel
naming + retained config claims + absent wrong identity all
asserted).

**F-W25UX-REV-2 (m) -- the gcc gate record misattributed the
unused-helper set.** The sidecar's GATES record attributed
every unused-helper warning to "the byte-identical shared
header" while the real pack build also warned on the
lane-local `w25_socket` helper in `w25-unix-uart.h`. CLOSED
by the record-true direction the finding offers: the dead
helper is removed (F-REV-3), so the recorded warning set is
now literally the complete set the real build emits.
Re-derived live in `corr_rev2_gate_record_true_of_build`:
the recorded `-fsyntax-only` invocation emits zero warnings
on this tree (gcc's unused-function warning needs codegen),
and the real `-c` build emits no warning sourced in the
lane-local door -- only the pre-existing shared-header
helpers warn, exactly as the record claims.

**F-W25UX-REV-3 (n) -- the socket door carried a dead
`w25_socket` helper.** `w25-unix-uart.h` defined
`static long w25_socket(int, int, int)` (the plain socket(2)
door, nr 41) that nothing called -- the persona builds the
pair via `w25_socketpair` and passes descriptors via
sendmsg/recvmsg. CLOSED: the helper, its unreferenced
`W25_SYS_socket` nr-41 define, and its header-comment line
are gone; the door keeps exactly the five wrappers the
persona calls. Re-derived in `corr_rev3_dead_helper_gone`
(wrapper set re-read, no `w25_socket(` caller anywhere in
the persona, the define + comment gone).

**F-W25UX-REV-4 (n) -- the A/B record overstated the serial
sameness.** The sidecar's CI CLASSIFICATION claimed
"(paired local A/B, serial.log tails identical)"; the
committed serials differ on 84 lines across 34 hunks (476
vs 470 lines). CLOSED: the record now bounds the sameness to
what is byte-identical -- the terminal 4-line stall
signature, the 7-marker missing set, and the BOOT-FAIL
verdict -- and the folded terminology nit is fixed:
`eb86f8ab9` is the merge's first parent (the merge-base is
`1fa3fa2b9`, which the paired-suite base record keeps).
Re-derived in `corr_rev4_ab_sameness_bounded` (the committed
serials re-read: differing line counts, byte-identical
last-4 tails; both `.cmd.txt` records re-anchored on
`mode=claimed`/`VERDICT: BOOT-FAIL`/missing-marker; the
overclaim literal verified absent).

**F-W25UX-REV-5 (n) -- the "+4 pages vs the w25-mount-fs
tip" comparison was off by two.** The doc's re-aim
provenance over-counted: at the mount-fs merge
(`ab34c4e5a`) the loader recorded `limit: 4027` with 122
PT_LOAD pages (98+13+11, demand 139); this lane's union
record is `limit: 4029` with 124 PT_LOAD pages (100+13+11,
demand 141) -- the first-LOAD growth vs the named tip is
+2, and +4 only fits vs the tip before mount-fs landed.
CLOSED: the doc's comparison now reads "+2 pages vs the
w25-mount-fs tip" (98 -> 100 first-LOAD, 122 -> 124 total).
Re-derived in `corr_rev5_mount_fs_page_growth_is_two` from
the frozen tips via `git show` (the mount-fs loader record
re-read at its own sha, this lane's record re-read live,
the subtraction checked, the corrected count + absent
overclaim asserted).

**F-W25UX-REV-6 (n) -- `w25_select` typed its timeout
`timespec` where the kernel reads `timeval`.**
`w25-unix-uart.h` declared the select timeout
`struct w25_timespec *` ({tv_sec, tv_nsec}) while
sys_select(2) reads `struct timeval` ({tv_sec, tv_usec}) --
layout-identical, so the {0,0} the persona passed was fine,
but a successor's nonzero timeout would be read in the
wrong units (nsec-as-usec). CLOSED: the door declares
`struct w25_timeval` and `w25_select` types the timeout
with it; the persona's `tv0` follows (`tv_usec`), the call
site verbatim. Re-derived in
`corr_rev6_select_timeout_timeval` (the type + typed param
+ persona field re-read, the nsec field gone, and the
frozen carrier sha256 re-verified -- the wire's bytes are
unchanged by the compile-time rename).

## Discipline kept

- Zero edits to
  `kernel/tests/r01a-host/src/r_rev_w25_unix_socket.rs` and
  zero edits to the review doc's findings -- the corrective
  addendum is append-only at file END.
- All six defect pins flip green by real fixes on the
  declared surfaces, not by re-aiming assertions.
- Zero `kernel/src`/`shared`/`init`/`libveridian`
  production bytes; zero `vmm_smoke` bytes (the census
  machinery was already correct -- every finding was
  record/latent class); `tools` delta is exactly the w25ux
  persona pair.
- No corrective carrier re-run owed -- the fixes are
  record-text + compile-time-only, so the exercised wire
  bytes are byte-identical.
- Supersession disclosed: the review's
  `persona_reproduces_from_committed_source` pin freezes
  the pre-fix source sha256s (`bec2b08d`/`df5b029d` for
  init.c + the door) -- the defect-demanded edits
  necessarily discharge it (honestly red, classified,
  never edited).
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations keep this lane's verbatim gate
  logs committable:
  `!kernel/logs/corr-w25-unix-socket/**/*.{log,txt}`.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own pins
  green; `defect_*_w25ux_rev{1..6}` flip green on the
  committed tree; paired base-vs-head FAILED-name comm
  recorded verbatim in the sidecar; verbatim suite logs +
  sorted FAILED lists in
  `kernel/logs/corr-w25-unix-socket/`.
- Persona compile gate: `gcc -fsyntax-only` (zero warnings)
  + `gcc -static -nostdlib -c` real build on
  `tools/linux-guest/src/w25-unix-init.c` -- no warning
  sourced in the lane-local door (pre-existing
  unused-function warnings in the shared w25-proc-uart.h
  door only, as the lane's gate record claims).
- `cargo build -p vmm_smoke --target x86_64-unknown-none
  --release --features w22-virtio-console` -- the tree
  compiles clean (the leg is untouched; gate run for
  parity).
- `bash tools/check-abi-freeze.sh` -- run fresh at head;
  result recorded in the sidecar.
- `rustfmt --edition 2021` on the authored pin file; lib.rs
  is NOT rustfmt-normalized (the crate tree is not
  rustfmt-clean at tip; authored hunks follow file house
  style).
- US-ASCII verified on all authored + corrected files.
