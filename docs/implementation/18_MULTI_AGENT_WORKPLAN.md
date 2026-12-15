# 18 — Plano de trabalho multiagente

**Estado: parcial.** Cobre a orquestração da **Fase 0** (pesquisa e especificação): papéis, premissas comuns, formato dos relatórios e um pacote de delegação por frente. Os pacotes de trabalho de implementação das Fases 1–9 (master prompt, seção 19.5) serão acrescentados na seção 7 depois da consolidação da pesquisa.

Origem: `prompts/MASTER_PROMPT_ATC_MSFS2020_REVISADO.md`, seções 19 a 22.

## 1. Papéis

| Papel | Modelo | Responsabilidade |
|---|---|---|
| Arquiteto-chefe | Agente principal da sessão | Visão global, escopo de cada agente, premissas comuns, revisão crítica, resolução de contradições, ADRs, integração dos documentos 00–20 |
| Agente de requisitos | Opus 5.5 | Extrair os requisitos do master prompt, um a um (docs 01 e matriz de rastreabilidade) |
| Agentes de pesquisa de arquitetura/decisão crítica (R04, R05) | Opus 5.5 | Frentes cujo resultado define a arquitetura central ou envolve termos contratuais |
| Agentes de pesquisa delimitada (demais frentes) | Sonnet 5.5 | Levantamentos técnicos com perguntas fechadas e fontes verificáveis |

Regras: agentes especializados **propõem**; não decidem a arquitetura global nem alteram contratos compartilhados. Cada agente escreve **somente** o próprio arquivo. Nenhum agente executa comandos Git: o arquiteto-chefe revisa e faz os commits.

## 2. Premissas comuns (valem para todas as frentes)

1. **Simulador-alvo: Microsoft Flight Simulator 2020.** Documentação do MSFS 2024 não vale automaticamente. Toda afirmação sobre SDK/SimConnect indica a que versão se aplica: `2020 confirmado`, `só 2024` ou `versão não verificada`.
2. **ADR-0001:** a única fonte de verdade operacional são os dados efetivamente instalados e ativos no MSFS 2020. Dado ausente no simulador fica indisponível; nenhuma base do mundo real preenche lacunas.
3. **ADR-0002:** cartas e fontes externas são opcionais e isoladas em tipos de dados, APIs internas, armazenamento e interface.
4. **ADR-0003:** um motor operacional determinístico decide o que pode acontecer; a IA interpreta a transmissão e formula a fraseologia dentro das ações permitidas. A IA nunca envia comandos arbitrários ao simulador.
5. **ADR-0004:** controladores são entidades separadas; o handoff respeita a frequência efetivamente sintonizada no cockpit.
6. **Hipóteses, não decisões:** C#/.NET fora do processo do simulador, WPF/WinUI 3, SQLite, Whisper, Piper etc. são hipóteses do master prompt. Avalie-as contra alternativas; não as presuma.
7. **Ambição com honestidade:** não reduza o escopo; não esconda problemas. Diferencie sempre as seis categorias da seção 3.
8. **Legalidade:** nada de scraping, engenharia reversa de autenticação, captura de cookies ou contorno de termos de uso. Para licenças e termos, só a documentação oficial atual.
9. **Uso:** aplicativo de uso pessoal do proprietário, em um computador, só para simulação. O código-fonte fica em repositório **público** (risco R-07): considere os dois fatos ao analisar termos de provedores.
10. **Sem código de aplicação.** Pseudocódigo, esquemas JSON, DTOs e trechos ilustrativos curtos são permitidos.
11. **Vocabulário provisório de módulos** (master prompt, seção 18), a usar nos relatórios para manter os nomes consistentes: SimConnect Bridge, Aircraft State Monitor, Radio Frequency Manager, ATC Station Resolver, ATC Engine, ATC Agent, PM Agent, AI Provider Manager, STT Engine, TTS Engine, Radio Audio Processor, Airport Facilities Manager, Simulator Content Extractor, Taxiway Graph Engine, Simulator Database Manager, Optional Charts Manager, Traffic Monitor, External Traffic Provider, AI Traffic Injector, Flight Session Manager, User Interface, Configuration Manager, Logging and Diagnostics. Proponha mudanças na seção 4 do relatório; não renomeie por conta própria.
12. **Idioma:** documentos em português do Brasil; nomes de módulos, identificadores, SimVars e APIs em inglês, como nas fontes.
13. **Privacidade:** não inclua em buscas, URLs ou relatórios nenhum dado pessoal, nome de usuário, e-mail ou caminho local da máquina. Exemplos de caminho usam marcadores como `<InstalledPackagesPath>`.
14. **Sem downloads** de pacotes do MSFS, cartas, bases de dados, modelos ou executáveis. A pesquisa é de leitura.

## 3. Formato obrigatório do relatório de pesquisa

Arquivo: `docs/research/R<NN>_<SLUG>.md` (nome fixado em cada pacote). Estrutura:

```
# R<NN> — <título>
Frente · modelo do agente · data da consulta · estado (completo / parcial + o que falta)

## 1. Resumo executivo
5 a 12 conclusões, cada uma com a categoria e o grau de confiança (alto/médio/baixo).

## 2. Respostas às perguntas
Uma subseção por pergunta do pacote (mesmo identificador, ex.: R01-Q03):
resposta direta · categoria · versão do simulador a que se aplica · evidências [n].

## 3. Alternativas comparadas e recomendação
Tabela por decisão em aberto: complexidade, confiabilidade, desempenho, custo, manutenção,
dependências, riscos, facilidade de implementação pelo Opus 5.5. Recomendação = proposta.

## 4. Propostas de contratos e interfaces
Interfaces, eventos, DTOs, esquemas JSON, estados, códigos de erro, regras de validação
que a frente sugere. Marcar como PROPOSTA.

## 5. Observações sobre os requisitos
Requisitos do master prompt que a pesquisa mostrou inviáveis, parciais, ambíguos ou que
precisam de refinamento; requisitos derivados sugeridos.

## 6. Riscos, incertezas e o que não foi verificado
Inclui o que só pode ser comprovado com o simulador real em execução.

## 7. Fontes
Lista numerada: título · URL · data da consulta · tipo (oficial / repositório / comunidade).
```

Categorias obrigatórias (master prompt, seção 21) — use exatamente estes rótulos:

| Rótulo | Significado |
|---|---|
| `DOCUMENTADO` | Consta de documentação oficial |
| `COMPROVADO` | Há implementação pública que demonstra (cite o projeto) |
| `POSSÍVEL` | Viável mediante desenvolvimento adicional; sem prova direta |
| `EXPERIMENTAL` | Funciona de modo instável, não oficial ou sujeito a quebra |
| `INDISPONÍVEL` | Não existe ou não é permitido |
| `ASSINATURA` | Depende de assinatura, chave ou autorização |

