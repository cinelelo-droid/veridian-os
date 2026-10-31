# REVIEW: w25-dns-resolve (hostile independent review)

Lane reviewed: `feat/w25-dns-resolve`, self-unioned onto
`wave1/integration` at merge `d4cb8b158` (parents
`393c5121b` lane-side / `c48301e43` integration-side).
This review lane cut from the integration tip
`abdd9f93c` (which carries the union plus the later
sibling merges), so every anchor below is verified
against the exact tree the merge produced.

Carrier:
`kernel/logs/w25-dns-resolve/carrier-release.host-smp1-m768.log`
(sha256
`a947c38647c67733ed1679b0bc8b5cdd32bf9282619c9fee4ec2a06009781dfc`,
176,983 lines -- recomputed on this tree, byte-identical
to the sidecar's recorded claim), invocation
`kernel/logs/w25-dns-resolve/carrier-release.host-smp1-m768.cmd.txt`
(`iter1_terminal_marker=observed`, `marker_misses=0`,
`exit_status=0`).

Method: every claim re-derived from the committed carrier
bytes and the merged source, never from the lane's own
report or pins. The two wire marks (`w25dr qry=` /
`w25dr ans=`) were re-decoded byte-by-byte from their own
hex -- the leg prints each byte as `0x%x` unpadded, so the
hex was parsed per token and every header field, section
count, qname label walk, and the answer's A record were
recomputed, not trusted. The persona's mark order and
emit/branch structure were read line by line in
`w25-dns-init.c` (the counted `ok_*` fields and the census
snprintf), and the leg's census machinery (`dr_*`
increments, per-event print gates, the `w25dr done:`
print) was audited at
`vmm_smoke/src/linux_leg.rs` :6375-6480/:8571-8770/
:9798-9811 + `w24_dns_pkt` :6916-6980. The pack script was
re-run and the initramfs contents listed; the persona was
rebuilt byte-identically (`gcc -static -O2` -> sha256
`6e3c7c5320c42c60baecf4d89eb5e46d053375712536c44cbb0118d73884ac63`,
cpio sha256
`0633247a944abbbb621415f099d922561bc6fc0d6b44f1895687f7e6251e6c76`
-- matching the sidecar's recorded figures, and the cpio
carries exactly /init + the resolver's config files). The
merge self-union was re-derived: `d4cb8b158^1..d4cb8b158`
on linux_leg.rs touches zero `w25dr`/`W25_DNS`/`dr_*`/
`w24_dns_pkt` lines, the arm block at tip is
byte-identical to the lane tip's, and
`d4cb8b158^2..d4cb8b158` carries zero
kernel/src/shared/libveridian bytes (init touched only at
the `init/src/loader.rs` re-aim). The carrier was
negative-scanned: zero `w25dr fail` marks, zero
panic/Oops/BUG/vec=0xd. Foreign censuses audited: every
sibling `w25* done:` persona-mark census prints all-zero
(the named always-on platform/config counters -- w25rtc
hardware reads, w25mf -1 sentinel fill, w25fp/w25fm
bksec/stq echoes, the w25 s5 record, w18/w19sb/w21/w22con
platform counters -- are not persona marks).

## Verdict: REVISE -- 0 critical / 0 major / 1 minor / 2 notes

The substantive claim is TRUE and pinned: the first real
DNS resolution end-to-end ran inside the guest through the
real glibc getaddrinfo path -- nsswitch `files` misses the
localhost-only /etc/hosts, `dns` res_ninit opens the
packed resolv.conf, glibc composes and emits a real wire
query on a SOCK_DGRAM socket (id 0x93c5 + sport 51759
libc/kernel-chosen, never baked -- the sidecar records an
earlier run of the same binary emitting 0x445d/53563),
the wire's :53 arm parses the question verbatim and stages
the zone-selected answer, glibc's own parser validates it
(`rc=0`, the sockaddr read out of `ai_addr`), and the
resolved sockaddr drives a live connect() against the
wire's :7 peer (the w23 echo service -- W25_DNS_ADDR ==
W21_GW_IP on purpose): full TCP session, 18B send, the
peer's `veridian w23 tcp reply\n` echoed byte-exact,
shutdown/FIN/close, and the session in /proc/net/tcp's own
ledger (TIME_WAIT). The peer backend is SYNTHESIZED and
disclosed as such on every claims surface (doc, impl pin,
init.c, sidecar) -- the established w23/w24 peer doctrine:
the wire's synthesized nameserver is declared, the
resolver path is real. The census honestly recounts the
verbatim marks (drq=1 == the `w25dr qry=` print count,
dra=1 == `w25dr ans=` prints, dro=0 == zero staged empty
answers for the lane name; the w15net dnq=1 dna=1 dno=0
dnb=0 dnk=0 fields corroborate; the boot-time census
:36031 prints all-zero). The emit-before-check census
class (F-W25TM-REV-1) does NOT exist here -- the counted
`ok_*` fields set only inside their success branches and
the `dr_*` counters increment inside their own gates; a
failed stage counts 0, never a fabricated mark.

