use super::*;

/// Disco em RAM com registo de operacoes e injecao de crash.
struct Mock {
    data: Vec<u8>,
    /// Registo das escritas (lba).
    log: Vec<u32>,
    /// Falha todas as escritas a partir da N-esima (contando desde agora).
    fail_after: Option<usize>,
    writes: usize,
}
impl Mock {
    fn new(sectors: usize) -> Self {
        Mock { data: vec![0; sectors * SECTOR], log: vec![], fail_after: None, writes: 0 }
    }
}
impl BlockDev for Mock {
    fn sector_count(&self) -> u32 { (self.data.len() / SECTOR) as u32 }
    fn read_sector(&mut self, lba: u32, buf: &mut [u8; SECTOR]) -> Result<(), ()> {
        let o = lba as usize * SECTOR;
        if o + SECTOR > self.data.len() { return Err(()); }
        buf.copy_from_slice(&self.data[o..o + SECTOR]);
        Ok(())
    }
    fn write_sector(&mut self, lba: u32, buf: &[u8; SECTOR]) -> Result<(), ()> {
        if let Some(n) = self.fail_after { if self.writes >= n { return Err(()); } }
        let o = lba as usize * SECTOR;
        if o + SECTOR > self.data.len() { return Err(()); }
        self.data[o..o + SECTOR].copy_from_slice(buf);
        self.log.push(lba);
        self.writes += 1;
        Ok(())
    }
}

fn fresh(sectors: usize, files: u32) -> BlkFs<Mock> {
    BlkFs::format(Mock::new(sectors), files).map_err(|e| e.1).unwrap()
}
fn remount(fs: BlkFs<Mock>) -> BlkFs<Mock> {
    let mut d = fs.into_dev();
    d.fail_after = None; d.writes = 0;
    BlkFs::mount(d).map_err(|e| e.1).unwrap()
}
fn readall(fs: &mut BlkFs<Mock>, n: &[u8]) -> Vec<u8> {
    let mut v = vec![0u8; 100_000];
    let k = fs.read(n, 0, &mut v).unwrap();
    v.truncate(k); v
}

#[test]
fn round_trip_small_and_multi_sector() {
    let mut fs = fresh(256, 8);
    fs.create(b"t1").unwrap();
    assert_eq!(fs.write(b"t1", 0, b"hello").unwrap(), 5);
    assert_eq!(readall(&mut fs, b"t1"), b"hello");
    let big: Vec<u8> = (0..1700u32).map(|i| (i * 7 % 251) as u8).collect();
    fs.create(b"big").unwrap();
    fs.write(b"big", 0, &big).unwrap();
    assert_eq!(readall(&mut fs, b"big"), big);
    // leitura parcial com offset nao alinhado
    let mut b = [0u8; 600];
    assert_eq!(fs.read(b"big", 300, &mut b).unwrap(), 600);
    assert_eq!(&b[..], &big[300..900]);
    assert_eq!(fs.read(b"big", 1700, &mut b).unwrap(), 0);
}

#[test]
fn append_and_overwrite() {
    let mut fs = fresh(256, 8);
    fs.create(b"a").unwrap();
    fs.write(b"a", 0, b"abc").unwrap();
    fs.write(b"a", 3, b"def").unwrap();
    fs.write(b"a", 1, b"XY").unwrap();
    assert_eq!(readall(&mut fs, b"a"), b"aXYdef");
    assert_eq!(fs.write(b"a", 7, b"z"), Err(FsError::BadOffset));
    // append que atravessa fronteira de setor
    let pad = vec![b'p'; 510];
    fs.create(b"b").unwrap();
    fs.write(b"b", 0, &pad).unwrap();
    fs.write(b"b", 510, b"1234").unwrap();
    let v = readall(&mut fs, b"b");
    assert_eq!(v.len(), 514);
    assert_eq!(&v[508..], b"pp1234");
}