Critérios de aceitação comuns a todos os relatórios:

- Todas as perguntas do pacote respondidas, ou marcadas como não resolvidas com o que foi tentado.
- Toda afirmação técnica relevante com fonte, link e data. Nenhuma especulação apresentada como fato.
- Versão do simulador indicada em cada afirmação sobre SDK/SimConnect.
- Recomendação com comparação de alternativas, não só a opção preferida.
- Nenhuma violação das premissas da seção 2. Somente o próprio arquivo foi criado.

Incertezas que todo agente deve registrar: o que depende de teste no simulador real; o que mudou entre versões do MSFS 2020 (Sim Updates) e não pôde ser datado; páginas oficiais inacessíveis; divergências entre fontes.

## 4. Frentes de pesquisa da Fase 0

As dez frentes sugeridas pelo master prompt foram mantidas; as cartas opcionais ganharam uma frente própria e pequena (R11), porque o assunto é licenciamento e não se confunde com o banco operacional.

| ID | Frente | Arquivo | Modelo | Seções do master prompt | Documentos que alimenta |
|---|---|---|---|---|---|
| R01 | SimConnect e SDK | `R01_SIMCONNECT_SDK.md` | Sonnet 5.5 | 3.1–3.4, 12.1, 17 | 03, 06 |
| R02 | Extração de conteúdo do simulador | `R02_SIMULATOR_CONTENT_EXTRACTION.md` | Sonnet 5.5 | 3.4, 3.5, 6.1–6.3, 6.5 | 04, 13 |
| R03 | Aeroportos e táxi | `R03_AIRPORT_TAXI.md` | Sonnet 5.5 | 3.4, 5 | 07 |
| R04 | Arquitetura ATC | `R04_ATC_ARCHITECTURE.md` | Opus 5.5 | 4, 11, 13 | 05, 06, 15 |
| R05 | IA e provedores | `R05_AI_PROVIDERS.md` | Opus 5.5 | 7, 8, 11 | 08, 09 |
| R06 | Áudio | `R06_AUDIO_STT_TTS.md` | Sonnet 5.5 | 9, 10 | 10 |
| R07 | Tráfego | `R07_TRAFFIC.md` | Sonnet 5.5 | 12 | 12 |
| R08 | Windows/UI | `R08_WINDOWS_UI.md` | Sonnet 5.5 | 14, 16, 17 | 14, 02 |
| R09 | Dados e persistência | `R09_DATA_PERSISTENCE.md` | Sonnet 5.5 | 6.5, 15 | 13 |
| R10 | Testes e confiabilidade | `R10_TESTING_RELIABILITY.md` | Sonnet 5.5 | 13, 16, 17 | 15, 16 |
| R11 | Cartas externas opcionais | `R11_OPTIONAL_CHARTS.md` | Sonnet 5.5 | 6.4 | 11 |

Dependências: as frentes são independentes para a pesquisa e rodam em paralelo. R03 e R09 usam nomes de campos que R01 e R02 confirmam; na consolidação, R01/R02 prevalecem sobre suposições de R03/R09.

## 5. Pacotes de delegação

Cada pacote traz os itens exigidos pela seção 19.3 do master prompt. Os itens iguais para todos estão nas seções 2 e 3 acima e valem por referência: **contexto mínimo** (ler `CLAUDE.md`, este documento e as seções citadas do master prompt), **formato** (seção 3), **interfaces a respeitar** (premissa 11 e ADRs), **critérios de aceitação comuns** e **incertezas a registrar** (seção 3).

### R01 — SimConnect e SDK

- **Objetivo e escopo:** determinar, para o MSFS 2020, a superfície exata do SimConnect necessária ao produto: conexão, dados da aeronave, rádios, plano de voo, Facilities, eventos e limites.
- **Requisitos relacionados:** master prompt 3.1, 3.2, 3.3, 3.4 (API), 12.1 (só a superfície da API), 17.
- **Perguntas:**
  - R01-Q01: Qual a versão atual do SDK do MSFS 2020 e do SimConnect? A biblioteca gerenciada (`Microsoft.FlightSimulator.SimConnect`) funciona com quais runtimes .NET (Framework, .NET 6+), exige x64, exige janela/laço de mensagens ou aceita handle de evento? Quais alternativas existem (cliente nativo C++, módulo WASM dentro do simulador, wrappers da comunidade) e o que cada uma acrescenta?
  - R01-Q02: Como manter conexão persistente: detectar o simulador abrindo e fechando, reconectar, identificar versão/build do simulador pela conexão, e quais eventos de sistema (`SimStart`, `Pause`, `AircraftLoaded`, `FlightLoaded`, `Crashed` etc.) existem no MSFS 2020?
  - R01-Q03: Para cada dado da seção 3.2 do master prompt, qual o SimVar exato, a unidade, se é só leitura, e a periodicidade recomendada de requisição? Entregar tabela.
  - R01-Q04: Para cada item da seção 3.3 (rádios COM), qual o SimVar ou evento exato, com índices; quais existem no MSFS 2020 e quais só no 2024? Cobrir frequência ativa e em espera, `COM ACTIVE FREQ IDENT/TYPE`, distância e proa, `COM RECEIVE`, `COM TRANSMIT`, seleção do transmissor, volume, estado do painel de áudio, espaçamento 8,33 kHz. Há relatos documentados de aeronaves de terceiros que não refletem os rádios nos SimVars padrão?
  - R01-Q05: Como ler o plano de voo ativo e identificar origem e destino (SimVars GPS, plano carregado no simulador, arquivo `.PLN`)? Quais os limites com FMS de aeronaves de terceiros?
  - R01-Q06: Como descobrir capacidades por aeronave? O SimConnect do MSFS 2020 lê variáveis locais (L:vars) e eventos H diretamente? Se não, quais mecanismos existem (dados de cliente, ponte WASM, projetos existentes) e com que risco?
  - R01-Q07: API de Facilities (`SimConnect_AddToFacilityDefinition`, `RequestFacilityData`, `RequestFacilitiesList`, `SubscribeToFacilities` e variantes): em que versão/Sim Update do MSFS 2020 cada função entrou? Quais tipos de facility e campos existem no 2020 (AIRPORT, RUNWAY, START, FREQUENCY, HELIPAD, APPROACH, DEPARTURE, ARRIVAL, TAXI_POINT, TAXI_PARKING, TAXI_PATH, TAXI_NAME, JETWAY, VOR, NDB, WAYPOINT, ROUTE) e quais só no 2024? É possível enumerar o mundo inteiro ou só a região carregada? Os dados retornados refletem o cenário de addon ativo?
  - R01-Q08: O SimConnect do MSFS 2020 expõe limites de espaço aéreo, setores ou fronteiras de controle? Se não, o que existe?
  - R01-Q09: Quais eventos permitem a um aplicativo externo atuar no cockpit (sintonizar rádios, transponder, configurações) e quais as limitações conhecidas?
  - R01-Q10: Boas práticas e limites de desempenho: períodos de requisição, dados só quando mudam, volume de dados, impacto no simulador.
  - R01-Q11: O ATC nativo do MSFS 2020 pode ser silenciado ou desativado sem afetar os SimVars de rádio? Como evitar conflito entre o ATC nativo e este aplicativo?
