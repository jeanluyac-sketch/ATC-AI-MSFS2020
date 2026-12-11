# R02 — Extração de conteúdo do simulador

Frente R02 · Sonnet 5.5 · consultas em 2026-11-16 e 2026-12-07 (a data de cada fonte está na seção 7) · estado: **parcial** — todas as perguntas têm resposta ou estão marcadas como não resolvidas; falta (a) o contrato de licença do jogo varejista MSFS 2020, não localizado; (b) toda confirmação que exige o simulador real em execução; (c) leitura integral de páginas do fórum oficial de desenvolvedores, que não abriram (seção 6).

Convenções: categorias `DOCUMENTADO`, `COMPROVADO`, `POSSÍVEL`, `EXPERIMENTAL`, `INDISPONÍVEL`, `ASSINATURA`. Versão: `2020 confirmado`, `só 2024`, `versão não verificada`. A documentação do SDK do MSFS 2020 está na árvore `docs.flightsimulator.com/html/...`; a do MSFS 2024 está em `docs.flightsimulator.com/msfs2024/...`. As páginas da árvore `/html/` não exibem um rótulo de versão no texto (rodapé "©2023 Microsoft"); aqui "2020 confirmado" significa "lida na árvore `/html/`, que é a do 2020", não "a página declara 2020". Esse limite vale para todo o relatório. Resumos de páginas foram produzidos pela ferramenta de leitura (modelo pequeno); trechos decisivos devem ser reabertos pelo arquiteto-chefe (processo, seção 6, item 3 do plano).

## 1. Resumo executivo

1. **Estratégia recomendada: híbrida (C), com A como verdade e B restrito a metadados.** A enumeração por SimConnect Facilities é a única que, por construção, reflete o que o simulador carregou (cenário padrão + addons ativos, na ordem que o próprio simulador aplica). A leitura de arquivos entra só para proveniência e detecção de mudança (`manifest.json`, `layout.json`, `Content.xml`, `UserCfg.opt`, hashes e datas), **sem interpretar BGL**. Categoria: POSSÍVEL (nenhuma implementação pública de despejo completo via SimConnect no 2020 foi encontrada). Confiança: média.
2. **A API de Facilities existe no MSFS 2020** (`SimConnect_AddToFacilityDefinition` e `RequestFacilityData` desde o SDK 0.19.0 segundo as notas de versão; `RequestFacilitiesList` devolve a lista mundial de aeroportos, "aproximadamente 40.000 itens"). DOCUMENTADO, 2020 confirmado. Confiança: alta.
3. **Risco crítico de A, a validar no simulador:** há relatos (dez/2020 a mai/2023, sem correção registrada) de `RequestFacilitiesList`/`SubscribeToFacilities` devolvendo só ~1.243 aeroportos repetidos ~30 vezes. Se persistir, a lista mundial por SimConnect não é confiável e a enumeração dependerá de outra fonte de ICAOs (por exemplo, a lista de aeroportos observada por região/reality bubble ou a lista de arquivos). Categoria: EXPERIMENTAL; confiança: média (relato de usuários; não reproduzido).
4. **Ler BGL é viável tecnicamente (COMPROVADO por navdatareader/Little Navmap, GPL v3+), mas não é recomendado como base:** não há documentação oficial do formato BGL do MSFS 2020 (só engenharia reversa comunitária, wiki CC BY-NC-SA com lacunas); add-ons criptografados (`BGL.fsarchive`) não são legíveis; o formato muda entre Sim Updates; e o contrato de licença do jogo varejista não foi localizado. Confiança: alta quanto à ausência de documentação oficial; baixa quanto à legalidade (não resolvida).
5. **O SimConnect não informa o pacote de origem** de um aeroporto (nenhum campo de proveniência nas páginas lidas; ausência verificada só nas páginas lidas). Proveniência por pacote será **inferida** com confiança variável e, quando ambígua, **confirmada pelo usuário** (procedimento na Q10). Confiança: média.
6. **Ordem/prioridade de pacotes não tem documentação oficial encontrada.** Há comportamento descrito por terceiros (Navigraph; navdatareader): prioridade numérica em `Content.xml`, número maior carrega depois e prevalece; a regra mudou no SU10. EXPERIMENTAL. Por isso o banco não deve reimplementar a precedência: ele deve herdá-la do simulador (estratégia A).
7. **Localização da instalação:** o caminho autoritativo é `InstalledPackagesPath` no `UserCfg.opt` da edição correta (2020 ≠ 2024); caminhos padrão de Store e Steam servem só de ponto de partida. Fonte: comunidade (não oficial). COMPROVADO por uso corrente do navdatareader; confiança: média.
8. **Versão do simulador:** `SIMCONNECT_RECV_OPEN` traz versão e build da aplicação e do SimConnect (DOCUMENTADO, 2020 confirmado). Confiança: alta. O significado numérico de cada build para identificar o Sim Update não foi verificado.
9. **Detecção de banco desatualizado:** impressão digital da instalação = build do simulador + lista de pacotes (nome, versão do `manifest.json`, hash de `layout.json`) + hash de `Content.xml` + `InstalledPackagesPath`. POSSÍVEL; confiança: média.
10. **Dados de navegação de terceiros instalados como pacote (ex.: Navigraph) são "o que o simulador usa"** e entram na base com proveniência rotulada; mas são dados do mundo real chegando por dentro do simulador. Decisão a registrar em ADR (seção 5). Confiança: média.
11. **Limites de A no 2024 não valem automaticamente no 2020:** os relatos do mantenedor do Little Navmap (add-ons não detectáveis, sem aprons, sem espaço aéreo por SimConnect) são **só 2024**; no 2020 ele usa arquivos. Se o espaço aéreo e as aprons existem via SimConnect no 2020 é versão não verificada.

