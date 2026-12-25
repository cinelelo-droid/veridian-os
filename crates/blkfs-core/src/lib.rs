//! `blkfs_core` -- nucleo do sistema de ficheiros persistente `disk:` (formato D2).
//!
//! Lane 2, item 2.3 (opcao A aprovada, `docs/2026-12-10-l2-persistent-namespace.md`).
//! `no_std`, sem alocacao, sem dependencias: o dominio `blkfs` fornece um
//! [`BlockDev`] (a perna D3/blk) e este crate decide formato, ordem de
//! escrita e erros tipados.
//!
//! # Formato (LBAs relativos a regiao, setores de 512 B)
//!
//! ```text
//! [ slot A: T setores ][ slot B: T setores ][ dados: max_files extensoes ]
//! ```
//! * Cada slot e uma tabela completa (cabecalho 40 B + `max_files` x 48 B,
//!   arredondada a T setores) protegida por CRC32 e numero de geracao.
//!   O commit escreve SEMPRE o slot inativo com geracao+1; um commit
//!   interrompido deixa um slot com CRC invalido e o mount usa o outro.
//! * Ficheiro `i` tem uma extensao fixa de `file_sectors` setores
//!   (sem alocacao em tempo de execucao; limites estruturais).
//!
//! # Ordem de escrita (crash-safety)
//! * WRITE que estende: dados primeiro, tabela (commit) depois.
//! * WRITE por cima (sem crescer): so dados, sem commit.
//! * CREATE / DELETE: commit da tabela antes do ACK; DELETE nao apaga dados.
#![cfg_attr(not(test), no_std)]

pub const SECTOR: usize = 512;
pub const NAME_MAX: usize = 32;
pub const MAX_FILES_LIMIT: usize = 16;
pub const MAGIC: [u8; 8] = *b"VBLKFS2\0";
pub const VERSION: u32 = 1;
const HEADER: usize = 40;
const ENTRY: usize = 48;
/// Tamanho maximo do slot (16 entradas): 40 + 16*48 = 808 -> 2 setores. Mantido
/// pequeno de proposito: o dominio corre com stack de 4 paginas.
const SLOT_BUF: usize = 2 * SECTOR;

/// Dispositivo de blocos (setores de 512 B), endereco relativo a regiao.
pub trait BlockDev {
    fn sector_count(&self) -> u32;
    fn read_sector(&mut self, lba: u32, buf: &mut [u8; SECTOR]) -> Result<(), ()>;
    fn write_sector(&mut self, lba: u32, buf: &[u8; SECTOR]) -> Result<(), ()>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FsError {
    /// Ficheiro excederia a extensao fixa (disco/ficheiro cheio).
    NoSpace,
    TooManyFiles,
    NameTooLong,
    NameInvalid,
    NotFound,
    Exists,
    /// Offset > comprimento (sem ficheiros esparsos).
    BadOffset,
    /// Falha do transporte de blocos.
    Io,
    /// Regiao sem magic (nunca formatada).
    NotFormatted,
    /// Superblock invalido nos dois slots / geometria incoerente.
    Corrupt(&'static str),
    /// Geometria de formatacao impossivel.
    BadGeometry,
}

#[derive(Clone, Copy)]
struct Entry {
    used: bool,
    name: [u8; NAME_MAX],
    name_len: u8,
    len: u32,
    fgen: u32,
    /// Modification time, Unix seconds (u32, valid to 2106); 0 = unknown.
    /// Persisted in the entry's trailing 4 reserved bytes (44..48): older
    /// images carry zeros there (mount fine, mtime 0) and older code
    /// ignores the field, so the format VERSION does not change.
    mtime: u32,
}
const EMPTY: Entry = Entry { used: false, name: [0; NAME_MAX], name_len: 0, len: 0, fgen: 0, mtime: 0 };

/// Informacao de um ficheiro (LS/STAT).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileInfo {
    pub slot: usize,
    pub len: u32,
    pub fgen: u32,
    /// Unix seconds of the last committed change; 0 = unknown.
    pub mtime: u32,
}

#[derive(Clone, Copy, Debug)]
struct Geometry {
    total: u32,
    max_files: u32,
    slot_sectors: u32,
    file_sectors: u32,
}

fn geometry(total: u32, max_files: u32) -> Result<Geometry, FsError> {
    if max_files == 0 || max_files as usize > MAX_FILES_LIMIT {
        return Err(FsError::BadGeometry);
    }
    let bytes = HEADER + max_files as usize * ENTRY;
    let slot_sectors = bytes.div_ceil(SECTOR) as u32;
    let meta = slot_sectors.checked_mul(2).ok_or(FsError::BadGeometry)?;
    if total <= meta {
        return Err(FsError::BadGeometry);
    }
    let file_sectors = (total - meta) / max_files;
    if file_sectors == 0 {
        return Err(FsError::BadGeometry);
    }
    Ok(Geometry { total, max_files, slot_sectors, file_sectors })
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
        }
    }
    !c
}
fn put32(b: &mut [u8], o: usize, v: u32) { b[o..o + 4].copy_from_slice(&v.to_le_bytes()); }
fn get32(b: &[u8], o: usize) -> u32 { u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) }

