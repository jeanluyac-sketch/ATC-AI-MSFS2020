# 06 — Rádio e roteamento por frequência

## 1. Cabeçalho

- **Estado:** v1 (Fase 0, consolidação C1, 2026-12-10), escrito pelo arquiteto-chefe. Documento técnico sem código de aplicação. Os contratos comuns de `02_SYSTEM_ARCHITECTURE.md` não são alterados aqui; o que parece pedir mudança está na seção 8.
- **Módulos donos:** Radio Frequency Manager e ATC Station Resolver (02 §2, linhas 3 e 4). Também define `IStationDirectory` e `IAirspaceZoneProvider`, usados pelo ATC Engine (doc 05, pendência P05-01).
- **Fontes:** `R04_ATC_ARCHITECTURE.md` §2 Q01, Q02, Q03, Q04 (principal); `R01_SIMCONNECT_SDK.md` §Q04, §Q08, §Q11; `03_SIMCONNECT_INTEGRATION.md` §3.6, §3.8.3, §3.12, §3.13, §3.14 (forma dos dados de rádio, comandos, ATC nativo, evento `RadioSampleReceived`); `05_ATC_ENGINE.md` §4, §5 (controladores, handoff, delegação); ADR-0001, 0003, 0004, 0009, 0010, 0012, 0013, 0016.
- **Convenções:** categorias `DOCUMENTADO`, `COMPROVADO`, `POSSÍVEL`, `EXPERIMENTAL`, `INDISPONÍVEL`, `PROPOSTA`; `2020 confirmado` como em R01. Todo número sem fonte oficial é "valor inicial proposto (fonte), a calibrar". Frequências em Hz inteiros (02 §9). Eventos de observação do simulador com `stateVersion: null` (02 §4).
- **Requisitos cobertos (40; status na seção 9):** FR-005; NFR-019; SIM-025, SIM-027 a SIM-039, SIM-044; ATC-001 a ATC-007, ATC-015, ATC-033, ATC-039, ATC-047, ATC-057, ATC-059, ATC-062, ATC-069 a ATC-073, ATC-075, ATC-076, ATC-113; PM-022. Compartilhados: SIM-0xx com o doc 03 (leitura bruta); ATC-015 a ATC-113 com o doc 05 (decisão do motor); PM-022 com o doc 08.

### 1.1 Princípios

1. A estação de uma transmissão é **sempre** a do rádio que transmitiu, resolvida a partir dos dados do simulador (ADR-0004, ATC-001, ATC-004).
2. Uma frequência sozinha não identifica uma estação no mundo: a resolução combina frequência, posição, alcance, aeroporto, tipo e o que o próprio simulador já identificou (master prompt §3.3; ATC-005, ATC-006).
3. Sem certeza, o resultado é `AMBIGUOUS` ou `UNKNOWN` e **nenhum controlador responde** (ATC-007; 02 §7.2). Nunca se escolhe em silêncio nem se inventa estação ou frequência (ATC-003).
4. O aplicativo **observa** o rádio; só o muda por comando aprovado pelo Action Permission Layer (02 §3 regra 2).

## 2. Módulos donos

### 2.1 Radio Frequency Manager

- **Responsabilidade.** Interpretar as amostras de rádio do simulador (doc 03) e manter o estado de domínio de cada COM: ativa, espera, transmissor selecionado, apto a receber, espaçamento, transponder (SIM-039); detectar mudanças de frequência e de transmissor e publicar os eventos de rádio de domínio; detectar **mudanças não comandadas** (ATC nativo, copiloto IA) e conduzir o checklist de configuração (3.8); calcular a **zona lógica** da aeronave (`IAirspaceZoneProvider`, 3.7).
- **Entradas.** `RadioSampleReceived` (doc 03 §3.14); `SimCommandExecuted` (doc 03) para reconhecer mudanças feitas pelo próprio aplicativo; `AircraftStateUpdated` (posição, altitude, `onGround`) para zonas; `AircraftCapabilitiesDiscovered` (rádios existentes, validação por ação do usuário); configuração (respostas do checklist).
- **Saídas.** Seção `radios[]` do Flight State (via Flight Session Manager); eventos de 3.10; `AirspaceZone` sob consulta.
- **Dependências (só via `Contracts`).** `IStationDirectory` (para o alcance usado nas zonas de Center), `IConfigurationProvider`. Não escreve no simulador.
- **Interfaces expostas.** `IRadioStateView`, `IAirspaceZoneProvider` (3.9).
- **Eventos publicados.** `RadioFrequencyChanged`, `StandbyFrequencyChanged`, `TransmitRadioChanged`, `RadioStatusChanged`, `SquawkChanged`, `UncommandedRadioChangeDetected`, `AirspaceZoneChanged`.
- **Eventos consumidos.** `RadioSampleReceived`, `SimCommandExecuted`, `AircraftStateUpdated`, `AircraftCapabilitiesDiscovered`, `AircraftSwitched`, `SimConnectionStateChanged`.
- **Dados usados.** Amostras do simulador; nenhum dado externo.
- **Tratamento de falhas.**