## 2. Respostas às perguntas

### R02-Q01 — Localizar instalação, pacotes, `Official` e `Community`

**Resposta.** O ponto de partida é o `UserCfg.opt` da edição 2020; dentro dele, a linha `InstalledPackagesPath "<caminho>"` aponta a pasta que contém `Official` e `Community`. Locais padrão do `UserCfg.opt` segundo guias da comunidade (não oficiais, lidos só em resumo de busca):
- Microsoft Store/Xbox: `%LOCALAPPDATA%\Packages\Microsoft.FlightSimulator_8wekyb3d8bbwe\LocalCache\UserCfg.opt`;
- Steam: `%APPDATA%\Microsoft Flight Simulator\UserCfg.opt`;
- instalação personalizada: o `InstalledPackagesPath` prevalece sobre qualquer padrão.

Dentro do caminho de pacotes: `Community` (add-ons do usuário) e `Official` com subpastas por loja (`OneStore`, `Steam`); os pacotes base de dados são `fs-base` e `fs-base-nav`, e os aeroportos atualizados da Asobo ficam em `asobo-airports-*` (observado nas notas de versão do navdatareader, fonte 13). A Microsoft documenta no modo desenvolvedor botões "Open Official Folder" e "Open Community Folder" na janela do Virtual File System (fonte 4), o que dá ao usuário um caminho de confirmação visual. Atenção: pastas em `AppData` podem ser *junctions* para outra unidade (fonte 20, fórum de usuários).

Procedimento proposto: (1) detectar candidatos nos dois locais padrão; (2) ler `InstalledPackagesPath`; (3) validar que existem `Community` e `Official\<loja>\fs-base` e `fs-base-nav` (o navdatareader exige esses três para reconhecer uma instalação, fonte 13); (4) se houver mais de um `UserCfg.opt` (2020 e 2024 coexistindo), pedir ao usuário que escolha e exibir o que foi detectado; (5) nunca varrer o disco inteiro. O aplicativo **não deve** gravar nem editar o `UserCfg.opt`.

Categoria: COMPROVADO (navdatareader detecta o MSFS 2020 automaticamente a partir dessas pastas) para a estrutura; caminhos padrão: não verificado em fonte oficial. Versão: 2020 confirmado para a estrutura (navdatareader tem fluxos distintos para 2020/2024); o `UserCfg.opt` da 2024 é um arquivo separado. Evidências [4][12][13][20][21].

### R02-Q02 — Estrutura do pacote, pacotes ativos, ordem e substituição de aeroporto

**Estrutura.** Um pacote é uma pasta com `manifest.json` (metadados: nome, versão, tipo de conteúdo, dependências) e `layout.json` (lista de todos os demais arquivos do pacote, com tamanho e data). A documentação do SDK 2020 define "pacote" como "coleção de arquivos que compõem conteúdo add-on" e lista tipos de conteúdo `MISSION, AIRCRAFT, INSTRUMENTS, LIVERY, SCENERY, MISC` na definição XML de projeto (fontes 2, 3). A descrição dos campos de `manifest.json`/`layout.json` e a estrutura interna não aparecem nas páginas oficiais 2020 que consegui abrir (a página `Project_Editor/Packages.htm` retornou 404); o conteúdo de `layout.json` acima vem de resumo de busca de guias de comunidade (não verificado nesta consulta em fonte oficial). Categoria: DOCUMENTADO (conceito) / versão não verificada para os campos exatos.

**Pacotes ativos e ordem.** Não encontrei documentação oficial de `Content.xml`. O que consta de fontes de terceiros:
- Navigraph (representante, SU10): `Content.xml` lista pacotes com `priority`; menor número carrega primeiro, maior carrega depois e sobrepõe (fonte 19);
- o navdatareader (changelog, fonte 13) adaptou-se ao SU10: "prioridades de pastas base conhecidas forçadas aos menores valores; outras pastas carregam sem ordem especial"; omite entradas marcadas `active=false`; ignora pacotes de conteúdo não cenário;
- relato em fórum oficial (resumo de busca, página não aberta): no SU12 a ordem seria "dependência, prioridade e ordem alfabética", com ferramenta de reordenação no jogo; outros relatos divergem (alfabética, "o último carregado vence"); pacotes com prioridade padrão não aparecem em `Content.xml` (fonte Navigraph, resumo de busca).

Conclusão: a regra de precedência é **EXPERIMENTAL e variável por Sim Update**; o aplicativo não deve reimplementá-la como fonte de verdade.

**Substituição de aeroporto.** O addon substitui o aeroporto padrão porque o simulador aplica as camadas por ordem de carga (referência: navdatareader, que reproduz a mesma lógica para reconstruir o aeroporto efetivo, fonte 13). O navdatareader trata ainda casos de aeroporto movido/atualizado e duplicados (changelog 1.2.0/1.2.1). Isso mostra que a substituição é por aeroporto (ICAO) e que há casos de borda (BGLs com várias cópias do mesmo aeroporto). Categoria: COMPROVADO (método externo), EXPERIMENTAL (regra exata). Versão: 2020 confirmado (SU9-SU12 citados). Evidências [3][13][19][22].

### R02-Q03 — Virtual File System (VFS) e leitura externa

**Resposta.** O VFS é descrito na documentação 2020 apenas como janela do modo desenvolvedor (menu Tools) com: Info (status), Package Folders (abrir pastas Official/Community), MountPoints (pontos de montagem dos pacotes, com filtro), Actions (único botão: *Copy Layout To Clipboard*, texto de depuração) e Browse (navegar por todos os arquivos relacionados ao VFS, com filtros). A página **não define** o VFS em profundidade nem descreve interface para aplicativos externos (fonte 4). Não existe, nas páginas lidas, mecanismo oficial de exportação de dados de cenário; o SDK é "completamente independente do executável do MSFS" (fonte 2). Um relato de fórum (resumo de busca; não aberto) diz que arquivos abertos via VFS são cópias/placeholders e que edições não afetam a simulação. Para o 2024 a página equivalente é outra (`2_DevMode/Menus/Tools/The_Virtual_File_System.htm`; "só 2024").

