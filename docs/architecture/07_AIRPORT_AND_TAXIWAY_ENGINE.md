# 07 — Aeroporto e motor de táxi

## 1. Cabeçalho

- **Estado:** v1 (consolidação C4, 2026-12-10). Documento técnico sem código de aplicação. Os contratos comuns de `02_SYSTEM_ARCHITECTURE.md` (catálogo de módulos, camadas, envelope de eventos, Flight State, prefixos de erro, unidades) **não são alterados** aqui; o que parece pedir mudança está na seção 8.
- **Módulos donos:** Airport Facilities Manager e Taxiway Graph Engine (02 §2, linhas 15 e 16).
- **Fontes:** `docs/research/R03_AIRPORT_TAXI.md` (principal; citado como "R03 §Qnn" ou "R03 §4.x"), `R01` §Q07 e §5 (Facilities e observações sobre requisitos), `R09` §4 (tabelas `taxi_*`, `taxi_calibration`, `taxi_geo`), `R04` §Q04, §Q08, §Q09 e tabela de controladores (pista em uso, holding point, saída de pista, histerese). Documentos irmãos: `03_SIMCONNECT_INTEGRATION.md` (taxa de posição, `AircraftState`, campos `TAXI_*`) e `04_SIMULATOR_DATA_EXTRACTION.md` (atualidade do banco, proveniência).
- **ADRs aplicadas:** ADR-0001 (simulador como única fonte; dado ausente fica indisponível), ADR-0002 (cartas isoladas; este documento nunca as lê), ADR-0003 e ADR-0009 (motor determinístico; o roteador entrega vias e cruzamentos, quem autoriza é o ATC Engine), ADR-0007 (dados vêm do banco extraído por Facilities), ADR-0011 (proposta: tudo que é regra do aplicativo vai rotulado `APP_RULE`; o documento funciona nos dois casos), ADR-0012 (processo único, Flight State de escritor único, eventos com `stateVersion`), ADR-0015 (princípio análogo ao dos procedimentos: o que não existe nos dados do simulador não é autorizado nem inventado; a resposta é "unable" ou declaração de indisponibilidade), ADR-0018 (banco operacional somente leitura em voo; `taxi_calibration` e `taxi_geo`).
- **Convenções herdadas de R03:** `2020 confirmado` = campo lido na árvore 2020 do SDK; `só 2024` = observado só no 2024; `versão não verificada`. Categorias: DOCUMENTADO, COMPROVADO, POSSÍVEL, EXPERIMENTAL, INDISPONÍVEL, PROPOSTA (esta última: desenho deste documento ou dos relatórios, a validar). **Nenhum limiar deste documento foi validado em simulador**: todo número sem fonte está marcado "valor inicial proposto, a calibrar" ou "a definir após medição" (R03 §6).
- **Requisitos cobertos (60; status por ID na seção 9):**
  NFR-025; SIM-023, SIM-040 a SIM-043, SIM-045 a SIM-051; DATA-001, DATA-002, DATA-034, DATA-035;
  ATC-018 a ATC-025, ATC-060, ATC-106, ATC-107;
  TAXI-001 a TAXI-032.
  Compartilhados: SIM-040 a SIM-051 com o doc 03 (consulta ao simulador) e o doc 04 (extração); DATA-001/034/035 com os docs 04 e 13; ATC-018 a ATC-025, ATC-060, ATC-106 e ATC-107 com o doc 05 (decisão e fraseologia); TAXI-029 com o doc 11 (isolamento de cartas).

### 1.1 Decisões propostas neste documento (para o arquiteto-chefe)

| ID | Proposta | Base | Situação |
|---|---|---|---|
| D07-01 | Hold short ligado a uma pista **por adjacência**: nó `HOLD_SHORT*` com aresta direta até um nó de aresta `RUNWAY` (um salto por padrão; mais saltos só com dado real que o justifique). Duas pistas candidatas = `ambiguous`, fora de instrução | R03 §Q02 item 5 | PROPOSTA; salto inicial = 1, a calibrar |
| D07-02 | A **linha de espera** é geométrica (perpendicular à aresta que leva à pista) e o lado "antes da linha" é o oposto ao da pista; `ORIENTATION` é só conferência, porque sua semântica não é documentada | R03 §Q05, §6 item 3 | PROPOSTA |
| D07-03 | Cruzamento de pista detectado por **dois critérios**: aresta tipo `RUNWAY` ou aresta de outro tipo cujo segmento penetra o retângulo da pista. O segundo é rede de segurança que só pode proibir, nunca criar via | R03 §Q03 | PROPOSTA |
| D07-04 | Calibração de `BIAS_X`/`BIAS_Z` com as oito hipóteses (duas permutações de eixo por quatro combinações de sinal), métrica **absoluta** (extremos das arestas `RUNWAY` contra o eixo posicionado da pista) e confirmação por estacionamento | R03 §Q01, §4.4 | PROPOSTA; Q-15 |
| D07-05 | Restrição de **largura** desligada por padrão até existir fator calibrado e dado de envergadura (o doc 03 não lê envergadura); restrição de **peso** ativa quando os dois lados são conhecidos | R03 §Q03; doc 03 §3.8.2 | PROPOSTA |
| D07-06 | Aresta com largura fora de (1 m; 305 m) é mantida no grafo como `suspect` e **excluída do roteamento** por padrão | R03 §Q02 (Little Navmap 3.0.14) | PROPOSTA; configurável |
| D07-07 | Monitor de táxi ativado e desativado por chamada de interface do ATC Engine (`Activate`/`Deactivate`) após a leitura da autorização; eventos publicados pelo monitor | R03 §4.2, 02 §3 | PROPOSTA (pendência P07-03) |
| D07-08 | Pista em uso segue as regras de R04 §Q08 (5 kt, desempate comprimento, ILS, menor número; histerese de 10 min); a divergência de R03 §Q07 está registrada | R04 §Q08, R03 §Q07 | PROPOSTA (pendência P07-05) |
| D07-09 | Banco `PossiblyStale` ou proveniência incerta equivale a `STALE_OR_UNCERTAIN` até confirmação do usuário | R03 §Q09, doc 04 §3.3 | PROPOSTA |
| D07-10 | Aeronave: só o que o doc 03 entrega (`weights`, posição, proa, velocidade). Envergadura e comprimento são **INDISPONÍVEIS** na fonte; podem ser informados pelo usuário (origem `USER`) | doc 03 §3.8.2, R03 §Q03 | PROPOSTA |

### 1.2 Convenções deste documento

- **Unidades (02 §9):** distâncias em metros; velocidades em nós; ângulos em graus (proa **verdadeira** nos cálculos de geometria); massas em **libras** (como `TAXI_PATH.WEIGHT` e `weights.totalLb` do doc 03); tempo em UTC.
- **Plano local:** `x` = leste, `y` = norte, em metros, origem no ponto de referência do aeroporto. Toda geometria interna (grafo, monitor) usa esse plano; `lat`/`lon` são derivados.
- **Origem do dado (02 §9):** tudo que sai deste módulo é `SIMULATOR` (dado do grafo) ou `APP_RULE` (limiar, pesos, regra de escolha). Nunca `EXTERNAL`.
- **Disponibilidade (02 §9):** `PRESENT`, `ABSENT_IN_SIM`, `NOT_EXTRACTABLE`, `INCOMPLETE`; o banco ainda usa `NOT_YET_EXTRACTED` internamente (doc 04). Nunca valor padrão silencioso.
- **Eventos de observação** do simulador levam `stateVersion: null` (02 §4, emenda de 2026-12-10); eventos que dependem do Flight State (por exemplo a classificação de uma autorização) carregam a versão lida.

## 2. Módulos donos

Formato da seção 18 do master prompt. Os dois módulos pertencem à camada de **Domínio** (02 §3) e dependem só de `Contracts` e da infraestrutura. Nenhum chama o SimConnect: toda informação do aeroporto vem do banco operacional já extraído (ADR-0007), e a posição da aeronave vem do evento `AircraftStateUpdated` (doc 03 §3.14).

### 2.1 Airport Facilities Manager

- **Responsabilidade.** Montar em memória o **modelo do aeroporto ativo** a partir do banco operacional (somente leitura em voo, ADR-0018); decidir qual é o aeroporto ativo; converter coordenadas locais em latitude/longitude pelo quadro calibrado (3.2); localizar a aeronave na superfície (pista, via nomeada, estacionamento, fora do grafo) e informar a proximidade de pontos de espera; calcular a geometria das pistas (extremidades, retângulo, cabeceiras derivadas); oferecer as escolhas determinísticas de **pista em uso**, **estacionamento** e **geometria de pushback**, só com dados do simulador (3.9). Não calcula rotas.
- **Entradas.**
  - Banco: `ISimulatorDatabase.GetAirport`, `GetRunways`, `GetTaxiGraphInputs`, `FindNearestAirports` (R09 §4.5; interface do doc 13), cada valor com estado de disponibilidade e proveniência.
  - Evento `AircraftStateUpdated` (doc 03): `lat`, `lon`, `headingTrueDeg`, `gsKt`, `onGround`, `simPaused`, `environment.windKt`, `environment.windDirTrueDeg`.
  - Eventos `DatabaseFreshnessEvaluated`, `ProvenanceAmbiguityDetected`, `ProvenanceConfirmed`, `ExtractionCompleted` (doc 04 §3.13).
  - Configuração (Configuration Manager): perfil do usuário da aeronave (envergadura, comprimento, categoria; origem `USER`), preferência de pista, limites de pista para a aeronave.
- **Saídas.** `AirportModel` (3.1); `SurfaceLocation` (3.10); `RunwayInUseDecision`, `ParkingSuggestion`, `PushbackGeometry` (3.9); eventos de 3.12; seção `surface` do Flight State (via Flight Session Manager).
- **Dependências (só via `Contracts`).** `ISimulatorDatabase` (13), `ITaxiGraphProvider` (este documento, para estacionamentos e distância de táxi na pista em uso), `IConfigurationProvider` (02, Configuration Manager). Sem dependência de SimConnect Bridge, de Optional Charts Manager (ADR-0002) ou do ATC Engine.
- **Interfaces expostas.** `IAirportFacilities` (3.11).
- **Eventos publicados.** `AirportModelLoaded`, `AirportModelUnavailable`, `SurfaceElementChanged`.
- **Eventos consumidos.** `AircraftStateUpdated`, `AircraftSwitched`, `DatabaseFreshnessEvaluated`, `ProvenanceAmbiguityDetected`, `ProvenanceConfirmed`, `ExtractionCompleted`.
- **Dados usados.** Tabelas `airport`, `runway`, `start_position`, `taxi_parking`, `taxi_calibration`, `taxi_geo`, `airport_section_status` (R09 §4.3). Nada de fonte externa (ADR-0001/0002).
- **Tratamento de falhas.**

