# 03 — Integração com o SimConnect

## 1. Cabeçalho

- **Estado:** v1 (consolidação C3, 2026-12-09). Documento técnico sem código de aplicação. Contratos comuns de `02_SYSTEM_ARCHITECTURE.md` (módulos, camadas, envelope de eventos, Flight State, prefixos de erro, convenções de unidade) **não são alterados** aqui; o que parece pedir mudança está em "Pendências para o arquiteto-chefe" (seção 8).
- **Módulos donos:** SimConnect Bridge e Aircraft State Monitor (02 §2, linhas 1 e 2).
- **Fontes:** `docs/research/R01_SIMCONNECT_SDK.md` (principal; citado como "R01 §Qnn"), `R02` §Q08 e §4 (versão do simulador), `R03` §Q01 e §Q05 (campos de táxi e taxa de amostragem), `R09` §4 (nomes de coluna do banco), ADR-0001, ADR-0007, ADR-0012, ADR-0014, ADR-0018, ADR-0019; master prompt, seções 3 e 17.
- **Convenções herdadas de R01:** `2020 confirmado` = consta da árvore `/html/` do SDK (MSFS 2020); **não** prova em qual Sim Update a função apareceu nem que funciona em toda aeronave. `só 2024` = consta apenas da árvore 2024. `versão não verificada` = não conferido. Categorias: DOCUMENTADO, COMPROVADO, POSSÍVEL, EXPERIMENTAL, INDISPONÍVEL, PROPOSTA (esta última é deste documento: desenho nosso, a validar). Os textos de R01 foram lidos por ferramenta que resume páginas; os pontos decisivos devem ser reconferidos na implementação.
- **Requisitos cobertos (ver status por ID na seção 9):**
  FR-002, FR-004, NFR-003, NFR-014, NFR-021, NFR-022, NFR-029, NFR-036, NFR-042,
  SIM-001 a SIM-038, SIM-040 a SIM-053, TRF-020 (parte do SimConnect Bridge; mecanismo de tráfego no doc 12).
  Compartilhados com o doc 04 (extração): NFR-036, NFR-042, SIM-040 a SIM-053. Compartilhados com o doc 06 (lógica dos rádios): FR-004, SIM-025 a SIM-038.

### 1.1 Decisões propostas neste documento (para o arquiteto-chefe)

| ID | Proposta | Base | Situação |
|---|---|---|---|
| D03-01 | Posição no solo a **4 Hz efetivos** (alvo), no ar a 1 Hz. Conciliação de R01 §Q10 (1 Hz no ar; 2 a 4 Hz no táxi) com R03 §Q05 (mínimo 4 Hz para hold short, mais interseção de segmentos). Taxa efetiva é medida; abaixo do alvo gera alerta `SIM_RATE_BELOW_TARGET` | R01 §Q10, R03 §Q05 | PROPOSTA; valor inicial proposto, a calibrar (seção 3.7.2) |
| D03-02 | Uma definição de dados por grupo de assinatura (um struct por grupo), nunca uma por variável | R01 §Q10 | PROPOSTA |
| D03-03 | Frequências lidas e expostas em Hz inteiros; leitura nativa em BCD16 só como contingência | R01 §Q04, 02 §9 | PROPOSTA; testar a unidade de leitura (seção 3.6) |
| D03-04 | A Bridge recusa qualquer `CommandRequest` fora do catálogo fixo da lista permitida ou sem referência de aprovação da camada de permissões (defesa em profundidade; a política continua no doc 15) | 02 §3 regra 2, R01 §Q09 | PROPOSTA |
| D03-05 | WASM/L:vars de terceiros: ponte desligada por padrão, só leitura e eventos da lista permitida | R01 §Q06 | PROPOSTA |
| D03-06 | `ISimConnectBridge.GetCapabilities()` (R01 §4) é substituída por `ProbeSimVars`; `AircraftCapabilities` pertence ao Aircraft State Monitor | 02 §2 linha 2 | PROPOSTA (ver pendência P03-02) |
| D03-07 | Facilities lidas por definições separadas por seção do aeroporto (cabeçalho, pistas, frequências, etc.), para isolar falhas e alimentar o estado por seção do banco | R01 §Q07, R09 §4.3 | PROPOSTA |

## 2. Módulos donos

Formato da seção 18 do master prompt.

### 2.1 SimConnect Bridge

- **Responsabilidade.** Única porta para o SimConnect (02 §2). Abre e mantém a conexão, registra definições de dados e eventos, entrega amostras convertidas para as unidades internas (02 §9), executa comandos aprovados, consulta Facilities e publica o estado da conexão. Não interpreta o significado dos dados (rádios: doc 06; aeroporto: docs 04 e 07).
- **Entradas.** Dados e eventos do SimConnect (SimVars, eventos de sistema, Facilities); chamadas da interface `ISimConnectBridge`: `Connect`, `Subscribe`, `Execute`, `RequestFacilityData` etc.
- **Saídas.** Eventos no barramento (seção 3.14): estado da conexão, versão detectada, amostras por grupo, eventos de sistema, resultado de comandos. Respostas de Facilities (fluxo de itens) a quem as pediu.
- **Dependências.** Só `Contracts` e infraestrutura (02 §3 regra 1). Em tempo de execução: o cliente SimConnect escolhido pelo teste de viabilidade (seção 3.4) e o SDK instalado pelo usuário. Nenhuma DLL do SDK é commitada (R02 §Q05: o EULA do SDK proíbe redistribuição).
- **Interfaces.** `ISimConnectBridge` (seção 3.1). Métodos de **escrita** só são chamados pelo Action Permission Layer (02 §3 regra 2).
- **Eventos publicados.** `SimConnectionStateChanged`, `SimulatorVersionDetected`, `SimSystemEventReceived`, `AircraftSampleReceived`, `RadioSampleReceived`, `SimCommandExecuted`. Nenhum é publicado por outro módulo.
- **Eventos consumidos.** Nenhum pelo barramento; comandos chegam por chamada direta a `Execute`, de quem o contrato permite (Action Permission Layer).
- **Dados usados.** SimVars das seções 3.5 e 3.6, eventos de sistema da seção 3.2.4, funções de Facilities da seção 3.11.
- **Tratamento de falhas.** Máquina de estados e reconexão (seção 3.2); códigos `SIM_` (seção 3.16); dado inválido nunca vira valor padrão (02 §9).

### 2.2 Aircraft State Monitor

- **Responsabilidade.** Converter as amostras da Bridge em `AircraftState` (instantâneo de leitura), descobrir `AircraftCapabilities` ao carregar a aeronave, derivar o plano de voo (`flightPlan`) e marcar a qualidade de cada dado. Não escreve o Flight State: publica eventos que o Flight Session Manager aplica (02 §3 regra 3).
- **Entradas.** `AircraftSampleReceived`, `SimSystemEventReceived` (`AircraftLoaded`, `FlightLoaded`, `SimStart`, `FlightPlanActivated`...), `SimConnectionStateChanged`; consulta `ISimConnectBridge.ProbeSimVars` na descoberta de capacidades.
- **Saídas.** `AircraftStateUpdated`, `AircraftCapabilitiesDiscovered`, `AircraftSwitched`, `FlightPlanChanged`.
- **Dependências.** Só `Contracts`.
- **Interfaces.** Consumo por eventos; leitura pelo Flight State (`aircraft`, `flightPlan`). Sem interface própria de escrita.
- **Eventos publicados.** `AircraftStateUpdated`, `AircraftCapabilitiesDiscovered`, `AircraftSwitched`, `FlightPlanChanged`.
- **Eventos consumidos.** Os listados em "Entradas".
- **Dados usados.** `AircraftState`, `RadioState` (apenas repassa; a lógica é do doc 06), `AircraftCapabilities`, `FlightPlanInfo`.
- **Tratamento de falhas.** Dado ausente: campo nulo mais estado de disponibilidade (seção 3.8.1); conexão perdida: `AircraftState` marcado obsoleto (seção 3.2.3); troca de aeronave: redescoberta (seção 3.9.1).

## 3. Contratos técnicos

### 3.1 Interface `ISimConnectBridge`

Origem: R01 §4 (PROPOSTA). Pseudocódigo, sem código de aplicação. Acréscimos a R01 §4 estão marcados com "+".

```text
interface ISimConnectBridge
  // estado
  ConnectionState State                                   // + leitura do estado atual
  event ConnectionStateChanged(ConnectionState state, ChangeReason reason)

  // ciclo de vida
  Connect() -> Result                                     // abre e inicia o laço de reconexão (3.2)
  Disconnect()                                            // encerra sem tentar reconectar

  // leitura contínua (grupos da seção 3.7)
  Subscribe(GroupId group, handler) -> SubscriptionHandle
  Unsubscribe(GroupId group)
  SetGroupCadence(GroupId group, Cadence cadence)         // + p.ex. solo 4 Hz / ar 1 Hz (3.7.2)
  ProbeSimVars(string[] simVarNames) -> ProbeResult       // + substitui GetCapabilities (D03-06)

  // escrita (somente o Action Permission Layer chama)
  Execute(CommandRequest request) -> CommandResult        // 3.12
  AiObjectOperation(AiRequest request) -> AiResult        // + 3.15; somente via Action Permission Layer

  // Facilities (leitura)
  RequestFacilitiesList(FacilityListType type, ListScope scope) -> FacilityListStream   // +
  RequestFacilityData(string icao, string region, string definitionName,
                      FacilityKind kind = Airport) -> FacilityDataStream
```

Regras:

1. **Uma só thread de despacho.** O cliente SimConnect "não é thread-safe" (R01 §Q01, §Q10). Toda chamada ao cliente passa por uma fila e é executada pela thread/laço de despacho da Bridge; os demais módulos nunca tocam o cliente.
2. **Conversão na borda** (02 §9): radianos para graus, pés por segundo para pés por minuto, BCD para Hz, antes de publicar. O nome e a unidade nativos ficam num mapa de variáveis versionado (R01 §4).
3. **Identificadores únicos.** Requisições, definições, eventos e grupos têm IDs únicos entre si (R01 §Q10).
4. **A aeronave do usuário** é sempre `SIMCONNECT_OBJECT_ID_USER` (R01 §Q10), salvo no tráfego (doc 12).
5. A janela oculta exigida por ADR-0014 hospeda as mensagens do SimConnect e do Raw Input; o trabalho pesado nunca roda na thread da janela (ela só repassa à fila).

### 3.2 Estados de conexão, reconexão e eventos de sistema

#### 3.2.1 Estados

Lista de R01 §4 (PROPOSTA): `Disconnected`, `Connecting`, `Connected`, `SimLoading`, `SimRunning`, `Paused`, `Faulted`.

| Estado | Significado | Entrada | Saída |
|---|---|---|---|
| `Disconnected` | Sem conexão. Temporizador de reabertura ativo, a menos que a desconexão tenha sido pedida (`Disconnect()`) | início; `QUIT`; erro de envio; `STATUS_REMOTE_DISCONNECT` (0xC000013C) | `Connect()` ou temporizador gera `Connecting` |
| `Connecting` | `SimConnect_Open` em curso; aguardando `SIMCONNECT_RECV_OPEN` | tentativa de abertura | `S_OK` + `RECV_OPEN` gera `Connected`; `E_FAIL` volta a `Disconnected` com espera maior; `E_INVALIDARG` ou falha de carga do cliente leva a `Faulted` |
| `Connected` | Conexão aberta, definições registradas, versão e build lidos. O simulador pode estar no menu ou carregando | `RECV_OPEN` | evento `Sim` (estado inicial em `dwData`, 1/0) decide `SimRunning` ou `SimLoading` |
| `SimLoading` | Simulador conectado, mas sem o usuário no controle (carregando, shell, diálogo) | `SimStop`, `Sim`=0 | `SimStart`, `Sim`=1 gera `SimRunning` |
| `SimRunning` | Usuário no controle; dados válidos | `SimStart`, `Sim`=1 | `Pause_EX1` diferente de 0 gera `Paused`; `SimStop` gera `SimLoading` |
| `Paused` | Pausa (qualquer valor de `Pause_EX1` diferente de 0: 1 pausa total, 4 pausa ativa, 8 pausa só da simulação, R01 §Q02) | `Pause_EX1` != 0 | `Pause_EX1` = 0 volta a `SimRunning` |
| `Faulted` | Falha não transitória que exige ação (versão, edição, cliente inviável, exceção fatal do despachante) | ver 3.2.2 | só por `Connect()` explícito ou mudança de configuração |

Observações:

- `SimStart`/`SimStop` podem vir em **pares extras** (reset de voo, tela inicial desativada): a máquina tolera repetição sem efeitos colaterais (R01 §Q02).
- O valor bruto de `Pause_EX1` é preservado em `reason.rawPauseState`; o tratamento distinto de 4 e 8 e a possibilidade de combinação de bits ficam a validar no simulador (seção 6).
- Não há notificação documentada de "simulador abriu" (R01 §Q02): a abertura é descoberta por tentativa periódica.

#### 3.2.2 Reconexão

Padrão proposto (R01 §Q02, PROPOSTA; validar no simulador):

1. Em `Disconnected` (não pedida), tenta `SimConnect_Open` com **espera crescente** até `S_OK` + `RECV_ID_OPEN`. Parâmetros configuráveis: espera inicial, fator, espera máxima: **valores a definir após medição** (não há número em R01).
2. `SIM_NOT_RUNNING`/`SIM_OPEN_FAILED` com `E_FAIL` é situação **esperada** (simulador fechado): permanece em `Disconnected`, sem alarme ao usuário além do indicador de estado.
3. Vão a `Faulted` (sem repetição automática): `SIM_VERSION_MISMATCH` (exceção `SIMCONNECT_EXCEPTION_VERSION_MISMATCH`, cliente mais novo que o servidor, R01 §Q02), `SIM_EDITION_MISMATCH` (versão lida em `RECV_OPEN` identifica MSFS 2024, R02 §4 regra 1), `SIM_CLIENT_NOT_VIABLE` (falha de carga, `BadImageFormatException` por bitness, R01 §Q01), `E_INVALIDARG` na abertura.
4. **Vigia de silêncio.** Em `SimRunning` sem pausa, a ausência de amostras do grupo de posição por tempo acima de um limite (**a definir após medição**), medida contra o evento `1sec`, é tratada como `SIM_CONNECTION_LOST`: fecha e reabre. Motivo: as notas do beta da SU17 citam falha em que o simulador "parava de enviar mensagens" (R01 §1 item 11; baixa confiança, resumo de busca).
5. Ao reconectar: **todas** as definições, assinaturas e eventos de sistema são registrados de novo (o identificador de conexão é novo) e o Aircraft State Monitor refaz a descoberta de capacidades, porque `AircraftLoaded` não dispara para a aeronave que já estava carregada (inferência desta consolidação a partir de R01 §Q02; validar).
6. Cada ciclo de conexão registra versão e build (`SIMCONNECT_RECV_OPEN`: nome do aplicativo e os quatro pares versão/build da aplicação e do SimConnect, R01 §Q01) e publica `SimulatorVersionDetected`. Como esse número se traduz em Sim Update **não está documentado** (R01 §Q02, R02 §Q08): comparar apenas igualdade, sem interpretar.