Uso viável para este projeto: **somente manual e diagnóstico** — o usuário (com o modo desenvolvedor) pode abrir "Browse" e "Copy Layout" para confirmar quais pacotes estão montados. O aplicativo externo não deve depender disso. Categoria: DOCUMENTADO (existência), INDISPONÍVEL (API de exportação para terceiros, nas páginas lidas). Versão: 2020 confirmado. Evidências [2][4][24].

### R02-Q04 — Arquivos locais × sob demanda; pacotes base; criptografia

- **Pacotes base com dados:** `fs-base` (cenário/aeroportos padrão) e `fs-base-nav` (navdata), mais `asobo-airports-*` (aeroportos revisados) em `Official\<loja>` (fonte 13). O Little Navmap afirma que o MSFS 2020 tem ~42.000 aeroportos (fonte 14). Navdata em arquivos locais: COMPROVADO (navdatareader lê aeroportos, navaids, procedimentos SID/STAR, espaço aéreo do `fs-base`/`fs-base-nav`, fonte 13; fonte 12 cita "aeroportos, navdata e espaços aéreos" para os simuladores com cenário em arquivo).
- **Sob demanda:** no 2020 o mantenedor do Little Navmap lê arquivos; o "streaming-only" é descrito **só para o 2024** (fonte 14: no 2024 o dado principal de aeroportos é criptografado, incompleto e transmitido sob demanda). Se parte dos dados do 2020 também é transmitida online (ex.: terreno/fotogrametria): não verificado nesta consulta e fora do interesse de ATC; para aeroportos/navdata do 2020 não há indício de streaming nas fontes lidas.
- **Criptografia/proteção:** add-ons do Marketplace/proteção de terceiros podem trazer `BGL.fsarchive`; o Little Navmap declara que tais aeroportos "não podem ser lidos" e mostra só o aeroporto padrão, se existir (fonte 14); o changelog do navdatareader inclui avisos para add-ons criptografados (1.0.29, fonte 13). Consequência: **a estratégia B por arquivos é cega exatamente para os addons protegidos, que o SimConnect (A) ainda enxerga** — um argumento forte pela estratégia A. Categoria: COMPROVADO (existência de conteúdo protegido); POSSÍVEL (A ler tais aeroportos; não verificado). Versão: 2020 confirmado (changelog cita SU9 em diante). Evidências [12][13][14].

### R02-Q05 — Formato BGL: documentação, ferramentas, riscos técnicos e de licença

**Documentação oficial.** Não encontrada. Em fórum oficial de desenvolvedores (dez/2020), um usuário afirma "não existe documentação que eu conheça"; a única referência é a wiki comunitária FSDeveloper "FS20 BGL File Format" (fonte 15, 16). A documentação 2024 descreve o contêiner BGL apenas em alto nível (resultado de busca; só 2024); a página equivalente da árvore 2020 (`Project_Editor/File_Formats/BGL_Files.htm`) retornou 404 e **não foi verificada**.

**Wiki FS20 BGL (comunidade).** "Referência concisa" do formato BGL do MSFS 2020, última alteração 2024-05-25, licença CC BY-NC-SA 3.0; cobre registros de aeroporto, `TaxiwayPoint/Path/Parking/Name`, `Runway`, `Start`, `Com`, aproximações, `Boundary`, navdata etc., com **muitos campos "unknown"** e tabelas incompletas (fonte 16). Usuários relatam que o formato é baseado no do FSX com atributos novos que mudam tamanhos de registro, e que superfícies de pista passaram a ser GUIDs de materiais (fonte 15).

**Ferramentas públicas que leem os dados do MSFS 2020:**

| Projeto | Licença | Método | Observação |
|---|---|---|---|
| navdatareader (albar965; mesma base do Little Navmap) | GPL v3 ou posterior | Lê arquivos BGL de `Community`, `Official\*`, `fs-base`, `fs-base-nav`; respeita prioridades de `Content.xml`; grava em SQLite (fontes 12, 13) | COMPROVADO no 2020; no 2024 troca para SimConnect (simulador aberto) |
| Little Navmap | GPL v3 (não verificada nesta consulta; é o programa que usa o navdatareader) | idem; escaneia só PC local | Não lê add-ons criptografados (fonte 14) |
| Conversores BGL→XML da comunidade (ex.: MSFSBGLXML, citado em fórum) | não verificada | decompilação | versão não verificada; sem repositório aberto nesta consulta |

O interesse é o método e a viabilidade; **não se propõe copiar código** (GPL é incompatível com repositório sem licença definida; ver `LICENSE-STATUS.md`).

**Riscos técnicos.** (a) formato muda a cada Sim Update (o changelog do navdatareader registra adaptações a "novos registros" em várias versões: 1.0.24, 1.0.25, 1.0.26, 1.2.0); (b) campos "unknown"; (c) conteúdo criptografado ilegível; (d) desenvolvedores relatam em fórum oficial que ler BGL "não é forma sustentável de obter aeroportos" (resumo de busca, não aberto; atribuição não verificada).

