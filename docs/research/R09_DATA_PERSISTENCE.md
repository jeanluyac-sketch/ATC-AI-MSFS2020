# R09 — Dados e persistência

Frente R09 · Sonnet 5.5 · consultas em 2026-11-16 (primeira passada) e 2026-12-07 (segunda passada; cada fonte da seção 7 traz a sua data) · estado: **completo, com lacunas declaradas** (seção 6): o texto do contrato de licença do **jogo** MSFS 2020 não foi obtido; alternativas embarcadas além de SQLite, DuckDB, LiteDB e SpatiaLite foram só mencionadas; tamanho e tempo da base mundial são **estimativas, não medições**.

Premissas herdadas (não refeitas aqui): ADR-0001 e ADR-0002; ADR-0007 (extração por SimConnect Facilities com o simulador aberto, arquivos só para metadados, sem BGL, proveniência inferida com confiança `USER_CONFIRMED/HIGH/MEDIUM/LOW/UNKNOWN`, impressão digital da instalação); ADR-0011 (proposta: dado de cenário × regra operacional do aplicativo); ADR-0012 (processo único); ADR-0014 (C# em .NET 10 LTS). Nomes de campos de Facilities vêm de `docs/research/R01_SIMCONNECT_SDK.md` (Q07), que prevalece sobre qualquer nome aqui; a calibração de coordenadas vem de `docs/research/R03_AIRPORT_TAXI.md`. Versão do simulador: todo o esquema se aplica ao **MSFS 2020**; campos "só 2024" não viram coluna operacional.

## 1. Resumo executivo

1. **SQLite é a escolha recomendada** para os três tipos de dado; nenhuma alternativa avaliada oferece vantagem que compense o custo neste uso (banco de arquivo único, leitura intensa, um escritor, dezenas de milhares de aeroportos). Categoria: DOCUMENTADO (recursos do SQLite) + POSSÍVEL (adequação ao volume, a medir). Confiança: alta. [1][2][3][4][16][17][18]
2. **Acesso a partir de .NET: `Microsoft.Data.Sqlite` (ADO.NET) direto, com SQL escrito à mão; sem EF Core.** O provedor traz o SQLite empacotado com FTS5, JSON1 e R*Tree. Os métodos assíncronos do provedor rodam de forma síncrona. O EF Core para SQLite refaz tabelas em várias migrações e usa uma tabela de bloqueio que pode ficar abandonada. DOCUMENTADO. Confiança: alta. [6][7][8][9][28]
3. **Quatro arquivos físicos, quatro papéis, sem chave estrangeira entre arquivos:** `sim_ops.db` (só dado do simulador), `ext_optional.db` (cartas e tráfego externos, desativável), `user_data.db` (preferências, IA, áudio, regras de perfil regional da ADR-0011, histórico permanente) e `session_runtime.db` (temporário por voo). O banco operacional **nunca é aberto para escrita por outro módulo que não o extrator**, e nenhuma consulta do aplicativo faz `ATTACH` entre eles. PROPOSTA. Confiança: média-alta.
4. **O banco operacional é derivado e reconstruível:** schema novo = reextração, **sem migração**; migração por scripts versionados (`PRAGMA user_version`) só nos arquivos de dados do usuário. A reconstrução total grava em arquivo de preparação e troca por renomeação atômica depois de validar; a atualização incremental compara um hash por aeroporto. PROPOSTA. Confiança: média (sem medição).
5. **"Ausente" tem vocabulário fechado e vive na própria linha:** `PRESENT`, `ABSENT_IN_SIM`, `NOT_EXTRACTABLE`, `INCOMPLETE`, `NOT_YET_EXTRACTED`. Todo `NULL` operacional exige entrada correspondente na coluna `gaps` da linha; uma consulta de validação rejeita `NULL` sem justificativa. Campos que a API 2020 não expõe (por exemplo `TRANSITION_ALTITUDE`, `AIRLINE`, só no 2024) não têm coluna operacional; ficam como lacuna `NOT_EXTRACTABLE` de execução. PROPOSTA. Confiança: alta quanto ao desenho.
6. **Proveniência em todas as tabelas operacionais** por um bloco comum de colunas (`run_id`, `sim_build`, `data_source`, `facility_type`, `prov_package`, `prov_file`, `prov_confidence`, `third_party_navdata`, `gaps`). `prov_file` é **sempre nulo** com extração por SimConnect, porque o SimConnect não informa arquivo nem pacote (R02/ADR-0007): isso é lacuna declarada, não defeito. PROPOSTA; consistente com R02 e ADR-0007.
7. **Consultas espaciais:** o SimConnect 2020 não expõe espaço aéreo (R01-Q08, INDISPONÍVEL), então não há "ponto em polígono" de setores; o necessário é "mais próximos" e caixa envolvente, que o R*Tree atende (coordenadas em ponto flutuante de 32 bits: resolução da ordem de 1 a 2 m em graus de longitude altos, aproximação calculada aqui, a confirmar). Aeroportos (~40.000) cabem em um cache em memória. SpatiaLite não é necessário. DOCUMENTADO (R*Tree) / POSSÍVEL (uso). Confiança: média-alta. [2][18]
8. **Licença:** o texto do contrato do jogo MSFS 2020 **não foi localizado** (INDISPONÍVEL nesta consulta). O EULA do SDK, que foi lido, restringe o conteúdo de exemplo a uso interno e não tem cláusula sobre armazenar ou extrair dados do jogo. Postura recomendada até o proprietário ler o termo mostrado na instalação: banco **só local, nunca no repositório, nunca redistribuído**. Confiança: baixa quanto ao que o contrato do jogo diz; alta quanto à regra de não versionar. [22][23]
9. **Versão do SQLite importa:** a página de WAL registra um bug raro de corrupção (reinício do WAL) presente da 3.7.0 à 3.51.2 e corrigido na 3.51.3. Proposta: verificar `sqlite_version()` na abertura e recusar versões abaixo da 3.51.3. A versão mais recente do SQLite lida foi 3.54.1 (2026-10-16). DOCUMENTADO. Confiança: alta. [1][5]
10. **Esquemas públicos de referência** (Little Navmap/atools) ensinam: esquemas separados por domínio, tabelas de metadados de arquivos e áreas de cenário, unidades fixas e documentadas, frequências inteiras, booleanos não nulos, chaves estrangeiras desligadas durante a carga. Eles leem BGL (fora do ADR-0007) e são GPL-3.0: servem de estudo de desenho, não de cópia. COMPROVADO (como desenho). Confiança: média. [19][20][21]

## 2. Respostas às perguntas

### R09-Q01 — SQLite × alternativas embarcadas; acesso a partir de .NET

**Resposta direta.** Recomendação: **SQLite** + **`Microsoft.Data.Sqlite`**. Comparação detalhada na seção 3.1.

Fatos lidos:
- SQLite: arquivo único, código em domínio público, sem licença necessária [24]; limites muito acima do uso (arquivo de até cerca de 17,5 TB com páginas de 4096 bytes; até 10 bancos anexados por padrão, máximo 125; 32766 parâmetros por consulta desde a 3.32.0) [4]. Modo WAL: leitores não bloqueiam escritor e vice-versa, **um escritor por vez**, só no mesmo computador, arquivos auxiliares `-wal` e `-shm`, leitura 1% a 2% mais lenta em carga só de leitura, e cuidado com leitores sobrepostos que impedem checkpoint e fazem o WAL crescer sem limite [1].
- `Microsoft.Data.Sqlite`: provedor ADO.NET leve, base do provedor SQLite do EF Core [6]; a versão estável listada na página do NuGet em 2026-11-16 era 11.0.0 (atualizada em 10/11/2026), com alvo `net10.0` e dependência de `SQLitePCLRaw.bundle_e_sqlite3` 3.0.5 [8]; o pacote padrão inclui as extensões FTS4, FTS5, JSON1 e R*Tree [28]. Métodos assíncronos executam de forma síncrona; a documentação manda evitá-los e usar WAL [7]. Inserção em massa: transação única e comando parametrizado reaproveitado [10]. Palavras-chave de conexão úteis: `Mode=ReadOnly`, `Foreign Keys=True`, `Pooling` (padrão verdadeiro desde a 6.0), `Default Timeout`; `Cache=Shared` não é recomendado junto com WAL [11].
- Dapper: mapeador simples de objetos sobre ADO.NET, funciona com SQLite; a página não mostrou versão nem tipo de licença [12]. Opcional.
- EF Core com SQLite: sem esquemas, sequências e tokens de concorrência gerados pelo banco; `DateTimeOffset`, `TimeSpan`, `ulong` com operações avaliadas no cliente; várias operações de migração exigem reconstrução de tabela [9].
- DuckDB: leitura e escrita em um único processo com várias threads; vários processos só em modo somente leitura; escrita multiprocesso exige o protocolo cliente-servidor ou outro formato [16]. Orientado a análise, não a consultas pontuais de um ATC.
- LiteDB: banco embarcado orientado a documentos ("tipo MongoDB"), MIT, escritores com bloqueio por coleção [17]. Sem R*Tree nem SQL relacional; a PROPOSTA de esquema (chaves, `CHECK`, `foreign_key_check`) não se aplica.
- SpatiaLite: extensão espacial do SQLite, versão 5.1.0 de 2023-08-04, tri-licença MPL 1.1 / GPL 2+ / LGPL 2.1+ [18]. Só se justifica com polígonos, que o SimConnect 2020 não fornece.

**Categoria:** DOCUMENTADO (recursos e limites) · POSSÍVEL (adequação ao volume final) · **Versão do simulador:** independe · **Evidências:** [1][4][6][7][8][9][10][11][12][16][17][18][24][28].

### R09-Q02 — Consultas espaciais

**Resposta direta.** Três regimes, por tamanho do conjunto:
1. **Aeroportos (~40.000 segundo R01-Q07) e frequências por aeroporto:** cache em memória na abertura (lista de `airport_id`, latitude, longitude, ICAO); "aeroporto mais próximo" por varredura linear com pré-filtro por caixa envolvente. É a solução mais simples (PROPOSTA; a latência exata não foi medida).
2. **Auxílios e pontos de navegação (VOR, NDB, WAYPOINT; contagem total não medida):** índice R*Tree (`nav_rtree`) com busca por caixa e refinamento por distância exata. Uso do R*Tree: requer tabela virtual `rtree` (ou `rtree_i32`), de 1 a 5 dimensões, coordenadas em **32 bits de ponto flutuante** (limites arredondados para fora: consulta nunca perde itens, pode devolver extras), colunas auxiliares com prefixo `+` desde a 3.24.0, e não se atualiza o índice enquanto uma consulta sobre ele roda (`SQLITE_LOCKED`) [2]. O pacote do provedor inclui R*Tree [28]. Cuidado com o antimeridiano (±180°): dividir a caixa em duas consultas. A resolução de 32 bits em graus (da ordem de 1,5e-5° perto de 180° de longitude, cerca de 1,7 m no equador) é cálculo desta frente, não afirmação da fonte.
3. **Geometria local do aeroporto (grafo de táxi, até 4000 pontos por aeroporto segundo R01):** carregada em memória por aeroporto ativo (R03); nenhuma consulta espacial em SQL.

**Ponto em polígono:** não há dado de setor ou fronteira no SimConnect 2020 (R01-Q08: INDISPONÍVEL; alternativa in-sim POSSÍVEL, EXPERIMENTAL via banco interno, ambas fora do ADR-0007). Portanto não há tabela de polígonos de espaço aéreo no esquema operacional. Se um dia houver, o caminho é `rtree` com coluna auxiliar para a geometria + teste exato no aplicativo (padrão descrito pela documentação do R*Tree [2]) ou SpatiaLite [18]; não recomendado agora. Regras de jurisdição do R04 usam distância/altitude/fase.

**Categoria:** DOCUMENTADO (R*Tree) · POSSÍVEL (desenho) · **Versão:** independe (SQLite ≥ 3.24 para colunas auxiliares) · **Evidências:** [2][18][28], R01-Q07/Q08.

### R09-Q03 — Esquema proposto (dados derivados do simulador)

Resposta completa na seção 4 (DDL e diagrama). Resumo do desenho:
- **Instantâneo corrente + histórico de execuções.** As tabelas de dados guardam a versão atual; o histórico fica em `extraction_run` e `airport_change`.
- **Chave natural do aeroporto = (`icao`, `region`)** (campos `ICAO`/`REGION` do AIRPORT, R01), com chave substituta inteira `airport_id`. Duplicatas de (ICAO, região) são contadas e rejeitadas na validação (sinal do bug de lista em R02).
- **Filhos por aeroporto** identificados por (`airport_id`, índice na ordem recebida): pistas, inícios, frequências, helipontos, pontos de táxi, estacionamentos, caminhos, nomes, jetways. Índices de táxi vão de 0 a 3999 nas definições da API (R01).
- **Unidades da API no nome da coluna** (`_m`, `_ft`, `_hz`, `_lb`, `_deg`), como R01 documentou; frequências de `FREQUENCY` em **Hz inteiro** (R01), sem converter para MHz em ponto flutuante.
- **Procedimentos em três tabelas genéricas** (`procedure`, `procedure_transition`, `procedure_leg`) cobrindo APPROACH, DEPARTURE, ARRIVAL e seus tipos de perna; dependem da confirmação de R01 sobre os campos exatos de cada perna.
- **Calibração de táxi (R03):** `taxi_point` guarda `BIAS_X/BIAS_Z` **brutos**; a latitude/longitude derivada fica em tabela própria `taxi_geo` (dado derivado, com `calibration_id` e proveniência da calibração), nunca sobrescrevendo o bruto.
- **Navegação:** `navaid` (VOR e NDB), `waypoint`, `route_segment` (ROUTE) — populadas só se o SimConnect as devolver; aerovias dependem de teste (R01/R02 marcam como possivelmente indisponíveis).

**Categoria:** PROPOSTA (esquema) sobre campos DOCUMENTADOS (R01) · **Versão:** 2020 confirmado para os campos usados.

### R09-Q04 — Representar "ausente", "não extraível" e "incompleto"

**Resposta direta.** Vocabulário fechado, comum a todas as camadas (também usado no relatório de extração de R02):

| Estado | Significado | Exemplo |
|---|---|---|
| `PRESENT` | o simulador devolveu o valor | frequência de torre com valor |
| `ABSENT_IN_SIM` | o simulador foi consultado e informa que não existe (contagem `N_*` igual a 0, texto vazio, identificador vazio) | aeroporto sem frequência de ATIS |
| `NOT_EXTRACTABLE` | não foi possível obter: a API 2020 não expõe o campo, a requisição falhou, o conteúdo é protegido | `TRANSITION_ALTITUDE` (só 2024, R01) |
| `INCOMPLETE` | obtido em parte: número de linhas menor que o `N_*` esperado, tempo esgotado, lista truncada | 3 de 5 pistas recebidas |
| `NOT_YET_EXTRACTED` | ainda não pedido (aeroporto fora do escopo de uma extração parcial) | execução parcial por região |

Regras (PROPOSTA):
1. **`NULL` sozinho nunca significa "ausente".** Todo campo operacional `NULL` precisa constar na coluna `gaps` da própria linha (objeto JSON `{"campo":"ESTADO"}`); a validação final rejeita `NULL` sem entrada. Valor `0` ou texto vazio **não** é convertido em `NULL` por conveniência: o extrator normaliza texto vazio da API para `NULL` **e** registra `ABSENT_IN_SIM`.
2. **Nível de seção:** `airport_section_status(airport_id, section, state, expected_count, actual_count, reason)` compara a contagem `N_RUNWAYS`, `N_FREQUENCIES`, `N_TAXI_POINTS` etc. do AIRPORT (R01) com as linhas gravadas: diferença gera `INCOMPLETE`; `N_* = 0` gera `ABSENT_IN_SIM`.
3. **Nível de execução:** `data_gap(run_id, scope, field, state, reason)` para lacunas globais (por exemplo, "campo de altitude de transição não existe na API 2020", `prov_file` nunca disponível).
4. **Nunca preencher por fonte externa e nunca por valor padrão inventado.** Consumidores (ATC Engine, Taxiway Graph Engine) recebem o estado junto do valor e tratam `NOT_EXTRACTABLE`/`INCOMPLETE` como "não determinável com segurança" (CLAUDE.md).

**Categoria:** PROPOSTA · **Versão:** 2020.

### R09-Q05 — Separação física e lógica; regras anti-contaminação

**Regra explícita de isolamento (PROPOSTA; texto normativo para o ADR de dados):**

> **R-ISO-1 — Três domínios, quatro arquivos.** (a) *Banco operacional do simulador*: `sim_ops.db`, com apenas dados lidos do simulador (SimConnect Facilities) e metadados de pacotes lidos de `Content.xml`/`manifest.json`/`layout.json`. (b) *Dados externos opcionais*: `ext_optional.db`, com metadados de cartas (ADR-0002/R11) e cache de tráfego externo (R07). (c) *Dados do usuário e da sessão*: `user_data.db` (permanente) e `session_runtime.db` (temporário por voo). Regras de ADR-0011 (perfis regionais) ficam em `user_data.db`.
> **R-ISO-2 — Escritor único.** Só o Simulator Content Extractor escreve em `sim_ops.db`. Os demais módulos o abrem com `Mode=ReadOnly`. Só o Optional Charts Manager e o External Traffic Provider escrevem em `ext_optional.db`; só o Configuration Manager e o Flight Session Manager escrevem nos arquivos de usuário e sessão.
> **R-ISO-3 — Sem chave estrangeira nem `ATTACH` entre arquivos.** Referências de sessão ao simulador são **cópias por valor** (ICAO, região, `run_id`, identificador da pista) gravadas no momento do uso; nunca por `FOREIGN KEY`. Nenhuma consulta de produção usa `ATTACH` (o limite padrão é 10 bancos anexados e é reduzível em tempo de execução por `sqlite3_limit` [4]; reduzir para 0 no provedor seria uma opção, não verificada com `Microsoft.Data.Sqlite`).
> **R-ISO-4 — Tipos e APIs separados.** `ISimulatorDatabase` (somente leitura, devolve valor + estado de ausência), `IExternalChartsStore`, `IUserStore`, `ISessionStore`. Nenhum tipo de domínio operacional tem propriedade preenchível por `ext_optional.db`; a interface `ISimulatorDatabase` não possui método de escrita fora do extrator.
> **R-ISO-5 — Restrições no próprio esquema.** `data_source` do banco operacional tem `CHECK` limitado a `SIMCONNECT_FACILITIES` e `SIM_PACKAGE_METADATA`; o extrator recusa gravar qualquer linha com outra origem. Cada arquivo carrega `PRAGMA application_id` próprio e `db_meta.kind` (`SIM_OPS`, `EXT_OPTIONAL`, `USER`, `SESSION`); o aplicativo recusa abrir um arquivo no papel errado.
> **R-ISO-6 — Divergência.** Dado externo divergente do operacional jamais altera o operacional; a interface exibe o externo com rótulo de fonte, ciclo/data e "externo ao cenário" (master prompt 6.4).
> **R-ISO-7 — Desativação.** Com `ext_optional.db` ausente, apagado ou desativado nas preferências, nenhum módulo operacional falha.
> **R-ISO-8 — Confirmações do usuário.** A confirmação manual de proveniência (R02-Q10) mora em `user_data.db`; a reextração a lê e grava `USER_CONFIRMED` apenas no rótulo `prov_confidence` do operacional, nunca no dado.
> **R-ISO-9 — Regra operacional do aplicativo ≠ dado de cenário (ADR-0011, proposta).** Tabelas `rule_profile` e `rule_param` em `user_data.db`, com coluna `origin = 'APP_RULE'`; nunca em `sim_ops.db`. O ATC Engine as lê por interface distinta e a interface as rotula como regra do aplicativo.

**Alternativas ponderadas:** um arquivo com esquemas separados é impossível no SQLite (o conceito de "schema" é o do `ATTACH`); um único arquivo com prefixos de tabela falha na separação física e impede apagar ou recriar um domínio sem tocar nos outros; vários arquivos permitem reconstruir o operacional por troca atômica, apagar o externo e expurgar a sessão de modo independente. Os quatro arquivos são a escolha recomendada. Transações entre arquivos anexados seriam atômicas por arquivo, mas não no conjunto, segundo a página de WAL [1], outro motivo para não depender delas.

**Categoria:** PROPOSTA (sustentada por DOCUMENTADO [1][4][11]) · **Versão:** independe.

### R09-Q06 — Histórico, integridade, banco desatualizado, reconstrução × incremental

**Histórico de extrações.** `extraction_run` (versão/build do simulador e do SimConnect, início/fim, modo, estado `Completed|CompletedWithGaps|Failed|Cancelled`, contagens de controle) mais `airport_change(run_id, airport_id, icao, change_kind, old_hash, new_hash)`. Na reconstrução total, as duas tabelas são **copiadas** para o arquivo novo (o histórico atravessa a troca).

**Integridade (PROPOSTA com base em [3]):**
- Em toda abertura: `PRAGMA quick_check` (O(N), pula UNIQUE e a coerência índice×tabela) — avaliar o tempo no banco real; se for lento, rodar em segundo plano ou só após o fim da extração.
- Ao fim de cada extração e sob demanda: `PRAGMA integrity_check` (O(N log N); não verifica chaves estrangeiras) e `PRAGMA foreign_key_check` (uma linha por violação).
- Validações lógicas do extrator: contagem de controle de aeroportos (ordem de 40.000, R02), duplicatas (ICAO, região), `N_*` × linhas (seção `airport_section_status`), `NULL` sem lacuna, `data_source` fora do `CHECK`.
- **Selo:** hash SHA-256 do arquivo gravado em um manifesto lateral (`sim_ops.manifest.json`, fora do banco) com versão do esquema e `run_id`; divergência = banco "suspeito". É proteção contra troca/corrupção silenciosa que o SQLite não detecta sozinho (PROPOSTA).

**Detecção de banco desatualizado.** Ao iniciar (e a cada reinício do simulador) o aplicativo calcula a impressão digital atual da instalação (R02: `Content.xml`, lista de pacotes, `manifest.json`/`layout.json`, build do simulador) e compara com `install_fingerprint` da última execução bem-sucedida; resultado `Fresh | PossiblyStale | StaleBySimUpdate` com a lista de pacotes que mudaram (interface `IsDatabaseStale` de R02). A mudança de build do simulador marca o banco como possivelmente desatualizado automaticamente (requisito derivado de R02).

**Reconstrução total × incremental (PROPOSTA; não medido):**
| Critério | Reconstrução total | Incremental por hash de aeroporto |
|---|---|---|
| Quando | primeira vez, mudança de esquema, atualização de simulador, banco suspeito | pacote de cenário instalado/removido, poucos aeroportos afetados |
| Como | grava `sim_ops.building.db` (WAL desligado ou `journal_mode` reduzido e `synchronous=OFF` são opções; **não** medidas), valida, checkpoint, troca por renomeação atômica mantendo `.prev` | para cada ICAO afetado ou amostra: pede de novo, calcula hash do conteúdo normalizado, atualiza só o que mudou, registra em `airport_change` |
| Risco | tempo (mundial) | o SimConnect não avisa remoções de aeroporto (R01-Q07: "remoções não são avisadas"); a lista de ICAOs precisa ser relida e comparada |
| Falha no meio | descarta o arquivo de preparação; o banco anterior segue válido | transações pequenas por aeroporto; marcador `run` em andamento; retomável |
- Nota prática: com `Pooling` ativo, conexões em pool mantêm o arquivo aberto; antes da troca por renomeação limpar o pool e fechar o leitor (API `SqliteConnection.ClearAllPools()`: **não verificada nesta consulta**) [11].
- **Backup:** `VACUUM INTO 'arquivo'` gera cópia transacional e compacta; o destino não pode existir; a conexão não pode ter transação aberta; uma queda de energia durante o comando pode deixar a cópia corrompida [25]. A versão que introduziu a cláusula `INTO` não consta da página lida (conhecimento não verificado nesta consulta: 3.27, de 2019).

**Categoria:** DOCUMENTADO (pragmas, VACUUM INTO, WAL) · PROPOSTA (procedimento) · **Versão:** independe · **Evidências:** [1][3][25], R01-Q07, R02 seções 4 e 5.

### R09-Q07 — Migrações de esquema

**Resposta direta.** Duas políticas, por arquivo:
- `sim_ops.db` e `ext_optional.db`: **sem migração**; `PRAGMA user_version` diferente do esperado = reconstruir (reextrair/recarregar). O dado é derivado e reproduzível.
- `user_data.db` e `session_runtime.db`: **runner mínimo próprio** com scripts SQL embutidos e numerados (`0001_*.sql`, ...), executado em transação, que avança `PRAGMA user_version` (campo de 32 bits do cabeçalho, uso livre do aplicativo [3]); `application_id` identifica o papel do arquivo [3]. Antes de migrar: backup por `VACUUM INTO`. Recusar abrir arquivo com `user_version` maior que o do aplicativo (proteção contra regressão). Mudanças que o SQLite não faz sozinho (alterar tipo, adicionar PRIMARY KEY/UNIQUE) seguem o procedimento de 12 passos da própria documentação (criar tabela nova, copiar, remover a antiga, renomear, recriar índices, `foreign_key_check`) [26]. `ADD COLUMN` e `DROP COLUMN` têm restrições (por exemplo, não se remove coluna indexada ou usada em chave estrangeira) [26]. `ALTER COLUMN ... SET/DROP NOT NULL` só entrou na 3.53.0 (2026-04-09) [26]: não depender dele sem fixar a versão.

Comparação na seção 3.2. EF Core Migrations ficam descartadas por: reconstrução de tabela em várias operações, scripts idempotentes não suportados no SQLite, tabela `__EFMigrationsLock` que pode ficar abandonada se o processo morrer durante a migração (bloqueando as seguintes) [9][15].

**Pendência de verificação:** se `PRAGMA user_version` é revertido junto da transação em caso de falha (esperado, não confirmado nesta consulta); testar no protótipo.

**Categoria:** DOCUMENTADO (pragmas, ALTER TABLE, limites do EF) · PROPOSTA (runner) · **Versão:** independe.

### R09-Q08 — Dados de sessão: voos, estados, comunicações, erros; retenção

**Resposta direta.** Dois arquivos e uma regra de promoção.
- **Permanente (`user_data.db`):** preferências, configurações de IA (provedor, modelo, orçamento, **sem chaves**: armazenamento seguro é assunto de R08-Q06), configurações de áudio, perfis de regra regional (ADR-0011), confirmações de proveniência, resumo de voos e sessões, auditoria de decisões e de permissões da IA (R10-Q11).
- **Temporário por voo (`session_runtime.db`):** estados operacionais (fase do voo, estação ativa, autorizações em vigor, readbacks pendentes), instantâneos de estado em baixa frequência, histórico de comunicações (transcrição do piloto, resposta estruturada, texto transmitido, validação), erros da sessão, tráfego observado. WAL ligado; **uma escrita por evento**, em lote. Criado ao iniciar o voo; no encerramento um **resumo** é promovido a `user_data.db` e o restante é expurgado conforme retenção.
- **Retenção (valores iniciais PROPOSTOS, a decidir pelo proprietário):** estados e instantâneos: até o fim do voo + 7 dias para diagnóstico; comunicações (texto): 30 dias; erros: 90 dias; auditoria de decisões/permissões: 1 ano; **gravações de voz: não armazenadas por padrão** (somente transcrição); a opção de guardar áudio, se existir, fica desligada e fora do repositório (CLAUDE.md). Expurgo por `DELETE` + `PRAGMA wal_checkpoint(TRUNCATE)` e `VACUUM` ocasional.
- **Privacidade:** nada de caminhos absolutos com nome de usuário, e-mail ou chaves nos registros; logs privados nunca vão ao repositório (CLAUDE.md).

**Categoria:** PROPOSTA · **Evidências:** master prompt seção 15; [1][3] para checkpoint e pragmas.

### R09-Q09 — Tamanho, tempo e concorrência (base mundial)

**Tamanho (ESTIMATIVA; não medida).** Insumos documentados: ~40.000 aeroportos (R01/R02), até 4000 pontos de táxi por aeroporto (R01). Insumos **assumidos**: contagem média por aeroporto de pistas, frequências, pontos e caminhos de táxi, estacionamentos (desconhecida; a maioria dos aeroportos é pequena). Com 3 a 6 milhões de linhas e 100 a 200 bytes por linha incluindo índices, a ordem de grandeza seria de **algumas centenas de MB a cerca de 1 GB**. O limite do SQLite (dezenas de TB) é irrelevante [4]. A estimativa só vale para planejamento de disco; medir no protótipo da Fase 1/2 (Q-14).

**Tempo (NÃO medido).** Depende do tempo de resposta do SimConnect por `RequestFacilityData` e da taxa suportada (R01-Q10). Para ~40.000 requisições, a duração total é a taxa por aeroporto × 40.000; sem medição não há número honesto. Mitigações da proposta: execução em segundo plano retomável por aeroporto, prioridade para aeroportos de uso real, progresso visível, extração mundial opcional.

**Concorrência extrator × aplicativo.** Pela ADR-0012 tudo roda em um processo, mas o modelo de arquivo é o mesmo. WAL: leitores não bloqueiam o escritor e veem um instantâneo consistente; só um escritor [1]. Regras: (1) reconstrução total em arquivo separado, sem concorrência; (2) incremental com transações pequenas por aeroporto e `busy_timeout`; (3) o ATC não mantém transação de leitura aberta (impede checkpoint e faz o WAL crescer [1]); lê por consulta curta ou do cache em memória do aeroporto ativo; (4) a página de WAL recomenda transações menores e diz que, desde a 3.11.0, transações grandes são tão eficientes quanto no modo de journal de reversão [1], então o tamanho do lote não é crítico; (5) inserção em massa com comando parametrizado reaproveitado dentro de transação [10]; (6) `PRAGMA optimize` após a carga [3].

**Categoria:** DOCUMENTADO (WAL, limites) · POSSÍVEL (volume e tempo; EXPERIMENTAL até medir) · **Evidências:** [1][3][4][10].

### R09-Q10 — Licença para armazenar dados derivados; o que nunca vai ao repositório

**O que foi lido.**
- **EULA do SDK do MSFS** (documentação oficial, árvore 2020 e 2024): o conteúdo de exemplo só pode ser usado "internamente" e para desenvolver add-ons; é proibida a redistribuição, exibição ou execução externa dele; é proibido contornar limitações técnicas e fazer engenharia reversa do software; não há cláusula que trate explicitamente de armazenar ou extrair dados do jogo; a cláusula de uso de "IA ou aprendizado de máquina" aparece num contexto de competição e merece leitura jurídica [22]. Esse EULA rege o **SDK**, não necessariamente o jogo.
- **Contrato do jogo MSFS 2020 (Termos de Licença de Software da Microsoft):** **não foi localizado** nesta consulta. Buscas devolveram apenas páginas de loja, o EULA do SDK e termos de terceiros; a página da loja redirecionada devolveu 404 [23]. Estado: **INDISPONÍVEL como evidência**. Nenhuma conclusão sobre "dados derivados" do jogo é afirmada.
- SQLite é domínio público; sem restrição de uso, inclusive comercial [24].

**Postura recomendada (PROPOSTA, conservadora, até leitura do termo pelo proprietário):**
1. Banco extraído = **cópia local derivada de conteúdo licenciado** (Microsoft/Asobo, parceiros e addons de terceiros, inclusive pacotes de Marketplace e navdata por assinatura). Uso pessoal local, no computador do proprietário.
2. Proibido no repositório (CLAUDE.md já proíbe "dados extraídos da instalação do MSFS", "arquivos de addons", "bases de terceiros"): `*.db`, `*.sqlite*`, `*.db-wal`, `*.db-shm`, manifestos de extração, relatórios de lacunas com nomes de pacotes de terceiros e qualquer caminho local. Recomenda-se ao arquiteto-chefe incluir esses padrões em `.gitignore` (esta frente não editou nenhum arquivo além do relatório).
3. Exemplos de teste: apenas sintéticos, em `tests/fixtures/`, criados à mão ou por gerador próprio.
4. Metadados de pacotes lidos de `manifest.json`/`layout.json`/`Content.xml` ficam só no banco local; não publicar listas de pacotes de terceiros.
5. Dados externos (cartas, tráfego): só conforme o veredito de R11/R07 por fonte; o esquema guarda apenas o que as condições permitirem (por exemplo, link e metadados, não a imagem), e `ext_optional.db` pode ser apagado inteiro a qualquer momento (R-ISO-7).
6. Esquemas de terceiros (por exemplo atools, GPL-3.0 [19][21]): estudar o desenho; **não copiar** código nem arquivos SQL para um repositório cuja licença o proprietário ainda não definiu (`LICENSE-STATUS.md`).

**Categoria:** DOCUMENTADO (EULA do SDK) · INDISPONÍVEL (contrato do jogo, não obtido) · **Versão:** SDK 2020/2024 (a página lida é a da árvore atual; não verificado se o texto difere entre árvores).

### R09-Q11 — Esquemas públicos de referência

**O que se leu.**
- **Little Navmap / atools** (Alexander Barthel; GPL-3.0): converte dados de aeroporto e navegação (lidos de BGL) em banco SQLite; módulo `fs/db`; MSFS 2020 e 2024 constam entre as fontes do `navdatareader`, que não menciona SimConnect na sua página [19][21]. O README do esquema descreve **cinco scripts**: aeroportos (aeroportos, pistas, COM, aproximações, transições), limites/fronteiras, **metadados** (arquivos BGL e áreas de cenário), navegação (VOR, NDB, ILS, waypoints, aerovias) e roteamento (obsoleto desde a 2.6) [20][21]. Convenções declaradas: cada tabela com a sua faixa de IDs (maiores que 0), frequências inteiras (MHz×1000 para COM/VOR/ILS; kHz×100 para NDB), altitudes e dimensões em pés, alcance em milhas náuticas, rumos verdadeiros, booleanos `has_`/`is_` não nulos, tipos como texto mapeado a enumeração, **desnormalização parcial por desempenho**, e chaves estrangeiras testadas mas **desligadas durante a carga**; sem tabela de versão descrita e sem colunas de proveniência detalhadas na página [20]. A página não lista tabelas de táxi/estacionamento [20].
- Outros: um pacote npm de terceiros distribui um banco de aeroportos pré-construído e a discussão do fórum do desenvolvedor sobre acesso a dados de aeroportos (thread de um estúdio de cenário) apareceu só como resultado de busca; **não abertos** [29].

**O que ensinam (aplicável ao desenho):**
1. Separar por domínio (aeroporto, navegação, metadados) em vez de uma tabela gigante.
2. Ter **tabela de metadados de origem** (para eles, arquivos/áreas; para nós, execução + pacote inferido).
3. Fixar e documentar unidades e codificações (frequência inteira).
4. Booleanos não nulos com prefixo; tipos enumerados controlados (aqui, `CHECK` + `STRICT`; tipos STRICT desde a 3.37.0 [27]).
5. Desnormalizar com critério e validar chaves em lote após a carga (`foreign_key_check`, [3]) em vez de pagar a verificação por linha.
6. Faltou, no que a página mostra: versão do esquema, proveniência por registro e estado explícito de ausência — o que esta proposta acrescenta.

**Categoria:** COMPROVADO (projetos públicos demonstram bancos SQLite de dados de simulador) · **Versão:** MSFS 2020/2024 (a ferramenta lê BGL, fora do ADR-0007) · **Evidências:** [19][20][21][29].

## 3. Alternativas comparadas e recomendação

### 3.1 Motor de banco local (R09-Q01)

| Critério | **SQLite** | DuckDB | LiteDB | SQLite + SpatiaLite | Arquivos JSON/binário próprios | Servidor local (outros SGBDs) |
|---|---|---|---|---|---|---|
| Complexidade | baixa | média | baixa | média (extensão nativa a implantar) | alta (indexação própria) | alta (serviço a instalar) |
| Confiabilidade | muito alta (transações ACID, WAL, `integrity_check`) [1][3] | boa, mas foco analítico | boa | igual ao SQLite | baixa sem trabalho extra | alta, com operação |
| Desempenho (consulta pontual, leitura) | alto | alto em varredura/agregação; menos indicado para consulta pontual de OLTP (julgamento desta frente, não da fonte) | alto em chave | igual | depende | alto |
| Concorrência | vários leitores + 1 escritor (WAL) [1] | 1 processo leitura/escrita; vários processos só leitura [16] | escritor por coleção [17] | como SQLite | manual | alta |
| Dados espaciais | R*Tree [2] | extensão espacial (**não verificada nesta consulta**) | nenhum nativo (**não verificado nesta consulta**) | polígonos e funções OGC [18] | manual | variável |
| Custo e licença | domínio público [24] | MIT (**licença não verificada nesta consulta**) | MIT [17] | tri-licença MPL/GPL/LGPL [18] | n/a | variável |
| Manutenção / ferramentas | enorme ecossistema; inspecionável por qualquer cliente SQL | boa | menor | menor | pior | pesada |
| Dependências no .NET | pacote NuGet + SQLite empacotado [8][28] | pacote próprio (**não verificado nesta consulta**) | pacote NuGet | extensão nativa + carga manual | nenhuma | instalador |
| Risco | WAL só no mesmo host, um escritor [1] | não serve bem para vários módulos | sem SQL relacional nem `CHECK`/FK | licenças copyleft; DLL nativa | corrupção/erros | instalação para um usuário doméstico |
| Facilidade para o Opus 5.5 implementar | alta (SQL conhecido) | média | média | baixa | baixa | baixa |

Outras opções embarcadas (LMDB, RocksDB, Firebird embarcado, SQL Server Express/LocalDB): **não verificadas nesta consulta**; não há indício, dentro dos requisitos, de que superem o SQLite, e todas perdem a vantagem de arquivo único inspecionável com SQL padrão. **Recomendação (PROPOSTA): SQLite.** DuckDB só se aparecer análise pesada fora do caminho do ATC (não há).

### 3.2 Acesso e migração em .NET (R09-Q01/Q07)

| Opção | Papel | Prós | Contras | Veredito |
|---|---|---|---|---|
| `Microsoft.Data.Sqlite` | acesso ADO.NET | oficial, enxuto, SQLite empacotado com R*Tree/JSON1 [6][28]; `Mode=ReadOnly` [11] | async síncrono [7]; SQL à mão | **recomendado** |
| Dapper sobre ele | mapeamento | menos código de mapeamento [12] | dependência extra; versão e licença não confirmadas na página lida | opcional |
| EF Core + SQLite | ORM + migrações | modelo em C# | tabelas virtuais (R*Tree), `STRICT`, cargas em massa e proveniência por linha ficam fora do modelo; migrações com reconstrução de tabela [9]; bloqueio de migração em tabela que pode ficar abandonado [9][15] | não recomendado |
| Runner próprio por `user_version` | migração | mínimo, transparente, sem dependência | escrever e testar ~dezenas de linhas | **recomendado** (user/session) |
| DbUp (SQLite via pacote próprio) | migração por scripts | MIT; rastreia scripts executados [13] | dependência; sem versão lida na página | alternativa |
| FluentMigrator | migração em C# | Apache-2.0, ativo (7.1.0 na página) [14] | SQLite **não aparece** entre os bancos da página lida (não confirmado) | não escolhido |
| Banco operacional: sem migração | reconstruir | dado reproduzível | exige reextração | **recomendado** (sim_ops/ext) |

## 4. Propostas de contratos e interfaces

Tudo abaixo é **PROPOSTA**. Nomes de campos de Facilities seguem R01-Q07 e dependem da confirmação final de R01 (marcado "R01" nos pontos sensíveis). Nenhum código de aplicação: DDL ilustrativo. Todos os `CREATE TABLE` operacionais usam `STRICT` (SQLite ≥ 3.37.0 [27]).

### 4.1 Arquivos e pragmas

| Arquivo | Papel (`db_meta.kind`) | Escritor | Abertura dos demais | Modo |
|---|---|---|---|---|
| `sim_ops.db` | `SIM_OPS` | Simulator Content Extractor | `Mode=ReadOnly` | WAL; `foreign_keys=ON` na leitura; `application_id` próprio |
| `ext_optional.db` | `EXT_OPTIONAL` | Optional Charts Manager, External Traffic Provider | leitura pela interface externa | WAL; pode ser apagado |
| `user_data.db` | `USER` | Configuration Manager, Flight Session Manager | leitura geral | WAL; backup antes de migrar |
| `session_runtime.db` | `SESSION` | Flight Session Manager, ATC Engine (eventos) | leitura de diagnóstico | WAL; criado por voo |

Os valores de `application_id` (inteiro de 32 bits arbitrário, para `file(1)` e verificação de papel [3]) serão fixados na implementação; a lista pública de IDs atribuídos (`magic.txt`) **não foi consultada**.

Pragmas de conexão: `foreign_keys=ON` (padrão desligado; precisa ser definido antes de `BEGIN` [3]), `busy_timeout`, `journal_mode=WAL` (persistente [1]). Verificar `sqlite_version() >= 3.51.3` [1].

### 4.2 Bloco comum de proveniência (todas as tabelas operacionais de `sim_ops.db`)

| Coluna | Tipo | Regra |
|---|---|---|
| `run_id` | INTEGER NOT NULL → `extraction_run` | execução que gravou/atualizou a linha |
| `sim_build` | TEXT NOT NULL | build do simulador na execução (desnormalizado de propósito: consulta sem junção) |
| `data_source` | TEXT NOT NULL | `CHECK IN ('SIMCONNECT_FACILITIES','SIM_PACKAGE_METADATA')` |
| `facility_type` | TEXT | nome do tipo de facility de origem (`AIRPORT`, `RUNWAY`, `TAXI_POINT` ...), R01 |
| `prov_package` | TEXT NULL | pacote inferido (R02); NULL = desconhecido |
| `prov_file` | TEXT NULL | **reservado**; sempre NULL com SimConnect (lacuna de execução `NOT_EXTRACTABLE`) |
| `prov_confidence` | TEXT NOT NULL | `CHECK IN ('USER_CONFIRMED','HIGH','MEDIUM','LOW','UNKNOWN')` |
| `third_party_navdata` | INTEGER NOT NULL DEFAULT 0 | rótulo `TERCEIROS_NO_SIMULADOR` proposto em R02; 0/1 |
| `gaps` | TEXT NULL | objeto JSON `{"campo":"ABSENT_IN_SIM|NOT_EXTRACTABLE|INCOMPLETE|NOT_YET_EXTRACTED"}` |

Linhas filhas **copiam** `prov_package`, `prov_confidence` e `third_party_navdata` do aeroporto (desnormalização consciente, seguindo a lição de desempenho de [20]). A tabela abaixo abrevia o bloco como `PROV`.

### 4.3 Esquema de `sim_ops.db` (colunas principais)

```sql
-- núcleo de execução e inventário
CREATE TABLE db_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;       -- kind, schema_version, created_utc
CREATE TABLE extraction_run (
  run_id INTEGER PRIMARY KEY, started_utc TEXT NOT NULL, finished_utc TEXT,
  mode TEXT NOT NULL CHECK (mode IN ('FULL','INCREMENTAL','PARTIAL')),
  status TEXT NOT NULL CHECK (status IN ('Completed','CompletedWithGaps','Failed','Cancelled','Running')),
  sim_edition TEXT NOT NULL CHECK (sim_edition = 'MSFS2020'),
  sim_app_version TEXT, sim_app_build TEXT, simconnect_version TEXT, simconnect_build TEXT,
  tool_version TEXT NOT NULL, fingerprint_id INTEGER, airports_expected INTEGER, airports_extracted INTEGER, notes TEXT) STRICT;
CREATE TABLE install_fingerprint (
  fingerprint_id INTEGER PRIMARY KEY, run_id INTEGER NOT NULL REFERENCES extraction_run,
  packages_root_kind TEXT NOT NULL, content_xml_sha256 TEXT, package_set_sha256 TEXT) STRICT;
CREATE TABLE sim_package (                       -- data_source = SIM_PACKAGE_METADATA
  package_id INTEGER PRIMARY KEY, run_id INTEGER NOT NULL REFERENCES extraction_run,
  name TEXT NOT NULL, area TEXT NOT NULL CHECK (area IN ('Official','Community','Unknown')),
  link_kind TEXT, manifest_version TEXT, content_type TEXT, layout_sha256 TEXT,
  file_count INTEGER, priority INTEGER, active TEXT CHECK (active IN ('true','false','unknown')),
  /* PROV: data_source, facility_type(NULL), prov_file = caminho relativo do manifest, ... */
  UNIQUE (run_id, name)) STRICT;
CREATE TABLE data_gap (
  gap_id INTEGER PRIMARY KEY, run_id INTEGER NOT NULL REFERENCES extraction_run,
  scope TEXT NOT NULL, field TEXT, state TEXT NOT NULL, reason TEXT) STRICT;   -- escopo de execução/aeroporto
CREATE TABLE airport_change (
  run_id INTEGER NOT NULL REFERENCES extraction_run, icao TEXT NOT NULL, region TEXT NOT NULL,
  change_kind TEXT NOT NULL CHECK (change_kind IN ('ADDED','CHANGED','REMOVED')),
  old_hash TEXT, new_hash TEXT, PRIMARY KEY (run_id, icao, region)) STRICT;

-- aeroporto (campos AIRPORT de R01)
CREATE TABLE airport (
  airport_id INTEGER PRIMARY KEY, icao TEXT NOT NULL, region TEXT NOT NULL,
  name TEXT, name64 TEXT, lat_deg REAL NOT NULL, lon_deg REAL NOT NULL, alt_m REAL, magvar_deg REAL,
  tower_lat REAL, tower_lon REAL, tower_alt REAL,                 -- unidade da torre não informada na página 2020
  n_runways INTEGER, n_starts INTEGER, n_frequencies INTEGER, n_helipads INTEGER, n_approaches INTEGER,
  n_departures INTEGER, n_arrivals INTEGER, n_taxi_points INTEGER, n_taxi_parkings INTEGER,
  n_taxi_paths INTEGER, n_taxi_names INTEGER, n_jetways INTEGER,
  content_hash TEXT NOT NULL,                                     -- hash do conteúdo normalizado (incremental)
  /* PROV */ UNIQUE (icao, region)) STRICT;
CREATE TABLE airport_section_status (
  airport_id INTEGER NOT NULL REFERENCES airport ON DELETE CASCADE, section TEXT NOT NULL,
  state TEXT NOT NULL, expected_count INTEGER, actual_count INTEGER, reason TEXT,
  /* PROV */ PRIMARY KEY (airport_id, section)) STRICT;
```

Demais tabelas (todas com `airport_id` → `airport ON DELETE CASCADE`, índice dentro do aeroporto `idx`, e o bloco `PROV`; campos conforme R01-Q07):

| Tabela | Chave | Colunas principais | Depende de R01 |
|---|---|---|---|
| `runway` | `(airport_id, idx)` | lat, lon, alt_m, heading_deg, length_m, width_m, pattern_alt, slope, true_slope, surface (enum), `primary_number`, `primary_designator`, `secondary_number`, `secondary_designator`, `primary_ils_icao`, `primary_ils_region`, `primary_ils_type`, idem `secondary_*` | enums de SURFACE e DESIGNATOR |
| `runway_feature` | `(airport_id, runway_idx, kind, seq)` | kind (`THRESHOLD`, `BLASTPAD`, `OVERRUN`, `APPROACH_LIGHTS`, `LEFT_VASI`, `RIGHT_VASI`), length_m, width_m, enable, e campos de luz/VASI | campos de PAVEMENT/APPROACHLIGHTS/VASI (SDK 0.23.0) |
| `start_position` | `(airport_id, idx)` | lat, lon, alt, heading, number, designator, type | |
| `frequency` | `(airport_id, idx)` | `type_code` (enum numérico bruto) + `type_name` (NULL se o enum não foi lido), `freq_hz` INTEGER, name | valores do enum TYPE |
| `helipad` | `(airport_id, idx)` | posição, heading, length, width, surface, type | |
| `procedure` | `(airport_id, kind, idx)` | kind (`APPROACH`,`DEPARTURE`,`ARRIVAL`), name, type, suffix, runway_number, runway_designator, faf_*, missed_altitude_ft, has_lnav/has_lnav_vnav/has_lp/has_lpv, contagens | campos de cada tipo |
| `procedure_transition` | `(procedure_id, trans_kind, idx)` | trans_kind (`APPROACH`,`RUNWAY`,`ENROUTE`), name, iaf/dme_arc | |
| `procedure_leg` | `(procedure_id, transition_idx NULL, leg_role, seq)` | leg_role (`TRANSITION`,`FINAL`,`MISSED`,`BODY`), type, fix_icao, fix_region, fix_type, course, theta, rho, altitude1/2, speed_limit, vertical_angle, flags | nomes das pernas por tipo |
| `taxi_point` | `(airport_id, idx)` | type, orientation, `bias_x_m`, `bias_z_m` (brutos) | referencial dos BIAS (R03) |
| `taxi_parking` | `(airport_id, idx)` | type, taxi_point_type, name, suffix, orientation, number, heading_deg, radius_m, `bias_x_m`, `bias_z_m` | |
| `taxi_path` | `(airport_id, idx)` | type, runway_number, runway_designator, left_edge, right_edge, lighted flags, width_m, left/right_half_width_m, `weight_lb`, `start_point_idx`, `end_point_idx` (**FK composta** a `taxi_point (airport_id, idx)`), `name_idx` → `taxi_name` | ordem de índices (R03) |
| `taxi_name` | `(airport_id, idx)` | name | |
| `jetway` | `(airport_id, idx)` | parking_gate, parking_suffix, parking_spot_idx | |
| `taxi_calibration` | `(airport_id, calibration_id)` | method (`runway-ends`, `parked-aircraft`, `fixed-hypothesis`), hypothesis (`H1`,`H2`,...), residual_m, ref_lat, ref_lon, status, computed_utc, graph_input_hash | R03 §4.4: sinal e eixos pendentes de teste real |
| `taxi_geo` | `(airport_id, kind, idx, calibration_id)` | lat_deg, lon_deg **derivados**; `derived_from = 'bias+calibration'` | idem |
| `navaid` | `navaid_id`; UNIQUE `(type, ident, region, lat, lon)` | type (`VOR`,`NDB`), ident/icao, region, lat, lon, alt, frequency (+ `frequency_unit_known` = 0 enquanto R01 não confirmar a unidade), nav_range_m, magvar, flags (is_dme, has_glide_slope...), name | unidade de FREQUENCY (R01: "não informada") |
| `waypoint` | `waypoint_id`; UNIQUE `(icao, region)` | type, lat, lon, alt, magvar, is_terminal, n_routes | |
| `route_segment` | `(waypoint_id, route_name, seq)` | type, next_*, prev_* | erro editorial na página de ROUTE (R01) |
| `nav_rtree` | `rowid = navaid/waypoint id` | `minLat, maxLat, minLon, maxLon, +kind` (tabela virtual R*Tree; derivada, reconstruída ao fim da carga) | |
| `airport_rtree` | `rowid = airport_id` | caixa degenerada do ponto de referência (opcional, se o cache em memória não bastar) | |

Observações: (1) nada que seja "só 2024" vira coluna (`TRANSITION_ALTITUDE`, `AIRLINE`, `IS_CLOSED`...); entra como lacuna de execução em `data_gap`. (2) As contagens `n_*` do aeroporto alimentam `airport_section_status`. (3) Altitudes/unidades seguem as da API (metros nos campos de pista e aeroporto, libras em `weight_lb`, pés em `missed_altitude_ft`). (4) Índices: `airport(icao, region)` único, `frequency(airport_id, type_code)`, `runway(airport_id)`, índice de `taxi_path(airport_id, start_point_idx)` e `(airport_id, end_point_idx)`. (5) A faixa 0 a 3999 dos índices de táxi é verificada com `CHECK`; a dúvida de R03 sobre o espaço de índices (tipo + posição) mantém `idx` como posição no array recebido mais o `raw_index` original quando diferir (coluna adicional `raw_index INTEGER`).

### 4.4 Esquemas de `ext_optional.db`, `user_data.db` e `session_runtime.db`

`ext_optional.db` (**colunas de origem externas, não de simulador**; desativável):
- `chart_source(source_id, name, kind, terms_url, enabled, last_checked_utc)`
- `chart_ref(chart_ref_id, source_id, airport_icao_text, title, cycle_or_date, external_url, license_note, fetched_utc)`; **sem** FK para o banco operacional; `airport_icao_text` é só texto de busca
- `ext_traffic_cache(provider, observed_utc, callsign, lat, lon, alt_ft, velocity, source_terms_note)` (R07 define o que é permitido guardar)
- Todas com `origin = 'EXTERNAL_OPTIONAL'` (`CHECK`) e `retrieved_utc`.

`user_data.db`:
- `preference(key, value, updated_utc)`; `ai_setting(provider, model, task, budget_limit, enabled)` **sem chaves**; `audio_setting(device_in, device_out, language, sensitivity, ptt_binding, vad, noise, timeout_s, confirm_transcript)`
- `rule_profile(profile_id, name, suggested_prefix_json, origin='APP_RULE')`, `rule_param(profile_id, param, value, unit, source_note, editable)` (ADR-0011)
- `prov_confirmation(icao, region, package, confirmed_utc, run_id_at_confirmation, note)` (R-ISO-8)
- `flight_summary(flight_id, started_utc, ended_utc, origin_icao, dest_icao, aircraft_title, sim_build, sim_ops_run_id)`; `agent_audit(audit_id, flight_id, ts, agent, action, allowed, reason)`; `error_log(error_id, ts, module, code, message, flight_id)`; `retention_policy(domain, days)`.

`session_runtime.db`:
- `flight_session(session_id, started_utc, sim_ops_run_id, sim_build, status)`
- `operational_state(state_id, session_id, ts, controller, phase, active_frequency_hz, clearance_json)`
- `comm_event(comm_id, session_id, ts, direction, station, transcript_text, structured_response_json, transmitted_text, validation_result)`
- `traffic_observed(session_id, ts, object_id, callsign, lat, lon, alt, source = 'SIM_OBSERVED')`
- `session_error(...)`, `state_snapshot(session_id, ts, payload_json)` (baixa frequência).
- Referências ao simulador: apenas valores (`icao`, `region`, `sim_ops_run_id`), nunca FK (R-ISO-3).

### 4.5 Interfaces lógicas (pseudocódigo)

- `ISimulatorDatabase`: `GetAirport(icao, region?) -> Result<Airport, Absence>`; `GetRunways(airportId)`; `FindNearestAirports(lat, lon, radiusM)`; `GetTaxiGraphInputs(airportId) -> {points, paths, names, parkings, calibration}`; cada valor devolvido como `Value<T> { T? Value; PresenceState State; Provenance Prov }`. **Somente leitura.**
- `ISimulatorDatabaseWriter` (interno do extrator): `BeginRun`, `UpsertAirport`, `RecordGap`, `Seal(run)`, `SwapIn(stagingFile)`.
- `IDatabaseHealth`: `QuickCheck()`, `FullCheck()`, `Staleness(currentFingerprint) -> Fresh|PossiblyStale|StaleBySimUpdate`.
- Códigos de erro: `E_DB_WRONG_KIND`, `E_DB_SCHEMA_MISMATCH` (reconstruir), `E_DB_NEWER_THAN_APP`, `E_DB_INTEGRITY_FAILED`, `E_DB_SQLITE_TOO_OLD`, `E_DB_NULL_WITHOUT_GAP`, `E_DB_FOREIGN_SOURCE_REJECTED`, `E_DB_DUPLICATE_AIRPORT`, `E_DB_MIGRATION_FAILED`.

### 4.6 Diagrama entidade-relacionamento (`sim_ops.db`)

```mermaid
erDiagram
    extraction_run ||--o{ install_fingerprint : "registra"
    extraction_run ||--o{ sim_package : "inventaria"
    extraction_run ||--o{ data_gap : "lacunas de execucao"
    extraction_run ||--o{ airport : "grava"
    extraction_run ||--o{ airport_change : "historico"
    airport ||--o{ airport_section_status : "estado por secao"
    airport ||--o{ runway : "tem"
    runway ||--o{ runway_feature : "pavimento luzes vasi"
    airport ||--o{ start_position : "tem"
    airport ||--o{ frequency : "tem"
    airport ||--o{ helipad : "tem"
    airport ||--o{ procedure : "approach sid star"
    procedure ||--o{ procedure_transition : "tem"
    procedure ||--o{ procedure_leg : "tem"
    airport ||--o{ taxi_point : "tem"
    airport ||--o{ taxi_parking : "tem"
    airport ||--o{ taxi_name : "tem"
    airport ||--o{ taxi_path : "tem"
    taxi_point ||--o{ taxi_path : "start e end"
    taxi_name ||--o{ taxi_path : "nome"
    airport ||--o{ jetway : "tem"
    airport ||--o{ taxi_calibration : "calibra"
    taxi_calibration ||--o{ taxi_geo : "deriva lat lon"
    taxi_point ||--o{ taxi_geo : "origem"
    navaid ||--o| nav_rtree : "indice"
    waypoint ||--o| nav_rtree : "indice"
    waypoint ||--o{ route_segment : "rota"
    airport {
        int airport_id PK
        text icao
        text region
        text content_hash
        int run_id FK
        text prov_confidence
        text gaps
    }
    extraction_run {
        int run_id PK
        text status
        text sim_app_build
        text simconnect_build
    }
    taxi_point {
        int airport_id FK
        int idx PK
        real bias_x_m
        real bias_z_m
    }
    taxi_path {
        int airport_id FK
        int idx PK
        int start_point_idx FK
        int end_point_idx FK
        int name_idx FK
    }
    taxi_calibration {
        int calibration_id PK
        text method
        real residual_m
    }
```

Relação entre arquivos (apenas lógica, **sem FK**, regra R-ISO-3):

```mermaid
erDiagram
    SIM_OPS_DB ||..o{ SESSION_RUNTIME_DB : "valores copiados: icao, region, run_id"
    USER_DATA_DB ||..o{ SIM_OPS_DB : "prov_confirmation lida pela reextracao"
    USER_DATA_DB ||..o{ SESSION_RUNTIME_DB : "resumo promovido ao fim do voo"
    EXT_OPTIONAL_DB }o..o{ USER_DATA_DB : "so preferencia de ativacao"
    SIM_OPS_DB {
        text kind "SIM_OPS: so dado do simulador"
    }
    EXT_OPTIONAL_DB {
        text kind "EXT_OPTIONAL: nunca toca o operacional"
    }
    USER_DATA_DB {
        text kind "USER: preferencias, IA, audio, regras ADR-0011"
    }
    SESSION_RUNTIME_DB {
        text kind "SESSION: temporario por voo"
    }
```

## 5. Observações sobre os requisitos

- **6.3 / 6.5 "Registrar a origem de cada informação: pacote, arquivo...":** com SimConnect, **arquivo** não é obtível e **pacote** é inferido. Refinamento sugerido: "pacote e arquivo registrados quando determináveis; caso contrário `prov_package`/`prov_file` nulos com `prov_confidence` e lacuna explícita". Consistente com R02 e ADR-0007.
- **6.5 "Verificação de integridade":** ambíguo (integridade do arquivo × completude dos dados × fidelidade ao simulador). Derivados: (a) integridade do arquivo (`quick_check`/`integrity_check`/selo SHA-256); (b) completude (`N_*` × linhas); (c) fidelidade ao simulador só se prova com o simulador real (amostras de conferência em teste manual).
- **15 "Informações de tráfego":** ambíguo. Proposta: tráfego **observado no simulador** é dado de sessão (`session_runtime.db`); tráfego **externo** é cache opcional (`ext_optional.db`), exceção expressa do master prompt (R07-Q09).
- **15 "Estados operacionais relevantes":** definir quais sobrevivem ao fim do voo (proposta: só resumo) — decisão do arquiteto/proprietário.
- **Requisito derivado:** todo `NULL` operacional carrega estado de ausência; validação automática no fim da extração.
- **Requisito derivado:** o aplicativo não abre o banco operacional se `application_id`, `kind`, `user_version` ou versão do SQLite (< 3.51.3) não forem os esperados.
- **Requisito derivado:** as quatro categorias de dado (simulador, regra do aplicativo, externo, usuário/sessão) são identificáveis por arquivo e por tipo.
- **ADR a abrir pelo arquiteto-chefe:** "Persistência: SQLite, quatro arquivos, sem FK entre arquivos, operacional reconstruível sem migração" e "Licença/postura de dados extraídos".
- **6.3 "banco deve permitir reconstruir ou atualizar":** a atualização incremental depende de re-leitura da lista de ICAOs porque o SimConnect não avisa remoções (R01-Q07).

## 6. Riscos, incertezas e o que não foi verificado

**Páginas e fontes que não abriram ou não confirmaram (nada foi preenchido de memória como lido):**
- **Contrato de licença do jogo MSFS 2020:** não localizado. A página da loja redirecionou (`microsoft.com` → `xbox.com`) e a página de destino respondeu 404; buscas não trouxeram o texto. O EULA do SDK foi lido, mas rege o SDK [22][23]. **Ação necessária do proprietário:** ler o termo de licença mostrado na instalação/loja e confirmar se armazenar localmente dados derivados para uso pessoal é compatível.
- **Página do DuckDB** em `/docs/stable/` devolveu uma página de redirecionamento; o conteúdo foi lido na URL de destino (`/docs/2.0/`) [16].
- **Página de versões do SQLite:** lidos só os primeiros 100.000 de 407.919 caracteres (basta para a versão mais recente) [5]. **Página de pragmas:** os últimos 492 caracteres não foram lidos [3].
- **Dapper, DbUp, FluentMigrator:** as páginas do GitHub não mostraram versão (Dapper, DbUp) nem data (FluentMigrator); licença do Dapper não identificada [12][13][14]. Suporte a SQLite do FluentMigrator **não confirmado** (a página não menciona).
- **SQLitePCLRaw:** a lista de opções de compilação (por exemplo `SQLITE_ENABLE_RTREE`) não foi confirmada na fonte primária; a documentação da Microsoft afirma que o pacote inclui FTS4, FTS5, JSON1 e R*Tree [28][30]. O nome do pacote nativo mais recente visto em resultado de busca foi 3.53.3 (**não aberto**), portanto **não se sabe qual SQLite o runtime embarca**: verificar com `SELECT sqlite_version()` e exigir ≥ 3.51.3.
- **Microsoft.Data.Sqlite 11.0.0:** página do NuGet lista alvo `net10.0` e data de 10/11/2026; a compatibilidade com a política de versões do .NET 10 LTS (ADR-0014) deve ser confirmada na implementação (uma linha 10.x pode ser a alinhada ao LTS; não verificado).
- **Projetos públicos:** `devsupport.flightsimulator.com` (thread de acesso a dados de aeroportos) e o pacote npm com banco de aeroportos pré-construído apareceram só como resultado de busca; **não abertos** [29]. O código-fonte do `navdatareader` não foi lido, só a página do repositório; o método exato (BGL × SimConnect) não está na página e não é afirmado.
- **Alternativas além de DuckDB/LiteDB/SpatiaLite** (LMDB, RocksDB, Firebird, SQL Server): **não verificadas nesta consulta**.
- **`PRAGMA user_version` transacional**, **`ClearAllPools()`**, **versão de entrada do `VACUUM INTO`** (3.27) e **extensão espacial do DuckDB**: conhecimento **não verificado nesta consulta**.

**Só se comprova com o simulador real (Q-14 e Fase 1/2):**
- Tamanho final do banco e tempo de extração mundial (seção Q09).
- Se os dados retornados por Facilities refletem o cenário de addon ativo (R01-Q07, hipótese).
- Valores dos enums (TYPE de FREQUENCY, SURFACE, DESIGNATOR), unidade de `FREQUENCY` de VOR/NDB, referencial e sinal de `BIAS_X/BIAS_Z` (R03), e se a lista de aeroportos sofre o truncamento descrito em R02.
- Se o SimConnect devolve aerovias/rotas e quantos waypoints/auxílios há.
- Quantas linhas por aeroporto de fato (as médias da estimativa são hipóteses).

**Riscos técnicos:**
- Bug de corrupção do WAL em versões do SQLite até 3.51.2 [1]; mitigação: versão mínima.
- `-wal`/`-shm` são arquivos adicionais: backup e troca por renomeação precisam tratá-los (fazer checkpoint e fechar antes) [1].
- Pool de conexões mantendo handle do arquivo no momento da troca (Windows).
- Leitores de longa duração atrasam checkpoint e crescem o WAL [1].
- R*Tree guarda 32 bits: consulta por caixa é aproximada e exige refinamento [2].
- `FOREIGN KEY` composta em `taxi_path` depende de índices únicos coerentes dentro do aeroporto; dados de terceiros com índices inconsistentes viram `INCOMPLETE`, não correção silenciosa.
- Estimativas de retenção e de tamanho são propostas, não decisões.
- Divergência entre fontes: nenhuma identificada nas fontes lidas; o único conflito é de versão do pacote de dados (Microsoft.Data.Sqlite 11.0.0 × política .NET 10) já listado.

## 7. Fontes

Datas de consulta: **2026-11-16** (primeira passada) ou **2026-12-07** (segunda passada). Tipo: oficial / repositório / comunidade.

1. SQLite — Write-Ahead Logging — https://www.sqlite.org/wal.html — 2026-11-16 — oficial.
2. SQLite — The SQLite R*Tree Module — https://www.sqlite.org/rtree.html — 2026-11-16 — oficial.
3. SQLite — PRAGMA Statements (integrity_check, quick_check, foreign_key_check, user_version, application_id, journal_mode, synchronous, foreign_keys, busy_timeout, optimize, wal_checkpoint) — https://www.sqlite.org/pragma.html — 2026-11-16 (últimos 492 caracteres não lidos) — oficial.
4. SQLite — Implementation Limits — https://www.sqlite.org/limits.html — 2026-11-16 — oficial.
5. SQLite — Release History (versão 3.54.1, 2026-10-16) — https://www.sqlite.org/changes.html — 2026-11-16 (primeiros 100.000 de 407.919 caracteres) — oficial.
6. Microsoft Learn — Microsoft.Data.Sqlite, visão geral — https://learn.microsoft.com/en-us/dotnet/standard/data/sqlite/ — 2026-11-16 — oficial.
7. Microsoft Learn — Async limitations (Microsoft.Data.Sqlite) — https://learn.microsoft.com/en-us/dotnet/standard/data/sqlite/async — 2026-11-16 — oficial.
8. NuGet — Microsoft.Data.Sqlite (11.0.0, atualizado em 10/11/2026) — https://www.nuget.org/packages/Microsoft.Data.Sqlite — 2026-11-16 — oficial.
9. Microsoft Learn — SQLite Database Provider limitations (EF Core) — https://learn.microsoft.com/en-us/ef/core/providers/sqlite/limitations — 2026-11-16 — oficial.
10. Microsoft Learn — Bulk insert (Microsoft.Data.Sqlite) — https://learn.microsoft.com/en-us/dotnet/standard/data/sqlite/bulk-insert — 2026-11-16 — oficial.
11. Microsoft Learn — Connection strings (Microsoft.Data.Sqlite) — https://learn.microsoft.com/en-us/dotnet/standard/data/sqlite/connection-strings — 2026-11-16 — oficial.
12. Dapper — repositório — https://github.com/DapperLib/Dapper — 2026-11-16 — repositório.
13. DbUp — repositório — https://github.com/dbup/dbup — 2026-11-16 — repositório.
14. FluentMigrator — repositório — https://github.com/fluentmigrator/fluentmigrator — 2026-11-16 — repositório.
15. Microsoft Learn — Applying Migrations (EF Core) — https://learn.microsoft.com/en-us/ef/core/managing-schemas/migrations/applying — 2026-11-16 — oficial.
16. DuckDB — Concurrency (página 2.0; a URL `/docs/stable/` só redireciona) — https://duckdb.org/docs/2.0/connect/concurrency.html — 2026-12-07 — oficial.
17. LiteDB — site do projeto — https://www.litedb.org/ — 2026-12-07 — oficial do projeto.
18. SpatiaLite — página do projeto (5.1.0, 2023-08-04) — https://www.gaia-gis.it/fossil/libspatialite/index — 2026-12-07 — oficial do projeto.
19. atools (Little Navmap) — repositório — https://github.com/albar965/atools — 2026-12-07 — repositório.
20. atools — README do esquema SQL (`resources/sql/fs/db/README.txt`) — https://github.com/albar965/atools/blob/master/resources/sql/fs/db/README.txt — 2026-12-07 — repositório.
21. navdatareader — repositório — https://www.github.com/albar965/navdatareader — 2026-12-07 — repositório.
22. Microsoft Flight Simulator SDK — SDK EULA — https://docs.flightsimulator.com/html/Introduction/SDK_EULA.htm — 2026-12-07 — oficial.
23. Resultados de busca sobre o contrato do jogo (sem o texto; página de loja redirecionada e 404 em `xbox.com/en-us/games/store/microsoft-flight-simulator-premium-deluxe-preorder/9pdqppzqm9rl`) — buscas web e https://www.microsoft.com/en-us/p/microsoft-flight-simulator-premium-deluxe-preorder/9pdqppzqm9rl — 2026-12-07 — resultado negativo.
24. SQLite — Copyright (domínio público) — https://www.sqlite.org/copyright.html — 2026-12-07 — oficial.
25. SQLite — VACUUM (INTO) — https://www.sqlite.org/lang_vacuum.html — 2026-12-07 — oficial.
26. SQLite — ALTER TABLE — https://www.sqlite.org/lang_altertable.html — 2026-12-07 — oficial.
27. SQLite — STRICT Tables — https://www.sqlite.org/stricttables.html — 2026-12-07 — oficial.
28. Microsoft Learn — Custom SQLite versions (bundles e extensões) — https://learn.microsoft.com/en-us/dotnet/standard/data/sqlite/custom-versions — 2026-12-07 — oficial.
29. Resultados de busca: exportação de Facilities/SimConnect para SQLite (documentação 2024 de `AddToFacilityDefinition`, thread do fórum do desenvolvedor, pacote npm de aeroportos; **nenhuma aberta**) — busca web — 2026-12-07 — comunidade/indicativo.
30. Resultados de busca: SQLitePCLRaw e `e_sqlite3` (pacote nativo 3.53.3 listado; opções de compilação não confirmadas) — busca web — 2026-12-07 — repositório/indicativo.
31. Documentos internos do repositório: `docs/ARCHITECTURAL_DECISIONS.md` (ADR-0001, -0002, -0007, -0011, -0012, -0014), `docs/research/R01_SIMCONNECT_SDK.md` (Q07, Q08), `docs/research/R02_SIMULATOR_CONTENT_EXTRACTION.md` (seções 4 a 6), `docs/research/R03_AIRPORT_TAXI.md` (seção 4.4), `docs/implementation/18_MULTI_AGENT_WORKPLAN.md`, `prompts/MASTER_PROMPT_ATC_MSFS2020_REVISADO.md` (seções 6 e 15) — leitura em 2026-11-16 e 2026-12-07 — interno.
