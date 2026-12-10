# 13 — Banco de dados e modelos de dados

## 1. Cabeçalho

- **Estado:** v1 (Fase 0, consolidação C6, 2026-12-10), escrito pelo arquiteto-chefe. DDL ilustrativo, sem código de aplicação.
- **Módulo dono:** Simulator Database Manager (02 §2, linha 18).
- **Fontes:** `R09_DATA_PERSISTENCE.md` (principal: §1, regras R-ISO-1 a R-ISO-9 em §2 Q05, §4 com o esquema completo e os diagramas ER); **ADR-0018** (SQLite ≥ 3.51.3 por `Microsoft.Data.Sqlite`, sem EF Core, quatro arquivos, operacional reconstruído e não migrado); ADR-0001, 0002, 0007, 0011 (proposta), 0012; pendências dos docs 03 (P03-08), 04 (P04-02, P04-07, P04-10), 06 (diretório de estações) e 07 (P07-01, P07-04).
- **Requisitos cobertos (39; seção 9):** NFR-010, NFR-012; DATA-007, DATA-012, DATA-013, DATA-015, DATA-017, DATA-019, DATA-022, DATA-023, DATA-025, DATA-030 a DATA-033, DATA-042, DATA-043, DATA-045 a DATA-051, DATA-053 a DATA-065; AI-016; CHT-011.

## 2. Módulo dono: Simulator Database Manager

- **Responsabilidade.** Abrir, verificar e servir os quatro arquivos; impor as regras de isolamento; aplicar migrações dos arquivos de usuário e sessão; executar a troca atômica do banco operacional reconstruído; verificar integridade e versão do SQLite; retenção.
- **Entradas.** Pedidos de leitura das interfaces de 3.6; gravações do Simulator Content Extractor (só ele escreve no operacional), do Configuration Manager, do Flight Session Manager, do External Traffic Provider e do Optional Charts Manager, cada um no seu arquivo.
- **Saídas.** `Value<T> { Value, PresenceState, Provenance }` em toda leitura do operacional; eventos `DatabaseOpened`, `DatabaseIntegrityFailed`, `DatabaseSwapped`.
- **Dependências.** `Microsoft.Data.Sqlite` (confirmar compatibilidade com .NET 10, V13-01); só `Contracts` para os tipos.
- **Falhas.** Ver 3.7.

## 3. Contratos técnicos

### 3.1 Arquivos e isolamento (ADR-0018; R09 R-ISO-1 a R-ISO-9)

| Arquivo | Conteúdo | Único escritor | Pode ser apagado |
|---|---|---|---|
| `sim_ops.db` | só dados lidos do simulador e metadados de pacotes | Simulator Content Extractor | sim (reextração) |
| `ext_optional.db` | tráfego externo e metadados de cartas | External Traffic Provider, Optional Charts Manager | sim, a qualquer momento |
| `user_data.db` | preferências, IA, áudio, perfis regionais (ADR-0011), confirmações de proveniência, histórico permanente, auditoria, erros, retenção | Configuration Manager, Flight Session Manager, Logging and Diagnostics | não (backup antes de migrar) |
| `session_runtime.db` | sessão, estado operacional, comunicações, tráfego observado do voo | Flight Session Manager | sim, depois de promover o resumo |

Regras (R09 R-ISO):

1. **Sem chave estrangeira nem `ATTACH` entre arquivos**; referências entre eles são cópias por valor (ICAO, região, `run_id`).
2. **Escritor único** por arquivo; os demais abrem com `Mode=ReadOnly`.
3. **`CHECK` no operacional:** `data_source IN ('SIMCONNECT_FACILITIES','SIM_PACKAGE_METADATA')`; o extrator recusa qualquer outra origem (`DB_FOREIGN_SOURCE_REJECTED`).
4. **Tipos e APIs separados** (3.6): nenhum tipo operacional pode ser preenchido por `ext_optional.db`.
5. **Divergência:** dado externo nunca altera o operacional (CHT-011).
6. **Desativação:** sem `ext_optional.db`, nenhum módulo operacional falha.
7. **Confirmações do usuário** moram em `user_data.db`; a reextração só copia `USER_CONFIRMED` para o rótulo `prov_confidence`, nunca altera o dado.
8. **Regra do aplicativo ≠ dado de cenário** (ADR-0011): `rule_profile`/`rule_param` só em `user_data.db`, com `origin='APP_RULE'`.
9. `PRAGMA application_id` próprio por papel e tabela `db_meta(kind)`: arquivo trocado por outro de papel errado é recusado (`DB_WRONG_KIND`).