#### 3.2.3 Efeito da perda de conexão, troca de aeronave e reinício do simulador

Regras propostas (NFR-014, NFR-021, NFR-022). As decisões sobre a sessão pertencem ao Flight Session Manager (docs 02 e 05); aqui ficam os fatos que a Bridge e o Monitor publicam.

| Situação | Fato publicado | Efeito proposto |
|---|---|---|
| Perda de conexão (`QUIT`, `STATUS_REMOTE_DISCONNECT`, erro de envio, vigia) | `SimConnectionStateChanged(Disconnected, reason)` | Monitor marca `AircraftState` e rádios como obsoletos (`stale=true`, idade crescente); transmissões dependentes de dados do simulador são suspensas pelo Flight Session Manager (doc 05); reconexão automática |
| `QUIT` seguido de nova abertura | `SimulatorVersionDetected` + `FlightLoaded` | Tratado como **reinício do simulador**: a regra proposta é encerrar a sessão de voo anterior e abrir uma nova (decisão final no doc 05) |
| Queda sem `QUIT`, simulador ainda em execução e reconexão dentro de uma janela (**a definir após medição**) com mesma aeronave | `SimConnectionStateChanged(SimRunning, reason=Reconnected)` | Retomada da sessão, com redescoberta de capacidades |
| `AircraftLoaded` (muda o arquivo .AIR) | `SimSystemEventReceived`, depois `AircraftSwitched` | Monitor refaz a descoberta (3.9.1) e invalida a validação de rádio por ação do usuário |
| Aeronave diferente com o mesmo .AIR (`AircraftLoaded` pode não disparar; hipótese de R01 §Q02, não verificada) | `AircraftSwitched` por comparação | Proposta: comparar `TITLE` e `ATC ID` a cada `SimStart` e `FlightLoaded` |
| `Crashed` / `CrashReset` | `SimSystemEventReceived` | Flight Session Manager encerra ou reinicia a sessão ATC (R01 §Q02) |
| `PositionChanged` (usuário mudou posição por diálogo) | `SimSystemEventReceived` | Táxi e rastreamento no solo invalidam a localização atual (R01 §Q02; R03 §Q05, "salto > 200 m: reiniciar localização") |

#### 3.2.4 Eventos de sistema assinados

Todos `2020 confirmado` (R01 §Q02, fonte [10]); a assinatura é feita por `SubscribeToSystemEvent`.

| Evento | Descrição | Uso proposto |
|---|---|---|
| `SimStart` / `SimStop` | simulador com o usuário no controle / não | liga e desliga o monitoramento; tolerar pares extras |
| `Sim` | início/fim da execução; devolve o estado atual (1/0) | estado inicial ao assinar |
| `Pause`, `Paused`, `Unpaused`, `Pause_EX1` | `Pause_EX1`: 0 sem pausa, 1 total, 4 ativa, 8 só simulação | suspender temporizadores do ATC; estado `Paused` |
| `AircraftLoaded` | mudou o arquivo .AIR; nome em `SIMCONNECT_RECV_EVENT_FILENAME`. Notas 0.24.3: dispara mais tarde | redescoberta de capacidades |
| `FlightLoaded` | voo carregado (também ao fim de missão, com o voo padrão) | reiniciar a sessão de voo |
| `FlightSaved` | voo salvo | informativo |
| `FlightPlanActivated` / `FlightPlanDeactivated` | plano ativado (nome do arquivo) / desativado | reler o plano (3.10) |
| `Crashed` / `CrashReset` | queda do usuário / fim da cena | encerrar ou reiniciar a sessão |
| `ObjectAdded` / `ObjectRemoved` | objeto de IA adicionado/removido (desde SDK 0.20.4) | Traffic Monitor (doc 12) |
| `PositionChanged` | usuário mudou a posição por diálogo | invalidar rastreamento no solo |
| `View`, `Sound`, `WeatherModeChanged` | visão, som mestre, modo de clima | informativos; opcionais |
| `1sec`, `4sec`, `6Hz`, `Frame`, `PauseFrame` | temporizadores e quadros | `1sec` como pulso do vigia; `6Hz` como candidato a pulso (3.7.2) |
| `CustomMissionActionExecuted` | ação de missão | não usado |

Fatos adicionais de R01 §Q02: **não existe** evento `AircraftChanged` na lista, nem eventos de pouso ou decolagem (esses estados vêm de SimVars, p.ex. `SIM ON GROUND`). `SimConnect_RequestSystemState` consta da lista de funções, mas a página não foi lida (estados retornados: versão não verificada).

### 3.3 Fonte de versão do simulador

`SIMCONNECT_RECV_OPEN` entrega nome do aplicativo e versão/build da aplicação e do SimConnect. Valores concretos não constam da documentação lida (R01 §Q01). Consumidores: Flight State `connection` (02 §5), cada `ExtractionRun` (doc 04, R09 §4.3: `sim_app_version`, `sim_app_build`, `simconnect_version`, `simconnect_build`) e cada sessão. A regra de rejeição de MSFS 2024 depende do valor de identificação do aplicativo, **a definir após leitura de `RECV_OPEN` no simulador real**.

### 3.4 Teste de viabilidade do cliente SimConnect (ADR-0014)

ADR-0014 (aprovada, "validar no simulador") decide: C#, .NET 10 LTS, x64, WPF, processo único; todo acesso atrás de `ISimConnectBridge`; o cliente é escolhido por **teste no simulador real no início da Fase 1**, comparando as três opções em .NET 10. O vencedor vira emenda ao ADR-0014. Nenhuma decisão de UI depende do resultado. Este documento define o protocolo; a execução e a decisão são da Fase 1 e do arquiteto-chefe.

#### 3.4.1 Candidatos

| ID | Candidato | Pontos conhecidos (R01 §Q01, §3.1) |
|---|---|---|
| A | DLL gerenciada oficial `Microsoft.FlightSimulator.SimConnect` | Página oficial pede .NET Framework 4.7 e VS 2017+; abre com handle de janela e `WM_USER_SIMCONNECT` (0x0402); sem handle de evento documentado; compatibilidade com .NET moderno **não documentada**; restrições do marshalling (sem `REQUEST_FLAG_TAGGED`, sem strings de comprimento variável) |
| B | Cliente nativo por P/Invoke | `SimConnect_Open` aceita `hEventHandle` e `hWnd` pode ser NULL; todos os parâmetros disponíveis; mais trabalho de interop; SDK C/C++ pede x64 |
| C | SimConnect.NET (`stopbars/SimConnect.NET`) | Wrapper assíncrono, MIT, beta; alvos .NET 8 e 9; versão 0.2.2 (23/07/2026) e cerca de 10 mil downloads em R01; "API pode mudar". Consumo em .NET 10: **a confirmar por compilação**. Reler versão e licença na data do teste |

Em todos, o SDK é instalado pelo usuário; nada do SDK vai ao repositório (R02 §Q05).

#### 3.4.2 Pré-requisitos do teste

MSFS 2020 instalado e funcional, com um voo carregável; SDK do MSFS instalado; SDK .NET 10 x64; aplicação de teste descartável com janela oculta (para A e para `Microsoft.Extensions.Hosting`, como ADR-0014); um aeroporto padrão e, se houver, um aeroporto de addon, escolhidos pelo proprietário; uma aeronave padrão e, opcionalmente, uma de terceiros. O código do teste é descartável e **não** é código de produto.

#### 3.4.3 Procedimento

| Passo | Teste | Medição ou verificação | Alimenta |
|---|---|---|---|
| T1 | Carga e abertura em .NET 10 x64 | O cliente carrega sem `BadImageFormatException` ou erro de runtime; `Open` devolve `S_OK`; `RECV_OPEN` é lido (nome e quatro pares versão/build) | Porta G1 |
| T2 | Laço de mensagens com janela oculta e com `Hosting` | Dados chegam sem bloquear a thread da janela; para B, testar handle de evento e handle de janela | Porta G2 |
| T3 | Taxa entregue por mecanismo | Definição com 8 SimVars de posição mais um string; `SECOND`, `SIM_FRAME` e `VISUAL_FRAME` com `interval`, e pedido por pulso `6Hz`; registrar taxa efetiva e jitter, junto com a taxa de quadros do simulador; no solo e no ar | Porta G3; decisão D03-01 |
| T4 | `CHANGED` e `fEpsilon` no grupo de rádio | Sintonizar no cockpit; medir o tempo entre o gesto e a chegada do evento; testar sintonia em 8,33 kHz | SIM-038, NFR-029 |
| T5 | Eventos de sistema | Registrar a sequência de `SimStart`, `SimStop`, `Sim`, `Pause_EX1`, `AircraftLoaded`, `FlightLoaded`, `1sec`, `6Hz`, `QUIT` nos cenários: carregar voo, pausar, trocar de aeronave (mesmo .AIR e .AIR diferente), reiniciar voo, fechar o simulador | Seção 3.2 |
| T6 | Ciclo de reconexão | Fechar e reabrir o simulador N vezes (N a definir); reconexão sem reiniciar o app; contagem estável de handles e memória | Porta G4; NFR-014, NFR-022 |
| T7 | Facilities | `RequestFacilitiesList` (aeroportos): contagem e unicidade; `RequestFacilityData` com definição aninhada em aeroporto conhecido (padrão e addon), comparando com o esperado; variantes `_EX1`; `SubscribeToFacilities`; pedido fora da área carregada | Porta G5; Q-14 do doc 04 |
| T8 | Escrita de eventos | Enviar `COM_RADIO_SET_HZ`, `COM_STBY_RADIO_SET_HZ`, `COM_RADIO_SWAP`, `PILOT_TRANSMITTER_SET`, `XPNDR_SET`, `XPNDR_IDENT_ON` e conferir por leitura | Seção 3.12 |
| T9 | Variável desconhecida e exceções | Pedir um SimVar inexistente; registrar como cada cliente expõe a exceção `SIMCONNECT_EXCEPTION_*` | Códigos `SIM_` |
| T10 | Estabilidade e custo | Execução longa (duração a definir) com os grupos nominais; CPU e memória do app; queda de quadros do simulador com e sem o cliente | SIM-003, NFR-029 |
| T11 | Privilégio | Simulador elevado e app não elevado, e o contrário: a conexão funciona? (ADR-0014 cita o efeito do UIPI sobre teclas; para o SimConnect **não está documentado**) | ADR-0014, doc 10 |
| T12 | Disciplina de thread | Comandos enviados de várias threads pela fila; nenhuma chamada direta ao cliente fora da thread de despacho | Regra 1 de 3.1 |
| T13 | Encerramento | `Disconnect` limpo; fechar o app com o simulador aberto e fechar o simulador com o app aberto | NFR-014 |

#### 3.4.4 Critérios de escolha

**Portas eliminatórias** (o candidato que falha em uma não pode ser escolhido):

| Porta | Condição |
|---|---|
| G1 | T1 passa em .NET 10 x64 |
| G2 | T2 passa com a janela oculta do WPF/Hosting (ADR-0014) |
| G3 | T3: entrega dados de posição de forma estável por pelo menos um mecanismo (a taxa de 4 Hz é objetivo medido, não porta; abaixo dela entra D03-01 e o alerta) |
| G4 | T6: reconecta várias vezes sem reiniciar o app e sem vazamento observável |
| G5 | T7: faz a consulta de Facilities com definição aninhada e recebe o fluxo completo de um aeroporto |

**Critérios comparativos** (entre os que passarem nas portas; sem pesos numéricos inventados, cada um registrado com a evidência do teste): confiabilidade nos testes T5 a T13; taxa efetiva (T3) e custo de CPU/memória (T10); atrito de integração com WPF/Hosting; cobertura da API (parâmetros opcionais, `hEventHandle`); manutenção e licença (atividade do projeto, MIT, dependência de projeto pequeno); volume de código de integração (regra da Ponytail: menor implementação completa); previsibilidade para o desenvolvimento por agentes (R01 §3.1 última linha).

**Regra de decisão proposta:** escolher o candidato que passa nas cinco portas. Se mais de um passar: (1) o que atende melhor a T3 e T10; (2) persistindo o empate, o que depende de menos código externo não auditado; (3) persistindo, o de menor volume de código de integração. A decisão é do arquiteto-chefe e vira emenda ao ADR-0014. **Se nenhum passar**, o ADR-0014 volta a "proposta" (regra do preâmbulo do documento de ADRs) e o arquiteto-chefe reabre a decisão de cliente; este documento não propõe, nesse caso, mudança de processo (ADR-0012).

#### 3.4.5 Registro das evidências

Uma tabela por candidato com: data, versão e build do simulador (de `RECV_OPEN`), versão do cliente e do .NET, resultado de cada teste (passa, falha, observação), números medidos. Resumo em `docs/HANDOFF.md`; logs brutos fora do repositório quando contiverem caminhos locais. Sem capturas de tela de sessões (regras do repositório público, CLAUDE.md).

### 3.5 SimVars da aeronave (master prompt 3.2)

Todas `2020 confirmado` (árvore 2020, R01 §Q03), salvo indicação. "Leitura/escrita": **L** = o aplicativo só lê. Nenhuma SimVar é gravada pelo aplicativo; as únicas escritas permitidas são eventos da seção 3.12 e objetos de IA (3.13). "Somente leitura" aqui significa política do projeto, **não** a coluna "Settable" da documentação, quase toda em branco (R01 §Q03). Periodicidade: PROPOSTA a validar (R01 §Q03, §Q10; D03-01). Unidade interna: 02 §9; conversão na borda.

