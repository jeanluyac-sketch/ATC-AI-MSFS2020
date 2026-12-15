# 04 — Extração de dados do simulador

## 1. Cabeçalho

- **Estado:** v1 (consolidação C3, 2026-12-09). Documento técnico sem código de aplicação. Os contratos comuns de `02_SYSTEM_ARCHITECTURE.md` não são alterados; o que parece pedir mudança está na seção 8.
- **Módulo dono:** Simulator Content Extractor (02 §2, linha 17). O armazenamento é do Simulator Database Manager (doc 13); as chamadas SimConnect são da Bridge (doc 03).
- **Fontes:** `docs/research/R02_SIMULATOR_CONTENT_EXTRACTION.md` (principal; "R02 §Q07" etc.), `R01` §Q02 e §Q07, `R03` §Q01, `R09` §4 (nomes de coluna), ADR-0001, ADR-0007, ADR-0014, ADR-0015, ADR-0018; `RISKS_AND_OPEN_QUESTIONS.md` (Q-13, Q-14, R-10); master prompt seções 3.4, 3.5, 6.1 a 6.5.
- **Convenções:** categorias DOCUMENTADO, COMPROVADO, POSSÍVEL, EXPERIMENTAL, INDISPONÍVEL, ASSINATURA e PROPOSTA (desenho deste documento, a validar). `2020 confirmado`, `só 2024`, `versão não verificada` como em R01/R02. Boa parte das afirmações sobre formato de pacote, caminhos e ordem de carga vem de comunidade e de resumos de busca (EXPERIMENTAL, R02 §6): tudo isso deve ser conferido numa instalação real.
- **Requisitos cobertos (status por ID na seção 9):** FR-008, NFR-004, NFR-026, NFR-042 (parte da extração), DATA-001 a DATA-011, DATA-013 a DATA-040, DATA-046 a DATA-049, DATA-052. Co-donos: SIM-040 a SIM-053 (doc 03), DATA-024/034/035 (docs 07 e 13).

### 1.1 Decisões propostas neste documento

| ID | Proposta | Base | Situação |
|---|---|---|---|
| D04-01 | `runId` é inteiro (coluna `run_id` do R09), não GUID (R02 §4 usava GUID) | R09 §4.3 | PROPOSTA (pendência P04-01) |
| D04-02 | Navdata de terceiros: política com dois modos (`AcceptLabeled`, `ExcludeThirdPartyNavdata`); opera como `AcceptLabeled` até o proprietário decidir (Q-13) | R02 §Q09, Q-13 | PROPOSTA; decisão do proprietário |
| D04-03 | Fonte de ICAOs em cadeia: lista mundial, depois inscrição acumulada, depois lista do usuário | R02 §Q06, Q-14 | PROPOSTA |
| D04-04 | Reextração incremental = reconsultar todos os aeroportos e gravar só o que mudou (hash de conteúdo), porque o simulador não informa quais aeroportos cada pacote afeta | R02 §Q07, R09 §4.3 | PROPOSTA |
| D04-05 | Verificação por amostra do aeroporto atual no início do voo (compara o hash de conteúdo com o banco) | R02 §Q08, ADR-0007 | PROPOSTA |
| D04-06 | Reextração de diagnóstico nunca grava no banco operacional | R02 §Q10 | PROPOSTA |
| D04-07 | Extração é etapa de preparação iniciada pelo usuário, fora de sessão ATC ativa; sem retomada de execução interrompida na v1 | master prompt 3.5, 17 | PROPOSTA |
| D04-08 | Acréscimos sugeridos ao esquema do R09 (candidatos de proveniência, origem da lista de ICAOs, hash do `UserCfg.opt` e do caminho, hash de conteúdo na confirmação) | R02 §Q07, §Q08 | PROPOSTA (pendência P04-02) |

## 2. Módulo dono: Simulator Content Extractor

Formato da seção 18 do master prompt.

- **Responsabilidade.** Preparar o banco operacional do simulador (ADR-0001, ADR-0007): localizar a instalação do MSFS 2020, inventariar pacotes por metadados de texto (inventário frio), calcular a impressão digital da instalação, extrair os dados por SimConnect Facilities com o simulador aberto (extração quente), registrar proveniência e lacunas, detectar banco desatualizado e conduzir a reextração e o diagnóstico de proveniência com o usuário.
- **Entradas.** Pastas e arquivos de metadados da instalação (somente leitura); `ISimConnectBridge` (lista de aeroportos, `RequestFacilityData`, versão e build); confirmações do usuário (instalação, proveniência, política de navdata); confirmações anteriores em `user_data.db`.
- **Saídas.** Linhas do banco operacional `sim_ops.db` (por `ISimulatorDatabaseWriter`, doc 13), `ExtractionRun`, impressão digital, relatório de lacunas, estado de atualidade do banco, eventos (seção 3.13).
- **Dependências.** Só `Contracts`: `ISimConnectBridge`, `ISimulatorDatabaseWriter` (R09 §4.5, interface interna do extrator), leitor de preferências (caminho da instalação e política de navdata em `user_data.db`, Configuration Manager), sistema de arquivos em modo somente leitura.
- **Interfaces.** `ISimulatorContentExtractor` (seção 3.13), exposta à UI por `IUiCommands` (02 §3 regra 6).
- **Eventos publicados.** `InstallInventoryCompleted`, `DatabaseFreshnessEvaluated`, `ExtractionStateChanged`, `ExtractionProgressReported`, `ExtractionCompleted`, `ProvenanceAmbiguityDetected`, `ProvenanceConfirmed`.
- **Eventos consumidos.** `SimConnectionStateChanged`, `SimulatorVersionDetected` (doc 03).
- **Dados usados.** `UserCfg.opt` (só `InstalledPackagesPath` e hash), `Content.xml`, `manifest.json`, `layout.json`, respostas de Facilities (doc 03 seção 3.11), `prov_confirmation` (R09 §4.4).
- **Tratamento de falhas.** Códigos `EXT_` (seção 3.13); extração interrompida ou cancelada não altera o banco atual (arquivo de preparação descartado, ADR-0018); lacunas viram estado explícito, nunca valor padrão (02 §9).

## 3. Contratos técnicos

### 3.1 Estratégia C (ADR-0007) e regras invioláveis

**Estratégia C:** os dados operacionais vêm de `SimConnect_RequestFacilitiesList` e `RequestFacilityData` (verdade, por refletir o que o simulador carregou, R02 §1 item 1); dos arquivos só se leem **metadados de texto** (inventário frio). Duas fases: **inventário frio** (sem o simulador) e **extração quente** (simulador aberto). Categoria: POSSÍVEL (nenhuma implementação pública de despejo completo por SimConnect no 2020 foi encontrada). Validar no simulador (Q-14).

| Fonte | Uso permitido | Proibido |
|---|---|---|
| SimConnect Facilities | dados operacionais (aeroportos, pistas, frequências, táxi, procedimentos, navdata) | complementar lacunas com outra fonte |
| `UserCfg.opt` | localizar `InstalledPackagesPath`; hash para detectar troca de caminho | gravar, editar, guardar o conteúdo |
| `Content.xml` | prioridade e `active` dos pacotes; hash | gravar, editar, reordenar |
| `manifest.json`, `layout.json` | nome, versão, tipo, dependências; hash; lista de nomes de arquivo (para citar ICAO) | abrir os arquivos listados |
| Arquivos BGL e `BGL.fsarchive` | nenhum | decodificar, abrir, listar o conteúdo, contornar proteção |
| Virtual File System do modo desenvolvedor | só confirmação manual do usuário (R02 §Q03) | depender dele ou automatizá-lo |
| Dados do mundo real, cartas, internet | nenhum | qualquer uso na extração (DATA-023, DATA-039) |
| Ferramentas de terceiros (navdatareader, Little Navmap, GPL v3) | segundo parecer opcional, executado pelo usuário | embutir ou copiar código (R02 §Q05) |

**Regras invioláveis:**

1. **Nunca gravar na instalação do simulador:** nem `UserCfg.opt`, `Content.xml`, links, pacotes, nem criar arquivo ali. Abertura sempre somente leitura com compartilhamento. O aplicativo também não instala módulos no simulador.
2. **Nunca varrer o disco inteiro.** Só os locais conhecidos de `UserCfg.opt`, a raiz `InstalledPackagesPath` (`Community`, `Official\<loja>`) e o caminho que o usuário informar. Não seguir links para fora, a não ser para ler `manifest.json` e `layout.json` do alvo.
3. **Nunca decodificar BGL.** ADR-0007; DATA-006. A legalidade de ler arquivos do jogo para uso pessoal está indeterminada (R-10: o contrato de licença do MSFS 2020 não foi localizado); até o proprietário ler o contrato exibido na instalação ou loja, só metadados JSON/XML.
4. **Nada extraído vai para o repositório:** banco, inventário, impressão digital, relatórios e logs ficam fora do versionamento (`.gitignore`, CLAUDE.md). Exemplos de teste são sintéticos, em `tests/fixtures/`.
5. **Dado ausente fica marcado, nunca preenchido.** Divergência com o mundo real: vale o simulador (ADR-0001; DATA-038 a DATA-040).
6. **Rejeitar MSFS 2024** (NFR-042; R02 §4 regra 1).
7. **Sem escolha silenciosa de proveniência** (DATA-021).
8. **Sem caminho absoluto em artefato exportável:** relatórios e logs usam marcadores (`<InstalledPackagesPath>`, `<Community>`, `<Official>`); o caminho real fica só na configuração do usuário (R02 §4 regra 5). Nenhum dado pessoal em relatório.
9. **Sem contornar proteção ou criptografia:** add-ons protegidos (`BGL.fsarchive`) são vistos só pelo SimConnect (R02 §Q04).