| Falha | Comportamento |
|---|---|
| Amostra com `status` diferente de `OK` ou rádio inexistente | rádio marcado inapto; `RadioStatusChanged`; nenhuma resolução para ele (NFR-019) |
| Frequência fora da banda 118,000–136,975 MHz | `RAD_FREQUENCY_OUT_OF_BAND`; tratada como inválida |
| Canal de 8,33 kHz com leitura não validada (doc 03 D03-03) | estado mantido com `confidence=Low`; resolução continua, com penalidade (3.4) |
| Amostras ausentes (desconexão) | último estado com `stale=true`; nenhuma resolução nova |

### 2.2 ATC Station Resolver

- **Responsabilidade.** Resolver, para cada rádio, qual estação dos dados corresponde à frequência ativa, com resultado `RESOLVED`, `AMBIGUOUS` ou `UNKNOWN` e um nível de confiança (FR-005, ATC-004 a ATC-007); registrar a escolha do usuário quando ele desfaz uma ambiguidade; oferecer o diretório de estações (`IStationDirectory`) ao ATC Engine.
- **Entradas.** Estado dos rádios (2.1); posição e altitude da aeronave; banco operacional (frequências por aeroporto com `TYPE`, Hz, `NAME`, posição do aeroporto ou da torre; doc 13); contexto do motor (handoff pendente e estação esperada, via `IClearanceView`/Flight State, doc 05 §15.8); escolha do usuário pela UI.
- **Saídas.** `StationResolution` por rádio; eventos `StationResolved`, `FrequencyUnresolved`, `FrequencyAmbiguous`, `StationDisambiguatedByUser`.
- **Dependências (só via `Contracts`).** `ISimulatorDatabase` (leitura), `IRadioStateView`, `IClearanceView`. Sem IA: a resolução é inteiramente determinística.
- **Interfaces expostas.** `IAtcStationResolver`, `IStationDirectory` (3.9).
- **Dados usados.** Tabela de frequências e aeroportos do `sim_ops.db` (ADR-0018), com proveniência; a marca `TERCEIROS_NO_SIMULADOR` é preservada (02 §9).
- **Tratamento de falhas.**

| Falha | Comportamento |
|---|---|
| Banco ausente ou `NOT_YET_EXTRACTED` | todas as resoluções `UNKNOWN(reason=NO_DATABASE)`; aviso para extrair (doc 04) |
| Banco possivelmente desatualizado | resolve normalmente; `confidence` rebaixada um nível; a UI mostra o estado do banco |
| Nenhuma estação no alcance | `UNKNOWN(reason=NO_STATION_IN_RANGE)` |
| Empate ou margem pequena | `AMBIGUOUS` com candidatas (3.5) |

## 3. Contratos técnicos

### 3.1 Estado de domínio de cada rádio (SIM-039)

O master prompt pede distinguir frequência ativa, frequência em espera, rádio selecionado para transmissão e rádio apto a receber (§3.3). A partir do `RadioState` do doc 03 §3.8.3:

| Conceito | Regra (PROPOSTA) | SimVars (doc 03 §3.6) |
|---|---|---|
| Frequência ativa | `activeHz` | `COM ACTIVE FREQUENCY` |
| Frequência em espera | `standbyHz` | `COM STANDBY FREQUENCY` |
| Rádio transmissor | o COM indicado por `PILOT TRANSMITTER TYPE`; se o rádio indicado não estiver apto, **nenhum** transmissor válido | `PILOT TRANSMITTER TYPE`, `COM TRANSMIT` |
| Apto a receber | `available` e `status=OK` e (`receiving` ou `receiveAll`) | `COM AVAILABLE`, `COM STATUS`, `COM RECEIVE`, `COM RECEIVE ALL` |
| Apto a transmitir | `available` e `status=OK` e é o transmissor selecionado | idem |

