# Registro de decisões arquiteturais (ADR)

Estados: **proposta** / **aprovada** / **rejeitada**. Decisões ainda não analisadas ficam na lista de pendências ao final; não invente decisões.

ADR-0001 a ADR-0006 foram impostas pelo proprietário nos documentos em `prompts/` — não são conclusões de análise técnica.

A partir do ADR-0007, as decisões vêm da pesquisa da Fase 0 (`docs/research/`) e usam dois estados adicionais:
- **aprovada (arquiteto-chefe, Fase 0):** decisão técnica dentro da autoridade delegada ao arquiteto-chefe pelo master prompt (seção 22). O proprietário pode revogá-la ao revisar o Pull Request.
- **proposta — decisão do proprietário:** muda uma preferência declarada do proprietário, envolve custo, licença/termos ou a interpretação do ADR-0001. Não vale até o proprietário aceitar.

Toda decisão marcada "validar no simulador" precisa ser confirmada na Fase 1 ou 2; se o teste a contradisser, o ADR volta a "proposta".

## ADR-0001 — Dados do MSFS 2020 como única fonte de verdade operacional

- **Estado:** aprovada (definida pelo proprietário; master prompt, seções 2, 3.4 e 6)
- **Contexto:** o ATC precisa de aeroportos, pistas, frequências, taxiways e procedimentos. Esses dados existem tanto no simulador quanto em bases do mundo real, e divergem.
- **Alternativas:** (a) somente dados do simulador; (b) simulador complementado por bases reais; (c) bases reais como principal.
- **Decisão:** (a). O banco operacional deriva 100% do conteúdo instalado e ativo no MSFS 2020. Dado ausente fica indisponível; dado divergente: prevalece o simulador.
- **Justificativa:** o objetivo é reproduzir o ambiente que o usuário está voando, não a realidade atual.
- **Consequências:** exige um extrator/inventário do conteúdo do simulador com rastreabilidade de origem; o sistema precisa tratar lacunas e incerteza explicitamente; resolução de conflito entre cenário padrão e addons vira requisito.

## ADR-0002 — Cartas e fontes externas são recurso opcional e isolado

- **Estado:** aprovada (definida pelo proprietário; master prompt, seção 6.4)
- **Contexto:** cartas externas (AISWEB, Navigraph, FAA) podem ser úteis ao piloto, mas não representam o cenário do jogo.
- **Alternativas:** integrar cartas à base operacional; mantê-las separadas; não oferecê-las.
- **Decisão:** separadas e totalmente desativáveis; nunca alimentam nem corrigem a base operacional.
- **Justificativa:** preserva o ADR-0001 e evita problemas de licenciamento.
- **Consequências:** separação em tipos de dados, APIs internas, armazenamento e interface; a viabilidade e a forma do recurso seguem pendentes.

## ADR-0003 — Motor operacional determinístico; a IA interpreta e formula

- **Estado:** aprovada (definida pelo proprietário; master prompt, seções 7.1, 11 e 13)
- **Contexto:** modelos de linguagem podem inventar autorizações, frequências e rotas.
- **Alternativas:** IA decide livremente; IA restrita por um motor de regras; sistema só por regras, sem IA.
- **Decisão:** um motor determinístico (máquinas de estados, eventos, regras) define o estado e as ações permitidas; a IA interpreta a transmissão do piloto e redige a fraseologia; a saída é validada antes de ser transmitida.
- **Justificativa:** confiabilidade e prevenção de alucinações.
- **Consequências:** contrato de resposta estruturado; validação de saída; modo de contingência determinístico quando não houver IA; camada de permissões entre IA e execução.

## ADR-0004 — Controladores como entidades separadas, com handoff por frequência

- **Estado:** aprovada (definida pelo proprietário; master prompt, seção 4)
- **Contexto:** o proprietário não quer um único agente que troca de personalidade.
- **Alternativas:** agente único; controladores com responsabilidades, estado e permissões próprios.
- **Decisão:** controladores separados; a estação ativa depende da frequência efetivamente sintonizada no cockpit e das instruções de transferência.
- **Justificativa:** realismo operacional.
- **Consequências:** resolvedor de estações baseado nos dados do simulador; máquina de estados de handoff. O desenho concreto está pendente.

## ADR-0005 — GitHub como memória do projeto; branch + Pull Request

- **Estado:** aprovada (definida pelo proprietário; pre-flight, seções 2, 3 e 10)
- **Contexto:** o trabalho passa por contas Claude diferentes, sem histórico compartilhado.
- **Alternativas:** depender do histórico das conversas; versionar tudo no repositório.
- **Decisão:** o repositório público `jeanluyac-sketch/ATC-AI-MSFS2020` é a fonte persistente; trabalho em branches, integração por Pull Request revisado pelo proprietário, sem push direto em `main`.
- **Justificativa:** continuidade entre contas e sessões.
- **Consequências:** `STATUS.md` e `HANDOFF.md` atualizados a cada etapa; nada privado ou licenciado no repositório.
- **Exceções autorizadas (2026-11-16):** uma mensagem de autorização em nome do proprietário, recebida no chat da sessão da executora (sem verificação independente da autoria), permitiu duas exceções pontuais: (1) **um único** commit inicial em `main`, vazio ou só com o `README.md`, para o repositório vazio ter uma branch base; (2) merge imediato do Pull Request de bootstrap pela própria executora (`gh pr merge`). Depois disso a regra volta a valer sem exceções: nenhum push direto em `main`. A mensagem chegou cortada no trecho sobre os PRs da Fase 0; enquanto o proprietário não disser o contrário, esses PRs ficam abertos para ele revisar e fazer o merge. A exceção (1) acabou não sendo usada: o próprio proprietário criou o primeiro commit de `main` (`89de267`) em 2026-11-16.

