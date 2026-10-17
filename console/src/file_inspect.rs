//! Streaming POSIX cksum and a retained, stamped metadata view; no mutation.
use crate::{
    canvas::{self, Paint, Pixels},
    controls,
    files::{Root, Row},
    layout::Rect,
    theme::Theme,
};
use userland_rt::streams::Error;
pub const OPEN: Rect = Rect::new(376, 108, 132, 28);
pub const CLOSE: Rect = Rect::new(594, 430, 132, 28);
pub const REFRESH: Rect = Rect::new(442, 430, 140, 28);
#[derive(Clone, Copy)]
pub struct Report {
    pub bytes: u64,
    pub crc: u32,
    pub error: Option<Error>,
}
impl Report {
    pub fn failed(error: Error) -> Self {
        Self {
            bytes: 0,
            crc: 0,
            error: Some(error),
        }
    }
}
pub struct Scanner {
    crc: u32,
    bytes: u64,
}
impl Scanner {
    pub const fn new() -> Self {
        Self { crc: 0, bytes: 0 }
    }
    pub fn append(&mut self, bytes: &[u8]) -> Result<(), Error> {
        if bytes.len() as u64 > userland_rt::streams::FILE_MAX - self.bytes {
            return Err(Error::TooLarge);
        }
        for &byte in bytes {
            self.crc = update(self.crc, byte);
        }
        self.bytes += bytes.len() as u64;
        Ok(())
    }
    pub fn finish(self, result: Result<u64, Error>) -> Report {
        match result {
            Ok(count) if count == self.bytes => {
                let (mut length, mut crc) = (count, self.crc);
                while length != 0 {
                    crc = update(crc, length as u8);
                    length >>= 8;
                }
                Report {
                    bytes: count,
                    crc: !crc,
                    error: None,
                }
            }
            Ok(_) => Report::failed(Error::Protocol),
            Err(error) => Report::failed(error),
        }
    }
}
fn update(mut crc: u32, byte: u8) -> u32 {
    crc ^= u32::from(byte) << 24;
    for _ in 0..8 {
        crc = if crc & 0x8000_0000 != 0 {
            (crc << 1) ^ 0x04c1_1db7
        } else {
            crc << 1
        };
    }
    crc
}
pub struct Inspection {
    pub root: Root,
    pub row: Row,
    pub token: usize,
    pub result: Option<Report>,
}
impl Inspection {
    pub const fn new(root: Root, row: Row, token: usize) -> Self {
        Self {
            root,
            row,
            token,
            result: None,
        }
    }
    pub fn complete(&mut self, token: usize, mut report: Report) -> bool {
        if token != self.token || self.result.is_some() {
            return false;
        }
        if report.error.is_none() && report.bytes != self.row.size {
            report = Report::failed(Error::Protocol);
        }
        self.result = Some(report);
        true
    }
    #[inline(never)]
    pub fn paint(&self, pixels: &mut impl Pixels, theme: &Theme) {
        let p = &theme.palette;
        canvas::rect(pixels, 188, 142, 568, 320, Paint::Solid(p.paper));
        controls::text(pixels, theme, 208, 152, b"Propriedades do ficheiro", false);
        controls::name_label(
            pixels,
            208,
            186,
            self.row.name(),
            510,
            p.ink,
            Paint::Solid(p.paper),
        );
        controls::text(pixels, theme, 208, 220, b"Local", true);
        controls::text(pixels, theme, 392, 220, self.root.path().as_bytes(), false);
        controls::text(pixels, theme, 208, 250, b"Tamanho em bytes", true);
        controls::number(pixels, theme, 392, 250, self.row.size);
        controls::text(pixels, theme, 208, 280, b"Acesso", true);
        controls::text(
            pixels,
            theme,
            392,
            280,
            if self.root == Root::Disk {
                b"Apenas leitura"
            } else {
                b"RAM da sessao"
            },
            false,
        );
        controls::text(pixels, theme, 208, 310, b"Execucao autorizada", true);
        controls::text(
            pixels,
            theme,
            392,
            310,
            if self.row.executable { b"Sim" } else { b"Nao" },
            false,
        );
        controls::text(pixels, theme, 208, 344, b"Checksum POSIX", true);
        match self.result {
            Some(Report {
                crc, error: None, ..
            }) => controls::number(pixels, theme, 392, 344, crc as u64),
            Some(Report {
                error: Some(error), ..
            }) => controls::text(pixels, theme, 392, 344, error.name().as_bytes(), false),
            _ => controls::text(
                pixels,
                theme,
                392,
                344,
                b"A ler o ficheiro completo...",
                true,
            ),
        }
        controls::text(
            pixels,
            theme,
            208,
            382,
            b"Leitura completa de ficheiros ate 64 KiB.",
            true,
        );
        controls::button(pixels, theme, REFRESH, b"Recalcular (R)", false);
        controls::button(pixels, theme, CLOSE, b"Voltar (Esc)", false);
    }
}