- **Fontes:** documentação oficial do SDK do MSFS 2020 (`docs.flightsimulator.com`, conferindo a versão: há árvores separadas para 2020 e 2024), notas de versão do SDK, fóruns oficiais de desenvolvedores (`devsupport.flightsimulator.com`), repositórios de referência no GitHub.
- **Entregável:** `docs/research/R01_SIMCONNECT_SDK.md`, com as tabelas de SimVars, eventos e campos de Facilities.
- **Fora do escopo:** análise de arquivos de pacotes (R02); modelagem do grafo (R03); provedores de tráfego e estratégia de injeção (R07); escolha do framework de UI (R08).
- **Aceitação específica:** tabelas completas para Q03, Q04 e Q07, cada linha com versão do simulador e fonte.

### R02 — Extração de conteúdo do simulador

- **Objetivo e escopo:** determinar como inventariar e extrair, de forma sustentável e fiel, os dados aeroportuários e de navegação que o MSFS 2020 efetivamente usa, com rastreabilidade de origem.
- **Requisitos relacionados:** master prompt 3.4, 3.5, 6.1, 6.2, 6.3, 6.5.
- **Perguntas:**
  - R02-Q01: Como localizar a instalação e os pacotes nas modalidades Microsoft Store/Xbox, Steam e caminho personalizado (por exemplo, `UserCfg.opt` e `InstalledPackagesPath`)? Onde ficam `Official` e `Community`?
  - R02-Q02: Qual a estrutura de um pacote (`manifest.json`, `layout.json`, versão)? Como saber quais pacotes estão ativos e em que ordem/prioridade (por exemplo, `Content.xml`)? Como funciona a substituição de um aeroporto padrão por um addon?
  - R02-Q03: O que é o Virtual File System do MSFS 2020 e um aplicativo externo consegue consultá-lo? O SDK oferece algum mecanismo oficial de leitura ou exportação de dados de cenário?
  - R02-Q04: Quais dados de navegação e de aeroportos estão em arquivos locais e quais são transmitidos sob demanda? Quais pacotes base contêm navdata e aeroportos? Há conteúdo criptografado ou protegido (Marketplace)?
  - R02-Q05: Existe documentação oficial do formato BGL do MSFS 2020? Que ferramentas públicas leem esses dados hoje (cite projetos, licenças e o método que usam)? Quais os riscos técnicos e de licença de ler BGL para uso pessoal local, à luz do contrato de licença do simulador?
  - R02-Q06: Comparar três estratégias: (A) enumeração completa por SimConnect Facilities com o simulador aberto; (B) leitura dos arquivos dos pacotes; (C) híbrida — A como verdade, B para proveniência e detecção de mudanças. Para cada uma: fidelidade ao conteúdo ativo, cobertura de campos, tempo de extração mundial, robustez a atualizações, legalidade.
  - R02-Q07: Como registrar a proveniência (pacote, arquivo, versão) de cada registro? O SimConnect informa de qual pacote veio um aeroporto? Se não, como inferir, e com que confiança?
  - R02-Q08: Como detectar mudanças em pacotes e cenários para marcar o banco como desatualizado (hashes, datas, versões, lista de pacotes)? Como obter a versão do simulador?
  - R02-Q09: Como tratar links simbólicos e gerenciadores de addons na pasta `Community`? E dados de navegação substituídos por terceiros dentro do simulador (por exemplo, navdata de assinatura instalada como pacote)? Isso continua sendo "o que o simulador usa"?
  - R02-Q10: Quando não der para saber qual pacote prevaleceu, que procedimento de diagnóstico e confirmação pelo usuário é viável?
- **Fontes:** documentação oficial do SDK (pacotes, cenários, `Content.xml`), contrato de licença e regras de uso de conteúdo do MSFS, repositórios e documentação de projetos que leem dados do MSFS, fóruns oficiais de desenvolvedores.
- **Entregável:** `docs/research/R02_SIMULATOR_CONTENT_EXTRACTION.md`, com um diagrama Mermaid do fluxo de extração proposto.
- **Fora do escopo:** esquema do banco (R09); modelagem do grafo de táxi (R03); detalhes de chamada da API de Facilities (R01).
- **Aceitação específica:** a comparação de Q06 termina em recomendação com os limites de cada estratégia; nenhuma estratégia depende de bases do mundo real.

### R03 — Aeroportos e táxi

- **Objetivo e escopo:** definir como modelar o aeroporto do simulador como grafo, calcular rotas de táxi, converter rotas em instruções e acompanhar a aeronave no solo.
- **Requisitos relacionados:** master prompt 3.4 e 5.
- **Perguntas:**
  - R03-Q01: Quais os campos exatos de `TAXI_POINT`, `TAXI_PARKING`, `TAXI_PATH`, `TAXI_NAME`, `RUNWAY` e `START` no MSFS 2020 (tipos de ponto, tipos de caminho, largura, limite de peso, designação de pista, índices de nome)? Em que sistema de coordenadas vêm e como converter para latitude/longitude?
  - R03-Q02: Como montar o grafo (nós, arestas, interseções, entradas e saídas de pista, hold short associados a pistas, ligação de estacionamentos)? Quais problemas de qualidade são conhecidos em aeroportos genéricos e de terceiros (taxiways sem nome, hold short ausente, grafos desconexos)?
  - R03-Q03: Dijkstra, A* ou outro: qual função de custo produz rotas que um controlador daria (preferir vias nomeadas, menos curvas, evitar cruzar pistas, restrição por envergadura e largura)?
  - R03-Q04: Como transformar um caminho de nós em instrução falável ("via Alpha, Bravo, hold short runway one zero"), inclusive com trechos sem nome?
  - R03-Q05: Como detectar em tempo real em que segmento a aeronave está, desvio de rota, parada indevida, ultrapassagem de hold short e incursão em pista (geometria, histerese, taxa de amostragem necessária)?
  - R03-Q06: Como desenhar o progressive taxi?
  - R03-Q07: Como escolher pista em uso, estacionamento e ponto de pushback só com dados do simulador (vento, tipos de estacionamento, códigos de companhia)?
  - R03-Q08: Que projetos públicos já fazem roteamento ou exibição de táxi a partir de dados do MSFS, e o que demonstram?
  - R03-Q09: Quando o grafo não permite rota (dados ausentes ou desconexos), quais comportamentos seguros existem sem inventar vias?