## ADR-0006 — Ponytail (`DietrichGebert/ponytail`), nível `full`, como skill de código

- **Estado:** aprovada (definida pelo proprietário; pre-flight, seção 9)
- **Contexto:** evitar implementação exagerada sem reduzir o produto.
- **Alternativas:** nenhuma skill; outra skill; Ponytail oficial.
- **Decisão:** Ponytail oficial, nível `full`, via plugin onde houver suporte; `AGENTS.md` oficial como adaptador onde não houver.
- **Justificativa:** menor implementação completa e correta.
- **Consequências:** verificação da skill em cada ambiente; em conflito com requisito explícito, o requisito prevalece.

## ADR-0007 — Extração: SimConnect Facilities como fonte; arquivos só para metadados; sem decodificar BGL

- **Estado:** aprovada (arquiteto-chefe, Fase 0, 2026-12-07) — **validar no simulador** (Q-14)
- **Contexto:** o banco operacional precisa refletir o cenário efetivamente ativo (ADR-0001). Fontes: R02 (Q05, Q06), R01 (Q07).
- **Alternativas:** (A) enumeração por SimConnect Facilities com o simulador aberto; (B) leitura dos arquivos BGL dos pacotes; (C) híbrida: A como verdade, arquivos só para metadados.
- **Decisão:** (C). Os dados operacionais vêm de `SimConnect_RequestFacilitiesList`/`RequestFacilityData`. Dos arquivos, só se leem metadados de texto (`UserCfg.opt` para localizar a instalação, `Content.xml`, `manifest.json`, `layout.json`) para inventário, proveniência inferida e detecção de banco desatualizado. BGL não é decodificado; nada é gravado na instalação do simulador.
- **Justificativa:** só A reflete por construção a precedência que o simulador aplicou e enxerga addons protegidos; B não tem documentação oficial, quebra a cada Sim Update, é cega a `BGL.fsarchive` e tem legalidade indeterminada (R-10).
- **Consequências:** a extração exige o simulador aberto (inventário "frio" sem ele, extração "quente" com ele). O SimConnect não informa o pacote de origem: proveniência inferida com nível de confiança e confirmação do usuário quando ambígua (R02-Q07/Q10). Campos que a API não expõe ficam marcados como indisponíveis. Riscos abertos: lista mundial truncada (relatos até 2023) e resposta fora da área carregada — se o teste confirmar o bug, a lista de ICAOs precisa de outra origem **dentro do simulador**. Uma lista de ICAOs informada pelo usuário é aceitável como alternativa (doc 04, fonte S3): ela só diz o que consultar; o conteúdo de cada aeroporto continua vindo do SimConnect *(esclarecimento de 2026-12-10, P04-08)*.

## ADR-0008 — Acesso à IA: Claude API com chave própria como principal; assinatura Pro só como adaptador experimental

- **Estado:** **proposta — decisão do proprietário** (contraria a primeira preferência declarada no master prompt, seção 8, e envolve custo)
- **Contexto:** o proprietário quer usar a assinatura Claude Pro "desde que exista uma forma tecnicamente funcional e permitida". Fonte: R05. Frases decisivas conferidas pelo arquiteto-chefe em 2026-12-07: `code.claude.com/docs/en/legal-and-compliance` diz que o OAuth da assinatura "is designed to support ordinary use of Claude Code and other native Anthropic applications" e que quem constrói produtos ou serviços, inclusive com o Agent SDK, "should use API key authentication"; os Consumer Terms (vigência 8-out-2025, item 7 da seção 3) proíbem acesso "through automated or non-human means, whether through a bot, script, or otherwise", exceto por chave de API ou permissão explícita.
- **Alternativas:** (A) assinatura Pro via `claude -p`; (B) Agent SDK com login da assinatura; (C) Claude API com chave própria; (D) créditos de API dos planos Max/Ultra; (E/F) CLIs de outras assinaturas; (G) outras APIs; (H) modelo local; (I) contingência determinística.
- **Decisão proposta:** principal = (C), modelo pequeno (Haiku 5.5) por padrão e maior (Sonnet 5.5) sob demanda, com teto de gasto obrigatório; fallback = (H) por servidor local compatível com OpenAI; (I) sempre presente. (A) fica como adaptador **experimental, desligado por padrão**, e só deve ser habilitado depois de confirmação por escrito da Anthropic para este caso de uso.
- **Justificativa:** a permissão para (A)/(B) não está escrita e há texto contrário; o master prompt manda não contornar e apresentar a alternativa mais próxima. (C) tem permissão clara, SDK oficial em C#, saída estruturada por decodificação restrita, e custo estimado de US$ 0,04–0,11 por voo (premissas em R05-Q13, não medidas).
- **Consequências:** o app funciona sem nenhum provedor (contingência). A camada AI Provider Manager usa `IChatClient` (`Microsoft.Extensions.AI`) e expõe um slot para a assinatura "quando permitida" (master prompt, 8.5). Chaves só no Windows Credential Manager/DPAPI, nunca no repositório. Latência precisa ser medida (Q-07) antes de fixar modelos. Depende também do R-09.

## ADR-0009 — Transmissão ATC: a IA escolhe e formula dentro do que o motor permite; validador obrigatório; gabaritos como referência e contingência

