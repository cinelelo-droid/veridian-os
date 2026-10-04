# REVIEW: w24-http-complete -- hostile independent re-derivation

Lane `rev-w24-http-complete` (branch `rev/w24-http-complete`).
Subject: `w24-http-complete` merged on `wave1/integration` at
`108a4b15d` (impl tip `bd3d3480b`, merge parents `50bc5a094` +
`bd3d3480b`). Doc `docs/tracku/W24_HTTP_COMPLETE.md`; canonical
carrier
`kernel/logs/w24-http-complete/carrier-release.host-smp1-m768.log`;
sidecar `kernel/logs/solo-integration/w24-http-complete.cmd.txt`;
impl pin `kernel/tests/r01a-host/src/r_w24_http_complete.rs`.

Basis: independent re-derivation from the committed carrier bytes
(334,414 lines, sha256
`f5b50ba6687e0dc30dc21ba7e1b00b6a74efb40d65c22cb500cbefad52e23438` --
byte-exact against the committed `.cmd.txt` and the sidecar), the
merged `vmm_smoke/src/linux_leg.rs` + `tools/linux-guest/src/
net-init.c` + `vmm_smoke/src/boot/consumer.rs` sources, the
merge's first-parent tree, and the impl lane's own frozen stall
carrier `kernel/logs/w24-http-fetch/carrier-release.
host-smp1-m768.log` -- never the lane doc's own narration. The
impl pin's own gates hold on the merged tip: all 17 `#[test]`s
green under the host suite.

## VERDICT: SOUND -- 0 critical / 0 major / 0 minor / 1 note

Every load-bearing claim re-derives SOUND from committed bytes
and merged sources: the full HTTP exchange is byte-exact (the
non-blocking `connect()` to the SYNTHESIZED 10.0.2.2:80 peer
through the completing ACK, the 37-byte `GET /w24`, the staged
`HTTP/1.0 200` in three segments, the peer's FIN|ACK, the guest's
`recv()==0`, the verbatim `w24 rxd=` body hex, `close()`, the
`/proc/net/tcp` dump, `w24 done`, the park); the never-had-jiffies
bound that froze the impl probe at `st=5`/`dok=0` is dead
(`dok=1`, both frozen signatures absent, `fires=25768 <=
due+wake=25768`, `vec30=0 io=0 pic=0`); the corr F-7 fix is
present in merged truth exactly as claimed; the :7 regression
session walks end-to-end in the same run; both census ledgers
carry the doc's clean shapes; bookkeeping is verbatim on every
checked record. The one defect is a narration slip in the lane
doc's own verdict: `(no bound tripped)` is falsified by the
`w15 post-userspace bound: 8192 kernel exits` that fired at
carrier :334282 -- the designed end-state bound the lane's own
sidecar names verbatim -- plus the `w18 err bound:` teardown
print at :334411 (F-1).

## Per-claim re-derivation

### (1) THE EXCHANGE -- VERIFIED byte-level

Guest side (`tools/linux-guest/src/net-init.c` :925-1081):
`socket()` + `O_NONBLOCK` + `connect()` to `sin_port=htons(80)`,
`s_addr=htonl(0x0a000202)` -- tolerates `EINPROGRESS`, then
`wait_fd(hs, POLLOUT, 30000)` + `SO_ERROR` and prints
`w24 connect pr=%d err=%d`. Carrier :272036 carries
`w24 connect pr=1 err=0` -- poll signalled writable, `SO_ERROR=0`
-- exactly the sidecar's verbatim quote (this is the only
`w24 connect` line; the EINPROGRESS arm printed nothing).

Wire side (`vmm_smoke/src/linux_leg.rs`): `W24_HTTP_PORT == 80`
dispatch at :6020, `W24_ISN = 0x7724_0000` at :5258. The SYN arm
(:6053+) registers per-session state and stages the SYN-ACK;
carrier :270995 decodes the guest's real SYN (60-byte dump:
sport 33530, `seq=0xa0bf6caf`, flags SYN, 10.0.2.15 ->
10.0.2.2:80); :270996 `syn sport=33530 seq=0xa0bf6caf conn=1`;
:270997 `synack seq=0x77241000 ack=0xa0bf6cb0 staged` -- ISN math
verified independently: `0x7724_0000 + (conn=1)<<12 =
0x77241000`, and `ack = guest_seq + 1`. :271006 `estab
seq=0xa0bf6cb0 ack=0x77241001` -- the completing ACK consumed
(F-7 fix live, see (3)).

