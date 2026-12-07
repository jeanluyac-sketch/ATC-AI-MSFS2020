# R03 — Aeroportos e táxi
Frente R03 · Sonnet 5.5 · consultas em 2026-11-16 e 2026-12-07 (cada fonte traz a própria data na seção 7) · estado: **parcial** — as perguntas Q01 a Q09 estão respondidas, mas faltam (a) a confirmação, no simulador real, do sinal e dos eixos de `BIAS_X`/`BIAS_Z`, da semântica de `START`/`END` dos caminhos e de `ORIENTATION`; (b) a leitura das páginas equivalentes da árvore MSFS 2024 (não abriram) e de várias páginas de fóruns e da FAA (HTTP 403, erro de certificado ou 404); (c) literatura de map matching e de custo de curva, que não foi lida (só resultados de busca).

Convenções: `2020 confirmado` = página da árvore `docs.flightsimulator.com/html/...` (sem o prefixo `msfs2024/`), que é a árvore do MSFS 2020; essas páginas não trazem marcador explícito de versão, e o rótulo vem do caminho do URL (ver seção 6). `só 2024` = observado em página/projeto do MSFS 2024. `versão não verificada` = sem como atribuir. Nomes de campos e valores de enumeração abaixo foram **lidos** nas páginas citadas, salvo indicação "não verificado nesta consulta". Em caso de divergência, R01/R02 prevalecem sobre R03 (plano de trabalho, seção 4).

## 1. Resumo executivo

1. **Os dados de táxi existem no MSFS 2020 via SimConnect Facilities** como filhos de `AIRPORT`: `TAXI_POINT`, `TAXI_PARKING`, `TAXI_PATH`, `TAXI_NAME`, além de `RUNWAY` e `START`, com contadores `N_TAXI_POINTS`, `N_TAXI_PARKINGS`, `N_TAXI_PATHS`, `N_TAXI_NAMES`. DOCUMENTADO, 2020 confirmado. Confiança: alta [1].
2. **Pontos e estacionamentos não trazem latitude/longitude** na API: só `BIAS_X`/`BIAS_Z` em metros em relação ao ponto de referência do aeroporto (`AIRPORT.LATITUDE/LONGITUDE`). A conversão para lat/lon é responsabilidade do aplicativo. A página diz "eixo longitudinal" (X) e "eixo latitudinal" (Z) mas **não dá sinal nem orientação dos eixos** [1]. Isso precisa de calibração no simulador real (seção 4.4). DOCUMENTADO (campos) / POSSÍVEL (conversão). Confiança: alta nos campos, baixa no sinal de Z.
3. **O grafo é construído só com esses dados:** nó = `TAXI_POINT` ou `TAXI_PARKING`; aresta = `TAXI_PATH` (`START`→`END`, índices 0–3999), tipada (`TAXI`, `RUNWAY`, `PARKING`, `PATH`, `CLOSED`, `VEHICLE`, `ROAD`, `PAINTEDLINE`), com largura (m), limite de peso (lb) e nome por `NAME_INDEX`. DOCUMENTADO, 2020 confirmado. Confiança: alta [1][3].
4. **`TAXI_POINT` não tem campo de pista associada.** O vínculo hold short ↔ pista só pode ser **derivado**: nó `HOLD_SHORT`/`ILS_HOLD_SHORT` adjacente a um caminho do tipo `RUNWAY` cujo `RUNWAY_NUMBER`/`RUNWAY_DESIGNATOR` identifica a pista. Os dados de estacionamento **não expõem códigos de companhia** (`airlineCodes` existe no XML mas não na lista de campos do SimConnect lida) nem pontos de pushback (`pushBack` é legado sem efeito no 2020 e `teeOffset*` não aparece na lista). DOCUMENTADO (ausência na lista lida); confiança: média-alta [1][3].
5. **Roteamento:** Dijkstra sobre grafo de **estados (nó, aresta de chegada)** com custo composto (distância + penalidade de curva + penalidade de troca de nome + penalidade de via sem nome + cruzamento de pista proibido por padrão), com A* opcional (heurística euclidiana admissível). Os pesos são PROPOSTA a calibrar; a literatura lida (somente resultados de busca) usa comprimento ou tempo e não demonstra penalidade de curva. POSSÍVEL; confiança: média [14].
6. **A instrução falável vem do grafo, nunca da IA:** agrupar arestas consecutivas por `NAME_INDEX`; só nomes de `TAXI_NAME` podem ser falados; trecho sem nome vira segmento "sem nome" com regra de degradação (seção 2, R03-Q04). POSSÍVEL; confiança: média.
7. **Monitor de progresso:** map matching local (aresta mais provável por distância lateral + proa, com histerese), cruzamento de hold short por **interseção de segmentos entre amostras consecutivas** (evita "tunelamento") e incursão por retângulo de pista. Limiares são PROPOSTA com valores iniciais e casos de borda na seção 4.6; nenhum foi validado em simulador. POSSÍVEL; confiança: média.
8. **Projetos públicos demonstram partes:** `mrlm-net/simconnect` (Go) lê layout, monta grafo, roteia e controla um táxi de partida, mas **testado só no MSFS 2024** (LKPR); Little Navmap/navdatareader desenha táxi no 2020 lendo BGL (não é o caminho do projeto, ver R02). COMPROVADO para 2024 (SimConnect) e para 2020 (BGL, exibição); **nenhum projeto lido demonstra roteamento por SimConnect no 2020**. Confiança: média [8][11].
9. **Qualidade dos dados:** só dois problemas reais estão documentados nas fontes lidas: caminhos "quebrados" com largura > 1000 ft no 2020 (EDDM, Little Navmap 3.0.14) e rótulos de estacionamento duplicados (LKPR, 2024). Taxiways sem nome, hold short ausente e grafos desconexos são riscos **esperados mas não verificados nesta consulta**; o projeto precisa de um validador de grafo e de modo degradado (R03-Q09). COMPROVADO (2 casos); POSSÍVEL (resto). Confiança: média [8][11].
10. **Pergunta aberta que bloqueia o desenho final:** se `START`/`END` de `TAXI_PATH` indexam um espaço único de pontos+estacionamentos (como no XML) ou arrays separados. No 2024, o projeto `mrlm-net` relata que o `END` de caminhos `PARKING` é índice de **estacionamento**. Isso exige teste no 2020 (seção 6) [1][3][8]. Confiança: baixa.

## 2. Respostas às perguntas

### R03-Q01 — Campos exatos e coordenadas

**Resposta direta.** Campos lidos na página `SimConnect_AddToFacilityDefinition` (árvore 2020) [1]. Todos são lidos pela definição de facility; nomes em maiúsculas exatamente como na página.

`TAXI_POINT`

| Campo | Tipo | Valores / unidade |
|---|---|---|
| `TYPE` | INT32 | 0 NONE, 1 NORMAL, 2 HOLD_SHORT, 4 ILS_HOLD_SHORT, 5 HOLD_SHORT_NO_DRAW, 6 ILS_HOLD_SHORT_NO_DRAW (**o valor 3 não consta** na tabela) |
| `ORIENTATION` | INT32 | 0 FORWARD, 1 REVERSE (aplica-se a hold short) |
| `BIAS_X` | FLOAT32 | metros, a partir da referência do aeroporto, "eixo longitudinal" |
| `BIAS_Z` | FLOAT32 | metros, a partir da referência do aeroporto, "eixo latitudinal" |

`TAXI_PARKING`