- **Estado:** aprovada (arquiteto-chefe, Fase 0, 2026-12-07)
- **Contexto:** R04 recomendou texto gerado por gabaritos, com a IA só interpretando; R05 recomendou a IA formulando o texto, com validação e gabarito de reserva. O ADR-0003 (do proprietário) diz que a IA "redige a fraseologia". Os dois relatórios propuseram contratos JSON diferentes.
- **Alternativas:** (a) só gabaritos; (b) só IA, com validação; (c) IA formula a partir de ação e valores fornecidos pelo motor, com validação e gabarito.
- **Decisão:** (c), resolvendo a contradição assim:
  1. O ATC Engine calcula as ações permitidas e **todos** os valores críticos (frequência, pista, altitude/nível, rumo, velocidade, squawk, vias de táxi, procedimento, limite de autorização) e renderiza, para cada ação, o texto de gabarito do perfil regional.
  2. A IA interpreta a transmissão do piloto, escolhe uma ação do conjunto fechado (`enum` montado pelo motor) e redige a transmissão, recebendo o texto de gabarito como referência.
  3. O Transmission Validator reextrai do texto todos os itens críticos e os compara aos valores do motor; rejeita metatexto, markdown e idioma errado. Falhou uma vez: nova tentativa com o motivo. Falhou de novo, ou IA indisponível: transmite o gabarito.
  4. Contrato único de resposta, em camelCase, com base no de R04 (seção 4) e o campo `confidence` de R05: `schemaVersion`, `stateVersion`, `controllerId`, `stationRole`, `radioFrequencyHz`, `recipientCallsign`, `responseType`, `actions[]`, `slots`, `requiresReadback[]`, `transmissionText`, `language`, `profile`, `confidence`. `nextOperationalState` **não** vem da IA: o motor o calcula a partir da ação. Só `transmissionText` vai para TTS e transcrição.
- **Justificativa:** respeita o ADR-0003 (a IA formula) sem dar à IA nenhum valor crítico; o validador torna a alucinação de valores detectável por regra; a contingência reaproveita os mesmos gabaritos.
- **Consequências:** o vocabulário de módulos ganha `Phraseology Renderer` (gabaritos por perfil) e `Transmission Validator` (proposta R04). O cotejamento do piloto é verificado pelo motor, não pela IA.
- **Emenda (2026-12-09, R10 §1 item 2):** o validador nega por padrão. Ele precisa explicar todo token numérico, toda palavra do alfabeto fonético e todo nome próprio do texto com um valor fornecido pelo motor ou com o vocabulário fixo do gabarito; o que sobrar rejeita a transmissão. Verificar só que "os valores esperados aparecem" não detecta alucinação.

## ADR-0010 — Center e setores sem dados de espaço aéreo no SimConnect

- **Estado:** itens 1–3 aprovados (arquiteto-chefe, Fase 0, 2026-12-07); item 4 **proposta — decisão do proprietário**
- **Contexto:** no MSFS 2020, frequências CENTER existem só como filhas de aeroportos; `COM ACTIVE FREQ TYPE` não tem valor para Center; o SimConnect não expõe fronteiras nem setores; o simulador as tem no framework JavaScript interno (`BoundaryFacility`). Fontes: R04-Q01/Q02, R01-Q08.
- **Alternativas:** (a) Center só onde houver frequência CENTER nos dados; (b) "Center lógico" sem frequência; (c) fronteiras do simulador via ponte JS/WASM; (d) frequências de Center declaradas pelo usuário.
- **Decisão:** 1. Center só com frequência CENTER presente nos dados extraídos; fora disso, o app declara "sem serviço de rota" (o piloto mantém a última autorização) e registra. 2. Até existir a ponte, jurisdição e handoffs usam **zonas geométricas definidas pelo aplicativo** (distância, altitude, fase), sempre rotuladas na UI e nos logs como "regra do aplicativo", nunca como dado do simulador. 3. A ponte JS/WASM para `BoundaryFacility` é avaliada como melhoria experimental, não bloqueia nenhuma fase. 4. (d) só se o proprietário aceitar, com isolamento equivalente ao do ADR-0002.
- **Justificativa:** fidelidade ao ADR-0001 sem travar o fluxo de voo.
- **Consequências:** trechos em rota podem ficar sem controlador; o PM e a UI precisam explicar o silêncio. Requisito derivado: no máximo um controlador ativo por aeronave; silêncio quando a estação não for resolvida (R04).

## ADR-0011 — "Dado de cenário" × "regra operacional do aplicativo"

- **Estado:** **proposta — decisão do proprietário** (toca a interpretação do ADR-0001)
- **Contexto:** o simulador não fornece altitude/nível de transição (campos só na documentação 2024), mínimos de separação nem códigos SSR reservados, mas a fraseologia precisa deles. Fontes: R04 (D4), R01-Q07.
- **Alternativas:** (a) sempre indisponível; (b) perfis regionais do aplicativo, explícitos e editáveis, rotulados como regra do aplicativo.
- **Decisão proposta:** (b). Separar no modelo de dados e na UI duas categorias: **dado de cenário** (sempre do simulador; ADR-0001 integral) e **regra operacional** (parâmetro de perfil regional do aplicativo, com valor inicial documentado e editável, nunca gravado no banco operacional do simulador). Perfis iniciais: ICAO-EN, FAA-EN e DECEA-PT; o prefixo ICAO do aeroporto só **sugere** o perfil.
- **Justificativa:** sem isso a fraseologia fica incompleta; com rótulo e separação, não se apresenta regra como dado do cenário.
- **Consequências:** os valores iniciais dos perfis são regras de regulamentação do mundo real; o proprietário decide se isso é aceitável sob o ADR-0001.

## ADR-0012 — Núcleo orientado a eventos, em processo único, com estado de voo de escritor único

