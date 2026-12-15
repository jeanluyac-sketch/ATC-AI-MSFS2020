# R04 — Arquitetura ATC

Frente R04 · Opus 5.5 · consultas em 2026-11-16 (SDK MSFS) e 2026-12-07 (ICAO, FAA, DECEA, produtos) · estado: **parcial**. Todas as perguntas foram respondidas, mas faltam: (a) leitura direta das publicações DECEA (portal devolveu 403) e do texto da FAA (faa.gov devolveu 403); (b) a comparação campo a campo com a árvore MSFS 2024 do SDK (página truncada ou 404); (c) testes no simulador real (seção 6).

Convenções deste relatório:

- `[n]` remete à seção 7.
- **Regra do aplicativo** = regra determinística proposta por esta frente. Não é um dado do simulador nem um dado real importado. Valores numéricos marcados assim são parâmetros iniciais e ficam configuráveis.
- Tudo que não foi lido nesta consulta vem marcado como *não verificado nesta consulta*.

---

## 1. Resumo executivo

1. **O MSFS 2020 registra frequências de Center, mas só como filhas de aeroportos.** No Facilities do 2020, `FREQUENCY` é filho de `AIRPORT`, e o enum `TYPE` vai de 0 a 15, incluindo `CENTER` (10), `CPT` (14) e `GCO` (15) [2]. Não existe entidade de facility para ACC/FIR. A lista de valores de `COM ACTIVE FREQ TYPE` não contém Center: são ATIS, UNI, CTAF, GND, TWR, CLR, APPR, DEP, FSS e AWS [1]. Consequência: na maior parte do mundo, o Center/ACC **não terá frequência fundamentada nos dados**. Esse é o maior conflito entre o master prompt (Center com setores) e o ADR-0001. Proponho ADR específico (seção 3, D3). — `DOCUMENTADO` · `2020 confirmado` · confiança alta quanto ao enum; média quanto à cobertura real, que depende de teste.
2. **O simulador tem limites de espaço aéreo, mas o SimConnect não os expõe.** O Avionics Framework do MSFS 2020 (JavaScript, dentro do simulador) acessa `BoundaryFacility`: polígono, `minAlt`/`maxAlt` e `BoundaryType`, que inclui Center, ClassB–D, Tower, Clearance, Ground, Departure e Approach [5][6][7]. A API do SimConnect 2020 não tem função de espaço aéreo [2][3]. Um app externo só chega a esses dados por uma ponte executada dentro do simulador (pacote JS/WASM). — `DOCUMENTADO` (existência) / `POSSÍVEL`–`EXPERIMENTAL` (ponte) · `2020 confirmado` · confiança média.
3. **A estação deve ser resolvida por pontuação, não por igualdade de frequência.** O resolvedor combina a base extraída (frequências por aeroporto, `NAME`, posição) com o que o próprio simulador já resolveu: `COM ACTIVE FREQ IDENT`, `COM ACTIVE FREQ TYPE` e `COM ACTIVE LATLONALT`, este com valor-sentinela quando a estação não está ligada a um aeroporto [1]. O resultado é sempre `RESOLVED`, `AMBIGUOUS` ou `UNKNOWN`. — `DOCUMENTADO` (insumos) / `POSSÍVEL` (algoritmo) · `2020 confirmado` para os SimVars · confiança média.
4. **Meteorologia só no ponto da aeronave.** Os SimVars ambientais do 2020 (vento verdadeiro, `SEA LEVEL PRESSURE`, temperatura, visibilidade, precipitação) são medidos na posição da aeronave [4]. As funções de METAR/estação do SimConnect estão **depreciadas no MSFS 2020** [3]. Não há SimVar de teto ou nuvens na página consultada [4]. Logo: o ATIS da origem pode ser montado com o avião no solo; o ATIS do destino, à distância, não tem fonte fiel. A proposta é um ATIS "por proximidade", com campos indisponíveis declarados (Q12). — `DOCUMENTADO` · `2020 confirmado` · confiança alta.
5. **Recomendo fraseologia híbrida orientada a gabaritos.** O motor escolhe a ação e preenche os itens críticos (frequência, pista, altitude/nível, rumo, velocidade, squawk, via de táxi, procedimento, limite de autorização). Gabaritos determinísticos por perfil regional produzem o texto. A IA faz a interpretação (NLU) e, opcionalmente, varia só trechos não críticos. Toda saída passa por um validador que reextrai os itens do texto e os compara ao que o motor autorizou. Com IA indisponível, o modo de contingência usa os mesmos gabaritos. — `POSSÍVEL` · confiança alta.
6. **Arquitetura orientada a eventos, em processo único, com estado de voo versionado de escritor único.** Não recomendo barramento distribuído. A taxonomia de eventos e o contrato de resposta estão na seção 4. — `POSSÍVEL` · confiança alta.
7. **Edições das fontes de fraseologia:**
   - ICAO Doc 4444: 16ª edição; a Emenda 13 aparece com data 27/11/2025 e a Emenda 14 com aplicabilidade em 26/11/2026 [10][11].
   - Anexo 10 vol. II: 7ª edição (2016); a emenda 94 aparece com data 27/11/2025 [13].
   - Doc 9432: 4ª edição, 2007, paga, USD 110 [12].
   - FAA JO 7110.65: a versão BB com Change 3, efetiva em 9/7/2026, aparece como vigente [14][15]. Um registro da FAA cita uma versão **CC** emitida em 23/11/2026, não confirmada [17].
   - DECEA (ICA 100-12, ICA 100-37, MCA 100-16): edições vigentes **não confirmadas**, porque o portal devolveu 403 [19].

   — `DOCUMENTADO` com divergências · confiança média.
8. **As regras de cotejamento são estáveis e implementáveis deterministicamente.** Itens obrigatórios: autorização de rota, autorizações e instruções de pista (entrar, pousar, decolar, manter antes de, cruzar, regressar), pista em uso, ajuste de altímetro, código SSR, níveis, rumo e velocidade, nível de transição [21]. Fonte secundária; o texto primário da ICAO não pôde ser aberto [22]. — `DOCUMENTADO` (secundário) · confiança média.
9. **Os produtos de referência usam dados do mundo real.** SayIntentions.AI declara dados de táxi reais e horários reais [25]. O BeyondATC declara espaço aéreo dos EUA a partir de dados reais e tráfego com base em histórico do FlightRadar24 [23][24]. Servem como referência funcional (handoff automático, ATIS, copiloto que fala com o ATC, PM com troca de frequência), **não** como modelo de dados: a abordagem deles é incompatível com o ADR-0001. — `DOCUMENTADO` (declaração do fabricante) · confiança média.
10. **O simulador não fornece a altitude de transição.** Os campos de `AIRPORT` do 2020 não incluem `TRANSITION_ALTITUDE`/`TRANSITION_LEVEL` [2]. Fica `INDISPONÍVEL` nos dados do simulador; é preciso uma decisão do proprietário sobre "regras regulatórias regionais" × "dados de cenário" (seção 3, D4). — `INDISPONÍVEL` · `2020 confirmado` · confiança alta.

---

## 2. Respostas às perguntas

### R04-Q01 — Estações, tipos de frequência do MSFS 2020 e Arrival × Approach

**Resposta direta.** As entidades de serviço propostas e o mapeamento para os dados do simulador estão na tabela abaixo.

| Estação (entidade) | Função operacional | Tipo em `FREQUENCY.TYPE` (Facilities 2020) [2] | String em `COM ACTIVE FREQ TYPE` [1] | Disponibilidade nos dados |
|---|---|---|---|---|
| ATIS | Difusão automática | 1 ATIS | `ATIS` | Frequência: sim. Conteúdo: o app gera (Q12) |
| AWOS/ASOS | Difusão meteorológica automática | 12 AWOS, 13 ASOS | `AWS` | Frequência: sim. Conteúdo: o app gera |
| Clearance Delivery | Autorização IFR | 7 CLEARANCE | `CLR` | Onde houver no cenário |
| Pre-taxi / Remote clearance | Autorização antes do táxi; autorização remota | 14 CPT, 15 GCO | sem string própria (*verificar*) | Raro; tratar como CLR |
| Ground | Pushback, táxi, travessias | 5 GROUND | `GND` | Onde houver |
| Pátio (Apron) | Pátio, pushback | **sem tipo próprio** | — | Só por heurística sobre `NAME` (ex.: "Apron", "Ramp", "Pátio") com tipo GROUND: `EXPERIMENTAL` |
| Tower | Pista, circuito | 6 TOWER | `TWR` | Onde houver |
| Departure | Saída terminal | 9 DEPARTURE | `DEP` | Onde houver |
| Approach | Chegada terminal | 8 APPROACH | `APPR` | Onde houver |
| Arrival / Director / Final | Sub-posições do terminal | **sem tipo próprio** (APPROACH + `NAME`) | `APPR` | Só por `NAME`: `EXPERIMENTAL` |
| Center / ACC | Rota | 10 CENTER (filho de aeroporto) | **não há string** | Esparso; ver conclusão 1 |
| FSS | Informação de voo | 11 FSS | `FSS` | Onde houver |
| UNICOM | Rádio de aeródromo sem controle | 3 UNICOM | `UNI` | Onde houver |
| CTAF | Frequência comum de autoanúncio | 4 CTAF | `CTAF` | Onde houver |
| MULTICOM | Autoanúncio sem estação de solo | 2 MULTICOM | sem string própria | Onde houver |
| AFIS / "Rádio" (Brasil) | Informação de voo de aeródromo | **sem tipo próprio** | — | Só por `NAME` ("Radio", "Rádio", "Information", "AFIS"), com tipo UNICOM/CTAF/FSS: `EXPERIMENTAL` |

