//! Wall-clock helpers shared by the kernel (CMOS RTC decode, telemetry
//! publish) and user space (`date`, `uptime`). Pure, `no_std`, host-tested.

#![no_std]

//! Model: the kernel reads the RTC once at boot and publishes
//! `(wall_unix_s_at_ref, wall_mono_ref_us)` next to `sched_now_us` in the
//! read-only telemetry page. User space computes
//! `now = wall_unix_s_at_ref + (sched_now_us - wall_mono_ref_us) / 1e6`.
//! An RTC that is absent, mid-update forever, malformed or implausible is
//! published as "clock not set" (`WALL_STATUS_NOT_SET`), never a guess.

/// `TelemetryData.wall_status`: the RTC was not usable ("clock not set").
pub const WALL_STATUS_NOT_SET: u64 = 0;
/// `TelemetryData.wall_status`: `wall_unix_s_at_ref` is a plausible UTC time.
pub const WALL_STATUS_SET: u64 = 1;

/// Earliest year accepted from the RTC. Firmware defaults (1970/1980/2000)
/// and a dead battery read as "not set" instead of a wrong date.
pub const MIN_PLAUSIBLE_YEAR: i64 = 2020;
/// Latest year accepted from the RTC (exclusive upper bound is 2100).
pub const MAX_PLAUSIBLE_YEAR: i64 = 2099;

const SECS_PER_DAY: i64 = 86_400;

/// CMOS register indexes.
pub const CMOS_SEC: u8 = 0x00;
pub const CMOS_MIN: u8 = 0x02;
pub const CMOS_HOUR: u8 = 0x04;
pub const CMOS_DAY: u8 = 0x07;
pub const CMOS_MONTH: u8 = 0x08;
pub const CMOS_YEAR: u8 = 0x09;
pub const CMOS_STATUS_A: u8 = 0x0A;
pub const CMOS_STATUS_B: u8 = 0x0B;
/// Status A bit 7: update in progress (registers not coherent).
pub const STATUS_A_UIP: u8 = 0x80;
/// Status B bit 1: 24-hour mode. Bit 2: binary (not BCD) data mode.
pub const STATUS_B_24H: u8 = 0x02;
pub const STATUS_B_BINARY: u8 = 0x04;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RtcError {
    /// A BCD register held a nibble above 9.
    InvalidBcd,
    /// A field is outside its calendar range (month 13, Feb 30, hour 25...).
    OutOfRange,
    /// Decoded fine but the year is outside the plausible window.
    Implausible,
    /// The update-in-progress flag never cleared / reads never stabilised.
    Unstable,
}

/// One raw snapshot of the RTC registers (as read, before decoding).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RtcRaw {
    pub sec: u8,
    pub min: u8,
    pub hour: u8,
    pub day: u8,
    pub month: u8,
    pub year: u8,
    /// Century register (FADT-declared), `None` when absent.
    pub century: Option<u8>,
    pub status_b: u8,
}

/// Broken-down civil time (UTC).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Civil {
    pub year: i64,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub min: u8,
    pub sec: u8,
    /// 0 = Sunday .. 6 = Saturday.
    pub weekday: u8,
}

/// BCD byte to binary; `None` if either nibble is above 9.
pub fn bcd_to_bin(b: u8) -> Option<u8> {
    let (hi, lo) = (b >> 4, b & 0x0F);
    if hi > 9 || lo > 9 { None } else { Some(hi * 10 + lo) }
}

pub fn is_leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

pub fn days_in_month(year: i64, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => if is_leap(year) { 29 } else { 28 },
        _ => 0,
    }
}

/// Days since 1970-01-01 for a proleptic Gregorian date (Hinnant).
pub fn days_from_civil(year: i64, month: u8, day: u8) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = month as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Unix seconds for a validated civil date-time (no range checks).
pub fn unix_from_civil(c: &Civil) -> i64 {
    days_from_civil(c.year, c.month, c.day) * SECS_PER_DAY
        + c.hour as i64 * 3600
        + c.min as i64 * 60
        + c.sec as i64
}

/// Civil date-time from Unix seconds (UTC). Works for negative values too.
pub fn civil_from_unix(secs: i64) -> Civil {
    let days = secs.div_euclid(SECS_PER_DAY);
    let rem = secs.rem_euclid(SECS_PER_DAY);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    Civil {
        year,
        month,
        day,
        hour: (rem / 3600) as u8,
        min: (rem % 3600 / 60) as u8,
        sec: (rem % 60) as u8,
        // 1970-01-01 was a Thursday (4).
        weekday: (days + 4).rem_euclid(7) as u8,
    }
}