- **Estado:** aprovada (arquiteto-chefe, Fase 0, 2026-12-07)
- **Contexto:** o master prompt pede estudar arquitetura orientada a eventos (seção 13) e módulos sem dependências circulares (seção 18). Fontes: R04 (D5), R05-Q16, R08-Q05.
- **Alternativas:** chamadas diretas entre módulos; barramento em processo + estado versionado; broker externo/microsserviços.
- **Decisão:** um processo Windows; barramento de eventos tipado em processo; um **Flight State** versionado cujo único escritor é o Flight Session Manager/ATC Engine; os demais módulos publicam eventos e leem instantâneos imutáveis. Os agentes de IA não conversam entre si: comunicam-se por eventos e pelo estado compartilhado. Chamadas à IA são sem estado por turno, com o contexto montado a partir do Flight State.
- **Justificativa:** testabilidade por gravação e reprodução de eventos, sem a complexidade de serviços distribuídos, para um aplicativo pessoal em um computador.
- **Consequências:** toda decisão carrega a `stateVersion` usada; respostas calculadas sobre estado vencido são descartadas (`E_STALE_STATE`).

## ADR-0013 — Approach com sub-posições derivadas dos dados, sem controlador Arrival fixo

- **Estado:** aprovada (arquiteto-chefe, Fase 0, 2026-12-07)
- **Contexto:** o master prompt pede avaliar separar Arrival de Approach (seção 4.1). Fonte: R04 (D2).
- **Alternativas:** Arrival separado sempre; Approach único; Approach com sub-posições derivadas dos dados.
- **Decisão:** um controlador Approach, com sub-posições (por exemplo, Arrival, Final) **somente** quando os dados de frequência do simulador as distinguirem (tipo e campo `NAME`).
- **Justificativa:** Arrival fixo obrigaria a inventar frequências onde elas não existem.
- **Consequências:** heurística sobre `NAME` em vários idiomas, com resultado "desconhecido" quando não houver certeza.

## ADR-0014 — Plataforma: C# em .NET 10 LTS, x64, WPF; cliente SimConnect escolhido por teste

- **Estado:** **substituída pelo ADR-0020 em 2026-12-24.** Antes: aprovada (arquiteto-chefe, Fase 0, 2026-12-07) — **validar no simulador** (teste de viabilidade no início da Fase 1)
- **Contexto:** o master prompt sugere C#/.NET e WPF/WinUI 3 (seções 3.1 e 14). Fontes: R08 (segunda passada) e R01-Q01. .NET 10 é o LTS atual (suporte até 14-nov-2028); .NET 8 e 9 saíram de suporte em 10-nov-2026. A DLL gerenciada oficial do SimConnect só é documentada para .NET Framework 4.7, com handle de janela; o cliente nativo aceita handle de evento; existe o wrapper SimConnect.NET (MIT, beta).
- **Alternativas:** UI em WPF, WinUI 3, Avalonia, WinForms ou pilha web (Tauri/Electron); cliente SimConnect pela DLL gerenciada oficial, por P/Invoke no cliente nativo ou pelo SimConnect.NET.
- **Decisão:** C# em .NET 10 LTS, x64, WPF com MVVM e `Microsoft.Extensions.Hosting`, em processo único (ADR-0012). Todo acesso ao simulador fica atrás de `ISimConnectBridge`. O cliente SimConnect é escolhido por um teste de viabilidade no simulador real no início da Fase 1, comparando as três opções em .NET 10; o vencedor vira emenda a este ADR. WinUI 3 é a segunda opção de UI.
- **Justificativa:** WPF tem o menor atrito com o handle de janela que o SimConnect gerenciado e o Raw Input (PTT) exigem, interop Win32 simples (sempre visível, bandeja) e não depende do ciclo curto de versões do Windows App SDK; o SDK oficial da Anthropic (.NET Standard 2.0) e `IChatClient` servem a ADR-0008 (compatibilidade com .NET 10 a confirmar por compilação).
- **Consequências:** a aplicação mantém uma janela (mesmo oculta) para mensagens do SimConnect e Raw Input. Se o MSFS rodar como administrador, o app precisa de privilégio compatível, senão o UIPI bloqueia a leitura de teclas (R08). Nenhuma decisão da UI depende da escolha do cliente SimConnect.

## ADR-0015 — Procedimentos (SID, STAR, aproximações) só dos dados do simulador

- **Estado:** aprovada (arquiteto-chefe, Fase 0, 2026-12-07); o proprietário pode revogar no PR
- **Contexto:** a seção 4.1 do master prompt admite SID "selecionada/confirmada por fonte externa opcional nos limites definidos neste documento" (requisito ATC-012); a seção 6.4 diz que cartas externas não substituem procedimentos usados pelo MSFS nem preenchem lacunas. Contradição apontada pela extração de requisitos.
- **Alternativas:** (a) aceitar procedimento confirmado por carta externa mesmo ausente no simulador; (b) só procedimentos presentes nos dados extraídos do simulador; a carta externa serve apenas para o piloto consultar.
- **Decisão:** (b). Os "limites definidos neste documento" a que a seção 4.1 remete são os da 6.2 e da 6.4, que proíbem preencher lacunas com dados externos. Uma fonte externa pode, no máximo, ser exibida ao piloto no recurso de cartas (ADR-0002); o ATC nunca autoriza procedimento ausente nos dados do simulador. Se o piloto pedir um procedimento que não existe nos dados, a resposta é "unable" ou um vetor, nunca o procedimento.
- **Justificativa:** aplica a leitura mais restritiva entre dois textos do proprietário, coerente com ADR-0001 e ADR-0002, que ele mesmo aprovou.
- **Consequências:** ATC-012 é verificado com a regra "toda SID citada existe no banco extraído".

## ADR-0016 — Voz: Whisper local em CPU, Piper como processo separado, destinatário por botão de PTT