| Falha | Comportamento |
|---|---|
| Aeroporto ausente no banco | `AirportModelUnavailable` com `APT_AIRPORT_NOT_FOUND`; sem modelo, sem táxi; o ATC Engine declara a indisponibilidade |
| Seção `RUNWAYS` ou `TAXI` com estado `ABSENT_IN_SIM`, `INCOMPLETE` ou `NOT_EXTRACTABLE` (`airport_section_status`) | o modelo carrega com a seção marcada; os consumidores recebem o estado junto do valor (R09 §Q04); nada é preenchido |
| Calibração falha ou é ambígua | `APT_COORD_CALIBRATION_FAILED` ou `APT_CALIBRATION_AMBIGUOUS`: sem quadro calibrado aprovado a posição da aeronave não pode ser comparada com o grafo; o táxi guiado não é habilitado (nível `STALE_OR_UNCERTAIN`, 3.4) e o usuário é avisado |
| Amostra de posição inválida (lat/lon fora de faixa, `NaN`) | descartada com `APT_SAMPLE_INVALID`; o último `SurfaceLocation` é mantido com `stale=true` |
| Vento indisponível | pista em uso sem componente de vento; razão registrada `WIND_UNAVAILABLE` (3.9.1) |
| Banco desatualizado ou proveniência incerta | modelo carrega, mas o indicador `dataStatus` do modelo fica `STALE_OR_UNCERTAIN` (D07-09) |

### 2.2 Taxiway Graph Engine

- **Responsabilidade.** Construir, validar e manter o **grafo de táxi** do aeroporto ativo; classificar a qualidade e o nível de degradação; calcular rotas (roteador por Dijkstra sobre estados); converter a rota em passos estruturados e em **instrução falável** apenas com nomes de `TAXI_NAME`; acompanhar o progresso em tempo real (map matching, desvio, parada indevida, ultrapassagem de hold short, incursão em pista, chegada); conduzir o *progressive taxi*. Não autoriza nada: entrega fatos e listas (vias, hold shorts, cruzamentos) ao ATC Engine (ADR-0003, ADR-0009).
- **Entradas.**
  - `AirportModel` (do Airport Facilities Manager) e `TaxiGraphInputs` do banco (pontos, estacionamentos, caminhos, nomes, calibração, com estados de disponibilidade).
  - `TaxiRequest` (ATC Engine, 3.11) e `AircraftTaxiProfile` (peso de `weights.totalLb`, envergadura/comprimento se informados pelo usuário).
  - `AircraftStateUpdated` (4 Hz no solo, alvo do doc 03 D03-01) e `MonitorContext` (fase e autorizações vigentes, lidas do Flight State por `stateVersion`).
  - `DatabaseFreshnessEvaluated` (escopo global ou `airport:ICAO`).
- **Saídas.** `TaxiGraph` e `GraphQualityReport` (3.3, 3.4); `TaxiRouteResult` com passos, cruzamentos e hold shorts (3.5); `TaxiInstruction` (3.6); eventos do monitor (3.12); seção `taxi` do Flight State (via Flight Session Manager).
- **Dependências (só via `Contracts`).** `IAirportFacilities` (geometria de pistas, calibração, localização), `ISimulatorDatabase` (entradas do grafo, somente leitura), `IClearanceView` (leitura imutável das autorizações do Flight State; interface do doc 05, 3.11). Sem acesso ao SimConnect, à IA, às cartas e ao Action Permission Layer: o módulo **nunca escreve no simulador**.
- **Interfaces expostas.** `ITaxiGraphProvider`, `ITaxiRouter`, `ITaxiInstructionBuilder`, `ITaxiProgressMonitor` (3.11).
- **Eventos publicados.** `TaxiGraphBuilt`, `TaxiRoutePlanned`, `TaxiRouteRejected`, `TaxiLegApproached`, `TaxiLegCompleted`, `TaxiOffRouteDetected`, `TaxiWrongTurnDetected`, `TaxiStopDetected`, `TaxiStuckDetected`, `HoldShortApproached`, `HoldShortReached`, `HoldShortCrossed`, `RunwayEntered`, `RunwayExited`, `RunwayIncursionDetected`, `TaxiDestinationReached`, `TaxiRelocalized`, `TaxiMonitorDeactivated`.
- **Eventos consumidos.** `AircraftStateUpdated`, `AircraftSwitched`, `SimConnectionStateChanged`, `DatabaseFreshnessEvaluated`, `ProvenanceConfirmed`, `ExtractionCompleted`, `AirportModelLoaded`.
- **Dados usados.** `taxi_point`, `taxi_parking`, `taxi_path`, `taxi_name`, `taxi_calibration`, `taxi_geo`, `runway` (R09 §4.3), com `raw_index` (R09 §4.3 observação 5).
- **Tratamento de falhas.**

| Falha | Comportamento |
|---|---|
| Grafo vazio (`N_TAXI_* = 0`) | nível `NO_GRAPH`; `APT_GRAPH_EMPTY`; nenhuma rota; táxi livre só se o ATC Engine permitir (R03 §Q09) |
| Origem fora do grafo | `APT_ORIGIN_NOT_ON_GRAPH`; sem rota inventada a partir de um ponto solto |
| Destino inexistente | `APT_TARGET_NOT_FOUND` |
| Sem caminho entre origem e destino | `APT_NO_ROUTE` e, quando houver, lista de destinos alcançáveis derivada do grafo (`DISCONNECTED`) |
| Cruzamento de pista necessário e não permitido | `APT_RUNWAY_CROSSING_NOT_ALLOWED` com a lista de cruzamentos que seriam exigidos |
| Estado do Flight State vencido ao decidir | decisão descartada; erro `SES_STALE_STATE` (02 §4) |
| Taxa de amostragem abaixo do alvo (`SIM_RATE_BELOW_TARGET`, doc 03) | o monitor continua; a detecção de hold short e de pista usa interseção de segmentos, que não depende da taxa (3.7.2); a confiança dos eventos cai para `LOW` |
| Salto de posição maior que o limiar ou simulação pausada | relocalização, sem alarme (3.7.5) |
| Exceção interna no monitor | monitor desativado com `TaxiMonitorDeactivated(reason=FAULT)` e alerta ao usuário; a instrução já emitida não é revogada |

## 3. Contratos técnicos

### 3.1 Modelo do aeroporto em memória

**Carga.** O Airport Facilities Manager mantém **um** modelo ativo. Regra de aeroporto ativo (R04 §Q02, tabela de zonas: "superfície do aeroporto" = `SIM ON GROUND` e posição dentro do perímetro): quando `onGround` e não há modelo carregado, ou a posição saiu do perímetro do modelo atual, carrega o aeroporto de referência mais próximo (varredura linear sobre o cache de aeroportos, R09 §Q02); o modelo só é trocado depois que a aeronave sai do perímetro. Perímetro = união dos retângulos de pista, dos corredores das arestas e dos raios dos estacionamentos (sem margem adicional; margem a definir após medição). `AircraftSwitched` ou `ExtractionCompleted` invalidam o modelo.

**Esquema `airport-model/1`** (PROPOSTA; base: R03 §4.1, ampliada):

```json
{
  "schema": "airport-model/1",
  "airport": { "icao": "XXXX", "region": "", "name": "", "refLat": 0.0, "refLon": 0.0, "refAltM": 0.0, "magvarDeg": 0.0 },
  "provenance": { "source": "simconnect-facilities", "simBuild": "", "extractionRunId": "", "packageId": null, "provenanceConfidence": "USER_CONFIRMED|HIGH|MEDIUM|LOW|UNKNOWN" },
  "dataStatus": "OK|STALE_OR_UNCERTAIN",
  "sections": { "RUNWAYS": "PRESENT", "STARTS": "PRESENT", "TAXI": "PRESENT" },
  "frame": { "origin": "airport-ref", "axes": "x=east,y=north", "hypothesis": "H1..H8|null", "method": "runway-ends|parked-aircraft|fixed-hypothesis|null", "residualM": 0.0, "status": "APPROVED|AMBIGUOUS|FAILED|NOT_RUN" },
  "runways": [
    { "id": "R:10/28", "centerLat": 0.0, "centerLon": 0.0, "centerXY": [0.0, 0.0],
      "headingDeg": 0.0, "headingRef": "TRUE|MAGNETIC|UNVERIFIED",
      "lengthM": 0.0, "widthM": 0.0, "surface": 0,
      "ends": [
        { "number": 10, "designator": "NONE", "text": "10", "role": "PRIMARY", "thresholdXY": [0, 0], "headingDeg": 0.0, "headingDerived": false, "ilsPresent": false, "startRef": null },
        { "number": 28, "designator": "NONE", "text": "28", "role": "SECONDARY", "thresholdXY": [0, 0], "headingDeg": 0.0, "headingDerived": true, "ilsPresent": false, "startRef": null }
      ],
      "rectangle": { "halfLengthM": 0.0, "halfWidthM": 0.0 } }
  ],
  "parkings": [ { "id": "K:7", "label": { "kind": "GATE", "letter": "C", "number": 22, "suffix": null, "display": "Gate C22" }, "labelUnique": true, "xy": [0, 0], "radiusM": 0.0, "headingTrueDeg": 0.0, "type": "GATE_MEDIUM" } ],
  "graphRef": { "graphId": "", "quality": "OK|DEGRADED_UNNAMED|NO_HOLDSHORT|DISCONNECTED|NO_GRAPH|STALE_OR_UNCERTAIN" }
}
```

Regras do modelo:

1. **Nada sem dado de origem.** Cada pista, extremidade, estacionamento e `START` vem de uma linha do banco com proveniência. Campo ausente permanece nulo com o estado de disponibilidade (02 §9); não há valor padrão.
2. **Extremidades derivadas (cabeceiras).** O doc 03 §3.11.3 registra que não há coordenada direta de cabeceira. A extremidade **primária** é `centro − (comprimento/2) × u(HEADING)` e a **secundária** é `centro + (comprimento/2) × u(HEADING)`, com proa recíproca (`headingDerived=true`). A hipótese de que `HEADING` é a proa da extremidade primária não está confirmada (R03 §Q01 não diz); a conferência é feita contra `START` do tipo `RUNWAY` com o mesmo `NUMBER`/`DESIGNATOR`: se existir e a diferença angular for incoerente, `headingRef=UNVERIFIED` e a extremidade vem **da posição do `START`**. `LENGTH` **inclui** limiares deslocados e exclui blast pad e overrun (R03 §Q01); a relação com o limiar deslocado (filhos `THRESHOLD`) **não foi verificada**: a posição operacional da cabeceira vale como extremidade geométrica até teste (item V-07, seção 6).
3. **Texto da pista.** `number` de 1 a 36 gera dois dígitos mais `designator` (`L`, `R`, `C`); valores 37 a 45 e designadores `WATER`, `A`, `B`, `LAST` **não** geram texto falável (`text=null`): o significado não está nas fontes lidas (R03 §Q01).
4. **Referência de proa.** `RUNWAY.HEADING` aparece na fonte como "graus"; a página não diz se é verdadeira ou magnética (R03 §Q01; `TAXI_PARKING.HEADING` é "verdadeiro"). O diagnóstico de 3.2.5 compara a direção das arestas `RUNWAY` com `HEADING` e com `MAGVAR` e preenche `headingRef`. Enquanto for `UNVERIFIED`, o componente de vento (3.9.1) e a proa de alinhamento marcam confiança baixa.
5. **Retângulo da pista:** centro, `HEADING`, `LENGTH` e `WIDTH` (metros), usado para incursão (3.7.6) e para a segunda regra de cruzamento (3.5.3). Pista de água e helipontos ficam fora do escopo (R03 §Q05).
6. **Rótulo de estacionamento.** `NAME` (enum: `PARKING`, `N_PARKING`...`NW_PARKING`, `GATE`, `DOCK`, `GATE_A`...`GATE_Z`), `SUFFIX` (mesmo enum) e `NUMBER` compõem um rótulo estruturado (`kind`, `letter`, `number`, `suffix`). O texto `display` é PROPOSTA e não foi validado contra dados vivos (`SUFFIX` ainda não validado, R03 §Q02 item 8). `labelUnique=false` quando dois estacionamentos geram o mesmo rótulo (caso real do 2024: dois "S22" em LKPR, R03 §Q02): rótulo duplicado **não é usado** para atribuir nem para instruir; vira `APT_PARKING_AMBIGUOUS`.

