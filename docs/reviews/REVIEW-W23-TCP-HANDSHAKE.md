# REVIEW-W23-TCP-HANDSHAKE -- hostile independent review of feat/w23-tcp-handshake

Lane: `rev/w23-tcp-handshake`. Subject: `feat/w23-tcp-handshake`
(impl `f12a298fc` + merge `34071fa66` on `wave1/integration`).
Reviewer basis: independent re-derivation from the committed
carrier log (`kernel/logs/w23-tcp-handshake/carrier-release
.host-smp1-m768.log`, sha256
`6ee5b4932219e77dab414d2500ab3cde56f1d09653a4d89d6d3b53d9ec981fb8`,
320839 lines -- both match the committed `.cmd.txt`), the merged
`vmm_smoke`/`tools` sources, and git-level lib.rs audits. The
lane doc was NOT trusted. Evidence:
`kernel/logs/rev-w23-tcp-handshake/evidence-slices.log` +
`source-audit.log`. Pins:
`kernel/tests/r01a-host/src/r_rev_w23_tcp_handshake.rs`.

## VERDICT: REVISE -- 0 critical / 0 major / 2 minor / 1 note

The mechanism claim is SOUND end to end: the guest's first real
TCP session re-derives verbatim from the committed carrier --
a real guest SYN egresses on the wire (bounded-60 hex dump shows
the eth/IPv4/TCP head with the guest MAC `02:76:65:72:69:64`,
src 10.0.2.15:57434 -> dst 10.0.2.2:7, seq `0x3841ec35`, MSS
option), the synthesized peer answers SYN-ACK with its own ISN
`0x77230000` and a checksum-correct fold, the completing ACK
establishes, 22B of guest data drain a TX segment and are ACKed,
a staged 23B reply is pushed and `recv()` returns it verbatim
(`rxd=` hex decodes to `veridian w23 tcp reply\n`), and the
orderly close walks FIN -> FIN|ACK -> final-ACK -> closed. The
state walk arms are honest in source and the final census
(`tsy=1 sya=1 tes=1 tdt=1 tka=1 trp=1 tfi=1 tfa=1 tcl=1 tux=0
trs=0 tcb=0 tdp=0`) matches the log byte-for-byte. The defects:
the final-ACK emission is attributed to `close()` on four lane
surfaces when the committed log shows `w23 tcp closed` landing
BEFORE every post-shutdown guest mark (the final ACK is the
guest TCP stack's automatic ACK of the peer's FIN, drained
before userspace caught up); a pre-existing lib.rs census-admit
loss for audit-merge-24 surfaced during the heal-claim audit;
and the peer's endpoint-blind SYN-restage/RST arms are an
unnamed fidelity simplification.

## Per-claim re-derivation

### (1) First real TCP session e2e -- VERIFIED (with F-1)

Every stage needle is present in the canonical carrier, in
order, with mutually consistent seq/ack edges:

```
257901: w23 tcp syn seg=  (bounded-60 hex: eth dst
         52:55:0a:00:02:02 src 02:76:65:72:69:64, IPv4 tot_len
         0x003c=60 proto 6, 10.0.2.15->10.0.2.2, sport 0xe05a
         dport 0x0007 seq 0x3841ec35 win 0xfaf0, MSS 0x05b4)
257902: w23 tcp syn sport=57434 seq=0x3841ec35
257903: w23 tcp synack seq=0x77230000 ack=0x3841ec36 staged
257911: w23 tcp estab seq=0x3841ec36 ack=0x77230001
258940: [guest] w23 connect pr=1 err=0
258953: w23 tcp data n=22 seq=0x3841ec36
258954: w23 tcp ack staged
258955: w23 tcp reply n=23 staged
259980: [guest] w23 send rc=22
261037: [guest] w23 recv rc=23
262870: [guest] w23 rxd=766572696469616e2077323320746370207265
        706c790a            (= "veridian w23 tcp reply\n")
262883: w23 tcp fin seq=0x3841ec4c   (= ISN+1+22, the edge)
262884: w23 tcp finack staged
262892: w23 tcp closed
263910: [guest] w23 shutw rc=0
264912: [guest] w23 eof rc=0
265771: [guest] w23 close rc=0
266696: [guest] w23 tcpdump begin
274035: [guest]   0: 0F02000A:E05A 0202000A:0007 06 ...
         (guest /proc/net/tcp TIME_WAIT row for the session)
274740: [guest] w23 done
275654: [guest] w19 netinit park
320824: w15net done: ... tsy=1 sya=1 tes=1 tdt=1 tka=1 trp=1
         tfi=1 tfa=1 tcl=1 tux=0 trs=0 tcb=0 tdp=0 ... dok=1
```