| Campo | Tipo | Valores / unidade |
|---|---|---|
| `TYPE` | INT32 | 0 NONE, 1 RAMP_GA, 2 RAMP_GA_SMALL, 3 RAMP_GA_MEDIUM, 4 RAMP_GA_LARGE, 5 RAMP_CARGO, 6 RAMP_MIL_CARGO, 7 RAMP_MIL_COMBAT, 8 GATE_SMALL, 9 GATE_MEDIUM, 10 GATE_HEAVY, 11 DOCK_GA, 12 FUEL, 13 VEHICLE, 14 RAMP_GA_EXTRA, 15 GATE_EXTRA |
| `TAXI_POINT_TYPE` | INT32 | mesmas categorias de `TAXI_POINT.TYPE` |
| `NAME` | INT32 | 0 NONE, 1 PARKING, 2–9 N/NE/E/SE/S/SW/W/NW_PARKING, 10 GATE, 11 DOCK, 12–37 GATE_A..GATE_Z |
| `SUFFIX` | INT32 | mesmos valores de `NAME` |
| `NUMBER` | UINT32 | número do estacionamento |
| `ORIENTATION` | INT32 | FORWARD/REVERSE |
| `HEADING` | FLOAT32 | graus verdadeiros |
| `RADIUS` | FLOAT32 | metros |
| `BIAS_X`, `BIAS_Z` | FLOAT32 | metros (como em `TAXI_POINT`) |

`TAXI_PATH`

| Campo | Tipo | Valores / unidade |
|---|---|---|
| `TYPE` | INT32 | 0 NONE, 1 TAXI, 2 RUNWAY, 3 PARKING, 4 PATH, 5 CLOSED, 6 VEHICLE, 7 ROAD, 8 PAINTEDLINE |
| `WIDTH` | FLOAT32 | metros |
| `LEFT_HALF_WIDTH`, `RIGHT_HALF_WIDTH` | FLOAT32 | **unidade não declarada** na página |
| `WEIGHT` | UINT32 | libras (limite de peso) |
| `RUNWAY_NUMBER` | INT32 | 0–45 (1–36 = pista; 37–45 = pontos cardeais/último), só relevante se `TYPE`=RUNWAY |
| `RUNWAY_DESIGNATOR` | INT32 | 0 NONE, 1 LEFT, 2 RIGHT, 3 CENTER, 4 WATER, 5 A, 6 B, 7 LAST |
| `LEFT_EDGE`, `RIGHT_EDGE` | INT32 | NONE, SOLID, DASHED, SOLID_DASHED (valores numéricos não conferidos) |
| `LEFT_EDGE_LIGHTED`, `RIGHT_EDGE_LIGHTED`, `CENTER_LINE`, `CENTER_LINE_LIGHTED` | INT32 | flags 0/1 |
| `START`, `END` | INT32 | índice de ponto de táxi ou estacionamento, 0–3999 |
| `NAME_INDEX` | UINT32 | índice em `TAXI_NAME` |

`TAXI_NAME`: `NAME` CHAR[32].

`RUNWAY` (campos relevantes): `LATITUDE`, `LONGITUDE` (FLOAT64, centro), `ALTITUDE` (m), `HEADING` (FLOAT32, graus), `LENGTH` (m, **inclui limiares deslocados; exclui blast pad e overrun**), `WIDTH` (m — a unidade fica implícita na página), `SURFACE` (0–32, 254 unknown, 255 undefined), `PATTERN_ALTITUDE`, `PRIMARY_NUMBER`/`SECONDARY_NUMBER` (0 nenhum, 1–36 pista, 37–45 cardeais/último), `PRIMARY_DESIGNATOR`/`SECONDARY_DESIGNATOR` (NONE, L, R, C, WATER, A, B, LAST), `PRIMARY_ILS_ICAO/REGION/TYPE` e equivalentes secundários, e estruturas filhas `PRIMARY/SECONDARY_THRESHOLD`, `_BLASTPAD`, `_OVERRUN` (PAVEMENT), luzes de aproximação e VASI.

`START` (filho de `AIRPORT`): `LATITUDE`, `LONGITUDE` (FLOAT64, graus), `ALTITUDE` (m), `HEADING` (0–360), `NUMBER`, `DESIGNATOR`, `TYPE` (0 UNKNOWN, 1 RUNWAY, 2 WATER, 3 HELIPAD, 4 TRACK). Atenção: a página usa `START` também como campo de `TAXI_PATH` (índice inicial), com significado diferente.

`AIRPORT`: `LATITUDE`, `LONGITUDE` (FLOAT64), `ALTITUDE` (m), `MAGVAR` (FLOAT32), `NAME` (CHAR[32]), `NAME64` (STRING64), e os contadores `N_RUNWAYS`, `N_STARTS`, `N_FREQUENCIES`, `N_HELIPADS`, `N_APPROACHES`, `N_DEPARTURES`, `N_ARRIVALS`, `N_TAXI_POINTS`, `N_TAXI_PARKINGS`, `N_TAXI_PATHS`, `N_TAXI_NAMES`, `N_JETWAYS` [1].

**Divergências entre a API e o XML do 2020** (o XML é só referência, ver R02) [3]: no XML, `TaxiName.name` tem no máximo 8 caracteres e `index` 0–255, enquanto a API devolve CHAR[32] e `NAME_INDEX` UINT32; o XML não tem `PAINTEDLINE` nem `NONE` em `type` de caminho; os tipos de ponto do XML são 5 (NORMAL, HOLD_SHORT, ILS_HOLD_SHORT, e as duas variantes `NO_DRAW`) e a API numera 0,1,2,4,5,6; o XML tem `airlineCodes`, `pushBack`, `teeOffset1..4`, `numberMarking*` em `TaxiwayParking`, que **não aparecem** na lista da API lida. O XML do 2020 diz que a largura do estacionamento exigido vem da envergadura da aeronave em metros arredondada para cima (arquivos de configuração da aeronave) [3]; isso é do compilador de cenário, não de uma consulta em tempo de execução.

**Sistema de coordenadas e conversão.** A página dá `BIAS_X` = deslocamento "ao longo do eixo longitudinal" e `BIAS_Z` = "ao longo do eixo latitudinal", em metros, a partir da referência do aeroporto (`AIRPORT.LATITUDE/LONGITUDE`) [1]. No XML do 2020 cada ponto pode alternativamente usar `lat`/`lon` ou `biasX`/`biasZ` [3]. **Não verificado nesta consulta:** o sentido positivo de cada eixo, e se "longitudinal" significa "ao longo da longitude" (leste–oeste) ou "ao longo do eixo do corpo". O projeto `mrlm-net/simconnect` guarda `BiasX/BiasZ` junto com lat/lon calculados, mas as páginas lidas não mostram a fórmula [8]. Proposta (seção 4.4): converter para um plano local em metros (x leste, y norte) e **calibrar o sinal/eixo em tempo de execução** comparando as extremidades dos caminhos `RUNWAY` com `RUNWAY.LATITUDE/LONGITUDE/HEADING`, validado uma vez com a aeronave parada num estacionamento conhecido.

Categoria: DOCUMENTADO (campos, enumerações, tipos) · POSSÍVEL (conversão e calibração). Versão: 2020 confirmado (árvore `/html/`). Evidências [1][3][4][5][8].

### R03-Q02 — Montagem do grafo e problemas de qualidade

**Resposta direta.**