| Dado | SimVar (nome exato) | Unidade nativa | Unidade interna / campo | L/E | Periodicidade proposta | Grupo | Observação (R01) |
|---|---|---|---|---|---|---|---|
| Latitude | `PLANE LATITUDE` | radianos | graus; `lat` | L | alta (solo 4 Hz; ar 1 Hz) | `GRP_POSITION` | norte positivo |
| Longitude | `PLANE LONGITUDE` | radianos | graus; `lon` | L | alta | `GRP_POSITION` | leste positivo |
| Altitude indicada | `INDICATED ALTITUDE` | pés | pés; `altitudeIndicatedFt` | L | média 1 Hz | `GRP_FLIGHT` | página System Variables |
| Altitude verdadeira (MSL) | `PLANE ALTITUDE` | pés | pés; `altitudeMslFt` | L | média 1 Hz | `GRP_FLIGHT` | a página só diz "Altitude of aircraft"; "verdadeira" é interpretação |
| Altitude acima do solo | `PLANE ALT ABOVE GROUND` | pés | pés; `altitudeAglFt` | L | alta (solo e final) | `GRP_POSITION` | `AIRCRAFT AGL` consta do histórico (0.23.0) mas não foi localizado nas páginas lidas |
| IAS | `AIRSPEED INDICATED` | nós | nós; `iasKt` | L | média 1 Hz | `GRP_FLIGHT` | |
| TAS | `AIRSPEED TRUE` | nós | nós; `tasKt` | L | média 1 Hz | `GRP_FLIGHT` | |
| Ground speed | `GROUND VELOCITY` | nós | nós; `gsKt` | L | alta | `GRP_POSITION` | |
| Heading magnético | `PLANE HEADING DEGREES MAGNETIC` | radianos (apesar do nome) | graus; `headingMagDeg` | L | média 1 Hz | `GRP_FLIGHT` | |
| Heading verdadeiro | `PLANE HEADING DEGREES TRUE` | radianos | graus; `headingTrueDeg` | L | alta (R03 usa proa verdadeira no táxi) | `GRP_POSITION` | |
| Track | `GPS GROUND TRUE TRACK`, `GPS GROUND MAGNETIC TRACK` | radianos | graus; `trackTrueDeg`, `trackMagDeg` | L | média 1 Hz | `GRP_FLIGHT` | página Radio Navigation; depende do GPS da aeronave (não verificado em terceiros) |
| Razão de subida/descida | `VERTICAL SPEED` | pés por segundo | pés por minuto; `verticalSpeedFpm` | L | média 1 Hz | `GRP_FLIGHT` | |
| Pitch | `PLANE PITCH DEGREES` | radianos | graus; `pitchDeg` | L | média 1 Hz, ativado por consumidor | `GRP_FLIGHT` | "só se necessário" |
| Roll | `PLANE BANK DEGREES` | radianos | graus; `rollDeg` | L | idem | `GRP_FLIGHT` | |
| Yaw | **não localizado** nas páginas lidas | n/d | `yawDeg` ausente (`ABSENT_IN_SIM`, motivo `NOT_LOCATED`) | n/d | n/d | n/d | não afirmar que não existe; usar heading e track. Reformular o requisito como heading, track e derrapagem "se disponíveis" (R01 §5) |
| Superfícies de controle | `AILERON POSITION`, `ELEVATOR POSITION`, `RUDDER POSITION` | "Position (-16K to 0)" conforme a página | valores brutos em `controlSurfaces.raw`; `normalized` nulo até validar | L | só diagnóstico, desligado por padrão | `GRP_DIAG` | faixa documentada parece assimétrica; confirmar no simulador (R01 §5) |
| Flaps | `FLAPS HANDLE INDEX`, `FLAPS HANDLE PERCENT`, `FLAPS NUM HANDLE POSITIONS`, `TRAILING EDGE FLAPS LEFT PERCENT` | número / percent over 100 | `flapsIndex`, `flapsPercent` | L | só mudança | `GRP_CONFIG` | |
| Spoilers | `SPOILERS HANDLE POSITION` | percent over 100 ou posição 0 a 16K | `spoilersHandle` | L | só mudança | `GRP_CONFIG` | |
| Motores | `ENG COMBUSTION:index`, `GENERAL ENG COMBUSTION:index`, `GENERAL ENG RPM:index`, `NUMBER OF ENGINES`, `ENGINE TYPE` | bool / RPM / número / enum (0 pistão, 1 jato, 2 nenhum, 3 turbina Bell, 4 não suportado, 5 turboélice) | `enginesRunning[]`, `engineType`, `numEngines` | L | só mudança (`ENG COMBUSTION`); estático para o resto | `GRP_CONFIG`, `GRP_STATIC` | índice começa em 1; notas 0.24.3 mudaram a indexação em helicópteros multimotor |
| Trem de pouso | `GEAR POSITION:index`, `GEAR HANDLE POSITION`, `GEAR CENTER POSITION`, `GEAR IS ON GROUND:index`, `IS GEAR RETRACTABLE` | percent over 100 (leitura) | `gearHandle`, `gearPositionPct[]`, `gearRetractable` | L | só mudança | `GRP_CONFIG` | tipo exato de `GEAR HANDLE POSITION` (bool ou fração): validar |
| Freio de estacionamento | `BRAKE PARKING POSITION` | bool | `parkingBrake` | L | só mudança | `GRP_CONFIG` | |
| Solo ou voo | `SIM ON GROUND` | bool | `onGround` | L | alta | `GRP_POSITION` | em multiplayer só vale para aeronaves distantes |
| Altitude do terreno | `GROUND ALTITUDE` | metros | pés; `groundElevationFt` | L | média 1 Hz | `GRP_FLIGHT` | |
| Peso | `TOTAL WEIGHT`, `EMPTY WEIGHT`, `MAX GROSS WEIGHT` | libras | libras; `totalWeightLb` etc. | L | só mudança (baixa) | `GRP_STATIC` | 02 §9 não define unidade de massa (pendência P03-05) |
| Identificação (modelo) | `TITLE` | string, até 128 caracteres | `title` | L | uma vez e em `AircraftLoaded` | `GRP_STATIC` | título do aircraft.cfg |
| Matrícula/callsign | `ATC ID` | string, até 10 | `atcId` | L | uma vez | `GRP_STATIC` | relato de comunidade: tráfego online usa ICAO da companhia + número de voo, outros a matrícula |
| Companhia / nº de voo | `ATC AIRLINE` (50), `ATC FLIGHT NUMBER` (6) | string | `atcAirline`, `atcFlightNumber` | L | uma vez | `GRP_STATIC` | |
| Modelo/tipo ATC | `ATC MODEL` (10), `ATC TYPE` (30), `ATC HEAVY` | string / bool | `atcModel`, `atcType`, `atcHeavy` | L | uma vez | `GRP_STATIC` | `ATC HEAVY`: "reconhecida pelo ATC como pesada" |
| Plano de voo ativo | `GPS IS ACTIVE FLIGHT PLAN`, `GPS FLIGHT PLAN WP COUNT`, `GPS FLIGHT PLAN WP INDEX`, `GPS WP NEXT ID`, `GPS WP PREV ID`, `GPS WP NEXT LAT`, `GPS WP NEXT LON`, `GPS ETE`, `GPS WP DISTANCE`, `GPS IS ACTIVE WAY POINT`, `GPS APPROACH AIRPORT ID`, `GPS FLIGHTPLAN TOTAL DISTANCE` | bool / número / string / graus / segundos / metros | ver 3.10 | L | só mudança | `GRP_FLIGHTPLAN` | sem SimVar de ICAO de origem/destino (R01 §Q05) |
| Vento ambiente | `AMBIENT WIND VELOCITY`, `AMBIENT WIND DIRECTION` | nós; graus (norte verdadeiro) | `windKt`, `windDirTrueDeg` | L | baixa 0,2 Hz | `GRP_ENV` | para R04 §Q12 |
| Pressão ao nível do mar | `SEA LEVEL PRESSURE` | milibares | `seaLevelPressureMb` | L | baixa 0,2 Hz | `GRP_ENV` | `KOHLSMAN SETTING` **não** constou da página lida |
| Superfície sob a aeronave | `SURFACE TYPE` | enum | `surfaceType` (código bruto) | L | só mudança, no solo | `GRP_CONFIG` | valores do enum não lidos |
| Posição relativa às pistas | `ATC RUNWAY *` (p.ex. `ATC RUNWAY SELECTED`, `ATC RUNWAY DISTANCE`, `ATC TAXIPATH DISTANCE`) | n/d | **não usar** | n/d | n/d | n/d | dependem do ATC nativo; se `ATC RUNWAY SELECTED` for falso, devolvem valores padrão. Calcular a partir de lat/lon e Facilities (doc 07) |
| Estados do ATC nativo (diagnóstico) | `ATC CLEARED TAXI`, `ATC CLEARED TAKEOFF`, `ATC CLEARED LANDING`, `ATC AIRPORT IS TOWERED`, `ATC SUGGESTED MIN RWY TAKEOFF`, `ATC SUGGESTED MIN RWY LANDING`, `ATC ON PARKING SPOT` | bool / número | só diagnóstico (3.13) | L | só mudança | `GRP_DIAG` | refletem o ATC do simulador, **nunca** o deste aplicativo. `ATC AIRPORT IS TOWERED` é dado do simulador sobre o aeroporto atual e pode alimentar o doc 05 |

Categoria: DOCUMENTADO (nomes e unidades) / PROPOSTA (periodicidade) / não localizado (yaw, `AIRCRAFT AGL`, `KOHLSMAN SETTING`: `versão não verificada`).

### 3.6 SimVars dos rádios (master prompt 3.3)

Origem: R01 §Q04, página Aircraft Radio Navigation Variables (árvore 2020). **Forma** dos dados aqui; a lógica (ativa × espera × transmissor × apto a receber, detecção de mudança não comandada, resolução de estação) é do doc 06.

| Item | SimVar (nome exato) | Índices | Unidade/tipo | L/E | Versão | Observação |
|---|---|---|---|---|---|---|
| Frequência ativa | `COM ACTIVE FREQUENCY:index` | 1, 2, 3 | Frequency BCD16 | L | 2020 confirmado | escrita só por evento. Outra unidade de frequência (Hz, MHz) pode ser pedida (página de unidades); efeito em 8,33 kHz **a testar** |
| Frequência em espera | `COM STANDBY FREQUENCY:index` | 1, 2, 3 | Frequency BCD16 | L | 2020 confirmado | |
| Frequências armazenadas | `COM1 STORED FREQUENCY`, `COM2 STORED FREQUENCY`, `COM3 STORED FREQUENCY` | por rádio | Frequency BCD16 | L | 2020 confirmado | |
| Identidade da estação (ativa) | `COM ACTIVE FREQ IDENT:index` | 1, 2, 3 | string | L | 2020 confirmado (documentado desde SDK 0.16.0) | |
| Identidade (espera) | `COM STANDBY FREQ IDENT:index` | 1, 2, 3 | string | L | 2020 confirmado | |
| Tipo (ativa) | `COM ACTIVE FREQ TYPE:index` | 1, 2, 3 | enum em texto: ATIS, UNI, CTAF, GND, TWR, CLR, APPR, DEP, FSS, AWS | L | 2020 confirmado (0.16.0) | **não há Center/ARTCC** no enum lido (R01 §1 item 4; ADR-0010) |
| Tipo (espera) | `COM STANDBY FREQ TYPE:index` | 1, 2, 3 | idem | L | 2020 confirmado | |
| Distância à estação | `COM ACTIVE DISTANCE:index` | 1, 2, 3 | metros | L | 2020 confirmado | valor inválido (abaixo de −180, segundo R01) se a estação não for aeroporto: tratar como sentinela |
| Proa até a estação | `COM ACTIVE BEARING:index` | 1, 2, 3 | graus | L | 2020 confirmado (SDK 0.18.0) | negativa se não for aeroporto |
| Posição da estação | `COM ACTIVE LATLONALT:index` | 1, 2, 3 | `SIMCONNECT_DATA_LATLONALT` | L | 2020 confirmado | não aeroporto: −15943°, 80°, −10000 (sentinela) |
| Rádio disponível | `COM AVAILABLE:index` | 1, 2, 3 | bool | L | 2020 confirmado | |
| Recepção | `COM RECEIVE:index`, `COM RECEIVE EX1:index` | 1, 2, 3 | bool | L | 2020 confirmado | |
| Recepção em todos | `COM RECEIVE ALL` | nenhum | bool | L | 2020 confirmado | |
| Transmissão (painel de áudio) | `COM TRANSMIT:index` | 1, 2, 3 | bool | L | 2020 confirmado | relação com `PILOT TRANSMITTER TYPE`: **validar** |
| Transmissor selecionado | `PILOT TRANSMITTER TYPE` | nenhum | enum: 0 COM1, 1 COM2, 2 COM3, 3 TEL, 4 NONE | L | 2020 confirmado | |
| Piloto transmitindo | `PILOT TRANSMITTING` | nenhum | bool | L | 2020 confirmado | |
| Copiloto | `COPILOT TRANSMITTER TYPE`, `COPILOT TRANSMITTING` | nenhum | enum / bool | L | 2020 confirmado | |
| Estado do rádio | `COM STATUS:index` | 1, 2, 3 | enum: −1 inválido, 0 OK, 1 não existe, 2 sem energia, 3 falhou | L | 2020 confirmado | base de SIM-025 |
| Teste | `COM TEST:index` | 1, 2, 3 | bool | L | 2020 confirmado | |
| Espaçamento | `COM SPACING MODE:index` | 1, 2, 3 | enum: 0 = 25 kHz, 1 = 8,33 kHz | L | 2020 confirmado | |
| Volume | `COM VOLUME` | nenhum | percent | L | 2020 confirmado | sem índice na página |
| Transponder | `TRANSPONDER CODE:index`, `TRANSPONDER STATE`, `TRANSPONDER IDENT`, `TRANSPONDER AVAILABLE` | variado | BCD16 / enum 0 Off, 1 Standby, 2 Test, 3 On, 4 Alt, 5 Ground / bool | L | 2020 confirmado | IDENT volta a falso após 18 s |