The seq arithmetic is self-consistent across both directions:
guest edge `0x3841ec35` -> `+1` estab -> `+22` data -> FIN at
`0x3841ec4c`; wire edge `0x77230000` -> `+1` -> `+23` reply ->
FIN|ACK at `0x77230018`; `tcp_wnxt` reaches `0x77230019` when
the final ACK closes. No earlier TCP session exists -- the w19
netinit persona's traffic before this block is ARP+ICMP+UDP
only (`asol=1 arep=1 ies=4 ier=4` at census; the w23 SYN is the
first `w23 tcp` line and `tsy=1`).

Guest-side source confirms the claim's syscall shape:
`net-init.c` opens `SOCK_STREAM`, `connect()`s non-blocking to
`10.0.2.2:7` with a 30s `poll`, harvests `SO_ERROR`, `send()`s
the 22-byte `veridian w23 tcp data\n`, `recv()`s and prints the
`rxd=` hex, `shutdown(SHUT_WR)`, reads `recv()==0`, `close()`s,
dumps `/proc/net/tcp`, prints `w23 done`. The virtio_net
feature set is `MAC|STATUS` only (no checksum offload) --
consistent with the peer checksumming every guest segment
itself.

### (2) Synthesized-peer state-walk honesty -- VERIFIED

`vmm_smoke/src/linux_leg.rs` TCP arm (:4968-5271) audited
line by line:

- served-port gate `dport == W23_SVC_PORT` (7) -> else `tux`;
- `doff < 20`/`seg_end` bounds -> `tux`; `w23_tcp_cksum` fold
  `== 0` accept else silent drop (`tcp_ckb`/`tcb`);
- SYN arm stages SYN-ACK (`seq=W23_ISN`, `ack=gseq+1`,
  `W23_WIN`, MSS option) -> `st=1` (`tsy`/`sya`);
- completing ACK (`flags&ACK && ackn==tcp_wnxt`) -> `st=2`
  (`tes`);
- data segment: `plen>0` advances `tcp_gnxt`, stages ACK
  (`tdt`,`tka`) and the 23B reply PSH|ACK when not FIN
  (`trp`);
- guest FIN: `tfi`, `gnxt+=1`, stage FIN|ACK `seq=tcp_wnxt`
  (`tfa`), `st=3`;
- last_ack: pure ACK `ackn==tcp_wnxt` -> `tcl`, `st=4` closed;
- seq below edge (`wrapping_sub > 0x8000_0000`): `tdp` +
  edge re-ACK, or FIN re-offer at `seq=wnxt-1` when last_ack;
- anything else -> `tux`; RST arm -> `st=0`, `trs`.

`w23_tcp_cksum` re-derived independently (RFC 1071 pseudo-header
+ 16-bit fold): the implementation is correct, and the gate is
real -- the committed SYN passed it (SYN-ACK staged at :257903)
and the fold-to-zero property was verified by emulating the
function over all four synthesized segment shapes (SYN-ACK,
ACK, PSH|ACK reply, FIN|ACK) at the logged seq/ack edges.
Census print at :5832-5857 emits exactly the asserted ledger
fields. `tux`/`trs`/`tcb`/`tdp` are all 0 in the clean run --
no stray segment, no RST, no checksum failure, no dup was
observed; the arms' presence is structural (source-verified),
not log-exercised. The named bound -- one tracked connection,
in-order delivery only, no reassembly -- is stated in the doc
and matches the source (no reassembly machinery exists).

### (3) `w15net done:` census ledger vs the actual log -- VERIFIED

Final census at :320824 carries verbatim
`tsy=1 sya=1 tes=1 tdt=1 tka=1 trp=1 tfi=1 tfa=1 tcl=1 tux=0
trs=0 tcb=0 tdp=0` plus `dok=1`. Every pin-asserted needle
(`syn seg=`, `sport=57434 seq=0x3841ec35`, `synack
seq=0x77230000 ack=0x3841ec36`, `estab`, `connect pr=1 err=0`,
`data n=22`, `ack staged`, `reply n=23`, `send rc=22`,
`recv rc=23`, `rxd=` hex, `fin seq=0x3841ec4c`, `finack`,
`closed`, `shutw`, `eof`, `close`, `tcpdump`, `w23 done`,
`w19 netinit park`) exists at the logged bytes above.

