# Plano — Smooth no Windows 10 (fork)

Este documento traça o caminho para o Smooth rodar no Windows 10 além do Windows 11,
mantendo um único binário com degradação em tempo de execução (não builds separados por SO).

Boa notícia: a arquitetura já ajuda. `core`, `motion` e `shapes` não têm Windows;
o acoplamento está concentrado em `platform`, `compose` e `shell`. E uma parte do
trabalho já existe: `util::win11()` (`crates/platform/src/util.rs`) lê o build do
registro e `app.rs` já força o backdrop "wallpaper" quando `Live` não é suportado.
O plano é transformar esse remendo pontual em detecção de capacidade sistemática.

## Inventário de risco (evidência no código)

| Área | Arquivo | Situação no Win10 |
|---|---|---|
| Blur ao vivo | `compose/glass.rs` `CreateHostBackdropBrush`, `shell/win.rs` `DWMWA_USE_HOSTBACKDROPBRUSH` | **Win11-only (22000+)**. Falta = volta ao wallpaper blur (já tratado) ou sólido |
| Janela sem bitmap | `shell/win.rs` `WS_EX_NOREDIRECTIONBITMAP` | Existe desde Win10 1607 — ok |
| Notificações | `platform/notify.rs` `UserNotificationListener` + `wpndatabase.db` | Listener existe no Win10, mas schema do `wpndatabase.db` e permissões diferem; caminho oficial `ask()` já é o fallback |
| Mídia | `platform/media.rs` GSMTC | Existe no Win10 1607+, mas sessões/comportamento divergem |
| Taskbar/tray | `platform/taskbar.rs`, `tray.rs` | APIs clássicas (`SHAppBarMessage`, `Shell_TrayWnd`) — compatíveis, porém o Explorer do Win10 trata ícones de bandeja e reposição de forma diferente |
| Filtragem de janelas | `platform/wins.rs` `XamlExplorerHostIslandWindow`, `IslandWindow` | Classes da shell do Win11; no Win10 são inócuas, mas `ForegroundStaging`/`MultitaskingViewFrame` precisam revisão |
| Quick Settings | `views/quick.rs`, `platform/net.rs`, `power.rs` | Win10 não tem o painel único (Action Center diferente); modo de energia e HDR/brilho têm APIs distintas |
| Links de configurações | `shell/search.rs`, `views/settings.rs` `ms-settings:` | Várias páginas mudaram de URI entre Win10 e Win11 (ex.: `appsfeatures`, `nightlight`, `taskbar`) |
| Tema/accent | `util.rs` `system_look()` | `SystemUsesLightTheme`, `EnableTransparency`, `AccentColor` existem no Win10 1809+ — ok |
| Gate de versão | `shell/main.rs` | **Não há**. Nada impede (ou avisa) rodar no Win10 hoje; falha é silenciosa |

## Status

| Fase | Título | Estado |
|---|---|---|
| 0 | Baseline | ✅ Concluída (26/12/2026) |
| 1 | Detecção de capacidade | ✅ Concluída (26/12/2026) |
| 2 | Renderização sem blur ao vivo | ✅ Concluída com ressalva (26/12/2026) |
| 3 | Plataforma: degradação graciosa | ✅ Concluída (26/12/2026) |
| 4 | Taskbar e tray no Win10 | ✅ Concluída com ressalvas (26/12/2026) |
| 5 | UX e settings | ✅ Concluída com ressalvas (26/12/2026) |
| 6 | Testes e release | ✅ Concluída com ressalvas (26/12/2026) |
| 7 | Tradução pt-BR | ✅ Concluída (26/12/2026) |

## Fases

### Fase 0 — Baseline (1–2 dias) ✅ concluída em 26/12/2026

- Branch `win10` a partir da `main`; documentar o piso suportado: **Windows 10 22H2
  (19045) x64** como alvo, 21H2 (19044) como secundário. LTSC fica fora do escopo inicial.
- VM/Hyper-V com Win10 22H2 limpo para teste manual; confirmar que o binário atual
  ao menos abre em `--try` e registrar onde quebra (log/panic via `crash.txt`).

**Resultado (host de teste = o próprio alvo, sem VM):**