**Leitura de frequência (D03-03).** A unidade nativa é BCD16, cuja página de unidades não esclarece o terceiro decimal (8,33 kHz) (R01 §Q04). Proposta: pedir a frequência em **Hz** (unidade existente na página de unidades) e converter para inteiro; se o teste (T4) mostrar leitura incorreta em Hz, usar BCD16 e marcar `confidence=Low` em canais de 8,33 kHz. Relatos de comunidade citam canais de 8,33 kHz tratados como número de canal (p.ex. 120,805 sintoniza 120,800), com possível divergência. EXPERIMENTAL.

**Eventos de rádio** (árvore 2020, R01 §Q04 e §Q09; `2020 confirmado`). Usados por `Execute` (3.12) ou, em modo passivo, apenas para observação (3.13):

| Ação | Evento | Parâmetro | Limitação conhecida |
|---|---|---|---|
| Sintonizar ativa | `COM_RADIO_SET` (BCD16) / `COM_RADIO_SET_HZ` | BCD16 ou Hz | BCD16 perde o terceiro decimal; relatos de 120,855 truncado a 120,85 |
| Sintonizar espera | `COM_STBY_RADIO_SET` / `COM_STBY_RADIO_SET_HZ` | BCD16 ou Hz | a descrição 2020 de `_HZ` é ambígua ("BCD16 ou BCD32 em Hz"); testar a codificação aceita |
| Trocar ativa/espera | `COM_RADIO_SWAP`, `COM1_RADIO_SWAP`, `COM2_RADIO_SWAP`, `COM3_RADIO_SWAP`, `COM_STBY_RADIO_SWAP` | nenhum | |
| Selecionar transmissor | `PILOT_TRANSMITTER_SET` (0 COM1, 1 COM2, 2 COM3, 4 nenhum); `COM1_TRANSMIT_SELECT`, `COM2_TRANSMIT_SELECT` | inteiro | a página recomenda `PILOT_TRANSMITTER_SET` |
| Receber | `COM1_RECEIVE_SELECT`, `COM_RECEIVE_ALL_SET`, `COM_RECEIVE_ALL_TOGGLE` | bool | |
| Passos | `COM_RADIO_FRACT_INC`, `COM_RADIO_FRACT_DEC`, `COM_RADIO_WHOLE_INC`, `COM_RADIO_WHOLE_DEC` (e variantes `_CARRY`) | nenhum | passos de 25 kHz |
| Volume | `COM1_VOLUME_SET`, `COM1_VOLUME_INC`, `COM1_VOLUME_DEC` | 0 a 1; passo 0,02 | |
| Espaçamento | `COM_1_SPACING_MODE_SWITCH` (e `COM_2_`, `COM_3_`; SDK 0.17.0) | nenhum | alterna; o estado se confere em `COM SPACING MODE` |
| Transponder | `XPNDR_SET` (BCD16), `XPNDR_IDENT_ON`, `XPNDR_IDENT_OFF`, `XPNDR_IDENT_SET`, `XPNDR_IDENT_TOGGLE`, passos por dígito | BCD16 / bool | IDENT desliga após 18 s |

**Aeronaves de terceiros** (relato de comunidade, EXPERIMENTAL): alguns modelos não implementam 8,33 kHz corretamente ou usam codificação própria/L:var, de modo que o SimVar padrão pode não refletir o rádio. Nenhum relato específico de PMDG, Fenix ou FlyByWire foi encontrado (R01 §Q04). Mitigação: descoberta de capacidades (3.9) e validação por ação do usuário.

**Versão 2020 × 2024:** todas as linhas constam da árvore 2020; a página 2024 não foi lida, logo qualquer diferença é `versão não verificada`.

### 3.7 Grupos de assinatura, prioridades e desempenho

#### 3.7.1 Grupos

Mecanismos de R01 §Q10 (`SIMCONNECT_PERIOD`: NEVER, ONCE, VISUAL_FRAME, SIM_FRAME, SECOND; flag `CHANGED` com `fEpsilon`; parâmetros `origin`, `interval`, `limit`). **Uma definição de dados por grupo** (D03-02).

| Grupo | Prioridade | Conteúdo | Cadência proposta | Mecanismo proposto |
|---|---|---|---|---|
| `GRP_POSITION` | **alta** | lat, lon, GS, heading verdadeiro, AGL, `SIM ON GROUND` | solo: alvo 4 Hz efetivos; ar: 1 Hz (D03-01) | a decidir em T3: `SIM_FRAME`/`VISUAL_FRAME` com `interval`, ou pedido disparado pelo pulso `6Hz`; `CHANGED` com `fEpsilon` (valor a definir após medição) |
| `GRP_FLIGHT` | média | altitudes, IAS, TAS, heading magnético, track, VS, pitch, roll, elevação do terreno | 1 Hz | `SECOND` |
| `GRP_RADIO` | média (ação do usuário) | índices 1..3: frequências, IDENT, TYPE, `COM RECEIVE`, `COM TRANSMIT`, `PILOT TRANSMITTER TYPE`, `COM STATUS`, `COM AVAILABLE`, `COM SPACING MODE`, distância, proa, volume, transponder | só mudança | `SECOND` + `CHANGED`. Latência de detecção limitada pelo período (até cerca de 1 s no pior caso, derivado da definição de `SECOND`; **medir**, T4) |
| `GRP_CONFIG` | média | flaps, spoilers, trem, freio, motores (combustão), `SURFACE TYPE` | só mudança | `SECOND` + `CHANGED` |
| `GRP_FLIGHTPLAN` | média | SimVars `GPS *` da seção 3.5 | só mudança | `SECOND` + `CHANGED` |
| `GRP_ENV` | baixa | vento, pressão | 0,2 Hz | `SECOND` com `interval` |
| `GRP_STATIC` | baixa | `TITLE`, `ATC *`, pesos, `ENGINE TYPE`, `NUMBER OF ENGINES` | uma vez e em `AircraftLoaded` e reconexão | `ONCE` |
| `GRP_DIAG` | baixa, desligado por padrão | estados `ATC *` do simulador, superfícies de controle | só mudança | `SECOND` + `CHANGED`, só ligado por diagnóstico |

Cadências que R01 não cita (por exemplo "ar 1 Hz" para posição é de R01; "4 Hz no solo" vem de R03) são **valor inicial proposto, a calibrar**. Para o requisito de "latência de detecção da troca de frequência" (SIM-038) e a latência geral (NFR-029) o limiar é **a definir na Fase 1 após medição**.

#### 3.7.2 Decisão proposta D03-01: taxa de posição

- **Dados.** R01 §Q10: posição 1 Hz no ar, 2 a 4 Hz no táxi; R01 §Q03: lat/lon 1 a 4 Hz, GS 4 Hz no solo. R03 §Q05: mínimo de **4 Hz** para hold short e pistas (a 30 kt o passo é de cerca de 3,9 m a 4 Hz e 7,7 m a 2 Hz), **e**, em qualquer taxa, detecção por interseção de segmentos entre amostras sucessivas, que independe da taxa; o projeto `mrlm-net` atualiza em cerca de 1 s e R03 o considera grosseiro para hold short.
- **Proposta.** (a) No solo com monitor de táxi ativo: alvo de 4 Hz efetivos (extremo superior da faixa de R01 e mínimo de R03). (b) No ar: 1 Hz. (c) Parado no solo (GS abaixo de um limiar **a definir após medição**) e sem rota de táxi ativa: pode voltar a 1 Hz. (d) A troca solo/ar acontece pela cadência (`SetGroupCadence`), sem recriar a definição, observando que R01 §Q10 aponta custo maior ao trocar período ou definição. (e) A Bridge mede a taxa **efetiva** entregue e a publica; abaixo do alvo por tempo sustentado (**limiar a definir**), gera `SIM_RATE_BELOW_TARGET` e o doc 07 mantém a interseção de segmentos como mecanismo primário.
- **Ressalvas.** `SECOND` entrega no máximo uma vez por segundo, logo não atinge 4 Hz sozinho. Relatos de comunidade (2024–2025, EXPERIMENTAL): `SIM_FRAME` pode cair para cerca de 1 Hz em certas situações e `VISUAL_FRAME` acopla a taxa à taxa de quadros. O mecanismo é escolhido pelos dados do teste T3. Sem números oficiais de custo (R01 §Q10).
- **Situação:** PROPOSTA; submetida ao arquiteto-chefe (pendência P03-01).

#### 3.7.3 Regras de desempenho

1. Menor período suficiente por grupo; só mudança (`CHANGED`) onde couber; `fEpsilon` por variável: **a definir após medição**.
2. Temporização pura por eventos de sistema (`1sec`, `4sec`, `6Hz`), não por `RequestDataOnSimObject` (R01 §Q10).
3. Evitar strings de comprimento variável; strings só nos grupos `GRP_RADIO` (IDENT/TYPE) e `GRP_STATIC`, em tamanho fixo (R01 §Q10, restrições da camada gerenciada).
4. Máximo de 1000 entradas por definição (R01 §Q10); IDs únicos.
5. Para pausar um pedido, usar intervalo muito alto; para alterar uma definição, período `NEVER`, alterar, reativar (R01 §Q10).
6. **Ordem de descarte sob carga** (PROPOSTA): primeiro `GRP_DIAG`, depois `GRP_ENV`, depois reduzir `GRP_FLIGHT`; `GRP_POSITION` e `GRP_RADIO` são os últimos a ceder.
7. Facilities **só sob demanda e em lote, fora de fases críticas**, com cache local (banco) (R01 §Q10). Nada de consulta contínua de dado aeronáutico estático (NFR-036; master prompt 17).
8. Medição obrigatória na Fase 1: custo de CPU e memória do cliente, queda de quadros do simulador (SIM-003) e latência entre a mudança no simulador e o Flight State (NFR-029). Valores de referência de R01: nenhum medido.

### 3.8 DTOs

Todos imutáveis, em `Contracts`. Frequências em Hz inteiros; ângulos em graus; altitudes em pés; velocidades em nós; distâncias em metros (02 §9). O nome e a unidade nativos ficam no mapa de variáveis (3.5 e 3.6).

#### 3.8.1 Disponibilidade e qualidade do dado

Todo campo que vem do simulador tem valor **ou** nulo, mais uma entrada em `dataQuality`. **Nunca valor padrão silencioso** (02 §9).

`dataQuality[campo] = { state, reason? }` com `state` em: `PRESENT`, `ABSENT_IN_SIM`, `NOT_EXTRACTABLE`, `INCOMPLETE` (02 §9). Exemplos de `reason`: `SENTINEL_NON_AIRPORT`, `NOT_LOCATED`, `UNSUPPORTED_BY_AIRCRAFT`, `NOT_YET_READ`.

Relação com os estados de capacidade (3.9): `Supported` permite `PRESENT`; `Unsupported` gera `ABSENT_IN_SIM` com `UNSUPPORTED_BY_AIRCRAFT`; `Unverified` mantém o valor (se lido) com `confidence=Low` nos DTOs que tiverem esse campo (rádios) e marca o campo em `dataQuality` com `reason=UNVERIFIED`.

#### 3.8.2 `AircraftState`

Base: R01 §4, ampliada com os campos que os requisitos SIM-004 a SIM-024 pedem.

```json
{
  "timestampUtc": "ISO-8601 (relógio do aplicativo na recepção)",
  "ageMs": 0,
  "stale": false,
  "simPaused": false,
  "onGround": true,
  "lat": 0.0, "lon": 0.0,
  "altitudeIndicatedFt": 0.0, "altitudeMslFt": 0.0, "altitudeAglFt": 0.0, "groundElevationFt": 0.0,
  "iasKt": 0.0, "tasKt": 0.0, "gsKt": 0.0,
  "headingMagDeg": 0.0, "headingTrueDeg": 0.0,
  "trackMagDeg": 0.0, "trackTrueDeg": 0.0,
  "verticalSpeedFpm": 0.0,
  "pitchDeg": 0.0, "rollDeg": 0.0,
  "controlSurfaces": { "raw": { "aileron": 0, "elevator": 0, "rudder": 0 }, "normalized": null },
  "flapsIndex": 0, "flapsPercent": 0.0, "spoilersHandle": 0.0,
  "gearHandle": 1.0, "gearPositionPct": [100.0], "gearRetractable": true,
  "parkingBrake": true,
  "enginesRunning": [true], "numEngines": 1, "engineType": 0,
  "surfaceType": null,
  "weights": { "totalLb": 0.0, "emptyLb": 0.0, "maxGrossLb": 0.0 },
  "identity": { "title": "", "atcId": "", "atcAirline": "", "atcFlightNumber": "", "atcModel": "", "atcType": "", "atcHeavy": false },
  "environment": { "windKt": 0.0, "windDirTrueDeg": 0.0, "seaLevelPressureMb": 0.0 },
  "dataQuality": { "altitudeAglFt": { "state": "PRESENT" }, "yawDeg": { "state": "ABSENT_IN_SIM", "reason": "NOT_LOCATED" } }
}
```

Regras: (1) valores em `controlSurfaces.raw` até a unidade "Position (−16K a 0)" ser validada (R01 §5); (2) `yawDeg` não existe no DTO enquanto não houver SimVar localizada; (3) `timestampUtc` é o relógio do aplicativo; a hora simulada do jogo não é lida por este documento; (4) um `AircraftState` é composto pelas últimas amostras de cada grupo e é publicado a cada amostra de `GRP_POSITION`, com a idade de cada grupo mais lento em `ageMs` por grupo (campo `groupAgeMs`, omitido no exemplo); (5) a posição relativa a pistas e taxiways **não** faz parte do DTO: é derivada no doc 07 (SIM-023).

#### 3.8.3 `RadioState` (forma; lógica no doc 06)

Base: R01 §4. Um por rádio COM (índice 1 a 3).