1. **Nós.** Um nó por `TAXI_POINT` e um por `TAXI_PARKING`, com posição = `(BIAS_X, BIAS_Z)` convertida. Chave interna = (tipo, posição no array) mais o índice bruto, nunca só o índice bruto, por causa da pergunta aberta sobre o espaço de índices (seção 1, item 10).
2. **Arestas.** Um segmento por `TAXI_PATH`, resolvido por `START`/`END`. Bidirecional por padrão (o SimConnect não traz sentido único; `ORIENTATION` é só de hold short). Guardar `type`, `width`, `weightLimitLb`, `nameIndex`, `runwayNumber/designator`, bordas e flags de linha central.
3. **Interseções.** Nó com grau ≥ 3. Cruzamentos geométricos sem nó compartilhado **não são criados** (não se inventa conexão): se dois caminhos se cruzam sem nó comum, ficam desconectados e entram no relatório de qualidade.
4. **Pistas.** Aresta `RUNWAY` com `RUNWAY_NUMBER`/`RUNWAY_DESIGNATOR` identifica a pista (no XML o `number` refere-se à extremidade primária [5]); a extremidade secundária resolve-se pelo registro `RUNWAY` (`PRIMARY_*`/`SECONDARY_*`). Associar cada aresta `RUNWAY` ao `RUNWAY` correspondente por número+designador (e, em empate, por proximidade geométrica do eixo).
5. **Hold short.** Nós com `TYPE` ∈ {2, 4, 5, 6}. Os projetos `mrlm-net` usam exatamente 2, 4, 5, 6 (2024) [8]. Associação com pista (derivada): o nó de hold short H pertence à pista P se existe um caminho de táxi que liga H a um nó N de uma aresta `RUNWAY` de P com poucos saltos e sem outro hold short no meio; guardar a distância. Se H tem duas pistas candidatas, marcar `ambiguous` e não usar em instrução.
6. **Estacionamentos.** Nó de estacionamento ligado por arestas `PARKING`. A página diz que `START`/`END` são "índice de ponto de táxi ou estacionamento" [1]; o projeto `mrlm-net` relata (2024) que o `END` de caminhos `PARKING` é índice de estacionamento e deixou uma chave para comparar as duas leituras [8]. Regra de resolução proposta: tentar a leitura "estacionamento" e validar geometricamente (distância ≤ 150 m entre o estacionamento e o outro extremo, o mesmo limite do teste do projeto); se falhar, tentar a leitura alternativa; se ambas falharem, descartar a aresta e registrar.
7. **Fechados e restrições.** `CLOSED` (5) = removida do roteamento (rótulo "fechado"). `VEHICLE` (6) e `ROAD` (7) = fora do roteamento de aeronaves. `PAINTEDLINE` (8) e `PATH` (4) = não roteáveis por padrão (decisão a confirmar por teste: "PATH" pode ser trilha). `WEIGHT` e `WIDTH` viram restrições por aeronave.
8. **Gates.** `TAXI_PARKING` com `TYPE` GATE_* e `NAME` GATE/GATE_A..Z; rótulo "Gate C22" a partir de `NAME`+`SUFFIX`+`NUMBER` (o projeto `mrlm-net` monta rótulos como "C22" assim; `SUFFIX` ainda não tinha sido validado contra dados vivos [8]). Os `JETWAY` são filhos de `AIRPORT` (`N_JETWAYS`) [1]; não usados no grafo.

**Problemas de qualidade.**

| Problema | Evidência | Versão | Categoria |
|---|---|---|---|
| Caminhos de táxi "quebrados" com largura > 1000 ft; o Little Navmap 3.0.14 passou a omiti-los (exemplo EDDM, área branca sobre o aeroporto) | Changelog 3.0.14 [11] | 2020 confirmado (texto "from MSFS 2020") | COMPROVADO |
| Rótulos de estacionamento duplicados (LKPR tem dois "S22") | PR #283 do `mrlm-net` [8] | só 2024 | COMPROVADO |
| Escala: LKPR com 1.967 pontos, 2.350 caminhos, 89 estacionamentos, 29 nomes, 21 hold shorts | PR #283 [8] | só 2024 | COMPROVADO |
| Taxiways sem nome (`NAME_INDEX` apontando para nome vazio ou ausente), hold short ausente na entrada de pista, grafos desconexos, caminhos sem largura ou com peso zero | **não verificado nesta consulta**; esperados, inclusive em cenários de terceiros | versão não verificada | POSSÍVEL |

**Validador proposto (PROPOSTA):** executado na extração, grava um `GraphQualityReport` por aeroporto: componentes conexas (e quais contêm estacionamentos e pistas), índices fora do intervalo, arestas com extremo inexistente, larguras fora de (1 m; 305 m), pesos nulos, nomes vazios, pontos de hold short sem pista derivável, pistas sem hold short, estacionamentos isolados, estacionamentos de rótulo duplicado. Esse relatório alimenta o modo degradado (R03-Q09).

Categoria: DOCUMENTADO (estrutura) · COMPROVADO (2 anomalias) · POSSÍVEL (validador). Evidências [1][3][8][11].

### R03-Q03 — Algoritmo e função de custo

**Resposta direta.** O grafo é pequeno (ordem de 10^3 a 10^4 arestas por aeroporto; LKPR 2.350 caminhos [8]), então **Dijkstra com fila de prioridade basta** e A* só é necessário para latência extra; ambos dão a mesma rota se a heurística for admissível (distância euclidiana no plano local ≤ custo real, desde que nenhum custo adicional seja negativo). A literatura lida (resultados de busca; páginas não abertas) usa comprimento ou tempo como custo de arestas, trata cruzamentos de pista de modo especial e resolve conflitos de tráfego em etapa separada; **nenhuma fonte lida mostra penalidade de curva explícita** [14].

Para parecer "rota de controlador", o custo precisa ir além da distância. Proposta: **Dijkstra sobre estados (nó, aresta de chegada)**, para que o custo de curva dependa do ângulo entre a aresta de chegada e a de saída.

```
custo(aresta e, vindo de f) =
    comprimento(e)                                   # metros
  + P_CURVA * f(ângulo(f,e))                         # 0 até 30°, cresce até curva em U
  + P_TROCA_NOME   se nome(e) != nome(f)             # favorece menos instruções "via"
  + P_SEM_NOME     se e é TAXI sem nome              # evita trechos que não dá para nomear
  + P_PARALELA     se e é PATH/APRON e há TAXI nomeado paralelo   (opcional)
  + P_CRUZA_PISTA  se e.tipo == RUNWAY               # infinito se cruzamento não autorizado
  restrições duras: tipo ∈ {CLOSED, VEHICLE, ROAD, PAINTEDLINE, NONE} => proibido
                    e.peso < peso_aeronave  => proibido (se peso conhecido e e.peso > 0)
                    e.largura < largura_mín(aeronave) => proibido (se largura > 0)
```

Valores iniciais (PROPOSTA, EXPERIMENTAL até calibrar com aeroportos reais do simulador): `P_CURVA` = 15 m por curva de 90°; `P_TROCA_NOME` = 60 m; `P_SEM_NOME` = 40 m + 0,5 × comprimento; `P_CRUZA_PISTA` = +∞ por padrão e 2.000 m quando o ATC puder emitir autorização de cruzamento; `P_PARALELA` = 0 no início.

**Restrições por aeronave.** Envergadura (para largura mínima: usar `WIDTH` ≥ envergadura × fator, com fator a calibrar; a doutrina de separação de asas não está nas fontes lidas), peso máximo e categoria de estacionamento (`TYPE` do estacionamento × categoria). Se `WIDTH` ou `WEIGHT` forem zero, tratar como "desconhecido", não como "proibido" (a significação de zero **não está documentada**; teste necessário). Os dados da aeronave (envergadura, peso) vêm das SimVars/arquivos que R01 definir; **não verificado nesta consulta**.

**Cruzamento de pista.** Aresta `RUNWAY` só entra na rota se o motor ATC puder emitir "cross runway X" para cada pista cruzada (prática FAA lida por resumo de busca: um crossing clearance por pista; página não aberta, HTTP 403 [13]). O roteador devolve a lista de cruzamentos exigidos; quem autoriza é o motor (ADR-0003).

**Rotas alternativas.** Se pedidas: penalizar arestas da melhor rota (método da penalidade) e recalcular; limitar a k = 3.

Categoria: POSSÍVEL (função de custo e pesos: sem prova direta nas fontes lidas; EXPERIMENTAL enquanto não calibrado); DOCUMENTADO (existência de Dijkstra/A* como base, em resultados de busca). Versão: independe da versão do simulador. Evidências [8][14].

