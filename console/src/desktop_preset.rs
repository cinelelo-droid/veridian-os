//! Versioned portable visual settings and workspace names, transported as ordinary notes.
//! Import parses and validates every field before changing any live preference.
use crate::{
    buffer::Buffer,
    visual_profiles::{Profile, Profiles, SettingsProfile},
    workspace::Workspace,
};
pub struct Preset {
    pub current: SettingsProfile,
    pub names: [Buffer<24>; 4],
    pub profiles: [Profile; 4],
}
pub struct Exchange {
    pub text: Buffer<1024>,
    pub preset: Option<Preset>,
}
impl Exchange {
    pub const fn new() -> Self {
        Self {
            text: Buffer::new(),
            preset: None,
        }
    }
}
fn valid_name(b: &[u8]) -> bool {
    !b.is_empty()
        && b.len() <= 24
        && !b.iter().all(|&c| c == b' ')
        && b.iter().all(|c| (32..=126).contains(c))
}
fn put(out: &mut Buffer<1024>, b: &[u8]) -> Result<(), &'static str> {
    if out.insert(b) {
        Ok(())
    } else {
        Err("Configuracao acima de 1024 bytes.")
    }
}
fn settings(out: &mut Buffer<1024>, s: SettingsProfile) -> Result<(), &'static str> {
    if !s.valid() || s.theme > 9 || s.accent > 9 {
        return Err("Configuracao visual invalida.");
    }
    put(
        out,
        &[
            b'0' + s.theme as u8,
            b' ',
            b'0' + s.accent,
            b' ',
            b'0' + u8::from(s.access.contrast),
            b' ',
            b'0' + u8::from(s.access.caret),
        ],
    )
}
fn read_settings(b: &[u8]) -> Result<SettingsProfile, &'static str> {
    if b.len() != 7
        || b[1] != b' '
        || b[3] != b' '
        || b[5] != b' '
        || !b[0].is_ascii_digit()
        || !b[2].is_ascii_digit()
        || !matches!(b[4], b'0' | b'1')
        || !matches!(b[6], b'0' | b'1')
    {
        return Err("Campos visuais invalidos.");
    }
    let s = SettingsProfile {
        theme: (b[0] - b'0') as usize,
        accent: b[2] - b'0',
        access: crate::accessibility::Settings {
            contrast: b[4] == b'1',
            caret: b[6] == b'1',
        },
    };
    if s.valid() {
        Ok(s)
    } else {
        Err("Tema ou realce indisponivel.")
    }
}
pub fn export(w: &Workspace, out: &mut Buffer<1024>) -> Result<(), &'static str> {
    export_parts(&w.preferences, &w.session, &w.profiles, out)
}
#[inline(never)]
pub fn export_parts(
    preferences: &crate::preferences::Preferences,
    session: &crate::session::Session,
    profiles: &Profiles,
    out: &mut Buffer<1024>,
) -> Result<(), &'static str> {
    out.clear();
    put(out, b"VERIDIAN-DESKTOP 1\ncurrent ")?;
    settings(out, SettingsProfile::current(preferences))?;
    put(out, b"\n")?;
    for i in 0..4 {
        let name = session.space_name(i);
        if !valid_name(name) {
            return Err("Nome de espaco invalido.");
        }
        put(out, b"space ")?;
        put(out, &[b'0' + i as u8, b' '])?;
        put(out, name)?;
        put(out, b"\n")?;
    }
    let mut defaults = Profiles::new();
    defaults.initialize();
    for i in 0..4 {
        let p = if profiles.entries[0].name.len == 0 {
            &defaults.entries[i]
        } else {
            &profiles.entries[i]
        };
        if !valid_name(p.name.value()) {
            return Err("Nome de perfil invalido.");
        }
        put(out, b"profile ")?;
        put(out, &[b'0' + i as u8, b' '])?;
        settings(out, p.settings)?;
        put(out, b" ")?;
        put(out, p.name.value())?;
        put(out, b"\n")?;
    }
    Ok(())
}
#[inline(never)]
pub fn parse(bytes: &[u8]) -> Result<Preset, &'static str> {
    if bytes.len() > 1024 || bytes.iter().any(|b| *b != b'\n' && !(32..=126).contains(b)) {
        return Err("Configuracao: ASCII com LF, ate 1024 bytes.");
    }
    let mut lines = bytes.split(|&b| b == b'\n');
    if lines.next() != Some(b"VERIDIAN-DESKTOP 1" as &[u8]) {
        return Err("Formato ou versao de configuracao desconhecido.");
    }
    let current = lines
        .next()
        .and_then(|b| b.strip_prefix(b"current "))
        .ok_or("Falta a configuracao atual.")?;
    let current = read_settings(current)?;
    let mut profiles = Profiles::new();
    profiles.initialize();
    let mut p = Preset {
        current,
        names: [Buffer::new(); 4],
        profiles: profiles.entries,
    };
    for i in 0..4 {
        let line = lines.next().ok_or("Falta um espaco.")?;
        if line.len() < 8
            || !line.starts_with(b"space ")
            || line[6] != b'0' + i as u8
            || line[7] != b' '
            || !valid_name(&line[8..])
        {
            return Err("Espaco invalido ou fora de ordem.");
        }
        p.names[i].insert(&line[8..]);
    }
    for i in 0..4 {
        let line = lines.next().ok_or("Falta um perfil.")?;
        if line.len() < 19
            || !line.starts_with(b"profile ")
            || line[8] != b'0' + i as u8
            || line[9] != b' '
            || line[17] != b' '
            || !valid_name(&line[18..])
        {
            return Err("Perfil invalido ou fora de ordem.");
        }
        p.profiles[i].settings = read_settings(&line[10..17])?;
        p.profiles[i].name.clear();
        p.profiles[i].name.insert(&line[18..]);
    }
    if lines.next().is_some_and(|b| !b.is_empty()) || lines.next().is_some() {
        return Err("Conteudo extra depois da configuracao.");
    }
    Ok(p)
}
pub fn apply(p: &Preset, w: &mut Workspace) -> Result<usize, &'static str> {
    if !p.current.valid()
        || p.names.iter().any(|b| !valid_name(b.value()))
        || p.profiles
            .iter()
            .any(|p| !valid_name(p.name.value()) || !p.settings.valid())
    {
        return Err("Configuracao invalida; ambiente mantido.");
    }
    let theme = p.current.apply(&mut w.preferences)?;
    w.session.names = p.names;
    w.profiles.entries = p.profiles;
    w.profiles.select(0);
    Ok(theme)
}
