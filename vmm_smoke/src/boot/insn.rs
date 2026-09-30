//! Minimal x86 instruction decoder for the leg's trap-and-emulate
//! MMIO service (w11). `SYS_VCPU_RUN` EPT violations carry the fault
//! GPA + access class and nothing else: no instruction bytes, no
//! data, and `exit_advances_rip` refuses to resume past them. To
//! emulate a device the leg must fetch the faulting bytes through the
//! guest's own page tables and decode just enough to know direction,
//! operand size, and which GPR participates.
//!
//! Scope is deliberately the subset `hpet_readl/writel` and
//! `io_apic_read/write` compile to under a stock x86_64 build: plain
//! `mov` (m<->r, imm->m, moffs), `movzx`/`movsx`, `movnti`, memory RMW
//! (`or`/`and`/`xor`/`add`/`sub`/`adc`/`sbb`), and `xchg`/`cmpxchg`.
//! Legacy prefixes (operand/address size, segment, lock, rep) are
//! consumed; REX is honored. Everything else decodes to `None` -- the
//! caller logs and lets the repeat bound stand.
//!
//! Guest register numbering vs. the door ABI: [`DOOR_GPR`] maps an
//! x86 ModRM/REX index to the `VCPU_REG_*` door id -- the door order
//! is rax,rbx,rcx,rdx,rsi,rdi,rbp,r8..r15,rsp,rip,rflags, NOT the x86
//! encoding order, so a table is required.

/// ModRM/REX gpr index -> `VCPU_REG_*` door id.
/// x86 order: rax=0 rcx=1 rdx=2 rbx=3 rsp=4 rbp=5 rsi=6 rdi=7 r8..r15=8..15.
/// Door order: rax=0 rbx=1 rcx=2 rdx=3 rsi=4 rdi=5 rbp=6 r8=7..r15=14 rsp=15.
pub const DOOR_GPR: [u8; 16] = [0, 2, 3, 1, 15, 6, 4, 5, 7, 8, 9, 10, 11, 12, 13, 14];

/// ALU op for a memory RMW access (access class RW, or a `mov`-family
/// the model evaluates read-modify-write).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alu {
    Or,
    And,
    Xor,
    Add,
    Adc,
    Sub,
    Sbb,
}

impl Alu {
    pub fn apply(self, mem: u64, reg: u64) -> u64 {
        match self {
            Alu::Or => mem | reg,
            Alu::And => mem & reg,
            Alu::Xor => mem ^ reg,
            Alu::Add => mem.wrapping_add(reg),
            Alu::Adc => mem.wrapping_add(reg),
            Alu::Sub => mem.wrapping_sub(reg),
            Alu::Sbb => mem.wrapping_sub(reg),
        }
    }
}

/// What a decoded instruction does to the trapped MMIO location.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// `mov m,r` / `movnti` -- store `size` bytes from x86 gpr `gpr`.
    Write { gpr: u8, size: u8 },
    /// `mov m,imm` -- store `size` bytes of `imm` (already sign-extended).
    WriteImm { imm: u64, size: u8 },
    /// `mov r,m` -- load `size` bytes, zero-extended into gpr per the
    /// ISA rule (32-bit destinations clear the upper half; 16-bit
    /// destinations preserve bits above the written window).
    Read { gpr: u8, size: u8 },
    /// `movzx`/`movsx r,m{8,16}` -- load, extend to `dest_size`,
    /// zero-extend into the gpr for 32-bit destinations.
    ReadExt { gpr: u8, src_size: u8, dest_size: u8, sign: bool },
    /// RMW `alu m,r` -- read `size` bytes, write `alu(mem,gpr)`.
    /// The ADC/SBB forms use the (stale) carry-in of 0 -- named bound,
    /// RFLAGS is not recomputed for trapped memory ops.
    Rmw { alu: Alu, gpr: u8, size: u8 },
    /// `xchg m,r` / `cmpxchg m,r` -- read then write. `xchg` writes
    /// the gpr unconditionally; `cmpxchg` writes only when
    /// `rax == mem` (guest-visible flag updates stay a named bound --
    /// the write side carries the model semantics).
    Xchg { gpr: u8, size: u8, compare: bool },
}