- **Estado:** **itens 1 e 2 substituídos pelo ADR-0021 (2026-12-24).** Antes: aprovada (arquiteto-chefe, Fase 0, 2026-12-07) — escolha final de modelo e voz depende de teste A/B com frases ATC sintéticas e do simulador em execução
- **Contexto:** o master prompt pede STT/TTS locais ou em nuvem, vozes por estação, efeitos VHF e seleção confiável entre ATC e PM (seções 9 e 10). Fonte: R06.
- **Alternativas:** STT por whisper.cpp/Whisper.net, faster-whisper (Python), sherpa-onnx (Parakeet) ou nuvem; TTS por Piper, Kokoro, XTTS-v2, nuvem ou voz do Windows; destinatário por dois botões de PTT, palavra de ativação ou classificação por conteúdo.
- **Decisão:**
  1. STT padrão: whisper.cpp via Whisper.net (MIT), modelo multilingual *small* quantizado **em CPU**, porque o simulador ocupa a GPU; GPU opcional; nuvem opcional atrás de `ISttEngine`. Dicas de vocabulário (pistas, taxiways, estações, callsign) vêm só do banco do simulador (ADR-0001).
  2. TTS padrão: Piper (motor GPL-3.0) executado como **processo separado**, instalado pelo usuário, sem embutir nem redistribuir o motor ou as vozes no repositório; vozes com licença verificada uma a uma (pt-BR: as de cadeia CC0). Kokoro (Apache-2.0) como segunda opção local; voz do Windows como contingência; nuvem opcional atrás de `ITtsEngine`. XTTS-v2 e Chatterbox fora do núcleo.
  3. Destinatário decidido por **dois botões de PTT** (rádio e interfone); a IA nunca decide sozinha. A classificação por conteúdo só pede confirmação quando o texto não combina com o botão.
  4. PTT por Raw Input (`RIDEV_INPUTSINK`), em janela própria (ADR-0014). Áudio por NAudio sobre WASAPI.
  5. Efeitos VHF em cadeia própria (passa-faixa ~300–3000 Hz, compressão, saturação, ruído, squelch), com intensidade configurável; parâmetros iniciais de R06, a ajustar por audição.
- **Justificativa:** tudo funciona offline e em CPU; o botão físico elimina a ambiguidade ATC × PM, que o master prompt quer evitar; o processo separado isola o motor GPL do código do projeto, cuja licença ainda não foi definida.
- **Consequências:** latência ponta a ponta só pode ser fixada depois de medida (Q-07); a qualidade de STT em fraseologia pt-BR é desconhecida (nenhum modelo de ATC em português encontrado). Fixtures de áudio do repositório são TTS sintético com vozes CC0, nunca gravações reais. A licença do Piper entra na análise de licença do proprietário (R-06).

## ADR-0017 — Cartas externas: só links na primeira versão, desligado por padrão

- **Estado:** aprovada (arquiteto-chefe, Fase 0, 2026-12-07)
- **Contexto:** ADR-0002 exige recurso opcional e isolado; faltava definir a forma. Fonte: R11. AISWEB: API com chave pessoal mediante formulário, atribuição obrigatória, armazenamento ambíguo. Navigraph: Charts API concedida só a apps dentro do simulador, sem cache, com assinatura do usuário — indisponível para app externo (não reconferido pelo arquiteto-chefe; irrelevante para esta decisão, que não usa Navigraph). FAA: produtos digitais apontados como domínio público (trecho de busca; páginas deram 403).
- **Alternativas:** só links externos; visualizador embutido; download com cache.
- **Decisão:** primeira versão = links para as páginas oficiais por aeroporto, com selo fixo de fonte e natureza externa; recurso desligado por padrão. Visualizador embutido só em fase posterior, FAA primeiro e AISWEB com a chave do próprio usuário, depois de ler os termos integrais. Sem cache.
- **Justificativa:** menor risco de licença; atende ao uso real (o proprietário consulta cartas em outro dispositivo).
- **Consequências:** Optional Charts Manager em assembly próprio, recebendo só o código ICAO e sem nenhuma referência ao banco operacional nem ao ATC Engine; teste de arquitetura de dependências garante o isolamento.

## ADR-0018 — Persistência: SQLite por `Microsoft.Data.Sqlite`, quatro arquivos isolados, banco operacional reconstruído e não migrado

- **Estado:** **suspensa na v0.1 pelo ADR-0022 (2026-12-24).** Antes: aprovada (arquiteto-chefe, Fase 0, 2026-12-09) — volume e tempo de extração a medir no simulador
- **Contexto:** o master prompt sugere SQLite (seção 15) e exige separar dado do simulador, dado externo e dado do usuário (6.2, 6.5, 15). Fonte: R09.
- **Alternativas:** SQLite, DuckDB, LiteDB, SpatiaLite; acesso por `Microsoft.Data.Sqlite` (ADO.NET) ou EF Core; banco único ou arquivos separados.
- **Decisão:** SQLite (versão mínima 3.51.3, verificada na abertura, por causa de bug de corrupção do WAL documentado da 3.7.0 à 3.51.2) via `Microsoft.Data.Sqlite`, SQL escrito à mão, sem EF Core. Quatro arquivos: `sim_ops.db` (só dado do simulador; só o extrator escreve), `ext_optional.db` (tráfego e cartas externos, desativável), `user_data.db` (preferências, configuração de IA e áudio, perfis regionais do ADR-0011, histórico permanente, confirmações de proveniência) e `session_runtime.db` (temporário por voo). Sem chave estrangeira nem `ATTACH` entre arquivos. O banco operacional não tem migração: esquema novo = reextração, gravada em arquivo de preparação e trocada por renomeação atômica depois de validada. Os outros arquivos migram por scripts numerados com `PRAGMA user_version`.
- **Justificativa:** arquivo único por papel, leitura intensa e um escritor cabem no SQLite; o isolamento físico torna a regra do ADR-0001/0002 verificável por teste.
- **Consequências:** toda tabela operacional tem o bloco de proveniência e a coluna `gaps` com os estados `PRESENT`, `ABSENT_IN_SIM`, `NOT_EXTRACTABLE`, `INCOMPLETE`, `NOT_YET_EXTRACTED`; `CHECK` impede origem externa no banco operacional. Nenhum desses arquivos vai para o repositório (`.gitignore`). As 3 categorias de armazenamento de `02_SYSTEM_ARCHITECTURE.md` §6 ficam em 4 arquivos (a de usuário e sessão foi dividida).