### 3.2 Conversão `BIAS_X`/`BIAS_Z` e calibração (Q-15)

Situação (R03 §Q01, §6 item 1): `TAXI_POINT` e `TAXI_PARKING` trazem só `BIAS_X` ("eixo longitudinal") e `BIAS_Z` ("eixo latitudinal") em **metros** a partir de `AIRPORT.LATITUDE/LONGITUDE`. A página **não dá sinal nem orientação dos eixos**, e "longitudinal" pode significar ao longo da longitude (leste-oeste) ou ao longo do eixo do corpo. DOCUMENTADO (campos), POSSÍVEL (conversão), pendente de teste no simulador real (Q-15). O banco guarda os valores **brutos** e a latitude/longitude derivada em `taxi_geo`, ligada a `taxi_calibration` (R09 §Q03).

#### 3.2.1 Plano local e conversão para latitude/longitude

```text
function toLatLon(refLat, refLon, east, north):          # R03 §4.4
    M   = meridionalRadius(refLat)                       # WGS84
    N   = primeVerticalRadius(refLat)
    lat = refLat + degrees(north / M)
    lon = refLon + degrees(east / (N * cos(radians(refLat))))
function toLocal(refLat, refLon, lat, lon) -> (east, north)   # inversa, mesma aproximação
```

A aproximação de plano local vale para a extensão de um aeroporto (R03 §4.4: "para até cerca de 10 km o erro é desprezível"). O sistema inteiro opera no plano local; `lat`/`lon` só são calculados para exibição, log e comparação com `PLANE LATITUDE/LONGITUDE` (convertidos para o plano local por `toLocal`).

#### 3.2.2 Hipóteses a testar

`(east, north)` em função de `(BIAS_X, BIAS_Z)`. R03 §4.4 lista H1 e H2 e cita "as trocas de eixo"; a enumeração completa de oito hipóteses é **extensão deste documento** (PROPOSTA):

| Hip. | east | north | Origem |
|---|---|---|---|
| H1 | `+X` | `+Z` | R03 §4.4 |
| H2 | `+X` | `−Z` | R03 §4.4 |
| H3 | `−X` | `+Z` | extensão |
| H4 | `−X` | `−Z` | extensão |
| H5 | `+Z` | `+X` | troca de eixo (R03 §4.4 "trocas de eixo") |
| H6 | `+Z` | `−X` | troca de eixo |
| H7 | `−Z` | `+X` | troca de eixo |
| H8 | `−Z` | `−X` | troca de eixo |

Nenhuma hipótese é presumida correta. Se o teste real mostrar que uma única hipótese vale para todos os aeroportos, ela é fixada como constante (`method=fixed-hypothesis`), mantendo a verificação do item 3.2.4 como autoteste (R03 §4.4).

#### 3.2.3 Procedimento de calibração (por aeroporto)

```text
function calibrate(inputs, runways, observedAircraft?) -> CalibrationResult:
    # entradas: pontos, caminhos, estacionamentos (BIAS brutos); pistas (centro, HEADING, LENGTH)
    pairs = [(edge, R) for edge in inputs.paths if edge.type == RUNWAY
                       and R = matchRunway(edge.runwayNumber, edge.runwayDesignator, runways)]
    if pairs empty and observedAircraft is null:
        return FAILED(APT_COORD_CALIBRATION_FAILED, "sem aresta RUNWAY identificável")
    for H in H1..H8:
        d = []
        for (edge, R) in pairs:
            for p in endpoints(edge):                      # START e END resolvidos (3.3.2)
                q = applyHypothesis(H, p.biasX, p.biasZ)   # plano local
                d.append( distanceToSegment(q, axisSegment(R)) )   # eixo posicionado: centro, HEADING, LENGTH
        error[H] = median(d)
    best, second = menores erros
    if error[best] >= LIMIAR_RESIDUO:                      return FAILED(APT_COORD_CALIBRATION_FAILED)
    if error[second] < RAZAO_SEPARACAO * error[best]:      candidate = AMBIGUOUS
    if observedAircraft available:                         # confirmação independente
        for H in candidatas (as não descartadas):
            P = parkingNearest(applyHypothesis(H), observedAircraft.position)
            ok[H] = distance(P, observedAircraft.position) <= P.radiusM        # RADIUS é campo documentado
        restringir candidatas aos H com ok[H]
    if exatamente uma candidata:  APPROVED(H, method)
    else:                         AMBIGUOUS(APT_CALIBRATION_AMBIGUOUS)   # não escolher
```

- **Métrica absoluta.** R03 §4.4 fala em "distância dos extremos da aresta ao eixo de R". Este documento exige o eixo **posicionado** (centro em lat/lon convertido ao plano local, `HEADING`, `LENGTH`), não uma reta qualquer, porque a distância lateral a uma reta não distingue hipóteses espelhadas quando a pista é simétrica em relação ao eixo do espelho. Mesmo assim, uma pista que passa pela referência e é paralela a um eixo deixa pares de hipóteses empatadas: por isso o resultado `AMBIGUOUS` e a exigência de uma segunda pista não paralela ou da confirmação por estacionamento.
- **Limiares.** `LIMIAR_RESIDUO` = **5 m** para o erro mediano (R03 §4.4, PROPOSTA a calibrar); `RAZAO_SEPARACAO` = **3** entre o segundo e o melhor erro mediano (valor inicial proposto neste documento, sem fonte, a calibrar).
- **Confirmação por estacionamento** (`method=parked-aircraft`): aeronave parada (`onGround`, `gsKt` próximo de zero, valor a definir após medição) e posição lida de `AircraftStateUpdated`; a tolerância é o `RADIUS` do estacionamento (campo documentado).
- **Onde roda.** Função pura do Taxiway Graph Engine (`IGraphCalibrator`), executada na construção do grafo quando o banco não traz calibração `APPROVED` para o `graph_input_hash` atual. O resultado é mantido em memória; a gravação em `taxi_calibration`/`taxi_geo` só ocorre pela etapa de derivação do pipeline de extração (o banco operacional é somente leitura em voo e só o extrator escreve, ADR-0018): pendência P07-01.

**Emenda de 2026-12-24 (v0.1).** Os testes mostraram que a confirmação por estacionamento pode aprovar uma hipótese espelhada (aeronave parada fora de posição, no ponto espelhado de um estacionamento). Ela foi trocada pela **hipótese prévia**: a convenção de `BIAS` é do simulador, não do aeroporto; a hipótese aprovada sem ambiguidade num aeroporto desempata os aeroportos ambíguos, e nunca contraria uma aprovação clara. A métrica passa a ser a mediana **por pista**, valendo a pior. As duas leituras de `RUNWAY.HEADING` (verdadeira e magnética) são sempre testadas; se aprovarem hipóteses diferentes, o resultado é `AMBIGUOUS`.

#### 3.2.4 Autoteste com hipótese fixa

Se `method=fixed-hypothesis`, a construção do grafo recalcula o erro mediano das arestas `RUNWAY` dessa hipótese; erro maior que `LIMIAR_RESIDUO` dispara a calibração completa e um alerta (`APT_COORD_CALIBRATION_FAILED` se nenhuma passar). Isso detecta aeroporto de terceiros com convenção diferente.

#### 3.2.5 Diagnósticos derivados da calibração

1. **Referência da proa de pista:** com o quadro aprovado, compara-se a direção de cada aresta `RUNWAY` com `HEADING` e com `HEADING ± MAGVAR`; a menor diferença define `headingRef` (`TRUE` ou `MAGNETIC`); sem diferença significativa entre as duas (declinação pequena), `UNVERIFIED`.
2. **Orientação das extremidades:** compara-se a proa do `START` tipo `RUNWAY` de mesmo número com `HEADING` (3.1 item 2).
3. **Plausibilidade:** extensão do grafo contra as dimensões das pistas e estacionamentos; valores fora de faixa vão para o relatório de qualidade (3.4).

### 3.3 Modelo de dados do grafo

Esquema `taxi-graph/1` (PROPOSTA; base R03 §4.1, com `frame` alinhado ao de 3.1 e `holdShorts` ampliado). Construído em memória pelo Taxiway Graph Engine a partir de `TaxiGraphInputs`; **nenhum nó ou aresta existe sem linha de origem** no banco (ADR-0001, TAXI-002, TAXI-031). Campo ausente permanece nulo com o estado de disponibilidade (02 §9).

```json
{
  "schema": "taxi-graph/1",
  "graphId": "", "airportIcao": "XXXX", "inputHash": "",
  "frame": { "status": "APPROVED|AMBIGUOUS|FAILED|NOT_RUN", "hypothesis": "H1..H8|null", "residualM": 0.0 },
  "nodes": [ { "id": "P:123|K:7", "kind": "POINT|PARKING", "rawIndex": 123, "arrayPos": 123, "xy": [0.0, 0.0],
               "pointType": "NORMAL|HOLD_SHORT|ILS_HOLD_SHORT|HOLD_SHORT_NO_DRAW|ILS_HOLD_SHORT_NO_DRAW|NONE|UNKNOWN_3",
               "orientation": "FORWARD|REVERSE|null", "degree": 0 } ],
  "edges": [ { "id": "E:456", "from": "P:123", "to": "K:7", "pathType": "TAXI|RUNWAY|PARKING|PATH|CLOSED|VEHICLE|ROAD|PAINTEDLINE|NONE",
               "widthM": null, "widthState": "PRESENT|ZERO_UNKNOWN|SUSPECT", "weightLimitLb": null,
               "nameIndex": 12, "name": null, "runwayId": null, "lengthM": 0.0, "flags": ["centerLine"],
               "resolution": "OK|SWAPPED_ENDPOINT|DROPPED", "routable": true, "excludeReason": null } ],
  "holdShorts": [ { "nodeId": "P:50", "runwayId": "R:10/28", "hops": 1, "via": "E:77", "alongRunwayM": 0.0,
                    "confidence": "HIGH|AMBIGUOUS|NONE", "lineHalfLengthM": 0.0 } ],
  "parkings": [ { "nodeId": "K:7", "parkingId": "K:7", "labelUnique": true, "linkedEdgeIds": ["E:90"] } ],
  "quality": { }
}
```

#### 3.3.1 Nós

- Um nó por `TAXI_POINT` e um por `TAXI_PARKING`; posição = `(BIAS_X, BIAS_Z)` convertida pelo quadro aprovado (3.2). A chave é `(kind, arrayPos)` mais `rawIndex`, **nunca** só o índice bruto, porque o espaço de índices de `START`/`END` é pergunta aberta (R03 §Q02 item 1; Q-15).
- `pointType` guarda o `TYPE` bruto. R03 §Q02 item 5 trata `TYPE` 2, 4, 5 e 6 como hold short (conjunto também usado pelos projetos `mrlm-net`, 2024). O valor 3 não consta na tabela lida (R03 §6 item 8): se aparecer, vira `UNKNOWN_3`, não é hold short e entra no relatório de qualidade.
- `degree` conta arestas **roteáveis ou não** incidentes; nó com grau 3 ou mais é interseção (R03 §Q02 item 3). Cruzamentos geométricos sem nó comum **não** são criados: as vias ficam desconectadas e o fato vai ao relatório de qualidade (TAXI-005, TAXI-031).

