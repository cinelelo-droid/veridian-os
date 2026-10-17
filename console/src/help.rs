//! Graphical onboarding and shortcuts, with real application launch controls.
use crate::{
    actions::App,
    canvas::{self, Paint, Pixels},
    controls,
    keyboard::Navigation,
    layout::Rect,
    theme::Theme,
};
const TABS: &[&[u8]] = &[
    b"Comecar",
    b"Atalhos",
    b"Terminal",
    b"Notas",
    b"Ficheiros",
    b"Calculo",
];
pub const QUERY: Rect = Rect::new(56, 154, 688, 30);
const PAGES: &[&[&[u8]]] = &[
    &[
        b"Bem-vindo ao VeridianOS",
        b"Abre uma aplicacao no dock ou usa as teclas F1 a F7.",
        b"Os botoes da moldura fecham, minimizam e expandem vistas.",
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
        b"F10 mostra vistas abertas. F11 consulta notificacoes.",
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
        b"Arrasta texto ou usa Shift+setas. Ctrl+A seleciona tudo.",
        b"Ctrl+C copia; Ctrl+X corta; Ctrl+V cola na nota.",
        b"Ctrl+Z desfaz; Ctrl+Y refaz neste documento.",
        b"Ctrl+F pesquisa. Ctrl+G abre ferramentas; Ctrl+O mostra estrutura.",
        b"Ctrl+S guarda na RAM; Ctrl+N limpa a nota atual.",
        b"Ctrl+T novo separador. Ctrl+Tab alterna. Ctrl+W fecha.",
        b"Ctrl+E: modelos, Markdown, pesquisa global, comparar e proteger.",
    ],
    &[
        b"Navegar e ler ficheiros",
        b"Disco e RAM sao raizes planas. Alt+setas percorre o historico.",
        b"Ctrl+F filtra nomes; Ordem alterna nome e tamanho.",
        b"Enter le texto ou hexadecimal. Ctrl+P abre propriedades.",
        b"Ctrl+B guarda um favorito. Recentes guarda leituras aceites.",
        b"Copiar p/ RAM cria um nome novo; nao substitui ficheiros.",
        b"Favoritos, Recentes e ficheiros RAM duram esta sessao.",
        b"Ctrl+E: filtros avancados, procurar bytes e inspecionar offsets.",
    ],
    &[
        b"Calculadora de inteiros (F12)",
        b"Usa + - * / %, parenteses e Enter. A divisao trunca para zero.",
        b"M+ e M- acumulam o resultado; MR insere memoria; MC limpa.",
        b"A insere o ultimo resultado valido. Setas recuperam calculos.",
        b"Overflow e divisao por zero recusam a operacao.",
        b"A memoria e o historico duram esta sessao.",
        b"Ctrl+E abre o modo programador e o conversor de unidades.",
    ],
];
pub struct Help {
    pub page: usize,
    pub query: crate::buffer::Buffer<32>,
    pub searching: bool,
    pub error: Option<&'static str>,
}
impl Help {
    pub const fn new() -> Self {
        Self {
            page: 0,
            query: crate::buffer::Buffer::new(),
            searching: false,
            error: None,
        }
    }
    fn tab(index: usize) -> Rect {
        Rect::new(52 + index * 116, 112, 108, 32)
    }
    #[inline(never)]
    pub fn matches(&self, page: usize) -> bool {
        self.query.len == 0
            || core::iter::once(TABS[page])
                .chain(PAGES[page].iter().copied())
                .any(|line| {
                    line.windows(self.query.len)
                        .any(|w| w.eq_ignore_ascii_case(self.query.value()))
                })
    }
    #[inline(never)]
    pub fn count(&self) -> usize {
        (0..PAGES.len()).filter(|&i| self.matches(i)).count()
    }
    pub fn clear(&mut self) {
        self.query.clear();
        self.searching = false;
        self.error = None;
    }
    #[inline(never)]
    pub fn navigate(&mut self, key: Navigation) {
        let forward = matches!(key, Navigation::Down | Navigation::PageDown);
        for distance in 1..=PAGES.len() {
            let page = if forward {
                (self.page + distance) % PAGES.len()
            } else {
                (self.page + PAGES.len() - distance) % PAGES.len()
            };
            if self.matches(page) {
                self.page = page;
                break;
            }
        }
    }
    pub fn edit(&mut self, key: crate::keyboard::Edit) {
        if self.searching {
            self.query.edit(key);
        }
    }
    #[inline(never)]
    pub fn key(&mut self, byte: u8) {
        self.error = None;
        match byte {
            6 => self.searching = true,
            27 => self.clear(),
            b'\n' | b'\r' => self.searching = false,
            b'\t' => self.navigate(Navigation::Down),
            8 | 127 | 21 | b' '..=b'~' => {
                self.searching = true;
                if !self.query.key(byte) && (32..=126).contains(&byte) {
                    self.error = Some("Maximo de 32 caracteres.");
                }
                if !self.matches(self.page) {
                    self.navigate(Navigation::Down);
                }
            }
            _ => {}
        }
    }
    pub fn click(&mut self, x: usize, y: usize) -> Option<App> {
        if controls::contains(QUERY, x, y) {
            self.searching = true;
            return None;
        }
        for index in 0..TABS.len() {
            if controls::contains(Self::tab(index), x, y) {
                self.clear();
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
    #[inline(never)]
    pub fn paint(&self, pixels: &mut impl Pixels, theme: &Theme) {
        canvas::rect(pixels, 32, 100, 736, 400, Paint::Solid(theme.palette.paper));
        for (index, label) in TABS.iter().enumerate() {
            controls::button(pixels, theme, Self::tab(index), label, self.page == index);
        }
        controls::button(pixels, theme, QUERY, b"", self.searching);
        let bg = if self.searching {
            theme.palette.accent
        } else {
            theme.palette.menu
        };
        let ink = if self.searching {
            theme.palette.paper
        } else {
            theme.palette.ink
        };
        crate::canvas::label(
            pixels,
            64,
            162,
            if self.query.len == 0 {
                b"Pesquisar em toda a ajuda (Ctrl+F)"
            } else {
                self.query.value()
            },
            crate::fonts::UI,
            ink,
            Paint::Solid(bg),
        );
        let count = self.count();
        if count == 0 {
            controls::text(
                pixels,
                theme,
                56,
                208,
                b"Sem resultados. Esc limpa a pesquisa.",
                true,
            );
        }
        for (index, line) in PAGES[self.page].iter().filter(|_| count != 0).enumerate() {
            controls::text(pixels, theme, 56, 196 + index * 30, line, index != 0);
        }
        if let Some(error) = self.error {
            controls::text(pixels, theme, 56, 426, error.as_bytes(), true);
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