| Campo | Tipo | Origem | Notas |
|---|---|---|---|
| `index` | inteiro 1..3 | | |
| `available` | bool nulo | `COM AVAILABLE` | |
| `status` | enum `OK`, `NOT_EXISTS`, `NO_POWER`, `FAILED`, `INVALID` | `COM STATUS` | 0, 1, 2, 3, −1 |
| `activeHz`, `standbyHz` | inteiro nulo | `COM ACTIVE FREQUENCY`, `COM STANDBY FREQUENCY` | Hz inteiros, sem arredondamento de BCD (D03-03) |
| `spacingMode` | `KHZ_25` ou `KHZ_8_33` | `COM SPACING MODE` | |
| `identActive`, `identStandby` | texto nulo | `COM ACTIVE FREQ IDENT`, `COM STANDBY FREQ IDENT` | |
| `typeActive`, `typeStandby` | texto nulo (`ATIS`, `UNI`, `CTAF`, `GND`, `TWR`, `CLR`, `APPR`, `DEP`, `FSS`, `AWS`) | `COM ACTIVE FREQ TYPE`, `COM STANDBY FREQ TYPE` | sem Center; valor fora do enum é preservado como texto bruto |
| `distanceMeters`, `bearingDeg` | número nulo | `COM ACTIVE DISTANCE`, `COM ACTIVE BEARING` | nulo se a estação não é aeroporto (sentinela) |
| `stationLatLonAlt` | objeto nulo | `COM ACTIVE LATLONALT` | nulo se sentinela |
| `receiving` | bool nulo | `COM RECEIVE`, `COM RECEIVE EX1` | e `receiveAll` global |
| `transmitAudioPanel` | bool nulo | `COM TRANSMIT` | |
| `transmitterSelected` | `COM1`, `COM2`, `COM3`, `TEL`, `NONE` nulo | `PILOT TRANSMITTER TYPE` | por aeronave, não por rádio (campo no pacote `RadioSample`) |
| `pilotTransmitting` | bool nulo | `PILOT TRANSMITTING` | |
| `volumePct` | número nulo | `COM VOLUME` | sem índice |
| `source` | `SimVar`, `Lvar`, `Inferred` | R01 §4 | `Lvar` e `Inferred` só com ponte opcional (3.9) |
| `confidence` | `High`, `Low` | R01 §4 | `Low` para 8,33 kHz sem leitura validada e para aeronave com rádio não validado |
| `dataQuality` | como em 3.8.1 | | |

O pacote `RadioSample` do evento `RadioSampleReceived` traz `radios[]`, `transmitterSelected`, `transponder` (código, estado, IDENT, disponível), `timestampUtc` e `rawPauseState`. A relação exata entre `COM TRANSMIT` e `PILOT TRANSMITTER TYPE` **não é interpretada aqui** e fica para validação no simulador (seção 6) e para o doc 06.

#### 3.8.4 `AircraftCapabilities`

Base: R01 §4 e §Q06.

```json
{
  "title": "", "atcType": "", "atcModel": "",
  "engineType": 0, "numEngines": 1,
  "radioCount": 2, "transponderPresent": true,
  "radioValidatedByUserAction": false,
  "capabilities": [ { "capability": "radio.com1", "state": "Unverified", "evidence": "AVAILABLE_TRUE_STATUS_OK" } ],
  "discoveredUtc": "ISO-8601",
  "simBuild": ""
}
```

`state` em `Supported`, `Unsupported`, `Unverified` (R01 §Q06). Chaves iniciais propostas: `position`, `altitudeAgl`, `heading`, `track.gps`, `controlSurfaces`, `flaps`, `spoilers`, `engines`, `gear`, `parkingBrake`, `weights`, `identity`, `callsign`, `flightPlan.gps`, `radio.com1`, `radio.com2`, `radio.com3`, `radio.spacing833`, `radio.statusReadable`, `transponder`, `lvars.profile`.

#### 3.8.5 `CommandRequest` e `CommandResult` (escrita)

| Campo de `CommandRequest` | Tipo | Notas |
|---|---|---|
| `commandId` | texto | uma das chaves do catálogo da seção 3.12 |
| `arguments` | mapa | validado conforme a seção 3.12 |
| `approvalRef` | texto | identificador do registro de aprovação no Action Permission Layer (D03-04); vazio gera `SIM_COMMAND_NOT_ALLOWED` |
| `correlationId` | uuid nulo | liga ao turno (02 §4) |
| `expectedReadback` | objeto | variável e valor esperados para conferência |

`CommandResult`: `status` (`Executed`, `Refused`, `NoEffect`, `Failed`), `code` (`SIM_*` ou nulo), `readback` (valor observado), `observedUtc`. A conferência por leitura do estado segue 02 §7.3; o prazo de conferência é **a definir após medição**.

#### 3.8.6 `FlightPlanInfo`

`source` em `SimVar`, `PLN`, `User`, `Unknown` (02 §5); `origin`, `destination` (texto ICAO, ou nulo com `Unknown`); `waypointCount`, `activeWaypointIndex`, `nextWaypointId`, `prevWaypointId`, `fileName` nulo; `confidence`; `dataQuality`.

### 3.9 Descoberta de capacidades, L:vars e WASM

#### 3.9.1 Descoberta (SIM-026, NFR-021)

Gatilhos: `AircraftLoaded`, primeiro `SimRunning` após conexão ou reconexão, e comparação de `TITLE`/`ATC ID` em `SimStart` e `FlightLoaded`. Procedimento (PROPOSTA, R01 §Q06):

1. Ler `GRP_STATIC` (`TITLE`, `ATC TYPE`, `ATC MODEL`, `NUMBER OF ENGINES`, `ENGINE TYPE`, `IS GEAR RETRACTABLE`, `FLAPS NUM HANDLE POSITIONS`, `COM AVAILABLE:1..3`, `COM STATUS`, `COM SPACING MODE`, `TRANSPONDER AVAILABLE`).
2. Para cada capacidade, atribuir `Supported`, `Unsupported` ou `Unverified` pelas regras: `Unsupported` se a variável de disponibilidade diz que não existe (`COM AVAILABLE` falso ou `COM STATUS` igual a 1) ou o pedido é rejeitado; `Supported` quando a leitura é coerente com a verificação específica da capacidade; `Unverified` nos demais casos. Rádios começam `Unverified`.
3. **Coerência do rádio:** o rádio passa a `Supported` com `radioValidatedByUserAction=true` quando o valor do SimVar muda após o usuário sintonizar no cockpit (R01 §Q06). Sem essa ação, o valor é exposto com `confidence=Low`.
4. O comportamento do SimConnect diante de nome de SimVar desconhecido (exceção específica ou valor zero) **não foi verificado** (R01 §Q06): `ProbeSimVars` deve tratar as duas possibilidades e T9 decide.
5. Publicar `AircraftCapabilitiesDiscovered`. Dados de capacidade `Unsupported` aparecem no Flight State como ausentes, nunca como zero.

#### 3.9.2 L:vars

- **Leitura direta é documentada:** `SimConnect_AddToDataDefinition` aceita `L:NOME`, unidade `number`, tipo FLOAT64 (R01 §Q06; `2020 confirmado`). L:vars são globais e sem prioridade; só FLOAT64.
- **Política proposta:** nenhum L:var é lido na versão inicial, porque nenhum nome de L:var de aeronave de terceiros foi verificado (não inventar). Um **perfil de L:vars** por aeronave (casamento por `TITLE`/`ATC TYPE`; lista de `nome`, `finalidade` como `radio.com1.activeHz`, `unidade=number`, origem do dado: validado pelo usuário) pode ser adicionado depois; o formato é esta estrutura e o armazenamento fica **a definir** (doc 13/Configuration Manager). Leitura apenas: nunca escrever L:var.
- Dado vindo de L:var aparece com `source=Lvar` e `confidence=Low` até validado.

#### 3.9.3 WASM (opcional, desligado)

- **H events:** nenhuma página 2020 lida descreve acesso a H events por SimConnect. Existem módulos WASM: MobiFlight WASM Module (MIT; página declara MSFS 2020) e WASimCommander (GPL/LGPL; 2020 e 2024). Ambos usam client data (`CreateClientData`, `SetClientData`, `RequestClientData`, na API 2020) e exigem o módulo na pasta `Community` (R01 §Q06).
- **Decisão proposta (D03-05):** ponte **desligada por padrão**; se um dia ligada, somente (a) leitura de L:vars e (b) eventos da lista permitida; sem calculadora RPN livre nem H events arbitrários (política: a IA não envia comandos arbitrários). Só entra se a descoberta de capacidades mostrar aeronaves relevantes que dependam de L:vars/H events. O aplicativo **não instala** módulos na instalação do simulador: a instalação é ação do usuário. Risco: erro no WASM pode derrubar o simulador (aviso do autor do WASimCommander). Licença GPL/LGPL em repositório público: análise do proprietário (item de pendência, seção 8). Decisão fora de qualquer fase aprovada; registrada como opção.

### 3.10 Plano de voo (SIM-021, SIM-022)

Fontes, por ordem de preferência proposta (R01 §Q05 e §3.3):

| Ordem | Fonte | O que entrega | Categoria |
|---|---|---|---|
| 1 | SimVars `GPS *` (3.5) | plano ativo do GPS: contagem, índice, ID do próximo e do anterior waypoint, `GPS APPROACH AIRPORT ID`; **sem ICAO de origem/destino** | DOCUMENTADO; confiança média (depende do GPS padrão; FMS próprio de terceiros: não verificado) |
| 2 | Evento `FlightPlanActivated` + arquivo PLN | nome do arquivo (`SIMCONNECT_RECV_EVENT_FILENAME`); ler o PLN dá origem e destino | POSSÍVEL: local e formato do arquivo **não verificados** nem se o nome vem com caminho resolvível |
| 3 | Entrada manual do usuário | origem, destino (UI) | alta; é a contingência honesta |
| 4 | GPSVars `C:fs9gps` (`FlightPlanDepartureAirportIdent` etc.) | origem/destino por RPN | POSSÍVEL **só via WASM** (3.9.3); fora da versão inicial |
| 5 | `Unknown` | nenhuma | origem e destino ficam `Unknown`; nunca inferidos |

Regras: (a) `source` sempre registrado; (b) `GPS APPROACH AIRPORT ID` pode sugerir o aeroporto da aproximação carregada e só entra como `destination` com `confidence=Low` após confirmação (semântica a validar); (c) o aeroporto mais próximo no solo (derivável de Facilities, R01 §Q05 item 4) é informação de **localização** da seção `surface` (doc 07), **não** é origem do plano; (d) o plano de aeronave com FMS próprio pode não existir no GPS padrão: resultado `Unknown` com `dataQuality`. Eventos: `FlightPlanChanged` (publicado pelo Aircraft State Monitor, 02 §5 `flightPlan`).

### 3.11 API de Facilities (usada pela extração)

Consumidor: Simulator Content Extractor (doc 04, estratégia C do ADR-0007) e, de forma pontual, o Airport Facilities Manager (doc 07). A Bridge só expõe as chamadas; a estratégia, a ordem e a proveniência são do doc 04.

#### 3.11.1 Funções (R01 §Q07)

Versão do SDK conforme as notas de versão; **mapeamento SDK para Sim Update não verificado**.

| Função | Observação | Versão SDK 2020 |
|---|---|---|
| `SimConnect_RequestFacilitesList` (grafia da página) | aeroportos do mundo (~40.000) ou cache em raio para waypoint, NDB e VOR | antes da 0.6.1 |
| `SimConnect_SubscribeToFacilities` / `UnsubscribeToFacilities` | a primeira chamada envia a lista completa do cache; depois só acréscimos; remoções não são avisadas | entrada não localizada nas notas lidas |
| `SimConnect_AddToFacilityDefinition` | define os campos; prefixos `OPEN ` e `CLOSE ` | 0.19.3 |
| `SimConnect_RequestFacilityData` | por ICAO (+ região); devolve `RECV_FACILITY_DATA` e `..._END` | 0.19.3 |
| Pedido por ICAO sem região (VOR/NDB/waypoint) com `RECV_FACILITY_MINIMAL_LIST` | | 0.20.1 |
| `SimConnect_RequestFacilityData_EX1` | acrescenta `Type` ('V' 86, 'N' 78, 'W' 87) para desambiguar | 0.20.2 |
| Requisições `FIX_LLA`, `NEXT_LLA` | | 0.20.2 |
| `SimConnect_AddFacilityDataDefinitionFilter`, `ClearAllFacilityDataDefinitionFilters` | filtros | 0.22.0 |
| `SimConnect_RequestJetwayData` | jetway | 0.21.0 / 0.22.0 |
| `SimConnect_RequestFacilitiesList_EX1`, `SubscribeToFacilities_EX1`, `UnsubscribeToFacilities_EX1` | restringem a lista de aeroportos à reality bubble; avisos de entrada/saída | sem versão na página |
| Regiões em listas; `ICAO`/`REGION` separados; dados de PAVEMENT, VASI, APPROACHLIGHTS | | 0.21.0 / 0.23.0 |
| `SimConnect_RequestAllFacilites` | lista todas as facilities de um tipo no mundo | **só 2024**: não usar |

#### 3.11.2 Tipos (2020 confirmado, R01 §Q07)

`SIMCONNECT_FACILITY_DATA_TYPE`: AIRPORT, RUNWAY, START, FREQUENCY, HELIPAD, APPROACH, APPROACH_TRANSITION, APPROACH_LEG, FINAL_APPROACH_LEG, MISSED_APPROACH_LEG, DEPARTURE, ARRIVAL, RUNWAY_TRANSITION, ENROUTE_TRANSITION, TAXI_POINT, TAXI_PARKING, TAXI_PATH, TAXI_NAME, JETWAY, VOR, NDB, WAYPOINT, ROUTE, PAVEMENT, APPROACH_LIGHTS, VASI (26). Valores numéricos **não constam** da página (a ordem implica 0 a 25, não confirmado). Tipos de lista (`SIMCONNECT_FACILITY_LIST_TYPE`): AIRPORT, WAYPOINT, NDB, VOR. **Não existem** tipos de fronteira, setor ou espaço aéreo (R01 §Q08; ADR-0010).

#### 3.11.3 Campos 2020 por tipo (R01 §Q07, R03 §Q01)

Nomes exatamente como na página; unidades conforme a página. Nomes de coluna do banco: R09 §4.3.

