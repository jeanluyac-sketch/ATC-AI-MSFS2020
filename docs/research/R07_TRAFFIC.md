# R07 — Tráfego (leitura do tráfego do simulador e injeção opcional de tráfego externo)

Frente R07 · Sonnet 5.5 · consultas em 2026-11-16 (páginas do SDK, ver seção 7) e 2026-12-07 (provedores, injetores e releitura de parte do SDK) · estado: **parcial** — respostas completas às nove perguntas, mas (a) as páginas de termos oficiais de Flightradar24, OpenSky (página de termos) e airplanes.live não abriram (403/vazias) e (b) nada que depende do simulador em execução foi testado (seção 6).

Convenções: rótulos `DOCUMENTADO`, `COMPROVADO`, `POSSÍVEL`, `EXPERIMENTAL`, `INDISPONÍVEL`, `ASSINATURA`. Versão do SDK: `2020 confirmado` (página da árvore `docs.flightsimulator.com/html/...`, cuja introdução se declara "Microsoft Flight Simulator 2020 SDK" [1]), `só 2024` (árvore `/msfs2024/`) ou `versão não verificada`. Referências `[n]` apontam para a seção 7. As leituras de páginas foram feitas por ferramenta de extração automática (resumo por modelo pequeno); citações são parafraseadas, e a integridade literal do texto de cada página não foi conferida.

---

## 1. Resumo executivo

1. **Mecanismo de injeção recomendado:** `SimConnect_AICreateNonATCAircraft` + `SimConnect_AIReleaseControl` + eventos de congelamento (`FREEZE_*_SET`) + escrita periódica de posição por `SimConnect_SetDataOnSimObject` com `SIMCONNECT_DATA_INITPOSITION`. A página de `INITPOSITION` diz que a estrutura "pode mover incrementalmente aeronaves de IA ou não-usuário" [16]; `NonATC` cria a aeronave em solo ou no ar [2]; `AIReleaseControl` transfere o controle ao cliente para evitar conflito com o sistema de IA [6]. Categoria: `DOCUMENTADO` (peças) e `COMPROVADO` apenas parcialmente para MSFS (relato de fórum de um desenvolvedor que atualiza "a cada frame" [42]; injetores FSLTL e AI_Traffic_Msfs2020 existem [36][37], mas o código do método de movimento não foi lido). Versão: `2020 confirmado` para as páginas do SDK. Confiança: média (falta teste no simulador).
2. **Provedor recomendado (proposta):** **adsb.fi** (API aberta, sem chave, `v3/lat/lon/dist` até 250 NM, 1 req/s, "uso pessoal e não comercial", atribuição obrigatória) como primário, **adsb.lol** como alternativa (dados ODbL 1.0; 500 req/dia sem chave, 1.000/dia com chave gratuita "adhoc"), e **ADS-B Exchange "Community API"** (US$ 10/mês, 10.000 req/mês, chave do usuário via RapidAPI) como opção paga. `ASSINATURA` só para a última. Confiança: média (termos de adsb.fi lidos no README oficial em 2026-12-07 [26]; não há termos formais separados).
3. **Provedores que não devem ser usados por padrão:** **OpenSky Network** — licença de dados cobre pesquisa/educação sem fins lucrativos, testes comerciais internos e governo, "nenhum outro uso" [23]; uso hobby de simulação não consta → `INDISPONÍVEL` até autorização escrita. **Flightradar24** — só existe API oficial paga por assinatura (`ASSINATURA`); não consegui abrir seus termos de API → veredicto "não verificado", não usar até leitura dos termos. **Nenhuma proposta usa scraping.**
4. **Tráfego nativo (Modo A):** observável por `SimConnect_RequestDataOnSimObjectType` com raio máximo de 200 km e tipo `AIRCRAFT`/`HELICOPTER`/`ALL` [9][11], mais eventos de sistema `ObjectAdded`/`ObjectRemoved` [12][13] (`DOCUMENTADO`, `2020 confirmado`). Identificação rica (matrícula/companhia/voo) depende de SimVars `ATC ID`, `ATC AIRLINE`, `ATC FLIGHT NUMBER`, `ATC TYPE`, `ATC MODEL` [19] e de `AI TRAFFIC *` (origem/destino/estado/pista/vaga), estas últimas marcadas **legado** [18]; o que elas realmente devolvem para cada objeto de IA só pode ser confirmado no simulador. Tráfego multiplayer: relatos de que `RequestDataOnSimObjectType` não devolve outros jogadores ou devolve dados inválidos [45] → tratar como `INDISPONÍVEL`/não confiável.
5. **Não há API documentada para ler a configuração de tráfego do simulador** (Off/Offline/Online): não encontrei SimVar, evento ou função [1]–[20]. Anti-duplicação deve ser **por observação** (objetos que não criamos) + **configuração explícita do usuário** + modo exclusivo; `POSSÍVEL`.
6. **Só se removem objetos criados pelo próprio cliente** (`AIRemoveObject`) [7]; tráfego nativo **não pode ser removido nem instruído** por este aplicativo (`INDISPONÍVEL`, documentado indiretamente). Logo o ATC trata o tráfego nativo como consciência situacional, não como entidade controlável.
7. **Limites:** a documentação oficial do MSFS 2020 não publica um teto de objetos de IA; só o limite de **1.000 requisições simultâneas por conexão** (`TOO_MANY_REQUESTS`) [17]. Relatos de usuários em MSFS 2020 (SU10/SU11, 2022) ligam excesso de objetos SimConnect a objetos invisíveis, queda de FPS e falha de cenário [44]; relatos de travamento com 45–60 objetos são do **MSFS 2024** [45] (`só 2024`). Proposta: teto padrão conservador (p.ex. 20) configurável, a validar em teste.
8. **Dados reais são exceção expressa do master prompt** (R07-Q09): o tráfego externo vira um tipo de dado separado (`ExternalTrafficTrack`) com proveniência, nunca alimenta aeroportos/pistas/frequências, e a aeronave injetada vive no mundo do simulador. Conciliação com ADR-0001 sem alterá-lo.
9. **Qualidade dos dados ADS-B:** posições chegam a cada ~10–30 s sem atitude, flaps ou trem; cobertura em solo é fraca; tipo/matrícula podem estar errados [40]. Injetores maduros usam buffer de atraso (LiveTraffic: padrão 90 s) e modelos de voo próprios para interpolar [39][40] → o aplicativo precisa de buffer de interpolação (proposta: 20–40 s) e aceitar atraso temporal do mundo real.
10. **Credenciais:** como o repositório é público, nenhuma chave entra no código; ADS-B Exchange exige chave pessoal do usuário (armazenamento seguro — frente R08). adsb.fi e adsb.lol funcionam sem chave.

---

## 2. Respostas às perguntas

### R07-Q01 — Observar outras aeronaves pelo SimConnect (MSFS 2020)

**Resposta direta.**

*Requisição.* `SimConnect_RequestDataOnSimObjectType(RequestID, DefineID, dwRadiusMeters, type)` devolve dados dos objetos do tipo pedido dentro do raio em torno da aeronave do usuário; raio máximo 200.000 m (acima, `SIMCONNECT_EXCEPTION_OUT_OF_BOUNDS`); raio 0 devolve só a aeronave do usuário; reutilizar `RequestID` sobrescreve a requisição anterior [9]. Tipos: `USER`, `ALL` ("todos os objetos controlados por IA"), `AIRCRAFT`, `HELICOPTER`, `BOAT`, `GROUND` [11]. Categoria `DOCUMENTADO` · `2020 confirmado`. A resposta traz o `ObjectID` por objeto (`SIMCONNECT_RECV_SIMOBJECT_DATA_BYTYPE`, citada em [6]); a página [9] não confirma se o limite de 200 km se aplica igualmente a objetos de IA (presumivelmente sim).

