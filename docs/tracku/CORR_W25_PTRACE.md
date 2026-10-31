# CORR-W25 PTRACE -- corrective lane

Lane `corr-w25-ptrace` (corr/w25-ptrace off
origin/wave1-integration tip `a35fee92f`) closing the six
findings of the hostile review `rev-w25-ptrace`
(`docs/reviews/REVIEW-W25-PTRACE.md`, verdict REVISE --
0c/0M/1m/5n, merged @`efafa8513`, PR #467). Zero edits to
the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_ptrace.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum). Zero `kernel/src`/`shared`/`init`/
`libveridian`/`vmm_smoke` bytes anywhere in the lane
delta; the tools delta is exactly the two persona init
files -- `tools/linux-guest/src/w25-ptrace-init.c` (the
F-3/F-4 tightenings) and the FOREIGN persona
`tools/linux-guest/src/w25-pthread-init.c` (the F-1 emit
rename) -- the census-machinery sources the vmm_smoke
arms count, inside this lane's sanctioned fix scope.

The ptrace carrier itself was NOT re-run: F-1 is the
foreign persona's emit bytes (its own carrier), F-2/F-5/
F-6 are record surfaces, and F-3/F-4 keep every
run-exercised emitted byte byte-identical (the wire's
`sig=19` satisfies the tightened gate; ` it=50` is the
same value the coupled bound emits). The committed ptrace
carrier (`kernel/logs/w25-ptrace/
carrier-release.host-smp1-m768.log`, 122,146 lines,
sha256
`0fd6d0c30e34159304f831d5f4837d28258492c2a6654af6272e38ea30ea1be3`)
stays the runtime evidence under the frozen pins. The
pthread carrier WAS re-emitted on the merged tip for the
rename -- its emit bytes changed.

## Finding -> fix map

**F-W25PT-REV-1 (m) -- the census `ini`/`all` needles
aliased the pthread persona's emits.** The defect pins
freeze the census needles themselves
(`leg.contains("\"w25pt init \"")` and
`leg.contains("\"w25pt all \"")` at both the THR-scan and
tail-flush sites), and they freeze the FIXED state as
"no committed foreign-persona emitter literal matches any
live needle". Renaming the PTRACE side is impossible
under that freeze (the census would count 0 on its own
carrier); renaming the needles is equally impossible
(the pins assert them verbatim). The only member of the
review's option set the frozen pins permit is the foreign
emit rename, and the persona convention already names the
right prefix: `w25pz` is the w25 personas' uncounted-aux
namespace (hush marks and `legP`/`dbg` diagnostics ride
it on both lanes; no census arm on any lane counts it).
So `w25-pthread-init.c`'s two banner emits moved:
`w25pt init pid=` -> `w25pz init pid=` (:453) and
`w25pt all map=` -> `w25pz all map=` (:759). The
alternative prefixes are all wrong: `w25px` is the ptrace
lane's own aux prefix (still counted on its census
name-wise and confusing cross-lane), `w25ph` is the
process-hold lane's census needle (the alias would just
move lanes), `w25th` is a foreign prefix with no
persona-level meaning.