/// Decode one raw RTC snapshot to Unix seconds. Refuses invalid BCD,
/// out-of-range fields and implausible years (`Implausible` = "clock not set").
pub fn decode_rtc(raw: &RtcRaw) -> Result<i64, RtcError> {
    let binary = raw.status_b & STATUS_B_BINARY != 0;
    let h24 = raw.status_b & STATUS_B_24H != 0;
    let conv = |v: u8| if binary { Ok(v) } else { bcd_to_bin(v).ok_or(RtcError::InvalidBcd) };

    let sec = conv(raw.sec)?;
    let min = conv(raw.min)?;
    // 12-hour mode: bit 7 is PM and is NOT part of the BCD/binary value.
    let pm = !h24 && raw.hour & 0x80 != 0;
    let hour_raw = if h24 { raw.hour } else { raw.hour & 0x7F };
    let mut hour = conv(hour_raw)?;
    if !h24 {
        if hour == 0 || hour > 12 {
            return Err(RtcError::OutOfRange);
        }
        hour = hour % 12 + if pm { 12 } else { 0 };
    }
    let day = conv(raw.day)?;
    let month = conv(raw.month)?;
    let yy = conv(raw.year)?;
    let century = match raw.century {
        Some(c) => conv(c)? as i64,
        None => 20,
    };
    let year = century * 100 + yy as i64;

    if sec > 59 || min > 59 || hour > 23 || !(1..=12).contains(&month) {
        return Err(RtcError::OutOfRange);
    }
    if day == 0 || day > days_in_month(year, month) {
        return Err(RtcError::OutOfRange);
    }
    if !(MIN_PLAUSIBLE_YEAR..=MAX_PLAUSIBLE_YEAR).contains(&year) {
        return Err(RtcError::Implausible);
    }
    Ok(unix_from_civil(&Civil { year, month, day, hour, min, sec, weekday: 0 }))
}

/// Read the RTC through `read_reg(index) -> byte`, handling
/// update-in-progress and re-reading until two consecutive snapshots agree.
/// Bounded: `Unstable` instead of spinning forever on a broken RTC.
pub fn read_rtc_stable<F: FnMut(u8) -> u8>(
    mut read_reg: F,
    century_reg: Option<u8>,
) -> Result<i64, RtcError> {
    let snap = |rr: &mut F| -> Result<RtcRaw, RtcError> {
        let mut spins = 0u32;
        while rr(CMOS_STATUS_A) & STATUS_A_UIP != 0 {
            spins += 1;
            if spins > 1_000_000 {
                return Err(RtcError::Unstable);
            }
        }
        Ok(RtcRaw {
            sec: rr(CMOS_SEC),
            min: rr(CMOS_MIN),
            hour: rr(CMOS_HOUR),
            day: rr(CMOS_DAY),
            month: rr(CMOS_MONTH),
            year: rr(CMOS_YEAR),
            century: century_reg.map(|r| rr(r)),
            status_b: rr(CMOS_STATUS_B),
        })
    };
    let mut prev = snap(&mut read_reg)?;
    for _ in 0..16 {
        let next = snap(&mut read_reg)?;
        if next == prev {
            return decode_rtc(&next);
        }
        prev = next;
    }
    Err(RtcError::Unstable)
}

/// Current wall time from the published telemetry words; `None` = not set.
/// `status`, `unix_at_ref`, `mono_ref_us` are the page fields, `mono_now_us`
/// the current `sched_now_us`.
pub fn wall_now(status: u64, unix_at_ref: u64, mono_ref_us: u64, mono_now_us: u64) -> Option<i64> {
    if status != WALL_STATUS_SET {
        return None;
    }
    let delta_s = mono_now_us.saturating_sub(mono_ref_us) / 1_000_000;
    Some(unix_at_ref as i64 + delta_s as i64)
}

