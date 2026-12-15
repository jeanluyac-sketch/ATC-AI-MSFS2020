# R08 — Windows/UI

Frente R08 (Windows/UI) · Sonnet 5.5 · consultas em 2026-11-16 (1ª passada) e 2026-12-07 (2ª passada) · **estado: PARCIAL, mas com a maior parte das lacunas da 1ª passada fechada.** Ainda **não verificado** (ficou marcado no texto): DirectInput (a página consultada devolveu 404), hook `WH_KEYBOARD_LL`, ícone de bandeja (`NotifyIcon`/WinUI), modos de tela do MSFS 2020 e VR, páginas oficiais do SDK 2020 sobre painéis de barra de ferramentas e `exe.xml`, instaladores de terceiros (Velopack, Inno Setup), Tauri/Electron/MAUI/Uno, `Serilog.Sinks.File`, `CommunityToolkit.Mvvm`. Detalhes na seção 6.

Convenções: categorias `DOCUMENTADO` / `COMPROVADO` / `POSSÍVEL` / `EXPERIMENTAL` / `INDISPONÍVEL` / `ASSINATURA`. Versão do simulador: `2020 confirmado`, `só 2024`, `versão não verificada`. Fontes em [n] (seção 7). Onde a coordenação informou resultados de outras frentes (R01, R05), isso vem indicado como "informado pela coordenação" e não foi reverificado por R08.

## 1. Resumo executivo

1. **LTS atual do .NET: .NET 10** (10.0.15 em 10-nov-2026; suporte até 14-nov-2028). .NET 11 (STS) saiu em 10-nov-2026; .NET 8 e 9 saíram de suporte em 10-nov-2026. `DOCUMENTADO`, confiança alta [1].
2. **WPF no .NET 10:** Windows-only, código aberto, versão anual junto com o .NET; no .NET 10 teve melhorias de desempenho e o estilo Fluent "ainda em andamento" (visual moderno não está completo) [3][16]. `DOCUMENTADO`, confiança alta. **WinForms** também segue em evolução (modo escuro integrado, formulários assíncronos no .NET 10) [17]. `DOCUMENTADO`.
3. **WinUI 3 / Windows App SDK:** estável 2.6.5 (02-nov-2026); linha "2.0" em *Current* até 29-abr-2027; ciclos de ~6 meses; implantação empacotada, com local externo ou não empacotada [2][18]. O `AppWindow` oferece `IsAlwaysOnTop`, `CompactOverlayPresenter` e funciona também com WPF/WinForms/Win32 [19]. `DOCUMENTADO`.
4. **Avalonia:** linha 12.x (12.2.x nos resultados de busca; fontes divergem entre 12.2.0 e 12.2.1), mínimo .NET 8 em desktop, Windows 11 24H2 é Tier 1 e Windows 10 22H2 x64 é Tier 2 [20][21]. `DOCUMENTADO`/comunidade, confiança média. Não oferece vantagem para um app só de Windows.
5. **SimConnect gerenciado oficial** continua documentado só para .NET Framework 4.7 com HWND (`WM_USER_SIMCONNECT`, `ReceiveMessage`) [4]. Pela coordenação (R01): `SimConnect_Open` nativo aceita `hEventHandle` (cliente por P/Invoke sem janela é possível) e existe o `SimConnect.NET` (MIT, beta, .NET 8/9). Isso **desacopla a escolha da UI da necessidade de um HWND**; o risco de .NET 10 com a DLL gerenciada fica como teste de viabilidade.
6. **Atalhos globais/PTT:** `RegisterHotKey` é global e avisa por `WM_HOTKEY` (a página não descreve evento de soltar a tecla, portanto não serve a PTT "segurar para falar"); Raw Input com `RIDEV_INPUTSINK` recebe entrada em segundo plano, exigindo `hwndTarget`; `GetAsyncKeyState` lê o estado físico mas falha sob UIPI; **`Windows.Gaming.Input` exige foco** (conforme resumo de busca da página do namespace, 2ª mão) [22][23][24][25]. Recomendação PROPOSTA: Raw Input (`INPUTSINK`) ou polling para PTT; `RegisterHotKey` para atalhos de tecla única de acionamento.
7. **Credenciais:** DPAPI (`ProtectedData`, NuGet `System.Security.Cryptography.ProtectedData`, escopo `CurrentUser`) e Credential Manager (credencial genérica, blob até 2.560 bytes, persistência local) estão documentados [26][27]. `PasswordVault`, em app de desktop, acessa **todos** os cofres do usuário [28]. Nenhum protege de outro processo do mesmo usuário (inferência, confiança média).
8. **Host genérico** (`Microsoft.Extensions.Hosting`, `IHostApplicationBuilder`) é recomendado para projetos novos, serve a apps que não são web e traz DI, configuração, logging e `IHostedService` [29]. `DOCUMENTADO`.
9. **SDK da Anthropic para C#** (pacote `Anthropic`, oficial a partir da v10): requer .NET Standard 2.0 ou superior e traz `IChatClient` de `Microsoft.Extensions.AI.Abstractions` [30]; funciona em .NET 10 por compatibilidade com .NET Standard (inferência, confiança média-alta; não há matriz de TFM publicada na página). `Microsoft.Extensions.AI` está documentada [31], mas a página não lista os TFMs. Veredicto: `POSSÍVEL`, a confirmar por compilação.
10. **Painel dentro do simulador e `exe.xml`:** continuam sem documentação oficial localizada; só comunidade (`COMPROVADO` em 2020 por projetos comunitários) [7][8][9]. Recomendação: opcional, tardio.
11. **Recomendação (PROPOSTA, confiança média):** C#/.NET 10 LTS, x64, **WPF**, MVVM, host genérico, processo único; SimConnect Bridge isolado atrás de interface, sem depender da janela da UI. WinUI 3 é a segunda opção. Condição: spike de viabilidade (seção 6).