**Riscos de licença.** O único contrato oficial lido é o **EULA do SDK** (fonte 5): o "Software" é o SDK, a finalidade é "desenvolver add-ons do MSFS", proíbe engenharia reversa/descompilação **do Software (SDK)**, redistribuição e (cláusula 1.7) uso para "benchmarking, análise competitiva, IA ou aprendizado de máquina, coleta de inteligência". O contrato de licença do **jogo varejista MSFS 2020** (Microsoft Store/Steam) **não foi localizado**; o EULA do **MSFS 2024** na Steam (fonte 17) incorpora o Contrato de Serviços da Microsoft e proíbe software que "interfira ou interrompa a jogabilidade", e o resumo lido **não continha** cláusula sobre engenharia reversa ou modificação de arquivos — mas é 2024 e o resumo é parcial. Portanto: legalidade de ler BGL para uso pessoal local: **não resolvida** (nem permitida nem proibida pelos textos que li). Recomendação: tratar B-BGL como **não adotada**; o que se recomenda ler de arquivos são apenas arquivos de metadados (JSON/XML) cuja leitura não envolve decodificar formatos binários proprietários — risco de licença menor, ainda sem parecer jurídico. Nenhuma proposta contorna criptografia ou proteção.

Categoria: COMPROVADO (leitura de BGL por projetos públicos); INDISPONÍVEL (documentação oficial do formato); legalidade: indeterminada. Versão: 2020 confirmado (projetos e wiki específicos do FS20). Evidências [5][12][13][14][15][16][17].

### R02-Q06 — Comparação das estratégias A, B e C

| Critério | A. SimConnect Facilities (simulador aberto) | B. Arquivos dos pacotes (BGL) | C. Híbrida (A = verdade; B = só metadados) |
|---|---|---|---|
| Fidelidade ao conteúdo ativo | Alta por construção: é o que o simulador carregou; precedência de pacotes herdada do simulador (a validar) | Média: reimplementa precedência por `Content.xml` (EXPERIMENTAL, muda por SU); cega a add-ons criptografados | Alta (a mesma de A) |
| Cobertura de campos | Os da API: AIRPORT, RUNWAY, START, FREQUENCY, HELIPAD, APPROACH, DEPARTURE, ARRIVAL, TAXI_POINT/PARKING/PATH/NAME, JETWAY (nomes no `AddToFacilityDefinition` 2020, fonte 1); VOR, NDB, WAYPOINT, ROUTE; estruturas de pavimento, luzes e VASI desde SDK 0.23.0 (fonte 10). Aprons, espaço aéreo, aeroportos fechados: **versão não verificada** para o 2020 (no 2024 não existem via SimConnect, fonte 14) | Ampla em teoria (wiki FS20), com campos desconhecidos; inclui aprons e espaço aéreo (navdatareader lê espaços aéreos, fonte 12/13) | A para campos operacionais; lacunas de A ficam **marcadas como indisponíveis** (não preenchidas por B nem pelo mundo real, salvo decisão em ADR) |
| Tempo de extração mundial | Desconhecido. Ordem de grandeza: ~40.000 aeroportos × uma requisição cada; o Little Navmap leva 10-15 min para carregar ~84.000 aeroportos no 2024 via SimConnect (fonte 14, só 2024) — apenas indicativo | Minutos a dezenas de minutos (varredura de arquivos; ordem de grandeza não medida) | A + varredura leve de metadados (segundos) |
| Robustez a atualizações | Alta para o formato (API estável e versionada); depende de o simulador estar aberto; bug da lista truncada (fonte 9) | Baixa: quebra a cada mudança de registro BGL | Alta (metadados mudam pouco; formato JSON/XML) |
| Legalidade | Uso da API pública do SDK para um app externo: DOCUMENTADO como uso previsto (SimConnect); termos do jogo não localizados | Incerta (seção Q05) | Menor risco que B; sem parecer jurídico |
| Proveniência (pacote) | **Não fornecida** | Fornecida (arquivo de origem conhecido) | Inferida (confiança variável) + confirmação do usuário |
| Dependência de dados do mundo real | Nenhuma | Nenhuma (se o pacote de navdata não for instalado; ver Q09) | Nenhuma |
| Requer simulador aberto | Sim | Não | Sim (para A) |

**Recomendação (proposta): estratégia C**, em duas fases de execução: (1) "inventário frio" sem simulador: localizar instalação, listar pacotes, calcular impressão digital (B-metadados); (2) "extração quente" com simulador em execução (A). Limites explícitos:
- C herda o bloqueio de A: se `RequestFacilitiesList` não for confiável, a lista de ICAOs a extrair precisa de outra origem **dentro do simulador** (por exemplo, janela de aeroportos observada por região/reality bubble ou lista fornecida pelo usuário); isso só se resolve com teste real.
- Não se sabe se `RequestFacilityData` responde para aeroportos fora da reality bubble no 2020: **teste obrigatório** (seção 6).
- A proveniência por pacote é inferida e pode ficar "desconhecida".
- A não obtém dados que a API não expõe; esses campos ficam `INDISPONIVEL_NO_SIMULADOR`.

Alternativas descartadas: B pura (sustentabilidade e criptografia); executar navdatareader como ferramenta auxiliar do usuário para obter um segundo parecer — mantida **apenas como opção externa e opcional** (GPL; não embutir código), a ser decidida pelo proprietário. Categoria: POSSÍVEL. Evidências [1][6][7][9][10][12][13][14].

### R02-Q07 — Proveniência por registro

**O SimConnect informa o pacote de origem?** Nas páginas 2020 lidas (`AddToFacilityDefinition`, `RequestFacilityData`, listas e enumerações) **não há campo de pacote, arquivo ou versão de cenário**. Categoria: INDISPONÍVEL (verificação limitada às páginas lidas; teste real necessário).