## ADR-0019 — Tráfego: nativo só como consciência situacional; injeção por NonATC com posição escrita pelo app; adsb.fi como fonte padrão

- **Estado:** itens 1–4 aprovados (arquiteto-chefe, Fase 0, 2026-12-09) — **validar no simulador**; item 5 (opção paga) **proposta — decisão do proprietário**
- **Contexto:** o master prompt pede dois modos (nativo e personalizado), injeção opcional e proteção contra duplicação (seção 12), só com APIs oficiais. Fonte: R07.
- **Alternativas:** injeção por `AICreateNonATCAircraft` com posição escrita pelo app, por waypoints, por `AICreateEnrouteATCAircraft` com `.pln`, por `AICreateParkedATCAircraft` ou objeto simulado; fontes adsb.fi, adsb.lol, ADS-B Exchange, OpenSky, Flightradar24, airplanes.live.
- **Decisão:**
  1. Tráfego nativo (Modo A) lido por `RequestDataOnSimObjectType` (raio até 200 km) e `ObjectAdded/ObjectRemoved`; é só consciência situacional: o app não remove nem instrui aeronaves que não criou.
  2. Injeção (Modo B): `AICreateNonATCAircraft` + `AIReleaseControl` + congelamento + escrita periódica de posição (`INITPOSITION`), sempre pelo Action Permission Layer; waypoints como alternativa experimental; aeronaves estacionadas opcionais por `AICreateParkedATCAircraft`. Buffer de interpolação (valor inicial proposto 20–40 s) e teto de objetos configurável (valor inicial proposto 20), ambos a calibrar.
  3. Fonte padrão: adsb.fi (sem chave, uso pessoal não comercial, atribuição obrigatória); adsb.lol como alternativa; um único adaptador, porque os formatos são compatíveis. OpenSky não é usado (licença não cobre este uso); Flightradar24 e airplanes.live só depois de ler os termos.
  4. Anti-duplicação por observação (objetos que o app não criou) + escolha explícita do usuário entre nativo, personalizado ou ambos; não há API para ler a configuração de tráfego do simulador.
  5. ADS-B Exchange Community API (US$ 10/mês, chave do usuário) como opção paga.
- **Justificativa:** tráfego real é exceção expressa do master prompt; fica como tipo separado (`ExternalTrafficTrack`) com proveniência, sem tocar aeroportos, pistas ou frequências (ADR-0001).
- **Consequências:** sequenciamento e separação do ATC (doc 05) usam tráfego observado; tráfego multiplayer é tratado como não confiável. O External Traffic Provider não referencia o banco operacional (02 §3 regra 4).

## ADR-0020 — Plataforma: Rust, em vez de C#/.NET; Rattle avaliada e recusada

- **Estado:** aprovada (arquiteto-chefe, 2026-12-24, por pedido da executora de priorizar baixo consumo de RAM). Substitui o ADR-0014. O proprietário pode revogar no Pull Request.
- **Contexto:** o aplicativo roda ao lado do MSFS 2020, que já ocupa a maior parte da memória. A executora pediu baixo consumo de RAM e a avaliação de Rust e da linguagem Rattle, da Anthropic.
- **Alternativas:** C#/.NET 10 com WPF (ADR-0014); Rust; Rattle; C++.
- **Decisão:** Rust estável, alvo `x86_64-pc-windows-gnu`, workspace com crates separados (doc 19 §2).
  - **Rattle recusada.** Segundo o README oficial (github.com/anthropics/rattle, consultado em 2026-12-24), é prévia de pesquisa sem manutenção, desaconselhada para produção, e só gera programas para Linux x86-64 sem glibc. O aplicativo é para Windows e precisa chamar bibliotecas do Windows.
  - O SimConnect é usado pela biblioteca nativa, carregada em tempo de execução; não há dependência do SDK para compilar.
- **Justificativa:** não há coletor de lixo nem máquina virtual na memória; o compilador garante a separação dos módulos (o Cargo recusa ciclos) e a regra "só a camada de permissões escreve no simulador" (`ApprovedCommand` sem construtor público), que em C# dependeriam de testes de arquitetura.
- **Consequências:** o ADR-0012 (processo único, escritor único) continua valendo para o núcleo, com a exceção da voz (ADR-0021); a regra "só `Contracts`" do doc 02 §3 vira o grafo de dependências do doc 19 §2; chamadas ao Windows e ao SimConnect exigem blocos `unsafe`, restritos a módulos marcados. O SDK oficial da Anthropic para Rust está em beta e traz um runtime assíncrono: o adaptador de IA usa HTTPS direto, exceção registrada aqui pelo critério de memória.

## ADR-0021 — Voz: sherpa-onnx em processo sob demanda; Parakeet (EN), FastConformer (PT) e Supertonic 2