- A relação entre `COM TRANSMIT` (painel de áudio) e `PILOT TRANSMITTER TYPE` não está documentada; até a validação (V06-02), o transmissor é `PILOT TRANSMITTER TYPE`, e `COM TRANSMIT` só serve de conferência: divergência entre os dois gera `confidence=Low`.
- **PTT do aplicativo × rádio do cockpit:** o botão de PTT de rádio (ADR-0016) envia a fala pelo **rádio transmissor do cockpit**. Sem transmissor válido, a transmissão não vai a nenhum controlador (`RAD_NO_TRANSMITTER`) e o PM/UI avisam.
- **Escuta:** transmissões de controlador só são reproduzidas se o rádio daquela frequência estiver apto a receber; o volume vem de `COM VOLUME` (doc 10).

### 3.2 Canais: 25 kHz e 8,33 kHz

- O Radio Frequency Manager guarda a frequência em **Hz inteiros** lida conforme D03-03 do doc 03.
- `normalizeChannel(hz, spacingMode)`: em 25 kHz, arredonda ao múltiplo de 25 kHz mais próximo; em 8,33 kHz, mapeia para o canal de 8,33 kHz mais próximo. A **tabela de canais de 8,33 kHz** (a correspondência entre o número exibido com três decimais e a frequência real) não foi lida em fonte oficial nesta fase; a implementação a constrói a partir da documentação ICAO aplicável e a cobre com testes (V06-01). Até lá, canais de 8,33 kHz saem com `confidence=Low`.
- Na comparação com o banco, a tolerância é **meio canal** do espaçamento do rádio.
- Leitura falada do canal: doc 05 §11.3.

### 3.3 Diretório de estações

Cada frequência do banco vira uma `Station`:

```json
{
  "stationId": "XXXX:TOWER:118700000",
  "airportIcao": "XXXX", "facilityType": "TOWER",
  "frequencyHz": 118700000, "name": "XXXX Tower",
  "role": "TOWER", "subPosition": null,
  "position": { "lat": 0.0, "lon": 0.0, "source": "AIRPORT_REFERENCE|TOWER" },
  "rangeNm": 30, "rangeSource": "APP_RULE",
  "roleInference": "BY_TYPE|BY_NAME_HEURISTIC|DELEGATED",
  "provenance": { "runId": 7, "confidence": "MEDIUM", "thirdPartyNavdata": false },
  "origin": "SIMULATOR"
}
```

- **Papel a partir do tipo** (`FREQUENCY.TYPE`, Facilities 2020; R04 §2 Q01): ATIS(1)→`ATIS`; MULTICOM(2), UNICOM(3), CTAF(4)→papéis de mesmo nome; GROUND(5)→`GROUND`; TOWER(6)→`TOWER`; CLEARANCE(7), CPT(14), GCO(15)→`CLEARANCE`; APPROACH(8)→`APPROACH`; DEPARTURE(9)→`DEPARTURE`; CENTER(10)→`CENTER`; FSS(11)→`FSS`; AWOS(12), ASOS(13)→`AWOS`.
- **Papel por heurística de `NAME`** (`EXPERIMENTAL`, R04 §2 Q01): Pátio ("Apron", "Ramp", "Pátio") sobre GROUND; AFIS/"Rádio" ("Radio", "Rádio", "Information", "AFIS") sobre UNICOM/CTAF/FSS; sub-posições de Approach ("Arrival", "Director", "Final") sobre APPROACH (ADR-0013). Só vale se o termo for inequívoco; senão fica o papel do tipo, e `roleInference=BY_TYPE`.
- **Alcance** (regra do aplicativo, R04 §2 Q03): horizonte rádio d(NM) ≈ 1,23 × (√h_aeronave_ft + √h_estação_ft), limitado por teto por papel: Ground/Clearance/Pátio 15 NM; Tower 30 NM; ATIS/AWOS 60 NM; Approach/Departure 80 NM; Center 250 NM (valores iniciais propostos, R04, a calibrar). A altura da estação, sem dado, é a elevação do aeroporto.
- Todas as estações têm origem `SIMULATOR`; papéis por delegação (doc 05 §5.4) aparecem como `DELEGATED` e `APP_RULE`.