- Ambiente: Windows 10 Pro 22H2, build **19045**, x64 — a máquina atual já é o alvo.
- `cargo test --workspace --locked`: **172 testes passaram, 1 ignorado, 0 falhas**.
- `cargo build -p smooth-shell --locked` (debug): ok (1m 19s). `--version` → `Smooth 0.5.0`.
- Smoke test `--try` com `SMOOTH_HOME` isolado e `SMOOTH_TEST=1`: processo vivo e
  respondendo após 6 s, janela principal `Smooth`, sem `crash.txt`; `--quit` encerrou
  limpo com exit code 0. Modo completo (esconder a taskbar) **não** foi exercitado aqui —
  isso é a Fase 4.
- `cargo run -p smooth-platform --example probe -- sys media power` — divergências
  já observadas no Win10, a tratar nas Fases 1–3:
  - `system_look`: `dark: true`, `transparency: true`, `accent: Some(..)` ok, mas
    **`animations: false`** — springs devem virar pulo seco enquanto isso não for entendido.
  - `media`: nenhuma sessão publicada em 900 ms (sem player detectado — degradar p/ "sem player").
  - `power`: bateria `None` (desktop), modo `Balanced`, **planos clássicos** do Win10
    (Equilibrado/Alto desempenho/Economia de energia), `screens: []` (nenhum brilho controlável).

### Fase 1 — Detecção de capacidade (2–3 dias) ✅ concluída em 26/12/2026

- Substituir `util::win11(): bool` por um `Caps { build, host_backdrop,
  immersive_dark_v2, notification_db_schema, … }` em `platform/util.rs`,
  lido uma vez na inicialização (`main.rs`).
- Regra: nada de `if win11()` espalhado — só `Caps` entra em `compose`/`shell`.
  Isso mantém upstream mergeável.

**Resultado:**

- `util::Caps { build, host_backdrop }` em `crates/platform/src/util.rs`, lido uma
  única vez (`OnceLock`) de `CurrentBuildNumber`; `host_backdrop = build >= 22000`.
  Campos futuros (ex.: schema de notificações) entram quando tiverem consumidor.
- Único chamador migrado: `wallpaper_glass()` em `shell/src/app.rs` agora usa
  `util::caps().host_backdrop`; `win11()` removido.
- Teste unitário `caps_by_build` (19045 → false, 22000/22621 → true, 0 → false);
  `cargo test -p smooth-platform -p smooth-shell`: 61 passaram, 1 ignorado; clippy limpo.
- Probe `sys` no host real: `Caps { build: 19045, host_backdrop: false }`.

### Fase 2 — Renderização sem blur ao vivo (3–5 dias)

- Em `compose/glass.rs`: confirmar fallback sólido/wallpaper quando
  `CreateHostBackdropBrush` falha (já existe) e remover dependência de
  `DWMWA_USE_HOSTBACKDROPBRUSH` no Win10 — a chamada já é ignorada (`let _ =`),
  só documentar.
- Validar springs do compositor (`CreateSpringScalarAnimation`) e
  `DispatcherQueueController` (`app.rs`) no Win10 — ambos existem desde
  1607/1803, mas testar.

**Resultado (26/12/2026, host Win10 19045):**

- Smoke test `--try` nos três modos de glass (`live`, `wallpaper`, `solid`), com
  captura de tela: a barra desenha corretamente nos três; sem `crash.txt`; `--quit`
  exit 0 em todos. No modo `live`, o `Caps` da Fase 1 força o backdrop wallpaper —
  fallback confirmado em uso real.
- `smooth --render bar`/`quick` offline: exit 0, PNGs gerados e conferidos — valida
  `DispatcherQueueController` + Direct2D/painter no Win10.
- `DWMWA_USE_HOSTBACKDROPBRUSH` documentado em `shell/win.rs` como Win11-only e
  inofensivo no Win10 (falha ignorada pelo `let _ =`).
- **Ressalva:** os springs do compositor (`CreateSpringScalarAnimation`) não foram
  exercitados neste host porque `system_look().animations == false`
  (`SPI_GETCLIENTAREAANIMATION` desligado na máquina), então os movimentos caíram
  no caminho de salto. A API existe desde o Win10 1607; revalidar com animações
  ligadas antes do release.

