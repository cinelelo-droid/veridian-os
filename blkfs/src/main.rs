//! `blkfs.elf` -- provider persistente `disk:` (L2 2.3, opcao A).
//!
//! Domínio claims-free como `tmpfs`, mesma fio D3_VFS, mas o armazenamento
//! sao os setores [`REGION_BASE_LBA`, +`REGION_SECTORS`) do disco `blk`,
//! acedidos pela perna D3/blk existente (LOAD_RANGE/NEXT, STORE_CHUNK/
//! STORE_RANGE). O `blk` e single-requester: cada acesso a setor faz
//! HELLO ... CLOSE (lease) e, se ocupado (`busy`, o vfs tem o seu lease),
//! cede e repete. Formata na primeira montagem; superblock invalido =>
//! `FAIL reason=mount` + park (falha fechado).
#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::ipc::OP_PROBE_DEATH;
use libveridian::syscalls::{cnode_revoke, print, yield_now};
use userland_rt::{
    call_words, call_words_deadline, corroborate_ddenv_zero, entry_rdi, halt, park, print_dec,
    print_hex, recv_out, reply_one, IPC_REPLY_TIMEOUT_US,
};
use veridian_shared::d3_contract::{
    d3_tag_unpack, D3_CHUNK_BYTES, D3_CHUNK_DATA_WORDS, D3_OP_ACK, D3_OP_CHUNK, D3_OP_CLOSE,
    D3_OP_DONE, D3_OP_HELLO, D3_OP_LOAD_RANGE, D3_OP_NEXT_TAGGED, D3_OP_STORE_CHUNK,
    D3_OP_STORE_RANGE,
};
use veridian_shared::slot_layout::{
    DOMAIN_SERVICE_REGISTRY_SLOT, DOMAIN_SERVICE_SELF_ENDPOINT_SLOT,
};
use blkfs_svc::{dispatch_one, Door};

/// Regiao reservada na imagem de 8 MiB (16384 setores): a metade alta.
/// A imagem D1 so usa o setor 0 e os primeiros setores de dados.
const REGION_BASE_LBA: u64 = 8192;
const REGION_SECTORS: u32 = 8192;
const BLK_LOOKUP_RETRIES: u32 = 4096;
const PROVIDER_RETRIES: u32 = 16;
/// Tentativas de lease quando o blk responde `busy` (vfs a meio de uma leitura).
const LEASE_RETRIES: u32 = 20_000;
const BUSY_BACKOFF_YIELDS: u32 = 256;
const VFS_WAIT_TRIES: u32 = 3000;
const VFS_WAIT_YIELDS: u32 = 512;
/// Ciclos lease+op completos antes de desistir (interferencia de pulls).
const OP_ATTEMPTS: u32 = 200;

#[panic_handler]
fn panic_handler(_info: &PanicInfo) -> ! {
    print("[BLKFS] PANIC\n");
    halt()
}

userland_rt::domain_entry!();

fn print_diag(op: u64, reason: &str) {
    print("[D3] ERR op=");
    print_hex(op);
    print(" reason=");
    print(reason);
    print("\n");
}

static mut BLK_EP: u64 = 0;

fn blk_ep() -> u64 {
    unsafe { *(&raw const BLK_EP) }
}

/// HELLO ate ACK (o blk responde ERR `busy` enquanto outro requester tem o lease).
fn lease_open(ep: u64) -> bool {
    for _ in 0..LEASE_RETRIES {
        if call_words(ep, &[D3_OP_HELLO, 0, 0, 0, 0, 0, 0, 0]) == D3_OP_ACK {
            return true;
        }
        // Um HELLO `busy` abandona o pull em curso do outro requester (o blk
        // lapsa o cursor em qualquer op != NEXT): recuar muito entre sondagens
        // para o titular do lease acabar a sua leitura/escrita.
        for _ in 0..BUSY_BACKOFF_YIELDS {
            yield_now();
        }
    }
    false
}

fn lease_close(ep: u64) {
    for _ in 0..PROVIDER_RETRIES {
        if call_words(ep, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]) == D3_OP_ACK {
            return;
        }
        yield_now();
    }
}