Pragmas de toda conexão: `foreign_keys=ON` (antes de `BEGIN`), `journal_mode=WAL`, `busy_timeout`; `sqlite_version() >= 3.51.3` ou recusa (`DB_SQLITE_TOO_OLD`; bug de corrupção do WAL da 3.7.0 à 3.51.2 documentado na página de WAL, R09 §1 item 9).

### 3.2 Proveniência e lacunas

Bloco comum em toda tabela operacional (R09 §4.2): `run_id`, `sim_build`, `data_source`, `facility_type`, `prov_package`, `prov_file` (sempre nulo com SimConnect), `prov_confidence` (`USER_CONFIRMED|HIGH|MEDIUM|LOW|UNKNOWN`), `third_party_navdata` (marca `TERCEIROS_NO_SIMULADOR`, 02 §9), `gaps`.

**Lacunas:** vocabulário fechado `PRESENT`, `ABSENT_IN_SIM`, `NOT_EXTRACTABLE`, `INCOMPLETE` e, interno ao banco, `NOT_YET_EXTRACTED` (02 §9). Todo `NULL` operacional precisa de entrada correspondente em `gaps`; uma consulta de validação rejeita `NULL` sem justificativa (`DB_NULL_WITHOUT_GAP`). Campos que só existem no MSFS 2024 (`TRANSITION_ALTITUDE`, `AIRLINE`, `IS_CLOSED`...) **não** viram coluna: entram como lacuna de execução em `data_gap`.

### 3.3 Esquema de `sim_ops.db`

O DDL completo, com tipos e `CHECK`, está em R09 §4.3 e vale como base de implementação. Tabelas (todas `STRICT`, filhas com `airport_id → airport ON DELETE CASCADE`):

| Grupo | Tabelas |
|---|---|
| Execução e inventário | `db_meta`, `extraction_run`, `install_fingerprint`, `sim_package`, `data_gap`, `airport_change` |
| Aeroporto | `airport` (com `content_hash` para atualização incremental), `airport_section_status` |
| Pistas | `runway`, `runway_feature`, `start_position`, `helipad` |
| Frequências | `frequency` (`type_code` numérico bruto, `type_name`, `freq_hz` inteiro, `name`) — base do diretório de estações do doc 06 §3.3 |
| Procedimentos | `procedure` (`APPROACH`, `DEPARTURE`, `ARRIVAL`), `procedure_transition`, `procedure_leg` |
| Táxi | `taxi_point`, `taxi_parking`, `taxi_path`, `taxi_name`, `jetway` (BIAS brutos e `raw_index`) |
| Calibração do grafo | `taxi_calibration`, `taxi_geo` (lat/lon **derivados**, `derived_from='bias+calibration'`), `taxi_graph_quality` (relatório do doc 07 §3.4.1) |
| Navegação | `navaid` (VOR, NDB; `frequency_unit_known=0` até R01 confirmar a unidade), `waypoint`, `route_segment` |
| Índices espaciais | `nav_rtree`, `airport_rtree` (R*Tree; aeroportos também em cache em memória) |

**Acréscimos desta consolidação** (pendências P04-02, P04-07, P07-01, P03-08/P04-10):

- `airport.prov_candidates` (JSON: candidatos com prioridade, versão, data), `extraction_run.airport_list_source` (`SIMCONNECT_LIST|REGION_SCAN|USER_LIST`, doc 04), `install_fingerprint.user_cfg_sha256` e `packages_root_path_sha256`, `prov_confirmation.content_hash_at_confirmation` (em `user_data.db`).
- `taxi_graph_quality(airport_id, graph_input_hash, level, report_json, computed_utc)`; calibração e relatório gravados **pelo pipeline de extração** depois da extração quente, chamando as funções puras do doc 07 (P07-01); em voo, só leitura.
- Seções de `airport_section_status.section`: `HEADER`, `RUNWAYS`, `STARTS`, `FREQUENCIES`, `HELIPADS`, `PROCEDURES`, `TAXI`, `JETWAYS` (doc 03 §3.11.5).
- `run_id` inteiro (doc 04 P04-01).

