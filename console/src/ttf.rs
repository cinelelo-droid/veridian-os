//! AQ05: bounded no_std TrueType (`glyf`) reader.
//!
//! Reads only what proportional UI text needs: `head`, `hhea`, `maxp`,
//! `hmtx`, `cmap` (formats 4 and 12), `loca`/`glyf` (simple and composite
//! quadratic outlines) and pair kerning from `GPOS` (PairPos formats 1/2,
//! also behind Extension lookups) or a legacy `kern` format 0 table.
//! Every read is bounds-checked and returns `None`/0 on malformed data;
//! there is no allocation and no floating point. The outline walk follows
//! the implicit on-curve midpoint rules used by ttf-parser (MIT/Apache-2.0,
//! see docs/aqua/THIRD_PARTY.md).

#[inline]
fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    let bytes = data.get(at..at.checked_add(2)?)?;
    Some(u16::from_be_bytes([bytes[0], bytes[1]]))
}

#[inline]
fn i16_at(data: &[u8], at: usize) -> Option<i16> {
    u16_at(data, at).map(|v| v as i16)
}

#[inline]
fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    let bytes = data.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

/// Receives an outline in font units, y up.
pub trait OutlineSink {
    fn move_to(&mut self, x: i32, y: i32);
    fn line_to(&mut self, x: i32, y: i32);
    fn quad_to(&mut self, cx: i32, cy: i32, x: i32, y: i32);
    fn close(&mut self);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x_min: i16,
    pub y_min: i16,
    pub x_max: i16,
    pub y_max: i16,
}

/// 2x2 matrix in F2Dot14 plus an offset in font units.
#[derive(Clone, Copy)]
struct Transform {
    xx: i32,
    yx: i32,
    xy: i32,
    yy: i32,
    dx: i32,
    dy: i32,
}

impl Transform {
    const IDENTITY: Self = Self {
        xx: 1 << 14,
        yx: 0,
        xy: 0,
        yy: 1 << 14,
        dx: 0,
        dy: 0,
    };

    fn apply(&self, x: i32, y: i32) -> (i32, i32) {
        let tx = (i64::from(x) * i64::from(self.xx) + i64::from(y) * i64::from(self.xy)) >> 14;
        let ty = (i64::from(x) * i64::from(self.yx) + i64::from(y) * i64::from(self.yy)) >> 14;
        (tx as i32 + self.dx, ty as i32 + self.dy)
    }