#### 3.3.2 Arestas e resolução de `START`/`END`

Uma aresta por `TAXI_PATH`, **bidirecional** por padrão (o SimConnect não traz sentido único; `ORIENTATION` é só de hold short, R03 §Q02 item 2). Guardam-se `pathType`, `WIDTH`, `WEIGHT`, `NAME_INDEX`, `RUNWAY_NUMBER`/`RUNWAY_DESIGNATOR`, bordas e flags de linha central.

```text
function resolveEndpoint(path, which, graph) -> (nodeId, resolution)   # R03 §Q02 item 6; Q-15
    idx = path[which]                                        # START ou END, valor bruto
    candidatas = leituras permitidas, na ordem:
       L1: espaço único   -> idx indexa pontos e estacionamentos conforme a regra que o teste V-02 fixar
       L2: arrays separados -> path.type == PARKING: o extremo de estacionamento indexa TAXI_PARKING;
                               o outro indexa TAXI_POINT (2024, mrlm-net: o END é o estacionamento)
    para cada leitura candidata, em ordem:
        se índice fora do intervalo do array lido: descartar leitura
        se path.type == PARKING e distância(estacionamento, outro extremo) > 150 m: descartar leitura   # limite de R03 §Q02 item 6
    primeira leitura válida -> OK ; só a alternativa válida -> SWAPPED_ENDPOINT ; nenhuma -> DROPPED (APT_GRAPH_INCONSISTENT)
```

Enquanto V-02 não fixar a regra, o grafo é marcado `endpointRule=PROVISIONAL` e **todas** as arestas `DROPPED` ou `SWAPPED_ENDPOINT` vão ao relatório (3.4). O valor de 150 m é o do teste do projeto `mrlm-net` (R03 §Q02); "poucos saltos" e demais limites ficam nas tabelas deste documento.

Tratamento por tipo (R03 §Q02 item 7): `TAXI` e `PARKING` roteáveis; `RUNWAY` roteável só nas condições de 3.5.3; `PATH` não roteável por padrão (configurável; semântica "trilha" a confirmar, V-05); `CLOSED` removida do roteamento (rótulo "fechado", TAXI-011, TAXI-027); `VEHICLE`, `ROAD`, `PAINTEDLINE` e `NONE` fora do roteamento de aeronaves. A aresta continua no grafo com `routable=false` e `excludeReason`, para o monitor e a UI. Só `CLOSED` expressa fechamento: fechamentos operacionais temporários são INDISPONÍVEIS nos campos lidos (R03 §5).

`WIDTH` zero vira `widthState=ZERO_UNKNOWN` (zero **não** é "proibido"; a semântica não está documentada, V-04). `WIDTH` fora de (1 m; 305 m) vira `SUSPECT` e a aresta é excluída do roteamento por padrão (D07-06; anomalia do 2020 comprovada pelo Little Navmap 3.0.14, R03 §Q02). `WEIGHT` zero vira `weightLimitLb=null` (desconhecido).

#### 3.3.3 Nomes

`TAXI_NAME` é lido pelo `NAME_INDEX`. O texto vale se, depois de remover espaços, não for vazio; índice inválido, nome vazio ou só de espaços resultam em `name=null` e **nunca** em nome inventado (TAXI-021, TAXI-031). Comprimento máximo 32 caracteres na API (8 no XML, R03 §Q04). O texto armazenado é o do simulador; a leitura por extenso é do Phraseology Renderer (doc 05) e do TTS (doc 10).

#### 3.3.4 Hold short derivado

R03 §Q02 item 5, com a decisão D07-01 (salto inicial = 1, a calibrar):

```text
function deriveHoldShorts(graph, runways) -> HoldShortRecord[]
    for H in nodes where pointType in {2,4,5,6}:
        cand = {}
        for e in edgesOf(H) where e.pathType != RUNWAY and e.pathType != CLOSED:       # um salto
            N = other(e, H)
            for r in edgesOf(N) where r.pathType == RUNWAY and r.runwayId != null:
                cand.add(r.runwayId)
        # saltos adicionais só se o dado real justificar (V-06); sem outro hold short no meio
        if |cand| == 1: record(H, runway = cand[0], confidence = HIGH)
        elif |cand| >= 2: record(H, confidence = AMBIGUOUS)          # fora de instrução e de monitoramento como hold short
        else: record(H, confidence = NONE)                           # "ponto de espera sem pista"
        # o ponto se projeta no eixo da pista; alongRunwayM é fato geométrico para o ATC Engine
```

A linha de espera (D07-02) é a reta perpendicular à aresta `e` que leva à pista, passando por H, com semicomprimento = máx(`WIDTH`/2 da aresta, 8 m) + 5 m (valores iniciais de R03 §Q05, a calibrar; aresta sem largura usa 15 m como o corredor). O lado "antes da linha" é o oposto ao da pista; `ORIENTATION` serve só de conferência (V-03). O grafo **não** liga a pista a "uma extremidade": a extremidade em uso é decidida em 3.9.1 e levada à instrução na hora da requisição. Pista sem nenhum hold short derivado gera `NO_HOLDSHORT` (3.4). Hold short derivado nunca é apresentado como dado do simulador: a derivação é `APP_RULE`, com a confiança.

#### 3.3.5 Estacionamentos

Nó `PARKING` ligado por arestas `PARKING` (TAXI-008, TAXI-009). `label` vem de `NAME` + `SUFFIX` + `NUMBER` (3.1 item 6); rótulo duplicado (`labelUnique=false`) não é usado para atribuir nem instruir. Estacionamento sem aresta roteável incidente é `orphan` (relatório 3.4). `RADIUS`, `HEADING` (verdadeiro) e `TYPE` são os do banco. Jetways não entram no grafo (R03 §Q02 item 8). O destino "Gate C22" só existe se o rótulo existir nos dados.

### 3.4 Validador do grafo e níveis de degradação

#### 3.4.1 Validador

Roda na construção do grafo (função pura, `IGraphValidator`) e produz o `GraphQualityReport` do aeroporto (R03 §Q02, "Validador proposto"; TAXI-022, NFR-025). Não altera dados: classifica. O relatório é mantido em memória; a gravação no banco é do pipeline de extração (pendência P07-01).

| Verificação | Resultado no relatório |
|---|---|
| Componentes conexas, e quais contêm estacionamentos e pistas | `components[]`, `parkingsPerComponent`, `runwaysPerComponent` |
| Índice fora do intervalo ou extremo inexistente | aresta `DROPPED`, anomalia `ENDPOINT_OUT_OF_RANGE` |
| Resolução `SWAPPED_ENDPOINT`/`DROPPED` | contagem e lista (3.3.2) |
| `WIDTH` fora de (1 m; 305 m) ou zero; `WEIGHT` zero | `WIDTH_OUT_OF_RANGE`, `WIDTH_ZERO`, `WEIGHT_ZERO` |
| `NAME_INDEX` inválido ou nome vazio | `NAME_EMPTY`; `unnamedEdgeRatio` (razão de arestas `TAXI` sem nome) |
| Hold short sem pista derivável, ambíguo, `TYPE` 3 | `HOLDSHORT_NO_RUNWAY`, `HOLDSHORT_AMBIGUOUS`, `POINT_TYPE_UNKNOWN` |
| Pista sem hold short derivado | `RUNWAY_NO_HOLDSHORT` (por pista) |
| Estacionamento isolado ou de rótulo duplicado | `PARKING_ORPHAN`, `PARKING_LABEL_DUPLICATE` |
| Aresta `RUNWAY` sem pista identificável por número e designador (desempate por proximidade do eixo, R03 §Q02 item 4) | `RUNWAY_EDGE_UNMATCHED` |
| Quadro de coordenadas não `APPROVED` (3.2) | `FRAME_NOT_APPROVED` (fatal para guiado) |
| Plausibilidade 3.2.5 item 3 | `EXTENT_IMPLAUSIBLE` |

**Fatais** (sem rota automática): grafo vazio, quadro não aprovado, nenhuma aresta roteável, `STALE_OR_UNCERTAIN`. Não há limiar numérico de "grafo ruim": o relatório informa contagens e os níveis abaixo decidem caso a caso. Um limiar de `unnamedEdgeRatio` para recusar o táxi guiado fica **a definir após medição** (V-13).

#### 3.4.2 Níveis de degradação (R03 §Q09)

Cinco níveis abaixo de `OK`; nenhum inventa via (TAXI-021, TAXI-022, TAXI-031, TAXI-032). Os níveis `NO_GRAPH` e `STALE_OR_UNCERTAIN` são **do grafo**; `DISCONNECTED`, `NO_HOLDSHORT` e `DEGRADED_UNNAMED` são **da requisição** (dependem de origem, destino e rota) e saem em `TaxiRouteResult.degradation[]`.

| Nível | Condição | Comportamento seguro | Código |
|---|---|---|---|
| `DEGRADED_UNNAMED` | rota existe, com trechos relevantes sem nome (3.6) | progressive taxi (3.8); descrever só destino, pistas e hold shorts reais | `APT_ROUTE_DEGRADED` |
| `NO_HOLDSHORT` | pista alvo sem hold short derivável (`confidence` NONE ou AMBIGUOUS em todos) | rotear até o nó mais próximo da pista **ligado por aresta do grafo**; "taxi toward runway X"; a decisão de entrar fica ao piloto; avisar que o ponto de espera não consta nos dados | `APT_HOLDSHORT_NOT_DERIVABLE` |
| `DISCONNECTED` | origem e destino em componentes diferentes | "route not available in simulator data"; oferecer destinos alcançáveis derivados do grafo, ou táxi a critério do piloto até a parte conectada, com aviso explícito | `APT_NO_ROUTE` |
| `NO_GRAPH` | `N_TAXI_* = 0` ou seção `TAXI` ausente | nenhuma rota; táxi livre ("taxi at your discretion, caution") **só** se o ATC Engine permitir; dados marcados "ausentes no simulador" | `APT_GRAPH_EMPTY` |
| `STALE_OR_UNCERTAIN` | banco desatualizado, proveniência incerta (D07-09) ou quadro de coordenadas não aprovado | pedir confirmação do usuário; sem roteamento automático | `APT_DATA_STALE_OR_UNCERTAIN` |

Precedência de avaliação: `STALE_OR_UNCERTAIN`, `NO_GRAPH`, `DISCONNECTED`, `NO_HOLDSHORT`, `DEGRADED_UNNAMED`. A interface mostra o motivo textual vindo do relatório (por exemplo, "nenhum caminho entre o estacionamento X e a pista Y nos dados do simulador"). Nunca se infere via a partir de carta ou do mundo real (ADR-0001, ADR-0002, TAXI-029). A decisão de falar, recusar ou propor alternativa é do ATC Engine (ADR-0003, ADR-0009); este módulo entrega o nível e os fatos.

### 3.5 Roteador

Função pura sobre o grafo (`ITaxiRouter.Plan`), sem estado e sem acesso ao simulador. Algoritmo: **Dijkstra com fila de prioridade sobre estados `(nó, aresta de chegada)`**, para que o custo de curva dependa do ângulo entre a aresta de chegada e a de saída (R03 §Q03, TAXI-012). O grafo tem ordem de 10^3 a 10^4 arestas por aeroporto (LKPR: 2.350 caminhos, 2024, R03 §Q02), o que dispensa A*; A* com distância euclidiana só se a latência medida exigir (custos adicionais não negativos mantêm a heurística admissível).