- **Fontes:** documentação oficial de Facilities e do formato XML de aeroportos do SDK do MSFS 2020, literatura de roteamento em superfície de aeroportos, repositórios de referência.
- **Entregável:** `docs/research/R03_AIRPORT_TAXI.md`, com modelo de dados proposto do grafo e pseudocódigo do roteador e do monitor de progresso.
- **Fora do escopo:** método de extração (R02); esquema físico do banco (R09); fraseologia completa (R04).
- **Aceitação específica:** algoritmo de detecção de desvio e de hold short descrito com entradas, limiares e casos de borda.

### R04 — Arquitetura ATC

- **Objetivo e escopo:** propor a arquitetura do motor ATC: controladores, jurisdições, resolução de frequência para estação, máquinas de estados, protocolo de handoff, fraseologia e motor determinístico.
- **Requisitos relacionados:** master prompt 4.1, 4.2, 4.3, 11 e 13.
- **Perguntas:**
  - R04-Q01: Que estações compõem uma estrutura realista (Clearance, Ground, Tower, Departure, Approach, Center, e também ATIS, AFIS/Rádio, UNICOM/CTAF, FSS, pátio) e como elas se relacionam com os tipos de frequência que o MSFS 2020 registra? Convém separar Arrival de Approach?
  - R04-Q02: Que dados de espaço aéreo e setores o MSFS 2020 tem, e são acessíveis? Quando não houver dados de setor, que regras determinísticas próprias do aplicativo (distância, altitude, fase) respeitam o ADR-0001 sem importar dados reais?
  - R04-Q03: Algoritmo de resolução frequência → estação: entradas (posição, aeroporto, altitude, alcance, identidade e tipo informados pelo simulador), pontuação de confiança e resultado "desconhecido". Como tratar frequências reutilizadas?
  - R04-Q04: Máquinas de estados: fases do voo e estados de cada controlador. Protocolo de handoff (instrução, cotejamento, troca detectada, chamada inicial). O que fazer se o piloto não troca, troca para a frequência errada ou chama a estação errada? Como operar em aeroporto sem torre ou com frequências ausentes nos dados?
  - R04-Q05: Fontes de fraseologia: ICAO Doc 4444, Anexo 10, Doc 9432; FAA JO 7110.65 e glossário; DECEA (ICA 100-12, MCA 100-16, ICA 100-37) — edições vigentes, disponibilidade e limites de uso. Principais diferenças regionais que o motor precisa parametrizar (inglês ICAO × FAA × português brasileiro).
  - R04-Q06: Taxonomia de intenções das transmissões do piloto (lista da seção 4.3) e regras de cotejamento: que itens exigem readback, como detectar e corrigir readback incorreto, pedido de repetição, emergência.
  - R04-Q07: Fraseologia gerada por gabaritos determinísticos, por modelo de linguagem com validação, ou combinação: comparar. Que parte da transmissão pode ser livre?
  - R04-Q08: Como o motor determinístico produz autorizações sem dados reais: rota a partir do plano de voo, SID/STAR só se existirem nos dados do simulador, altitude inicial, código transponder, altitude de transição, pista em uso, vetoração para a final, separação e sequenciamento com tráfego.
  - R04-Q09: Arquitetura orientada a eventos: vale a pena? Taxonomia de eventos e estado de voo compartilhado propostos.
  - R04-Q10: Contrato de resposta estruturada da seção 11 (campos internos × texto transmitido) e cadeia de validação antes de transmitir.
  - R04-Q11: Como produtos existentes estruturam o ATC, segundo informação pública (referência funcional; nada proprietário)?
  - R04-Q12: Meteorologia e ATIS: de onde vêm vento, QNH e condições usando só o simulador?
- **Fontes:** publicações oficiais ICAO, FAA e DECEA; documentação do SDK do MSFS 2020; documentação pública de produtos de referência.
- **Entregável:** `docs/research/R04_ATC_ARCHITECTURE.md`, com diagramas Mermaid das máquinas de estados e do fluxo de handoff.
- **Fora do escopo:** escolha de provedor de IA (R05); roteamento de táxi (R03); vozes (R06).
- **Aceitação específica:** tabela controlador × responsabilidades × ações permitidas × ações proibidas; tratamento explícito de cada situação excepcional da seção 13.

### R05 — IA e provedores

- **Objetivo e escopo:** determinar, com a documentação oficial atual, como usar IA no aplicativo: assinatura existente, APIs, modelos locais; e propor a arquitetura dos agentes ATC AI e PM AI e da camada de provedores.
- **Requisitos relacionados:** master prompt 7, 8 e 11; risco R-07 e pergunta Q-06 de `docs/RISKS_AND_OPEN_QUESTIONS.md`.
- **Perguntas:**
  - R05-Q01 a R05-Q10: as dez perguntas da seção 8.1 do master prompt, na mesma ordem, respondidas uma a uma com citação da documentação oficial vigente (Claude Pro, Claude Code CLI, modo não interativo, Agent SDK, autenticação por assinatura × API, termos de uso, limites).
  - R05-Q11: O fato de o código-fonte ser público (sem distribuir serviço nem credenciais) muda alguma resposta anterior?
  - R05-Q12: Investigação equivalente para outras assinaturas (ChatGPT Plus/Pro e ferramentas oficiais, Gemini e ferramentas oficiais, outras): há forma oficial de uso programático local?
  - R05-Q13: APIs (Anthropic, OpenAI, Google Gemini, DeepSeek e outras relevantes): modelos atuais, preços na data da consulta, saída estruturada, streaming, cache de prompt, latência típica. Estimar o custo de uma troca ATC típica e de um voo completo, com as premissas explícitas.
  - R05-Q14: Modelos locais (Ollama, LM Studio, llama.cpp): interfaces, saída estruturada, modelos candidatos, requisitos de CPU/GPU/VRAM e convivência com o simulador na mesma GPU.
  - R05-Q15: Camada AI Provider Manager: bibliotecas .NET existentes × interface própria mínima; seleção de provedor e modelo por tarefa (modelo barato × avançado); fallback, cache, orçamento, limites de taxa, modo sem internet e contingência determinística.
  - R05-Q16: Arquitetura dos agentes: como separar ATC AI e PM AI (prompts, contextos, permissões, sessões) usando ou não o mesmo modelo; chamadas sem estado com contexto montado a partir do estado de voo compartilhado × sessões persistentes; como minimizar tokens e latência.
  - R05-Q17: Defesas contra injeção de instruções vindas de fontes externas (transcrição de voz, nomes em dados de cenário, tráfego externo) e contra alucinação.
  - R05-Q18: Tabela comparativa final (alternativas, custos, limitações, permissões, complexidade) e recomendação para o caso de uso pessoal.