**Inferência proposta (níveis de confiança):**
1. `CONFIRMADO_PELO_USUARIO` — escolhido/ratificado no diagnóstico (Q10).
2. `ALTA` — após a "desativação de teste" (Q10) a impressão digital do aeroporto muda exatamente com um pacote.
3. `MEDIA` — um único pacote ativo cujo conteúdo (nome do pacote, `manifest.json`, nomes de arquivos listados em `layout.json`) cita o ICAO, ou pacote do tipo SCENERY sem outro candidato.
4. `BAIXA` — vários candidatos plausíveis ordenados por prioridade de `Content.xml`.
5. `DESCONHECIDA` — nenhum critério; **nunca escolher silenciosamente**.

Cada registro leva: identificador da execução, build do simulador, data/hora, fonte de dados (`SIMCONNECT_FACILITIES`), impressão digital do pacote candidato, nível de confiança da origem e lista de candidatos. O esquema físico é com R09.
Evidências [1][11][18].

### R02-Q08 — Detecção de mudanças; versão do simulador

**Versão.** Após `SimConnect_Open`, a estrutura `SIMCONNECT_RECV_OPEN` traz nome da aplicação, versão e build (major/minor) da aplicação e do SimConnect (DOCUMENTADO, 2020 confirmado, fonte 18). Registrar os oito inteiros e o nome. A correspondência exata build ↔ Sim Update **não foi verificada**.

**Impressão digital da instalação (proposta):**
- build do simulador (acima);
- `InstalledPackagesPath` e a identificação da edição (2020);
- hash SHA-256 de `Content.xml` e de `UserCfg.opt` (o último só para detectar troca de caminho; não armazenar o conteúdo, que pode ter dados locais);
- para cada pacote em `Official` e `Community`: nome da pasta, versão e tipo do `manifest.json`, hash do `layout.json` (que lista arquivos com tamanho/data), contagem de arquivos e a data de modificação;
- se o pacote é link/junction e para onde aponta (somente o tipo, sem registrar caminho absoluto no banco versionado).

Regra: qualquer diferença em pacotes de tipo SCENERY, em `fs-base`, `fs-base-nav`, `asobo-airports-*` ou em `Content.xml` marca o banco como `POSSIVELMENTE_DESATUALIZADO`; mudança de build marca `DESATUALIZADO_POR_ATUALIZACAO_DO_SIMULADOR`. Mudança só em aeronave/livery não afeta a base ATC e é ignorada. Não hashear todos os BGL (volume grande); o `layout.json` já resume os arquivos. A suposição de que `layout.json` reflete tamanho e data de cada arquivo vem de resumo de busca, não da página oficial. Categoria: POSSÍVEL. Versão: versão não verificada para o formato de `layout.json`. Evidências [3][18][21].

### R02-Q09 — Links simbólicos, gerenciadores de addons, navdata de terceiros

- **Links:** relatos de fórum oficial indicam que o simulador reconhece pastas ligadas como pastas normais, e que *junctions* (`mklink /J`) funcionam enquanto *symlinks* de diretório falham para alguns (resumo de busca de vários fóruns; EXPERIMENTAL/não oficial). O MSFS Addons Linker cria links na `Community` apontando para uma biblioteca própria; há relatos de links quebrados e de limpeza da pasta errada.
- **Tratamento proposto:** o inventário percorre as entradas de `Community` sem seguir links para fora; para cada entrada registra `tipo_de_ligação = DIRETORIO | JUNCTION | SYMLINK | QUEBRADO` e **resolve o alvo apenas para ler `manifest.json`/`layout.json`**; entrada quebrada vira alerta ("pacote listado mas não montável"); nunca modifica links. O alvo de um link pode estar em unidade ausente. A verdade do que está ativo permanece a observação por SimConnect (A).
- **Navdata de terceiros em pacote** (ex.: Navigraph): instala-se como pacote de conteúdo carregado via `Content.xml`, com prioridade que o faz prevalecer sobre `fs-base-nav` (fonte 19). Como é conteúdo que o simulador de fato usa, ele **continua sendo "o que o simulador usa"** e entra na base, com proveniência explícita `pacote=navigraph-*`, rótulo `TERCEIROS_NO_SIMULADOR` e o ciclo se o `manifest.json` o informar. Ponto de atenção: é dado real de AIRAC trazido pelo usuário para dentro do simulador; não é "complemento externo feito pelo aplicativo". Registrar como decisão do proprietário em ADR (o texto de 6.2 do master prompt veda buscar dados reais na internet, não proíbe o que o simulador já carregou). ASSINATURA para o próprio conteúdo da Navigraph. Evidências [13][19][23].

### R02-Q10 — Quando não se sabe qual pacote prevaleceu

Procedimento proposto, sempre iniciado pelo usuário, nunca automático:
1. O aplicativo mostra o aeroporto, a impressão digital dos dados extraídos (resumo: pistas, frequências, contagens de pontos/caminhos/estacionamentos) e a lista de pacotes candidatos com prioridade, versão e data.
2. **Teste por desativação (bisseção):** o usuário desativa um candidato pelo gerenciador de conteúdo do próprio simulador (ou remove temporariamente o link da `Community`), reinicia o simulador, e o aplicativo reextrai só esse aeroporto; se a impressão digital mudar, o pacote era o vigente. Repetir até esgotar candidatos. É operação do usuário na própria instalação; sem contorno de proteção.
3. O usuário confirma; a resposta fica registrada (`origem=CONFIRMADO_PELO_USUARIO`, data, build).
4. Se o usuário não confirmar, o aeroporto fica `ORIGEM_DESCONHECIDA` e o ATC continua usando os dados extraídos do simulador (que são os ativos), apenas sem alegar pacote. Não se escolhe silenciosamente uma fonte.
5. Comparação opcional de paridade: uma ferramenta externa de terceiros pode dar um segundo parecer (opcional, decisão do usuário).

Categoria: POSSÍVEL. Versão: independe de versão, depende de teste real. Evidências [13][19][22].