### 3.2 Inventário frio

Executável sem o simulador. É barato e roda em cada inicialização do aplicativo (02 §7.1 passo 2).

#### 3.2.1 Localizar a instalação (DATA-008)

Procedimento (R02 §Q01; D4 de R02: `UserCfg.opt` mais escolha manual com validação):

1. Candidatos de `UserCfg.opt` da edição 2020, segundo guias da comunidade (não oficiais, resumo de busca): loja Microsoft/Xbox, `%LOCALAPPDATA%\Packages\Microsoft.FlightSimulator_8wekyb3d8bbwe\LocalCache\UserCfg.opt`; Steam, `%APPDATA%\Microsoft Flight Simulator\UserCfg.opt`. Os caminhos padrão **não foram verificados em fonte oficial**; o da Steam é o menos certo (R02 §6). Se o usuário já escolheu uma instalação antes, a escolha salva vem primeiro.
2. Ler do arquivo só a linha `InstalledPackagesPath "<caminho>"`. O `InstalledPackagesPath` prevalece sobre qualquer caminho padrão (instalação personalizada).
3. Validar que existem `Community`, `Official\<loja>\fs-base` e `Official\<loja>\fs-base-nav` (as subpastas de `Official` por loja são `OneStore` e `Steam`). O navdatareader exige esses três itens para reconhecer uma instalação (R02 §Q01).
4. Mais de um candidato válido (por exemplo 2020 e 2024 coexistindo, ou Store e Steam): **o usuário escolhe**, com os dados detectados exibidos. Nenhuma escolha automática. A diferenciação entre 2020 e 2024 por caminho não está documentada: a barreira final é a leitura de versão por SimConnect na extração quente (regra 6; `EXT_SIM_EDITION_MISMATCH`).
5. Nenhum candidato válido: o usuário informa `InstalledPackagesPath` manualmente, com a mesma validação.
6. Pastas em `AppData` podem ser junctions para outra unidade (R02 §Q01): a resolução do alvo é só para leitura.
7. A instalação escolhida é salva como preferência do usuário (`user_data.db`, Configuration Manager), não em `sim_ops.db`.

Categoria: COMPROVADO (estrutura, pelo navdatareader) / sem fonte oficial (caminhos padrão). Versão: 2020 confirmado para a estrutura.

#### 3.2.2 O que se lê

| Arquivo | Conteúdo usado | Observações |
|---|---|---|
| `manifest.json` (por pacote) | nome, versão, tipo de conteúdo, dependências | Os nomes das chaves não vêm de documentação oficial (a página `Project_Editor/Packages.htm` deu 404, R02 §Q02). O leitor tolera chave ausente e grava `null`; as chaves reais se confirmam numa instalação real |
| `layout.json` (por pacote) | SHA-256 do arquivo; número de entradas (`fileCount`); nomes de arquivo (só para casar com ICAO) | Que o arquivo lista tamanho e data vem de resumo de busca, não da página oficial. Não abrir os arquivos listados |
| `Content.xml` | `priority` e `active` por pacote; SHA-256 | **Localização do arquivo não especificada em R02**; hipótese de trabalho: mesma pasta do `UserCfg.opt`; a verificar |
| `UserCfg.opt` | `InstalledPackagesPath`; SHA-256 | não armazenar o conteúdo (pode ter dados locais) |

Regras de ordem e prioridade (R02 §Q02, EXPERIMENTAL): menor número carrega primeiro e o maior sobrepõe (Navigraph, SU10); omitir entradas `active=false`; pacotes com prioridade padrão podem não aparecer no arquivo; a regra mudou entre Sim Updates e há relatos conflitantes (alfabética, dependência, "o último vence"). **O aplicativo registra a prioridade lida quando existe, mas não reimplementa a precedência**: a verdade do aeroporto efetivo é a observação por SimConnect (R02 §5). Pacote ausente de `Content.xml`: `active=unknown`.

#### 3.2.3 Links e pacotes quebrados (R02 §Q09)

Cada entrada de `Community` e de `Official\<loja>` recebe `linkKind`: `Directory`, `Junction`, `Symlink` ou `Broken`. O inventário resolve o alvo só para ler `manifest.json` e `layout.json`, nunca modifica links (nem de gerenciadores de addons, como o MSFS Addons Linker). Link quebrado ou alvo em unidade ausente: alerta `EXT_LINK_BROKEN` ("pacote listado mas não montável"). Junctions funcionam e symlinks de diretório falham em alguns casos, segundo relatos (EXPERIMENTAL). O alvo do link não é gravado como caminho absoluto fora da configuração local.

#### 3.2.4 Classificação dos pacotes

- **Tipo de conteúdo:** a documentação 2020 lista `MISSION`, `AIRCRAFT`, `INSTRUMENTS`, `LIVERY`, `SCENERY`, `MISC` na definição de projeto (R02 §Q02); os valores gravados no `manifest.json` não estão confirmados. Pacote de tipo desconhecido é tratado como **relevante** para a detecção de mudança (regra conservadora).
- **Relevante para o ATC:** tipo `SCENERY`, `fs-base`, `fs-base-nav`, `asobo-airports-*`, tipo desconhecido, e o `Content.xml`. Mudança só em aeronave, livery ou instrumentos não afeta o banco e é ignorada (R02 §Q08).
- **Candidato a navdata de terceiros** (seção 3.11): pacote cujo nome corresponde a uma lista configurável de padrões (valor inicial proposto: `navigraph-*`, de R02 §Q09), sempre com confirmação do usuário.

#### 3.2.5 Resultado do inventário (DATA-008 a DATA-010, DATA-016)

`InstallInventory` (JSON, base R02 §4): `packagesRootKind` (`OneStore`, `Steam`, `Custom`, `Unknown`), `contentXmlSha256`, `userCfgSha256`, `packagesRootPathSha256`, `packages[]` com `name`, `area` (`Official`, `Community`, `Unknown`), `linkKind`, `manifestVersion`, `contentType`, `layoutSha256`, `fileCount`, `priority`, `active` (`true`, `false`, `unknown`), `thirdPartyNavdataCandidate`. O inventário lista **todos** os pacotes, separados por tipo (DATA-009). Pacotes oficiais e de terceiros distinguem-se por `area` (`Official` × `Community`); um pacote de terceiros também pode estar em `Official` (por exemplo a loja interna): a distinção fina é "a confirmar numa instalação real".

### 3.3 Impressão digital, atualidade do banco e reextração

#### 3.3.1 Impressão digital

Base: R02 §Q08; colunas: R09 §4.3 (`install_fingerprint`, `sim_package`).

| Componente | Coluna R09 | Cálculo |
|---|---|---|
| Edição | `extraction_run.sim_edition` | sempre `MSFS2020` (`CHECK`) |
| Build do simulador e do SimConnect | `sim_app_version`, `sim_app_build`, `simconnect_version`, `simconnect_build` | de `SIMCONNECT_RECV_OPEN` (doc 03 seção 3.3), os oito inteiros; igualdade apenas, sem interpretar (a correspondência build e Sim Update não foi verificada) |
| Tipo de raiz | `install_fingerprint.packages_root_kind` | seção 3.2.5 |
| `Content.xml` | `content_xml_sha256` | SHA-256 do arquivo |
| Conjunto de pacotes relevantes | `package_set_sha256` | SHA-256 sobre a lista ordenada (`area`, `name`) de `name`, `manifestVersion`, `layoutSha256` dos pacotes relevantes (3.2.4); ordenação canônica definida aqui |
| Cada pacote | `sim_package.*` | nome, área, tipo de link, versão, tipo, hash de `layout.json`, contagem, prioridade, ativo |
| `UserCfg.opt` e caminho | (sem coluna no R09) | hashes só para detectar troca de caminho; coluna sugerida no D04-08 |

Não se calcula hash de todos os arquivos nem de BGL (o `layout.json` já resume).

#### 3.3.2 Avaliação de atualidade

`DatabaseFreshness` (R09 §4.5 `IDatabaseHealth.Staleness`): `Fresh`, `PossiblyStale`, `StaleBySimUpdate`; mais `Unknown` (inventário impossível, com `EXT_INSTALL_NOT_FOUND`) e `NoDatabase` (nenhum banco gravado), ambos propostos aqui. Rótulos de interface: atual, possivelmente desatualizado, desatualizado (02 §7.1 passo 2).

