use super::*;
use veridian_shared::d3_contract::D3_VFS_ATTR;
use core::sync::atomic::{AtomicBool, Ordering};

const SECTORS: usize = 128;
static LOCK: AtomicBool = AtomicBool::new(false);
static mut DISK: [u8; SECTORS * SECTOR] = [0; SECTORS * SECTOR];

fn rd(lba: u32, buf: &mut [u8; SECTOR]) -> Result<(), ()> {
    let o = lba as usize * SECTOR;
    if o + SECTOR > SECTORS * SECTOR { return Err(()); }
    buf.copy_from_slice(unsafe { &(&*(&raw const DISK))[o..o + SECTOR] });
    Ok(())
}
fn wr(lba: u32, buf: &[u8; SECTOR]) -> Result<(), ()> {
    let o = lba as usize * SECTOR;
    if o + SECTOR > SECTORS * SECTOR { return Err(()); }
    unsafe { (&mut *(&raw mut DISK))[o..o + SECTOR].copy_from_slice(buf) };
    Ok(())
}
struct Guard;
impl Drop for Guard { fn drop(&mut self) { LOCK.store(false, Ordering::Release); } }
fn excl(wipe: bool) -> Guard {
    while LOCK.swap(true, Ordering::Acquire) { core::hint::spin_loop(); }
    reboot_domain(wipe);
    Guard
}
/// Novo arranque do dominio sobre o mesmo disco, SEM largar o LOCK:
/// largar o guard a meio de um teste deixava outro teste apagar/escrever
/// o DISK partilhado antes do "segundo boot" (falha intermitente no CI).
fn reboot_domain(wipe: bool) {
    if wipe { unsafe { (&mut *(&raw mut DISK)).fill(0) } }
    // sessoes/fds limpos (remount = novo arranque do dominio)
    unsafe {
        *(&raw mut SESS) = D3SessionTable::new();
        *(&raw mut TFDS) = [[None; D3_VFS_MAX_FDS]; D3_VFS_MAX_SESSIONS];
    }
    install_disk(rd, wr, SECTORS as u32);
}

struct NoDoor;
impl Door for NoDoor {
    fn exchange(&mut self, _: Option<u64>, _: &mut [u64; 16]) -> u64 { 0 }
    fn probe_dead(&mut self, _: u64) -> bool { false }
}

fn req(op: u64, args: &[u64]) -> [u64; 16] {
    let mut out = [0u64; 16];
    out[0] = 7; // tid
    out[2] = 1 + args.len() as u64;
    for (i, a) in args.iter().enumerate() { out[5 + i] = *a; }
    let _ = op;
    out
}
fn name_words(n: &str) -> [u64; 4] {
    let mut b = [0u8; 32];
    b[..n.len()].copy_from_slice(n.as_bytes());
    let mut w = [0u64; 4];
    for i in 0..4 { w[i] = u64::from_le_bytes(b[i * 8..i * 8 + 8].try_into().unwrap()); }
    w
}
fn call(op: u64, args: &[u64]) -> u64 {
    let out = req(op, args);
    dispatch_one(&mut NoDoor, op, &out)
}
fn pull(first: u64, n: usize) -> Vec<u8> {
    assert_eq!(first, D3_OP_CHUNK);
    let mut v = vec![];
    while v.len() < n {
        let w = call(D3_OP_NEXT, &[]);
        v.extend_from_slice(&w.to_le_bytes());
    }
    assert_eq!(call(D3_OP_NEXT, &[]), D3_OP_DONE);
    v.truncate(n);
    v
}
fn write_file(name: &str, text: &[u8]) {
    let nw = name_words(name);
    let fd = call(D3_VFS_CREATE, &nw);
    assert!(fd < 8, "create fd={fd:#x}");
    for chunk in text.chunks(40) {
        let mut d = [0u64; 5];
        for (i, c) in chunk.chunks(8).enumerate() {
            let mut b = [0u8; 8]; b[..c.len()].copy_from_slice(c);
            d[i] = u64::from_le_bytes(b);
        }
        let r = call(D3_VFS_WRITE, &[fd, chunk.len() as u64, d[0], d[1], d[2], d[3], d[4]]);
        assert_eq!(r, d3_vfs_val(D3_OP_ACK, chunk.len() as u64));
    }
    assert_eq!(call(D3_VFS_CLOSE, &[fd]), D3_OP_ACK);
}
fn cat(name: &str, len: usize) -> Vec<u8> {
    let fd = call(D3_VFS_OPEN, &name_words(name));
    assert!(fd < 8, "open {fd:#x}");
    let mut all = vec![];
    while all.len() < len {
        let first = call(D3_VFS_READ, &[fd, 512]);
        let want = (len - all.len()).min(512);
        all.extend(pull(first, want));
    }
    assert_eq!(call(D3_VFS_CLOSE, &[fd]), D3_OP_ACK);
    all
}