The request: :272049 `w24 http req n=37 seq=0xa0bf6cb0` +
`req path=ok` at :272050 -- the wire's `GET ` + `path=` parse
accepted `/w24` (needle at :6186-6195). Guest side prints
`w24 send rc=37` (:273077) -- `sizeof req - 1` of the
`"GET /w24 HTTP/1.0\r\nHost: veridian\r\n\r\n"` literal is 37,
byte-identical to the doc's claim.

The staged response (:6207-6253 computes `Content-Length` digits
from `body.len()`): :272051 `seg seq=0x77241001 n=39` (headers,
39 bytes: `HTTP/1.0 200 OK` + `Content-Length: 44` + blank
line), :272052 `n=22` + :272053 `n=22` (the 44-byte body split
at `body[..22]`/`body[22..]`), :272054 `finack staged` --
`hsg=3`, `hfa=1` on the census.

The close: :274101 `w24 rx total=83 eof=1` -- 39+44=83,
`recv()==0` on the peer's FIN; :275620 `w24 status=200 clen=44
body=44 eof=1 ok=1` -- status code, Content-Length parse, and
byte-count equality all asserted guest-side; :278481 `w24
rxd=766572696469616e...` hex-decodes byte-exact to
`"veridian w24 http fetch body -- wire-served\n"` (`W24_BODY`,
44 bytes -- independently re-decoded, not pattern-matched);
:279338 `w24 close rc=0`; :280263 `w24 tcpdump begin` ->
:287603 the single /proc/net/tcp row `0F02000A:E8D0
0202000A:0007 06` -- the :7 session's TIME_WAIT (guest-initiated
close lingers; the :80 session fully closed after the peer's
FIN -- passive close, no LAST_ACK/TIME_WAIT row to print, TCP-
correct); :288308 `w24 done`; :289222 `w19 netinit park`.

### (2) BOUND DEATH -- VERIFIED

The last `w15net done:` at :334398 carries `st=15 dok=1 fok=2
qen=2` -- the probe reached DRIVER_OK (0xF = ACKNOWLEDGE|DRIVER|
FEATURES_OK|DRIVER_OK), both feature-ok and queue enables
counted. The impl lane's frozen signatures are ABSENT from this
carrier: zero `st=5 dok=0` and zero `w19 netinit fail ifindex`
lines (both present verbatim in the frozen
`w24-http-fetch` carrier -- the honest baseline characterization
the impl pins intentionally assert against). `w23 done:` at
:334394 carries `vec30=0 io=0 pic=0` (no fabricated delivery)
and `due=25768 fires=25768 wake=0 apolls=0` -- `fires <=
due+wake` honest, every fired deadline delivered src=due on the
live comparator (`guest_tsc()` reads the real `_rdtsc()` at
consumer.rs:811-814; `tsc_deadline` armed verbatim from the
guest's MSR write at :1211; `tsc_fires` counted on delivery at
:1280).

### (3) PEER WALK -- the corr F-7 fix -- VERIFIED

At merged HEAD, `linux_leg.rs` carries `if self.http_st == 1 {`
at :6130 (completing ACK: st -> 2, `http_est` counted) and the
STANDALONE `if self.http_st == 2 {` at :6158 -- NOT
`else if self.http_st == 2` (absent verbatim). A completing ACK
that also carries the FIN flag is consumed same-pass: the F-7
fix is real in merged truth, and the observed exchange exercised
the fixed shape end-to-end. Zero `vmm_smoke/src` bytes in this
lane's delta (`git diff --name-only 50bc5a094 108a4b15d` over
production roots is empty -- 8 evidence/bookkeeping files only).

### (4) :7 REGRESSION -- VERIFIED

In the same carrier: :254124 `w23 tcp syn seg=` (the real SYN
dump), :254125 `syn sport=59600 seq=0x99db3fa3`, :254126
`synack seq=0x77230000 ack=0x99db3fa4 staged`, :254135 `estab`,
:255178 `w23 tcp data n=22`, :259111 `w23 tcp fin` +
`finack staged`, :259121 `w23 tcp closed`. The :7 chain is
intact end-to-end; the residual named in the doc -- the :7 peer
keeping its pre-existing `else if self.tcp_st == 2` F-7-class
shape at :5816, unexercised by this session -- is verbatim-true
in merged source.

### (5) CENSUS -- VERIFIED field-exact

Last `w15net done:` (:334398) :80 ledger: `hcn=1 hsy=1 hya=1
hes=1 hrq=1 hbd=0 hsg=3 hak=4 hfa=1 hcl=1 hux=0 hrs=0 hcb=0
hdp=0` -- every claimed field and the `hya=hsy` shape
byte-exact against the doc's quoted clean shape. :7 ledger:
`tsy=1 sya=1 tes=1 tdt=1 tka=1 trp=1 tfi=1 tfa=1 tcl=1 tux=0
trs=0 tcb=0 tdp=0` -- all clean fields present. The early
census at :33538 (`st=4 dok=0`, mid-negotiation) is the honest
first print, not a frozen end-state; the doc's "last `w15net
done:`" framing is precise.

### (6) BOOKKEEPING -- VERIFIED; one narration slip (F-1)

- Carrier identity: sha256 `f5b50ba6...e23438` + 334,414 lines
  byte-exact vs the committed `.cmd.txt` record and the sidecar
  (recomputed live).
- Lane delta: `50bc5a094..108a4b15d` touches exactly 8 files --
  doc, TRACK-U row, lib.rs admits, `.gitignore` negation,
  carrier + `.cmd.txt`, sidecar, pin file. ZERO
  kernel/src/shared/init/tools/vmm_smoke bytes -- the
  `[DECISAO]` boundary is clean.
- lib.rs admits: `"r_w24_http_complete"` sorted in MODS between
  `r_w23_tcp_handshake` and `r_w24_http_fetch`;
  `"| w24-http-complete |"` sorted in ROWS; the
  `pub mod r_w24_http_complete;` END decl last with the re-aim
  comment -- all correct on the merged tip.
- TRACK-U END row `| w24-http-complete |` single-line at file
  end (:1143), `x17` matches the pin file's 17 `#[test]`s
  (all green on HEAD).
- `.gitignore` carries `!kernel/logs/w24-http-complete/**/*.log`
  with the honest description comment; `git check-ignore`
  confirms the log is trackable.
- US-ASCII: zero non-ASCII bytes in doc, sidecar, pin file,
  TRACK-U row; the carrier `.log` stream carries its own guest
  bytes under the standing evidence exemption.
- Sidecar: every verbatim log quote re-checked (census ledgers,
  `due=25768 fires=25768`, the exchange chain, `w24 connect
  pr=1 err=0`); SYNTHESIZED naming honest -- the doc scopes
  peer bytes as wire-synthesized vs guest-side real bytes
  throughout.
- Guest flow order in source: `w23 done` (:899) -> w24 block ->
  `w19 netinit park` (:1079) -> `park:` -- matches the carrier's
  print order.

F-1 (n): the doc's verdict parenthetical `(no bound tripped)`
at :97 is falsified by its own carrier: `w15 post-userspace
bound: 8192 kernel exits, last user rip=0x403bb2` fired at
:334282 -- the designed end-state bound the lane's own sidecar
names verbatim ("on its own teardown bound -- not on a park
casualty") -- and the `w18 err bound:` teardown print stands at
:334411. Same exposure class as F-W24HF-REV-8 (the impl lane
was charged for a bound name that named no bound that exists);
here the naming runs the other way -- a "no bound" claim
against two bound lines that did print. The mechanism is fully
sound; the record mislabels the exit. FIXED: the verdict names
the fired bound verbatim (`w15 post-userspace bound` -- the
designed end-state teardown bound) instead of denying any
bound tripped.

## Findings

### F-W24HC-REV-1 (n) -- verdict parenthetical "(no bound tripped)" falsified by the fired post-userspace bound

`docs/tracku/W24_HTTP_COMPLETE.md` :92-97 ends the lane's
verdict "the run ends at its terminal marker `[vmm_smoke]
exiting; teardown via SYS_PROCESS_EXIT` (no bound tripped)."
The committed carrier falsifies it: :334282 `[vmm_smoke] w15
post-userspace bound: 8192 kernel exits, last user
rip=0x403bb2` (the designed end-state bound -- pid1 parked in
`pause()`, the park-churn kernel-exit count reaching 8192 IS
what gates the teardown) and :334411 `[vmm_smoke] w18 err
bound: band excl -ENOSYS entry stamp; ...` before the terminal
marker at :334414. The lane's own sidecar records the truth
verbatim: "the `w15 post-userspace bound: 8192 kernel exits`
tripped while pid1 sat parked in `pause()` -- the designed
end-state bound." FIXED: the verdict names the bound that
fired verbatim (e.g. "on the designed `w15 post-userspace
bound` end-state teardown bound") rather than claiming none
tripped. Defect pin: `defect_n_w24hc_rev1_bound_denial_fired`.

## Checked and waived

- `/proc/net/tcp` post-close dump carries only the :7
  TIME_WAIT row, no :80 row: TCP-correct -- the :80 session
  took the peer's FIN first (passive close, fully closed
  state, no row to print); the :7 session's guest-initiated
  close lingers TIME_WAIT. The impl-lane source comment
  ("rows for both connections") overdescribes but is not a
  w24-http-complete claim. Waived.
- `apolls=0` vs the doc's "`apolls=` counted": the counter
  machinery is real (`deadline_armed()`-gated poll counting
  in consumer.rs); it counted zero armed-deadline park polls
  on this run because the tick comparator's fires arrived
  through `due`. "Counted" is defensible as "the counted
  field printed". Waived.
- `fires == due == 25768`: every fired LAPIC TSC-deadline
  delivered `src=due`; consistent with `vec30=0` (no
  fabricated vec injection). Waived.
- `w24 http syn seg=` 60-byte dump: independently decoded to
  the real guest SYN (IPv4+TCP, 10.0.2.15:33530 ->
  10.0.2.2:80, seq `0xa0bf6caf`, flags SYN) -- the wire
  prints real guest bytes. Waived.
- `w24 connect pr=1 err=0` is the only `w24 connect` print;
  the `EINPROGRESS` arm correctly printed nothing (the
  `!= EINPROGRESS` guard). Waived.
- The impl lane's two declared-expected-red log pins assert
  the FIXED-state exchange against the frozen `st=5` stall
  carrier: red by the impl's own declaration on that log;
  the frozen log's honest characterization stands. Waived.
- `hak=4` on the :80 ledger: peer-ACK-side counter, not a
  claimed field in the brief's clean-shape list; present and
  plausible under the observed 4 peer ACK prints (estab
  completing ACK, post-finack ACK, st==3 ACKs). Waived.

## Corrective addendum (corr-w24-http-complete)

The lone finding is addressed on `corr/w24-http-complete`
(branched off the `wave1/integration` tip carrying this
review's merge, `8f0f68d42`). Finding text above is unchanged;
the row names where the correction landed. The closure is a
record correction on the lane doc's own verdict --
`docs/tracku/W24_HTTP_COMPLETE.md` now names the bound that
fired verbatim. Zero `kernel/src`/`shared`/`init`/`tools`/
`vmm_smoke` bytes; the frozen review pin file carries zero
bytes in the lane delta. No corrective carrier re-run is
owed: the bound prints the finding cites are already on the
committed carrier (the review re-derived them there), so the
committed carrier stays the runtime evidence under the frozen
pins, and the fix's obligation is re-derived host-side by
`r_corr_w24_http_complete.rs` (the bound lines re-parsed off
the carrier in order -- `w15 post-userspace bound` before
`w18 err bound:` before the terminal marker -- and the
corrected verdict window re-read for the bound's name and the
dropped denial).

| id | status | closure |
| --- | --- | --- |
| F-W24HC-REV-1 | CLOSED | The verdict in `docs/tracku/W24_HTTP_COMPLETE.md` now reads "the run ends on the designed `w15 post-userspace bound: 8192 kernel exits` end-state teardown bound (the `w18 err bound:` teardown print follows) before its terminal marker `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT`" -- the fired bound named verbatim, the `(no bound tripped)` denial gone. Re-derived in `corr_rev1_verdict_names_fired_bound` (the carrier's bound lines re-asserted in order, the lane sidecar's own naming re-read, and the corrected verdict section asserted to name `post-userspace bound` with `no bound tripped` absent anywhere in the doc). |

Defect pins: `defect_n_w24hc_rev1_bound_denial_fired` asserts
the corrected state and flips green on this branch with zero
edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w24_http_complete.rs`.