| Tipo | Campos | Observações |
|---|---|---|
| AIRPORT | `LATITUDE`, `LONGITUDE` (graus, FLOAT64); `ALTITUDE` (m); `MAGVAR`; `NAME` (CHAR[32]), `NAME64`; `ICAO`, `REGION`; `TOWER_LATITUDE`, `TOWER_LONGITUDE`, `TOWER_ALTITUDE` (unidade não informada); contagens `N_RUNWAYS`, `N_STARTS`, `N_FREQUENCIES`, `N_HELIPADS`, `N_APPROACHES`, `N_DEPARTURES`, `N_ARRIVALS`, `N_TAXI_POINTS`, `N_TAXI_PARKINGS`, `N_TAXI_PATHS`, `N_TAXI_NAMES`, `N_JETWAYS` | sem altitude de transição na página 2020. As contagens `N_*` indicam o total esperado e detectam leitura incompleta (R01 §5) |
| RUNWAY | `LATITUDE`, `LONGITUDE`, `ALTITUDE`; `HEADING`; `LENGTH`, `WIDTH` (m); `PATTERN_ALTITUDE`; `SLOPE`, `TRUE_SLOPE`; `SURFACE` (enum); `PRIMARY_NUMBER`, `SECONDARY_NUMBER`, `PRIMARY_DESIGNATOR`, `SECONDARY_DESIGNATOR` (enum); `PRIMARY_ILS_ICAO`, `PRIMARY_ILS_REGION`, `PRIMARY_ILS_TYPE` e equivalentes `SECONDARY_*`; filhos `THRESHOLD`, `BLASTPAD`, `OVERRUN` (PAVEMENT), `APPROACH_LIGHTS`, `LEFT_VASI`, `RIGHT_VASI` | `LENGTH` exclui blast pad e overrun (R03). Os campos lidos dos filhos de pavimento são `LENGTH`/`WIDTH`/`ENABLE`: **não há coordenada direta de cabeceira**; a posição das cabeceiras é derivada (centro, `HEADING`, `LENGTH`, deslocamento) no doc 07 |
| START | `LATITUDE`, `LONGITUDE`, `ALTITUDE`, `HEADING`, `NUMBER`, `DESIGNATOR`, `TYPE` | |
| FREQUENCY | `TYPE` (enum), `FREQUENCY` (INT32, **Hz**), `NAME` (CHAR[64]) | valores do enum `TYPE` **não lidos**: preservar o código bruto (R09: `type_code` e `type_name` nulo) |
| HELIPAD | posição, `HEADING`, `LENGTH`, `WIDTH`, `SURFACE`, `TYPE` | |
| APPROACH | `TYPE`, `SUFFIX`, `RUNWAY_NUMBER`, `RUNWAY_DESIGNATOR`, `FAF_*`, `MISSED_ALTITUDE` (pés), `HAS_LNAV`, `HAS_LNAVVNAV`, `HAS_LP`, `HAS_LPV`, `N_TRANSITIONS`, `N_FINAL_APPROACH_LEGS`, `N_MISSED_APPROACH_LEGS` | |
| APPROACH_TRANSITION, APPROACH_LEG, FINAL_APPROACH_LEG, MISSED_APPROACH_LEG | `IAF`, `DME_ARC`, `FIX_*`, `ORIGIN_*`, `THETA`, `RHO`, `COURSE`, `ALTITUDE1`, `ALTITUDE2`, `SPEED_LIMIT`, `VERTICAL_ANGLE`, `IS_IAF`, `IS_IF`, `IS_FAF`, `IS_MAP` etc. | alguns cabeçalhos sem tabela própria na página |
| DEPARTURE / ARRIVAL | `NAME` (CHAR[8]), `N_RUNWAY_TRANSITIONS`, `N_ENROUTE_TRANSITIONS`, `N_APPROACH_LEGS` | SID e STAR existem só se os dados do simulador os tiverem (ADR-0015) |
| TAXI_POINT | `TYPE`, `ORIENTATION`, `BIAS_X`, `BIAS_Z` (m) | `TYPE`: 0 NONE, 1 NORMAL, 2 HOLD_SHORT, 4 ILS_HOLD_SHORT, 5 HOLD_SHORT_NO_DRAW, 6 ILS_HOLD_SHORT_NO_DRAW (o valor 3 não consta); `ORIENTATION`: 0 FORWARD, 1 REVERSE (R03 §Q01). Referencial e sinal de `BIAS`: validar (Q-15) |
| TAXI_PARKING | `TYPE`, `TAXI_POINT_TYPE`, `NAME`, `SUFFIX`, `ORIENTATION`; `NUMBER` (UINT32); `HEADING` (graus verdadeiros); `RADIUS`, `BIAS_X`, `BIAS_Z` (m) | valores de `TYPE` (0 a 15) e `NAME` em R03 §Q01; gates correspondem aos tipos `GATE_*` e ao nome `GATE`; semântica no doc 07 |
| TAXI_PATH | `TYPE`, `RUNWAY_NUMBER`, `RUNWAY_DESIGNATOR`, `LEFT_EDGE`, `RIGHT_EDGE` (enum); `*_LIGHTED`, `CENTER_LINE`, `CENTER_LINE_LIGHTED` (flags); `WIDTH` (m); `LEFT_HALF_WIDTH`, `RIGHT_HALF_WIDTH`; `WEIGHT` (UINT32, libras); `START`, `END` (índices 0 a 3999); `NAME_INDEX` (UINT32) | R01 dá `LEFT/RIGHT_HALF_WIDTH` em metros; R03 §Q01 registra que a **unidade não é declarada** na página: tratar como não declarada. `TYPE`: 0 NONE, 1 TAXI, 2 RUNWAY, 3 PARKING, 4 PATH, 5 CLOSED, 6 VEHICLE, 7 ROAD, 8 PAINTEDLINE |
| TAXI_NAME | `NAME` (CHAR[32]) | |
| JETWAY | `PARKING_GATE`, `PARKING_SUFFIX`, `PARKING_SPOT` (índice 0 a 3999) | |
| VOR | `VOR_`/`DME_`/`GS_`/`TACAN_` + `LATITUDE`/`LONGITUDE`/`ALTITUDE`; `IS_NAV`, `IS_DME`, `IS_TACAN`, `HAS_GLIDE_SLOPE`...; `FREQUENCY` (UINT32, unidade não informada); `TYPE`; `NAV_RANGE` (m); `MAGVAR`; `LOCALIZER`, `LOCALIZER_WIDTH`, `GLIDE_SLOPE`; `NAME` (CHAR[64]) | unidade de `FREQUENCY` não informada: não converter até confirmar |
| NDB | `LATITUDE`, `LONGITUDE`, `ALTITUDE`; `FREQUENCY` (UINT32); `TYPE`; `RANGE` (m); `MAGVAR`; `IS_TERMINAL_NDB`; `NAME` | |
| WAYPOINT | `LATITUDE`, `LONGITUDE`, `ALTITUDE`; `TYPE`; `MAGVAR`; `N_ROUTES`; `ICAO`, `REGION`; `IS_TERMINAL_WPT` | |
| ROUTE | `NAME`, `TYPE`, `NEXT_`/`PREV_` + `ICAO`, `REGION`, `TYPE`, `LATITUDE`, `LONGITUDE`, `ALTITUDE` | a página rotula as coordenadas PREV como NEXT (erro editorial) |
| PAVEMENT, APPROACHLIGHTS, VASI | `LENGTH`/`WIDTH`/`ENABLE`; `SYSTEM`, `STROBE_COUNT`, flags, `OFFSET`, `SPACING`, `SLOPE`; `TYPE`, `BIAS_X`/`BIAS_Z`, `SPACING`, `ANGLE` | acrescentados na SDK 0.23.0 |

#### 3.11.4 Somente MSFS 2024 (não consta da página 2020 lida; não usar)

`TRANSITION_ALTITUDE`, `TRANSITION_LEVEL`, `IS_CLOSED`, `COUNTRY`, `CITY_STATE` (AIRPORT); `N_VDGS`, `N_HOLDING_PATTERNS`, estruturas `VDGS` e `HOLDING_PATTERN` (AIRPORT); `AIRLINE` e `N_AIRLINES` (TAXI_PARKING); `EDGE_LIGHTS`, `CENTER_LIGHTS`, `PRIMARY_CLOSED`, `SECONDARY_CLOSED`, `_TAKEOFF`, `_LANDING` (RUNWAY); `RADIUS`, `IS_ATC_REPORTING`, `IS_ESSENTIAL`, `IS_IDF`, `IS_STEPDOWN`, `REQUIRED_NAVIGATION_PERFORMANCE`, `APPROACH_SPEED_DESC` (MISSED_APPROACH_LEG e correlatos); função `SimConnect_RequestAllFacilites`. Consequência: **altitude e nível de transição indisponíveis no simulador 2020 pelo SimConnect** (marcar `ABSENT_IN_SIM`, ADR-0001; regra operacional do aplicativo: ADR-0011, proposta). Ressalva de R01: a comparação 2020 × 2024 foi feita por leitura resumida, "não consta" pode ser omissão do resumo: conferir a página na implementação.

#### 3.11.5 Definições por seção (D03-07) e esquema de resposta

Definições nomeadas, cada uma montada com os campos da tabela 3.11.3 e prefixos `OPEN`/`CLOSE` (a sintaxe exata de definições aninhadas deve ser conferida na página de `AddToFacilityDefinition` na implementação):

| Definição | Conteúdo | Seção do banco (R09 `airport_section_status.section`) |
|---|---|---|
| `FD_AIRPORT_HEADER` | campos de AIRPORT, incluindo `N_*` | `HEADER` |
| `FD_RUNWAYS` | RUNWAY e filhos (THRESHOLD, BLASTPAD, OVERRUN, APPROACH_LIGHTS, VASI) | `RUNWAYS` |
| `FD_STARTS` | START | `STARTS` |
| `FD_FREQUENCIES` | FREQUENCY | `FREQUENCIES` |
| `FD_HELIPADS` | HELIPAD | `HELIPADS` |
| `FD_PROCEDURES` | APPROACH, DEPARTURE, ARRIVAL, transições e pernas | `PROCEDURES` |
| `FD_TAXI` | TAXI_POINT, TAXI_PARKING, TAXI_PATH, TAXI_NAME | `TAXI` |
| `FD_JETWAYS` | JETWAY (e `RequestJetwayData` se necessário) | `JETWAYS` |
| `FD_VOR`, `FD_NDB`, `FD_WAYPOINT`, `FD_ROUTE` | navdata | por tipo |

Motivo: isolar falhas por seção e permitir comparar contagem esperada (`N_*`) com a recebida em cada uma (D03-07; limite de tamanho de definição de facility: não documentado nas páginas lidas). Os nomes de seção acima são propostas alinhadas ao R09; a lista final de seções é do doc 13.

Esquema de resposta (base: R01 §4):

```json
{
  "icao": "", "region": "", "type": "AIRPORT",
  "fields": { },
  "source": "SimConnect",
  "simBuild": "",
  "extractedAtUtc": "ISO-8601",
  "sections": [ { "section": "RUNWAYS", "expected": 0, "received": 0, "state": "PRESENT" } ],
  "completeness": "Complete|Partial|Unavailable"
}
```

`completeness` é derivado: `Complete` se todas as seções estão `PRESENT` ou `ABSENT_IN_SIM`; `Partial` se alguma está `INCOMPLETE`; `Unavailable` se o pedido falhou (`SIM_FACILITY_NOT_FOUND` ou rejeitado). Estado por seção: `received` igual a `expected` e maior que 0 gera `PRESENT`; `expected` igual a 0 gera `ABSENT_IN_SIM`; `received` menor que `expected` gera `INCOMPLETE` (`SIM_FACILITY_RESPONSE_INCOMPLETE`); falha de pedido gera `NOT_EXTRACTABLE`. Nomes de campo idênticos aos de `AddToFacilityDefinition`, para rastreabilidade (R01 §4; R09 usa).

#### 3.11.6 Enumeração e limites

- **Aeroportos:** o mundo todo (cerca de 40.000 itens) por `RequestFacilitiesList`; cada aeroporto é detalhado por `RequestFacilityData`. Risco de lista truncada (cerca de 1.243 itens repetidos, relatos até 2023; Q-14): tratamento no doc 04.
- **Waypoint, NDB, VOR:** só um **cache em raio** em torno da aeronave (mínimo a reality bubble; para VOR/NDB pode passar de 200 milhas, com histerese). Enumerar todo o navdata **exige outra estratégia** (doc 04). Se o cache reflete o cenário de addon ativo **não está documentado**: teste.
- **Cenário de addon:** a documentação 2020 não diz se os dados incluem substituições por addons. POSSÍVEL (hipótese: refletem o que o simulador carregou). Teste obrigatório (Q-14).
- Tempo da extração mundial e volume de pacotes: **não medidos** (R01 §Q07).
- Notas do beta da SU17 citam correção de travamento ao pedir NavData desconhecido (baixa confiança, resumo de busca): só pedir identificadores obtidos de uma lista do próprio simulador.

### 3.12 Comandos: lista permitida e validações

**Política (02 §3 regra 2, ADR-0003, CLAUDE.md):** toda escrita no simulador passa pelo Action Permission Layer (doc 15), com registro, limite de taxa e parada de emergência. A IA seleciona uma ação do motor, e o motor gera o `CommandRequest`; **nunca** texto livre da IA. Lista inicial proposta (R01 §Q09 e §4); a lista definitiva é do doc 15.

| `commandId` | Evento SimConnect | Argumentos | Validação |
|---|---|---|---|
| `COM_SET_ACTIVE` | `COM_RADIO_SET_HZ` | `radioIndex` (1 a 3), `frequencyHz` | faixa e grade (abaixo) |
| `COM_SET_STANDBY` | `COM_STBY_RADIO_SET_HZ` | `radioIndex`, `frequencyHz` | idem |
| `COM_SWAP` | `COM_RADIO_SWAP` (ou `COM1_`/`COM2_`/`COM3_`) | `radioIndex` | rádio existe e `status` igual a `OK` |
| `COM_SELECT_TRANSMITTER` | `PILOT_TRANSMITTER_SET` | `transmitter` (0 COM1, 1 COM2, 2 COM3, 4 nenhum) | valor no conjunto; rádio disponível |
| `XPNDR_SET_CODE` | `XPNDR_SET` | `code` | quatro dígitos, cada um de 0 a 7 (codificação BCD16) |
| `XPNDR_IDENT` | `XPNDR_IDENT_ON` | nenhum | transponder disponível |

