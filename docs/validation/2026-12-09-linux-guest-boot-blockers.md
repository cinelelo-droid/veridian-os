# Linux Guest Boot Blockers — Lane 4 Inventory (Wave-6)

Status: inventory only. **Linux reaching `/init` is not demonstrated on this
base, and no boot claim is made.** Runtime validation is BLOCKED in this
environment: `command -v qemu-system-x86_64` returned nothing (no QEMU
binary), so no KVM/QEMU guest run was attempted. `/dev/kvm` exists on this
host, but without QEMU it proves nothing about the guest path.

- Base: `4531a4be9` (solo-integration pinned; dashboard commit on top per
  the lane brief, not re-verified here beyond the pinned SHA).
- Branch: `orch2/lane4-linuxboot`, worktree `/home/leonardo/wt/lane4w4`.
- Scope read: `kernel/src/guest_control/` (`wire.rs`, `state.rs`),
  `kernel/src/arch/x86_64/linux_boot.rs`, the Linux paths in `vmx.rs` and
  `svm.rs`, `kernel/build.rs`, `kernel/src/main.rs`, `kernel/Cargo.toml`,
  `tools/run-qemu-linux-kvm.sh`, `docs/phase-11_5-linux-guest-payload.md`,
  `docs/ring0/HYPERVISOR_STATE.md`.

Historical evidence, for context only: `docs/ring0/HYPERVISOR_STATE.md:21-27`
records an SVM/NPT run that printed `Linux version` but ended with
`init=false`, in logs (`output.log`, `linux-run2.log`) that are not present
in this tree. That record does not show `/init` on any backend, and its
line citations are stale against current code (for example it cites the SVM
Linux launch at `svm.rs:1523-1555`; the launch is now at
`kernel/src/arch/x86_64/svm.rs:1584`).

## What exists

| Piece | Location |
|---|---|
| Pure bzImage/initramfs validation, shared by VMX, SVM (via VMX prepare) and the host harness | `kernel/src/arch/x86_64/linux_boot.rs:105-173` |
| Embedded payload linkage (build-time `include_bytes!` of env-named files) | `kernel/build.rs:15-73`, `kernel/src/arch/x86_64/vmx.rs:1236-1259` |
| Guest RAM layout: 128 MiB, boot params / cmdline / kernel / initramfs / stack GPAs, fixed cmdline | `kernel/src/arch/x86_64/vmx.rs:265-284` |
| Boot-params (zero page) construction incl. 3-entry e820 | `kernel/src/arch/x86_64/vmx.rs:1266-1327` |
| Layout validation (ranges fit RAM, no overlap, cmdline shape) | `kernel/src/arch/x86_64/vmx.rs:1388-1453` |
| Guest preparation: load protected payload + cmdline + initramfs, validate EPT | `kernel/src/arch/x86_64/vmx.rs:1543-1668` |
| VMX entry: flat protected-mode guest state, `esi = boot_params`, `vmlaunch` | `kernel/src/arch/x86_64/vmx.rs:2657-2739`, `:3238-3270` |
| SVM entry: reuses VMX preparation, protected-32 VMCB, `rsi = rdi = boot_params` | `kernel/src/arch/x86_64/svm.rs:2071-2100`, `:2726-2744` |
| VMX exit loop: CPUID / IO / MSR emulation with fail-stop vocabulary | `kernel/src/arch/x86_64/vmx.rs:2809-3127` |
| SVM exit loop: CPUID / IOIO / MSR, PIT IRQ0 injection on HLT | `kernel/src/arch/x86_64/svm.rs:2733-2860` |
| Shared outcome vocabulary (`LinuxGuestResult`, `LINUX_FAIL_*` 0x100–0x104) | `kernel/src/arch/x86_64/vmx.rs:250-255`, `:482-523`; pinned by `kernel/tests/r01a-host/src/linux_guest_vocab_tests.rs` |
| In-kernel launch wiring behind `hypervisor-linux-smoke` | `kernel/src/main.rs:877-911`, `kernel/src/arch/x86_64/hypervisor/mod.rs:43-64` |
| Guest Control Protocol: wire codec + deterministic state machines | `kernel/src/guest_control/wire.rs`, `kernel/src/guest_control/state.rs` (see B8: not wired to boot) |
| Repo payload: Alpine `bzImage` 6.6.14-virt (10,342,208 bytes) + uncompressed newc initramfs (817,664 bytes, first entry `init`) | `kernel/payloads/linux/` (host-measured this lane) |

Boot sequence when everything is enabled: build with
`linux-guest-embedded-payload` + `VERIDIAN_LINUX_BZIMAGE` /
`VERIDIAN_LINUX_INITRAMFS` → `prepare_real_linux_guest_for_backend`
(`vmx.rs:1500-1514`) validates and loads the guest → VMX `vmlaunch` or SVM
`VMRUN` → exit loop emulates until a terminal marker/failure → report →
VMXOFF / host boot continues (`vmx.rs:2456`, `main.rs:913`). It is a
one-shot smoke, not a resident driver domain (B7).

The in-repo payload fits the fixed layout on paper: protected payload
10,326,848 bytes at GPA `0x0100_0000` ends at `0x019d9340`, before the
initramfs GPA `0x0400_0000`; the initramfs ends at `0x040c7a00`, inside the
128 MiB window. Fit is necessary, not sufficient (B3–B6).

## Blockers

### B1 — Payload linkage is opt-in, env-driven, and easy to miss

- The feature is off by default (`kernel/Cargo.toml:105-107`:
  `hypervisor-linux-smoke` and `linux-guest-embedded-payload` are opt-in;
  package `default = []`). Without it, `LinuxPayload::real()` is `None`
  (`vmx.rs:1241-1255`) and both backends report `PayloadMissing` before
  VM-entry (`vmx.rs:2363-2368`, `svm.rs:1589-1594`).
- With the feature, the build fails unless both env vars name readable
  files (`kernel/build.rs:19-23`, `:76-92`).
- Path defaults disagree: the KVM script defaults to
  `target/linux-guest/bzImage` + `initramfs.cpio`
  (`tools/run-qemu-linux-kvm.sh:11-12`, wired at `:538-546`), while the
  repo payload lives at `kernel/payloads/linux/` (the Windows runner
  defaults there; `docs/phase-11_5-linux-guest-payload.md:19-24`).
  Using the repo payload on Linux requires explicit script flags.

**Disposition (Lane 4 follow-up, branch `orch2/lane4-linuxboot3`):
fixed at source level; runtime proof still pending (B10).** Payload
selection now has one definition in
`kernel/src/arch/x86_64/linux_boot.rs`: the env names
(`LINUX_PAYLOAD_BZIMAGE_ENV` / `LINUX_PAYLOAD_INITRAMFS_ENV`), the
default repo paths relative to the kernel crate
(`LINUX_PAYLOAD_DEFAULT_BZIMAGE_REL` = `payloads/linux/bzImage`,
`LINUX_PAYLOAD_DEFAULT_INITRAMFS_REL` =
`payloads/linux/initramfs.cpio`), the pure resolver
`resolve_linux_payload_selection`, and the layout-derived size caps
(`LINUX_PAYLOAD_MAX_PROTECTED_BYTES` = 48 MiB before the initramfs
GPA, `LINUX_PAYLOAD_MAX_INITRAMFS_BYTES` = 64 MiB inside the 128 MiB
guest RAM; the GPA/RAM mirrors are source-pin tested against the
authoritative `vmx.rs` layout constants, which stay B3-owned).
`kernel/build.rs` loads that module verbatim (`#[path] mod
linux_boot`) and supplies only the real env values and a filesystem
existence probe, so build-time selection cannot drift from the
kernel/host vocabulary; its local copy of the bzImage offsets and
the env-required `required_path` are gone. Resolution precedence:
both env vars set and naming existing files wins; exactly one set is
a build error naming the missing var (env and default halves are
never mixed); both unset (an empty value counts as unset) falls back
to the default repo payload; neither present fails the build naming
both env vars and both default paths instead of the old bare
"required" error. Oversize payloads are now refused at build time by
`validate_linux_payload_sizes`, before anything is copied into the
kernel image. The KVM runner defaults changed from
`target/linux-guest/…` to `kernel/payloads/linux/…` (usage text
included), matching the Windows runner and the build-side default,
so the repo payload needs no flags or env vars on either path.
The feature itself stays opt-in by design (an ~11 MiB payload must
not enter every kernel build), but missing it is no longer silent:
the feature-on build either finds the payload or fails saying where
it looked. Host pins: the resolution matrix in
`linux_boot_payload_tests.rs` (env set/unset/empty, single-var
incompleteness, default present/partial/absent, env-path-missing by
name, cap boundaries at and over the limit, repo payload fits,
single-source pins over `build.rs`/runner/`vmx.rs` text).
Build-level proof on this host: with no env vars set,
`cargo check -p veridian-kernel --target x86_64-unknown-none
--features hypervisor-linux-smoke,linux-guest-embedded-payload`
finishes and the build script copies the repo payload
(10,342,208 + 817,664 bytes); a one-byte-over-cap bzImage and a
single-env-var invocation each fail the build with the messages
above. No boot is claimed: with no QEMU binary (B10) there is still
no observed serial run.

### B2 — Three payload validators, three vocabularies (drift risk)

- `validate_linux_payload` (`linux_boot.rs:146-158`) checks only
  non-empty bzImage plus initramfs shape. It does **not** parse the
  bzImage header. Production is saved by a separate parse call
  (`vmx.rs:1544-1545`), pinned as characterization this lane
  (`payload_validation_does_not_parse_the_bzimage_header`).
- `kernel/build.rs:109-144` re-implements a subset: size, `0xaa55`,
  `HdrS`, protected-area presence — but **not** protocol ≥ 0x0200 and
  **not** `code32_start != 0`, both of which `linux_boot.rs:116-133`
  and the script's Python validator
  (`tools/run-qemu-linux-kvm.sh:205-249`) do check. A payload can pass
  the build and fail at guest preparation.
- Initramfs validation (`linux_boot.rs:160-173`) is shallow: leading
  `070701` plus `TRAILER!!!` anywhere. It never checks that an `/init`
  entry exists or is executable, so an initramfs that panics with
  "No working init found" passes validation. A gzip-compressed cpio
  (the common distro form) is rejected as "not newc" (pinned this
  lane); only uncompressed newc is accepted.
- `BzImageHeader::parse` (`linux_boot.rs:105-143`) never checks
  `kernel_alignment`, `payload_offset`/`payload_length`, or
  `init_size`; the protected payload after the header is trusted
  wholesale (B3).
- The Mock source skips initramfs validation entirely
  (`linux_boot.rs:155`) and its protected payload is one `0xf4` (HLT)
  byte plus zeroes (`linux_boot.rs:45`). The mock prepare path
  (`vmx.rs:1497`) can validate EPT layout but can never reach `/init`
  by construction (pinned this lane).

**Disposition (Lane 4 Wave-5 follow-up, branch
`orch2/lane4-linuxboot4`): initramfs slice fixed at source level;
runtime proof still pending (B10).** `validate_linux_initramfs` in
`kernel/src/arch/x86_64/linux_boot.rs` no longer accepts leading
`070701` plus `TRAILER!!!` anywhere. It parses the uncompressed newc
stream entry by entry, bounds-checked: `070701` magic at every entry
offset, all thirteen 8-digit hex header fields, a NUL-terminated
non-empty name with no interior NUL, and 4-byte alignment of
header+name and file data, with checked arithmetic throughout (no
panics on truncated input). Fail-closed refusals: empty input; a
gzip-magic (`1f 8b`) prefix, refused explicitly as
"initramfs is gzip-compressed, expected uncompressed newc" (gzip
support remains a non-goal — only uncompressed newc is accepted, as
before); bad magic ("not newc"); truncated header/name/data/padding;
malformed headers (non-hex field, zero `namesize`, unterminated
name); a clean end of buffer before `TRAILER!!!`; nonzero trailing
garbage after the trailer entry (zero block padding after the
trailer, as the repo payload carries, is accepted); and absence of a
regular-file entry named `init` or `./init`. Both name forms are
accepted because the kernel unpacks both to `/init`; the repo
payload was verified directly to use the `init` form (single entry,
mode `0100755`, then `TRAILER!!!`, then zero padding to 512 bytes),
and a new host test pins the committed file passing the strict
validator. A directory or symlink named `init` does not count.
`validate_linux_payload` already called this validator for the
Embedded source, so the VMX guest-preparation path (and SVM through
it) inherits the strict check with no call-site change; the Mock
bypass and the B1 selection/size-cap machinery are untouched
(build.rs still checks only size and its bzImage subset at build
time — see below). Executable-bit presence on `/init` is still not
checked; the kernel's PID 1 exec remains the authority there.
Remaining B2 gaps, unchanged by this slice: `build.rs` still lacks
protocol ≥ 0x0200 / `code32_start != 0` parity (a payload can pass
the build and fail guest preparation), `validate_linux_payload`
still does not itself parse the bzImage header (production relies
on the separate parse call, pinned), and `BzImageHeader::parse`
still does not check `kernel_alignment`,
`payload_offset`/`payload_length`, or `init_size` (B3). Host pins:
8 new tests in `linux_boot_payload_tests.rs` (repo payload passes,
`init`/`./init` accepted and near-miss names refused, missing-`/init`
refused, non-regular-`/init` refused, truncated refused at header /
data / trailer-header / filesize / namesize overruns, malformed
refused, trailing garbage refused with zero padding accepted,
explicit gzip refusal), plus the shallow-vocabulary tests rewritten
against real newc fixtures from a builder helper. Gates, run from
`/tmp` with `CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`:

```text
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml linux
  → 50 passed (42 baseline + 8 new)
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke,linux-guest-embedded-payload
  → Finished (B1 selection intact)
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke
  → Finished
```

The full r01a suite was not run this lane (filtered run per the
wave disk budget; Lane 9 runs the full matrix). No boot is claimed:
with no QEMU binary (B10) there is still no observed serial run.

