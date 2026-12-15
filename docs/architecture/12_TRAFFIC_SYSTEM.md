# 12 — Tráfego: leitura e injeção opcional

## 1. Cabeçalho

- **Estado:** v1 (Fase 0, consolidação C6, 2026-12-10), escrito pelo arquiteto-chefe. Sem código de aplicação.
- **Módulos donos:** Traffic Monitor, External Traffic Provider e AI Traffic Injector (02 §2, linhas 20 a 22).
- **Fontes:** `R07_TRAFFIC.md` (principal: §1, §2 Q01–Q09, §3, §4, §5); `R01_SIMCONNECT_SDK.md` §5 (notas do SDK 0.20.1 sobre a pasta de trabalho; `AI TRAFFIC *` legado); ADR-0001, ADR-0012, **ADR-0019** (itens 1–4 aprovados; item 5, opção paga, decisão do proprietário); 02 §3 regras 2 e 4; docs 03 §3.15, 05 §13, 13.
- **Convenções:** termos e cotas de provedores na data da consulta do R07 (2026-12-07), a reconferir; valores sem fonte são "valor inicial proposto, a calibrar".
- **Requisitos cobertos (38; seção 9):** FR-012; DATA-055; ATC-114; TRF-001 a TRF-034; SEC-003.

### 1.1 Regras

1. **Tráfego real é exceção expressa do master prompt** (seção 12): entra só como tipo separado (`ExternalTrafficTrack`), com origem `EXTERNAL` e proveniência; nunca alimenta aeroportos, pistas, frequências ou procedimentos (ADR-0001; R07 §2 Q09).
2. **Provedor separado do ATC** (TRF-034): o ATC Engine só vê `TrafficContact`, sem saber de que provedor veio.
3. **Só APIs oficiais, sem raspagem** (SEC-003; TRF-010).
4. **Injeção é totalmente opcional** (TRF-032) e toda escrita no simulador passa pelo Action Permission Layer (02 §3 regra 2).
5. **Tráfego nativo não é controlado:** o aplicativo só observa e informa; não remove nem instrui aeronaves que não criou (ADR-0019 item 1).

## 2. Módulos donos

### 2.1 Traffic Monitor (Modo A e quadro unificado)

- **Responsabilidade.** Observar o tráfego do simulador e montar o **quadro de tráfego** (`TrafficPicture`) com contatos nativos e injetados, deduplicados, para o ATC Engine, o PM, a UI e o Flight State (TRF-002, TRF-003).
- **Entradas.** `SimConnect_RequestDataOnSimObjectType` por raio (até 200 km) e tipo (`AIRCRAFT`, `HELICOPTER`); eventos de sistema `ObjectAdded`/`ObjectRemoved` (doc 03, `SimSystemEventReceived`); SimVars de identificação (`ATC ID`, `ATC AIRLINE`, `ATC FLIGHT NUMBER`, `ATC TYPE`, `ATC MODEL`) e, se úteis, `AI TRAFFIC *` (legado); lista de objetos criados pelo injetor (2.3). DOCUMENTADO, 2020 confirmado (R07 §1 item 4).
- **Saídas.** `TrafficContact[]`; seção `traffic` do Flight State; eventos de 3.6.
- **Falhas.** Dados de identificação ausentes → campos `null` com estado indisponível (ADR-0001); multiplayer: contatos marcados `confidence=LOW` (relatos de dados inválidos, R07 §1 item 4).

### 2.2 External Traffic Provider (Modo B)

- **Responsabilidade.** Buscar aeronaves próximas em APIs oficiais, normalizar, validar e entregar `ExternalTrafficTrack` (TRF-004 a TRF-017).
- **Entradas.** Posição da aeronave; configuração (provedor, raio, período); chave do usuário quando exigida (só pelo `ICredentialStore`).
- **Saídas.** `TrafficSnapshotReceived` com trilhas; `TrafficProviderFailed`.
- **Dependências.** HTTP; `ICredentialStore`. **Nunca** referencia o banco operacional nem o ATC Engine (02 §3 regra 4).
- **Falhas.** 429 → respeita `Retry-After`; erro repetido → para de consultar até nova configuração (requisições inválidas em laço podem causar bloqueio de IP, R07 §4).

### 2.3 AI Traffic Injector

