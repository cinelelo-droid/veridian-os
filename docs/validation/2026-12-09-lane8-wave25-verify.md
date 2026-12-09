# Lane 8 adversarial verify, wave 25 (base 8d7163eff, TESTED only)

Fresh verification of the wave-25 merges. Tests and docs only; no
production change. QEMU absent on host: nothing here claims BOOTED or
INTERACTIVELY VALIDATED. Evidence ceiling is TESTED.

Gates: lane8_wave25 filter 9 pass; lane8_ filter 246 pass
(host cargo from /tmp, CARGO_BUILD_JOBS=3, shared target dir).

## 1. destroy_cspace mapped-frame fix (Lane 3 prod24, d08ebe238)

Lock scope PASS. destroy_cspace takes CAP_SPACE once at entry
(space.rs:1514) and never drops the guard; the mapped refusal
(space.rs:1596-1606) runs after Phase 2 slot clearing and before
Phase 3 frees, under the same guard. Both add_mapping sites
(syscall/mod.rs:847 SYS_FRAME_MAP, :3007 SYS_VSPACE_MAP_FRAME) run
inside with_frame_mut, which locks CAP_SPACE (space.rs:1380). No
mapping can be added between candidate harvest and free. CDT is
taken once in Phase 2 and is not used by the mapping doors.

Partial overlap LOW (defense-in-depth, not demonstrated reachable).
untyped_has_mapped_frame (space.rs:1725-1742) requires strict
containment: phys >= base and phys + flen <= base + len. A frame
starting inside a candidate range and extending past its end misses
the refusal (mirror-demonstrated in the pin). Reachability is
blocked upstream: UntypedMemory::retype places children at
base + aligned watermark and refuses end past the parent size
(untyped.rs retype), and parent untypeds are disjoint, so every
retyped frame is contained-or-disjoint. A straddle needs overlapping
untypeds from outside retype. Recommend an overlap-form predicate
as future hardening; not fixed here (tests/docs lane).

IoMem PASS. Retype refuses IoMem in usable RAM and Frame outside
RAM (space.rs:705-713). SYS_VSPACE_MAP_FRAME is the IoMem door.
The untyped scan iterates all frame objects, so a contained mapped
IoMem frame in a candidate device untyped refuses correctly. An
IoMem-only candidate is never freed: destroy contains zero
CapType::IoMem tokens, the refusal arm is "_ => false" and the free
arm falls through without clearing the slot. Safe (leak-shaped, no
bypass). No false positive from IoMem: ranges are disjoint by the
RAM/non-RAM split.

Over-broad refusal LOW-MED (liveness). The mapped check never
consults object_referenced, while both free arms skip
still-referenced objects (space.rs:1628, 1652). A mapped frame or
untyped still referenced from another cspace refuses a destroy
that would have freed nothing, after Phase 2 already cleared the
slots and revoked CDT nodes (mirrors the documented post-clear TCB
preflight at space.rs:1579-1589). Objects and root survive; the
caller's caps do not. No memory-safety impact.

Stale/sparse ids PASS. frames is a fixed array
"[Option<FrameObject>; MAX_REGISTRY_FRAMES]" (space.rs:59,179);
ids are 1-based first-fit (alloc_object, space.rs:194-202) and
get_object guards id 0. frame_has_live_mappings uses the same
(id - 1) indexing with .get() bounds check and unwrap_or(false);
holes and stale ids read as unmapped and the free arm skips a
missing extent. Destroy candidates exclude object_ref 0
(space.rs:1569), so the unchecked subtraction cannot underflow on
any destroy-reachable path.

## 2. Submit sanitize census (Lane 1 shell23, ef584195b)

PASS with one latent note. In execute_command (init/src/main.rs),
the echo payload (:4933) and Unknown-command loop (:5094) emit via
shell_write_display_byte (printable pass, else '?'). Help arm
writes eight literal blocks and reads no stored bytes; HELP_LS and
HELP_CAT are plain byte literals. The ls/cat arms still emit raw
bytes through shell_write_char(shell_shmem, chunk[i]) closures
(:5061, :5077), but their only guest callers pass literals:
write_conditional with b"ls"/b"cat" and write_error with an empty
path argument (b""). No stored-line byte reaches a raw emitter on
the submit path today. Latent LOW: write_error embeds a caller
path verbatim (shell_filecmds.rs emit(path)) and write_ls_entry /
run_cat stream name and file bytes verbatim; neither is wired into
guest submit (conditional stub). Wiring them through the raw
closure unchanged would reintroduce raw-control emission.

## 3. Downward name_len alias census recount (Lane 2 vfs23)

PASS, independent recount. MockFsNode.name_len production writers
in fs_mock.rs (before the test module at :1091) are exactly five:
Default init 0 (:172), make_root = 1 (:202), make_dir
(name.len(), :227), make_file (name.len(), :252), rename
(new_name.len(), :928, bytes copied before the store). Whole-file
".name_len = " stores: 9 = 4 production stores + 5 test-only
corruption stores. server.rs has 3 stores, all inside its test
module, zero in production. Stores on VfsDirEntry (ipc/walk/client)
and the block-transport entry are different fields. Lane 2 census
confirmed exactly; no new writer found.

## 4. boot_params spot-check (Lane 4 linuxboot24, d41d753f2)

PASS, independently recomputed from builder text and real APIs.
e820 count: BOOT_PARAMS_E820_ENTRIES_OFF parses to 0x01e8
(vmx.rs:297); the writer stores e820.len() and the literal carries
3 entries, so the stamped count is 3 at offset 488. cmdline_size:
BZ_CMDLINE_SIZE_OFF is 0x0238 (linux_boot.rs:43, cross-checked
against the exported constant); populate stamps fields.cmdline_len
(linux_boot.rs:670), the layout derives it from the selected
cmdline (vmx.rs:1683), and the LINUX_CMDLINE literal recounts to
86 bytes including the terminating NUL. Initrd max: recomputed as
LINUX_GUEST_RAM_END minus the 1-byte-probe initramfs GPA (the
production derivation at linux_boot.rs:2232-2237); for the mock
header that is 0x4000000, and the real builder accepts exactly
that length at the probe GPA while refusing max+1. RAM_END
cross-checked at 128 MiB.

Pins: kernel/tests/r01a-host/src/lane8_wave25_pins.rs (9 tests,
registered in lib.rs). No production code changed.