- **Fontes:** documentação e termos oficiais dos provedores (para a Anthropic: `code.claude.com/docs`, página de legal e compliance, termos de consumidor, política de uso, documentação do Agent SDK e da API), páginas oficiais de preços, documentação oficial das ferramentas de inferência local.
- **Entregável:** `docs/research/R05_AI_PROVIDERS.md`.
- **Fora do escopo:** STT/TTS (R06); lógica operacional do ATC (R04).
- **Aceitação específica:** cada resposta contratual cita o trecho da fonte oficial e a data; onde a documentação for omissa ou ambígua, dizer isso em vez de concluir. Não propor nenhum método que contorne termos.

### R06 — Áudio (STT, TTS, PTT, VAD, efeitos de rádio)

- **Objetivo e escopo:** selecionar candidatos e arquitetura para captura de voz, reconhecimento, síntese e efeitos de rádio VHF, com latência compatível com comunicação por rádio ao lado do simulador.
- **Requisitos relacionados:** master prompt 9, 10, 10.1, 10.2 e 17.
- **Perguntas:**
  - R06-Q01: STT local e em nuvem: candidatos atuais (Whisper e derivados, alternativas), integração com .NET, desempenho em CPU e em GPU compartilhada com o simulador, qualidade em inglês e português do Brasil, licenças.
  - R06-Q02: Como melhorar o reconhecimento de fraseologia aeronáutica (vocabulário contextual, prompts iniciais com indicativo e aeroporto, modelos ajustados para ATC, pós-processamento de números e indicativos)?
  - R06-Q03: PTT: atalhos globais de teclado e botões de joystick/HOTAS com o simulador em foco. VAD: opções e riscos. Supressão de ruído.
  - R06-Q04: Seleção confiável do destinatário (ATC × PM): dois botões de PTT, palavra de ativação, classificação por conteúdo — comparar e recomendar.
  - R06-Q05: Captura e reprodução de áudio em .NET no Windows: bibliotecas, seleção de dispositivos, mixagem, filas, interrupção de fala.
  - R06-Q06: TTS local, aberto e comercial: candidatos atuais (verificar o estado e a licença de Piper e XTTS; avaliar alternativas), vozes masculinas e femininas, sotaques, inglês e português do Brasil, latência até o primeiro áudio, streaming, licenças de motores e de vozes.
  - R06-Q07: Voz consistente por estação: como atribuir e manter vozes por controlador na sessão.
  - R06-Q08: Cadeia de efeitos de rádio VHF: filtro passa-faixa (faixas típicas), compressão, saturação, ruído, estática, squelch, cliques de início/fim, degradação por distância; parâmetros de intensidade; como implementar em .NET; diferença entre o áudio do ATC e o do PM (intercom).
  - R06-Q09: Orçamento de latência ponta a ponta STT → IA → TTS e estratégias de redução (streaming, pré-síntese, modelos menores).
  - R06-Q10: Configurações que a seção 9 exige (dispositivo, idioma, sensibilidade, PTT, VAD, ruído, timeout, confirmação de transcrição): como cada uma se materializa.
- **Fontes:** repositórios e documentação oficial dos motores, páginas de licença, documentação oficial das APIs de voz, documentação de áudio do Windows/.NET.
- **Entregável:** `docs/research/R06_AUDIO_STT_TTS.md`, com diagrama Mermaid do fluxo STT → IA → TTS.
- **Fora do escopo:** escolha do modelo de linguagem (R05); framework de UI (R08).
- **Aceitação específica:** tabelas comparativas de STT e de TTS com licença, idiomas, latência e integração .NET; cadeia DSP com parâmetros iniciais.

### R07 — Tráfego

- **Objetivo e escopo:** determinar como ler o tráfego do simulador e, opcionalmente, injetar tráfego externo obtido por APIs oficiais.
- **Requisitos relacionados:** master prompt 12 e 12.1.
- **Perguntas:**
  - R07-Q01: Como observar outras aeronaves pelo SimConnect no MSFS 2020 (requisições por tipo de objeto e raio, eventos de objeto adicionado/removido), quais SimVars identificam tráfego de IA (matrícula, companhia, número de voo, modelo, estado, origem/destino), e o que é visível de tráfego offline, ao vivo e multijogador?
  - R07-Q02: Provedores de tráfego real (Flightradar24, OpenSky Network, ADS-B Exchange, adsb.fi e outros relevantes): API oficial, autenticação, termos de uso para este caso, limites, cobertura, preços — na data da consulta. Quais permitem o uso pretendido e quais não?
  - R07-Q03: Funções de AI Objects (`AICreateNonATCAircraft`, `AICreateEnrouteATCAircraft`, `AICreateParkedATCAircraft`, `AISetAircraftFlightPlan`, `AIReleaseControl`, `AIRemoveObject`): comportamento no MSFS 2020 e qual mecanismo representa melhor aeronaves externas.
  - R07-Q04: Movimento: atualização de posição, interpolação e extrapolação, suavidade, sincronização temporal, comportamento no solo. Que técnicas os injetores públicos usam?
  - R07-Q05: Mapeamento de modelos: como saber quais modelos e pinturas estão instalados e associar tipo ICAO e companhia a um título de aeronave; qual o fallback?
  - R07-Q06: Limites de objetos simultâneos, consumo de recursos, limpeza de objetos, aeronaves desaparecidas ou fora da área, identificações duplicadas.
  - R07-Q07: Como evitar duplicar tráfego injetado e tráfego nativo? O aplicativo consegue detectar a configuração de tráfego do simulador?
  - R07-Q08: Como o ATC interage com o tráfego: o que dá para instruir em tráfego nativo e em tráfego injetado, e como manter o provedor de tráfego separado da lógica do ATC?
  - R07-Q09: Tráfego externo é dado do mundo real: como conciliar com o ADR-0001 (o tráfego é exceção expressa do master prompt; pistas, taxiways e frequências continuam vindo só do simulador)?
- **Fontes:** documentação oficial do SimConnect para MSFS 2020, documentação e termos oficiais das APIs de tráfego, repositórios de injetores públicos.
- **Entregável:** `docs/research/R07_TRAFFIC.md`, com diagrama Mermaid do fluxo de injeção.
- **Fora do escopo:** fraseologia para tráfego (R04); UI.
- **Aceitação específica:** tabela de provedores com veredicto de uso permitido e fonte dos termos; nenhuma proposta com scraping.

### R08 — Windows/UI