## 2. Respostas às perguntas

### R08-Q01 — Frameworks e LTS do .NET

- **LTS atual:** .NET 10 (LTS, lançado 11-nov-2025; 10.0.15 em 10-nov-2026; fim de suporte 14-nov-2028). .NET 11: STS, 10-nov-2026, suporte até 14-nov-2028. `DOCUMENTADO` [1]. Independe da versão do simulador.
- **Compatibilidade com o SimConnect gerenciado (`2020 confirmado` para a página raiz do SDK [5]; árvore da página de código gerenciado `versão não verificada`, ver 6):** exemplos oficiais: `.NET Framework 4.7`, Visual Studio 2017+, DLL em `$(MSFS SDK)\SimConnect SDK\lib\managed`, instalada no GAC, `Control.Handle` + `WM_USER_SIMCONNECT = 0x0402` + `ReceiveMessage()` [4]. Não cita .NET 5+, WPF, console nem handle de evento. Há relato comunitário de `OnRecvSimobjectData` sem disparar em WinForms .NET 8 [6]. Conforme R01 (informado pela coordenação): cliente nativo com `hEventHandle` e `SimConnect.NET` (MIT, beta, .NET 8/9) são alternativas. `POSSÍVEL` (não testado por R08).
- **WPF:** [3][16]. HWND via `WindowInteropHelper`, só disponível depois de a janela ser criada (relato comunitário [11]). Interop Win32 direto para topmost, hotkeys e bandeja (bandeja não verificada).
- **WinUI 3:** [2][19]. HWND via `WindowNative.GetWindowHandle`; `AppWindow` com `OverlappedPresenter.IsAlwaysOnTop`, `IsMinimizable`, `CompactOverlayPresenter` (sempre no topo, tamanho inicial 16:9, redimensionável por `Resize`) e `FullScreenPresenter`. Dimensionamento em pixels lógicos é **experimental** (Windows App SDK 2.3 experimental) [19]. Janela de sistema/bandeja: página não cobre; não verificado.
- **WinForms:** [17]. É o framework do exemplo oficial do SimConnect gerenciado [4]; sem Fluent/visual moderno; mantido.
- **Avalonia:** [20][21]. Mínimo .NET 8; Windows 11 24H2 Tier 1, Windows 10 22H2 x64 Tier 2. Interop com HWND/SimConnect não verificado.
- **Outras:** MAUI, Uno, Tauri/Electron/WebView2: `não verificado nesta consulta` (sem fonte lida). A tabela 3.1 mostra só o que há de fonte.
- Tabela e recomendação: seção 3.

### R08-Q02 — Janela sobre o MSFS 2020, segundo monitor, compacta, minimizada, bandeja, VR

- **Sempre no topo:** em WinUI 3, `OverlappedPresenter.IsAlwaysOnTop` e `CompactOverlayPresenter` [19] `DOCUMENTADO`. Em WPF, `Window.Topmost` (não lido nesta consulta). Se funciona sobre o MSFS 2020 depende do modo de tela do simulador: **não verificado** (a documentação do SDK sobre modos de tela não foi localizada). Hipótese não verificada: em tela cheia exclusiva (DirectX) janelas externas não aparecem por cima; em janela ou "borderless" aparecem. Teste obrigatório no simulador real.
- **Segundo monitor:** `AppWindow` expõe `DisplayArea` e `Move/Resize` [19]; em WPF seria por `Screen`/interop. `POSSÍVEL`; sem dependência do modo de tela do simulador.
- **Janela compacta/minimizada:** `IsMinimizable`, `CompactOverlayPresenter` (WinUI 3) [19]; WPF equivalente por `WindowState`/`WindowStyle` (não lido). **Bandeja:** `não verificado` (a página de janelas não cobre ícone de bandeja; em WinForms existe `NotifyIcon`, não lido).
- **VR:** janelas do Windows não aparecem no headset; opção é o painel de barra de ferramentas do simulador (Q04) ou uso apenas por voz/PTT. Overlay de VR externo não pesquisado. `POSSÍVEL`, `não verificado nesta consulta`.

### R08-Q03 — Atalhos globais e PTT

Evidências lidas em 2026-12-07.

