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

#### 3.2.4 Autoteste com hipótese fixa

Se `method=fixed-hypothesis`, a construção do grafo recalcula o erro mediano das arestas `RUNWAY` dessa hipótese; erro maior que `LIMIAR_RESIDUO` dispara a calibração completa e um alerta (`APT_COORD_CALIBRATION_FAILED` se nenhuma passar). Isso detecta aeroporto de terceiros com convenção diferente.

#### 3.2.5 Diagnósticos derivados da calibração

1. **Referência da proa de pista:** com o quadro aprovado, compara-se a direção de cada aresta `RUNWAY` com `HEADING` e com `HEADING ± MAGVAR`; a menor diferença define `headingRef` (`TRUE` ou `MAGNETIC`); sem diferença significativa entre as duas (declinação pequena), `UNVERIFIED`.
2. **Orientação das extremidades:** compara-se a proa do `START` tipo `RUNWAY` de mesmo número com `HEADING` (3.1 item 2).
3. **Plausibilidade:** extensão do grafo contra as dimensões das pistas e estacionamentos; valores fora de faixa vão para o relatório de qualidade (3.4).
