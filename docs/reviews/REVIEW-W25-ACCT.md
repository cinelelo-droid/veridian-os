# REVIEW: w25-acct (hostile independent review)

Lane reviewed: `feat/w25-acct`, merged onto
`wave1/integration` at merge `2b1b0155b` (parents
`a35fee92f` main-side / `ec11290f2` lane-side). This
review lane cut from the same tip `2b1b0155b` -- the
merge commit itself is the head this PR targets, so
every anchor below is verified against the exact tree
being reviewed, with no intermediate integrator commits.

Carrier:
`kernel/logs/w25-acct/carrier-release.host-smp1-m768.log`
(sha256
`5861886bdf9e03c7f5c34f8a2b9023b76436553390bbd72325abf6c0bd898ca6`,
90,256 lines -- recomputed on this tree, byte-identical
to the sidecar's recorded claim). The carrier's own
banner at :7242 reads `Linux version 6.6.14-0-virt
(buildozer@build-3-19-x86_64) ... #1-Alpine` -- the
Alpine linux-virt kernel, which is also the committed
payload `kernel/payloads/linux/bzImage` (`file` reads
its version banner 6.6.14-0-virt byte-identically).
NOTE: the lane doc calls this carrier "the buildroot
linux 7.1.13" build -- see F-1; the sibling carriers
boot 7.1.13 buildroot, this one does not.

Method: every claim re-derived from the committed
carrier bytes and the merged source, never from the
lane's own report or pins. Each of the twelve
`w25ac`/`w25ax` wire marks was re-extracted at its own
line number and traced to its emitter literal in the
committed `w25-acct-init.c` (every counted mark sits
inside its own `if (<stage>_ok)` branch; every
`w25ac fail`/`w25ax fail` rides the else). The
persona's syscall numbers (acct 163, setuid 105, prctl
157, wait4 61, fork 57, pipe 22, getpid 39, getppid
110, mount 165, exit_group 231) and every errno
literal (EPERM=1/ENOENT=2/EACCES=13/ENOSYS=38) were
re-checked against the x86_64 uapi table. The acct_v3
record layout was re-derived field-by-field against
uapi `linux/acct.h` (flag@0, version@1, tty@2,
exitcode@4, uid@8, gid@12, pid@16, ppid@20, btime@24,
etime float@28, comp_t utime@32/stime@34/mem@36/io@38/
rw@40/minflt@42/majflt@44/swaps@46, ac_comm[16]@48)
and the comp_t decode `(v & 0x1fff) << (3*(v>>13))`
re-verified. The record fields on the wire re-decode:
`st=0x0700` -> exited xst=7 (matches `xst=7`),
`st=0x0500` -> xst=5 (the epm child), `ec=0x0700` =
the do_exit status encoding verbatim, `fl=03` =
AFORK|ASU, `vr=03` = acct_v3 little-endian, `ut=303`
= comp_t-decoded 303 AHZ ticks (303 is odd, so the
raw comp_t carried exponent 0), `etx=0x43d68000` =
IEEE-754 float 429.0 = 429 AHZ ticks = 4.29s elapsed
-- consistent with ut=303 < elapsed. `eno rc=-2`,
`reg rc=-13`, `epm rc=-1` are the real -ENOENT/
-EACCES/-EPERM returns. The emit-then-check ordering
of every counted stage was read line by line, not
inferred from the census arms. The twelve census
counters were audited at both uart scan sites (THR
live-line arm :15962..:15996 + tail-flush mirror
:20588..:20622) -- each `+= 1` present exactly twice,
`w25ac done:` printed after the w25pt block, zero
fail-exclusion guards. The fabrication hunt closed:
the persona opens `/acct.log` O_WRONLY|O_CREAT|O_TRUNC
and CLOSES it before `arm`, the kernel opens it itself
O_APPEND, the read-back is O_RDONLY, and the persona's
only `w25_write` sites are the printk-mute byte and
the epm child's 8-byte report pipe -- nothing in the
persona can write the accounting file, so the 64
record bytes could only be the kernel's
`do_exit -> acct_process` append (and the values --
kernel-measured utime ticks, the child's real pid --
are things the persona has no clock source or oracle
to fabricate). The gcc gate claim was re-run both
ways: the recorded `-fsyntax-only` invocation emits
zero diagnostics verbatim; a real `-Os -Wall -Wextra`
build warns 3x on the SHARED `w25-proc-uart.h`
helpers (w25_nanosleep/w25_execve/w25_dup2) -- none in
the touched .c, so the sidecar's "zero warnings on the
touched .c" claim holds. The persona + pack rebuild
was re-run twice: byte-identical, `/init` 11456 bytes
sha256 `1c973415..`, cpio 12800 bytes sha256
`ae6fc300..` -- matching the recorded figures. The
committed bzImage was decompressed in-test (gzip
stream @16057, 33,856,000-byte vmlinux): kallsyms
carry `__x64_sys_acct`, `acct_on`, `acct_process`
(2), `acct_collect`, `acct_account_cputime`,
`acct_update_integrals`, `acct_v3`; `IKCFG` absent
(the doc's "no IKCONFIG marker" claim holds). The
FEATURED union ELF was rebuilt with the run's
agent.ld RUSTFLAGS and re-measured: three PT_LOAD
segments 0x72000->114 + 0xda50->14 + 0xa958->11 =
139 pages, +16 stack +DDENV = demand 156, live
`limit: 4044` in `init/src/loader.rs`, ELF sha256
`687dcc50bf58842616e6e6b0a97f4f942e731d4216a3770a79ebc8c201e870b8`
-- byte-identical to the sidecar's recorded build.
The merge window `2b1b0155b^1..2b1b0155b` was
enumerated file-by-file: twelve files, zero
kernel/src/shared/libveridian bytes, init touched
only at the loader.rs provenance append. The carrier
was negative-scanned: zero `w25ac fail`/`w25ax fail`
marks, zero panic/Oops/BUG/vec=0xd. Foreign censuses
audited: every `w25*` persona-mark census on this
wire prints all-zero; the w25ac census is the only
one at 1. The errno bounds are genuinely derived:
`eno` probes a path that does not exist, `reg` hands
the kernel a character device (S_ISREG refuses after
the open), `epm` is a real setuid(65534) child whose
verbatim rc rides an 8-byte report pipe back --
`capable(CAP_SYS_PACCT)` fires before the path open,
so privilege-drop gets -EPERM regardless of path
liveness. Negative space is implicit (F-9). The impl
pins `r_w25_acct::*` all 8 re-run green on this tree.

Verdict: **REVISE -- 0c/0M/1m/8n**. The evidence
spine re-derives SOUND -- every mark verbatim at its
own line, the record decode honest, the fabrication
bound airtight, the census machinery clean, the merge
window tight. What is broken is the claims surface
around it: the doc names the wrong kernel for the
canonical evidence, two recorded citations name
artifacts that are not in the record, three source
comments misstate the ABI they document, the runner
record is uncommitted, and the verify gates are
weaker than the "byte-exact" claim they evidence.

## Findings

### F-W25AC-REV-1 (m): the doc names the wrong carrier kernel

`docs/tracku/W25_ACCT.md:112` claims the goal
evidence is "verbatim guest marks from the buildroot
linux 7.1.13 carrier". The committed carrier's own
banner at :7242 is `Linux version 6.6.14-0-virt
(buildozer@build-3-19-x86_64) ... #1-Alpine` -- the
Alpine linux-virt kernel, and `file` on the
committed `kernel/payloads/linux/bzImage` reads the
same 6.6.14-0-virt version string. The claim is
verifiably false against the artifact itself. The
evidence claim survives intact -- acct(2) ran
end-to-end on the booted kernel whatever its name --
but the claims surface misidentifies WHICH kernel
produced the canonical log, and the config-
derivation narrative (decompress the committed
bzImage -> interrogate kallsyms) is only coherent
under the real 6.6.14 identity the record carries.
(Same class as the w15-net-bind review's
doc-annotates-registers-the-guest-never-read
m-grade.) FIXED: the doc names the real carrier
kernel (`6.6.14-0-virt` Alpine linux-virt).

### F-W25AC-REV-2 (n): the sidecar's foreign-census cite names a census that does not exist

`kernel/logs/solo-integration/w25-acct.cmd.txt:142`
lists the all-zero sibling censuses as
"(w25sh :90236, w25mq :90237, w25sp :90238, ...)".
The wire's :90236 is `[vmm_smoke] w25ss done:` --
there is no `w25sh` census anywhere: 0 hits in the
carrier, 0 hits in `vmm_smoke/src/linux_leg.rs`. The
adjacent cites (:90237 w25mq, :90238 w25sp) resolve
correctly; only the :90236 name is wrong.
FIXED: the sidecar cites `w25ss`.

### F-W25AC-REV-3 (n): sidecar + TRACK-U claim a kallsyms symbol that is not there

The sidecar (:19) and the TRACK-U `| w25-acct |` row
claim `__acct_update_integrals` is present in the
decompressed vmlinux's kallsyms. Re-running the
derivation on the committed bzImage: the symbol
does not appear (0 word-boundary hits -- inlined
under this build); the real entry is
`acct_update_integrals` (1 hit), which is the name
the lane doc itself correctly cites at :46. Two of
the three claims surfaces name a symbol the record
does not contain. FIXED: sidecar and TRACK-U cite
`acct_update_integrals`.

### F-W25AC-REV-4 (n): uart.h documents `ac_version` as 0x83; the wire byte is 0x03

`w25-acct-uart.h:33-34` reads "ACCT_VERSION |
ACCT_BYTEORDER: 0x83 on x86_64 (V3 + little-endian
tag)". The observed record byte on the wire is
`vr=03`. Under the current uapi the kernel writes
`ACCT_VERSION | ACCT_BYTEORDER` where 0x80 marks
BIG-endian records and little-endian contributes
0x00 -- x86_64 writes 0x03. The comment is wrong on
both axes: 0x83 would be the BIG-endian record, so
"little-endian tag" describes the complement of the
claimed value. The verify check `(vr & 0x7f) == 3`
masks the byteorder bit, so the stale comment never
trips the gate (see F-8). FIXED: the comment
records the byte the kernel writes (0x03) -- and
does not call the 0x80 bit little-endian.

### F-W25AC-REV-5 (n): uart.h calls `ac_etime` "elapsed seconds"; the field is AHZ ticks

`w25-acct-uart.h:42` documents "@28 ac_etime float --
elapsed seconds". `kernel/acct.c` stores elapsed time
in AHZ ticks (USER_HZ=100), not seconds: the observed
`etx=0x43d68000` decodes to 429.0 ticks = 4.29s
elapsed (consistent with `ut=303` ticks < elapsed).
As "seconds" the comment is off by the USER_HZ
factor; the lane doc's own gloss ("etx the raw
ac_etime bits") is correct. FIXED: the comment names
AHZ/USER_HZ ticks.

### F-W25AC-REV-6 (n): the "~0.3s" spin comments are 10x under the measured window

`w25-acct-init.c` comments at :20, :155, :180 say the
child "spins ~0.3s of pure userspace CPU" (bound
150000000 loop). The record it produced reports
`ut=303` = 303 AHZ ticks = 3.03 seconds of user CPU --
the comment understates the measured window by 10x.
FIXED: the comments match the measured ~3s window.

### F-W25AC-REV-7 (n): the carrier's runner record is uncommitted -- the only w25-* dir without `.cmd.txt`

`kernel/logs/w25-acct/` commits only the .log. Every
sibling w25-* carrier dir commits its
`carrier-release.host-smp1-m768.cmd.txt` pair (e.g.
`kernel/logs/w25-ptrace/carrier-release.host-smp1-m768.cmd.txt`,
which this review's pins read). The w25-acct sidecar
(:58-61) quotes `iter1_terminal_marker=observed`,
`marker_misses=0`, `exit_status=0` -- from
`/tmp/w25ac-run/logs/w3-linux-guest-r2.cmd.txt`, an
uncommitted path that exists nowhere in the tree
(absent on this box). Those three quoted fields are
unverifiable against committed bytes.
FIXED: commit the runner record beside the log (the
sibling convention), or drop the unverifiable cites.

### F-W25AC-REV-8 (n): the verify gates are weaker than the "byte-exact" claim

The `ver` gate (init.c :379-381) pins
`fl & 0x01` -- AFORK only, while the wire shows
`fl=03` (ASU set but unpinned); `(vr & 0x7f) == 3` --
the byteorder bit masked off (F-4's stale 0x83 would
pass); and `rec`'s `nrec >= 1` accepts stray records
the doc's "zero strays" claim denies. Meanwhile the
sidecar (:91-93) asserts "every acct_v3 invariant the
syscall contract guarantees lands byte-exact" -- but
nothing is byte-compared and 9 of 15 record fields
(gid@12, tty@2, btime@24, stime-value, mem@36,
io/rw values, minflt/majflt, swaps@46, etime-value)
are never validated at all. The recorded wire is
honest (every printed field re-decodes correctly);
the defect is the claim being stronger than the gate.
FIXED: the gates pin what the claims assert
(fl&0x03, vr full byte, nrec==1), or the claims name
the weaker gates and the unchecked field set.

### F-W25AC-REV-9 (n): the unexercised acct surface is named nowhere

Negative space honestly scoped: the lane proves the
accounting lifecycle -- arm, one accounted exit,
record read-back + field verify, disarm, and the
-ENOENT/-EACCES/-EPERM bounds. Never exercised:
`acct()` on a directory (a second S_ISREG-class
bound), `acct(NULL)` when accounting was never armed,
re-arming onto a second target file, record ordering
under multiple exits in one armed window, a
zero-utime fast-exit record (the other comp_t
extreme), the unchecked record fields enumerated in
F-8, and `ac_flag`'s AFORK clearing on a successful
execve (the child never execs). No surface
over-claims this coverage -- the gap is implicit
rather than named; the next lane inherits it
invisibly. FIXED: the lane doc enumerates the
unexercised surface verbatim.

## Dispositions

All nine findings are corr-lane work; none requires
re-running the carrier. F-1 is a doc-line correction
(the evidence itself is untouched). F-2/F-3 are
citation corrections on the sidecar and TRACK-U row.
F-4/F-5/F-6 are comment corrections in uart.h/init.c
(no wire semantics change). F-7 is committing the
runner record beside the log (or scoping the cites).
F-8 is a gate tightening or a claims-surface rename.
F-9 is a doc paragraph.

Re-derived independently in
`kernel/tests/r01a-host/src/r_rev_w25_acct.rs`:
seventeen green re-derivation pins + nine `defect_*`
pins asserting the FIXED states (expected-red until
corr). Evidence: `kernel/logs/rev-w25-acct/`.

## Corrective addendum (corr-w25-acct)

Written after the findings above; nothing in them was
edited. Lane `corr/w25-acct` off `wave1/integration` tip
`123dc87c0` (the review's own merge tip); pin file
`kernel/tests/r01a-host/src/r_corr_w25_acct.rs`; corr doc
`docs/tracku/CORR_W25_ACCT.md`.

| id | status | closure |
|---|---|---|
| F-W25AC-REV-1 | CLOSED | `docs/tracku/W25_ACCT.md`'s evidence paragraph names the real carrier: Alpine linux-virt `6.6.14-0-virt` (the log's own banner at :7242), replacing the buildroot 7.1.13 string. Evidence lines untouched. |
| F-W25AC-REV-2 | CLOSED | The sidecar's census cite reads `w25ss :90236`, matching the wire mark (`[vmm_smoke] w25ss done:` at :90236). Note on the defect pin's re-anchor: `!leg.contains("w25sh")` is unsatisfiable post-fix -- `vmm_smoke/src/linux_leg.rs` legitimately carries the w25-guest-shell feed machinery (`w25sh_done`/`w25sh feed`/`w25sh done:` census sites behind `w22-virtio-console`, pinned by `r_w25_guest_shell.rs`). That clause stays red at both ends by construction (integrator-owned); the finding's actual claim surface (the sidecar) is verified cured -- `corr_rev2_sidecar_census_label` re-derives both halves. |
| F-W25AC-REV-3 | CLOSED | Sidecar + the `| w25-acct |` TRACK-U row cite the real kallsyms entry `acct_update_integrals`; the doubled-underscore form never existed (inlined inside acct_collect) -- re-derived off the committed bzImage in `corr_rev3_kallsyms_entry_name`. The doc's own list was already right. |
| F-W25AC-REV-4 | CLOSED | `w25-acct-uart.h` records the true wire byte `0x03` (ACCT_VERSION | byteorder 0x00, little-endian) and tags the uapi's 0x80 bit BIG-endian -- the comment was wrong on value AND tag; both halves healed. Wire's `vr=03` re-anchored. |
| F-W25AC-REV-5 | CLOSED | The ac_etime comment names AHZ/USER_HZ ticks, not "elapsed seconds" (wire `etx=43d68000` decodes f32 429.0 ticks = 4.29s, satisfying etime >= utime). |
| F-W25AC-REV-6 | CLOSED | init.c's three spin comments read ~3s / 3.03s, matching the measured `ut=303` AHZ ticks (303/100 = 3.03s at USER_HZ=100); the 150000000 loop bound is unchanged -- the comments were stale, the code was not. |
| F-W25AC-REV-7 | CLOSED | `kernel/logs/w25-acct/carrier-release.host-smp1-m768.cmd.txt` committed beside the log -- an honestly-marked reconstruction (unrecorded fields `unknown`, never invented) carrying the verifiable `iter1_log_sha256=5861886b...`, `iter1_terminal_marker=observed`, `marker_misses=0`, `exit_status=0`; the sidecar's cite re-points to the committed path (the `/tmp/w25ac-run` cite is gone). |
| F-W25AC-REV-8 | CLOSED | Both halves healed: the gates pin the wire verbatim -- `(fl & 0x03) == 0x03` (AFORK|ASU both, not AFORK alone), `vr == 0x03` (the whole byte, version|byteorder unmasked), `nrec == 1` (zero strays, not just presence) -- AND the sidecar's byte-exact claim is replaced with the actual checked/unchecked field sets. The tightened predicates still evaluate true on the committed wire (`fl=03 vr=03`, `nrec=1`); no corrective re-run owed. |
| F-W25AC-REV-9 | CLOSED | `docs/tracku/W25_ACCT.md` gains a "Not exercised (the acct surface's negative space)" section enumerating the unexercised surface verbatim: directory arm, `acct(NULL)` unarmed, re-arm switch, multi-exit record ordering, zero-utime record, AFORK clearing on execve, and the unchecked record fields (ac_gid, ac_tty, ac_btime, ac_stime's value, ac_mem, ac_io/ac_rw values, ac_minflt/ac_majflt, ac_swaps, ac_etime's value). |

Defect pins: `kernel/tests/r01a-host/src/r_rev_w25_acct.rs`
frozen verbatim -- `defect_m_w25ac_rev1_doc_names_wrong_kernel`
flips green (doc re-anchored on `6.6.14-0-virt`);
`defect_n_w25ac_rev3`/`rev4`/`rev5`/`rev6`/`rev7`/`rev8`/`rev9`
flip green on the same basis (each FIXED state now holds);
`defect_n_w25ac_rev2_sidecar_census_mislabel` stays red at
both ends -- its `!leg.contains("w25sh")` re-anchor needles
the w25-guest-shell machinery that legitimately lives in
linux_leg.rs (the review's own defect literal, not a lane
surface); the finding itself is verified cured on the
sidecar, and the born-broken clause is re-derived and
classified in `corr_rev2_sidecar_census_label` rather than
edited -- the review file was never touched.

Paired gates in `kernel/logs/corr-w25-acct/`; verbatim
tails in `kernel/logs/solo-integration/corr-w25-acct.cmd.txt`.
The acct carrier itself was not re-run: every fix lands on
record/comment/claim surfaces, and the tightened record
gates evaluate true on the committed wire's own fields
(fl=03, vr=03, nrec=1).