*Eventos.* `SimConnect_SubscribeToSystemEvent` com `ObjectAdded` e `ObjectRemoved` dispara "quando um objeto de IA é adicionado/removido da simulação", com detalhes em `SIMCONNECT_RECV_EVENT_OBJECT_ADDREMOVE` [12]; o tipo vem em `eObjType` e o ID do objeto em `dwData` herdado; qualquer cliente pode causar o evento, e o cliente distingue adição/remoção pelo ID do evento que assinou [13]. `DOCUMENTADO` · `2020 confirmado` (páginas na árvore 2020; as páginas não citam versão de introdução). Importante: o evento **não informa quem criou** o objeto; para separar "meus" de "nativos" o aplicativo deve guardar os IDs recebidos em `SIMCONNECT_RECV_ASSIGNED_OBJECT_ID` (campos `dwRequestID`/`dwObjectID`) nas suas criações [14].

*SimVars que identificam o tráfego* (todas listadas como **não graváveis**):

| Informação | SimVar (tipo) | Fonte | Observação |
|---|---|---|---|
| Modelo/pintura (título do container) | `TITLE` (string) | não relida nesta consulta como página própria | `versão não verificada` aqui; é o campo usual do `aircraft.cfg` e é o mesmo texto aceito por `AICreateNonATCAircraft` [2] |
| Matrícula | `ATC ID` (string, máx. 10) | [19] | `DOCUMENTADO`, 2020 |
| Companhia | `ATC AIRLINE` (string, máx. 50) | [19] | |
| Número de voo | `ATC FLIGHT NUMBER` (string, máx. 6) | [19] | |
| Tipo/modelo para ATC | `ATC TYPE` (string 30), `ATC MODEL` (string, máx. 10), `ATC HEAVY` (bool) | [19] | |
| Estado | `AI TRAFFIC STATE` (string; vazio se não há plano de voo) | [18] | **legado** |
| IFR/VFR | `AI TRAFFIC ISIFR` (bool) | [18] | legado |
| Aeroporto atual | `AI TRAFFIC CURRENT AIRPORT` | [18] | legado |
| Pista / vaga atribuídas | `AI TRAFFIC ASSIGNED RUNWAY`, `AI TRAFFIC ASSIGNED PARKING` | [18] | legado |
| Origem / destino | `AI TRAFFIC FROMAIRPORT`, `AI TRAFFIC TOAIRPORT` (ICAO; vazios sem agenda) | [18] | legado |
| ETD / ETA | `AI TRAFFIC ETD`, `AI TRAFFIC ETA` (s relativos ao tempo do sim) | [18] | legado |
| Waypoints da IA | `AI WAYPOINT LIST`, `AI CURRENT WAYPOINT`, `AI DESIRED SPEED/HEADING` | [18] | legado |

A própria página declara que as variáveis `AI*` são legado, "sem novo suporte" [18]; o R01 registrou o mesmo. **Não está documentado** se `ATC ID/AIRLINE/FLIGHT NUMBER` retornam valores significativos quando consultadas para um `ObjectID` de IA (as páginas as descrevem em termos da aeronave do usuário e do ATC); isso precisa de teste no simulador (seção 6). Posição, altitude, rumo e velocidade usam as SimVars comuns (`PLANE LATITUDE`, etc.), fora do foco desta frente (R01).

*Tráfego offline, ao vivo e multijogador.*
- **Offline/gerado (agenda do próprio simulador):** observável como objetos de IA pelos mecanismos acima. A existência de modos de tráfego (Desligado/Offline/Tempo real online) aparece só indiretamente em guias de terceiros [46]; **sem documentação oficial lida** → comportamento detalhado `versão não verificada`.
- **Tráfego "ao vivo" do próprio simulador:** idem, quando presente tende a surgir como objetos de IA; não verificado se `ATC AIRLINE` etc. são preenchidos.
- **Multijogador:** a documentação de `RequestDataOnSimObject` manda usar sempre `SIMCONNECT_OBJECT_ID_USER` para a aeronave do usuário e recomenda remover requisições periódicas sobre objetos de IA em multijogador [10]; relatos de desenvolvedores (só trechos de busca; as páginas do fórum de suporte falharam por certificado) dizem que `RequestDataOnSimObjectType` não devolve outros jogadores ou devolve dados inválidos, e que não há API para a lista de jogadores [45]. Categoria: `INDISPONÍVEL`/`EXPERIMENTAL` (não confiável); confiança média.

**Categoria geral:** `DOCUMENTADO` (mecanismos) · **Versão:** `2020 confirmado` · **Evidências:** [9][10][11][12][13][14][18][19][45].

### R07-Q02 — Provedores de tráfego real

Contexto de análise: aplicativo local, uso pessoal, uma pessoa, sem venda; código público sem credenciais. Veredicto = leitura do texto oficial **que consegui abrir**; não é parecer jurídico. Lacunas explícitas na coluna "Fonte dos termos".