fn name_check(name: &[u8]) -> Result<(), FsError> {
    if name.len() > NAME_MAX { return Err(FsError::NameTooLong); }
    if name.is_empty() || name.iter().any(|&c| c == 0 || c == b'/') {
        return Err(FsError::NameInvalid);
    }
    Ok(())
}

/// Sistema de ficheiros montado.
pub struct BlkFs<D: BlockDev> {
    dev: D,
    geo: Geometry,
    table: [Entry; MAX_FILES_LIMIT],
    /// Wall clock for mtime stamping (see `set_clock`); 0 = none.
    clock: u32,
    /// Slot (0/1) que contem a geracao atual.
    active: u8,
    generation: u64,
}

fn encode_slot(geo: &Geometry, generation: u64, table: &[Entry], out: &mut [u8; SLOT_BUF]) -> usize {
    let n = geo.slot_sectors as usize * SECTOR;
    out[..n].fill(0);
    out[0..8].copy_from_slice(&MAGIC);
    put32(out, 8, VERSION);
    out[12..20].copy_from_slice(&generation.to_le_bytes());
    put32(out, 20, geo.total);
    put32(out, 24, geo.max_files);
    put32(out, 28, geo.slot_sectors);
    put32(out, 32, geo.file_sectors);
    for (i, e) in table.iter().take(geo.max_files as usize).enumerate() {
        let o = HEADER + i * ENTRY;
        if e.used {
            out[o] = 1;
            out[o + 1] = e.name_len;
            put32(out, o + 4, e.len);
            put32(out, o + 8, e.fgen);
            out[o + 12..o + 12 + NAME_MAX].copy_from_slice(&e.name);
            put32(out, o + 44, e.mtime);
        }
    }
    let crc = crc32(&out[..n]); // campo crc (36..40) ainda a zero
    put32(out, 36, crc);
    n
}

/// Valida um slot lido; devolve (geracao, tabela) ou motivo.
fn decode_slot(buf: &[u8], n: usize, table: &mut [Entry; MAX_FILES_LIMIT])
    -> Result<(Geometry, u64), &'static str>
{
    if buf[0..8] != MAGIC { return Err("magic"); }
    if get32(buf, 8) != VERSION { return Err("version"); }
    let stored = get32(buf, 36);
    let mut tmp = [0u8; SLOT_BUF];
    tmp[..n].copy_from_slice(&buf[..n]);
    put32(&mut tmp, 36, 0);
    if crc32(&tmp[..n]) != stored { return Err("crc"); }
    let mut g = [0u8; 8];
    g.copy_from_slice(&buf[12..20]);
    let generation = u64::from_le_bytes(g);
    let geo = Geometry {
        total: get32(buf, 20), max_files: get32(buf, 24),
        slot_sectors: get32(buf, 28), file_sectors: get32(buf, 32),
    };
    let want = geometry(geo.total, geo.max_files).map_err(|_| "geometry")?;
    if want.slot_sectors != geo.slot_sectors || want.file_sectors != geo.file_sectors {
        return Err("geometry");
    }
    if geo.slot_sectors as usize * SECTOR != n { return Err("geometry"); }
    *table = [EMPTY; MAX_FILES_LIMIT];
    let cap = geo.file_sectors * SECTOR as u32;
    for i in 0..MAX_FILES_LIMIT {
        let o = HEADER + i * ENTRY;
        if i >= geo.max_files as usize {
            continue;
        }
        let used = buf[o];
        if used > 1 { return Err("entry-flag"); }
        if used == 0 {
            if buf[o..o + ENTRY].iter().any(|&b| b != 0) { return Err("free-entry-dirty"); }
            continue;
        }
        let nl = buf[o + 1] as usize;
        let len = get32(buf, o + 4);
        if nl == 0 || nl > NAME_MAX || len > cap { return Err("entry-bounds"); }
        let mut name = [0u8; NAME_MAX];
        name.copy_from_slice(&buf[o + 12..o + 12 + NAME_MAX]);
        if name_check(&name[..nl]).is_err() || name[nl..].iter().any(|&b| b != 0) {
            return Err("entry-name");
        }
        for j in 0..i {
            if table[j].used && table[j].name[..table[j].name_len as usize] == name[..nl] {
                return Err("duplicate-name");
            }
        }
        table[i] = Entry { used: true, name, name_len: nl as u8, len, fgen: get32(buf, o + 8), mtime: get32(buf, o + 44) };
    }
    Ok((geo, generation))
}