#### 3.5.1 Preparação da requisição

- **Origem** (`fromNode` ou `fromPosition`): posição projetada no plano local e ajustada ao nó ou à aresta roteável mais próxima dentro do raio de busca = máx(40 m, 2 × envergadura) (R03 §Q05; sem envergadura conhecida, 40 m). Ajuste a aresta cria um nó virtual que divide a aresta. Fora do raio: `APT_ORIGIN_NOT_ON_GRAPH`; não se liga ponto solto ao grafo.
- **Destino** (`parkingLabel`, `holdShort(runwayEnd)` ou `node`): rótulo duplicado gera `APT_PARKING_AMBIGUOUS`; rótulo inexistente, `APT_TARGET_NOT_FOUND`. Para `holdShort(runwayEnd)`, os alvos são os hold shorts de `confidence=HIGH` da pista da extremidade; havendo vários, vence o de menor custo e o resultado informa `alongRunwayM` como fato. Sem nenhum `HIGH`, aplica-se `NO_HOLDSHORT` (3.4.2): alvos = nós ligados por aresta não-`RUNWAY` a uma aresta `RUNWAY` da pista.
- **Aeronave** (`AircraftTaxiProfile`): `weightLb` (de `weights.totalLb`, doc 03), `wingspanM` e `lengthM` só com origem `USER` (D07-10). Ausente é "desconhecido", nunca valor padrão.
- **Arestas permitidas:** `routable=true` (3.3.2), mais as restrições de 3.5.4 e a regra de cruzamento de 3.5.3.

#### 3.5.2 Função de custo

```text
custo(e, vindo de f) = comprimento(e)                                        # metros
  + P_CURVA      * g(θ(f,e))        # g = 0 até 30°; (θ-30)/60 entre 30° e 180° (extensão deste documento; 1 = curva de 90°)
  + P_TROCA_NOME   se nome(e) != nome(f)    # dois trechos sem nome seguidos não contam como troca
  + P_SEM_NOME     se e é TAXI sem nome
  + P_PARALELA     se e é PATH/APRON e há TAXI nomeado paralelo (opcional)
  + P_CRUZA_PISTA  se e é de pista (3.5.3)
retorno de 180° sobre a mesma aresta: proibido (e != reverso(f))
```

| Parâmetro | Valor inicial proposto | Fonte e categoria |
|---|---|---|
| `P_CURVA` | 15 m por curva de 90° | R03 §Q03; EXPERIMENTAL |
| `P_TROCA_NOME` | 60 m | R03 §Q03; EXPERIMENTAL |
| `P_SEM_NOME` | 40 m + 0,5 × comprimento | R03 §Q03; EXPERIMENTAL |
| `P_PARALELA` | 0 | R03 §Q03; desligado no início |
| `P_CRUZA_PISTA` | +∞ por padrão; 2.000 m quando a pista consta em `allowRunwayCrossings` | R03 §Q03; EXPERIMENTAL |

Todos os custos são não negativos. Nenhuma fonte lida mostra penalidade de curva explícita (R03 §Q03): os valores são calibrados com aeroportos reais do simulador (V-13), e a função `g` fora de 0°–90° é desta proposta. Todos os parâmetros ficam em configuração com rótulo `APP_RULE`.

#### 3.5.3 Cruzamento de pista (D07-03, ADR-0003, ADR-0009)

Um elemento é "de pista" se (a) a aresta é `RUNWAY` **ou** (b) a aresta é de outro tipo e seu segmento penetra o retângulo da pista (3.1 item 5; sem margem adicional para o roteamento, a calibrar). O critério (b) é rede de segurança: só pode **proibir**, nunca criar via. O caminho resultante é segmentado em trechos de pista; cada trecho é:

- `CROSS(runwayId)`: entra por um lado e sai pelo outro (o sinal do deslocamento lateral ao eixo muda);
- `USE_RUNWAY(runwayId)`: entra e sai do mesmo lado, ou percorre a pista (por exemplo, backtrack). Também exige autorização do ATC Engine.

**Passo 1:** planeja com `P_CRUZA_PISTA = +∞` para todas as pistas fora de `allowRunwayCrossings`. Se há rota, devolve-a (sem trechos de pista). **Passo 2**, se não há rota: replaneja com cruzamentos liberados (custo 2.000 m) **apenas para descobrir** o que seria exigido, e devolve `NoRoute(APT_RUNWAY_CROSSING_NOT_ALLOWED)` com `requiredCrossings[]` (pista, par de nós, hold shorts nas duas pontas). Quem autoriza é o ATC Engine (ADR-0003; ATC-023, TAXI-024); com a autorização, ele repete a requisição com `allowRunwayCrossings=[...]`. Passo 2 sem rota também: `APT_NO_ROUTE`. O roteador nunca emite autorização e nunca remove um cruzamento da lista.

#### 3.5.4 Largura e peso (D07-05; TAXI-025, TAXI-026)

- **Peso:** aresta com `weightLimitLb` conhecido e `weightLb` da aeronave conhecido, com peso da aeronave **maior** que o limite, é proibida. Qualquer lado desconhecido: não restringe, e o resultado registra `weightCheck=PARTIAL`.
- **Largura:** **desligada por padrão**. Só ativa com fator `k` calibrado e `wingspanM` informado: proíbe aresta com `widthM` conhecido e menor que `k × wingspanM`. A doutrina de separação de asas não está nas fontes (R03 §Q03). `ZERO_UNKNOWN` e `SUSPECT` nunca restringem nem permitem sozinhas (a última já é excluída, D07-06).
- Restrição de categoria de estacionamento (`TYPE` × categoria) e de `RADIUS` × envergadura aplica-se só à **atribuição** de estacionamento (3.9.2), não ao roteamento.

#### 3.5.5 Pseudocódigo

```text
function plan(req, graph, report) -> TaxiRouteResult                       # R03 §4.5, ampliado
    if report.fatal: return NoRoute(report.fatalCode)                      # 3.4.1
    src = snap(req.from, graph)       or return NoRoute(APT_ORIGIN_NOT_ON_GRAPH)
    targets = resolveTargets(req.target, graph) ; if empty: return NoRoute(APT_TARGET_NOT_FOUND | APT_PARKING_AMBIGUOUS)
    crossingsOk = req.allowRunwayCrossings                                  # lista de runwayId
    r = search(src, targets, crossingsOk)
    if r found: return buildResult(r)
    if crossingsOk != ALL:                                                  # passo 2 de 3.5.3
        r2 = search(src, targets, ALL)
        if r2 found: return NoRoute(APT_RUNWAY_CROSSING_NOT_ALLOWED, requiredCrossings = extract(r2))
    return NoRoute(APT_NO_ROUTE, reachable = reachableDestinations(src, graph))

function search(src, targets, crossingsOk):
    dist = {}; pq = MinHeap(); push((src, null), 0)
    while pq not empty:
        ((u, inEdge), d) = pop(pq)
        if u in targets: return backtrack((u, inEdge))
        for e in edgesFrom(u) where allowed(e, crossingsOk) and e != reverse(inEdge):
            c = custo(e, inEdge) ; if c == INF: continue
            relax((other(e, u), e), d + c)
    return NOT_FOUND
```

`buildResult` agrupa as arestas consecutivas por `nameIndex` e `pathType` (3.6), calcula `totalLengthM`, `costBreakdown` (comprimento, curvas, troca de nome, sem nome) e `degradation[]`. **Rotas alternativas**, se pedidas (limite k = 3, R03 §Q03): penaliza-se as arestas da melhor rota e recalcula-se; cada alternativa passa pelas mesmas regras de 3.5.3.

### 3.6 Da rota à instrução falável

`ITaxiInstructionBuilder.Build(route)` transforma a rota em `TaxiInstruction`: uma lista de passos estruturados para o ATC Engine e o Phraseology Renderer (doc 05). Este módulo **não redige fraseologia**: entrega os fatos que podem ser falados (R03 §Q04; TAXI-015, TAXI-021, TAXI-030).

1. **Agrupamento.** Arestas consecutivas com o mesmo `nameIndex` e tipo diferente de `RUNWAY` formam um trecho. O nome vem só de `TAXI_NAME.NAME` (até 32 caracteres na API, R03 §Q04). Nenhum outro texto pode virar nome de via.
2. **Trecho sem nome.** Nunca se inventa. Em ordem:
   - trecho curto (menos de 60 m, valor inicial proposto, a calibrar) entre dois trechos nomeados: **omitido**; a instrução salta para o próximo nome;
   - trecho longo, ou que leva a estacionamento ou pista: referência por **destino**, sem nome de via ("to the apron", "to gate C22" só se o rótulo existir e for único, 3.3.5);
   - ambiguidade persistente (vários ramos sem nome): rota `DEGRADED_UNNAMED` (3.4.2) e recomendação de progressive taxi (3.8).
3. **Pontos de decisão.** Em nó de grau 3 ou mais onde a rota muda de nome, o passo leva `turn` (`LEFT`, `RIGHT`, `STRAIGHT`), pelo sinal do produto vetorial entre as direções de chegada e de saída; usado no modo progressivo.
4. **Pistas no meio da rota.** Cada trecho de pista (3.5.3) vira passo próprio `CROSS_RUNWAY(runwayId)` ou `USE_RUNWAY(runwayId)`, nunca implícito, com os hold shorts das duas pontas.
5. **Fim da rota.** Destino hold short: último passo `HOLD_SHORT(runwayEndText)`, com o texto da **extremidade** em uso (3.1 item 3); sem texto falável (`text=null`), o passo sai sem número e a rota é marcada `hasUnspeakableRunway`. Destino estacionamento: `TO_PARKING(label)`.

```json
{
  "schema": "taxi-instruction/1",
  "routeId": "r-17", "graphId": "", "stateVersion": 1842,
  "steps": [
    { "kind": "VIA", "name": "A", "lengthM": 420.0, "turn": null },
    { "kind": "VIA", "name": "B", "lengthM": 310.0, "turn": "LEFT" },
    { "kind": "CROSS_RUNWAY", "runwayId": "R:04/22", "runwayText": "04/22", "holdShorts": ["P:50", "P:51"] },
    { "kind": "HOLD_SHORT", "runwayEndText": "10", "nodeId": "P:88" }
  ],
  "vias": ["A", "B"], "holdShort": "10", "crossings": ["R:04/22"],
  "flags": { "degraded": false, "hasUnnamed": false, "hasUnspeakableRunway": false },
  "origin": "SIMULATOR"
}
```

`vias`, `holdShort` e `crossings` são os **slots** que o ATC Engine fornece ao ATC Agent e ao Transmission Validator (ADR-0009): o validador rejeita qualquer nome de via que não esteja em `vias` (emenda de negar por padrão).

### 3.7 Monitor de progresso

`ITaxiProgressMonitor` acompanha a aeronave do jogador enquanto houver rota ativa. É ativado e desativado pelo ATC Engine (D07-07): `Activate(routeId, MonitorContext)` depois da leitura da autorização, `Deactivate(reason)` na decolagem, na chegada ou no cancelamento. Todos os limiares abaixo são **valores iniciais propostos, a calibrar** (R03 §Q05, EXPERIMENTAL; V-10, V-11).

#### 3.7.1 Entradas e taxa