### R03-Q04 — Do caminho de nós à instrução falável

**Resposta direta.** O roteador devolve uma lista de arestas; o **Taxiway Graph Engine** gera uma lista de passos estruturados (`TaxiStep`) e o ATC Engine/Agent decide a fraseologia (R04). Algoritmo:

1. **Agrupar** arestas consecutivas com o mesmo `NAME_INDEX` (e tipo ≠ RUNWAY) em um trecho; resolver o nome em `TAXI_NAME.NAME`. Só esses textos podem ser falados.
2. **Trecho sem nome** (`NAME_INDEX` inválido, nome vazio, ou nome de espaços): não inventar. Regras em ordem:
   - se o trecho é curto (< 60 m, valor inicial) e fica entre dois trechos nomeados, **omitir** e deixar a instrução saltar para o próximo nome;
   - se é longo ou leva a um estacionamento/pista, usar referência por **destino**, sem nome de via ("proceed to the apron", "to Gate C22" quando o destino existe nos dados);
   - se a ambiguidade persistir (por exemplo vários ramos sem nome), a rota é classificada `degraded` (R03-Q09) e o ATC dá instrução progressiva curta ("progressive taxi") ou declara que não consegue.
3. **Pontos de decisão.** Em cada nó com grau ≥ 3 onde a rota sai do nome atual, o `TaxiStep` carrega `turn` (esquerda/direita/reto pelo sinal do produto vetorial entre as direções) para o modo progressivo (R03-Q06).
4. **Fim da rota.** Se o destino é um hold short de pista P, a instrução termina em "hold short of runway P" com o número da **extremidade** em uso. Se há cruzamento de pista no meio, passo `CROSS_RUNWAY(P)` separado, nunca implícito.
5. **Saída para fraseologia.** Lista de `via` (nomes), `holdShort` (pista), `crossings` (pistas) e flags `degraded`/`hasUnnamed`. Modelo FAA lido por resumo de busca: "Runway (número) taxi via (rota), hold short ..." (JO 7110.65, 3-7-2; página não aberta [13]). Fraseologia ICAO/DECEA fica com R04.

Os nomes têm até 32 caracteres na API [1] (8 no XML [3]); a leitura por extenso das letras (alfabeto) e dígitos é com R06/R04.

Categoria: POSSÍVEL. Versão: independe. Evidências [1][3][13].

### R03-Q05 — Detecção em tempo real: segmento, desvio, parada, hold short, incursão

Algoritmo completo, com entradas, limiares e casos de borda, na seção 4.6 (pseudocódigo) e na tabela abaixo. Os valores são **PROPOSTA inicial, sem validação em simulador** (EXPERIMENTAL até o teste).

**Entradas por amostra:** posição da aeronave (lat/lon do `PLANE LATITUDE/LONGITUDE`, que são SimVars de R01; nomes **não verificados nesta consulta**), proa verdadeira, velocidade no solo, `SIM ON GROUND`, tempo de simulação; configuração: envergadura, comprimento (para margem de nariz), tipo de rota atual, relógio.

**Taxa de amostragem.** A 30 kt (15,4 m/s), a 4 Hz o passo é ≈ 3,9 m; a 2 Hz, ≈ 7,7 m. Para hold short e pistas, **mínimo 4 Hz** (proposta) e, em qualquer caso, a detecção por **interseção de segmentos** entre amostras sucessivas, que independe da taxa. O projeto `mrlm-net` usa atualização de ~1 s para controlar táxi (observado em 2024), o que, a 15 kt (7,7 m/s), é grosseiro para hold short [8]. Políticas de período de requisição do SimConnect: R01.

| Evento | Regra (entradas → saída) | Limiares iniciais | Casos de borda |
|---|---|---|---|
| Segmento atual | Candidatas = arestas a ≤ R_busca; pontuar por distância lateral e diferença de proa (aresta bidirecional: usar a menor das duas direções); manter a candidata anterior enquanto a pontuação nova não for melhor por margem (histerese) | R_busca = max(40 m, 2 × envergadura); dentro do corredor se dist ≤ max(`WIDTH`/2, 8 m) + 5 m; sai do corredor com 1,5 × esse valor; margem de troca 20 % | `WIDTH` ausente ou > 305 m (anômala [11]): usar 15 m. Taxiways paralelas: a proa desempata. Nós de interseção: aceitar duas candidatas por ≤ 3 s |
| Desvio de rota | A aresta atual não está na rota planejada e dist. à rota > corredor por ≥ T_desvio → `OFF_ROUTE`; se, além disso, a proa se alinha (< 30°) a uma aresta que sai do nó de decisão, e a aeronave já andou ≥ 20 m nela → `WRONG_TURN(aresta)` | T_desvio = 3 s; velocidade > 3 kt | Recuo no pushback: não avaliar (estado `PUSHBACK`). Teleporte/slew: salto > 200 m entre amostras → reiniciar localização. Corte de curva em grandes aeronaves: tolerância 1,5 × |
| Parada indevida | Velocidade < 1 kt por ≥ T_parada e fora de {estacionamento, hold short, fila autorizada, estado de espera} → `STOPPED`; após 90 s → `STUCK` (o `mrlm-net` usa 90 s para `ErrTaxiStuck` [8]) | T_parada = 20 s; `STUCK` = 90 s | Simulação pausada: suspender temporizadores. Falha do motor/frenagem: só reportar |
| Ultrapassagem de hold short | Para cada hold short H da rota ainda não autorizado: linha de espera = reta perpendicular à aresta que leva à pista em H; dist. assinada d (positiva antes da linha). Alarme de aproximação quando d < 60 m e velocidade > 8 kt (distância de frenagem v²/2a com a ≈ 1 m/s², PROPOSTA); violação quando **o segmento entre as duas últimas amostras cruza a linha** (ponto de referência + margem de nariz) | margem de nariz = metade do comprimento (a posição do nariz não é conhecida pela API lida; configurável) | `ORIENTATION` (FORWARD/REVERSE) pode inverter o lado "antes da linha": **semântica não documentada em detalhe, teste necessário**. Hold short sem pista derivável → não monitorar como hold short, só como "ponto de espera sem pista" |
| Incursão em pista | Retângulo da pista (centro `RUNWAY.LATITUDE/LONGITUDE`, `HEADING`, `LENGTH`, `WIDTH`) expandido por margem; se a aeronave está dentro sem estado `CLEARED_TO_ENTER/CROSS/LINEUP/TAKEOFF` → `RUNWAY_INCURSION`. Pré-alerta: cruzou o hold short (acima) | margem lateral 5 m; entrada com histerese de 2 s | `LENGTH` exclui blast pad e overrun [1]; limiar deslocado conta como pista para o retângulo (dado inclui offset). Pistas paralelas próximas: usar a menor distância ao eixo. Pista de água/helipontos: fora do escopo |
| Chegada ao destino | Distância ao nó de destino < 15 m e velocidade < 3 kt, ou posição dentro de `RADIUS` do estacionamento | 15 m | Gate: alinhamento de proa com `HEADING` ± 20° |

Categoria: POSSÍVEL (algoritmo) / EXPERIMENTAL (limiares). Evidências [1][5][8].

### R03-Q06 — Progressive taxi

**Resposta direta.** O FAA JO 7110.65 trata progressive taxi como instruções passo a passo emitidas quando o piloto pede ou quando o controlador julga necessário por tráfego ou condições (ex.: obras, vias fechadas) (resumo de busca de FAA 3-7-2; **página não aberta, HTTP 403**, texto vigente não confirmado [13]).

