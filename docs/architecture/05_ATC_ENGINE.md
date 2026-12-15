# 05 — ATC Engine

## 1. Cabeçalho

- **Estado:** v1 (consolidação C1, 2026-12-10). Documento técnico sem código de aplicação; pseudocódigo, esquemas JSON e DTOs são ilustrativos. Os contratos comuns de `02_SYSTEM_ARCHITECTURE.md` (catálogo de módulos, camadas, envelope de eventos, Flight State, prefixos de erro, unidades) **não são alterados** aqui; o que parece pedir mudança está na seção 19.
- **Módulos donos:** ATC Engine e Phraseology Renderer (02 §2, linhas 5 e 6) e a parte do Flight Session Manager que orquestra a sessão de voo e o turno de comunicação (02 §2 linha 23, em coordenação com 02 §7.2). Radio Frequency Manager e ATC Station Resolver ficam no doc 06.
- **Fontes:** `docs/research/R04_ATC_ARCHITECTURE.md` (principal; citado como "R04 §2 Q04"), R01 §Q02, §Q03, §Q04, §Q07, §Q08, §Q11; R03 §4 (eventos do monitor de táxi); R07 §Q08 e §4 (tráfego); R10 §1 e §Q07 (situações excepcionais); `03_SIMCONNECT_INTEGRATION.md` (eventos da Bridge e do Aircraft State Monitor); `04_SIMULATOR_DATA_EXTRACTION.md` (marca `TERCEIROS_NO_SIMULADOR`); ADR-0001, 0003, 0004, 0009 (com a emenda de 2026-12-09), 0010, 0011 (proposta), 0012, 0013, 0015, 0016, 0018, 0019; master prompt §3.3, §4, §7.1–7.3, §11 e §13.
- **Convenções.** Categorias de R01/R04 preservadas: `DOCUMENTADO`, `COMPROVADO`, `POSSÍVEL`, `EXPERIMENTAL`, `INDISPONÍVEL`, `ASSINATURA`; `PROPOSTA` = desenho deste documento ou do relatório citado, a validar. Todo número que não vem de documentação oficial aparece como **"valor inicial proposto (fonte), a calibrar"**; limiar sem nenhuma fonte aparece como **"a definir após medição"**. Nomes de eventos e interfaces de outros documentos ainda não escritos (07, 08, 10, 12, 13, 14, 15) são **provisórios** e estão marcados assim.
- **Requisitos cobertos (125; status por ID na seção 16):**
  - FR-003, FR-006, FR-007;
  - NFR-005, NFR-007, NFR-008, NFR-010, NFR-012, NFR-020, NFR-023, NFR-024;
  - SIM-052; DATA-038;
  - ATC-008 a ATC-074 e ATC-076 a ATC-115;
  - AI-009, AI-010, AI-011; TAXI-015; TRF-003.
  - Compartilhados com o doc 06: ATC-015, ATC-033, ATC-039, ATC-047, ATC-057, ATC-059, ATC-062, ATC-069 a ATC-073, ATC-076, ATC-113.
- **Também citados (dono principal em outro documento):** NFR-014 a NFR-018, NFR-021, NFR-022, NFR-025, NFR-026 (situações excepcionais: doc 15 e donos dos módulos); AI-001, AI-008, AI-013, AI-014, AI-079 a AI-082 (ATC Agent e Transmission Validator: doc 08); PM-019 a PM-022 (docs 08 e 06).

### 1.1 Origem de cada valor

Todo valor crítico de uma transmissão (frequência, pista, altitude/nível, rumo, velocidade, squawk, QNH, via de táxi, procedimento, limite de autorização, letra do ATIS) é calculado pelo motor (ADR-0009 item 1). A IA nunca fornece valor crítico (AI-013). Cada slot declara a fonte:

| Fonte do slot | Significado | Rótulo exibido e registrado (02 §9) |
|---|---|---|
| `SIM` | Registro do banco operacional `sim_ops.db` (ADR-0018) ou SimVar lida ao vivo | `SIMULATOR` (com a marca `TERCEIROS_NO_SIMULADOR` quando o registro a tiver: 02 §9, doc 04) |
| `APP` | Regra do aplicativo: parâmetro P1 ou P2 (seção 1.2) aplicado a dados `SIM` | `APP_RULE` |
| `PIL` | Valor dito pelo piloto ou pelo PM, extraído **deterministicamente** da transcrição e aceito por regra; ou plano de voo/configuração informados pelo usuário | `USER` |
| `EST` | Valor que o próprio motor já emitiu e está no Flight State (ex.: squawk atribuído, letra do ATIS) | herda o rótulo da origem primeira |
| `EXT` | Tráfego externo (ADR-0019), só em informação de tráfego | `EXTERNAL` |

Plano de voo lido do simulador (`flightPlan.source` = `SimVar` ou `PLN`, doc 03 §3.10) é `SIM`; plano digitado pelo usuário (`User`) é `PIL`. `Unknown` = sem plano: nenhuma ação que dependa dele fica disponível.

### 1.2 Parâmetros do motor (P1) e parâmetros regionais (P2)

- **P1 — parâmetros do motor:** zonas lógicas, temporizadores, tolerâncias, histereses, número de tentativas, regras de escolha de pista e de vetoração. São **regras do aplicativo** (ADR-0010 item 2, aprovado; R04 §2 Q02, Q04, Q08), sempre rotuladas `APP_RULE`, nunca apresentadas como dado do cenário. Valores-padrão versionados com o aplicativo; ajustes do usuário em `user_data.db` (ADR-0018).
- **P2 — parâmetros regionais** (ADR-0011, **proposta — decisão do proprietário**): altitude/nível de transição, mínimos de separação, códigos SSR reservados por região, regra de níveis de cruzeiro e limites regulamentares de velocidade. Ficam no perfil regional em `user_data.db` (ADR-0018), nunca no banco operacional.

O documento funciona nos dois desfechos do ADR-0011:

| Item | ADR-0011 aceito (opção b) | ADR-0011 recusado (opção a: sempre indisponível) |
|---|---|---|
| Altitude/nível de transição | Valor do perfil (`APP_RULE`), p.ex. FAA 18.000 ft / FL180 como regra regulatória (R04 §2 Q08); valor por aeródromo só se o usuário o informar (`USER`) | `INDISPONÍVEL`: omitido das transmissões e do ATIS; valores verticais falados sempre como altitude em pés, com alerta `ATC_PROFILE_PARAMETER_MISSING` registrado; valor por aeródromo informado pelo usuário (`USER`) continua aceito |
| Mínimos de separação | Valores do perfil: terminal 3 NM / 1.000 ft; rota 5 NM / 1.000 ft (RVSM) ou 2.000 ft — valor inicial proposto (R04 §2 Q08), a calibrar | Sem mínimos numéricos: só a regra binária "pista ocupada = nenhuma autorização de pouso ou decolagem" e informação de tráfego; sequenciamento e separação em rota ficam **parciais** (ATC-030, ATC-046, ATC-055, ATC-114) |
| Códigos SSR | Pool do perfil sem os códigos especiais (7500/7600/7700; 1200/2000/2200/7000 conforme o perfil — R04 §2 Q08) | Pool que exclui apenas 7500, 7600 e 7700, porque o próprio motor os lê como emergência (seção 6.10); reservas regionais não aplicadas |
| Níveis de cruzeiro e velocidade regulamentar | Regra do perfil | Não aplicadas: aceita o nível do plano ou o pedido do piloto em passos de 1.000 ft (P1, valor inicial proposto, a calibrar) |
| Perfil de fraseologia (ICAO-EN, FAA-EN, DECEA-PT) | Igual nos dois casos: é decisão do ADR-0009 (aprovado) e requisito ATC-082; a unidade do altímetro segue o perfil de fraseologia | Igual |

## 2. Módulos donos

Formato da seção 18 do master prompt. Todos dependem só de `Contracts` e da infraestrutura (02 §3 regra 1).

### 2.1 ATC Engine