| Condição | Resultado |
|---|---|
| Qualquer diferença em pacote relevante ou no hash de `Content.xml` | `PossiblyStale`, com `changedPackages[]` (`ADDED`, `REMOVED`, `CHANGED`) |
| Build do simulador diferente do da última extração | `StaleBySimUpdate` (prevalece sobre `PossiblyStale`) |
| Só aeronave, livery ou instrumentos mudaram | continua `Fresh` |
| Sem inventário possível | `Unknown` (o banco existente continua utilizável, sinalizado como não verificável) |

**Quando avaliar:** (1) a cada inicialização, só com o inventário frio (pacotes e `Content.xml`); (2) a cada conexão (`SimulatorVersionDetected`), comparando o build; (3) sob demanda (botão "verificar agora"); (4) verificação por amostra do aeroporto atual no início do voo (D04-05, seção 3.3.4). O requisito derivado "após cada Sim Update o banco passa a possivelmente desatualizado" (R02 §5) é atendido por (2).

O resultado vai para `DatabaseFreshnessEvaluated`; o Flight State `database` e o alerta "banco desatualizado" (02 §5) são alimentados por esse evento. Mudança de pacote exige `StartExtraction`: o aplicativo **só informa**, nunca reextrai sozinho.

#### 3.3.3 Reextração (DATA-015, DATA-018, NFR-026)

Modos (R09 `extraction_run.mode`): `FULL`, `INCREMENTAL`, `PARTIAL`.

| Modo | Escopo | Como |
|---|---|---|
| `FULL` | todos os aeroportos e navdata | banco novo no arquivo de preparação; troca por renomeação atômica depois de validado (ADR-0018). É o único caminho obrigatório quando o esquema muda (o banco operacional não migra) |
| `INCREMENTAL` | todos os aeroportos consultados; só o que mudou é gravado | o simulador não informa quais aeroportos cada pacote afeta e a proveniência é inferida: por isso a consulta é total e o ganho está na gravação e no histórico (D04-04). Cada aeroporto traz `content_hash`; diferenças geram `airport_change` (`ADDED`, `CHANGED`, `REMOVED`). Reconsultar só os aeroportos dos pacotes alterados exigiria atribuir aeroporto a pacote com certeza, o que não existe |
| `PARTIAL` | lista de ICAOs escolhida pelo usuário ou pelo diagnóstico | grava só esses aeroportos; usado após o diagnóstico e quando o ICAO não estava no banco |

Critério de aceitação (DATA-015): o banco depois de `INCREMENTAL` ou `PARTIAL` tem o mesmo conteúdo operacional que uma extração `FULL` nova, exceto metadados de execução. Verificação por fixture: comparar `content_hash` por aeroporto. Tempo e volume reais: **a medir no simulador** (ADR-0018).

O tempo da extração mundial e se ela é viável sem prejudicar o simulador são desconhecidos (R01 §Q07, R02 §Q06; o Little Navmap leva 10 a 15 minutos para cerca de 84.000 aeroportos no 2024, só indicativo e só 2024). Até a medição, não há retomada de execução interrompida na v1 (D04-07): interrupção reinicia a extração; revisar depois de medir.

#### 3.3.4 Verificação por amostra do aeroporto atual (D04-05)

No início do voo (e no máximo uma vez por aeroporto e sessão), o Extractor pede por `RequestFacilityData` o aeroporto onde a aeronave está, calcula o `content_hash` e compara com o do banco. Diferença: alerta "aeroporto do banco difere do simulador" (evento `DatabaseFreshnessEvaluated` com escopo `airport:ICAO`) e sugestão de `PARTIAL`. É consulta pontual, não laço (NFR-036), e cobre falhas da impressão digital por pacote (por exemplo, suposições sobre `layout.json` erradas, R02 §6). O banco não é alterado durante o voo.

### 3.4 Extração quente

**Pré-condições.** Instalação validada; `ISimConnectBridge` conectado; edição confirmada como 2020 (`SimulatorVersionDetected`); banco operacional não em uso por sessão ATC ativa (D04-07). Se o simulador responde a Facilities antes de um voo carregado: **não verificado** (validar); enquanto isso o estado `AwaitingSimulator` aguarda `Connected` e, se os pedidos falharem, tenta de novo em `SimRunning`.

**Sequência (por fase):**

1. **Versão e edição.** Gravar os oito inteiros e o nome do aplicativo em `extraction_run`. Edição 2024: `EXT_SIM_EDITION_MISMATCH` e `Failed`.
2. **Lista de ICAOs** (3.9): `RequestFacilitiesList(AIRPORT)`; checagem de plausibilidade; cadeia alternativa se necessária.
3. **Por aeroporto**, uma definição por seção (doc 03 seção 3.11.5: `FD_AIRPORT_HEADER`, `FD_RUNWAYS`, `FD_STARTS`, `FD_FREQUENCIES`, `FD_HELIPADS`, `FD_PROCEDURES`, `FD_TAXI`, `FD_JETWAYS`). Primeiro o cabeçalho (traz `N_*`); depois as seções; estado por seção comparando `received` com `N_*` (3.5).
4. **Normalizar e gravar** com o bloco de proveniência do R09 §4.2; calcular `content_hash` (hash do conteúdo normalizado, sem proveniência nem metadados de execução).
5. **Navdata** (3.10).
6. **Proveniência** por aeroporto (3.7).
7. **Validação:** contagens, duplicados, ausência de `NULL` sem lacuna correspondente (`DB_NULL_WITHOUT_GAP`, doc 13), integridade (`QuickCheck`, doc 13).
8. **Selar a execução e trocar o arquivo** (`Seal`, `SwapIn`). Falha ou cancelamento: descartar o arquivo de preparação; o banco anterior permanece.

**Controle de carga:** número de pedidos em voo, tamanho de lote e pausas: **a definir após medição** (valor inicial proposto: um pedido de dados por vez, a calibrar). O progresso é publicado em `ExtractionProgressReported` (aeroportos feitos e esperados, seção atual). Notas do beta da SU17 citam correção de travamento ao pedir NavData desconhecido (baixa confiança, resumo de busca; R01 §1 item 11): só pedir identificadores vindos de lista do próprio simulador ou da lista do usuário, tratando a ausência de resposta como `EXT_FACILITY_REQUEST_FAILED`, sem repetição em laço.

**Campos que a API 2020 não expõe** (por exemplo altitude e nível de transição, `IS_CLOSED`, `AIRLINE`, `HOLDING_PATTERN`, `VDGS`, todos só 2024, doc 03 seção 3.11.4) **não viram coluna**: entram como lacuna de execução em `data_gap` (`ABSENT_IN_SIM`, R09 §4.3 observação 1). Aprons, espaço aéreo e aeroportos fechados: `versão não verificada` para o 2020 por SimConnect (R02 §Q06); registrar como lacuna até teste.

### 3.5 Estados de disponibilidade e lacunas

Estados de dado (02 §9; ADR-0018): `PRESENT`, `ABSENT_IN_SIM`, `NOT_EXTRACTABLE`, `INCOMPLETE`, e `NOT_YET_EXTRACTED` (interno do banco: aeroporto previsto e ainda não consultado, usado em execuções parciais e interrompidas; não é um estado do simulador).

| Situação | Estado | Registro |
|---|---|---|
| Seção com `N_*` igual a 0 (o simulador não tem o dado) | `ABSENT_IN_SIM` | `airport_section_status` |
| Seção com recebido menor que `N_*` | `INCOMPLETE` | `airport_section_status` e `gaps` do aeroporto |
| Pedido sem resposta, rejeitado ou função não disponível no 2020 | `NOT_EXTRACTABLE` | idem; `data_gap` se global |
| Campo só 2024 | `ABSENT_IN_SIM` | `data_gap` (`scope=global`) |
| Proveniência por arquivo | `NOT_EXTRACTABLE` | `prov_file` sempre `NULL` com SimConnect; lacuna fixa da execução (R09 §4.2) |
| Navdata só por cache em raio | `INCOMPLETE` | `data_gap`, motivo `CACHE_RADIUS_ONLY` |

Regra de status da execução (proposta): `CompletedWithGaps` se houver algum `INCOMPLETE` ou `NOT_EXTRACTABLE` operacionalmente relevante; `ABSENT_IN_SIM` estrutural (campos só 2024, aeroporto sem dados de táxi) é registrado e **não** muda sozinho o status. O relatório identifica os aeroportos com dados incompletos (DATA-017).

### 3.6 Execução, estados e contrato `ExtractionRun`

#### 3.6.1 Estados

Nomes de R02 §4 (português) mapeados para identificadores em inglês (02 §9) e para `extraction_run.status` do R09.