| API | O que a documentação diz | Uso proposto |
|---|---|---|
| `RegisterHotKey` [22] | "Defines a system-wide hot key". Entrega `WM_HOTKEY` à janela (`hWnd`) ou à fila da thread (`hWnd` NULL); `MOD_NOREPEAT` evita repetição; falha se a combinação já está registrada; F12 reservada ao depurador; `MOD_WIN` reservado ao sistema; a página **não** descreve notificação de soltar. | Atalhos de acionamento (abrir/ocultar, parada de emergência). Não serve a PTT "segurar" (inferência a partir da ausência de evento de soltar). |
| Raw Input (`RAWINPUTDEVICE`) [23] | `RIDEV_INPUTSINK`: recebe entrada "even when the caller is not in the foreground"; `hwndTarget` obrigatório; sem a flag, só com foco; dispositivos por Usage Page/Usage (top level collection); `RIDEV_NOHOTKEYS`, `RIDEV_EXINPUTSINK` (só se o app em primeiro plano não processar). | Candidato principal para PTT (teclado e, em tese, HID de joystick por Usage Page; joystick específico `não verificado`). Exige janela (pode ser oculta). |
| `GetAsyncKeyState` [24] | Estado "agora" da tecla (bit alto = pressionada); funciona com botões físicos do mouse; **retorna 0 se**: desktop não é o ativo, **UIPI** impede acesso ao thread em primeiro plano, ou sem acesso `DESKTOP_HOOKCONTROL`/`DESKTOP_JOURNALRECORD`; o bit "pressionada desde a última chamada" é não confiável. | Polling alternativo (por exemplo 30–60 Hz) para PTT de teclado. **Alerta:** se o MSFS rodar elevado (administrador), o aplicativo precisa de privilégios compatíveis (UIPI). |
| `Windows.Gaming.Input` [25] | `Gamepad`: dispositivos GIP/XUSB; `RawGameController`: botões, chaves e eixos genéricos (`GetCurrentReading`), útil para mapeamento personalizado. **Exige foco** da aplicação: afirmação lida em resumo de busca da página do namespace, não na página em si. | Não recomendado para PTT em segundo plano. |
| XInput [32] | 1.4 vem com o Windows 10; página trata de controles Xbox (inferência). | Só se houver controle Xbox; não serve a HOTAS genérico. |
| DirectInput | página oficial consultada devolveu 404; `não verificado nesta consulta` (legado conhecido, não lido). | — |
| `WH_KEYBOARD_LL` | `não verificado nesta consulta`. | Evitar; Raw Input cobre o caso sem hook. |

- **Conflitos conhecidos:** o MSFS também lê teclado/joystick; um botão atribuído nos dois aciona ambos (conhecimento prévio, `não verificado`). Mitigação PROPOSTA: botão exclusivo para PTT; detecção de conflito por lista no painel de atalhos. Alternativa a avaliar com R01-Q09: PTT mapeado por evento do simulador.
- Categoria geral: `DOCUMENTADO` (APIs), com `POSSÍVEL` para o conjunto "PTT por joystick com simulador em foco" até teste real.

### R08-Q04 — Painel dentro do simulador (opcional)

- **Documentação oficial:** não localizada para toolbar panels no SDK 2020; thread de desenvolvedores relata só documentação de painéis de instrumento [7]. Gauges HTML/JS oficiais encontrados são da árvore `só 2024` [12]. Em 2026-12-07 não houve nova tentativa bem-sucedida (o fórum de desenvolvedores devolveu erro de certificado em 2026-11-16).
- **Evidência comunitária (`COMPROVADO` em MSFS 2020):** pacote em Community com `html_ui/InGamePanels/<Painel>/<Painel>.html`, definição `InGamePanels.InGamePanelDefinition` (id, nome, url, tamanhos), detecção só na inicialização do simulador, depuração com Coherent GT Debugger do SDK; projetos `msfs2020-toolbar-theflightsimkit`, `msfs-notpad`, `MSFS2020-WebView-Panel` (carrega conteúdo web de servidor local) [7][8]. Bugs recentes citados são do 2024.
- **Comunicação com o aplicativo externo:** `COMPROVADO` pelo WebView-Panel: página servida por HTTP/WebSocket local do aplicativo (loopback). Recomendação PROPOSTA: somente leitura mais um comando `emergency_stop`, token efêmero, escuta apenas em 127.0.0.1 (a verificar).
- **Vale oferecer?** Sim, como opcional em fase posterior (útil em VR e em tela cheia exclusiva). Risco: manutenção entre Sim Updates e ausência de documentação oficial.

### R08-Q05 — Estrutura de processo