- **Responsabilidade.** Máquina de estados das fases do voo (seção 3) e dos controladores (seção 4); função que decide o controlador responsável (ATC-062 a ATC-071); catálogo de ações e suas pré-condições (seção 6); cálculo de **todos** os valores críticos (seção 7); handoff; avaliação de cotejamento (seção 9); conteúdo do ATIS (seção 12); uso do tráfego observado (seção 13); reação às situações excepcionais (seção 14). É uma **função determinística** de (instantâneo do Flight State, entrada) → decisão: as mesmas entradas produzem a mesma decisão (ATC-103). Não guarda estado próprio fora do Flight State.
- **Entradas.** Sempre um instantâneo imutável do Flight State mais uma destas: (a) evento já aplicado pelo Flight Session Manager; (b) transmissão do piloto ou do PM (`PilotTransmission`, seção 15.3); (c) ação escolhida e texto validado (`ActionSelection`); (d) temporizador vencido (`EngineTimerElapsed`). Consultas síncronas de leitura: `IStationDirectory` e `IAirspaceZoneProvider` (doc 06); modelo do aeroporto (pistas, procedimentos, estacionamentos, `MAGVAR`, `PATTERN_ALTITUDE`, FAF) e roteador de táxi `ITaxiRouter` (doc 07; R03 §4; nome do modelo provisório: `IAirportModel`); `IPhraseologyRenderer` (seção 2.2).
- **Saídas.** `TurnPlan` (ações permitidas com valores e gabaritos), `EngineDecision` (`stateDelta`, transmissões planejadas, eventos, temporizadores, alertas), `ActionSpec[]` (seção 15).
- **Dependências.** Só interfaces de `Contracts`. Não lê `ext_optional.db` nem o Optional Charts Manager (02 §3 regra 4, §6). Não recebe `ISimConnectBridge` nem `ISimConnectCommandSink` (02 §3 regra 2): quando um valor do motor precisa ir ao cockpit (p.ex. sintonizar a frequência do handoff), o motor só o deixa no Flight State, e é o PM que propõe o `CommandRequest` com esse valor ao Action Permission Layer (doc 08 §3.7; doc 15 §3.1 e P15-02). O motor não pede comandos de cockpit.
- **Interfaces.** `IAtcEngine` (seção 15.1).
- **Eventos publicados.** Seção 15.6. O motor não escreve no barramento: os eventos saem dentro de `EngineDecision.events` e o Flight Session Manager os despacha **depois** de aplicar o `stateDelta`, com `source = "ATC Engine"` e `stateVersion` = versão em que o motor se baseou (02 §4). Assim cada evento tem um único publicador lógico e nunca chega antes do estado que o explica (pendência P05-02).
- **Eventos consumidos.** Todos os eventos que o Flight Session Manager aplica e que mudam a situação operacional (seção 15.7).
- **Dados usados.** Flight State (`aircraft`, `radios`, `surface`, `flightPlan`, `phase`, `atc`, `taxi`, `traffic`, `database`); dados do banco operacional pelas interfaces dos docs 06 e 07; P1 e P2 pelo Configuration Manager.
- **Tratamento de falhas.** Pré-condição falsa: a ação sai do plano com o código (`ATC_PRECONDITION_FAILED`). Valor crítico ausente no simulador: a ação fica indisponível (`ATC_SLOT_UNAVAILABLE`), nunca preenchida por outra fonte (DATA-038). Exceção interna: `ATC_ENGINE_FAULT`; o Flight Session Manager mantém o estado anterior, não transmite e avisa (seção 14). Estado incoerente com a telemetria: `DesyncDetected` e modo degradado (seção 14, item 11).

### 2.2 Phraseology Renderer

- **Responsabilidade.** Gabaritos determinísticos por perfil regional (ICAO-EN, FAA-EN, DECEA-PT; ADR-0009), regras de leitura de números e indicativos, ordem dos elementos (ATC-086) e produção do **conjunto de fundamentação** (`GroundingSet`) que o Transmission Validator usa para negar por padrão (emenda do ADR-0009). Detalhes na seção 11.
- **Entradas.** `actionId`, slots com valores do motor, perfil, idioma, semente determinística de variante.
- **Saídas.** `RenderedTransmission` (texto, tokens com proveniência, `GroundingSet`).
- **Dependências.** Só `Contracts`. Catálogo de gabaritos versionado com o aplicativo (recurso do código, não banco de dados).
- **Interfaces.** `IPhraseologyRenderer` (seção 15.2).
- **Eventos.** Não publica nem consome; é chamado pelo ATC Engine.
- **Dados usados.** Catálogo de gabaritos; perfil de fraseologia ativo (`session.profile`).
- **Tratamento de falhas.** Sem gabarito para a ação e o perfil: `ATC_TEMPLATE_MISSING` e a ação sai do plano. Slot obrigatório ausente: `ATC_RENDER_SLOT_MISSING`. O renderizador nunca completa texto por conta própria.

### 2.3 Flight Session Manager — sessão e turno de comunicação

A parte genérica (aplicar eventos, publicar instantâneos, `connection`, `alerts`) está em 02. Este documento detalha:

- **Responsabilidade.** Ciclo de vida da sessão de voo (NFR-010); orquestração do turno de 02 §7.2 (seção 10); aplicação do `stateDelta` das decisões do motor como **único escritor** (02 §3 regra 3); agendamento dos temporizadores pedidos pelo motor; histórico de comunicação (NFR-012); descarte de decisões calculadas sobre estado vencido (`SES_STALE_STATE`).
- **Entradas.** `TranscriptReady` (doc 10, com destinatário decidido pelo botão de PTT, ADR-0016); transmissões do PM (doc 08); comandos da UI (doc 14: perfil, transmissão por texto quando o STT falha, desambiguação de estação repassada ao doc 06, encerrar sessão); `TransmissionValidated`/`TransmissionRejected` (doc 08); resultado do TTS (doc 10); eventos dos demais módulos para aplicar; parada de emergência (doc 15).
- **Saídas.** Instantâneos do Flight State; eventos de sessão e de turno (seção 15.6); chamadas a `IAtcEngine`, `IAtcStationResolver` (doc 06), `IAtcAgent` e `ITransmissionValidator` (doc 08), `ITtsEngine` (doc 10).
- **Dependências.** Só `Contracts`.
- **Interfaces.** Consome as listadas acima; expõe a leitura do instantâneo (02 §5).
- **Dados usados.** `session_runtime.db` (sessão, histórico do voo, pendências) e `user_data.db` (histórico permanente), pelo Simulator Database Manager (doc 13; ADR-0018).
- **Tratamento de falhas.** Estado vencido: `SES_STALE_STATE` e replanejamento único (seção 10.3). Falha de persistência: `SES_PERSISTENCE_FAILED`, a sessão continua em memória com alerta. Falha do motor: silêncio no rádio e aviso. Parada de emergência: nenhum turno novo, nenhuma transmissão, nenhuma chamada nova de IA depois do reconhecimento (R10 §1 item 8).

### 2.4 Sessão de voo

| Momento | Regra (PROPOSTA) | Base |
|---|---|---|
| Início | Simulador em execução (`connection`, doc 03 §3.2.1) e primeiro `AircraftStateUpdated` após `FlightLoaded`, ou abertura do aplicativo com o simulador já em voo; fase inicial `Initializing` (seção 3.3) | R01 §Q02, R04 §2 (situações) |
| Retomada | Reinício do aplicativo ou reconexão: retomar de `session_runtime.db` se aeronave, aeroporto e posição forem coerentes com a sessão gravada; senão, sessão nova | R10 §Q07 itens 1 e 9 |
| Fim | Estacionado no destino com motores cortados; novo `FlightLoaded`; salto de posição para outro aeroporto; `Crashed`; comando do usuário. O log da sessão anterior é preservado | R04 §2 (situações), doc 03 §3.2.3 |
| Persistência | `session` (id, início, fim, perfil, idioma, autonomia do PM), `phase`, `atc` e `comms` gravados a cada mudança de versão em `session_runtime.db`; histórico permanente em `user_data.db` | NFR-010, NFR-012, ADR-0018 |

## 3. Fases do voo

### 3.1 Máquina de estados (PROPOSTA, R04 §2 Q04)

```mermaid
stateDiagram-v2
    [*] --> Initializing
    Initializing --> Parked: no solo, parado, em estacionamento ou fora de pista
    Initializing --> Enroute: em voo, fora de zona terminal
    Initializing --> Approach: em voo, em zona terminal, descendo
    Parked --> ClearanceDelivered: autorização IFR cotejada
    Parked --> TaxiOut: táxi autorizado (VFR)
    ClearanceDelivered --> Pushback: pushback aprovado
    ClearanceDelivered --> TaxiOut: táxi autorizado
    Pushback --> TaxiOut: táxi autorizado
    TaxiOut --> HoldingShort: HoldShortReached (doc 07)
    HoldingShort --> LinedUp: alinhamento autorizado e RunwayEntered
    HoldingShort --> TakeoffRoll: decolagem autorizada e aceleração na pista
    LinedUp --> TakeoffRoll: decolagem autorizada e aceleração
    TakeoffRoll --> RejectedTakeoff: desaceleração na pista
    RejectedTakeoff --> TaxiOut: RunwayExited
    TakeoffRoll --> InitialClimb: fora do solo
    InitialClimb --> Departure: acima da zona de aeródromo (IFR)
    InitialClimb --> Pattern: circuito VFR
    Pattern --> Final: curva para a final
    Departure --> Enroute: fora da zona terminal
    Enroute --> Descent: descida autorizada ou iniciada
    Descent --> Approach: entra na zona terminal de destino
    Approach --> Final: estabilizado na final
    Final --> Landing: toque
    Final --> GoAround: arremetida detectada ou instruída
    GoAround --> Approach: IFR
    GoAround --> Pattern: VFR
    Landing --> RunwayExit: velocidade de táxi
    RunwayExit --> TaxiIn: RunwayExited (doc 07)
    TaxiIn --> Parked: TaxiDestinationReached e motores cortados
    Parked --> [*]
```

### 3.2 Regras de transição

As transições são decididas pelo motor a partir de eventos já aplicados ao Flight State: telemetria com histerese, autorização registrada ou cotejamento aceito. A IA nunca muda a fase (R04 §2 Q04).

| Detecção | Regra (valores iniciais propostos, a calibrar) | Fonte do dado |
|---|---|---|
| No solo / fora do solo | `onGround` do `AircraftState` estável por 2 s | doc 03 |
| Toque | transição ar → solo com velocidade acima de 40 kt | doc 03 |
| Aceleração de decolagem | na pista (`RunwayEntered`), velocidade acima de 40 kt e subindo | docs 03 e 07 |
| Decolagem rejeitada | na pista, desaceleração sustentada de 5 kt/s antes de sair do solo | doc 03 |
| Acima da zona de aeródromo | fora da zona de aeródromo do ADR-0010 (5 NM e 2.500 ft AGL, regra do aplicativo, R04 §2 Q02) | doc 06 (`IAirspaceZoneProvider`) |
| Fora da zona terminal | fora de toda zona terminal (40 NM, até FL100, regra do aplicativo) | doc 06 |
| Estabilizado na final | menos de 10 NM da cabeceira, proa a ±15° do curso final dos dados, descendo | docs 06 e 07; procedimento do banco |
| Arremetida | em `Final` abaixo de 1.000 ft AGL, razão de subida acima de 500 ft/min por 3 s | doc 03 |
| Velocidade de táxi | abaixo de 30 kt no solo após o toque | doc 03 |