| R02 | Fase (identificador) | `status` R09 |
|---|---|---|
| NaoIniciada | `NotStarted` | (sem linha) |
| InventarioFrio | `ColdInventory` | `Running` |
| AguardandoSimulador | `AwaitingSimulator` | `Running` |
| ExtracaoQuente | `HotExtraction` | `Running` |
| Validacao | `Validation` | `Running` |
| Concluida | `Completed` | `Completed` |
| ConcluidaComLacunas | `CompletedWithGaps` | `CompletedWithGaps` |
| Falhou | `Failed` | `Failed` |
| Cancelada | `Cancelled` | `Cancelled` |

Transições: `NotStarted` para `ColdInventory` em `StartExtraction`; `ColdInventory` para `AwaitingSimulator` com inventário e impressão digital prontos; `AwaitingSimulator` para `HotExtraction` quando a Bridge conecta e a edição é 2020; `HotExtraction` para `Validation` quando a lista termina; `Validation` para `Completed` ou `CompletedWithGaps` (regra de 3.5); qualquer fase ativa para `Cancelled` por `CancelExtraction` e para `Failed` por erro fatal (`EXT_INSTALL_NOT_FOUND`, `EXT_SIM_EDITION_MISMATCH`, `EXT_STAGING_VALIDATION_FAILED`, queda do simulador sem resposta). Cada mudança publica `ExtractionStateChanged`.

#### 3.6.2 Contrato

```json
{
  "runId": 0,
  "mode": "FULL|INCREMENTAL|PARTIAL",
  "status": "Running|Completed|CompletedWithGaps|Failed|Cancelled",
  "phase": "NotStarted|ColdInventory|AwaitingSimulator|HotExtraction|Validation",
  "startedUtc": "ISO-8601", "finishedUtc": null,
  "simEdition": "MSFS2020",
  "sim": { "appVersion": "", "appBuild": "", "simConnectVersion": "", "simConnectBuild": "" },
  "toolVersion": "",
  "fingerprintId": 0,
  "installFingerprint": {
    "packagesRootKind": "OneStore|Steam|Custom|Unknown",
    "contentXmlSha256": "", "packageSetSha256": "",
    "packages": [ { "name": "", "area": "Official|Community|Unknown", "linkKind": "Directory|Junction|Symlink|Broken",
                    "manifestVersion": null, "contentType": null, "layoutSha256": null, "fileCount": 0,
                    "priority": null, "active": "true|false|unknown" } ]
  },
  "airportsExpected": null, "airportsExtracted": 0,
  "airportListSource": "WORLD_LIST|SUBSCRIBE_ACCUMULATED|USER_LIST|MIXED",
  "gaps": [ { "scope": "airport:ICAO|global", "field": "", "state": "ABSENT_IN_SIM|NOT_EXTRACTABLE|INCOMPLETE", "reason": "" } ],
  "notes": ""
}
```

#### 3.6.3 Alinhamento com R09 §4.3

| Campo do contrato | Coluna do R09 | Observação |
|---|---|---|
| `runId` | `extraction_run.run_id` INTEGER | R02 usava GUID: adotado o inteiro (D04-01) |
| `mode`, `status`, `startedUtc`, `finishedUtc` | `mode`, `status`, `started_utc`, `finished_utc` | `Running` só no R09 |
| `simEdition` | `sim_edition` (`CHECK = 'MSFS2020'`) | |
| `sim.*` | `sim_app_version`, `sim_app_build`, `simconnect_version`, `simconnect_build` | |
| `toolVersion`, `fingerprintId` | `tool_version`, `fingerprint_id` | |
| `airportsExpected`, `airportsExtracted` | `airports_expected`, `airports_extracted` | `airportsExpected` nulo se a lista mundial não for confiável |
| `installFingerprint.*` | `install_fingerprint.packages_root_kind`, `content_xml_sha256`, `package_set_sha256` | |
| `packages[]` | `sim_package.name`, `area`, `link_kind`, `manifest_version`, `content_type`, `layout_sha256`, `file_count`, `priority`, `active` | `data_source = SIM_PACKAGE_METADATA`; `prov_file` = caminho relativo do manifesto |
| `gaps[]` | `data_gap.scope`, `field`, `state`, `reason` | |
| `phase`, `airportListSource` | sem coluna | `phase` é de memória; `airportListSource` em `notes` até haver coluna (D04-08) |

### 3.7 Proveniência

O SimConnect **não informa** o pacote de origem (R02 §Q07; INDISPONÍVEL, verificação limitada às páginas lidas). A proveniência por pacote é **inferida**, com nível de confiança, e confirmada pelo usuário quando ambígua.

**Bloco por registro** (R09 §4.2), com o equivalente de R02 §4:

| R02 (`recordProvenance`) | Coluna R09 | Valores |
|---|---|---|
| `dataSource` | `data_source` | `SIMCONNECT_FACILITIES` ou `SIM_PACKAGE_METADATA` |
| `runId` | `run_id` | |
| (simulador) | `sim_build` | build da execução, desnormalizado |
| (tipo) | `facility_type` | `AIRPORT`, `RUNWAY`, `TAXI_POINT` ... |
| `inferredPackage` | `prov_package` | nulo = desconhecido |
| (arquivo) | `prov_file` | reservado, sempre nulo com SimConnect |
| `confidence` | `prov_confidence` | `USER_CONFIRMED`, `HIGH`, `MEDIUM`, `LOW`, `UNKNOWN` |
| `thirdPartyNavdata` | `third_party_navdata` | 0 ou 1 (rótulo `TERCEIROS_NO_SIMULADOR`) |
| (lacunas) | `gaps` | JSON campo para estado |
| `packageCandidates` | **sem coluna** | candidatos com prioridade, versão e data; coluna `prov_candidates` no aeroporto sugerida (D04-08); filhos copiam `prov_package`, `prov_confidence`, `third_party_navdata` do aeroporto |

**Níveis (R02 §Q07):** `USER_CONFIRMED` (diagnóstico confirmado pelo usuário); `HIGH` (depois da desativação de teste, o hash do aeroporto muda exatamente com um pacote); `MEDIUM` (um único pacote ativo cujo nome, `manifest.json` ou nomes em `layout.json` citam o ICAO, ou pacote `SCENERY` sem outro candidato); `LOW` (vários candidatos, ordenados por prioridade de `Content.xml`); `UNKNOWN` (nenhum critério; nunca escolher em silêncio).

Pseudocódigo:

```text
InferProvenance(icao, region):
  if confirmation exists in prov_confirmation and still valid  -> (pkg, USER_CONFIRMED)
  candidates = active-or-unknown packages (SCENERY or unknown type) that cite icao
  if diagnosis for icao concluded one package              -> (pkg, HIGH)
  if candidates.count == 1                                  -> (candidates[0], MEDIUM)
  if candidates.count  > 1                                  -> (null, LOW)  // lista ordenada por prioridade
  else                                                      -> (null, UNKNOWN) // sem pacote de addon identificado
```

Com `UNKNOWN` e lista vazia, a interface diz "sem pacote de addon identificado" e **não** afirma que o aeroporto é do conteúdo base: o simulador não informa isso. Isto vale para a maioria dos aeroportos padrão. DATA-013 se cumpre porque todo registro tem os campos preenchidos ou marcados como desconhecidos.

**Conflito entre padrão e addon (DATA-016) e aeroporto modificado (DATA-003):** com BGL fora do escopo e sem campo de pacote no SimConnect, só se identifica conflito *potencial* (mais de um pacote de cenário que pode cobrir o ICAO) e conflito *observado* (diferença do hash em teste de desativação). Princípio: **conflito = candidato; efetivo = confirmado** (R02 §5). Cobertura limitada aos pacotes cujos metadados citam o ICAO; os demais ficam `UNKNOWN`. O relatório de inventário lista, por aeroporto, os candidatos e o tipo (potencial ou observado). Versões diferentes de um cenário (DATA-004) distinguem-se por `manifest_version` e `layout_sha256`.

**Persistência da confirmação:** `prov_confirmation(icao, region, package, confirmed_utc, run_id_at_confirmation, note)` em `user_data.db` (R09 §4.4). A confirmação é reaplicada nas execuções seguintes enquanto o pacote existir e estiver ativo; se o `content_hash` do aeroporto mudar, o aplicativo pede nova verificação. Para isso é preciso guardar o hash na confirmação: coluna `content_hash_at_confirmation` sugerida (D04-08).

### 3.8 Procedimento de diagnóstico de proveniência com o usuário (R02 §Q10; DATA-021)

**Gatilho:** sempre iniciado pelo usuário, nunca automático, a partir de um aeroporto com `prov_confidence` `LOW` ou `UNKNOWN` com candidatos. O aplicativo **nunca** altera pacotes, links ou `Content.xml`: o usuário faz as mudanças na própria instalação, pelo gerenciador de conteúdo do simulador ou removendo temporariamente o link da `Community`. Sem contornar nenhuma proteção.

`DiagnosisSession`, estados e passos:

| Estado | O que acontece |
|---|---|
| `Proposed` | O aplicativo mostra o aeroporto, a impressão digital dos dados extraídos (contagens de pistas, frequências, pontos, caminhos e estacionamentos, e o `content_hash`) e os candidatos com prioridade, versão e data (pela inferência de 3.7) |
| `AwaitingUserDeactivation(k)` | O usuário desativa o candidato k (começando pelo de maior prioridade) e reinicia o simulador |
| `Reextracting` | Ao reconectar, o aplicativo reextrai **só esse aeroporto** em modo de diagnóstico: resultado comparado e **descartado**, nunca gravado no banco operacional (D04-06) |
| `Compared` | Hash mudou: o candidato era o vigente; hash igual: o candidato não era o vigente. Passa ao candidato seguinte ou conclui |
| `AwaitingConfirmation` | O aplicativo mostra o resultado e pergunta qual pacote o usuário confirma |
| `Confirmed` | Grava `prov_confirmation` (`origem=CONFIRMADO_PELO_USUARIO`, data, build) e emite `ProvenanceConfirmed` |
| `Unresolved` | O usuário não confirma: o aeroporto fica `ORIGEM_DESCONHECIDA` (`UNKNOWN`) e o ATC continua usando os dados extraídos do simulador (que são os ativos), sem alegar pacote. Nenhuma fonte é escolhida em silêncio |
| `Restoring` | O usuário reativa o(s) pacote(s) e reinicia; uma extração `PARTIAL` do aeroporto restaura o estado e confere que o hash voltou ao original. Se não voltou: alerta |

Comparação opcional de paridade com ferramenta de terceiros (executada pelo usuário; GPL, sem embutir código) fica como segundo parecer, decisão do usuário (R02 §Q10 passo 5). Categoria: POSSÍVEL; depende de teste real.

Casos de borda: desativar um candidato pode revelar o seguinte candidato (a mudança de hash só diz que o desativado era vigente, não qual o substitui); simulador reiniciado exige reconexão (NFR-022, doc 03); desativação de pacote de terceiros pode afetar também o navdata (3.11).

### 3.9 Lista mundial de aeroportos truncada (Q-14, ADR-0007)

**Risco.** Relatos (dez/2020 a mai/2023, sem correção registrada) de `RequestFacilitiesList`/`SubscribeToFacilities` devolvendo cerca de 1.243 aeroportos repetidos cerca de 30 vezes em vez de cerca de 40.000 (R02 §1 item 3). EXPERIMENTAL; não reproduzido. Documento funciona nos dois resultados do teste.

**Detecção (a cada extração):**

1. Contar itens, deduplicar por (`ICAO`, `REGION`) e contar duplicados.
2. Comparar com a contagem de controle: ordem de cerca de 40.000 no 2020 (R01 §Q07; o Little Navmap cita cerca de 42.000, R02 §Q04). Limiar de alerta ("muito menor") e razão de duplicação em massa: **a definir após medição** (R02 §5 não traz número).
3. Em suspeita: `EXT_AIRPORT_LIST_TRUNCATED`; não declarar a extração `Completed` com cobertura mundial; `airportsExpected` nulo.

**Fonte alternativa de ICAOs, sempre dentro do simulador (cadeia, D04-03; R02 §Q06):**

| Ordem | Fonte | Observação |
|---|---|---|
| S1 | `RequestFacilitiesList` (AIRPORT) global | padrão; plausível: segue normal |
| S2 | `SubscribeToFacilities` (e variantes `_EX1`, que restringem à reality bubble): lista acumulada à medida que o usuário percorre regiões (por voo ou reposicionamento pela interface do próprio simulador) | cobertura cresce por observação; o aplicativo mostra o que já cobriu. O próprio aplicativo **não** move a aeronave (nenhum comando de posicionamento está na lista permitida, doc 03 seção 3.12) |
| S3 | Lista de ICAOs fornecida pelo usuário (os aeroportos que pretende voar) | os identificadores só dizem **o que consultar**; o conteúdo vem do simulador. ICAO sem resposta vira `EXT_FACILITY_REQUEST_FAILED` e lacuna; nunca se cria um aeroporto. Só funciona se `RequestFacilityData` responde fora da área carregada (Q-14 item 2) |

Uso: S1; se truncada, S2 e S3 combinados (`airportListSource=MIXED`). O banco resultante carrega a lacuna global (`scope=global`, `field=airport_list`, `INCOMPLETE`, motivo `LIST_TRUNCATED_ALT_SOURCE`). Em voo, um aeroporto fora do banco gera aviso de que ele precisa de `PARTIAL` (o banco operacional não é escrito durante o voo).

**Matriz de resultados do teste (Q-14), válida na Fase 1/2:**

| Resultado do teste | Conduta |
|---|---|
| Lista mundial íntegra, `RequestFacilityData` responde em qualquer lugar, dados refletem o addon | S1 apenas; S2 e S3 permanecem disponíveis |
| Lista truncada | S2 e S3; alerta; cobertura declarada |
| `RequestFacilityData` só responde na área carregada | extração por região; cobertura por acumulação; aviso ao usuário |
| Dados não refletem addon ativo ou protegido | ADR-0007 volta a "proposta" (regra do preâmbulo dos ADRs) e o arquiteto-chefe reabre a decisão; este documento não propõe BGL (R-10, DATA-006) |

### 3.10 Navdata (VOR, NDB, waypoints, aerovias)

Só aeroportos são listados no mundo todo. VOR, NDB e waypoints vêm de **cache em raio** em torno da aeronave (mínimo a reality bubble; para VOR/NDB pode passar de 200 milhas); enumerar todo o navdata exige outra estratégia (R01 §1 item 6 e §Q07). Se o cache reflete o addon: sem documentação, teste.

Tratamento proposto (POSSÍVEL, a validar):

1. Pedir por tipo de lista (`VOR`, `NDB`, `WAYPOINT`) e por `SubscribeToFacilities`; detalhar por `RequestFacilityData` e, para desambiguar, a variante `_EX1` com `Type` ('V', 'N', 'W').
2. Aerovias: pelos filhos `ROUTE` dos waypoints (`N_ROUTES`).
3. Cobertura declarada como `INCOMPLETE` (`CACHE_RADIUS_ONLY`) até o teste mostrar que a lista cobre o mundo.
4. Acumular entre execuções por observação do que o cache entrega (S2), sem mover a aeronave.
5. Procedimentos (SID, STAR, aproximações) vêm dos dados do aeroporto (`APPROACH`, `DEPARTURE`, `ARRIVAL`, pernas com campos `FIX_*`) e não dependem do cache de navdata (ADR-0015: só o que existe nos dados do simulador).

A unidade de `FREQUENCY` de VOR/NDB não foi informada pela página: gravar o valor bruto e `frequency_unit_known=0` (R09 §4.3).

### 3.11 Navdata de terceiros instalado como pacote (Q-13)

**Fato (R02 §Q09, ASSINATURA para o conteúdo da Navigraph).** O pacote é carregado por `Content.xml`, com prioridade que o faz prevalecer sobre `fs-base-nav`. É conteúdo que o simulador de fato usa; é também dado AIRAC real trazido pelo usuário para dentro do simulador. **Decisão do proprietário pendente** (Q-13, `Decisões pendentes`). O documento funciona nos dois casos:

| | `AcceptLabeled` (proposta de R02) | `ExcludeThirdPartyNavdata` |
|---|---|---|
| O que muda | os dados entram como "o que o simulador usa" | os registros das classes de navdata não são gravados |
| Gravação | `third_party_navdata = 1` nas classes de navdata quando há pacote candidato ativo; pacote nomeado em `prov_package`; ciclo se o `manifest.json` informar | registros descartados e lacuna `NOT_EXTRACTABLE`, motivo `EXCLUDED_THIRD_PARTY_NAVDATA` |
| Efeito no ATC | procedimentos e fixos disponíveis; origem rotulada na interface e nos logs | sem os procedimentos dessas classes: o ATC responde "unable" ou vetor (ADR-0015) |
| Como obter dados base | n/a | o usuário desativa o pacote no gerenciador de conteúdo do simulador e reextrai |

Regras comuns:

- Como o SimConnect não informa pacote por registro, o rótulo é **por classe**: `third_party_navdata=1` significa "há pacote de navdata de terceiros ativo que pode ter originado este registro", não prova de origem. Classes iniciais: VOR, NDB, WAYPOINT, ROUTE, DEPARTURE, ARRIVAL, APPROACH e descendentes; ampliar (por exemplo `FREQUENCY`, campos ILS de `RUNWAY`) se o teste de desativação mostrar impacto.
- Rótulo de origem de 02 §9: o dado continua `SIMULATOR`; a marca `TERCEIROS_NO_SIMULADOR` é complementar. `EXTERNAL` não se aplica (é para cartas e tráfego). Confirmação com o arquiteto-chefe (pendência P04-04).
- Sem decisão do proprietário, o extrator opera como `AcceptLabeled`, que é o único modo que não descarta dado do simulador nem bloqueia a extração; a interface exibe o rótulo e a troca de política exige reextração.
- Nunca se baixa nem se complementa AIRAC por conta própria (DATA-039).
- Detecção do pacote: lista configurável de padrões de nome (valor inicial proposto `navigraph-*`) mais confirmação do usuário.