impl<D: BlockDev> BlkFs<D> {
    /// Formata a regiao inteira (`max_files` ficheiros) e monta.
    /// Os dados antigos nao sao apagados; so os dois slots sao escritos.
    pub fn format(mut dev: D, max_files: u32) -> Result<Self, (D, FsError)> {
        let geo = match geometry(dev.sector_count(), max_files) {
            Ok(g) => g,
            Err(e) => return Err((dev, e)),
        };
        let zero = [0u8; SECTOR];
        for s in 0..geo.slot_sectors * 2 {
            if dev.write_sector(s, &zero).is_err() { return Err((dev, FsError::Io)); }
        }
        let mut fs = BlkFs { dev, geo, table: [EMPTY; MAX_FILES_LIMIT], active: 1, generation: 0, clock: 0 };
        // Primeira tabela vazia: geracao 1 no slot 0.
        match fs.commit() {
            Ok(()) => Ok(fs),
            Err(e) => Err((fs.dev, e)),
        }
    }

    /// Monta: escolhe o slot valido de maior geracao; falha fechado se nenhum.
    pub fn mount(mut dev: D) -> Result<Self, (D, FsError)> {
        let total = dev.sector_count();
        let mut best: Option<(u8, u64, Geometry, [Entry; MAX_FILES_LIMIT])> = None;
        let mut first_reason: Option<&'static str> = None;
        let mut any_magic = false;
        // Le o setor 0 para descobrir a geometria do slot A; se invalido, tenta
        // com a geometria do B (deduzida do setor 0 do slot B).
        let mut probe = [0u8; SECTOR];
        let mut hdr = [0u8; SECTOR];
        let ss = match slot_sectors_hint(&mut dev, &mut hdr) {
            Ok(Some(v)) => v,
            Ok(None) => {
                let e = if hdr[0..8] == MAGIC { FsError::Corrupt("geometry") } else { FsError::NotFormatted };
                return Err((dev, e));
            }
            Err(()) => return Err((dev, FsError::Io)),
        };
        for slot in 0..2u8 {
            let start = if slot == 0 { 0 } else { ss };
            if start + ss > total { first_reason.get_or_insert("geometry"); continue; }
            let mut buf = [0u8; SLOT_BUF];
            for k in 0..ss {
                if dev.read_sector(start + k, &mut probe).is_err() { return Err((dev, FsError::Io)); }
                buf[k as usize * SECTOR..(k as usize + 1) * SECTOR].copy_from_slice(&probe);
            }
            if buf[0..8] == MAGIC { any_magic = true; }
            let mut table = [EMPTY; MAX_FILES_LIMIT];
            match decode_slot(&buf, ss as usize * SECTOR, &mut table) {
                Ok((geo, generation)) => {
                    if geo.total > total { first_reason.get_or_insert("geometry"); continue; }
                    if best.as_ref().is_none_or(|b| generation > b.1) {
                        best = Some((slot, generation, geo, table));
                    }
                }
                Err(r) => { first_reason.get_or_insert(r); }
            }
        }
        match best {
            Some((slot, generation, geo, table)) =>
                Ok(BlkFs { dev, geo, table, active: slot, generation, clock: 0 }),
            None if !any_magic => Err((dev, FsError::NotFormatted)),
            None => Err((dev, FsError::Corrupt(first_reason.unwrap_or("superblock")))),
        }
    }