None of the three findings falsifies a recorded carrier
claim on this run: one is a claims-surface falsification
of the emitted query's wireform (two invented attributes
on two surfaces), two are bookkeeping/disclosure nits.

## Claim-by-claim re-derivation

### The wire marks are verbatim and emitter-consistent

Every mark re-extracted at its own line number, verbatim,
in wire order, each counted stage mark exactly once:

```
:45161 [guest] ?veriedian-ldd guest: w25dr init begin
:46181 [guest] veridian-ldd guest: w25dr mounts=0
:48198 [guest] veridian-ldd guest: w25dr netinit if=eth0 idx=2 mac=02:76:65:72:69:64
:49373 [guest] veridian-ldd guest: w25dr netinit ifup
:50814 [guest] veridian-ldd guest: w25dr resolv ns=10.0.2.2 ok=1
:50899 [vmm_smoke] w24 dns qry id=0x93c5 sport=51759 qtype=1 name=w25dr.test
:50900 [vmm_smoke] w25dr qry=0x930xc50x10x00x00x10x00x00x00x00x00x00x50x770x320x350x640x720x40x740x650x730x740x00x00x10x00x1
:50901 [vmm_smoke] w24 dns ans staged
:50902 [vmm_smoke] w25dr ans=0x930xc50x850x800x00x10x00x10x00x00x00x00x50x770x320x350x640x720x40x740x650x730x740x00x00x10x00x10xc00xc0x00x10x00x10x00x00x00x3c0x00x40xa0x00x20x2 rd=10.0.2.2
:52575 [guest] veridian-ldd guest: w25dr gai name=w25dr.test svc=7 rc=0
:53755 [guest] veridian-ldd guest: w25dr ai0=10.0.2.2:7
:55383 [guest] veridian-ldd guest: w25dr resolved=10.0.2.2 port=7 nai=1
:56636 [guest] veridian-ldd guest: w25dr conn pr=1 err=0
:57902 [guest] veridian-ldd guest: w25dr send rc=18 errno=0
:59203 [guest] veridian-ldd guest: w25dr recv rc=23 errno=0
:61427 [guest] veridian-ldd guest: w25dr rxd=766572696469616e2077323320746370207265706c790a
:62469 [guest] veridian-ldd guest: w25dr echo ok=1
:63762 [guest] veridian-ldd guest: w25dr shutw rc=0 errno=0
:65021 [guest] veridian-ldd guest: w25dr eof rc=0 errno=0
:66084 [guest] veridian-ldd guest: w25dr close rc=0
:67245 [guest] veridian-ldd guest: w25dr tcpdump begin
:75895 [guest]    0: 0F02000A:981A 0202000A:0007 06 00000000:00000000 03:00001754 00000000     0        0 0
:77533 [guest] veridian-ldd guest: w25dr done gai=1 conn=1 echo=1 ok=1
:79796..:132355 [guest] veridian-ldd guest: w25dr rpl grc=0 gai=1 conn=1 echo=1 ok=1 rd=10.0.2.2 nai=1 (x24)
:176819 [vmm_smoke] w15 post-userspace bound: 8192 kernel exits, last user rip=0x402b12
:176938 [vmm_smoke] w15net done: ... dnq=1 dna=1 dno=0 dnb=0 dnk=0
:176941 [vmm_smoke] w25dr done: drq=1 dra=1 dro=0
:176983 [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
```

The `?veriedian` prefix on :45161 is the disclosed
echo-residue glitch (one leg-staged byte echoed through
the tty before the persona's tcsetattr ECHO-off landed;
sidecar :91-93) -- honest, disclosed, and the mark's
substring is intact.

### The query wire bytes decode -- and falsify the doc's enumeration (F-1)

`w25dr qry=` at :50900 carries 28 bytes:

