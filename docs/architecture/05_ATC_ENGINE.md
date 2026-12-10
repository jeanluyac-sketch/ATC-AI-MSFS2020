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
- **Dependências.** Só interfaces de `Contracts`. Não lê `ext_optional.db` nem o Optional Charts Manager (02 §3 regra 4, §6). Não recebe `ISimConnectBridge` nem `ISimConnectCommandSink` (02 §3 regra 2): quando um valor do motor precisa ir ao cockpit (p.ex. o PM sintonizar a frequência do handoff), o motor só preenche os argumentos de um `CommandRequest` (doc 03 §3.8.5), que segue para o Action Permission Layer (doc 15).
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