### 3.3 Estado inicial e sobreposições

- **`Initializing`:** primeiro estado de toda sessão (2.4). A fase é inferida só pela telemetria e pelas zonas; nenhuma autorização é presumida (master prompt §13, R04 §2 situações). Ao entrar em voo, o motor não assume que houve autorização IFR: o primeiro controlador resolvido trata a chamada como contato inicial.
- **Sobreposições ortogonais** (não são fases; existem em paralelo): `Emergency` ∈ {`None`, `Pan`, `Mayday`}; `CommState` ∈ {`Normal`, `LostCommSuspected`, `Nordo`}; `SyncState` ∈ {`Synced`, `Degraded`, `Resyncing`}; `TrafficMode` ∈ {`Native`, `External`, `Both`, `Off`} (ADR-0019, só informativo).
- **VFR × IFR:** a regra de voo vem do plano de voo (`SIM`) ou da declaração do piloto (`PIL`); sem nenhuma, VFR. Uma autorização IFR cotejada muda para IFR.

## 4. Controladores

### 4.1 Estação × controlador

Separação proposta pelo R04 §2 Q01 e mantida aqui (ADR-0004):

- **Estação** = dado do simulador: aeroporto, tipo de frequência (`FREQUENCY.TYPE`), frequência em Hz, `NAME`, posição. Vem do banco operacional; resolvida pelo ATC Station Resolver (doc 06).
- **Controlador** = entidade lógica do aplicativo com papel, estado e permissões. Um controlador pode ter mais de uma frequência; uma frequência pode servir a mais de um papel só quando os dados mostram uma única frequência para os dois, ou por **delegação** (5.4).
- **Sub-posições de Approach** (ADR-0013): `ARRIVAL`, `DIRECTOR`, `FINAL` só quando houver mais de uma frequência APPROACH no aeroporto com `NAME` distinguível (heurística `EXPERIMENTAL`).
- **Pátio e AFIS/"Rádio"** não têm tipo nos dados: só por heurística de `NAME` (`EXPERIMENTAL`, R04 §2 Q01); resultado incerto = papel padrão do tipo (GROUND; UNICOM/CTAF/FSS).
- **Center** só onde houver frequência CENTER nos dados (ADR-0010 item 1); fora disso, estado "sem serviço de rota".

### 4.2 Responsabilidades e ações

| Controlador | Responsabilidades | Ações permitidas (ids da seção 6) | Ações proibidas |
|---|---|---|---|
| ATIS / AWOS | Difundir informação do aeródromo | `BroadcastAtis` | Qualquer autorização ou resposta a piloto |
| Clearance Delivery (e CPT/GCO) | Autorização IFR | `IssueIfrClearance`, `AssignSquawk`, `IssueDepartureFrequency`, `HandoffTo(GND)`, `SayAgain`, `CorrectReadback` | Táxi, pushback, pista, decolagem, vetores, níveis em voo |
| Pátio (se existir) | Pushback e movimento no pátio | `ApprovePushback`, `TaxiOnApron`, `HandoffTo(GND)` | Táxi na área de manobra, cruzamento de pista, autorização IFR |
| Ground | Pushback, táxi, travessias, estacionamento | `ApprovePushback`, `IssueTaxi`, `HoldShort`, `CrossRunway`, `ProgressiveTaxi`, `AssignParking`, `TaxiCorrection`, `HandoffTo(TWR)`; `IssueIfrClearance` só por delegação | Alinhamento, decolagem, pouso, vetores, níveis, rota fora do grafo |
| Tower | Pista, zona de aeródromo, circuito | `LineUpAndWait`, `ClearTakeoff`, `ClearLand`, `ClearTouchAndGo`, `InstructGoAround`, `CircuitInstruction`, `TrafficInfo`, `ExitRunway`, `HandoffTo(DEP)`, `HandoffTo(GND)`; ações de Ground e Clearance por delegação | Vetoração fora da zona, níveis em rota, autorização IFR sem delegação, táxi fora da pista quando existe Ground |
| Departure | Saída terminal | `RadarContact`, `ClimbTo`, `TurnHeading`, `ProceedDirect`, `SpeedControl`, `ResumeSid`, `HandoffTo(CTR)`, `HandoffTo(APP)` | Pista, táxi, aproximação final, pouso |
| Approach (e sub-posições) | Chegada terminal, sequência, vetores | `DescendTo`, `TurnHeading`, `SpeedControl`, `ClearApproach`, `HoldAt`, `AssignStar`, `TrafficInfo`, `HandoffTo(TWR)`; ações de Departure por delegação | Táxi, decolagem, autorização de pouso |
| Center | Rota | `ClimbTo`, `DescendTo`, `ProceedDirect`, `TurnHeading`, `SpeedControl`, `TrafficInfo`, `HandoffTo(CTR)`, `HandoffTo(APP)`, `HandoffTo(DEP)` | Qualquer ação de superfície, pouso, decolagem, aproximação final |
| FSS | Informação de voo | `ProvideInfo`, `AcknowledgePositionReport` | Autorizações de qualquer tipo |
| UNICOM / AFIS | Informação de aeródromo | `ProvideWindAndRunway`, `TrafficInfo` | Autorizações; o verbo "cleared"/"autorizado" |
| CTAF / MULTICOM | Nenhuma (autoanúncio) | nenhuma; o motor só registra | Responder ao piloto |

Todas as ações também exigem: controlador em `Controlling` ou `AwaitingReadback`; frequência do rádio transmissor = frequência da estação; todos os slots com origem `SIM`, `APP`, `PIL` ou `EST` (1.1). Ações de controle de diálogo (`SayAgain`, `CorrectReadback`, `RequestReadback`, `Standby`, `RadioCheckReply`, `Unable`, `RedirectToStation`) valem para todo controlador que pode responder.

### 4.3 Máquina de estados de um controlador, por aeronave (PROPOSTA, R04 §2 Q04)

```mermaid
stateDiagram-v2
    [*] --> Unavailable: estação ausente nos dados
    [*] --> Idle: estação resolvida nos dados
    Idle --> Expecting: handoff emitido pelo controlador anterior
    Idle --> Controlling: chamada inicial válida sem handoff
    Expecting --> Controlling: chamada inicial na própria frequência
    Expecting --> Idle: handoff cancelado ou T3 vencido
    Controlling --> AwaitingReadback: autorização ou instrução emitida
    AwaitingReadback --> Controlling: cotejamento correto
    AwaitingReadback --> AwaitingReadback: cotejamento errado, correção emitida
    AwaitingReadback --> CommCheck: sem resposta depois das tentativas
    Controlling --> HandoffIssued: condição de transferência
    HandoffIssued --> HandoffAcknowledged: cotejamento da troca
    HandoffIssued --> CommCheck: sem resposta
    HandoffAcknowledged --> Released: piloto saiu da frequência
    HandoffAcknowledged --> Controlling: piloto ainda na frequência após T2, lembrete
    CommCheck --> Controlling: piloto responde
    CommCheck --> LostComm: sem resposta após T3
    LostComm --> Controlling: contato restabelecido
    Released --> Idle
    Unavailable --> [*]
```

### 4.4 Invariantes

1. No máximo **um** controlador por aeronave em `Controlling`, `AwaitingReadback` ou `HandoffIssued`; no máximo um em `Expecting` (R04 §2 Q04; ATC-071).
2. Mudança de estado só por evento aplicado pelo Flight Session Manager; a IA nunca muda estado (ADR-0003, ADR-0012).
3. Controlador `Unavailable` não responde, não é alvo de handoff e não é citado em transmissão.
4. Transmissão em frequência sem estação resolvida (`UNKNOWN` ou `AMBIGUOUS`, doc 06) não recebe resposta de nenhum controlador (02 §7.2).

## 5. Controlador responsável e handoff

### 5.1 Quem é o responsável

O motor calcula, a cada decisão, o **controlador esperado** para a aeronave (ATC-062 a ATC-071). Entradas, todas já no Flight State ou em interfaces de leitura:

1. **Zona lógica** em que a aeronave está, dada por `IAirspaceZoneProvider` (doc 06): superfície do aeroporto, zona de aeródromo, zona terminal, rota. As zonas são **regras do aplicativo** (ADR-0010 item 2), rotuladas `APP_RULE`; quando a ponte de fronteiras do simulador existir (ADR-0010 item 3), as fronteiras entram como fonte `SIM` de maior prioridade.
2. **Fase do voo** (seção 3).
3. **Estações disponíveis** nos dados, por `IStationDirectory` (doc 06).
4. **Plano de voo** e direção (subida/descida).
5. **Estado do handoff** em andamento.

| Zona e fase | Papel esperado | Se o papel não existe nos dados |
|---|---|---|
| Superfície, fora de pista | Ground (ou Pátio, se existir e a aeronave estiver no pátio) | delegação de 5.4 |
| Superfície, na pista ou em `HoldingShort` com troca já instruída | Tower | modo não controlado (5.4) |
| Zona de aeródromo | Tower | modo não controlado |
| Zona terminal, subindo | Departure | 5.4 |
| Zona terminal, descendo | Approach (sub-posição, se houver) | 5.4 |
| Rota | Center com frequência CENTER resolvível no alcance | "sem serviço de rota" (ADR-0010 item 1) |

O controlador **esperado** só vira o controlador **ativo** quando o piloto o chama na frequência dele (ADR-0004). O motor nunca troca de estação por conta própria (master prompt §4.2).

### 5.2 Condição de transferência

O controlador ativo emite `HandoffTo(X)` quando o papel esperado muda e a estação seguinte X existe nos dados. Pontos de transferência (regras do aplicativo, valores iniciais propostos, a calibrar):

