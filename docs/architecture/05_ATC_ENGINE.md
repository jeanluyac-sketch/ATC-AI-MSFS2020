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