Fontes: o enum 0–15 está em [2], árvore `/html/` do SDK (a do 2020). A página traz rodapé ©2023 e não menciona a versão no corpo: a atribuição ao 2020 vem da árvore. A lista de strings está em [1], página que cita o MSFS 2020 explicitamente.

**Estrutura proposta.** Separar **estação** (dado do simulador: aeroporto, tipo, frequência, `NAME`, posição) de **controlador** (entidade lógica do app com papel, estado e permissões, conforme o ADR-0004). Um controlador "Ground KXXX" pode ter mais de uma frequência; uma frequência pode servir a mais de um papel (por exemplo, Tower que também faz Ground à noite). Isso só é declarado quando os dados mostram uma única frequência para os dois papéis, ou por regra do aplicativo de delegação de função (Q04, "frequências ausentes").

**Arrival × Approach — recomendação.** Não criar Arrival como tipo de controlador separado. Criar **um papel `APPROACH` com sub-posições opcionais** (`ARRIVAL`, `DIRECTOR`/`FINAL`), instanciadas só quando o cenário tiver mais de uma frequência APPROACH no mesmo aeroporto com `NAME` distinguível. Justificativa:

- o simulador não tem tipo "Arrival" [2];
- a divisão varia muito entre regiões (TRACONs dos EUA com várias posições; APP brasileiros com setores);
- separar sem dados exigiria inventar frequências, o que viola o ADR-0001.

A divisão Arrival/Final, quando existir, é uma regra do aplicativo de handoff interno (por distância ao FAF), não um dado do mundo real.

**Categoria:** `DOCUMENTADO` (enum e strings) / `POSSÍVEL` (modelo) / `EXPERIMENTAL` (heurística de `NAME`). **Versão:** 2020 confirmado (enum e strings); a comparação com o 2024 não foi verificada. **Evidências:** [1][2].

### R04-Q02 — Espaço aéreo e setores

**Resposta direta.**

1. **SimConnect (2020):** a API não tem função de espaço aéreo [3]. O Facilities tem só quatro entradas: AIRPORT, WAYPOINT, NDB e VOR, nenhuma de fronteira [2]. Uma thread oficial de suporte ao desenvolvedor indica que fronteiras não estão disponíveis (ou não estão documentadas) por `AddToFacilityDefinition` e aponta o carregador JS como caminho [8]. A thread não abriu (erro de certificado); usei só o trecho do buscador. `INDISPONÍVEL` via SimConnect · `2020 confirmado`.
2. **Avionics Framework (JS no simulador, 2020):** `BoundaryFacility` traz `id`, `name`, `type: BoundaryType`, `minAlt`/`maxAlt` com `minAltType`/`maxAltType`, `vectors` e `lods`, além do retângulo envolvente [6]. `BoundaryType` inclui Center (1), ClassA–G (2–8), Tower (9), Clearance (10), Ground (11), Departure (12), Approach (13), MOA, Restricted e outros [5]. A página de navdata confirma "Boundary" como um dos cinco tipos acessíveis pelo sistema de facilities JS [7]. `DOCUMENTADO` · `2020 confirmado`. **Não há campo de frequência** na fronteira [6].
3. **Acesso por app externo:** exige um pacote no simulador (instrumento JS ou módulo WASM com acesso ao FacilityLoader) que publique os polígonos ao app, por exemplo via Client Data do SimConnect. `POSSÍVEL`/`EXPERIMENTAL`: depende de pacote na pasta Community, de mudanças do framework entre Sim Updates e de memória das sessões de busca [7]. Decisão para R01/R02.

**Uso proposto, em camadas:**

- **Nível A (preferido), fronteiras do simulador via ponte:** setor = polígono `BoundaryType.Center`/`Approach`/`Departure`/`Tower`, com faixa vertical. O vínculo fronteira → frequência é heurístico (proximidade do aeroporto que publica a frequência e semelhança de `name`) e sai com confiança, nunca como certeza.
- **Nível B, regras do aplicativo quando não há fronteiras.** Todas são regras do aplicativo, parametrizáveis por perfil, e não reproduzem dados reais:

| Zona lógica | Regra do aplicativo (valor inicial) | Controlador responsável |
|---|---|---|
| Superfície do aeroporto | `SIM ON GROUND` e posição dentro do perímetro do aeroporto (envoltória de pistas e taxiways da base) | Ground (ou Tower na pista) |
| Zona de aeródromo | raio de 5 NM do ponto de referência e até 2.500 ft AGL | Tower |
| Zona terminal | raio de 40 NM do aeroporto que tem frequência APPROACH/DEPARTURE, até FL100 (configurável) | Departure (subindo) / Approach (descendo) |
| Rota | fora de todas as zonas terminais | Center, **somente** se existir frequência CENTER resolvível no alcance; senão, "sem serviço de rota" (D3) |
| Setores de Center (app) | troca de setor quando o aeroporto com frequência CENTER mais próximo, com alcance válido, muda, com histerese de 10 NM | Center (instância por frequência) |

O app nunca rotula essas zonas como "classe C" ou "TMA São Paulo". São zonas lógicas do aplicativo. O nome falado é o da estação nos dados (`NAME` da frequência ou nome do aeroporto mais o papel).

**Categoria:** A = `DOCUMENTADO` + `EXPERIMENTAL`; B = `POSSÍVEL`. **Versão:** 2020 confirmado (fronteiras no framework JS); o comportamento no 2024 não foi verificado. **Evidências:** [2][3][5][6][7][8].

### R04-Q03 — Resolução frequência → estação

**Entradas:**

- `COM ACTIVE FREQUENCY:n`, `COM STANDBY FREQUENCY:n`, `COM SPACING MODE:n` [1];
- `COM ACTIVE FREQ IDENT:n`, `COM ACTIVE FREQ TYPE:n` e `COM ACTIVE LATLONALT:n` (com sentinela: altitude ≤ 0 indica estação fora de aeroporto) [1];
- `COM TRANSMIT:n`, `COM RECEIVE:n`, `COM STATUS:n` (−1 inválido, 0 OK, 1 inexistente, 2 sem energia, 3 falha), `PILOT TRANSMITTER TYPE` [1];
- posição, altitude e `SIM ON GROUND` da aeronave (R01);
- a base extraída, com aeroportos, frequências (`TYPE`, Hz, `NAME`) e posição da torre ou do aeroporto [2];
- o contexto do motor: handoff pendente com frequência esperada, controlador atual e fase.

**Algoritmo (PROPOSTA, pseudocódigo):**

```
resolve(radio):
  if COM STATUS != 0 or not COM RECEIVE: return UNKNOWN(reason=RADIO_NOT_RECEIVING)
  f = normalize_channel(active_freq, spacing_mode)          # canal 25 kHz / 8,33 kHz
  cands = db.frequencies_matching(f, tolerance=channel)     # mesma frequência em qualquer lugar
  cands = [c for c in cands if range_ok(c, aircraft)]       # horizonte rádio + teto por tipo (regra do app)
  for c in cands:
    s = 0
    s += 40 if sim_ident matches c.airport.icao (or c.name)  # o simulador já resolveu
    s += 20 if sim_type maps to c.type
    s += 15 if sim_latlonalt valid and dist(sim_latlonalt, c.pos) < 2 NM
    s += 15 if c == expected_handoff_target
    s += 10 * proximity_score(c)                             # mais próxima = maior
    s += 5  if c.type plausible for current phase
    s -= 30 if c.type == CENTER and not sector_rule_ok(c)
    c.score = s
  best, second = top2(cands)
  if best is None: return UNKNOWN(reason=NO_STATION_IN_RANGE)
  if best.score >= 60 and best.score - second.score >= 15: return RESOLVED(best, confidence)
  return AMBIGUOUS([best, second, ...])
```

**Regras de alcance** (regra do aplicativo): horizonte rádio aproximado d(NM) ≈ 1,23·(√h_aeronave_ft + √h_estação_ft). Tetos por tipo: GND/CLR/CPT/Apron 15 NM; TWR 30 NM; ATIS/AWOS 60 NM; APP/DEP 80 NM; CENTER 250 NM. O BeyondATC trabalha com 250 NM de alcance máximo de sintonia, segundo informação pública [27]; uso o número como referência, *não verificado nesta consulta como valor do simulador*.

**Frequências reutilizadas.** A mesma frequência em vários aeroportos é resolvida pela combinação de alcance, distância e confirmação do simulador (`IDENT`/`LATLONALT`). Com duas estações plausíveis e diferença pequena de pontuação, o resultado é `AMBIGUOUS`: o controlador não responde e o PM ou a interface avisam "frequência compartilhada por X e Y". Nunca se escolhe em silêncio.