- Amostra `AircraftStateUpdated` (doc 03): `lat`, `lon`, `headingTrueDeg`, `gsKt`, `onGround`, `simPaused`, horário da amostra.
- Taxa alvo **4 Hz no solo** (doc 03 D03-01). A 30 kt o passo entre amostras é cerca de 3,9 m (R03 §Q05). Abaixo do alvo (`SIM_RATE_BELOW_TARGET`), o monitor continua, mas a confiança dos eventos baixa para `LOW` (2.2).
- `MonitorContext`: modo (`PUSHBACK`, `TAXI`, `HOLD`, `LINEUP`, `DONE`), autorizações vigentes por hold short e por pista (lidas de `IClearanceView`, doc 05), `stateVersion` lida.

#### 3.7.2 Hold short por interseção de segmentos

Para cada hold short H à frente na rota e ainda não liberado: a linha de espera é a de 3.3.4 (D07-02), deslocada para trás pela **margem de nariz** (metade do comprimento da aeronave se informado pelo usuário; sem esse dado, 0 m e confiança `LOW`; V-11). A cada amostra:

- **Violação:** o segmento entre a amostra anterior e a atual cruza a linha → `HoldShortCrossed(H, cleared=false)`. A regra não depende da taxa de amostragem, o que evita "pular" a linha.
- **Aproximação:** distância assinada à linha menor que 60 m com velocidade acima de 8 kt → `HoldShortApproached(H)` (distância de frenagem v²/2a com a ≈ 1 m/s², R03 §Q05).
- **Parada correta:** velocidade abaixo de 1 kt antes da linha e a menos de 30 m dela → `HoldShortReached(H)`.
- Hold short com `confidence` diferente de `HIGH` não é monitorado como hold short da pista, só como "ponto de espera sem pista derivável" (R03 §Q05).

#### 3.7.3 Map matching

Candidatas: arestas a no máximo R_busca = máx(40 m, 2 × envergadura). Pontuação = distância lateral normalizada + diferença de proa normalizada (aresta bidirecional: a menor das duas direções). Dentro do corredor se a distância lateral for até máx(`WIDTH`/2, 8 m) + 5 m; fora do corredor com 1,5 × esse valor. Histerese: a aresta atual só é trocada se a nova pontuação for pelo menos 20% melhor; em nó de interseção, duas candidatas convivem por até 3 s. Aresta sem largura usa 15 m. Taxiways paralelas: a proa desempata.

#### 3.7.4 Desvio, parada e chegada

| Evento | Regra | Valores iniciais propostos |
|---|---|---|
| `TaxiOffRouteDetected` | aresta atual fora da rota e fora do corredor da rota por T_desvio, com velocidade acima de 3 kt | T_desvio = 3 s |
| `TaxiWrongTurnDetected` | além do desvio, proa alinhada (menos de 30°) a uma aresta de saída do último nó de decisão, depois de 20 m nela | 30°, 20 m |
| `TaxiStopDetected` | velocidade abaixo de 1 kt por T_parada fora de estacionamento, hold short, fila autorizada ou estado de espera | T_parada = 20 s |
| `TaxiStuckDetected` | mesma condição por 90 s | 90 s (valor usado por `mrlm-net`, 2024, R03 §Q05) |
| `TaxiDestinationReached` | menos de 15 m do nó de destino com velocidade abaixo de 3 kt, ou dentro de `RADIUS` do estacionamento; gate: proa a ±20° de `HEADING` | 15 m, 3 kt, 20° |
| `TaxiLegApproached` / `TaxiLegCompleted` | fim de perna a menos de D_aviso / nó de fim de perna alcançado | D_aviso de 3.8 |

No modo `PUSHBACK` não se avalia desvio. Corte de curva por aeronave grande: tolerância 1,5 × corredor quando a envergadura informada passar de um limite a calibrar.

#### 3.7.5 Relocalização

Salto de posição maior que 200 m entre amostras, intervalo maior que 5 s, ou simulação pausada: o monitor reinicia a localização, publica `TaxiRelocalized` e **não** emite alarme (teleporte, slew, recarga de voo). Temporizadores de parada ficam suspensos durante a pausa.

#### 3.7.6 Incursão em pista

Retângulo da pista (3.1 item 5) expandido 5 m lateralmente. Aeronave dentro por 2 s ou mais sem autorização vigente de entrar, cruzar, alinhar ou decolar nessa pista → `RunwayIncursionDetected(runwayId)`. `RunwayEntered`/`RunwayExited` são publicados sempre, com ou sem autorização (insumo da saída de pista do doc 05, ATC-107). `LENGTH` exclui blast pad e overrun (R03 §Q05). Pistas paralelas próximas: vale a menor distância ao eixo.

#### 3.7.7 Idempotência

Cada evento tem estado próprio: `TaxiOffRouteDetected` só é reemitido depois de a aeronave voltar ao corredor e sair de novo; alarmes repetidos têm intervalo mínimo de reemissão (valor inicial proposto 10 s). O monitor nunca decide a resposta do ATC: publica o fato, e o ATC Engine decide (ADR-0003).

#### 3.7.8 Pseudocódigo

```text
function update(s) -> events                                         # R03 §4.6, ampliado
    p = project(s.lat, s.lon, frame)                                  # plano local (3.2)
    if invalid(s): return [SampleRejected(APT_SAMPLE_INVALID)]
    if last and (dist(p, last.p) > 200 or s.t - last.t > 5 or s.paused):
        relocalize(p); return [TaxiRelocalized]
    ev = []
    for H in route.holdShortsAhead:                                   # 3.7.2, antes de qualquer histerese
        line = H.line.shiftedBack(noseMargin)
        if segmentCrosses(last.p, p, line): ev += HoldShortCrossed(H, cleared = ctx.isCleared(H))
        elif approaching(H, p, s.gsKt): ev += once(HoldShortApproached(H))
        elif stoppedBefore(H, p, s.gsKt): ev += once(HoldShortReached(H))
    for R in runwaysNear(p):                                          # 3.7.6
        if insideRect(p, R, 5m) for >= 2s:
            ev += once(RunwayEntered(R))
            if not ctx.isClearedOnRunway(R): ev += once(RunwayIncursionDetected(R))
        elif wasInside(R): ev += once(RunwayExited(R))
    edge = mapMatch(p, s.headingTrueDeg, hysteresis = 0.8)            # 3.7.3
    if ctx.mode != PUSHBACK: ev += checkDeviation(edge, p, s)         # 3.7.4
    ev += checkStop(s); ev += advanceLegs(p); ev += checkArrival(p, s)
    last = {p, t: s.t}
    return ev

### 3.8 Progressive taxi

Modo opcional, habilitado pelo usuário ou pedido pelo piloto ("request progressive"), e modo recomendado para rotas `DEGRADED_UNNAMED` (R03 §Q06; TAXI-020). A prática da FAA (JO 7110.65, 3-7-2) só foi lida por resumo de busca; o texto vigente não foi confirmado (R03 §6).

1. O roteador calcula a rota completa **internamente**; o Instruction Builder a divide em **pernas**, delimitadas por pontos de decisão (mudança de nome, ou nó de grau 3 ou mais com curva), trechos de pista e hold shorts.
2. Só a perna atual e a próxima são entregues ao ATC Engine para fala (no máximo 2 pernas à frente).
3. A próxima perna é liberada quando a aeronave está a menos de D_aviso do fim da perna atual **e** está confirmada na rota (sem `TaxiOffRouteDetected` ativo), ou quando o piloto pede. D_aviso = 80 m ou 10 s à velocidade atual, o que for maior, com mínimo de 40 m (valores iniciais propostos, a calibrar).
4. Em desvio, a rota é recalculada a partir da posição atual **se** houver rota nos dados; senão, aplica-se o nível de degradação correspondente (3.4.2).

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> ActiveLeg: rota ativa em modo progressivo
    ActiveLeg --> LegApproaching: distância ao fim < D_aviso e na rota
    ActiveLeg --> Replanning: TaxiOffRouteDetected
    LegApproaching --> NextLegIssued: ATC Engine libera a próxima perna
    NextLegIssued --> ActiveLeg: nova perna corrente
    LegApproaching --> HoldingShort: fim da perna é hold short
    Replanning --> ActiveLeg: rota encontrada nos dados
    Replanning --> Degraded: sem rota (3.4.2)
    HoldingShort --> ActiveLeg: cruzamento autorizado
    ActiveLeg --> Done: TaxiDestinationReached
    Done --> [*]
```

### 3.9 Pista em uso, estacionamento e pushback

Escolhas determinísticas, só com dados do simulador; toda regra é `APP_RULE` e registra a razão (R03 §Q07; ADR-0001). **Nunca** se usa a pista da carta ou do mundo real.

#### 3.9.1 Pista em uso (D07-08)

Entradas: pistas do modelo (3.1) e vento no ponto da aeronave (`environment.windKt`, `environment.windDirTrueDeg`, doc 03). A meteorologia só existe no ponto da aeronave (R04 §Q12): para outro aeroporto, o vento é **indisponível**.

1. Descartar extremidades sem texto falável, fechadas, ou inadequadas à aeronave (comprimento mínimo e superfície informados pelo usuário; sem esses dados, nenhuma é descartada por isso).
2. Com vento de pelo menos 5 kt: maior componente de proa (R04 §Q08).
3. Vento abaixo de 5 kt, ou indisponível (`WIND_UNAVAILABLE`): desempate por comprimento, depois extremidade com ILS nos dados, depois menor número.
4. Histerese: a pista em uso só muda depois de 10 minutos de condição sustentada (R04 §Q08).
5. A decisão (`RunwayInUseDecision`) traz extremidade escolhida, razão, componentes de vento e candidatas descartadas, rotulada `APP_RULE`.

R03 §Q07 propunha outros limiares (vento calmo abaixo de 3 kt; troca com 5 kt de diferença). Este documento segue o R04, que é o dono da regra operacional; a divergência fica na pendência P07-05.

#### 3.9.2 Estacionamento

- **Identificação** do estacionamento do jogador: dentro de `RADIUS` do `TAXI_PARKING` mais próximo, com proa a ±20° de `HEADING` (3.7.4).
- **Atribuição** na chegada (`ParkingSuggestion`): filtrar por `TYPE` (GATE_* e RAMP_*) contra a categoria da aeronave informada pelo usuário e por `RADIUS` contra a envergadura (o XML do 2020 dimensiona pelo comprimento da envergadura, R03 §Q07); descartar rótulos duplicados e órfãos (3.3.5); ordenar pela distância de táxi a partir da saída de pista prevista (usa o roteador).
- **Companhia por gate: INDISPONÍVEL.** `airlineCodes` existe no XML, mas não aparece na lista de campos de `TAXI_PARKING` da API 2020 (R03 §Q07). O `atc_parking_codes` da própria aeronave pode, no máximo, filtrar rótulos existentes, nunca criar um gate.
- Sem envergadura ou categoria informadas: a sugestão sai sem esse filtro e o resultado declara `sizeCheck=UNKNOWN`.

#### 3.9.3 Pushback

Não há ponto de pushback nos dados lidos: `pushBack` é legado "sem efeito" no XML 2020 e `teeOffset*` não está na lista da API (R03 §Q07; INDISPONÍVEL). Proposta (`PushbackGeometry`): derivar a **direção** pela geometria — eixo do estacionamento (`HEADING`) e direção da aresta `PARKING` até o primeiro nó de táxi — e entregar ao ATC Engine só a proa final e a via nomeada mais próxima, que existem nos dados ("push back approved, facing ..."). Sem aresta `PARKING` ligada, `PushbackGeometry` é `UNAVAILABLE`, e o ATC Engine não oferece pushback guiado (ATC-018).