### 3.12 Fonte de cada dado (DATA-005, DATA-011, DATA-036, DATA-037)

| Dado | Fonte interna | Versão / categoria |
|---|---|---|
| Aeroportos, pistas, cabeceiras (por pistas e filhos de pavimento), frequências, helipads, starts | SimConnect Facilities | 2020 confirmado; DOCUMENTADO |
| Táxi: pontos, caminhos, nomes, estacionamentos, jetways | SimConnect Facilities (TAXI_*, JETWAY) | 2020 confirmado; referencial e índices a validar (Q-15) |
| Procedimentos (SID, STAR, aproximações) | SimConnect Facilities (APPROACH, DEPARTURE, ARRIVAL e pernas) | 2020 confirmado |
| VOR, NDB, waypoints, rotas | SimConnect Facilities, cache em raio | 2020 confirmado; cobertura limitada (3.10) |
| Pavimento, luzes de aproximação, VASI | SimConnect Facilities (PAVEMENT, APPROACHLIGHTS, VASI) | SDK 0.23.0 |
| Nomes, versões, tipos e prioridades de pacote | `manifest.json`, `layout.json`, `Content.xml` | EXPERIMENTAL (formato por comunidade) |
| Versão do simulador | `SIMCONNECT_RECV_OPEN` | DOCUMENTADO; 2020 confirmado |
| Espaço aéreo, setores, fronteiras | **nenhuma** via SimConnect (INDISPONÍVEL) | ADR-0010 |
| Altitude e nível de transição, aeroporto fechado, cidade e país | **nenhuma** no 2020 (só 2024) | `ABSENT_IN_SIM` |
| Aprons | versão não verificada no 2020 | lacuna até teste |

Demais tipos (DATA-036, DATA-037): `HELIPAD`, `START`, `JETWAY`, `PAVEMENT`, `APPROACHLIGHTS`, `VASI` entram na extração (tabelas de R09 §4.3). Qualquer elemento novo usado pelo ATC precisa de fonte interna documentada nesta tabela. Nenhuma fonte externa ao simulador aparece (DATA-005).

### 3.13 Interfaces, eventos e códigos `EXT_`

**Interface** (pseudocódigo, base R02 §4):

```text
interface ISimulatorContentExtractor
  LocateInstallation() -> InstallCandidates               // nunca escreve; nunca varre o disco
  SelectInstallation(candidateId | manualPath) -> InstallSelection
  BuildInstallInventory(root) -> InstallInventory
  BuildInstallFingerprint(inventory) -> InstallFingerprint
  EvaluateFreshness(stored, current, simBuild?) -> FreshnessResult   // Fresh | PossiblyStale | StaleBySimUpdate | Unknown | NoDatabase, changedPackages[]
  StartExtraction(ExtractionRequest) -> ExtractionRunHandle         // modo, ICAOs, política de navdata
  CancelExtraction(runId)
  StartProvenanceDiagnosis(icao, region) -> DiagnosisSession
  AdvanceDiagnosis(sessionId, userAction)
  ConfirmProvenance(icao, region, package)
```

**Eventos** (envelope de 02 §4; `stateVersion` nulo, por serem eventos de observação, ver pendência P04-05):

| Evento | Payload (resumo) |
|---|---|
| `InstallInventoryCompleted` | `packagesRootKind`, contagens por tipo e área, alertas (`EXT_LINK_BROKEN`) |
| `DatabaseFreshnessEvaluated` | `freshness`, `scope` (`global` ou `airport:ICAO`), `changedPackages[]` |
| `ExtractionStateChanged` | `runId`, `phase`, `status` |
| `ExtractionProgressReported` | `runId`, aeroportos feitos e esperados, seção atual |
| `ExtractionCompleted` | `runId`, `status`, resumo de lacunas |
| `ProvenanceAmbiguityDetected` | `icao`, `region`, candidatos |
| `ProvenanceConfirmed` | `icao`, `region`, `package` |

**Códigos** (de R02 §4, convertidos ao formato de 02 §8):

| Código | Situação |
|---|---|
| `EXT_INSTALL_NOT_FOUND` | nenhum candidato válido |
| `EXT_MULTIPLE_INSTALLS_AMBIGUOUS` | mais de uma instalação; o usuário escolhe |
| `EXT_PACKAGES_ROOT_INVALID` | `InstalledPackagesPath` sem `Community` ou `fs-base` ou `fs-base-nav`; também falha de leitura de `UserCfg.opt` |
| `EXT_SIM_NOT_RUNNING` | simulador não conectado (causa: `SIM_NOT_RUNNING`) |
| `EXT_SIM_EDITION_MISMATCH` | edição 2024 ou desconhecida (causa: `SIM_EDITION_MISMATCH`) |
| `EXT_AIRPORT_LIST_TRUNCATED` | lista com poucos itens ou duplicados em massa |
| `EXT_FACILITY_REQUEST_FAILED` | pedido sem resposta ou rejeitado (causa: `SIM_*`) |
| `EXT_LINK_BROKEN` | pacote listado, mas não montável |
| `EXT_PROVENANCE_AMBIGUOUS` | mais de um candidato plausível |
| `EXT_METADATA_UNREADABLE` | `manifest.json`, `layout.json` ou `Content.xml` ilegível ou de formato inesperado (registrar como `null`, não parar) |
| `EXT_CONTENT_XML_NOT_FOUND` | `Content.xml` não localizado (prioridade e `active` ficam `unknown`) |
| `EXT_SECTION_INCOMPLETE` | recebido menor que `N_*` esperado |
| `EXT_STAGING_VALIDATION_FAILED` | validação do arquivo de preparação falhou; troca não ocorre |
| `EXT_THIRD_PARTY_NAVDATA_ACTIVE` | pacote candidato ativo (aviso; efeito conforme a política) |
| `EXT_DIAGNOSIS_INCONCLUSIVE` | diagnóstico sem conclusão |
| `EXT_SOURCE_NOT_ALLOWED` | tentativa de gravar dado sem origem no simulador (par do `DB_FOREIGN_SOURCE_REJECTED` do doc 13) |

### 3.14 Regras de validação (R02 §4, ampliadas)

1. Rejeitar extração de MSFS 2024.
2. Deduplicar (`ICAO`, `REGION`) e contar duplicados (sinal do bug da lista).
3. Todo campo ausente da API recebe estado explícito, nunca valor padrão.
4. Nenhum dado de carta ou de fonte externa entra no banco operacional.
5. Relatórios sem caminho absoluto e sem dados pessoais.
6. Nada extraído da instalação vai para o repositório.
7. `prov_file` nulo e lacuna fixa; `data_source` só `SIMCONNECT_FACILITIES` ou `SIM_PACKAGE_METADATA`.
8. Nenhuma escrita fora do arquivo de preparação do banco operacional e fora de `prov_confirmation` em `user_data.db`.
9. Extração de diagnóstico nunca chega ao banco operacional.
10. Troca do banco operacional só por renomeação atômica após validação (ADR-0018).

## 4. Diagramas

### 4.1 Fluxo de extração e exportação

```mermaid
flowchart TD
    A["Usuario pede preparar a base"] --> B["Localizar UserCfg.opt da edicao 2020"]
    B --> C{"Instalacao valida encontrada?"}
    C -- "nao" --> C1["Usuario informa InstalledPackagesPath"] --> D
    C -- "varias" --> C2["Usuario escolhe a instalacao"] --> D
    C -- "uma" --> D["Validar Community, Official e fs-base, fs-base-nav"]
    D --> E["Inventario frio: pacotes, manifest, layout, Content.xml, tipo de link"]
    E --> F["Impressao digital da instalacao"]
    F --> G{"Simulador conectado?"}
    G -- "nao" --> G1["Aguardar e instruir o usuario"] --> G
    G -- "sim" --> H["Ler versao e build via RECV_OPEN"]
    H --> H1{"Edicao e MSFS 2020?"}
    H1 -- "nao" --> H2["EXT_SIM_EDITION_MISMATCH: Failed"]
    H1 -- "sim" --> I["Lista de ICAOs: RequestFacilitiesList"]
    I --> J{"Lista plausivel?"}
    J -- "nao" --> J1["EXT_AIRPORT_LIST_TRUNCATED: inscricao acumulada e lista do usuario"] --> K
    J -- "sim" --> K["Para cada aeroporto: RequestFacilityData por secao"]
    K --> L["Normalizar e gravar no arquivo de preparacao com estado por secao"]
    L --> M["Inferir proveniencia e confianca"]
    M --> N{"Origem ambigua?"}
    N -- "sim" --> O["Oferecer diagnostico com o usuario"] --> P
    N -- "nao" --> P["Navdata em cache, validacao e relatorio de lacunas"]
    P --> Q{"Validacao passou?"}
    Q -- "nao" --> Q1["Descartar preparacao: banco atual intacto"]
    Q -- "sim" --> R["Selar ExtractionRun e trocar o arquivo por renomeacao atomica"]
    R --> S["Comparar impressao digital a cada inicializacao e conexao"]
```

