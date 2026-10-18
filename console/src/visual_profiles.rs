//! Editable named session profiles. Draft edits never change the live theme.
use crate::{accessibility::Settings, buffer::Buffer, preferences::Preferences};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingsProfile {
    pub theme: usize,
    pub accent: u8,
    pub access: Settings,
}
impl SettingsProfile {
    pub fn current(p: &Preferences) -> Self {
        Self {
            theme: p.theme_index,
            accent: p.accent,
            access: p.access,
        }
    }
    pub fn valid(self) -> bool {
        self.theme < crate::theme::THEMES.len() && self.accent < (crate::appearance::COUNT as u8)
    }
    pub fn apply(self, p: &mut Preferences) -> Result<usize, &'static str> {
        if !self.valid() {
            return Err("Perfil visual invalido.");
        }
        p.theme_index = self.theme;
        p.focused = self.theme;
        p.accent = self.accent;
        p.access = self.access;
        Ok(self.theme)
    }
}
#[derive(Clone, Copy)]
pub struct Profile {
    pub name: Buffer<24>,
    pub settings: SettingsProfile,
}
pub struct Profiles {
    pub entries: [Profile; 4],
    pub selected: usize,
    pub draft: Profile,
    pub naming: bool,
}
const BASE: SettingsProfile = SettingsProfile {
    theme: 0,
    accent: 0,
    access: Settings {
        contrast: false,
        caret: false,
    },
};
const EMPTY: Profile = Profile {
    name: Buffer::new(),
    settings: BASE,
};
impl Profiles {
    pub const fn new() -> Self {
        Self {
            entries: [EMPTY; 4],
            selected: 0,
            draft: EMPTY,
            naming: false,
        }
    }
    pub fn initialize(&mut self) {
        if self.entries[0].name.len != 0 {
            return;
        }
        for (i, name) in [
            b"Principal" as &[u8],
            b"Noite",
            b"Leitura",
            b"Personalizado",
        ]
        .iter()
        .enumerate()
        {
            self.entries[i].name.insert(name);
        }
        self.entries[1].settings.theme = usize::from(crate::theme::THEMES.len() > 1);
        self.entries[2].settings.access = Settings {
            contrast: true,
            caret: true,
        };
        self.select(0);
    }
    pub fn select(&mut self, i: usize) -> bool {
        if i >= 4 {
            return false;
        }
        self.selected = i;
        self.draft = self.entries[i];
        self.naming = false;
        true
    }
    pub fn save(&mut self) -> Result<(), &'static str> {
        if !self.draft.settings.valid()
            || self.draft.name.value().is_empty()
            || self.draft.name.value().iter().all(|b| *b == b' ')
        {
            return Err("Nome e configuracao validos sao obrigatorios.");
        }
        self.entries[self.selected] = self.draft;
        Ok(())
    }
    pub fn use_current(&mut self, p: &Preferences) {
        self.draft.settings = SettingsProfile::current(p);
    }
    pub fn reset(&mut self) {
        self.entries = [EMPTY; 4];
        self.initialize();
    }
}