### 3.10 Localização na superfície

`SurfaceLocation` é publicado (via evento e seção `surface` do Flight State, 02 §5) a cada mudança de elemento, não a cada amostra.

```json
{
  "airportIcao": "XXXX|null",
  "element": "RUNWAY|TAXIWAY|PARKING|APRON_UNNAMED|OFF_GRAPH|AIRBORNE|UNKNOWN",
  "runwayId": null, "edgeId": "E:456", "viaName": "B", "parkingLabel": null,
  "nearestHoldShort": { "nodeId": "P:88", "runwayEndText": "10", "distanceM": 48.0 },
  "atRunwayThreshold": false,
  "confidence": "HIGH|LOW",
  "dataStatus": "OK|STALE_OR_UNCERTAIN|NO_GRAPH",
  "stale": false, "origin": "SIMULATOR"
}
```

`atRunwayThreshold` alimenta a validação "está na cabeceira" do doc 05 (ATC-107): verdadeiro quando a aeronave está dentro do retângulo da pista, a até 150 m da extremidade derivada (3.1 item 2) e alinhada a ±20° da proa da pista (valores iniciais propostos, a calibrar). `viaName` só existe se a aresta tiver nome de `TAXI_NAME` (ATC-106: "está em uma taxiway presente no cenário").

### 3.11 Interfaces (PROPOSTA)

Todas em `Contracts`; DTOs imutáveis; nenhuma expõe escrita no simulador.

```text
interface IAirportFacilities                     # Airport Facilities Manager
    AirportModel?      GetActiveAirport()
    AirportModel?      LoadAirport(icao)                          # somente leitura do banco
    SurfaceLocation    Locate(AircraftSample)
    RunwayInUseDecision DecideRunwayInUse(icao, AircraftTaxiProfile)
    ParkingSuggestion  SuggestParking(icao, AircraftTaxiProfile, fromRunwayEnd)
    PushbackGeometry   GetPushbackGeometry(parkingId)
    LatLon             ToLatLon(icao, xyLocal)                    # quadro calibrado (3.2)

interface ITaxiGraphProvider                     # Taxiway Graph Engine
    TaxiGraph?         GetGraph(icao)
    GraphQualityReport GetQualityReport(icao)

interface ITaxiRouter
    TaxiRouteResult    Plan(TaxiRequest)                          # função pura (3.5)

interface ITaxiInstructionBuilder
    TaxiInstruction    Build(TaxiRouteResult, progressive: bool)  # 3.6, 3.8

interface ITaxiProgressMonitor
    void               Activate(routeId, MonitorContext)          # chamado pelo ATC Engine (D07-07)
    void               UpdateContext(MonitorContext)              # nova autorização, nova stateVersion
    void               Deactivate(reason)

# internas ao módulo (não em Contracts)
interface IGraphCalibrator   -> CalibrationResult Calibrate(TaxiGraphInputs, AirportModel)   # 3.2
interface IGraphValidator    -> GraphQualityReport Validate(TaxiGraph)                       # 3.4.1
```

```json
{
  "TaxiRequest": {
    "requestId": "uuid", "stateVersion": 1842, "airportIcao": "XXXX",
    "from": { "kind": "POSITION|NODE|PARKING", "value": "..." },
    "target": { "kind": "HOLD_SHORT|PARKING|NODE", "value": "10|C22|P:88" },
    "allowRunwayCrossings": ["R:04/22"],
    "aircraft": { "weightLb": 0.0, "wingspanM": null, "lengthM": null, "category": null, "source": "SIMULATOR|USER" },
    "alternatives": 0, "progressive": false
  },
  "TaxiRouteResult": {
    "requestId": "uuid", "status": "FOUND|NO_ROUTE",
    "errorCode": "APT_NO_ROUTE|null", "routeId": "r-17",
    "edges": ["E:1", "E:2"], "totalLengthM": 0.0,
    "costBreakdown": { "lengthM": 0.0, "turns": 0.0, "nameChanges": 0.0, "unnamed": 0.0 },
    "runwaySegments": [ { "runwayId": "R:04/22", "kind": "CROSS|USE_RUNWAY", "holdShorts": ["P:50", "P:51"] } ],
    "requiredCrossings": [], "reachable": [],
    "degradation": ["DEGRADED_UNNAMED"], "weightCheck": "OK|PARTIAL", "widthCheck": "OFF|OK|PARTIAL",
    "alternativesFound": [], "origin": "SIMULATOR"
  },
  "MonitorContext": {
    "stateVersion": 1842, "mode": "PUSHBACK|TAXI|HOLD|LINEUP|DONE",
    "clearedHoldShorts": ["P:50"], "clearedRunways": ["R:04/22"], "noseMarginM": 0.0
  }
}
```

### 3.12 Eventos

Envelope comum de 02 §4. Eventos derivados de amostra do simulador levam `stateVersion: null`, exceto os que dependem de autorização (marcados com *), que levam a `stateVersion` do `MonitorContext`.

| Evento | Publicado por | Payload principal | Consumidores |
|---|---|---|---|
| `AirportModelLoaded` / `AirportModelUnavailable` | Airport Facilities Manager | ICAO, `dataStatus`, código de erro | Taxiway Graph Engine, Flight Session Manager, UI |
| `SurfaceElementChanged` | Airport Facilities Manager | `SurfaceLocation` | Flight Session Manager (seção `surface`), ATC Engine |
| `TaxiGraphBuilt` | Taxiway Graph Engine | `graphId`, nível do grafo, resumo do `GraphQualityReport` | ATC Engine, UI |
| `TaxiRoutePlanned` / `TaxiRouteRejected` | Taxiway Graph Engine | `TaxiRouteResult` | ATC Engine |
| `TaxiLegApproached` / `TaxiLegCompleted` | Taxiway Graph Engine | `routeId`, índice da perna | ATC Engine (progressive) |
| `TaxiOffRouteDetected` / `TaxiWrongTurnDetected` | Taxiway Graph Engine | aresta atual, distância à rota, aresta de saída provável | ATC Engine, PM Agent (via estado) |
| `TaxiStopDetected` / `TaxiStuckDetected` | Taxiway Graph Engine | posição, duração | ATC Engine |
| `HoldShortApproached` / `HoldShortReached` | Taxiway Graph Engine | nó, pista, distância | ATC Engine, PM Agent |
| `HoldShortCrossed`* | Taxiway Graph Engine | nó, pista, `cleared` | ATC Engine |
| `RunwayEntered` / `RunwayExited` | Taxiway Graph Engine | pista, extremidade mais próxima | ATC Engine (alinhamento, saída de pista) |
| `RunwayIncursionDetected`* | Taxiway Graph Engine | pista, tempo dentro | ATC Engine, UI (alerta) |
| `TaxiDestinationReached` | Taxiway Graph Engine | destino | ATC Engine |
| `TaxiRelocalized` | Taxiway Graph Engine | motivo (salto, pausa, intervalo) | ATC Engine |
| `TaxiMonitorDeactivated` | Taxiway Graph Engine | motivo (`CLEARED_OFF`, `ARRIVED`, `CANCELLED`, `FAULT`) | ATC Engine, UI |

Nenhum destes eventos é instrução: o ATC Engine decide se e o que transmitir (ADR-0003). Nenhum evento é publicado por outro módulo (02 §4).

### 3.13 Códigos de erro (`APT_`)

| Código | Significado |
|---|---|
| `APT_AIRPORT_NOT_FOUND` | aeroporto ausente no banco operacional |
| `APT_COORD_CALIBRATION_FAILED` | nenhuma hipótese de quadro passa nos critérios (3.2) |
| `APT_CALIBRATION_AMBIGUOUS` | mais de uma hipótese plausível (3.2) |
| `APT_SAMPLE_INVALID` | amostra de posição inválida, descartada |
| `APT_GRAPH_EMPTY` | sem dados de táxi (`NO_GRAPH`) |
| `APT_GRAPH_INCONSISTENT` | inconsistência estrutural fatal no grafo (3.3.2) |
| `APT_DATA_STALE_OR_UNCERTAIN` | banco desatualizado, proveniência incerta ou quadro não aprovado |
| `APT_ORIGIN_NOT_ON_GRAPH` | origem fora do raio de busca do grafo |
| `APT_TARGET_NOT_FOUND` | destino inexistente nos dados |
| `APT_PARKING_AMBIGUOUS` | rótulo de estacionamento duplicado |
| `APT_NO_ROUTE` | nenhum caminho nos dados, mesmo com cruzamentos |
| `APT_RUNWAY_CROSSING_NOT_ALLOWED` | rota exige cruzamento não autorizado (lista em `requiredCrossings`) |
| `APT_HOLDSHORT_NOT_DERIVABLE` | pista alvo sem hold short derivável |
| `APT_ROUTE_DEGRADED` | rota com trechos sem nome relevantes |

## 4. Diagramas

### 4.1 Fluxo de táxi

```mermaid
flowchart TD
    A[Pedido de táxi do piloto] --> B[ATC Engine monta TaxiRequest]
    B --> C{Grafo do aeroporto: nível}
    C -- NO_GRAPH ou STALE_OR_UNCERTAIN --> X[ATC Engine declara indisponibilidade ou pede confirmação]
    C -- OK --> D[Roteador: Dijkstra sem cruzamentos]
    D -- rota --> E[Instruction Builder: vias, hold short, cruzamentos]
    D -- sem rota --> F[Replaneja só para descobrir cruzamentos]
    F -- exige cruzamento --> G[ATC Engine decide autorizar cruzamento]
    G -- autoriza --> D
    G -- não autoriza --> X
    F -- sem rota --> X
    E --> H[ATC Agent redige; Validator confere vias contra slots]
    H --> I[Transmissão + cotejamento do piloto]
    I --> J[ATC Engine ativa o monitor]
    J --> K{Amostra 4 Hz}
    K -- na rota --> L[Progresso / próxima perna]
    K -- desvio ou curva errada --> M[Evento; ATC Engine corrige ou replaneja]
    K -- hold short cruzado sem autorização --> N[Alerta imediato]
    K -- destino alcançado --> O[Monitor desativado]
    L --> K
    M --> D
```

### 4.2 Sequência: táxi até o hold short com cruzamento de pista

```mermaid
sequenceDiagram
    participant P as Piloto
    participant FSM as Flight Session Manager
    participant ENG as ATC Engine
    participant TGE as Taxiway Graph Engine
    participant AG as ATC Agent + Validator
    P->>FSM: "request taxi"
    FSM->>ENG: intenção RequestTaxi + Flight State
    ENG->>TGE: Plan(TaxiRequest, allowRunwayCrossings = [])
    TGE-->>ENG: NoRoute(APT_RUNWAY_CROSSING_NOT_ALLOWED, requiredCrossings=[04/22])
    ENG->>ENG: decide autorizar o cruzamento (regras e tráfego)
    ENG->>TGE: Plan(TaxiRequest, allowRunwayCrossings = [04/22])
    TGE-->>ENG: TaxiRouteResult + TaxiInstruction (vias A, B; cross 04/22; hold short 10)
    ENG->>AG: ação IssueTaxi + slots
    AG-->>FSM: transmissão validada
    FSM-->>P: "taxi to holding point runway one zero via alpha bravo, cross runway zero four..."
    P->>FSM: readback
    FSM->>ENG: readback conferido
    ENG->>TGE: Activate(routeId, MonitorContext)
    TGE-->>ENG: HoldShortReached(10)
    ENG-->>FSM: aguarda contato com a Torre (handoff, doc 06)
```