```
93 c5 | 01 00 | 00 01 | 00 00 | 00 00 | 00 00 |
05 "w25dr" 04 "test" 00 | 00 01 | 00 01
```

id 0x93c5; flags 0x0100 = RD set, every other bit clear
(QR=0, opcode 0, AA=0, TC=0, RA=0, **AD=0**, **CD=0**,
RCODE=0); QDCOUNT=1; ANCOUNT=0; NSCOUNT=0; **ARCOUNT=0**;
qname `w25dr.test`; QTYPE A; QCLASS IN. The message ends
at QCLASS -- there is no additional section at all. This
is exactly the stock-glibc emission shape for the packed
resolv.conf (`nameserver 10.0.2.2`, no `options` line):
with neither `options edns0`/`trust-ad` nor
RES_USE_EDNS0/RES_USE_DNSSEC set, glibc 2.35 emits RD-only
flags and no OPT RR. The arm's own decode print agrees
(:50899 id=0x93c5 sport=51759 qtype=1 name=w25dr.test).

The lane doc :78-79 describes this same query as "(id,
RD+AD flags, QD=1 `w25dr.test` A IN, EDNS OPT RR)" and the
TRACK-U `| w25-dns-resolve |` row repeats "(id, RD+AD,
QD=1, EDNS OPT)" -- **two invented wire attributes on two
surfaces**, both falsified by the committed bytes (the
sidecar's own enumeration -- "id 93c5, RD flags, QDCOUNT
1" -- is the honest one). The evidence is fine; the
description is not. m.

### The answer wire bytes decode correctly

`w25dr ans=` at :50902 carries 44 bytes:

```
93 c5 | 85 80 | 00 01 | 00 01 | 00 00 | 00 00 |
<question verbatim> |
c0 0c | 00 01 | 00 01 | 00 00 00 3c | 00 04 | 0a 00 02 02
```

id echoes the query; flags 0x8580 = QR|AA|RD|RA
(`w24_dns_pkt`'s `0x8480 | RD-when-the-query-set-it`);
QDCOUNT=1 ANCOUNT=1 NSCOUNT=0 ARCOUNT=0; the question
section is byte-identical to the query's own; the answer
record is NAME 0xc00c (compression pointer to the
question's name), TYPE A, CLASS IN, TTL 60
(`W24_DNS_TTL`), RDLENGTH 4, RDATA `0a 00 02 02` =
10.0.2.2; the readable `rd=10.0.2.2` suffix matches the
served RDATA. The sidecar's "flags 8580 (QR RD RA)"
enumerates the numeric flags correctly and underclaims
only the AA bit -- an underclaim, not a defect.

### The resolver path is real glibc; the backend is disclosed-synthesized

Adjudication of "the FIRST real DNS resolution e2e":
the RESOLVER PATH is real end to end -- the persona's only
name-resolution call is `getaddrinfo("w25dr.test", "7",
&hints, &res)` (init.c :374, hints AF_INET|SOCK_STREAM),
the packed initramfs carries the honest config
(resolv.conf `nameserver 10.0.2.2`; nsswitch `hosts:
files dns`; /etc/hosts localhost-only -- verified by
re-packing: the cpio contains exactly init + those config
files), so the files miss falls through to a real wire
query the libc itself composed (id/sport are not baked --
the sidecar records an earlier run emitting
0x445d/53563), and the libc's own parser accepted the
response (`gai rc=0`, the sockaddr read out of `ai_addr`,
never asserted). The BACKEND is the wire's staged :53 zone
(`W25_DNS_ADDR == W21_GW_IP` serving the gateway's own
record so the resolved value lands on the live :7 peer) --
and every claims surface discloses it: doc "the wire's
synthesized nameserver" + "Peer wire SYNTHESIZED, named",
init.c header, sidecar "the wire's synthesized :53
endpoint" + "stages the synthesized answer", impl pin
needles "SYNTHESIZED". This satisfies the established
w23/w24 peer-SYNTHESIZED disclosure doctrine: peer wire
synthesized, named as such. The claim is honest -- the
resolution path is real; the nameserver is staged and
named staged.

### The resolved value is load-bearing; the session decodes

`resolved=10.0.2.2` == the served RDATA == the `rd`
record; the resolved sockaddr then drives a real connect
on the wire's :7 peer: `conn pr=1 err=0` (POLLOUT +
SO_ERROR clean), `send rc=18` == `len("w25dr resolve
use\n")`, `recv rc=23` == `len("veridian w23 tcp
reply\n")`, `rxd=` hex decodes byte-exact to that reply,
`echo ok=1` set inside the memcmp success branch, then
shutw/eof/close and the /proc/net/tcp ledger row
`0F02000A:981A 0202000A:0007 06` = 10.0.2.15:38938 ->
10.0.2.2:7 in TIME_WAIT. The w15net session fields
corroborate (tsy=1 sya=1 tes=1 tdt=1 trp=1 tux=0 trs=0
tcb=0). The resolution is load-bearing, not decorative.

### Census recount is honest; emit-before-check is ABSENT

`w25dr done: drq=1 dra=1 dro=0` at :176941 recounts the
verbatim wire marks exactly (one `qry=` print, one `ans=`
print, zero staged empties for the lane name); the
boot-time census :36031 prints all-zero; the guest census
`done gai=1 conn=1 echo=1 ok=1` derives from the ok_*
fields, and the rpl recap repeats the recorded fields 24x.
Persona side, the counted fields set ONLY inside their
success branches: `ok_gai = 1` (:414) inside `gai == 0 &&
res != NULL`, `ok_echo = 1` (:502) inside the memcmp
match, `ok_conn = 1` (:530) inside `pr > 0 && err == 0`
after the session, and the done snprintf (:566-571) reads
all three after every check -- the emit-after-check
ordering the posix-timer lane lacked. Leg side, `dr_q`
increments inside the well-formed gate, `dr_a`/`dr_o`
inside their staged branches after the pending slot
commits, the per-event prints are gated on their own
counters, and the census reads the counters at teardown.
A failed stage counts 0 -- the F-W25TM-REV-1
emit-before-check class does not exist here.

### Merge self-union is complete and correct

`git diff d4cb8b158^1 d4cb8b158 -- vmm_smoke/src/linux_leg.rs`
touches zero lines containing w25dr/W25_DNS/dr_q/dr_a/
dr_o/w24_dns_pkt -- the lane's arm block survived the
union verbatim, and slicing the arm (from `} else if
f.len() >= 34` to the tcp-listen comment) on the lane tip
and on HEAD produces byte-identical text. The
integration-side diff carries zero
kernel/src/shared/libveridian bytes; init is touched only
at the `init/src/loader.rs` re-aim (whose diff names the
live `4045` literal). The union is complete and
semantically identical to the lane's own arms.

### stage_span chain is honest

Live `limit: 4045` in `init/src/loader.rs` :2804 carries
the w25-dns-resolve provenance entry verbatim: "the w25dr
census arms + zone-select code unioned on top of
posix-timer fit inside the first LOAD's existing 115th
page -- FEATURED union ELF re-measured on this merged tree
... 140 PT_LOAD pages (115+14+11) = demand 157, band
3888..4045 HELD inside fence headroom 4045..4096
(lane-tip measure recorded verbatim: 138 PT_LOAD 113+14+11
demand 155 -> 4043; union supersession re-derived at
merge)" -- consistent with the lane doc's own record.

### Negative space and fabrication sweep

Zero `w25dr fail` marks; zero panic/Oops/BUG/vec=0xd;
every counted mark is singleton (the rpl recap exactly
x24); foreign persona censuses all-zero; the leg census
prints exactly twice (boot zero + teardown).

## Findings

### F-W25DR-REV-1 (m) -- the emitted query's wireform is falsified on two claims surfaces

The lane doc :78-79 describes the emitted query as "(id,
RD+AD flags, QD=1 `w25dr.test` A IN, EDNS OPT RR)" and the
TRACK-U `| w25-dns-resolve |` row repeats "(id, RD+AD,
QD=1, EDNS OPT)". The committed `w25dr qry=` bytes carry
flags 0x0100 -- RD set, AD and CD clear -- and ARCOUNT=0:
the 28-byte message ends at QCLASS with no additional
section at all. The shipped resolv.conf carries no
`options`, so stock glibc emits neither AD nor EDNS0 --
the invented attributes contradict both the committed
evidence and the committed config. The sidecar's own
enumeration ("id 93c5, RD flags, QDCOUNT 1") is honest,
so this is a doc+ledger falsification of the wireform, not
an evidence defect: the carrier bytes are exactly the
stock emission. FIXED: both surfaces describe the emitted
query verbatim (RD-only flags, no additional records --
or name the emitted shape however they like as long as
the falsified enumeration is gone).
Pin: `defect_m_w25dr_rev1_query_wireform_falsified`.

