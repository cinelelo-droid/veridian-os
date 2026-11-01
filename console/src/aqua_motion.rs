//! AQ10 native glue: watches which application window the session shows
//! and drives the open / close / minimise-to-Dock / restore transitions of
//! the AQ02 window layer through `Compositor::compose_quad`.
//!
//! Frames are damage-paced: a new animation frame is scheduled only after
//! every band of the previous one was presented (`Damage::idle`), so one
//! frame never tears across two animation times, and every strip of a
//! frame samples the transition at the same instant (`frame_time`). Tracks
//! are time based (AQ10 engine), so a slow TCG frame skips ahead instead
//! of slowing the animation down. Provider thread only.
use crate::actions::App;
use crate::damage::Damage;
use crate::layout::{HEIGHT, Layout, NATIVE, Rect, WIDTH};
use crate::motion::{Frame, Kind, Pacer, Rect as MRect, Transition};
use crate::session::{Session, State};

/// Scheduler clock in milliseconds (`TelemetryData.sched_now_us`).
pub fn now_ms() -> u64 {
    libveridian::syscalls::sched_now_us() / 1000
}

pub struct Motion {
    anim: Option<Transition>,
    prev: Option<App>,
    started: bool,
    /// Animation instant every strip of the current frame samples.
    frame_time: u64,
    /// Bounds drawn by the current frame (erased by the next one).
    drawn: Option<MRect>,
    /// Apps this module sent into the Dock (their return is a restore).
    minimised: u16,
    pub pacer: Pacer,
    pub frames: u32,
    pub started_kinds: [u32; 4],
}

pub static mut MOTION: Motion = Motion {
    anim: None,
    prev: None,
    started: false,
    frame_time: 0,
    drawn: None,
    minimised: 0,
    pacer: Pacer::new(),
    frames: 0,
    started_kinds: [0; 4],
};

fn mrect(r: Rect) -> MRect {
    MRect::new(r.x as i32, r.y as i32, r.width as i32, r.height as i32)
}

/// Shadow reach around a window (largest AQ03 extent + offset).
const SHADOW_PAD: i32 = 44;

fn damage_rect(r: MRect) -> Rect {
    let x0 = (r.x0 - SHADOW_PAD).max(0);
    let y0 = (r.y0 - SHADOW_PAD).max(0);
    let x1 = (r.x1 + SHADOW_PAD).min(WIDTH as i32);
    let y1 = (r.y1 + SHADOW_PAD).min(HEIGHT as i32);
    if x1 <= x0 || y1 <= y0 {
        return Rect::new(0, 0, 0, 0);
    }
    Rect::new(x0 as usize, y0 as usize, (x1 - x0) as usize, (y1 - y0) as usize)
}

/// Screen rectangle of `app`'s Dock icon (same geometry as `dock_hit`).
pub fn dock_icon(app: App) -> MRect {
    let layout: &Layout = &NATIVE;
    let ids = crate::desktop_style::published();
    let count = ids.iter().filter(|id| **id != 0).count().clamp(1, layout.dock_capacity());
    let dock = layout.dock(count);
    let index = ids[..count].iter().position(|&id| id == app as u8).unwrap_or(count / 2);
    let size = layout.icon_size as i32;
    let x = layout.icon_x(dock, index) as i32;
    let y = (dock.y + (dock.height - layout.icon_size) / 2) as i32;
    MRect::new(x, y, size, size)
}

fn bit(app: App) -> u16 {
    1 << ((app as u8) & 15)
}

fn kind_index(k: Kind) -> usize {
    match k {
        Kind::Open => 0,
        Kind::Close => 1,
        Kind::Minimise => 2,
        Kind::Restore => 3,
    }
}

fn kind_name(k: Kind) -> &'static str {
    match k {
        Kind::Open => "open",
        Kind::Close => "close",
        Kind::Minimise => "minimise",
        Kind::Restore => "restore",
    }
}

/// Compare the session with the previous frame and start a transition when
/// the visible window changed. Returns true when a window is about to
/// animate in, so its surface must be painted whole first (the scaled quad
/// samples rows outside the damage band being composed).
#[inline(never)]
pub fn observe(session: &Session, damage: &mut Damage) -> bool {
    // SAFETY: provider-only state.
    let m = unsafe { &mut *(&raw mut MOTION) };
    let vis = session.visible;
    if !m.started {
        m.started = true;
        m.prev = vis;
        return false;
    }
    if vis == m.prev {
        return false;
    }
    let now = now_ms();
    let home = mrect(session.layout().window);
    let mut prepass = false;
    let t = match (m.prev, vis) {
        (Some(old), None) => {
            if matches!(session.state(old), State::Minimized) {
                m.minimised |= bit(old);
                Transition::minimise(home, dock_icon(old), now)
            } else {
                Transition::close(home, now)
            }
        }
        (_, Some(new)) => {
            prepass = true;
            if m.minimised & bit(new) != 0 {
                m.minimised &= !bit(new);
                Transition::restore(home, dock_icon(new), now)
            } else {
                Transition::open(home, now)
            }
        }
        (None, None) => return false,
    };
    m.prev = vis;
    if let Some(old) = m.drawn {
        damage.add(damage_rect(old));
    }
    m.started_kinds[kind_index(t.kind)] += 1;
    m.anim = Some(t);
    m.pacer.reset(now);
    m.frame_time = now;
    let b = t.frame(now).quad.bounds();
    damage.add(damage_rect(b.union(home)));
    m.drawn = Some(b);
    crate::console_log::print("[AQUA] motion start kind=");
    crate::console_log::print(kind_name(t.kind));
    crate::console_log::print("\n");
    prepass
}

/// Schedule the next animation frame once the previous one is presented.
#[inline(never)]
pub fn advance(damage: &mut Damage) {
    // SAFETY: provider-only state.
    let m = unsafe { &mut *(&raw mut MOTION) };
    let Some(t) = m.anim else { return };
    if !damage.idle() {
        return;
    }
    let now = now_ms();
    if !m.pacer.due(now) {
        return;
    }
    m.pacer.record(m.frame_time, now);
    let prev = m.drawn.unwrap_or_default();
    if m.frame_time >= t.end() {
        // The final frame (exact end values) is on screen: hand back to the
        // static composition path and repaint what the last frame covered.
        m.anim = None;
        m.drawn = None;
        damage.add(damage_rect(prev.union(t.home)));
        crate::console_log::print("[AQUA] motion done kind=");
        crate::console_log::print(kind_name(t.kind));
        crate::console_log::print(" frames=");
        print_number(m.frames as usize);
        crate::console_log::print(" interval_ms=");
        print_number(m.pacer.interval as usize);
        crate::console_log::print(" dropped=");
        print_number(m.pacer.dropped as usize);
        crate::console_log::print("\n");
        m.frames = 0;
        return;
    }
    m.frame_time = now.min(t.end());
    let b = t.frame(m.frame_time).quad.bounds();
    damage.add(damage_rect(prev.union(b)));
    m.drawn = Some(b);
    m.frames += 1;
}

/// The transition frame being presented, if any.
pub fn frame() -> Option<Frame> {
    // SAFETY: provider-only state.
    let m = unsafe { &*(&raw const MOTION) };
    m.anim.map(|t| t.frame(m.frame_time))
}

fn print_number(mut n: usize) {
    let mut digits = [0u8; 20];
    let mut i = digits.len();
    loop {
        i -= 1;
        digits[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    if let Ok(s) = core::str::from_utf8(&digits[i..]) {
        crate::console_log::print(s);
    }
}