**Validações** (R01 §4, PROPOSTA):

1. Frequência COM entre 118,000 e 136,975 MHz e compatível com a grade do modo de espaçamento do rádio (25 kHz ou 8,33 kHz). A regra exata da grade de 8,33 kHz (canais com três decimais) é **a definir na implementação, com testes**; não presumir múltiplo inteiro de 8,33 kHz.
2. Código do transponder com quatro dígitos de 0 a 7.
3. Rejeitar leituras com sentinela (por exemplo `COM ACTIVE DISTANCE` inválido) em vez de tratá-las como valor.
4. Descartar comando e dado se `simPaused` ou fora de `SimRunning` (R01 §4); comando em `Paused` recebe `SIM_COMMAND_NOT_ALLOWED` com motivo `SIM_PAUSED`.
5. A Bridge recusa `commandId` fora deste catálogo e `CommandRequest` sem `approvalRef` (D03-04).
6. Conferir por **leitura** depois do envio (02 §7.3); sem mudança do valor lido dentro do prazo (**a definir após medição**) o resultado é `SIM_COMMAND_NO_EFFECT`. Aeronaves de terceiros podem ignorar eventos padrão (relato); o ATC nativo e o copiloto IA podem desfazer o comando (relatos, R01 §Q09).
7. Ainda não verificados: eventos de entrada (`SimConnect_SetInputEvent`, B-vars; SDK 0.22.0) podem permitir agir em aeronaves modernas. Não fazem parte da lista permitida.

### 3.13 ATC nativo

**Fato (R01 §Q11).** Nenhuma página oficial lida descreve um comando SimConnect para silenciar ou desativar o ATC nativo; as SimVars `ATC *` só refletem o estado dele. INDISPONÍVEL (não localizado). Relatos de usuários (EXPERIMENTAL; um tópico oficial de pedido, sem resposta de funcionário nas páginas lidas): o ATC nativo e o copiloto IA podem mudar COM e transponder sem aviso, e desligar a voz não impede isso.

**Checklist de configuração (PROPOSTA, primeira utilização; todas as medidas EXPERIMENTAIS, não verificadas por teste):**

| Item | Estado inicial | Origem |
|---|---|---|
| Desligar as vozes do ATC | `Unconfirmed` | relato de usuários; silencia só a voz |
| Desligar a comunicação por rádio da IA/copiloto (Assistance Options, Piloting, segundo um guia de terceiros) | `Unconfirmed` | guia de terceiros (R01 §Q11) |
| Fechar a janela do ATC | `Unconfirmed` | relato |

Estado de cada item: `Unconfirmed`, `UserConfirmed` (o usuário diz que fez) ou `ObservedConflict` (o detector viu mudança não comandada depois da confirmação). O produto **assume que o usuário desativou o ATC nativo e verifica** (R01 §5, última nota). Regras: (1) nunca usar `ATC *` como fonte do ATC deste aplicativo; (2) nenhuma afirmação de comportamento sem teste no simulador.

**Detector de mudança não comandada (fonte de dados apenas; detalhe no doc 06).** Ele precisa de: (a) mudanças de `GRP_RADIO` em frequência ativa e espera, transmissor selecionado e transponder; (b) `SimCommandExecuted` e o `expectedReadback` de cada comando do aplicativo, para separar mudança própria; (c) estados `ATC *` de `GRP_DIAG` quando ligado, só como indício; (d) possível observação passiva dos eventos de rádio do simulador para reconhecer ação do usuário. O item (d) é POSSÍVEL, **não descrito em R01** (R01 lista os eventos apenas para envio): a viabilidade de assinar eventos de rádio apenas para observação e o comportamento de hardware ou painéis modernos (que podem não usar esses eventos) ficam para validação. A bridge nunca reverte sozinha: registra e avisa (R01 §Q11, item 2).

### 3.14 Eventos publicados e consumidos

Envelope comum de 02 §4. Nomes em PascalCase, substantivo mais particípio. Nenhum evento é publicado por mais de um módulo. Eventos de **observação do simulador** não se baseiam em versão do Flight State: `stateVersion` vai nulo nesses eventos (pendência P03-03). Todo evento é gravável e reproduzível (base dos testes de cenário, doc 16).

| Evento | Publicador | Consumidores | Payload (resumo) |
|---|---|---|---|
| `SimConnectionStateChanged` | SimConnect Bridge | Aircraft State Monitor, Flight Session Manager, Extractor, UI | `state`, `previousState`, `reason` (`Opened`, `Quit`, `SendError`, `Watchdog`, `Reconnected`, `UserRequested`, `Fault`), `code` nulo, `rawPauseState` nulo |
| `SimulatorVersionDetected` | SimConnect Bridge | Flight Session Manager (`connection`), Extractor | nome do aplicativo, versão e build da aplicação e do SimConnect (oito inteiros mais o nome) |
| `SimSystemEventReceived` | SimConnect Bridge | Aircraft State Monitor, Traffic Monitor, Flight Session Manager | `systemEvent`, `data`, `fileName` nulo |
| `AircraftSampleReceived` | SimConnect Bridge | Aircraft State Monitor | grupo, amostra convertida, `receivedUtc` |
| `RadioSampleReceived` | SimConnect Bridge | Radio Frequency Manager (doc 06), Aircraft State Monitor | `RadioSample` (3.8.3) |
| `SimCommandExecuted` | SimConnect Bridge | Action Permission Layer, Radio Frequency Manager | `CommandResult`, `correlationId` |
| `AircraftStateUpdated` | Aircraft State Monitor | Flight Session Manager, Taxiway Graph Engine (doc 07), UI | `AircraftState` |
| `AircraftCapabilitiesDiscovered` | Aircraft State Monitor | Flight Session Manager, Radio Frequency Manager, UI | `AircraftCapabilities` |
| `AircraftSwitched` | Aircraft State Monitor | Flight Session Manager | `reason` (`AircraftLoaded`, `TitleChanged`), `title` anterior e novo |
| `FlightPlanChanged` | Aircraft State Monitor | Flight Session Manager, ATC Engine | `FlightPlanInfo` |

Os eventos de rádio de domínio (`RadioFrequencyChanged` etc.) são do doc 06.

### 3.15 Objetos de IA (referência ao doc 12)

TRF-020 e ADR-0019: a Bridge deve expor, **somente ao Action Permission Layer**, as funções de AI Objects da API 2020: `SimConnect_AICreateNonATCAircraft`, `SimConnect_AICreateEnrouteATCAircraft`, `SimConnect_AICreateParkedATCAircraft`, `SimConnect_AISetAircraftFlightPlan`, `SimConnect_AIReleaseControl`, `SimConnect_AIRemoveObject` (R01 §5, nota R07; constam da API 2020). A escolha do mecanismo é de ADR-0019 (injeção por `AICreateNonATCAircraft` com posição escrita pelo aplicativo; waypoints como alternativa experimental; validar no simulador). Observações de R01: as notas 0.20.1 dizem que `AISetAircraftFlightPlan` e `AICreateEnrouteATCAircraft` "agora usam a pasta de trabalho"; as variáveis `AI TRAFFIC *` são legado. Leitura de tráfego nativo (`RequestDataOnSimObjectType`, `ObjectAdded/ObjectRemoved`): doc 12. Detalhes ficam no doc 12; aqui só o limite de responsabilidade.

### 3.16 Códigos de erro `SIM_`

Convertidos de R01 §4 ao formato de 02 §8.

| Código | Situação | Gravidade | Ação |
|---|---|---|---|
| `SIM_NOT_RUNNING` | simulador fechado (`Open` devolve `E_FAIL`) | informativa | permanece em `Disconnected`, tenta de novo |
| `SIM_OPEN_FAILED` | `Open` falhou por outro motivo (inclui `E_INVALIDARG`) | erro | `Faulted` se for de configuração |
| `SIM_VERSION_MISMATCH` | cliente mais novo que o servidor (`SIMCONNECT_EXCEPTION_VERSION_MISMATCH`) | falha | `Faulted` |
| `SIM_EDITION_MISMATCH` | `RECV_OPEN` identifica MSFS 2024 (NFR-042) | falha | `Faulted`; não coletar dados |
| `SIM_CLIENT_NOT_VIABLE` | o cliente não carrega ou não abre (por exemplo `BadImageFormatException`) | falha | `Faulted` |
| `SIM_CONNECTION_LOST` | `QUIT`, `STATUS_REMOTE_DISCONNECT`, erro de envio, vigia | erro | reconectar |
| `SIM_REQUEST_REJECTED` | exceção `SIMCONNECT_EXCEPTION_*` genérica; o identificador bruto é preservado (a página de exceções não foi lida, R01 §6) | erro | registrar |
| `SIM_UNKNOWN_VARIABLE` | SimVar desconhecida | aviso | capacidade `Unsupported` |
| `SIM_COMMAND_NOT_ALLOWED` | fora do catálogo, sem `approvalRef`, ou estado inválido | recusa | sem execução |
| `SIM_COMMAND_INVALID_ARGUMENT` | argumento fora da validação | recusa | sem execução |
| `SIM_COMMAND_NO_EFFECT` | leitura não confirmou a mudança no prazo | aviso | informar o motor |
| `SIM_FACILITY_NOT_FOUND` | ICAO/região sem resposta | aviso | seção `NOT_EXTRACTABLE` ou `ABSENT_IN_SIM` conforme o caso |
| `SIM_FACILITY_RESPONSE_INCOMPLETE` | recebido menor que `N_*` esperado | aviso | seção `INCOMPLETE` |
| `SIM_RATE_BELOW_TARGET` | taxa efetiva de `GRP_POSITION` abaixo do alvo (D03-01) | aviso | publicar; manter interseção de segmentos |
| `SIM_RADIO_VALUE_INVALID` | frequência fora de faixa ou sentinela em campo que não admite | aviso | campo nulo com `dataQuality` |
| `SIM_WASM_UNAVAILABLE` | ponte opcional ligada, mas o módulo não responde | aviso | operar sem a ponte |

## 4. Diagramas

### 4.1 Integração SimConnect

```mermaid
flowchart LR
    subgraph SIM["MSFS 2020"]
        SV[("SimVars")]
        EV[("Eventos de sistema e de entrada")]
        FC[("Facilities")]
        AI[("AI Objects")]
    end
    subgraph BR["SimConnect Bridge"]
        DSP["Despacho unico<br/>janela oculta + fila"]
        GRP["Grupos de assinatura<br/>POSITION FLIGHT RADIO CONFIG<br/>FLIGHTPLAN ENV STATIC DIAG"]
        CMD["Executor de comandos<br/>catalogo fixo"]
        FAC["Cliente de Facilities"]
        CON["Reconexao e vigia"]
    end
    ASM["Aircraft State Monitor"]
    RFM["Radio Frequency Manager - doc 06"]
    EXT["Simulator Content Extractor - doc 04"]
    APL["Action Permission Layer - doc 15"]
    ATI["AI Traffic Injector - doc 12"]
    FSM["Flight Session Manager<br/>Flight State"]
    BUS(["Event Bus"])
    SV --> GRP
    EV --> CON
    EV --> GRP
    FC --> FAC
    DSP --- GRP
    DSP --- CON
    DSP --- CMD
    DSP --- FAC
    GRP --> BUS
    CON --> BUS
    BUS --> ASM
    BUS --> RFM
    ASM --> BUS
    BUS --> FSM
    EXT -->|"RequestFacilitiesList e RequestFacilityData"| FAC
    FAC --> EXT
    ATI -->|"proposta de acao"| APL
    RFM -->|"proposta de acao"| APL
    APL -->|"Execute e AiObjectOperation"| CMD
    CMD --> EV
    CMD --> AI
```

### 4.2 Estados de conexão

```mermaid
stateDiagram-v2
    [*] --> Disconnected
    Disconnected --> Connecting: Connect ou temporizador
    Connecting --> Connected: S_OK e RECV_OPEN
    Connecting --> Disconnected: E_FAIL simulador fechado
    Connecting --> Faulted: E_INVALIDARG ou cliente inviavel
    Connected --> SimLoading: Sim igual a 0
    Connected --> SimRunning: Sim igual a 1
    SimLoading --> SimRunning: SimStart
    SimRunning --> SimLoading: SimStop
    SimRunning --> Paused: Pause_EX1 diferente de 0
    Paused --> SimRunning: Pause_EX1 igual a 0
    Connected --> Disconnected: QUIT ou erro de envio
    SimLoading --> Disconnected: QUIT ou erro de envio
    SimRunning --> Disconnected: QUIT, erro de envio ou vigia
    Paused --> Disconnected: QUIT ou erro de envio
    Connected --> Faulted: versao ou edicao incompativel
    Faulted --> Connecting: Connect explicito
    Disconnected --> Disconnected: Disconnect pedido sem reabrir
```

### 4.3 Descoberta de capacidades

```mermaid
flowchart TD
    A["Gatilho: AircraftLoaded, primeiro SimRunning ou titulo mudou"] --> B["Ler GRP_STATIC"]
    B --> C{"SimVar rejeitada ou rádio inexistente?"}
    C -- sim --> D["Capacidade Unsupported<br/>campo ABSENT_IN_SIM"]
    C -- nao --> E["Capacidade Unverified"]
    E --> F{"Valor mudou apos o usuário sintonizar?"}
    F -- sim --> G["Supported e radioValidatedByUserAction"]
    F -- nao --> H["Continua Unverified<br/>confidence Low"]
    D --> I["Publicar AircraftCapabilitiesDiscovered"]
    G --> I
    H --> I
```

## 5. Critérios de aceitação

Tipos de teste conforme `REQUIREMENTS_TRACEABILITY.md`: I integração com dublês, M manual no simulador, U unitário, R revisão documental.

