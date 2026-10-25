//! Deterministic seed+mutation fuzzer (no coverage feedback): the fallback
//! when libFuzzer is unavailable, and a quick reproducible smoke run.
//!
//!   vfuzz <kernel_elf|vrd1fs|d1_lookup> <corpus_dir> [iterations] [seed]
//!
//! Mutates corpus files with a fixed xorshift stream, so a given
//! (corpus, iterations, seed) triple always executes the same inputs.
//! A crashing input is written to ./vfuzz-crash-<target>-<iter>.bin
//! before the panic propagates.
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: vfuzz <target> <corpus_dir> [iterations] [seed]");
        std::process::exit(2);
    }
    let target: fn(&[u8]) = match args[1].as_str() {
        "kernel_elf" => vrd1fs_elf_fuzz::targets::kernel_elf,
        "vrd1fs" => vrd1fs_elf_fuzz::targets::vrd1fs,
        "d1_lookup" => vrd1fs_elf_fuzz::targets::d1_lookup,
        t => panic!("unknown target {t}"),
    };
    let iters: u64 = args.get(3).map(|s| s.parse().unwrap()).unwrap_or(100_000);
    let mut x: u64 = args.get(4).map(|s| s.parse().unwrap()).unwrap_or(0x9E37_79B9_7F4A_7C15) | 1;
    let mut corpus: Vec<Vec<u8>> = Vec::new();
    let mut paths: Vec<_> = std::fs::read_dir(Path::new(&args[2])).unwrap().flatten().map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        corpus.push(std::fs::read(p).unwrap());
    }
    if corpus.is_empty() {
        corpus.push(vec![0; 64]);
    }
    let mut rnd = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    const INTERESTING: [u64; 10] = [0, 1, 0x7f, 0x80, 0xff, 0x1000, 0xffff, 0x7fff_ffff_ffff, 0x8000_0000_0000, u64::MAX];
    for i in 0..iters {
        let mut d = corpus[(rnd() % corpus.len() as u64) as usize].clone();
        let n = 1 + rnd() % 8;
        for _ in 0..n {
            let len = d.len().max(1);
            match rnd() % 7 {
                0 if !d.is_empty() => { let p = (rnd() as usize) % d.len(); d[p] ^= 1 << (rnd() % 8); }
                1 if !d.is_empty() => { let p = (rnd() as usize) % d.len(); d[p] = rnd() as u8; }
                2 => { let p = (rnd() as usize) % len; let v = INTERESTING[(rnd() % 10) as usize].to_le_bytes(); let w = [1usize, 2, 4, 8][(rnd() % 4) as usize]; for k in 0..w { if p + k < d.len() { d[p + k] = v[k]; } } }
                3 => { let p = (rnd() as usize) % len; d.insert(p.min(d.len()), rnd() as u8); }
                4 if d.len() > 1 => { let p = (rnd() as usize) % d.len(); d.remove(p); }
                5 => { let o = &corpus[(rnd() % corpus.len() as u64) as usize]; if !o.is_empty() { let s = (rnd() as usize) % o.len(); let e = s + (rnd() as usize) % (o.len() - s); let p = (rnd() as usize) % len; for (k, b) in o[s..e].iter().enumerate() { if p + k < d.len() { d[p + k] = *b; } } } }
                _ => { d.truncate(d.len().saturating_sub((rnd() % 4) as usize)); }
            }
        }
        let crash = std::env::current_dir().unwrap().join(format!("vfuzz-crash-{}-{i}.bin", args[1]));
        std::fs::write(&crash, &d).unwrap();
        target(&d);
        let _ = std::fs::remove_file(&crash);
        if i % 50_000 == 0 { eprintln!("vfuzz {} iter {i}", args[1]); }
    }
    eprintln!("vfuzz {}: {iters} iterations, no crash", args[1]);
}