#[test]
fn format_then_write_read_remount_delete() {
    let _g = excl(true);
    assert_eq!(mount_or_format(), Ok(true));
    assert_eq!(call(D3_VFS_HELLO, &[]), D3_OP_ACK);
    let text: Vec<u8> = (0..130u32).map(|i| b'a' + (i % 26) as u8).collect();
    write_file("f", &text);
    assert_eq!(cat("f", text.len()), text);
    // LS mostra 1 linha de 48 B: nome, len, tipo
    let first = call(D3_VFS_LS, &[]);
    let rows = pull(first, 48);
    assert_eq!(&rows[..1], b"f");
    assert_eq!(u64::from_le_bytes(rows[32..40].try_into().unwrap()), 130);
    // "segundo boot": novo arranque do dominio sobre o mesmo disco
    reboot_domain(false);
    assert_eq!(mount_or_format(), Ok(false));
    assert_eq!(call(D3_VFS_HELLO, &[]), D3_OP_ACK);
    assert_eq!(cat("f", text.len()), text);
    assert_eq!(call(D3_VFS_DELETE, &name_words("f")), D3_OP_ACK);
    let first = call(D3_VFS_LS, &[]);
    assert_eq!(call(D3_OP_NEXT, &[]), D3_OP_DONE);
    let _ = first;
    assert_eq!(call(D3_VFS_OPEN, &name_words("f")), d3_vfs_err(D3_VFS_ERR_NOT_FOUND));
}

#[test]
fn create_existing_truncates_and_stale_fd_is_bad_handle() {
    let _g = excl(true);
    mount_or_format().unwrap();
    call(D3_VFS_HELLO, &[]);
    write_file("a", b"hello world");
    let fd = call(D3_VFS_OPEN, &name_words("a"));
    assert_eq!(call(D3_VFS_DELETE, &name_words("a")), D3_OP_ACK);
    assert_eq!(call(D3_VFS_READ, &[fd, 8]), d3_vfs_err(D3_VFS_ERR_BAD_HANDLE));
    write_file("b", b"x"); // reutiliza o slot -> geracao nova
    assert_eq!(call(D3_VFS_READ, &[fd, 8]), d3_vfs_err(D3_VFS_ERR_BAD_HANDLE));
    write_file("b", b"yz"); // create sobre existente trunca
    assert_eq!(cat("b", 2), b"yz");
}

#[test]
fn typed_refusals_and_no_attr() {
    let _g = excl(true);
    mount_or_format().unwrap();
    // sem HELLO
    assert_eq!(call(D3_VFS_OPEN, &name_words("a")), d3_vfs_err(D3_VFS_ERR_NO_SESSION));
    call(D3_VFS_HELLO, &[]);
    for i in 0..BLKFS_MAX_FILES { write_file(&format!("f{i}"), b"x"); }
    assert_eq!(call(D3_VFS_CREATE, &name_words("ninth")), d3_vfs_err(D3_VFS_ERR_TOO_MANY_FILES));
    assert_eq!(call(D3_VFS_OPEN, &name_words("nope")), d3_vfs_err(D3_VFS_ERR_NOT_FOUND));
    assert_eq!(call(D3_VFS_DELETE, &name_words("nope")), d3_vfs_err(D3_VFS_ERR_NOT_FOUND));
    assert_eq!(call(D3_VFS_ATTR, &[0, 0, 0, 0, 0, 0]), d3_vfs_err(D3_VFS_ERR_UNKNOWN_OP));
}