| De → para | Condição |
|---|---|
| Clearance → Ground | autorização IFR cotejada |
| Ground → Tower | `HoldShortReached` no ponto de espera da pista em uso (doc 07) |
| Tower → Departure | fora do solo e acima de 1.000 ft AGL ou fora da zona de aeródromo, o que vier primeiro |
| Departure → Center | fora da zona terminal, ou acima do teto terminal |
| Center → Center | troca da frequência CENTER mais próxima com alcance válido, com histerese de 10 NM (R04 §2 Q02) |
| Center → Approach | entrada na zona terminal de destino, descendo |
| Approach → Tower | estabilizado na final ou a 8 NM da cabeceira, o que vier primeiro (R04 §5 item 9) |
| Tower → Ground | `RunwayExited` após o pouso (doc 07) |

### 5.3 Protocolo de handoff e temporizadores

Sequência completa e tratamento de frequência errada, desconhecida ou ambígua no doc 06 (dono do Radio Frequency Manager e do resolvedor). Do lado do motor:

1. `HandoffTo(X)`: o controlador atual fala "contact X frequência" com frequência **dos dados** (`SIM`); X passa a `Expecting`; o atual vai a `HandoffIssued`; o item `frequency` entra em `requiredReadback` (9.1).
2. Cotejamento correto → `HandoffAcknowledged`.
3. `StationResolved(radio, X)` (doc 06) no rádio transmissor → o atual vai a `Released`; a próxima chamada do piloto em X é tratada como chamada inicial.
4. Temporizadores (regra do aplicativo, R04 §2 Q04, valores iniciais propostos, a calibrar): **T1** = 10 s sem cotejamento → repetir; **T2** = 60 s sem troca depois do cotejamento → lembrete; **T3** = 120 s sem chamada em lugar nenhum → `CommCheck`. Duas tentativas sem resposta → `LostComm`: autorizações novas congeladas; valem só as já cotejadas.
5. Se o piloto não troca, o controlador atual continua o único a falar (master prompt §4.2). Nenhuma outra estação assume.

### 5.4 Estações ausentes nos dados (delegação)

Regras do aplicativo (`APP_RULE`), aplicadas só a estações que **existem** nos dados (R04 §2 Q04):

| Ausente | Delegação | Se nenhuma existir |
|---|---|---|
| Clearance | Ground → Tower (a primeira existente no aeroporto) | autorização IFR no ar por Departure/Approach/Center, se houver; senão, voo sem autorização IFR (o motor declara a indisponibilidade) |
| Ground | Tower acumula Ground (prática comum, não verificada pelo R04) | modo não controlado na superfície |
| Tower | — | **modo não controlado**: sem autorizações de pista; CTAF/UNICOM/MULTICOM só registram autoanúncios; UNICOM/AFIS pode dar vento e tráfego, sem autorização |
| Departure | Approach do mesmo aeroporto → Center | "sem serviço radar"; o voo segue sem controle de saída |
| Approach | Departure → Center | chegada IFR transferida direto para a Tower a 15 NM, sem vetoração (aproximação por conta do piloto) |
| Center | — | "sem serviço de rota" (ADR-0010 item 1); item 4 do ADR-0010 (frequências do usuário) só se o proprietário aceitar |

Toda delegação aparece na UI e no log como `APP_RULE`. Frequências declaradas pelo usuário (ADR-0010 item 4, **proposta**) entram, se aceitas, com origem `USER` e isoladas como no ADR-0002; este documento funciona sem elas.

### 5.5 Pedidos fora do papel e estação errada

- **Pedido fora do papel** (por exemplo, táxi ao Center): a ação não está no plano; resposta `Unable` mais `RedirectToStation` com a estação competente, se existir nos dados.
- **Piloto chama a estação errada pelo nome, na frequência certa:** responde o controlador da frequência sintonizada, com o próprio nome.
- **Frequência resolvida para outra estação X durante um handoff:** X responde só com `RedirectToStation` (frequência correta tirada dos dados); X não emite autorização (R04 §2 Q04).

## 6. Catálogo de ações

Cada ação é um `ActionSpec` (esquema em 15.5). O motor publica, por turno, só as ações cujas pré-condições são verdadeiras no instantâneo; o ATC Agent escolhe uma delas (ADR-0009). "Origem" segue 1.1.

### 6.1 Clearance

| Ação | Pré-condições | Slots (origem) | Efeito |
|---|---|---|---|
| `IssueIfrClearance` | fase `Parked`; plano IFR com destino; sem autorização vigente | `clearanceLimit` (SIM: destino do plano), `route` (SIM: "as filed"), `sid` (SIM, só se 7.2 permitir), `initialAltitudeFt` (SIM ou APP, 7.3), `squawk` (APP, 7.4), `departureFrequencyHz` (SIM, 7.5) | `PendingClearance` com cotejamento de rota, altitude, squawk e frequência |
| `AssignSquawk` | sem squawk atribuído | `squawk` (APP) | squawk em `atc.assigned` |
| `IssueDepartureFrequency` | autorização vigente | `departureFrequencyHz` (SIM) | — |

### 6.2 Ground e Pátio

| Ação | Pré-condições | Slots (origem) | Efeito |
|---|---|---|---|
| `ApprovePushback` | `Parked` ou `ClearanceDelivered`; `PushbackGeometry` disponível (doc 07 §3.9.3) | `facing` (SIM: proa final derivada) | fase `Pushback`; monitor de táxi em modo `PUSHBACK` |
| `IssueTaxi` | rota encontrada pelo `ITaxiRouter` (doc 07) | `taxiVias[]`, `holdShort`, `crossings[]` (SIM: `TaxiInstruction`), `runwayInUse` (APP sobre SIM, doc 07 §3.9.1) | fase `TaxiOut`/`TaxiIn`; ativa o monitor depois do cotejamento |
| `CrossRunway` | cruzamento exigido pela rota; pista livre de tráfego observado (13) | `runway` (SIM) | pista em `clearedRunways` do `MonitorContext` |
| `HoldShort` | rota ativa | `holdShort` (SIM) | — |
| `ProgressiveTaxi` | rota em modo progressivo | perna atual (SIM) | — |
| `TaxiCorrection` | `TaxiOffRouteDetected` ou `TaxiWrongTurnDetected` | nova rota (SIM) ou `holdPosition` | replanejamento |
| `AssignParking` | após o pouso; `ParkingSuggestion` disponível | `parkingLabel` (SIM) | destino do táxi de chegada |
| `TaxiOnApron` | estação de pátio ativa | `taxiVias[]` (SIM) | — |

### 6.3 Tower

| Ação | Pré-condições | Slots (origem) | Efeito |
|---|---|---|---|
| `LineUpAndWait` | `HoldingShort`; pista livre (13) | `runway` (SIM) | pista em `clearedRunways` |
| `ClearTakeoff` | `HoldingShort` ou `LinedUp`; pista livre; nenhuma aeronave em final curta (13) | `runway` (SIM), `windDirMagDeg`, `windKt` (SIM: amostra atual, 12.4) | fase `TakeoffRoll` permitida |
| `ClearLand` | `Final`; pista livre | `runway`, vento (SIM) | — |
| `ClearTouchAndGo` | `Final`, VFR | idem | — |
| `InstructGoAround` | pista ocupada em `Final` ou pedido | `runway` (SIM), `altitudeFt` (APP) | fase `GoAround` esperada |
| `CircuitInstruction` | VFR na zona de aeródromo | `runway`, `patternDirection` (SIM: dados da pista), `patternAltitudeFt` (SIM: `PATTERN_ALTITUDE`, se existir) | — |
| `ExitRunway` | `Landing`/`RunwayExit` | `exitVia` (SIM, se houver nome) | — |

### 6.4 Departure, Approach e Center

| Ação | Pré-condições | Slots (origem) | Efeito |
|---|---|---|---|
| `RadarContact` | primeira chamada no controlador | `position` (APP: descrição relativa ao aeroporto dos dados) | — |
| `ClimbTo` / `DescendTo` | papel com controle vertical | `altitudeFt` ou `flightLevel` (APP, 7.3/7.7; nível só com P2 de transição) | `atc.assigned.altitude` |
| `TurnHeading` | papel com vetoração | `headingMag` (APP, 7.8) | `atc.assigned.heading` |
| `ProceedDirect` | fixo existe nos dados | `fix` (SIM) | — |
| `SpeedControl` | sequenciamento (13) | `speedKt` (APP) | `atc.assigned.speed` |
| `ResumeSid` | SID atribuída | `sid` (SIM) | — |
| `ClearApproach` | aproximação existe nos dados para a pista (7.2) | `approach`, `runway`, `fafAltitudeFt` (SIM) | — |
| `HoldAt` | fixo existe nos dados | `fix` (SIM), `turnDirection` (SIM, se houver espera nos dados; senão APP: direita) | — |
| `AssignStar` | STAR existe nos dados (7.2) | `star` (SIM) | — |

### 6.5 Informação e não controlados

| Ação | Pré-condições | Slots (origem) |
|---|---|---|
| `BroadcastAtis` | estação ATIS/AWOS nos dados | conteúdo de 12 (SIM e APP) |
| `TrafficInfo` | tráfego relevante (13) | posição relativa, tipo, altitude (SIM ou EXT) |
| `ProvideWindAndRunway` | UNICOM/AFIS | vento e pista em uso (SIM/APP) |
| `ProvideInfo`, `AcknowledgePositionReport` | FSS | — |

### 6.6 Handoff

`HandoffTo(X)`: pré-condição 5.2; slot `frequencyHz` e `stationName` (SIM). Efeito 5.3.

### 6.7 Controle de diálogo

