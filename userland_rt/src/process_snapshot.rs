//! Read-only, complete PM LIST snapshots. No launch, kill or acknowledgement.
use crate::streams::{Error as WireError, Transport, call};
use veridian_shared::spawn_contract as sc;

/// Current PM table capacity. A larger provider refuses before any row escapes.
pub const MAX: usize = 20;
const CALL_US: u64 = 1_000_000;
const TOTAL_US: u64 = 60_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Wire(WireError),
    Refused(u64),
}
impl Error {
    pub fn name(self) -> &'static str {
        match self {
            Self::Wire(error) => error.name(),
            Self::Refused(sc::SPAWN_ERR_BUSY) => "busy",
            Self::Refused(sc::SPAWN_ERR_UNSUPPORTED_VERSION) => "unsupported-version",
            Self::Refused(_) => "pm-refused",
        }
    }
}
impl From<WireError> for Error {
    fn from(error: WireError) -> Self {
        Self::Wire(error)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub pid: u64,
    pub state: u32,
    pub code: u32,
    pub name: [u8; 32],
}
impl Row {
    pub const EMPTY: Self = Self {
        pid: 0,
        state: 0,
        code: 0,
        name: [0; 32],
    };
    pub fn name(&self) -> &[u8] {
        &self.name[..self.name.iter().position(|&b| b == 0).unwrap_or(32)]
    }
    pub fn live(&self) -> bool {
        u64::from(self.state) == sc::SPAWN_STATE_LIVE
    }
    pub fn state_name(&self) -> &'static [u8] {
        match u64::from(self.state) {
            sc::SPAWN_STATE_LIVE => b"Ativo",
            sc::SPAWN_STATE_EXITED => b"Terminado",
            sc::SPAWN_STATE_KILLED => b"Interrompido",
            sc::SPAWN_STATE_FAULTED => b"Falha",
            _ => b"Desconhecido",
        }
    }
    fn decode(words: [u64; sc::SPAWN_ROW_WORDS]) -> Result<Self, Error> {
        let mut row = Self {
            pid: words[0],
            state: words[1] as u32,
            code: (words[1] >> 32) as u32,
            ..Self::EMPTY
        };
        for (i, word) in words[2..].iter().enumerate() {
            row.name[i * 8..i * 8 + 8].copy_from_slice(&word.to_le_bytes());
        }
        let len = row.name().len();
        if row.pid == 0
            || row.pid > u64::from(u32::MAX)
            || !(1..=4).contains(&row.state)
            || (row.live() && row.code != 0)
            || len == 0
            || !row.name()[..len].iter().all(|b| (32..=126).contains(b))
            || row.name[len..].iter().any(|&b| b != 0)
        {
            return Err(WireError::Protocol.into());
        }
        Ok(row)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub rows: [Row; MAX],
    pub len: usize,
    pub observed_us: u64,
}
impl Snapshot {
    pub const EMPTY: Self = Self {
        rows: [Row::EMPTY; MAX],
        len: 0,
        observed_us: 0,
    };
}
fn reply(word: u64) -> Result<u64, Error> {
    if word as u32 as u64 == sc::SPAWN_OP_ERR {
        Err(Error::Refused(word >> 32))
    } else {
        Ok(word)
    }
}

pub fn list<T: Transport>(transport: &mut T) -> Result<Snapshot, Error> {
    let end = transport
        .now_us()
        .checked_add(TOTAL_US)
        .ok_or(WireError::Deadline)?;
    let ep = transport.lookup("pm", CALL_US)?;
    let mut epoch_possible = true;
    let result = (|| {
        let hello = call(
            transport,
            ep,
            &[sc::SPAWN_OP_HELLO, 1 | (1 << 32), 0, 0, 0, 0, 0, 0],
            end,
        )?;
        if hello as u32 as u64 == sc::SPAWN_OP_ERR {
            epoch_possible = false;
            return Err(Error::Refused(hello >> 32));
        }
        if hello != sc::SPAWN_OP_ACK | (1 << 32) {
            return Err(WireError::Protocol.into());
        }
        let count = reply(call(
            transport,
            ep,
            &[sc::SPAWN_OP_LIST, 0, 0, 0, 0, 0, 0, 0],
            end,
        )?)?;
        if count as u32 as u64 != sc::SPAWN_OP_ACK {
            return Err(WireError::Protocol.into());
        }
        let len = (count >> 32) as usize;
        if len > MAX {
            return Err(WireError::TooLarge.into());
        }
        let mut snapshot = Snapshot {
            len,
            ..Snapshot::EMPTY
        };
        for index in 0..len {
            let mut words = [0; sc::SPAWN_ROW_WORDS];
            for word in &mut words {
                *word = call(
                    transport,
                    ep,
                    &[sc::SPAWN_OP_NEXT, 0, 0, 0, 0, 0, 0, 0],
                    end,
                )?;
                // Exact bare sentinels inside the admitted window are ambiguous.
                // Typed-looking payload words remain literal row data.
                if *word == sc::SPAWN_OP_DONE || *word == sc::SPAWN_OP_ERR {
                    return Err(WireError::Protocol.into());
                }
            }
            let row = Row::decode(words)?;
            if index > 0 && row.pid <= snapshot.rows[index - 1].pid {
                return Err(WireError::Protocol.into());
            }
            snapshot.rows[index] = row;
        }
        if reply(call(
            transport,
            ep,
            &[sc::SPAWN_OP_NEXT, 0, 0, 0, 0, 0, 0, 0],
            end,
        )?)? != sc::SPAWN_OP_DONE
        {
            return Err(WireError::Protocol.into());
        }
        snapshot.observed_us = transport.now_us();
        Ok(snapshot)
    })();
    let closed = !epoch_possible
        || transport.call(ep, &[sc::SPAWN_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0], CALL_US)
            == sc::SPAWN_OP_ACK;
    let revoked = transport.revoke(ep).is_ok();
    match result {
        Ok(_) if !closed || !revoked => Err(WireError::Cleanup.into()),
        other => other,
    }
}