### Fase 3 — Plataforma: degradação graciosa (1–2 semanas) ✅ concluída em 26/12/2026

- `notify.rs`: testar `wpndatabase.db` do Win10; se o schema divergir, cair
  para `ask()` (já implementado) e aceitar perder a foto do remetente.
- `media.rs`: validar GSMTC no Win10; sessão única pode não aparecer —
  tratar como "sem player".
- `power.rs`/`net.rs`: mapear tiles sem equivalente (power mode, night light,
  cast) para abrir a página de configurações correspondente em vez de fingir funcionar.
- `search.rs` e todos os `ms-settings:`: tabela de URIs por SO (Win10 vs Win11)
  num único lugar.

**Resultado (26/12/2026, host Win10 19045, via `probe`):**

- **Notificações funcionam**: `UserNotificationListener` respondeu e 1 nota foi lida.
  O schema do `wpndatabase.db` do Win10 tem todas as colunas que `notify.rs` usa
  (`Notification.Payload/ArrivalTime/Id`, `NotificationHandler.PrimaryId/RecordId`) —
  o caminho `read()` serve aos dois SOs, sem mudança de código.
- **Rede funciona**: Wi-Fi conectado, scan lista a rede atual; Bluetooth `None`
  (sem rádio/dispositivo nesta máquina) degrada para o estado vazio já existente.
- **Mídia degrada sozinha**: GSMTC não publicou sessão (nada tocando) e a UI trata
  como "sem player" — comportamento correto, sem mudança.
- **Energia**: `plans()` lista os planos clássicos do Win10 e a seção inferior do
  painel já funciona. O slider de *mode* aparece (`Some(Balanced)` via GUID zero) —
  no Win10 desktop ele pode não ter efeito; fica registrado como limitação conhecida,
  sem mudança de código nesta fase (o GUID zero também significa "Balanced" no Win11).
- **URIs `ms-settings:`**: inventário completo no código (40 ocorrências). A única
  sem equivalente no Win10 é `ms-settings:startupapps` (a página Startup é só do
  Win11; no Win10 fica no Gerenciador de Tarefas) — a busca agora a omite quando
  `!caps().host_backdrop`, com teste `startup_apps_page_only_where_it_exists`.
  Night light/cast já abriam a página de configurações nos dois SOs.
- Testes: `smooth-shell` 33 passaram (novo teste incluído), clippy limpo.

### Fase 4 — Taskbar e tray no Win10 (1 semana, maior risco) ✅ concluída com ressalvas em 26/12/2026

- Repetir o ritual de "esconder → restaurar → guard" (`taskbar.rs`, `guard.rs`)
  numa VM com Explorer travado/reiniciado no meio. O contrato inviolável do
  projeto (DESIGN.md regra 1) vale dobrado aqui.
- Tray: validar o host `Shell_TrayWnd` falso contra o Explorer do Win10
  (versões de `NOTIFYICONDATA` e `TaskbarCreated`).

**Resultado (26/12/2026, host Win10 19045, `SMOOTH_HOME` isolado):**

- **Ciclo completo ok**: modo normal esconde a taskbar (`taskbar.txt` criado,
  `Shell_TrayWnd` invisível, captura de tela conferida com a barra do Smooth na
  base) e `--quit` restaura tudo (`taskbar.txt` removido, taskbar visível).
- **Kill do processo principal ok**: `Stop-Process -Force` → o guard restaura a
  taskbar sozinho, sem processos órfãos e sem `crash.txt`. (Tempo de execução
  < 1 min, então o guard não reinicia o Smooth — comportamento projetado.)
- **Tray ok no essencial**: o probe `tray` interceptou um ícone real do Explorer
  do Win10 (TeamViewer, com picture) e o parser não panickou.
- Nenhuma mudança de código foi necessária: as APIs clássicas (`SHAppBarMessage`,
  `Shell_TrayWnd`, `TaskbarCreated`) se comportam igual no Win10.