### 3.4 Resolução frequência → estação

Insumos (R04 §2 Q03): estado do rádio (3.1); o que o simulador já resolveu (`identActive`, `typeActive`, `stationLatLonAlt`, com sentinela quando a estação não é aeroporto); posição, altitude e `onGround` da aeronave; diretório de estações (3.3); handoff pendente e estação esperada (doc 05 §5.3).

```text
function resolve(radio) -> StationResolution                       # R04 §2 Q03, adaptado
    if not receivable(radio): return UNKNOWN(RADIO_NOT_RECEIVING)     # 3.1
    if radio.activeHz out of band: return UNKNOWN(FREQUENCY_INVALID)
    ch    = normalizeChannel(radio.activeHz, radio.spacingMode)       # 3.2
    cands = directory.byFrequency(ch, tolerance = halfChannel)
    cands = [c for c in cands if inRange(c, aircraft)]                # 3.3, alcance
    if cands is empty: return UNKNOWN(NO_STATION_IN_RANGE)
    for c in cands:
        s = 0
        s += 40 if simIdentMatches(radio.identActive, c)              # o simulador já resolveu
        s += 20 if simTypeMaps(radio.typeActive, c.role)
        s += 15 if radio.stationLatLonAlt and dist(radio.stationLatLonAlt, c.position) < 2 NM
        s += 15 if c == expectedHandoffTarget
        s += 10 * proximityScore(c)                                   # 0..1, mais próxima = 1
        s += 5  if roleFitsPhase(c.role, phase)
        s -= 30 if c.role == CENTER and not centerZoneOk(c)          # 3.7
        s -= 10 if radio.confidence == Low                            # 8,33 kHz não validado
        c.score = s
    (best, second) = top2(cands)
    if best.score >= 60 and (second is null or best.score - second.score >= 15):
        return RESOLVED(best, confidenceFrom(best.score))
    return AMBIGUOUS(sortedByScore(cands))
```

- Pesos e limiares (40/20/15/15/10/5/−30, aceite em 60 com margem de 15) são valores iniciais propostos do R04 §2 Q03, a calibrar (V06-03).
- `simIdentMatches`: `identActive` igual ao ICAO do aeroporto da estação ou contido no `NAME`. `simTypeMaps`: `GND`→`GROUND`, `TWR`→`TOWER`, `CLR`→`CLEARANCE`, `APPR`→`APPROACH`, `DEP`→`DEPARTURE`, `ATIS`, `AWS`→`AWOS`, `UNI`, `CTAF`, `FSS`. O simulador não tem string para Center (R01 §Q04): Center nunca ganha esses pontos.
- `confidenceFrom`: `HIGH` com 80 ou mais pontos, `MEDIUM` de 60 a 79 (valores iniciais propostos).
- A resolução roda a cada mudança de frequência ativa, de transmissor, de zona e a cada 5 s em voo (para o alcance), e publica evento só quando o resultado muda.
- A IA não participa: a resolução é inteiramente determinística (ADR-0003).

**Emenda de 2026-12-24 (v0.1).** Uma única candidata no alcance, sem informação contrária do simulador (`identActive` de outro aeroporto ou `typeActive` de outro papel), resolve com `confidence=MEDIUM`, mesmo abaixo de 60 pontos: não há com quem confundi-la, e exigir a confirmação deixaria o rádio mudo em aeronaves que não informam a estação. Para `CENTER`, que o simulador nunca identifica, `centerZoneOk` vale +60 no lugar dessas confirmações, também quando ela é a estação esperada ou a ativa. Dois Centers com pontuação próxima continuam `AMBIGUOUS`.

### 3.5 Frequências reutilizadas e ambiguidade

- A mesma frequência em vários aeroportos é resolvida por alcance, distância e confirmação do simulador (ATC-005). Com margem pequena entre as duas melhores, o resultado é `AMBIGUOUS`: nenhum controlador responde e o PM ou a UI dizem "frequência compartilhada por X e Y" (R04 §2 Q03).
- **Escolha do usuário:** a UI (doc 14) lista as candidatas **dos dados**; o usuário pode escolher uma. A escolha vale para aquele rádio enquanto a frequência e a vizinhança não mudarem (sair do alcance ou trocar a frequência a desfaz), é publicada como `StationDisambiguatedByUser` e fica registrada como escolha, não como certeza (`confidence=USER`).
- Nunca se escolhe em silêncio (ATC-007; ADR-0001).