**Disposition (Lane 4 Wave-6 follow-up, branch
`orch2/lane4-linuxboot5`): bzImage-header slice fixed at source
level; runtime proof still pending (B10).**
`validate_linux_payload` in `kernel/src/arch/x86_64/linux_boot.rs`
now parses the bzImage boot header itself via
`BzImageHeader::parse` (both Mock and Embedded sources; only the
Mock initramfs bypass remains), so a corrupt header is refused by
the validator with the same typed `InvalidBzImage` error guest
preparation produces, instead of passing validation and failing
only at the separate parse call (the Wave-6 characterization pin
`payload_validation_does_not_parse_the_bzimage_header` is replaced
by `payload_validation_parses_the_bzimage_header`). `parse` remains
bounds-checked throughout (no panics on truncated input) and now
also refuses, fail-closed: boot protocol below `0x0200` (unchanged);
a header truncated inside the `kernel_alignment` field at offset
`0x0230` when the protocol claims the field (protocol `>= 0x0205`,
typed "header too small"); a `kernel_alignment` that is zero or not
a power of two when the field is present ("invalid
kernel_alignment"; pre-`0x0205` protocols report it absent as 0);
and a `code32_start` at or beyond the end of the supplied image
("code32_start beyond image", in addition to the existing zero
check). The mock image now carries an in-image `code32_start`
(first protected byte) and a valid power-of-two alignment so the
good mock path still passes the same gates as a real image; the
VMX path still overwrites the boot-params `code32_start` with the
kernel GPA and enters there (B3 unchanged). The committed Alpine
bzImage (protocol `0x020f`, `setup_sects` 29, `code32_start`
`0x0010_0000`, `kernel_alignment` `0x0100_0000`) passes by direct
parse test and in the full repo payload pair. Host pins: 6 new
tests in `linux_boot_payload_tests.rs` (`code32_start` boundary,
alignment power-of-two matrix, pre/post-`0x0205` field presence,
truncated alignment field, validator-level typed refusals for bad
protocol / beyond-image `code32_start` / truncated / invalid
alignment, repo bzImage direct parse + pair validation + real-header
mutations) plus updated mock/minimum-size/characterization pins.
B1 selection/size-cap machinery and the Wave-5 strict initramfs
validator are untouched. Remaining B2 gaps: `kernel/build.rs`
still lacks build-time protocol / `code32_start` /
`kernel_alignment` parity (a payload can pass the build and fail
guest preparation; build.rs is outside this slice's owned files),
and `parse` still does not check `payload_offset`/`payload_length`
or `init_size`, nor select the entry from `kernel_alignment`
(B3). No boot is claimed: with no QEMU binary (B10) there is still
no observed serial run.

**Disposition (Lane 4 Wave-7 follow-up, branch
`orch2/lane4-linuxboot6`): B2 closed-at-source.** `kernel/build.rs`
no longer re-implements a subset of the bzImage header checks. Its
`validate_bzimage` now calls the shared `BzImageHeader::parse`
verbatim (the `#[path]` module already included there for B1; no
change to `linux_boot.rs` was needed — `parse` and `LinuxBootError`
were already public) and fails the build with the parse's typed
reason unchanged (`cargo:error=bzImage <path>: <reason>`). Build-time
checks are therefore exactly the runtime ones: header bounds, boot
flag, `HdrS` magic, boot protocol `>= 0x0200`, protected-mode payload
presence, `code32_start` nonzero and inside the supplied image, and
`kernel_alignment` a nonzero power of two when the protocol carries
the field (`>= 0x0205`; older protocols report it absent). A payload
that would fail guest preparation now fails at build time instead of
passing the build. Host pin: `payload_selection_vocabulary_is_single_sourced`
now also asserts `build.rs` contains `BzImageHeader::parse` and none
of the re-implemented header literals (`0xaa55`, `HdrS`,
`is_power_of_two`, `BZ_BOOT_FLAG_OFF`). Gates, run from `/tmp` with
`CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`:

```text
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml linux
  (RUST_MIN_STACK=67108864) → 56 passed; 0 failed
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke,linux-guest-embedded-payload (no env vars)
  → Finished; warning: embedded Linux guest payload (default):
    bzImage=10342208 bytes initramfs=817664 bytes
cargo check … --features hypervisor-linux-smoke,linux-guest-embedded-payload \
  VERIDIAN_LINUX_BZIMAGE=<mutated 4096-byte payload> \
  VERIDIAN_LINUX_INITRAMFS=<repo payload> (one mutation per run)
  → protocol 0x01ff: exit 101, "unsupported boot protocol"
  → code32_start == image length: exit 101, "code32_start beyond image"
    (a zero code32_start mutation likewise: "code32_start is zero")
  → kernel_alignment 0x1001: exit 101, "invalid kernel_alignment"
  → unmutated 4096-byte control payload: Finished
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke
  → Finished
```

Remaining after this closure: the B3 fields (`payload_offset` /
`payload_length`, `init_size`, and entry selection from
`kernel_alignment` — `parse` validates the alignment value but the
guest entry still ignores it) and the B10 runtime proof. No boot is
claimed: with no QEMU binary (B10) there is still no observed serial
run.

### B3 — Boot-params and entry assume one specific payload shape

- Fixed GPAs: kernel `0x0100_0000`, initramfs `0x0400_0000`, RAM cap
  128 MiB (`vmx.rs:264-274`). `code32_entry` is hard-set to the kernel
  GPA (`vmx.rs:1549-1550`), ignoring the bzImage `kernel_alignment`
  (the Alpine payload's alignment happens to equal the GPA).
- `write_linux_boot_params` (`vmx.rs:1261-1311`) copies only setup
  bytes `0x01f1..0x0290`, then overwrites a handful of fields
  (loader type `0xff`, `loadflags |= 0x80`, `code32_start`, heap end
  hardcoded `0xe000`, cmdline pointer, ramdisk pointer/size) and a
  3-entry e820. It sets **no ACPI RSDP/XSDP pointer** (the zero page
  field stays 0), no `init_size`, and no cmdline-size field. A kernel
  that requires ACPI tables to enumerate a usable machine gets none;
  whether the Alpine `virt` kernel boots far enough without ACPI is
  unverified (no QEMU run, B10).
- The cmdline is fixed (`vmx.rs:275-276`):
  `console=ttyS0,115200 earlyprintk=serial,ttyS0,115200 nokaslr
  init=/init panic=1 nosmp`. No `root=`, no disk: the initramfs is the
  only rootfs, and `panic=1` turns any early panic into a reboot →
  triple-fault/unknown-exit stop (B4).

**Disposition (Lane 4 Wave-8 follow-up, branch
`orch2/lane4-linuxboot7`): B3 parse/entry slice fixed at source
level; runtime proof still pending (B10).** `BzImageHeader::parse`
in `kernel/src/arch/x86_64/linux_boot.rs` now also parses and
bounds-checks the remaining header fields, all with checked
arithmetic and typed `InvalidBzImage` refusals (offsets per the
boot protocol: `payload_offset` 0x0248 / `payload_length` 0x024c
from protocol 0x0208, `pref_address` 0x0258 / `init_size` 0x0260
from protocol 0x020a; older protocols report the fields absent as
0 and skip the gates): truncated payload/pref/init fields
("header too small"); zero `payload_offset` or `payload_length`;
a payload range whose end wraps u32 ("payload range overflows
image"); a payload end past the supplied protected-mode area
("payload beyond image"); and a nonzero `init_size` whose
`pref_address + init_size` span wraps ("init_size overflows
pref_address"; a present zero `init_size` means unspecified and
is accepted). The mock image now carries an in-range payload
window (offset 256, length 1024) and pref/init values so the good
mock path passes the same gates as a real image; the committed
Alpine bzImage parses with `payload_offset` 697, `payload_length`
10,271,779, `pref_address` 0x0100_0000, `init_size` 34,410,496
(host-pinned). Guest entry no longer silently ignores
`kernel_alignment`: `validate_linux_payload` (called by guest
preparation on both backends before VM-entry) now also runs
`validate_linux_guest_entry_alignment`, which refuses fail-closed
("kernel_alignment not honored by guest load address") when the
fixed kernel GPA 0x0100_0000 is not a multiple of the header
alignment; absent alignment (protocol < 0x0205) passes as before.
`kernel/build.rs` inherits both checks through the Wave-7 shared
`BzImageHeader::parse` reuse plus the shared entry-alignment
gate, so a payload failing guest preparation now fails the build
with the same typed reason. Host pins: 6 new tests in
`linux_boot_payload_tests.rs` (zero/overflow/beyond payload
range, pre-0x0208 absence, truncated B3 fields, init_size span
boundary, fail-closed entry alignment including both
`validate_linux_payload` sources) plus pinned repo payload
fields and an extended single-source build.rs pin. Gates, run
from `/tmp` for host tests with `CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`:

```text
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml linux
  (RUST_MIN_STACK=67108864) → 62 passed; 0 failed (56 baseline + 6 new)
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke,linux-guest-embedded-payload (no env vars)
  → Finished
cargo check … (same features, VERIDIAN_LINUX_INITRAMFS=<repo payload>) \
  VERIDIAN_LINUX_BZIMAGE=<payload_length beyond image>
  → exit 101, "payload beyond image"
cargo check … VERIDIAN_LINUX_BZIMAGE=<kernel_alignment 0x0200_0000>
  → exit 101, "kernel_alignment not honored by guest load address"
cargo check … VERIDIAN_LINUX_BZIMAGE=<unmutated copy>
  → Finished
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke
  → Finished
```

Remaining B3 items, unchanged by this slice: `vmx.rs` boot-params
population (no ACPI RSDP/XSDP pointer is written, and the entry
still loads at the fixed GPA — now guarded fail-closed rather
than relocated to honor a larger alignment), and the fixed
cmdline. No boot is claimed: with no QEMU binary (B10) there is
still no observed serial run.

**Disposition (Lane 4 Wave-9 follow-up, branch
`orch2/lane4-linuxboot8`): B3 entry relocation fixed at source
level; supersedes the Wave-8 fail-closed fixed-GPA sentence
above.** `linux_guest_kernel_load_gpa` in `linux_boot.rs` chooses
the load GPA as `align_up(0x0100_0000, kernel_alignment)` (the
alignment is already validated a nonzero power of two by `parse`;
an absent alignment — protocol < 0x0205, reported 0 — loads at the
base GPA unchanged). The only relocation refusal is typed
`InvalidBzImage` ("kernel_alignment load address exceeds guest
RAM") when `aligned_gpa + span` exceeds guest RAM end, where the
span is `max(protected_mode_size, init_size)` (a zero `init_size`
means unspecified, so the loaded protected bytes bound the span)
and the RAM end is the bound the VMX layout already uses
(128 MiB: `LINUX_GUEST_RAM_SIZE`, `GuestMemory` `total_size` /
`contains_range` end <= total; an end exactly at RAM end fits).
`validate_linux_guest_entry_alignment` remains as a wrapper over
the new function, so `kernel/build.rs` needed no change: it still
validates the header only, through the same shared gate, and a
huge alignment now fails the build with the RAM-end reason
instead of the Wave-8 not-honored reason. In `vmx.rs`,
`build_prepared_linux_guest` loads the protected payload and sets
`code32_entry` / `layout.kernel_gpa` (and through the layout, the
boot-params `code32_start`) at the relocated GPA, and
`validate_linux_layout` takes the chosen GPA for its range,
u32-bounds, and overlap checks (a relocated kernel overlapping
the fixed initramfs GPA is still refused there, typed). The SVM
path inherits the relocation unchanged through the shared
preparation and layout. The committed Alpine payload
(`kernel_alignment` 0x0100_0000) keeps the base GPA. Host pins:
the Wave-8 fail-closed test is rewritten as relocation (32 MiB
alignment -> GPA 0x0200_0000, both `validate_linux_payload`
sources, dividing alignments, absent alignment, hand-built
non-power-of-two, repo payload base GPA) plus one new RAM-end
test (huge alignments 0x0800_0000/0x4000_0000/0x8000_0000 refuse
typed through both sources; exact RAM-end span accepted, one
byte past refused). Gates, run from `/tmp` for host tests with
`CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`:

```text
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml linux
  (RUST_MIN_STACK=67108864) → 63 passed; 0 failed (62 baseline + 1 net new)
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke,linux-guest-embedded-payload (no env vars)
  → Finished
cargo check … (same features, VERIDIAN_LINUX_BZIMAGE=<alignment 0x4000_0000>) \
  → build script exit 101, "kernel_alignment load address exceeds guest RAM"
cargo check … VERIDIAN_LINUX_BZIMAGE=<alignment 0x0200_0000 copy>
  → Finished (relocated load accepted at the shared build gate)
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke
  → Finished
```

Remaining B3 items after this slice: `vmx.rs` boot-params
population (no ACPI RSDP/XSDP pointer, no `init_size` or
cmdline-size field written), the fixed cmdline, and the
build-time size caps (still the conservative base-window caps,
unchanged). No boot is claimed: with no QEMU binary (B10) there
is still no observed serial run.

**Disposition (Lane 4 Wave-10 follow-up, branch
`orch2/lane4-linuxboot9`): B3 boot-params population fixed at
source level; supersedes the Wave-9 remaining-items sentence
above insofar as it lists `init_size` / cmdline-size; runtime
proof still pending (B10).** `populate_linux_boot_params_fields`
in `kernel/src/arch/x86_64/linux_boot.rs` now publishes the
zero-page fields guest preparation owns — `ramdisk_image` /
`ramdisk_size` from the actual initramfs GPA + length
(`LINUX_INITRAMFS_GPA` today; zeroed when the payload carries no
initramfs, so no stale image bytes survive as a phantom
initrd), `cmd_line_ptr` / `cmdline_size` consistent with the
loaded `LINUX_CMDLINE` (the size includes the terminating NUL),
and the header `init_size` from the parsed bzImage header — and
`vmx.rs` `write_linux_boot_params` delegates those fields to it
(the setup-header copy, loader/loadflags/`code32_start`/heap
fields, and the e820 table are unchanged; the Wave-9
`kernel_alignment` GPA relocation is untouched, and the SVM
path inherits the population through the shared preparation).
Gating mirrors `parse`: the legacy ramdisk fields and
`cmd_line_ptr` exist since boot protocol 2.00 (the parse
floor), `cmdline_size` since 2.06
(`BZ_MIN_PROTOCOL_WITH_CMDLINE_SIZE`), and `init_size` since
2.10; a protocol too old to carry a field the writer publishes,
a value that does not fit its 32-bit protocol field, or a
too-small page is refused fail-closed with a typed error before
any byte is written, instead of writing reserved space. Host
pins: 6 new tests in `linux_boot_payload_tests.rs` asserting
the written field values on a synthetic sentinel-filled page
(initrd/cmdline/`init_size`, no-initramfs zeroing), the
protocol-boundary refusals with untouched-page proof (0x0205,
0x0206, and 0x0209 refused; 0x020a accepted), u32-overflow and
small-page refusals, repo-payload population against the guest
layout (`init_size` 34,410,496), and single-source pins over
`linux_boot.rs`/`vmx.rs`. Gates, run from `/tmp` for host tests
with `CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`:

```text
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml linux
  (RUST_MIN_STACK=67108864) → 69 passed; 0 failed (63 baseline + 6 new)
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke,linux-guest-embedded-payload (no env vars)
  → Finished
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke
  → Finished
```

Remaining B3 items after this slice: the ACPI RSDP/XSDP pointer
(still unwritten), the fixed cmdline content, and the
build-time size caps (still the conservative base-window caps,
unchanged). No boot is claimed: with no QEMU binary (B10) there
is still no observed serial run.

**Disposition (Lane 4 Wave-11 follow-up, branch
`orch2/lane4-linuxboot10`): B3 initramfs GPA relocation fixed at
source level; supersedes the Wave-9 sentence recording a relocated
kernel overlapping the fixed initramfs GPA as still refused.**
`linux_guest_initramfs_load_gpa` in `linux_boot.rs` now chooses the
initramfs load GPA as `max(LINUX_GUEST_INITRAMFS_GPA, align_up(
kernel_gpa + kernel_span, 1 MiB))`, where the span is the same
`max(protected_mode_size, init_size)` runtime span the kernel
relocation check uses and 1 MiB (`LINUX_GUEST_INITRAMFS_ALIGN`)
matches the existing 1 MiB-aligned kernel/initramfs layout GPAs;
payloads whose kernel fits under the base keep the historical
fixed GPA `0x0400_0000` unchanged. The sole placement refusal is
typed `InvalidLinuxPayload` ("initramfs load address exceeds guest
RAM") when the chosen GPA plus the initramfs length exceeds guest
RAM end (an end exactly at RAM end fits; arithmetic overflow and
an empty initramfs refuse typed the same way, never wrap), and
`validate_linux_payload` applies the same fit check whenever the
payload carries an initramfs. In `vmx.rs`,
`build_prepared_linux_guest` chooses the GPA through the helper,
`validate_linux_layout` takes it for the initramfs range and
u32-bounds checks (overlap refusal against the genuinely fixed
boot-params/cmdline/stack/kernel ranges is unchanged, with the
initramfs start now the chosen GPA), loads the initramfs at the
chosen GPA, and records it in `layout.initramfs_gpa`, which the
Wave-10 boot-params population already publishes as
`ramdisk_image`/`ramdisk_size`. The SVM path inherits the placement
unchanged through the shared preparation. Host pins: 4 new tests
assert the fixed base is kept when the kernel (mock, 0x0200_0000-
relocated, and repo payload) fits below it; a kernel relocated onto
the fixed base (`kernel_alignment` 0x0400_0000) places the initramfs
at `0x0410_0000` (and past an `init_size` span at `0x0510_0000`),
validates, and publishes the computed GPA in boot params; RAM-end
overflow (kernel span consuming RAM to its end, one byte past an
exact fit, empty, overflowing hand-built GPA) refuses typed; and
the helper/alignment are single-sourced in `linux_boot.rs` with
the VMX load threaded through the chosen GPA. Gates, run from
`/tmp` for host tests with `CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`:

```text
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml linux
  (RUST_MIN_STACK=67108864) → 73 passed; 0 failed (69 baseline + 4 new)
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke,linux-guest-embedded-payload (no env vars)
  → Finished
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke
  → Finished
```

Remaining B3 items after this slice: the ACPI RSDP/XSDP pointer
(still unwritten), the fixed cmdline content, and the build-time
size caps (still the conservative base-window caps, unchanged; a
payload the caps accept can still refuse typed at preparation when
a relocated kernel pushes the initramfs past RAM end). No boot is
claimed: with no QEMU binary (B10) there is still no observed
serial run.

**Disposition (Lane 4 Wave-12 follow-up, branch
`orch2/lane4-linuxboot11`): B1/B3 build-time caps aligned with the
relocation ranges at source level; supersedes the Wave-11
remaining-items sentence above insofar as it lists the build-time
size caps; runtime proof still pending (B10).** The independent
base-window caps (`LINUX_PAYLOAD_MAX_PROTECTED_BYTES` = 48 MiB
before the fixed initramfs GPA, `LINUX_PAYLOAD_MAX_INITRAMFS_BYTES`
= 64 MiB after it) disagreed with preparation in both directions:
a kernel relocated by `kernel_alignment` (Wave-9) or stretched by
its `init_size` span moved the initramfs GPA up (Wave-11), so a
caps-accepted 64 MiB initramfs could refuse typed at preparation
past RAM end, while a protected payload over 48 MiB that
preparation accepts (span ending inside RAM with a small initramfs
after it) was refused at build time. Both constants are deleted.
The one shared bound is now `linux_guest_payload_load_gpas` in
`linux_boot.rs` — relocated kernel GPA plus initramfs GPA after
the kernel span, each ending at or before guest RAM end —
composed by `validate_linux_payload` at preparation and by
`validate_linux_payload_sizes(&header, initramfs_bytes)` at build
time (`kernel/build.rs` passes the header its shared parse already
produced; the outcome vocabulary keeps the two oversize variants,
now carrying the full kernel span resp. the maximum initramfs that
fits at the chosen GPA, and the build messages cite the
relocation-aware bound). The build therefore accepts exactly the
payload shapes preparation accepts and refuses at build time what
preparation would refuse, in neither direction. Host pins in
`linux_boot_payload_tests.rs`: the caps test rewritten around the
relocated bound (base-window exact fit; relocation to
`0x0400_0000` shrinking the initramfs window to 48 MiB, plus the
1 MiB alignment-rounding window of 63 MiB; `init_size`-dominated
span; a 60 MiB protected payload the old cap refused now accepted
to its exact 52 MiB initramfs window; kernel-stage refusals past
RAM end including the reported span; zero-window and empty
initramfs refusals), a 16-row equivalence sweep asserting caps and
preparation agree on accept/refuse and stage vocabulary
(including absent alignment, huge alignment, and exact RAM-end
boundaries), and a single-source pin (shared bound composed by
both call sites; stale cap constants absent from `linux_boot.rs`
and `build.rs`). Gates, run from `/tmp` for host tests with
`CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`:

```text
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml linux
  (RUST_MIN_STACK=67108864) → 75 passed; 0 failed (73 baseline + 2 net new)
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke,linux-guest-embedded-payload (no env vars)
  → Finished
cargo check … VERIDIAN_LINUX_BZIMAGE=<repo bzImage mutated:
  kernel_alignment 0x0400_0000, init_size 0x03F0_0000 (span ends
  127 MiB, initramfs GPA 127 MiB, 1 MiB window)>
  VERIDIAN_LINUX_INITRAMFS=<1048576 bytes> → Finished
  VERIDIAN_LINUX_INITRAMFS=<1048577 bytes> → exit 101,
    "initramfs is 1048577 bytes, exceeding the 1048576-byte maximum
    that fits at its load GPA after the relocated kernel span
    inside the 134217728-byte guest RAM"
```

Remaining B3 items after this slice: the ACPI RSDP/XSDP pointer
(still unwritten) and the fixed cmdline content. No boot is
claimed: with no QEMU binary (B10) there is still no observed
serial run.

**Disposition (Lane 4 Wave-13 follow-up, branch
`orch2/lane4-linuxboot12`): B3 fixed-cmdline investigation —
the repo payload carries no command line to populate from, so
the fixed content stays operative by fallback; supersedes the
Wave-12 remaining-items sentence above insofar as it lists the
fixed cmdline content as simply outstanding; runtime proof
still pending (B10).** Reading the header fields and payload
layout on the repo bzImage (protocol 0x020f) settles where
command-line bytes could live: `cmd_line_ptr` (offset 0x228) is
0, `cmdline_size` (offset 0x238) is 2047 — the
`COMMAND_LINE_SIZE - 1` capacity a 2.06+ header declares, not
the length of a string in the file — the setup header has no
inline string field, and `payload_offset`/`payload_length` name
the compressed kernel (the bytes at that range start with the
gzip magic `1f 8b 08`), not a command-line blob. No
`console=ttyS0` token appears anywhere in the file bytes, and
the decompressed payload contains no configured command line
either. `cmd_line_ptr` is a physical address a bootloader
fills in at load time, not a file offset, so a nonzero value in
an embedded file cannot be dereferenced against the image
without inventing a load-address convention. Landed instead of
invented bytes: `BzImageHeader` now parses `cmd_line_ptr` and
`cmdline_size` (the size gated on protocol 2.06 like the other
fields, typed refusal when a claiming header is truncated
inside it); `linux_payload_cmdline` is the typed accessor
(absent when `cmd_line_ptr` is 0, typed
`InvalidBzImage("payload cmd_line_ptr is not a file offset")`
when it is not); and `linux_guest_cmdline` selects
payload-carried bytes over the caller's fallback with bounded
validation (one-page window including the terminating NUL,
NUL-terminated, no interior NUL, UTF-8; a present-but-invalid
string refuses typed, an absent or empty one falls back). The
VMX writer threads the selection through
`build_prepared_linux_guest` (shared by the SVM path): the
selected bytes are what `validate_linux_layout` range-checks,
what loads at the cmdline GPA, and what `cmdline_len` publishes
— for the repo and mock payloads that is still the fixed
`LINUX_CMDLINE`, byte for byte. Host pins: 5 new tests assert
the repo header fields and accessor absence (including the
gzip magic at `payload_offset` and the missing
`console=ttyS0` token), the 2.06 gating and truncated-size
refusal, the typed nonzero-pointer refusal, selection of valid
and exactly-window-sized payload bytes with absent/empty
fallback, and typed refusals for oversize, unterminated,
interior-NUL, and non-UTF-8 payload bytes. Gates, run from
`/tmp` for host tests with `CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`:

```text
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml linux
  (RUST_MIN_STACK=67108864) → 80 passed; 0 failed (75 baseline + 5 new)
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke,linux-guest-embedded-payload (no env vars)
  → Finished
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke
  → Finished
```

Remaining B3 items after this slice: the ACPI RSDP/XSDP pointer
(still unwritten), and a payload that actually carries a
command line (the fixed content remains the operative line
until one does; extracting a built-in `CONFIG_CMDLINE` from the
decompressed kernel is not implemented and the repo kernel
carries none). No boot is claimed: with no QEMU binary (B10)
there is still no observed serial run.

**Disposition (Lane 4 Wave-14 follow-up, branch
`orch2/lane4-linuxboot13`): B3 ACPI RSDP presence fixed at source
level; usable ACPI tables still absent; runtime proof still pending
(B10).** Verify-first: this VMX boot path has no EFI firmware and
`write_linux_boot_params` publishes no RSDP pointer in the zero page,
so the legacy BIOS-area RSDP scan (`0xE0000`–`0xFFFFF`, 16-byte steps)
is the only channel by which the guest can consume an RSDP. Placement
there is provably collision-free against the composed GPAs, with
margin in both drift directions: the kernel load GPA only relocates
upward from its 16 MiB floor (`linux_guest_kernel_load_gpa`) and the
initramfs GPA only upward from its 64 MiB floor
(`linux_guest_initramfs_load_gpa`), while every fixed low range ends
below the window (boot-params page `0x0009_1000`, maximum-length
cmdline `0x0009_9000`, stack top `0x0008_0000`); the window sits inside
the e820 reserved region the writer already publishes, and
`GuestMemory` zero-fills and EPT/NPT-maps the full 128 MiB including
the first chunk, so the scan window is mapped, reserved, and
otherwise unwritten. Landed: `build_linux_guest_rsdp` in
`linux_boot.rs` builds a minimal revision-2 RSDP (signature
`RSD PTR `, placeholder OEMID `VERIDN`, `Length` 36, byte checksum
over the first 20 bytes and extended checksum over all 36 bytes both
valid, RSDT/XSDT addresses zero); `validate_linux_guest_rsdp_placement`
refuses typed (`InvalidLinuxPayload`) any composed kernel/initramfs
range colliding with or overflowing the RSDP range, threaded through
`validate_linux_payload`; `vmx.rs` carries the RSDP range in
`validate_linux_layout` against the fixed low ranges, loads the bytes
at `0x000E_0000` in `build_prepared_linux_guest` (shared by the SVM
path), and records `acpi_rsdp_gpa` in the layout/log. No RSDT, XSDT,
FADT, or any other ACPI table is fabricated behind the RSDP: a guest
that finds it validates the checksums, reads no root table, and
continues without ACPI enumeration (inferred from the kernel/ACPICA
handling of a missing root table, not observed — B10). A usable
machine description remains a separate slice. Host pins: 4 new tests
in `linux_boot_payload_tests.rs` (built bytes independently
recomputed: signature, OEMID, revision, zero root addresses, length,
both checksum sums; placement clear for mock/repo/alignment-relocated
headers in both drift directions through the composed-GPA helpers and
`validate_linux_payload`; synthetic collisions and range-end overflow
refused typed with exact-adjacency accepted; single-source pins over
`linux_boot.rs`/`vmx.rs` including the fixed low-GPA mirrors). Gates,
run from `/tmp` for host tests with `CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`:

```text
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml linux
  (RUST_MIN_STACK=67108864) → 84 passed; 0 failed (80 baseline + 4 new)
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke,linux-guest-embedded-payload (no env vars)
  → Finished
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke
  → Finished
```

Remaining B3 items after this slice: ACPI tables behind the RSDP
(RSDT/XSDT/FADT/MADT and friends — presence without them does not
make ACPI usable), and a payload that actually carries a command
line. No boot is claimed: with no QEMU binary (B10) there is still
no observed serial run.

**Disposition (Lane 4 Wave-15 follow-up, branch
`orch2/lane4-linuxboot14`): B3 empty RSDT behind the RSDP fixed at
source level; usable ACPI tables still absent; runtime proof still
pending (B10).** Verify-first on the empty-table question: the
in-tree SDT parser (`kernel/src/acpi/sdt.rs`) accepts a 36-byte RSDT
— `length < SDT_HEADER_LEN` refuses, a whole-table checksum must
pass, and a zero-length payload (`0 % 4 == 0` entries) enumerates to
an empty table list — and the in-tree RSDP parser
(`kernel/src/acpi/rsdp.rs`) reads the RSDT address at offset 16 for
any revision while mapping a zero XSDT address to `None`, so a
revision-2 RSDP with a nonzero RSDT address and zero XSDT address
routes enumeration to the RSDT exactly as the guest-side fallback
would. An empty RSDT is therefore not harmful to the only parser
contract readable in-tree, and no in-tree evidence shows the guest
needs specific entries to degrade gracefully; no FADT, MADT, or
XSDT is fabricated. Landed: `build_linux_guest_rsdt` in
`linux_boot.rs` builds the header-only RSDT (signature `RSDT`,
`Length` 36, revision 1, OEMID `VERIDN`, placeholder OEM table ID
`VERIDN  `, creator `VERD`, whole-table checksum valid, zero entry
addresses); `LINUX_GUEST_RSDT_GPA` is the first 16-byte-aligned slot
after the RSDP (`0x000E_0030`); `build_linux_guest_rsdp` now stamps
that GPA in the RSDT-address field (XSDT address still zero, both
RSDP checksums recomputed over the linked field);
`validate_linux_guest_rsdt_placement` refuses typed
(`InvalidLinuxPayload`, `acpi RSDT placement …`) any composed
kernel/initramfs range colliding with or overflowing the RSDT range,
threaded through `validate_linux_payload` alongside the RSDP gate;
`vmx.rs` carries the RSDT range in `validate_linux_layout` against
the fixed low ranges, loads the bytes at `0x000E_0030` in
`build_prepared_linux_guest` (shared by the SVM path), and records
`acpi_rsdt_gpa` in the layout/log. No XSDT, FADT, MADT, or any other
ACPI table is fabricated behind the RSDP: a guest that follows the
RSDT address validates the header and checksum, enumerates zero
entries, and continues without ACPI machine description (inferred
from the in-tree parser handling above, not observed — B10). Host
pins: 3 new tests in `linux_boot_payload_tests.rs` (RSDT bytes
independently recomputed: signature/length/revision/OEM/creator
fields, zero-entry payload shape, whole-table checksum, placement
constants, and exact RSDP→RSDT address linkage both directions;
placement clear for mock/repo/alignment-relocated headers in both
drift directions through the composed-GPA helpers and
`validate_linux_payload`; synthetic collisions and range-end overflow
refused typed with exact-adjacency accepted), plus the Wave-14 RSDP
pins updated for the nonzero RSDT address and extended single-source
pins over `linux_boot.rs`/`vmx.rs`. Gates, run from `/tmp` for host
tests with `CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`:

```text
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml linux
  (RUST_MIN_STACK=67108864) → 87 passed; 0 failed (84 baseline + 3 new)
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke,linux-guest-embedded-payload
  → Finished
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke
  → Finished
```

Remaining B3 items after this slice: ACPI tables in the RSDT
(FADT/MADT and friends, and an XSDT if a 64-bit root table is ever
published — entries without them do not make ACPI usable), and a
payload that actually carries a command line. No boot is claimed:
with no QEMU binary (B10) there is still no observed serial run.

**Disposition (Lane 4 Wave-16 follow-up, branch
`orch2/lane4-linuxboot15`): B3 FADT slice STOPPED at verify-first —
no FADT is built or referenced; the RSDT stays empty; runtime proof
still pending (B10).** The candidate was a minimal FADT as RSDT
entry[0], placed after the RSDT in the BIOS window. Parser
inventory, read first: the generic SDT parser
(`kernel/src/acpi/sdt.rs`) accepts any table with a 36-byte-minimum
declared length and a valid whole-table checksum, and the platform
catalogue (`kernel/src/platform/adapters/acpi.rs`) requires a FADT
as entry[0] but explicitly does not follow FADT-internal pointers,
so header acceptance alone proves nothing about the body. The
FADT-specific parser (`kernel/src/acpi/fadt.rs`,
`parse_fadt_pm_timer`) requires more: length at least 80 with the
declared length equal to the slice length, a valid checksum, a
nonzero revision, `PM_TMR_LEN` (offset 91) 0 or 4 when present —
and a nonzero PM timer block: legacy `PM_TMR_BLK` (offset 76,
1..=0xFFFF) or an `X_PM_TMR_BLK` GAS (offset 208, length at least
220). With neither block it returns `NoPmTimerBlock`. The honest
zero candidate (FACP, length/checksum/revision per parser, every
hardware-address field zero, FACS/DSDT addresses zero rather than
fabricated pointers) passes the generic shape but is refused
`NoPmTimerBlock` by that parser, pinned against the real parser.
No truthful nonzero block exists to stamp: the VMX guest PIO
whitelist (`emulate_linux_pio`: PIC/PIT/CMOS/PS2-class stubs) has
no ACPI PM port, so any invented port stops the run on its first
IO exit (B4); the SVM backend's stub is backend-local only
(default PM base 0xc100, timer reads increment-by-one-per-read at
+8, heuristic 0xc000–0xcfff acceptance) and is not part of the
shared preparation (`build_prepared_linux_guest`) a FADT would
ride on — its port parses in the control pin and is still not a
shared device. Stamping either value fabricates hardware in
`vmx.rs`. Landed instead of invented bytes: this inventory plus
host pins only; `linux_boot.rs` and `vmx.rs` are unchanged, the
RSDP still points at the empty RSDT, and no FADT builder, GPA, or
load exists. Host pins: 3 new tests in
`linux_boot_payload_tests.rs` (the zero candidate at lengths 80
and 116 independently recomputed — signature, declared length,
checksum, revision, zero `PM_TMR_BLK` — and refused
`NoPmTimerBlock` by the real `parse_fadt_pm_timer`, with
nonzero-port controls proving the demand is exactly the block,
plus typed `UnsupportedRevision`/`Truncated` floors; the RSDT
still zero-entry with exact RSDP linkage and source pins that no
FADT builder/GPA/load exists in `linux_boot.rs`/`vmx.rs`; and
source pins over `fadt.rs` lengths/offsets/`NoPmTimerBlock` arm,
`sdt.rs` header shape, the catalogue's FADT-first rule, the VMX
PIO whitelist with no `acpi_pm`, and the SVM-local PM stub).
Gates, run from `/tmp` for host tests with `CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`:

```text
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml linux
  (RUST_MIN_STACK=67108864) → 90 passed; 0 failed (87 baseline + 3 new)
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke,linux-guest-embedded-payload
  → Finished
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke
  → Finished
```

Remaining B3 items after this slice: a truthful FADT (needs a
shared, both-backends PM timer device or an explicit design
decision that an absent PM block is acceptable to the guest
parser — neither readable in-tree today), MADT/XSDT as later
slices, and a payload that actually carries a command line. No
boot is claimed: with no QEMU binary (B10) there is still no
observed serial run.

**Disposition (Lane 4 Wave-17 follow-up, branch
`orch2/lane4-linuxboot16`): B3 shared PM timer + FADT landed at
source level; runtime proof still pending (B10).** Verify-first
semantics inventory, read before any edit: the SVM stub
(`svm.rs` `SvmLinuxPioState`, default base previously hard-coded
`0xc100`) services block offsets `0..=0x0b` plus any `0xcxx0`-page
port at offset `<= 0x0b`; reads at offsets `8..=11` increment a
24-bit counter by one per read and extract the addressed byte lane
at sizes 1/2/4, other offsets read 0, writes are accepted and
ignored, and a PCI config write to register `0x40` can relocate
the base field (the stamped port stays serviced via the fallback
match). The FADT parser (`fadt.rs`) demands length `>= 220` for
the `X_PM_TMR_BLK` GAS (offset 208) or a nonzero legacy
`PM_TMR_BLK` (offset 76), declared length equal to the slice,
valid checksum, nonzero revision, `PM_TMR_LEN` 0 or 4; with both
blocks stamped it requires them to agree. The VMX hook can
intercept the stamped range safely: Linux VM-entry sets
`CPU_BASED_UNCOND_IO_EXITING` (every PIO exits; no I/O bitmap is
programmed), and `handle_port_io_exit` refuses string/rep IO
before dispatch exactly as SVM does, so a scalar arm in
`emulate_linux_pio` is the only handler for the range and never
touches host hardware. Landed, with all four preconditions held:
one shared const pair in `linux_boot.rs`
(`LINUX_GUEST_ACPI_PM_TIMER_BLOCK_BASE_PORT = 0xc100`,
`LINUX_GUEST_ACPI_PM_TIMER_PORT = base + 8 = 0xc108`) used by the
SVM stub initialization, the VMX arm (exactly
`TIMER_PORT..=TIMER_PORT_LAST`, increment-per-read 24-bit
semantics mirrored bit-for-bit, writes ignored), and the FADT
stamp; `build_linux_guest_fadt` builds a 220-byte `FACP` (checksum
valid, revision 2, `PM_TMR_LEN` 4, `Flags` zero so width is 24-bit
matching both counters, legacy port and X GAS both `0xc108` so the
parser reports the extended SystemIo block at access size 3, every
other hardware-address field zero — no DSDT/FACS pointers
fabricated); the RSDT carries it as entry[0] (length 36 → 40);
typed `validate_linux_guest_fadt_placement` gates composed
kernel/initramfs collisions alongside the RSDP/RSDT gates in
`validate_linux_payload`, and the VMX layout gate carries the
`acpi fadt` range (`0xE0060` + 220) against the fixed low ranges.
Known residual divergence, deliberately untouched: SVM keeps its
wider legacy acceptance (page fallback, PCI BAR relocation); the
FADT-stamped register is serviced identically on both backends
regardless. Host pins: 3 new tests (built FADT bytes independently
recomputed and accepted by the real `parse_fadt_pm_timer`; FADT
placement clear as composed GPAs drift upward; synthetic
collisions/overflow refused typed), the Wave-15/16 RSDT/FADT pins
flipped to the one-entry landed shape, and the Wave-15 lane8
independent-recompute pin updated (length 40, entry `0xE0060`,
checksum byte 41). Gates, run from `/tmp` for host tests with
`CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`:

```text
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml linux
  (RUST_MIN_STACK=67108864) → 93 passed; 0 failed (90 baseline + 3 new)
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke,linux-guest-embedded-payload
  → Finished
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke
  → Finished
```

Remaining B3 items after this slice: MADT/XSDT as later slices, a
truthful DSDT/FACS if the guest ever demands them (both honestly
zero today), and a payload that actually carries a command line.
No boot is claimed: with no QEMU binary (B10) there is still no
observed serial run, and guest consumption of the FADT/PM timer
is unobserved.

**Wave-17 (`orch2/lane4-linuxboot17`): B3 MADT as RSDT entry[1]
landed at source level (TESTED only); runtime proof still pending
(B10).** Verify-first inventory, read before any edit — all three
preconditions held. (1) Exactly one guest vCPU on both backends:
VMX programs one VMCS and executes one `vmlaunch` on the BSP
(`launch_linux_guest_smoke`), SVM programs one VMCB over the same
shared preparation (`prepare_vmcb_linux_guest` via
`prepare_real_linux_guest_for_backend`); both CPUID leaf-1
emulations report APIC ID 0 with one logical CPU (VMX `ebx: 0`;
SVM `ebx & 0xFF00` zeroing the APIC-ID/logical-ID fields). (2) The
platform catalogue (`platform/adapters/acpi.rs`) requires only
FADT-first and catalogues later checksum-valid signatures, the SDT
enumerator lists `APIC`, and the in-tree MADT parser
(`acpi/madt.rs` `parse`/`normalize`) consumes the 44-byte-header
body shape. (3) The first 16-byte slot after the 220-byte FADT
(`0xE0060` + 224 = `0xE0140`, +52 bytes) sits inside the BIOS scan
window, clear of the kernel/initramfs floors gated by
`validate_linux_payload` and the VMX layout ranges. Landed:
`build_linux_guest_madt` builds a 52-byte `APIC` (LAPIC address
`0xFEE00000`, PCAT_COMPAT flags, one Enabled local-APIC entry
UID/APIC ID 0; no I/O APIC, override, or NMI entry fabricated);
the RSDT grows 40 → 44 bytes carrying it as entry[1] (checksum
byte 41 → 214); guest preparation loads it after the FADT on the
shared path both backends reuse, threaded through
`validate_linux_guest_madt_placement`, the VMX `acpi madt` layout
range, and `acpi_madt_gpa` in the layout struct. The serial
layout literal deliberately does not print the new field, so the
markers vocabulary is unchanged; printing `acpi_madt=` is
integrator-owned markers work if ever wanted (`acpi_madt_gpa` is
carried silently until then). Host pins: 4 new tests (built MADT
bytes independently recomputed — checksum byte 195 — and accepted
by the real MADT `parse`/`normalize` as one selected Enabled BSP;
MADT placement clear as composed GPAs drift upward; synthetic
collisions/overflow refused typed; single-vCPU source shape on
both backends), the Wave-15/17 RSDT pins updated to the two-entry
44-byte shape, and the sanctioned flip of the lane8 wave-15
independent-recompute pin (length 44, entry[1] `0xE0140`, checksum
byte 214). Gates, run from `/tmp` for host tests with
`RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`:

```text
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml linux
  → 97 passed; 0 failed (93 baseline + 4 new)
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke,linux-guest-embedded-payload
  → Finished
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke
  → Finished
```

Filtered runs only (the full matrix stays Lane 9's): `madt` →
51 passed, `rsdt` → 6 passed (including the flipped lane8 pin),
`markers14` → 2 passed (serial literal unchanged).

Remaining B3 items after this slice: XSDT as a later slice, a
truthful DSDT/FACS if the guest ever demands them (both honestly
zero today), and a payload that actually carries a command line.
No boot is claimed: with no QEMU binary (B10) there is still no
observed serial run, and guest consumption of the MADT is
unobserved.

**Wave-18 (`orch2/lane4-linuxboot18`): B3 XSDT behind the RSDP
landed at source level (TESTED only); runtime proof still pending
(B10).** Verify-first inventory, read before any edit — all three
preconditions held. (1) The RSDP builder is revision 2 (`Length`
36) with the XSDT address field at offset 24 (8 bytes) previously
zero, stamped before both checksums are solved, so both checksums
stay valid (first-20 checksum byte 217 unchanged; extended
checksum byte 220 → 77). (2) Both in-tree parsers prefer a nonzero
XSDT for a revision-2 RSDP — the platform catalogue
(`platform/adapters/acpi.rs` `selected_root`, 8-byte entries, same
FADT-first rule) and the SDT enumerator (`acpi/sdt.rs`
`discover_tables`/`enumerate_root`, 8-byte entries, RSDT fallback
only on error), with `acpi/rsdp.rs` mapping a zero XSDT address to
`None` — so a guest preferring the XSDT sees the identical entry
set (FADT, MADT) as 64-bit pointers. (3) The first 16-byte slot
after the 52-byte MADT (`0xE0140` + 64 = `0xE0180`, +52 bytes)
sits inside the BIOS scan window, clear of the kernel/initramfs
floors gated by `validate_linux_payload` and the VMX layout
ranges. Landed: `build_linux_guest_xsdt` builds a 52-byte `XSDT`
(revision 1, checksum byte 200, entry[0] FADT and entry[1] MADT
as u64 pointers); the RSDP stamps its address at offset 0x18;
guest preparation loads it after the MADT on the shared path both
backends reuse, threaded through
`validate_linux_guest_xsdt_placement`, the VMX `acpi xsdt` layout
range, and `acpi_xsdt_gpa` in the layout struct. The serial
layout literal deliberately does not print the new field, so the
markers vocabulary is unchanged; printing `acpi_xsdt=` is
integrator-owned markers work if ever wanted (`acpi_xsdt_gpa` is
carried silently until then, exactly like `acpi_madt_gpa`). Host
pins: 4 new tests (built XSDT bytes independently recomputed —
checksum byte 200 — and accepted by the real SDT
`read_descriptor`, entry set proven identical to the RSDT's
against both parsers' production source; XSDT placement clear as
composed GPAs drift upward; synthetic collisions/overflow refused
typed), the Wave-14 RSDP bytes pin flipped (XSDT field `0xE0180`,
extended checksum byte 77) and its threading pin flipped ("no
other table entry is fabricated" — the XSDT is a sibling root,
not an RSDT entry), and the sanctioned flip of the lane8 wave-15
independent-recompute pin (XSDT field `0xE0180`, extended
checksum byte 77). Gates, run from `/tmp` for host tests with
`RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`:

```text
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml linux
  → 101 passed; 0 failed (97 baseline + 4 new)
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke,linux-guest-embedded-payload
  → Finished
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke
  → Finished
```

Filtered runs only (the full matrix stays Lane 9's): `xsdt` →
4 passed, `madt` → 52 passed, `rsdt` → 7 passed (including the
flipped lane8 pin), `lane8_wave14` → 16 passed, `lane8_wave15` →
13 passed.

Remaining B3 items after this slice: a truthful DSDT/FACS if the
guest ever demands them (both honestly zero today), and a payload
that actually carries a command line. No boot is claimed: with no
QEMU binary (B10) there is still no observed serial run, and
guest consumption of the XSDT is unobserved.

**Wave-19 (`orch2/lane4-linuxboot19`): B3 remainder DSDT behind
the FADT landed at source level (TESTED only); runtime proof
still pending (B10).** Verify-first inventory, read before any
edit — all four preconditions held. (1) There is no DSDT-specific
in-tree parser to satisfy: the SDT parser (`acpi/sdt.rs`
`read_descriptor`) accepts any signature with declared length at
least 36 and a valid whole-table checksum (no `DSDT` const
exists), and the platform catalogue
(`platform/adapters/acpi.rs`) accepts unknown signatures by
header and checksum while explicitly not decoding AML and not
following FADT-internal pointers — so no in-tree body demands AML
content beyond the header/`DefinitionBlock` shape, and an empty
TermList satisfies it. (2) The FADT builder stamps the DSDT field
(offset 40) before solving its checksum, so the checksum still
validates (byte 75 → 124), and `parse_fadt_pm_timer` never reads
offset 40 (offsets 76/91/112/208 only), so its checks are
unaffected — pinned by parsing stamped and unstamped-with-fixed-
checksum bytes to the identical descriptor. (3) The first
16-byte slot after the XSDT (`0xE0180` + 52 → `0xE01C0`, +65
bytes) sits inside the BIOS scan window, clear of the
kernel/initramfs floors gated by `validate_linux_payload` and
the VMX layout ranges. (4) FACS: `FIRMWARE_CTRL` (offset 36)
stays zero, the legal absent encoding; no in-tree body reads it
or demands FACS pairing with a nonzero DSDT (repo-wide search:
only comments/docs name FACS), so the slice does not stop.
Landed: `build_linux_guest_dsdt` builds a 65-byte `DSDT`
(36-byte header, checksum byte 211, plus one AML
`DefinitionBlock` — `DefBlockOp`, `PkgLength` 26, builder
identity fields, empty TermList; no namespace object fabricated);
the FADT stamps its GPA at offset 40; guest preparation loads it
after the XSDT on the shared path both backends reuse, threaded
through `validate_linux_guest_dsdt_placement`, the VMX
`acpi dsdt` layout range, and `acpi_dsdt_gpa` in the layout
struct. The DSDT is never an RSDT/XSDT entry — the FADT field is
the only channel. The FADT field order follows the ACPI spec
(FIRMWARE_CTRL 36, DSDT 40); the former host pin's swapped
comment was corrected with the flip. The serial layout literal
deliberately does not print the new field, so the markers
vocabulary is unchanged; printing `acpi_dsdt=` is
integrator-owned markers work if ever wanted (`acpi_dsdt_gpa` is
carried silently until then, exactly like `acpi_madt_gpa` and
`acpi_xsdt_gpa`). Host pins: 4 new tests (built DSDT bytes
independently recomputed and accepted by the real SDT
`read_descriptor`; FADT↔DSDT linkage exact in both directions
with FACS absent and parser-source pins on the precondition
bodies; DSDT placement clear as composed GPAs drift upward;
synthetic collisions/overflow refused typed), the shared
single-source/threading pin extended to the DSDT, and the FADT
zero-field pin flipped (offset 40 now stamps `0xE01C0`; checksum
byte 124). Lane 8 wave17/wave18 FADT pins need NO flip: they
recompute the FADT whole-table sum from the built bytes and pin
no literal checksum byte or offset-40 value, and both filters
pass unchanged (observed, not assumed) — the integrator may
still add a DSDT-field assertion there if wanted. Gates, run
from `/tmp` for host tests with `RUST_MIN_STACK=67108864
CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`:

```text
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml linux
  → 105 passed; 0 failed (101 baseline + 4 new)
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke,linux-guest-embedded-payload
  → Finished
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke
  → Finished
```

Filtered runs only (the full matrix stays Lane 9's): `dsdt` →
4 passed, `xsdt` → 4 passed, `fadt` → 14 passed, `lane8_wave15`
→ 13 passed, `lane8_wave17` → 8 passed, `lane8_wave18` → 8
passed.

Remaining B3 items after this slice: a payload that actually
carries a command line. (FACS remains honestly absent: zero is
legal and no guest demand is observable until a boot exists.)
No boot is claimed: with no QEMU binary (B10) there is still no
observed serial run, and guest AML consumption of the DSDT is
unobserved.

**Wave-20 (`orch2/lane4-linuxboot20`): carried ACPI GPAs printed
(TESTED only); runtime proof still pending (B10).** The deferred
wave-18 question is settled: the `[HYP-LINUX] layout` serial line
in `build_prepared_linux_guest` (`vmx.rs`) now appends
` acpi_madt={:#x} acpi_xsdt={:#x} acpi_dsdt={:#x}` after
`acpi_fadt={:#x}`, with `layout.acpi_madt_gpa`,
`layout.acpi_xsdt_gpa`, and `layout.acpi_dsdt_gpa` as the final
three arguments in that order. No other behavior changes: the
fields were already carried and populated (wave-18 MADT, wave-18
XSDT, wave-19 DSDT); this slice only prints them. The owned
`linux_boot_payload_tests.rs` carries no `[HYP-LINUX] layout`
literal pin (repo search: no `HYP-LINUX` hit in that file), so no
owned test flip was needed. Lane 8 / tools pins that assert the
old literal are listed for the integrator to flip, not edited
here: `lane8_wave15_pins.rs:927-931`
(`lane8_wave15_markers14_layout_literal_drift_pin`, literal pin
carrying the closing quote — observed FAILING against the new
line); `lane8_wave16_pins.rs:547`
(`lane8_wave16_markers_pattern_requires_both_suffixes_pin`,
prefix-string pin — observed still passing as a substring match,
but stale in intent); `lane8_wave17_pins.rs:437-440`
(`lane8_wave17_markers_virtio_layout_registry_pin`, same
prefix-substring situation — observed still passing);
`lane8_wave18_pins.rs` carries no layout-literal pin (verified by
search); `tools/test_serial_log_markers.py:483-485` and `:587-594`
(the carried-but-unprinted test now fails its `assertNotIn` — the
expected flip site), plus the `tools/serial_log_markers.py:182`
end-anchored pattern which the integrator must extend to admit
the three new fields. Gates, run from `/tmp` for host tests with
`RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`:

```text
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml linux
  → 105 passed; 0 failed (unchanged count; no owned flip needed)
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke,linux-guest-embedded-payload
  → Finished
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke
  → Finished
```

Filtered probes beyond the `linux` gate (observed): the wave-15
drift pin fails as listed above, the wave-16 and wave-17 layout
pins pass as prefix substrings, and `test_carried_but_unprinted`
fails its `assertNotIn("acpi_madt={:#x}")`. No boot is claimed:
with no QEMU binary (B10) there is still no observed serial run,
so the printed GPAs are source-level only.

**Wave-21 (`orch2/lane4-linuxboot21`): guest cmdline carriage
end-to-end audit — carriage truthful (TESTED only); one
validation-consistency defect fixed; runtime proof still pending
(B10).** What sits at the cmdline GPA: `build_prepared_linux_guest`
(`vmx.rs`, shared by the SVM path via
`prepare_real_linux_guest_for_backend`) loads the single selected
slice with `memory.load_at_gpa(LINUX_CMDLINE_GPA, cmdline)` — an
exact copy into zero-filled guest RAM at `0x0009_8000`; no other
writer names that GPA (`LINUX_CMDLINE_GPA` occurs only at the
constant, the layout range check, the load, and the layout field),
and `validate_linux_layout` runs before the load proving the
`cmdline.len()` range inside RAM and clear of boot params, stack,
kernel, initramfs, and the ACPI ranges. No repo payload carries a
command line (wave-13 STOP stands, re-verified on the bodies):
the repo bzImage header has `cmd_line_ptr == 0` and
`cmdline_size == 2047` (the `COMMAND_LINE_SIZE - 1` capacity, not
a string length; the `console=ttyS0` token occurs nowhere in the
file), and the mock header zeroes both fields, so
`linux_payload_cmdline` returns `Ok(None)` for every payload this
loader accepts and `linux_guest_cmdline` selects the fixed vmx
fallback `LINUX_CMDLINE` = `console=ttyS0,115200
earlyprintk=serial,ttyS0,115200 nokaslr init=/init panic=1 nosmp`
plus terminating NUL — 86 bytes. The layout line therefore prints
`cmdline=0x98000+86`: the hypervisor-supplied fallback length,
not payload-carried bytes, which is exactly how the wave-13
finding and the printed length reconcile (the `+42` form in the
tasking was illustrative; observed is `+86`). The length is
truthful by construction: `layout.cmdline_len` is
`cmdline.len()` of the same slice that was loaded, and
`write_linux_boot_params` publishes `layout.cmdline_gpa` /
`layout.cmdline_len` verbatim through
`populate_linux_boot_params_fields`, which writes
`cmd_line_ptr = 0x98000` and `cmdline_size = 86` (the loaded
length including the NUL, by the populate helper's documented
convention — not the header capacity 2047, and the zero page
carries no cmdline checksum to validate; assurance is the
placement/shape validation). The payload-carried branch of the
selector remains unreachable in production today
(`linux_payload_cmdline` returns `Ok(None)` or a typed refusal,
never `Some`); no cmdline content was invented to change that.
Defect found and fixed (validation-consistency only): the
selector returns the fallback unvalidated, leaving
`vmx.rs::validate_linux_cmdline` as the fallback's only gate, and
that validator lacked the interior-NUL refusal the selector
applies to payload bytes — an interior NUL in the fallback would
have passed the layout gate, ended the kernel-visible string
early, and still published the full length as `cmdline_size`.
The current fallback contains no interior NUL (pinned below), so
no loaded byte changes. Failing pin first:
`cmdline_carriage_vmx_wiring_loads_selected_bytes_and_validator_refuses_interior_nul`
failed pre-fix with `validator must refuse an interior NUL like
linux_guest_cmdline`; `validate_linux_cmdline` now refuses typed
`InvalidLinuxPayload("cmdline has interior NUL")`. Pins (2 new,
`linux_boot_payload_tests.rs`): an end-to-end carriage pin over
both the repo and mock headers — accessor absence, fallback
selection, simulated zero-filled guest RAM with the selected
bytes copied at the GPA and the populated zero page at
`0x0009_0000`, readback strictly through the published pointer
(`cmd_line_ptr`/`cmdline_size` fields) asserting bytes at the GPA
equal the expected 86-byte string, size equals byte count, zero
fill past the NUL, and the `cmdline=0x98000+86` fragment — and a
vmx wiring pin binding the fallback literal byte-for-byte, the
select → validate → load → len ordering, the GPA/length threading
into the layout and the boot-params writer, the placement range
built from `cmdline.len()`, and every shape-validator refusal
including the new interior-NUL one. `linux_boot.rs` needed no
production change. Gates, run from `/tmp` for host tests with
`RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`:

```text
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml cmdline_carriage
  (pre-fix) → 1 passed; 1 failed (validator interior-NUL pin)
  (post-fix) → 2 passed; 0 failed
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml linux
  → 107 passed; 0 failed (105 baseline + 2 new)
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml cmdline
  → 11 passed; 0 failed
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke,linux-guest-embedded-payload (no env vars)
  → Finished
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke
  → Finished
```

No boot is claimed: with no QEMU binary (B10) there is still no
observed serial run, so kernel consumption of the published
`cmdline_size` remains unobserved; what is proven is that the
bytes, the GPA, and the published length are one and the same
slice in the prepared guest image.

**Wave-23 (`orch2/lane4-linuxboot22`): B3 remainder FACS behind
the FADT landed at source level (TESTED only); runtime proof
still pending (B10).** No defect was demonstrated; this is new
wiring with pins written first (the new pins failed against the
pre-FACS sources, then pass). Verify-first inventory, read
before any edit: (1) the in-tree FADT PM-timer parser
(`acpi/fadt.rs`) reads only offsets 76/91/112/208, so stamping
FIRMWARE_CTRL (offset 36) cannot disturb it — pinned by parsing
stamped and both-fields-zeroed (checksum fixed) bytes to the
identical descriptor; (2) no in-tree body consumes a FACS
(repo search: only comments/docs named FACS), so zero waking
fields fabricate no machine behaviour; (3) the FACS layout has
no dedicated checksum field (offset 9 is byte 1 of Hardware
Signature), so the builder solves that byte as the checksum
adjuster. Landed: `build_linux_guest_facs` builds a 36-byte
`FACS` (signature, length 36, Hardware Signature `0x0000_6956`
— low byte `0x56`, adjuster byte `0x69` — firmware waking
vectors (32-bit offset 12, 64-bit offset 28), global lock,
flags and reserved all zero; 36-byte sum 0 mod 256); it loads
at `LINUX_GUEST_FACS_GPA` `0xE0208`, the first 8-byte-aligned
GPA after the DSDT range (`0xE01C0` + 65 → `0xE0208`); the FADT
stamps it at offset 36 before solving its checksum (byte
124 → 100); guest preparation loads it after the DSDT on the
shared path both backends reuse, threaded through
`validate_linux_guest_facs_placement`, the VMX `acpi facs`
layout range, and `acpi_facs_gpa` in the layout struct. The
FACS is never an RSDT/XSDT entry — the RSDT is unchanged and
the FADT field is the only channel. The serial layout literal
deliberately does not print the new field and
`tools/serial_log_markers.py` is unchanged this wave
(unprinted-field pattern, like the DSDT pre-wave-21). Host
pins: 4 new tests (built FACS bytes independently recomputed;
full ACPI GPA chain arithmetic incl. the FACS slot with
pairwise no-overlap inside the BIOS window; FACS placement
clear as composed GPAs drift upward; synthetic
collisions/overflow refused typed), the FADT↔DSDT linkage pin
flipped/extended (offset 36 now stamps `0xE0208`, checksum
byte 100, FACS absent from both roots), the FADT zero-field
pin flipped, and the single-source/threading pin extended
(load, layout range, carried field, unprinted-literal pin).
Lane 8 pins outside this lane's ownership, observed failing
and listed for the integrator: `lane8_wave20_pins.rs:126`
(FIRMWARE_CTRL-zero assertion) and the layout line-cite pin
(`lane8_wave20_markers_layout_line_unprinted_suffix_pin` —
the vmx wiring above the print moved the format string from
line 1721 to 1728, so the `vmx.rs:1721` cite in
`tools/serial_log_markers.py:94` is likewise stale; the
printed literal itself is byte-identical). Gates, run from
`/tmp` for host tests with `RUST_MIN_STACK=67108864
CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`:

```text
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml facs
  (pre-implementation) → compile failure (pins first)
  (post-implementation) → 5 passed; 0 failed
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml linux
  → 111 passed; 0 failed (107 baseline + 4 new)
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml cmdline
  → 11 passed; 0 failed
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke,linux-guest-embedded-payload
  → Finished
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke
  → Finished
```

Filtered runs only (the full matrix stays Lane 9's). No boot
is claimed: with no QEMU binary (B10) there is still no
observed serial run, and guest firmware-waking consumption
of the FACS is unobserved. Remaining B3 items after this
slice: a payload that actually carries a command line
(wave-21 audit stands: no repo payload carries one).

**Wave-24 (`orch2/lane4-linuxboot23`): FACS GPA printed in the
layout serial line (TESTED only); runtime proof still pending
(B10).** No defect was demonstrated; this is print-only wiring
following the wave-20→21 DSDT pattern, with pins flipped first
(the flipped r01a pin failed against the pre-change source, then
passes). The `[HYP-LINUX] layout` format string in
`build_prepared_linux_guest` (`vmx.rs:1728`, edited in place so
the line number does not move) now appends ` acpi_facs={:#x}`
after `acpi_dsdt={:#x}`, with `layout.acpi_facs_gpa` as the final
argument. The field was already carried and populated (wave-23);
no other behavior changes. `tools/serial_log_markers.py`: the
layout pattern tail now requires `acpi_dsdt=` then `acpi_facs=`
anchored end-of-line, the literal-fragment and pattern comments
gained the wave-24 FACS suffix, and the `vmx.rs:1728` cite stays
(verified by reading the line). So the wave-21 dsdt-ending shape
no longer counts as the layout marker. Pins: the r01a
single-source/threading pin's unprinted-FACS assertions flipped
to printed-ending (`acpi_facs={:#x}"`,
`acpi_dsdt={:#x} acpi_facs={:#x}"`) plus final-arg ordering
(dsdt GPA arg before facs GPA arg in the print window);
`tools/test_serial_log_markers.py` shape probes updated
(`BOOT_LOG` line, layout literal pin tightened to the
facs-ending shape, wave-15/17 positive lines carry the facs
suffix, wave-21 test gains dsdt-ending-stale,
facs-present-but-dsdt-missing and facs/dsdt-out-of-order probes).
Outside this lane's ownership, observed failing and listed for
the integrator: `lane8_wave20_pins.rs:572`
(`lane8_wave20_markers_layout_line_unprinted_suffix_pin` — only
its markers-tail assertion fails; the 1728 cite parts still
pass). Gates, run from `/tmp` for host tests with
`RUST_MIN_STACK=67108864 CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`:

```text
python3 tools/test_serial_log_markers.py → Ran 33 tests, OK
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml linux
  → 111 passed; 0 failed
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml cmdline
  → 13 passed; 0 failed
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml facs
  → 5 passed; 0 failed
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke,linux-guest-embedded-payload
  → Finished
```

Filtered runs only (the full matrix stays Lane 9's). No boot is
claimed: with no QEMU binary (B10) there is still no observed
serial run, so the printed FACS GPA is source- and fixture-proven
only.

### B4 — VMX exit handling stops at the first unsupported event

- **HLT stops the run** (`vmx.rs:2938-2950`: `VmExitAction::Stop`,
  result `Halted`). Linux halts whenever it idles waiting for a timer
  tick; the first such HLT ends the guest.
- **No interrupt is ever injected.** VM-entry interrupt info is
  written as 0 (`vmx.rs:2784`); there is no interrupt-window exiting,
  no virtual APIC/PIC delivery. Without a timer IRQ the kernel cannot
  advance time-dependent boot work.
- **Exit budget:** unconditional IO exiting + CPUID exiting + HLT
  exiting (`vmx.rs:2750-2753`) against `LINUX_MAX_EXITS = 100_000`
  (`vmx.rs:255`, enforced `:2830-2838`). Every serial poll and
  `cpuid` burns the budget; 100k exits is plausibly exhausted during
  early boot, before `/init`.
- **MSR whitelist:** ~15 MSRs plus an MTRR sink
  (`vmx.rs:1905-1929`, `:1931-2013`); anything else stores
  `LINUX_FAIL_MSR` and stops (`vmx.rs:1886-1895` →
  `UnsupportedMsr`).
- **PIO whitelist:** UART, port `0x80`, and a stub set (PIC masks,
  PIT latches, CMOS fixed values, PS/2 returning 0, PCI config read
  as absent `0xff…`) in `vmx.rs:2017-2108`. Any other port, or
  string/REP IO, stops with `UnsupportedPort`
  (`vmx.rs:3114-3120` via `record_bad_io`).
- **EPT faults stop:** outside-RAM GPA (including the LAPIC/IOAPIC
  MMIO hole at `0xfee0_0000` and HPET — EPT maps only the 128 MiB RAM
  window, `vmx.rs:1531-1542`) stores `LINUX_FAIL_BAD_EPT`
  (`vmx.rs:2929`) → `EptViolation`.
- **Unknown exits stop** (`vmx.rs:2978` → `UnknownExit`): CR/DR
  accesses, triple-fault related reasons, etc. all end the run.
- CPUID is heavily filtered: leaf 7 returns all-zeroes
  (`vmx.rs:1797-1802`), leaf 1 advertises a narrow feature subset
  (`vmx.rs:1772-1796`), and leaf 0 reports max leaf 7
  (`vmx.rs:1763-1770`), so the guest sees a much older CPU than the
  host.

### B5 — SVM path: stricter gates, same stop-on-error shape, divergent CPUID

- Hard capability gates before any VMRUN: nested paging
  (`svm.rs:1596-1599`, `MissingCapability("np")`) and NRIPS
  (`svm.rs:1600-1606`, `MissingCapability("nrips")`, with an explicit
  "no TCG byte-advance fallback" note). The KVM script enforces the
  same gate from a probe log (`tools/run-qemu-linux-kvm.sh:553-559`).
- NPF faults stop the run as `EptViolation`
  (`svm.rs:3071-3083`); shutdown (`svm.rs:2789`), invalid
  (`svm.rs:2800`), and unknown exits stop as `UnknownExit` (run loop
  `svm.rs:2755-2828`). Same 100k exit budget (`svm.rs:154`, enforced
  `svm.rs:2830-2838`).
- SVM *does* inject one interrupt: on a HLT exit with interrupts
  enabled, PIC IRQ0 unmasked, and PIT channel 0 programmed, it writes
  EVENTINJ with the PIC base vector (`svm.rs:2771-2785`). VMX has no
  equivalent (B4) — the backends are not at parity.
- CPUID diverges from VMX: SVM leaf 0 claims `GenuineIntel` with max
  leaf `0x16` (`svm.rs:3119-3128`) and leaf `0x15` fabricates a 1 GHz
  TSC (`svm.rs:3153-3162`), while VMX reports `VeridianVM` / max leaf
  7 and zeroes leaf 7 on both (`svm.rs:3146-3151`,
  `vmx.rs:1797-1802`). The same guest sees different machines per
  backend; the shared `LINUX_FAIL_*` vocabulary is pinned, the CPUID
  vocabulary is not.
- SVM panic markers deliberately do not stop the run (the stack
  trace keeps printing, `svm.rs:2951`), unlike VMX
  (`vmx.rs:3065-3069`). Result classification still records
  `GuestPanic` on both.

**Wave-27 SVM parity audit (`orch2/lane4-linuxboot26`): pins only,
no production change.** Whole-body read of the guest-prep paths:
`SvmLinuxGuest::new` (`svm.rs:2080`) calls
`vmx::prepare_real_linux_guest_for_backend` (errors wrapped as
`SvmError::LinuxPrep`), which calls the same
`build_prepared_linux_guest` the VMX launcher uses directly
(`vmx.rs:2551`). Per audited item, parity holds by construction:
cmdline selection and validation (payload bytes via
`linux_guest_cmdline`, the selected line via
`validate_linux_cmdline` in `validate_linux_layout`, interior-NUL
refusal included — the SVM path runs both, through the shared
builder, and defines no local cmdline vocabulary); boot params and
e820 (single writer `write_linux_boot_params`, SVM defines none;
the page is written into the shared `GuestMemory` before SVM maps
the same regions into its NPT via `map_all_svm_npt`); ACPI loads
(RSDP, RSDT, FADT, MADT, XSDT, DSDT, and FACS loaded in `vmx.rs`
in that order, FACS included, with all seven ranges in the layout
gate; SVM builds no table itself); layout validation ranges
(`validate_linux_payload` placements plus the `validate_linux_layout`
range set, run once in the shared builder before any load). No
SVM-only omission was demonstrated in these items, so `svm.rs` is
unchanged. Documented divergences around (not inside) the shared
preparation, pinned as-is: launcher gate sets and order (SVM probe,
payload check, np, nrips; VMX payload, probe, EPT caps), the
synthetic `VmxCapabilities` the backend entry point passes versus
probed caps on the VMX launcher, the entry-register mechanism
(VMX naked `esi`/`edi` stamps versus the SVM stub frame load, same
boot-params value), the wider SVM ACPI PM stub acceptance (wave
17), and the dispatch arm compiled out without `hypervisor-svm`
(unreachable while `hypervisor-linux-smoke` implies both backends).
Pinned by 5 new tests (`svm_linux_*_wave27`) in
`linux_boot_payload_tests.rs`. Gates: `linux` 124 passed,
`cmdline` 15 passed, `facs` 8 passed, `e820` 6 passed; `cargo
check` finished for `hypervisor-linux-smoke,linux-guest-embedded-payload`
and for `hypervisor-linux-smoke` alone (both imply
`hypervisor`, so the SVM cfg is compiled in each). TESTED only;
no boot is claimed (B10 unchanged).

**Wave-28 synthetic caps audit (`orch2/lane4-linuxboot27`): pins
only, no production change.** Per-field audit of the divergence
above: `prepare_real_linux_guest_for_backend` (`vmx.rs:1562`)
passes synthetic `VmxCapabilities` (vmx false, revision_id 0,
true_controls false, ept true, unrestricted_guest false,
ept_4_level true, ept_write_back true, ept_ad_bits false —
identical to the prepare-only fallback in `prepare_linux_guest`)
while the VMX launcher passes probed caps from `init_bsp_probe`
(`vmx.rs:2361`). Whole-body read of the shared builder:
`build_prepared_linux_guest` (`vmx.rs:1577`) reads no caps field;
its only caps use is `Ept::new(caps)`, which reads ept,
ept_4_level, and ept_write_back as refusal gates and ept_ad_bits
for the EPTP AD bit, and never reads vmx, revision_id,
true_controls, or unrestricted_guest. Every layout decision
delegates to caps-free helpers (`validate_linux_payload`, the
GPA choice helpers, `validate_linux_layout` over `GuestMemory`
totals, `write_linux_boot_params`), so synthetic caps cannot
accept a layout probed caps would refuse. The three EPT refusal
gates are VMX hardware gates the synthetic values intentionally
satisfy on the SVM path; SVM honesty runs on `SvmCapabilities`
instead (np and NRIPS in the launcher, np and ASID count
rechecked in `SvmLinuxGuest::new`, all before preparation), and
the SVM path never consumes the stamped `validated_eptp` (it
programs the NPT nCR3 from its own `Npt`). The four builder-
unread fields are launch-time only on the VMX path (EPT and
unrestricted-guest pre-checks before the builder; revision_id at
VMXON/VMCS construction; true_controls in `control_msr` during
VMCS configuration after it; vmx has no reader). Threading
probed VMX caps into the SVM builder would refuse valid SVM
guests lacking VMX EPT, so no production change is made. Pinned
by 2 new tests (`synthetic_vmxcaps_unused_for_layout_wave28`,
`vmxcaps_launch_time_readers_outside_builder_wave28`). Gates:
`linux` 126 passed, `cmdline` 15 passed, `facs` 8 passed, `e820`
7 passed; `cargo check` finished for both
`hypervisor-linux-smoke` feature combinations. TESTED only; no
boot is claimed (B10 unchanged).

**Wave-29 launcher capability-gate grid (`orch2/lane4-linuxboot28`):
pins only, no production change.** Whole-body read of both Linux
launch entries and every capability reader on the way to guest
preparation. VMX: payload presence, probe, ept gate,
unrestricted-guest gate, VMXON, shared builder; the probe refuses
a clear VMX CPUID bit before returning caps, and the
ept_4_level and ept_write_back gates sit in Ept::new before its
first page allocation (the builder allocates GuestMemory before
Ept::new, order pinned in wave-28, so those two refusals follow
that one allocation but precede every EPT mapping, payload load,
and VM-entry, and the launcher VMXOFFs and returns the error).
true_controls only selects true versus legacy control MSRs and
ept_ad_bits only sets the EPTP AD bit, so neither is a gate.
SVM: probe, payload presence, nested_paging gate, NRIPS gate,
SVM init, SvmLinuxGuest::new; the probe refuses zero ASID count
before returning caps, the constructor rechecks nested paging
and the ASID count (at least LINUX_ASID) before its IOPM and
MSRPM allocations and before the shared builder, NRIPS is gated
only in the launcher (init re-probes through the same function),
and the VMCB preparation rechecks nested paging before zeroing.
decode_assists and flush_by_asid are probed and logged only;
vmcb_clean is an optional conditional write. No backend proceeds
to VM-entry with a capability its own launcher gates absent, so
no production fix is made; there is no host behavioral seam for
these launchers, so source order is the pin. Pinned by 1 new
test (launcher_capability_gate_grid_wave29) in
linux_boot_payload_tests.rs. Gates: linux 127 passed, cmdline
15 passed, svm 8 passed, vmx 8 passed, wave28 9 passed, wave27
16 passed; cargo check finished for both
hypervisor-linux-smoke feature combinations. TESTED only; no
boot is claimed (B10 unchanged).

### B6 — No guest devices beyond a stub serial console

- PCI config space reads as absent (`0xff…`, `vmx.rs:2098-2105`,
  `:2128-2135`); there is no virtio-blk/net, no disk, no network.
  The phase contract says so explicitly
  (`docs/phase-11_5-linux-guest-payload.md:114-116`). Anything the
  guest needs must already be inside the initramfs.
- No MMIO devices: EPT/NPT map RAM only (B4/B5), so LAPIC/IOAPIC,
  HPET, and any BAR access faults as `EptViolation`.
- The virtual UART is output-only in practice: guest reads of the
  16550 return the stored `rbr` (`vmx.rs:592-612`), which nothing
  ever fills. There is no host→guest input path, so an interactive
  `/init` shell cannot receive keystrokes even if reached.
- Output detection is line-based over a 160-byte buffer
  (`vmx.rs:225`, flush at `:713`); markers split across flushes or
  longer than the buffer can be missed (B9).

### B7 — Lifecycle is a one-shot smoke, not a driver domain

- The run stops at the first terminal condition: `/init` marker,
  panic marker, HLT (VMX), exit limit, or any fail-stop above. On
  the `/init` marker the host-side loop stops
  (`vmx.rs:3060-3064`); the kernel then VMXOFFs and continues its own
  boot (`vmx.rs:2456`, `main.rs:913`). There is no resume, no
  second-entry, no guest reboot/poweroff handling: the example
  `/init` poweroff loops forever in-guest
  (`docs/phase-11_5-linux-guest-payload.md:35-40`), and a real
  poweroff/reboot would surface as an unknown/shutdown exit.
- Single BSP vCPU only ("Uma vCPU, sem guest SMP…",
  `docs/ring0/HYPERVISOR_STATE.md:19`); `nosmp` in the cmdline
  matches. No AP INIT/SIPI, no vCPU lifecycle.
- After the smoke, nothing keeps the guest alive across the host
  boot: no driver-domain component owns it (B8), so "Linux boots"
  even if later demonstrated would still be a transient smoke, not
  the LDD/VMM production configuration AGENTS.md HW-01/LDD-01
  requires (`AGENTS.md:258-263`).

### B8 — The Guest Control plane is not on the boot path

- `guest_control` is declared only under `feature = "guest-control"`
  (`kernel/src/main.rs:37-38`) and the module is
  `#![allow(dead_code)]` (`kernel/src/guest_control/mod.rs:13`).
  The feature comment states the design: "transport + inprocess
  remain userland" (`kernel/Cargo.toml:98-100`).
- `GuestControlPlane` (`kernel/src/guest_control/state.rs:6311`)
  has **no production caller**: every instantiation is inside
  `state.rs` unit tests. `StartComponent` never reaches
  `launch_linux_guest_smoke`; component lifecycle, grants, and
  health/shutdown messages are validated protocol machinery with no
  actuator in the kernel.
- Consequence for this lane's tests: the wire/state validation
  vocabulary is real and now host-exercised in r01a-host (below),
  but green vocabulary tests say nothing about reaching `/init`.

### B9 — Success markers and recorded evidence do not line up

- `InitReached` fires only on the kernel's own
  `Run /init as init process` line (`vmx.rs:258`, detected at
  `:713`; SVM twin `svm.rs:167`, `:1840`). The phase doc instead
  requires the initramfs `/init` to echo
  `VeridianOS Linux guest init reached`
  (`docs/phase-11_5-linux-guest-payload.md:26-31`) — a string
  **neither backend searches for**. A guest doing exactly what the
  doc says would never set `init_reached`.
- The only other recorded Linux evidence is the historical SVM
  `Linux version`-only run in `docs/ring0/HYPERVISOR_STATE.md:21-27`
  (logs absent from this tree), i.e. `LinuxVersionSeen`, never
  `InitReached`, on either backend. Current-tree status per that
  doc: Linux boot `Unknown`, Linux init `Unknown`
  (`docs/ring0/HYPERVISOR_STATE.md:50-51`).

**Disposition (Wave-4 follow-up, branch `orch2/lane4-linuxboot2`):
fixed at source level; runtime proof still pending (B10).** The
`InitReached` vocabulary now lives in exactly one place,
`kernel/src/arch/x86_64/linux_boot.rs` (`LINUX_INIT_KERNEL_MARKER` =
`Run /init as init process`, `LINUX_INIT_GUEST_MARKER` =
`VeridianOS Linux guest init reached`, combined as
`LINUX_INIT_MARKERS` and matched by `linux_line_is_init_reached`).
Both deleted per-backend `LINUX_INIT_MARKER` constants are gone:
VMX (`vmx.rs` `flush_line`) and SVM (`svm.rs` `flush_line`) now
classify through the shared predicate, so either line sets
`LinuxGuestResult::InitReached` on both backends, and a guest doing
exactly what `docs/phase-11_5-linux-guest-payload.md` requires (the
`/init` echo, which the committed payload `kernel/payloads/linux/`
also emits) is detected. The phase doc now names `linux_boot.rs` as
the source of truth and keeps the `/init` echo required. Host pins:
`linux_boot_payload_tests.rs` (exact marker bytes, kernel/guest
accept paths, near-miss rejections, repo-payload marker presence)
and `linux_guest_vocab_tests.rs` (single definition, both backends
via the predicate, phase-doc requirement). Detection stays
line-based over the 160-byte UART buffer, so a marker split across
flushes can still be missed (B6) — unchanged. No boot is claimed:
with no QEMU binary (B10) there is still no observed serial run
showing `InitReached` on either backend.

### B10 — Environment blocker (this lane)

- No `qemu-system-x86_64` binary on this host (observed this lane),
  so neither a QEMU/KVM guest boot nor the
  `tools/run-qemu-linux-kvm.sh` NRIPS-gated campaign could run.
  All runtime statements above are code-read, not observed runs.
  `/dev/kvm` presence alone does not unblock this: the script also
  requires a nested-SVM probe log confirming `nrips=true`
  (`tools/run-qemu-linux-kvm.sh:553-559`), which needs QEMU.

**Wave-25 field audit (`orch2/lane4-linuxboot24`): pins only, no
production change.** The single writer is `vmx.rs`
`write_linux_boot_params` (the SVM path inherits it through
`prepare_real_linux_guest_for_backend`; no second writer exists).
Field map, from the in-tree `BZ_*_OFF` constants in `linux_boot.rs`
and the `BZ_*`/`BOOT_PARAMS_*` constants and stamp lines in
`vmx.rs`: the page starts zeroed, setup bytes `0x01f1..0x0290` are
copied verbatim from the bzImage file, boot_flag/magic/
type_of_loader (`0xff` at `0x0210`)/`loadflags |= 0x80`/
`code32_start` (relocated kernel GPA)/`heap_end_ptr` (`0xe000` at
`0x0224`) are stamped by the VMX writer, ramdisk/cmdline/
`init_size` are stamped by `populate_linux_boot_params_fields`,
and the e820 count (`0x01e8` = 3) and table (`0x02d0`, 20-byte
stride: RAM `[0,0x90000)`, RESERVED `[0x90000,0x100000)`, RAM
`[0x100000,128MiB)`) close the page. Verbatim fields include
setup_sects, protocol version, `kernel_alignment`,
`payload_offset`/`payload_length`, and `pref_address`; every
unnamed byte inside the copy window is the file byte. Regions
this tree never names and no writer touches stay zero (the
pre-`0x01f1` area, the `0x0290..0x02d0` gap, the tail past the
e820 entries); no in-tree consumer requirement is stated for
them, so none is claimed. No size/offset mismatch against the
in-tree constants was demonstrated, so `linux_boot.rs` is
unchanged; the full map is pinned (mock + repo payloads, values
computed from the builders) in `linux_boot_payload_tests.rs`.
Gates: `linux` 114 passed, `cmdline` 13 passed, `facs` 6 passed;
`cargo check` finished for both `hypervisor-linux-smoke` feature
combinations. TESTED only; no boot is claimed (B10 unchanged).

**Wave-26 e820 audit (`orch2/lane4-linuxboot25`): pins only, no
production change.** The map `write_linux_boot_params` publishes
(count byte `0x01e8` = 3, table at `0x02d0`, 20-byte stride
addr/len/type) was audited against every guest GPA range guest
preparation loads, with entry lists computed from the builders
(`LINUX_GUEST_RAM_SIZE` mirrors, the kernel/initramfs load-GPA
helpers, and the ACPI GPA/length constants) and decoded back out
of simulated pages for the mock, repo, and a 32 MiB-alignment
relocated payload. Result: no overlap and no miscount was
demonstrated. The three entries are sorted, contiguous, and
overlap-free, covering exactly guest RAM (RAM `[0,0x90000)`,
RESERVED `[0x90000,0x100000)`, RAM `[0x100000,128MiB)`; lengths
sum to 128 MiB, the last entry ends at RAM end). The RESERVED
entry holds the boot-params page, the cmdline window
(`0x98000`, fixed line and full-page bound), and the whole ACPI
chain `0xE0000` through the FACS end `0xE022C` — no ACPI table is
published as usable RAM. The usable entries hold the stack page
(`[0x7F000,0x80000)`), the kernel runtime span, and the
initramfs at their builder-chosen GPAs (base and relocated),
each ending at or before RAM end and clear of the RESERVED
entry. Encoding capacity: the count byte precedes the setup copy
window and the table follows it; three entries end at `0x030C`
with a zero tail, and the page holds 168 entries at this stride
against a count of 3. `linux_boot.rs`/`vmx.rs` are unchanged; the
audit is pinned by 5 new tests in `linux_boot_payload_tests.rs`.
Gates: `e820` 5 passed, `linux` 119 passed, `cmdline` 14 passed,
`facs` 7 passed; `cargo check` finished for both
`hypervisor-linux-smoke` feature combinations. TESTED only; no
boot is claimed (B10 unchanged).

**Wave-30 field-map consistency audit (`orch2/lane4-linuxboot29`):
pins only, no production change.** The written map derived from
`write_linux_boot_params` plus `populate_linux_boot_params_fields`
was checked field by field against the rules of its in-tree
validator readers (`BzImageHeader::parse` over the setup-header
fields, the population gates, and `validate_linux_cmdline` over
the loaded line): the boot_flag/magic stamps (`0xaa55`, `HdrS`)
satisfy parse; the copied version/`kernel_alignment`/`payload`
range/`pref_address` satisfy the parse rules at every protocol the
population helper accepts; the stamped `init_size` preserves the
parsed pair under the parse overflow rule; the ramdisk pair is
nonzero together or both zero; `cmdline_size` carries the exact
validated loaded length including the NUL (never the refused zero
shape, and overwriting the file capacity placeholder). The e820
map ends exactly at the `GuestMemory` RAM end (128 MiB mirror in
both owners). No handover or e820-table pointer field is named in
`linux_boot.rs` or `vmx.rs`. Two divergences are documented in the
body words and pinned as intentional, not fixed: the written
`code32_start` is the relocated kernel GPA (parse range-checks the
file value and the entry is the kernel GPA regardless), and
protocols below `0x020a` pass parse/`validate_linux_payload` but
the population helper refuses typed before any byte is written, so
no half-populated page reaches guest memory. No demonstrated
contradiction (a written value its validator refuses, or a
validator-read field left zero) was found, so `linux_boot.rs` and
`vmx.rs` are unchanged; 5 new tests pin the audit. Gates:
`linux` 132 passed, `cmdline` 16 passed, `boot_params` 17 passed,
`e820` 8 passed, `wave29` 5 passed; `cargo check` finished for
both `hypervisor-linux-smoke` feature combinations. TESTED only;
no boot is claimed (B10 unchanged).

**Wave-31 refusal atomicity and cmdline boundary audit
(`orch2/lane4-linuxboot30`): pins only, no production change.**
Every refusal branch of `populate_linux_boot_params_fields`
(page too small, both protocol floors, empty cmdline, cmdline
GPA and size past `u32::MAX`, initramfs GPA, empty, and size
past `u32::MAX`) was driven on a patterned non-uniform page and
byte-compared against its pre-call snapshot: all nine branches
leave every byte unchanged, and a valid call on a refused page
still publishes. The `BzImageHeader::parse` payload-range
branches (zero offset, zero length, range overflow, beyond
image) and the `linux_guest_cmdline` branches (window, NUL
termination, interior NUL, UTF-8) likewise leave the setup
bytes unchanged. Source order pins the composition: the vmx
builder runs payload validation, parse, cmdline selection, and
layout validation before its first guest load, writes the
boot-params page last, and the writer loads that page exactly
once after the population helper, so a population refusal
discards the local page. The cmdline window grid at limit
minus one, exact limit, and limit plus one (limit is the
4096-byte window including the terminating NUL, the same bound
as the vmx one-page validator) accepts 4095 and 4096 with
`cmdline_size` stamped at exactly that length including the
NUL, and refuses 4097 with no partial stamp; interior NUL
refuses at both accepted lengths. No refusal branch was
demonstrated to write before refusing, so `linux_boot.rs` and
`vmx.rs` are unchanged; 4 new tests pin the audit. Gates:
`linux` 136 passed, `cmdline` 18 passed, `boot_params` 19
passed, `wave30` 6 passed; `cargo check` finished for both
`hypervisor-linux-smoke` feature combinations. TESTED only;
no boot is claimed (B10 unchanged).

## Host verification added this lane (Wave-6)

Production code unchanged. Tests only:

- `kernel/tests/r01a-host/src/guest_control/` (new shim) +
  `guest_control_vocab_tests.rs` (new, 7 tests): flag admission
  (unknown bits / RESPONSE+EVENT), per-kind flag rules, closed
  `MessageType` (1–14) and `Role` (1–2) vocabularies, the feature
  dependency matrix, `validate_feature_set` version gating,
  `VersionRange` ordering/major rules, and each `HelloPayload`
  rejection field. Mounting `state.rs` also runs its 63 in-file
  tests and `wire.rs`'s 20 in-file tests in the host harness for
  the first time (they previously only ran via the kernel target's
  own test cfg, which the host cannot build).
- `linux_boot_payload_tests.rs` (+6 tests): protocol boundary
  exactly `0x0200`, `protected_offset == len` rejection vs.
  one-sector acceptance, header-at-minimum-size, initramfs
  magic/trailer vocabulary incl. gzip rejection, and the two
  characterization pins from B2 (validator/parse separation, mock
  bypass).

Gate command (run from `/tmp`; the repo `.cargo/config.toml`
build-std breaks host builds by CWD — see
`tools/run-r01a-host.sh:9-16`):

```text
cd /tmp && CARGO_BUILD_JOBS=3 \
  CARGO_TARGET_DIR=/home/leonardo/veridian-os/target \
  RUST_MIN_STACK=67108864 \
  cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml linux
  → 25 passed (19 baseline + 6 new)
… cargo test … guest_control
  → 90 passed (83 production in-file + 7 new vocabulary)
```

Full suite (same invocation without the filter, `-- --test-threads=1`):
1157 unit tests — 1138 passed, 19 ignored, 0 failed; 19 doctests
passed. Baseline at `4531a4be9` was 1061 unit tests (19 of them
Linux-filtered); this lane adds 96 (83 production guest-control
in-file + 7 vocabulary + 6 payload boundary) with no production
code change.

**Wave-4 follow-up (B9, branch `orch2/lane4-linuxboot2`):** production
marker change (see B9 disposition) plus 8 host tests (5 payload +
3 vocabulary). Gates, run from `/tmp` with
`CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`:

```text
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml linux
  → 33 passed (25 baseline + 8 new)
RUST_MIN_STACK=67108864 cargo test … -- --test-threads=1
  → 1215 passed, 19 ignored (integrated baseline 1207 + 8 new);
    19 doctests passed
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke
  → Finished (no init-marker warnings)
```

No Linux boot was attempted (B10: no QEMU binary); B9 is fixed at
source level only.

**Lane 4 follow-up (B1, branch `orch2/lane4-linuxboot3`):** payload
selection single-sourced in `linux_boot.rs` (see B1 disposition) plus
9 host tests (resolution matrix + caps + single-source pins). Gates,
run from `/tmp` for host tests with
`CARGO_BUILD_JOBS=3 CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`:

```text
cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml linux
  → 42 passed (33 baseline + 9 new)
RUST_MIN_STACK=67108864 cargo test … -- --test-threads=1
  → 1319 passed, 19 ignored (integrated baseline 1310 + 9 new);
    19 doctests passed
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke,linux-guest-embedded-payload
  (no VERIDIAN_LINUX_* env vars)
  → Finished; build script copied the default repo payload
    (bzImage 10,342,208 bytes, initramfs 817,664 bytes)
cargo check … (same features, VERIDIAN_LINUX_INITRAMFS unset)
  → FAILS (exit 101): "VERIDIAN_LINUX_INITRAMFS must be set together
    with the other Linux payload env var; … or unset both to use the
    default payload at …/kernel/payloads/linux/bzImage and …"
cargo check … (same features, bzImage one byte over the 48 MiB cap)
  → FAILS (exit 101): "bzImage protected-mode payload is 50331649
    bytes, exceeding the 50331648-byte maximum …"
cargo check -p veridian-kernel --target x86_64-unknown-none \
  --features hypervisor-linux-smoke
  → Finished (feature-off regression: no payload embedded)
```

No Linux boot was attempted (B10: no QEMU binary); B1 is fixed at
source/build level only.

## Suggested unblock order

1. **VMX parity with SVM:** resume on HLT with timer injection
   (interrupt-window or entry-intr-info), or stop claiming VMX
   parity. Until then VMX `InitReached` is unreachable in
   principle whenever the kernel idles before `/init`.
2. **Exit budget:** selective IO exiting (UART window) and/or a
   budget sized from a measured boot, with the count reported.
   100k unconditional exits is a guess that early boot likely
   burns.
3. **One payload validator (closed at source, Wave-7):**
   `linux_boot.rs` is the single vocabulary consumed by `build.rs`
   (selection, size caps, and now the shared `BzImageHeader::parse`
   for protocol/`code32_start`/`kernel_alignment` parity) and the
   KVM script; `/init` presence is enforced by the strict newc
   parser in `linux_boot.rs` (Wave-5). Payload-range/`init_size`
   bounds and entry alignment (fail-closed at the fixed GPA in
   Wave-8, by relocation to `align_up(base, kernel_alignment)` in
   Wave-9, refusing only past guest RAM end) are enforced by the
   shared parse/validate vocabulary (Wave-8/9, B3 parse/entry
   slice); boot-params population remains under B3, runtime proof
   under B10.
4. **Machine description:** minimal ACPI RSDP (or DT) in the zero
   page, and an MMIO window for LAPIC/HPET in EPT/NPT, or a
   documented kernel config that needs neither.
5. **Marker alignment (done at source level, Wave-4):** the UART
   detectors now accept both the kernel line and the phase-doc init
   string through the single `linux_boot.rs` vocabulary
   (`LINUX_INIT_MARKERS`), host-pinned; `InitReached` means one thing
   on both backends (see B9 disposition). Runtime proof awaits the
   campaign in item 7.
6. **Lifecycle:** a driver-domain owner that starts/stops the
   guest (wire `StartComponent` → `launch_linux_guest_smoke`),
   handles guest poweroff/reboot, and forwards console input.
7. **Campaign:** with QEMU present, run the NRIPS-gated KVM
   script against the repo payload and record the
   `LinuxGuestSmokeReport` verbatim before claiming any boot.

## Wave-32 note: load ranges versus E820 classification

Whole-body audit of `build_prepared_linux_guest` load sites, the
`GuestMemory` region table, `validate_linux_layout` pairwise
overlap validation, and the E820 writer in
`write_linux_boot_params`. Every builder load lies wholly inside
one written E820 entry: the boot-params page, the cmdline (at most
one page), and the seven ACPI tables (RSDP through FACS, chain end
0xE022C) lie in the RESERVED entry [0x90000, 0x100000) by body
intent, while the protected kernel payload, its runtime span, and
the initramfs lie in the high RAM entry [0x100000, 128 MiB). The
validated-only stack page lies in the low RAM entry. No load
straddles the 0x90000 or 0x100000 boundary, no two ranges overlap,
and production code is unchanged (pins only in
`linux_boot_payload_tests.rs`, wave32 tests). Guest consumption of
the map stays unobserved (B10).

## Wave-33 note: ACPI checksum stamp audit

Whole-body audit of the seven ACPI builders in `linux_boot.rs`
(loaded by `vmx.rs` `build_prepared_linux_guest`; the load sites
carry no checksum computation). Every builder leaves its adjuster
byte zero, sums the covered bytes, and stores 0 minus that sum:
RSDP byte 8 over the first 20 bytes (solved value 217) and byte
0x20 over all 36 bytes (77), RSDT byte 9 (214), FADT byte 9 (100,
solved after stamping FIRMWARE_CTRL at offset 36 and DSDT at offset 40),
MADT byte 9 (195), XSDT byte 9 (200), DSDT byte 9 (211), and FACS
byte 9 (105), where offset 9 is byte 1 of Hardware Signature
rather than a dedicated checksum field. Host mirrors rebuilt from
the writer constants and offsets equal the builder bytes, every
covered sum is 0 mod 256, and patching FIRMWARE_CTRL without
re-solving breaks the FADT sum by exactly the GPA byte sum (24).
No defect demonstrated and production code is unchanged (pins only
in `linux_boot_payload_tests.rs`, wave33 tests). Guest consumption
of the tables stays unobserved (B10).

## Wave-34 note: prepared-guest inventory parity (SVM vs VMX)

Whole-body audit of both launch paths (`vmx.rs`
`launch_linux_guest_smoke` and `build_prepared_linux_guest`;
`svm.rs` `launch_linux_guest_smoke`, `SvmLinuxGuest::new`, and
`prepare_vmcb_linux_guest`). The VMX launcher calls the shared
builder directly; the SVM guest constructor reaches the same
builder through `prepare_real_linux_guest_for_backend` (errors
wrapped as `SvmError::LinuxPrep`), and VMCB preparation only
programs the VMCB over the prepared memory (no loads). All five
inventory items are therefore present on both backends through
the one builder, in this order: payload validation and header
parse, cmdline selection, kernel and initramfs GPA choice, layout
gate, kernel load, cmdline load, the seven ACPI loads (RSDP,
RSDT, FADT, MADT, XSDT, DSDT, FACS), the initramfs load, then the
boot-params write (which stamps the E820 table into the page
before loading it). The builder comment that the SVM path
inherits the loads through the shared preparation matches the
bodies; no builder is skipped on the SVM path, so no production
fix is demonstrated and production code is unchanged (pins only
in `linux_boot_payload_tests.rs`, wave34 tests). Documented
divergences around the preparation stay as pinned: synthetic
caps in the backend entry point (wave-28) and the per-backend
launcher gates (wave-27). Guest consumption of the prepared
bytes stays unobserved (B10).

## Wave-35 note: initramfs GPA selection rule

Whole-body audit of the selector (linux_boot.rs
linux_guest_initramfs_load_gpa), the VMX layout validator
(vmx.rs validate_linux_layout with validate_guest_range and
validate_no_overlap), and the initramfs load site in
build_prepared_linux_guest. The rule: refuse an empty initramfs;
take the kernel runtime span end (kernel GPA plus the larger of
protected-mode bytes and init_size, checked arithmetic); round
that end up to the next 1 MiB boundary, with an exact boundary
unchanged; take the maximum of the rounded value and the fixed
floor GPA 0x0400_0000; refuse typed when the chosen GPA plus the
initramfs length exceeds the 128 MiB guest RAM end, with an end
exactly at RAM end fitting. No selector-versus-validator
contradiction was demonstrated: the span the selector clears is
at least the protected-bytes kernel range the validator checks,
every low fixed range the validator checks the initramfs against
(boot params, cmdline, stack page, seven ACPI tables in the BIOS
window) ends at or below 0x0010_0000 while the chosen GPA is at
or above the 0x0400_0000 floor, and both sides use checked end
arithmetic against the same RAM end. Production code is unchanged
(pins only in linux_boot_payload_tests.rs, wave35 tests). The new
pins cover the floor and alignment boundaries: span end just
below the floor, exactly at the floor (touching), one byte past
the floor, exactly on a 1 MiB boundary past the floor, and one
byte past that boundary; exact-fit lengths at the floor and past
the span ending exactly at RAM end, with one-byte-over and
wrapping lengths refusing typed; alignment, floor, and RAM-end
bounds on every chosen GPA; disjointness of every chosen range
from every fixed validator range; and builder source order, where
the single selector call (propagated through transpose) and the
layout gate both precede the first load, so an oversize refusal
returns before any partial load. Gates (host, from /tmp with the
shared target dir): filtered wave35 3 passed, initramfs 27
passed, wave34 5 passed, linux 148 passed; cargo check finished
for both hypervisor-linux-smoke and
hypervisor-linux-smoke,linux-guest-embedded-payload feature
combos. Ceiling TESTED (host pins only); no guest boot was
attempted and guest consumption stays unobserved (B10).

## Wave-36 note: boot-params setup-header interplay

Whole-body audit of the builder threading
(vmx.rs build_prepared_linux_guest into write_linux_boot_params
and the shared populate_linux_boot_params_fields), the layout
validator (vmx.rs validate_linux_layout), and the protocol
constants and header vocabulary in linux_boot.rs. The stamps
agree with their validators on every mock fixture driven: the
ramdisk_image and ramdisk_size words stamp the selector GPA
(linux_guest_initramfs_load_gpa) and the real initramfs length,
including past the floor when a relocated kernel span passes it,
and stamp both zero when the payload carries no initramfs (the
mock payload shape), overwriting any file ramdisk words the
verbatim setup copy carried (parse reads no ramdisk field at
all); cmd_line_ptr and cmdline_size stamp the cmdline load GPA
and the selected fallback length (86 bytes including the NUL,
the vmx LINUX_CMDLINE literal) regardless of the file
cmdline_size capacity parse reads unvalidated, and a nonzero
file cmd_line_ptr still refuses typed before the writer;
setup_sects and kernel_alignment copy the file values verbatim
(zero sects byte included, re-derived through the same default
rule parse applies, naming the protected-mode offset the
builder slices at), with code32_start stamping the relocated
kernel GPA (align-up of the base by the header alignment), not
the file-relative value parse range-checks. No stamp was shown
contradicting its validator or the linux_boot.rs protocol
constants, so production code is unchanged (pins only in
linux_boot_payload_tests.rs, wave36 tests).

Fields the builder stamps that validate_linux_layout does not
check, named and pinned as-is: type_of_loader (0xff), the
loadflags bit-7 stamp over the file byte, heap_end_ptr (0xe000),
the setup_sects byte and kernel_alignment word copies, the
protocol, payload_offset, payload_length, and pref_address copy
words, init_size (stamped from the header while the validator
kernel range covers protected bytes only; the selector span,
not the validator, clears a larger init_size footprint),
ramdisk_image, ramdisk_size, cmd_line_ptr, and cmdline_size
(gated by the population helper, not the layout validator),
code32_start (stamped with a truncating cast the composed path
keeps lossless only because the validator refused a kernel GPA
past the 32-bit field first), and the e820 entry count and
table. Gates (host, from /tmp with the shared target dir):
filtered wave36 5 passed, linux 153 passed, boot_params 20
passed, wave35 9 passed; cargo check finished for both
hypervisor-linux-smoke and
hypervisor-linux-smoke,linux-guest-embedded-payload feature
combos. Ceiling TESTED (host pins only); no guest boot was
attempted and guest consumption stays unobserved (B10).

Wave-37 SVM parity note: the SVM launch path stamps nothing of
its own. SvmLinuxGuest::new calls the shared backend preparation,
which hands the real payload to the one builder body; that body
loads the kernel and cmdline, stamps ramdisk_image, ramdisk_size,
cmd_line_ptr, cmdline_size, and init_size through the shared
population helper inside the single boot-params write, and records
the fixed GPAs (boot params 0x0009_0000, cmdline 0x0009_8000,
stack top 0x0008_0000) in the layout both backends consume. SVM
defines none of those GPA constants and reads no EPTP or ACPI
layout field. Entry state matches on the boot-protocol fields:
ESI and EDI both carry the boot params GPA (VMX stub movs, SVM
zeroed frame RSI and RDI), RAX zero, RFLAGS 0x2, RIP at
code32_entry, RSP at stack_top_gpa, and identical flat segment
selectors, attribs, and limits. Pinned as-is: the SVM IDTR limit
0x03ff against the VMCS limit 0, the SVM null LDTR against the
VMCS unusable LDTR rights, and the VMX-only mock prepare entry.
No stamp differs between backends, so production code is
unchanged (pins only, wave37 tests). Gates (host, from /tmp with
the shared target dir): filtered wave37 4 passed, the
linux_boot_payload_tests module 150 passed; cargo check finished
for both hypervisor-linux-smoke feature combos. Ceiling TESTED
(host pins only); no guest boot was attempted (QEMU absent, B10).


Wave-38 IDTR and LDTR reachability note: wave37 pinned the SVM
IDTR limit 0x03ff against the VMCS limit 0 and the SVM null LDTR
against the VMCS unusable LDTR rights as-is. The wave38 census of
every IDTR, LDTR, and GDTR write per backend shows the Linux
entry writes are SVM system_null GDTR and LDTR with IDTR limit
0x03ff at base 0 (set_guest_segments_protected_flat32) against
VMCS GDTR and IDTR limit 0 at base 0 with LDTR selector 0, limit
0, and unusable rights at base 0
(configure_vmcs_linux_guest_state); the minimal-flat, real-mode,
and VMX smoke setters are non-Linux shapes pinned for
completeness. Neither literal can reach guest code before the
guest installs its own tables. RFLAGS IF starts clear on both
entries (SVM reserved bit 0x2, VMCS literal 0x2), VMX writes
VM_ENTRY_INTR_INFO 0 exactly once with a zero exception bitmap,
SVM zeroes the VMCB and sets INT_CTL 0 with its sole EVENTINJ
write gated in the HLT handler on the guest IF bit, PIC unmask,
and PIT programming, VMX pin-based controls request desired 0
with no external-interrupt or NMI exiting bit named, VMX
secondary controls request EPT plus unrestricted guest only,
and SVM basic intercepts arm no exception or interrupt-window
intercept. Paging is off at entry on both backends, so first
guest instructions run flat without consulting the descriptor
registers. Both wave37 literals are benign-dead, no
guest-visible divergence is demonstrated, and production code
is unchanged (pins only, wave38 tests). A hypothetical event
delivered in the pre-install window would fetch an SVM gate
from base 0 within limit 0x03ff where VMCS limit 0 admits no
gate, but no entry-path body arms such an event. Ceiling TESTED
(host pins only); no guest boot was attempted (QEMU absent).

Wave-39 GDTR and code32_start note: wave38 left GDTR inside
the shared descriptor slices, pinned only as part of the IDTR
and LDTR census. The GDTR census per backend shows the
opposite shape from IDTR and LDTR: identical on both Linux
entries. SVM flat32 stamps GDTR from the shared system_null
segment (selector 0, attrib 0, limit 0, base 0; VMCB save
offset 0x460), and VMX stamps GDTR limit 0 and base 0 as
literal vmwrites with linux labels (fields 0x4810 and 0x6816).
Base 0 with limit 0 admits no usable GDT on either backend,
and first guest instructions run on the cached flat segment
state, so no GDT fetch occurs before guest code installs its
own table. GDTR is therefore identical-dead: no backend
divergence exists to reconcile, unlike the wave37 IDTR limit
and LDTR usability literals. Census completeness pins the
non-Linux shapes as-is: SVM has exactly three GDTR writes
(minimal_flat null, flat32 system_null, real_mode dedicated
gdtr segment at limit 0xffff base 0, the last callerless),
VMX has exactly two guest GDTR limit writes and two guest
GDTR base writes (smoke 0xffff, linux 0), and the single host
GDTR base write fed by sgdt stays outside the Linux
guest-state body. On the five wave36 mock fixtures, the
code32_start align-up oracle now agrees three ways: the
selector called directly, a division-based align-up, and a
hardcoded GPA literal per row (0x0100_0000 on four rows,
0x0200_0000 on the 32 MiB alignment row), with align-up
minimality against the fixed base, entry-gate acceptance,
runtime-span fit inside guest RAM, the parsed header keeping
the file code32_start word, and the page stamp overwriting
it losslessly at the relocated GPA. Production code is
unchanged (pins only, wave39 tests). Gates (host, from /tmp
with the shared target dir): filtered wave39 2 passed,
wave38 3 passed, the linux_boot_payload_tests module 155
passed; cargo check finished for hypervisor-linux-smoke.
Ceiling TESTED (host pins only); no guest boot was attempted
(QEMU absent).

Wave-40 E820 boundary note: wave26 and wave30 pinned exact RAM
coverage and reserved containment in general form. This pass pins
the literal boundaries on the mock fixture. The entry count byte
is the literal 3, the decoded entries are RAM type 1 over
[0, 0x90000), RESERVED type 2 over [0x90000, 0x100000), and RAM
type 1 over [0x100000, 0x8000000); the source census counts one
E820 builder array in vmx.rs write_linux_boot_params (two RAM
uses and one RESERVED use inside it) and no E820 builder in
linux_boot.rs, which owns only the RAM-size mirror. The last
entry end is exactly 0x0800_0000, which fits the validator bound
(GuestMemory contains_range checked end at or below total_size,
mirrored by the linux_boot RAM-end gates), while one byte past
refuses under that bound and through the real kernel-span gate
with the typed RAM-end error; a wrapping end also refuses
through the checked add. The reserved entry [0x90000, 0x100000)
contains the boot-params page at its start GPA 0x90000 and the
cmdline at GPA 0x98000 (bytes and full page), with the byte
before the reserved start and the byte at the reserved end
pinned as RAM on both sides. No builder or validator
disagreement was demonstrated, so production code is unchanged
(pins only, wave40 tests). Gates (host, from /tmp with the
shared target dir): filtered wave40 3 passed, wave39 4 passed,
e820 12 passed, the linux_boot_payload_tests module 158 passed;
cargo check finished for hypervisor-linux-smoke. Ceiling TESTED
(host pins only); no guest boot was attempted (QEMU absent).
