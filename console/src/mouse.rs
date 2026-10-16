//! Bounded PS/2 auxiliary initialization and standard three-byte packet decoding.
//! Uses the existing controller ports; IRQ12 stays disabled and READ polls input.
use crate::layout::{HEIGHT, WIDTH};

pub const INITIAL: (usize, usize) = (12, 36);
const WAIT_BOUND: usize = 16_384;

pub trait Controller {
    fn status(&mut self) -> u8;
    fn data(&mut self) -> u8;
    fn command(&mut self, byte: u8);
    fn send(&mut self, byte: u8);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitError {
    Busy,
    Timeout,
    Source,
    Data,
    Ack,
    Device,
}

fn command(io: &mut impl Controller, byte: u8) -> Result<(), InitError> {
    for _ in 0..WAIT_BOUND {
        if io.status() & 2 == 0 {
            io.command(byte);
            return Ok(());
        }
    }
    Err(InitError::Busy)
}

fn send(io: &mut impl Controller, byte: u8) -> Result<(), InitError> {
    for _ in 0..WAIT_BOUND {
        if io.status() & 2 == 0 {
            io.send(byte);
            return Ok(());
        }
    }
    Err(InitError::Busy)
}

fn response(io: &mut impl Controller, auxiliary: bool) -> Result<u8, InitError> {
    for _ in 0..WAIT_BOUND {
        let status = io.status();
        if status & 1 == 0 {
            continue;
        }
        let byte = io.data();
        if status & 0xc0 != 0 {
            return Err(InitError::Data);
        }
        if (status & 0x20 != 0) != auxiliary {
            return Err(InitError::Source);
        }
        return Ok(byte);
    }
    Err(InitError::Timeout)
}

fn auxiliary(io: &mut impl Controller, byte: u8) -> Result<(), InitError> {
    command(io, 0xd4)?;
    send(io, byte)?;
    if response(io, true)? != 0xfa {
        return Err(InitError::Ack);
    }
    Ok(())
}

pub fn initialize(io: &mut impl Controller) -> Result<(), InitError> {
    command(io, 0x20)?;
    let original = response(io, false)?;
    let result = (|| {
        // Preserve keyboard/translation/system bits, enable AUX clock, mask IRQ12.
        command(io, 0x60)?;
        send(io, original & !0x22)?;
        command(io, 0xa8)?;
        auxiliary(io, 0xff)?;
        if response(io, true)? != 0xaa || response(io, true)? != 0 {
            return Err(InitError::Device);
        }
        auxiliary(io, 0xf4)?;
        Ok(())
    })();
    if result.is_err() {
        // Best-effort bounded fallback: stop AUX, retain keyboard and mask IRQ12.
        let _ = command(io, 0xa7);
        if command(io, 0x60).is_ok() {
            let _ = send(io, (original | 0x20) & !2);
        }
    }
    result
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Update {
    pub x: usize,
    pub y: usize,
    pub left_pressed: bool,
}

pub struct Mouse {
    packet: [u8; 3],
    used: usize,
    x: usize,
    y: usize,
    buttons: u8,
    cancelled: bool,
}

impl Mouse {
    pub const fn new() -> Self {
        Self {
            packet: [0; 3],
            used: 0,
            x: INITIAL.0,
            y: INITIAL.1,
            buttons: 0,
            cancelled: false,
        }
    }

    pub fn reset_packet(&mut self) {
        self.used = 0;
        self.cancelled |= self.buttons & 1 != 0;
    }
    pub fn held(&self) -> bool {
        self.buttons & 1 != 0
    }
    pub fn take_cancelled(&mut self) -> bool {
        core::mem::take(&mut self.cancelled)
    }

    pub fn feed(&mut self, byte: u8) -> Option<Update> {
        if self.used == 0 && byte & 8 == 0 {
            return None;
        }
        self.packet[self.used] = byte;
        self.used += 1;
        if self.used != 3 {
            return None;
        }
        self.used = 0;
        let flags = self.packet[0];
        let pressed = flags & 1 != 0 && self.buttons & 1 == 0;
        self.buttons = flags & 7;
        // Overflow does not move or activate a control; hold state still advances.
        if flags & 0xc0 != 0 {
            self.cancelled = true;
            return None;
        }
        let dx = i32::from(self.packet[1]) - if flags & 0x10 != 0 { 256 } else { 0 };
        let dy = i32::from(self.packet[2]) - if flags & 0x20 != 0 { 256 } else { 0 };
        self.x = (self.x as i32 + dx).clamp(0, WIDTH as i32 - 1) as usize;
        self.y = (self.y as i32 - dy).clamp(0, HEIGHT as i32 - 1) as usize;
        Some(Update {
            x: self.x,
            y: self.y,
            left_pressed: pressed,
        })
    }
}