**Resultado "desconhecido".** Nenhuma estação responde (como no rádio real), o evento `FrequencyUnresolved` é registrado e a interface informa. Se havia handoff pendente, aplica-se o tratamento "frequência errada" (Q04).

**Alerta para R01.** `COM ACTIVE FREQUENCY` aparece em BCD16 [1]. Com 4 dígitos BCD não se representam canais de 8,33 kHz. É preciso confirmar com R01 a leitura em Hz/MHz ou outra variável. *Não verificado nesta consulta.*

**Categoria:** `DOCUMENTADO` (insumos) / `POSSÍVEL` (algoritmo). **Versão:** 2020 confirmado (SimVars); a semântica real de `COM ACTIVE FREQ IDENT` para estações não aeroportuárias depende de teste. **Evidências:** [1][2][27].

### R04-Q04 — Máquinas de estados, handoff e casos anômalos

#### Máquina de estados das fases do voo (PROPOSTA)

```mermaid
stateDiagram-v2
    [*] --> Parked
    Parked --> ClearanceDelivered: IFR clearance readback OK
    Parked --> TaxiOut: VFR taxi clearance
    ClearanceDelivered --> Pushback: pushback approved
    ClearanceDelivered --> TaxiOut: taxi clearance
    Pushback --> TaxiOut: taxi clearance
    TaxiOut --> HoldingShort: stopped at holding point
    HoldingShort --> LinedUp: line up clearance
    HoldingShort --> TakeoffRoll: takeoff clearance
    LinedUp --> TakeoffRoll: takeoff clearance
    TakeoffRoll --> RejectedTakeoff: decel on runway
    RejectedTakeoff --> TaxiOut: vacated runway
    TakeoffRoll --> InitialClimb: airborne
    InitialClimb --> Departure: above tower zone
    InitialClimb --> Pattern: VFR circuit
    Pattern --> Final: turned final
    Departure --> Enroute: leaves terminal zone
    Enroute --> Descent: top of descent or ATC descent
    Descent --> Approach: enters terminal zone inbound
    Approach --> Final: established on final
    Final --> Landing: touchdown
    Final --> GoAround: go-around detected or instructed
    GoAround --> Approach: IFR missed or vectors
    GoAround --> Pattern: VFR
    Landing --> RunwayExit: speed below taxi limit
    RunwayExit --> TaxiIn: clear of runway
    TaxiIn --> Parked: engines off at parking
    Parked --> [*]
```

Sobreposições ortogonais (estados paralelos, não fases): `Emergency{none, PAN, MAYDAY}`, `CommState{normal, lostCommSuspected, NORDO}` e `SyncState{synced, degraded, resyncing}`.

As transições são disparadas por eventos validados pelo motor: telemetria com histerese, autorização registrada, cotejamento aceito. Detecções geométricas (holding point, saída de pista) vêm de R03.

#### Máquina de estados de um controlador, por aeronave (PROPOSTA)

```mermaid
stateDiagram-v2
    [*] --> Unavailable: station absent in sim data
    [*] --> Idle: station resolved in data
    Idle --> Expecting: inbound handoff issued by previous controller
    Idle --> Controlling: valid initial call (no handoff, e.g. first contact)
    Expecting --> Controlling: initial call received on own frequency
    Expecting --> Idle: handoff cancelled or timeout
    Controlling --> AwaitingReadback: clearance or instruction issued
    AwaitingReadback --> Controlling: readback correct
    AwaitingReadback --> AwaitingReadback: readback wrong, correction issued
    AwaitingReadback --> CommCheck: no reply after retries
    Controlling --> HandoffIssued: transfer condition met
    HandoffIssued --> HandoffAcknowledged: readback of contact instruction
    HandoffIssued --> CommCheck: no reply
    HandoffAcknowledged --> Released: pilot left frequency
    HandoffAcknowledged --> Controlling: pilot still on frequency after T2, reminder
    CommCheck --> Controlling: pilot answers
    CommCheck --> LostComm: no answer after T3
    LostComm --> Controlling: contact regained
    Released --> Idle
    Unavailable --> [*]
```

Invariantes do motor: no máximo **um** controlador em `Controlling`, `AwaitingReadback` ou `HandoffIssued` por aeronave. Um único controlador seguinte pode estar em `Expecting`. Mudanças de estado só acontecem por evento; a IA nunca muda estado diretamente.

#### Protocolo de handoff (PROPOSTA)

```mermaid
sequenceDiagram
    participant E as ATC Engine
    participant A as Controlador atual
    participant P as Piloto ou PM
    participant R as ATC Station Resolver
    participant B as Controlador seguinte
    E->>A: TransferConditionMet(target=B, freq from sim data)
    A->>P: "contact B freq" (gabarito)
    E->>B: state = Expecting
    P->>A: readback "freq, callsign"
    E->>E: validate readback (freq matches)
    alt readback errado ou ausente
        A->>P: correção ou repetição (até 2x), depois CommCheck
    end
    P->>R: troca do COM ativo no cockpit
    R->>E: FrequencyChanged(resolved=B, confidence)
    alt resolvido = B
        P->>B: chamada inicial
        B->>P: resposta (identificação, instrução)
        E->>A: Released
    else resolvido = outra estação X
        Note over E: X responde com "wrong frequency, contact B freq" se X tiver estado Controlling-able
    else UNKNOWN ou AMBIGUOUS
        Note over E: silêncio no rádio, alerta do PM ou da UI, timer T3
    else piloto não troca após T2
        A->>P: lembrete "contact B freq"
    end
```

**Temporizadores** (regra do aplicativo, valores iniciais): T1 = 10 s sem cotejamento → repetir; T2 = 60 s sem troca após cotejamento → lembrete; T3 = 120 s sem chamada em lugar nenhum → `CommCheck`. Depois de 2 tentativas sem resposta, a aeronave vai para `LostComm`: o motor congela autorizações novas e mantém só as já cotejadas.

**Casos anômalos:**

| Situação | Comportamento proposto |
|---|---|
| Piloto não troca a frequência | O controlador atual continua sendo o único que fala e repete a instrução após T2. Nenhuma outra estação "assume" (master 4.2). O PM avisa. |
| Troca para frequência errada, resolvida para outra estação X | X responde só com um gabarito de redirecionamento, com a frequência correta tirada dos dados. X não emite autorização. |
| Troca para frequência sem estação (UNKNOWN) | Silêncio. O PM ou a UI informam "nenhuma estação identificada". Volta ao normal quando a frequência certa for sintonizada. |
| Frequência ambígua | Silêncio e aviso de ambiguidade. A interface permite ao usuário escolher a estação entre as candidatas dos dados; isso é registrado como `UserDisambiguation`, não como certeza. |
| Piloto chama a estação errada pelo nome, na frequência certa | O controlador da frequência sintonizada responde com o próprio nome ("..., [Tower], go ahead") e segue. Em caso de pedido fora do papel dele, responde com redirecionamento. |
| Piloto pede algo fora do papel (ex.: táxi ao Center) | O motor nega a ação. O controlador diz "unable" e indica a estação competente, quando houver nos dados. |
| Aeroporto sem torre (sem TWR nos dados) | Modo não controlado: sem controlador de pista. CTAF/UNICOM/MULTICOM só registram os autoanúncios do piloto. Se houver UNICOM, o app pode dar **informação de tráfego e vento** (sem autorizações). |
| CLR ausente | Delegação por regra do aplicativo: CLR → GND → TWR (primeira existente). Faz Clearance quem existir e for local. Se não houver nenhum, o IFR recebe autorização por APP/DEP/CENTER no ar, se existir, ou fica sem autorização (D3). |
| GND ausente, TWR presente | A Tower acumula Ground (prática comum, *não verificado nesta consulta*). |
| DEP ausente | APP do mesmo aeroporto acumula Departure. Senão, CENTER. Senão, "sem serviço radar" e o voo segue sem controle de saída. |
| APP ausente | DEP acumula a função. Senão, CENTER. Senão, a chegada IFR é transferida direto para a Tower em distância fixa (regra do aplicativo: 15 NM), com aproximação por conta do piloto e sem vetoração. |

**Categoria:** `POSSÍVEL`. **Versão:** independente do simulador, exceto os insumos (2020 confirmado). **Evidências:** [1][2]; referência funcional de handoff automático e alcance [23][27].

### R04-Q05 — Fontes de fraseologia