### 3.6 Troca de frequência e handoff

A decisão de **quando** transferir e **para quem** é do ATC Engine (doc 05 §5.2). Este documento cuida de reconhecer a troca no cockpit e de classificar o que aconteceu (ATC-002, ATC-075, ATC-076).

```mermaid
flowchart TD
    A[RadioSampleReceived] --> B{Frequência ativa ou transmissor mudou?}
    B -- não --> Z[Sem evento]
    B -- sim --> C{Mudança feita por comando do app?}
    C -- sim --> D[RadioFrequencyChanged commanded=true]
    C -- não --> E{Detector: ação do usuário ou mudança não comandada?}
    E -- não comandada --> F[UncommandedRadioChangeDetected + aviso]
    E -- usuário --> G[RadioFrequencyChanged commanded=false]
    D --> H[Resolver estação do rádio]
    G --> H
    H --> I{Resultado}
    I -- RESOLVED = estação esperada do handoff --> J[StationResolved; doc 05 libera o controlador anterior]
    I -- RESOLVED = outra estação X --> K[StationResolved; X só redireciona se houver handoff pendente]
    I -- AMBIGUOUS --> L[FrequencyAmbiguous; silêncio; aviso; escolha do usuário]
    I -- UNKNOWN --> M[FrequencyUnresolved; silêncio; aviso]
```

Casos anômalos (R04 §2 Q04; tratamento de comportamento no doc 05 §5.3 e §5.5):

| Situação | O que este documento publica | O que o motor faz (doc 05) |
|---|---|---|
| Piloto não troca a frequência | nada (frequência igual) | lembrete em T2; nenhuma outra estação assume |
| Troca para frequência de outra estação X | `StationResolved(radio, X)` | X responde só com redirecionamento |
| Troca para frequência sem estação | `FrequencyUnresolved` | silêncio; aviso; T3 |
| Frequência ambígua | `FrequencyAmbiguous` com candidatas | silêncio; aviso; espera escolha |
| Troca só da frequência em espera | `StandbyFrequencyChanged` | nada; o PM pode lembrar a troca |
| Troca do transmissor (COM1 → COM2) com a frequência certa no COM2 | `TransmitRadioChanged` e nova resolução do rádio transmissor | trata como troca de frequência |

### 3.7 Zonas lógicas (`IAirspaceZoneProvider`, ADR-0010)

O SimConnect 2020 não expõe fronteiras de espaço aéreo (R01 §Q08; R04 §2 Q02). Até existir a ponte opcional para `BoundaryFacility` (ADR-0010 item 3), as zonas são **regras do aplicativo** (`APP_RULE`), nunca apresentadas como classes de espaço aéreo reais:

| Zona | Regra (valores iniciais propostos, R04 §2 Q02, a calibrar) |
|---|---|
| `SURFACE` | `onGround` e posição dentro do perímetro do aeroporto do modelo (doc 07 §3.1) |
| `AERODROME` | raio de 5 NM do ponto de referência do aeroporto e até 2.500 ft AGL |
| `TERMINAL` | raio de 40 NM de um aeroporto que tenha frequência APPROACH ou DEPARTURE nos dados, até FL100 |
| `ENROUTE` | fora de toda zona terminal |
| Setor de Center | instância por frequência CENTER dos dados; troca quando a frequência CENTER mais próxima com alcance válido muda, com histerese de 10 NM |

```json
{ "AirspaceZone": { "zone": "TERMINAL", "airportIcao": "XXXX", "centerStationId": null,
                    "source": "APP_RULE|SIM_BOUNDARY", "computedAt": "ISO-8601" } }
```

`centerZoneOk(c)` (3.4) é verdadeiro quando a aeronave está em `ENROUTE` e `c` é a estação CENTER do setor atual. Quando a ponte existir, `source=SIM_BOUNDARY` tem prioridade e o vínculo fronteira → frequência continua heurístico, com confiança (R04 §2 Q02).

### 3.8 Mudança não comandada e checklist do ATC nativo

