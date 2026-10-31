//! Lane `w25-mount-fs`: host pins for the guest's FIRST real
//! filesystem mount proven end to end, evidence carried
//! verbatim in
//! `kernel/logs/w25-mount-fs/carrier-release.host-smp1-m768.log`.
//!
//! Prior lanes proved the virtio-blk backing persists bytes
//! (w22-blk-persist's img delta, w24-blk-verify, w25's own
//! persona write window); this lane's delta is what none of
//! them measured: the guest's VFS. The authored disk.img
//! carries a REAL filesystem -- an MBR type-0x83 partition at
//! LBA 128 holding a hand-built ext2-layout fs (960 x 1KiB
//! blocks, rev 1, FILETYPE) that the guest kernel mounts via
//! `mount("/dev/vda1","/mnt","ext4",MS_RDONLY)` -- the 7.1.13
//! build's .config carries CONFIG_EXT4_FS=y and registers no
//! ext2/romfs driver, so the ext4 driver reading the ext2
//! on-disk layout IS the smallest honest real fs mount (the
//! sidecar carries the .config lines verbatim). The persona
//! then open(2)/read(2)s /mnt/hello.txt (4096B), fstat(2)s it
//! (size + allocated blocks), getdents64(2)s the mount root
//! (real dirent enumeration, hello.txt + w25dir named), reads
//! the nested /mnt/w25dir/inner.bin (2048B), byte-exact
//! compares BOTH payloads against the pack-time pattern it
//! re-derives in-guest (never a quoted constant), umount2(2)s
//! /mnt, and proves the detachment with a post-mount re-open
//! that MUST land ENOENT -- a faked mount could not produce
//! that negative leg.
//!
//! Census is run-measured: every `w25mf` stage mark carries
//! its own numbers off the wire (`rc=`, `fd=`, `n=`, `size=`,
//! the sysfs partition record `p1 start=/size=`), the
//! `W25MntMarks` ledger parses the same wire the reader sees
//! (u64::MAX = the stage never emitted -- a stubbed leg cannot
//! pass), and the leg-side proofs are measured on the live W11
//! backing + the REQ_IN ledger: `part` re-reads the MBR entry
//! verbatim (0x83/LBA 128/1920 sectors), `sbm` the 0xEF53
//! magic at the fs superblock, `fsec` the partition-window
//! REQ_IN sector count.
//!
//! Scope: persona + pack + leg census arms + evidence + pins +
//! docs + bookkeeping. ZERO kernel/src bytes; vmm_smoke is
//! declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-mount-init.c";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-mount-initramfs.sh";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MOUNT_FS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-mount-fs.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-mount-fs/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the fs-window constant, the wire-value
    /// parser + store helper, the `W25MntMarks` stage ledger
    /// with its u64::MAX sentinel init, the single `line()`
    /// fold called from BOTH UART scan sites (the THR-line arm
    /// and the tail-flush mirror), the `fsec` REQ_IN window
    /// counter on the shared blk census, and the `w25mf done`
    /// census print naming every field.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W25MF_FS_LBA: u64 = 128",
            "fn w25mf_u64(line: &str, key: &str) -> Option<u64>",
            "fn w25mf_take(line: &str, key: &str, out: &mut u64)",
            "struct W25MntMarks",
            "impl W25MntMarks",
            "let mut w25mf = W25MntMarks::new()",
            "w25mf done: mnt=",
            "fsec: u64",
            "cen.fsec += u64::from(c.bytes) / 512",
            "if c.sector >= W25MF_FS_LBA",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The ledger's stage arms exist once each inside
        // `line()`; the line fold itself is called from BOTH
        // uart scan sites (the exit-loop arm and the
        // tail-flush mirror) -- the paired-site convention the
        // w25 census lanes hold.
        assert_eq!(
            leg.matches("w25mf.line(uart.line(").count(),
            2,
            "w25mf.line() must fold at both uart scan sites"
        );
        for stage in [
            "contains(\"w25mf pwait \")",
            "contains(\"w25mf p1 \")",
            "contains(\"w25mf mnt \")",
            "contains(\"w25mf mtab \")",
            "contains(\"w25mf opn \")",
            "contains(\"w25mf rd \")",
            "contains(\"w25mf stt \")",
            "contains(\"w25mf den \")",
            "contains(\"w25mf r2 \")",
            "contains(\"w25mf cmp \")",
            "contains(\"w25mf umn \")",
            "contains(\"w25mf post \")",
            "contains(\"w25mf done \")",
        ] {
            assert_eq!(
                leg.matches(stage).count(),
                1,
                "{stage} must live exactly once inside W25MntMarks::line"
            );
        }
        // The sentinel discipline: every stage field inits to
        // u64::MAX so a stage that never emitted can never read
        // as a passing zero.
        assert!(
            leg.matches("u64::MAX").count() > 20,
            "the ledger's sentinel init must be intact"
        );
    }

    /// The persona carries the chain the evidence flows
    /// through: devtmpfs/sysfs hush -> /dev/vda1
    /// partition-scan wait -> the kernel's own sysfs partition
    /// record -> mount("/dev/vda1","/mnt","ext4",MS_RDONLY) ->
    /// /proc/mounts verdict -> open/read/fstat hello.txt ->
    /// getdents64 the mount root -> nested read of
    /// w25dir/inner.bin -> byte-exact pattern compare ->
    /// umount2 -> ENOENT negative leg -> park.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_mount(\"/dev/vda1\", \"/mnt\", \"ext4\"",
            "W25_MS_RDONLY 1",
            "w25_umount2(\"/mnt\", 0)",
            "w25_fstat((int)fd, &st)",
            "w25_getdents64((int)dfd",
            "W25_O_DIRECTORY 00200000",
            "\"/mnt/hello.txt\"",
            "\"/mnt/w25dir/inner.bin\"",
            "\"/sys/block/vda/vda1/start\"",
            "\"/proc/mounts\"",
            "\"/dev/vda1 /mnt ext4 ro\"",
            "W25MF_HELLO_TAG \"W25MFH01\"",
            "W25MF_INNER_TAG \"W25MFI01\"",
            "mf_pattern_eq",
            "w25mx mounts=",
            "w25mf ",
            "done ok=",
        ] {
            assert!(init.contains(needle), "w25-mount-init.c missing {needle}");
        }
        // The lane-local syscalls the shared door does not
        // carry must be defined lane-locally (the shared header
        // is byte-identical-pinned by rev lanes -- never
        // touched).
        for needle in [
            "W25_SYS_fstat      5",
            "W25_SYS_getdents64 217",
            "W25_SYS_umount2    166",
        ] {
            assert!(init.contains(needle), "w25-mount-init.c missing {needle}");
        }
        // The shared door must still carry the lifecycle
        // syscalls the persona uses -- the rev pin on
        // w25-proc-uart.h holds it byte-identical.
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_mount      165",
            "W25_SYS_exit_group 231",
            "W25_SYS_open       2",
            "W25_SYS_read       0",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-mount-init.c",
            "-nostdlib",
            "disk.img",
            "dev/vda1",
            "mnt",
            // the authored image: MBR partition + ext2 builder
            "0x83",
            "0xEF53",
            "W25MFH01",
            "W25MFI01",
            "VERIDIAN-W25-MNTFS",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the partition-scan record, the mount rc, the
    /// /proc/mounts verdict, the real fd, the 4096-byte read,
    /// the fstat size, the getdents64 enumeration naming
    /// hello.txt + w25dir, the nested read, the byte-exact
    /// verdict, the umount rc, and the ENOENT post-leg -- all
    /// verbatim markers on the wire, with the wire order
    /// asserted (a mount cannot precede its partition record;
    /// reads cannot precede the open; umount precedes the
    /// negative leg).
    #[test]
    fn carrier_log_mount_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25mf init pid=",
            "w25mf pwait tries=",
            "w25mf p1 dev=",
            "w25mf mnt rc=0",
            "w25mf mtab hit=1",
            "w25mf opn rc=0 fd=",
            "w25mf rd rc=0 n=4096",
            "w25mf stt rc=0 size=4096",
            "w25mf den rc=0 n=",
            " h=1",
            " w=1",
            "w25mf r2 rc=0 n=2048",
            "w25mf cmp ok=1",
            "w25mf umn rc=0",
            "w25mf post rc=2",
            "w25mf done ok=1",
            "w25mf done: mnt=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // Wire order: every leg is serialized by the persona's
        // own sequence -- partition record before mount, mount
        // before open, reads before the compare, umount before
        // the negative leg, all before the census.
        let p1 = log.find("w25mf p1 dev=").unwrap();
        let mnt = log.find("w25mf mnt rc=").unwrap();
        let mtab = log.find("w25mf mtab hit=").unwrap();
        let opn = log.find("w25mf opn rc=").unwrap();
        let rd = log.find("w25mf rd rc=").unwrap();
        let stt = log.find("w25mf stt rc=").unwrap();
        let den = log.find("w25mf den rc=").unwrap();
        let r2 = log.find("w25mf r2 rc=").unwrap();
        let cmp = log.find("w25mf cmp ok=").unwrap();
        let umn = log.find("w25mf umn rc=").unwrap();
        let post = log.find("w25mf post rc=").unwrap();
        let fin = log.find("w25mf done ok=").unwrap();
        let cen = log.find("w25mf done: mnt=").unwrap();
        assert!(
            p1 < mnt
                && mnt < mtab
                && mtab < opn
                && opn < rd
                && rd < stt
                && stt < den
                && den < r2
                && r2 < cmp
                && cmp < umn
                && umn < post
                && post < fin
                && fin < cen,
            "mount-fs chain wire order wrong"
        );
        // The partition record is the kernel's own sysfs
        // enumeration of the authored MBR entry: dev 253:1,
        // start sector 128, size 1920.
        let p1line = log
            .lines()
            .find(|l| l.contains("w25mf p1 dev="))
            .unwrap_or("");
        assert!(p1line.contains("start=128"), "vda1 must start at LBA 128");
        assert!(p1line.contains("size=1920"), "vda1 must be 1920 sectors");
        // The first8 field is the pack pattern's tag bytes,
        // verbatim off the mounted file.
        let rdline = log
            .lines()
            .find(|l| l.contains("w25mf rd rc="))
            .unwrap_or("");
        assert!(
            rdline.contains("first=5732354d46483031"),
            "hello.txt head must carry the W25MFH01 tag"
        );
        // The negative leg: post-umount the name resolves on
        // the cpio rootfs and MUST fail ENOENT (rc=2) -- a
        // faked mount could not produce that.
        let postline = log
            .lines()
            .find(|l| l.contains("w25mf post rc="))
            .unwrap_or("");
        assert_eq!(field(postline, "rc="), 2, "post must be ENOENT");
        // The RO mount leaves the live backing byte-identical:
        // the teardown img-delta is the w22 precedent's own
        // write-back count over the whole image.
        let delta = log
            .lines()
            .find(|l| l.contains("w22 img delta_sectors="))
            .unwrap_or("");
        assert_eq!(
            field(delta, "delta_sectors="),
            0,
            "the RO mount must leave the backing pristine"
        );
    }

    /// The `w25mf done` census fields parse to the measured
    /// values -- the honest per-stage ledger: mount rc 0, the
    /// real fd, 4096 bytes read, the stat size, five dirent
    /// records with both names seen, the nested read, the
    /// byte-exact verdict, umount rc 0, ENOENT post, the
    /// persona's own fold, the wire line total, the kernel's
    /// partition record, the backing-side proofs, and the
    /// REQ_IN window count > 0.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25mf done: mnt="))
            .unwrap_or("");
        assert_eq!(field(line, "mnt="), 0);
        assert_eq!(field(line, "mtab="), 1);
        assert_eq!(field(line, "opn="), 0);
        assert!(field(line, "fd=") > 0, "the open must return a real fd");
        assert_eq!(field(line, "rd="), 0);
        assert_eq!(field(line, "rdn="), 4096);
        assert_eq!(field(line, "stt="), 0);
        assert_eq!(field(line, "stz="), 4096);
        assert_eq!(field(line, "den="), 0);
        assert_eq!(field(line, "dnn="), 5);
        assert_eq!(field(line, "dh="), 1);
        assert_eq!(field(line, "dw="), 1);
        assert_eq!(field(line, "r2="), 0);
        assert_eq!(field(line, "r2n="), 2048);
        assert_eq!(field(line, "cmp="), 1);
        assert_eq!(field(line, "umn="), 0);
        assert_eq!(field(line, "post="), 2);
        assert_eq!(field(line, "fin="), 1);
        assert_eq!(field(line, "marks="), 14);
        assert!(field(line, "pw=") < 200, "pwait tries must bound");
        assert_eq!(field(line, "p1s="), 128);
        assert_eq!(field(line, "p1z="), 1920);
        assert_eq!(field(line, "img="), 1);
        assert_eq!(field(line, "part="), 1);
        assert_eq!(field(line, "sbm="), 1);
        assert!(
            field(line, "fsec=") > 0,
            "mount traffic must cross the REQ_IN datapath"
        );
        // The raw wire agrees: one mark per stage.
        for stage in [
            "w25mf pwait tries=",
            "w25mf p1 dev=",
            "w25mf mnt rc=",
            "w25mf mtab hit=",
            "w25mf opn rc=",
            "w25mf rd rc=",
            "w25mf stt rc=",
            "w25mf den rc=",
            "w25mf r2 rc=",
            "w25mf cmp ok=",
            "w25mf umn rc=",
            "w25mf post rc=",
            "w25mf done ok=",
        ] {
            assert_eq!(
                find(&log, stage),
                1,
                "exactly one {stage} mark must cross the wire"
            );
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-mount-fs",
            "ext4",
            "getdents64",
            "ENOENT",
            "w25mf done",
            "FIXED",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-mount-fs",
            "RUNNER",
            "VERDICT",
            "run-w3-linux-guest-r2.sh",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END
    /// decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-mount-fs |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_mount_fs\"",
            "\"| w25-mount-fs |\"",
            "pub mod r_w25_mount_fs;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-mount-fs/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_mount_fs.rs",
            INIT_C,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_mount_fs;"));
        assert!(successor_admits("| w25-mount-fs |"));
    }
}