`SayAgain` (intenção não entendida ou STT de baixa confiança), `RepeatLast` (o piloto pediu repetição; repete o texto já validado), `CorrectReadback` (9.2), `RequestReadback`, `Standby`, `RadioCheckReply`, `Unable`, `RedirectToStation`. Sem slots críticos, salvo os repetidos do Flight State (`EST`).

### 6.8 Desvios

`AltitudeAlert` ("check altitude, maintain ..."), `RouteAlert` ("appear off route, say intentions"), `TaxiCorrection` (6.2). Pré-condição: desvio detectado (14 item 10). Nenhuma autorização nova até a resposta do piloto.

### 6.9 Ações proibidas em qualquer caso

Nenhuma ação cita valor sem origem em 1.1; nenhuma ação autoriza procedimento ausente nos dados (ADR-0015); nenhuma ação dá autorização de pista com pista ocupada; nenhuma ação é oferecida a controlador fora do papel (4.2).

### 6.10 Emergência

`AcknowledgeEmergency`, `OfferDirectVectors`, `OfferRunwayOfChoice`, `ClearDescentUnrestricted`, `SuppressNonEssentialHandoffs`. Disparo: intenção `Mayday`/`PanPan` ou squawk 7700 lido no simulador. 7600 entra como `LostComm`; 7500 só é registrado. As ações continuam vindo do motor; a IA não "conversa livremente" na emergência (R04 §2 Q06).

## 7. Valores críticos sem dados do mundo real

Cada valor é calculado pelo motor a partir dos dados do simulador e de regras do aplicativo (R04 §2 Q08). Sem dado, a ação que o exige fica indisponível (`ATC_SLOT_UNAVAILABLE`); nada é completado por outra fonte (DATA-038, ADR-0001).

### 7.1 Rota e limite de autorização

Plano de voo lido do simulador (`SIM`) ou informado pelo usuário (`PIL`): "cleared to [destino] as filed"; limite = destino do plano. Sem plano: nenhuma autorização IFR; VFR permitido. A rota nunca é inventada nem otimizada pelo motor.

### 7.2 Procedimentos (ADR-0015)

- **SID:** só se existir `DEPARTURE` nos dados com `RUNWAY_TRANSITION` para a pista em uso e cuja transição de rota ou última perna coincida com o primeiro fixo do plano. Senão, instrução no lugar de procedimento: "fly runway heading" ou "radar vectors" (R04 §2 Q08).
- **STAR:** mesma lógica, a partir do último fixo do plano e da pista prevista.
- **Aproximação:** `APPROACH` dos dados para a pista; tipo pelo equipamento informado da aeronave; prioridade (regra do aplicativo): ILS, RNAV, VOR, NDB, visual.
- Procedimento pedido pelo piloto e ausente nos dados: `Unable` mais vetor ou instrução; nunca o procedimento. Cartas externas não entram (ADR-0002, ADR-0015).

### 7.3 Altitude inicial

Com SID: "climb via SID" ou a maior restrição de altitude publicada nas pernas dos dados. Sem SID: regra do aplicativo = mínimo entre o cruzeiro do plano e a elevação do aeroporto + 5.000 ft, arredondado para 1.000 ft (valor inicial proposto, R04 §2 Q08, a calibrar).

### 7.4 Squawk

Pool do perfil (P2, se ADR-0011 aceito) ou pool mínimo (1.2); determinístico por sessão; único entre o tráfego conhecido (13); nunca 7500, 7600 ou 7700.

### 7.5 Frequência de saída

Departure do aeroporto, senão Approach, senão Center resolvível, todos dos dados (`SIM`). Sem nenhuma, a frase é omitida.

### 7.6 Pista em uso

Delegada a `IAirportFacilities.DecideRunwayInUse` (doc 07 §3.9.1), que aplica a regra do R04 §2 Q08: maior componente de proa com vento de pelo menos 5 kt; desempate por comprimento, ILS e menor número; histerese de 10 min. A razão da escolha vai para o log (`APP_RULE`). Resolve a pendência P07-05 do doc 07: a regra é a do R04.

### 7.7 Altitude, nível e transição (ADR-0011, proposta)

- Altitude/nível de transição não existe nos dados do MSFS 2020 (R01 §Q07; `INDISPONÍVEL`). Uso conforme a tabela de 1.2 nos dois desfechos do ADR-0011.
- Níveis de voo só são falados quando o perfil fornece o nível de transição; sem ele, todo valor vertical é dito como altitude em pés.
- Pedido de nível do piloto: aceito em passos de 1.000 ft (P1) ou pela regra de níveis do perfil (P2).

### 7.8 Vetoração

- **Para a final:** interceptar o curso final **dos dados** a 30°, pelo menos 2 NM antes do FAF, na altitude do FAF dos dados (R04 §2 Q08).
- **Altitude de vetoração:** a mínima publicada nas pernas dos dados; sem dado, 3.000 ft AGL com sinalização `APP_RULE`, porque obstáculos não estão nos dados (R04 §2 Q08).
- **Rumos** em graus magnéticos, arredondados a 5°, calculados com o `MAGVAR` do aeroporto dos dados.

### 7.9 Separação e sequenciamento

Regras em 13. Mínimos numéricos só com P2 (1.2).

### 7.10 Ajuste de altímetro

QNH = `SEA LEVEL PRESSURE` da amostra no ponto da aeronave, arredondado para baixo (hPa); polegadas de mercúrio no perfil FAA-EN. A amostra só vale perto do aeroporto (12.2).

## 8. Intenções do piloto

O ATC Agent classifica a transmissão numa intenção e extrai os slots (doc 08); o motor **reconfere deterministicamente** cada slot numérico na transcrição antes de usá-lo (ADR-0009). Taxonomia (R04 §2 Q06):

| Grupo | Intenções |
|---|---|
| Pedidos | `RequestIfrClearance`, `RequestVfrDeparture`, `RequestPushback`, `RequestTaxi`, `RequestProgressiveTaxi`, `RequestTakeoff`, `RequestLineUp`, `RequestRunwayCrossing`, `RequestClimb`, `RequestDescent`, `RequestDirect`, `RequestVectors`, `RequestApproach`, `RequestLanding`, `RequestTouchAndGo`, `RequestFrequencyChange`, `RequestWeather`, `RequestParking` |
| Reportes | `InitialCall`, `PositionReport`, `ReportAltitude`, `ReportReady`, `ReportEstablished`, `ReportRunwayVacated`, `ReportGoAround`, `ReportInformationReceived` |
| Respostas | `Readback`, `Acknowledge`, `Unable`, `Affirm`, `Negative` |
| Controle de diálogo | `SayAgain` (com ou sem item), `Correction`, `Standby`, `RadioCheck` |
| Emergência | `Mayday`, `PanPan`, `MinimumFuel`, `CancelEmergency` (squawks 7500/7600/7700 chegam como evento, não como intenção) |
| Fora de domínio | `Unknown` → `SayAgain`; o motor nunca improvisa |

Cada intenção tem a lista de ações que pode desencadear em cada papel; intenção sem ação disponível no controlador ativo leva a `Unable` + `RedirectToStation` (5.5).

## 9. Cotejamento

### 9.1 Itens obrigatórios

Segundo o resumo do Anexo 11, cap. 3 (fonte secundária, R04 §2 Q06): autorização de rota; autorizações e instruções de pista (entrar, pousar, decolar, manter antes de, cruzar, regressar); pista em uso; ajuste de altímetro; código SSR; níveis; rumo e velocidade; nível de transição. Regra do aplicativo acrescentada: **frequência** em instrução de troca. Cada ação declara seus itens em `ActionSpec.requiredReadback` (15.5).

### 9.2 Avaliação determinística

1. Os slots do cotejamento são extraídos da transcrição por parser determinístico (callsign, pista, nível/altitude, rumo, velocidade, squawk, frequência, limite, vias); o ATC Agent só ajuda a separar a intenção (doc 08).
2. Comparação com `PendingClearance.requiredReadback`.
3. Resultado: `COMPLETE`, `MISSING(itens)`, `WRONG(item, ouvido, esperado)` ou `CALLSIGN_MISMATCH`.
4. `WRONG` → `CorrectReadback` ("negative, [item correto]"; DECEA-PT "negativo, ..."). `MISSING` de item obrigatório → `RequestReadback` do item. Itens não obrigatórios ausentes são aceitos.
5. Duas falhas seguidas → o controlador repete a instrução completa e o PM recebe alerta. Sem resposta → T1 e T3 (5.3).
6. Cotejamento feito pelo PM (doc 08, PM-021) passa pela mesma avaliação.

### 9.3 Repetição

`SayAgain` sem item → `RepeatLast` com o texto **já validado** do Flight State (`comms`), sem nova chamada à IA. `SayAgain(item)` → repete só o slot pedido, por gabarito.

```json
{
  "PendingClearance": {
    "clearanceId": "c-55", "controllerId": "XXXX_GND", "actionId": "IssueTaxi",
    "issuedAt": "ISO-8601", "stateVersion": 1842,
    "items": { "runway": "27", "holdShort": "27", "taxiVias": ["A", "B"] },
    "requiredReadback": ["runway", "holdShort"],
    "attempts": 0, "status": "PENDING|COMPLETE|FAILED"
  }
}
```

## 10. Turno de comunicação

### 10.1 Pipeline (detalha 02 §7.2)