| Fonte | Edição vigente encontrada | Acesso | Limites de uso | Evidência |
|---|---|---|---|---|
| ICAO Doc 4444 (PANS-ATM) | 16ª ed.; Emenda 13 (27/11/2025); Emenda 14 aprovada, com implementação em 26/11/2026 | Pago (loja ICAO). A cópia pública no ATMiKIT estava em manutenção | Direitos da ICAO: parafrasear e referenciar parágrafos; não reproduzir | [10][11][22] |
| ICAO Anexo 10 vol. II | 7ª ed. (jul/2016); emenda 94 com data 27/11/2025 (fonte: apresentação da ICAO) | Pago | Idem | [13] |
| ICAO Doc 9432 | 4ª ed., 2007 (USD 110; PDF protegido/eLibrary). Nenhuma 5ª edição encontrada | Pago | Idem | [12] |
| FAA JO 7110.65 | **BB**, emitida em 20/02/2025; Change 2 efetiva em 22/01/2026; Change 3 efetiva em 09/07/2026. Um registro da FAA cita **CC** emitida em 23/11/2026 (não confirmado) | Gratuito (HTML/PDF), mas faa.gov devolveu 403 a este agente | Obra do governo dos EUA, em princípio domínio público (*não verificado nesta consulta*) | [14][15][16][17] |
| FAA Pilot/Controller Glossary | Parte do pacote AIM/7110.65 | Gratuito | Idem | *não verificado nesta consulta* (403) |
| DECEA ICA 100-12 (Regras do Ar) | Citada pelo gov.br como norma vigente; edição não confirmada | Gratuito em publicacoes.decea.mil.br (403 a este agente) | Atos oficiais; *regime autoral não verificado nesta consulta* | [18][19] |
| DECEA ICA 100-37 (Serviços de Tráfego Aéreo) | Existência confirmada por citação na MCA 100-16; edição não confirmada | Idem | Idem | [20] |
| DECEA MCA 100-16 (Fraseologia) | Última edição com texto localizado: 2016 (Portaria 231/DGCEA, BCA 182 de 24/10/2016); citação a uma edição de 2021 em artigo | Idem; só foi achada cópia de terceiros (PDF ilegível pela ferramenta) | Idem | [20] |

**Diferenças regionais a parametrizar** (perfis `ICAO-EN`, `FAA-EN`, `DECEA-PT`, `DECEA-EN`). Itens de conhecimento geral, *não verificados nesta consulta* contra o texto primário:

| Tema | ICAO (EN) | FAA (EN) | DECEA (PT) |
|---|---|---|---|
| Subida/descida | "climb to FL…", "descend to altitude…" | "climb and maintain…" | "suba e mantenha…", "desça e mantenha…" |
| Altímetro | "QNH 1013" (hPa) | "altimeter 2992" (inHg) | "QNH 1013" |
| Frequência | "one two one decimal niner" | "one two one point niner" | "um dois um decimal nove" |
| Táxi | "taxi to holding point runway 27 via…" | "runway 27, taxi via…"; travessia de pista exige instrução explícita | "táxi para o ponto de espera pista 27 via…" |
| Alinhamento | "line up and wait" | "line up and wait" | "alinhe e mantenha" |
| Nível de transição | Nível/altitude de transição por aeródromo ou região | 18.000 ft / FL180 (fixo) | Por aeródromo (AIP) |
| Números | "tree", "fife", "niner" | Idem no AIM | Números em português; "meia" para seis |
| Unidades | kt, ft, hPa, m de visibilidade | kt, ft, inHg, SM | kt, ft, hPa, m |
| Idioma | Inglês | Inglês | Português no tráfego doméstico; inglês no internacional |

Recomendação: cada perfil vira um conjunto de gabaritos e regras de formatação (números, unidades, ordem dos itens). O motor é o mesmo.

**Categoria:** `DOCUMENTADO` (existência e edições, com as ressalvas indicadas). **Evidências:** [10]–[22].

### R04-Q06 — Taxonomia de intenções e cotejamento

**Intenções** (PROPOSTA; cada uma com slots tipados):

| Grupo | Intenções |
|---|---|
| Pedidos | `RequestIfrClearance`, `RequestVfrDeparture`, `RequestPushback`, `RequestTaxi`, `RequestTakeoff`, `RequestLineUp`, `RequestRunwayCrossing`, `RequestClimb`, `RequestDescent`, `RequestDirect`, `RequestVectors`, `RequestApproach(type, runway)`, `RequestLanding`, `RequestTouchAndGo`, `RequestFrequencyChange`, `RequestWeather/ATIS`, `RequestParking`, `RequestProgressiveTaxi` |
| Reportes | `InitialCall`, `PositionReport`, `ReportAltitude`, `ReportReady`, `ReportEstablished`, `ReportRunwayVacated`, `ReportGoAround`, `ReportInformationReceived(ATIS letter)` |
| Respostas | `Readback`, `Acknowledge(roger/wilco)`, `Unable`, `Affirm/Negative` |
| Controle de diálogo | `SayAgain`, `Correction`, `Standby`, `RadioCheck` |
| Emergência | `Mayday`, `PanPan`, `Squawk7700/7600/7500` (só como evento), `MinimumFuel`, `CancelEmergency` |
| Fora de domínio | `Unknown` → o controlador pede "say again". O app nunca improvisa. |

**Itens que exigem cotejamento.** Segundo o resumo da SKYbrary sobre o Anexo 11, cap. 3 [21] (fonte secundária; texto primário inacessível [22]):

- autorizações de rota;
- autorizações e instruções de pista: entrar, pousar, decolar, manter antes de, cruzar, regressar;
- pista em uso;
- ajuste de altímetro;
- código SSR;
- instruções de nível;
- instruções de rumo e de velocidade;
- nível de transição, inclusive o do ATIS.

Acrescentar como regra do aplicativo a **frequência** em instrução de troca (prática universal: o cotejamento é a principal proteção contra troca errada).

**Detecção de cotejamento incorreto (determinística):**

1. O NLU extrai slots do cotejamento: callsign, pista, nível, rumo, velocidade, squawk, frequência, limite de espera, vias.
2. O motor compara com o `PendingClearance.requiredReadbackItems`.
3. O resultado é `COMPLETE`, `MISSING(items)`, `WRONG(item, heard, expected)` ou `CALLSIGN_MISMATCH`.
4. `WRONG` gera o gabarito de correção ("negative, [item correto]", ICAO; em PT: "negativo, …"). `MISSING` de item crítico gera o pedido do item. Para itens não críticos, o motor aceita.
5. Após 2 falhas, o controlador repete a instrução completa e o PM recebe um alerta.

**Repetição.** Para `SayAgain` sem escopo, o motor repete a última transmissão, guardada como texto já validado. Para `SayAgain(item)`, repete só aquele slot.

**Emergência.** `Mayday`/`PanPan` ou squawk 7700 (lido no SimVar, R01) ativam a sobreposição `Emergency`:

- o controlador ativo responde com o gabarito de reconhecimento;
- o motor libera ações prioritárias (vetor direto, pista de preferência do piloto, descida livre de restrição de sequência);
- suprime transferências não essenciais.

7600 entra como `LostComm` e 7500 só é registrado (sem roteiro de ficção). A IA não "conversa livremente" na emergência: as ações continuam vindo do motor.

**Categoria:** `DOCUMENTADO` (lista, secundária) / `POSSÍVEL` (algoritmo). **Evidências:** [21].

### R04-Q07 — Gabaritos × LLM × combinação

| Critério | (A) Só gabaritos | (B) LLM gera tudo + validação | (C) Híbrido: motor e gabarito para o crítico, LLM para NLU e variação não crítica |
|---|---|---|---|
| Risco de alucinação de dados | Nenhum | Alto; depende do validador | Baixo: valores críticos nunca vêm da IA |
| Naturalidade | Média (repetitiva) | Alta | Média–alta |
| Fidelidade à fraseologia | Alta, se bem escrita | Variável | Alta |
| Latência | ~0 | Alta (geração completa) | Baixa: a geração é curta ou opcional |
| Custo de IA | Zero | Alto | Baixo |
| Funciona sem IA | Sim | Não | Sim (degrada para A) |
| Esforço de criação | Alto (gabaritos × perfis) | Baixo | Médio |
| Testabilidade | Excelente | Fraca | Boa |

**Recomendação (PROPOSTA): C.** Pode ser livre, gerado pela IA dentro de limites:

- saudações e despedidas curtas;
- formulação de informação de tráfego a partir de slots do motor (posição relativa, tipo, altitude);
- respostas a perguntas não operacionais dentro do papel (por exemplo, "say again" contextual);
- escolha entre variantes equivalentes de um gabarito.

Nunca pode ser livre: qualquer número ou identificador (frequência, pista, nível/altitude, rumo, velocidade, squawk, QNH, via, procedimento, limite de autorização, letra do ATIS) nem o verbo de autorização ("cleared", "autorizado").

Mesmo no modo C, o texto final passa pelo validador da Q10. Se o texto contiver um item numérico ausente dos slots, ele é rejeitado e o sistema cai para o gabarito puro.

### R04-Q08 — Autorizações sem dados reais