| Provedor | API oficial | Autenticação | Termos para este caso | Limites | Cobertura | Preço | Veredicto de uso (proposta) | Fonte dos termos (lida em) |
|---|---|---|---|---|---|---|---|---|
| **adsb.fi** (open data) | Sim: `https://opendata.adsb.fi/api/`; endpoints `/v2/hex|icao|callsign|registration|sqk|mil` e `/v3/lat/{lat}/lon/{lon}/dist/{nm}` (≤ 250 NM); `v2` lat/lon/dist **deprecado**; formato compatível com ADS-B Exchange v2 [26] | Nenhuma para os endpoints públicos; `/v2/snapshot` por IP de feeder [26] | "Uso pessoal, **não comercial**"; proibido licenciar, vender, alugar ou ceder os dados; atribuição (citar adsb.fi + link); pode suspender o serviço; dados "como estão" [26] | 1 req/s (públicos); respostas 400/401/403/404/429 contam para restrição temporária de IP [26] | Rede comunitária de receptores ADS-B, global; cobertura varia por região; solo fraco (limite do ADS-B) | Gratuito | **PERMITIDO** (uso pessoal, não comercial) com atribuição; ressalva: cada usuário que rodar o código a partir do repositório público fica sujeito ao mesmo termo | README oficial do repositório `adsbfi/opendata` [26] (2026-12-07). Não há documento de termos separado lido |
| **adsb.lol** | Sim: `https://api.adsb.lol` (docs em `/docs`); "drop-in" compatível com ADS-B Exchange v2; repositório do código da API **arquivado em 2026-11-19** (somente leitura) [29][32] | Sem chave: 500 req/dia por IP; chave anônima (30 dias) 500/dia; chave "adhoc" gratuita 1.000/dia; chave de feeder 7.200/dia (+2 GB/dia); planos de patrocínio até 360.000/dia; cabeçalho `x-api-key` [29] | Dados da API e do arquivo histórico sob **ODbL 1.0** [29][30]; a página de licença/privacidade não detalha termos de uso da API e remete a e-mail [31]. Sob ODbL: atribuição e compartilhamento nas mesmas condições para bancos derivados distribuídos — **análise de impacto não feita**, pois o app não redistribui banco | 500 req/dia sem chave (≈ 1 requisição a cada 173 s) — **insuficiente para polling contínuo** sem chave; 429 + `Retry-After` [29] | Rede comunitária, global | Gratuito (chaves gratuitas; patrocínio opcional) | **PERMITIDO** em princípio (dados abertos ODbL), **mas** com cota inadequada sem chave e incerteza sobre o futuro do código da API (arquivado) → alternativa/fallback | Páginas oficiais `adsb.lol/docs/open-data/free-adsb-api`, `/historical`, `/docs/privacy-license` [29][30][31] (2026-12-07); `/docs/open-data/api` não trouxe o formato de consulta |
| **ADS-B Exchange** | Sim: "Community API" (antiga API Lite), via RapidAPI; Enterprise sob contrato [27] | Chave RapidAPI (`x-rapidapi-key`) [27][28] | Página oficial: "construída para uso **não comercial**"; compra via RapidAPI aceita os termos do RapidAPI; **não declara** regras de redistribuição [27]. Uso comercial/maior volume: produtos Enterprise [27]. Fonte de terceiros (LiveTraffic): o serviço antigo "Flight Sim Traffic API" foi descontinuado em 2025-03-01 [28] | 10.000 req/mês (US$ 10) [27]; no padrão de 20 s do LiveTraffic dura ~55 h de simulação [28] | Rede global de receptores, dados não filtrados; atualização declarada 500 ms [27] | US$ 10/mês [27] (**ASSINATURA**) | **PERMITIDO** para uso pessoal não comercial **com chave própria do usuário** (nunca no repositório); texto dos termos do ADS-B Exchange propriamente ditos **não foi lido** | Página `adsbexchange.com/community/developer-hub/` [27] (2026-12-07) |
| **airplanes.live** | Sim (REST e planos pagos) | Chave em planos pagos; plano gratuito não confirmado | **Não confirmado por leitura direta** (páginas retornaram 403). Trechos de busca: conteúdo "para uso pessoal, não comercial ou finalidade interna de negócio"; planos Explorer (US$ 25/mês, 250.000 req) com "sem uso comercial" [33]. Comparador de terceiros (concorrente): "pessoal/uso interno" [34] | Não confirmado (um guia dizia 1 req/s; não verificado) [33] | Rede comunitária global | Não confirmado | **NÃO VERIFICADO** — não adotar sem ler `api-guide`, `api-plans` e `terms-of-use` | Páginas oficiais inacessíveis (403) em 2026-12-07 [33] |
| **OpenSky Network** | Sim: REST `states/all` com caixa delimitadora, 5 s de resolução autenticado, 10 s anônimo; tabela de campos (icao24, callsign, lat/lon, alt, velocidade, true_track, vertical_rate, on_ground, category…) [22] | OAuth2 *client credentials* apenas (basic auth "não é mais aceito") [22] | Licença de dados: "pesquisa sem fins lucrativos, educação sem fins lucrativos", testes/avaliação comerciais internos e governo; "nenhum outro uso é licenciado"; proibida redistribuição do conjunto de dados; atribuição obrigatória [23]. Uso hobby de simulação **não está na lista** | Créditos diários: anônimo 400, usuário 4.000, feeder ativo 8.000, licenciado 14.400/hora; custo da caixa 1–4 créditos conforme área [22] | Receptores acadêmicos/comunitários; boa na Europa/EUA, lacunas globais | Gratuito para pesquisa; comercial sob licença sem preço público [34] | **NÃO PERMITIDO por padrão** (`INDISPONÍVEL` para este uso até autorização escrita da OpenSky) | Licença Zenodo "General Terms of Use & Data License Agreement" [23] (2026-12-07); página de termos do site retornou 403 [24]; a doc da API não menciona restrições [22] |
| **Flightradar24** | Sim, API paga ("Explorer/Essential/Advanced"); endpoints e formato **não lidos** (páginas do portal só com título/JS) [25] | Chave de API da assinatura | **Não lido** (termos retornaram 403). FAQ oficial (trecho de busca) diz que a API pode ser usada comercialmente e remete aos Termos [25]; consta que aplicativos e site FR24 têm termos próprios proibindo acesso automatizado fora da API (**não verificado nesta consulta**) | Sistema de créditos; valores divergem entre fontes [25] | Rede própria, a mais ampla (satélite incluído, conforme o provedor) — não verificado | Blog oficial (trecho): Explorer US$ 9/mês; demais valores só de terceiros, não confiáveis [25] | **NÃO VERIFICADO** — só via API oficial paga e **após leitura dos termos**; **scraping e "APIs não oficiais" do FR24 são proibidos** pelas premissas do projeto | Páginas de termos/API inacessíveis ou vazias em 2026-12-07 [25] |
| **FlightAware AeroAPI (Personal)** | Sim: tier "Personal" | Chave | Tier cobre "uso pessoal ou acadêmico apenas"; uso interno pessoal incluído, comercialização não [35]; texto da licença em PDF não legível pela ferramenta | 10 conjuntos de resultados por minuto; até US$ 5 de consultas gratuitas/mês (US$ 10 para feeders); sem mensalidade mínima [35] | Rede FlightAware | Cobrança por consulta [35] | **POSSÍVEL, não recomendado**: modelo por consulta é caro para polling contínuo; a página não confirma consulta por caixa geográfica (não menciona) [35] | Página comercial da AeroAPI [35] (2026-12-07); PDF da licença Personal de jul/2026 não legível |
| **ADS-B One / FlyItalyADSB** (citados por comparador de terceiros) | — | — | ADSB One: repositório arquivado em abr/2026 e fundido ao airplanes.live (fonte de terceiros, não confirmada) [34] | — | — | — | Não avaliados (fonte só de terceiro/concorrente) | [34] |

Observações: (a) "Feeder" (alimentar a rede com receptor próprio) eleva cotas em vários provedores; não faz sentido exigir isso do usuário. (b) A tabela de comparação de [34] é de um concorrente e **só foi usada como pista**, nunca como fonte de veredicto. (c) Nenhuma API de tráfego foi chamada nesta pesquisa. (d) Todos os termos podem mudar; o aplicativo deve exibir o provedor ativo, a atribuição exigida e um aviso de termos na UI.

**Categorias:** adsb.fi `DOCUMENTADO`; adsb.lol `DOCUMENTADO`; ADS-B Exchange `ASSINATURA`; OpenSky `INDISPONÍVEL` (para este uso); FR24 `ASSINATURA` + não verificado; airplanes.live não verificado. **Versão do simulador:** não se aplica. **Evidências:** [22]–[35].

### R07-Q03 — Funções de AI Objects no MSFS 2020

| Função | Comportamento documentado (2020 confirmado) | Adequação a tráfego externo |
|---|---|---|
| `SimConnect_AICreateNonATCAircraft(hSimConnect, szContainerTitle, szTailNumber(≤12), InitPos, RequestID)` | Cria aeronave **fora do controle de ATC**, normalmente VFR; pode ser criada no solo ou no ar; exceção possível `CREATE_OBJECT_FAILED` [2] | **Melhor opção**: posição inicial arbitrária (`INITPOSITION`: lat/lon/alt em ft, pitch, bank, heading, `OnGround`, velocidade em kt ou -1 cruzeiro/-2 manter) [16] |
| `SimConnect_AICreateEnrouteATCAircraft(…, iFlightNumber, szFlightPlanPath, dFlightPlanPosition, bTouchAndGo, RequestID)` | Cria aeronave IFR sob o ATC do simulador em rota (ou no início do plano); caminho do `.pln` sem extensão; posição = índice de waypoint + fração; **limiar rejeita posições em táxi/decolagem/pouso**; exceções `LOAD_FLIGHTPLAN_FAILED` e `CREATE_OBJECT_FAILED`; para hidroaviões recomenda `NonATC` [3] | Ruim para trilhas reais: o sistema de IA/ATC do sim conduz o voo, ignorando a trilha externa; exige arquivo `.pln` em disco |
| `SimConnect_AICreateParkedATCAircraft(…, szAirportID, RequestID)` | Cria aeronave estacionada num aeroporto; falha se não há vaga livre; vaga calculada com meia envergadura; **não se move** até `AISetAircraftFlightPlan`; exceções incluem fora da bolha de realidade, container, IA/ATC/agenda, falha de criação [4][17] | Só para aeronaves estacionadas (tráfego em solo parado); depende de vagas do aeroporto (dado do simulador, coerente com ADR-0001) |
| `SimConnect_AISetAircraftFlightPlan(ObjectID, szFlightPlanPath, RequestID)` | Define/troca o plano de uma aeronave de IA; geralmente chamada algum tempo após `ParkedATC`; exceções `LOAD_FLIGHTPLAN_FAILED`, `OPERATION_INVALID_FOR_OBJECT_TYPE` [5] | Útil só para IA conduzida pelo sim (sintético); o R01 registrou que as notas do SDK 0.20.1 dizem que esta função e `EnrouteATC` "agora usam a pasta de trabalho" (a página do SDK, lida em [3][5], **não** menciona pasta de trabalho; a nota vem do R01 e não foi relida aqui) |
| `SimConnect_AIReleaseControl(ObjectID, RequestID)` | Transfere o controle do objeto do sistema de IA ao cliente; sem isso, IA e cliente podem conflitar com resultado imprevisível; para parar a atualização de posição/atitude pelo sim usa-se `KEY_FREEZE`; a página **não** descreve o estado do objeto após liberado [6] | **Necessária** no mecanismo recomendado |
| `SimConnect_AIRemoveObject(ObjectID, RequestID)` | Remove apenas objetos de IA **criados pelo próprio cliente** [7] | Limpeza; não remove tráfego nativo |
| `SimConnect_AICreateSimulatedObject` | Para objetos de IA "principalmente não aeronaves"; pode criar aeronave estática; só objetos dinâmicos recebem waypoints via `SetDataOnSimObject` [8] | Não usar para aeronaves de linha |