#[test]
fn remount_reads_back() {
    let mut fs = fresh(256, 8);
    fs.create(b"t1").unwrap();
    fs.write(b"t1", 0, b"persist me").unwrap();
    fs.create(b"gone").unwrap();
    fs.write(b"gone", 0, b"x").unwrap();
    fs.delete(b"gone").unwrap();
    let mut fs = remount(fs);
    assert_eq!(readall(&mut fs, b"t1"), b"persist me");
    assert_eq!(fs.lookup(b"gone"), Err(FsError::NotFound));
    assert_eq!(fs.count(), 1);
    let (n, info) = fs.entry(info_slot(&fs, b"t1")).unwrap();
    assert_eq!(n, b"t1"); assert_eq!(info.len, 10);
}
fn info_slot(fs: &BlkFs<Mock>, n: &[u8]) -> usize { fs.lookup(n).unwrap().slot }

#[test]
fn delete_then_list_empty_and_slot_reuse_changes_gen() {
    let mut fs = fresh(256, 4);
    let a = fs.create(b"t1").unwrap();
    fs.delete(b"t1").unwrap();
    assert_eq!(fs.count(), 0);
    let b = fs.create(b"t2").unwrap();
    assert_eq!(a.slot, b.slot);
    assert_ne!(a.fgen, b.fgen);
    // criado de novo: vazio mesmo com dados orfaos no disco
    assert_eq!(fs.lookup(b"t2").unwrap().len, 0);
    assert_eq!(fs.delete(b"t1"), Err(FsError::NotFound));
}

#[test]
fn typed_errors() {
    let mut fs = fresh(256, 3);
    assert_eq!(fs.create(&[b'a'; 33]), Err(FsError::NameTooLong));
    assert!(fs.create(&[b'a'; 32]).is_ok());
    assert_eq!(fs.create(b""), Err(FsError::NameInvalid));
    assert_eq!(fs.create(b"a/b"), Err(FsError::NameInvalid));
    assert_eq!(fs.create(b"a\0"), Err(FsError::NameInvalid));
    assert_eq!(fs.create(&[b'a'; 32]), Err(FsError::Exists));
    fs.create(b"b").unwrap();
    fs.create(b"c").unwrap();
    assert_eq!(fs.create(b"d"), Err(FsError::TooManyFiles));
    assert_eq!(fs.write(b"nope", 0, b"x"), Err(FsError::NotFound));
    let mut b = [0u8; 1];
    assert_eq!(fs.read(b"nope", 0, &mut b), Err(FsError::NotFound));
}

#[test]
fn full_disk_no_space() {
    let mut fs = fresh(64, 2); // 2*1 slot sectors meta -> (64-2)/2 = 31 setores/ficheiro
    let cap = fs.file_capacity() as usize;
    assert_eq!(cap, 31 * SECTOR);
    fs.create(b"f").unwrap();
    let full = vec![0xAB; cap];
    assert_eq!(fs.write(b"f", 0, &full).unwrap(), cap);
    assert_eq!(fs.write(b"f", cap as u32, b"x"), Err(FsError::NoSpace));
    assert_eq!(fs.lookup(b"f").unwrap().len as usize, cap);
    // falha de espaco nao altera o estado persistido
    let mut fs = remount(fs);
    assert_eq!(readall(&mut fs, b"f"), full);
    // nao cabe sequer de uma vez
    fs.create(b"g").unwrap();
    assert_eq!(fs.write(b"g", 0, &vec![0; cap + 1]), Err(FsError::NoSpace));
    assert_eq!(fs.lookup(b"g").unwrap().len, 0);
}

#[test]
fn write_order_data_before_superblock() {
    let mut fs = fresh(256, 8);
    fs.create(b"o").unwrap();
    let meta = 2 * 1; // slot_sectors = 1 para 8 ficheiros
    fs.dev_mut().log.clear();
    fs.write(b"o", 0, &vec![1u8; 700]).unwrap(); // estende: 2 setores de dados + commit
    let log = fs.dev_mut().log.clone();
    assert_eq!(log.len(), 3);
    assert!(log[0] >= meta && log[1] >= meta, "dados primeiro: {log:?}");
    assert!(log[2] < meta, "superblock por ultimo: {log:?}");
    // por cima sem crescer: so dados
    fs.dev_mut().log.clear();
    fs.write(b"o", 10, b"zz").unwrap();
    assert!(fs.dev_mut().log.iter().all(|&l| l >= meta));
    // CREATE e DELETE: so superblock
    fs.dev_mut().log.clear();
    fs.create(b"p").unwrap();
    fs.delete(b"p").unwrap();
    assert!(fs.dev_mut().log.iter().all(|&l| l < meta));
    assert_eq!(fs.dev_mut().log.len(), 2);
}