**Desenho proposto (modo opcional, habilitável pelo usuário):**
1. O roteador calcula a rota completa **internamente** e a divide em *pernas* delimitadas por pontos de decisão (nó em que o nome muda, ou grau ≥ 3 com virada), cruzamentos de pista e hold shorts.
2. Só a **perna atual + a próxima** são faladas ("turn left onto Bravo, continue to ...").
3. A próxima instrução sai quando a aeronave: (a) está a ≤ D_aviso do fim da perna atual **e** (b) está confirmada na rota (sem `OFF_ROUTE`) — ou quando o piloto pede ("say again", "request progressive").
4. Estados: `IDLE → ACTIVE_LEG(i) → LEG_DONE → NEXT_LEG ... → HOLDING_SHORT/DONE`; transições por `ArrivalAtDecisionNode`, `PilotRequestMore`, `Deviation`.
5. Em desvio, recalcular a partir da posição atual **se** existir rota nos dados; senão, comportamento da R03-Q09.
6. O progressivo é também o modo recomendado para rotas `degraded` (trechos sem nome).

Parâmetros iniciais (PROPOSTA): D_aviso = 80 m (ou 10 s à velocidade corrente), mínimo 40 m; no máximo 2 pernas anunciadas à frente. Categoria: POSSÍVEL. Evidências [13].

### R03-Q07 — Pista em uso, estacionamento e pushback só com dados do simulador

**Pista em uso.** Dados do aeroporto: `RUNWAY` (`HEADING`, `LENGTH`, `WIDTH`, `SURFACE`, `PRIMARY/SECONDARY_NUMBER/DESIGNATOR`, ILS) e `START` [1]. Vento: SimVars de vento ambiente (nomes e disponibilidade a confirmar em R01/R04; **não verificado nesta consulta**). Regra determinística proposta: para cada extremidade candidata calcular componente de vento de proa e de través; descartar pistas curtas demais ou com superfície inadequada para a aeronave (limites do usuário/perfil de aeronave); escolher a de maior vento de proa, com histerese (só trocar se a diferença ≥ 5 kt ou o vento mudou sustentadamente); vento calmo (< 3 kt, valor inicial): preferir extremidade com ILS (`PRIMARY_ILS_*`) e depois a mais longa; empate: menor distância de táxi **a partir da posição atual** (usa o roteador). Registrar a razão da escolha. Sem vento disponível: indicar "vento indisponível" e usar o desempate. **Nunca** usar a pista da carta ou do mundo real. Categoria: POSSÍVEL. Versão: a lista de campos é 2020 confirmado; o vento é versão não verificada.

**Estacionamento.** Identificar o estacionamento do jogador: posição do avião dentro de `RADIUS` do `TAXI_PARKING` mais próximo, proa próxima de `HEADING`. Atribuir estacionamento a chegadas: filtrar por `TYPE` (GATE_SMALL/MEDIUM/HEAVY, RAMP_*) vs categoria da aeronave e `RADIUS` vs envergadura (o XML do 2020 define o tamanho pelo comprimento em metros da envergadura arredondada [3]); ordenar por distância de táxi do ponto de pouso/saída de pista. **Códigos de companhia:** `airlineCodes` existe no XML (deve coincidir com `atc_parking_codes` do aircraft.cfg) [3], mas **não está na lista de campos de `TAXI_PARKING` lida na API** [1]; logo, a associação companhia→gate por SimConnect fica INDISPONÍVEL nas páginas lidas (verificar no simulador se algum campo adicional é aceito). Alternativa dentro do simulador: usar o `atc_parking_codes` da própria aeronave (R01/R02) só para filtrar nomes, e não para inventar gates.

**Pushback.** O XML do 2020 diz que `pushBack` é legado "sem efeito" e `teeOffset*` não aparece na lista da API [1][3]; não há ponto de pushback nos dados lidos. Proposta (POSSÍVEL): derivar a **direção** do pushback pela geometria: eixo do estacionamento (`HEADING`) e direção da aresta `PARKING` até o primeiro nó de táxi; o ATC oferece "push back approved, tail/nose facing ..." apenas em termos de via nomeada mais próxima e proa existentes. O projeto `mrlm-net` informa que a IA do MSFS não dirige em marcha à ré e que pushback com duas pernas ou arco provocou giros (2024, tráfego de IA, não o jogador) [8]; isto afeta R07, não a recomendação aqui.

Categoria: POSSÍVEL (regras), DOCUMENTADO (campos), INDISPONÍVEL (airlineCodes e pushback na API, nas páginas lidas). Evidências [1][3][8].

### R03-Q08 — Projetos públicos

| Projeto | O que demonstra | Versão do simulador | Categoria / observações |
|---|---|---|---|
| `mrlm-net/simconnect` (Go; pacote `pkg/airport`, exemplos `airport-map` e `ai-taxi`, `traffic.TaxiController`) | Carrega layout via SimConnect (runways, parking, taxi points/paths/names), monta grafo, roteia até a pista, gera GeoJSON; controlador de táxi de partida de IA com estados (spawning, pushback, taxiing, holding short, lining up, departing), `ErrTaxiStuck` em 90 s; hold short por `TAXI_POINT.TYPE`; LKPR 1.967 pontos/2.350 caminhos [8] | **só 2024** (testado em LKPR; MSFS 2024) | COMPROVADO para 2024. Algoritmo de roteamento e fórmula de BIAS→lat/lon **não aparecem nas páginas lidas**; licença não verificada |
| Little Navmap / navdatareader (albar965) | Desenha táxi, estacionamentos e aproximações no MSFS 2020 a partir dos BGL (também filtra caminhos "quebrados") [11] | 2020 confirmado (BGL); no 2024 usa SimConnect | COMPROVADO (exibição); não faz roteamento de táxi nas fontes lidas. GPL (R02) |
| AirportSmith (tallskog) | Ferramenta que lê pelo SimConnect pistas, estacionamentos e a rede de táxi do MSFS 2024; o autor avisa que os campos de coordenadas de `TAXI_POINT`/`TAXI_PARKING` **ainda não foram confirmados em simulador vivo** (resultado de busca) | só 2024 | EXPERIMENTAL; README não aberto |
| JoelScripts/Taxi-Path | Ferramenta de briefing de táxi para MSFS 2024 com SimConnect (resultado de busca; README não aberto) | só 2024 | não verificado o que faz |
| MakeRunways, TaxiNow, Beyond ATC | Citados em resultados de busca (fórum SimFlight/AVSIM, flightsim.to); Beyond ATC é produto comercial; páginas do AVSIM retornaram 403 | versão não verificada | não verificado nesta consulta |

Conclusão: o **padrão SimConnect → grafo → rota → controle de progresso** está provado no 2024; para o 2020 só há prova de leitura de dados de táxi por BGL e a página oficial de Facilities. O comportamento do SimConnect no 2020 para esses campos precisa de teste real.

### R03-Q09 — Quando o grafo não permite rota

Níveis de degradação (PROPOSTA); nenhum inventa vias:

| Nível | Condição detectada | Comportamento seguro |
|---|---|---|
| `OK` | Rota existe, todos os trechos nomeados ou omissíveis | Instrução completa |
| `DEGRADED_UNNAMED` | Rota existe, mas há trechos sem nome relevantes | Progressive taxi; descrever só destino e pistas/hold shorts reais; sem nomes inventados |
| `NO_HOLDSHORT` | Pista alvo existe, mas sem hold short derivável | Rotear até o nó mais próximo da pista **conectado por aresta do grafo**, falar "taxi toward runway X" e deixar a decisão de entrada ao piloto; avisar que o ponto de espera não consta nos dados |
| `DISCONNECTED` | Origem e destino em componentes diferentes | Informar "route not available in simulator data"; oferecer destinos alcançáveis (lista derivada do grafo) ou taxiar "at pilot's discretion" até a parte conectada com aviso explícito |
| `NO_GRAPH` | Aeroporto sem `TAXI_*` (N=0) | Não calcular rota; táxi livre ("taxi at your discretion, caution") só se o motor permitir; marcar dados "ausentes no simulador" |
| `STALE_OR_UNCERTAIN` | Banco desatualizado ou conflito de fonte (R02) | Pedir confirmação do usuário (R02-Q10); não rotear automaticamente |

