# REVIEW -- w25-netlink-route (rev-w25-netlink-route)

Hostile independent review of the merged `feat/w25-netlink-route`
lane: merge `f785d3c0d` ("Merge remote-tracking branch
'origin/feat/w25-netlink-route' into wave1/integration"), parents
`aba3c4fc6` (the integration side: the rev-w25-io-uring merge)
and `5661f97e2` (the lane tip; lane branched off
`origin/wave1/integration` `4a3e3123e`). Reviewed tree:
`review/w25-netlink-route` cut at `f785d3c0d` itself -- the
wave1/integration tip. Every claim below was re-derived from
committed bytes and the carrier log -- none of the lane's
recorded numbers were trusted.

**VERDICT: REVISE -- 0C/0M/0m/4nn.**

## Re-derived TRUE (the lane's substantive claims all hold)

- **Carrier identity + clean run.** `kernel/logs/w25-netlink-route/
  carrier-release.host-smp1-m768.log` is 120,397 lines, sha256
  `ef8d55fd892e5775bec129849d562518f62ce91c8223668a1d3e143515af155a`
  (byte-identical to `.cmd.txt` `iter1_log_sha256`), tail :120397
  = `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT`,
  `iter1_terminal_marker=observed`, `marker_misses=0`,
  `exit_status=0`, `timeout_s=3600`, `smp=1`/`memory_mib=768`,
  the verbatim qemu command line (`-accel kvm -cpu host -m 768M
  -smp 1`). Zero real panic/BUG:/Oops/`vec=0xd` lines (the three
  `BUG` substring hits are `[TIMER DEBUG]` at :206/:208/:210).
- **All fifteen census marks byte-exact at their own line numbers,
  in wire order, singleton.** `w25nl ini pid=1 ppid=0 clk=0`
  :46535 -> `net ctl=3 idx=2 lor=0 lup=0 adr=0 msk=0 up=0
  mac=01:00:02:76:65:72 tries=0 ok=1` :49651 -> `drt rc=0 ok=1`
  :50812 -> `skt fd=4 ok=1` :51971 -> `bnd rc=0 pid=1 bpid=1
  ok=1` :53480 -> `bb2 dup=-98 bogus=0 ok=1` :54976 -> `bpn
  rc=-93 ok=1` :56181 -> `lnk rc=0 rcv=2 parts=3 links=2 seqok=3
  lo_idx=1 lo_op=0 eth_idx=2 eth_op=6 err=0 ok=1` :59434 -> `adr
  rc=0 rcv=2 parts=3 addrs=2 seqok=3 eth_idx=2 ip=10.0.2.15
  pfx=24 lo=1 err=0 ok=1` :62624 -> `rte rc=0 rcv=2 parts=8
  routes=7 seqok=8 dflt=1 gw=10.0.2.2 tbl=254 err=0 ok=1` :65627
  -> `trn rc=512 fl=32 trunc=1 rcv=2 parts=1 err=0 ok=1` :67828
  -> `bad rc=36 err=-95 ok=1` :69249 -> `cls rc=0 ok=1` :70410
  -> `cnt dumps=4 links=2 addrs=2 routes=7 ok=1` :72373 -> `all
  ini=1 ... cnt=1 ok=1` :75832 -> census `w25nl done: ini=1 ...
  all=1 dumps=4 links=2 addrs=2` :120388. Every `w25nl <stage> `
  needle is a singleton; zero `w25nl fail` marks exist anywhere.
- **Field-exact decodes.** `net`: `ctl=3` is ONE fd -- the single
  AF_INET/SOCK_DGRAM control socket opened at init.c :609 which
  serves every ioctl in the stage (lo addr/mask/flags, eth0
  index/addr/mask/flags/hwaddr) AND the later `SIOCADDRT` (drt
  leg, init.c :724); `idx=2` = eth0's kernel ifindex;
  `mac=01:00:02:76:65:72` read back via SIOCGIFHWADDR.
  `skt fd=4` -- fd 4 BECAUSE ctl fd 3 was still open (nothing
  closed; see F-1). `bnd pid=1 bpid=1`: `bind(nl_pid=getpid(),
  groups=0)` rc 0 + `getsockname` read-back equal. `bb2
  dup=-98` = same-pid second bind refused EADDRINUSE verbatim;
  `bogus=0` = the bogus port-id `0xfffff00` bind's honest rc 0
  (a port id need not be a live pid). `bpn rc=-93` =
  socket(AF_NETLINK, SOCK_RAW, 0xff) refused -EPROTONOSUPPORT.
  `lnk`: 3 NLMSG parts across 2 datagrams, every part's seq
  echoed (seqok=3==parts), lo at ifindex 1, eth0 at ifindex 2,
  `eth_op=6` = IF_OPER_UP. `adr`: eth0's `10.0.2.15/24`
  byte-exact out of ifaddrmsg+IFLA/IFA attrs, lo 127.0.0.1
  sighted. `rte`: 8 parts/7 routes to DONE, the default row
  `gw=10.0.2.2 tbl=254` (RT_TABLE_MAIN) -- the SIOCADDRT leg's
  route read back through netlink. `trn rc=512 fl=32`: the
  512-byte bound probe returned exactly 512 with MSG_TRUNC
  (0x20) set and `trunc=1`, then the dump drained to DONE.
  `bad rc=36 err=-95`: garbage nlmsg_type 0xffff answered by a
  36-byte NLMSG_ERROR datagram carrying -EOPNOTSUPP. `cls
  rc=0`. `cnt dumps=4 links=2 addrs=2 routes=7` = the persona's
  own ledger (GETLINK+GETADDR+GETROUTE+the truncated-probe
  GETLINK = 4 chains; lo+eth0 links; 127.0.0.1+10.0.2.15
  addrs).
- **Consistency vs the virtio_net userspace-NIC standard.** eth0
  ifindex 2, IPv4 10.0.2.15/24, default gw 10.0.2.2, table 254
  -- the QEMU user-mode (slirp) staged values every prior
  w19/w24/w25 net lane's census rides.
- **Census machinery intact at the merged tip.** Fifteen
  `let mut w25nl_<s> = 0u64;` decls (:13349-13363, after the
  w25iu block), fifteen `contains("w25nl <s> ") {`
  trailing-space UNGUARDED arms at BOTH the THR-line site
  (:17607-17656) and the tail-flush mirror (:22985-23050),
  ledger parses `w25nl_dumps/links/addrs +=` fed by the
  ungated `w25nl_dec_field` (:11006) reading the `w25nl cnt `
  mark at both sites, and the `w25nl done:` print at :25285
  strictly after `w25gr done:` (:25207) and `w25iu done:`
  (:25249) -- chronological lane order in source.
- **uapi re-check clean.** Every constant in
  `w25-netlink-route-uart.h` matches x86_64 uapi: syscall nrs
  socket 41 / sendto 44 / recvfrom 45 / recvmsg 47 / bind 49 /
  getsockname 51 / clock_gettime 228 / sched_yield 24; AF_NETLINK
  16, NETLINK_ROUTE 0, SOCK_RAW 3; NLM_F_REQUEST 0x01,
  NLM_F_DUMP 0x300; NLMSG_ERROR 2, NLMSG_DONE 3;
  RTM_NEWLINK 16 / GETLINK 18, NEWADDR 20 / GETADDR 22,
  NEWROUTE 24 / GETROUTE 26; IFLA_IFNAME 3, IFLA_OPERSTATE 16;
  IFA_ADDRESS 1, IFA_LOCAL 2; RTA_DST 1, RTA_OIF 4,
  RTA_GATEWAY 5, RTA_TABLE 11; RT_TABLE_MAIN 254, IF_OPER_UP 6;
  ioctls SIOCGIFFLAGS 0x8913 / SIOCSIFFLAGS 0x8914 /
  SIOCSIFADDR 0x8916 / SIOCSIFNETMASK 0x891c /
  SIOCGIFHWADDR 0x8927 / SIOCADDRT 0x890B / SIOCGIFINDEX 0x8933;
  MSG_TRUNC 0x20, MSG_DONTWAIT 0x40; errno table EAGAIN 11 /
  EINVAL 22 / EPROTONOSUPPORT 93 / EOPNOTSUPP 95 / EADDRINUSE
  98. rtgenmsg/ifinfomsg/ifaddrmsg/rtmsg/rtattr/nlmsghdr/
  nlmsgerr/sockaddr_nl/msghdr/iovec/ifreq/rtentry struct
  layouts all correct.
- **stage_span prov chain verified byte-exact at every hop --
  the suspicious "identical numbers" union clause is TRUE.**
  The armed spec is a single `base: 3888, limit: 4057` row at
  :2804 with the chronological `/* Re-aim ... */` chain on the
  same line. This review rebuilt ALL THREE recorded members with
  the verbatim RUSTFLAGS recipe (`-Tagent.ld --entry=_start -z
  max-page-size=4096 -C relocation-model=static -C
  code-model=small -static --no-dynamic-linker`,
  `--features w22-virtio-console`): (a) parent union
  `aba3c4fc6` -> 125+15+11 = 151 PT_LOAD, demand 168 -> the
  io-uring clause's recorded `4056` arm, reproduced exactly
  (sha256 `76ffc6bc329f85c61be8347ca2ddef0296a0b480fec04bf1eed853042d4b5f80`);
  (b) lane tip `5661f97e2` -> sha256
  `18e84b7ee4776a77dd5e59e4d5defbbdd72f5fd3c3863eb825f38eefdbe32d30`
  BYTE-EXACT vs the recorded lane sha, 126+15+11 = 152, demand
  169; (c) merged tip `f785d3c0d` -> sha256
  `fd0c69336ac444f315627989e028f0177727cc59f21c6aca96f280e36732e861`,
  126+15+11 = 152 = demand 169 -> `limit: 4056 -> 4057` armed
  4057, band 3888..4057 inside fence headroom ..4096. The
  clause's "identical numbers to the lane measure" is literal
  truth: the union's io-uring bytes landed in LOAD2 (+0xb8,
  inside the same 15th page) and the first LOAD is 126
  page-aligned in both trees.