fn raw_read(ep: u64, lba: u64, buf: &mut [u8; 512]) -> bool {
    for _ in 0..PROVIDER_RETRIES {
        if call_words(ep, &[D3_OP_LOAD_RANGE, lba, 1, 0, 0, 0, 0, 0]) != D3_OP_CHUNK {
            yield_now();
            continue;
        }
        let mut complete = true;
        let mut off = 0usize;
        // orch5-exec: palavras etiquetadas -- com D3_OP_NEXT um setor com um
        // 0x35/0x37/usize::MAX alinhado (comum em ELF) nunca era legivel.
        while off < 512 {
            let w = call_words_deadline(ep, &[D3_OP_NEXT_TAGGED, 0, 0, 0, 0, 0, 0, 0], 0);
            match d3_tag_unpack(w) {
                Some((b, n)) if off + n <= 512 => {
                    buf[off..off + n].copy_from_slice(&b[..n]);
                    off += n;
                }
                _ => {
                    complete = false;
                    break;
                }
            }
        }
        if !complete {
            yield_now();
            continue;
        }
        if call_words_deadline(ep, &[D3_OP_NEXT_TAGGED, 0, 0, 0, 0, 0, 0, 0], 0) == D3_OP_DONE {
            return true;
        }
        yield_now();
    }
    false
}

fn raw_write(ep: u64, lba: u64, data: &[u8; 512]) -> bool {
    let mut off = 0usize;
    while off < 512 {
        let mut msg = [0u64; 8];
        msg[0] = D3_OP_STORE_CHUNK;
        msg[1] = off as u64;
        for i in 0..D3_CHUNK_DATA_WORDS {
            let base = off + i * 8;
            let mut wb = [0u8; 8];
            let take = 512usize.saturating_sub(base).min(8);
            // base pode passar de 512 no ultimo chunk (off=480, i=5): fatia vazia
            // em indice > len entra em panic -- so copia se houver bytes.
            if take > 0 {
                wb[..take].copy_from_slice(&data[base..base + take]);
            }
            msg[2 + i] = u64::from_le_bytes(wb);
        }
        let mut acked = false;
        for _ in 0..PROVIDER_RETRIES {
            if call_words(ep, &msg) == D3_OP_ACK {
                acked = true;
                break;
            }
            yield_now();
        }
        if !acked {
            return false;
        }
        off += D3_CHUNK_BYTES;
    }
    for _ in 0..PROVIDER_RETRIES {
        if call_words(ep, &[D3_OP_STORE_RANGE, lba, 1, 0, 0, 0, 0, 0]) == D3_OP_DONE {
            return true;
        }
        yield_now();
    }
    false
}

fn hook_read(lba: u32, buf: &mut [u8; 512]) -> Result<(), ()> {
    let ep = blk_ep();
    for _ in 0..OP_ATTEMPTS {
        if !lease_open(ep) {
            continue;
        }
        let ok = raw_read(ep, REGION_BASE_LBA + lba as u64, buf);
        lease_close(ep);
        if ok {
            return Ok(());
        }
        yield_now();
    }
    Err(())
}