Regra geral: jamais inferir via a partir de carta ou do mundo real; a UI mostra o motivo (por exemplo, "nenhum caminho entre o estacionamento X e a pista Y nos dados do simulador"). Categoria: POSSÍVEL. Versão: independe.

## 3. Alternativas comparadas e recomendação

**Decisão A — algoritmo de roteamento**

| Critério | Dijkstra (nó) | Dijkstra de estados (nó, aresta) | A* (estados) | Roteamento com tempo/tráfego |
|---|---|---|---|---|
| Complexidade | Baixa | Média | Média | Alta |
| Confiabilidade | Alta, mas ignora curvas | Alta | Alta se heurística admissível | Depende de dados de tráfego |
| Desempenho | Sub-ms a poucos ms (milhares de arestas) | Poucos ms | Menor expansão | Maior |
| Custo/dependências | Nenhum | Nenhum | Nenhum | R07 |
| Manutenção | Fácil | Fácil | Média | Difícil |
| Risco | Rotas "estranhas" (zigue-zague) | Pesos a calibrar | Bug de heurística quebra otimalidade | Fora do escopo |
| Facilidade para o Opus 5.5 | Alta | Alta | Média | Baixa |

Recomendação (PROPOSTA): **Dijkstra de estados**; A* só se o perfil de latência exigir. Tráfego dinâmico fora do escopo da fase.

**Decisão B — fonte do grafo**

| Critério | SimConnect Facilities (R02-A) | BGL/arquivos | XML do SDK |
|---|---|---|---|
| Fidelidade ao ativo | Alta (mas não informa o pacote) | Média/baixa | Nenhuma (é referência de formato) |
| Campos de táxi | Todos os da seção 2 | Depende do parser | Não aplicável |
| Risco | Teste real no 2020 | Quebra a cada Sim Update | Não é fonte de dados |
| Legalidade | R02 | R02 | n/a |

Recomendação: **SimConnect Facilities**, conforme R02; o XML do SDK só serve para entender campos.

**Decisão C — detecção de posição na malha**

| Critério | Ponto-corredor (distância à aresta) | Map matching com histerese e proa (proposto) | HMM/Viterbi completo |
|---|---|---|---|
| Complexidade | Baixa | Média | Alta |
| Robustez em taxiways paralelas | Baixa | Média-alta | Alta |
| Latência | Mínima | Mínima | Atraso de decisão |
| Evidência lida | — | — | **não lida nesta consulta** |

Recomendação: map matching com histerese e proa; HMM só se testes mostrarem confusão.

**Decisão D — modo de instrução:** completo (rota inteira na autorização) por padrão e progressivo como opção e como fallback de qualidade; ambos usam o mesmo `TaxiRoute`.

## 4. Propostas de contratos e interfaces

Tudo marcado como **PROPOSTA**. Módulos do vocabulário da premissa 11: Airport Facilities Manager (extração), Taxiway Graph Engine (grafo, roteador, monitor), ATC Engine (consome), Simulator Database Manager (persiste; esquema com R09).

### 4.1 Modelo de dados do grafo (JSON, PROPOSTA)

```json
{
  "schema": "taxi-graph/1",
  "airport": { "icao": "XXXX", "refLat": 0.0, "refLon": 0.0, "refAltM": 0.0, "magvar": 0.0 },
  "provenance": { "source": "simconnect-facilities", "simBuild": "...", "extractionRunId": "...", "packageId": null },
  "frame": { "origin": "airport-ref", "axes": "x=east,y=north", "biasZSign": "+1|-1 (calibrado)", "calibration": {"method": "runway-ends|parked-aircraft", "residualM": 0.0} },
  "nodes": [
    { "id": "P:123", "kind": "point|parking", "rawIndex": 123, "arrayPos": 123,
      "xM": 0.0, "yM": 0.0, "lat": 0.0, "lon": 0.0,
      "pointType": "NORMAL|HOLD_SHORT|ILS_HOLD_SHORT|HOLD_SHORT_NO_DRAW|ILS_HOLD_SHORT_NO_DRAW|NONE",
      "orientation": "FORWARD|REVERSE|null",
      "parking": { "type": "GATE_MEDIUM", "name": "GATE_C", "suffix": "NONE", "number": 22, "radiusM": 30.0, "headingTrue": 0.0, "label": "Gate C22" } }
  ],
  "edges": [
    { "id": "E:456", "from": "P:123", "to": "K:7", "pathType": "TAXI|RUNWAY|PARKING|PATH|CLOSED|VEHICLE|ROAD|PAINTEDLINE|NONE",
      "widthM": 23.0, "weightLimitLb": 0, "nameIndex": 12, "name": "A|null",
      "runway": { "number": 10, "designator": "NONE" }, "lengthM": 0.0,
      "flags": ["centerLine"], "resolution": "ok|swapped-endpoint|dropped" }
  ],
  "runways": [ { "id": "R:10/28", "centerLat": 0.0, "centerLon": 0.0, "headingTrue": 0.0, "lengthM": 0.0, "widthM": 0.0,
                 "ends": [ { "designator": "10", "ils": null, "holdShortNodeIds": ["P:50"] }, { "designator": "28", "ils": null, "holdShortNodeIds": [] } ] } ],
  "holdShorts": [ { "nodeId": "P:50", "runwayId": "R:10/28", "end": "10", "derivation": "adjacent-runway-path", "confidence": "high|ambiguous" } ],
  "quality": { "components": 1, "orphanParkings": 0, "unnamedEdgeRatio": 0.0, "anomalies": [ { "code": "WIDTH_OUT_OF_RANGE", "edge": "E:9" } ] }
}
```

Regras de validação: nenhum nó ou aresta é criado sem dado de origem; `name` nulo permanece nulo; `lat`/`lon` são derivados e marcados; nada vem de fonte externa (ADR-0001/0002). R09 define o esquema físico (fora do escopo).

### 4.2 Interfaces (C#-agnósticas, PROPOSTA)

```
ITaxiGraphProvider.GetGraph(icao) -> TaxiGraph | Unavailable(reason)
ITaxiRouter.Plan(TaxiRequest) -> TaxiRouteResult
ITaxiProgressMonitor.Update(AircraftSample) -> IReadOnlyList<TaxiEvent>
TaxiRequest { icao, fromNode|fromPosition, target: {parkingLabel|holdShort(runwayEnd)|node}, aircraft: {wingspanM, weightLb?, category}, allowRunwayCrossings:[runwayIds], mode: Full|Progressive }
TaxiRouteResult { status: Ok|Degraded|NoRoute, degradation: [codes], edges[], steps: TaxiStep[], crossings[], holdShort?, totalLengthM, costBreakdown }
TaxiStep { kind: VIA|TURN|CROSS_RUNWAY|HOLD_SHORT|TO_PARKING|UNNAMED, taxiwayName?, runwayEnd?, turn?: LEFT|RIGHT|STRAIGHT, lengthM }
TaxiEvent { type: OnRoute|LegCompleted|OffRoute|WrongTurn|Stopped|Stuck|HoldShortApproach|HoldShortViolation|RunwayIncursion|Arrived|Relocalized, edgeId?, holdShortNodeId?, runwayId?, t, confidence }
```

### 4.3 Códigos de erro (PROPOSTA)
`TAXI_GRAPH_UNAVAILABLE`, `TAXI_GRAPH_EMPTY`, `TAXI_ORIGIN_NOT_ON_GRAPH`, `TAXI_TARGET_NOT_FOUND`, `TAXI_NO_ROUTE`, `TAXI_ROUTE_DEGRADED`, `TAXI_RUNWAY_CROSSING_NOT_ALLOWED`, `TAXI_COORD_CALIBRATION_FAILED`, `TAXI_DATA_INCONSISTENT`.