#[test]
fn crash_between_data_and_superblock_keeps_previous_state() {
    let mut fs = fresh(256, 8);
    fs.create(b"c").unwrap();
    fs.write(b"c", 0, b"old").unwrap();
    // crash depois dos dados, antes do commit: 1 setor de dados passa, o commit falha
    fs.dev_mut().writes = 0;
    fs.dev_mut().fail_after = Some(1);
    assert_eq!(fs.write(b"c", 3, b"-NEW"), Err(FsError::Io));
    let mut fs = remount(fs);
    assert_eq!(readall(&mut fs, b"c"), b"old");
    // e o sistema continua utilizavel
    fs.write(b"c", 3, b"!").unwrap();
    assert_eq!(readall(&mut fs, b"c"), b"old!");
}

#[test]
fn crash_in_every_write_position_is_consistent() {
    // Sequencia: create, write(grande, multi-setor), delete. Crash em cada escrita k.
    for k in 0..12 {
        let mut fs = fresh(256, 12); // tabela de 2 setores: commit nao atomico por setor
        fs.create(b"keep").unwrap();
        fs.write(b"keep", 0, b"KEEP").unwrap();
        fs.dev_mut().writes = 0;
        fs.dev_mut().fail_after = Some(k);
        let _ = fs.create(b"x");
        let _ = fs.write(b"x", 0, &vec![9u8; 1300]);
        let _ = fs.delete(b"x");
        let mut fs = remount(fs);
        assert_eq!(readall(&mut fs, b"keep"), b"KEEP", "k={k}");
        if let Ok(i) = fs.lookup(b"x") {
            // len e 0 ou 1300; nunca algo intermedio
            assert!(i.len == 0 || i.len == 1300, "k={k} len={}", i.len);
            if i.len == 1300 { assert_eq!(readall(&mut fs, b"x"), vec![9u8; 1300]); }
        }
    }
}

#[test]
fn torn_commit_falls_back_to_other_slot() {
    let mut fs = fresh(256, 12);
    // 10 ficheiros de enchimento: a entrada seguinte cai no 2.o setor da tabela
    for i in 0..10u8 { fs.create(&[b'f', b'0' + i]).unwrap(); }
    fs.create(b"a").unwrap();
    fs.write(b"a", 0, b"1").unwrap();
    // proximo commit escreve so o 1.o dos 2 setores da tabela (cabecalho novo,
    // entrada nova no 2.o setor ainda antiga -> CRC invalido)
    fs.dev_mut().writes = 0;
    fs.dev_mut().fail_after = Some(1);
    assert_eq!(fs.create(b"b"), Err(FsError::Io));
    // estado em RAM tambem reverte
    assert_eq!(fs.lookup(b"b"), Err(FsError::NotFound));
    let mut fs = remount(fs);
    assert_eq!(fs.lookup(b"b"), Err(FsError::NotFound));
    assert_eq!(readall(&mut fs, b"a"), b"1");
}

#[test]
fn corrupted_superblock_refused() {
    // um byte alterado numa entrada de ambos os slots -> CRC invalido
    let mut fs = fresh(256, 8);
    fs.create(b"a").unwrap(); // geracoes 2 e 3 -> ambos os slots com conteudo
    fs.create(b"b").unwrap();
    let mut d = fs.into_dev();
    d.data[100] ^= 0xFF;               // slot A
    d.data[SECTOR + 100] ^= 0xFF;      // slot B
    match BlkFs::mount(d) {
        Err((_, FsError::Corrupt("crc"))) => {}
        Err((_, e)) => panic!("erro inesperado {e:?}"),
        Ok(_) => panic!("montou superblock corrompido"),
    }
}

#[test]
fn one_corrupted_slot_uses_the_other() {
    let mut fs = fresh(256, 8);
    fs.create(b"a").unwrap();
    fs.create(b"b").unwrap(); // fgen 3 no slot do commit mais recente
    let latest = fs.active as usize;
    let mut d = fs.into_dev();
    d.data[latest * SECTOR + 60] ^= 1;
    let fs = BlkFs::mount(d).map_err(|e| e.1).unwrap();
    assert_eq!(fs.lookup(b"a").unwrap().len, 0); // estado anterior (so "a")
    assert_eq!(fs.lookup(b"b"), Err(FsError::NotFound));
}