Unidades conforme a API (metros em pista e aeroporto, libras em `weight_lb`, pés onde a API usa pés) e frequências em Hz inteiros (02 §9).

### 3.4 Esquemas dos outros arquivos (R09 §4.4)

- **`ext_optional.db`:** `chart_source`, `chart_ref` (só links e metadados, ADR-0017; sem FK ao operacional), `ext_traffic_cache` (o que os termos do provedor permitirem, R07), `aircraft_title_cache` (títulos instalados para o mapeamento de modelos do doc 12); `origin='EXTERNAL_OPTIONAL'` por `CHECK`.
- **`user_data.db`:** `preference`; `ai_setting` (provedor, modelo, tarefa, orçamento — **sem chaves**); `audio_setting`; `rule_profile`, `rule_param` (ADR-0011); `prov_confirmation`; `voice_assignment` (papel → voz fixada pelo usuário); `flight_summary`; `agent_audit`; `error_log`; `retention_policy`.
- **`session_runtime.db`:** `flight_session`; `operational_state` (fase, controlador, frequência, autorizações); `comm_event` (transcrição, resposta estruturada, texto transmitido, resultado da validação); `traffic_observed`; `session_error`; `state_snapshot` (baixa frequência); `station_voice` (`StationKey → VoiceProfile`, doc 10).

Permanente × temporário (DATA-063): o voo vive em `session_runtime.db`; ao fim, um resumo vai para `user_data.db` (`flight_summary`, auditoria relevante) e o arquivo de sessão é apagado conforme a retenção.

### 3.5 Atualização, reconstrução e migração (DATA-015, DATA-050, DATA-064)

- **Operacional sem migração:** esquema novo ou extração completa = nova extração gravada em arquivo de preparação, validada (integridade, contagens, `NULL` com lacuna) e trocada por **renomeação atômica** (`DatabaseSwapped`). O arquivo anterior é guardado até a validação seguinte.
- **Incremental:** compara `content_hash` por aeroporto e registra `airport_change` (`ADDED`, `CHANGED`, `REMOVED`); como o SimConnect não avisa remoções, a lista de ICAOs é relida (R09 §6).
- **Atualidade:** `Fresh`, `PossiblyStale`, `StaleBySimUpdate` (doc 04), mais `Unknown` e `NoDatabase` (P04-07).
- **Usuário e sessão:** scripts numerados com `PRAGMA user_version`, backup antes de migrar, falha → restaura e avisa (`DB_MIGRATION_FAILED`). Banco mais novo que o aplicativo → recusa (`DB_NEWER_THAN_APP`).
- **Integridade** (DATA-051): `PRAGMA quick_check` na abertura, `integrity_check` depois de cada extração e sob comando.

### 3.6 Interfaces (R09 §4.5)

```text
interface ISimulatorDatabase                       # somente leitura
    Value<Airport>   GetAirport(icao, region?)
    Runway[]         GetRunways(airportId)
    Frequency[]      GetFrequencies(airportId)     # base do IStationDirectory (doc 06)
    Procedure[]      GetProcedures(airportId, kind)
    TaxiGraphInputs  GetTaxiGraphInputs(airportId) # pontos, caminhos, nomes, estacionamentos, calibração (doc 07)
    AirportRef[]     FindNearestAirports(lat, lon, radiusM)
    DatabaseInfo     GetInfo()                     # versão, run, build, atualidade

interface ISimulatorDatabaseWriter                 # só o extrator
    RunHandle BeginRun(mode); void UpsertAirport(...); void RecordGap(...); void Seal(run); void SwapIn(stagingFile)

interface IExternalOptionalStore, IUserStore, ISessionStore   # um por arquivo, tipos próprios
interface IDatabaseHealth { QuickCheck(); FullCheck(); Staleness(fingerprint) }
```

### 3.7 Códigos de erro (`DB_`)

`DB_WRONG_KIND`, `DB_SCHEMA_MISMATCH` (operacional: reextrair), `DB_NEWER_THAN_APP`, `DB_INTEGRITY_FAILED`, `DB_SQLITE_TOO_OLD`, `DB_NULL_WITHOUT_GAP`, `DB_FOREIGN_SOURCE_REJECTED`, `DB_DUPLICATE_AIRPORT`, `DB_MIGRATION_FAILED`, `DB_NOT_FOUND`.