## 3. Alternativas comparadas e recomendação

**Decisão D1 — método de extração** (resumo de Q06). Recomendação: **C**.

| Critério | A | B (BGL) | C |
|---|---|---|---|
| Complexidade | Média | Alta | Média-alta |
| Confiabilidade | Alta, com risco do bug de lista | Baixa a média | Alta |
| Desempenho | Dependente do simulador aberto; não medido | Bom | Igual a A |
| Custo | Zero | Zero | Zero |
| Manutenção | Baixa | Alta (cada Sim Update) | Baixa a média |
| Dependências | API SimConnect (R01) | Parser BGL próprio ou GPL externo | A + leitura de JSON/XML |
| Riscos | Lista incompleta; campos ausentes; sem proveniência | Licença incerta; criptografia; quebra | Herda os de A; proveniência inferida |
| Facilidade para o Opus 5.5 | Média (R01 define chamadas) | Baixa (formato com campos desconhecidos) | Média |

**Decisão D2 — proveniência:** (i) inferência automática; (ii) inferência + confirmação do usuário; (iii) ignorar proveniência. Recomendação: **(ii)**. A (iii) viola 6.5; a (i) sozinha viola "não escolher silenciosamente".

**Decisão D3 — detecção de desatualização:** (i) só build do simulador; (ii) impressão digital completa de pacotes; (iii) varrer todos os arquivos. Recomendação: **(ii)** (custo baixo, cobre addons); a (i) perde instalação/remoção de cenário; a (iii) é cara e redundante com `layout.json`.

**Decisão D4 — localização da instalação:** (i) só `UserCfg.opt`; (ii) `UserCfg.opt` + escolha manual com validação. Recomendação: **(ii)**.

## 4. Propostas de contratos e interfaces

Tudo abaixo é **PROPOSTA**; esquema físico do banco é com R09 e nomes definitivos de campos com R01.

Módulo **Simulator Content Extractor** (vocabulário do plano; sem renomear). Estados da extração: `NaoIniciada → InventarioFrio → AguardandoSimulador → ExtracaoQuente → Validacao → Concluida | ConcluidaComLacunas | Falhou | Cancelada`.

```json
{
  "extractionRun": {
    "runId": "guid",
    "startedUtc": "ISO-8601",
    "simulator": { "edition": "MSFS2020", "appVersion": "major.minor", "appBuild": "major.minor",
                   "simConnectVersion": "major.minor", "simConnectBuild": "major.minor" },
    "installFingerprint": {
      "packagesRootKind": "OneStore|Steam|Custom|Unknown",
      "contentXmlSha256": "hex", "packages": [ {
        "name": "string", "area": "Official|Community",
        "linkKind": "Directory|Junction|Symlink|Broken",
        "manifestVersion": "string|null", "contentType": "string|null",
        "layoutSha256": "hex|null", "fileCount": 0, "priority": "int|null", "active": "true|false|unknown" } ]
    },
    "status": "Completed|CompletedWithGaps|Failed|Cancelled",
    "gaps": [ { "scope": "airport:ICAO|global", "field": "string", "state": "ABSENT_IN_SIM|NOT_EXTRACTABLE|INCOMPLETE", "reason": "string" } ]
  },
  "recordProvenance": {
    "dataSource": "SIMCONNECT_FACILITIES",
    "runId": "guid",
    "packageCandidates": ["string"],
    "inferredPackage": "string|null",
    "confidence": "USER_CONFIRMED|HIGH|MEDIUM|LOW|UNKNOWN",
    "thirdPartyNavdata": false
  }
}
```

Interface (pseudocódigo):
- `LocateInstallation() -> InstallCandidates` (nunca escreve; nunca varre disco inteiro);
- `BuildInstallFingerprint(root) -> InstallFingerprint`;
- `IsDatabaseStale(stored, current) -> {Fresh | PossiblyStale | StaleBySimUpdate, changedPackages[]}`;
- `ExtractAirports(simConnectSession, icaoSource) -> ExtractionRun` (chamadas por R01);
- `StartProvenanceDiagnosis(icao) -> DiagnosisSession`; `ConfirmProvenance(icao, package)`.

Códigos de erro: `E_INSTALL_NOT_FOUND`, `E_MULTIPLE_INSTALLS_AMBIGUOUS`, `E_PACKAGES_ROOT_INVALID`, `E_SIM_NOT_RUNNING`, `E_SIM_EDITION_MISMATCH`, `E_AIRPORT_LIST_TRUNCATED` (lista com poucos itens/duplicados), `E_FACILITY_REQUEST_FAILED`, `E_LINK_BROKEN`, `E_PROVENANCE_AMBIGUOUS`.

Regras de validação: (1) rejeitar extração com `appVersion` de MSFS 2024; (2) deduplicar ICAO+região e contar duplicados (sinal do bug de lista); (3) todo campo ausente na API recebe estado explícito, nunca valor padrão; (4) nenhum dado de carta ou de fonte externa é gravado no banco operacional; (5) o relatório de extração nunca grava caminhos absolutos com nome de usuário em artefatos versionáveis; (6) nada extraído da instalação vai para o repositório (`CLAUDE.md`).

### Fluxo de extração proposto