Eventos de congelamento: `FREEZE_LATITUDE_LONGITUDE_SET/TOGGLE`, `FREEZE_ALTITUDE_SET/TOGGLE`, `FREEZE_ATTITUDE_SET/TOGGLE`; a página diz que valem para aeronaves do usuário ou de IA e remete a `AIReleaseControl`; SimVars `IS_*_FREEZE_ON` indicam o estado; **sem parâmetros documentados** [20] (`DOCUMENTADO`, `2020 confirmado`). Relato de fórum de comunidade (AVSIM) diz que variantes `TOGGLE` não acionavam a flag em um caso [45-trecho de busca]; preferir `_SET` e verificar `IS_*_FREEZE_ON`.

`SetDataOnSimObject`: `ObjectID` do objeto; estruturas aceitas incluem `INITPOSITION` e `WAYPOINT`; variáveis não graváveis geram exceção [15]. A página de `SetDataOnSimObject` **não** exemplifica posicionar IA com `INITPOSITION`, mas a página da própria estrutura afirma que ela "pode mover aeronaves de IA ou não-usuário de forma incremental" [16] e que é só de escrita, não serve em requisição [16].

**Só 2024:** a documentação de 2024 declara `SimConnect_AICreateNonATCAircraft` como função legada que "só funciona com aeronaves não modulares" e recomenda `..._EX1` (trecho de busca da árvore `/msfs2024/`) [21] → `só 2024` para `EX1`; **não usar** `EX1` no alvo MSFS 2020. A página `SimConnect_EnumerateSimObjectsAndLiveries` não existe em nenhuma das duas árvores nos caminhos tentados (404) → `versão não verificada`.

**Mecanismo mais apropriado:** NonATC + `AIReleaseControl` + freeze + escrita periódica de `INITPOSITION` (alternativa B: NonATC + lista de waypoints via `SetDataOnSimObject` para deixar o sim voar, mais suave porém sem garantia de seguir a trilha). Ver seção 3.

**Categoria:** `DOCUMENTADO` (funções) / `POSSÍVEL` (o conjunto como pipeline) · **Versão:** `2020 confirmado` · **Evidências:** [2]–[8][15]–[17][20][21].

### R07-Q04 — Movimento

**Resposta direta (proposta de pipeline; técnicas observadas em injetores).**

- **Atualização de posição.** Relato de fórum: após liberar o controle, é preciso atualizar a posição "a cada frame de simulação" senão a aeronave para no ar; houve tremor mesmo com dados de 1 Hz, atribuído a dados ruidosos e a atraso de mensagens [42] (fonte única, comunidade; `EXPERIMENTAL`). Em 2024 um relato associa injetores que perdem a criação de objetos; fora do alvo.
- **Taxa dos dados.** Fontes ADS-B entregam posições a cada ~10–30 s, sem pitch/bank/flaps/trem [40]. Portanto é obrigatório interpolar/extrapolar entre amostras.
- **Técnicas dos injetores públicos.** LiveTraffic (X-Plane, MIT): buffer de atraso (padrão 90 s) para suavizar decolagens/pousos; modelos de voo próprios que movem a aeronave entre pontos e simulam trem, flaps, arremetida/rotação e flare; simula aproximação final, pouso e rolagem quando a cobertura acaba; "limpeza de dados" remove até metade das amostras inconsistentes; entre fontes não sincronizadas, contradições [39][40][38]. Método comprovado em X-Plane, **não** em MSFS (`COMPROVADO` para o método; `versão: simulador diferente`). Para MSFS: FSLTL (injetor via SimConnect; código-fonte do método não lido) [36][46]; AI_Traffic_Msfs2020 (FR24 + ADS-B Exchange, injeta só perto do usuário, remove o que sai da distância, parâmetros padrão de máximos: 20 chegadas, 20 partidas, 20 cruzeiro, 40 estacionadas, separação mínima 10 km; não declara licença nem funções SimConnect; **usa FR24 de forma que não valido nos termos**) [37]; MSFS Live Traffic Utility (adsb.lol + SimConnect; página bloqueada, só trecho de busca) [47]. Sky Dolly (MSFS 2020, MIT) grava e reproduz formações de aeronaves com amostragem fixa ou variável via SimConnect — referência de uso real de SimConnect para reprodução de trilhas, **mas esta consulta não leu como cria/move as aeronaves** [41][42].
- **Proposta de algoritmo (POSSÍVEL, a validar):** manter por aeronave uma fila de amostras `(t_fonte, lat, lon, alt, rumo, vel, on_ground)`; renderizar em `t_render = agora − atraso` (20–40 s, configurável) com interpolação linear em posição e *slerp* do rumo; na falta de nova amostra, extrapolar por cinemática (rumo+velocidade) por até N s e depois marcar "desaparecida"; escrever `INITPOSITION` a 10–20 Hz (taxa a calibrar) para cada objeto; altitude: converter para altitude geométrica; no solo, `OnGround=1` e altitude do terreno do simulador (sem dado externo); mudança de `on_ground` aciona transição suave de ~3–5 s. Pitch/bank derivados de taxa vertical e de curva; sem flaps/trem (limitação visual aceita; o próprio LiveTraffic precisou inventá-los).
- **Sincronização temporal:** usar o tempo de relógio do aplicativo e o `last_contact`/`time_position` da fonte, não o horário simulado do MSFS (o tráfego real vive em UTC real; o simulador pode estar em outro horário/dia — ver R07-Q09/Q07).
- **Solo:** cobertura ADS-B em solo é "muito limitada", pousos terminam com desaparecimento após a rolagem e aeronaves estacionadas quase não aparecem [40]. Proposta: não tentar táxi guiado por dados externos; ao detectar desaparecimento em solo próximo a um aeroporto do simulador, remover ou estacionar (via `ParkedATC`, se houver vaga) conforme preferência do usuário.

**Categoria:** `POSSÍVEL` (pipeline); `EXPERIMENTAL` (relato de frame-a-frame); `COMPROVADO` (método de interpolação no LiveTraffic/X-Plane) · **Versão:** `2020 confirmado` para as chamadas; comportamento real `versão não verificada` · **Evidências:** [16][36]–[42][46][47].

### R07-Q05 — Mapeamento de modelos

**Resposta direta.**

- O argumento `szContainerTitle` é o título do `aircraft.cfg` (ou do seletor de aeronaves no modo desenvolvedor), com exemplos "Boeing 747-8f Asobo", "DA62 Asobo", "VL3 Asobo" [2]. Portanto o aplicativo precisa de uma **tabela local de títulos instalados** — obtida pelo Simulator Content Extractor (R02) — e não de uma função do SimConnect (a enumeração de SimObjects/pinturas não foi encontrada na árvore 2020 [ver Q03]).
- **Associação tipo ICAO + companhia → título:** injetores usam tabelas de regras: FSLTL mapeia código de tipo (e companhia) para um modelo via arquivos de correspondência VMR e traz modelos-base como fallback [36][46]; LiveTraffic/XPMP2 usa `model_typecode.txt` [38]. Forma proposta: `ModelMatchRule {icaoType, airlineIcao?, titleCandidates[], priority}` em arquivo de dados do usuário (não no repositório, para evitar redistribuir conteúdo de terceiros).
- **Fallback (proposta):** cadeia (1) título exato do par tipo+companhia, (2) título do tipo sem companhia, (3) categoria genérica por `category` do provedor/tipo (jato grande, médio, turboélice, pistão, helicóptero) com modelo Asobo padrão, (4) não injetar (e registrar). A falha de criação aparece como `SIMCONNECT_EXCEPTION_CREATE_OBJECT_FAILED` [2][17] — usar para marcar o título como inválido no cache.
- Tipo e matrícula vindos do provedor podem estar errados [40]; a escolha do modelo deve ser tratada como visual, nunca como fato para o ATC.
- Dados de companhia (`ATC AIRLINE`, `ATC ID`) da aeronave injetada vêm da pintura/aircraft.cfg, não do provedor; o ATC deve usar o callsign do provedor guardado no DTO próprio.