fn hook_write(lba: u32, buf: &[u8; 512]) -> Result<(), ()> {
    let ep = blk_ep();
    for _ in 0..OP_ATTEMPTS {
        if !lease_open(ep) {
            continue;
        }
        let ok = raw_write(ep, REGION_BASE_LBA + lba as u64, buf);
        lease_close(ep);
        if ok {
            return Ok(());
        }
        yield_now();
    }
    Err(())
}

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    blkfs_svc::set_diag_sink(print_diag);
    print("[BLKFS] alive\n");
    let rdi = entry_rdi();
    if rdi != DDENV_MAP_VADDR {
        print("[BLKFS] FAIL reason=rdi-door\n");
        park();
    }
    if !corroborate_ddenv_zero(rdi) {
        print("[BLKFS] FAIL reason=ddenv-not-claims-free\n");
        park();
    }
    print("[BLKFS] BLKFS_DDENV_CORROBORATED devices=0\n");

    let ep = userland_rt::lookup_service(DOMAIN_SERVICE_REGISTRY_SLOT, "blk", BLK_LOOKUP_RETRIES);
    if ep == u64::MAX {
        print("[BLKFS] FAIL reason=blk-lookup\n");
        park();
    }
    unsafe { BLK_EP = ep; }
    print("[BLKFS] blk door resolved\n");
    // Arranque: o vfs monta o VRD1FS (varias leituras) com um orcamento de HELLO
    // curto (16 tentativas) -- nao disputar o blk enquanto ele nao se tiver
    // registado (regista-se so depois do mount). Sondagem lenta, limitada.
    let mut vfs_up = false;
    for _ in 0..VFS_WAIT_TRIES {
        let slot = userland_rt::lookup_service(DOMAIN_SERVICE_REGISTRY_SLOT, "vfs", 1);
        if slot != u64::MAX {
            let _ = cnode_revoke(slot);
            vfs_up = true;
            break;
        }
        for _ in 0..VFS_WAIT_YIELDS {
            yield_now();
        }
    }
    print(if vfs_up { "[BLKFS] vfs up, mounting\n" } else { "[BLKFS] vfs not seen, mounting anyway\n" });
    // Prova de vida do blk (leitura via lease), com retries enquanto o blk arranca.
    let mut alive = false;
    for _ in 0..PROVIDER_RETRIES {
        if lease_open(ep) {
            alive = true;
            lease_close(ep);
            break;
        }
        yield_now();
    }
    if !alive {
        print("[BLKFS] FAIL reason=blk-hello\n");
        park();
    }
    blkfs_svc::install_disk(hook_read, hook_write, REGION_SECTORS);
    match blkfs_svc::mount_or_format() {
        Ok(formatted) => {
            print(if formatted { "[BLKFS] formatted region\n" } else { "[BLKFS] mounted region\n" });
        }
        Err(_) => {
            print("[BLKFS] FAIL reason=mount\n");
            park();
        }
    }
    if let Some((files, cap)) = blkfs_svc::geometry() {
        print("[BLKFS] region lba=");
        print_dec(REGION_BASE_LBA);
        print(" sectors=");
        print_dec(REGION_SECTORS as u64);
        print(" files=");
        print_dec(files as u64);
        print(" cap=");
        print_dec(cap as u64);
        print("\n");
    }
    if !userland_rt::register_service(DOMAIN_SERVICE_REGISTRY_SLOT, "blkfs", DOMAIN_SERVICE_SELF_ENDPOINT_SLOT, 64) {
        print("[BLKFS] FAIL reason=blkfs-register\n");
        park();
    }
    print("[BLKFS] blkfs registered\n");
    print("[BLKFS] serving door=97\n");
    serve(DOMAIN_SERVICE_SELF_ENDPOINT_SLOT)
}

fn registry_probe_dead(tid: u64) -> bool {
    if tid == 0 {
        return false;
    }
    call_words_deadline(
        DOMAIN_SERVICE_REGISTRY_SLOT,
        &[OP_PROBE_DEATH, tid, 0, 0, 0, 0, 0, 0],
        IPC_REPLY_TIMEOUT_US,
    ) == 0
}

struct DoorIpc {
    ep: u64,
}

impl Door for DoorIpc {
    fn exchange(&mut self, reply: Option<u64>, out: &mut [u64; 16]) -> u64 {
        match reply {
            Some(word) => reply_one(self.ep, word, out),
            None => recv_out(self.ep, out, 0),
        }
    }
    fn probe_dead(&mut self, tid: u64) -> bool {
        registry_probe_dead(tid)
    }
    fn reaped(&mut self, tid: u64) {
        print("[BLKFS] session reaped tid=");
        print_hex(tid);
        print("\n");
    }
}

fn serve(door: u64) -> ! {
    let mut out = [0u64; 16];
    let mut ipc = DoorIpc { ep: door };
    let mut w0 = ipc.exchange(None, &mut out);
    loop {
        if out[12] > 0 {
            let _ = cnode_revoke(out[13]);
            for i in 1..out[12].min(3) {
                let _ = cnode_revoke(out[13 + i as usize]);
            }
        }
        let reply = dispatch_one(&mut ipc, w0, &out);
        w0 = ipc.exchange(Some(reply), &mut out);
    }
}
