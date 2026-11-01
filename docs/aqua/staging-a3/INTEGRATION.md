# AQ10/AQ11 — staging da lane A, ronda 3 — NÃO COMPILADO

O sandbox deixou de executar comandos às ~03:50 UTC (todas as chamadas shell
expiravam até ao fim da ronda; só as ferramentas de ficheiro funcionavam) e às
~05:15 foi reposto a partir de um snapshot, apagando a primeira versão destes
ficheiros. Foram reescritos. Nada aqui foi compilado nem testado.

## Ficheiros prontos a copiar
| staging | destino |
|---|---|
| motion.rs | console/src/motion.rs (motor completo) |
| mission.rs | console/src/mission.rs (modelo completo) |
| compositor_quad.rs | anexar ao fim de console/src/compositor.rs |
| aq10_motion.rs.in, aq11_mission.rs.in | kernel/tests/r01a-host/fixtures/ |
| AQ10.md, AQ11.md | docs/aqua/ (rascunhos; atualizar quando houver evidência) |

tools/check-aqua-host.py: `MODULES += ['motion', 'mission']`,
`FIXTURES += ['aq10_motion', 'aq11_mission']`. tools/check-u53-host.py: juntar
`'motion','mission'` à lista de módulos (como os AQ01-04). main.rs: `mod motion; mod mission;`.

## Cola nativa (rascunho perdido no reset; desenho a reimplementar)
Novo `console/src/aqua_motion.rs` com estado estático do provider:
- Relógio: `sched_now_us()/1000` (confirmar o nome do wrapper em libveridian/userland_rt).
- `observe(session, now)` depois de `route_inputs`: compara `session.visible` e
  `session.state(app)` com o frame anterior. App visível desaparece com estado
  `Minimized` → `Transition::minimise(home, dock_icon(app))`; `Closed` →
  `Transition::close`; troca entre apps abertas → snapshot da superfície da que sai
  (`mission::downscale` → miniatura 146×105). App nova visível: `Open` (vinha de
  Closed) ou `Restore` (vinha de Minimized); se outra janela ainda está a sair,
  fica em fila (uma só superfície de janela no AQ02) e abre quando a saída acabar.
  Antes de abrir: prepass `paint_scene(..., &mut aqua::SurfacePixels{clip: layout.window})`.
- `dock_icon(app)`: posição na ordem `desktop_style::published()` com
  `layout::NATIVE.dock(count)`, `dock_padding`, `dock_slot` (como `dock_hit`).
- `advance(layout, now, damage.idle())`: só começa frame se o dano anterior foi
  todo apresentado e `Pacer::due`; calcula `Frame`, adiciona dano = limites antigos ∪
  novos (+44 px de sombra); `Pacer::record(start, now_ms())`.
- `aqua_area`: com frame ativo → wallpaper simples na faixa (sem cromado antigo),
  `place_home(home)` na camada 0, `compositor.compose_quad(0, &f.quad, f.shadow, ...)`
  com opacidade do frame, overlays, present; não pinta a app (superfície já completa).
- Memória frame 2 para AQ11: backdrop 100×75 + 2 miniaturas 146×105 (≈38 k px).
  Se `SCRATCH + WIDTH + 38k > FRAME_PIXELS`, compactar os tiles de sombra:
  `TILE_INACTIVE = TILE_ACTIVE + 120*120` (maior tile em uso 93² para raio 10).
- Mission Control: Ctrl+↑ (keyboard.rs ramo `extended`, `ctrl && code == 0x48` →
  nova `Key::Mission` → main.rs → flag atómica). F3 fica Processos (catálogo
  verificado em compile-time; mudar partiria gates U). Abrir: janelas `Open` do
  espaço (`Session::at`), viva primeiro; `mission_backdrop` constrói o fundo;
  cada faixa: `veil(wallpaper, backdrop_at, mission.veil(now))`, depois cada janela
  por `compose_quad` (viva da camada 0; snapshots por camadas 2/3 do compositor com
  `surface` = offset da miniatura e `stride` 146; sem snapshot → cartão com ícone
  app_icons), anel de hover `ring_coverage` na cor de realce, legenda
  `text::draw_in(..., Align::Center, ...)` sobre pílula sólida, overlays (Dock/menu).
  Eventos com MC aberto consumidos em `route_inputs`: ponteiro (hover/clique),
  Esc, Enter, setas; app escolhida → `EVENTS.push(Event::Open(app))` no fim do fecho.
- Dock bounce: `motion::Bounce` pronto; a Dock nova é da lane B3 (hark/aqua-shell,
  AQ08) — oferecer-lhes `Bounce::offset(now)` em vez de editar os módulos deles.
- Capturas TCG: run-aqua-tcg.py precisa de combinação ctrl+up via QMP `send-key`
  com dois `qcode`s e de screendumps a meio da animação (icount 3 = tempo virtual
  determinístico).
- Pilha do provider (1 página): todas as funções novas `#[inline(never)]`; correr o
  gate de pilha U85 depois de ligar.