**Categoria:** `POSSÍVEL` (mapeamento); `DOCUMENTADO` (campo de título) · **Versão:** `2020 confirmado` (título) · **Evidências:** [2][17][36][38][40][46].

### R07-Q06 — Limites, recursos, limpeza, desaparecidas, duplicadas

- **Limites oficiais:** 1.000 requisições SimConnect simultâneas por conexão (`TOO_MANY_REQUESTS`) [17]; raio máximo 200 km [9]. Não encontrei teto oficial de objetos de IA para MSFS 2020 [1]–[20]. Resposta atribuída à Asobo (trecho de busca, data não confirmada): não há limite fixo de SimObjects, o gargalo é desempenho; 10.000 animais já degradam muito [45] (`versão não verificada`).
- **Relatos de usuários (MSFS 2020, 2022, SU10/SU11):** supostos limites de objetos SimConnect pós-SU10, com cenário/aeroportos sem tráfego, FPS em um dígito, objetos "Unknown" e necessidade de reiniciar; envolvia AIG, FSLTL, GSX; sem número exato nem correção confirmada [44]. **Só 2024:** relatos de CTD ao exceder ~45–60 objetos injetados (SU3 beta) [45].
- **Consumo:** cada aeronave estacionada em portão pode trazer veículos de serviço [44]; custo por objeto é de renderização/IA, não do SimConnect.
- **Proposta de limites padrão (a calibrar com o simulador):** máximo 20 aeronaves injetadas simultâneas, raio de interesse 40–60 NM do usuário (consulta ao provedor ≤ 250 NM [26]), altitude/estado filtráveis, prioridade por proximidade e por situação (aproximação/partida acima de cruzeiro).
- **Desaparecidas/fora da área:** remover após `ttl_sem_dados` (ex.: 60–90 s de sem dados + extrapolação), e imediatamente ao sair do raio + histerese (ex.: 10%); AI_Traffic_Msfs2020 também remove tráfego fora da distância visível [37].
- **Limpeza:** guardar todo `ObjectID` criado (via `RECV_ASSIGNED_OBJECT_ID` [14]); `AIRemoveObject` em desligamento, troca de voo (`FlightLoaded`), perda de conexão e ao desativar a injeção [7][12]. Um objeto órfão de execução anterior (processo caiu) **não pode ser removido por uma nova sessão se o ID não for conhecido**: a documentação diz que o cliente só remove "o que criou"; se o cliente reconectar com outra identidade, comportamento não documentado → exige teste (EXPERIMENTAL). Mitigação: usar tailnumbers com prefixo fixo reconhecível e verificar via `ObjectAdded`/requisição por tipo ao iniciar (`POSSÍVEL`).
- **Identificação duplicada:** chave primária = `icao24` (hex) do provedor, não callsign; fundir duplicatas entre fontes por hex; ignorar registros sem posição recente; tailnumber injetado limitado a 12 caracteres [2] (derivar de matrícula, senão de hex).

**Categoria:** `DOCUMENTADO` (limites SimConnect), `EXPERIMENTAL` (relatos) · **Versão:** `2020 confirmado` (páginas), relatos marcados · **Evidências:** [2][7][9][14][17][37][44][45].

### R07-Q07 — Evitar duplicação com o tráfego nativo

**Resposta direta.** Não há função/SimVar documentada para ler a configuração de tráfego do simulador (nada encontrado em [1]–[20]) → detecção direta `INDISPONÍVEL`. Estratégia em camadas (`POSSÍVEL`):

1. **Modo exclusivo declarado pelo usuário:** `Nativo`, `Somente personalizado`, `Desligado` (e, opcional, `Misto`), conforme master prompt 12. Os guias de FSLTL e do repositório oficial recomendam, ao usar injeção, desligar o tráfego do simulador (Air Traffic Off, Aircraft Traffic type Off, Ground Aircraft Density 0) [36][46] — o aplicativo deve **instruir** o usuário a isso, não alterar.
2. **Observação do nativo:** inscrever `ObjectAdded/Removed` e consultar objetos por tipo; todo objeto cujo `ObjectID` não esteja no conjunto de criados por nós é "nativo/outro" [12][14].
3. **Supressão por correspondência:** não injetar (ou remover) trilha externa cuja posição/callsign/matrícula coincida com objeto nativo observado dentro de tolerância (ex.: 3 NM e 60 s), usando `ATC ID/ATC FLIGHT NUMBER` quando preenchidos [19] (não garantido).
4. **Aviso de coexistência:** se o aplicativo detecta, no modo `Somente personalizado`, mais de N objetos nativos próximos por X minutos, mostrar alerta "tráfego nativo parece ativo".
5. **Outros injetores:** relatos indicam que executar dois injetores ao mesmo tempo gera duplicatas [47-trecho]; detectar objetos com título/tailnumber estranhos ao nosso prefixo e avisar.
6. **Aeronave do usuário:** nunca injetar o hex/callsign igual ao do usuário (voo real homônimo) nem aeronaves a menos de um raio mínimo do usuário.

**Categoria:** `POSSÍVEL` · **Versão:** `2020 confirmado` para as funções; configuração do sim `versão não verificada` · **Evidências:** [12][14][19][36][46][47].

### R07-Q08 — Interação do ATC com o tráfego e separação provedor/ATC

**O que dá para instruir.**
- **Tráfego nativo:** nada documentado permite instruí-lo; apenas objetos criados pelo cliente aceitam `AISetAircraftFlightPlan` (e `SetDataOnSimObject`) e apenas esses são removíveis [5][7]; o ATC nativo do simulador continua independente. Logo, o ATC deste projeto **observa** (posição, rumo, velocidade, identidade quando disponível) e fala em termos de consciência situacional (avisos de tráfego). `INDISPONÍVEL` para comandar.
- **Tráfego injetado:** o aplicativo controla a posição, mas as trilhas são do mundo real e não obedecem a instruções do ATC virtual; instruções (ex.: "mantenha a posição") só seriam possíveis num modo **sintético** (NonATC com waypoints ou Enroute com `.pln`), fora do escopo desta frente. Proposta: o ATC Engine trata trilhas injetadas como tráfego "informativo".
- **Vocabulário de falas para tráfego:** R04.

**Separação (proposta).** Provedor externo e injeção ficam em módulos distintos do ATC (ADR-0012: processo único, barramento em processo): `External Traffic Provider` (somente lê e normaliza) → barramento → `Traffic Monitor` (une nativo + externo em `TrafficPicture`) → consumo pelo `ATC Engine`; `AI Traffic Injector` só consome `TrafficPicture` filtrado e a configuração do modo. O `ATC Engine` conhece apenas `TrafficContact`, jamais provedor/ID de provedor/credenciais; a fonte aparece como atributo de proveniência. Detalhes na seção 4.

**Categoria:** `INDISPONÍVEL` (comandar nativo), `POSSÍVEL` (arquitetura) · **Versão:** `2020 confirmado` (restrição de remoção/plano) · **Evidências:** [5][7].

### R07-Q09 — Tráfego real e ADR-0001

O master prompt (seção 12) autoriza expressamente fontes externas de tráfego. Conciliação (proposta; ADR-0001 e ADR-0002 não são alterados):

1. **Isolamento de tipos:** `ExternalTrafficTrack` (com `source`, `licenseTag`, `fetchedAt`) distinto de `SimTrafficContact`; ambos projetados no `TrafficContact` consumido pelo ATC, com campo `origin ∈ {SIM_NATIVE, EXTERNAL, INJECTED_ECHO}`.
2. **Nada do tráfego externo escreve em dados operacionais:** pistas, taxiways, frequências, vagas, procedimentos continuam só do simulador; dados do provedor sobre origem/destino/pista **não** populam o banco operacional (nem sugerem pista). Se o tráfego real usa pista inexistente no simulador, a aeronave injetada é posicionada por coordenadas; atribuição de pista/vaga não é inferida.
3. **Divergência:** vale o simulador (ex.: aeroporto fechado no sim; terreno/altitude do sim ancoram a injeção). Aeronave externa sem aeroporto correspondente no sim → continua só como aeronave injetada, sem entrar no tráfego de rampa.
4. **Rotulagem na UI/ATC:** "tráfego real (fonte X, não verificada)"; o ATC não usa o dado externo como fato operacional sobre tráfego em procedimentos críticos.
5. **Exclusão do repositório:** nenhum dado de provedor commitado (fixtures sintéticas); atende também às restrições de redistribuição (adsb.fi proíbe revender/ceder dados [26]; OpenSky proíbe redistribuição [23]).