- **Estado:** aprovada (arquiteto-chefe, 2026-12-24). Substitui os itens 1 e 2 do ADR-0016 (motores de STT e TTS); os itens 3 a 5 continuam. **Pendência do proprietário:** licença não comercial do modelo de português (abaixo).
- **Contexto:** voz local, gratuita e com pouca RAM. O ADR-0016 deixava a escolha final para um teste comparativo, agora feito.
- **Alternativas medidas:** STT: Parakeet 110M, Moonshine base e tiny, Kroko, Vosk small e Whisper base (inglês); FastConformer e Whisper base (português). TTS: Supertonic 2 e 3, Piper.
- **Medição** (máquina de desenvolvimento, 2026-12-24; 24 áudios sintéticos por idioma, 8 frases ATC; item crítico = dígito, milhar, decimal, lado da pista ou letra fonética; tempos sob carga, só para comparação):

  | STT | Pico de memória | Itens críticos, áudio limpo | Com ruído de rádio | Licença do modelo |
  |---|---|---|---|---|
  | **Parakeet 110M EN + vocabulário** | ~230 MB | 183/189 | 173/189 | CC BY 4.0 |
  | Moonshine base EN | 351 MB | 181/189 | 169/189 | MIT |
  | Whisper base EN | 370 MB | 179/189 | 168/189 | MIT |
  | Kroko EN | 170 MB | 164/189 | 159/189 | CC BY-SA |
  | **FastConformer PT + vocabulário** | ~225 MB | 137/147 | 129/147 | **CC BY-NC 4.0** |
  | Whisper base PT | 368 MB | 114/147 | 82/147 | MIT |

  | TTS | Pico de memória | Vozes | Licença |
  |---|---|---|---|
  | **Supertonic 2** | ~200 MB | 10, as mesmas em EN e PT | OpenRAIL (modelo), MIT (pacote) |
  | Supertonic 3 | ~264 MB | 10 | OpenRAIL |
  | Piper | ~166 MB | 904 EN; 1 por modelo em PT | CC BY 4.0 / CC0; o fonetizador saiu da sherpa-onnx 2.x |

  STT e TTS juntos no mesmo processo: pico de 371 MB (EN) e 408 MB (PT).
- **Decisão:**
  1. Um executável separado, `atc-voice.exe`, com a biblioteca sherpa-onnx (Apache-2.0) carregada em tempo de execução. Nasce no primeiro uso, carrega só o idioma ativo e **termina depois de 90 s sem fala**, devolvendo toda a memória.
  2. STT com busca `modified_beam_search` e vocabulário do turno (estações, vias, indicativo, termos do idioma), pontuação 1,5, **sem dígitos** na lista: com dígitos, os modelos entraram em repetição perigosa.
  3. TTS Supertonic 2, 5 passos. A variedade de vozes vem de voz × velocidade × leve mudança de tom, fixas por estação.
  4. O efeito de rádio vai só na saída; o microfone vai limpo para o STT (o filtro reduziu o acerto de todos os modelos).
  5. Modelos e biblioteca são baixados pelo usuário, do endereço oficial, com SHA-256 conferido. Nada disso entra no repositório.
- **Justificativa:** o melhor acerto por MB nos dois idiomas; uma só biblioteca para tudo; memória ocupada só enquanto se fala.
- **Consequências:** a primeira fala depois do silêncio espera a carga do modelo (~2 s, medido sob carga); o carregamento começa quando o botão de falar desce. O modelo de português **não pode ser usado comercialmente**; o alternativo livre medido (Whisper base) acerta bem menos. Voz humana real não foi testada: os áudios da medição são sintéticos.
- **Emenda (2026-12-25), medido no processo pronto:** 183 MB com o reconhecimento carregado, 297 MB com reconhecimento e fala, 424 MB depois do primeiro uso, 0 depois de fechar. Carga de 2,5 a 6 s para ouvir e 1,6 a 3,2 s para falar, com a máquina ocupada, acima dos ~2 s previstos: o app aquece a voz ao iniciar a sessão, ao trocar de frequência e quando falta cotejar. O vocabulário do turno leva só nomes próprios (estações, fixos, procedimentos): com termos comuns, o reconhecedor cortava o indicativo. Download: 227 MB (inglês), 226 MB (português), 333 MB (os dois).

## ADR-0022 — Persistência da v0.1: arquivos JSON por aeroporto e por voo, sem SQLite

- **Estado:** aprovada (arquiteto-chefe, 2026-12-24) para a v0.1. Suspende o ADR-0018 até existir a extração mundial (Fase 2), quando o SQLite volta a ser avaliado.
- **Contexto:** a v0.1 guarda poucos aeroportos (os visitados), configurações e o histórico de cada voo.
- **Alternativas:** SQLite com quatro arquivos (ADR-0018); arquivos JSON.
- **Decisão:** pastas separadas, uma por origem: `airports/<ICAO>.json` (só dado do simulador, escrito só pela leitura do Facilities), `settings.json` (usuário), `flights/*.jsonl` (histórico) e `audit.jsonl` (auditoria). Gravação atômica. Esquema diferente ou arquivo ilegível → o aeroporto é lido de novo do simulador; nunca se migra nem se conserta dado do simulador.
- **Justificativa:** o volume cabe em arquivos pequenos; evita uma biblioteca em C e um cache de banco na memória; a separação física exigida pelos ADR-0001 e ADR-0002 continua, por pasta.
- **Consequências:** não há consulta entre aeroportos além da lista de referências em memória. Nenhum desses arquivos vai para o repositório.
- **Emenda (2026-12-25):** a raiz é `%LOCALAPPDATA%\ATC-AI`, por usuário e fora da pasta do programa, para o app funcionar também instalado em pasta sem permissão de escrita. As vozes ficam ao lado do executável quando dá para gravar lá; senão, em `voice`, na mesma raiz.
- **Emenda 2 (2026-12-25):** a conversa do voo só é gravada em `flights` se o usuário ligar a opção (vem desligada), e há um botão que apaga as gravadas; a auditoria nunca leva a fala. No MSFS, sem auditoria gravável nenhum comando é enviado e o app só ouve; na demonstração, a auditoria passa para a memória. Um segundo app aberto grava em `audit-2.jsonl`. Cada janela aberta mantém um arquivo `<id>.aberto`: encontrado na abertura seguinte sem dono, ele revela um encerramento anormal, que vai para `falhas.log`. Nas configurações, um valor desconhecido zera só o próprio campo, e campos desconhecidos são preservados ao salvar.

