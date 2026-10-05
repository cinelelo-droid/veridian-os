# REVIEW-W25-IPV6 -- hostile independent review of `feat/w25-ipv6`

Subject: `feat/w25-ipv6`, merged at `968072e91` (PR #491; merge
parents `9848de921` / `9a623adb7`). Review cut from the
integration tip `d674daac2` (the tree after `w25-sched`
landed two minutes later), so every anchor below is verified
against the union the merge actually produced. Canonical
carrier `kernel/logs/w25-ipv6/carrier-release.host-smp1-m768.log`
(244,483 lines, sha256
`7d2c30d84118e2d293dc3ae6c87d765b19e248978b3e4f2d9da60ed6d20b589c`
-- both re-derived byte-identical).

Method: every claim re-derived from committed bytes -- source
gates in `tools/linux-guest/src/w25-ipv6-init.c` and
`vmm_smoke/src/linux_leg.rs` read in full, mark lines verified
verbatim at their recorded carrier line numbers, census fields
recounted against the wire's own marks, the FEATURED union ELF
rebuilt and re-measured with the recorded recipe (agent.ld
link + `readelf -lW` per-PT_LOAD page-span + 16 stack + DDENV;
the recipe reproduces the recorded merged-tree sha256
`6199cf0d25fcabcad40d90264b9d6895f14b935d2985b1e90d2b4966ec318806`
byte-identically at `3e867891d`, so the toolchain is
deterministic and the measures below are the tree's own).

## Verdict: REVISE -- 0c/1M/1m/1n

Every substantive runtime claim re-derives SOUND -- the first
IPv6 path is real end to end. The defect is in the merge-time
bookkeeping: the union ELF's staging demand exceeds the band
the lane re-aimed, and nobody re-measured post-merge.

## Claim-by-claim

**a. "first AF_INET6 path e2e -- ::1 stream session BOTH ENDS
real in one process"** -- SOUND. `accept()` returned a NEW
descriptor (fd=6; the log's own allocation order is lsk fd=3,
connector fd=4, udp fd=5, accepted fd=6, wire-sock fd=7 --
acp :66600). The tuple-equality claim is a real comparison,
not fabricated literals: `apn`'s gate in init.c requires
`peer.sin6_port == self.sin6_port` where `self` is the
connector's getsockname result and `peer` is the accepted
socket's getpeername result, plus a byte-exact ::1 check (the
15-zero-bytes + `addr[15]==1` loop). `eq=1` emits only inside
that gate. The carrier's own numbers agree: `gsn pt=50052`
(:64659) == `apn pt=50052` (:68488). `gpn` (:70245) names the
listener ::1:9666. Full-duplex byte-exact: `tx w=13 r=13` and
`rx w=13 r=13` + the rxd hexdump decodes to `w25v6 lo rep\n`.
The in6addr_any semantics proof is real too: `wac fd=6 any=1
ad=::1 pt=58270` (:80062) is an accept on the :::9667
wildcard listener naming the connector's ::1 tuple.