### 4.2 Fluxo de atualização e reextração

```mermaid
flowchart TD
    A["Inicializacao ou conexao do simulador"] --> B["Inventario frio e impressao digital atual"]
    B --> C{"Existe banco?"}
    C -- "nao" --> C1["Freshness NoDatabase: oferecer extracao FULL"]
    C -- "sim" --> D["Comparar com a ultima execucao concluida"]
    D --> E{"Build do simulador mudou?"}
    E -- "sim" --> F["StaleBySimUpdate"]
    E -- "nao" --> G{"Pacote relevante ou Content.xml mudou?"}
    G -- "sim" --> H["PossiblyStale com changedPackages"]
    G -- "nao" --> I["Fresh"]
    F --> J["Alerta e oferta de reextracao"]
    H --> J
    J --> K{"Usuario aceita?"}
    K -- "nao" --> K1["Banco segue em uso com alerta visivel"]
    K -- "sim" --> L{"Modo"}
    L -- "esquema novo ou build novo" --> M["FULL em arquivo de preparacao"]
    L -- "pacotes alterados" --> N["INCREMENTAL: reconsultar tudo, gravar o que mudou"]
    L -- "ICAOs escolhidos" --> O["PARTIAL"]
    M --> P["Validar e trocar por renomeacao atomica"]
    N --> P
    O --> P
    P --> Q["Registrar airport_change e nova impressao digital"]
    Q --> R["Reaplicar confirmacoes de proveniencia validas"]
    I --> S["Verificacao por amostra do aeroporto atual no inicio do voo"]
    S --> T{"content_hash igual?"}
    T -- "nao" --> U["Alerta do aeroporto e oferta de PARTIAL"]
    T -- "sim" --> V["Segue"]
```

### 4.3 Estados da execução de extração

```mermaid
stateDiagram-v2
    [*] --> NotStarted
    NotStarted --> ColdInventory: StartExtraction
    ColdInventory --> AwaitingSimulator: inventario e impressao digital prontos
    AwaitingSimulator --> HotExtraction: Bridge conectada e edicao 2020
    HotExtraction --> Validation: lista concluida
    Validation --> Completed: sem lacunas relevantes
    Validation --> CompletedWithGaps: INCOMPLETE ou NOT_EXTRACTABLE
    ColdInventory --> Failed: instalacao invalida
    AwaitingSimulator --> Failed: edicao 2024
    HotExtraction --> Failed: erro fatal ou simulador perdido
    Validation --> Failed: validacao falhou
    ColdInventory --> Cancelled: CancelExtraction
    AwaitingSimulator --> Cancelled: CancelExtraction
    HotExtraction --> Cancelled: CancelExtraction
    Completed --> [*]
    CompletedWithGaps --> [*]
    Failed --> [*]
    Cancelled --> [*]
```

### 4.4 Diagnóstico de proveniência

```mermaid
sequenceDiagram
    participant U as Usuario
    participant X as Extractor
    participant S as Simulador
    X->>U: aeroporto, impressao digital, candidatos
    U->>S: desativa o candidato k e reinicia
    S-->>X: reconexao
    X->>S: reextrair so o aeroporto, modo diagnostico
    X->>X: comparar content_hash e descartar o resultado
    alt hash mudou
        X->>U: candidato k era o vigente
    else hash igual
        X->>U: candidato k nao era o vigente
    end
    U->>X: confirma um pacote ou nao confirma
    X->>X: grava prov_confirmation ou mantem UNKNOWN
    U->>S: reativa o pacote e reinicia
    X->>S: PARTIAL do aeroporto e conferencia do hash original
```

## 5. Critérios de aceitação

Todos com fixtures sintéticas e redistribuíveis em `tests/fixtures/` (pastas de pacote com `manifest.json`, `layout.json`, `Content.xml` sintéticos) e uma Bridge dublê que devolve aeroportos sintéticos. Itens marcados "M" exigem o simulador real.

| Funcionalidade | Critério | Requisitos |
|---|---|---|
| Fonte única | Toda entidade operacional de uma sessão tem origem registrada no simulador; nenhum módulo operacional lê dado aeroportuário de fonte que não seja o simulador (revisão e teste com rede monitorada); a extração e o motor não acessam a rede | FR-008, DATA-002, DATA-019, DATA-022 a DATA-024, DATA-039 |
| Sem bases reais | Revisão de dependências confirma que nenhum módulo acessa base aeronáutica do mundo real; fixture sem determinada frequência a reporta como indisponível; fixture com valor diferente do real usa o do simulador | DATA-023, DATA-038, DATA-040 |
| Etapa de preparação | Nenhum atalho de configuração introduz dados que não venham da instalação; executada sobre instalação de fixture, a ferramenta produz banco local consultável | NFR-004, DATA-007 |
| Instalação e pacotes | Em fixtures das modalidades suportadas, os diretórios `Official` e `Community` são localizados; o inventário lista todos os pacotes, por tipo e área; nenhuma gravação na instalação; nenhuma varredura fora das raízes | DATA-008, DATA-009 |
| Prioridade e ativos | Em fixture com dois pacotes do mesmo aeroporto, o inventário indica qual está ativo e, se determinável, a ordem (`priority`, `active`); a regra de precedência não é reimplementada | DATA-010 |
| Versões e addon | Duas versões de um pacote de fixture são distinguidas; com addon instalado o inventário indica o aeroporto como modificado e o pacote candidato; conflito aparece como potencial no relatório | DATA-003, DATA-004, DATA-016 |
| Addon prevalece | Com addon ativo sobre aeroporto padrão, o banco e a representação usam os elementos do addon (M) | DATA-001, DATA-020 |
| Dados do simulador | A extração de região de teste produz aeroportos, identificadores, coordenadas, elevação, pistas, cabeceiras, dimensões, frequências, auxílios, pontos de navegação, procedimentos, táxi, estacionamentos e gates conferidos por amostragem contra o simulador (M; tolerância a definir na Fase 0) | DATA-011, DATA-025 a DATA-035 |
| Tipos adicionais | Este documento lista os demais tipos obtidos, com fonte interna, e cada um é conferido em amostra | DATA-036, DATA-037 |
| Proveniência | Todo registro operacional do banco de teste tem os campos de proveniência preenchidos ou marcados como desconhecidos | DATA-013 |
| Metadados da extração | O banco informa a versão do simulador, a data e hora da última extração, a lista de pacotes analisados (igual ao inventário da fixture) e a versão dos pacotes (ou "desconhecida") | DATA-046 a DATA-049 |
| Lacunas | Aeroporto de fixture incompleto tem itens faltantes com o estado correto (`ABSENT_IN_SIM`, `INCOMPLETE`, `NOT_EXTRACTABLE`) e aparece na lista de aeroportos incompletos | DATA-017 |
| Detecção de mudança | Adicionar, remover ou alterar um pacote de fixture é detectado na verificação seguinte e marca o banco como possivelmente desatualizado; a interface o indica | DATA-014, DATA-052, NFR-026 |
| Reextração | Depois de instalar um pacote de fixture, o usuário dispara a reextração e o banco reflete o pacote; `INCREMENTAL` e `PARTIAL` produzem banco igual ao de uma extração `FULL` nova | DATA-015, DATA-018 |
| Diagnóstico | Em fixture ambígua, o sistema apresenta o diagnóstico e só usa uma fonte depois da escolha do usuário; sem confirmação o aeroporto fica `UNKNOWN` | DATA-021 |
| BGL | ADR-0007 registra a decisão de não ler BGL, com alternativas, permissão (R-10), limitações e riscos | DATA-006 |
| Fontes internas combinadas | A seção 3.12 e o ADR-0007 registram quais dados vêm de cada fonte interna, e nenhuma fonte externa aparece | DATA-005 |
| Edição | Extração de MSFS 2024 é rejeitada; toda função usada tem compatibilidade 2020 registrada | NFR-042 |
| Lista truncada | Com Bridge dublê que devolve lista truncada e duplicada, a extração marca `EXT_AIRPORT_LIST_TRUNCATED` e usa a cadeia S2 e S3 | (apoia DATA-025) |
| Navdata de terceiros | Com fixture de pacote `navigraph-*`, `AcceptLabeled` grava `third_party_navdata=1` nas classes; `ExcludeThirdPartyNavdata` descarta as classes e registra a lacuna | (apoia DATA-005, Q-13) |

## 6. Itens a validar no simulador real

