# REVIEW: w25-memfd-seal (hostile independent review)

Lane reviewed: `feat/w25-memfd-seal`, merged onto
`wave1/integration` at merge `f5e418750` (parents
`abdd9f93c` integration-side / `ca32911c3` lane-side).
This review lane cut from the same tip `f5e418750`, so
every anchor below is verified against the exact tree the
merge produced.

Carrier:
`kernel/logs/w25-memfd-seal/carrier-release.host-smp1-m768.log`
(sha256
`71d7bbf80fb8c98edc4ad477b03bb560af53ee99d2885edbfe6e8f54fbd4eefd`,
123,914 lines -- recomputed on this tree, byte-identical
to the sidecar's recorded claim), committed runner record
`kernel/logs/w25-memfd-seal/carrier-release.host-smp1-m768.cmd.txt`
(`iter1_terminal_marker=observed`, `marker_misses=0`,
`exit_status=0`).

Method: every claim re-derived from the committed carrier
bytes and the merged source, never from the lane's own
report or pins. Each of the 23 `w25md`/`w25me` wire marks
was re-extracted at its own line number and traced to its
emitter literal in the committed `w25-memfd-init.c`. The
kernel-semantics claims (born-sealed, seal scope, errno
routing) were re-derived against upstream `mm/memfd.c` +
`fs/fcntl.c` line-by-line rather than trusted -- the seal
mechanism is adjudicated from the kernel's own check
order, not from the lane's description of it. The census
counters were audited at both uart scan sites; the
emit-then-check ordering of every counted stage was read
line by line. The FEATURED union ELF was rebuilt on this
tree with the run-w3 agent.ld RUSTFLAGS +
`--features w22-virtio-console`: sha256
`ae3e0409fa3870fb7a8097ae6483ef5ae85ec93cd3c9065fbbe8ad16ef50e79d`
byte-identical to the sidecar's recorded build, readelf
LOAD memsz 0x74000->116 + 0xdd20->14 + 0xa970->11 = 141
PT_LOAD pages, +16 stack +DDENV = demand 158; live
`limit: 4046` in `init/src/loader.rs`, band 3888..4046
inside fence headroom 4046..4096 -- the stage_span re-aim
is honest. The persona + pack rebuild was re-run:
byte-identical, `/init` sha256
`ecdf26727f439bd0d24f7152c1fa63330b3ab36701075163dc53ad01b6a9823a`,
cpio sha256
`c46b94f6e537493e58e64bdf196cfec2d5419abd977beb643880baec6a9a439e`
-- matching the recorded figures. The merge window
`f5e418750^1..f5e418750` was enumerated file-by-file:
thirteen files, zero kernel/src/shared/libveridian bytes,
init touched only at the loader.rs limit-line rewrite
(`limit: 4045` -> `limit: 4046` with the provenance
appended inside the same comment line; the acct/dns/memfd
chain entries all verbatim, no prov loss). The carrier
was negative-scanned: zero `w25md fail`/`w25me fail`
marks, zero panic/Oops/BUG/vec=0xd, zero `w25mx` marks,
and exactly one `w25mf ` line (the mount-fs sentinel
census). Foreign censuses audited: every sibling
persona-mark census prints all-zero on this wire (the
always-on w25rtc/w25mf/w25fp/w25fm lines carry platform
counters or -1 sentinel fills -- not persona marks).

## Verdict: REVISE -- 0 critical / 0 major / 2 minor / 3 notes

The substantive claim is TRUE and pinned: the first
memfd_create + file-sealing end-to-end ran inside the real
guest kernel -- `memfd_create("w25mf", 0x3)` fd=3 ino=2,
the 28-byte payload write + byte-exact lseek/read, the
pre-seal truncate bound (grow 8192 + shrink back rc=0,
bytes intact), `F_GET_SEALS`==0 at birth, `F_ADD_SEALS`
WRITE|SHRINK|GROW|SEAL (0x0f) rc=0, then write() -EPERM,
ftruncate grow -EPERM, ftruncate shrink -EPERM, second
F_ADD_SEALS -EPERM (F_SEAL_SEAL closed the door on
itself), `F_GET_SEALS`==15, mmap(PROT_READ|MAP_PRIVATE)
byte-exact on the sealed-write file, `F_ADD_SEALS` on a
non-shmem procfs file -EINVAL, `memfd_create` unknown
flag -EINVAL, close, and a second memfd proving a fresh
inode (ino=3 dif=1, distinct content, F_GET_SEALS==0).
The census honestly recounts all 23 raw marks. The two
disclosed deviations are TRUE and justified: the
`w25mf`/`w25mx` wire pair is w25-mount-fs's (its counted
marks + hush prefix), and flags=0x3 is load-bearing --
the kernel truth (a non-ALLOW_SEALING memfd IS born
F_SEAL_SEAL'd, verified against mm/memfd.c) makes the
mandated birth-0-then-add lifecycle unreachable
otherwise. None of the five findings falsifies a recorded
wire claim: one is a single-site emit-before-check
contradiction + a fabricated ok field against six claims
surfaces, one is a seal-scope mechanism misdescription
across six surfaces (the bound is real; the mechanism
narrative and its run-1 "proof" are wrong), three are
record-precision/scope gaps.

## Claim-by-claim re-derivation

### The 23 wire marks are verbatim, ordered, and emitter-consistent

Every counted mark byte-matches the carrier at its own
line number: `w25md` ini :47945 (pid=1 ppid=0) -> cre
:49441 (fd=3 fl=3 ino=2) -> wrt :50765 (rc=28 n=28) ->
lrd :52111 (rc=28 cmp=1) -> tr0 :53651 (grc=0 src=0
cmp=1) -> gs0 :54812 (rc=0) -> sl1 :56211 (rc=0 mask=15)
-> wep :57393 / trg :58576 / trs :59759 / sl2 :60942
(each rc=-1) -> gs1 :62125 (rc=15) -> map :63818
(va=51ffa000 cmp=1 um=0) -> reg :65023 (rc=-22) -> efl
:66259 (rc=-22) -> cl :67367 (rc=0) -> all :70966 (15
fields, all=1); then `w25me` cre :72484 (fd=3 ino=3
dif=1) -> wrt :73808 (rc=26) -> lrd :75154 (cmp=1) ->
gs0 :76315 (rc=0) -> cl :77454 -> all :79298; censuses
`w25md done:` :123908 (17 fields, all=1) and
`w25me done:` :123909 (6 fields, all=1); clean teardown
`exiting; teardown via SYS_PROCESS_EXIT` at :123914.
Each of the 23 census needles occurs exactly once on the
wire; each trace to an emit literal in
`tools/linux-guest/src/w25-memfd-init.c` (stale-log bound:
no wire mark is unattributable). The three uncounted
`w25nz` hush marks (:44374 echo-off0 -- the disclosed
`ver1idian` echo-weave garble, :45557 echo-off1, :46577
mounts=0) precede the first counted mark -- the hush
prefix absorbed the garble exactly as designed.

### (a) The flags-0x3 deviation is TRUE kernel truth -- adjudicated against mm/memfd.c

The lane claims a `MFD_CLOEXEC`-alone memfd is born
F_SEAL_SEAL'd, making the mandated
birth-0-then-add-seals lifecycle structurally
unreachable. Re-derived against upstream `mm/memfd.c`:
`memfd_create` without `MFD_ALLOW_SEALING` sets
`F_SEAL_SEAL` on the new inode's seals mask at creation
(verified in the sealing implementation + documented in
the memfd_create man page -- "the initial set of seals
includes F_SEAL_SEAL" when the flag is absent). Under
flags=0x1, the very first F_GET_SEALS would read 1 and
every F_ADD_SEALS would answer -EPERM. The deviation is
justified and honestly disclosed on every surface. The
carrier's `fl=3` and `gs0 rc=0` at birth are the direct
evidence the flag landed. TRUE -- no defect (but see
F-5: the born-sealed negative bound itself is never
guest-exercised).

### (b) The -EPERM marks exercise the real seal contract, not read-only flags

The persona's memfd fd is O_RDWR: the pre-seal `wrt`
rc=28, `lrd` cmp=1, and `tr0` grow+shrink rc=0 prove the
fd is writable before sealing. After `sl1` lands the
0x0f mask, the same fd's write/ftruncate-grow/
ftruncate-shrink/second-seal all answer -EPERM
(:57393/:58576/:59759/:60942). A read-only-flags
misdiagnosis is excluded: writes succeeded on this very
fd pre-seal, and `gs1` rc=15 reads the mask back
byte-exact. The EPERM triplet is the seal contract.
TRUE.

### (c) The mask=15 decode is correct

`sl1` adds `F_SEAL_WRITE|F_SEAL_SHRINK|F_SEAL_GROW|
F_SEAL_SEAL` = 0x8|0x2|0x4|0x1 = 0x0f; `gs1` reads back
rc=15 = the full mask; `gs0` read 0 at birth under
MFD_ALLOW_SEALING. F_SEAL_FUTURE_WRITE (0x10) and
F_SEAL_EXEC (0x20) exist in F_ALL_SEALS upstream but are
unused here (F-5). Decode TRUE.

### (d) The reg/efl -EINVAL bounds are genuine seal-contract doors -- but the lane's mechanism story is wrong (F-2)

`reg` opens `/proc/sys/kernel/printk` O_WRONLY on the
procfs hush mount and issues F_ADD_SEALS F_SEAL_WRITE:
rc=-22. Re-derivation against `memfd_add_seals`'s check
order (`!(f_mode & FMODE_WRITE)` -> -EPERM; unknown seal
bits -> -EINVAL; `memfd_file_seals_ptr` NULL -> -EINVAL;
`*seals & F_SEAL_SEAL` -> -EPERM): the procfs file has
FMODE_WRITE (opened O_WRONLY, open succeeded), the seal
bits are valid, and the procfs inode is not
shmem/hugetlbfs -- `memfd_file_seals_ptr` returns NULL
only there, yielding -EINVAL. The bound is the real
"seals need a shmem/hugetlbfs backing" door. `efl`
(0x80000000) hits the flags_validate mask in
`memfd_create` before any inode exists -- consistent
with the ino sequence staying 2->3.

Where the lane errs: it claims the bound is "seals are
memfd-only" and that a '/'-created file would be
"self-sealed" answering -EPERM "proven by run 1".
Kernel truth: `memfd_file_seals_ptr` covers ANY shmem
inode -- every tmpfs regular file included -- plus
hugetlbfs; there is no `FMODE_MEMFD` in the kernel
(uart.h :42 invents it). A '/'-created tmpfs file is
born `seals=0` -- and a WRITABLE fd on it would ACCEPT
F_ADD_SEALS (rc=0): the '/'-file bound is unreachable
for the OPPOSITE reason the lane states (the file IS
sealable). Run-1's observed `w25md fail reg rc=-1` is
consistent only with the `FMODE_WRITE` door -- a
read-only fd -- which fires before the seals pointer is
even consulted on ANY filesystem; it discriminates
nothing about self-sealing. The evidence is honest
(every rc verbatim), the demonstrated bound is correct,
and the procfs substitution was the right call -- but
six claims surfaces (uart.h :41-44, init.c :451-459, the
doc's reg stage :91-100, sidecar DEVIATIONS-3 +
VERDICT, impl pin :28-29, TRACK-U row) assert a wrong
mechanism and a misattributed "proven by". m.

### (e) Emit-after-check: ONE violation of 23 (F-1)

Counted down the persona emit sites line by line: 22 of
23 counted marks emit inside their `*_ok`/`e_*` branch
(the `all` aggregates emit computed flags after their
`ok =` conjunction -- honest). The single violation:
`w25md ini` emits unconditionally at init.c :239-244
with a LITERAL `ok=1`, BEFORE `if (pid != 1) park()`
(:245-246) -- the only counted mark whose emit precedes
its bound AND whose ok field is not derived from a gate
(a non-pid-1 persona posts `ini pid=7 ppid=1 ok=1` and
parks; the counted arm fires anyway). The persona's own
comment even discloses it ("the mark emits
unconditionally"), but the stated contract -- "a counted
`w25md <stage>`/`w25me <stage>` mark is emitted only
after the stage's rc check passed", verbatim on init.c
:66-73, the doc's stage lead + census section, the
sidecar's GUEST DELTA + CENSUS blocks, the impl pin
header, and the TRACK-U row -- asserts "every". The
observed run is honest (pid was 1); the defect is the
latent fabricated field + the six-surface over-claim.
m.

### (f) The fresh-inode claim is real

`w25me cre fd=3 ino=3 dif=1`: fd=3 is the first free
slot after the first memfd's `cl` (sequencing verified:
md cl :67367 precedes me cre :72484); ino=3 vs ino=2 is
a kernel-issued tmpfs inode number, and `dif=` is
computed (`ino2 != ino1`), not asserted literal. `efl`'s
failed create burns no inode (flag validation precedes
allocation), so the ino sequence is internally
consistent. The me chain's distinct 26-byte payload +
`gs0 rc=0` (the first fd's 0x0f mask does not leak --
seals are per-file) hold verbatim. TRUE.

### (g) mmap-after-seal is byte-exact real

`map va=51ffa000 cmp=1 um=0`: the va is kernel-chosen
(MAP addr 0), the compare is a real byte loop over the
MAPPED memory (`md_tag_eq(mp, W25MD_TAG, n1)` -- reads
the mapping, not a stored copy), munmap rc=0. Seals
block writes, not reads -- proven on the sealed-write
file. TRUE.

### (h) The unexercised surface is named nowhere (F-5)

The doc ends at its stage_span note with no "Not
exercised" enumeration. Unprobed seal surface:
MFD_HUGETLB (the other sealable backing -- a real
discriminator), the born-sealed negative bound itself
(MFD_ALLOW_SEALING=0 -> F_GET_SEALS==1 -> F_ADD_SEALS
-EPERM; the load-bearing justification for the flags
deviation is asserted kernel truth, never
guest-exercised), F_SEAL_FUTURE_WRITE (0x10),
F_SEAL_EXEC (0x20), the writable-map-then-seal -EBUSY
bound, MAP_SHARED mapping semantics, and dup()/fork
seal sharing (seals are inode-scoped -- a dup'd fd
shares the mask; the persona is fork-free pid 1). n.

### (i)/(j) The stage_span prov chain is verbatim and the acct splice heals clean

`init/src/loader.rs` `limit: 4046` line carries the full
re-aim chain: the acct entry verbatim ("twelve
w25ac/w25ax census arms ... fit inside the union ELF's
existing first-LOAD 114th page ... 139 PT_LOAD
(114+14+11) = demand 156, band 3888..4044 HELD"), the
posix-timer entry (140 PT_LOAD, 4045), the dns entry
(140 PT_LOAD, HELD 4045), and the memfd entry verbatim
("the twenty-three w25md/w25me census arms + `w25md
done`/`w25me done` prints grew the union ELF's first
PT_LOAD one page (115 -> 116) ... 141 PT_LOAD pages
(116+14+11) = demand 158, band 3888..4046 inside fence
headroom 4046..4096"). No prov loss: every predecessor
entry retained verbatim. Re-measured independently on
this tree (byte-identical ELF sha256 `ae3e0409..`,
141 PT_LOAD -> demand 158 -> live limit 4046). The
lib.rs arm cell `5_260` recount holds. TRUE.

## Findings

### F-W25MD-REV-1 (m) -- `w25md ini` emits before its own bound, with a fabricated ok=1

init.c :239-244 prints `w25md ini pid=<p> ppid=<pp>
ok=1` unconditionally -- `ok=1` is a literal, not a gate
result -- and only then does :245-246 run
`if (pid != 1) park()`. 22 of 23 counted stages emit
inside their `_ok` branches; ini is the single-site
violation, and the only mark whose `ok` field is
fabricated. A persona running as non-pid-1 (debug
harness, /sbin/init symlink test, etc.) posts
`w25md ini pid=7 ppid=1 ok=1` and parks -- the counted
arm fires, census shows ini=1 over a bound the persona
itself failed. The persona's own comment discloses the
unconditional emit; the contradiction is against the
SIX claims surfaces asserting emit-after-check on every
counted mark (init.c :66-73, doc stage lead :61-64 +
census :126-127, sidecar GUEST DELTA :84-85 + CENSUS
:151-152, impl pin :44-51, TRACK-U row). The observed
carrier is honest (pid really was 1); the defect is the
latent miscount + the over-claim. FIXED: the ini emit
lands behind the pid gate (emit inside `pid == 1`, or
after the park bound) so the counted mark exists only
when the bound passed -- or the surfaces re-scope the
claim to name ini as the bootstrap exception.
Pin: `defect_m_w25md_rev1_ini_emits_before_check`.

### F-W25MD-REV-2 (m) -- the seal scope is misdescribed on six surfaces; run-1 "proof" misattributed

uart.h :41-44 "Seals are memfd-only ... the fd lacks
FMODE_MEMFD -- only a memfd_create handle carries it";
init.c :451-459 "seals are memfd-only ... a shmem inode
-- seal-capable but self-sealed, answering -EPERM
instead"; doc :91-100 "seals are memfd-only ... a file
created under '/' would be a shmem inode itself --
seal-capable but self-sealed, answering -EPERM"; sidecar
DEVIATIONS-3 "seal-capable but self-sealed, and
F_ADD_SEALS answers -EPERM (proven by run 1: `w25md fail
reg rc=-1`)" + VERDICT "seals are memfd-only"; impl pin
:28-29 "(seals are memfd-only)"; TRACK-U row the same.
Kernel truth, re-derived from mm/memfd.c: seals live on
ANY shmem inode -- every tmpfs regular file -- and
hugetlbfs (`memfd_file_seals_ptr` =
`&SHMEM_I(inode)->seals` for `shmem_file(file)`);
`FMODE_MEMFD` does not exist; a '/'-created file is born
`seals=0`, and a writable fd on it ACCEPTS F_ADD_SEALS
(rc=0) -- the '/'-file -EINVAL/-EPERM bound is
unreachable because sealing SUCCEEDS there, not because
the file is self-sealed. The only -EPERM doors are
`!(f_mode & FMODE_WRITE)` (checked FIRST, on any
filesystem) and `*file_seals & F_SEAL_SEAL`; run-1's -1
is consistent only with a read-only fd and proves
nothing about sealing state. The demonstrated bound is
still real: -EINVAL on the procfs non-shmem inode IS
the correct "seals need a shmem/hugetlbfs backing"
evidence, and the substitution was the right call.
FIXED: the claims surfaces state the real contract
(shmem/hugetlbfs-scoped seals; a tmpfs '/'-file accepts
seals on a writable fd; run-1's -EPERM was the
FMODE_WRITE door).
Pin: `defect_m_w25md_rev2_seal_scope_misdescribed`.

### F-W25MD-REV-3 (n) -- the sidecar records a stale init size

Sidecar :60 "the packed init is the w25md persona
binary, 11624 bytes". The init binary the same file
cites twice by sha256
(`ecdf26727f439bd0d24f7152c1fa63330b3ab36701075163dc53ad01b6a9823a`)
is 11608 bytes -- the figure is a leftover from the
superseded run-1 persona. FIXED: the sidecar records
11608.
Pin: `defect_n_w25md_rev3_sidecar_init_size_wrong`.

### F-W25MD-REV-4 (n) -- the foreign-census claim is broader than the wire

Sidecar :41 "every foreign w25 census printed all-zero
fields" -- but `w25mf done:` (:123886) prints -1
sentinel fills and the w25rtc/w25fp/w25fm lines carry
platform counters (hardware reads/config echoes). The
enumerated =0 list (:156-159, the nine named censuses)
is exact; the unqualified lead-in is literally false.
FIXED: the claim scopes to persona-mark censuses (or
names the always-on exceptions).
Pin: `defect_n_w25md_rev4_foreign_census_claim_overbroad`.

### F-W25MD-REV-5 (n) -- the unexercised seal surface is named nowhere

No "Not exercised" enumeration exists: MFD_HUGETLB (the
other sealable backing), the born-sealed negative bound
(the flags-0x3 deviation's own justification -- asserted
kernel truth, never guest-exercised), F_SEAL_FUTURE_
WRITE (0x10) / F_SEAL_EXEC (0x20), the
writable-map-then-seal -EBUSY bound, MAP_SHARED
semantics, dup()/fork seal sharing. FIXED: the lane doc
enumerates the surface.
Pin: `defect_n_w25md_rev5_unexercised_surface_unnamed`.

## Dispositions

F-1 is a one-line persona ordering fix (move the ini
emit behind the pid gate, or derive ok from it) or a
claims re-scope; the carrier's wire bytes are unchanged
either way since pid really was 1. F-2 is a six-surface
claims correction (the bound and its evidence stand;
only the mechanism narrative and the run-1 attribution
are wrong). F-3/F-4 are sidecar corrections. F-5 is a
doc paragraph. None requires re-running the carrier.

Re-derived independently in
`kernel/tests/r01a-host/src/r_rev_w25_memfd_seal.rs`:
seventeen green re-derivation pins + five `defect_*`
pins asserting the FIXED states (expected-red until
corr). Evidence: `kernel/logs/rev-w25-memfd-seal/`.


## Corrective addendum (corr-w25-memfd-seal)

Written after the findings above; nothing in them was
edited. Lane `corr/w25-memfd-seal` off
`origin/wave1/integration` tip `744e8ff14` (the review's
own merge commit); pin file
`kernel/tests/r01a-host/src/r_corr_w25_memfd_seal.rs`;
corr doc `docs/tracku/CORR_W25_MEMFD_SEAL.md`.

| id | status | closure |
|---|---|---|
| F-W25MD-REV-1 | CLOSED | Remedy applied in `tools/linux-guest/src/w25-memfd-init.c`: the `if (pid != 1) park()` bound now runs BEFORE the counted ini emit, and `ok=` is derived (`ini_ok = pid == 1` -> ` ok=` + u32 emit), never a literal. The happy-path wire bytes `w25md ini pid=1 ppid=0 ok=1` stay byte-identical, so the frozen carrier stays the evidence and the emit-after-check claims surfaces are TRUE, kept verbatim. |
| F-W25MD-REV-2 | CLOSED | All six surfaces (uart.h, init.c comments, `docs/tracku/W25_MEMFD_SEAL.md`, the lane sidecar, the impl pin header, the `| w25-memfd-seal |` TRACK-U row) now name the real scope: seals are shmem/hugetlbfs-scoped -- the kernel's seals pointer covers ANY shmem inode (every tmpfs regular file included) plus hugetlbfs, and returns NULL elsewhere; no memfd-specific f_mode flag exists. A '/'-created tmpfs file is born seals=0 and a writable fd on it ACCEPTS F_ADD_SEALS (rc=0), so the '/'-file bound is unreachable because sealing SUCCEEDS there. Run-1's `w25md fail reg rc=-1` is attributed to memfd_add_seals's FIRST check, `!(f_mode & FMODE_WRITE)` -- a read-only fd -- which fires before the seals pointer is consulted on any filesystem. |
| F-W25MD-REV-3 | CLOSED | The lane sidecar records the real figure: init is 11608 bytes (the `11624` figure gone, the co-cited sha256 `ecdf2672..` kept). Re-derived by gcc rebuild of the base persona: 11608 B, sha256 `ecdf2672..` byte-identical -- the recorded sha was right, the byte count was not. The post-fix persona rebuilds to the same 11608 B under a new sha `8357dc5a..` (disclosed in the corr doc + sidecar). |
| F-W25MD-REV-4 | CLOSED | Both census claims in the lane sidecar are re-scoped to the persona-mark census list (w25sp/w25sf/w25ef/w25km/w25se/w25sm/w25pt/w25ac/w25tm all =0, :123899-:123907) with the exceptions named: `w25mf done:` (:123886) prints -1 sentinel fills (u64::MAX unsigned) and the always-on w25rtc/w25fp/w25fm lines print platform counters. The frozen log is untouched. |
| F-W25MD-REV-5 | CLOSED | `docs/tracku/W25_MEMFD_SEAL.md` gains an "Unexercised surface (negative space, named not claimed)" section enumerating MFD_HUGETLB, the born-sealed negative bound itself (non-ALLOW_SEALING birth F_SEAL_SEAL'd), F_SEAL_FUTURE_WRITE (0x10), F_SEAL_EXEC (0x20), the writable-map-then-seal -EBUSY bound, MAP_SHARED semantics, and dup()/fork seal sharing. |

Defect pins: `kernel/tests/r01a-host/src/r_rev_w25_memfd_seal.rs`
frozen verbatim -- `defect_m_w25md_rev1_ini_emits_before_check`,
`defect_m_w25md_rev2_seal_scope_misdescribed`,
`defect_n_w25md_rev3_sidecar_init_size_wrong`,
`defect_n_w25md_rev4_foreign_census_claim_overbroad`, and
`defect_n_w25md_rev5_unexercised_surface_unnamed` all flip
green on the real fixes. The rev file's green pin
`emit_after_check_contract` pins the DEFECT shape
(`ini_emit < ini_gate`) and goes stale-red on the real fix
-- an integrator-owned re-aim, classified in the corr doc +
sidecar, never edited here.

Paired gates in `kernel/logs/corr-w25-memfd-seal/`; verbatim
tails in `kernel/logs/solo-integration/corr-w25-memfd-seal.cmd.txt`.
The memfd-seal carrier was not re-run: the fixed ini emit
produces byte-identical happy-path wire bytes (pid really
was 1 and `ini_ok` derives to 1), so the frozen log remains
the evidence verbatim -- matching the dispositions' "none
requires re-running the carrier".