1. `TranscriptReady` chega ao Flight Session Manager com destinatário decidido pelo botão de PTT (ADR-0016). Interfone → PM Agent (doc 08); rádio → passos seguintes.
2. Estação do rádio transmissor por `IAtcStationResolver` (doc 06). `UNKNOWN` ou `AMBIGUOUS` → nenhuma resposta de controlador; aviso do PM/UI; fim do turno.
3. `IAtcEngine.PlanTurn(snapshot, PilotTransmission)` → `TurnPlan`: ações permitidas para o controlador ativo, com slots já calculados, gabarito renderizado de cada uma e `GroundingSet`.
4. `IAtcAgent.Respond(contexto derivado, transcrição, TurnPlan)` (doc 08) → resposta JSON do ADR-0009.
5. `ITransmissionValidator.Validate(resposta, TurnPlan)` (doc 08). Rejeitada: uma nova tentativa com o motivo; rejeitada de novo ou IA indisponível → gabarito da ação.
6. `IAtcEngine.Apply(snapshot, ActionSelection)` → `EngineDecision` com `stateDelta`, eventos, temporizadores e `PendingClearance`.
7. O Flight Session Manager aplica o `stateDelta` (escritor único), despacha os eventos e envia `transmissionText` ao TTS com a voz da estação (doc 10).

Uma resposta de controlador por transmissão do piloto. O motor pode também gerar transmissões sem pedido (handoff, alerta, informação de tráfego, lembrete): nesse caso o passo 4 recebe "sem transcrição" e o Agent só redige a ação já escolhida pelo motor.

### 10.2 `TurnPlan`

```json
{
  "turnId": "uuid", "stateVersion": 1842, "controllerId": "XXXX_GND", "stationRole": "GROUND",
  "radioFrequencyHz": 121900000, "recipientCallsign": "N123AB", "profile": "ICAO-EN", "language": "en",
  "intentHint": "RequestTaxi|null",
  "allowedActions": [
    { "actionId": "IssueTaxi", "slots": { "runway": "27", "taxiVias": ["A", "B"], "holdShort": "27" },
      "slotOrigins": { "runway": "APP", "taxiVias": "SIM", "holdShort": "SIM" },
      "templateText": "November one two three alpha bravo, runway two seven, taxi via alpha bravo, hold short runway two seven",
      "requiredReadback": ["runway", "holdShort"] },
    { "actionId": "SayAgain", "slots": {}, "templateText": "November one two three alpha bravo, say again" }
  ],
  "groundingSet": { "numbers": ["27"], "phoneticWords": ["alpha", "bravo"], "properNames": ["November one two three alpha bravo"] }
}
```

### 10.3 Estado vencido

Se o Flight State mudou entre `PlanTurn` e `Apply` de forma que invalida a ação (por exemplo, pista ocupada, frequência trocada), `Apply` devolve `SES_STALE_STATE` e o turno é replanejado **uma vez** sobre o instantâneo novo; nova falha → `Standby` por gabarito e registro (R04 §2 Q10 item 5; ADR-0012).

### 10.4 Transmissões do PM

O PM Agent pode propor uma transmissão ao ATC (doc 08). Ela entra no mesmo pipeline como se fosse do piloto, **no rádio e na frequência efetivamente sintonizados** (master prompt §7.2; PM-019 a PM-022). O PM nunca fala com estação de outra frequência.

### 10.5 Sem IA

Com o AI Provider Manager em contingência (doc 09), o passo 4 é substituído por NLU de gramática restrita (doc 08) e o passo 5 transmite o gabarito. O motor funciona igual: a decisão nunca dependeu da IA (ADR-0003).

## 11. Phraseology Renderer

### 11.1 Estrutura dos gabaritos

Um gabarito por par (ação, perfil), versionado com o código. Campos: `templateId`, `actionId`, `profile` (`ICAO-EN`, `FAA-EN`, `DECEA-PT`), `language`, `order` (lista ordenada de elementos), `variants` (variantes equivalentes, escolhidas por semente determinística da sessão) e `requiredSlots`. Ordem dos elementos (ATC-086): **indicativo do destinatário → nome da estação quando exigido → conteúdo na ordem do perfil → condição/limite**. O renderizador nunca completa um slot ausente: falha com `ATC_RENDER_SLOT_MISSING`.

### 11.2 Exemplos (ICAO-EN)

| Ação | Gabarito (valores ilustrativos) |
|---|---|
| `IssueIfrClearance` | "{callsign}, cleared to {clearanceLimit} airport, {sid} departure, climb {initialAltitude}, squawk {squawk}, departure frequency {departureFrequency}" |
| `IssueTaxi` | "{callsign}, runway {runway}, taxi via {taxiVias}, hold short runway {holdShort}" |
| `CrossRunway` | "{callsign}, cross runway {runway}" |
| `ClearTakeoff` | "{callsign}, wind {windDir} degrees {windKt} knots, runway {runway}, cleared for takeoff" |
| `HandoffTo` | "{callsign}, contact {stationName} {frequency}" |
| `CorrectReadback` | "{callsign}, negative, {itemCorrect}" |
| `SayAgain` | "{callsign}, say again" |

Os gabaritos FAA-EN e DECEA-PT seguem o mesmo esquema com a ordem e os termos do perfil. **As diferenças regionais detalhadas** (por exemplo, leitura de frequências e de níveis) vêm de R04 §2 Q05, que só leu as publicações FAA e DECEA por trechos de busca (portais com HTTP 403); cada gabarito FAA-EN e DECEA-PT precisa ser conferido contra a edição vigente antes da Fase 3 (V05-04).

### 11.3 Leitura de números e indicativos

Regras do renderizador, aplicadas só a valores do motor (o texto final continua sujeito ao validador):

- **Dígitos:** lidos um a um; o perfil define a palavra de cada dígito (em ICAO-EN, "niner" para 9).
- **Frequência:** dígitos um a um com separador decimal do perfil; canais de 8,33 kHz lidos com todos os dígitos do canal (doc 06).
- **Altitude:** milhares e centenas ("two thousand five hundred") no perfil ICAO-EN/FAA-EN; nível de voo como "flight level" + dígitos, só quando o perfil fornece o nível de transição (7.7).
- **Rumo:** três dígitos; **pista:** dígitos do número mais designador por extenso (`L` → "left"); **squawk:** quatro dígitos.
- **Indicativo:** matrícula pelo alfabeto fonético; companhia + número de voo quando o perfil da aeronave os fornecer (doc 03); abreviação do indicativo só depois de a estação a usar primeiro.
- **Vias de táxi:** nome de `TAXI_NAME` letra a letra pelo alfabeto fonético, com dígitos quando houver ("alpha two").
- O renderizador produz também a forma escrita para a transcrição na UI (02 §7.2: transcrição = texto validado).

### 11.4 `GroundingSet`

Para cada transmissão renderizada, o renderizador lista os tokens que o validador aceitará (emenda ao ADR-0009): todos os números e palavras fonéticas derivados dos slots, os nomes próprios (indicativo, nome da estação, via, procedimento) e o vocabulário fixo do gabarito. O Transmission Validator (doc 08) rejeita qualquer número, palavra fonética ou nome próprio fora desse conjunto.

## 12. ATIS e meteorologia

### 12.1 Fonte

Só no ponto da aeronave (R04 §2 Q12): `AMBIENT WIND DIRECTION`/`VELOCITY`, `SEA LEVEL PRESSURE`, `AMBIENT TEMPERATURE`, `AMBIENT VISIBILITY` (baixa confiança), `AMBIENT PRECIP STATE/RATE` (doc 03). As funções de METAR do SimConnect estão depreciadas no 2020. Teto, nuvens, ponto de orvalho e RVR: **INDISPONÍVEIS** — não são ditos nem preenchidos pela IA.

### 12.2 ATIS da origem

Gerado com a aeronave no solo do aeroporto ou a até 5 NM e abaixo de 3.000 ft AGL: QNH (7.10); vento convertido para magnético com o `MAGVAR` do aeroporto, arredondado a 10°, média de 2 min; temperatura; visibilidade com aviso de baixa confiança; precipitação; pista em uso (7.6); nível de transição só se o perfil o tiver (7.7). Letra sequencial por aeroporto, que muda quando o vento muda mais de 30° ou 5 kt, o QNH mais de 1 hPa, ou a pista em uso (regras do aplicativo, R04 §2 Q12, valores iniciais propostos, a calibrar).

### 12.3 ATIS do destino

A amostra no ponto da aeronave não representa o destino. Opção adotada (R04 §2 Q12, opção a): "ATIS indisponível" até a aeronave entrar a 30 NM do destino e abaixo de FL100; daí em diante o ATIS é gerado com a amostra local e marcado como tal no log.

### 12.4 Vento na autorização de pista

A amostra atual da aeronave, quando ela está na pista ou na final curta.

## 13. Tráfego

- **Fonte:** tráfego observado no simulador (Traffic Monitor) e, se habilitado, tráfego injetado (AI Traffic Injector), ambos na seção `traffic` do Flight State (ADR-0019; doc 12). Tráfego externo só aparece em informação de tráfego, com origem `EXTERNAL`.
- **Pista ocupada:** qualquer aeronave observada dentro do retângulo da pista (doc 07 §3.1 item 5) bloqueia `LineUpAndWait`, `ClearTakeoff`, `ClearLand`, `ClearTouchAndGo` e `CrossRunway` para essa pista. Regra binária, válida nos dois desfechos do ADR-0011.
- **Final curta:** aeronave a menos de 3 NM da cabeceira na final bloqueia `ClearTakeoff` e `LineUpAndWait` (valor inicial proposto, a calibrar).
- **Separação e sequenciamento** (só com mínimos do perfil, ADR-0011): fila FIFO por ETA ao FAF; `SpeedControl` e `TurnHeading` de espaçamento até a separação; espera só em fixo dos dados (R04 §2 Q08).
- **Informação de tráfego:** posição relativa (relógio e distância), tipo e altitude, quando o tráfego estiver a menos de 5 NM e 1.000 ft (valores iniciais propostos, a calibrar).
- **Tráfego nativo não é instruído:** o motor não emite autorizações para aeronaves que o aplicativo não criou (ADR-0019 item 1); quanto ao tráfego injetado, o motor também só informa, porque o movimento é do injetor.
- **Multiplayer:** não confiável (ADR-0019); não bloqueia pista por si só, apenas gera informação de tráfego marcada como de baixa confiança.