#[test]
fn per_file_cap_is_file_too_large() {
    let _g = excl(true);
    mount_or_format().unwrap();
    call(D3_VFS_HELLO, &[]);
    let (_, cap) = geometry().unwrap();
    let fd = call(D3_VFS_CREATE, &name_words("big"));
    // preenche ate a capacidade em passos de 40 B (ultimo parcial)
    let mut done = 0u32;
    while done + 40 <= cap {
        let r = call(D3_VFS_WRITE, &[fd, 40, 1, 1, 1, 1, 1]);
        assert_eq!(r, d3_vfs_val(D3_OP_ACK, 40));
        done += 40;
    }
    let rem = (cap - done) as u64;
    if rem > 0 { assert_eq!(call(D3_VFS_WRITE, &[fd, rem, 1, 1, 1, 1, 1]), d3_vfs_val(D3_OP_ACK, rem)); }
    assert_eq!(call(D3_VFS_WRITE, &[fd, 1, 1, 1, 1, 1, 1]), d3_vfs_err(D3_VFS_ERR_FILE_TOO_LARGE));
}

#[test]
fn corrupt_region_fails_closed() {
    let _g = excl(true);
    mount_or_format().unwrap();
    // Slot A = setores 0-1, slot B = setores 2-3 (tabela de 16 entradas).
    unsafe { (&mut *(&raw mut DISK))[100] ^= 0xFF; (&mut *(&raw mut DISK))[2 * SECTOR + 100] ^= 0xFF; }
    install_disk(rd, wr, SECTORS as u32);
    assert!(matches!(mount_or_format(), Err(FsError::Corrupt(_))));
    assert!(geometry().is_none());
    assert_eq!(call(D3_VFS_HELLO, &[]), D3_OP_ACK);
    assert_eq!(call(D3_VFS_OPEN, &name_words("a")), d3_vfs_err(D3_VFS_ERR_IO));
}

/// L2 2.4: o conjunto de erros tipados que a shell traduz em linhas
/// legiveis (`file not found`, `too many files`, `file too large`).
#[test]
fn l2_2_4_typed_errors_and_recovery() {
    let _g = excl(true);
    mount_or_format().unwrap();
    call(D3_VFS_HELLO, &[]);
    // not found: OPEN / DELETE de nome inexistente.
    assert_eq!(call(D3_VFS_OPEN, &name_words("ghost")), d3_vfs_err(D3_VFS_ERR_NOT_FOUND));
    assert_eq!(call(D3_VFS_DELETE, &name_words("ghost")), d3_vfs_err(D3_VFS_ERR_NOT_FOUND));
    // nome com exatamente 32 bytes e aceite; ida e volta.
    let long32 = "n".repeat(32);
    write_file(&long32, b"ok");
    assert_eq!(cat(&long32, 2), b"ok");
    // too many files: tabela cheia (1 ja usada), depois recupera apos DELETE.
    for i in 0..BLKFS_MAX_FILES - 1 { write_file(&format!("f{i}"), b"x"); }
    assert_eq!(call(D3_VFS_CREATE, &name_words("extra")), d3_vfs_err(D3_VFS_ERR_TOO_MANY_FILES));
    // CREATE de nome existente (truncate) nao precisa de slot novo.
    let fd = call(D3_VFS_CREATE, &name_words("f0"));
    assert!(fd < 8);
    call(D3_VFS_CLOSE, &[fd]);
    assert_eq!(call(D3_VFS_DELETE, &name_words("f1")), D3_OP_ACK);
    write_file("extra", b"now fits");
    assert_eq!(cat("extra", 8), b"now fits");
    // nome com byte nao-nulo depois do NUL => malformed (nunca trunca).
    let mut nw = name_words("a");
    nw[1] = 1;
    assert_eq!(call(D3_VFS_CREATE, &nw), d3_vfs_err(D3_VFS_ERR_MALFORMED));
    assert_eq!(call(D3_VFS_CREATE, &[0, 0, 0, 0]), d3_vfs_err(D3_VFS_ERR_MALFORMED));
}

