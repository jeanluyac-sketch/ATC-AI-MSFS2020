# 02 — Arquitetura do sistema

**Estado: v1 (Fase 0, 2026-12-07).** Fixa os contratos comuns que todos os documentos 03–17 devem respeitar: catálogo de módulos e seus documentos donos, camadas e direção das dependências, barramento de eventos, Flight State, padrão de códigos de erro e fluxos principais. Detalhes de cada módulo ficam no documento dono. Mudanças neste documento só pelo arquiteto-chefe.

Base: ADR-0001 a ADR-0017 (`docs/ARCHITECTURAL_DECISIONS.md`), relatórios `docs/research/R01`–`R11`, requisitos `docs/architecture/01_PRODUCT_REQUIREMENTS.md` (seção 18 do master prompt: NFR de arquitetura modular).

## 1. Visão geral

Um aplicativo Windows (C#, .NET 10 LTS, x64, WPF — ADR-0014), **um processo**, executado ao lado do MSFS 2020. Núcleo orientado a eventos em processo, com um **Flight State** versionado de escritor único (ADR-0012). O simulador é a única fonte de dados operacionais (ADR-0001); a IA interpreta e redige dentro do que o motor determinístico permite, sempre validada (ADR-0003, ADR-0009).

```mermaid
flowchart LR
    subgraph SIM[MSFS 2020]
        SC[(SimConnect)]
        PK[(Pacotes instalados)]
    end
    subgraph APP[Aplicativo - processo único]
        BR[SimConnect Bridge]
        EX[Simulator Content Extractor]
        DB[(Banco operacional do simulador)]
        FSM[Flight Session Manager<br/>Flight State]
        ENG[ATC Engine + Phraseology Renderer]
        AG[ATC Agent / PM Agent]
        VAL[Transmission Validator]
        PERM[Action Permission Layer]
        AUD[STT / TTS / Radio Audio]
        UI[User Interface]
        AIPM[AI Provider Manager]
    end
    subgraph EXT[Externos opcionais]
        LLM[(Provedores de IA / modelo local)]
        TRF[(APIs de tráfego)]
        CHT[(Links de cartas)]
    end
    SC <--> BR
    PK -. metadados .-> EX
    BR --> EX --> DB
    BR --> FSM
    DB --> ENG
    FSM <--> ENG
    ENG --> AG --> VAL --> AUD
    AG <--> AIPM <--> LLM
    ENG --> PERM --> BR
    AUD --> FSM
    FSM --> UI
    TRF -.-> APP
    CHT -.-> UI
```

## 2. Catálogo de módulos

Vocabulário oficial. Os nomes vêm do master prompt (seção 18); quatro foram acrescentados pela Fase 0 e estão marcados. Cada módulo tem **um** documento dono, onde ficam responsabilidade, entradas, saídas, dependências, interfaces, eventos, dados e tratamento de falhas (formato da seção 18 do master prompt).

| # | Módulo | Camada | Doc dono | Responsabilidade em uma linha |
|---|---|---|---|---|
| 1 | SimConnect Bridge | Adaptador | 03 | Única porta para o SimConnect: conexão, requisições, Facilities, eventos; atrás de `ISimConnectBridge` |
| 2 | Aircraft State Monitor | Domínio | 03 | Converte dados brutos em `AircraftState` e `AircraftCapabilities` |
| 3 | Radio Frequency Manager | Domínio | 06 | Estado dos rádios COM (ativo, espera, transmissor, recepção) e mudanças não comandadas |
| 4 | ATC Station Resolver | Domínio | 06 | Frequência → estação, com resultado `RESOLVED`/`AMBIGUOUS`/`UNKNOWN` |
| 5 | ATC Engine | Núcleo | 05 | Máquinas de estados de fase e de controladores, regras, ações permitidas, handoff, cotejamento |
| 6 | Phraseology Renderer *(novo, ADR-0009)* | Núcleo | 05 | Gabaritos determinísticos por perfil regional (ICAO-EN, FAA-EN, DECEA-PT) |
| 7 | Transmission Validator *(novo, ADR-0009)* | Núcleo | 08 | Reextrai e confere valores críticos de toda transmissão antes do TTS |
| 8 | ATC Agent | Agente | 08 | Interpreta a transmissão do piloto e redige a resposta do controlador ativo |
| 9 | PM Agent | Agente | 08 | Copiloto: conversa, monitora, propõe transmissões e ações conforme o nível de autonomia |
| 10 | AI Provider Manager | Adaptador | 09 | Provedores, modelos por tarefa, timeout, fallback, orçamento (ADR-0008) |
| 11 | STT Engine | Adaptador | 10 | Fala → texto (`ISttEngine`) |
| 12 | TTS Engine | Adaptador | 10 | Texto → fala, voz por estação (`ITtsEngine`) |
| 13 | Radio Audio Processor | Adaptador | 10 | Cadeia de efeitos VHF e interfone |
| 14 | PTT Input Service *(novo, ADR-0016)* | Adaptador | 10 | Raw Input de teclado/HID; dois botões (rádio, interfone) |
| 15 | Airport Facilities Manager | Domínio | 07 | Modelo do aeroporto em memória a partir do banco; geometria de superfície |
| 16 | Taxiway Graph Engine | Domínio | 07 | Grafo, roteamento, instrução falável, monitor de progresso |
| 17 | Simulator Content Extractor | Domínio | 04 | Inventário, extração, proveniência, impressão digital da instalação (ADR-0007) |
| 18 | Simulator Database Manager | Adaptador | 13 | Persistência dos três armazenamentos (seção 6) e migrações |
| 19 | Optional Charts Manager | Adaptador isolado | 11 | Links de cartas por ICAO (ADR-0017); sem acesso ao banco operacional |
| 20 | Traffic Monitor | Domínio | 12 | Tráfego observado no simulador (Modo A) |
| 21 | External Traffic Provider | Adaptador | 12 | Tráfego de APIs externas (Modo B) |
| 22 | AI Traffic Injector | Domínio | 12 | Cria, move e remove objetos de IA no simulador (via Action Permission Layer) |
| 23 | Flight Session Manager | Núcleo | 02 (este) e 05 | **Único escritor** do Flight State; orquestra o turno de comunicação; sessão de voo |
| 24 | Action Permission Layer *(novo)* | Núcleo | 15 | Toda escrita no simulador passa por aqui: lista permitida, registro, limite de taxa, parada de emergência |
| 25 | User Interface | Apresentação | 14 | WPF/MVVM; lê instantâneos e envia comandos |
| 26 | Configuration Manager | Infraestrutura | 02 (este) | Configurações do usuário e `ICredentialStore` (DPAPI/Credential Manager) |
| 27 | Logging and Diagnostics | Infraestrutura | 15 | Log técnico, auditoria de decisões, histórico de voo; mascaramento |

Infraestrutura sem nome de módulo de produto: **Event Bus** (seção 4) e **Composition Root** (montagem por injeção de dependências com `Microsoft.Extensions.Hosting`).

## 3. Camadas e regras de dependência

```mermaid
flowchart TB
    P[Apresentação: User Interface]
    A[Agentes: ATC Agent, PM Agent]
    N[Núcleo: Flight Session Manager, ATC Engine, Phraseology Renderer, Transmission Validator, Action Permission Layer]
    D[Domínio: Aircraft State Monitor, Radio Frequency Manager, ATC Station Resolver, Airport Facilities Manager, Taxiway Graph Engine, Simulator Content Extractor, Traffic Monitor, AI Traffic Injector]
    AD[Adaptadores: SimConnect Bridge, AI Provider Manager, STT, TTS, Radio Audio, PTT Input, External Traffic Provider, Simulator Database Manager, Optional Charts Manager]
    I[Infraestrutura: Event Bus, Configuration Manager, Logging and Diagnostics]
    C[[Contracts: interfaces, DTOs, eventos, códigos de erro]]
    P --> C
    A --> C
    N --> C
    D --> C
    AD --> C
    C --> I
```

Regras (verificadas por teste de arquitetura de dependências na CI — doc 16):

1. **Todo módulo depende só do assembly `Contracts`** (interfaces, DTOs imutáveis, eventos, códigos de erro) e da infraestrutura. Nenhum módulo referencia a implementação de outro; a ligação é feita no Composition Root. Isso elimina dependências circulares por construção.
2. **Escrita no simulador só pelo Action Permission Layer.** A escrita fica numa interface separada, `ISimConnectCommandSink` (comandos de cockpit e operações com objetos de IA), registrada no Composition Root só para o Action Permission Layer; os demais módulos recebem apenas `ISimConnectBridge`, que é de leitura. Toda chamada leva `approvalRef` (registro de auditoria da aprovação) e só aceita comandos do catálogo fixo do doc 03. *(Emenda de 2026-12-10, pendências P03-04/P03-06.)*
3. **Flight State só é escrito pelo Flight Session Manager.** Os demais módulos publicam eventos; o Flight Session Manager os aplica e publica o novo instantâneo. O ATC Engine devolve decisões (`EngineDecision` com `stateDelta`), não altera o estado diretamente.
4. **Optional Charts Manager e External Traffic Provider não referenciam o banco operacional** nem o ATC Engine (ADR-0002, ADR-0017). Tráfego externo entra só como evento de tráfego, rotulado como externo.
5. **Agentes de IA não executam nada.** Devolvem JSON conforme contrato; o núcleo decide (ADR-0003, ADR-0009).
6. **A UI não chama módulos de domínio**; lê instantâneos (`UiSnapshot`, ≤10 Hz) e envia comandos (`IUiCommands`) — R08 seção 4.

## 4. Barramento de eventos

- Em processo, tipado, assíncrono (canais com capacidade limitada). Sem broker externo (ADR-0012).
- **Envelope comum:**

```json
{
  "eventId": "uuid",
  "type": "RadioFrequencyChanged",
  "occurredUtc": "ISO-8601",
  "source": "Radio Frequency Manager",
  "stateVersion": 1842,
  "correlationId": "uuid|null",
  "payload": { }
}
```

- **Nomes de eventos:** PascalCase, substantivo + particípio no passado (`RadioFrequencyChanged`, `StationResolved`, `TransmissionValidated`, `HandoffInstructed`). Cada documento dono lista os eventos que publica e consome; nenhum evento é publicado por mais de um módulo.
- `stateVersion` = versão do Flight State em que o emissor se baseou. Decisões calculadas sobre versão vencida são descartadas com `SES_STALE_STATE` (ADR-0012). Eventos de **observação** que não derivam do Flight State (amostras do simulador, áudio capturado, progresso de extração) levam `stateVersion: null`. *(Emenda de 2026-12-10, P03-03/P04-05.)*
- `correlationId` liga todos os eventos de um mesmo turno de comunicação (seção 7.2).
- Todo evento é gravável e reproduzível (base dos testes de cenário — doc 16). Eventos não carregam segredos nem áudio.

## 5. Flight State

Instantâneo imutável, versionado (`stateVersion` inteiro crescente), publicado pelo Flight Session Manager. Seções e módulo que as alimenta (por evento):

| Seção | Conteúdo (resumo) | Alimentada por |
|---|---|---|
| `session` | id da sessão, início, perfil regional ativo, idioma, nível de autonomia do PM | Flight Session Manager, UI |
| `connection` | estado da conexão; à parte, estado de execução do simulador (carregando, em execução, pausado); versão/build do simulador e do SimConnect | SimConnect Bridge |
| `aircraft` | `AircraftState`, `AircraftCapabilities`, callsign | Aircraft State Monitor |
| `radios[]` | `RadioState` por COM; estação resolvida por rádio | Radio Frequency Manager, ATC Station Resolver |
| `surface` | aeroporto atual, elemento de superfície (pista, taxiway, estacionamento), proximidade de hold short | Airport Facilities Manager, Taxiway Graph Engine |
| `flightPlan` | origem, destino, rota, fonte (`SimVar`/`PLN`/`User`/`Unknown`) | Aircraft State Monitor, UI |
| `phase` | fase do voo (máquina de estados — doc 05) | ATC Engine |
| `atc` | controlador ativo por rádio, autorizações vigentes, cotejamentos pendentes, handoff pendente, restrições | ATC Engine |
| `taxi` | rota atribuída, progresso, desvios | Taxiway Graph Engine |
| `traffic` | resumo do tráfego observado e injetado (referências) | Traffic Monitor, AI Traffic Injector |
| `comms` | últimas N transmissões (texto, autor, estação, horário) | Flight Session Manager |
| `ai` | provedor/modelo ativo por tarefa, modo (online/local/contingência), orçamento | AI Provider Manager |
| `database` | versão e estado de atualidade do banco operacional | Simulator Database Manager, Simulator Content Extractor |
| `alerts` | alertas ativos (mudança não comandada de rádio, banco desatualizado, estação desconhecida) | vários, via evento |

Os campos detalhados de cada seção ficam no documento dono do módulo que a alimenta. O contexto enviado à IA é **derivado** deste estado (doc 08), nunca o estado inteiro.

## 6. Armazenamentos

Três categorias de dado em quatro arquivos SQLite fisicamente separados (ADR-0001, ADR-0002, ADR-0018; detalhes no doc 13):

1. **Operacional do simulador** (`sim_ops.db`) — gerado pelo extrator; somente leitura em tempo de voo; todo registro com proveniência.
2. **Externo opcional** (`ext_optional.db`) — tráfego externo e metadados de cartas, rotulados; nunca lido pelo ATC Engine como dado de cenário.
3. **Usuário e sessão** — `user_data.db` (configurações, perfis regionais do ADR-0011, histórico permanente, auditoria) e `session_runtime.db` (temporário por voo).

Nada desses armazenamentos vai para o repositório (`CLAUDE.md`).

## 7. Fluxos principais

### 7.1 Inicialização

1. Composition Root carrega configuração e credenciais; Logging and Diagnostics inicia.
2. Simulator Database Manager abre os armazenamentos; Simulator Content Extractor compara a impressão digital da instalação e marca o banco como atual, possivelmente desatualizado ou desatualizado.
3. SimConnect Bridge tenta conectar; ao conectar, registra versão/build (`SIMCONNECT_RECV_OPEN`) e assina os grupos de dados.
4. Flight Session Manager publica o primeiro Flight State; a UI passa a exibi-lo.

### 7.2 Turno de comunicação com o ATC

```mermaid
sequenceDiagram
    participant P as Piloto
    participant PTT as PTT Input Service
    participant STT as STT Engine
    participant FSM as Flight Session Manager
    participant RES as ATC Station Resolver
    participant ENG as ATC Engine
    participant AG as ATC Agent
    participant VAL as Transmission Validator
    participant TTS as TTS Engine + Radio Audio
    P->>PTT: segura botão RÁDIO e fala
    PTT->>STT: áudio (botão = rádio)
    STT->>FSM: TranscriptReady(texto, destinatário = rádio)
    FSM->>RES: estação do rádio transmissor?
    alt UNKNOWN ou AMBIGUOUS
        FSM-->>P: silêncio no rádio + aviso do PM/UI
    else RESOLVED
        FSM->>ENG: pedido do piloto + Flight State
        ENG-->>FSM: ações permitidas, valores, gabaritos
        FSM->>AG: contexto derivado + transcrição + ações (enum)
        AG-->>FSM: resposta JSON (ADR-0009)
        FSM->>VAL: resposta + valores do motor
        alt válida
            VAL-->>FSM: ok
        else inválida (2 tentativas) ou IA indisponível
            VAL-->>FSM: usar gabarito
        end
        FSM->>ENG: aplicar ação escolhida
        ENG-->>FSM: EngineDecision(stateDelta)
        FSM->>TTS: transmissionText, voz da estação
        TTS-->>P: áudio com efeito VHF
    end
```

Regras do turno: no máximo um controlador ativo por aeronave; a estação é sempre a do rádio que transmitiu; transmissão em frequência sem estação resolvida não recebe resposta de controlador (ADR-0010, R04).

### 7.3 Comando ao cockpit (PM ou motor)

Proposta de ação → Action Permission Layer (lista permitida, nível de autonomia, limite de taxa, registro de auditoria) → `ISimConnectBridge` → confirmação por leitura do estado. O usuário pode interromper tudo a qualquer momento (parada de emergência).

## 8. Códigos de erro

Formato `DOMÍNIO_NOME` em maiúsculas com sublinhado. Prefixos reservados por domínio; cada documento dono define os seus e não usa prefixos alheios. Os códigos propostos nos relatórios de pesquisa são convertidos para este formato na consolidação.

| Prefixo | Domínio | Doc |
|---|---|---|
| `SIM_` | SimConnect Bridge, Aircraft State Monitor | 03 |
| `EXT_` | Simulator Content Extractor | 04 |
| `ATC_` | ATC Engine, Phraseology Renderer | 05 |
| `RAD_` | Radio Frequency Manager, ATC Station Resolver | 06 |
| `APT_` | Airport Facilities Manager, Taxiway Graph Engine | 07 |
| `VAL_` | Transmission Validator | 08 |
| `AGT_` | ATC Agent, PM Agent | 08 |
| `AI_` | AI Provider Manager | 09 |
| `AUD_` | STT, TTS, Radio Audio, PTT Input | 10 |
| `CHT_` | Optional Charts Manager | 11 |
| `TRF_` | Traffic Monitor, External Traffic Provider, AI Traffic Injector | 12 |
| `DB_` | Simulator Database Manager | 13 |
| `UI_` | User Interface | 14 |
| `SEC_` | Action Permission Layer, Logging and Diagnostics | 15 |
| `SES_` | Flight Session Manager | 02/05 |
| `CFG_` | Configuration Manager | 02 |

## 9. Convenções transversais

- **Unidades internas:** frequências em Hz (inteiro); distâncias em metros; altitudes em pés; velocidades em nós; ângulos em graus; massas em libras (como o SimConnect entrega); tempo em UTC. Conversão na borda do módulo que lê o dado (R01).
- **Estado de disponibilidade** de todo dado vindo do simulador: `PRESENT`, `ABSENT_IN_SIM`, `NOT_EXTRACTABLE`, `INCOMPLETE` (R02). Nunca valor padrão silencioso. O banco acrescenta `NOT_YET_EXTRACTED`, estado interno antes da primeira extração (ADR-0018).
- **Navdata de terceiros instalado no simulador** (Q-13): rótulo de origem `SIMULATOR` com a marca `TERCEIROS_NO_SIMULADOR`, nunca `EXTERNAL`; até a decisão do proprietário, os documentos operam aceitando-o com a marca.
- **Rótulo de origem** em tudo que é exibido ou falado: `SIMULATOR`, `APP_RULE` (ADR-0010, ADR-0011), `USER`, `EXTERNAL`.
- **Configuração:** nada de segredo em arquivo versionado; chaves pelo `ICredentialStore`.
- **Idioma:** documentação em pt-BR; identificadores em inglês.

## 10. Requisitos cobertos por este documento

| ID | Requisito | Onde | Situação |
|---|---|---|---|
| FR-001 | Aplicação independente, em paralelo ao simulador | 1 (processo próprio, ADR-0014) | coberto; impacto no simulador medido na Fase 9 (doc 16) |
| NFR-006, NFR-013 | Sistema de eventos; arquitetura orientada a eventos | 4, 5 (ADR-0012) | coberto |
| NFR-039 | Arquitetura modular | 2 (catálogo com documento dono por módulo) | coberto |
| NFR-040 | Contratos entre módulos | 3 regra 1 (assembly `Contracts`), 4, 8 e documentos donos | coberto |
| NFR-041 | Sem dependências circulares | 3 (camadas, só `Contracts`, teste de dependências na CI — doc 16) | coberto |

## 11. Pendências deste documento

- Campos detalhados de cada seção do Flight State: nos documentos donos (05–13).
- Teste de viabilidade do cliente SimConnect (ADR-0014) pode mudar a parte interna do SimConnect Bridge, não seus contratos.
- Requisitos de desempenho com limiares (NFR da seção 17): a definir depois das medições da Fase 1 (doc 16).