**Categoria:** `POSSÍVEL` (política) · **Evidências:** [23][26]; master prompt seção 12; ADR-0001/0002.

---

## 3. Alternativas comparadas e recomendação

### 3.1 Mecanismo de representação das aeronaves externas

| Critério | A. NonATC + `AIReleaseControl` + freeze + `INITPOSITION` periódico | B. NonATC + waypoints (`SetDataOnSimObject`) | C. `EnrouteATC` + `.pln` | D. `ParkedATC` | E. `AICreateSimulatedObject` |
|---|---|---|---|---|---|
| Complexidade | Média | Média | Alta (gerar `.pln`, pasta de trabalho) | Baixa | Baixa |
| Fidelidade à trilha | Alta (controlamos cada posição) | Média (sim voa, desvios) | Baixa | N/A (parada) | Baixa |
| Suavidade | Depende da taxa e do buffer | Boa (sim integra) | Boa, mas rota do sim | N/A | N/A |
| Custo de CPU/tráfego SimConnect | Mais alto (escrita periódica por objeto) | Baixo | Baixo | Baixo | Baixo |
| Dependências | `AIReleaseControl`, eventos freeze | Waypoints só em objetos dinâmicos [8] | Arquivo `.pln` em disco; ATC do sim | Vaga livre | Objeto não aeronave |
| Riscos | Tremor [42]; objeto "parado no ar" se a escrita falha | Comportamento da IA pode divergir; no solo imprevisível | Ignora a trilha; limiar rejeita táxi/pouso [3] | Falha sem vaga [4] | Uso não recomendado |
| Facilidade p/ Opus 5.5 | Boa (poucas chamadas) | Boa | Média | Boa | Boa |
| **Recomendação** | **Principal** | **Fallback/baixa taxa (EXPERIMENTAL)** | Descartar para trilhas reais | Só para estacionadas | Descartar |

Recomendação (proposta): A como padrão; B somente se testes mostrarem custo ou tremor inaceitáveis em A; D opcional para estacionadas.

### 3.2 Provedor de tráfego

| Critério | adsb.fi | adsb.lol | ADS-B Exchange Community | OpenSky | FR24 API | airplanes.live |
|---|---|---|---|---|---|---|
| Aderência ao uso pessoal/público | Alta (declarado) | Alta (ODbL) | Alta (não comercial, chave própria) | Baixa (licença restrita) | Não verificada | Não verificada |
| Custo | 0 | 0 | US$ 10/mês | 0 (pesquisa) | pago | ? |
| Cota | 1 req/s | 500/dia sem chave; 1.000 com chave | 10.000/mês | 400–4.000/dia | créditos | ? |
| Chave no repositório | Não precisa | Opcional (usuário) | Obrigatória (usuário) | OAuth2 (usuário) | Obrigatória | ? |
| Risco de descontinuidade | Termo permite suspensão [26] | Código da API arquivado [32] | Serviço anterior descontinuado em 2025 [28] | — | — | — |
| Facilidade | Alta (compatível v2) | Alta (mesmo formato v2) | Alta | Média (OAuth2) | Média | ? |
| **Recomendação** | **Primário** | **Fallback** | **Opção paga** | Não usar | Só após ler termos | Só após ler termos |

Os formatos de adsb.fi, adsb.lol e ADS-B Exchange v2 são compatíveis [26][32], o que permite **um adaptador** para três provedores (interface `ITrafficProvider`).

---

## 4. Propostas de contratos e interfaces (PROPOSTA)

Todos os itens abaixo são PROPOSTA. Eventos trafegam no barramento em processo (ADR-0012).

```text
interface ITrafficProvider {          // External Traffic Provider
  string Id;                          // "adsb.fi", "adsb.lol", "adsbx-community"
  TrafficProviderInfo Info;           // termos, atribuição, limites, requiresKey
  Task<TrafficSnapshot> GetAsync(GeoCircle area, CancellationToken ct);
}
```

```json
// ExternalTrafficTrack (DTO) — PROPOSTA
{
  "source": "adsb.fi",
  "fetchedAt": "2026-12-07T12:00:00Z",
  "icao24": "a1b2c3",
  "callsign": "ABC123",
  "registration": "N12345",
  "icaoType": "B738",
  "lat": 0.0, "lon": 0.0,
  "altBaroFt": 0, "altGeomFt": 0,
  "groundSpeedKt": 0, "trackDeg": 0, "verticalRateFpm": 0,
  "onGround": false,
  "positionAgeSec": 0,
  "positionSource": "ADSB|MLAT|OTHER",
  "origin": "EXTERNAL"
}
```

```json
// TrafficContact (consumido pelo ATC Engine; sem dependência de provedor) — PROPOSTA
{ "id": "tc-0001", "origin": "SIM_NATIVE|EXTERNAL|INJECTED_ECHO",
  "callsign": null, "type": null, "lat":0, "lon":0, "altFt":0, "gsKt":0, "trackDeg":0,
  "onGround": false, "confidence": "HIGH|MEDIUM|LOW", "lastSeen": "..." }
```

Eventos: `TrafficSnapshotReceived`, `TrafficProviderFailed{code}`, `InjectedAircraftCreated{icao24,objectId}`, `InjectedAircraftRemoved{icao24,reason}`, `NativeTrafficObserved{objectId,added|removed}`, `TrafficModeChanged`.

Modos (`Configuration Manager`): `TrafficMode ∈ {NATIVE_ONLY, INJECTED_ONLY, MIXED_WITH_DEDUP, OFF}`; parâmetros: `maxInjected`, `radiusNm`, `pollSeconds` (≥ 1 s por termo; padrão 8–10 s), `interpolationDelaySec`, `providerOrder[]`, `modelRulesPath`.

Códigos de erro (PROPOSTA): `TRAFFIC_PROVIDER_RATE_LIMITED` (429), `TRAFFIC_PROVIDER_AUTH`, `TRAFFIC_PROVIDER_UNAVAILABLE`, `TRAFFIC_TERMS_NOT_ACCEPTED`, `INJECT_CREATE_FAILED` (exceção `CREATE_OBJECT_FAILED`), `INJECT_TOO_MANY_REQUESTS`, `INJECT_MODEL_NOT_FOUND`, `INJECT_OUTSIDE_BUBBLE`.

Regras de validação: rejeitar latitude/longitude fora de faixa, velocidades negativas, `positionAgeSec` acima do TTL; saneamento de `callsign` (tamanho, caracteres); tailnumber ≤ 12 caracteres [2]; limitar `radiusNm` a 250 [26] e à cota do provedor; respeitar `Retry-After` em 429 [29]; **nunca** repetir requisição inválida em laço (contam para banimento de IP) [26].

Diagrama do fluxo de injeção (PROPOSTA):

```mermaid
flowchart TD
    CFG[Configuration Manager<br/>modo e limites] --> TM
    PROV[External Traffic Provider<br/>adsb.fi / adsb.lol / ADS-B Exchange<br/>HTTPS, sem scraping] -->|ExternalTrafficTrack| NORM[Normalizacao e validacao<br/>dedup por icao24]
    NORM --> BUF[Buffer de amostras<br/>atraso 20-40 s]
    SB[SimConnect Bridge<br/>ObjectAdded/Removed + dados por tipo] -->|SimTrafficContact| TM[Traffic Monitor<br/>TrafficPicture]
    NORM --> TM
    TM -->|TrafficContact| ATC[ATC Engine<br/>somente consciencia situacional]
    TM --> DEDUP{Coincide com<br/>trafego nativo?}
    DEDUP -- sim --> DROP[Suprimir/remover]
    DEDUP -- nao --> MAP[Mapeamento de modelo<br/>tipo ICAO + companhia -> titulo]
    MAP --> CREATE[AICreateNonATCAircraft<br/>InitPos]
    CREATE --> ASSIGN[RECV_ASSIGNED_OBJECT_ID<br/>guardar ObjectID]
    ASSIGN --> REL[AIReleaseControl + FREEZE_*_SET]
    BUF --> INTERP[Interpolacao/extrapolacao<br/>10-20 Hz]
    REL --> LOOP[SetDataOnSimObject<br/>INITPOSITION por objeto]
    INTERP --> LOOP
    LOOP --> TTL{Sem dados > TTL<br/>ou fora do raio?}
    TTL -- sim --> RM[AIRemoveObject]
    TTL -- nao --> LOOP
    SB -. FlightLoaded / desligar .-> RM
```