| Elemento | Fonte | Regra determinística (PROPOSTA) | Categoria |
|---|---|---|---|
| Rota | Plano de voo lido do simulador (R01) | "as filed" quando houver plano; limite de autorização = destino do plano. Sem plano: sem autorização IFR; VFR permitido | `POSSÍVEL` |
| SID | `DEPARTURE` do aeroporto nos dados [2] | Atribuir só se existir SID com `RUNWAY_TRANSITION` para a pista em uso e cujo `ENROUTE_TRANSITION` ou última perna coincida com o 1º fixo da rota. Senão, "radar vectors" ou "fly runway heading" (instrução, não procedimento) | `DOCUMENTADO` (dados) / `POSSÍVEL` |
| STAR | `ARRIVAL` nos dados [2] | Mesma lógica, a partir do último fixo da rota e da pista prevista | idem |
| Aproximação | `APPROACH` + `FINAL_APPROACH_LEG` [2] | Escolher o tipo pelo equipamento declarado da aeronave e pela pista. Prioridade, por regra do aplicativo: ILS > RNAV > VOR > NDB > visual | idem |
| Altitude inicial | Restrições das pernas da SID, quando houver | Com SID: "climb via SID" ou a maior restrição de altitude publicada nas pernas. Sem SID: regra do aplicativo = min(cruzeiro do plano; elevação + 5.000 ft, arredondado para 1.000) | `POSSÍVEL` |
| Squawk | Gerado pelo app | Pool por perfil, determinístico, sem códigos especiais (7500/7600/7700; 1200/2000/2200/7000 conforme perfil) e único entre o tráfego conhecido | `POSSÍVEL` |
| Frequência de saída | Dados | DEP do aeroporto → APP → CENTER resolvível. Se não houver nenhuma, a frase é omitida ("…contact departure" não é dito) | `DOCUMENTADO` |
| Altitude/nível de transição | **Não existe** em `AIRPORT` no 2020 [2] | Ver D4: parâmetro do perfil regional (FAA 18.000 ft como regra regulatória) ou valor informado pelo usuário. Sem valor: omitir e marcar `INDISPONÍVEL` | `INDISPONÍVEL` |
| Pista em uso | Vento no ponto da aeronave [4] + pistas dos dados | Maior componente de proa. Desempate: comprimento > ILS disponível > menor número. Vento < 5 kt: preferência configurada ou a mais longa. Histerese: trocar só se o novo vento de cauda passar de 5 kt por 10 min (regra do aplicativo; coordenar com R03) | `POSSÍVEL` |
| Vetoração para a final | Curso final e FAF dos dados | Interceptar a 30° do curso final, pelo menos 2 NM antes do FAF, na altitude do FAF dos dados. Descida em degraus pela altitude mínima publicada nas pernas; sem dado, regra do aplicativo = 1.000 ft acima do maior obstáculo conhecido. Obstáculos não estão nos dados, então usar 3.000 ft AGL e sinalizar | `POSSÍVEL` |
| Separação | Tráfego observado (R07) | Mínimos por regra do aplicativo e perfil: terminal 3 NM / 1.000 ft; rota 5 NM / 1.000 ft (RVSM) ou 2.000 ft. Pista ocupada = nenhuma autorização de pouso ou decolagem | `POSSÍVEL` |
| Sequenciamento | Tráfego observado | Fila FIFO por ETA ao FAF. Instruções de velocidade e vetor de espaçamento até a separação; espera só em fixo dos dados | `POSSÍVEL` |

### R04-Q09 — Arquitetura orientada a eventos

**Vale a pena?** Sim, com escopo contido: barramento **em processo**, síncrono para o motor e assíncrono para IA, áudio e UI. O estado é um `FlightState` imutável e versionado, com um **escritor único** (Flight Session Manager / ATC Engine) aplicando eventos. Benefícios: replay para testes (R10), log auditável, desacoplamento entre IA, áudio e simulador, e reprocessamento após dessincronização. Não recomendo broker externo nem processos separados por controlador: são complexidade sem ganho para um único usuário.

**Taxonomia de eventos (PROPOSTA):**

| Família | Eventos |
|---|---|
| Simulador | `SimConnected`, `SimDisconnected`, `SimPaused/Resumed`, `FlightLoaded`, `AircraftChanged`, `TelemetryTick`, `TeleportDetected`, `SimRestarted` |
| Rádio | `ComActiveChanged(radio, freq)`, `ComStandbyChanged`, `TransmitRadioChanged`, `ComStatusChanged`, `SquawkChanged`, `StationResolved(radio, station, confidence)`, `FrequencyUnresolved`, `FrequencyAmbiguous` |
| Voo | `PhaseChanged`, `RunwayEntered/Exited`, `HoldShortCrossed`, `TaxiDeviation`, `RouteDeviation`, `AltitudeDeviation`, `GoAroundDetected`, `TouchdownDetected` |
| Comunicação | `PilotTransmission(text, confidence, radio)`, `IntentParsed`, `ReadbackEvaluated`, `AtcTransmissionPlanned`, `AtcTransmissionValidated/Rejected`, `AtcTransmissionSpoken` |
| ATC | `ClearanceIssued`, `ClearanceAcknowledged`, `HandoffIssued`, `HandoffCompleted`, `HandoffFailed(reason)`, `ControllerStateChanged`, `EmergencyDeclared/Cancelled`, `LostCommEntered` |
| Dados | `DatabaseStale`, `AirportDataMissing(field)`, `PackageChangeDetected` |
| Saúde | `AiProviderDown/Up`, `SttDown/Up`, `TtsDown/Up`, `InternetDown/Up`, `DesyncDetected`, `ResyncCompleted` |

**Estado compartilhado** (consumido por ATC Agent e PM Agent, só leitura):

```json
{
  "version": 1842,
  "sim": { "connected": true, "paused": false, "aircraftTitle": "…", "dataSource": "SimConnect" },
  "aircraft": { "lat": 0, "lon": 0, "altFt": 0, "onGround": true, "gsKt": 0, "hdgMag": 0, "squawk": "4521" },
  "radios": [{ "index": 1, "activeHz": 121900000, "standbyHz": 0, "transmit": true, "receive": true,
               "station": { "id": "…", "role": "GROUND", "airport": "XXXX", "confidence": 0.92, "status": "RESOLVED" } }],
  "flight": { "phase": "TaxiOut", "plan": { "origin": "…", "destination": "…", "source": "sim" }, "emergency": "none" },
  "atc": { "activeController": "…", "expecting": null, "pendingClearance": null,
           "clearances": [], "assigned": { "altitudeFt": null, "headingMag": null, "speedKt": null, "runway": null } },
  "comms": { "recent": [] },
  "dataQuality": { "airportComplete": false, "missing": ["TRANSITION_ALTITUDE"], "dbStale": false }
}
```

### R04-Q10 — Contrato de resposta e cadeia de validação

O contrato JSON e as regras estão na seção 4. Cadeia antes de transmitir:

1. **Esquema:** JSON válido, campos obrigatórios, enum `responseType`.
2. **Autoridade:** `controllerId` = controlador em estado ativo; `radioFrequencyHz` = frequência do rádio do piloto; `actions` ⊆ `allowedActions` publicadas pelo motor para aquele controlador e estado.
3. **Ancoragem de slots:** um parser determinístico reextrai do `transmissionText` números, pistas, vias, frequências, squawk, procedimentos e callsign. Cada item precisa existir em `slots`, e cada slot precisa ser igual ao valor que o motor forneceu.
4. **Filtro de fraseologia:**
   - sem metatexto ("Claro", "Como controlador", "Resposta:");
   - sem markdown, emojis ou aspas;
   - idioma do perfil;
   - tamanho máximo;
   - começa com o callsign do destinatário (exceto difusões);
   - termina sem pergunta ao piloto fora de contexto.
5. **Consistência temporal:** `stateVersion` usada ≥ versão atual − tolerância, e nenhum evento conflitante (por exemplo, pista ocupada) no intervalo.
6. **Decisão:** aprovado → TTS. Reprovado → **gabarito determinístico** equivalente (se a ação for válida) ou "say again"/"standby". Tudo é registrado com o motivo.

**Categoria:** `POSSÍVEL`.

### R04-Q11 — Produtos de referência (informação pública)

| Produto | O que declara publicamente | Lição para este projeto | Evidência |
|---|---|---|---|
| SayIntentions.AI | Cliente Windows liga o simulador à nuvem. Suporta MSFS 2020/2024, X-Plane, P3D. Copiloto que faz comunicações e checklists. Procedimentos FAA/ICAO, emergências, CPDLC/ACARS/PDC. 15 idiomas nas vozes premium. Ajuste automático de squawk. **Dados de táxi reais e horários reais**. Assinatura (USD 29,95/mês em 2024) | Referência funcional para PM↔ATC e autoajuste de transponder. A fonte de dados é incompatível com o ADR-0001 | [25][26] |
| BeyondATC | App externo via SimConnect. Lista de frequências no app. Handoffs automáticos. Alcance de sintonia de 250 NM com verificação periódica. Copiloto que troca frequência. Reconhecimento de voz em nuvem e LLM híbrido local/nuvem. VFR experimental com CTAF/UNICOM, AFIS/FISO, Air/Ground, FSS. **Classes B/C/D dos EUA a partir de dados reais**. Tráfego com histórico do FlightRadar24. Relatos de "silêncio"/handoff ausente no acesso antecipado. ATC nativo precisa ser desligado | Confirma a necessidade de: estações não controladas e AFIS; alcance; desligar o ATC nativo (R01); tratar falha de handoff. Dados reais: incompatível | [23][24][27][30] |