- **Objetivo e escopo:** recomendar a tecnologia de interface e a estrutura do aplicativo Windows, e como ele convive com o simulador durante o voo.
- **Requisitos relacionados:** master prompt 14, 16 (credenciais, logs) e 17.
- **Perguntas:**
  - R08-Q01: WPF, WinUI 3, Avalonia, WinForms e outras opções pertinentes: comparar por compatibilidade com o SimConnect gerenciado, desempenho, maturidade, facilidade de implementação e manutenção. Qual a versão LTS atual do .NET?
  - R08-Q02: Janela sempre visível sobre o MSFS 2020 (modos de tela do simulador), segundo monitor, janela compacta, modo minimizado e bandeja: o que funciona e com que limites? E em VR?
  - R08-Q03: Atalhos globais e PTT com o simulador em foco: APIs do Windows para teclado e para joystick; conflitos conhecidos.
  - R08-Q04: Vale oferecer também um painel dentro do simulador (painel de barra de ferramentas) como opcional? Como ele se comunicaria com o aplicativo externo?
  - R08-Q05: Estrutura do processo: um processo só ou interface + serviço; hospedagem, injeção de dependências, padrão de apresentação; como manter a interface responsiva com SimConnect, áudio e IA em paralelo.
  - R08-Q06: Armazenamento seguro de chaves de API e credenciais no Windows; onde guardar configurações e dados locais.
  - R08-Q07: Empacotamento, instalação e inicialização junto com o simulador.
  - R08-Q08: Como organizar, em uma interface discreta, todos os itens que a seção 14 pede (lista completa): propor telas e modos.
  - R08-Q09: Biblioteca de logs e diagnóstico adequada.
- **Fontes:** documentação oficial da Microsoft (.NET, WPF, Windows App SDK, APIs do Windows), documentação do SDK do MSFS 2020 (painéis, `exe.xml`), documentação dos frameworks.
- **Entregável:** `docs/research/R08_WINDOWS_UI.md`.
- **Fora do escopo:** motores de áudio (R06); esquema do banco (R09).
- **Aceitação específica:** tabela comparativa de frameworks com recomendação; mapa item da seção 14 → tela/painel.

### R09 — Dados e persistência

- **Objetivo e escopo:** propor a tecnologia e o desenho do banco local: dados do simulador com proveniência, dados externos opcionais isolados, dados do usuário e de sessão.
- **Requisitos relacionados:** master prompt 6.5 e 15.
- **Perguntas:**
  - R09-Q01: SQLite × alternativas embarcadas: comparar para este uso. Acesso a partir de .NET: opções e recomendação.
  - R09-Q02: Consultas espaciais (aeroportos e frequências próximos, ponto em polígono): R*Tree, extensões espaciais ou cálculo em memória?
  - R09-Q03: Esquema proposto para os dados derivados do simulador (aeroportos, pistas, frequências, pontos e caminhos de táxi, estacionamentos, auxílios, pontos de navegação, aerovias, procedimentos), com colunas de proveniência (pacote, arquivo, execução de extração, versão do simulador).
  - R09-Q04: Como representar "ausente no simulador", "não foi possível extrair" e "incompleto" sem ambiguidade?
  - R09-Q05: Separação física e lógica entre banco operacional do simulador, dados externos opcionais (metadados de cartas, tráfego) e dados do usuário/sessão: arquivos separados, esquemas, regras que impeçam contaminação.
  - R09-Q06: Histórico de extrações, verificação de integridade, detecção de banco desatualizado, reconstrução total × atualização incremental.
  - R09-Q07: Migrações de esquema: opções e recomendação.
  - R09-Q08: Dados de sessão: voos, estados operacionais, histórico de comunicações, erros; separação entre permanente e temporário; retenção.
  - R09-Q09: Estimativa de tamanho e de tempo para a base mundial; concorrência entre extrator e aplicativo.
  - R09-Q10: Restrições de licença para armazenar localmente dados derivados do simulador e de terceiros; o que nunca pode ir para o repositório.
  - R09-Q11: Esquemas públicos de referência que representam dados do MSFS: o que ensinam?
- **Fontes:** documentação oficial do SQLite e das bibliotecas .NET, documentação de projetos de referência, contrato de licença do MSFS.
- **Entregável:** `docs/research/R09_DATA_PERSISTENCE.md`, com diagrama Mermaid entidade-relacionamento proposto.
- **Fora do escopo:** método de extração (R02); nomes definitivos de campos de Facilities (R01).
- **Aceitação específica:** esquema com proveniência em todas as tabelas operacionais; regra explícita de isolamento dos dados externos.

### R10 — Testes e confiabilidade

- **Objetivo e escopo:** propor a estratégia de testes e de confiabilidade para um aplicativo que depende de simulador, voz e modelos de linguagem.
- **Requisitos relacionados:** master prompt 13, 16 e 17.
- **Perguntas:**
  - R10-Q01: Pirâmide de testes adequada: o que é unitário, integração, simulação e manual. Frameworks .NET recomendados.
  - R10-Q02: Como testar sem o simulador: abstração do SimConnect, simuladores falsos, gravação e reprodução de sessões; o que pode ir para o repositório (só dados sintéticos) e o que fica local.
  - R10-Q03: Como testar o motor determinístico e as máquinas de estados (cenários roteirizados, testes baseados em propriedades).
  - R10-Q04: Como testar o grafo e o roteador de táxi com aeroportos sintéticos.
  - R10-Q05: Como testar a parte de IA: validação de esquema, transcrições de referência, avaliação de fraseologia, testes adversariais e de injeção de instruções, regra "toda entidade transmitida existe no conjunto permitido pelo motor".
  - R10-Q06: Como testar STT/TTS e a cadeia de áudio com material sintético e redistribuível.
  - R10-Q07: Para cada situação excepcional da seção 13 do master prompt: comportamento esperado de recuperação e como testá-lo.
  - R10-Q08: Testes de desempenho ao lado do simulador: o que medir e como.
  - R10-Q09: O que só se comprova no simulador real: protocolos manuais e listas de verificação por fase.
  - R10-Q10: Integração contínua no GitHub para um projeto Windows sem o simulador: o que é viável.
  - R10-Q11: Auditoria de decisões, logs e mecanismo de emergência para interromper os agentes: como desenhar e testar.
- **Fontes:** documentação oficial dos frameworks de teste e do GitHub Actions, literatura sobre testes de sistemas com modelos de linguagem, projetos de referência.
- **Entregável:** `docs/research/R10_TESTING_RELIABILITY.md`.
- **Fora do escopo:** escolher provedores; desenhar a UI.
- **Aceitação específica:** tabela situação excepcional × detecção × recuperação × teste; lista do que exige simulador real.

### R11 — Cartas externas opcionais

- **Objetivo e escopo:** avaliar fontes de cartas apenas para um recurso opcional, separado e desativável de visualização ou link.
- **Requisitos relacionados:** master prompt 6.4.
- **Perguntas:**
  - R11-Q01: DECEA/AISWEB: API, autenticação, termos, o que pode ser exibido ou armazenado.
  - R11-Q02: Navigraph: programa de desenvolvedores, autenticação, licenciamento, requisitos para um aplicativo pessoal de código público.
  - R11-Q03: FAA e outras fontes relevantes: disponibilidade e condições.
  - R11-Q04: Comparar: só links externos × visualizador embutido × download e cache. O que cada fonte permite?
  - R11-Q05: Como mostrar fonte, data/ciclo e natureza externa; como garantir, na arquitetura, que nada disso alcance o banco operacional.