Não há API para desligar o ATC nativo; relatos dizem que ele e o copiloto IA do simulador podem mudar COM e transponder sozinhos (doc 03 §3.13; R01 §Q11; EXPERIMENTAL).

**Detector (PROPOSTA):** para cada mudança de frequência ativa, espera, transmissor ou squawk:

1. Se existe `SimCommandExecuted` do próprio aplicativo com o mesmo valor esperado nos últimos 3 s (valor inicial proposto) → mudança **do aplicativo**.
2. Senão, se a observação passiva dos eventos de rádio do simulador (doc 03 §3.13 item d; viabilidade a validar, V06-05) mostra ação do usuário → mudança **do usuário**.
3. Senão, se o PM tinha uma proposta de mudança aceita pelo usuário → mudança **do usuário** (o usuário executou).
4. Senão → **não comandada**: `UncommandedRadioChangeDetected(radio, antes, depois)`; o checklist do item correspondente passa a `ObservedConflict`; aviso ao usuário. **Nada é revertido automaticamente** (doc 03 §3.13).

Enquanto o item (2) não for validado, uma mudança sem comando do aplicativo nem proposta do PM é classificada como "do usuário" com `confidence=Low`, e só gera aviso quando acontece junto de indício do ATC nativo (`ATC *` em `GRP_DIAG`, doc 03), para não acusar o próprio usuário de "mudança não comandada".

**Checklist** (primeira utilização e depois de cada `ObservedConflict`): itens e estados do doc 03 §3.13; exibido pela UI (doc 14); o produto assume que o usuário desligou o ATC nativo e verifica.

### 3.9 Interfaces (PROPOSTA)

```text
interface IRadioStateView                         # Radio Frequency Manager
    RadioDomainState Get(radioIndex)              # 3.1
    int?             TransmitRadio()              # índice do rádio transmissor válido, ou nulo
    string?          Squawk()

interface IAirspaceZoneProvider                   # Radio Frequency Manager (consumido pelo doc 05)
    AirspaceZone     Current()
    AirspaceZone     At(lat, lon, altFt, onGround)

interface IStationDirectory                       # ATC Station Resolver (consumido pelo doc 05)
    Station[]        ByAirport(icao)
    Station[]        ByRole(icao, role)
    Station[]        ByFrequency(channelHz, toleranceHz)
    Station?         NearestCenter(lat, lon, altFt)

interface IAtcStationResolver
    StationResolution Resolve(radioIndex)
    StationResolution ResolveTransmitRadio()
    void              ApplyUserChoice(radioIndex, stationId)   # 3.5
```

```json
{
  "StationResolution": {
    "radioIndex": 1, "channelHz": 121900000,
    "status": "RESOLVED|AMBIGUOUS|UNKNOWN",
    "station": { "stationId": "XXXX:GROUND:121900000", "role": "GROUND", "name": "XXXX Ground" },
    "candidates": [ { "stationId": "…", "score": 0 } ],
    "confidence": "HIGH|MEDIUM|LOW|USER",
    "reason": "RADIO_NOT_RECEIVING|FREQUENCY_INVALID|NO_STATION_IN_RANGE|NO_DATABASE|LOW_MARGIN|null",
    "reasons": ["SIM_IDENT_MATCH", "EXPECTED_HANDOFF_TARGET"],
    "origin": "SIMULATOR"
  }
}
```

### 3.10 Eventos

| Evento | Publicador | Payload | Consumidores |
|---|---|---|---|
| `RadioFrequencyChanged` | Radio Frequency Manager | rádio, Hz anterior e novo, `commanded`, `confidence` | Resolver, Flight Session Manager, ATC Engine, PM |
| `StandbyFrequencyChanged` | Radio Frequency Manager | rádio, Hz | Flight Session Manager, PM |
| `TransmitRadioChanged` | Radio Frequency Manager | rádio anterior e novo | Resolver, Flight Session Manager |
| `RadioStatusChanged` | Radio Frequency Manager | rádio, estado | Resolver, Flight Session Manager, UI |
| `SquawkChanged` | Radio Frequency Manager | código, `commanded` | ATC Engine (7700/7600), Flight Session Manager |
| `UncommandedRadioChangeDetected` | Radio Frequency Manager | rádio, antes, depois, indícios | Flight Session Manager (alerta), UI, PM |
| `AirspaceZoneChanged` | Radio Frequency Manager | `AirspaceZone` | ATC Engine, Flight Session Manager |
| `StationResolved` | ATC Station Resolver | `StationResolution` | Flight Session Manager, ATC Engine, PM, UI |
| `FrequencyUnresolved` | ATC Station Resolver | rádio, Hz, motivo | idem |
| `FrequencyAmbiguous` | ATC Station Resolver | rádio, candidatas | idem |
| `StationDisambiguatedByUser` | ATC Station Resolver | rádio, estação escolhida | idem |

