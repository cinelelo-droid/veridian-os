//! Native tool catalogue/controller. Pure model changes; no IPC or device access.
use crate::{
    actions::App,
    buffer::Buffer,
    canvas::{self, Paint, Pixels},
    controls,
    desktop_events::Event,
    keyboard::Navigation,
    layout::Rect,
    theme::Theme,
    workspace::{Command, Workspace},
};
pub const MENU: Rect = Rect::new(370, 0, 56, 27);
pub const MENU_LABEL: &[u8] = b"Oficina";
pub const HELP: Rect = Rect::new(636,112,36,24);
pub const FIELD: Rect = Rect::new(128, 166, 544, 30);
pub const BACK: Rect = Rect::new(128, 466, 124, 28);
pub const RUN: Rect = Rect::new(548, 466, 124, 28);
pub const SECOND: Rect = Rect::new(394, 466, 144, 28);
pub fn row(i: usize) -> Rect {
    Rect::new(128, 208 + i * 30, 544, 28)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Templates,
    Clean,
    Sort,
    Unique,
    Preview,
    AllSearch,
    Clips,
    Compare,
    Lock,
    Filter,
    Find,
    HexFind,
    Offset,
    HexView,
    Programmer,
    Units,
    Spaces,
    Profiles,
    Recovery,
    Table,
    FileCompare,
    Tasks,
    Json,
    Merge,
    Replace,
    Preset,
    Agenda,
    Snippets,
    Codec,
    Finance,
    Layouts,
    Studio,
    Contacts,
    Worksheet,
    Transform,
    Digest,
    Chart,
    Pattern,
    TemplateFill,
    Report,
    Metrics,
    Documents,
    Home,
    Search,
    Links,
    Trail,
    Notices,
    OpenWith,
    RecentDocuments,
    SaveAll,
    CopyMany,
    Transfers,
    Wallpaper,
    Dock,
    ThemeEditor,
    ControlCentre,
    StyleExchange,
    CommandHistory,
    SavedCommands,
    CommandComposer,
    TerminalCapture,
    TerminalMarks,
    Indent,
    LineArrange,
    Comments,
    Delimiters,
    NoteMarks,
    ProcessInspect,
    ProcessCompare,
    ProcessWatch,
    ProcessEvents,
    ProcessReport,
    ViewManager,
    MoveViews,
    FocusViews,
    LayoutHistory,
    LayoutExchange,
    FileIndex,
    SavedFileSearch,
    DirectoryCompare,
    StorageSummary,
    FileInventory,
}
pub struct Entry {
    pub tool: Tool,
    pub title: &'static [u8],
    pub detail: &'static [u8],
}
pub const CATALOG: &[Entry] = &[
    Entry {
        tool: Tool::Templates,
        title: b"Notas: modelos de documentos",
        detail: b"Reuniao, projeto e lista de tarefas; insercao atomica.",
    },
    Entry {
        tool: Tool::Clean,
        title: b"Notas: limpar espacos e linhas vazias",
        detail: b"Documento inteiro; remove espacos finais e vazios repetidos.",
    },
    Entry {
        tool: Tool::Sort,
        title: b"Notas: ordenar linhas",
        detail: b"Selecao ou documento inteiro; ordem ASCII estavel.",
    },
    Entry {
        tool: Tool::Unique,
        title: b"Notas: ordenar e remover duplicados",
        detail: b"Selecao ou documento inteiro; uma etapa de desfazer.",
    },
    Entry {
        tool: Tool::Preview,
        title: b"Notas: pre-visualizar Markdown",
        detail: b"Titulos, tarefas, citacoes e blocos de codigo; so leitura.",
    },
    Entry {
        tool: Tool::AllSearch,
        title: b"Notas: pesquisar todos os separadores",
        detail: b"Pesquisa ASCII sem distinguir maiusculas; Enter abre resultado.",
    },
    Entry {
        tool: Tool::Clips,
        title: b"Notas: historico da area de transferencia",
        detail: b"Quatro textos; pesquisa, fixa, pre-visualiza, copia e cola com identidade.",
    },
    Entry {
        tool: Tool::Compare,
        title: b"Notas: comparar separadores",
        detail: b"Compara linhas na mesma posicao; Tab muda o outro documento.",
    },
    Entry {
        tool: Tool::Lock,
        title: b"Notas: proteger ou permitir edicao",
        detail: b"Protecao por separador; permite navegar, copiar e guardar.",
    },
    Entry {
        tool: Tool::Filter,
        title: b"Ficheiros: filtro avancado",
        detail: b"AND: *.txt !old ext:txt min:10 max:900 type:file/dir/exec",
    },
    Entry {
        tool: Tool::Find,
        title: b"Ficheiros: procurar texto no conteudo",
        detail: b"Pesquisa apenas os ate 1024 bytes capturados; sem distinguir caixa.",
    },
    Entry {
        tool: Tool::HexFind,
        title: b"Ficheiros: procurar sequencia hexadecimal",
        detail: b"Exemplo: 48 65 6C 6C 6F. Nao le alem do prefixo capturado.",
    },
    Entry {
        tool: Tool::Offset,
        title: b"Ficheiros: ir para byte e inspecionar",
        detail: b"Offset decimal ou 0xHEX; mostra decimal, hexadecimal e binario.",
    },
    Entry {
        tool: Tool::HexView,
        title: b"Ficheiros: alternar vista hexadecimal",
        detail: b"Texto e bytes partilham os mesmos dados e o mesmo limite.",
    },
    Entry {
        tool: Tool::Programmer,
        title: b"Calculo: modo programador de 64 bits",
        detail: b"0xHEX, 0bBIN, + - * / % & | ^ ~ << >> e parenteses.",
    },
    Entry {
        tool: Tool::Units,
        title: b"Calculo: converter unidades exatas",
        detail: b"Exemplo: 12.5 km m. Ate seis casas; sem arredondamento.",
    },
    Entry {tool: Tool::Spaces, title:b"Ambiente: espacos de trabalho", detail:b"Quatro espacos; muda, renomeia e move a vista ativa."},
    Entry {tool: Tool::Profiles, title:b"Ambiente: perfis visuais", detail:b"Edita um rascunho, guarda quatro perfis e aplica quando quiseres."},
    Entry {tool: Tool::Recovery, title:b"Notas: pontos de recuperacao", detail:b"Quatro copias da sessao; restaurar cria uma nova nota."},
    Entry {tool: Tool::Table, title:b"Notas: editor de tabelas CSV", detail:b"CSV, ponto e virgula ou Tab. 16 linhas, 8 colunas; aplicar numa etapa."},
    Entry {tool: Tool::FileCompare, title:b"Ficheiros: comparar capturas binarias", detail:b"Fixa A, abre outro ficheiro e compara B; prefixos nao provam igualdade."},
    Entry {tool: Tool::Tasks, title:b"Notas: quadro de tarefas", detail:b"Tarefas Markdown: adicionar, editar, filtrar e concluir num rascunho."},
    Entry {tool: Tool::Json, title:b"Notas: explorar e formatar JSON", detail:b"Arvore de valores, diagnostico por byte e formatacao transacional."},
    Entry {tool: Tool::Merge, title:b"Notas: integrar diferencas entre notas", detail:b"Alinhamento por linhas; aceita diferencas sem alterar a referencia."},
    Entry {tool: Tool::Replace, title:b"Notas: substituir em todos os separadores", detail:b"Pre-visualizacao completa; todas as notas sao validadas antes de aplicar."},
    Entry {tool: Tool::Preset, title:b"Ambiente: configuracoes portateis", detail:b"Exporta e importa temas, perfis e nomes dos espacos como texto versionado."},
    Entry {tool: Tool::Agenda, title:b"Agenda: calendario e compromissos", detail:b"Calendario gregoriano e 16 compromissos; importar e exportar como texto."},
    Entry {tool: Tool::Snippets, title:b"Notas: biblioteca de trechos", detail:b"Oito textos com nome; capturar selecao e inserir numa etapa de desfazer."},
    Entry {tool: Tool::Codec, title:b"Dados: Base64, hexadecimal e URL", detail:b"Conversao estrita, pre-visualizacao e diagnostico; sem executar dados."},
    Entry {tool: Tool::Finance, title:b"Calculo: financas e reparticoes", detail:b"IVA, descontos, margem e divisao exata em centimos; arredondamento explicito."},
    Entry {tool: Tool::Layouts, title:b"Ambiente: layouts de trabalho", detail:b"Quatro disposicoes guardadas das sete vistas, sem reconstruir documentos."},
    Entry {tool:Tool::Studio,title:b"Criar: desenho de pixeis",detail:b"Tela 24x12, linha, retangulo e preenchimento; importar e exportar PBM."},
    Entry {tool:Tool::Contacts,title:b"Pessoas: contactos pesquisaveis",detail:b"Oito contactos com nome, email e telefone; importar e exportar como texto."},
    Entry {tool:Tool::Worksheet,title:b"Calculo: folha com formulas",detail:b"A1:D4, referencias, SUM/MIN/MAX, erros e ciclos; inteiros de 64 bits."},
    Entry {tool:Tool::Transform,title:b"Notas: transformar texto",detail:b"Caixa, prefixo, numeracao e largura; pre-visualizar antes de aplicar."},
    Entry {tool:Tool::Digest,title:b"Dados: verificar SHA-256",detail:b"Hash da captura de nota ou ficheiro; compara esperado e identifica prefixos."},
    Entry {tool:Tool::Chart,title:b"Dados: graficos de barras",detail:b"CSV de nomes e inteiros, barras positivas e negativas; exporta um resumo."},
    Entry {tool:Tool::Pattern,title:b"Notas: pesquisar padroes",detail:b"Glob ? * e escapes, caixa e linha inteira; resultados com salto para a origem."},
    Entry {tool:Tool::TemplateFill,title:b"Notas: modelos com variaveis",detail:b"Campos {{nome}} e nome=valor; pre-visualizacao antes de aplicar numa etapa."},
    Entry {tool:Tool::Report,title:b"Dados: relatorios de tabelas",detail:b"CSV para Markdown, JSON ou CSV normalizado; transposicao e aplicacao protegida."},
    Entry {tool:Tool::Metrics,title:b"Notas: estatisticas do documento",detail:b"Palavras, linhas, leitura estimada e oito frequencias; captura e relatorio."},
    Entry {tool:Tool::Documents,title:b"Notas: gestor de documentos",detail:b"Pesquisar, abrir, duplicar, proteger e fechar notas com recuperacao."},
    Entry {tool:Tool::Home,title:b"Ambiente: inicio",detail:b"Continuar notas, pesquisar conteudo, atalhos e atividade da sessao."},
    Entry {tool:Tool::Search,title:b"Ambiente: pesquisa unificada",detail:b"Procura notas, copia, recuperacao, notificacoes, aplicacoes e comandos."},
    Entry {tool:Tool::Links,title:b"Ambiente: atalhos pessoais",detail:b"Oito ligacoes com nome, identidade de origem e gestao sem copiar dados."},
    Entry {tool:Tool::Trail,title:b"Ambiente: historico de navegacao",detail:b"Dezasseis posicoes; anterior e seguinte conservam modelos e espacos."},
    Entry {tool:Tool::Notices,title:b"Ambiente: centro de notificacoes",detail:b"Pesquisa, filtra falhas, consulta detalhes e silencia avisos sem perder historico."},
    Entry {tool:Tool::OpenWith,title:b"Ficheiros: abrir com",detail:b"Escolhe Notas, Markdown, tabela, JSON ou bytes; a origem e preservada."},
    Entry {tool:Tool::RecentDocuments,title:b"Documentos: biblioteca recente",detail:b"Doze referencias de operacoes concluidas; pesquisa, fixa e escolhe o leitor."},
    Entry {tool:Tool::SaveAll,title:b"Notas: guardar copias de todas",detail:b"Prepara ate quatro revisoes; nomes numerados novos na RAM."},
    Entry {tool:Tool::CopyMany,title:b"Ficheiros: copiar varios",detail:b"Seleciona ate quatro ficheiros completos; prefixo + nome original."},
    Entry {tool:Tool::Transfers,title:b"Sistema: operacoes de ficheiros",detail:b"Fila partilhada: iniciar, pausar, cancelar os seguintes e ver resultados."},
    Entry {tool:Tool::Wallpaper,title:b"Ambiente: fundos da secretaria",detail:b"Cinco ambientes e fundo RGB; pre-visualizar, aplicar e repor."},
    Entry {tool:Tool::Dock,title:b"Ambiente: organizar o Dock",detail:b"Reordena e oculta apps sem fechar vistas; Terminal sempre acessivel."},
    Entry {tool:Tool::ThemeEditor,title:b"Ambiente: editor de tema pessoal",detail:b"Quatro cores RGB, validacao de separacao tonal e prioridade de acessibilidade."},
    Entry {tool:Tool::ControlCentre,title:b"Ambiente: centro de controlos",detail:b"Tema, realce, contraste, cursor, avisos e fundos num unico local."},
    Entry {tool:Tool::StyleExchange,title:b"Ambiente: configuracao de estilo",detail:b"Exportar nota, validar captura e importar fundo, cores e Dock atomicamente."},
    Entry {tool:Tool::CommandHistory,title:b"Terminal: historico de comandos",detail:b"Oito comandos enviados; pesquisa, guarda e prepara sem Enter automatico."},
    Entry {tool:Tool::SavedCommands,title:b"Terminal: biblioteca de comandos",detail:b"Oito comandos com nome; editar, confirmar substituicao e preparar uma linha."},
    Entry {tool:Tool::CommandComposer,title:b"Terminal: compor comandos",detail:b"Seis comandos e argumento literal; pre-visualizacao antes de enviar a linha."},
    Entry {tool:Tool::TerminalCapture,title:b"Terminal: capturar saida",detail:b"Intervalo do historico retido para uma nova nota; recusa uma captura alterada."},
    Entry {tool:Tool::TerminalMarks,title:b"Terminal: marcadores de saida",detail:b"Oito ligacoes a linhas; regressa a saida retida sem copiar os dados."},
    Entry {tool:Tool::Indent,title:b"Notas: indentar blocos",detail:b"Dois ou quatro espacos; previa selada e uma etapa de desfazer."},
    Entry {tool:Tool::LineArrange,title:b"Notas: reorganizar linhas",detail:b"Mover blocos, juntar linhas e cortar no cursor; previa antes de aplicar."},
    Entry {tool:Tool::Comments,title:b"Notas: comentarios de codigo",detail:b"Alternar #, // ou -- depois da indentacao; protege a origem capturada."},
    Entry {tool:Tool::Delimiters,title:b"Notas: explorar delimitadores",detail:b"Pares e diagnosticos com salto para a abertura ou fecho na revisao analisada."},
    Entry {tool:Tool::NoteMarks,title:b"Notas: marcadores de leitura",detail:b"Oito nomes ligados a uma nota e revisao; Tab alterna nome e linha coluna."},
    Entry {tool:Tool::ProcessInspect,title:b"Processos: inspetor detalhado",detail:b"Pesquisa nome ou pid:numero, filtra estados e acompanha uma identidade."},
    Entry {tool:Tool::ProcessCompare,title:b"Processos: comparar capturas",detail:b"Fixa uma referencia e compara capturas completas, sem deduzir eventos ocultos."},
    Entry {tool:Tool::ProcessWatch,title:b"Processos: acompanhamento",detail:b"Oito referencias com alertas entre consultas; reconhecer e retirar por identidade."},
    Entry {tool:Tool::ProcessEvents,title:b"Processos: historico de alteracoes",detail:b"Dezasseis diferencas observadas, carimbo e sequencia; ausente nao significa terminado."},
    Entry {tool:Tool::ProcessReport,title:b"Processos: relatorios de diagnostico",detail:b"Preparar texto da captura e exportar uma nova nota, sem substituir documentos."},
    Entry {tool:Tool::ViewManager,title:b"Ambiente: gestor de vistas",detail:b"Todas as apps e espacos; pesquisar, abrir e preparar minimizar ou expandir."},
    Entry {tool:Tool::MoveViews,title:b"Ambiente: mover vistas em lote",detail:b"Marca vistas e prepara o destino; aplicar valida a disposicao inteira."},
    Entry {tool:Tool::FocusViews,title:b"Ambiente: planos de foco",detail:b"Conserva as vistas marcadas e minimiza as outras neste espaco."},
    Entry {tool:Tool::LayoutHistory,title:b"Ambiente: historico de disposicoes",detail:b"Quatro alteracoes destas ferramentas; previa de desfazer e refazer."},
    Entry {tool:Tool::LayoutExchange,title:b"Ambiente: layouts portateis",detail:b"Exporta a disposicao e valida uma nota versionada antes de importar."},
    Entry {tool:Tool::FileIndex,title:b"Ficheiros: pesquisa conjunta",detail:b"Disco e RAM observados, filtro por nome/tipo/tamanho e abertura com leitura fresca."},
    Entry {tool:Tool::SavedFileSearch,title:b"Ficheiros: pesquisas guardadas",detail:b"Oito filtros com nome e ambito; gestao por referencias, sem copiar ficheiros."},
    Entry {tool:Tool::DirectoryCompare,title:b"Ficheiros: comparar listagens",detail:b"Fixa duas leituras de base e compara nomes, tamanhos e flags; nao compara conteudos."},
    Entry {tool:Tool::StorageSummary,title:b"Ficheiros: resumo de armazenamento",detail:b"Contagens e tamanhos observados por local ou categoria; nao mede espaco livre."},
    Entry {tool:Tool::FileInventory,title:b"Ficheiros: inventarios exportaveis",detail:b"Paginas filtradas, diferencas ou resumo para uma nova nota; leituras seladas."},
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Catalog,
    Tool(Tool),
}
pub struct Panel {
    pub index:crate::command_index::Index,
    pub hub:crate::desktop_hub::State,
    pub open: bool,
    pub mode: Mode,
    pub query: Buffer<64>,
    pub selected: usize,
    pub top: usize,
    pub other: usize,
    pub hit: Option<usize>,
    pub status: Option<&'static str>,
    pub value: Option<u64>,
    pub result: Buffer<64>,
    pub scratch: Buffer<1024>,
}
impl Panel {
    pub const fn new() -> Self {
        Self {
            index:crate::command_index::Index::new(),
            hub:crate::desktop_hub::State::new(),
            open: false,
            mode: Mode::Catalog,
            query: Buffer::new(),
            selected: 0,
            top: 0,
            other: 0,
            hit: None,
            status: None,
            value: None,
            result: Buffer::new(),
            scratch: Buffer::new(),
        }
    }
    pub fn show(&mut self) {
        self.open = true;
        self.hub.help=false;
        self.index.filter=crate::command_index::Filter::All;
        self.index.rebuild(b"");
        self.mode = Mode::Catalog;
        self.query.clear();
        self.selected = 0;
        self.top = 0;
        self.status = None;
    }
    fn count(&self, w: &Workspace) -> usize {
        match self.mode {
            Mode::Catalog => self.index.len,
            Mode::Tool(Tool::Templates) => crate::text_batch::TEMPLATES.len(),
            Mode::Tool(Tool::Clips) => w.notes.clips.len,
            Mode::Tool(Tool::AllSearch) => {
                crate::notebook_query::visit(&w.notes, self.query.value(), |_| {})
            }
            Mode::Tool(Tool::Compare) => other_bytes(w).map_or(0, |b| {
                crate::notebook_query::differences(w.notes.document.text.value(), b, |_| {})
            }),
            Mode::Tool(Tool::Preview) => {
                crate::markup::visit(w.notes.document.text.value(), |_, _, _| {})
            }
            _ => 0,
        }
    }
}
fn other_bytes(w: &Workspace) -> Option<&[u8]> {
    let tab = w.workbench.other;
    (tab != w.notes.notebook.active && w.notes.notebook.live.get(tab).copied().unwrap_or(false))
        .then(|| crate::notebook_query::bytes(&w.notes, tab))
}
pub(crate) fn activate(w:&mut Workspace,tool:Tool) {
    activate_tool(w,tool);
    if w.workbench.mode==Mode::Tool(tool) {w.workbench.index.visit(tool as usize);}
}
fn activate_tool(w: &mut Workspace, tool: Tool) {
    if crate::file_discovery::supported(tool){crate::file_discovery::activate(w,tool);return;}
    if crate::arrangement_suite::supported(tool){crate::arrangement_suite::activate(w,tool);return;}
    if crate::process_suite::supported(tool){crate::process_suite::activate(w,tool);return;}
    if crate::editing_suite::supported(tool){crate::editing_suite::activate(w,tool);return;}
    if crate::terminal_suite::supported(tool){crate::terminal_suite::activate(w,tool);return;}
    if crate::personalization::supported(tool) {crate::personalization::activate(w,tool);return;}
    if crate::file_workflows::supported(tool) {crate::file_workflows::activate(w,tool);return;}
    if crate::desktop_portal::supported(tool) {crate::desktop_portal::activate(w,tool);return;}
    if crate::desktop_hub::supported(tool) {crate::desktop_hub::activate(w,tool);return;}
    if crate::workflow_suite::supported(tool) { crate::workflow_suite::activate(w,tool);return; }
    if crate::creative_suite::supported(tool) { crate::creative_suite::activate(w,tool);return; }
    if crate::essentials::supported(tool) { crate::essentials::activate(w,tool);return; }
    if crate::productivity::supported(tool) { crate::productivity::activate(w,tool);return; }
    if crate::desktop_suite::supported(tool) { crate::desktop_suite::activate(w,tool);return; }
    activate_existing(w,tool);
}
#[inline(never)]
fn activate_existing(w:&mut Workspace,tool:Tool) {
    if matches!(
        tool,
        Tool::Filter | Tool::Find | Tool::HexFind | Tool::Offset | Tool::HexView
    ) && w.active != App::Files
    {
        w.workbench.status = Some("Abre Ficheiros (F2) e escolhe este comando.");
        return;
    }
    if matches!(
        tool,
        Tool::Find | Tool::HexFind | Tool::Offset | Tool::HexView
    ) && w
        .files
        .preview
        .as_ref()
        .is_none_or(|p| p.loading || p.data.error.is_some())
    {
        w.workbench.status = Some("Abre primeiro um ficheiro e espera pela leitura.");
        return;
    }
    if !matches!(
        tool,
        Tool::Filter
            | Tool::Find
            | Tool::HexFind
            | Tool::Offset
            | Tool::HexView
            | Tool::Programmer
            | Tool::Units
    ) {
        let _ = w.open(App::Notes);
        w.workbench.open = true;
    }
    w.workbench.mode = Mode::Tool(tool);
    w.workbench.query.clear();
    w.workbench.selected = 0;
    w.workbench.top = 0;
    w.workbench.hit = None;
    w.workbench.value = None;
    w.workbench.result.clear();
    w.workbench.status = None;
    match tool {
        Tool::Lock => {
            w.notes.locked ^= 1 << w.notes.notebook.active;
            w.notes.status = Some(if w.notes.is_locked() {
                "Documento protegido contra edicao."
            } else {
                "Edicao permitida."
            });
            w.workbench.open = false;
        }
        Tool::Clean | Tool::Sort | Tool::Unique => {
            let (a, b) = if tool == Tool::Clean {
                (0, w.notes.document.text.len)
            } else {
                w.notes
                    .selection()
                    .unwrap_or((0, w.notes.document.text.len))
            };
            let op = match tool {
                Tool::Clean => crate::text_batch::Operation::Clean,
                Tool::Sort => crate::text_batch::Operation::Sort,
                _ => crate::text_batch::Operation::Unique,
            };
            let result = crate::text_batch::apply(
                &w.notes.document.text.bytes[a..b],
                op,
                &mut w.workbench.scratch,
            )
            .and_then(|_| {
                if !w.notes.writable() {
                    return Err("Documento protegido contra edicao.");
                }
                w.notes.anchor = Some(a);
                w.notes.document.text.cursor = b;
                w.notes.apply_bytes(w.workbench.scratch.value(), false)
            });
            w.workbench.status = Some(match result {
                Ok(()) => "Transformacao aplicada. Ctrl+Z desfaz numa etapa.",
                Err(e) => e,
            });
        }
        Tool::Compare => {
            w.workbench.other = (0..4)
                .find(|&i| i != w.notes.notebook.active && w.notes.notebook.live[i])
                .unwrap_or(w.notes.notebook.active);
        }
        Tool::Filter => {
            w.workbench.query.insert(w.files.query.value());
        }
        Tool::HexView => {
            let p = w.files.preview.as_mut().unwrap();
            p.hex = !p.hex;
            p.page = 0;
            w.workbench.open = false;
        }
        _ => {}
    }
}
pub(crate) fn execute_catalog(w:&mut Workspace) {
    w.workbench.index.rebuild(w.workbench.query.value());
    if let Some(id)=w.workbench.index.at(w.workbench.selected){activate(w,CATALOG[id].tool);}
}
fn run(w:&mut Workspace) {
    if let Mode::Tool(tool)=w.workbench.mode {run_existing(w,tool);return;}
    execute_catalog(w);
}
#[inline(never)]
fn run_existing(w:&mut Workspace,tool:Tool) {
    let selected=w.workbench.selected;
    if matches!(tool, Tool::Find | Tool::HexFind | Tool::Offset)
        && w.files
            .preview
            .as_ref()
            .is_none_or(|p| p.loading || p.data.error.is_some())
    {
        w.workbench.status = Some("Pre-visualizacao indisponivel; volta a abrir o ficheiro.");
        return;
    }
    if matches!(
        tool,
        Tool::Clean | Tool::Sort | Tool::Unique | Tool::Preview
    ) {
        w.workbench.open = false;
        return;
    }
    let result = match tool {
        Tool::Templates => crate::text_batch::TEMPLATES
            .get(selected)
            .ok_or("Modelo indisponivel.")
            .and_then(|(_, text)| w.notes.apply_bytes(text, false)),
        Tool::Clips => return,
        Tool::AllSearch => {
            let mut hit = None;
            let mut i = 0;
            crate::notebook_query::visit(&w.notes, w.workbench.query.value(), |h| {
                if i == selected {
                    hit = Some(h);
                }
                i += 1;
            });
            hit.ok_or("Sem resultados.")
                .and_then(|h| crate::notebook_query::jump(&mut w.notes, h))
        }
        Tool::Compare => {
            let mut hit = None;
            let mut i = 0;
            if let Some(b) = other_bytes(w) {
                crate::notebook_query::differences(w.notes.document.text.value(), b, |d| {
                    if i == selected {
                        hit = Some(d);
                    }
                    i += 1;
                });
            }
            hit.ok_or("Sem diferencas; Tab escolhe outro documento.")
                .map(|d| {
                    w.notes.anchor = None;
                    w.notes.document.text.cursor = d.left.min(w.notes.document.text.len);
                    w.notes.document.sync_cursor();
                })
        }
        Tool::Filter => {
            if w.workbench.query.len > 32 {
                Err("Filtro limitado a 32 caracteres.")
            } else {
                w.files.query.clear();
                w.files.query.insert(w.workbench.query.value());
                w.files.rebuild();
                w.files.searching = false;
                Ok(())
            }
        }
        Tool::Find | Tool::HexFind => {
            let p = w.files.preview.as_mut().unwrap();
            let from = w.workbench.hit.map_or(0, |n| n + 1);
            crate::preview_tools::find(
                &p.data.bytes[..p.data.len],
                w.workbench.query.value(),
                from,
                tool == Tool::HexFind,
            )
            .ok_or("Sem resultado ou sequencia hexadecimal invalida.")
            .map(|at| {
                w.workbench.hit = Some(at);
                w.workbench.value = Some(at as u64);
                p.hex = true;
                p.page = at / (12 * crate::file_preview::LINES);
            })
        }
        Tool::Offset => {
            let p = w.files.preview.as_mut().unwrap();
            crate::preview_tools::unsigned(w.workbench.query.value())
                .filter(|&n| n < (p.data.len as u64))
                .ok_or("Byte fora do prefixo capturado (ate 1024).")
                .map(|n| {
                    w.workbench.hit = Some(n as usize);
                    w.workbench.value = Some(p.data.bytes[n as usize] as u64);
                    p.hex = true;
                    p.page = n as usize / (12 * crate::file_preview::LINES);
                })
        }
        Tool::Programmer => crate::integer_expr::evaluate(w.workbench.query.value())
            .map(|v| w.workbench.value = Some(v)),
        Tool::Units => crate::units::convert(w.workbench.query.value())
            .map(|v| crate::units::format(v, &mut w.workbench.result)),
        _ => Ok(()),
    };
    match result {
        Ok(()) => {
            w.workbench.status = Some("Concluido.");
            if matches!(
                tool,
                Tool::Templates | Tool::Clips | Tool::AllSearch | Tool::Compare | Tool::Filter
            ) {
                w.workbench.open = false;
            }
        }
        Err(e) => w.workbench.status = Some(e),
    }
}
fn navigate(w: &mut Workspace, key: Navigation) {
    let count = w.workbench.count(w);
    let step = if matches!(key, Navigation::PageUp | Navigation::PageDown) {
        8
    } else {
        1
    };
    let forward = matches!(key, Navigation::Down | Navigation::PageDown);
    if w.workbench.mode == Mode::Tool(Tool::Preview) {
        w.workbench.top = if forward {
            (w.workbench.top + step).min(count.saturating_sub(11))
        } else {
            w.workbench.top.saturating_sub(step)
        };
    } else {
        w.workbench.selected = if forward {
            (w.workbench.selected + step).min(count.saturating_sub(1))
        } else {
            w.workbench.selected.saturating_sub(step)
        };
        w.workbench.top = w.workbench.selected / 8 * 8;
    }
}
#[inline(never)]
pub fn handle(w: &mut Workspace, event: Event) -> Command {
    if matches!(event,Event::Click(x,y) if controls::contains(crate::desktop_portal::HOME_MENU,x,y)) {
        if w.workbench.mode==Mode::Tool(Tool::Links) && w.portal.editing {w.workbench.status=Some("Confirma com Enter ou cancela com Esc.");}
        else {crate::desktop_portal::activate(w,Tool::Home);}return Command::Paint;
    }
    if matches!(event,Event::Click(x,y) if controls::contains(HELP,x,y)) {w.workbench.hub.help=!w.workbench.hub.help;w.workbench.hub.help_top=0;return Command::Paint;}
    if w.workbench.hub.help {return crate::context_help::handle(w,event);}
    if let Mode::Tool(t)=w.workbench.mode {if crate::file_discovery::supported(t){return crate::file_discovery::handle(w,t,event);}}
    if let Mode::Tool(t)=w.workbench.mode {if crate::arrangement_suite::supported(t){return crate::arrangement_suite::handle(w,t,event);}}
    if let Mode::Tool(t)=w.workbench.mode {if crate::process_suite::supported(t){return crate::process_suite::handle(w,t,event);}}
    if let Mode::Tool(t)=w.workbench.mode {if crate::editing_suite::supported(t){return crate::editing_suite::handle(w,t,event);}}
    if let Mode::Tool(t)=w.workbench.mode {if crate::terminal_suite::supported(t){return crate::terminal_suite::handle(w,t,event);}}
    if let Mode::Tool(t)=w.workbench.mode {if crate::personalization::supported(t){return crate::personalization::handle(w,t,event);}}
    if let Mode::Tool(t)=w.workbench.mode {if crate::file_workflows::supported(t){return crate::file_workflows::handle(w,t,event);}}
    if let Mode::Tool(t)=w.workbench.mode {if crate::desktop_portal::supported(t){return crate::desktop_portal::handle(w,t,event);}}
    if w.workbench.mode==Mode::Catalog {return crate::desktop_hub::catalog(w,event);}
    if let Mode::Tool(tool)=w.workbench.mode {if crate::desktop_hub::supported(tool){return crate::desktop_hub::handle(w,tool,event);}}
    if let Mode::Tool(tool)=w.workbench.mode {if crate::workflow_suite::supported(tool){return crate::workflow_suite::handle(w,tool,event);}}
    if let Mode::Tool(tool)=w.workbench.mode {if crate::creative_suite::supported(tool){return crate::creative_suite::handle(w,tool,event);}if crate::essentials::supported(tool){return crate::essentials::handle(w,tool,event);}if crate::productivity::supported(tool){return crate::productivity::handle(w,tool,event);}}
    handle_existing(w,event)
}
#[inline(never)]
fn handle_existing(w:&mut Workspace,event:Event)->Command {
    if let Mode::Tool(tool)=w.workbench.mode {if crate::desktop_suite::supported(tool){return crate::desktop_suite::handle(w,tool,event);}}
    match event {
        Event::Key(27) => {
            if w.workbench.mode == Mode::Catalog {
                w.workbench.open = false;
            } else {
                w.workbench.show();
            }
        }
        Event::Key(10 | 13) => run(w),
        Event::Key(9) if w.workbench.mode == Mode::Tool(Tool::Compare) => {
            for offset in 1..=4 {
                let i = (w.workbench.other + offset) % 4;
                if i != w.notes.notebook.active && w.notes.notebook.live[i] {
                    w.workbench.other = i;
                    break;
                }
            }
            w.workbench.selected = 0;
            w.workbench.top = 0;
        }
        Event::Key(b) => {
            if !matches!(
                w.workbench.mode,
                Mode::Tool(
                    Tool::Preview
                        | Tool::Templates
                        | Tool::Clips
                        | Tool::Compare
                        | Tool::Clean
                        | Tool::Sort
                        | Tool::Unique
                )
            ) {
                if w.workbench.query.key(b) {
                    w.workbench.selected = 0;
                    w.workbench.top = 0;
                    w.workbench.hit = None;
                    w.workbench.value = None;
                    w.workbench.result.clear();
                    w.workbench.status = None;
                } else if (32..=126).contains(&b) {
                    w.workbench.status = Some("Campo limitado a 64 caracteres.");
                }
            }
        }
        Event::Edit(e) => w.workbench.query.edit(e),
        Event::Navigate(n) => navigate(w, n),
        Event::Click(x, y) => {
            if controls::contains(BACK, x, y) {
                return handle(w, Event::Key(27));
            }
            if controls::contains(RUN, x, y) {
                run(w);
            } else if controls::contains(SECOND, x, y) {
                match w.workbench.mode {
                    Mode::Tool(Tool::Clips) => {
                        w.notes.clear_clips();
                        w.workbench.selected = 0;
                        w.workbench.status = Some("Historico e area de transferencia apagados.");
                    }
                    Mode::Tool(Tool::Find | Tool::HexFind | Tool::Offset) => {
                        w.workbench.open = false
                    }
                    Mode::Tool(Tool::Compare) => return handle(w, Event::Key(9)),
                    _ => {}
                }
            } else if y >= 208
                && y < 448
                && x >= 128
                && x < 672
                && !matches!(w.workbench.mode, Mode::Tool(Tool::Preview))
            {
                let i = w.workbench.top + (y - 208) / 30;
                if i < w.workbench.count(w) {
                    w.workbench.selected = i;
                    run(w);
                }
            }
        }
        _ => {}
    }
    Command::Paint
}
pub fn paint(w: &Workspace, p: &mut dyn Pixels, t: &Theme) {
    let s = &w.workbench;
    let paper = Paint::Solid(t.palette.paper);
    canvas::rect(p, 108, 104, 584, 400, Paint::Solid(t.palette.window_border));
    canvas::rect(p, 110, 106, 580, 396, paper);
    let title = match s.mode {
        Mode::Catalog => b"Oficina - comandos e ferramentas" as &[u8],
        Mode::Tool(tool) => CATALOG.iter().find(|e| e.tool == tool).unwrap().title,
    };
    controls::text(p, t, 128, 118, if s.hub.help{b"Ajuda contextual"}else{title}, false);
    controls::button(p,t,HELP,b"?",false);
    let detail = match s.mode {
        Mode::Catalog => {
            b"Pesquisa palavras. Tab muda colecao. Ctrl+D fixa. F1 ajuda." as &[u8]
        }
        Mode::Tool(tool) => CATALOG.iter().find(|e| e.tool == tool).unwrap().detail,
    };
    controls::name_label(p, 128, 144, detail, 544, t.palette.muted, paper);
    if s.hub.help {crate::context_help::paint(w,p,t);return;}
    if s.mode==Mode::Catalog {crate::desktop_hub_view::catalog(w,p,t);return;}
    if let Mode::Tool(tool)=s.mode {if crate::file_discovery::supported(tool){crate::file_discovery_view::paint(w,tool,p,t);return;}}
    if let Mode::Tool(tool)=s.mode {if crate::arrangement_suite::supported(tool){crate::arrangement_view::paint(w,tool,p,t);return;}}
    if let Mode::Tool(tool)=s.mode {if crate::process_suite::supported(tool){crate::process_suite_view::paint(w,tool,p,t);return;}}
    if let Mode::Tool(tool)=s.mode {if crate::editing_suite::supported(tool){crate::editing_view::paint(w,tool,p,t);return;}}
    if let Mode::Tool(tool)=s.mode {if crate::terminal_suite::supported(tool){crate::terminal_suite_view::paint(w,tool,p,t);return;}}
    if let Mode::Tool(tool)=s.mode {if crate::personalization::supported(tool){crate::personalization_view::paint(w,tool,p,t);return;}}
    if let Mode::Tool(tool)=s.mode {if crate::file_workflows::supported(tool){crate::file_workflows_view::paint(w,tool,p,t);return;}}
    if let Mode::Tool(tool)=s.mode {if crate::desktop_portal::supported(tool){crate::desktop_portal_view::paint(w,tool,p,t);return;}}
    if let Mode::Tool(tool)=s.mode {if crate::desktop_hub::supported(tool){crate::desktop_hub_view::paint(w,tool,p,t);return;}}
    if let Mode::Tool(tool)=s.mode {if crate::workflow_suite::supported(tool){crate::workflow_view::paint(w,tool,p,t);return;}}
    if let Mode::Tool(tool)=s.mode {if crate::creative_suite::supported(tool){crate::creative_view::paint(w,tool,p,t);return;}if crate::essentials::supported(tool){crate::essentials::paint(w,tool,p,t);return;}if crate::productivity::supported(tool){crate::productivity::paint(w,tool,p,t);return;}if crate::desktop_suite::supported(tool){crate::desktop_suite::paint(w,tool,p,t);return;}}
    let editable = matches!(
        s.mode,
        Mode::Catalog
            | Mode::Tool(
                Tool::AllSearch
                    | Tool::Filter
                    | Tool::Find
                    | Tool::HexFind
                    | Tool::Offset
                    | Tool::Programmer
                    | Tool::Units
            )
    );
    if editable {
        controls::button(p, t, FIELD, b"", true);
        canvas::label(
            p,
            136,
            173,
            s.query.value(),
            crate::fonts::MONO,
            t.palette.paper,
            Paint::Solid(t.palette.accent),
        );
        canvas::rect(
            p,
            136 + s.query.cursor * 8,
            173,
            crate::accessibility::caret_width(t),
            16,
            Paint::Solid(t.palette.paper),
        );
    } else if s.mode == Mode::Tool(Tool::Compare) {
        let mut number = [0; 64];
        controls::text(p, t, 136, 173, b"Atual: nota", true);
        canvas::label(
            p,
            212,
            173,
            crate::integer_expr::format(
                w.notes.notebook.labels[w.notes.notebook.active],
                10,
                &mut number,
            ),
            crate::fonts::MONO,
            t.palette.ink,
            paper,
        );
        controls::text(p, t, 420, 173, b"Outra: nota", true);
        if other_bytes(w).is_some() {
            canvas::label(
                p,
                502,
                173,
                crate::integer_expr::format(w.notes.notebook.labels[s.other], 10, &mut number),
                crate::fonts::MONO,
                t.palette.ink,
                paper,
            );
        }
    } else {
        controls::text(
            p,
            t,
            136,
            173,
            match s.mode {
                Mode::Tool(Tool::Templates) => b"Enter insere o modelo na selecao ou no cursor.",
                Mode::Tool(Tool::Clips) => b"Textos desta sessao. Enter cola o texto completo.",
                Mode::Tool(Tool::Preview) => b"Somente leitura. Setas e PageUp/PageDown percorrem.",
                _ => b"Concluido. Ctrl+Z desfaz a transformacao na nota.",
            },
            true,
        );
    }
    let mut index = 0;
    let mut draw = |text: &[u8], prefix: Option<usize>| {
        let i = index;
        index += 1;
        if i < s.top || i >= s.top + 8 {
            return;
        }
        let r = row(i - s.top);
        controls::button(p, t, r, b"", i == s.selected);
        let ink = if i == s.selected {
            t.palette.paper
        } else {
            t.palette.ink
        };
        controls::name_label(
            p,
            if prefix.is_some() { 184 } else { 136 },
            r.y + 7,
            text,
            if prefix.is_some() { 478 } else { 528 },
            ink,
            if i == s.selected {
                Paint::Solid(t.palette.accent)
            } else {
                paper
            },
        );
        if let Some(n) = prefix {
            controls::number(p, t, 136, r.y + 7, n as u64);
        }
    };
    match s.mode {
        Mode::Catalog => {},
        Mode::Tool(Tool::Templates) => {
            for &(title, _) in crate::text_batch::TEMPLATES {
                draw(title, None);
            }
        }
        Mode::Tool(Tool::Clips) => {},
        Mode::Tool(Tool::AllSearch) => {
            crate::notebook_query::visit(&w.notes, s.query.value(), |h| {
                let bytes = crate::notebook_query::bytes(&w.notes, h.tab);
                let end = (h.offset + 54).min(bytes.len());
                draw(&bytes[h.offset..end], Some(h.tab + 1));
            });
        }
        Mode::Tool(Tool::Compare) => {
            if let Some(b) = other_bytes(w) {
                let mut index = 0;
                crate::notebook_query::differences(w.notes.document.text.value(), b, |d| {
                    let a = w.notes.document.text.value();
                    let at = d.left.min(a.len());
                    let line = a[at..].split(|&b| b == b'\n').next().unwrap_or(&[]);
                    let right = b[d.right.min(b.len())..]
                        .split(|&b| b == b'\n')
                        .next()
                        .unwrap_or(&[]);
                    let i = index;
                    index += 1;
                    if i < s.top || i >= s.top + 8 {
                        return;
                    }
                    let r = row(i - s.top);
                    controls::button(p, t, r, b"", i == s.selected);
                    let ink = if i == s.selected {
                        t.palette.paper
                    } else {
                        t.palette.ink
                    };
                    let bg = if i == s.selected {
                        Paint::Solid(t.palette.accent)
                    } else {
                        paper
                    };
                    controls::number(p, t, 136, r.y + 7, (d.line + 1) as u64);
                    controls::name_label(p, 176, r.y + 7, line, 216, ink, bg);
                    controls::name_label(p, 420, r.y + 7, right, 240, ink, bg);
                });
            }
        }
        Mode::Tool(Tool::Preview) => {
            crate::markup::paint(p, t, w.notes.document.text.value(), s.top)
        }
        Mode::Tool(Tool::Units) => {
            for (i, text) in [
                b"Comprimento: m km cm mm in ft" as &[u8],
                b"Tempo: ms s min h",
                b"Dados: B KiB MiB GiB (base 1024)",
                b"Exemplo: 1.5 h min",
                s.result.value(),
            ]
            .iter()
            .enumerate()
            {
                controls::text(p, t, 136, 218 + i * 32, text, false);
            }
        }
        _ => {
            if let Some(value) = s.value {
                let mut text = [0; 64];
                for (i, radix) in [10, 16, 2].iter().enumerate() {
                    controls::text(
                        p,
                        t,
                        136,
                        218 + i * 56,
                        match i {
                            0 => b"Decimal",
                            1 => b"Hexadecimal",
                            _ => b"Binario",
                        },
                        true,
                    );
                    canvas::label(
                        p,
                        136,
                        238 + i * 56,
                        crate::integer_expr::format(value, *radix, &mut text),
                        crate::fonts::MONO,
                        t.palette.ink,
                        paper,
                    );
                }
                if let Some(offset) = s.hit {
                    controls::text(p, t, 136, 398, b"Offset capturado:", true);
                    controls::number(p, t, 280, 398, offset as u64);
                }
            }
        }
    }
    if s.count(w) == 0
        && matches!(
            s.mode,
            Mode::Catalog | Mode::Tool(Tool::AllSearch | Tool::Compare | Tool::Clips)
        )
    {
        controls::text(
            p,
            t,
            136,
            218,
            b"Sem resultados. Dados apenas desta sessao.",
            true,
        );
    }
    if let Some(status) = s.status {
        controls::name_label(p, 128, 448, status.as_bytes(), 544, t.palette.muted, paper);
    }
    controls::button(p, t, BACK, b"Voltar / Esc", false);
    controls::button(
        p,
        t,
        RUN,
        if matches!(s.mode, Mode::Tool(Tool::Find | Tool::HexFind)) {
            b"Proximo"
        } else if matches!(
            s.mode,
            Mode::Tool(Tool::Clean | Tool::Sort | Tool::Unique | Tool::Preview)
        ) {
            b"Concluir"
        } else {
            b"Executar"
        },
        false,
    );
    let second = match s.mode {
        Mode::Tool(Tool::Clips) => Some(b"Limpar" as &[u8]),
        Mode::Tool(Tool::Compare) => Some(b"Outro / Tab" as &[u8]),
        Mode::Tool(Tool::Find | Tool::HexFind | Tool::Offset) => Some(b"Ver ficheiro" as &[u8]),
        _ => None,
    };
    if let Some(label) = second {
        controls::button(p, t, SECOND, label, false);
    }
}