## ADR-0023 — v0.1 como fatia vertical, com simulador de demonstração embutido

- **Estado:** aprovada (arquiteto-chefe, 2026-12-24), autorizada pela executora ("dê início à programação", "autonomia para fazer tudo"). Altera a ordem do doc 17: em vez de completar uma fase por vez, a v0.1 atravessa as Fases 1 a 6 no mínimo necessário para um voo completo.
- **Contexto:** o MSFS 2020 não está instalado na máquina de desenvolvimento. Sem uma fonte de voo, nada operacional seria testável até a integração final.
- **Alternativas:** seguir o roadmap fase a fase; gravar e reproduzir voos reais; simulador de demonstração sintético.
- **Decisão:** um simulador de demonstração, com aeroportos **fictícios** gerados por código, implementa a mesma interface do SimConnect. Serve de demonstração para o usuário e de base para o teste automático do voo completo, com tempo acelerado. A janela mostra sempre, e com destaque, que se trata de demonstração.
- **Justificativa:** o ADR-0001 fica preservado: os aeroportos fictícios nunca se misturam aos dados do MSFS (códigos `ZZ..`, só no modo de demonstração).
- **Consequências:** passar nos testes de demonstração **não** prova a compatibilidade com o MSFS 2020. As validações no simulador real dos docs 03, 05, 06 e 07 continuam abertas e são pré-requisito para chamar a v0.1 de utilizável com o MSFS.

## ADR-0024 — Janela: Slint com renderizador por software

- **Estado:** aprovada (arquiteto-chefe, 2026-12-24). O uso da licença gratuita da Slint fica sujeito à concordância do proprietário no Pull Request.
- **Contexto:** a janela fica aberta durante todo o voo, ao lado do simulador, que já ocupa a GPU e a memória.
- **Alternativas:** egui (OpenGL); Slint (renderizador por software); WPF (ADR-0014); Win32/Direct2D escrito à mão.
- **Medição** (máquina de desenvolvimento, 2026-12-24, protótipos equivalentes com 30 linhas de texto, um campo e um botão, build `release`):

  | | egui 0.38 + OpenGL | Slint 1.19 por software |
  |---|---|---|
  | Memória privada | 47,5 MB | 5,3 MB |
  | Working set privado | 27,6 MB | 4,7 MB |
  | CPU em repouso | 0,16 a 0,31 % de um núcleo | 0 % |
  | Executável | 5,0 MB | 9,9 MB |

  Ressalva: medido com a sessão do Windows bloqueada e sem interação; repetir com o app completo.
- **Decisão:** Slint, com `renderer-software` e `winit`. O mapa é desenhado com o elemento `Path` do próprio renderizador. A janela fica num crate próprio (`atc-ui`), que só conhece `UiModel` e `UiCommand`: trocar de biblioteca não toca o resto.
- **Justificativa:** cerca de um nono da memória e nenhum uso da GPU, que é do simulador.
- **Consequências:** licença "Royalty-free Desktop, Mobile, and Web Applications License 2.0" da Slint: gratuita, exige o componente `AboutSlint` numa tela "Sobre" acessível pelo menu principal. Compilar a janela do zero leva perto de 9 minutos na máquina de desenvolvimento.

## ADR-0025 — v0.2 construída sem o simulador real

- **Estado:** aprovada (arquiteto-chefe, 2026-12-25), a pedido da executora: ela tem o MSFS 2020, ainda não consegue testar dentro do jogo e pediu para levar o projeto até o máximo possível sem isso. O proprietário pode revogar no Pull Request.
- **Contexto:** o doc 17 §4A mandava fazer o protocolo P1 no simulador antes de novas funções. Sem data para isso, o projeto ficaria parado.
- **Alternativas:** esperar o simulador; só corrigir defeitos; construir o que o simulador de demonstração consegue provar.
- **Decisão:** a terceira, conforme o doc 20. O primeiro pacote é um gravador dos pacotes crus da `SimConnect.dll`, para que uma visita de minutos ao jogo permita achar e corrigir erros de leitura aqui, sem o jogo. O que depende do simulador nasce desligado no modo MSFS ou marcado como não verificado.
- **Justificativa:** a maior parte dos requisitos em aberto (tráfego e sequência, STAR, velocidade, esperas, táxi passo a passo, listas de verificação, retomada) é regra do motor, e se prova no simulador de demonstração.
- **Consequências:** cresce o volume de código que o MSFS real pode desmentir (R-11). Nenhum gate do doc 17 é dado como cumprido. Gravações contêm conteúdo do simulador e a posição do voo: ficam no computador do usuário e nunca vão para o repositório.

## Decisões pendentes (ainda sem ADR)

Preferências citadas no master prompt são hipóteses a investigar, não decisões.

| Tema | Hipótese citada no master prompt | Onde será decidido |
|---|---|---|
| Navdata de terceiros instalado como pacote do simulador (Q-13) | R02 sugere aceitar com rótulo `TERCEIROS_NO_SIMULADOR` | Proprietário |
| Risco do EULA do SDK, cláusula 1.7 (R-09) | — | Proprietário |
| Licença do projeto | — | Proprietário (ver `LICENSE-STATUS.md`) |

Decididos desde a pesquisa: linguagem e plataforma (ADR-0020, no lugar do ADR-0014), janela (ADR-0024), STT e TTS (ADR-0021, no lugar dos itens 1 e 2 do ADR-0016; os efeitos de rádio continuam no ADR-0016), persistência da v0.1 (ADR-0022; o ADR-0018 está suspenso), ordem das fases (ADR-0023 e doc 17), tráfego externo e injeção (ADR-0019), extração (ADR-0007), uso da assinatura e abstração de provedores (ADR-0008), Arrival × Approach (ADR-0013), arquitetura orientada a eventos (ADR-0012).