Eventos derivados de amostra levam `stateVersion: null`; `StationResolved` leva a versão do Flight State em que o handoff esperado foi lido (02 §4).

### 3.11 Códigos de erro (`RAD_`)

| Código | Significado |
|---|---|
| `RAD_RADIO_NOT_AVAILABLE` | rádio inexistente, sem energia ou com falha |
| `RAD_NO_TRANSMITTER` | nenhum rádio transmissor válido selecionado |
| `RAD_FREQUENCY_OUT_OF_BAND` | frequência fora de 118,000–136,975 MHz |
| `RAD_CHANNEL_UNVALIDATED` | canal de 8,33 kHz sem leitura validada |
| `RAD_NO_DATABASE` | banco operacional ausente |
| `RAD_NO_STATION_IN_RANGE` | nenhuma estação dos dados no alcance |
| `RAD_AMBIGUOUS` | mais de uma estação plausível |
| `RAD_UNCOMMANDED_CHANGE` | mudança de rádio ou transponder sem comando conhecido |

## 4. Diagramas

### 4.1 Handoff do ponto de vista do rádio

```mermaid
sequenceDiagram
    participant ENG as ATC Engine
    participant P as Piloto ou PM
    participant RFM as Radio Frequency Manager
    participant RES as ATC Station Resolver
    participant FSM as Flight Session Manager
    ENG->>P: "contact Tower one one eight decimal seven" (frequência dos dados)
    P->>ENG: cotejamento (frequência conferida, doc 05 §9)
    P->>RFM: troca do COM ativo no cockpit
    RFM->>RFM: RadioSampleReceived → mudança do usuário
    RFM-->>FSM: RadioFrequencyChanged(commanded=false)
    FSM->>RES: Resolve(rádio transmissor)
    RES-->>FSM: StationResolved(Tower, HIGH, motivo EXPECTED_HANDOFF_TARGET)
    FSM->>ENG: evento aplicado
    ENG-->>FSM: controlador anterior Released; Tower aguarda chamada inicial
    P->>FSM: "Tower, N123AB, holding short runway two seven"
    FSM->>ENG: turno com a Tower (doc 05 §10)
```

## 5. Critérios de aceitação

| Funcionalidade | Critério | IDs |
|---|---|---|
| Estado do rádio | Para amostras sintéticas, ativa, espera, transmissor e aptidão saem conforme 3.1, inclusive transmissor inválido | SIM-025, SIM-027 a SIM-036, SIM-039 |
| Canais | Frequências de 25 kHz e 8,33 kHz de teste normalizam para o canal esperado; leitura não validada marca `Low` | SIM-028, SIM-037 |
| Resolução | Fixtures com estação única, frequência reutilizada em dois aeroportos, estação fora de alcance e confirmação do simulador produzem `RESOLVED`, `AMBIGUOUS`, `UNKNOWN` e `RESOLVED` com `SIM_IDENT_MATCH`, respectivamente | FR-005, ATC-004 a ATC-007, SIM-030 a SIM-033, SIM-044 |
| Sem invenção | Nenhuma `Station` existe sem linha correspondente no banco; delegação aparece como `DELEGATED` | ATC-003, ATC-004 |
| Handoff | Os seis casos da tabela de 3.6 produzem os eventos indicados | ATC-002, ATC-015, ATC-033, ATC-039, ATC-047, ATC-057, ATC-059, ATC-062, ATC-069 a ATC-073, ATC-075, ATC-076, ATC-113 |
| Transmissão ao controlador certo | Em reprodução, toda resposta de controlador vem da estação do rádio transmissor | ATC-001, PM-022 |
| Frequência inválida | Rádio com `status` diferente de `OK` não é resolvido e gera aviso | NFR-019 |
| Mudança não comandada | Mudança sem comando nem ação de usuário, com indício do ATC nativo, gera `UncommandedRadioChangeDetected` e nada é revertido | SIM-038 |

