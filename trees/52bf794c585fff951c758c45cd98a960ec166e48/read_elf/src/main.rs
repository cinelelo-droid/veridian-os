use goblin::elf::Elf;
use std::env;
use std::fs;

fn main() {
    let args: Vec<String> = env::args().collect();
    let path = &args[1];
    let buffer = fs::read(path).unwrap();
    let elf = Elf::parse(&buffer).unwrap();

    let mut syms: Vec<_> = elf.syms.iter().filter(|s| s.st_value != 0).collect();
    syms.sort_by_key(|s| s.st_value);

    for sym in syms {
        let name = elf.strtab.get_at(sym.st_name).unwrap_or("<unnamed>");
        println!("{:x} {}", sym.st_value, name);
    }
}