The persona was rebuilt deterministically (init sha256
`53b68cbf01c7554f1b0a9de93a146aecc7a790e03b34a8e475975ceedd0c6c3d`,
cpio sha256
`9e356bad42ab709c799452a9795a283b216aa84fda927311bdc51579fe535327`,
16,896 bytes) and the carrier re-emitted on the merged
tip under the verbatim invocation
(`VMM_SMOKE_FEATURES=w22-virtio-console
tools/run-w3-linux-guest-r2.sh --linux-guest-carrier
--cpu host --smp 1 --memory 768 --release --timeout 3600
--run-root target/w25-run --log
kernel/logs/w25-pthread/carrier-release.host-smp1-m768.log`):
111,388 lines, sha256
`9b776d5271ab57fd9710c19da819630f7ce5a8242c9748ad465adae8c6d3c42a`,
`marker_misses=0`, every counted mark verbatim (the tids
and mmap addresses are the new run's own -- 374/375,
`00007fb56568*`), and the union leg's ptrace census
printing `:111380 w25pt done: ini=0 tme=0 ... all=0
xtm=0 xlp=0` -- the foreign-census feed gone, the fix
proven on the wire itself. Every pinned cite to the
carrier re-aimed: `r_w25_pthread.rs`,
`r_rev_w25_pthread.rs` green pins (the defect_*
assertions stay byte-identical), `r_corr_w25_pthread.rs`,
`docs/tracku/W25_PTHREAD.md`, the three sidecars, three
TRACK-U rows. The honest consequence: the pthread
review's `defect_m_w25pt_rev3_det_quote_wrong_tid` cites
the superseded wire's `tid=376` in its own re-anchor --
unsatisfiable post-heal (the re-emit's tids are the new
run's own), red at both paired ends while the finding it
carries is verified-cured. The frozen assertions were
never edited.

**F-W25PT-REV-2 (n) -- the torn hush mark undisclosed.**
All three claims surfaces now enumerate the full
three-mark uncounted hush chain in emit order with the
torn mark's mangled wire form verbatim: :43184
`[guest] ?veridian-ldd guest:e w25ncz prhintk-omute
rc=1w` (the persona's `w25nz printk-mute` at init.c :109
shredded worst of the three -- `?`/`e` insert mangling
the prefix, `prhintk-omute`, doubled space, stray `w`;
rc=1 legible, the mute DID land), :44356 `w25nz
echo-off` (`ver1idian` byte-mangle), :45345 `w25nz
mounts=0` (clean). The impl sidecar's GOAL EVIDENCE now
opens at :43184 and labels :44356/:45345 the second and
third marks; the lane doc narrates the same chain; the
`| w25-ptrace |` row carries the verbatim mangle.

**F-W25PT-REV-3 (n) -- `att_ok` accepted any nonzero
stop signal.** The gate now reads `att_ok = rc == 0 &&
stopped && sig == W25_SIGSTOP` (init.c :511) -- the same
pin shape `tme` (W25_SIGSTOP) and `stp` (W25_SIGTRAP)
already carry; `sig != 0` is gone from the persona
source. The wire's `sig=19` == SIGSTOP still satisfies
the gate -- emitted bytes unchanged.

**F-W25PT-REV-4 (n) -- `lup`'s `it=50` was an uncoupled
literal.** One constant now feeds both: `#define
W25_LUP_ITERS 50` (init.c :166) drives the emit
`w25_ln_u32(&ln, W25_LUP_ITERS)` (:223) and the loop
`i < W25_LUP_ITERS` (:226). No `" it=50"` literal
remains; the wire still prints ` it=50`.

**F-W25PT-REV-5 (n) -- the sidecar misquoted the cited
ELF.** The GATES record now reads the real LOAD memsz
intermediates of run-root ELF sha256 `776698eb..`:
`0x72000 -> 114 + 0xd998 -> 14 + 0xa958 -> 11` (139
PT_LOAD total, demand 156, `limit: 4044` -- totals and
sha were always right; the intermediates were stale).
The `0x70000 -> 114` / `0xd7c0` figures are gone.

**F-W25PT-REV-6 (n) -- the unexercised ops surface was
unnamed.** `docs/tracku/W25_PTRACE.md` now carries
"## Not exercised (the door's negative space)"
enumerating it verbatim: PEEKTEXT/POKEDATA/PEEKUSER/
POKEUSER, SETREGS (register write never proven --
GETREGS is read-only), GETFPREGS, GETSIGINFO/SETSIGINFO,
resume-time signal injection (every resume sends
data=0), the SYSCALL/SYSGOOD/SYSEMU stops, the
SEIZE/INTERRUPT/LISTEN family and the PTRACE_O_* event
stops (FORK/EXEC/EXIT), the -EIO unmapped-peek door,
and GETREGS on a running (not stopped) tracee.

## Scope + re-derivation

- Lane-scope delta asserted host-side: zero
  `kernel/src`/`shared`/`init`/`libveridian`/`vmm_smoke`
  bytes; `tools` delta exactly the two persona inits;
  the frozen review pin file byte-identical; every other
  touched path a declared record surface, the re-emitted
  carrier, or a corr gate log
  (`corr_scope_persona_and_records_only`).
- The FEATURED union ELF was NOT re-measured for a
  re-aim: `vmm_smoke` is untouched in the lane delta, so
  the ELF rebuilt byte-identically (sha256 `776698eb..`,
  demand 156, `limit: 4044` holds -- the gate re-measure
  record is in the sidecar).
- TRACK-U: +1 END row `| corr-w25-ptrace |` chronological
  append + the `| w25-pthread |` / `| w25-pthread-rev |` /
  `| corr-w25-pthread |` rows' carrier cites and mark
  quotes re-aimed to the re-emitted wire; lib.rs sorted
  MODS insert + pair-adjacent ROWS insert + END decl;
  `.gitignore` +2 negations
  `!kernel/logs/corr-w25-ptrace/**/*.{log,txt}`.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- paired
  base-vs-head; the FAILED diff is exactly the six
  defect-pin flips plus the classified cross-lane
  re-anchors (verbatim tails + counts in the sidecar).
- `bash tools/check-abi-freeze.sh` -- clean on this tree.
- Persona rebuilds: w25-ptrace gcc
  `-static -nostdlib -ffreestanding` (new init sha256
  `db7c6299..` -- the source diff is the two F-3/F-4
  sites only; the wire bytes it emits are unchanged) and
  w25-pthread (init sha256 `53b68cbf..`, cpio sha256
  `9e356bad..` -- re-emitted carrier above).
- FEATURED union ELF rebuild
  (`--features w22-virtio-console`) -- sha256 `776698eb`
  byte-identical; `readelf -lW` LOAD awk re-measure
  114+14+11=139 PT_LOAD, demand 156, `limit: 4044`
  inside fence 4044..4096.
- rustfmt on `r_corr_w25_ptrace.rs` +
  `r_rev_w25_pthread.rs` + `r_w25_pthread.rs` +
  `r_corr_w25_pthread.rs` (the touched pin files only);
  US-ASCII on all authored surfaces.

Sidecar `kernel/logs/solo-integration/corr-w25-ptrace.cmd.txt`;
gate logs `kernel/logs/corr-w25-ptrace/`.