- **Ressalvas**: reinício do Explorer (re-esconder via `TaskbarCreated`) não foi
  exercitado no host vivo do usuário — validar em VM antes do release; pin/unpin
  de ícones pela UI também fica para essa validação.

### Fase 5 — UX e settings (3–4 dias) ✅ concluída com ressalvas em 26/12/2026

- Textos que dizem "Windows 11" (README, settings, welcome) viram neutros ou
  condicionais a `Caps`.
- Privacidade do MVP: clipboard Win+V e screenshot pill dependem de recursos
  presentes desde 1809/1903 — confirmar ou desligar no Win10 antigo.

**Resultado (26/12/2026, host Win10 19045):**

- **Textos**: a única string voltada ao usuário que dizia "Windows 11" era a
  descrição do atalho na instalação (`install.rs`) — neutralizada para
  "A shell for Windows" (com a tradução PL atualizada em `pl.txt`); a descrição
  do pacote em `crates/shell/Cargo.toml` agora diz "Windows 10 and 11".
  Nenhuma tela de settings/welcome menciona requisito de SO.
- **Screenshot**: a detecção já cobria os dois SOs (`screensketch` no Win10,
  `snippingtool`/`screenclippinghost` no Win11, em `core/stash.rs`). O prefixo de
  AUMID usado para suprimir o toast duplicado (`clips.rs`) agora aceita os dois
  pacotes: `Microsoft.ScreenSketch_` (Win10) e `Microsoft.ScreenClipping_` (Win11).
- **Win+V**: inconclusivo por input sintético — `SendKeys` não envia a tecla Win
  e um lote `SendInput` (Win↓ V↓ V↑ Win↑) também não abriu o painel, provavelmente
  porque a máquina de estados do hook (em `platform/keys.rs`) se compara com
  `GetAsyncKeyState` em tempo real. O caminho Win+V→`Key::Clips` está coberto pelo
  teste unitário `what_was_copied`; **validar com tecla física antes do release**.
- Testes: `smooth-core` 102 + `smooth-shell` 33 passaram; clippy limpo.

### Fase 6 — Testes e release (3–4 dias) ✅ concluída com ressalvas em 26/12/2026

- Matriz manual em VM: 22H2 (obrigatória), 21H2, e regressão no Win11 atual.
  GitHub Actions não tem runner Win10 — manter CI no `windows-latest` atual e
  tratar Win10 como job manual/self-hosted; não fingir cobertura automática.
- `--try` como porta de entrada no Win10 (não esconde a taskbar nem rouba
  teclas), só promover ao modo completo após a Fase 4 passar.
- Manifesto (`smooth.manifest`): só o GUID do Win10 já serve aos dois;
  nenhuma mudança necessária, mas registrar nos `supportedOS` se um dia
  consultar `RtlGetVersion`.
- Documentar em `README`/`DESIGN.md`: pré-requisitos novos e tabela de
  recursos degradados.

**Resultado (26/12/2026):**

- **Release build no Win10**: `cargo build --release -p smooth-shell --locked`
  ok (LTO fat; ~3,5 MB — mesma classe do upstream). Smoke do binário release em
  `--try` (home isolado): vivo/respondendo, sem `crash.txt`, `--quit` exit 0.
  A saída de `--version` não é capturável num pipe neste harness por causa do
  `windows_subsystem` + `AttachConsole` — comportamento preexistente do upstream,
  não tocado por este fork.
- **Suíte completa no Win10**: `cargo test --workspace` — **174 passaram,
  1 ignorado, 0 falhas**; `cargo fmt --check` e `cargo clippy --workspace
  --all-targets` limpos.
- **Matriz**: Win10 22H2 (19045) testado nativamente em todas as fases ✅;
  Win11 21H2/22H2 — **não testado aqui** (host é Win10), coberto apenas pelo CI
  atual (`windows-latest`, que compila e roda os testes, incluindo os dois testes
  novos e adaptativos de `Caps`); 21H2 do Win10 idem pendente. Soma-se às ressalvas
  das Fases 2 (springs), 4 (reinício do Explorer) e 5 (Win+V físico) a lista de
  validação manual pré-release.
- **CI/release**: workflows mantidos como estão (o GitHub não oferece runner
  Win10); nada de cobertura automática fingida para o Win10.