#[test]
fn unformatted_and_bad_geometry_refused() {
    match BlkFs::mount(Mock::new(256)) {
        Err((_, FsError::NotFormatted)) => {}
        _ => panic!("esperava NotFormatted"),
    }
    assert!(matches!(BlkFs::format(Mock::new(3), 8), Err((_, FsError::BadGeometry))));
    assert!(matches!(BlkFs::format(Mock::new(256), 0), Err((_, FsError::BadGeometry))));
    assert!(matches!(BlkFs::format(Mock::new(256), 17), Err((_, FsError::BadGeometry))));
}

#[test]
fn semantic_corruption_with_valid_crc_refused() {
    // monta, forja entrada com len > capacidade e CRC recalculado
    let fs = fresh(256, 8);
    let geo = fs.geo;
    let mut d = fs.into_dev();
    let mut t = [EMPTY; MAX_FILES_LIMIT];
    let mut e = EMPTY; e.used = true; e.name[0] = b'x'; e.name_len = 1; e.len = u32::MAX;
    t[0] = e;
    let mut buf = [0u8; SLOT_BUF];
    encode_slot(&geo, 99, &t, &mut buf);
    d.data[..SECTOR].copy_from_slice(&buf[..SECTOR]);
    d.data[SECTOR..2 * SECTOR].fill(0);
    match BlkFs::mount(d) {
        Err((_, FsError::Corrupt("entry-bounds"))) => {}
        Err((_, e)) => panic!("erro inesperado {e:?}"),
        Ok(_) => panic!("aceitou entrada fora de limites"),
    }
}

#[test]
fn generation_monotonic_across_mounts() {
    let mut fs = fresh(256, 8);
    let g0 = fs.generation();
    fs.create(b"a").unwrap();
    let mut fs = remount(fs);
    assert_eq!(fs.generation(), g0 + 1);
    fs.create(b"b").unwrap();
    assert_eq!(fs.generation(), g0 + 2);
}

#[test]
fn io_error_on_read_is_typed() {
    let mut fs = fresh(256, 8);
    fs.create(b"a").unwrap();
    fs.write(b"a", 0, b"x").unwrap();
    // encolhe o dispositivo: a leitura de dados falha
    fs.dev_mut().data.truncate(2 * SECTOR);
    let mut b = [0u8; 1];
    assert_eq!(fs.read(b"a", 0, &mut b), Err(FsError::Io));
}

#[test]
fn truncate_resets_len_and_persists() {
    let mut fs = fresh(256, 8);
    let a = fs.create(b"t").unwrap();
    fs.write(b"t", 0, b"data").unwrap();
    let i = fs.truncate(b"t").unwrap();
    assert_eq!((i.slot, i.len, i.fgen), (a.slot, 0, a.fgen));
    let mut fs = remount(fs);
    assert_eq!(fs.lookup(b"t").unwrap().len, 0);
    fs.write(b"t", 0, b"new").unwrap();
    assert_eq!(readall(&mut fs, b"t"), b"new");
    assert_eq!(fs.truncate(b"zz"), Err(FsError::NotFound));
}

/// L2 2.4: erros tipados em todas as operacoes que recebem nome, e
/// recuperacao apos TooManyFiles (DELETE liberta o slot).
#[test]
fn l2_2_4_typed_errors_every_name_op() {
    let mut fs = fresh(64, 2);
    let long = [b'x'; 33];
    assert_eq!(fs.lookup(&long).unwrap_err(), FsError::NameTooLong);
    assert_eq!(fs.delete(&long), Err(FsError::NameTooLong));
    assert_eq!(fs.truncate(&long).unwrap_err(), FsError::NameTooLong);
    assert_eq!(fs.write(&long, 0, b"x"), Err(FsError::NameTooLong));
    assert_eq!(fs.lookup(b"nope").unwrap_err(), FsError::NotFound);
    assert_eq!(fs.delete(b"nope"), Err(FsError::NotFound));
    assert_eq!(fs.truncate(b"nope").unwrap_err(), FsError::NotFound);
    fs.create(b"a").unwrap();
    fs.create(b"b").unwrap();
    assert_eq!(fs.create(b"c"), Err(FsError::TooManyFiles));
    fs.delete(b"a").unwrap();
    fs.create(b"c").unwrap();
    // o estado de erro nao e persistido: remount ve a/b/c coerente.
    let mut fs = remount(fs);
    assert_eq!(fs.lookup(b"a").unwrap_err(), FsError::NotFound);
    assert!(fs.lookup(b"b").is_ok() && fs.lookup(b"c").is_ok());
}