| Funcionalidade | Critério (observável) | Requisitos |
|---|---|---|
| Conexão persistente e out-of-process | Conexão estabelecida pelo SimConnect em .NET 10 x64 a partir de processo externo; permanece ativa em sessão de referência sem quedas atribuíveis ao aplicativo (limiar a definir na Fase 0/1); escolha do cliente registrada em emenda ao ADR-0014 | SIM-001, SIM-002, NFR-003 |
| Perda, reinício e troca | Com dublê ou simulador fechado: indica a perda, suspende dependentes, reconecta e refaz definições e capacidades; troca de aeronave redescobre capacidades; reinício do simulador segue a regra do doc 05 | NFR-014, NFR-021, NFR-022 |
| Desempenho e latência | Taxa efetiva de posição medida e publicada; queda de quadros do simulador com o aplicativo conectado abaixo do limite a definir; latência mudança no simulador para Flight State abaixo do limite a definir | SIM-003, NFR-029, NFR-036, D03-01 |
| Leitura da aeronave | Para cada item das SimVars da seção 3.5, o valor lido coincide com o do simulador ou dublê (tolerância a definir na Fase 0); ausente aparece como indisponível, nunca como zero | FR-002, SIM-004 a SIM-020, SIM-024 |
| Pitch, roll e yaw | Pitch e roll coincidem; **yaw aparece como indisponível** enquanto nenhuma SimVar for localizada | SIM-013 |
| Superfícies de controle | Posição bruta lida e rotulada como não normalizada até validação | SIM-014 |
| Plano, origem e destino | Com plano carregado, os pontos lidos coincidem; origem/destino coincidem quando a fonte os fornece; senão `Unknown` | SIM-021, SIM-022 |
| Posição relativa | O doc 03 fornece lat/lon/heading e Facilities; a pista ou taxiway mais próxima é calculada no doc 07 em aeroporto sintético | SIM-023 |
| Estado dos rádios | Estado (ligado, desligado, falha) por `COM STATUS`/`COM AVAILABLE` coincide com o do simulador ou dublê | SIM-025 |
| Descoberta de capacidades | Com dois dublês de aeronave que fornecem dados diferentes, o sistema registra conjuntos de capacidades distintos e marca os ausentes | SIM-026 |
| Leitura de rádios COM | Para COM1 e COM2, as frequências, identidade, tipo, distância, proa, recepção, transmissão e seleção de transmissor lidos coincidem com o cockpit em teste manual; trocar a frequência ou o transmissor no cockpit reflete no sistema | FR-004, SIM-027 a SIM-036 |
| Tabela de rádio | A seção 3.6 indica versão e fonte de cada item usado; os itens usados são lidos em teste | SIM-037 |
| Detecção de troca no cockpit | Troca feita no cockpit é detectada em tempo inferior ao limite a definir na Fase 1 (T4) | SIM-038 |
| Facilities | Consulta de aeroporto conhecido retorna os dados do cenário carregado: aeroporto, pistas, cabeceiras (por pistas e geometria), frequências, pontos de espera e hold short (`TAXI_POINT.TYPE`), TAXI_POINT, TAXI_PATH, TAXI_NAME, TAXI_PARKING, gates, aproximações e procedimentos existentes; nenhum procedimento ausente é listado | SIM-040 a SIM-052 |
| Demais tipos | A seção 3.11 lista os demais tipos consultados (VOR, NDB, WAYPOINT, ROUTE, PAVEMENT, APPROACHLIGHTS, VASI, JETWAY, HELIPAD) com versão e fonte, e cada um é lido em teste | SIM-053 |
| Compatibilidade 2020 | Toda SimVar, evento ou função usada tem a compatibilidade 2020 registrada com fonte; item `só 2024` não é usado | NFR-042 |
| Comandos | Só os `commandId` do catálogo executam; recusa de qualquer outro; conferência por leitura; `approvalRef` obrigatório | D03-04 (apoia SEC e 02 §3 regra 2) |
| Objetos de IA | Funções de AI Objects expostas só ao Action Permission Layer; mecanismo escolhido registrado em ADR-0019 com comportamento verificado no MSFS 2020 | TRF-020 |

## 6. Itens a validar no simulador real

| Item | Fase |
|---|---|
| Teste de viabilidade do cliente SimConnect (3.4), incluindo `RECV_OPEN` real e mapeamento build para Sim Update | 1 |
| Taxa efetiva por mecanismo (3.7.2), 4 Hz no solo, comportamento de `SIM_FRAME` e `VISUAL_FRAME` | 1 |
| Unidade de leitura de frequência (Hz × BCD16) e 8,33 kHz | 1 |
| `COM TRANSMIT` × `PILOT TRANSMITTER TYPE`; semântica de `COM RECEIVE`, `COM RECEIVE ALL` | 1 (doc 06 usa) |
| Mudança de frequência/transponder feita pelo ATC nativo; efeito das opções do jogo; observação passiva de eventos | 1 |
| Comportamento com SimVar desconhecida (exceção ou zero) e página de exceções | 1 |
| Rádios e eventos em aeronaves de terceiros (PMDG, Fenix, FlyByWire etc.), 8,33 kHz | 1 e 3 |
| Leitura do plano de voo em aeronave com FMS próprio; local e formato do PLN; semântica de `GPS APPROACH AIRPORT ID` | 1 |
| `SimConnect_RequestSystemState`: estados retornados; `AircraftLoaded` com mesmo .AIR | 1 |
| Existência de SimVar de yaw; `AIRCRAFT AGL`; `KOHLSMAN SETTING`; tipo de `GEAR HANDLE POSITION`; unidade das superfícies de controle | 1 |
| Valores numéricos das enumerações de Facilities (`FREQUENCY.TYPE`, `SURFACE`, `TAXI_PATH` TYPE e bordas) e dos tipos de facility | 2 |
| Facilities: lista mundial, `RequestFacilityData` fora da área carregada, reflexo de addon ativo, tempo e volume (Q-14); referencial de `BIAS_X`/`BIAS_Z` e índices `START`/`END` (Q-15) | 1 e 2 |
| Conexão com simulador e app em níveis de privilégio diferentes (UIPI) | 1 |
| Medição de CPU, memória, queda de quadros e latência (SIM-003, NFR-029) | 1 |

## 7. Riscos e incertezas herdados

| ID | Risco | Categoria | Fonte |
|---|---|---|---|
| RI03-1 | DLL gerenciada oficial sem suporte documentado a .NET moderno; `BadImageFormatException` por bitness | DOCUMENTADO (limites) / POSSÍVEL (.NET 10) | R01 §Q01 |
| RI03-2 | SimConnect.NET é beta (API pode mudar), alvos .NET 8/9, projeto pequeno | COMPROVADO (existência) / sem prova de uso prolongado | R01 §Q01 |
| RI03-3 | ATC nativo e copiloto IA reescrevem rádio/transponder; sem chave de API para desativar | INDISPONÍVEL (API) / EXPERIMENTAL (opções) | R01 §Q11 |
| RI03-4 | Aeronaves de terceiros podem não refletir o rádio nos SimVars padrão ou ignorar eventos | EXPERIMENTAL (relatos) | R01 §Q04, §Q09 |
| RI03-5 | Terceiro decimal de 8,33 kHz perdido em BCD16 e eventos de escrita | EXPERIMENTAL | R01 §Q04 |
| RI03-6 | `COM ACTIVE FREQ TYPE` sem Center; distância e proa só valem para aeroporto | DOCUMENTADO | R01 §1 item 4 |
| RI03-7 | Facilities: lista mundial truncada, resposta fora da área carregada, reflexo de addon, navdata só por cache em raio | DOCUMENTADO (limite) / POSSÍVEL | R01 §Q07, R02 §1 item 3 |
| RI03-8 | Sem fronteiras ou setores no SimConnect | INDISPONÍVEL | R01 §Q08, ADR-0010 |
| RI03-9 | Plano de voo: sem origem/destino em SimVar comum; FMS de terceiros não verificado | DOCUMENTADO / POSSÍVEL | R01 §Q05 |
| RI03-10 | WASM de terceiros pode derrubar o simulador; licença GPL/LGPL em repositório público | COMPROVADO (WASM existe) / risco de licença | R01 §Q06 |
| RI03-11 | Mapeamento SDK para Sim Update não encontrado; SU17 em beta (lançamento não confirmado); notas do beta lidas só por resumo (baixa confiança) | DOCUMENTADO / baixa confiança | R01 §1 item 11 |
| RI03-12 | Cliente SimConnect não é thread-safe | DOCUMENTADO | R01 §Q01 |
| RI03-13 | Páginas inacessíveis ou lidas só por resumo (certificado das discussões do devsupport; exceções; entrada de eventos) | limite das fontes | R01 §6 |
| RI03-14 | EULA do SDK (cláusula 1.7, "AI or machine learning"; R-09) e licença do jogo (R-10) sem parecer | aberto, decisão do proprietário | `RISKS_AND_OPEN_QUESTIONS.md` |

## 8. Pendências para o arquiteto-chefe

Nenhuma contradição com 02 ou com ADRs aprovadas foi encontrada. Itens a decidir ou confirmar:

| ID | Pendência |
|---|---|
| P03-01 | **Taxa de posição (D03-01):** aprovar 4 Hz no solo / 1 Hz no ar como valor inicial e o uso de `SIM_RATE_BELOW_TARGET`; o mecanismo (frame com `interval` ou pulso `6Hz`) só se fecha com T3. |
| P03-02 | **R01 §4 listava `GetCapabilities()` em `ISimConnectBridge`.** Este documento a troca por `ProbeSimVars` e mantém `AircraftCapabilities` no Aircraft State Monitor (02 §2 linha 2). Confirmar. |
| P03-03 | **Envelope (02 §4):** o valor de `stateVersion` em eventos de observação do simulador (Bridge, Monitor) não é definido. Proposta: nulo. Confirmar ou definir outra regra. |
| P03-04 | **Interface de escrita:** `Execute` e `AiObjectOperation` no mesmo `ISimConnectBridge` (R01 §4) × interface separada de escrita visível só ao Action Permission Layer. Hoje a regra 2 de 02 §3 é verificada por teste de dependências na CI (doc 16); uma interface separada facilitaria. Decisão do arquiteto-chefe e do doc 15. |
| P03-05 | **Unidade de massa** não consta de 02 §9 (os pesos ficam em libras, como no SimConnect). Propor acréscimo a 02 §9 ou manter. |
| P03-06 | **Defesa em profundidade (D03-04):** `approvalRef` e catálogo fixo na Bridge; alinhar com o doc 15 (C7). |
| P03-07 | **Nomes de eventos** `RadioSampleReceived`, `SimCommandExecuted` e `SimSystemEventReceived` precisam ser alinhados com o doc 06 (C1), que publica os eventos de rádio de domínio. |
| P03-08 | **Seções de aeroporto** (`HEADER`, `RUNWAYS`, `STARTS`, `FREQUENCIES`, `HELIPADS`, `PROCEDURES`, `TAXI`, `JETWAYS`): lista de seções do banco é do doc 13; alinhar. |
| P03-09 | **Perfis de L:vars:** armazenamento a definir (doc 13/Configuration Manager); ponte WASM e licença GPL/LGPL ficam como opção sem decisão do proprietário. |
| P03-10 | **Estado `Paused` na lista de estados de conexão** vem de R01 §4; ele mistura estado de conexão e estado do simulador. Mantido por fidelidade a R01; avaliar separar em campo próprio do Flight State `connection`. |

## 9. Cobertura dos requisitos

Legenda: **C** coberto neste documento; **P** parcial (limite indicado); **Q** coberto, condicionado a teste no simulador.

| ID | Status | Onde |
|---|---|---|
| FR-002 | C | 3.5, 3.7, 3.8.2 |
| FR-004 | Q | 3.6, 3.8.3 (lógica no doc 06) |
| NFR-003 | C | 3.1, 3.4 (ADR-0014) |
| NFR-014 | Q | 3.2 |
| NFR-021 | Q | 3.2.3, 3.9.1 |
| NFR-022 | Q | 3.2.3 |
| NFR-029 | Q | 3.7.3 (limiar a definir após medição) |
| NFR-036 | C | 3.7.1, 3.7.3, 3.11.6 |
| NFR-042 | C | 3.5, 3.6, 3.11.4 |
| SIM-001, SIM-002 | Q | 3.1, 3.2, 3.4 |
| SIM-003 | Q | 3.7.3 (limiar a definir) |
| SIM-004 a SIM-012 | C | 3.5, 3.8.2 |
| SIM-013 | P | pitch e roll cobertos; yaw sem SimVar localizada (indisponível) |
| SIM-014 | P | leitura bruta; normalização a validar |
| SIM-015 a SIM-022 | C | 3.5, 3.10 (SIM-021 e SIM-022 dependem da fonte disponível; `Unknown` quando não houver) |
| SIM-023 | P | dados de entrada (lat/lon, heading, Facilities) aqui; cálculo no doc 07 |
| SIM-024 | C | 3.5 |
| SIM-025 | Q | 3.6, 3.8.3 |
| SIM-026 | Q | 3.9 |
| SIM-027 a SIM-037 | Q | 3.6, 3.8.3 (lógica no doc 06) |
| SIM-038 | Q | 3.7.1, 3.13 (limiar a definir na Fase 1) |
| SIM-040 a SIM-052 | Q | 3.11 (uso e estratégia no doc 04; modelo de aeroporto no doc 07) |
| SIM-053 | C | 3.11.3 |
| TRF-020 | P | 3.15 (funções expostas; escolha do mecanismo em ADR-0019 e doc 12) |

Requisitos desta lista sem cobertura: nenhum. Parciais e condicionados estão marcados.

### 8.1 Resolução do arquiteto-chefe (2026-12-10)

- P03-01, P03-02: aceitos como propostos (taxa a confirmar no teste T3).
- P03-03: eventos de observação levam `stateVersion: null` (02 §4, emenda).
- P03-04, P03-06: escrita em interface separada `ISimConnectCommandSink`, injetada só no Action Permission Layer, com `approvalRef` obrigatório e catálogo fixo (02 §3 regra 2, emenda). Este documento deve ser lido com `Execute`/`AiObjectOperation` pertencendo a essa interface.
- P03-05: massas em libras (02 §9, emenda).
- P03-07, P03-08, P03-09: repassados aos pacotes C1 (doc 06) e C6 (doc 13) para alinhamento.
- P03-10: estado de execução do simulador separado do estado de conexão na seção `connection` do Flight State (02 §5, emenda).