#[test]
fn l2_2_4_file_too_large_keeps_content_and_session_usable() {
    let _g = excl(true);
    mount_or_format().unwrap();
    call(D3_VFS_HELLO, &[]);
    let (_, cap) = geometry().unwrap();
    write_file("keep", b"hello");
    let fd = call(D3_VFS_OPEN, &name_words("keep"));
    assert!(fd < 8);
    // seek ate perto do fim e escreve para alem da capacidade.
    call(D3_VFS_SEEK, &[fd, D3_VFS_SEEK_END, 0, 0]);
    let mut c = 5u32;
    while c + 40 <= cap { assert_eq!(call(D3_VFS_WRITE, &[fd, 40, 2, 2, 2, 2, 2]), d3_vfs_val(D3_OP_ACK, 40)); c += 40; }
    let rem = (cap - c) as u64;
    if rem > 0 { call(D3_VFS_WRITE, &[fd, rem, 2, 2, 2, 2, 2]); }
    assert_eq!(call(D3_VFS_WRITE, &[fd, 1, 2, 2, 2, 2, 2]), d3_vfs_err(D3_VFS_ERR_FILE_TOO_LARGE));
    // o erro nao envenena a sessao: outro ficheiro continua a funcionar.
    call(D3_VFS_CLOSE, &[fd]);
    write_file("other", b"fine");
    assert_eq!(cat("other", 4), b"fine");
    // o ficheiro ficou exatamente na capacidade (a escrita recusada nao o alterou).
    assert_eq!(fs_get().unwrap().lookup(b"keep").unwrap().len, cap);
}

/// Bytes que um ELF real contem alinhados a 8: DONE, ERR, usize::MAX.
fn aliasing_bytes(len: usize) -> Vec<u8> {
    let words = [D3_OP_DONE, D3_OP_ERR, u64::MAX, u64::MAX - 1, 0, 0x0102_0304_0506_0708];
    words.iter().cycle().flat_map(|w| w.to_le_bytes()).take(len).collect()
}

#[test]
fn tagged_bulk_pull_is_exact_for_words_that_alias_control() {
    let _g = excl(true);
    mount_or_format().unwrap();
    call(D3_VFS_HELLO, &[]);
    for len in [1usize, 7, 48, 511, 1501] {
        let data = aliasing_bytes(len);
        write_file("prog", &data);
        let fd = call(D3_VFS_OPEN, &name_words("prog"));
        assert_eq!(call(D3_VFS_READ_BULK, &[fd, D3_BULK_MAX as u64]), D3_OP_CHUNK);
        let mut got = vec![];
        loop {
            let w = call(D3_OP_NEXT_TAGGED, &[]);
            match veridian_shared::d3_contract::d3_tag_unpack(w) {
                Some((b, n)) => got.extend_from_slice(&b[..n]),
                None => { assert_eq!(w, D3_OP_DONE); break }
            }
        }
        assert_eq!(got, data, "len {len}");
        assert_eq!(call(D3_VFS_CLOSE, &[fd]), D3_OP_ACK);
    }
}

#[test]
fn region_formatted_with_eight_files_keeps_mounting() {
    let _g = excl(true);
    let Ok(mut old) = BlkFs::format(HookDev, 8) else { panic!("format 8") };
    old.create(b"old").unwrap();
    old.write(b"old", 0, b"kept").unwrap();
    drop(old);
    assert_eq!(mount_or_format(), Ok(false));
    assert_eq!(geometry().unwrap().0, 8);
    call(D3_VFS_HELLO, &[]);
    assert_eq!(cat("old", 4), b"kept");
}

#[test]
fn torn_first_sector_mounts_the_other_slot_instead_of_formatting() {
    let _g = excl(true);
    mount_or_format().unwrap();
    call(D3_VFS_HELLO, &[]);
    write_file("a", b"1");
    write_file("a", b"22"); // os dois slots ja foram escritos
    let gen_b_active = fs_get().unwrap().generation() % 2 == 0;
    // Apaga o cabecalho do slot INATIVO/ATIVO A: resta so o B.
    unsafe { (&mut *(&raw mut DISK))[..SECTOR].fill(0) };
    reboot_domain(false);
    assert_eq!(mount_or_format(), Ok(false), "never reformat over a valid slot");
    call(D3_VFS_HELLO, &[]);
    if gen_b_active { assert_eq!(cat("a", 2), b"22"); }
    assert!(call(D3_VFS_OPEN, &name_words("a")) < 8);
}