---

## 5. Observações sobre os requisitos

- **12 (Modo A):** viável (observação por tipo/raio e eventos). A identificação por companhia/voo/origem/destino é **parcial**: `AI TRAFFIC *` é legado [18]; precisa teste. Reformular: "obter identidade quando o simulador a fornecer; caso contrário marcar indisponível" (coerente com ADR-0001).
- **12 (Modo B):** viável com ressalvas: os dados são do mundo real, defasados, sem atitude, com cobertura de solo pobre [40]. "Consultar aeronaves próximas" = área circular ou caixa, ≤ 250 NM [26].
- **12.1 "Converter dados em objetos compatíveis com o MSFS":** limitado pelos modelos instalados (R02/R05 não envolvidos); exige tabela de correspondência.
- **12.1 "Proteção contra duplicação":** sem leitura direta da configuração do sim; implementar por modo explícito + observação.
- **12 "Provedor separado do ATC":** atendido pelo desenho em 4.
- **Requisito derivado sugerido:** exibir atribuição e termos do provedor ativo na UI; permitir que o usuário aceite explicitamente os termos antes de ativar o Modo B.
- **Requisito derivado sugerido:** desativar injeção automaticamente ao detectar modo multijogador (não confiável).
- **Requisito derivado sugerido:** o usuário informa a própria chave ADS-B Exchange apenas por armazenamento seguro (R08), jamais em arquivo versionado.
- **Impacto em outras frentes:** R01 (campos de SimVars e `ObjectAdded`), R02 (lista de títulos instalados), R08 (chaves), R09 (tipo externo isolado e cache de títulos), R10 (testes com trilhas sintéticas).

---

## 6. Riscos, incertezas e o que não foi verificado

**Páginas que não abriram (não preenchidas de memória):** termos de uso de Flightradar24 (403), site de documentação/preços da API do FR24 (retornaram só o título; a lista de planos vem apenas de trechos de busca), `opensky-network.org/about/terms-of-use` (403), airplanes.live `api-guide`, `api-plans`, `api-docs`, `terms-of-use` (403), blog do FR24 (403), página da FlightAware em PDF (ilegível), `flightsim.to` do MSFS Live Traffic Utility (403), páginas do fórum de suporte (`devsupport.flightsimulator.com`, erro de certificado), `SimConnect_SubscribeToSystemEvent` no caminho `General/` (404; consegui no caminho `Events_And_Data/`), `AI_Objects.htm` da árvore 2020 (404), `Aircraft_AI_Traffic_Variables.htm` (404), `SimConnect_EnumerateSimObjectsAndLiveries` (404 nas duas árvores).

**Leituras do SDK feitas em 2026-11-16 e não reabertas em 2026-12-07:** `AICreateNonATCAircraft`, `AICreateParkedATCAircraft`, `AISetAircraftFlightPlan`, `AIReleaseControl`, `AIRemoveObject`, `RequestDataOnSimObjectType`, `SIMCONNECT_SIMOBJECT_TYPE`, `SubscribeToSystemEvent`, `Miscellaneous_Variables`, `Aircraft_RadioNavigation_Variables`. (Releídas em 2026-12-07: `SetDataOnSimObject`, `INITPOSITION`, `AICreateEnrouteATCAircraft`, `RECV_EVENT_OBJECT_ADDREMOVE`, `Miscellaneous_Events`, `AICreateSimulatedObject`, `RECV_ASSIGNED_OBJECT_ID`, `SIMCONNECT_EXCEPTION`, `RequestDataOnSimObject`, `AIReleaseControl` indireto.) As páginas do SDK não trazem data/versão de edição; mudanças entre Sim Updates ficam **não datadas**.

**Depende de teste no MSFS 2020 em execução:**
- Se `ATC ID`, `ATC AIRLINE`, `ATC FLIGHT NUMBER`, `AI TRAFFIC *` retornam dados úteis para objetos de IA nativos.
- Se a escrita de `INITPOSITION` por objeto a 10–20 Hz é estável e suave; efeito de `AIReleaseControl` + `FREEZE_*_SET` (a página não descreve o estado pós-liberação); comportamento no solo e altitude de terreno.
- Número real de objetos suportados e custo de FPS; efeito de `TOO_MANY_REQUESTS` em cenários de 20+ objetos com requisições periódicas.
- Se objetos órfãos de sessões anteriores podem ser removidos por um cliente novo.
- Visibilidade de tráfego multiplayer e de tráfego "online" do simulador via SimConnect.
- Se existe forma de ler a configuração de tráfego do sim.
- Se `AICreateNonATCAircraft` com título inexistente devolve `CREATE_OBJECT_FAILED` de forma consistente.

**Divergências e fragilidades de fonte:**
- Os limites do adsb.fi vêm de README (não de documento de termos); atribuição e proibição de revenda/aluguel foram lidas ali [26]. Um comparador de concorrente dá os mesmos números [34].
- ADS-B Exchange: preço e cota lidos na página oficial [27]; o texto dos termos do ADS-B Exchange não foi aberto. LiveTraffic (terceiros) afirma que o serviço antigo foi descontinuado em 2025-03-01 [28].
- adsb.lol: o repositório da API consta como arquivado em 2026-11-19 [32]; a API hospedada seguia descrita como ativa em 2026-12-07 [29] — risco de manutenção.
- airplanes.live: informações de preço/termos só por trechos de busca (inclusive "cerca de 484 dias" de idade da página de termos) [33].
- OpenSky: a licença lida é a do conjunto de dados de pesquisa (Zenodo); a política exata para a API REST em 2026 não foi lida (a página de termos retornou 403); a documentação da API lida em [22] não cita restrições, mas isso não revoga a licença [23]. Resultado: veredicto conservador.
- Relatos de fórum sobre atualização por frame, tremor e limites de objetos são fontes únicas ou de usuários; marcar como `EXPERIMENTAL`.
- A frase do R01 sobre "pasta de trabalho" das funções de plano de voo não foi confirmada por mim nas páginas lidas.
- Nenhuma API de tráfego foi chamada; nenhum arquivo de provedor foi baixado.
- A conclusão "sem API para ler configuração de tráfego" é ausência de evidência em páginas lidas, não prova de inexistência.

---

## 7. Fontes

Tipo: oficial = documentação/termos do fornecedor; repositório; comunidade = fórum/terceiros. Datas = data da consulta.