    /// `self` applied after `inner`.
    fn then(&self, inner: &Self) -> Self {
        let m = |a: i32, b: i32| ((i64::from(a) * i64::from(b)) >> 14) as i32;
        let (dx, dy) = self.apply(inner.dx, inner.dy);
        Self {
            xx: m(self.xx, inner.xx) + m(self.xy, inner.yx),
            xy: m(self.xx, inner.xy) + m(self.xy, inner.yy),
            yx: m(self.yx, inner.xx) + m(self.yy, inner.yx),
            yy: m(self.yx, inner.xy) + m(self.yy, inner.yy),
            dx,
            dy,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Face {
    data: &'static [u8],
    glyf: (usize, usize),
    loca: (usize, usize),
    hmtx: (usize, usize),
    cmap: usize,
    cmap_format: u16,
    gpos: Option<(usize, usize)>,
    kern: Option<(usize, usize)>,
    long_loca: bool,
    pub glyph_count: u16,
    h_metrics: u16,
    pub units_per_em: u16,
    pub ascender: i16,
    pub descender: i16,
    pub line_gap: i16,
}

/// Maximum composite nesting followed; deeper components are ignored.
const MAX_DEPTH: u8 = 4;

impl Face {
    pub fn parse(data: &'static [u8]) -> Option<Self> {
        let version = u32_at(data, 0)?;
        if version != 0x0001_0000 && version != u32::from_be_bytes(*b"true") {
            return None;
        }
        let tables = usize::from(u16_at(data, 4)?);
        let find = |tag: &[u8; 4]| -> Option<(usize, usize)> {
            for index in 0..tables {
                let record = 12 + index * 16;
                if data.get(record..record + 4)? == tag {
                    let offset = u32_at(data, record + 8)? as usize;
                    let length = u32_at(data, record + 12)? as usize;
                    if offset.checked_add(length)? > data.len() {
                        return None;
                    }
                    return Some((offset, length));
                }
            }
            None
        };
        let (head, head_len) = find(b"head")?;
        let (hhea, _) = find(b"hhea")?;
        let (maxp, _) = find(b"maxp")?;
        let (cmap, _) = find(b"cmap")?;
        if head_len < 54 {
            return None;
        }
        let units_per_em = u16_at(data, head + 18)?;
        if !(16..=16384).contains(&units_per_em) {
            return None;
        }
        let long_loca = i16_at(data, head + 50)? == 1;
        let glyph_count = u16_at(data, maxp + 4)?;
        let h_metrics = u16_at(data, hhea + 34)?;
        if h_metrics == 0 || h_metrics > glyph_count {
            return None;
        }
        let (subtable, cmap_format) = Self::pick_cmap(data, cmap)?;
        let face = Self {
            data,
            glyf: find(b"glyf")?,
            loca: find(b"loca")?,
            hmtx: find(b"hmtx")?,
            cmap: subtable,
            cmap_format,
            gpos: find(b"GPOS"),
            kern: find(b"kern"),
            long_loca,
            glyph_count,
            h_metrics,
            units_per_em,
            ascender: i16_at(data, hhea + 4)?,
            descender: i16_at(data, hhea + 6)?,
            line_gap: i16_at(data, hhea + 8)?,
        };
        if face.hmtx.1 < usize::from(h_metrics) * 4 {
            return None;
        }
        let loca_entry = if long_loca { 4 } else { 2 };
        if face.loca.1 < (usize::from(glyph_count) + 1) * loca_entry {
            return None;
        }
        Some(face)
    }

    fn pick_cmap(data: &[u8], cmap: usize) -> Option<(usize, u16)> {
        let count = usize::from(u16_at(data, cmap + 2)?);
        let mut best: Option<(usize, u16, u8)> = None;
        for index in 0..count {
            let record = cmap + 4 + index * 8;
            let platform = u16_at(data, record)?;
            let encoding = u16_at(data, record + 2)?;
            let offset = cmap + u32_at(data, record + 4)? as usize;
            let format = u16_at(data, offset)?;
            let rank = match (platform, encoding, format) {
                (3, 10, 12) | (0, 4, 12) | (0, 6, 12) => 3,
                (3, 1, 4) | (0, 3, 4) | (0, 1, 4) | (0, 0, 4) => 2,
                _ => 0,
            };
            if rank > best.map_or(0, |b| b.2) {
                best = Some((offset, format, rank));
            }
        }
        best.map(|(offset, format, _)| (offset, format))
    }

    /// Glyph id for a Unicode scalar; 0 (`.notdef`) when unmapped.
    pub fn glyph_index(&self, code: u32) -> u16 {
        self.lookup_cmap(code).unwrap_or(0)
    }

    fn lookup_cmap(&self, code: u32) -> Option<u16> {
        let data = self.data;
        let table = self.cmap;
        if self.cmap_format == 12 {
            let groups = u32_at(data, table + 12)? as usize;
            let (mut low, mut high) = (0usize, groups);
            while low < high {
                let mid = (low + high) / 2;
                let group = table + 16 + mid * 12;
                let start = u32_at(data, group)?;
                let end = u32_at(data, group + 4)?;
                if code < start {
                    high = mid;
                } else if code > end {
                    low = mid + 1;
                } else {
                    let glyph = u32_at(data, group + 8)?.checked_add(code - start)?;
                    return u16::try_from(glyph).ok();
                }
            }
            return None;
        }
        if code > 0xffff {
            return None;
        }
        let code = code as u16;
        let segments = usize::from(u16_at(data, table + 6)? / 2);
        let ends = table + 14;
        let starts = ends + segments * 2 + 2;
        let deltas = starts + segments * 2;
        let ranges = deltas + segments * 2;
        let (mut low, mut high) = (0usize, segments);
        while low < high {
            let mid = (low + high) / 2;
            let end = u16_at(data, ends + mid * 2)?;
            if end < code {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        if low >= segments {
            return None;
        }
        let start = u16_at(data, starts + low * 2)?;
        if code < start {
            return None;
        }
        let delta = u16_at(data, deltas + low * 2)?;
        let range_at = ranges + low * 2;
        let range = u16_at(data, range_at)?;
        if range == 0 {
            return Some(code.wrapping_add(delta));
        }
        let at = range_at + usize::from(range) + usize::from(code - start) * 2;
        let glyph = u16_at(data, at)?;
        (glyph != 0).then(|| glyph.wrapping_add(delta))
    }

    pub fn advance(&self, glyph: u16) -> u16 {
        let index = usize::from(glyph.min(self.h_metrics - 1));
        u16_at(self.data, self.hmtx.0 + index * 4).unwrap_or(0)
    }

    fn glyph_range(&self, glyph: u16) -> Option<(usize, usize)> {
        if glyph >= self.glyph_count {
            return None;
        }
        let index = usize::from(glyph);
        let (start, end) = if self.long_loca {
            (
                u32_at(self.data, self.loca.0 + index * 4)? as usize,
                u32_at(self.data, self.loca.0 + index * 4 + 4)? as usize,
            )
        } else {
            (
                usize::from(u16_at(self.data, self.loca.0 + index * 2)?) * 2,
                usize::from(u16_at(self.data, self.loca.0 + index * 2 + 2)?) * 2,
            )
        };
        if start >= end || end > self.glyf.1 {
            return None;
        }
        Some((self.glyf.0 + start, self.glyf.0 + end))
    }

    /// Glyph bounding box in font units; `None` for empty glyphs (space).
    pub fn bounds(&self, glyph: u16) -> Option<Rect> {
        let (start, _) = self.glyph_range(glyph)?;
        Some(Rect {
            x_min: i16_at(self.data, start + 2)?,
            y_min: i16_at(self.data, start + 4)?,
            x_max: i16_at(self.data, start + 6)?,
            y_max: i16_at(self.data, start + 8)?,
        })
    }

    /// Walks the glyph outline. Returns false for an empty or malformed glyph.
    pub fn outline(&self, glyph: u16, sink: &mut dyn OutlineSink) -> bool {
        self.outline_at(glyph, &Transform::IDENTITY, sink, 0)
            .unwrap_or(false)
    }

    fn outline_at(
        &self,
        glyph: u16,
        transform: &Transform,
        sink: &mut dyn OutlineSink,
        depth: u8,
    ) -> Option<bool> {
        let (start, end) = self.glyph_range(glyph)?;
        let data = self.data.get(start..end)?;
        let contours = i16_at(data, 0)?;
        if contours >= 0 {
            return simple_outline(data, contours as usize, transform, sink);
        }
        if depth >= MAX_DEPTH {
            return Some(false);
        }
        let mut at = 10;
        let mut drew = false;
        loop {
            let flags = u16_at(data, at)?;
            let component = u16_at(data, at + 2)?;
            at += 4;
            let (arg1, arg2) = if flags & 0x0001 != 0 {
                let a = i16_at(data, at)?;
                let b = i16_at(data, at + 2)?;
                at += 4;
                (i32::from(a), i32::from(b))
            } else {
                let a = *data.get(at)?;
                let b = *data.get(at + 1)?;
                at += 2;
                if flags & 0x0002 != 0 {
                    (i32::from(a as i8), i32::from(b as i8))
                } else {
                    (i32::from(a), i32::from(b))
                }
            };
            let mut local = Transform::IDENTITY;
            if flags & 0x0008 != 0 {
                let scale = i32::from(i16_at(data, at)?);
                at += 2;
                local.xx = scale;
                local.yy = scale;
            } else if flags & 0x0040 != 0 {
                local.xx = i32::from(i16_at(data, at)?);
                local.yy = i32::from(i16_at(data, at + 2)?);
                at += 4;
            } else if flags & 0x0080 != 0 {
                local.xx = i32::from(i16_at(data, at)?);
                local.yx = i32::from(i16_at(data, at + 2)?);
                local.xy = i32::from(i16_at(data, at + 4)?);
                local.yy = i32::from(i16_at(data, at + 6)?);
                at += 8;
            }
            // Point matching (ARGS_ARE_XY_VALUES clear) is not used by the
            // embedded font; such components keep a zero offset.
            if flags & 0x0002 != 0 {
                local.dx = arg1;
                local.dy = arg2;
            }
            let combined = transform.then(&local);
            if self
                .outline_at(component, &combined, sink, depth + 1)
                .unwrap_or(false)
            {
                drew = true;
            }
            if flags & 0x0020 == 0 {
                break;
            }
        }
        Some(drew)
    }

    /// Horizontal pair adjustment in font units (GPOS first, then `kern`).
    pub fn kerning(&self, left: u16, right: u16) -> i32 {
        if let Some((gpos, _)) = self.gpos {
            if let Some(value) = gpos_kerning(self.data, gpos, left, right) {
                return value;
            }
        }
        if let Some((kern, _)) = self.kern {
            return kern_table(self.data, kern, left, right).unwrap_or(0);
        }
        0
    }
}

fn simple_outline(
    data: &[u8],
    contours: usize,
    transform: &Transform,
    sink: &mut dyn OutlineSink,
) -> Option<bool> {
    if contours == 0 {
        return Some(false);
    }
    let ends = 10;
    let points = usize::from(u16_at(data, ends + (contours - 1) * 2)?) + 1;
    let instructions = usize::from(u16_at(data, ends + contours * 2)?);
    let flags_start = ends + contours * 2 + 2 + instructions;
    // Pass 1: find the x and y coordinate streams.
    let mut at = flags_start;
    let mut seen = 0usize;
    let mut x_bytes = 0usize;
    while seen < points {
        let flag = *data.get(at)?;
        at += 1;
        let mut repeat = 1usize;
        if flag & 0x08 != 0 {
            repeat += usize::from(*data.get(at)?);
            at += 1;
        }
        let size = if flag & 0x02 != 0 {
            1
        } else if flag & 0x10 != 0 {
            0
        } else {
            2
        };
        x_bytes += size * repeat;
        seen += repeat;
    }
    let x_start = at;
    let y_start = x_start + x_bytes;
    let mut stream = PointStream {
        data,
        flag_at: flags_start,
        flag: 0,
        repeat: 0,
        x_at: x_start,
        y_at: y_start,
        x: 0,
        y: 0,
    };
    let mut first_index = 0usize;
    for contour in 0..contours {
        let last = usize::from(u16_at(data, ends + contour * 2)?);
        if last < first_index || last >= points {
            return None;
        }
        let mut walker = ContourWalker::default();
        for _ in first_index..=last {
            let (x, y, on) = stream.next()?;
            let (x, y) = transform.apply(x, y);
            walker.push(sink, x, y, on);
        }
        walker.finish(sink);
        first_index = last + 1;
    }
    Some(true)
}

struct PointStream<'a> {
    data: &'a [u8],
    flag_at: usize,
    flag: u8,
    repeat: u8,
    x_at: usize,
    y_at: usize,
    x: i32,
    y: i32,
}

impl PointStream<'_> {
    fn next(&mut self) -> Option<(i32, i32, bool)> {
        if self.repeat == 0 {
            self.flag = *self.data.get(self.flag_at)?;
            self.flag_at += 1;
            if self.flag & 0x08 != 0 {
                self.repeat = *self.data.get(self.flag_at)?;
                self.flag_at += 1;
            }
        } else {
            self.repeat -= 1;
        }
        let flag = self.flag;
        if flag & 0x02 != 0 {
            let delta = i32::from(*self.data.get(self.x_at)?);
            self.x_at += 1;
            self.x += if flag & 0x10 != 0 { delta } else { -delta };
        } else if flag & 0x10 == 0 {
            self.x += i32::from(i16_at(self.data, self.x_at)?);
            self.x_at += 2;
        }
        if flag & 0x04 != 0 {
            let delta = i32::from(*self.data.get(self.y_at)?);
            self.y_at += 1;
            self.y += if flag & 0x20 != 0 { delta } else { -delta };
        } else if flag & 0x20 == 0 {
            self.y += i32::from(i16_at(self.data, self.y_at)?);
            self.y_at += 2;
        }
        Some((self.x, self.y, flag & 0x01 != 0))
    }
}

#[derive(Default)]
struct ContourWalker {
    first_on: Option<(i32, i32)>,
    first_off: Option<(i32, i32)>,
    last_off: Option<(i32, i32)>,
}

fn mid(a: (i32, i32), b: (i32, i32)) -> (i32, i32) {
    ((a.0 + b.0) / 2, (a.1 + b.1) / 2)
}

impl ContourWalker {
    fn push(&mut self, sink: &mut dyn OutlineSink, x: i32, y: i32, on: bool) {
        let point = (x, y);
        if self.first_on.is_none() {
            if on {
                self.first_on = Some(point);
                sink.move_to(x, y);
            } else if let Some(off) = self.first_off {
                let m = mid(off, point);
                self.first_on = Some(m);
                self.last_off = Some(point);
                sink.move_to(m.0, m.1);
            } else {
                self.first_off = Some(point);
            }
            return;
        }
        match (self.last_off, on) {
            (Some(off), true) => {
                self.last_off = None;
                sink.quad_to(off.0, off.1, x, y);
            }
            (Some(off), false) => {
                let m = mid(off, point);
                sink.quad_to(off.0, off.1, m.0, m.1);
                self.last_off = Some(point);
            }
            (None, true) => sink.line_to(x, y),
            (None, false) => self.last_off = Some(point),
        }
    }

    fn finish(self, sink: &mut dyn OutlineSink) {
        let Some(first_on) = self.first_on else {
            return;
        };
        if let Some(first_off) = self.first_off {
            if let Some(off) = self.last_off {
                let m = mid(off, first_off);
                sink.quad_to(off.0, off.1, m.0, m.1);
            }
            sink.quad_to(first_off.0, first_off.1, first_on.0, first_on.1);
        } else if let Some(off) = self.last_off {
            sink.quad_to(off.0, off.1, first_on.0, first_on.1);
        } else {
            sink.line_to(first_on.0, first_on.1);
        }
        sink.close();
    }
}

fn coverage_index(data: &[u8], table: usize, glyph: u16) -> Option<usize> {
    match u16_at(data, table)? {
        1 => {
            let count = usize::from(u16_at(data, table + 2)?);
            let (mut low, mut high) = (0usize, count);
            while low < high {
                let mid = (low + high) / 2;
                let value = u16_at(data, table + 4 + mid * 2)?;
                if value < glyph {
                    low = mid + 1;
                } else if value > glyph {
                    high = mid;
                } else {
                    return Some(mid);
                }
            }
            None
        }
        2 => {
            let count = usize::from(u16_at(data, table + 2)?);
            let (mut low, mut high) = (0usize, count);
            while low < high {
                let mid = (low + high) / 2;
                let range = table + 4 + mid * 6;
                let start = u16_at(data, range)?;
                let end = u16_at(data, range + 2)?;
                if glyph < start {
                    high = mid;
                } else if glyph > end {
                    low = mid + 1;
                } else {
                    return Some(usize::from(u16_at(data, range + 4)?) + usize::from(glyph - start));
                }
            }
            None
        }
        _ => None,
    }
}

fn class_of(data: &[u8], table: usize, glyph: u16) -> Option<u16> {
    match u16_at(data, table)? {
        1 => {
            let start = u16_at(data, table + 2)?;
            let count = u16_at(data, table + 4)?;
            if glyph < start || glyph - start >= count {
                return Some(0);
            }
            u16_at(data, table + 6 + usize::from(glyph - start) * 2)
        }
        2 => {
            let count = usize::from(u16_at(data, table + 2)?);
            let (mut low, mut high) = (0usize, count);
            while low < high {
                let mid = (low + high) / 2;
                let range = table + 4 + mid * 6;
                let start = u16_at(data, range)?;
                let end = u16_at(data, range + 2)?;
                if glyph < start {
                    high = mid;
                } else if glyph > end {
                    low = mid + 1;
                } else {
                    return u16_at(data, range + 4);
                }
            }
            Some(0)
        }
        _ => Some(0),
    }
}

fn value_size(format: u16) -> usize {
    (format & 0x00ff).count_ones() as usize * 2
}

/// X advance from a ValueRecord, if its format carries one.
fn x_advance(data: &[u8], record: usize, format: u16) -> Option<i32> {
    if format & 0x0004 == 0 {
        return Some(0);
    }
    let before = (format & 0x0003).count_ones() as usize * 2;
    Some(i32::from(i16_at(data, record + before)?))
}

fn pair_subtable(data: &[u8], table: usize, left: u16, right: u16) -> Option<Option<i32>> {
    let format = u16_at(data, table)?;
    let coverage = table + usize::from(u16_at(data, table + 2)?);
    let format1 = u16_at(data, table + 4)?;
    let format2 = u16_at(data, table + 6)?;
    let Some(index) = coverage_index(data, coverage, left) else {
        return Some(None);
    };
    let size1 = value_size(format1);
    let size2 = value_size(format2);
    match format {
        1 => {
            let sets = usize::from(u16_at(data, table + 8)?);
            if index >= sets {
                return None;
            }
            let set = table + usize::from(u16_at(data, table + 10 + index * 2)?);
            let count = usize::from(u16_at(data, set)?);
            let stride = 2 + size1 + size2;
            let (mut low, mut high) = (0usize, count);
            while low < high {
                let mid = (low + high) / 2;
                let record = set + 2 + mid * stride;
                let second = u16_at(data, record)?;
                if second < right {
                    low = mid + 1;
                } else if second > right {
                    high = mid;
                } else {
                    return Some(Some(x_advance(data, record + 2, format1)?));
                }
            }
            Some(None)
        }
        2 => {
            let class_def1 = table + usize::from(u16_at(data, table + 8)?);
            let class_def2 = table + usize::from(u16_at(data, table + 10)?);
            let class1_count = usize::from(u16_at(data, table + 12)?);
            let class2_count = usize::from(u16_at(data, table + 14)?);
            let class1 = usize::from(class_of(data, class_def1, left)?);
            let class2 = usize::from(class_of(data, class_def2, right)?);
            if class1 >= class1_count || class2 >= class2_count {
                return None;
            }
            let record = table + 16 + (class1 * class2_count + class2) * (size1 + size2);
            Some(Some(x_advance(data, record, format1)?))
        }
        _ => None,
    }
}

/// Applies every PairPos lookup of the `kern` features; `None` when the
/// table has no kerning feature at all.
fn gpos_kerning(data: &[u8], gpos: usize, left: u16, right: u16) -> Option<i32> {
    let features = gpos + usize::from(u16_at(data, gpos + 6)?);
    let lookups = gpos + usize::from(u16_at(data, gpos + 8)?);
    let feature_count = usize::from(u16_at(data, features)?);
    let lookup_count = usize::from(u16_at(data, lookups)?);
    let mut any = false;
    let mut total = 0i32;
    // Inter repeats the kern feature per script with the same lookups; apply
    // each lookup index once.
    let mut applied = [u16::MAX; 8];
    let mut applied_count = 0usize;
    for feature in 0..feature_count {
        let record = features + 2 + feature * 6;
        if data.get(record..record + 4)? != b"kern" {
            continue;
        }
        any = true;
        let table = features + usize::from(u16_at(data, record + 4)?);
        let indices = usize::from(u16_at(data, table + 2)?);
        for slot in 0..indices {
            let index = u16_at(data, table + 4 + slot * 2)?;
            if usize::from(index) >= lookup_count || applied[..applied_count].contains(&index) {
                continue;
            }
            if applied_count < applied.len() {
                applied[applied_count] = index;
                applied_count += 1;
            }
            let lookup = lookups + usize::from(u16_at(data, lookups + 2 + usize::from(index) * 2)?);
            total += lookup_pair(data, lookup, left, right).unwrap_or(0);
        }
    }
    any.then_some(total)
}

fn lookup_pair(data: &[u8], lookup: usize, left: u16, right: u16) -> Option<i32> {
    let kind = u16_at(data, lookup)?;
    let count = usize::from(u16_at(data, lookup + 4)?);
    for index in 0..count {
        let mut table = lookup + usize::from(u16_at(data, lookup + 6 + index * 2)?);
        let mut table_kind = kind;
        if kind == 9 {
            if u16_at(data, table)? != 1 {
                continue;
            }
            table_kind = u16_at(data, table + 2)?;
            table += u32_at(data, table + 4)? as usize;
        }
        if table_kind != 2 {
            continue;
        }
        if let Some(value) = pair_subtable(data, table, left, right)? {
            return Some(value);
        }
    }
    Some(0)
}

fn kern_table(data: &[u8], kern: usize, left: u16, right: u16) -> Option<i32> {
    if u16_at(data, kern)? != 0 {
        return None;
    }
    let tables = usize::from(u16_at(data, kern + 2)?);
    let mut at = kern + 4;
    let key = (u32::from(left) << 16) | u32::from(right);
    let mut total = 0;
    for _ in 0..tables {
        let length = usize::from(u16_at(data, at + 2)?);
        let coverage = u16_at(data, at + 4)?;
        if coverage >> 8 == 0 && coverage & 0x0001 != 0 {
            let pairs = usize::from(u16_at(data, at + 6)?);
            let (mut low, mut high) = (0usize, pairs);
            while low < high {
                let mid = (low + high) / 2;
                let record = at + 14 + mid * 6;
                let value = u32_at(data, record)?;
                if value < key {
                    low = mid + 1;
                } else if value > key {
                    high = mid;
                } else {
                    total += i32::from(i16_at(data, record + 4)?);
                    break;
                }
            }
        }
        at += length.max(6);
    }
    Some(total)
}