```mermaid
flowchart TD
    A[Início: usuário pede preparar base] --> B[Localizar UserCfg.opt da edição MSFS 2020]
    B --> C{Encontrou uma instalação válida?}
    C -- não --> C1[Usuário informa InstalledPackagesPath manualmente] --> D
    C -- múltiplas --> C2[Usuário escolhe a edição/instalação] --> D
    C -- sim --> D[Validar Community, Official, fs-base, fs-base-nav]
    D --> E[Inventário frio: listar pacotes, manifest.json, layout.json, Content.xml, tipo de link]
    E --> F[Calcular impressão digital da instalação]
    F --> G{Simulador em execução e conectado?}
    G -- não --> G1[Aguardar; mostrar instrução ao usuário] --> G
    G -- sim --> H[Ler versão e build via SIMCONNECT_RECV_OPEN]
    H --> I[Obter lista de ICAOs: RequestFacilitiesList]
    I --> J{Lista plausível? sem truncamento nem duplicados em massa}
    J -- não --> J1[Marcar E_AIRPORT_LIST_TRUNCATED e adotar fonte alternativa dentro do simulador] --> K
    J -- sim --> K[Para cada aeroporto: RequestFacilityData com definição de campos]
    K --> L[Normalizar e gravar com estado: presente / ausente / não extraível / incompleto]
    L --> M[Inferir proveniência e nível de confiança]
    M --> N{Origem ambígua?}
    N -- sim --> O[Diagnóstico com o usuário: desativar candidato, reextrair, confirmar]
    O --> P
    N -- não --> P[Verificação de integridade e relatório de lacunas]
    P --> Q[Gravar ExtractionRun e impressão digital]
    Q --> R[Monitor de mudanças: comparar impressão digital a cada inicialização]
    R -->|diferença| S[Marcar banco como possivelmente desatualizado e oferecer reextração]
```

## 5. Observações sobre os requisitos

- **3.4 / 6.3 "ordem/prioridade de carregamento":** só é obtível de modo EXPERIMENTAL (via `Content.xml`, sem documentação oficial). Refinamento sugerido: "o aplicativo registra a prioridade lida quando disponível, mas a verdade do aeroporto efetivo é a observação por SimConnect".
- **6.3 "identificar conflitos entre cenário padrão e addons":** sem BGL e sem campo de pacote no SimConnect, só se identifica o *potencial* de conflito (mais de um pacote de cenário que pode cobrir o ICAO) e o conflito *observado* por diferença de impressão digital em teste de desativação. Requisito derivado: "conflito = candidato; efetivo = confirmado".
- **6.2 e navdata de terceiros:** pacote de navdata instalado (ex.: Navigraph) traz dado do mundo real para dentro do simulador. Pede ADR do arquiteto-chefe: aceitar como "dado do simulador" com rótulo `TERCEIROS_NO_SIMULADOR` (recomendado) ou excluir.
- **6.1 "aeroportos presentes no mundo do MSFS":** depende de a lista de ICAOs por SimConnect ser confiável (risco do bug). Requisito derivado: contagem de controle (ordem de ~40.000 no 2020) e alerta se muito menor.
- **6.1 "espaço aéreo, aerovias":** versão não verificada que o SimConnect 2020 os exponha (no 2024 não; fonte 14). Marcar como possivelmente indisponível; R01-Q08 e R04-Q02 respondem.
- **Requisito derivado:** o extrator nunca grava nem modifica `UserCfg.opt`, `Content.xml` ou links.
- **Requisito derivado:** após cada Sim Update o banco passa a "possivelmente desatualizado" automaticamente.
- **R09/R03:** os campos de proveniência acima são o mínimo; nomes de campos de Facilities prevalecem os de R01.

## 6. Riscos, incertezas e o que não foi verificado

**Páginas que não abriram ou não confirmaram (nada foi preenchido de memória como lido):**
- `devsupport.flightsimulator.com`: quatro leituras falharam por erro de certificado ("unable to verify the first certificate") — threads "Get community folder location programmatically" (8984), "Define the loading order of installed packages" (12456), "Provide readable airport data for Little Navmap" (11926) e "Access to airport data" (3076). As informações dessas páginas aparecem aqui apenas como resumo de resultados de busca, marcadas como não abertas. A thread "SimConnect Facilities API enhancements for developers" (17523) só apareceu como título em resultado de busca; **não lida**.
- Retornaram 404 (URLs que tentei): `docs.flightsimulator.com/html/Developer_Mode/Project_Editor/Packages.htm`, `.../Programming_Tools/SimConnect/API_Reference/Facilities/Facilities.htm`, `.../SimConnect_RequestFacilitiesList_EX1.htm` (a grafia correta da árvore 2020 parece ter erro de digitação, `SimConnect_RequestFacilitesList.htm`), `.../Project_Editor/File_Formats/BGL_Files.htm`; e duas páginas da árvore 2024 por URL presumida. Não consegui, portanto, ler páginas 2020 dedicadas ao formato do pacote/`manifest.json`/`layout.json` nem ao BGL.
- Notas de versão do SDK 2020: li só os primeiros 100.000 de ~185.000 caracteres; a "última versão 0.24.5" é a que apareceu na leitura parcial, sem data; entradas de Facilities depois desse trecho (incluindo campos TAXI_*) não foram vistas.
- **Contrato de licença do jogo MSFS 2020 (Store/Steam) e regras de uso de conteúdo:** **não localizado**. Só li o EULA do SDK (fonte 5) e o do MSFS 2024 na Steam (fonte 17, resumo parcial). A licença de ler arquivos do jogo para uso pessoal está **indeterminada**; precisa de leitura pelo proprietário/arquiteto na instalação (o texto é exibido na instalação/loja) antes de qualquer decisão sobre BGL.
- Licença do Little Navmap em si: não aberta; só a do navdatareader (GPL v3 ou posterior, wiki).