- **Responsabilidade.** Criar, mover e remover objetos de IA que representam trilhas externas, com interpolação, limites e limpeza (TRF-018 a TRF-031).
- **Entradas.** Trilhas externas deduplicadas; tabela de mapeamento de modelos; limites configurados.
- **Saídas.** `CommandRequest` de operações com objetos de IA ao Action Permission Layer (doc 15), que usa `ISimConnectCommandSink`; eventos `InjectedAircraftCreated`/`Removed`.
- **Falhas.** `CREATE_OBJECT_FAILED`, limite de requisições, modelo inexistente → trilha descartada com código (3.7); nunca tenta repetidamente em laço.

## 3. Contratos técnicos

### 3.1 Modos (TRF-001, TRF-031 a TRF-033)

| Modo | Nativo | Externo injetado | Observação |
|---|---|---|---|
| `NATIVE_ONLY` (padrão) | observado | não | — |
| `INJECTED_ONLY` | o usuário desliga o tráfego no simulador | sim | o aplicativo não consegue ler a configuração de tráfego do simulador (R07 §1 item 5): o modo é uma escolha explícita, com instrução na UI |
| `MIXED_WITH_DEDUP` | observado | sim, sem os que coincidem com nativos | dedup por observação (3.4) |
| `OFF` | não usado pelo ATC | não | — |

"Duas modalidades independentes" (TRF-001) é atendido por modos que podem ser usados isoladamente; o modo misto existe porque o master prompt também pede proteção contra duplicação (contradição apontada na extração de requisitos, resolvida assim). Multiplayer detectado → injeção desligada automaticamente (requisito derivado do R07).

### 3.2 Provedores (ADR-0019 item 3; R07 §3.2)

| Provedor | Uso | Condições (R07, 2026-12-07) |
|---|---|---|
| **adsb.fi** | padrão | sem chave; consulta por posição e raio até 250 NM; 1 requisição/s; "uso pessoal e não comercial"; atribuição obrigatória; pode suspender o acesso |
| **adsb.lol** | alternativa | dados ODbL 1.0; 500 requisições/dia sem chave, 1.000 com chave gratuita; código da API arquivado |
| ADS-B Exchange Community API | opção paga (**decisão do proprietário**, ADR-0019 item 5) | US$ 10/mês, 10.000 requisições/mês, chave do usuário |
| OpenSky Network | **não usar** | licença cobre pesquisa/educação, testes comerciais internos e governo — "nenhum outro uso" |
| Flightradar24, airplanes.live | **não usar** até ler os termos | termos não abertos (403) |

Um único adaptador atende adsb.fi, adsb.lol e ADS-B Exchange v2 (formatos compatíveis). Período de consulta padrão 8–10 s, nunca abaixo do limite do provedor. A UI mostra a atribuição e pede **aceite explícito** dos termos antes de ligar o Modo B.

### 3.3 Validação e normalização

- Rejeitar latitude/longitude fora de faixa, velocidades negativas, posição mais velha que o TTL (valor inicial proposto 60 s).
- Sanear `callsign` (comprimento, caracteres permitidos) antes de qualquer uso — inclusive porque o texto pode chegar à IA como dado (doc 08 §3.10).
- `registration` até 12 caracteres (limite de tailnumber da criação de objeto, R07 §4).
- Raio limitado a 250 NM e à cota do provedor.
- Deduplicar por `icao24`.

### 3.4 Deduplicação com o tráfego nativo

Uma trilha externa é suprimida (ou o objeto injetado é removido) quando coincide com um contato nativo: mesma matrícula ou mesmo indicativo quando ambos existem; senão, posição a menos de 0,5 NM e 500 ft com proa e velocidade compatíveis por 10 s (valores iniciais propostos, a calibrar). Contatos criados pelo próprio injetor são reconhecidos pelo `ObjectID` e nunca contam como nativos.

### 3.5 Injeção e movimento (ADR-0019 item 2; R07 §3.1)