/// Parse a `sleep` operand: decimal seconds with an optional fraction
/// (`2`, `0.5`, `.25`, `1.`), at most 6 fractional digits significant
/// (extra digits are truncated), no sign, no exponent. Returns
/// microseconds, saturating; `None` for anything else (empty, `-1`,
/// `1e3`, `abc`, `.`).
pub fn parse_interval_us(s: &str) -> Option<u64> {
    let b = s.as_bytes();
    if b.is_empty() {
        return None;
    }
    let mut i = 0;
    let mut int: u64 = 0;
    let mut int_digits = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        int = int.saturating_mul(10).saturating_add((b[i] - b'0') as u64);
        int_digits += 1;
        i += 1;
    }
    let mut frac: u64 = 0;
    let mut frac_digits = 0;
    if i < b.len() && b[i] == b'.' {
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            if frac_digits < 6 {
                frac = frac * 10 + (b[i] - b'0') as u64;
                frac_digits += 1;
            }
            i += 1;
            // digits beyond the 6th are consumed and ignored
            if frac_digits == 6 {
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
                break;
            }
        }
        // a fraction with zero digits ("1.") is fine only if the integer part exists
        let had_frac_digits = frac_digits > 0 || (i > 0 && b[i - 1] != b'.');
        if int_digits == 0 && !had_frac_digits {
            return None;
        }
    } else if int_digits == 0 {
        return None;
    }
    if i != b.len() {
        return None;
    }
    while frac_digits < 6 {
        frac *= 10;
        frac_digits += 1;
    }
    Some(int.saturating_mul(1_000_000).saturating_add(frac))
}

/// Format `YYYY-MM-DD HH:MM:SS` style pieces without allocation.
pub struct Buf<const N: usize> {
    pub b: [u8; N],
    pub n: usize,
}

impl<const N: usize> Buf<N> {
    pub const fn new() -> Self {
        Buf { b: [0; N], n: 0 }
    }
    pub fn push(&mut self, c: u8) {
        if self.n < N {
            self.b[self.n] = c;
            self.n += 1;
        }
    }
    pub fn push_str(&mut self, s: &str) {
        for c in s.bytes() {
            self.push(c);
        }
    }
    /// Zero-padded decimal with at least `width` digits.
    pub fn push_dec(&mut self, mut v: u64, width: usize) {
        let mut tmp = [0u8; 20];
        let mut i = 0;
        loop {
            tmp[i] = b'0' + (v % 10) as u8;
            v /= 10;
            i += 1;
            if v == 0 {
                break;
            }
        }
        while i < width {
            tmp[i] = b'0';
            i += 1;
        }
        while i > 0 {
            i -= 1;
            self.push(tmp[i]);
        }
    }
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.b[..self.n]).unwrap_or("?")
    }
}