// ---- orch5-time: per-file modification time (entry bytes 44..48) ----

#[test]
fn mtime_stamped_and_persisted() {
    let mut fs = fresh(256, 4);
    fs.set_clock(1_798_192_800);
    fs.create(b"a").unwrap();
    assert_eq!(fs.lookup(b"a").unwrap().mtime, 1_798_192_800);
    fs.set_clock(1_798_192_900);
    fs.write(b"a", 0, b"hello").unwrap(); // grows -> commit
    assert_eq!(fs.lookup(b"a").unwrap().mtime, 1_798_192_900);
    fs.set_clock(1_798_193_000);
    fs.truncate(b"a").unwrap();
    assert_eq!(fs.lookup(b"a").unwrap().mtime, 1_798_193_000);
    let fs = remount(fs);
    assert_eq!(fs.lookup(b"a").unwrap().mtime, 1_798_193_000);
    assert_eq!(fs.entry(fs.lookup(b"a").unwrap().slot).unwrap().1.mtime, 1_798_193_000);
}

#[test]
fn old_images_without_mtime_still_mount() {
    // No clock => the bytes 44..48 stay zero: byte-identical to the
    // pre-mtime encoder, VERSION unchanged, mtime reads as 0 (unknown).
    let mut fs = fresh(256, 4);
    fs.create(b"old").unwrap();
    fs.write(b"old", 0, b"data").unwrap();
    let mut fs = remount(fs);
    let info = fs.lookup(b"old").unwrap();
    assert_eq!(info.mtime, 0);
    assert_eq!(readall(&mut fs, b"old"), b"data");
    // The active slot's entry 0 reserved tail is zero on disk.
    let ss = fs.geo.slot_sectors as usize;
    let dev = fs.into_dev();
    let mut zero_tail = 0;
    for slot in 0..2 {
        let o = slot * ss * SECTOR + HEADER;
        if dev.data[o] == 1 {
            assert_eq!(&dev.data[o + 44..o + 48], &[0, 0, 0, 0]);
            zero_tail += 1;
        }
    }
    assert!(zero_tail >= 1);
}

#[test]
fn no_clock_keeps_previous_mtime() {
    let mut fs = fresh(256, 4);
    fs.set_clock(1_798_192_800);
    fs.create(b"k").unwrap();
    fs.set_clock(0);
    fs.write(b"k", 0, b"xyz").unwrap();
    assert_eq!(fs.lookup(b"k").unwrap().mtime, 1_798_192_800);
}

#[test]
fn overwrite_in_place_mtime_reaches_disk_with_next_commit() {
    let mut fs = fresh(256, 4);
    fs.set_clock(100);
    fs.create(b"f").unwrap();
    fs.write(b"f", 0, b"abcdef").unwrap();
    fs.set_clock(200);
    fs.write(b"f", 0, b"XY").unwrap(); // in place: memory only
    assert_eq!(fs.lookup(b"f").unwrap().mtime, 200);
    let fs2 = remount(fs); // no commit since: disk still has 100
    assert_eq!(fs2.lookup(b"f").unwrap().mtime, 100);
}

#[test]
fn failed_commit_restores_mtime() {
    let mut fs = fresh(256, 4);
    fs.set_clock(100);
    fs.create(b"g").unwrap();
    fs.set_clock(300);
    fs.dev_mut().fail_after = Some(fs.dev_mut().writes + 1); // data ok, table commit fails
    assert!(fs.write(b"g", 0, b"1234").is_err());
    assert_eq!(fs.lookup(b"g").unwrap().mtime, 100);
}