1. **Mapeamento de modelo** (TRF-027): tipo ICAO e companhia → título de aeronave **instalada**; regra de fallback por categoria (por exemplo, jato médio genérico instalado); sem título compatível → `TRF_MODEL_NOT_FOUND`, trilha não injetada. A lista de títulos vem da instalação do usuário (doc 04) e fica em cache em `ext_optional.db`.
2. **Criação:** `SimConnect_AICreateNonATCAircraft` com posição inicial; guarda o `ObjectID` recebido.
3. **Controle:** `SimConnect_AIReleaseControl` e eventos de congelamento (`FREEZE_*_SET`) para que a IA do simulador não dirija o objeto.
4. **Movimento:** buffer de amostras com atraso de interpolação (valor inicial proposto 20–40 s; injetores maduros usam até 90 s, R07 §1 item 9); interpolação/extrapolação a 10–20 Hz; escrita de posição por `SetDataOnSimObject` com `INITPOSITION` (documentado como capaz de "mover incrementalmente" objetos não-usuário).
5. **Alternativas:** waypoints (`SetDataOnSimObject` com plano) só se a escrita periódica mostrar tremor ou custo inaceitável (EXPERIMENTAL); `AICreateParkedATCAircraft` opcional para aeronaves estacionadas; `AICreateEnrouteATCAircraft` descartado para trilhas reais (exige `.pln` na pasta de trabalho, segundo as notas 0.20.1, e ignora a trilha).
6. **Limites:** teto de objetos simultâneos (valor inicial proposto 20, configurável); a documentação 2020 só fixa 1.000 requisições simultâneas por conexão (`TOO_MANY_REQUESTS`); relatos de excesso de objetos causando objetos invisíveis e queda de desempenho (R07 §1 item 7).
7. **Limpeza:** remover (`SimConnect_AIRemoveObject`, só para objetos do próprio cliente) quando a trilha some por mais que o TTL, sai do raio, o modo muda, chega `FlightLoaded`, ou o aplicativo fecha.
8. **Qualidade:** ADS-B chega a cada 10–30 s, sem atitude, trem ou flaps, com cobertura fraca no solo; tipo e matrícula podem estar errados (R07 §1 item 9). O objeto injetado é aproximação, não réplica.

### 3.6 Contratos e eventos

```text
interface ITrafficProvider { string Id; TrafficProviderInfo Info; Task<TrafficSnapshot> GetAsync(GeoCircle area, CancellationToken ct); }
interface ITrafficPicture  { IReadOnlyList<TrafficContact> Contacts(); }        # consumido pelo ATC Engine (doc 05 §13)
interface ITrafficInjector { void Apply(TrafficSnapshot s); void RemoveAll(string reason); }
```

```json
{
  "ExternalTrafficTrack": { "source": "adsb.fi", "fetchedAt": "ISO-8601", "icao24": "a1b2c3",
    "callsign": "ABC123", "registration": "N12345", "icaoType": "B738",
    "lat": 0.0, "lon": 0.0, "altBaroFt": 0, "groundSpeedKt": 0, "trackDeg": 0, "verticalRateFpm": 0,
    "onGround": false, "positionAgeSec": 0, "positionSource": "ADSB|MLAT|OTHER", "origin": "EXTERNAL" },
  "TrafficContact": { "id": "tc-0001", "origin": "SIM_NATIVE|EXTERNAL|INJECTED",
    "callsign": null, "type": null, "lat": 0.0, "lon": 0.0, "altFt": 0, "gsKt": 0, "trackDeg": 0,
    "onGround": false, "confidence": "HIGH|MEDIUM|LOW", "lastSeen": "ISO-8601" }
}
```

| Evento | Publicador |
|---|---|
| `NativeTrafficObserved` (adicionado/removido) | Traffic Monitor |
| `TrafficPictureUpdated` | Traffic Monitor |
| `TrafficSnapshotReceived`, `TrafficProviderFailed` | External Traffic Provider |
| `InjectedAircraftCreated`, `InjectedAircraftRemoved` | AI Traffic Injector |
| `TrafficModeChanged` | Traffic Monitor (a partir da configuração) |

### 3.7 Códigos de erro (`TRF_`)

`TRF_PROVIDER_RATE_LIMITED`, `TRF_PROVIDER_AUTH`, `TRF_PROVIDER_UNAVAILABLE`, `TRF_TERMS_NOT_ACCEPTED`, `TRF_INJECT_CREATE_FAILED`, `TRF_INJECT_TOO_MANY_REQUESTS`, `TRF_MODEL_NOT_FOUND`, `TRF_OUTSIDE_AREA`, `TRF_MULTIPLAYER_DETECTED`.

### 3.8 Uso pelo ATC

O ATC Engine usa `TrafficContact` para pista ocupada, final curta, informação de tráfego, separação e sequenciamento (doc 05 §13; ATC-114). Contatos `EXTERNAL` aparecem só em informação de tráfego com rótulo; o motor não emite instruções a nenhum contato.