### 4.4 Conversão de coordenadas e calibração (PROPOSTA, pseudocódigo)

```
function toLatLon(refLat, refLon, east, north):
    # esfera/elipsoide WGS84; para até ~10 km o erro é desprezível
    M  = meridionalRadius(refLat);  N = primeVerticalRadius(refLat)
    lat = refLat + degrees(north / M)
    lon = refLon + degrees(east / (N * cos(radians(refLat))))

# BIAS_X, BIAS_Z -> (east, north) é a parte NÃO documentada. Hipóteses a testar:
#   H1: east = BIAS_X, north = BIAS_Z        H2: east = BIAS_X, north = -BIAS_Z   (e as trocas de eixo)
function calibrate(graph, runways):
    for each hipótese H:
        erro = soma, para cada aresta RUNWAY identificada com RUNWAY R,
               da distância dos extremos da aresta ao eixo de R (centro, HEADING, LENGTH)
    escolher H de menor erro; exigir erro_mediano < 5 m; senão TAXI_COORD_CALIBRATION_FAILED
    (confirmação independente: aeronave parada em estacionamento conhecido, comparar PLANE LAT/LON)
```

A calibração é por aeroporto (e registrada em `frame.calibration`); se todos os aeroportos usarem a mesma hipótese, fixá-la em constante após o teste real.

### 4.5 Pseudocódigo do roteador (PROPOSTA)

```
function plan(req, graph):
    validate(graph) -> report;  if report.fatal: return NoRoute(TAXI_DATA_INCONSISTENT)
    src = snap(req.from, graph)            # nó ou aresta mais próxima dentro de R; senão ORIGIN_NOT_ON_GRAPH
    targets = resolveTargets(req.target, graph)   # parkingLabel -> nós; holdShort(runwayEnd) -> nós de holdShorts[]
    if targets empty: return NoRoute(TARGET_NOT_FOUND)
    allowed(e) = e.pathType in {TAXI, PARKING, RUNWAY(se permitido), PATH(config)} and fitsAircraft(e, req.aircraft)
    # estado = (nó, aresta de chegada)
    dist = {}; pq = MinHeap(); push((src,null), 0)
    while pq not empty:
        (u, inEdge), d = pop(pq)
        if u in targets: return buildResult(backtrack)
        for e in edgesFrom(u) if allowed(e) and e != reverse(inEdge):
            c = edgeCost(e, inEdge)          # fórmula da R03-Q03; INF => ignora
            relax((other(e,u), e), d + c)
    return NoRoute(TAXI_NO_ROUTE)            # opcional: devolver componente alcançável
function buildResult(path):
    groups = groupConsecutive(path, key = e.nameIndex & e.pathType)
    steps = for each group: VIA(name) | UNNAMED | CROSS_RUNWAY | HOLD_SHORT | TO_PARKING
    classify degradation: unnamed relevantes => Degraded
```

### 4.6 Pseudocódigo do monitor de progresso (PROPOSTA)

```
state: route, currentEdge, lastSample, speedBelow1ktSince, clearances{holdShortId|runwayId: bool}, mode(PUSHBACK|TAXI|HOLD|LINEUP|DONE)

function update(s: AircraftSample) -> events:
    p = project(s.lat, s.lon)                        # mesmo quadro (x,y) do grafo
    if lastSample and (dist(p, last.p) > 200 or s.dt > 5 or paused): relocalize(); emit Relocalized; return
    # 1) cruzamento de hold short, antes de qualquer histerese
    for H in route.holdShortsAhead:                  # ainda não liberados
        if segmentCrosses(last.p -> p, H.line shifted by noseMargin):
            if not clearances[H]: emit HoldShortViolation(H)
        elif approaching(H, s.speed): emit HoldShortApproach(H)
    # 2) incursão de pista
    for R in runways near p:
        if insideRect(p, R, margin=5m) for >= 2 s and not clearances[R]: emit RunwayIncursion(R)
    # 3) map matching
    cands = edgesWithin(p, R_busca); best = argmin(score(dist_lateral, headingDiff))
    if best != currentEdge and score(best) < 0.8*score(currentEdge): currentEdge = best   # histerese
    # 4) desvio
    if currentEdge not in route.edges and (offCorridorTime >= 3s) and s.speed > 3kt:
        emit OffRoute; if headingAligned(exitEdgeAtDecisionNode, <30°) and walked>=20m: emit WrongTurn
    # 5) parada
    if s.speed < 1kt: if now - speedBelow1ktSince >= 20 s and not expectedStop(): emit Stopped; if >= 90 s: emit Stuck
    else speedBelow1ktSince = null
    # 6) progresso e chegada
    advanceLegPointer(); if arrivedAt(target): emit Arrived
    last = {p, t}
```

Eventos devem ser idempotentes (não repetir `OffRoute` a cada amostra; usar estados e taxas mínimas de reemissão).

## 5. Observações sobre os requisitos

- **Seção 5 do master prompt ("Caminhos fechados ou restrições, quando representados"):** só `TAXI_PATH.TYPE = CLOSED` está documentado; fechamentos operacionais temporários não aparecem nos campos lidos (INDISPONÍVEL nas páginas lidas). Refinar o requisito: "fechado = só o que consta como `CLOSED` nos dados".
- **"Restrições de largura e peso":** existem `WIDTH` e `WEIGHT` por caminho, mas o significado de zero e a qualidade desses valores não estão documentados; requisito parcial, com validação por aeroporto.
- **"Gates":** existem estacionamentos tipados (GATE_*); **companhia por gate** não aparece na API lida; ajuste de requisito de "atribuir gate por companhia" para "se o campo existir; senão, só por categoria".
- **"Entradas e saídas de pista":** não há campo explícito; são derivadas (hold short + caminho RUNWAY). Requisito derivado: marcar a derivação como `derived` com confiança.
- **"Divergências entre o cenário e cartas externas":** nada a fazer na R03; o grafo ignora cartas (ADR-0001/0002).
- **Requisitos derivados sugeridos:** (1) validador de qualidade por aeroporto antes de habilitar táxi guiado; (2) calibração de coordenadas por aeroporto; (3) modo progressivo como opção e como degradação; (4) teste de campo no simulador para cada limiar da seção 4.6; (5) registrar no banco a versão/build do simulador junto do grafo (R02/R09).
- **Hipótese que não deve ser tratada como decisão:** pesos de custo, limiares e valores de taxa de amostragem são propostas iniciais.

## 6. Riscos, incertezas e o que não foi verificado

**Só se comprova com o simulador real (MSFS 2020):**
1. Sinal e eixos de `BIAS_X`/`BIAS_Z` e a fórmula de conversão (seção 4.4).
2. Se `TAXI_PATH.START/END` indexam um espaço único de pontos+estacionamentos ou arrays separados; quando `TYPE=PARKING`, qual extremo é estacionamento (o `mrlm-net` relata o `END`, em 2024) [8].
3. Semântica de `ORIENTATION` (FORWARD/REVERSE) dos hold shorts e sentido dos caminhos.
4. Significado de `WIDTH`=0, `WEIGHT`=0, `LEFT/RIGHT_HALF_WIDTH` (unidade não declarada) e `NAME_INDEX` inválido.
5. Presença de `TAXI_PARKING.SUFFIX`, `airlineCodes` e jetways em dados reais; comportamento para aeroportos de terceiros (addons) e se a API devolve a versão ativa do addon (R01/R02).
6. Quais tipos de caminho existem nos dados reais (por exemplo `PAINTEDLINE`, `PATH`) e se devem ser roteáveis.
7. Todos os limiares da seção 4.6 e a posição do ponto de referência da aeronave em relação ao nariz.
8. Se o valor 3 de `TAXI_POINT.TYPE`, que não consta na tabela, aparece.

