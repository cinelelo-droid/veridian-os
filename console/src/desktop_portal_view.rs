//! Theme-aware portal surfaces. All actions are owned by desktop_portal.
use crate::{
    canvas::{Paint, Pixels},
    controls, desktop_portal as portal,
    theme::Theme,
    workbench::{BACK, FIELD, RUN, SECOND, Tool},
    workspace::Workspace,
};
fn label(p: &mut dyn Pixels, t: &Theme, x: usize, y: usize, b: &[u8], width: usize) {
    controls::name_label(
        p,
        x,
        y,
        b,
        width,
        t.palette.ink,
        Paint::Solid(t.palette.paper),
    );
}
fn number(p: &mut dyn Pixels, t: &Theme, x: usize, y: usize, n: usize) {
    let mut digits = [0; 21];
    controls::name_label(
        p,
        x,
        y,
        crate::calculator::number(n as i64, &mut digits),
        48,
        t.palette.ink,
        Paint::Solid(t.palette.menu),
    );
}
fn summary(w: &Workspace, p: &mut dyn Pixels, t: &Theme, tool: Tool) {
    controls::button(p, t, FIELD, b"", false);
    let bg = Paint::Solid(t.palette.menu);
    if tool == Tool::Home {
        for (x, b, n) in [
            (
                138,
                b"Notas:" as &[u8],
                w.notes.notebook.live.iter().filter(|&&b| b).count(),
            ),
            (
                254,
                b"Vistas:",
                (0..4).map(|s| w.session.space_count(s)).sum(),
            ),
            (370, b"Nao lidas:", w.activity.unread()),
            (530, b"Espaco:", w.session.space + 1),
        ] {
            controls::name_label(p, x, 174, b, 72, t.palette.ink, bg);
            number(p, t, x + 76, 174, n);
        }
    } else {
        controls::name_label(p, 138, 174, b"Posicao atual:", 112, t.palette.ink, bg);
        number(p, t, 252, 174, w.portal.history.cursor + 1);
        controls::name_label(p, 326, 174, b"de", 24, t.palette.ink, bg);
        number(p, t, 356, 174, w.portal.history.len);
    }
}
#[inline(never)]
fn home(w: &Workspace, p: &mut dyn Pixels, t: &Theme) {
    const NAMES: [&[u8]; 8] = [
        b"Continuar a nota",
        b"Pesquisar na sessao",
        b"Atalhos pessoais",
        b"Notificacoes",
        b"Vistas abertas",
        b"Historico de navegacao",
        b"Pontos de recuperacao",
        b"Comandos favoritos",
    ];
    let details: [&[u8]; 8] = [
        w.notes.tab_name(w.notes.notebook.active),
        b"Notas, copia, avisos, apps e comandos",
        b"Ligacoes que guardaste nesta sessao",
        if w.activity.quiet {
            b"Silencio ativo; o historico continua"
        } else {
            b"Resultados das operacoes na RAM"
        },
        b"Restaurar e alternar entre vistas",
        b"Voltar e avancar sem copiar documentos",
        b"Restaurar cria uma nova nota",
        b"Os teus comandos fixados na Oficina",
    ];
    for i in 0..8 {
        let r = portal::card(i);
        controls::button(p, t, r, b"", false);
        let bg = Paint::Solid(t.palette.menu);
        controls::name_label(
            p,
            r.x + 8,
            r.y + 4,
            NAMES[i],
            r.width - 16,
            t.palette.ink,
            bg,
        );
        controls::name_label(
            p,
            r.x + 8,
            r.y + 22,
            details[i],
            r.width - 16,
            t.palette.muted,
            bg,
        );
    }
}
#[inline(never)]
fn list(w: &Workspace, p: &mut dyn Pixels, t: &Theme, tool: Tool) {
    let total = portal::count(w, tool);
    if total == 0 {
        label(
            p,
            t,
            136,
            220,
            if tool == Tool::Links {
                b"Sem atalhos. Pesquisa um resultado e guarda-o."
            } else {
                b"Sem resultados nesta colecao."
            },
            528,
        );
    }
    for row in w.workbench.top..(w.workbench.top + portal::PAGE).min(total) {
        let r = portal::row(row - w.workbench.top);
        let (title, detail, body, selected) = if tool == Tool::Search {
            let item = portal::search_at(w, row).unwrap();
            (
                item.label,
                portal::kind(item.target.kind),
                item.body
                    .split(|&b| b == b'\n')
                    .next()
                    .unwrap_or(item.detail),
                Some(item.target) == w.portal.target,
            )
        } else if tool == Tool::Links {
            // A copied small name is painted below; references must remain provider-owned.
            let link = portal::link_at(w, row).unwrap();
            let selected = Some(link.identity) == w.portal.link;
            let fill = Paint::Solid(if selected {
                t.palette.accent
            } else {
                t.palette.menu
            });
            let ink = if selected {
                t.palette.paper
            } else {
                t.palette.ink
            };
            controls::button(p, t, r, b"", selected);
            controls::name_label(p, 136, r.y + 4, link.name.value(), 528, ink, fill);
            controls::name_label(
                p,
                136,
                r.y + 22,
                portal::resolve(w, link.target)
                    .map_or(b"Origem indisponivel nesta sessao." as &[u8], |i| i.label),
                528,
                ink,
                fill,
            );
            continue;
        } else {
            let index = w.portal.history.len - 1 - row;
            let location = w.portal.history.entries[index];
            let moved = w.session.home(location.app) != location.space;
            (
                crate::actions::title(location.app as u8),
                w.session.space_name(location.space),
                if moved {
                    b"Vista movida; esta posicao ficou indisponivel" as &[u8]
                } else {
                    b"Abrir a vista; os dados sao preservados"
                } as &[u8],
                row == w.workbench.selected,
            )
        };
        let fill = Paint::Solid(if selected {
            t.palette.accent
        } else {
            t.palette.menu
        });
        let ink = if selected {
            t.palette.paper
        } else {
            t.palette.ink
        };
        controls::button(p, t, r, b"", selected);
        controls::name_label(p, 136, r.y + 4, title, 506, ink, fill);
        controls::name_label(p, 136, r.y + 22, detail, 120, ink, fill);
        controls::name_label(p, 266, r.y + 22, body, 398, ink, fill);
        if tool == Tool::Trail && w.portal.history.len - 1 - row == w.portal.history.cursor {
            controls::name_label(p, 650, r.y + 4, b"*", 16, ink, fill);
        }
    }
}
#[inline(never)]
pub fn paint(w: &Workspace, tool: Tool, p: &mut dyn Pixels, t: &Theme) {
    match tool {
        Tool::Home | Tool::Trail => summary(w, p, t, tool),
        Tool::Links if w.portal.editing => {
            crate::input_field::paint(p, t, FIELD, &w.portal.name, true)
        }
        _ => crate::input_field::paint(p, t, FIELD, &w.workbench.query, true),
    }
    if tool == Tool::Home {
        home(w, p, t);
    } else {
        list(w, p, t, tool);
    }
    let buttons: [&[u8]; 4] = match tool {
        Tool::Home => [
            b"Nova nota",
            b"Gestor notas",
            b"Historico copia",
            b"Aplicacoes",
        ],
        Tool::Search => [b"Tudo", b"Conteudo", b"Apps / comandos", b"Guardar atalho"],
        Tool::Links => [b"Abrir", b"Renomear", b"Apagar", b"Nova pesquisa"],
        _ => [b"Anterior", b"Seguinte", b"Limpar", b"Atualizar"],
    };
    for (i, name) in buttons.iter().enumerate() {
        controls::button(p, t, portal::ACTIONS[i], name, false);
    }
    if let Some(status) = w.workbench.status {
        label(p, t, 128, 445, status.as_bytes(), 544);
    } else if tool == Tool::Search {
        label(
            p,
            t,
            128,
            445,
            b"Enter abre. Ctrl+D guarda um atalho sem copiar dados.",
            544,
        );
    } else if tool == Tool::Links && w.portal.editing {
        label(
            p,
            t,
            128,
            445,
            b"Enter guarda o nome. Esc cancela; a origem e preservada.",
            544,
        );
    }
    controls::button(p, t, BACK, b"Voltar / Esc", false);
    controls::button(
        p,
        t,
        portal::AUX,
        match tool {
            Tool::Home => b"Atalhos",
            Tool::Search => b"Guardar atalho",
            Tool::Links => b"Pesquisar",
            _ => b"Inicio",
        },
        false,
    );
    controls::button(
        p,
        t,
        SECOND,
        match tool {
            Tool::Home => b"Vistas",
            Tool::Search => match w.portal.filter {
                1 => b"Conteudo / Tab",
                2 => b"Apps / Tab",
                _ => b"Tudo / Tab",
            },
            Tool::Links => b"Limpar filtro",
            _ => b"Pesquisar",
        },
        false,
    );
    controls::button(
        p,
        t,
        RUN,
        if tool == Tool::Home {
            b"Pesquisar"
        } else if w.portal.editing {
            b"Guardar nome"
        } else {
            b"Abrir"
        },
        false,
    );
}