    pub fn into_dev(self) -> D { self.dev }
    pub fn dev_mut(&mut self) -> &mut D { &mut self.dev }
    pub fn max_files(&self) -> usize { self.geo.max_files as usize }
    /// Capacidade maxima por ficheiro em bytes.
    pub fn file_capacity(&self) -> u32 { self.geo.file_sectors * SECTOR as u32 }
    pub fn generation(&self) -> u64 { self.generation }
    /// Sets the wall clock (Unix seconds) stamped on create/truncate/write.
    /// 0 (the default) means "no clock": entries keep their previous mtime.
    pub fn set_clock(&mut self, now_unix_s: u32) { self.clock = now_unix_s; }
    fn stamp(&mut self, slot: usize) {
        if self.clock != 0 { self.table[slot].mtime = self.clock; }
    }

    fn data_lba(&self, slot: usize) -> u32 {
        self.geo.slot_sectors * 2 + slot as u32 * self.geo.file_sectors
    }

    /// Escreve a tabela no slot inativo com geracao+1.
    fn commit(&mut self) -> Result<(), FsError> {
        let target = self.active ^ 1;
        let mut buf = [0u8; SLOT_BUF];
        let n = encode_slot(&self.geo, self.generation + 1, &self.table, &mut buf);
        let start = target as u32 * self.geo.slot_sectors;
        for k in 0..self.geo.slot_sectors {
            let mut s = [0u8; SECTOR];
            s.copy_from_slice(&buf[k as usize * SECTOR..(k as usize + 1) * SECTOR]);
            self.dev.write_sector(start + k, &s).map_err(|_| FsError::Io)?;
        }
        debug_assert!(n == self.geo.slot_sectors as usize * SECTOR);
        self.active = target;
        self.generation += 1;
        Ok(())
    }

    fn find(&self, name: &[u8]) -> Option<usize> {
        (0..self.max_files()).find(|&i| {
            let e = &self.table[i];
            e.used && e.name[..e.name_len as usize] == *name
        })
    }

    pub fn lookup(&self, name: &[u8]) -> Result<FileInfo, FsError> {
        name_check(name)?;
        let i = self.find(name).ok_or(FsError::NotFound)?;
        Ok(FileInfo { slot: i, len: self.table[i].len, fgen: self.table[i].fgen, mtime: self.table[i].mtime })
    }

    /// Cria ficheiro vazio (persistido antes de devolver).
    pub fn create(&mut self, name: &[u8]) -> Result<FileInfo, FsError> {
        name_check(name)?;
        if self.find(name).is_some() { return Err(FsError::Exists); }
        let i = (0..self.max_files()).find(|&i| !self.table[i].used).ok_or(FsError::TooManyFiles)?;
        let old = self.table[i];
        let mut e = EMPTY;
        e.used = true;
        e.name[..name.len()].copy_from_slice(name);
        e.name_len = name.len() as u8;
        e.fgen = old.fgen.wrapping_add(1); // anti-alias de handles antigos
        e.mtime = self.clock;
        self.table[i] = e;
        if let Err(err) = self.commit() { self.table[i] = old; return Err(err); }
        Ok(FileInfo { slot: i, len: 0, fgen: e.fgen, mtime: e.mtime })
    }

    /// Apaga (commit da tabela; dados ficam orfaos).
    pub fn delete(&mut self, name: &[u8]) -> Result<(), FsError> {
        name_check(name)?;
        let i = self.find(name).ok_or(FsError::NotFound)?;
        let old = self.table[i];
        // Mantem a geracao do slot para que CREATE futuro a incremente.
        self.table[i] = Entry { fgen: old.fgen, ..EMPTY };
        if let Err(err) = self.commit() { self.table[i] = old; return Err(err); }
        Ok(())
    }

    /// Trunca para 0 (semantica CREATE-sobre-existente do tmpfs): commit da
    /// tabela; os dados antigos ficam orfaos. A geracao do slot nao muda.
    pub fn truncate(&mut self, name: &[u8]) -> Result<FileInfo, FsError> {
        name_check(name)?;
        let i = self.find(name).ok_or(FsError::NotFound)?;
        let old = self.table[i].len;
        let old_mtime = self.table[i].mtime;
        if old != 0 {
            self.table[i].len = 0;
            self.stamp(i);
            if let Err(e) = self.commit() {
                self.table[i].len = old;
                self.table[i].mtime = old_mtime;
                return Err(e);
            }
        }
        Ok(FileInfo { slot: i, len: 0, fgen: self.table[i].fgen, mtime: self.table[i].mtime })
    }