const WDAY: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MON: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Format `secs` with a strftime-like subset: `%Y %m %d %H %M %S %s %F %T
/// %a %b %Z %%`. Unknown letters are copied verbatim (`%q` -> `%q`).
pub fn format_unix<const N: usize>(secs: i64, fmt: &str, out: &mut Buf<N>) {
    let c = civil_from_unix(secs);
    let mut it = fmt.bytes();
    while let Some(ch) = it.next() {
        if ch != b'%' {
            out.push(ch);
            continue;
        }
        match it.next() {
            Some(b'Y') => out.push_dec(c.year as u64, 4),
            Some(b'm') => out.push_dec(c.month as u64, 2),
            Some(b'd') => out.push_dec(c.day as u64, 2),
            Some(b'H') => out.push_dec(c.hour as u64, 2),
            Some(b'M') => out.push_dec(c.min as u64, 2),
            Some(b'S') => out.push_dec(c.sec as u64, 2),
            Some(b's') => {
                if secs < 0 {
                    out.push(b'-');
                }
                out.push_dec(secs.unsigned_abs(), 1)
            }
            Some(b'F') => format_unix(secs, "%Y-%m-%d", out),
            Some(b'T') => format_unix(secs, "%H:%M:%S", out),
            Some(b'a') => out.push_str(WDAY[c.weekday as usize % 7]),
            Some(b'b') => out.push_str(MON[(c.month as usize + 11) % 12]),
            Some(b'Z') => out.push_str("UTC"),
            Some(b'%') => out.push(b'%'),
            Some(o) => {
                out.push(b'%');
                out.push(o);
            }
            None => out.push(b'%'),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn civ(y: i64, mo: u8, d: u8, h: u8, mi: u8, s: u8) -> i64 {
        unix_from_civil(&Civil { year: y, month: mo, day: d, hour: h, min: mi, sec: s, weekday: 0 })
    }

    #[test]
    fn epoch_and_known_dates() {
        assert_eq!(civ(1970, 1, 1, 0, 0, 0), 0);
        assert_eq!(civ(2000, 1, 1, 0, 0, 0), 946_684_800);
        assert_eq!(civ(2026, 12, 25, 10, 0, 0), 1_798_192_800);
        assert_eq!(civ(2038, 1, 19, 3, 14, 8), 2_147_483_648);
    }

    #[test]
    fn leap_years() {
        assert!(is_leap(2000));
        assert!(!is_leap(2100));
        assert!(is_leap(2024));
        assert!(!is_leap(2023));
        assert_eq!(days_in_month(2000, 2), 29);
        assert_eq!(days_in_month(2100, 2), 28);
        // 2100-02-28 -> 2100-03-01 is one day (no Feb 29).
        assert_eq!(civ(2100, 3, 1, 0, 0, 0) - civ(2100, 2, 28, 0, 0, 0), 86_400);
        assert_eq!(civ(2000, 3, 1, 0, 0, 0) - civ(2000, 2, 28, 0, 0, 0), 2 * 86_400);
    }

    #[test]
    fn civil_round_trip_every_day() {
        let mut t = civ(1999, 12, 30, 23, 59, 59);
        let end = civ(2101, 3, 2, 0, 0, 0);
        while t < end {
            let c = civil_from_unix(t);
            assert_eq!(unix_from_civil(&c), t);
            assert!(c.day >= 1 && c.day <= days_in_month(c.year, c.month));
            t += 86_400 + 3_607;
        }
    }

    #[test]
    fn end_of_month_and_year_rollover() {
        let c = civil_from_unix(civ(2026, 12, 31, 23, 59, 59) + 1);
        assert_eq!((c.year, c.month, c.day, c.hour), (2027, 1, 1, 0));
        let c = civil_from_unix(civ(2024, 2, 29, 12, 0, 0));
        assert_eq!((c.month, c.day), (2, 29));
        let c = civil_from_unix(civ(2024, 2, 29, 12, 0, 0) + 86_400);
        assert_eq!((c.month, c.day), (3, 1));
    }

    #[test]
    fn weekday() {
        assert_eq!(civil_from_unix(0).weekday, 4); // Thursday
        assert_eq!(civil_from_unix(civ(2026, 12, 25, 0, 0, 0)).weekday, 5); // Friday
        assert_eq!(civil_from_unix(civ(2000, 1, 1, 0, 0, 0)).weekday, 6); // Saturday
    }

    fn raw_bcd(h: u8, mi: u8, s: u8, d: u8, mo: u8, y: u8, c: Option<u8>, b: u8) -> RtcRaw {
        RtcRaw { sec: s, min: mi, hour: h, day: d, month: mo, year: y, century: c, status_b: b }
    }

    #[test]
    fn decode_bcd_24h() {
        let r = raw_bcd(0x10, 0x00, 0x00, 0x25, 0x12, 0x26, Some(0x20), STATUS_B_24H);
        assert_eq!(decode_rtc(&r), Ok(1_798_192_800));
    }

    #[test]
    fn decode_binary_24h() {
        let r = raw_bcd(10, 0, 0, 25, 12, 26, Some(20), STATUS_B_24H | STATUS_B_BINARY);
        assert_eq!(decode_rtc(&r), Ok(1_798_192_800));
    }

    #[test]
    fn decode_bcd_12h() {
        // 10 AM
        let r = raw_bcd(0x10, 0, 0, 0x25, 0x12, 0x26, Some(0x20), 0);
        assert_eq!(decode_rtc(&r), Ok(1_798_192_800));
        // 10 PM = 22:00
        let r = raw_bcd(0x90, 0, 0, 0x25, 0x12, 0x26, Some(0x20), 0);
        assert_eq!(decode_rtc(&r), Ok(1_798_192_800 + 12 * 3600));
        // 12 AM = 00:00, 12 PM = 12:00
        let am = decode_rtc(&raw_bcd(0x12, 0, 0, 0x25, 0x12, 0x26, Some(0x20), 0)).unwrap();
        let pm = decode_rtc(&raw_bcd(0x92, 0, 0, 0x25, 0x12, 0x26, Some(0x20), 0)).unwrap();
        assert_eq!(pm - am, 12 * 3600);
        assert_eq!(am, civ(2026, 12, 25, 0, 0, 0));
        // 12-hour binary with PM
        let r = raw_bcd(0x80 | 10, 0, 0, 25, 12, 26, Some(20), STATUS_B_BINARY);
        assert_eq!(decode_rtc(&r), Ok(1_798_192_800 + 12 * 3600));
    }

    #[test]
    fn invalid_bcd_refused() {
        for bad in [0x1A, 0xA0, 0x0F, 0xFF] {
            let r = raw_bcd(0x10, bad, 0, 0x25, 0x12, 0x26, Some(0x20), STATUS_B_24H);
            assert_eq!(decode_rtc(&r), Err(RtcError::InvalidBcd), "{bad:#x}");
        }
        let r = raw_bcd(0x10, 0, 0, 0x25, 0x12, 0x2F, Some(0x20), STATUS_B_24H);
        assert_eq!(decode_rtc(&r), Err(RtcError::InvalidBcd));
        let r = raw_bcd(0x10, 0, 0, 0x25, 0x12, 0x26, Some(0xA0), STATUS_B_24H);
        assert_eq!(decode_rtc(&r), Err(RtcError::InvalidBcd));
    }

    #[test]
    fn out_of_range_refused() {
        let base = |h, mi, s, d, mo, y| raw_bcd(h, mi, s, d, mo, y, Some(0x20), STATUS_B_24H);
        assert_eq!(decode_rtc(&base(0x24, 0, 0, 0x25, 0x12, 0x26)), Err(RtcError::OutOfRange));
        assert_eq!(decode_rtc(&base(0x10, 0x60, 0, 0x25, 0x12, 0x26)), Err(RtcError::OutOfRange));
        assert_eq!(decode_rtc(&base(0x10, 0, 0x60, 0x25, 0x12, 0x26)), Err(RtcError::OutOfRange));
        assert_eq!(decode_rtc(&base(0x10, 0, 0, 0x00, 0x12, 0x26)), Err(RtcError::OutOfRange));
        assert_eq!(decode_rtc(&base(0x10, 0, 0, 0x32, 0x12, 0x26)), Err(RtcError::OutOfRange));
        assert_eq!(decode_rtc(&base(0x10, 0, 0, 0x25, 0x13, 0x26)), Err(RtcError::OutOfRange));
        assert_eq!(decode_rtc(&base(0x10, 0, 0, 0x25, 0x00, 0x26)), Err(RtcError::OutOfRange));
        // Feb 29 in a non-leap year, Apr 31
        assert_eq!(decode_rtc(&base(0x10, 0, 0, 0x29, 0x02, 0x25)), Err(RtcError::OutOfRange));
        assert_eq!(decode_rtc(&base(0x10, 0, 0, 0x31, 0x04, 0x26)), Err(RtcError::OutOfRange));
        // Feb 29 2024 is fine
        assert!(decode_rtc(&base(0x10, 0, 0, 0x29, 0x02, 0x24)).is_ok());
        // 12h mode hour 0 / 13 invalid
        assert_eq!(
            decode_rtc(&raw_bcd(0x00, 0, 0, 0x25, 0x12, 0x26, Some(0x20), 0)),
            Err(RtcError::OutOfRange)
        );
        assert_eq!(
            decode_rtc(&raw_bcd(0x13, 0, 0, 0x25, 0x12, 0x26, Some(0x20), 0)),
            Err(RtcError::OutOfRange)
        );
    }

    #[test]
    fn implausible_is_not_set() {
        // Firmware default 2000-01-01, 1980, year 2100 (Feb 29 2100 also invalid).
        let r = raw_bcd(0, 0, 0, 1, 1, 0, Some(0x20), STATUS_B_24H);
        assert_eq!(decode_rtc(&r), Err(RtcError::Implausible));
        let r = raw_bcd(0, 0, 0, 1, 1, 0x80, Some(0x19), STATUS_B_24H);
        assert_eq!(decode_rtc(&r), Err(RtcError::Implausible));
        let r = raw_bcd(0, 0, 0, 1, 1, 0, Some(0x21), STATUS_B_24H);
        assert_eq!(decode_rtc(&r), Err(RtcError::Implausible));
        let r = raw_bcd(0, 0, 0, 0x29, 2, 0, Some(0x21), STATUS_B_24H);
        assert_eq!(decode_rtc(&r), Err(RtcError::OutOfRange));
        // No century register: assume 20xx.
        let r = raw_bcd(0x10, 0, 0, 0x25, 0x12, 0x26, None, STATUS_B_24H);
        assert_eq!(decode_rtc(&r), Ok(1_798_192_800));
        // No century and yy = 00 -> 2000 -> not set.
        let r = raw_bcd(0, 0, 0, 1, 1, 0, None, STATUS_B_24H);
        assert_eq!(decode_rtc(&r), Err(RtcError::Implausible));
    }

    /// Fake CMOS whose UIP flag is raised for the first few status-A
    /// reads and whose seconds register ticks mid-read once.
    struct Fake {
        regs: [u8; 256],
        a_reads: u32,
        sec_reads: u32,
    }

    #[test]
    fn stable_read_waits_for_uip_and_rereads() {
        let mut f = Fake { regs: [0; 256], a_reads: 0, sec_reads: 0 };
        f.regs[CMOS_MIN as usize] = 0x59;
        f.regs[CMOS_HOUR as usize] = 0x23;
        f.regs[CMOS_DAY as usize] = 0x31;
        f.regs[CMOS_MONTH as usize] = 0x12;
        f.regs[CMOS_YEAR as usize] = 0x26;
        f.regs[0x32] = 0x20;
        f.regs[CMOS_STATUS_B as usize] = STATUS_B_24H;
        let got = read_rtc_stable(
            |idx| {
                if idx == CMOS_STATUS_A {
                    f.a_reads += 1;
                    return if f.a_reads <= 5 { STATUS_A_UIP } else { 0 };
                }
                if idx == CMOS_SEC {
                    f.sec_reads += 1;
                    // First snapshot sees 0x58 (about to roll), later ones 0x59.
                    return if f.sec_reads == 1 { 0x58 } else { 0x59 };
                }
                f.regs[idx as usize]
            },
            Some(0x32),
        );
        assert_eq!(got, Ok(civ(2026, 12, 31, 23, 59, 59)));
        assert!(f.a_reads > 5);
        assert!(f.sec_reads >= 3);
    }

    #[test]
    fn stuck_uip_is_unstable_not_hang() {
        let r = read_rtc_stable(|i| if i == CMOS_STATUS_A { STATUS_A_UIP } else { 0 }, None);
        assert_eq!(r, Err(RtcError::Unstable));
    }

    #[test]
    fn never_stable_is_unstable() {
        let mut n = 0u8;
        let r = read_rtc_stable(
            |i| {
                if i == CMOS_SEC {
                    n = n.wrapping_add(1);
                    return n % 60;
                }
                match i {
                    CMOS_STATUS_B => STATUS_B_24H | STATUS_B_BINARY,
                    CMOS_DAY => 1,
                    CMOS_MONTH => 1,
                    CMOS_YEAR => 26,
                    _ => 0,
                }
            },
            None,
        );
        assert_eq!(r, Err(RtcError::Unstable));
    }

    #[test]
    fn wall_now_math() {
        assert_eq!(wall_now(WALL_STATUS_NOT_SET, 5, 0, 10_000_000), None);
        assert_eq!(wall_now(WALL_STATUS_SET, 1000, 2_000_000, 5_999_999), Some(1003));
        assert_eq!(wall_now(WALL_STATUS_SET, 1000, 2_000_000, 1_000_000), Some(1000));
    }

    #[test]
    fn interval_parsing() {
        assert_eq!(parse_interval_us("2"), Some(2_000_000));
        assert_eq!(parse_interval_us("0.5"), Some(500_000));
        assert_eq!(parse_interval_us(".25"), Some(250_000));
        assert_eq!(parse_interval_us("1."), Some(1_000_000));
        assert_eq!(parse_interval_us("1.0000009"), Some(1_000_000));
        assert_eq!(parse_interval_us("0.000001"), Some(1));
        assert_eq!(parse_interval_us("0"), Some(0));
        assert_eq!(parse_interval_us("99999999999999999999999"), Some(u64::MAX));
        for bad in ["", ".", "-1", "+1", "1e3", "abc", "1.2.3", "1 ", " 1", "1s"] {
            assert_eq!(parse_interval_us(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn formatting() {
        let t = civ(2026, 12, 25, 10, 5, 9);
        let mut b = Buf::<64>::new();
        format_unix(t, "%Y-%m-%d %H:%M:%S %Z %a %b %% %q", &mut b);
        assert_eq!(b.as_str(), "2026-12-25 10:05:09 UTC Fri Dec % %q");
        let mut b = Buf::<32>::new();
        format_unix(t, "%s", &mut b);
        assert_eq!(b.as_str(), "1798193109");
        let mut b = Buf::<32>::new();
        format_unix(t, "%F %T", &mut b);
        assert_eq!(b.as_str(), "2026-12-25 10:05:09");
    }
}