**b. "kernel-assigned fe80::76:65ff:fe72:6964 link-local,
/proc/net/if_inet6 + tcp6/udp6 ledgers"** -- SOUND. `ifup
idx=2 lo=1 eth=1` (:48205), `if6 lo ad=...0001 sc=16`
(:52586 -- the kernel's own if_inet6 row, ::1 required),
`ll ad=fe80::76:65ff:fe72:6964 idx=2` (:55926 -- EUI-64 of
vnet MAC 02:76:65:72:69:64 with the U/L bit flipped,
consistent). The proc ledgers dump verbatim: `tcp6dump
begin` (:100483) and `udp6dump begin` (:125252) stream the
kernel-formatted table (header row `sl local_address ...`
present at :100506).

**c. "SYNTHESIZED wire peer fe80::2:9566 -- guest NS -> staged
hop-255 NA -> mandatory v6 checksums both dirs ->
W25V6-REPLY recvfrom w/ peer+scope"** -- SOUND, and the
disclosed synthesized side is exactly where the claim puts
it. The guest's NS is real guest-emitted: `w25v6 nsq src=`
(:88148) carries the guest's own learned link-local
(fe80::76:65ff:fe72:6964 in the leg's hex print shape). The
NA is staged by the leg -- `w25v6_na_pkt` emits hop-limit
255, type 136, flags 0x6000_0000 (S|O, no R), TLLA =
W21_GW_MAC, checksum folded over the RFC 8200 pseudo-header.
Causal order on the wire: nsq :88148 < na staged :88149 <
req :88167 (`nonce=0x25a6e22 sport=36555`) < ans staged
:88168 < `wrx rc=15` :91914. Checksum verification actually
ran in both directions: the request folded clean as an
ACCEPT check (`w25v6_cksum6(src6, W25V6_PEER, 17, seg) == 0`,
else `v6_udk` counts a ckbad drop -- udk=0 observed), and the
leg verify-folds its own emitted datagram before staging
(`v6_udv` -- udv=1 observed). The guest's `wck` gate verifies
the reply's magic + echoed nonce + peer fe80::2 + port 9566
+ `peer.sin6_scope_id == ifindex` (scope 2 = eth0) -- `wrx
rc=15 ad=fe80::2 pt=9566 sc=2` (:91914) printed observed.

**d. "refusals ENETUNREACH site-local / EADDRNOTAVAIL
never-assigned / EADDRINUSE held tuple"** -- SOUND, rc
literals verbatim: `rf1 rc=-101 en=ENETUNREACH
dst=fec0::dead:1` (:95083), `rf2 rc=-99 en=EADDRNOTAVAIL
ad=2001:db8::5` (:97240), `rf3 rc=-98 en=EADDRINUSE ad=::1
pt=9666` (:99301) -- the held-tuple re-bind runs while the
listener socket is still open. Not over-broad: valid binds
on the same family hold rc=0 in the same run (lbn ::1:9666
:58530, wbn :::9667 :60090, ubn ::1:9668 :82666).

**e. "verdict bm=0x1fffffff, census all correct, emit-after-
check at every arm site"** -- SOUND, re-derived mechanically
not just pattern-matched. All 29 counted stages emit only
after their `ok_*` computes: arg-style (`v6_open(&ln,
"lsk", ok_lsk)` -- assignment precedes the emit site) or
gate-style (`if (ok_apn) { v6_open(&ln, "apn", 1); ... }`).
`v6_open` injects the `fail ` token on !ok, so an abort mark
can never alias a counted needle -- zero `w25v6 fail` lines
in the carrier. `done` (:147518) reads all 14 fields =1,
`verdict bm=0x1fffffff` (:149058) = all 29 counted bits,
24 `rpl` replays identical, zero panic/BUG/Oops.

**f. "in-process design because post-fork COW faults
unresolvable (w15 excd ledger)"** -- SOUND in kind. The
ledger machinery is real in the committed carrier: `w15
excd` records at :41868-:48218 including `v=0xe` page-fault
entries at cpl=3 and cpl=0. The persona really is
single-process (init.c:31 "No fork"; no fork/clone/wait4
call anywhere; no pipe-report protocol). Run4's specific
COW-fault observation is documented in the sidecar's
superseded-runs section -- the run4 log itself is not
committed, but the cited machinery exists and the disclosure
is explicit.

**g. "stage_span re-aim 4047->4048 demand 160, prov entry
appended at chain END, denial line verbatim"** -- PARTIALLY
SOUND, one major defect. `init/src/loader.rs` carries
`base: 3888, limit: 4048` and the `Re-aim (w25-ipv6` prov
entry is at the chain END (the merged sched entry is folded
inside the ipv6 block's comment). The cited literal `staging
demand 160 exceeds declared span 3888..4047; denied` exists
verbatim in a committed log -- but only in the sibling
w25-sched lane's baseline log (:216 of
`kernel/logs/w25-sched/baseline-denial-d160.host-smp1-m768.log`),
landed two minutes after this lane's merge; no w25-ipv6
surface names it (F-W25V6-REV-3). The defect: see
F-W25V6-REV-1 -- the union demand on the merged tip exceeds
the band.

**h. "zero kernel/src/shared/libveridian bytes in merge diff"**
-- SOUND. The merge touches exactly 13 files: `.gitignore`,
TRACK-U, lane doc, `init/src/loader.rs` (the single
`limit:` line rewrite -- 1 add / 1 del, the declared re-aim),
sidecar, carrier pair, lib.rs, impl pin, persona .c/.h,
pack script, linux_leg.rs. Zero kernel/src/shared/libveridian
bytes.

**i. TRACK-U / lib.rs / .gitignore / sidecar bookkeeping** --
SOUND except the stale lib.rs admit comment (F-W25V6-REV-2).
The `| w25-ipv6 |` row is a singleton carrying the real sha,
bm, NO FORK disclosure, and the re-aim record; the impl mod
+ row admits are sorted; the .gitignore pair exists; the
sidecar honestly records the four superseded runs and the
paired-suite figures.

## Findings

### F-W25V6-REV-1 (major) -- merged tip's stage_span under-provisions the union ELF

The lane measured honestly on its own tip: 143 PT_LOAD pages
(118+14+11) + 16 stack + DDENV = demand 160 = band capacity
(limit 4048) exactly. But the union ELF the merge actually
produced is larger -- the merge unioned this lane's +1
first-LOAD page with the w25-unshare / ext-smp-concurrency
landings that arrived after the lane's base (44471e336) and
before its merge (968072e91), and the w25-sched union after
that. Re-measured with the recorded recipe (reproduces the
recorded merged-tree sha byte-identically at `3e867891d` --
`6199cf0d..8806`, 143 pages):

| tree | PT_LOAD pages | demand | capacity | verdict |
|---|---|---|---|---|
| lane tip `9a623adb7` | 118+14+11 = 143 | 160 | 160 | fits |
| sched fwd-merge `3e867891d` | 118+14+11 = 143 | 160 | 160 | recorded |
| ipv6 merge `968072e91` | 119+15+11 = 145 | **162** | 160 | OVER |
| review tip `d674daac2` | 120+15+11 = 146 | **163** | 160 | OVER |

The next carrier run on this tip prints `staging demand 163
exceeds declared span 3888..4048; denied` and refuses to
stage. The prov chain's own convention ("union supersession
re-derived at merge") was skipped for this merge -- the
w25-sched prov text records a "merged-tip" sha measured on
its pre-ipv6 forward-merge, so neither lane saw the true
union. The band has fence headroom to 4096, so the fix is
the standard re-aim (limit >= 4051 for the tip's demand
163).

FIXED: the stage_span limit re-aims at or above the union
demand measured on the fixing tree, with a prov entry naming
this defect's lane.
Pin: `defect_m_w25v6_rev1_stage_span_underprovisioned`.

### F-W25V6-REV-2 (minor) -- lib.rs END admit comment describes the abandoned forked-child design

The LANE w25-ipv6 END comment block (lib.rs ~:24407) says the
persona walks "a REAL forked ::1 TCP6 listener child
(accept/getpeername/read/write/shutdown, pipe report, exit
42)". That was run4's design -- abandoned per the lane's own
disclosure ("No fork: an earlier revision's post-fork child
never survived", init.c:31). The shipped init.c has no
fork/clone/wait4 call, no pipe-report protocol, no exit-42.
Every other claims surface (lane doc, sidecar, TRACK-U row)
records the in-process design correctly; the admit comment
alone is stale.

FIXED: the END comment describes the shipped in-process pair
(the run4 history may stay, named as history).
Pin: `defect_m_w25v6_rev2_end_comment_describes_forked`.

### F-W25V6-REV-3 (notes) -- cited denial line's provenance unnamed

The prov entry cites "the loader's own denial line named
demand 160 verbatim". The lane's own committed evidence set
(carrier log, .cmd.txt, sidecar, doc, TRACK-U row) carries
no `staging demand` line; the literal exists verbatim only
in the sibling w25-sched lane's committed baseline log
(kernel/logs/w25-sched/baseline-denial-d160.host-smp1-m768.log
:216, sha `29df130565c5c89add5ba9df4adce57fe7af7e7dd8ca9d6714c9ae8ec497958f`),
which landed on integration two minutes after this lane's
merge. Same class as F-W24IP-REV-3 (a cited artifact absent
from the lane's own evidence), narrowed by the sibling's
witness -- the claim re-derives TRUE on the merged tip, so
this is notes-class bookkeeping, not falsification.

FIXED: a w25-ipv6 claims surface names the furnishing log
verbatim (or the lane commits its own baseline-denial
evidence).
Pin: `defect_n_w25v6_rev3_denial_provenance_unnamed`.

## Checked and waived

- The `apn` eq gate folds addr+port equality; scope id is
  printed observed (sc=0 both marks), not checked -- the
  tuple claim conventionally means addr+port; waived.
- `wac`'s `any=1` names "accepted on the ANY-bound listener"
  -- checked in source; the accepted socket's peer tuple is
  the connector's ::1 endpoint. Waived.
- The early all-zero `w25v6 done:` census at :34353 is the
  same teardown print inside `w15net_done` called at the
  first halt census -- the .last() read is the honest one.
  Waived.
- `sin6_scope_id == ifindex` in the wck gate binds scope to
  the learned interface index (2), matching wrx's printed
  sc=2. Waived.
- The guest's `hbh nh=58` frames (unx=4) are MLD reports
  riding hop-by-hop -- counted, never answered, consistent
  with the census. Waived.
- CI: tcg-boot-smoke is systemically billing-red on all
  merged siblings -- not lane-caused. Waived.

## Dispositions

- `defect_m_w25v6_rev1_stage_span_underprovisioned` --
  expected-red until the integrator/corr re-aims the band to
  the union demand with a named prov entry.
- `defect_m_w25v6_rev2_end_comment_describes_forked` --
  expected-red until the admit comment describes the shipped
  persona.
- `defect_n_w25v6_rev3_denial_provenance_unnamed` --
  expected-red until a lane surface names the furnishing
  baseline-denial log.

## Corrective addendum (corr-w25-ipv6)

Lane `corr-w25-ipv6`, branched off
`origin/wave1/integration` tip `42e2c5aad` (this
review's own merge). Closure:

| id | status | closure |
|---|---|---|
| F-W25V6-REV-1 | CLOSED | Healed integrator-side before this lane branched: `init/src/loader.rs` reads `limit: 4051` with the prov entry `Re-aim (integrator, rev-w25-ipv6 F-1)` appended at the mega-line END recording the union re-measure (146 PT_LOAD = 120+15+11, demand 163, band 3888..4051 inside fence headroom 4051..4096). `defect_m_w25v6_rev1_stage_span_underprovisioned` verified green at tip; the surface is untouched by this lane. |
| F-W25V6-REV-2 | CLOSED | The `// LANE w25-ipv6` END admit comment in `kernel/tests/r01a-host/src/lib.rs` now describes the shipped single-process design: a REAL in-process ::1 TCP6 session on the ::1:9666 listener (connect completes the loopback handshake inside the connecting syscall; accept() returns the session's other kernel endpoint; the accepted socket's getpeername == the connector's getsockname tuple `eq=1`; byte-exact full-duplex; NO FORK -- run4's forked-child design recorded as abandoned history). |
| F-W25V6-REV-3 | CLOSED | The furnishing log is now named verbatim on two w25-ipv6 claims surfaces: `docs/tracku/W25_IPV6.md` ("Denial-line provenance") and the lane sidecar `kernel/logs/solo-integration/w25-ipv6.cmd.txt` both record that the cited `staging demand 160 exceeds declared span 3888..4047; denied` literal is witnessed by the committed sibling log `kernel/logs/w25-sched/baseline-denial-d160.host-smp1-m768.log` (:216, sha `29df1305..`), and that no loader-emitted `staging demand` line exists on the lane's own committed evidence. |

Defect pins:
`defect_m_w25v6_rev1_stage_span_underprovisioned`,
`defect_m_w25v6_rev2_end_comment_describes_forked`,
`defect_n_w25v6_rev3_denial_provenance_unnamed` --
all assertions untouched (byte-identical to the
merged review); rev1 flips green by the integrator's
heal already on the base tip, rev2/rev3 flip green
by this lane's real fixes.