- **Proposta:** um processo só (UI + serviços), com **host genérico**: `Host.CreateApplicationBuilder` (recomendado para projetos novos), DI, configuração (`appsettings.json`, variáveis de ambiente), logging e `IHostedService`/`BackgroundService` para os módulos de fundo; "pode ser usado com outros tipos de aplicativo .NET" [29]. `DOCUMENTADO`. Como integrar o `Run` do host ao laço da UI WPF (iniciar o host sem bloquear a thread de UI) `não verificado nesta consulta`.
- **Padrão:** MVVM; `CommunityToolkit.Mvvm` `não verificado`. Barramento interno tipado (`Channel<T>`).
- **Responsividade:** SimConnect só copia e enfileira (estrutura imutável) para `Channel` limitado; STT/TTS/IA em tarefas assíncronas; a UI consome snapshots a 5–10 Hz; listas virtualizadas (WPF tem `VirtualizingStackPanel` [3]). Prioridades com R01/R05/R06.
- **Serviço separado do Windows:** não justificado para uso pessoal em um computador. `POSSÍVEL` se surgir necessidade.
- **Isolamento do SimConnect:** com o Bridge atrás de `ISimConnectBridge`, tanto o HWND oculto (DLL gerenciada) quanto o cliente nativo por evento (R01) cabem sem mudar a UI.

### R08-Q06 — Credenciais e dados locais