### F-W25DR-REV-2 (n) -- the TRACK-U row's pin count miscounts the committed file

The `| w25-dns-resolve |` row's pin column ends "12
tests"; the committed `r_w25_dns_resolve.rs` carries
exactly 11 `#[test]`s (the lane doc's own "(11 tests)" is
correct). FIXED: the row's pin count matches the
committed file.
Pin: `defect_n_w25dr_rev2_tracker_pin_count`.

### F-W25DR-REV-3 (n) -- the unexercised resolver surface is named nowhere

The proof covers one A query for one fabricated name
against one synthesized zone entry. Unexercised: AAAA /
AF_UNSPEC dual-query, NXDOMAIN/NODATA negative answers,
TC-bit truncation to TCP retry, retransmission/timeout,
EDNS0, multiple nameservers / failover, search-list
expansion, CNAME chase, multi-answer records, getaddrinfo
hint variants (no-hints, AF_UNSPEC, non-numeric service,
AI_ADDRCONFIG). No claims surface enumerates it (the
F-W25PT-REV-6 class). FIXED: the lane doc (or another
claims surface) enumerates the unexercised resolver
surface verbatim.
Pin: `defect_n_w25dr_rev3_unexercised_surface_unnamed`.

## Dispositions

F-1 is a records correction on two surfaces (the doc's
mechanism parenthetical and the TRACK-U row's enumeration
-- "RD flags, no additional records" is the honest
shape). F-2 is a one-character ledger correction. F-3 is a
doc paragraph. None requires re-running the carrier; none
touches the committed wire evidence, which is honest.