### (4) lib.rs heal claim -- VERIFIED at decl granularity (with F-2)

- Merge `6ab2df637` really did union-drop lib.rs to 0 bytes
  (`git show 6ab2df637:.../lib.rs` is empty).
- The feat-side reconstruction (P1 `10e019d67` + P2
  `c5101edab` additive + own admits) is superseded at tip by
  the integrator's union; tip lib.rs decl-set diff vs pre-merge
  base `6c39bde8a` is **945 + `r_w23_tcp_handshake` exactly** --
  zero pre-existing `pub mod` decls lost.
- MODS/ROWS admits are sorted (`"r_w23_tcp_handshake"` after
  `r_w22_second_boot_bound`; `"| w23-tcp-handshake |"` after
  `| w23-second-pass-rev |`), END decl carries the
  `successor_admits` hatch comment, TRACK-U row sits at END,
  `.gitignore` negation present, authored bytes US-ASCII.
- BUT at census-string granularity two admits are missing at
  tip: `"r_audit_merge24"` and `"| audit-merge-24 |"` -- see
  F-2.

### (5) Zero kernel/src bytes + structural hygiene -- VERIFIED

`git diff 6ab2df637..f12a298fc -- kernel/src shared init` is
empty; the impl's production footprint is `vmm_smoke` +
`tools/linux-guest` + test/doc/log surfaces only. Merge
`34071fa66` adds the same shape.

## Findings

### F-1 (m) -- "`close()` emits the final ACK" misattributes the emission (falsified ordering)

Four lane surfaces attribute the session's final ACK to
`close()`:

- lane doc :22 "`close()` emits the final ACK";
- TRACK-U row "`close()` final ACK -> confirmed closed";
- sidecar EVIDENCE chain "guest `w23 eof rc=0` -> `w23 close
  rc=0` -> `[vmm_smoke] w23 tcp closed`";
- pin header comment :35 "close() emits the final ACK".

The committed log falsifies both the mechanism and the order:
`w23 tcp closed` lands at :262892 -- BEFORE `w23 shutw rc=0`
(:263910), `w23 eof rc=0` (:264912), and `w23 close rc=0`
(:265771). Guest marks drain byte-wise through COM1 VM-exits,
so line order is real-time order. The final ACK is the guest
TCP stack's automatic ACK of the peer's FIN -- emitted on
FIN|ACK receipt as the stack transitions to TIME_WAIT (which
is exactly what the guest's own `/proc/net/tcp` dump shows at
:274035, state `06`), ~1000 mark-lines before `close()` even
returns. `close()` on a TIME_WAIT socket emits no segment. The
FIXED state names the stack-level emission (guest TCP stack
ACKs the peer's FIN on receipt; `closed` precedes the drained
post-shutdown marks) and corrects the sidecar chain.

### F-2 (m) -- audit-merge-24 MODS/ROWS census admits missing at tip (pre-existing base defect, surfaced)

`lib.rs` at tip carries the `pub mod r_audit_merge24;` decl but
NOT the `"r_audit_merge24"` MODS string or the `"|
audit-merge-24 |"` ROWS string -- both present at `c5101edab`
(the audit-merge-24 lane's own state), both absent at base
`6c39bde8a` AND at tip. The heal commit `305b65309` rebuilt
lib.rs from a pre-audit-merge-24 snapshot, and the
`34071fa66` merge resolution kept the base shape for those
lines, so `r_audit_merge24::lane_bookkeeping` panics on
`.expect("MODS admit")` at tip (and already did at base --
pre-existing red, not authored by this lane, surfaced by this
review's heal-claim audit). FIXED: both census strings
restored in their sorted positions.

### F-3 (n) -- endpoint-blind SYN-restage/RST arms unnamed in the doc

Two arms are endpoint-blind while the doc narrates a "faithful
peer": in `syn_rcvd`, ANY served-port SYN re-learns the tracked
endpoint (foreign SYN hijacks the session -- `tcp_lport`/`gip`
overwritten); the RST arm fires BEFORE the endpoint match, so a
served-port RST from any endpoint resets `st=0`/`trs`. Both are
defensible inside the "one tracked connection" bound, but the
simplification is not named. FIXED: the lane doc names the
endpoint-blind arms as a bound.

## Checked and waived

- `seg=` hex truncation at 60 bytes: named "bounded 60" in the
  source; the checksum could not be recomputed from the print
  alone (14 option bytes beyond the cut), so correctness was
  verified behaviorally -- the wire's own verified-correct fold
  accepted it -- not numerically. Named bound.
- Identical `timestamp_start`/`timestamp_end` in the committed
  `.cmd.txt`: sibling `w23-second-pass` sidecar shows the same
  runner quirk; not evidence of fabrication.
- Stray-SYN-in-established path: a same-endpoint reSYN hits the
  `tdp` dup arm (seq below edge), not `tux` -- the doc's `tux`
  enumeration is loose but the counter semantics are honest.
- Malformed/under-length served-port frames fall out of the
  outer bounds check uncountered: indistinguishable from
  non-served traffic at that point; a real peer silently drops
  too.
- Merge hygiene: single decl/MODS/ROWS/TRACK-U admit set, zero
  committed conflict markers, `.gitignore` negation present.

## Defect pins (expected-red until a corr lane heals)

- `defect_m_w23tcp_rev1_close_final_ack_attribution` (F-1)
- `defect_m_w23tcp_rev2_audit_merge24_census_admits` (F-2)
- `defect_n_w23tcp_rev3_endpoint_blind_arms_unnamed` (F-3)

Reviewer: Devin (lane rev/w23-tcp-handshake). Basis:
independent re-derivation only; zero production bytes authored;
zero edits to impl pins.

## Corrective addendum (corr-w23-tcp-handshake)

All three findings are addressed on `corr/w23-tcp-handshake`
(branched off the `wave1/integration` tip carrying this
review's merge, `61851b2f5`). Finding text above is unchanged;
each row names where the correction landed. All three closures
are doc/record-side on the impl lane's own surfaces (impl doc,
impl pin header comment, impl sidecar, impl TRACK-U row) plus
one integrator-owned census-admit restore in
`kernel/tests/r01a-host/src/lib.rs`. No corrective carrier
re-run is owed: every fix is narration/record or census-string
hygiene, and the committed canonical carrier stays the runtime
evidence under the frozen pins.

| id | status | closure |
| --- | --- | --- |
| F-1 | CLOSED | The session's final ACK is the guest TCP stack's automatic ACK of the peer's FIN on FIN|ACK receipt -- the TIME_WAIT transition (`/proc/net/tcp` row `0F02000A:E05A ... 06` at :274035), not a segment `close()` emits; `w23 tcp closed` (:262892) lands BEFORE the drained post-shutdown marks (`shutw` :263910 / `eof` :264912 / `close` :265771) because guest prints trickle byte-wise through COM1 VM-exits. Corrected on all four surfaces: `docs/tracku/W23_TCP_HANDSHAKE.md` (the session narrative names the stack-level emission and the drained-marks ordering), the impl TRACK-U row's close chain, `kernel/logs/solo-integration/w23-tcp-handshake.cmd.txt`'s EVIDENCE chain (re-chained to the logged order), and the `r_w23_tcp_handshake.rs` header comment. Re-derived live in `corr_rev1_final_ack_is_stack_emission` (log positions re-parsed, surfaces re-checked). |
| F-2 | CLOSED | `"r_audit_merge24"` and `"| audit-merge-24 |"` are restored in `kernel/tests/r01a-host/src/lib.rs` verbatim from the canonical `c5101edab` state, in their sorted positions (MODS between `r_audit_merge23` and `r_audit_pmint`; ROWS between `| audit-merge-23 |` and `| audit-mm-1 |`) -- healing the `305b65309` rebuild loss the review surfaced and returning `r_audit_merge24::lane_bookkeeping` (decl + admits + the 3-marker `Re-aim (audit-merge-24)` census) to green. Re-derived in `corr_rev2_audit_merge24_census_restored`. |
| F-3 | CLOSED | `docs/tracku/W23_TCP_HANDSHAKE.md` now names both endpoint-blind arms at their own bullets and in the named-bound sentence: ANY served-port SYN while `tcp_st <= 1` re-learns the tracked endpoint (`tcp_lport`/`tcp_gip` overwrite unconditionally -- a foreign SYN hijacks the session), and the RST arm fires before the endpoint match, so a served-port RST from any endpoint resets the session. Re-derived in `corr_rev3_endpoint_blind_arms_named` (the unconditional re-learn and the arm ordering re-parsed from `vmm_smoke/src/linux_leg.rs`). |

Defect pins: `defect_m_w23tcp_rev1_close_final_ack_attribution`,
`defect_m_w23tcp_rev2_audit_merge24_census_admits`, and
`defect_n_w23tcp_rev3_endpoint_blind_arms_unnamed` assert the
corrected states and flip green on this branch with zero edits
to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w23_tcp_handshake.rs`.