| Item | Fase |
|---|---|
| Q-14: `RequestFacilitiesList` devolve ~40.000 aeroportos únicos? `RequestFacilityData` responde fora da área carregada? Dados refletem addon ativo e protegido? | 1 e 2 |
| Se o simulador responde a Facilities antes de um voo carregado | 1 e 2 |
| Tempo real e volume da extração mundial; carga sobre o simulador (D04-07) | 2 |
| Localização padrão de `UserCfg.opt` (Steam é a menos certa) e de `Content.xml`; coexistência de 2020 e 2024 | 2 |
| Regra de precedência de `Content.xml` na build atual; `priority`, `active` e pacotes ausentes do arquivo | 2 |
| Chaves reais de `manifest.json` e `layout.json`; tipo de conteúdo; se `layout.json` traz tamanho e data confiáveis | 2 |
| Junction × symlink com pacotes do 2020 | 2 |
| Existência de aprons, espaço aéreo e aeroporto fechado por SimConnect no 2020 | 2 |
| Cobertura do cache de navdata e se reflete o addon (3.10) | 2 |
| Mapeamento entre build de `RECV_OPEN` e Sim Update; valores que identificam a edição 2024 | 1 |
| Teste de desativação: o hash do aeroporto muda ao desativar o pacote vigente (3.8) | 2 |
| Efeito de pacote de navdata de terceiros nas classes (3.11), com pacote real | 2 |
| Valores das enumerações de Facilities (`FREQUENCY.TYPE`, `SURFACE`) e referencial dos `BIAS` (Q-15), consumidos pelo doc 07 | 2 |

## 7. Riscos e incertezas herdados

| ID | Risco | Categoria | Fonte |
|---|---|---|---|
| RE04-1 | Lista mundial truncada por SimConnect (Q-14) | EXPERIMENTAL (relato de usuários, até mai/2023) | R02 §1 item 3 |
| RE04-2 | `RequestFacilityData` talvez só responda na área carregada | incerto, teste obrigatório | R02 §Q06 |
| RE04-3 | Dados podem não refletir addon ativo ou protegido | POSSÍVEL (hipótese) | R01 §Q07, R02 §Q04 |
| RE04-4 | Proveniência por pacote não fornecida pelo SimConnect; inferência com confiança variável | INDISPONÍVEL (verificação limitada às páginas lidas) | R02 §Q07 |
| RE04-5 | Regra de precedência de pacotes sem documentação oficial e variável por Sim Update | EXPERIMENTAL | R02 §Q02 |
| RE04-6 | Formato de `manifest.json`, `layout.json`, `Content.xml` e caminhos padrão vêm de comunidade e resumos de busca | EXPERIMENTAL | R02 §Q01, §Q02 |
| RE04-7 | Legalidade de ler arquivos do jogo indeterminada (contrato do MSFS 2020 não localizado, R-10); EULA do SDK, cláusula 1.7 (R-09) | aberto, proprietário | `RISKS_AND_OPEN_QUESTIONS.md` |
| RE04-8 | Navdata só por cache em raio; enumeração global exige outra estratégia | DOCUMENTADO (limite) | R01 §Q07 |
| RE04-9 | Pedido de dado desconhecido já travou o simulador em versões anteriores à SU17 beta (baixa confiança) | resumo de busca | R01 §1 item 11 |
| RE04-10 | Navdata de terceiros: dado real dentro do simulador; decisão do proprietário (Q-13) | ASSINATURA / decisão pendente | R02 §Q09 |
| RE04-11 | Aprons, espaço aéreo e aeroporto fechado por SimConnect no 2020: `versão não verificada` | incerto | R02 §Q06 |
| RE04-12 | Tempo e custo da extração mundial não medidos | desconhecido | R01 §Q07, ADR-0018 |
| RE04-13 | Páginas de pacote, BGL e discussões do devsupport não abriram; leitura por resumo de ferramenta | limite das fontes | R02 §6 |

## 8. Pendências para o arquiteto-chefe

Nenhuma contradição com 02 ou com ADRs aprovadas foi encontrada. Para decidir ou confirmar:

| ID | Pendência |
|---|---|
| P04-01 | **`runId`:** R02 §4 usava GUID e R09 usa `run_id` inteiro. Adotado o inteiro (D04-01). Se um identificador global for desejado, adicionar coluna. |
| P04-02 | **Acréscimos ao esquema do R09 (doc 13), D04-08:** `airport.prov_candidates` (candidatos com prioridade, versão, data); `extraction_run.airport_list_source`; `install_fingerprint.user_cfg_sha256` e `packages_root_path_sha256`; `prov_confirmation.content_hash_at_confirmation`. |
| P04-03 | **Estado da execução e `CompletedWithGaps`:** a regra de 3.5 (só `INCOMPLETE` e `NOT_EXTRACTABLE` relevantes) é proposta; confirmar. |
| P04-04 | **Rótulo de origem (02 §9):** navdata de terceiros dentro do simulador fica `SIMULATOR` com a marca `TERCEIROS_NO_SIMULADOR`, não `EXTERNAL`. Confirmar. Decisão Q-13 do proprietário continua pendente; o documento opera como `AcceptLabeled` até lá. |
| P04-05 | **`stateVersion` em eventos de observação (02 §4):** o Extractor publica eventos que não derivam do Flight State; proposta: nulo (mesma pendência P03-03 do doc 03). |
| P04-06 | **Estado de dado `NOT_YET_EXTRACTED`** existe no ADR-0018 e no R09, mas não em 02 §9 (quatro estados). Tratado como estado interno do banco; confirmar. |
| P04-07 | **`Unknown` e `NoDatabase`** acrescentados a `DatabaseFreshness` do R09 §4.5 (`Fresh`, `PossiblyStale`, `StaleBySimUpdate`). Confirmar com o doc 13. |
| P04-08 | **Fonte S3 (lista de ICAOs do usuário):** R02 §Q06 a cita; o ADR-0007 pede outra origem "dentro do simulador". A lista só define o que consultar, e o conteúdo vem do simulador. Confirmar que atende ao ADR. |
| P04-09 | **Leitura de BGL e contrato do jogo (R-10), EULA do SDK (R-09) e uso de ferramenta de terceiros (GPL):** decisões do proprietário, fora deste documento. |
| P04-10 | **Seções do aeroporto** (`HEADER`, `RUNWAYS`, `STARTS`, `FREQUENCIES`, `HELIPADS`, `PROCEDURES`, `TAXI`, `JETWAYS`): lista final é do doc 13; alinhar com a seção 3.11.5 do doc 03. |

## 9. Cobertura dos requisitos

Legenda: **C** coberto; **P** parcial (limite indicado); **Q** coberto, condicionado a teste no simulador.

| ID | Status | Onde / limite |
|---|---|---|
| FR-008 | C | 3.1, 3.7, 3.12 |
| NFR-004 | C | 3.1, 3.2, 3.4 |
| NFR-026 | C | 3.3 |
| NFR-042 | C | 3.1 regra 6, 3.4 |
| DATA-001 | Q | 3.4, 3.9 (depende de o simulador refletir o addon, Q-14) |
| DATA-002 | C | 3.1 |
| DATA-003 | P | 3.7 (só pacotes cujos metadados citam o ICAO) |
| DATA-004 | C | 3.2.5, 3.7 |
| DATA-005 | C | 3.12 |
| DATA-006 | C | 3.1 (ADR-0007; R-10) |
| DATA-007 | Q | 3.4 |
| DATA-008, DATA-009 | C | 3.2 |
| DATA-010 | P | 3.2.2 (prioridade lida e EXPERIMENTAL; verdade por observação) |
| DATA-011 | Q | 3.4, 3.10 |
| DATA-013 | C | 3.7 |
| DATA-014 | C | 3.3 |
| DATA-015 | C | 3.3.3 |
| DATA-016 | P | 3.7 (potencial × observado) |
| DATA-017 | C | 3.5 |
| DATA-018 | C | 3.3.3 |
| DATA-019 | C | 3.1, 3.14 |
| DATA-020 | Q | 3.8, 3.3.4 |
| DATA-021 | C | 3.8 |
| DATA-022 a DATA-024 | C | 3.1, 3.14 (módulos consumidores: docs 02 e 13) |
| DATA-025 | Q | 3.4, 3.9 |
| DATA-026 a DATA-030 | Q | 3.4, 3.12 |
| DATA-031, DATA-032 | P | 3.10 (cache em raio; cobertura `INCOMPLETE` até o teste) |
| DATA-033 a DATA-035 | Q | 3.4, 3.12 |
| DATA-036, DATA-037 | C | 3.12 |
| DATA-038 a DATA-040 | C | 3.1, 3.5 |
| DATA-046 a DATA-049 | C | 3.3.1, 3.6.3 |
| DATA-052 | C | 3.3.2 |

Requisitos desta lista sem cobertura: nenhum. Parciais (DATA-003, DATA-010, DATA-016, DATA-031, DATA-032) e condicionados estão marcados.

### 8.1 Resolução do arquiteto-chefe (2026-12-10)

- P04-01, P04-03: aceitos.
- P04-02, P04-07, P04-10: repassados ao pacote C6 (doc 13) para incorporar ao esquema.
- P04-04: aceito; registrado em 02 §9.
- P04-05: `stateVersion: null` em eventos de observação (02 §4).
- P04-06: `NOT_YET_EXTRACTED` registrado em 02 §9 como estado interno do banco.
- P04-08: aceito; esclarecimento acrescentado ao ADR-0007.
- P04-09: decisões do proprietário (tabela em `docs/STATUS.md`).