## 4. Diagrama

Fluxo de injeção (R07 §4, adaptado):

```mermaid
flowchart TD
    CFG[Configuração: modo e limites] --> TM
    PROV[External Traffic Provider: adsb.fi / adsb.lol / ADS-B Exchange, HTTPS] -->|ExternalTrafficTrack| NORM[Validação e dedup por icao24]
    NORM --> BUF[Buffer com atraso de interpolação]
    SB[SimConnect Bridge: ObjectAdded/Removed e dados por tipo] --> TM[Traffic Monitor: TrafficPicture]
    NORM --> TM
    TM -->|TrafficContact| ATC[ATC Engine: só consciência situacional]
    TM --> DEDUP{Coincide com nativo?}
    DEDUP -- sim --> DROP[Suprimir ou remover]
    DEDUP -- não --> MAP[Mapeamento de modelo instalado]
    MAP --> APL[Action Permission Layer]
    APL --> CREATE[AICreateNonATCAircraft]
    CREATE --> REL[AIReleaseControl + congelamento]
    BUF --> INTERP[Interpolação 10-20 Hz]
    REL --> LOOP[SetDataOnSimObject INITPOSITION]
    INTERP --> LOOP
    LOOP --> TTL{Sem dados além do TTL ou fora do raio?}
    TTL -- sim --> RM[AIRemoveObject]
    TTL -- não --> LOOP
```

## 5. Critérios de aceitação

| Critério | IDs |
|---|---|
| Em reprodução, contatos nativos adicionados/removidos aparecem e somem do quadro | TRF-002, TRF-003 |
| Com o modo `OFF` ou `NATIVE_ONLY`, nenhum objeto é criado | FR-012, TRF-032 |
| Trilhas de fixture inválidas são rejeitadas; `callsign` saneado | TRF-010 a TRF-016 |
| Dublê de provedor com 429 respeita `Retry-After` e não entra em laço | TRF-010 |
| Dedup suprime trilha coincidente com contato nativo | TRF-024, TRF-031 |
| Teto de objetos nunca é ultrapassado; objetos órfãos são removidos ao fechar | TRF-028, TRF-030 |
| Teste de dependência: provedor não referencia banco operacional nem ATC Engine | TRF-034 |
| Modo B exige aceite de termos antes da primeira consulta | TRF-010 |
| Pista ocupada por contato bloqueia autorizações de pista (doc 05) | ATC-114 |

## 6. Itens a validar no simulador

| ID | Item | Fase |
|---|---|---|
| V12-01 | Identificação real de tráfego de IA (SimVars `ATC *`, `AI TRAFFIC *`) | 8 |
| V12-02 | Suavidade e custo da escrita periódica de posição; tremor | 8 |
| V12-03 | Teto prático de objetos sem perda de desempenho | 8 |
| V12-04 | `AIReleaseControl` + congelamento evitando que a IA do simulador mova o objeto | 8 |
| V12-05 | Tráfego multiplayer pelo SimConnect | 8 |

## 7. Riscos

Termos de provedores mudam; dados reais defasados e sem atitude; consumo do simulador com muitos objetos; possível tremor; mapeamento de modelos limitado ao que o usuário instalou.

## 8. Pendências para o arquiteto-chefe

| ID | Pendência | Resolução (2026-12-10) |
|---|---|---|
| P12-01 | TRF-001 × proteção contra duplicação: resolvido com modos explícitos e modo misto deduplicado | Aceito |
| P12-02 | Opção paga ADS-B Exchange | Decisão do proprietário (STATUS) |

## 9. Cobertura dos requisitos

| IDs | Onde | Situação |
|---|---|---|
| FR-012, TRF-001, TRF-004, TRF-031 a TRF-033 | 3.1 | coberto |
| TRF-002, TRF-003, ATC-114 | 2.1, 3.8 | coberto; identificação a validar |
| TRF-005 a TRF-010, SEC-003 | 3.2, 3.3 | coberto (FR24 e OpenSky avaliados e não usados) |
| TRF-011 a TRF-017 | 2.2, 3.3, 3.6 | coberto |
| TRF-018 a TRF-030 | 3.5 | coberto; parâmetros a calibrar |
| TRF-034 | 1.1, 5 | coberto |
| DATA-055 | 3.5 item 1, doc 13 | coberto (`ext_optional.db`) |