Re-derived independently in
`kernel/tests/r01a-host/src/r_rev_w25_dns_resolve.rs`:
nineteen green re-derivation pins + three `defect_*` pins
asserting the FIXED states (expected-red until corr).
Evidence: `kernel/logs/rev-w25-dns-resolve/`.

## Corrective addendum (corr-w25-dns-resolve)

Written after the findings above; nothing in them was
edited. Lane `corr/w25-dns-resolve` off
`wave1/integration` tip `d6297e9ad` (the review's own
merge tip); pin file
`kernel/tests/r01a-host/src/r_corr_w25_dns_resolve.rs`;
corr doc `docs/tracku/CORR_W25_DNS_RESOLVE.md`.

| id | status | closure |
|---|---|---|
| F-W25DR-REV-1 | CLOSED | `docs/tracku/W25_DNS_RESOLVE.md` :78-79 and the TRACK-U `| w25-dns-resolve |` row now describe the emitted query verbatim -- id, RD flags, QD=1 `w25dr.test` A IN, no additional records (the option-less resolv.conf emits neither AD nor an OPT RR). The committed `w25dr qry=` bytes (flags 0x0100, ARCOUNT=0, the 28-byte message ending at QCLASS) are untouched -- the evidence was always honest; only the enumeration was invented. |
| F-W25DR-REV-2 | CLOSED | The `| w25-dns-resolve |` row's pin count reads "11 tests", matching the committed `r_w25_dns_resolve.rs` (11 `#[test]`s; the lane doc's own "(11 tests)" was already right). |
| F-W25DR-REV-3 | CLOSED | `docs/tracku/W25_DNS_RESOLVE.md` gains "Not exercised (the resolver surface's negative space)" enumerating the unexercised surface verbatim: AAAA/AF_UNSPEC dual-query, NXDOMAIN/NODATA negative answers, TC-bit truncation to TCP retry, retransmission/timeout, EDNS0, multiple nameservers/failover, search-list expansion, CNAME chase, multi-answer records, getaddrinfo hint variants (no-hints, AF_UNSPEC, non-numeric service, AI_ADDRCONFIG). |

Defect pins: `kernel/tests/r01a-host/src/
r_rev_w25_dns_resolve.rs` frozen verbatim --
`defect_m_w25dr_rev1_query_wireform_falsified`,
`defect_n_w25dr_rev2_tracker_pin_count`, and
`defect_n_w25dr_rev3_unexercised_surface_unnamed` all
flip green on the same basis (each FIXED state now
holds on the healed surfaces).

Paired gates in `kernel/logs/corr-w25-dns-resolve/`;
verbatim tails in `kernel/logs/solo-integration/
corr-w25-dns-resolve.cmd.txt`. The carrier was not
re-run: every fix lands on record surfaces (the lane
doc, the TRACK-U row), no emitted byte changed, and
the committed wire evidence stands verbatim.