### 3.8 Volume, retenção e licença

- Tamanho da base mundial: estimativa de algumas centenas de MB a ~1 GB; tempo de extração **desconhecido** (V13-02).
- Retenção configurável por domínio (`retention_policy`): sessões, transcrições e auditoria; padrão a definir no doc 15.
- **Licença** (DATA-065): o contrato do jogo não foi localizado (R-10); postura: banco **só local**, nunca no repositório, nunca redistribuído; todos os arquivos no `.gitignore`.

## 4. Diagramas

Diagramas ER de `sim_ops.db` e da relação entre arquivos: R09 §4.6 (válidos sem alteração, acrescidos de `taxi_graph_quality` ligado a `airport`).

```mermaid
flowchart LR
    EXT[Simulator Content Extractor] -- escreve --> OPS[(sim_ops.db)]
    OPS -- só leitura --> ATC[ATC Engine / docs 06, 07]
    ETP[External Traffic Provider] -- escreve --> EXO[(ext_optional.db)]
    OCM[Optional Charts Manager] -- escreve --> EXO
    CFG[Configuration Manager] -- escreve --> USR[(user_data.db)]
    FSM[Flight Session Manager] -- escreve --> SES[(session_runtime.db)]
    FSM -- resumo no fim do voo --> USR
    USR -. confirmações lidas na reextração .-> EXT
    EXO x--x OPS
```

## 5. Critérios de aceitação

| Critério | IDs |
|---|---|
| Tentativa de gravar origem externa no operacional é recusada pelo `CHECK` | DATA-019, DATA-022, DATA-023, DATA-045 |
| Nenhuma FK ou `ATTACH` entre arquivos (teste de esquema) | DATA-042, DATA-043, DATA-045 |
| `NULL` sem lacuna é detectado | DATA-017 |
| Toda linha operacional tem proveniência e `run_id` | DATA-013, DATA-046 a DATA-049 |
| Reconstrução com falha de validação mantém o banco anterior | DATA-015 |
| Migração de `user_data.db` com falha restaura o backup | DATA-064 |
| Apagar `ext_optional.db` não afeta nenhum módulo operacional | CHT-011, DATA-054, DATA-055 |
| SQLite abaixo de 3.51.3 é recusado | DATA-051 |
| Nenhum arquivo de banco no repositório (varredura) | DATA-065 |

## 6. Itens a validar

| ID | Item | Fase |
|---|---|---|
| V13-01 | Versão de `Microsoft.Data.Sqlite` alinhada ao .NET 10 e versão do SQLite embarcada | 1 |
| V13-02 | Tamanho e tempo da extração mundial | 2 |
| V13-03 | Enums de `FREQUENCY.TYPE`, `SURFACE`, designadores e unidade de frequência de VOR/NDB (R01) | 2 |

## 7. Riscos

Esquema depende de enums e unidades não confirmados pela R01; extração mundial pode ser lenta; contrato do jogo indefinido (R-10).

## 8. Pendências para o arquiteto-chefe

| ID | Pendência | Resolução (2026-12-10) |
|---|---|---|
| P13-01 | Acréscimos de 3.3 vindos dos docs 03, 04 e 07 | Aceitos |
| P13-02 | Padrões de retenção | Doc 15 |

## 9. Cobertura dos requisitos

| IDs | Onde | Situação |
|---|---|---|
| DATA-007, DATA-012, DATA-025, DATA-030 a DATA-033, DATA-053 | 3.3 | coberto; navegação global limitada ao cache em raio (R01) |
| DATA-013, DATA-017, DATA-046 a DATA-049 | 3.2, 3.3 | coberto |
| DATA-015, DATA-050, DATA-051, DATA-064 | 3.5 | coberto |
| DATA-019, DATA-022, DATA-023, DATA-042, DATA-043, DATA-045, CHT-011 | 3.1 | coberto |
| DATA-054 a DATA-063 | 3.4 | coberto |
| DATA-065 | 3.8 | coberto (postura conservadora; R-10 aberto) |
| NFR-010, NFR-012, AI-016 | 3.4 (`session_runtime.db`) | coberto |