- **Fontes:** documentação e termos oficiais de cada fonte.
- **Entregável:** `docs/research/R11_OPTIONAL_CHARTS.md`.
- **Fora do escopo:** qualquer uso de cartas como dado operacional.
- **Aceitação específica:** veredicto por fonte, com a citação dos termos.

### REQ — Extração de requisitos

- **Objetivo e escopo:** transformar as seções 2 a 18 do master prompt em requisitos identificados, sem descartar nenhum.
- **Entregáveis:** `docs/architecture/01_PRODUCT_REQUIREMENTS.md` (catálogo: ID, enunciado, seção de origem, critério de aceitação) e a matriz de `docs/REQUIREMENTS_TRACEABILITY.md` (ID → módulos, documentos, frente, fase, tipo de teste).
- **Regras:** um requisito por obrigação verificável; enunciado fiel ao master prompt; prefixos do esquema de `REQUIREMENTS_TRACEABILITY.md`; módulos pelo vocabulário da premissa 11; fases pela sequência de referência; nada de decisão técnica nova.
- **Aceitação:** toda frase normativa das seções 2 a 18 mapeada a pelo menos um ID; IDs únicos; as duas listas com exatamente os mesmos IDs.

## 6. Revisão e integração

1. Cada relatório é conferido contra os critérios da seção 3 e do pacote; lacunas voltam ao agente da frente.
2. Contradições entre frentes são listadas com as evidências de cada lado; a decisão vira ADR em `docs/ARCHITECTURAL_DECISIONS.md` (master prompt, seção 22). Propostas incompatíveis não são misturadas.
3. Afirmações decisivas (as que sustentam um ADR) têm a fonte reaberta e conferida pelo arquiteto-chefe.
4. Os documentos 01–17 são consolidados a partir dos relatórios, com referências cruzadas aos IDs de requisito; a matriz de rastreabilidade é atualizada.
5. `docs/STATUS.md`, `docs/HANDOFF.md`, `docs/RISKS_AND_OPEN_QUESTIONS.md` e `CHANGELOG.md` são atualizados a cada etapa.

## 6A. Consolidação dos documentos 03–16

Depois da revisão dos relatórios, cada documento técnico é escrito por um agente a partir dos relatórios e ADRs, sem nova pesquisa (salvo lacuna pontual, marcada). Regras comuns:

**Leitura obrigatória:** `CLAUDE.md`; `docs/architecture/02_SYSTEM_ARCHITECTURE.md` (contratos comuns — **não podem ser alterados**); `docs/ARCHITECTURAL_DECISIONS.md`; os relatórios indicados no pacote; as linhas de `docs/REQUIREMENTS_TRACEABILITY.md` cujo campo "Documento(s)" cita o número do documento.

**Estrutura de cada documento:**
1. Cabeçalho: estado (`v1`), data, fontes (relatórios e ADRs), requisitos cobertos (lista de IDs).
2. Por módulo do qual o documento é dono (catálogo em 02, seção 2): responsabilidade, entradas, saídas, dependências (só via `Contracts`), interfaces, eventos publicados e consumidos, dados usados, tratamento de falhas — formato da seção 18 do master prompt.
3. Contratos técnicos (master prompt, 20.2): interfaces, eventos (com o envelope de 02 §4), DTOs, esquemas JSON, códigos de erro (prefixo do domínio, 02 §8), estados, regras de validação; pseudocódigo quando necessário. Sem código de aplicação.
4. Diagramas Mermaid pedidos no pacote (master prompt, 20.1).
5. Critérios de aceitação por funcionalidade, citando os IDs de requisito.
6. Itens a validar no simulador real (fase em que serão validados).
7. Riscos e incertezas herdados dos relatórios, com a categoria (DOCUMENTADO, POSSÍVEL etc.) preservada.
8. "Pendências para o arquiteto-chefe": contradições com 02, com ADRs ou com outro documento; propostas de mudança de contrato. **Não** resolver unilateralmente.

**Regras:** não contradizer ADRs aprovadas; ADR "proposta" é tratada como opção, com o documento funcionando nos dois casos; não inventar dados nem números (limiar ausente = "a definir após medição"); preservar a distinção entre fato documentado e proposta; citar o relatório e a seção de origem (`R04 §2 Q03`) em vez de repetir fontes; escrever só os arquivos do pacote; sem git; sem caminhos locais ou dados pessoais.

**Pacotes:**

| Pacote | Documentos | Fontes principais | Modelo |
|---|---|---|---|
| C1 | `05_ATC_ENGINE.md`, `06_RADIO_AND_FREQUENCY_ROUTING.md` | R04, R01 (Q04, Q08, Q11), ADR-0009/0010/0011/0013/0015 | Opus 5.5 |
| C2 | `08_AI_AGENT_ARCHITECTURE.md`, `09_AI_PROVIDER_INTEGRATION.md` | R05, R04 (Q06, Q07, Q10), ADR-0008/0009 | Opus 5.5 |
| C3 | `03_SIMCONNECT_INTEGRATION.md`, `04_SIMULATOR_DATA_EXTRACTION.md` | R01, R02, R03 (Q01), ADR-0007/0014 | Sonnet 5.5 |
| C4 | `07_AIRPORT_AND_TAXIWAY_ENGINE.md` | R03, R01 (Q07), ADR-0007 | Sonnet 5.5 |
| C5 | `10_STT_TTS_AND_AUDIO.md`, `11_OPTIONAL_CHARTS.md`, `14_UI_UX.md` | R06, R11, R08, ADR-0014/0016/0017 | Sonnet 5.5 |
| C6 | `12_TRAFFIC_SYSTEM.md`, `13_DATABASE_AND_DATA_MODELS.md` | R07, R09, R02 (§4), ADR-0007/0011 | Sonnet 5.5 |
| C7 | `15_SECURITY_AND_RELIABILITY.md`, `16_TESTING_STRATEGY.md` | R10, R05 (Q17), R08 (Q06), todos os ADRs | Opus 5.5 |
| — | `17_IMPLEMENTATION_ROADMAP.md`, seção 7 deste documento, revisão cruzada final | todos | arquiteto-chefe |

## 7. Pacotes de trabalho de implementação (Fases 1–9)

Formato da seção 19.5 do master prompt. Base: `docs/implementation/17_IMPLEMENTATION_ROADMAP.md` (objetivos, aceitação e gates de cada fase).

### 7.1 Lições operacionais da Fase 0 (valem para toda delegação)