    /// Le ate `buf.len()` bytes a partir de `offset`; devolve o n.o lido (0 em EOF).
    pub fn read(&mut self, name: &[u8], offset: u32, buf: &mut [u8]) -> Result<usize, FsError> {
        let info = self.lookup(name)?;
        if offset >= info.len { return Ok(0); }
        let n = buf.len().min((info.len - offset) as usize);
        let base = self.data_lba(info.slot);
        let mut done = 0usize;
        while done < n {
            let pos = offset as usize + done;
            let (sec, off) = (pos / SECTOR, pos % SECTOR);
            let mut s = [0u8; SECTOR];
            self.dev.read_sector(base + sec as u32, &mut s).map_err(|_| FsError::Io)?;
            let chunk = (SECTOR - off).min(n - done);
            buf[done..done + chunk].copy_from_slice(&s[off..off + chunk]);
            done += chunk;
        }
        Ok(n)
    }

    /// Escreve `data` em `offset` (<= len: sem esparsos). Dados primeiro; se o
    /// ficheiro cresce, commit da tabela so depois.
    pub fn write(&mut self, name: &[u8], offset: u32, data: &[u8]) -> Result<usize, FsError> {
        let info = self.lookup(name)?;
        if offset > info.len { return Err(FsError::BadOffset); }
        let end = (offset as u64) + data.len() as u64;
        if end > self.file_capacity() as u64 { return Err(FsError::NoSpace); }
        let base = self.data_lba(info.slot);
        let mut done = 0usize;
        while done < data.len() {
            let pos = offset as usize + done;
            let (sec, off) = (pos / SECTOR, pos % SECTOR);
            let chunk = (SECTOR - off).min(data.len() - done);
            let mut s = [0u8; SECTOR];
            if chunk < SECTOR {
                // setor parcial: le-modifica-escreve (so se havia dados nele)
                if pos - off < info.len as usize {
                    self.dev.read_sector(base + sec as u32, &mut s).map_err(|_| FsError::Io)?;
                }
            }
            s[off..off + chunk].copy_from_slice(&data[done..done + chunk]);
            self.dev.write_sector(base + sec as u32, &s).map_err(|_| FsError::Io)?;
            done += chunk;
        }
        if end > info.len as u64 {
            let old = self.table[info.slot].len;
            let old_mtime = self.table[info.slot].mtime;
            self.table[info.slot].len = end as u32;
            self.stamp(info.slot);
            if let Err(e) = self.commit() {
                self.table[info.slot].len = old;
                self.table[info.slot].mtime = old_mtime;
                return Err(e);
            }
        } else {
            // In-place overwrite: data only, no table commit (crash-safety
            // rule). The in-memory mtime moves; it reaches the disk with
            // the next table commit.
            self.stamp(info.slot);
        }
        Ok(data.len())
    }

    /// N.o de ficheiros existentes.
    pub fn count(&self) -> usize { (0..self.max_files()).filter(|&i| self.table[i].used).count() }

    /// Enumera ficheiros por indice de slot: `Some((nome, info))` se usado.
    pub fn entry(&self, slot: usize) -> Option<(&[u8], FileInfo)> {
        if slot >= self.max_files() || !self.table[slot].used { return None; }
        let e = &self.table[slot];
        Some((&e.name[..e.name_len as usize], FileInfo { slot, len: e.len, fgen: e.fgen, mtime: e.mtime }))
    }
}

/// Le o setor 0 e devolve `slot_sectors` anunciado se houver magic e valor plausivel.
fn slot_sectors_hint<D: BlockDev>(dev: &mut D, hdr: &mut [u8; SECTOR]) -> Result<Option<u32>, ()> {
    dev.read_sector(0, hdr)?;
    let mut ss = if hdr[0..8] == MAGIC { get32(hdr, 28) } else { 0 };
    if ss == 0 {
        // Slot A pode estar invalido/rasgado: o hint vem do geometry(total, ?)
        // -- tenta cada max_files plausivel pela geometria do slot B.
        for mf in 1..=MAX_FILES_LIMIT as u32 {
            if let Ok(g) = geometry(dev.sector_count(), mf) {
                let mut h2 = [0u8; SECTOR];
                dev.read_sector(g.slot_sectors, &mut h2)?;
                if h2[0..8] == MAGIC && get32(&h2, 24) == mf && get32(&h2, 28) == g.slot_sectors {
                    ss = g.slot_sectors;
                    break;
                }
            }
        }
    }
    if ss == 0 || ss > 2 { return Ok(None); }
    Ok(Some(ss))
}

#[cfg(test)]
mod tests;
