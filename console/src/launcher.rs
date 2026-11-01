//! Catalog-backed launcher, bounded recent-app order and pure input routing.
use crate::{
    actions::{self, App, Effect},
    buffer::Buffer,
    canvas::{self, Paint, Pixels},
    controls,
    desktop_events::Event,
    fonts::UI,
    keyboard::Navigation,
    layout::Rect,
    theme::Theme,
};
pub const CAPACITY: usize = 12;
pub const PAGE: usize = 6;
pub const PANEL: Rect = Rect::new(144, 88, 512, 420);
pub const FIELD: Rect = Rect::new(164, 140, 472, 34);
pub const CLOSE: Rect = Rect::new(564, 104, 72, 26);
pub const ROW_Y: usize = 184;
pub const ROW_H: usize = 44;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    None,
    Action(u8),
}
const fn launchable(effect: Effect) -> bool {
    matches!(
        effect,
        Effect::Files
            | Effect::Terminal
            | Effect::Open(_)
            | Effect::CycleTheme
            | Effect::Overview
            | Effect::Activity
    )
}
const _: () = {
    let mut i = 0;
    let mut count = 0;
    while i < actions::ACTIONS.len() {
        if launchable(actions::ACTIONS[i].effect) {
            count += 1;
        }
        let app = match actions::ACTIONS[i].effect {
            Effect::Open(app) => Some(app),
            Effect::Files => Some(App::Files),
            Effect::Terminal => Some(App::Terminal),
            _ => None,
        };
        if let Some(app) = app {
            assert!((app as u8) < 128);
        }
        i += 1;
    }
    assert!(count <= CAPACITY);
};
fn contains(text: &[u8], query: &[u8]) -> bool {
    query.is_empty()
        || text
            .windows(query.len())
            .any(|w| w.eq_ignore_ascii_case(query))
}
/// The action catalog owns titles/icons/effects. Descriptions and aliases are optional presentation metadata.
pub fn description(effect: Effect) -> &'static [u8] {
    match effect {
        Effect::Files => "Explora disco e RAM; lê e organiza ficheiros".as_bytes(),
        Effect::Terminal => b"Comandos e programas do sistema",
        Effect::Open(App::Calculator) => "Cálculos com parênteses e histórico da sessão".as_bytes(),
        Effect::Open(App::Notes) => b"Escreve, pesquisa e guarda notas na RAM",
        Effect::Open(App::Processes) => b"Consulta processos e atividade do sistema",
        Effect::Open(App::Preferences) => b"Escolhe o ambiente e consulta o sistema",
        Effect::Open(App::Help) => "Descobre aplicações e atalhos".as_bytes(),
        Effect::CycleTheme => b"Alterna entre os ambientes claro e escuro",
        Effect::Overview => b"Restaura e alterna entre vistas abertas",
        Effect::Activity => "Consulta resultados das operações na RAM".as_bytes(),
        _ => b"Abrir aplicacao",
    }
}
fn aliases(effect: Effect) -> &'static [u8] {
    match effect {
        Effect::Files => b"files finder arquivos disco ram",
        Effect::Terminal => b"shell console comandos",
        Effect::Open(App::Calculator) => b"calculator calculo contas matematica",
        Effect::Open(App::Notes) => b"notes texto editor documentos",
        Effect::Open(App::Processes) => b"processes monitor atividade tarefas",
        Effect::Open(App::Preferences) => b"settings preferencias aparencia ajustes",
        Effect::Open(App::Help) => b"help atalhos comecar",
        Effect::CycleTheme => b"theme claro escuro light dark",
        Effect::Overview => b"windows janelas vistas overview minimizar",
        Effect::Activity => b"notifications atividade avisos historico",
        _ => b"",
    }
}
pub struct Launcher {
    pub open: bool,
    pub query: Buffer<32>,
    rows: [u8; CAPACITY],
    len: usize,
    pub selected: usize,
    pub top: usize,
    recent: [u8; CAPACITY],
    recent_len: usize,
    pub full: bool,
}
impl Launcher {
    pub const fn new() -> Self {
        let mut recent = [0; CAPACITY];
        recent[0] = App::Terminal as u8;
        Self {
            open: false,
            query: Buffer::new(),
            rows: [0; CAPACITY],
            len: 0,
            selected: 0,
            top: 0,
            recent,
            recent_len: 1,
            full: false,
        }
    }
    pub fn visit(&mut self, app: App) {
        let id = app as u8;
        let at = self.recent[..self.recent_len]
            .iter()
            .position(|&n| n == id)
            .unwrap_or(self.recent_len.min(CAPACITY - 1));
        self.recent.copy_within(0..at, 1);
        self.recent[0] = id;
        self.recent_len = (self.recent_len + usize::from(at == self.recent_len)).min(CAPACITY);
    }
    pub fn previous(&self, active: App) -> u8 {
        self.recent[..self.recent_len]
            .iter()
            .copied()
            .find(|&id| id != active as u8)
            .unwrap_or(App::Terminal as u8)
    }
    pub fn show(&mut self) {
        if !self.open {
            self.query.clear();
            self.full = false;
            self.rebuild();
        }
        self.open = true;
    }
    pub fn close(&mut self) {
        self.open = false;
    }
    pub fn count(&self) -> usize {
        self.len
    }
    pub fn id_at(&self, index: usize) -> Option<u8> {
        self.rows.get(index).copied().filter(|_| index < self.len)
    }
    pub fn selected_id(&self) -> Option<u8> {
        self.id_at(self.selected)
    }
    fn score(&self, action: &actions::Action) -> Option<usize> {
        let q = self.query.value();
        let primary =
            if action.title.len() >= q.len() && action.title[..q.len()].eq_ignore_ascii_case(q) {
                0
            } else if contains(action.title, q) {
                1
            } else if contains(aliases(action.effect), q) {
                2
            } else {
                return None;
            };
        let recent = actions::app(action.effect)
            .and_then(|a| {
                self.recent[..self.recent_len]
                    .iter()
                    .position(|&id| id == a as u8)
            })
            .unwrap_or(CAPACITY);
        Some(primary * (CAPACITY + 1) + recent)
    }
    pub fn rebuild(&mut self) {
        self.len = 0;
        self.selected = 0;
        self.top = 0;
        for action in actions::ACTIONS.iter().filter(|a| launchable(a.effect)) {
            let Some(score) = self.score(action) else {
                continue;
            };
            let mut at = self.len;
            while at > 0 {
                let before = actions::by_id(self.rows[at - 1]).expect("catalog row");
                if self.score(before).expect("matching row") <= score {
                    break;
                }
                self.rows[at] = self.rows[at - 1];
                at -= 1;
            }
            self.rows[at] = action.id;
            self.len += 1;
        }
    }
    fn reveal(&mut self) {
        if self.selected < self.top {
            self.top = self.selected;
        }
        if self.selected >= self.top + PAGE {
            self.top = self.selected + 1 - PAGE;
        }
    }
    pub fn handle(&mut self, event: Event) -> Choice {
        match event {
            Event::Key(27) => self.close(),
            Event::Key(b'\n') => {
                if let Some(id) = self.selected_id() {
                    return Choice::Action(id);
                }
            }
            Event::Key(b'\t') => {
                if self.len > 0 {
                    self.selected = (self.selected + 1) % self.len;
                    self.reveal();
                }
            }
            Event::Key(byte) => {
                if !self.query.key(byte) && (32..=126).contains(&byte) {
                    self.full = true;
                } else {
                    self.full = false;
                    self.rebuild();
                }
            }
            Event::Edit(edit) | Event::SelectEdit(edit) => self.query.edit(edit),
            Event::Navigate(key) | Event::SelectNavigate(key) => {
                self.selected = match key {
                    Navigation::Up => self.selected.saturating_sub(1),
                    Navigation::Down => (self.selected + 1).min(self.len.saturating_sub(1)),
                    Navigation::PageUp => self.selected.saturating_sub(PAGE),
                    Navigation::PageDown => (self.selected + PAGE).min(self.len.saturating_sub(1)),
                };
                self.reveal();
            }
            Event::Click(x, y)
                if controls::contains(CLOSE, x, y) || !controls::contains(PANEL, x, y) =>
            {
                self.close()
            }
            Event::Click(x, y) if controls::contains(FIELD, x, y) => {
                let mut nearest = (usize::MAX, 0);
                for i in 0..=self.query.len {
                    let px = 174 + UI.measure(&self.query.value()[..i]);
                    let distance = px.abs_diff(x);
                    if distance < nearest.0 {
                        nearest = (distance, i);
                    }
                }
                self.query.cursor = nearest.1;
            }
            Event::Click(x, y) if x >= 164 && x < 636 && y >= ROW_Y && y < ROW_Y + PAGE * ROW_H => {
                let index = self.top + (y - ROW_Y) / ROW_H;
                if let Some(id) = self.id_at(index) {
                    self.selected = index;
                    return Choice::Action(id);
                }
            }
            _ => {}
        }
        Choice::None
    }
    #[inline(never)]
    pub fn paint(&self, pixels: &mut impl Pixels, theme: &Theme) {
        if !self.open {
            return;
        }
        let p = &theme.palette;
        canvas::rounded(
            pixels,
            PANEL.x,
            PANEL.y,
            PANEL.width,
            PANEL.height,
            12,
            Paint::Solid(p.window_border),
            Paint::Solid(p.paper),
        );
        canvas::rounded(
            pixels,
            PANEL.x + 1,
            PANEL.y + 1,
            PANEL.width - 2,
            PANEL.height - 2,
            11,
            Paint::Solid(p.paper),
            Paint::Solid(p.window_border),
        );
        controls::text(pixels, theme, 164, 109, b"Abrir aplicacao", false);
        controls::button(pixels, theme, CLOSE, b"Fechar", false);
        canvas::rounded(
            pixels,
            FIELD.x,
            FIELD.y,
            FIELD.width,
            FIELD.height,
            7,
            Paint::Solid(p.menu),
            Paint::Solid(p.paper),
        );
        canvas::label(
            pixels,
            174,
            149,
            if self.query.len == 0 {
                "Pesquisar aplicações ou ações…".as_bytes()
            } else {
                self.query.value()
            },
            UI,
            if self.query.len == 0 { p.muted } else { p.ink },
            Paint::Solid(p.menu),
        );
        canvas::rect(
            pixels,
            174 + UI.measure(&self.query.value()[..self.query.cursor]),
            149,
            2,
            14,
            Paint::Solid(p.accent),
        );
        if self.len == 0 {
            controls::text(
                pixels,
                theme,
                174,
                208,
                b"Nenhum resultado. Experimenta outro nome.",
                true,
            );
        }
        for index in self.top..(self.top + PAGE).min(self.len) {
            let action = actions::by_id(self.rows[index]).expect("catalog row");
            let y = ROW_Y + (index - self.top) * ROW_H;
            let selected = index == self.selected;
            let (ink, muted, bg) = if selected {
                (p.paper, p.paper, p.accent)
            } else {
                (p.ink, p.muted, p.paper)
            };
            canvas::rounded(
                pixels,
                164,
                y,
                472,
                42,
                6,
                Paint::Solid(bg),
                Paint::Solid(p.paper),
            );
            if let Some(dock) = action.dock {
                crate::components::icon(
                    pixels,
                    170,
                    y + 3,
                    dock.icon,
                    Paint::Solid(bg),
                    theme,
                    &crate::layout::NATIVE,
                );
            }
            canvas::label(pixels, 216, y + 3, action.title, UI, ink, Paint::Solid(bg));
            canvas::label(
                pixels,
                216,
                y + 22,
                description(action.effect),
                UI,
                muted,
                Paint::Solid(bg),
            );
        }
        controls::text(
            pixels,
            theme,
            164,
            461,
            if self.full {
                b"Pesquisa: maximo de 32 caracteres."
            } else {
                b"Setas escolhem. Enter abre. Esc regressa."
            },
            true,
        );
        controls::number(pixels, theme, 164, 484, self.len as u64);
        controls::text(pixels, theme, 190, 484, b"resultados", true);
        controls::text(
            pixels,
            theme,
            390,
            484,
            b"Ctrl+Espaco   Alt+Tab ultima app",
            true,
        );
    }
}