Nada proprietário foi usado. Os produtos foram citados só pelo comportamento declarado.

### R04-Q12 — Meteorologia e ATIS

**Fonte no simulador (2020):**

- `AMBIENT WIND DIRECTION` (graus verdadeiros) e `AMBIENT WIND VELOCITY` (kt);
- `SEA LEVEL PRESSURE` (mbar); `AMBIENT PRESSURE` (inHg); `BAROMETER PRESSURE` (mbar);
- `AMBIENT TEMPERATURE` (°C);
- `AMBIENT VISIBILITY` (m; visibilidade de partículas, com relatos de problemas);
- `AMBIENT PRECIP STATE` e `AMBIENT PRECIP RATE` [4].

As funções de METAR/estação do SimConnect estão depreciadas no 2020 [3]. Teto e nuvens: não há SimVar na página consultada [4] → `INDISPONÍVEL` (*R01 deve confirmar outras páginas*).

**Regras propostas** (regra do aplicativo):

1. **ATIS da origem:** gerado quando o avião está no solo no aeroporto ou dentro de 5 NM, abaixo de 3.000 ft AGL. QNH = `SEA LEVEL PRESSURE` arredondado para baixo; altímetro inHg no perfil FAA. Vento convertido para magnético com o `MAGVAR` do aeroporto [2], arredondado a 10° e média de 2 min. Temperatura; visibilidade (com aviso de baixa confiança); precipitação. Pista em uso pela Q08. Letra sequencial por aeroporto, que muda quando o vento passa de 30° ou 5 kt, o QNH passa de 1 hPa ou a pista muda.
2. **ATIS do destino a distância:** a amostra no ponto da aeronave não representa o destino. Opções: (a) "ATIS indisponível até X NM"; (b) usar a última amostra obtida dentro do raio; (c) estimar a partir da amostra atual, marcando como estimativa. Recomendo **(a)** com geração assim que a aeronave entrar a 30 NM, abaixo de FL100 (a amostra continua sendo do ponto da aeronave, o que deve ser registrado).
3. **Campos ausentes** (nuvens, teto, ponto de orvalho, RVR) não são ditos. O motor marca `INDISPONÍVEL`. A IA não os preenche.
4. O vento informado pela torre na autorização de pouso/decolagem é a amostra atual da aeronave quando ela está na pista ou na final curta.

**Categoria:** `DOCUMENTADO` (SimVars) / `POSSÍVEL` (regras). **Versão:** 2020 confirmado. **Evidências:** [2][3][4].

### Tabela controlador × responsabilidades × ações permitidas × ações proibidas

| Controlador | Responsabilidades | Ações permitidas (motor) | Ações proibidas |
|---|---|---|---|
| ATIS / AWOS | Difundir informação do aeródromo | `BroadcastInfo` | Qualquer autorização ou resposta a piloto |
| Clearance Delivery (e CPT/GCO) | Autorização IFR | `IssueIfrClearance`, `AssignSquawk`, `AssignSid` (só dos dados), `AssignInitialAltitude`, `IssueDepartureFrequency` (só dos dados), `HandoffTo(GND)` | Táxi, pushback, pista, decolagem, vetores, mudança de nível em voo |
| Pátio (se existir) | Pushback e movimento no pátio | `ApprovePushback`, `TaxiOnApron`, `HandoffTo(GND)` | Táxi em área de manobra, cruzamento de pista, autorização IFR |
| Ground | Pushback, táxi, travessias, estacionamento | `ApprovePushback`, `IssueTaxi(route from graph)`, `HoldShort`, `CrossRunway` (com coordenação lógica com a TWR: pista livre), `ProgressiveTaxi`, `AssignParking` (dos dados), `HandoffTo(TWR)`; `IssueIfrClearance` só por delegação | Alinhamento, decolagem, pouso, vetores, mudança de nível, rota inventada |
| Tower | Pista e zona de aeródromo, circuito | `LineUpAndWait`, `ClearTakeoff`, `ClearLand`, `ClearTouchAndGo`, `GoAround`, `CircuitInstructions`, `TrafficInfo`, `ExitRunway`, `HandoffTo(DEP/GND)`; Ground por delegação | Vetoração radar fora da zona, mudança de nível em rota, autorização IFR (salvo delegação), táxi fora da pista quando existe GND |
| Departure | Saída terminal | `RadarContact`, `ClimbTo` (≤ teto terminal da regra), `TurnHeading`, `ProceedDirect` (fixo dos dados), `SpeedControl`, `ResumeSid`, `HandoffTo(CTR/APP)` | Pista, táxi, aproximação final, pouso |
| Approach (sub-posições) | Chegada terminal, sequência, vetores | `DescendTo`, `TurnHeading`, `SpeedControl`, `ClearApproach` (dos dados), `HoldAt` (fixo dos dados), `AssignStar` (dos dados), `HandoffTo(TWR)`; Departure por delegação | Táxi, decolagem, autorização de pouso |
| Center / ACC | Rota | `ClimbTo`, `DescendTo`, `ProceedDirect`, `TurnHeading`, `SpeedControl`, `TrafficInfo`, `HandoffTo(CTR/APP/DEP)` | Qualquer ação de superfície, autorização de pouso/decolagem, aproximação final |
| FSS | Informação de voo e plano | `ProvideInfo`, `AcknowledgePositionReport` | Autorizações de qualquer tipo |
| UNICOM / AFIS ("Rádio") | Informação de aeródromo | `ProvideWindAndRunway`, `TrafficInfo` | Autorizações; "cleared…" |
| CTAF / MULTICOM | Nenhuma (autoanúncio) | — (só registra) | Responder ao piloto |

Todas as ações também ficam condicionadas a: estado do controlador ∈ {`Controlling`, `AwaitingReadback`}, frequência do piloto = frequência da estação, e slots vindos de dados ou regras do aplicativo.

### Tratamento das situações excepcionais (master prompt, seção 13)

| Situação | Detecção | Comportamento previsível (PROPOSTA) | Recuperação |
|---|---|---|---|
| Perda de conexão com SimConnect | `SimDisconnected` / exceção de leitura | Congelar o motor (sem transmissões novas). Controladores em `Suspended` implícito. Aviso na UI. Nenhuma autorização é emitida sem telemetria | Reconexão automática; ao voltar, `Resync` (ver "dessincronização") antes de retomar |
| Perda de internet | `InternetDown` | IA e STT/TTS de nuvem → modo de contingência: NLU por gramática restrita e gabaritos; TTS local, se houver (R05/R06) | Volta gradual; nunca reprocessa transmissões antigas automaticamente |
| Falha no modelo de IA | Timeout, erro, resposta rejeitada | Gabarito determinístico da ação escolhida pelo motor; se a intenção não foi entendida: "say again". Timeout de IA = regra do aplicativo, 4 s | Circuit breaker; reabilita após sucesso |
| Falha de STT | Erro ou baixa confiança | Baixa confiança = transmissão "ilegível" → "say again". Falha total → entrada por texto/menu na UI | Teste periódico |
| Falha de TTS | Erro | Transcrição na UI (somente o texto validado) e som de aviso | Teste periódico |
| Frequência inválida | `COM STATUS ≠ 0`, frequência fora da banda, `UNKNOWN`/`AMBIGUOUS` | Silêncio de rádio; o PM ou a UI avisam; handoff pendente segue o fluxo Q04 | Automática na próxima mudança de COM |
| Mudança inesperada de aeroporto | Salto de posição (`TeleportDetected`: deslocamento > velocidade × Δt + margem) ou `FlightLoaded` | Encerrar o contexto ATC atual (sessão nova). Autorizações anteriores invalidadas. Nova resolução de estações | Sessão nova a partir da fase inferida (solo/ar) |
| Mudança de aeronave | `AircraftChanged` | Pausar o ATC. Recarregar capacidades (rádios, equipamento de aproximação, R01). Callsign e tipo reconfirmados | Retomar com o mesmo plano, se a posição for coerente |
| Reinicialização do simulador | `SimRestarted` / desconexão seguida de novo `FlightLoaded` | Como perda de conexão + mudança de aeroporto | Sessão nova; log da anterior preservado |
| Desvio de rota | `RouteDeviation` (lateral > regra do aplicativo: 2 NM terminal, 5 NM rota), `AltitudeDeviation` (> 300 ft), `TaxiDeviation` (R03) | O controlador ativo emite gabarito de alerta/correção ("check altitude, maintain…"; "you appear off route, say intentions"). Sem autorização nova até a resposta | Volta a `Controlling` quando o desvio cessa ou é reautorizado |
| Perda de sincronização entre jogo e estado interno | `DesyncDetected`: fase incoerente com a telemetria (ex.: estado `TaxiOut` e aeronave a 3.000 ft) ou autorização vigente impossível | Estado `degraded`. O motor infere a fase só pela telemetria. Autorizações incompatíveis são descartadas. O controlador correto é recalculado pela zona e pela frequência. Mensagem ao usuário | `ResyncCompleted`; o log registra o diff |
| Dados ausentes ou inconsistentes no cenário | `AirportDataMissing` na carga | A ação que depende do dado fica indisponível (ex.: sem grafo → sem instrução de táxi detalhada, R03; sem frequência → delegação Q04). Nunca inventar | Revalidar quando o banco for reconstruído |
| Pacotes alterados após exportar o banco | `PackageChangeDetected`/`DatabaseStale` (R02) | Avisar no início da sessão. Os dados divergentes do aeroporto atual são confrontados com a leitura ao vivo de Facilities: em caso de conflito, vale o simulador ao vivo e o banco fica marcado | Reconstrução do banco sob comando do usuário |