/// Decoded instruction: byte length + semantics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Insn {
    pub len: u8,
    pub op: Op,
}

fn rex_w(rex: u8) -> bool {
    rex & 0x08 != 0
}
fn rex_r(rex: u8) -> u8 {
    (rex & 0x04) >> 2
}

/// Decode `bytes` (up to 15, as fetched at the guest RIP) for the
/// MMIO-access subset. Returns `None` when the instruction is outside
/// the modeled set -- the caller treats that as a named bound.
pub fn decode(bytes: &[u8; 15], have: usize) -> Option<Insn> {
    let mut i = 0usize;
    let mut osize16 = false;
    let mut asize = false;
    let mut rex: u8 = 0;
    // Legacy prefixes -- repeatable; order-insensitive.
    loop {
        if i >= have || i >= 15 {
            return None;
        }
        match bytes[i] {
            0x66 => osize16 = true,
            0x67 => asize = true,
            0x26 | 0x2E | 0x36 | 0x3E | 0x64 | 0x65 | 0xF0 | 0xF2 | 0xF3 => {}
            0x40..=0x4F => {
                rex = bytes[i];
                i += 1;
                break;
            }
            _ => break,
        }
        i += 1;
    }
    if i >= have {
        return None;
    }
    // Operand size for the word-sized forms: 64-bit mode defaults to
    // 32, REX.W widens to 64, 0x66 narrows to 16.
    let osize: u8 = if rex_w(rex) {
        8
    } else if osize16 {
        2
    } else {
        4
    };
    let _ = asize; // only 64-bit addressing supported; noted bound.

    let op0 = bytes[i];
    i += 1;

    if op0 == 0x0F {
        // Two-byte opcode space.
        if i >= have {
            return None;
        }
        let op1 = bytes[i];
        i += 1;
        return match op1 {
            // movzx r, m8/m16 ; movsx r, m8/m16 ; movnti m, r ; cmpxchg
            0xB6 | 0xB7 | 0xBE | 0xBF | 0xC3 | 0xB0 | 0xB1 => {
                let (modrm_off, _mod, _rm, disp_len) = modrm(bytes, i, have)?;
                let reg = ((bytes[modrm_off] >> 3) & 7) | (rex_r(rex) << 3);
                let len = modrm_off + 1 + disp_len;
                let op = match op1 {
                    0xB6 | 0xB7 => Op::ReadExt {
                        gpr: reg,
                        src_size: if op1 == 0xB6 { 1 } else { 2 },
                        dest_size: osize,
                        sign: false,
                    },
                    0xBE | 0xBF => Op::ReadExt {
                        gpr: reg,
                        src_size: if op1 == 0xBE { 1 } else { 2 },
                        dest_size: osize,
                        sign: true,
                    },
                    0xC3 => Op::Write {
                        gpr: reg,
                        size: osize,
                    },
                    0xB0 => Op::Xchg {
                        gpr: reg,
                        size: 1,
                        compare: true,
                    },
                    _ => Op::Xchg {
                        gpr: reg,
                        size: osize,
                        compare: true,
                    },
                };
                if len > 15 {
                    return None;
                }
                Some(Insn {
                    len: len as u8,
                    op,
                })
            }
            _ => None,
        };
    }

    match op0 {
        // moffs forms -- absolute address; MMIO trapping cares only
        // about direction/size (the GPA came from the fault itself).
        0xA0 => {
            let len = i + 8;
            if len > have {
                return None;
            }
            Some(Insn {
                len: len as u8,
                op: Op::Read {
                    gpr: 0,
                    size: 1,
                },
            })
        }
        0xA1 => {
            let len = i + 8;
            if len > have {
                return None;
            }
            Some(Insn {
                len: len as u8,
                op: Op::Read { gpr: 0, size: osize },
            })
        }
        0xA2 => {
            let len = i + 8;
            if len > have {
                return None;
            }
            Some(Insn {
                len: len as u8,
                op: Op::Write { gpr: 0, size: 1 },
            })
        }
        0xA3 => {
            let len = i + 8;
            if len > have {
                return None;
            }
            Some(Insn {
                len: len as u8,
                op: Op::Write { gpr: 0, size: osize },
            })
        }
        0x88 | 0x89 | 0x8A | 0x8B | 0x87 | 0x01 | 0x09 | 0x11 | 0x19 | 0x21 | 0x29 | 0x31 => {
            let (modrm_off, _mod, _rm, disp_len) = modrm(bytes, i, have)?;
            let reg = ((bytes[modrm_off] >> 3) & 7) | (rex_r(rex) << 3);
            let len = modrm_off + 1 + disp_len;
            if len > 15 {
                return None;
            }
            let size = if op0 & 1 == 0 { 1 } else { osize };
            let op = match op0 {
                0x88 | 0x89 => Op::Write { gpr: reg, size },
                0x8A | 0x8B => Op::Read { gpr: reg, size },
                0x87 => Op::Xchg {
                    gpr: reg,
                    size,
                    compare: false,
                },
                0x01 => Op::Rmw {
                    alu: Alu::Add,
                    gpr: reg,
                    size,
                },
                0x09 => Op::Rmw {
                    alu: Alu::Or,
                    gpr: reg,
                    size,
                },
                0x11 => Op::Rmw {
                    alu: Alu::Adc,
                    gpr: reg,
                    size,
                },
                0x19 => Op::Rmw {
                    alu: Alu::Sbb,
                    gpr: reg,
                    size,
                },
                0x21 => Op::Rmw {
                    alu: Alu::And,
                    gpr: reg,
                    size,
                },
                0x29 => Op::Rmw {
                    alu: Alu::Sub,
                    gpr: reg,
                    size,
                },
                _ => Op::Rmw {
                    alu: Alu::Xor,
                    gpr: reg,
                    size,
                },
            };
            Some(Insn {
                len: len as u8,
                op,
            })
        }
        0xC6 | 0xC7 => {
            let (modrm_off, _mod, _rm, disp_len) = modrm(bytes, i, have)?;
            if (bytes[modrm_off] >> 3) & 7 != 0 {
                return None; // group /1+ -- not mov
            }
            let size = if op0 == 0xC6 { 1u8 } else { osize };
            let imm_len = if op0 == 0xC6 { 1usize } else { 4usize };
            let end = modrm_off + 1 + disp_len;
            let len = end + imm_len;
            if len > have || len > 15 {
                return None;
            }
            let mut imm: u64 = 0;
            for k in 0..imm_len {
                imm |= (bytes[end + k] as u64) << (8 * k);
            }
            // imm32 sign-extends to the operand width like the ISA does.
            if op0 == 0xC7 && size == 8 {
                imm = ((imm as u32) as i32) as i64 as u64;
            }
            Some(Insn {
                len: len as u8,
                op: Op::WriteImm { imm, size },
            })
        }
        _ => None,
    }
}

/// Parse ModRM + optional SIB + displacement at `off`. Returns
/// `(modrm_index, mod, rm, disp_len)`; `disp_len` folds the SIB byte
/// into itself is not needed -- callers want total trailing bytes.
fn modrm(bytes: &[u8; 15], off: usize, have: usize) -> Option<(usize, u8, u8, usize)> {
    if off >= have {
        return None;
    }
    let m = bytes[off];
    let mode = m >> 6;
    let rm = m & 7;
    if mode == 3 {
        return None; // register-register: not an MMIO form
    }
    let mut idx = off + 1;
    let mut disp: usize = match mode {
        0 => 0,
        1 => 1,
        _ => 4,
    };
    if rm == 4 {
        // SIB byte.
        if idx >= have {
            return None;
        }
        let sib = bytes[idx];
        idx += 1;
        if mode == 0 && (sib & 7) == 5 {
            disp = 4; // SIB.base == 5 under mod 0 is disp32-only.
        }
    } else if mode == 0 && rm == 5 {
        disp = 4; // RIP-relative -- legal MMIO form, displacement only.
    }
    if idx + disp > have {
        return None;
    }
    Some((off, mode, rm, (idx - off - 1) + disp))
}