- **Um entregável por agente**, com escopo de arquivos fechado; dois agentes nunca editam os mesmos arquivos centrais.
- **Gravação por seções** (no máximo ~120–150 linhas por gravação) e **commit de checkpoint** ao fim de cada entregável; a fila de tarefas em `docs/STATUS.md` é o ponto de retomada.
- Agentes em segundo plano travaram nesta máquina por falta de progresso do serviço (seis vezes em 2026-12-09/10) e o limite de uso interrompeu lotes três vezes. Preferir agentes curtos; se travarem, o agente principal faz o trabalho na conversa principal; retomada automática agendada depois do limite (instrução permanente da usuária).

### 7.2 Prompt mestre do agente líder (modelo comum)

```
Você é o agente líder da Fase N do projeto ATC-AI-MSFS2020 (ATC virtual com IA para o MSFS 2020; C#/.NET 10, WPF).
Leia antes de tudo: CLAUDE.md, AGENTS.md, docs/STATUS.md, docs/HANDOFF.md, docs/architecture/02_SYSTEM_ARCHITECTURE.md,
docs/ARCHITECTURAL_DECISIONS.md, docs/implementation/17_IMPLEMENTATION_ROADMAP.md (seção da Fase N) e os documentos listados no pacote.
Objetivo: os objetivos da Fase N no doc 17, e só eles (requisitos de fases futuras ficam no roadmap).
Branch: phase-N/<tarefa>, a partir de main atualizada; PR para main; nunca push direto nem force push em main.
Contratos que você não pode mudar sozinho: os de 02 (catálogo de módulos, camadas, envelope de eventos, Flight State, prefixos de erro)
e os listados no pacote; proposta de mudança vai como pendência para o arquiteto-chefe.
Regras: Ponytail full (menor implementação completa; nunca cortar validação, segurança, tratamento de erros, testes de lógica não trivial);
nenhum dado do simulador, de addon, de voz ou segredo no repositório; fixtures só sintéticas; nenhuma escrita no simulador fora do
Action Permission Layer; a IA nunca fornece valor crítico.
Trabalho: divida em incrementos compiláveis e testáveis; delegue módulos delimitados a auxiliares (prompts no pacote);
revise e integre; rode os testes; execute o protocolo M da fase com a usuária quando exigir o simulador.
Ao terminar: atualize STATUS, HANDOFF, CHANGELOG, a matriz de rastreabilidade (coluna de situação) e os riscos; liste o que não foi
verificado; registre o resumo do protocolo M em docs/testing/ (sem dados pessoais).
```

### 7.3 Pacotes por fase

| Fase | Ler (além do comum) | Pode criar/modificar | Depende de | Interfaces congeladas | Testes e evidência de conclusão | Auxiliares (modelo) |
|---|---|---|---|---|---|---|
| 1 | docs 03, 06 §3.1–3.2, 13 §3.1, 14, 15 §3.1–3.2, 16 | `src/` (solução, Contracts, Bridge, Aircraft State Monitor, Radio Frequency Manager, Flight Session Manager mínimo, Action Permission Layer mínimo, Logging, Configuration, UI compacta), `tests/`, `.github/workflows/ci-pr.yml`, emenda ao ADR-0014 | SDK do MSFS 2020 local | `ISimConnectBridge`, `ISimConnectCommandSink`, envelope de eventos, `AircraftState`, `RadioState` | U/I verdes; contrato da ponte falsa × real; P1 registrado; teste de dependências | spike de cliente SimConnect (Opus); UI compacta (Sonnet); CI (Sonnet) |
| 2 | docs 04, 07 §3.1–3.4, 13 | Extractor, Database Manager, esquemas SQLite, tela de dados, grafo e validador | Fase 1; Q-14, Q-15 | `ISimulatorDatabase`, bloco de proveniência, estados de lacuna | doc 04 §5, 13 §5, 07 §5 (grafo); P2 | esquema e migrações (Sonnet); grafo e calibração (Opus) |
| 3 | docs 05, 06, 07 §3.5–3.6, 08, 09, 10 | Resolver, ATC Engine (Ground/Tower), Renderer e gabaritos, ATC Agent, Validator, AI Provider Manager, PTT/STT/TTS/áudio, roteador mínimo | Fase 2; ADR-0008, ADR-0011, R-09 decididos | `TurnPlan`, `EngineDecision`, `ActionSpec`, resposta do ATC Agent, `GroundingSet`, `StationResolution` | corpus adversarial 100% bloqueado; latência p95 registrada; P3 | gabaritos por perfil (Sonnet); áudio e VHF (Sonnet); validador (Opus); provedores (Sonnet) |
| 4 | doc 07 §3.7–3.10 | monitor de progresso, progressive, pista em uso, estacionamento, pushback; correções de táxi no motor | Fase 3 | eventos do monitor (doc 07 §3.12) | doc 07 §5; limiares calibrados; P4 | monitor (Sonnet) com revisão Opus |
| 5 | docs 05 (completo), 06 §3.6–3.8 | controladores restantes, zonas, delegações, temporizadores, situações excepcionais, sessão | Fase 4; ADR-0010 item 4 | máquinas de estados (doc 05 §3–4) | doc 05 §17; P5 com soak de 2 h | situações excepcionais (Opus); zonas (Sonnet) |
| 6 | docs 11, 13 (procedimentos e navegação) | procedimentos e navegação no banco e no motor; painel de links de cartas isolado | Fase 5 | ADR-0015; isolamento do doc 11 | P6 (hash do banco) | cartas (Sonnet) |
| 7 | docs 08 §3.4, §3.7–3.9, 15 | PM Agent, autonomia, checklists, parada de emergência completa | Fase 5 | `CommandDecision`, `IEmergencyStop`, resposta do PM | doc 15 §5 (parada sob concorrência); P7 | checklists (Sonnet); parada (Opus) |
| 8 | doc 12 | Traffic Monitor, External Traffic Provider, Injector | Fase 5 | `TrafficContact`, isolamento do provedor | doc 12 §5; P8 | provedor (Sonnet); injetor (Sonnet) com revisão Opus |
| 9 | doc 16 §5.8, todos | otimizações, vozes, filtros, diagnósticos, instalador | Fases 6–8 | todos | limiares fixados; P9 | desempenho (Opus); instalador (Sonnet) |

### 7.4 Revisão e integração (agente líder e arquiteto-chefe)

1. Cada incremento: diff revisado contra 02, ADRs e o documento dono; testes da fase verdes; busca por segredos e dados pessoais.
2. Contradição encontrada na implementação: registrar pendência, propor emenda ao documento dono ou ADR; não resolver por conta própria em contrato compartilhado.
3. Antes do PR: atualizar a coluna de situação da matriz de rastreabilidade para os IDs da fase; registrar o que não foi verificado.
4. Merge: só o proprietário (ADR-0005), salvo autorização expressa.