---

## 3. Alternativas comparadas e recomendação

**D1 — Geração da fraseologia.** Ver a tabela da Q07. **Recomendação: híbrido (C).**

**D2 — Arrival separado de Approach**

| Critério | Controlador Arrival separado sempre | Approach único | Approach com sub-posições derivadas dos dados |
|---|---|---|---|
| Complexidade | Média | Baixa | Média |
| Fidelidade ao ADR-0001 | Baixa (inventa frequência) | Alta | Alta |
| Realismo | Alto onde existe | Médio | Alto onde os dados permitem |
| Riscos | Viola "não inventar frequência" | Perde a divisão onde ela existe | Heurística de `NAME` pode errar |

**Recomendação:** sub-posições derivadas dos dados.

**D3 — Center sem frequência nos dados** (decisão do proprietário; vira ADR)

| Opção | Descrição | Prós | Contras |
|---|---|---|---|
| a | Center só onde houver frequência CENTER nos dados; fora disso, "sem serviço de rota" (piloto mantém a última autorização, monitora; app registra) | Fiel ao ADR-0001 | Grandes trechos sem Center; quebra a cadeia DEP→CTR→APP |
| b | "Center lógico" do aplicativo sem frequência: o handoff diz "monitor/contact … on (frequência de APP/DEP mais próxima dos dados)" | Mantém fluxo sem inventar números | Irrealista e ambíguo |
| c | Fronteiras Center do simulador via ponte JS + frequência CENTER mais próxima dos dados | Melhor fidelidade quando há dados | Experimental; o vínculo fronteira→frequência é heurístico |
| d | Usuário declara frequências de Center por região, marcadas como dado do usuário, nunca do simulador | Fluxo completo | Fere o espírito do ADR-0001; exige rótulo e isolamento como no ADR-0002 |

**Recomendação:** a + c (c quando a ponte existir). d só se o proprietário aceitar expressamente, com isolamento.

**D4 — Regras regulatórias regionais** (altitude de transição, mínimos de separação, códigos SSR reservados)

| Opção | Prós | Contras |
|---|---|---|
| Parâmetros de perfil regional como "regra do aplicativo" | Necessários para fraseologia coerente; não são dados de cenário | Podem divergir do mundo real; precisam de rótulo |
| Indisponível sempre | Pureza ADR-0001 | Fraseologia incompleta (sem nível de transição) |

**Recomendação:** perfis regionais explícitos e editáveis, documentados como regra do aplicativo. Proponho ADR que diferencie "dado de cenário" (sempre do simulador) de "regra operacional" (perfil do app).

**D5 — Barramento de eventos**

| Opção | Complexidade | Confiabilidade | Testabilidade | Recomendação |
|---|---|---|---|---|
| Chamadas diretas entre módulos | Baixa | Média | Baixa | — |
| Barramento em processo + estado versionado de escritor único | Média | Alta | Alta (replay) | **Sim** |
| Broker externo / microsserviços | Alta | Média | Média | Não |

**D6 — Acesso a fronteiras de espaço aéreo:** ponte JS/WASM (POSSÍVEL/EXPERIMENTAL) × regras geométricas do aplicativo (POSSÍVEL). **Recomendação:** começar pelas regras geométricas (nível B da Q02) e avaliar a ponte em R01/R02 como melhoria.

Facilidade de implementação pelo Opus 5.5: alta em D1(C), D2, D5 e no nível B; média em D6 (ponte em pacote do simulador, difícil de testar sem o simulador).

---

## 4. Propostas de contratos e interfaces (PROPOSTA)

**Mudança de vocabulário sugerida:** separar `ATC Engine` em `ATC Engine` (regras e máquinas de estados) e `Phraseology Renderer` (gabaritos por perfil), e acrescentar `Transmission Validator`. Hoje a validação está implícita no `ATC Agent`. Fica para decisão do arquiteto-chefe.

**Interfaces:**

```
IAtcStationResolver
  Resolve(radioIndex) -> StationResolution { status: RESOLVED|AMBIGUOUS|UNKNOWN,
                                             station?, candidates[], confidence, reasons[] }

IAtcEngine
  OnEvent(Event) -> EngineDecision { allowedActions[], plannedTransmission?, stateDelta }
  GetAllowedActions(controllerId) -> ActionSpec[]       # entregue ao ATC Agent

IPhraseologyRenderer
  Render(actionId, slots, profile) -> string            # determinístico

ITransmissionValidator
  Validate(AtcResponse, FlightState) -> ValidationResult { ok, errors[], fallbackText? }
```

**Contrato de resposta do ATC Agent** (master prompt, seção 11):

```json
{
  "schemaVersion": "1.0",
  "stateVersion": 1842,
  "controllerId": "XXXX_GND",
  "stationRole": "GROUND",
  "radioFrequencyHz": 121900000,
  "recipientCallsign": "N123AB",
  "responseType": "INSTRUCTION",
  "actions": [{ "id": "IssueTaxi", "params": { "routeId": "r-17" } }],
  "slots": { "runway": "27", "taxiVias": ["A", "B"], "holdShort": "27" },
  "requiresReadback": ["runway", "holdShort"],
  "nextOperationalState": "AwaitingReadback",
  "transmissionText": "November one two three alpha bravo, taxi to holding point runway two seven via alpha bravo, hold short runway two seven",
  "language": "en",
  "profile": "ICAO-EN"
}
```

- `responseType` ∈ {`INSTRUCTION`, `CLEARANCE`, `INFORMATION`, `READBACK_CORRECTION`, `SAY_AGAIN`, `ACKNOWLEDGE`, `UNABLE`, `REDIRECT`, `BROADCAST`, `NO_RESPONSE`}.
- Só `transmissionText` vai para TTS e transcrição.

**Códigos de erro de validação:** `E_SCHEMA`, `E_NOT_ACTIVE_CONTROLLER`, `E_FREQ_MISMATCH`, `E_ACTION_NOT_ALLOWED`, `E_UNGROUNDED_VALUE(item)`, `E_SLOT_MISMATCH(item)`, `E_META_TEXT`, `E_LANGUAGE`, `E_TOO_LONG`, `E_STALE_STATE`, `E_CONFLICT(event)`.

**Contrato de pendência de cotejamento:**

```json
{ "clearanceId": "c-55", "controllerId": "…", "issuedAt": "…", "items": { "runway": "27", "holdShort": "27" },
  "required": ["runway", "holdShort"], "attempts": 0, "status": "PENDING|COMPLETE|FAILED" }
```

---

## 5. Observações sobre os requisitos

1. **Center com setores (master 4.1, 4.2) é parcial.** No MSFS 2020 não há ACC/FIR no SimConnect. As frequências CENTER só aparecem ligadas a aeroportos, e as fronteiras só no framework JS (Q02). Precisa da decisão D3.
2. **"Espaço aéreo representado nos dados disponíveis" (4.2) e "está dentro de um setor" (13)** são viáveis só pela ponte JS (experimental) ou por zonas lógicas do aplicativo. Requisito derivado: rotular toda zona como "regra do aplicativo" na UI e nos logs.
3. **Altitude de transição** (4.1, Clearance/Approach): ausente nos dados 2020. Precisa de D4.
4. **ATIS realista do destino:** parcial (só amostra no ponto da aeronave; sem nuvens/teto). Requisito derivado: ATIS com campos declarados indisponíveis.
5. **Pátio e AFIS** não têm tipo nos dados; dependem de heurística de `NAME`.
6. **Requisito derivado:** desativar o ATC nativo do MSFS para evitar vozes simultâneas (relato público sobre o BeyondATC [30]). Mecanismo em R01.
7. **Requisito derivado:** uma regra explícita de "no máximo um controlador ativo por aeronave" e de "silêncio quando a estação não for resolvida".
8. **Requisito derivado:** perfil regional de fraseologia selecionável, com detecção sugerida pelo prefixo ICAO do aeroporto (ex.: S* → DECEA-PT para doméstico). A detecção só sugere; o usuário confirma.
9. **Ambiguidade:** "Tower assume na aproximação final" — o handoff APP→TWR deve ocorrer em ponto definido por regra do aplicativo (FAF ou 8–10 NM), porque o simulador não fornece esse ponto.

---

## 6. Riscos, incertezas e o que não foi verificado

**Páginas inacessíveis nesta consulta:**