**SDK do MSFS 2020 (árvore `html/`)**
1. SDK Introduction (MSFS 2020) · https://docs.flightsimulator.com/html/Introduction/Introduction.htm · 2026-11-16 · oficial
2. SimConnect_AICreateNonATCAircraft · https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/AI_Object/SimConnect_AICreateNonATCAircraft.htm · 2026-11-16 · oficial
3. SimConnect_AICreateEnrouteATCAircraft · https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/AI_Object/SimConnect_AICreateEnrouteATCAircraft.htm · 2026-11-16 e 2026-12-07 · oficial
4. SimConnect_AICreateParkedATCAircraft · https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/AI_Object/SimConnect_AICreateParkedATCAircraft.htm · 2026-11-16 · oficial
5. SimConnect_AISetAircraftFlightPlan · https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/AI_Object/SimConnect_AISetAircraftFlightPlan.htm · 2026-11-16 · oficial
6. SimConnect_AIReleaseControl · https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/AI_Object/SimConnect_AIReleaseControl.htm · 2026-11-16 · oficial
7. SimConnect_AIRemoveObject · https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/AI_Object/SimConnect_AIRemoveObject.htm · 2026-11-16 · oficial
8. SimConnect_AICreateSimulatedObject · https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/AI_Object/SimConnect_AICreateSimulatedObject.htm · 2026-12-07 · oficial
9. SimConnect_RequestDataOnSimObjectType · https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Events_And_Data/SimConnect_RequestDataOnSimObjectType.htm · 2026-11-16 · oficial
10. SimConnect_RequestDataOnSimObject · https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Events_And_Data/SimConnect_RequestDataOnSimObject.htm · 2026-12-07 · oficial
11. SIMCONNECT_SIMOBJECT_TYPE · https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Structures_And_Enumerations/SIMCONNECT_SIMOBJECT_TYPE.htm · 2026-11-16 · oficial
12. SimConnect_SubscribeToSystemEvent · https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Events_And_Data/SimConnect_SubscribeToSystemEvent.htm · 2026-11-16 · oficial
13. SIMCONNECT_RECV_EVENT_OBJECT_ADDREMOVE · https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Structures_And_Enumerations/SIMCONNECT_RECV_EVENT_OBJECT_ADDREMOVE.htm · 2026-12-07 · oficial
14. SIMCONNECT_RECV_ASSIGNED_OBJECT_ID · https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Structures_And_Enumerations/SIMCONNECT_RECV_ASSIGNED_OBJECT_ID.htm · 2026-12-07 · oficial
15. SimConnect_SetDataOnSimObject · https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Events_And_Data/SimConnect_SetDataOnSimObject.htm · 2026-12-07 · oficial
16. SIMCONNECT_DATA_INITPOSITION · https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Structures_And_Enumerations/SIMCONNECT_DATA_INITPOSITION.htm · 2026-12-07 · oficial
17. SIMCONNECT_EXCEPTION · https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Structures_And_Enumerations/SIMCONNECT_EXCEPTION.htm · 2026-12-07 · oficial
18. Miscellaneous Variables (AI, AI TRAFFIC) · https://docs.flightsimulator.com/html/Programming_Tools/SimVars/Miscellaneous_Variables.htm · 2026-11-16 · oficial
19. Aircraft Radio Navigation Variables (seção ATC) · https://docs.flightsimulator.com/html/Programming_Tools/SimVars/Aircraft_SimVars/Aircraft_RadioNavigation_Variables.htm · 2026-11-16 · oficial
20. Miscellaneous Events (FREEZE_*) · https://docs.flightsimulator.com/html/Programming_Tools/Event_IDs/Miscellaneous_Events.htm · 2026-12-07 · oficial
21. SimConnect_AICreateNonATCAircraft na árvore MSFS 2024 (só trecho de busca; marca `só 2024` para `_EX1`) · https://docs.flightsimulator.com/msfs2024/html/6_Programming_APIs/SimConnect/API_Reference/AI_Object/SimConnect_AICreateNonATCAircraft.htm · 2026-11-16 (busca) · oficial

**Provedores**
22. OpenSky REST API · https://openskynetwork.github.io/opensky-api/rest.html · 2026-12-07 · oficial
23. OpenSky General Terms of Use & Data License Agreement (Zenodo) · https://zenodo.org/records/6325961/files/LICENSE.txt?download=1 · 2026-12-07 · oficial (cópia hospedada em Zenodo)
24. OpenSky terms of use · https://opensky-network.org/about/terms-of-use · 2026-12-07 · **não abriu (403)**
25. Flightradar24: portal da API, termos, blog e FAQ · https://fr24api.flightradar24.com/ ; https://www.flightradar24.com/terms-and-conditions ; https://www.flightradar24.com/blog/b2b/how-to-get-started-with-the-flightradar24-api/ ; https://support.fr24.com/support/solutions/articles/3000128167-what-different-types-of-api-subscriptions-are-available- · 2026-12-07 · oficial · **vazias, 403 ou 404; preços só por trecho de busca**
26. adsb.fi open data README · https://github.com/adsbfi/opendata/blob/main/README.md · 2026-12-07 · oficial (repositório do provedor)
27. ADS-B Exchange Developer Hub / Community API · http://www.adsbexchange.com/community/developer-hub/ (a partir de https://www.adsbexchange.com/api-lite/) · 2026-12-07 · oficial
28. LiveTraffic — configuração do canal ADS-B Exchange · https://twinfan.gitbook.io/livetraffic/setup/installation/ads-b-exchange · 2026-11-16 · comunidade (terceiros)
29. adsb.lol — Free ADS-B API · https://www.adsb.lol/docs/open-data/free-adsb-api · 2026-12-07 · oficial
30. adsb.lol — Historical / licença ODbL · https://www.adsb.lol/docs/open-data/historical · 2026-12-07 · oficial
31. adsb.lol — Privacy and License · https://www.adsb.lol/docs/privacy-license · 2026-12-07 · oficial
32. adsblol/api (repositório) · https://github.com/adsblol/api · 2026-11-16 · repositório
33. airplanes.live (api-guide, api-plans, terms-of-use) · https://airplanes.live/api-guide ; https://airplanes.live/api-plans/ ; https://airplanes.live/terms-of-use/ · 2026-12-07 · oficial · **403; só trechos de busca**
34. FlyItalyADSB, comparação de APIs ADS-B · https://flyitalyadsb.com/en/dati/confronto/ · 2026-12-07 · comunidade/terceiros (concorrente; usada só como pista)
35. FlightAware AeroAPI · https://flightaware.com/commercial/aeroapi/ · 2026-12-07 · oficial

**Injetores e comunidade**
36. FSLTL base (repositório) · https://github.com/FSLiveTrafficLiveries/base · 2026-11-16 · repositório
37. AI_Traffic_Msfs2020 · https://github.com/NerdAtWork24X7/AI_Traffic_Msfs2020 · 2026-11-16 · repositório
38. LiveTraffic (X-Plane) · https://github.com/TwinFan/LiveTraffic · 2026-11-16 · repositório
39. LiveTraffic — documentação (introdução) · https://twinfan.gitbook.io/livetraffic/ · 2026-11-16 · repositório/doc do projeto
40. LiveTraffic — limitações · https://twinfan.gitbook.io/livetraffic/introduction/limitations · 2026-11-16 · repositório/doc do projeto
41. Sky Dolly (MSFS 2020) · https://github.com/till213/SkyDolly · 2026-11-16 · repositório
42. How do I spawn another aircraft… · https://forums.flightsimulator.com/t/how-do-i-spawn-another-aircraft-and-give-it-instructions-to-follow/429070 · 2026-11-16 · comunidade
43. AI Traffic Injector with SimConnect python · https://forums.flightsimulator.com/t/ai-traffic-injector-with-simconnect-python/701524 · 2026-11-16 · comunidade
44. Airports, Traffic, FPS Disappear – SimConnect Object Limit? · https://forums.flightsimulator.com/t/airports-traffic-fps-disappear-simconnect-object-limit/552363 · 2026-11-16 · comunidade (MSFS 2020, SU10/SU11)
45. Fórum de suporte (devsupport): limites de objetos, multiplayer · https://devsupport.flightsimulator.com/t/su3-beta-1-5-3-0-simconnect-injections-exceeding-a-max-number-45-60-causes-2024-ctd/14411 ; https://devsupport.flightsimulator.com/t/increase-allowed-sim-object-limit/5024 ; https://devsupport.flightsimulator.com/t/simconnect-requestdataonsimobjecttype-does-not-return-other-players/7115 ; https://devsupport.flightsimulator.com/t/no-multiplayer-simobject-data-through-simconnect-requestdataonsimobjecttype/17869 · 2026-11-16/2026-12-07 · comunidade · **só trechos de busca (erro de certificado ao abrir)**
46. Resultados de busca sobre FSLTL (fórum oficial do MSFS, AVSIM, guias) · https://forums.flightsimulator.com/t/fsltl-fs-live-traffic-liveries-is-live/546014 · 2026-11-16 e 2026-12-07 · comunidade
47. MSFS Live Traffic Utility (flightsim.to) · https://flightsim.to/addon/108033/msfs-live-traffic-utility · 2026-11-16 · comunidade · **403; só trecho de busca**
48. Relatório R01 (contexto repassado pelo arquiteto-chefe: notas do SDK 0.20.1 sobre pasta de trabalho; `AI TRAFFIC *` legado) · não relido por esta frente · interno