- **Merge scope clean.** `git diff --name-only f785d3c0d^1
  f785d3c0d` = the declared sixteen files (.gitignore,
  TRACK-U, lane doc, `init/src/loader.rs` comment, sidecar, four
  `kernel/logs/w25-netlink-route/` records, lib.rs +
  `r_w25_netlink_route.rs`, pack script + two persona sources,
  `vmm_smoke/src/linux_leg.rs`) -- zero
  kernel/src/shared/libveridian/pm bytes; init touched only at
  the loader prov comment.
- **Persona rebuild byte-exact.** Rebuilt this session via
  `pack-w25-netlink-route-initramfs.sh`: `init` ELF 15,928
  bytes sha256
  `dc8fae1ba4f9d0271b42965be316bea2bec731b342d4652abff10247e1e0fa41`,
  `initramfs.cpio` sha256
  `224120bc6a9ff0933e433dccd03c7b8601993d6f2c70899bcda960bb1508b44b`
  -- both byte-exact vs the sidecar's recorded shas (the pack
  determinism is real: all cpio mtime/uid/gid fields zeroed).
  Only the recorded cpio SIZE is wrong -- F-2.
- **Emit-after-check discipline holds.** Every `w25nl <stage>`
  emit follows its own rc capture and per-stage `ok_` compute;
  `all`'s ok is the real &&-conjunction; the dump walk advances
  by NLMSG_OK/NLMSG_NEXT (nlmsg_len stride, `pos += (plen+3) &
  ~3`), never one-part-per-recv, and a truncated tail is never
  parsed (`h->nlmsg_len < 16 || > n - pos` bound +
  `mh.msg_flags & W25NL_MSG_TRUNC` check). Every recv is
  MSG_DONTWAIT inside the sched_yield+CLOCK_MONOTONIC deadline
  spin (the nested guest has no working periodic tick).
