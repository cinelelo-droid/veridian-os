//! Graphical onboarding and shortcuts, with real application launch controls.
use crate::{
    actions::App,
    canvas::{self, Paint, Pixels},
    controls,
    keyboard::Navigation,
    layout::Rect,
    theme::Theme,
};
const TABS: &[&[u8]] = &[b"Comecar", b"Atalhos", b"Terminal", b"Notas"];
const PAGES: &[&[&[u8]]] = &[
    &[
        b"Bem-vindo ao VeridianOS",
        b"Abre uma aplicacao no dock ou usa as teclas F1 a F7.",
        b"Os ficheiros e o terminal mantem o seu estado ao alternar.",
        b"No monitor podes ver processos, filtrar e atualizar a lista.",
        b"Nas definicoes podes escolher um ambiente claro ou escuro.",
        b"Ctrl+Espaco pesquisa. Alt+Tab regressa a ultima aplicacao.",
    ],
    &[
        b"Move-te com o teclado",
        b"F1 Ajuda     F2 Ficheiros     F3 Processos",
        b"F4 Terminal   F5 Tema   F6 Definicoes   F7 Notas",
        b"Esc volta ao terminal; no leitor volta primeiro a lista.",
        b"Setas selecionam. PageUp e PageDown mudam de pagina.",
        b"Ficheiros: Enter le; R atualiza ou rele o ficheiro.",
        b"Processos: A mostra todos; V mostra ativos; R atualiza.",
        b"F8 ou Ctrl+Espaco pesquisa apps. F9 ou Alt+Tab alterna.",
    ],
    &[
        b"O terminal continua disponivel",
        b"help mostra os comandos disponiveis.",
        b"run ls -l blk: lista os ficheiros do disco.",
        b"run cat blk:hello.txt le um ficheiro.",
        b"ps --brief mostra a tabela de processos.",
        b"Ctrl+L limpa o ecra. Ctrl+U apaga a linha atual.",
        b"A entrada pela porta serie abre o terminal automaticamente.",
    ],
    &[
        b"F7 abre as tuas Notas",
        b"Shift+setas seleciona texto; Ctrl+A seleciona tudo.",
        b"Ctrl+C copia; Ctrl+X corta; Ctrl+V cola na nota.",
        b"Ctrl+Z desfaz; Ctrl+Y refaz os ultimos 32 passos.",
        b"Ctrl+F pesquisa; Enter ou Ctrl+G salta ao resultado seguinte.",
        b"Ctrl+S guarda como novo ficheiro na RAM; Ctrl+N cria nota.",
        b"A RAM perde-se ao reiniciar. Esc fecha primeiro a pesquisa.",
    ],
];
pub struct Help {
    pub page: usize,
}
impl Help {
    pub const fn new() -> Self {
        Self { page: 0 }
    }
    fn tab(index: usize) -> Rect {
        Rect::new(52 + index * 150, 112, 136, 32)
    }
    pub fn navigate(&mut self, key: Navigation) {
        self.page = match key {
            Navigation::Up | Navigation::PageUp => self.page.saturating_sub(1),
            Navigation::Down | Navigation::PageDown => (self.page + 1).min(PAGES.len() - 1),
        };
    }
    pub fn key(&mut self, byte: u8) {
        if byte == b'\t' {
            self.page = (self.page + 1) % PAGES.len();
        }
    }
    pub fn click(&mut self, x: usize, y: usize) -> Option<App> {
        for index in 0..TABS.len() {
            if controls::contains(Self::tab(index), x, y) {
                self.page = index;
            }
        }
        for (index, app) in [App::Files, App::Processes, App::Preferences]
            .iter()
            .enumerate()
        {
            if controls::contains(Rect::new(52 + index * 230, 450, 210, 32), x, y) {
                return Some(*app);
            }
        }
        None
    }
    pub fn paint(&self, pixels: &mut impl Pixels, theme: &Theme) {
        canvas::rect(pixels, 32, 100, 736, 400, Paint::Solid(theme.palette.paper));
        for (index, label) in TABS.iter().enumerate() {
            controls::button(pixels, theme, Self::tab(index), label, self.page == index);
        }
        for (index, line) in PAGES[self.page].iter().enumerate() {
            controls::text(pixels, theme, 56, 174 + index * 35, line, index != 0);
        }
        for (index, label) in [
            b"Abrir Ficheiros" as &[u8],
            b"Ver Processos",
            b"Abrir Definicoes",
        ]
        .iter()
        .enumerate()
        {
            controls::button(
                pixels,
                theme,
                Rect::new(52 + index * 230, 450, 210, 32),
                label,
                false,
            );
        }
    }
}
