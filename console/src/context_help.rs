//! Read-only contextual instructions. Does not borrow the staged result as scratch.
use crate::{
    canvas::{Paint, Pixels},
    controls,
    desktop_events::Event,
    keyboard::Navigation,
    theme::Theme,
    workbench::{BACK, Mode, RUN, SECOND, Tool},
    workspace::{Command, Workspace},
};
pub fn context(w: &Workspace) -> Option<Tool> {
    match w.workbench.mode {
        Mode::Tool(t) => Some(t),
        Mode::Catalog => w
            .workbench
            .index
            .at(w.workbench.selected)
            .map(|i| crate::workbench::CATALOG[i].tool),
    }
}
fn usage(t: Option<Tool>) -> &'static [u8] {
    match t {
    None=>b"Escreve palavras para pesquisar. Tab percorre Todos, Favoritos e Recentes. Ctrl+D fixa o comando escolhido.",
    Some(Tool::FileIndex|Tool::SavedFileSearch|Tool::DirectoryCompare|Tool::StorageSummary|Tool::FileInventory)=>b"Atualiza Disco e RAM separadamente. Filtro AND: nome, glob, !palavra, ext:, min:, max:, type:file/dir/exec. Ambito muda o local. Na biblioteca, Tab alterna nome/filtro; carregar antes de substituir. Fixa as duas leituras de base, atualiza e compara metadados. Mesmo tamanho nao prova conteudo igual. Resumo nao mede espaco livre. Inventarios: preparar e nova nota ate 1024 bytes; usa paginas. RAM/sessao.",
    Some(Tool::ViewManager|Tool::MoveViews|Tool::FocusViews|Tool::LayoutHistory|Tool::LayoutExchange)=>b"Tab filtra estados. Setas escolhem. Espaco marca vistas para mover ou foco. Preparar nao altera o ambiente; Aplicar verifica a disposicao inteira. Historico conserva quatro alteracoes destas ferramentas e recusa mudancas externas. Layout portatil guarda apenas disposicao, sem conteudos nem nomes dos espacos. Importar verifica identidade e revisao da nota. RAM/sessao.",
    Some(Tool::ProcessInspect|Tool::ProcessWatch|Tool::ProcessCompare|Tool::ProcessEvents|Tool::ProcessReport)=>b"Atualizar consulta PM; filtro nome ou pid:numero. Fixa base, atualiza e compara. Oito PIDs e 16 mudancas entre capturas; ausencia nao prova terminacao. Relatorio ate 1024 bytes, pagina de tres registos, nova nota selada. Retirar/limpar/substituir exige repetir. RAM/sessao; sem metricas de CPU/memoria.",
    Some(Tool::Indent|Tool::LineArrange|Tool::Comments)=>b"Indica inicio fim em linhas logicas, a partir de 1, ou deixa vazio para a selecao de linhas capturada ao abrir. Setas escolhem a operacao. Preparar mostra o documento completo sem o alterar. Aplicar exige a mesma identidade e revisao, sem protecao ou gravacao pendente, e usa uma unica etapa de desfazer. Reler origem descarta a previa e captura a nota atual. Cortar usa a posicao capturada do cursor. A previa mostra ate oito linhas; o limite total e 1024 bytes.",
    Some(Tool::Delimiters)=>b"Analisar procura pares () [] {}. O modo JSON ignora texto entre aspas duplas; o modo codigo tambem ignora aspas simples e comentarios #, //, -- e /* */. Isto nao valida a linguagem. Limites: 32 niveis e 64 pares; exceder recusa a analise completa. Setas escolhem; Ir abertura e Ir fecho abrem a nota na revisao analisada. Erros oferecem salto para a posicao do diagnostico.",
    Some(Tool::NoteMarks)=>b"Nome ate 24 caracteres. Tab alterna nome e linha coluna (a partir de 1 em linhas logicas). Vazio usa o cursor atual. Guardar cria uma referencia, sem copiar o texto. Abrir verifica a identidade e revisao da origem, incluindo separadores inativos. Atualizar pos. religa explicitamente o marcador a nota e cursor atuais e pede confirmacao. Retirar tambem pede confirmacao. Alterar ou fechar a origem deixa a referencia indisponivel.",
    Some(Tool::CommandHistory|Tool::SavedCommands|Tool::CommandComposer)=>b"Preparar envia a linha completa sem Enter, apenas num prompt vazio e sem entrada pendente. Confirma depois no Terminal. Historico guarda oito comandos completos ate 64 caracteres, nao resultados. Na biblioteca, Tab alterna nome/comando; Carregar edita a identidade escolhida. Substituir e retirar pedem confirmacao. O compositor recusa expansoes $, aspas e contrabarras em argumentos.",
    Some(Tool::TerminalCapture|Tool::TerminalMarks)=>b"Capturar saida aceita inicio fim, a partir de 1 no historico retido, ou vazio para as tres ultimas linhas. Atualizar prepara ate 1024 bytes, sem truncar. Nova nota exige a mesma revisao da saida. Marcadores ligam a linhas e ficam indisponiveis quando estas saem do anel ou o Terminal e limpo. Marcar vista usa o topo da pagina atual.",
    Some(Tool::Wallpaper|Tool::Dock|Tool::ThemeEditor)=>b"As escolhas editam um rascunho. Aplicar valida e confirma; Cancelar rasc. repoe o ambiente atual. Repor anterior troca a ultima personalizacao aplicada. RGB usa seis digitos sem #. Alto contraste tem prioridade. No Dock, Espaco oculta ou mostra; os botoes mudam a ordem. Terminal permanece visivel.",
    Some(Tool::ControlCentre)=>b"Setas escolhem e Enter ou Espaco alterna. Os controlos alteram as preferencias existentes. Silenciar conserva o historico. Os quatro botoes abrem as paginas de personalizacao.",
    Some(Tool::StyleExchange)=>b"Exportar cria uma nova nota com o estilo aplicado. Validar le a nota ativa e prepara a captura sem mudar o ambiente. Aplicar import. verifica a identidade e revisao dessa origem. O formato VERIDIAN-STYLE 1 inclui fundo, quatro cores e Dock; nomes de espacos e perfis usam a configuracao portatil anterior.",
    Some(Tool::OpenWith)=>b"Abre uma captura concluida de Ficheiros. Escolhe o leitor e Enter. Texto ASCII completo ate 1024 bytes cria uma nova nota. Hexadecimal admite prefixos.",
    Some(Tool::RecentDocuments)=>b"A biblioteca regista leituras e gravacoes concluidas. Enter volta a ler o caminho. Fixar protege contra expulsao; Mudar leitor define Abrir com. Esquecer remove so a referencia e exige confirmacao.",
    Some(Tool::SaveAll|Tool::CopyMany|Tool::Transfers)=>b"Prepara o plano antes de Iniciar. Uma operacao de cada vez. Pausar e Cancelar preservam a operacao admitida. Uma falha para a fila; Continuar avanca sem repetir a falha. Destinos novos na RAM.",
    Some(Tool::Home)=>b"O logotipo VeridianOS abre Inicio. Os cartoes retomam conteudos e vistas. Nova nota respeita o limite do caderno. Atalhos, notas e historico existem apenas nesta sessao.",
    Some(Tool::Search)=>b"Procura palavras em nomes e conteudos. Tab filtra conteudo ou apps/comandos. Enter abre a origem. Ctrl+D guarda uma ligacao com identidade, sem copiar os dados. Uma origem retirada e recusada.",
    Some(Tool::Links)=>b"Pesquisa os nomes. Renomear abre um rascunho de ate 24 caracteres. Enter guarda, Esc cancela. Apagar pede confirmacao. Um atalho indisponivel fica visivel para gestao; nao e redirecionado.",
    Some(Tool::Trail)=>b"Anterior e Seguinte percorrem ate 16 posicoes de apps e espacos. Uma nova abertura corta o ramo seguinte. Os modelos sao preservados. Vistas movidas exigem outra posicao. Limpar pede confirmacao.",
    Some(Tool::Documents)=>b"Seleciona uma nota. Abrir muda de separador. Duplicar cria uma copia. Proteger impede edicao. Fechar pede confirmacao e conserva um ponto de recuperacao.",
    Some(Tool::Clips)=>b"Pesquisa o texto completo. Setas escolhem. Enter cola na nota de destino. Fixar impede expulsao automatica. Apagar e Limpar livres pedem confirmacao. PageUp/Down percorrem a pre-visualizacao.",
    Some(Tool::Pattern)=>b"? corresponde a um byte, * a varios, e a contrabarra cita o proximo. Enter prepara. Ir a linha ou Ctrl+S abre o resultado na origem.",
    Some(Tool::TemplateFill)=>b"Na nota: Ola {{nome}}. No campo: nome=Ada. Separa campos com ;. Enter prepara; Aplicar confirma. Os nomes distinguem maiusculas.",
    Some(Tool::Chart|Tool::Report)=>b"Usa uma nota CSV com virgulas. Preparar conserva a origem. Graficos: nome e inteiro em duas colunas. Relatorios: mudar formato e transpor antes de aplicar.",
    Some(Tool::Studio)=>b"Setas movem o cursor. Espaco pinta. Linha e retangulo usam dois pontos. Esc cancela o ponto inicial. Ctrl+Z troca o desenho anterior. Copiar PBM e Nova nota exportam.",
    Some(Tool::Transform|Tool::Codec|Tool::Json|Tool::Merge|Tool::Replace|Tool::Tasks|Tool::Table)=>b"Carrega a origem, prepara o rascunho e confirma com Aplicar. Alteracoes, protecao ou gravacao pendente podem recusar a aplicacao. Reabre ou rele para atualizar a captura.",
    Some(Tool::Find|Tool::HexFind|Tool::Offset|Tool::HexView|Tool::FileCompare|Tool::Digest)=>b"A pre-visualizacao de ficheiros pode conter apenas um prefixo de ate 1024 bytes. Igualdade de capturas ou um hash do prefixo nao verifica o ficheiro inteiro.",
    Some(Tool::Recovery)=>b"Guardar captura a nota atual. Escolhe um ponto para restaurar numa nova nota. A origem e preservada; um caderno cheio recusa a criacao.",
    Some(Tool::Agenda|Tool::Contacts|Tool::Snippets|Tool::Layouts|Tool::Profiles)=>b"Seleciona uma entrada com setas ou clique. Tab percorre campos quando disponivel. Guardar confirma o rascunho. Navegar ou editar cancela a confirmacao de apagar.",
    _=>b"Consulta a descricao acima e os botoes da ferramenta. Enter executa ou prepara. As setas percorrem listas. Esc volta ao catalogo.",
}
}
/// Wrap at measured UI glyph advances; no preview bytes disappear behind ellipses.
pub fn line_count(bytes: &[u8], width: usize) -> usize {
    lines(bytes, width, &mut |_, _| {})
}
#[inline(never)]
pub fn lines(bytes: &[u8], width: usize, visit: &mut dyn FnMut(usize, &[u8])) -> usize {
    let mut n = 0;
    for line in bytes.split(|&b| b == b'\n') {
        if line.is_empty() {
            visit(n, line);
            n += 1;
            continue;
        }
        let mut at = 0;
        while at < line.len() {
            let mut end = at;
            let mut used = 0;
            while end < line.len() {
                let advance = crate::fonts::UI.glyph(line[end]).map_or(0, |g| g.advance);
                if end > at && used + advance > width {
                    break;
                }
                used += advance;
                end += 1;
            }
            if end < line.len() {
                if let Some(space) = line[at..end].iter().rposition(|&b| b == b' ') {
                    end = at + space + 1;
                }
            }
            visit(n, &line[at..end]);
            n += 1;
            at = end;
        }
    }
    n
}
pub fn handle(w: &mut Workspace, e: Event) -> Command {
    match e {
        Event::Key(27) | Event::Open(crate::actions::App::Help) => w.workbench.hub.help = false,
        Event::Navigate(k)
            if matches!(
                k,
                Navigation::Up | Navigation::PageUp | Navigation::Down | Navigation::PageDown
            ) =>
        {
            let end = paragraphs(w)
                .iter()
                .map(|b| line_count(b, 544) + 1)
                .sum::<usize>()
                .saturating_sub(9);
            w.workbench.hub.help_top = if matches!(k, Navigation::Up | Navigation::PageUp) {
                w.workbench.hub.help_top.saturating_sub(8)
            } else {
                (w.workbench.hub.help_top + 8).min(end)
            }
        }
        Event::Click(x, y) => {
            if controls::contains(BACK, x, y) || controls::contains(RUN, x, y) {
                w.workbench.hub.help = false;
            } else if controls::contains(SECOND, x, y) {
                w.workbench.hub.help_top = 0;
            }
        }
        _ => {}
    }
    Command::Paint
}
fn paragraphs(w: &Workspace) -> [&'static [u8]; 4] {
    let tool = context(w);
    let detail = tool
        .and_then(|t| crate::workbench::CATALOG.iter().find(|e| e.tool == t))
        .map_or(b"Pesquisa, colecoes e comandos." as &[u8], |e| e.detail);
    [detail,usage(tool),b"Dados apenas nesta sessao. Guardar uma nota usa RAM; perde-se ao reiniciar.",b"Esta ajuda preserva campos, selecoes, rascunhos e pre-visualizacoes. F1 ou Esc regressa a ferramenta."]
}
#[inline(never)]
pub fn paint(w: &Workspace, p: &mut dyn Pixels, t: &Theme) {
    let mut n = 0;
    for bytes in paragraphs(w) {
        lines(bytes, 544, &mut |_, line| {
            if n >= w.workbench.hub.help_top && n < w.workbench.hub.help_top + 8 {
                controls::name_label(
                    p,
                    128,
                    208 + (n - w.workbench.hub.help_top) * 22,
                    line,
                    544,
                    t.palette.ink,
                    Paint::Solid(t.palette.paper),
                );
            }
            n += 1;
        });
        n += 1;
    }
    controls::button(p, t, BACK, b"Voltar / Esc", false);
    controls::button(p, t, SECOND, b"Inicio", false);
    controls::button(p, t, RUN, b"Voltar", false);
}