**Incertezas técnicas que só o simulador real resolve:**
1. `RequestFacilitiesList` devolve ~40.000 aeroportos únicos hoje? (o bug de 1.243 com ~30 repetições; último relato mai/2023, sem correção registrada).
2. `RequestFacilityData` responde para qualquer aeroporto ou só dentro da reality bubble/cache?
3. Os dados devolvidos refletem o addon ativo (prevalência de pacotes) e incluem add-ons protegidos?
4. Quais campos TAXI_*, aprons, espaço aéreo, aeroporto fechado existem no 2020 atual.
5. Tempo real de extração mundial.
6. Regra exata de `Content.xml` no Sim Update atual; relatos conflitantes (alfabética, prioridade, dependência).
7. Se `layout.json` traz tamanho/data confiáveis para detecção de mudança.
8. Locais padrão de `UserCfg.opt` na Steam (a fonte indicou que é a parte menos certa; não há documento oficial).
9. Comportamento de junction versus symlink com os pacotes do 2020.

**Mudanças entre Sim Updates que não pude datar:** mudança de formato BGL (SU6 apron, SU9 procedimentos, SU10 `Content.xml`, SU12) conforme changelog do navdatareader (sem datas); SDK 0.19.0 → 0.23.0 (Facilities) sem número de Sim Update nas páginas lidas.

**Limite das fontes:** boa parte das afirmações de formato de pacote, caminhos e ordem de carga vem de comunidade/fóruns (EXPERIMENTAL). A leitura das páginas foi feita por ferramenta que resume o texto; as frases decisivas devem ser reconferidas na fonte original.

## 7. Fontes

1. SimConnect_AddToFacilityDefinition — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Facilities/SimConnect_AddToFacilityDefinition.htm — 2026-11-16 — oficial (árvore 2020).
2. SDK Overview — https://docs.flightsimulator.com/html/Introduction/SDK_Overview.htm — 2026-11-16 — oficial (2020).
3. Package Tool XML Definitions — https://docs.flightsimulator.com/html/Additional_Information/Tools/Package_Tool/Package_Tool_XML_Definitions.htm — 2026-11-16 — oficial (2020).
4. The Virtual File System (janela do modo desenvolvedor) — https://docs.flightsimulator.com/html/Developer_Mode/Menus/Tools/The_Virtual_File_System.htm — 2026-11-16 — oficial (2020).
5. SDK EULA — https://docs.flightsimulator.com/html/Introduction/SDK_EULA.htm — 2026-11-16 — oficial.
6. SimConnect_RequestFacilitiesList (URL com grafia "Facilites") — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Facilities/SimConnect_RequestFacilitesList.htm — 2026-11-16 — oficial (2020).
7. SimConnect_SubscribeToFacilities_EX1 — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Facilities/SimConnect_SubscribeToFacilities_EX1.htm — 2026-11-16 — oficial (2020).
8. SIMCONNECT_FACILITY_LIST_TYPE — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Structures_And_Enumerations/SIMCONNECT_FACILITY_LIST_TYPE.htm — 2026-11-16 — oficial (2020).
9. SubscribeToFacilities / RequestFacilitiesList: only returns the first 1243 airports — https://forums.flightsimulator.com/t/subscribetofacilities-requestfacilitieslist-only-returns-the-first-1243-airports/343835 — 2026-11-16 — comunidade (fórum oficial).
10. Release Notes do SDK (leitura parcial) — https://docs.flightsimulator.com/html/Introduction/Release_Notes.htm — 2026-11-16 — oficial (2020).
11. SimConnect_RequestFacilityData — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Facilities/SimConnect_RequestFacilityData.htm — 2026-11-16 — oficial (2020).
12. navdatareader, wiki — https://github.com/albar965/navdatareader/wiki — 2026-11-16 — repositório (GPL v3+).
13. navdatareader, CHANGELOG — https://www.github.com/albar965/navdatareader/blob/master/CHANGELOG.txt — 2026-11-16 — repositório.
14. Little Navmap FAQ — https://albar965.github.io/littlenavmap-faq.html — 2026-11-16 — repositório/documentação do projeto.
15. Which BGL file format does MSFS use? — https://forums.flightsimulator.com/t/which-bgl-file-format-does-msfs-use/327508 — 2026-11-16 — comunidade (fórum oficial).
16. FS20 BGL File Format (FSDeveloper wiki) — https://www.fsdeveloper.com/wiki/index.php/FS20_BGL_File_Format — 2026-12-07 — comunidade.
17. Microsoft Flight Simulator 2024 EULA (Steam) — https://store.steampowered.com/eula/2537590_eula_1 — 2026-12-07 — oficial de loja (só 2024).
18. SIMCONNECT_RECV_OPEN — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Structures_And_Enumerations/SIMCONNECT_RECV_OPEN.htm — 2026-12-07 — oficial (2020).
19. Navigraph forum, "MSFS SU10 & Navigraph Priority in Content Folder" — https://forum.navigraph.com/t/msfs-su10-navigraph-priority-in-content-folder/9349 — 2026-12-07 — comunidade/fornecedor.
20. Two different community folders — https://forums.flightsimulator.com/t/two-different-community-folders/489790 — 2026-12-07 — comunidade (fórum oficial).
21. Resultados de busca sobre `InstalledPackagesPath`/`UserCfg.opt` (guias de flyawaysimulation.com e fóruns; páginas não abertas individualmente) — consulta "MSFS 2020 InstalledPackagesPath UserCfg.opt..." — 2026-11-16 — comunidade, resumo de busca.
22. Resultados de busca sobre ordem de carga/`Content.xml` (inclui thread 12456 do fórum de desenvolvedores, não aberta, e tópicos do AVSIM) — 2026-11-16 — comunidade, resumo de busca.
23. Resultados de busca sobre Addons Linker, junctions e symlinks (fóruns oficiais e flyawaysimulation.com) — 2026-12-07 — comunidade, resumo de busca.
24. Resultados de busca sobre VFS no 2024 — https://docs.flightsimulator.com/msfs2024/html/2_DevMode/Menus/Tools/The_Virtual_File_System.htm (apareceu em busca; página não aberta) — 2026-11-16 — oficial (só 2024).