## 6. Itens a validar no simulador real

| ID | Item | Fase |
|---|---|---|
| V06-01 | Leitura de canais de 8,33 kHz em Hz e em BCD16 (doc 03 T4) e a tabela de canais | 1 |
| V06-02 | Relação entre `COM TRANSMIT` e `PILOT TRANSMITTER TYPE` em aeronaves padrão e de terceiros | 1 |
| V06-03 | Pesos e limiares da resolução com aeroportos reais e frequências reutilizadas | 3 |
| V06-04 | Comportamento de `COM ACTIVE FREQ IDENT/TYPE/LATLONALT` para estações CENTER e não aeroportuárias | 1 |
| V06-05 | Observação passiva de eventos de rádio do simulador para reconhecer ação do usuário | 1 |
| V06-06 | Se o ATC nativo muda COM/transponder com as opções do checklist desligadas | 1 |
| V06-07 | Alcances por papel e a heurística de `NAME` em aeroportos de vários países | 3, 5 |

## 7. Riscos e incertezas herdados

- **Center esparso:** sem tipo no SimVar e só como filho de aeroporto nos dados (R04 §1 item 1); trechos em rota sem controlador (ADR-0010).
- **8,33 kHz:** leitura e escrita incertas (doc 03 D03-03; EXPERIMENTAL).
- **Aeronaves de terceiros** podem não refletir o rádio nos SimVars padrão (relato, R01 §Q04).
- **ATC nativo** pode alterar o rádio sem aviso (relato, R01 §Q11); detector depende de V06-05.
- **Excesso de silêncio** quando a resolução dá `AMBIGUOUS`/`UNKNOWN`; mitigado por aviso do PM/UI e escolha do usuário.

## 8. Pendências para o arquiteto-chefe

| ID | Pendência | Resolução (2026-12-10) |
|---|---|---|
| P06-01 | `IAirspaceZoneProvider` fica no Radio Frequency Manager (dono da posição de rádio e alcance) em vez de módulo próprio | Aceito; evita módulo novo (Ponytail) |
| P06-02 | Tabela de canais de 8,33 kHz não lida em fonte oficial | Item de implementação com teste (V06-01) |
| P06-03 | Regra de classificação "do usuário" com `confidence=Low` enquanto V06-05 não for validado | Aceito: evita falso alarme contra o próprio usuário |
| P06-04 | `RadioSampleReceived` (doc 03) é o único insumo bruto; nomes de eventos de domínio definidos aqui | Aceito; o doc 03 já remete a este documento (doc 03 P03-07 resolvida) |

## 9. Cobertura dos requisitos

| IDs | Tema | Onde | Situação |
|---|---|---|---|
| FR-005 | Estação da frequência selecionada | 3.3, 3.4 | coberto |
| NFR-019 | Frequência inválida | 2.1, 3.4 | coberto |
| SIM-025, SIM-027 a SIM-037 | Estado e SimVars dos rádios | 3.1, 3.2 (leitura bruta no doc 03) | coberto; 8,33 kHz e `COM TRANSMIT` a validar |
| SIM-038 | Detecção de troca no cockpit | 3.6, 3.8 | coberto; distinção usuário × não comandada parcial até V06-05 |
| SIM-039 | Ativa, espera, transmissor, apto a receber | 3.1 | coberto |
| SIM-044 | Frequências do aeroporto | 3.3 | coberto |
| ATC-001 a ATC-007 | Comunicação dirigida, handoff, sem frequência arbitrária, associação, reutilização, critérios, incerteza | 1.1, 3.4 a 3.6 | coberto |
| ATC-015, ATC-033, ATC-039, ATC-047, ATC-057, ATC-059 | Frequências de transferência | 3.3, 3.6 (decisão no doc 05) | coberto; ATC-047 limitado a Center presente nos dados |
| ATC-062, ATC-069 a ATC-073, ATC-075, ATC-076 | Responsabilidade e handoff por frequência | 3.6, 3.7 (com doc 05 §5) | coberto |
| ATC-113 | Validação: frequência correta | 3.4, 3.6 | coberto |
| PM-022 | PM respeita a frequência selecionada | 3.1 (rádio transmissor) | coberto (com doc 08) |