## 5. Critérios de aceitação

| Funcionalidade | Critério | IDs |
|---|---|---|
| Modelo do aeroporto | Para um aeroporto de fixture, o modelo tem exatamente as pistas, cabeceiras derivadas, estacionamentos e pontos do banco; campo ausente aparece com estado, nunca com valor padrão | DATA-001, DATA-002, SIM-040 a SIM-043, SIM-050, SIM-051 |
| Grafo | Nós e arestas correspondem 1:1 às linhas do banco (menos as `DROPPED`, listadas no relatório); nenhuma aresta sem origem | TAXI-001 a TAXI-011, SIM-045 a SIM-047, DATA-034, DATA-035 |
| Hold short | Em fixture com hold short adjacente a uma pista, o vínculo sai `HIGH`; com duas pistas candidatas, `AMBIGUOUS` e fora de instrução | TAXI-006, TAXI-010, SIM-048, SIM-049 |
| Validador e degradação | Cada um dos cinco níveis é produzido por uma fixture própria e leva ao comportamento da tabela 3.4.2; nenhuma via inexistente aparece em instrução | NFR-025, TAXI-021, TAXI-022, TAXI-031, TAXI-032 |
| Roteador | Em fixture com rota óbvia, a rota encontrada é a de menor custo; cruzamento de pista nunca aparece sem estar em `allowRunwayCrossings`; peso acima do limite exclui a aresta | TAXI-012 a TAXI-014, TAXI-023 a TAXI-027, ATC-023 |
| Instrução | `vias` contém só nomes de `TAXI_NAME`; trecho sem nome nunca vira nome; destino hold short termina com a extremidade em uso | TAXI-015, TAXI-021, TAXI-030, ATC-019 a ATC-022, ATC-024 |
| Monitor | Em reprodução de trajetória sintética: cruzar a linha entre duas amostras gera `HoldShortCrossed`; desvio de 3 s gera `TaxiOffRouteDetected` uma única vez; teleporte gera `TaxiRelocalized` sem alarme | TAXI-016 a TAXI-019, SIM-023 |
| Progressive | Rota `DEGRADED_UNNAMED` em modo progressivo libera no máximo 2 pernas à frente, na distância D_aviso | TAXI-020 |
| Pista em uso e estacionamento | Com vento de fixture, a escolha segue 3.9.1 e registra a razão; sem vento, `WIND_UNAVAILABLE` e desempate; nenhum gate é atribuído por companhia | ATC-018, ATC-025, ATC-060, TAXI-024 |
| Localização | `atRunwayThreshold` e `viaName` corretos em fixture; `viaName` nulo em aresta sem nome | ATC-106, ATC-107, SIM-023 |
| Isolamento | Teste de dependências: nenhum dos dois módulos referencia Optional Charts Manager, SimConnect Bridge ou `ISimConnectCommandSink` | TAXI-028, TAXI-029, DATA-002 |

Todos os testes acima rodam com aeroportos sintéticos gerados por código (`tests/fixtures/`), nunca com dados extraídos de uma instalação real (CLAUDE.md).

## 6. Itens a validar no simulador real

| ID | Item | Fase |
|---|---|---|
| V-01 | Sinal e eixos de `BIAS_X`/`BIAS_Z`; qual das oito hipóteses vale (Q-15) | 1 |
| V-02 | Se `START`/`END` de `TAXI_PATH` indexam um espaço único de pontos e estacionamentos ou arrays separados; extremo de estacionamento nos caminhos `PARKING` (Q-15) | 1 |
| V-03 | Semântica de `ORIENTATION` dos hold shorts | 1 |
| V-04 | Significado de `WIDTH` e `WEIGHT` iguais a zero; unidade de `LEFT/RIGHT_HALF_WIDTH` | 1 |
| V-05 | Tipos de caminho presentes nos dados reais (`PATH`, `PAINTEDLINE`...) e se devem ser roteáveis | 2 |
| V-06 | Se hold shorts aparecem a mais de um salto da aresta de pista | 2 |
| V-07 | Se `RUNWAY.HEADING` é verdadeira ou magnética; precisão das cabeceiras derivadas | 1 |
| V-08 | Se o valor 3 de `TAXI_POINT.TYPE` aparece | 2 |
| V-09 | Se Facilities devolve os dados de táxi do addon ativo (Q-14) | 2 |
| V-10 | Limiares de corredor, histerese, desvio e parada, com voos reais em aeroportos padrão e de terceiros | 4 |
| V-11 | Ponto de referência da posição em relação ao nariz; margem de nariz | 4 |
| V-12 | Taxa real de 4 Hz no solo e latência de entrega das amostras (doc 03 T3) | 1 |
| V-13 | Pesos da função de custo e limiar de `unnamedEdgeRatio` para recusar o táxi guiado | 4 |
| V-14 | Regra de pista em uso contra o vento lido e contra o que o ATC nativo anuncia | 3 |
| V-15 | Presença de `SUFFIX` e jetways; adequação de `TYPE`/`RADIUS` à atribuição de estacionamento | 4 |

## 7. Riscos e incertezas herdados

- **Grafo incompleto** se `RequestFacilitiesList`/`RequestFacilityData` forem instáveis (R02; Q-14) — EXPERIMENTAL.
- **Qualidade variável** de dados de táxi em cenários de terceiros; só dois defeitos reais documentados (largura acima de 1.000 ft no EDDM, 2020; rótulos duplicados no LKPR, 2024; R03 §Q02) — COMPROVADO para esses casos, POSSÍVEL para o resto.
- **Nenhum projeto público** demonstra roteamento de táxi por SimConnect no MSFS 2020; o padrão só está provado no 2024 (`mrlm-net`, R03 §Q08).
- **Falsos positivos** do monitor (paradas e desvios), mitigados por histerese e por margens configuráveis; nenhum limiar foi validado (R03 §6).
- **Sem envergadura** na fonte (doc 03): restrição de largura desligada e margem de nariz desconhecida até o usuário informar.
- **Fraseologia FAA** do progressive taxi lida só por resumo de busca (R03 §6).
- **Comparação 2020 × 2024** campo a campo não foi feita (R03 §6): nada do 2024 é assumido aqui.

## 8. Pendências para o arquiteto-chefe

| ID | Pendência |
|---|---|
| P07-01 | Quem grava a calibração (`taxi_calibration`, `taxi_geo`) e o `GraphQualityReport` no banco: proposta, o pipeline de extração (doc 04) chama `IGraphCalibrator`/`IGraphValidator` depois da extração quente e grava pelo Simulator Database Manager (doc 13); em voo, o banco continua somente leitura. Alinhar com os docs 04 e 13 |
| P07-02 | `IClearanceView` (leitura imutável das autorizações) é citado aqui como interface do doc 05 §3.11; o doc 05 precisa defini-la |
| P07-03 | D07-07: o ATC Engine chama `Activate`/`Deactivate` do monitor diretamente (interface), e o monitor responde só por eventos. É chamada entre módulos via `Contracts`, compatível com 02 §3; confirmar com o doc 05 |
| P07-04 | Métodos de `ISimulatorDatabase` usados aqui (`GetAirport`, `GetRunways`, `GetTaxiGraphInputs`, `FindNearestAirports`) vêm do R09 §4.5; o doc 13 fixa os nomes |
| P07-05 | Divergência na regra de pista em uso entre R04 §Q08 (adotada: 5 kt, desempates, histerese de 10 min) e R03 §Q07 (calmo abaixo de 3 kt, troca com diferença de 5 kt). Confirmar a regra no doc 05 |
| P07-06 | Campos da seção `surface` do Flight State (02 §5): este documento propõe `SurfaceLocation` (3.10) como conteúdo; confirmar |

### 8.1 Resolução do arquiteto-chefe (2026-12-10)

- P07-01: aceito; vira requisito de interface para os docs 04 e 13.
- P07-02, P07-03, P07-05: repassados ao doc 05 (em redação), que deve definir `IClearanceView`, a chamada ao monitor e a regra de pista em uso (R04 §Q08).
- P07-04: repassado ao doc 13.
- P07-06: aceito; `SurfaceLocation` é o conteúdo da seção `surface`.

## 9. Cobertura dos requisitos

| ID | Título (matriz) | Onde | Situação |
|---|---|---|---|
| NFR-025 | Dados ausentes ou inconsistentes no cenário | 3.4 | coberto |
| SIM-023 | Posição relativa às instalações | 3.7, 3.10 | coberto (cálculo; dados de entrada no doc 03) |
| SIM-040 a SIM-043 | Facilities, aeroportos, pistas, cabeceiras | 3.1 | coberto (cabeceira derivada, V-07) |
| SIM-045 a SIM-049 | Pontos, caminhos, nomes, pontos de espera, hold short | 3.3 | coberto; hold short derivado (V-03, V-06) |
| SIM-050, SIM-051 | Estacionamentos, gates | 3.3.5, 3.9.2 | coberto; companhia por gate INDISPONÍVEL |
| DATA-001, DATA-002 | Aeroporto ativo; sem aeroporto genérico da internet | 3.1, 5 | coberto |
| DATA-034, DATA-035 | Táxi e estacionamentos no banco | 3.3 | coberto (esquema no doc 13) |
| ATC-018 | Ground: pushback | 3.9.3 | parcial: só direção derivada; ponto de pushback INDISPONÍVEL |
| ATC-019 a ATC-024 | Ground: táxi, circulação, taxiways, hold short, travessia, pontos de espera | 3.5, 3.6 | coberto (fatos); decisão e fraseologia no doc 05 |
| ATC-025, ATC-060 | Estacionamento; condução ao estacionamento final | 3.9.2, 3.7.4 | coberto |
| ATC-106, ATC-107 | Validação: taxiway presente; na cabeceira | 3.10 | coberto |
| TAXI-001 a TAXI-011 | Estrutura, grafo, nós, segmentos, interseções, hold short, pistas, estacionamentos, gates, entradas/saídas, fechados | 3.3 | coberto; fechado = só `CLOSED` nos dados |
| TAXI-012 a TAXI-015 | Algoritmo, posição e destino, rota válida, instrução | 3.5, 3.6 | coberto |
| TAXI-016 a TAXI-019 | Progresso, taxiway errada, parada, ultrapassagem | 3.7 | coberto; limiares a calibrar (V-10, V-11) |
| TAXI-020 | Progressive taxi | 3.8 | coberto |
| TAXI-021, TAXI-022 | Sem identificação; dados incompletos | 3.4, 3.6 | coberto |
| TAXI-023, TAXI-024 | Interseções complexas; múltiplas pistas | 3.5, 3.9.1 | coberto |
| TAXI-025, TAXI-026 | Aeronaves grandes; largura e peso | 3.5.4 | parcial: largura desligada sem envergadura e fator calibrado |
| TAXI-027 | Vias fechadas | 3.3 | coberto só para `CLOSED` nos dados; fechamento operacional INDISPONÍVEL |
| TAXI-028, TAXI-029 | Cenários de terceiros; divergência cenário × cartas | 3.4, 5 | coberto (cartas nunca lidas, ADR-0002) |
| TAXI-030 a TAXI-032 | Orientação pelo grafo; não inventar vias; indisponível, alternativa ou recusa | 3.4.2, 3.6 | coberto |