## 14. Situações excepcionais (master prompt §13)

Detecção, comportamento e recuperação; base R04 §2 (tabela de situações) e R10 §2 Q07. Os módulos donos de cada falha (03, 06, 09, 10, 13) detectam; o motor e o Flight Session Manager reagem como abaixo.

| # | Situação | Detecção | Comportamento | Recuperação |
|---|---|---|---|---|
| 1 | Perda de conexão com o SimConnect | `SimConnectionStateChanged` para estado desconectado (doc 03) | Motor congelado: nenhuma transmissão nova, nenhuma autorização sem telemetria; controladores suspensos; aviso na UI | Reconexão automática (doc 03); ao voltar, ressincronização (item 11) antes de retomar |
| 2 | Perda de internet | `AiOfflineModeChanged` e indisponibilidade dos provedores de nuvem (docs 09, 10) | Contingência: NLU restrita e gabaritos (10.5); TTS local se houver | Retorno gradual; transmissões antigas nunca são reprocessadas |
| 3 | Falha do modelo de IA | timeout, erro ou rejeição do validador (docs 08, 09) | Gabarito da ação escolhida pelo motor; intenção não entendida → `SayAgain` | Disjuntor do provedor (doc 09) |
| 4 | Falha de STT | erro ou baixa confiança (doc 10) | Baixa confiança → `SayAgain`; falha total → entrada por texto/menu na UI (doc 14) | Teste periódico do motor de STT |
| 5 | Falha de TTS | erro (doc 10) | Transcrição do texto validado na UI e som de aviso | Teste periódico |
| 6 | Frequência inválida | `COM STATUS` diferente de 0, frequência fora da banda, `UNKNOWN`/`AMBIGUOUS` (doc 06) | Silêncio no rádio; PM/UI avisam; handoff pendente segue 5.3 | Próxima mudança de COM |
| 7 | Mudança inesperada de aeroporto | salto de posição maior que velocidade × Δt + margem, ou `FlightLoaded` (doc 03) | Contexto ATC encerrado, autorizações invalidadas, sessão nova (2.4); estações resolvidas de novo | Sessão nova a partir da fase inferida (3.3) |
| 8 | Mudança de aeronave | `AircraftSwitched` (doc 03) | ATC pausado; capacidades recarregadas; indicativo e tipo reconfirmados | Retoma com o mesmo plano se a posição for coerente |
| 9 | Reinicialização do simulador | desconexão seguida de novo `FlightLoaded` | Como 1 + 7 | Sessão nova; log da anterior preservado |
| 10 | Desvio de rota | lateral acima de 2 NM (terminal) ou 5 NM (rota) em relação à autorização; altitude a mais de 300 ft da atribuída; `TaxiOffRouteDetected` (doc 07) — regras do aplicativo, valores iniciais propostos | `AltitudeAlert`, `RouteAlert` ou `TaxiCorrection` (6.8); nenhuma autorização nova até a resposta | Volta a `Controlling` quando o desvio cessa ou há nova autorização |
| 11 | Perda de sincronização entre jogo e estado interno | `DesyncDetected`: fase incoerente com a telemetria (por exemplo, `TaxiOut` a 3.000 ft) ou autorização vigente impossível | `SyncState = Degraded`; fase inferida só pela telemetria; autorizações incompatíveis descartadas; controlador recalculado pela zona e pela frequência; aviso ao usuário | `ResyncCompleted`; o log registra a diferença |
| 12 | Dados ausentes ou inconsistentes no cenário | estados de disponibilidade do banco (02 §9); `AirportModelUnavailable` (doc 07) | A ação que depende do dado fica indisponível (`ATC_SLOT_UNAVAILABLE`); sem frequência → delegação (5.4); nunca inventar (NFR-025) | Revalidação quando o banco for reconstruído (doc 04) |
| 13 | Pacotes alterados depois da extração | `DatabaseFreshnessEvaluated` com banco possivelmente desatualizado (doc 04) | Aviso no início da sessão; dados do aeroporto atual comparados com leitura ao vivo de Facilities (doc 03); em conflito, vale a leitura ao vivo e o banco fica marcado | Reextração sob comando do usuário (doc 04) |

Princípio comum: em toda situação, o sistema prefere o **silêncio com aviso** a uma transmissão sem fundamento; nenhuma recuperação reemite autorização antiga automaticamente.

## 15. Contratos

### 15.1 `IAtcEngine`

```text
interface IAtcEngine
    TurnPlan       PlanTurn(FlightStateSnapshot s, PilotTransmission? t)     # 10.1 passo 3; t nulo = transmissão espontânea do motor
    EngineDecision Apply(FlightStateSnapshot s, ActionSelection a)           # 10.1 passo 6
    EngineDecision OnEvent(FlightStateSnapshot s, DomainEvent e)             # reação a eventos (fase, handoff, desvio, tráfego)
    EngineDecision OnTimer(FlightStateSnapshot s, EngineTimerElapsed t)      # T1, T2, T3, ATIS
    ActionSpec[]   GetAllowedActions(FlightStateSnapshot s, controllerId)    # para UI e diagnóstico
```

Função pura: mesmas entradas, mesma saída (ATC-103). Sem I/O; consultas só às interfaces de leitura de 2.1.

### 15.2 `IPhraseologyRenderer`

```text
interface IPhraseologyRenderer
    RenderedTransmission Render(actionId, slots, profile, language, variantSeed)
# RenderedTransmission = { text, writtenText, tokens[ {text, slot?, origin} ], groundingSet }
```

### 15.3 Entradas do motor

```json
{
  "PilotTransmission": {
    "transmissionId": "uuid", "source": "PILOT|PM", "radioIndex": 1, "frequencyHz": 121900000,
    "text": "ground, november one two three alpha bravo, request taxi",
    "sttConfidence": "HIGH|LOW", "intent": "RequestTaxi|null",
    "extractedSlots": { "callsign": "N123AB" }, "receivedUtc": "ISO-8601"
  },
  "ActionSelection": {
    "turnId": "uuid", "stateVersion": 1842, "actionId": "IssueTaxi",
    "transmissionText": "…", "textSource": "AI_VALIDATED|TEMPLATE", "validation": "OK|FALLBACK"
  }
}
```

### 15.4 `EngineDecision`

```json
{
  "decisionId": "uuid", "basedOnStateVersion": 1842,
  "stateDelta": { "phase": "TaxiOut", "atc": { "pendingClearance": { } } },
  "plannedTransmissions": [ { "controllerId": "XXXX_GND", "actionId": "IssueTaxi", "text": "…", "voiceKey": "XXXX_GND" } ],
  "events": [ { "type": "ClearanceIssued", "payload": { } } ],
  "timers": [ { "timerId": "T1:c-55", "dueInS": 10 } ],
  "monitorCommands": [ { "kind": "ActivateTaxiMonitor", "routeId": "r-17" } ],
  "commandRequests": [],
  "alerts": [], "errors": []
}
```

`monitorCommands` são executados pelo Flight Session Manager depois de aplicar o `stateDelta`, chamando `ITaxiProgressMonitor.Activate/Deactivate` (doc 07 §3.11). Resolve a pendência P07-03 do doc 07 sem dar ao motor efeito colateral. `commandRequests` fica **vazio na v1**: o motor não pede comandos de cockpit (doc 15 P15-02); o campo existe só para não quebrar o contrato se uma fase futura justificar o contrário, e mesmo assim iria ao Action Permission Layer, nunca ao simulador.

### 15.5 `ActionSpec`

```json
{
  "actionId": "IssueTaxi", "roles": ["GROUND", "TOWER_DELEGATED"],
  "preconditions": ["phase in [Parked, ClearanceDelivered, Pushback, TaxiIn]", "taxiRoute.status == FOUND"],
  "slots": [ { "name": "taxiVias", "origin": "SIM", "critical": true },
             { "name": "runway", "origin": "APP", "critical": true } ],
  "requiredReadback": ["runway", "holdShort"],
  "effects": ["phase := TaxiOut", "pendingClearance := new", "activateTaxiMonitor after readback"],
  "templateIds": { "ICAO-EN": "tx-001", "FAA-EN": "tx-001f", "DECEA-PT": "tx-001p" }
}
```

### 15.6 Eventos publicados (despachados pelo Flight Session Manager com `source = "ATC Engine"`)

`PhaseChanged`, `ControllerStateChanged`, `ClearanceIssued`, `ClearanceAcknowledged`, `ReadbackEvaluated`, `HandoffIssued`, `HandoffCompleted`, `HandoffFailed`, `EmergencyDeclared`, `EmergencyCancelled`, `LostCommEntered`, `DesyncDetected`, `ResyncCompleted`, `AtisUpdated`. Do Flight Session Manager: `SessionStarted`, `SessionEnded`, `TurnStarted`, `TurnCompleted`, `AtcTransmissionPlanned`, `AtcTransmissionSpoken`.

### 15.7 Eventos consumidos

Doc 03: `SimConnectionStateChanged`, `SimSystemEventReceived` (`FlightLoaded`, `Crashed`), `AircraftStateUpdated`, `AircraftSwitched`, `FlightPlanChanged`. Doc 06: eventos de rádio e de resolução de estação (`RadioFrequencyChanged`, `StationResolved`, `FrequencyUnresolved`, `FrequencyAmbiguous`, `UncommandedRadioChangeDetected`, `SquawkChanged`). Doc 07: eventos do monitor de táxi (doc 07 §3.12). Doc 12: atualizações de tráfego. Docs 08–10: `TranscriptReady`, `TransmissionValidated`, `TransmissionRejected`, falhas de provedor, STT e TTS. Doc 04: `DatabaseFreshnessEvaluated`. Doc 15: parada de emergência.

