//! `WeightsSource` — where a `GgufModel` reads its weight bytes.
//!
//! The staged path (`Staged`) slices the whole initramfs/grant-resident
//! blob exactly as before; the streamed path (`Pulled`) serves the same
//! byte ranges on demand through ONE bounded window refilled by a
//! caller-supplied fetch leg — the domain's armed-pull discipline
//! (SEEK + `D3_VFS_READ_BULK` + `D3_OP_NEXT` drain) or, host-side, an
//! ordinary slice copy. The forward pass is byte-identical either way:
//! every dequant row's encoded bytes land in the row scratch first,
//! never a borrowed file slice.
//!
//! `Pulled` is generic over the fetch leg so the IPC shape lives
//! outside this crate — the decode path sees only `read_at`.

use crate::error::DecodeError;

/// A source of weight bytes addressable by absolute file offset.
pub trait WeightsSource {
    /// Total file bytes the source serves.
    fn file_len(&self) -> u64;
    /// Fill `dst` with `dst.len()` bytes at `off` — `Truncated` when the
    /// range reaches past `file_len`, `Io` when the fetch leg fails.
    fn read_at(&mut self, off: u64, dst: &mut [u8]) -> Result<(), DecodeError>;
}

/// The whole blob resident in memory — today's staged shape, zero
/// copies beyond what the dequant already did.
pub struct Staged<'f> {
    file: &'f [u8],
}

impl<'f> Staged<'f> {
    pub fn new(file: &'f [u8]) -> Self {
        Self { file }
    }
}

impl<'f> WeightsSource for Staged<'f> {
    fn file_len(&self) -> u64 {
        self.file.len() as u64
    }
    fn read_at(&mut self, off: u64, dst: &mut [u8]) -> Result<(), DecodeError> {
        let start = usize::try_from(off).map_err(|_| DecodeError::Truncated)?;
        let end = start
            .checked_add(dst.len())
            .ok_or(DecodeError::Truncated)?;
        if end > self.file.len() {
            return Err(DecodeError::Truncated);
        }
        dst.copy_from_slice(&self.file[start..end]);
        Ok(())
    }
}

/// An on-demand source: one bounded window scratch, refilled through a
/// `fetch(off, &mut [u8])` leg that delivers exactly the requested
/// span or fails. Sequential reads (the matvec row walk) share a
/// window until it is spent; a miss refills at the requested offset.
/// `fetch` receives `want` bytes — the fetch leg clamps at EOF itself
/// (`pull_bounded` drains the armed window honestly; a short fill is
/// the fetch's `Err`, never silent padding).
pub struct Pulled<'w, F> {
    fetch: F,
    len: u64,
    win: &'w mut [u8],
    win_off: u64,
    win_len: usize,
    /// Bound census for the pins: served `read_at` calls, window
    /// refills (each one `fetch` leg — the domain's armed-pull arm),
    /// and fetch-leg refusals.
    pub reads: u64,
    pub pulls: u64,
    pub refusals: u64,
}

impl<'w, F> Pulled<'w, F> {
    /// `fetch(off, dst)` fills `dst` from `off` or returns a refusal
    /// word/code — mapped to `DecodeError::Io` here.
    pub fn new(
        len: u64,
        win: &'w mut [u8],
        fetch: F,
    ) -> Self
    where
        F: FnMut(u64, &mut [u8]) -> Result<(), u64>,
    {
        Self {
            fetch,
            len,
            win,
            win_off: 0,
            win_len: 0,
            reads: 0,
            pulls: 0,
            refusals: 0,
        }
    }

    pub fn window_bound(&self) -> usize {
        self.win.len()
    }
}

impl<'w, F> WeightsSource for Pulled<'w, F>
where
    F: FnMut(u64, &mut [u8]) -> Result<(), u64>,
{
    fn file_len(&self) -> u64 {
        self.len
    }

    fn read_at(&mut self, off: u64, dst: &mut [u8]) -> Result<(), DecodeError> {
        self.reads += 1;
        let end = off
            .checked_add(dst.len() as u64)
            .ok_or(DecodeError::Truncated)?;
        if end > self.len {
            return Err(DecodeError::Truncated);
        }
        if dst.len() > self.win.len() {
            // A read wider than the armed window can never be served
            // honestly — fail closed, never stream the residue.
            self.refusals += 1;
            return Err(DecodeError::BufferTooSmall);
        }
        let covered =
            off >= self.win_off && end <= self.win_off + self.win_len as u64;
        if !covered {
            // Refill at the requested offset — the tail clamps at EOF
            // so the window is as wide as the file allows.
            self.pulls += 1;
            let want = (self.len - off).min(self.win.len() as u64) as usize;
            (self.fetch)(off, &mut self.win[..want]).map_err(|_| {
                self.refusals += 1;
                DecodeError::Io
            })?;
            self.win_off = off;
            self.win_len = want;
        }
        let lo = (off - self.win_off) as usize;
        dst.copy_from_slice(&self.win[lo..lo + dst.len()]);
        Ok(())
    }
}