- **DPAPI:** `ProtectedData.Protect/Unprotect`, escopo `CurrentUser` (só a mesma conta decifra) ou `LocalMachine`; aplica-se a Windows; no .NET é preciso o pacote `System.Security.Cryptography.ProtectedData`; aceita entropia opcional [26]. `DOCUMENTADO`.
- **Credential Manager (API `CredWrite/CredRead`):** credencial `CRED_TYPE_GENERIC` ("stored securely"), `TargetName` com prefixo do produto, **blob até 2.560 bytes** (5×512), persistência `CRED_PERSIST_LOCAL_MACHINE` (visível a outras sessões do mesmo usuário nesta máquina) [27]. `DOCUMENTADO`. Chaves de API típicas cabem no limite (a confirmar por provedor). Acesso por P/Invoke (sem biblioteca oficial .NET lida).
- **`PasswordVault`:** cofre específico do usuário; apps AppContainer só veem o próprio, mas apps de desktop normais veem **todos** os cofres do usuário [28]; é API WinRT. `DOCUMENTADO`.
- **Proteção contra outros processos do mesmo usuário:** a documentação lida não afirma que exista; assuma que **não** existe (`POSSÍVEL`/inferência).
- **Recomendação (PROPOSTA):** Credential Manager genérico (padrão do Windows, visível ao usuário) ou arquivo cifrado por DPAPI `CurrentUser` com entropia; nunca texto puro, nunca no repositório público (R-07), nunca em log. Dados: `%LOCALAPPDATA%\<NomeDoApp>\` (banco, cache, logs); configuração do usuário em `%APPDATA%` — locais **convencionais**, não lidos em documentação nesta consulta. Usar `<AppDataPath>` na documentação.

### R08-Q07 — Empacotamento, instalação, início com o simulador

- **Modelos de empacotamento (Microsoft):** MSIX empacotado, empacotado com local externo, ou não empacotado; distribuição pela Microsoft Store, empresarial ou download direto; implantação do Windows App SDK dependente de framework ou autocontida, independente do modelo [18][33]. Assinatura de código e SmartScreen têm páginas próprias (não lidas) [33]. `DOCUMENTADO`.
- **Para WPF:** não depende do Windows App SDK; opções (MSIX, instalador tradicional, publicação autocontida do .NET) `não verificado nesta consulta`; Velopack, Inno Setup, ClickOnce `não verificado`.
- **Início junto ao simulador:** `exe.xml` com `<Launch.Addon>` (Name, Disabled, Path, CommandLine) `COMPROVADO` por exemplo comunitário (FSUIPC7, AFC Bridge), caminho da edição Store `...\Packages\Microsoft.FlightSimulator_8wekyb3d8bbwe\LocalCache\exe.xml`; edição Steam em `%APPDATA%\Microsoft Flight Simulator\exe.xml` segundo guia comunitário; relatos de falha após atualizações [9][10][13]. Página oficial do SDK 2020: **não localizada**. A página oficial lida de `SimConnect.xml` é legado "ainda válido no 2020" e não trata de `exe.xml` [14].
- **Alternativa PROPOSTA:** o app detecta o processo do simulador e conecta sozinho (R01-Q02); `exe.xml` só como opção do instalador, com consentimento do usuário.

### R08-Q08 — Organização da interface

Seção 3.2 (telas e modos) e 3.3 (mapa completo).

### R08-Q09 — Logs e diagnóstico

- **Abstração:** `Microsoft.Extensions.Logging` já vem com o host genérico (provedores Console, Debug, EventSource e EventLog no Windows por padrão) [29]. `DOCUMENTADO`.
- **Serilog:** núcleo 4.4.0 estável (NuGet, jul-2026), `Serilog.Extensions.Logging` 10.0.0 com alvo .NET 8 (compatível com .NET 10 por inferência); `Serilog.Sinks.File` estável **não confirmado** [34]. Confiança média (resultados de busca, não a página da biblioteca).
- **NLog:** 6.2.2 (NuGet, 15-out-2026); suporte explícito a .NET 10 não localizado [35].
- **Recomendação (PROPOSTA):** MEL + Serilog (arquivo com rotação, JSON estruturado), com três trilhas: técnico, **auditoria de decisões** (ATC/IA/permissões) e histórico de voo; mascaramento de chaves e caminhos pessoais; pacote de diagnóstico exportável sem credenciais. NLog é equivalente aceitável. Decisão final após confirmar `Serilog.Sinks.File`.
- Observação: o SDK da Anthropic tem log de depuração por variável de ambiente `ANTHROPIC_LOG` e spans OpenTelemetry [30]; manter desligado em produção para não registrar conteúdo.

## 3. Alternativas comparadas e recomendação

### 3.1 Frameworks de UI

Legenda: A = favorável, M = médio, B = desfavorável. `*` = avaliação sem fonte lida (conhecimento prévio, **não verificado nesta consulta**).

| Critério | WPF (.NET 10) | WinUI 3 (WinAppSDK 2.x) | Avalonia 12.x | WinForms (.NET 10) | MAUI/Uno/Tauri/Electron |
|---|---|---|---|---|---|
| Estado confirmado online | Doc 2026; melhorias no .NET 10; Fluent em andamento [3][16] | 2.6.5 estável; *Current* até 29-abr-2027 [2] | 12.2.x; .NET 8+; Win11 24H2 Tier 1 [20][21] | Mantido; modo escuro e async no .NET 10 [17] | não verificado |
| HWND para SimConnect gerenciado | A (interop; handle só após criar a janela [11]) | M* (HWND por `WindowNative`, [19]) | M* | A (é o exemplo oficial [4]) | B* |
| Sem HWND (cliente nativo/SimConnect.NET, via R01) | irrelevante | irrelevante | irrelevante | irrelevante | irrelevante |
| Complexidade | M | M–B (ciclo de versões, empacotamento [2][18]) | M* | A | B* |
| Maturidade | A | M (muda de linha a cada ~6 meses [2]) | M | A | M* |
| Desempenho/consumo | A* | A* | M* | A* | B–M* |
| Topmost/compacta/minimizada | A* (`Topmost`) | A (`IsAlwaysOnTop`, `CompactOverlay` [19]) | M* | A* | M* |
| Bandeja | `não verificado` | `não verificado` | `não verificado` | `NotifyIcon`* | — |
| Dependências | .NET | Windows App SDK | Pacotes Avalonia | .NET | Chromium/Rust/Node* |
| Facilidade para o Opus 5.5 | A* | M* | M* | A* | M* |
| Risco principal | Visual datado, Fluent incompleto [16] | Lock-in em ciclo do SDK | Menos material de interop Win32 | Visual limitado | Duas pilhas |

**Recomendação (PROPOSTA, confiança média): WPF em .NET 10 LTS, x64.** Segue o menor risco para HWND oculto, topmost, atalhos e bandeja, sem acoplar o produto a um SDK com ciclo curto. Segunda opção: WinUI 3 (melhor visual; `AppWindow` rico), aceitando atualizações de linha a cada ~6 meses [2]. Avalonia só se portabilidade virar requisito. Nada mudou na recomendação da 1ª passada; a 2ª passada confirmou o estado dos frameworks e ampliou a base de fontes.

### 3.2 Credenciais

| Opção | Complexidade | Confiabilidade | Dependências | Observação |
|---|---|---|---|---|
| Credential Manager genérico [27] | M (P/Invoke) | A | nenhuma | Visível ao usuário; blob ≤ 2.560 bytes; sem isolamento entre apps do mesmo usuário |
| DPAPI + arquivo [26] | A | A | NuGet `System.Security.Cryptography.ProtectedData` | Controle total do formato; `CurrentUser` |
| `PasswordVault` [28] | A | M | WinRT | Desktop acessa todos os cofres do usuário |

Recomendação: Credential Manager ou DPAPI; escolha final em ADR.

### 3.3 Ponte SimConnect (impacto sobre a UI; decisão é de R01)

| Opção | Exige janela/HWND | Fonte | Risco |
|---|---|---|---|
| DLL gerenciada oficial | Sim | [4] (.NET Framework 4.7) | Compatibilidade com .NET 10 não documentada; relato em .NET 8 [6] |
| Cliente nativo por P/Invoke com `hEventHandle` | Não | informado pela coordenação (R01) | Código de interop maior |
| `SimConnect.NET` (MIT, beta, .NET 8/9) | Não (a confirmar por R01) | informado pela coordenação | Beta; .NET 10 não confirmado |

R08 apenas exige que a UI não dependa da escolha (interface `ISimConnectBridge`).

### 3.4 Telas e modos (PROPOSTA)

Modos: **Completo** (abas), **Compacto** (faixa fina: conexão, controlador, frequências, última transmissão, PTT, parada de emergência), **Minimizado** (bandeja, se confirmada), **Segundo monitor**, **Painel no simulador** (opcional, somente leitura). Telas: 1 Voo, 2 Comunicações, 3 Navegação, 4 Tráfego, 5 Dados do simulador, 6 Cartas externas (isolada e rotulada), 7 Histórico, 8 Configurações, 9 Diagnóstico e logs.

### 3.5 Mapa: itens da seção 14 do master prompt → tela/painel

**Lista 1 — o que a interface deve permitir visualizar**

| # | Item (seção 14) | Tela / painel proposto | Modo compacto |
|---|---|---|---|
| 1 | Conexão com o simulador | Voo: indicador de conexão (estado, versão do simulador) | Sim (ícone) |
| 2 | Estado da aeronave | Voo: cartão "Aeronave" | Reduzido |
| 3 | Aeroporto atual | Voo: cartão "Local" (ICAO, pista/posição, origem dos dados) | Sim |
| 4 | Fase do voo | Voo: faixa de fase no cabeçalho | Sim |
| 5 | Controlador ativo | Comunicações: cartão "Estação" | Sim |
| 6 | Frequência atual | Comunicações: COM ativo | Sim |
| 7 | Frequência em espera | Comunicações: COM em espera | Sim |
| 8 | Transcrições do ATC | Comunicações: fluxo ATC | Última linha |
| 9 | Transcrições do PM | Comunicações: fluxo PM (separado) | Última linha |
| 10 | Estado do STT | Barra de status + Comunicações (nível do microfone) | Ícone |
| 11 | Estado do TTS | Barra de status + Comunicações | Ícone |
| 12 | Provedor e modelo de IA | Barra de status + Configurações | Ícone/tooltip |
| 13 | Tráfego detectado | Tráfego: lista/mapa | Contador |
| 14 | Tráfego injetado | Tráfego: lista separada, com origem | Contador |
| 15 | Informações de navegação do simulador | Navegação: rádios de navegação, GPS, auxílios (origem "simulador") | Não |
| 16 | Estado e versão do banco do MSFS | Dados do simulador: versão, data da extração, integridade/atualidade | Alerta se desatualizado |
| 17 | Cartas externas (se habilitado) | Cartas externas: aba isolada com rótulo "fonte externa" (ADR-0002) | Não |
| 18 | Plano de voo | Navegação: origem, destino, rota, fonte | Próximo ponto |
| 19 | Rota de táxi | Navegação: rota guiada, próximo ponto de espera | Próxima instrução |

**Lista 2 — "considere também"**

| # | Item (seção 14) | Tela / painel proposto |
|---|---|---|
| 20 | Janela sempre visível (always on top) | Configurações > Janela (`Topmost`/`IsAlwaysOnTop`; depende do modo de tela do simulador, Q02) |
| 21 | Segundo monitor | Configurações > Janela (monitor, posição) + modo Segundo monitor |
| 22 | Atalhos globais | Configurações > Atalhos (lista e detecção de conflito) |
| 23 | Push-to-talk | Configurações > Atalhos (teclado/joystick) + botão PTT no modo compacto |
| 24 | Janela compacta | Modo Compacto |
| 25 | Modo minimizado | Minimizado/bandeja (ícone de estado, menu rápido; bandeja a confirmar) |
| 26 | Painel de configurações | Tela Configurações |
| 27 | Seleção de vozes | Configurações > Voz (motor é da R06) |
| 28 | Seleção de modelos | Configurações > IA (decisão com R05) |
| 29 | Configuração de APIs | Configurações > Provedores (chaves em armazenamento seguro, mascaradas, teste de conexão) |
| 30 | Histórico de voo | Tela Histórico (sessões, transmissões, decisões auditadas) |
| 31 | Ferramenta de exportação/atualização do banco do simulador | Dados do simulador > Extrair/Atualizar (progresso, cancelar, relatório) |
| 32 | Diagnóstico dos pacotes e cenários detectados | Dados do simulador > Diagnóstico (pacotes ativos, cenários, lacunas "indisponível") |

Transversais PROPOSTOS: botão de **parada de emergência dos agentes** sempre visível (seção 16) e indicador da **camada de permissões**.

## 4. Propostas de contratos e interfaces

PROPOSTA. Nomes de módulos conforme o vocabulário do plano.

- `IUiStateStream` (User Interface ← demais módulos): `UiSnapshot { Connection, Aircraft, Airport, FlightPhase, ActiveController, ComActive, ComStandby, SttState, TtsState, AiProvider, TrafficDetected[], TrafficInjected[], NavInfo, DbStatus, ExternalCharts?, FlightPlan?, TaxiRoute? }`, imutável, ≤10 Hz. A UI não chama módulos de domínio diretamente.
- `IUiCommands` (UI → módulos): `StartPtt/StopPtt`, `EmergencyStop`, `SetProviderKey(name)` (valor vai direto a `ICredentialStore`), `RefreshSimDatabase`, `ExportDiagnostics`. Ações com efeito no simulador passam pela camada de permissões.
- `ICredentialStore`: `Set/Get/Delete(name)`; nunca registra valores; limite de 2.560 bytes se for Credential Manager [27].
- `IHotkeyService`: `Register(id, gesture, mode: Press|Hold)`, eventos `Pressed/Released`; fontes: `RegisterHotKey` (Press), Raw Input/polling (Hold) [22][23][24].
- `ISimConnectBridge` (para desacoplar a UI da escolha de integração, ver 3.3).
- Painel no simulador (opcional): JSON somente leitura `{ "type": "status", "connected": true, "controller": "TWR", "lastTx": "…" }` e comando único `emergency_stop` com token.
- Códigos de erro de UI: `UI-SIM-DISCONNECTED`, `UI-HOTKEY-CONFLICT`, `UI-HOTKEY-UIPI` (leitura bloqueada por privilégio), `UI-CRED-MISSING`, `UI-DB-STALE`.
- Dependência: User Interface depende só de contratos; nenhum módulo depende da UI.

## 5. Observações sobre os requisitos

- Seção 14 do master prompt: viável em WPF, WinUI 3 ou Avalonia; os 32 itens têm tela. "Discreta" é atendida por Compacto e Minimizado.
- **Requisito derivado:** funcionar com o simulador em tela cheia exclusiva por voz/PTT, sem janela visível.
- **Requisito derivado:** spike de viabilidade do SimConnect em .NET 10 (DLL gerenciada vs. cliente nativo vs. SimConnect.NET) antes de fixar o framework.
- **Requisito derivado:** PTT não pode depender de `Windows.Gaming.Input` nem de `RegisterHotKey` para "segurar para falar".
- **Ambíguo:** "janela sempre visível" não é garantida em tela cheia exclusiva (a verificar).
- Seção 16: botão de parada de emergência e mascaramento de chaves como requisitos de UI; tratar elevação de privilégio (UIPI) se o MSFS for executado como administrador.

## 6. Riscos, incertezas e o que não foi verificado

Lido na 2ª passada (2026-12-07): RegisterHotKey, RAWINPUTDEVICE, GetAsyncKeyState, `Windows.Gaming.Input` (Gamepad e RawGameController), XInput, DPAPI, CREDENTIAL, PasswordVault, Generic Host, AppWindow, WPF/WinForms .NET 10, pacote/implantação do Windows, SDK C# da Anthropic, M.E.AI, Avalonia (plataformas), WinUI release channels.

**Ainda não verificado (marcado no texto):**
1. DirectInput (a URL tentada devolveu 404); `WH_KEYBOARD_LL`; HID joystick específico em Raw Input.
2. Ícone de bandeja (WinForms `NotifyIcon`, WPF, WinUI); `Window.Topmost` do WPF; integração do `Run` do host com a UI.
3. Instaladores de terceiros (Velopack, Inno Setup, ClickOnce) e publicação autocontida do .NET para WPF.
4. Tauri/Electron/MAUI/Uno.
5. `Serilog.Sinks.File` estável, `CommunityToolkit.Mvvm`; versões de Serilog/NLog vêm de snippets de busca NuGet (inconsistentes entre si).
6. SDK do MSFS 2020: modos de tela, painéis de barra de ferramentas e `exe.xml` (sem página oficial localizada); árvore da página "Programming SimConnect Clients using Managed Code" não confirmada como 2020 (a página raiz do SDK é 2020 [5]).
7. TFMs de `Microsoft.Extensions.AI` e execução do SDK Anthropic em .NET 10 por compilação.
8. Credenciais: a documentação lida não descreve proteção contra outros processos do mesmo usuário (assumir que não há).

**Só com o simulador real:** `Topmost` em cada modo de tela; PTT por joystick com o simulador em foco; conflito de atalhos com as atribuições do MSFS; VR; SimConnect em .NET 10; painel de barra de ferramentas após Sim Updates; `exe.xml` nas edições Store e Steam.

**Divergências:** (a) Windows App SDK 1.8 consta como "Maintenance" com fim de serviço em 24-set-2026, data já passada [2]: tratar como fora de suporte. (b) Avalonia: NuGet mostra 12.2.1, Wikipedia mostra 12.2.0 (23-nov-2026) [20]. (c) Conforme a coordenação, a página 2020 de SimConnect gerenciado cita só .NET Framework 4.7.

## 7. Fontes

Todas consultadas em 2026-11-16, exceto as marcadas (2026-12-07).

1. Política de suporte do .NET (tabela de versões, atualizada 10-nov-2026) · https://dotnet.microsoft.com/en-us/platform/support/policy/dotnet-core · oficial.
2. Canais de lançamento e ciclo de vida do Windows App SDK · https://learn.microsoft.com/en-us/windows/apps/windows-app-sdk/stable-channel · oficial.
3. O que é o WPF · https://learn.microsoft.com/en-us/dotnet/desktop/wpf/overview/ · oficial.
4. Programming SimConnect Clients using Managed Code · https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/Programming_SimConnect_Clients_using_Managed_Code.htm · oficial (árvore a confirmar).
5. SimConnect SDK (página raiz, "Microsoft Flight Simulator 2020") · https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/SimConnect_SDK.htm · oficial, `2020 confirmado`.
6. Thread "SimConnect OnRecvSimobjectData Event Not Firing in .NET 8 WinForms Project" (só resumo de busca) · https://devsupport.flightsimulator.com/t/simconnect-onrecvsimobjectdata-event-not-firing-in-net-8-winforms-project/16780 · comunidade.
7. Threads de painéis de barra de ferramentas (resumo de busca; abertura falhou por certificado) · https://devsupport.flightsimulator.com/t/how-to-make-custom-toolbar-panel/3175 · https://forums.flightsimulator.com/t/creating-custom-panel/414013 · comunidade.
8. Projetos comunitários · https://www.github.com/bbrks/msfs2020-toolbar-theflightsimkit · https://github.com/o4oren/msfs-notpad · https://bergziege.github.io/MSFS-Toolbar-Generator · repositório (via resumo de busca).
9. "Help with MSFS2020 EXE.XML File" · https://forums.flightsimulator.com/t/help-with-msfs2020-exe-xml-file/496903 · comunidade (lido).
10. "EXE.xml Often Not Starting Addons Correctly" · https://forums.flightsimulator.com/t/exe-xml-often-not-starting-addons-correctly/515592 · comunidade (resumo de busca).
11. "handle intptr for main wpf window is zero" · https://kiwix.lema.org/stackoverflow.com_en_all_2023-11/questions/63964254/handle-intptr-for-main-wpf-window-is-zero · comunidade (resumo de busca).
12. Gauges HTML/JS, árvore MSFS 2024 · https://docs.flightsimulator.com/msfs2024/retail/programming-apis/javascript/js-gauge-tutorial/setting-up-for-html-js-css-instruments/ · oficial, `só 2024`.
13. Guia sobre exe.xml · https://flyawaysimulation.com/ask/answers/msfs-exe-xml-edit-safely/ · comunidade (resumo de busca).
14. SimConnect XML Definition (legado, válido no 2020) · https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/SimConnect_XML_Definition.htm · oficial.
15. SimConnect INI Definition · não aberta (limite de uso na 1ª passada; não retomada).
16. What's new in WPF for .NET 10 · https://learn.microsoft.com/en-us/dotnet/desktop/wpf/whats-new/net100 · 2026-12-07 · oficial.
17. What's new in WinForms for .NET 10 · https://learn.microsoft.com/en-us/dotnet/desktop/winforms/whats-new/net100 · 2026-12-07 · oficial.
18. Package and deploy Windows apps · https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/ · 2026-12-07 · oficial.
19. Manage app windows (AppWindow, presenters) · https://learn.microsoft.com/en-us/windows/apps/windows-app-sdk/windowing/windowing-overview (redireciona para manage-app-windows) · 2026-12-07 · oficial.
20. Resultados de busca sobre Avalonia (NuGet 12.2.x, Wikipedia, extensão 11.12 com .NET 10) · https://www.nuget.org/packages/Avalonia · https://avaloniaui.net/whats-new/11-12 · 2026-12-07 · repositório/comunidade.
21. Avalonia: plataformas suportadas · https://docs.avaloniaui.net/docs/overview/supported-platforms · 2026-12-07 · oficial do framework.
22. RegisterHotKey · https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey · 2026-12-07 · oficial.
23. RAWINPUTDEVICE · https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-rawinputdevice · 2026-12-07 · oficial.
24. GetAsyncKeyState · https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getasynckeystate · 2026-12-07 · oficial.
25. Windows.Gaming.Input: Gamepad e RawGameController · https://learn.microsoft.com/en-us/uwp/api/windows.gaming.input.gamepad · https://learn.microsoft.com/en-us/uwp/api/windows.gaming.input.rawgamecontroller · 2026-12-07 · oficial; a exigência de foco veio de resumo de busca do namespace (https://learn.microsoft.com/sv-se/uwp/api/windows.gaming.input).
26. How to use data protection (DPAPI, .NET) · https://learn.microsoft.com/en-us/dotnet/standard/security/how-to-use-data-protection · 2026-12-07 · oficial.
27. CREDENTIAL (wincred.h) · https://learn.microsoft.com/en-us/windows/win32/api/wincred/ns-wincred-credentiala · 2026-12-07 · oficial.
28. PasswordVault · https://learn.microsoft.com/en-us/uwp/api/windows.security.credentials.passwordvault · 2026-12-07 · oficial.
29. .NET Generic Host · https://learn.microsoft.com/en-us/dotnet/core/extensions/generic-host · 2026-12-07 · oficial.
30. Anthropic C# SDK · https://platform.claude.com/docs/en/api/sdks/csharp · 2026-12-07 · oficial.
31. Microsoft.Extensions.AI libraries · https://learn.microsoft.com/en-us/dotnet/ai/microsoft-extensions-ai · 2026-12-07 · oficial.
32. XInput Versions · https://learn.microsoft.com/en-us/windows/win32/xinput/xinput-versions · 2026-12-07 · oficial.
33. Escolha de caminho de distribuição/assinatura (links da página 18, não abertos) · https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/ · oficial.
34. Resultados de busca sobre Serilog (NuGet) · https://www.nuget.org/packages/Serilog · 2026-12-07 · repositório (snippets).
35. Resultados de busca sobre NLog (NuGet) · https://www.nuget.org/packages/NLog · 2026-12-07 · repositório (snippets).
36. DirectInput/XInput (página `dxtecharts/directinput-and-xinput`) · devolveu 404 · 2026-12-07.