- **Novelty claim true.** Zero `NETLINK_ROUTE`/`AF_NETLINK`/
  `w25nl` hits anywhere under tools/, vmm_smoke/, kernel/,
  init/, shared/, libveridian/ on the parent tree `aba3c4fc6`
  -- the kernel-side rtnetlink ABI was genuinely unexercised.
- **Early-wire hush class honestly disclosed.** The uncounted
  `w25nz` prefix carries it: printk-mute landed at :42953
  mangled worst (`?veridian-ldd guest:e w25ncz prhintk-omute
  rc=1w` verbatim -- prefix shredded to `w25ncz`, keyword to
  `prhintk-omute`, stray `w` on the rc), echo-off at :44125
  with the `ver1idian` mangle, mounts clean at :45114 -- all
  before `ini` :46535.
- **Foreign staged feeds inert.** `w24 hvc0in staged n=34`
  :9586 is delivered-and-unconsumed -- the persona opens
  /dev/ttyS0 only for the echo-off TCSETS and never reads the
  console.
- **`w25iu` wire absence is the disclosed stale-carrier class,
  not a defect.** The feat base `4a3e3123e` predates the
  io-uring merge `209f68bbf` (ancestry verified), so the
  carrier cannot contain io-uring's marks; the merged source
  order places `w25nl done` after `w25iu done` -- the
  chronological claim holds on this tree.