**Páginas inacessíveis ou não abertas (nada preenchido de memória como lido):**
- Árvore MSFS 2024: `.../msfs2024/html/6_Programming_APIs/.../SimConnect_AddToFacilityDefinition.htm` e `.../msfs2024/html/5_Content_Configuration/.../Taxiway_XML_Properties.htm` retornaram **404**; as páginas equivalentes no formato novo (`/msfs2024/retail/...`) abriram, mas o texto do corpo estava depois dos primeiros 100.000 caracteres (a página tem ~570–590 mil) e não foi lido. Portanto **a comparação campo a campo 2020×2024 não foi feita**. Os únicos indícios de diferenças são de resumo de busca (não aberto): no 2024, `TaxiwayPoint`/`TaxiwayParking` com índice 0–65534 (no 2020, 0–3999, lido), existência de `TaxiwayServiceStand` e de `WaitingRoom` obsoleto; todos `só 2024` e **não confirmados**.
- Páginas 2020 que retornaram **404**: `.../Developer_Mode/Scenery_Editor/Airport_Properties/Taxiway_Properties.htm` e `.../SimConnect/API_Reference/Facilities/Facilities.htm`.
- `https://devsupport.flightsimulator.com/t/access-to-airport-data-runways-taxiways-parkings-etc/3076`: erro de certificado ("unable to verify the first certificate"); não lido. Não aberto: `.../provide-readable-airport-data-for-little-navmap/11926`.
- AVSIM (tópico 644656, página 3): HTTP 403; só o resumo de busca. FAA 3-7-2 (`atc0307.html` e `chap3_section_7.html`): HTTP 403; só resumo de busca, **o texto vigente de 3-7-2 não foi confirmado**.
- A tabela numérica de `LEFT_EDGE`/`RIGHT_EDGE` não foi extraída.
- Literatura de roteamento (Politecnico de Torino, patentes US 10074285 e 11908336, SAE 2025-01-7198, MIT/AIAA 2007): **apenas resultados de busca**, nenhum documento aberto.
- O repositório `mrlm-net/simconnect`: lidos issues/PRs (#271, #273, #279, #283, #287); o código-fonte do roteador e a fórmula de conversão não foram abertos; licença e estabilidade não verificadas.

**Versões e Sim Updates.** Não foi possível datar quando cada campo de táxi entrou ou mudou no 2020; R02 relata, pelas notas de versão do SDK, que `AddToFacilityDefinition`/`RequestFacilityData` existem desde o SDK 0.19.0 (afirmação de R02, não reaberta aqui). O rótulo "2020 confirmado" das páginas `/html/` baseia-se no caminho do URL: as páginas não trazem marcador de versão (rodapé "©2023 Microsoft").

**Riscos técnicos.** (a) Se `RequestFacilitiesList`/`RequestFacilityData` forem instáveis (R02), o grafo pode vir incompleto; (b) aeroportos de terceiros podem ter dados de táxi de qualidade variável; (c) amostragem de posição a ~1 Hz é grosseira para hold short a 15 kt [8]; (d) o controle do táxi no jogador depende da experiência do usuário: os limiares podem gerar falsos positivos (aumentar histerese, margens configuráveis); (e) relatos de tráfego de IA de MSFS 2024 sobre pushback e velocidade (6–9 kt vs 15 kt solicitados) afetam R07, não esta frente.

## 7. Fontes

Datas de consulta no formato AAAA-MM-DD. Tipos: oficial, repositório, comunidade.

1. SimConnect_AddToFacilityDefinition (árvore 2020, `/html/Programming_Tools/...`) — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Facilities/SimConnect_AddToFacilityDefinition.htm — 2026-11-16 (duas leituras: campos e tabelas de enumeração) — oficial.
2. SimConnect_RequestFacilityData — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Facilities/SimConnect_RequestFacilityData.htm — 2026-11-16 — oficial.
3. Taxiway Definition Properties (XML, árvore 2020) — https://docs.flightsimulator.com/html/Content_Configuration/Environment/Airports_And_Facilities/Taxiway_Definition_Properties.htm — 2026-11-16 — oficial.
4. Airport Definition Properties (XML, árvore 2020) — https://docs.flightsimulator.com/html/Content_Configuration/Environment/Airports_And_Facilities/Airport_Definition_Properties.htm — 2026-11-16 — oficial.
5. Runway Definition Properties (XML, árvore 2020) — https://docs.flightsimulator.com/html/Content_Configuration/Environment/Airports_And_Facilities/Runway_Definition_Properties.htm — 2026-11-16 — oficial.
6. Resultados de busca sobre a árvore 2024 (Taxiway XML Properties, AddToFacilityDefinition 2024; só trechos de resumo; corpo não lido) — https://docs.flightsimulator.com/msfs2024/retail/content-configuration/environment/airports-and-facilities/taxiway-xml-properties/ e https://docs.flightsimulator.com/msfs2024/retail/programming-apis/simconnect/api-reference/facilities/simconnect_addtofacilitydefinition/ — 2026-11-16 — oficial (só 2024; não lido).
7. R02 — Extração de conteúdo do simulador (documento interno do projeto, `docs/research/R02_SIMULATOR_CONTENT_EXTRACTION.md`) — lido por trechos (busca) — 2026-12-07 — interno.
8. `mrlm-net/simconnect`: issue #273 https://github.com/mrlm-net/simconnect/issues/273, issue #279 https://github.com/mrlm-net/simconnect/issues/279, PR #287 https://github.com/mrlm-net/simconnect/pull/287 (2026-11-16); PR #283 https://github.com/mrlm-net/simconnect/pull/283 e PR #271 https://github.com/mrlm-net/simconnect/pull/271 (2026-12-07); resultado de busca sobre issues #267/#268 — repositório (só 2024).
9. AirportSmith (tallskog) — https://github.com/tallskog/AirportSmith — resumo de busca, 2026-11-16 — repositório (só 2024; página não aberta).
10. JoelScripts/Taxi-Path — https://github.com/JoelScripts/Taxi-Path — resumo de busca, 2026-11-16 — repositório (só 2024; página não aberta).
11. Little Navmap: release v3.0.14 https://github.com/albar965/littlenavmap/releases/tag/v3.0.14 (2026-12-07); notas da v2.6.6 https://newreleases.io/project/github/albar965/littlenavmap/release/v2.6.6 e wiki do navdatareader https://github.com/albar965/navdatareader/wiki (resumos de busca, 2026-11-16) — repositório.
12. Fóruns inacessíveis ou não abertos: https://www.avsim.com/forums/topic/644656-review-2-of-beyond-atc/page/3/ (403, 2026-11-16); https://devsupport.flightsimulator.com/t/access-to-airport-data-runways-taxiways-parkings-etc/3076 (erro de certificado, 2026-11-16) — comunidade.
13. FAA JO 7110.65, cap. 3, seção 7 (3-7-2 Taxi and Ground Movement Operations) — https://www.faa.gov/air_traffic/publications/atpubs/atc_html/chap3_section_7.html e https://www.faa.gov/air_traffic/publications/atpubs/atc/atc0307.html — **403** em 2026-12-07; só resumo de busca — oficial (não lido).
14. Literatura de roteamento em superfície (apenas resultados de busca, 2026-12-07; documentos não abertos): Politecnico di Torino (https://iris.polito.it/retrieve/handle/11583/2670886/150641); SAE 2025-01-7198 (https://saemobilus.sae.org/papers/research-taxiing-path-planning-hub-airport-based-dijkstra-algorithm-2025-01-7198); Balakrishnan e Jung, AIAA GNC 2007 (https://www.mit.edu/~hamsa/pubs/BalakrishnanJungAIAA_GNC2007.pdf); patentes US 10074285 e 11908336 (USPTO) — acadêmico/patente.