| Página | Problema | Data |
|---|---|---|
| faa.gov (7110.65 HTML e página de ordens) | 403 | 2026-12-07 |
| publicacoes.decea.mil.br | 403 | 2026-12-07 |
| SKYbrary e wiki IVAO | 403 | 2026-12-07 |
| Doc 4444 no ATMiKIT | Página de manutenção | 2026-12-07 |
| Thread do devsupport | Erro de certificado | 2026-11-16 |
| FAQ e "features overview" do SayIntentions | 404 | 2026-12-07 |
| Árvore 2024 do `AddToFacilityDefinition` | 404 em uma URL; na outra, conteúdo truncado (só menu) | 2026-11-16 e 2026-12-07 |
| PDFs de catálogo da ICAO e cópia da MCA 100-16 | Não legíveis pela ferramenta | 2026-12-07 |

As informações dessas fontes vieram só de trechos de buscador e estão marcadas como tal.

**Divergências:**

- FAA 7110.65: BB Chg 3 × CC (23/11/2026) não resolvida.
- Anexo 10 vol. II: emenda 92 (Suíça) × 94 (apresentação da ICAO).
- MCA 100-16: edição 2016 × citação de 2021.

**Dependem de teste no simulador real:**

- semântica de `COM ACTIVE FREQ IDENT/TYPE/LATLONALT` para estações CENTER e não aeroportuárias;
- leitura de canais de 8,33 kHz;
- cobertura real de frequências CENTER, CPT e GCO nos dados padrão e em addons;
- acesso a `BoundaryFacility` por pacote JS e repasse ao app externo;
- qualidade de `AMBIENT VISIBILITY` [4];
- se o vento e a pressão do ponto da aeronave coincidem com o que o ATC nativo anuncia;
- mudanças desses comportamentos entre Sim Updates do 2020 (não datadas).

**Riscos:**

- heurística de `NAME` em vários idiomas;
- perfis regionais vistos como "dado real" (mitigar com rótulos);
- latência da IA no ciclo de cotejamento;
- excesso de silêncio (estação UNKNOWN) percebido como defeito (mitigar com feedback do PM/UI).

**Conhecimento não verificado nesta consulta:** as diferenças de fraseologia regional na tabela da Q05, o regime autoral das publicações FAA/DECEA e a prática "Tower acumula Ground".

---

## 7. Fontes

1. Aircraft Radio Navigation Variables (SDK MSFS 2020) · https://docs.flightsimulator.com/html/Programming_Tools/SimVars/Aircraft_SimVars/Aircraft_RadioNavigation_Variables.htm · 2026-11-16 · oficial
2. SimConnect_AddToFacilityDefinition (árvore `/html/`, MSFS 2020) · https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Facilities/SimConnect_AddToFacilityDefinition.htm · 2026-11-16 · oficial
3. SimConnect API Reference (MSFS 2020) · https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/SimConnect_API_Reference.htm · 2026-11-16 · oficial
4. Miscellaneous Variables (MSFS 2020) · https://docs.flightsimulator.com/html/Programming_Tools/SimVars/Miscellaneous_Variables.htm · 2026-11-16 · oficial
5. MSFS Avionics Framework — BoundaryType (MSFS 2020) · https://microsoft.github.io/msfs-avionics-mirror/docs/api/framework/enumerations/BoundaryType · 2026-11-16 · oficial (repositório espelho da Microsoft)
6. MSFS Avionics Framework — BoundaryFacility (MSFS 2020) · https://microsoft.github.io/msfs-avionics-mirror/docs/api/framework/interfaces/BoundaryFacility · 2026-11-16 · oficial
7. MSFS Avionics Framework — Querying Navdata (MSFS 2020) · https://microsoft.github.io/msfs-avionics-mirror/docs/interacting-with-msfs/querying-navdata · 2026-11-16 · oficial
8. "Boundary Facilities from SimConnect?" (DevSupport) · https://devsupport.flightsimulator.com/t/boundary-facilities-from-simconnect/6728 · 2026-11-16 · comunidade oficial — **não abriu** (certificado); só trecho de busca
9. SimConnect_AddToFacilityDefinition (MSFS 2024) · https://docs.flightsimulator.com/msfs2024/html/6_Programming_APIs/SimConnect/API_Reference/Facilities/SimConnect_AddToFacilityDefinition.htm (404) e https://docs.flightsimulator.com/msfs2024/retail/programming-apis/simconnect/api-reference/facilities/simconnect_addtofacilitydefinition/ (truncada) · 2026-11-16 / 2026-12-07 · oficial — **não lida**
10. ICAO Air Navigation Work Programme — Annexes and PANS · https://anwp.icao.int/LookAhead/AnnexesAndPANS · 2026-12-07 · oficial — só trecho de busca
11. ICAO catálogo, suplementos · https://www.icao.int/sites/default/files/2025-10/cat_2025_sup09_en.pdf ; https://www.icao.int/sites/default/files/publications/catalogue/cat_2026_sup08_en.pdf · 2026-12-07 · oficial — PDF ilegível pela ferramenta; trecho de busca
12. ICAO Store — Manual of Radiotelephony (Doc 9432) · https://store.icao.int/en/manual-of-radiotelephony-doc-9432 · 2026-12-07 · oficial
13. ICAO, Amendments to Annex 10 (EB 2025/36), apresentação · https://www.icao.int/sites/default/files/APAC/Meetings/2025/2025%20PBNICG%2012/WPs%20IPs%20Presentations/SP01-ICAOAtt-EB.2025.36.EN-Amendments-to-Annex-10.pdf · 2026-12-07 · oficial — trecho de busca
14. FAA Order JO 7110.65BB — Air Traffic Control (HTML) · https://www.faa.gov/air_traffic/publications/atpubs/atc_html/index.html · 2026-12-07 · oficial — 403; trecho de busca
15. FAA 7110.65BB Change 3 (09/07/2026) · https://www.faa.gov/documentLibrary/media/Order/7110.65BB_Chg_3_dtd_7-9-26_FINAL.pdf · 2026-12-07 · oficial — trecho de busca
16. FAA Orders & Notices — 7110.65 current · https://www.faa.gov/regulations_policies/orders_notices/index.cfm/go/document.current/documentnumber/7110.65 · 2026-12-07 · oficial — 403
17. FAA AT Notices — Record of Change JO 7110.65CC · https://www.faa.gov/air_traffic/publications/at_notices/?documentID=1046076 · 2026-12-07 · oficial — trecho de busca
18. gov.br — Obter serviços de tráfego aéreo · https://www.gov.br/pt-br/servicos/obter-servicos-de-trafego-aereo · 2026-12-07 · oficial
19. DECEA — Publicações · https://publicacoes.decea.mil.br/ · 2026-12-07 · oficial — 403
20. MCA 100-16 (cópia de terceiros, edição 2016) · https://professor.pucgoias.edu.br/SiteDocente/admin/arquivosUpload/17597/material/mca_100-16.pdf · 2026-12-07 · cópia não oficial — PDF ilegível; trecho de busca
21. SKYbrary — Read-back or Hear-back · https://skybrary.aero/articles/read-back-or-hear-back · 2026-12-07 · referência setorial — 403; trecho de busca
22. ICAO ATMiKIT — Doc 4444 · https://applications.icao.int/tools/ATMiKIT/story_content/external_files/story_content/external_files/DOC%204444_PANS%20ATM_en.pdf · 2026-12-07 · oficial — em manutenção
23. BeyondATC — Features · https://www.beyondatc.net/features · 2026-12-07 · fabricante
24. BeyondATC Wiki — VFR · https://wiki.beyondatc.net/vfr/ · 2026-12-07 · fabricante
25. SayIntentions.AI — Flight Simulator Air Traffic Control · https://www.sayintentions.ai/flight-simulator-air-traffic-control · 2026-12-07 · fabricante
26. SayIntentions.AI — FAQ e Features Overview · https://www.sayintentions.ai/FAQ ; https://sayintentionsai.freshdesk.com/support/solutions/articles/154000219433-sayintentions-ai-features-overview · 2026-12-07 · fabricante — 404; trechos de busca (inclusive preço de 2024 citado por terceiros)
27. msfsaddons — BeyondATC Stage Two · https://msfsaddons.com/2026/08/10/beyondatcs-stage-two-turns-vfr-into-an-open-world-and-ifr-flights-get-the-payoff-too/ · 2026-12-07 · imprensa/comunidade — trecho de busca (inclui alcance de 250 NM)
28. Aircraft Radio Navigation Variables (MSFS 2024: `ATC RUNWAY SELECTED`, `ATC CLEARED IFR`) · https://docs.flightsimulator.com/msfs2024/retail/programming-apis/simvars/aircraft-simvars/aircraft-radio-navigation-variables/ · 2026-12-07 · oficial — trecho de busca; não usado como base
29. Aircraft Misc Variables (MSFS 2020) · https://docs.flightsimulator.com/html/Programming_Tools/SimVars/Aircraft_SimVars/Aircraft_Misc_Variables.htm · 2026-11-16 · oficial (sem SimVars ATC/transponder nesta página)
30. Fóruns (AVSIM / forums.flightsimulator.com) sobre BeyondATC: ATC nativo duplicado, handoffs ausentes no acesso antecipado · https://www.avsim.com/forums/topic/644583-beyondatc-released-ea/page/24/ ; https://forums.flightsimulator.com/t/beyondatc/597314?page=282 · 2026-12-07 · comunidade — trecho de busca