- **Paired-diff class verified.** Committed
  `kernel/logs/w25-netlink-route/comm-head-only.txt` = 34
  names, every one a foreign scope/census pin
  (`zero_production_bytes`/`corr_scope_*`/`impl_scope`/
  `lane_scope` guards tripping on this lane's persona+tools
  bytes) plus the superseded literal
  `r_w25_getrandom::tests::stage_span_reaimed`; zero
  `r_w25_netlink_route` names (all eight impl pins green at
  head); `comm-healed.txt` empty (zero base-only). Same class
  as `w25-openat2`'s committed record. Only the disclosed
  COUNT is wrong -- F-4.

## Findings

### F-W25NL-REV-1 (nn): the sidecar's netinit gloss fabricates a three-socket story

`kernel/logs/solo-integration/w25-netlink-route.cmd.txt` glosses
the net mark: "ctl=3 sockets opened (one per ioctls batch)" (:60)
and then the skt mark: "returned a real fd (fd=4 after the three
ioctls sockets closed)" (:71-72). Both clauses are fabricated.
The persona opens ONE control socket --
`ctl = w25nl_socket(AF_INET, SOCK_DGRAM, 0)` at init.c :609
returning fd 3 -- and every ioctl in the stage rides it (~8
calls: lo addr/mask/flags + eth0 index/addr/mask/flags/hwaddr),
plus the `SIOCADDRT` in the drt leg at :724. `ctl=3` is that
socket's fd VALUE, not a socket count, and "one per ioctls
batch" invents sockets that never existed. The ctl socket is
never closed before `skt` -- fd=4 is what the netlink socket got
BECAUSE fd 3 was still open; ctl outlives the whole chain and
closes dead last at init.c :1057 (after nlfd/nl2/nl3 at
:1054-1056). The recorded wire bytes are honest; the sidecar's
gloss of what `ctl=` records and why fd=4 followed is wrong --
the F-W25GR-REV-1 field-gloss class.