- **Docs**: `README.md` (requisito Win10 22H2, limites no Win10), `CHANGELOG.md`
  (seção Unreleased) e este documento. Manifesto (`supportedOS` GUID do Win10)
  inalterado — serve aos dois SOs.

### Fase 7 — Tradução pt-BR ✅ concluída em 26/12/2026

- Nova língua na interface, no mesmo mecanismo do polonês (chave = texto em
  inglês, uma linha `inglês = tradução` por string), sem tocar nas telas:
  basta traduzir e ligar o idioma. Vale também no Win10 — é degradação de
  runtime, não caminho de SO.
- Detecção automática pelo idioma do Windows e opção explícita em
  Settings → General → Language, como já acontece com EN/PL.

**Resultado (26/12/2026, host Win10 19045):**

- **`crates/core/src/pt.txt`**: as 503 chaves do `pl.txt`, traduzidas para
  pt-BR (conferência por script: nenhum item faltando ou sobrando, nenhum
  valor vazio). Placeholders (`{}`, `…`, aspas tipográficas das chaves)
  preservados exatamente.
- **`crates/core/src/i18n.rs` generalizado**: o booleano `polish` vira
  `UiLang { En, Pl, PtBr }` (`set`/`language()`; `polish()`/`set_polish()`
  mantidos como compatibilidade). Datas em pt-BR no formato do PL
  (`quinta-feira, 24 de dezembro`, dias curtos `seg.`…`dom.`, meses
  nominais capitalizados) e separador decimal com vírgula
  (`comma_decimal()`), como no polonês.
- **Plurais**: `plural()` ganha os pares em pt-BR (singular/plural, como o
  inglês) nos 8 pontos de chamada — `janela/janelas`, `dia/dias`,
  `item/itens`, `caractere/caracteres`, `conta(s) com limites`,
  `agente(s) aguardando/trabalhando`, `reset(s) restante(s) para uso`.
- **Config/detecção**: `Lang::PtBr` em `config.rs` (serializa `"pt-br"`);
  `SystemLook.portuguese` em `platform/util.rs` (UILanguage `0x16` ou
  locale `pt*`), aplicado no boot (`main.rs`) e em `app.rs` quando
  `language = auto`. Probe `sys` no host: `portuguese: true` — o host já
  abre em pt-BR automaticamente. Seletor em Settings → General → Language
  como "Português (BR)".
- **Extras**: `--render <view> out.png pt` (flag análoga a `pl`, excluída
  dos nomes no modo `layers`); busca de cidades do clima pede `language=pt`
  ao Open-Meteo.
- **Testes**: `known()` agora exige a chave nas duas tabelas, o que estende
  o teste existente `everything_has_a_translation` (que lê os fontes) para
  o pt-BR; novo teste de paridade `pl.txt` ↔ `pt.txt`, cobertura de plural/
  data em pt-BR em `plurals_and_dates` e de `"pt-br"` na config em
  `round_trip`. Suíte completa: **175 passaram, 1 ignorado, 0 falhas**;
  `cargo fmt --check` e clippy limpos; `--render` em pt conferido em
  `home`, `settings-general` e `welcome1` (textos cabem sem truncar, exceto
  o rótulo do seletor, encurtado para caber).
- **Docs**: `README.md` ("English, Polish and Brazilian Portuguese"),
  `CHANGELOG.md` (Unreleased) e `CONTRIBUTING.md` (menciona `pt.txt`).

## Critério de pronto do MVP

Em Win10 22H2 x64: `--try` sobe e desenha a barra com glass wallpaper/sólido;
modo completo esconde/restaura a taskbar em crash, kill e reinício do Explorer;
notificações e mídia funcionam ou degradam silenciosamente; nenhuma tela
promete recurso que o SO não tem.

## Assunções

- Alvo é 22H2 (não 1809/LTSC) e manter um único binário com degradação em
  runtime, em vez de builds separados por SO.
- Este documento começou como só o plano; a partir da Fase 0 ele também
  registra os resultados de cada fase (com ressalvas explícitas onde a
  validação manual ficou pendente).