### 15.8 `IClearanceView`

Leitura imutável das autorizações vigentes, para o monitor de táxi (doc 07) e o PM Agent (doc 08). Resolve a pendência P07-02.

```text
interface IClearanceView
    bool IsHoldShortCleared(nodeId)        # cruzamento ou entrada autorizados
    bool IsClearedOnRunway(runwayId)       # alinhar, decolar, pousar, cruzar
    PendingClearance? Pending()
    AssignedValues Assigned()              # altitude, rumo, velocidade, squawk, pista
    long StateVersion()
```

### 15.9 Códigos de erro

| Código | Significado |
|---|---|
| `ATC_PRECONDITION_FAILED` | ação sem pré-condição satisfeita |
| `ATC_SLOT_UNAVAILABLE` | valor crítico ausente no simulador |
| `ATC_ACTION_NOT_ALLOWED` | ação fora do papel ou do estado do controlador |
| `ATC_TEMPLATE_MISSING` | sem gabarito para ação e perfil |
| `ATC_RENDER_SLOT_MISSING` | gabarito com slot obrigatório ausente |
| `ATC_PROFILE_PARAMETER_MISSING` | parâmetro regional ausente (ADR-0011) |
| `ATC_NO_CONTROLLER` | nenhuma estação para o papel esperado, nem por delegação |
| `ATC_ENGINE_FAULT` | exceção interna |
| `SES_STALE_STATE` | decisão sobre versão vencida do Flight State |
| `SES_PERSISTENCE_FAILED` | falha ao gravar a sessão |
| `SES_EMERGENCY_STOP` | turno recusado depois da parada de emergência |

## 16. Cobertura dos requisitos

| IDs | Tema | Onde | Situação |
|---|---|---|---|
| FR-003, FR-006, FR-007 | Aeroporto e espaço aéreo atuais; múltiplos controladores; condução em todas as fases | 3, 4, 5 | coberto; espaço aéreo por zonas do aplicativo (ADR-0010) |
| NFR-005, NFR-007, NFR-008 | Máquinas de estados; regras operacionais; dados do simulador nas decisões | 1.1, 3, 4.3, 6 | coberto |
| NFR-010, NFR-012 | Sessão; histórico de comunicação | 2.3, 2.4, 9.3 | coberto |
| NFR-020, NFR-023, NFR-024 | Mudança de aeroporto; desvio; dessincronização | 14 itens 7, 10, 11 | coberto |
| SIM-052, DATA-038 | Procedimentos dos dados; ausente = indisponível | 7.2, 2.1 | coberto (ADR-0015) |
| ATC-008, ATC-009, ATC-061 | Estações com responsabilidade própria; não um agente único; outras estações | 4 | coberto (ATIS, AWOS, Pátio, FSS, UNICOM/AFIS, CTAF) |
| ATC-010 a ATC-016 | Clearance Delivery | 6.1, 7.1 a 7.5 | coberto; "instruções complementares" limitadas às ações do catálogo |
| ATC-017 a ATC-025 | Ground | 6.2 (com doc 07) | coberto; pushback parcial (doc 07 §3.9.3) |
| ATC-026 a ATC-033 | Tower | 6.3, 13 | coberto; separação (ATC-030) parcial sem P2 |
| ATC-034 a ATC-039 | Departure | 6.4, 5.2 | coberto |
| ATC-040 a ATC-048 | Center | 6.4, 5.1, 5.4 | **parcial**: só onde há frequência CENTER nos dados; setores por zona do aplicativo; ATC-048 (comunicação entre controladores) só como coordenação lógica interna |
| ATC-049 a ATC-058 | Approach; Arrival × Approach | 6.4, 7.8, 13; 4.1 | coberto; ATC-055 parcial sem P2; ATC-058 resolvido pelo ADR-0013 |
| ATC-059, ATC-060 | Ground após o pouso; condução ao estacionamento | 5.2, 6.2 | coberto (com doc 07) |
| ATC-062 a ATC-076 | Responsabilidade, decisão, handoff, sem troca arbitrária | 5 (com doc 06) | coberto; ATC-068 por zona do aplicativo até existir ponte (ADR-0010) |
| ATC-077 a ATC-088 | Fraseologia realista, regional, ordem, readbacks, terminologia | 11, 9 | coberto em estrutura; gabaritos FAA-EN e DECEA-PT a conferir com fontes primárias (V05-04); ATC-085 (outros idiomas) não incluído na v1 |
| ATC-089 a ATC-100 | Compreensão das transmissões do piloto | 8, 9 | coberto (NLU no doc 08) |
| ATC-101 a ATC-115 | Motor determinístico e validações | 6, 10, 13, 15 | coberto; ATC-111 (setor) por zona do aplicativo; ATC-114 parcial sem P2 |
| AI-009 a AI-011 | Separação de papéis | 4.2, 6.9 | coberto |
| TAXI-015 | Instrução de táxi transmitida | 6.2, 11 | coberto (fatos no doc 07) |
| TRF-003 | ATC usa o tráfego | 13 | coberto |

## 17. Critérios de aceitação

| Funcionalidade | Critério verificável | Tipo de teste |
|---|---|---|
| Determinismo | Mesmo instantâneo e mesma entrada produzem a mesma `EngineDecision` em 1.000 repetições | U |
| Fases | Cada transição da 3.1 é disparada por evento de cenário roteirizado, e nenhuma por saída de IA | U, S |
| Papéis | Para cada papel da 4.2, nenhuma ação proibida aparece em `allowedActions` em nenhum estado (teste por propriedade) | U |
| Invariantes | Em reprodução de voo completo, nunca há dois controladores ativos (4.4) | S |
| Origem dos valores | Todo slot crítico de toda transmissão emitida tem origem `SIM`, `APP`, `PIL` ou `EST`, e valores `SIM` existem no banco | U, S |
| Procedimentos | Aeroporto de fixture sem SID: a autorização não contém SID; com SID, a SID citada existe no banco | U |
| Handoff | Cenários: troca correta, piloto não troca (lembrete em T2), frequência errada (redirecionamento), frequência desconhecida (silêncio), ambígua (silêncio + aviso) | S |
| Delegação | Para cada linha de 5.4, fixture sem a estação produz a delegação declarada e rotulada `APP_RULE` | U |
| Cotejamento | `COMPLETE`, `MISSING`, `WRONG` e `CALLSIGN_MISMATCH` produzidos por transcrições sintéticas; duas falhas → repetição completa | U |
| Renderer | Cada ação do catálogo tem gabarito nos três perfis; slot ausente → `ATC_RENDER_SLOT_MISSING`; `GroundingSet` contém todo token do texto | U |
| ATIS | Campos indisponíveis nunca aparecem no texto; letra muda nas condições de 12.2 | U |
| Tráfego | Pista ocupada em fixture bloqueia autorizações de pista | U, S |
| Situações excepcionais | Cada linha da seção 14 tem um cenário de injeção de falha com o comportamento descrito | S, M |
| Sem IA | Voo completo de fixture com provedor de IA desligado usa só gabaritos e chega ao estacionamento | S |

## 18. Itens a validar no simulador e riscos

| ID | Item | Fase |
|---|---|---|
| V05-01 | Cobertura real de frequências CENTER, CPT e GCO nos dados padrão e em addons | 2 |
| V05-02 | Limiares de detecção de fase (3.2) com voos reais | 3, 5 |
| V05-03 | Qualidade de `AMBIENT VISIBILITY` e coerência do vento/QNH com o que o ATC nativo anuncia | 3 |
| V05-04 | Gabaritos FAA-EN e DECEA-PT contra as edições vigentes de JO 7110.65 e das publicações DECEA (não lidas: HTTP 403) | 3 |
| V05-05 | Pontos de transferência (5.2) e temporizadores T1–T3 com voos reais | 5 |
| V05-06 | Heurística de `NAME` para Pátio, AFIS e sub-posições de Approach, em vários idiomas | 5 |

**Riscos herdados:** Center esparso (o maior conflito entre o master prompt e o ADR-0001, R04 §1 item 1); excesso de silêncio percebido como defeito (mitigação: aviso do PM e da UI); perfis regionais vistos como "dado real" (mitigação: rótulo `APP_RULE`); latência da IA no ciclo de cotejamento (mitigação: cotejamento avaliado sem IA, 9.2); edições de fraseologia não confirmadas (R04 §6).

## 19. Pendências para o arquiteto-chefe

| ID | Pendência | Resolução (arquiteto-chefe, 2026-12-10) |
|---|---|---|
| P05-01 | `IAirspaceZoneProvider` e `IStationDirectory` são do doc 06 (Radio Frequency Manager/ATC Station Resolver); confirmar nomes | O doc 06 os define |
| P05-02 | Eventos do motor saem em `EngineDecision.events` e são despachados pelo Flight Session Manager com `source = "ATC Engine"`: um publicador lógico, despacho depois do estado | Aceito; compatível com 02 §4 (cada evento tem um único publicador lógico) |
| P05-03 | `monitorCommands` em `EngineDecision` para ativar o monitor de táxi (P07-03 do doc 07) | Aceito |
| P05-04 | ATC-085 (outros idiomas e variantes) fora da v1 | Aceito: fica no roadmap (doc 17) |
| P05-05 | Valores de P1 desta seção são iniciais e sem validação | Registrado; calibração na Fase 3/5 |