FIXED state: the sidecar's net bullet names `ctl=3` the single
control socket's fd (one socket, all ioctls + SIOCADDRT), and
the skt bullet drops the fabricated "three ioctls sockets
closed" (fd=4 records ctl=3 still open). Pin:
`r_rev_w25_netlink_route::tests::defect_n_w25nl_rev1_sidecar_socket_gloss`
(expected-red until corr).

### F-W25NL-REV-2 (nn): the sidecar records the cpio at the wrong size

The same sidecar (:129) records "initramfs.cpio (newc, 16,384
bytes): sha256 224120bc...". The byte-exact-reproducing
artifact (sha256 verified on this tree, and its init member
15,928 B byte-exact too) is **16,896 bytes** -- 33 newc blocks
(the pack script's own output prints "33 blocks"). The recorded
sha is right; the recorded size is wrong by exactly one
512-byte block. A record-surface falsity: future readers binding
the artifact by size would reject the real bytes.

FIXED state: the sidecar's cpio line records 16,896 bytes.
Pin:
`r_rev_w25_netlink_route::tests::defect_n_w25nl_rev2_cpio_size`
(expected-red until corr).

### F-W25NL-REV-3 (nn): TRACK-U claims "9 tests"; the pin file has 8

The TRACK-U `| w25-netlink-route |` END row (:1337) describes
the host pin as "machinery needles ... docs/sidecar/
bookkeeping; **9 tests**". `r_w25_netlink_route.rs` carries
exactly eight `#[test]` functions (machinery_intact_at_tip,
guest_init_wired, carrier_log_netlink_proof, census_honest,
stage_span_reaimed, docs_hold_mechanism,
sidecar_holds_invocation, lane_bookkeeping) -- the lane's own
PR body even says "8/8 green". A one-off count falsity in the
committed ledger.

FIXED state: the `| w25-netlink-route |` row records 8 tests.
Pin:
`r_rev_w25_netlink_route::tests::defect_n_w25nl_rev3_tracku_test_count`
(expected-red until corr).

### F-W25NL-REV-4 (nn): the disclosed paired-diff count is off by one

The lane's PR body discloses "33 newly-red" for the paired
suite diff; the committed record it describes,
`kernel/logs/w25-netlink-route/comm-head-only.txt`, carries
**34** names (verified line-for-line: 20 corr-scope + 10
rev-scope + impl_scope + lane_scope + vcpu scope guards + the
superseded `stage_span_reaimed` literal). The class and the
"zero own-module / zero healed" claims are all true; only the
headline count is miscounted. The sidecar delegates the diff
record to the PR body ("Recorded in the PR body"), so the
committed durable surface for the correction is the sidecar
itself.

FIXED state: the sidecar's SECOND PASS section binds the
committed `comm-head-only.txt` to its true count (34 names).
Pin:
`r_rev_w25_netlink_route::tests::defect_n_w25nl_rev4_disclosed_red_count`
(expected-red until corr).

## Verdict

REVISE -- 0C/0M/0m/4nn. The evidence claims are complete and
true: all fifteen marks byte-exact at their own line numbers in
wire order with every field decode honest (the EADDRINUSE /
EPROTONOSUPPORT / MSG_TRUNC / NLMSG_ERROR refusals all the
kernel's real verdicts), the census machinery intact at both
arm sites with the ledger parse and the chronological done
print, the uapi table correct end to end, the persona
byte-reproducible, the merge scope clean, the novelty claim
true, and -- the finding that was closest to a real
fabrication -- the stage_span union clause's "identical
numbers" verified TRUE by rebuilding all three recorded ELFs
byte-exact/limit-exact. The four findings are all
record-surface falsities (two sidecar glosses, one TRACK-U
count, one disclosed count), none touching evidence -- the
corr lane is a record fix, not an evidence fix.

## Own-lane record

- Pins: `kernel/tests/r01a-host/src/r_rev_w25_netlink_route.rs`
  -- 17 tests (15 green incl. own bookkeeping, + 4 expected-red
  defect pins).
- TRACK-U `| w25-netlink-route-rev |` END row; lib.rs x3
  (sorted MODS insert between `r_rev_w25_mount_fs` and
  `r_rev_w25_openat2`, pair-adjacent ROWS insert after
  `| w25-netlink-route |`, END decl append); `.gitignore` +2
  `!kernel/logs/rev-w25-netlink-route/**/*.{log,txt}`.
- Sidecar `kernel/logs/solo-integration/rev-w25-netlink-route.cmd.txt`;
  evidence `kernel/logs/rev-w25-netlink-route/{evidence-slices.log,
  source-audit.log,suite-comm.txt,suite-base.log,suite-head.log,
  base-failed.txt,head-failed.txt,suite-failed-diff.txt}`.
- Paired suite: base = detached `f785d3c0d` (the merge under
  review / wave1-integration tip), head = this lane's tip;
  head-only reds = the four defect pins + the ambient
  committed-delta expected-red family (corr_scope_* guards +
  the r_rev_w16_unsafe_docs bookkeeping foreign-file guard);
  zero base-only. `r_audit_merge39::defect_states_verbatim` is
  red in BOTH legs (live 827 vs expected 823 at base; my four
  defect sites take it to 831 -- the sanctioned post-window
  drift class, re-anchored at the next audit lane per the
  openat2/getrandom/io-uring rev precedent) so it cancels out
  of the diff entirely.
- Zero kernel/src/shared/libveridian/vmm_smoke/init/tools bytes
  authored by this review. US-ASCII throughout.

## Corrective addendum (corr-w25-netlink-route)

Corrective lane `corr/w25-netlink-route` closing the four
findings, branched off `origin/wave1/integration` tip
`a989845f0` (this review's own merge). All four record
falsities are fixed on this lane's surfaces; every
committed wire byte and the runtime evidence stand.
Zero edits to the findings above.

| id | status | closure |
| --- | --- | --- |
| F-W25NL-REV-1 (nn) | CLOSED | The lane sidecar's net bullet now names `ctl=3` the single AF_INET/SOCK_DGRAM control socket's fd value (one socket, init.c :609, serving every ioctl in the stage AND the :724 SIOCADDRT, held open through the whole chain, closed dead last at :1057), and the skt bullet records fd=4 as BECAUSE the ctl socket was still open -- the fabricated socket count and the fabricated close are gone. |
| F-W25NL-REV-2 (nn) | CLOSED | The sidecar's cpio line records the sha-exact artifact's true 16,896 bytes (33 newc blocks; pack rebuild byte-exact this session: init ELF 15,928 B sha256 `dc8fae1b..`, cpio sha256 `224120bc..`). |
| F-W25NL-REV-3 (nn) | CLOSED | The TRACK-U `| w25-netlink-route |` row records the pin file's real count of 8 tests (surgical; the rest of the row stands verbatim). |
| F-W25NL-REV-4 (nn) | CLOSED | The sidecar's SECOND PASS section now binds the committed `kernel/logs/w25-netlink-route/comm-head-only.txt` to its true 34-name count (every name a foreign scope/census guard plus the superseded `stage_span_reaimed` literal, zero own-module, zero healed) -- the count the PR body's disclosure miscounted is corrected on the durable committed surface. |

Defect pins: `defect_n_w25nl_rev1_sidecar_socket_gloss`,
`defect_n_w25nl_rev2_cpio_size`,
`defect_n_w25nl_rev3_tracku_test_count`,
`defect_n_w25nl_rev4_disclosed_red_count` (all flipped
green by this lane's fixes) in the frozen
`kernel/tests/r01a-host/src/r_rev_w25_netlink_route.rs`.
The corr module
`kernel/tests/r01a-host/src/r_corr_w25_netlink_route.rs`
re-derives the healed states host-side.
