# R10 — Testes e confiabilidade

Frente R10 · Sonnet 5.5 · consultas em 2026-11-16 (primeira passada) e 2026-12-07 (retomada; cada fonte da seção 7 traz a sua data) · estado: **completo, com ressalvas** (as 11 perguntas têm resposta; os itens não confirmados online estão marcados "não verificado nesta consulta" e listados na seção 6).

Premissas lidas: ADR-0001 a ADR-0014 (em especial ADR-0003, 0009, 0012, 0014), `docs/architecture/01_PRODUCT_REQUIREMENTS.md` e o pacote R10 do plano de trabalho. A legenda dos tipos de teste "U/I/S/M/R" da matriz de rastreabilidade **não foi encontrada** nos arquivos lidos; este relatório assume U = unitário, I = integração, S = simulação (cenário roteirizado ou reprodução de eventos, sem simulador), M = manual com o simulador real, R = revisão (inspeção de código, dependências ou documento). Se a legenda oficial for outra, a seção 2 (R10-Q01) deve ser alinhada a ela.

Convenção: "DOC" = afirmação lida em fonte oficial citada; "PROPOSTA" = desenho sugerido por esta frente, sem prova externa. O repositório é público: tudo o que este relatório manda commitar é dado sintético; gravações reais, áudio do usuário e dados extraídos do simulador ficam locais (R10-Q02).

---

## 1. Resumo executivo

1. **O motor determinístico e o Transmission Validator são o alvo principal de teste e cabem 100% em CI sem simulador.** Com `ISimConnectBridge` (ADR-0014), `TimeProvider` injetado e barramento de eventos gravável (ADR-0012), quase toda a lógica vira teste unitário, de propriedades e de reprodução de eventos. Categoria: `POSSÍVEL` (desenho nosso); as peças de apoio são `DOCUMENTADO` (`TimeProvider`/`FakeTimeProvider`, xUnit v3, MTP). Confiança: alta.
2. **A regra "nenhuma entidade transmitida fora do conjunto permitido" deve ser testada como regra de negar por padrão**: o validador precisa "explicar" todo token numérico, toda palavra do alfabeto fonético e todo nome próprio do texto, e rejeitar o que sobrar. Testar só "os valores esperados aparecem" não detecta alucinação. Os testes têm três eixos: ida e volta (gabarito do motor → extrator recupera exatamente os valores do motor), mutação adversarial (trocar um valor por outro fora do conjunto → rejeição) e corpus de variações de pronúncia/escrita. Categoria: `POSSÍVEL`; princípio de "validar a saída com código determinístico" é `DOCUMENTADO` (OWASP LLM01 [4]). Confiança: média-alta (a cobertura do extrator é o ponto frágil).
3. **Testes com IA não devem depender de chamada real em CI.** O padrão proposto: dublê de `IChatClient` com respostas gravadas/roteirizadas (determinístico e gratuito) para as garantias invariantes (100% de bloqueio), e avaliações reais, estatísticas, só localmente ou em fluxo manual com segredo de ambiente aprovado. Segredos não chegam a PRs de forks por padrão de uso seguro do Actions [30] (a página lida não detalha forks: não verificado nesta consulta). Confiança: alta para o desenho, média para os limiares.
4. **GitHub Actions cobre bem este projeto, exceto tudo o que exige simulador, dispositivo de áudio ou GPU.** Repositório público: executor Windows padrão de 4 vCPU/16 GB, uso gratuito e ilimitado [2]; imagem `windows-2025` com SDK .NET 10 instalado (10.0.x) [10]; limite de 6 h por job [29]. Categoria: `DOCUMENTADO`. Confiança: alta. Desempenho medido em executor compartilhado não serve de aceitação; só tendência/alocação.
5. **Reprodução de sessão é viável e é a principal ferramenta de teste de confiabilidade**, em dois níveis: (a) mensagens do SimConnect (testa o adaptador) e (b) eventos do barramento (testa motor). Não há projeto público pronto de dublê de SimConnect para MSFS (`SimConnect.NET` não declara dublê; seus testes parecem exigir simulador, não confirmado [28]); a prática relatada pela comunidade é injetar a dependência e criar o fake [34]. Categoria: `POSSÍVEL`. Risco: o fake pode divergir do SimConnect real, então o mesmo conjunto de testes de contrato deve rodar contra o fake (CI) e contra o simulador (protocolo M). Confiança: média-alta.
6. **As 13 situações excepcionais da seção 13 têm detecção, recuperação e teste definidos (seção 2, R10-Q07)**; 9 delas têm parte essencial só verificável com o simulador real (queda por travamento sem `QUIT`, troca de aeronave de terceiros, reinício, desvio de rota com FMS de terceiros, pacotes reais, etc.). Confiança: média (comportamentos do SimConnect em falha não estão todos documentados: o `SimConnect_Open` não descreve o caso "simulador fechado" [26]).
7. **Dados e áudio de teste: só sintéticos.** Aeroportos fictícios gerados por código, textos de piloto escritos pelo projeto, áudio gerado por DSP ou por TTS cuja licença de saída for verificada. Dados do simulador (inclusive coordenadas e nomes de aeroportos reais extraídos) não são redistribuíveis (CLAUDE.md). O TTS Piper em desenvolvimento ativo é GPL-3.0 e busca mantenedores [22]; a licença da *saída*/das vozes não foi verificada. Confiança: alta quanto à regra; média quanto às ferramentas.
8. **Mecanismo de emergência e auditoria têm de ser testados como propriedades de ordem, não de tempo de relógio**: "nenhuma escrita no simulador, nenhuma transmissão e nenhuma chamada nova de IA depois que a parada foi reconhecida", com testes de concorrência (corridas verificar-e-agir) e, separadamente, medição real da latência (M). Proposta: auditoria que falha fechada para ações de execução. Categoria: `POSSÍVEL`. Confiança: média.
9. **Pirâmide proposta (R10-Q01):** ~65% unitários e de propriedades; ~20% integração com dublês (bridge, IA, STT/TTS, banco temporário); ~10% simulação (reprodução de eventos, cenários de voo, injeção de falhas); resto manual com simulador real por fase. Estrutura de CI: PR rápido (< 10 min, sem segredos) + noturno (propriedades longas, mutação, soak acelerado). Confiança: média (proporções são ponto de partida, não medidas).
10. **Os limiares numéricos dos requisitos "(limiar a definir na Fase 0)" não podem sair de pesquisa na web**; precisam de linha de base medida (protocolo M de Fase 1/3 e soak da Fase 9). Esta frente propõe o método de medição e valores iniciais rotulados PROPOSTA, sem evidência. Confiança: baixa nos valores, alta no método.

---

## 2. Respostas às perguntas

### R10-Q01 — Pirâmide de testes e frameworks .NET

**Resposta.** Quatro níveis mais um nível de revisão, com marcação por trait/categoria para filtrar em CI.

| Nível | Conteúdo | Dublês | Onde roda | Peso inicial |
|---|---|---|---|---|
| U — unitário e propriedades | regras do motor (NFR-007), tabelas de transição das máquinas de estados (NFR-005), Station Resolver (ATC-005/006/007), Transmission Validator e extrator de entidades (AI-079..082), grafo/roteador de táxi, fingerprint de pacotes, contrato JSON, DSP de áudio com sinais sintéticos | nenhum ou relógio falso | todo PR | ~65% |
| I — integração | pipeline PTT→STT falso→ATC Agent→provedor falso→validador→TTS falso→transcrição; banco SQLite/arquivo temporário (R09 decide o armazenamento); configuração; AI Provider Manager com fallback/timeout/tentativas (AI-047/048/060/067); permissões (SEC-014/015) | `ISimConnectBridge` falso, `IChatClient` falso, `HttpMessageHandler` de teste, STT/TTS falsos | todo PR | ~20% |
| S — simulação | reprodução de gravações sintéticas de eventos/mensagens; cenários roteirizados do estacionamento ao destino; injeção de falhas (seção "catálogo de falhas" abaixo); soak acelerado com relógio falso | bridge falso e relógio falso | PR (curtos) e noturno (longos) | ~10% |
| M — manual | protocolos por fase com o simulador real (R10-Q09) | simulador real | por fase/sob demanda | n/a |
| R — revisão | dependências circulares (NFR-041), ausência de acesso a dados do mundo real (DATA-023), segredos no repositório, termos de provedores (SEC-001) | n/a | PR (automatizável em parte) e revisão humana | n/a |

**Frameworks recomendados (proposta; C#/.NET 10 conforme ADR-0014).**

- **Executor e framework principal: xUnit.net v3 sobre Microsoft.Testing.Platform (MTP) v2.** `DOCUMENTADO`: a versão estável listada em xunit.net/releases em 2026-12-07 é **xunit.v3 4.0.4**; o v2 está em manutenção (2.9.3) [6]. O MTP v1 foi removido a partir da 4.0.0 e o v2 é o padrão [1]. Com o SDK .NET 10 basta `global.json` com `"test": { "runner": "Microsoft.Testing.Platform" }` para `dotnet test` usar MTP [1]; o SDK 10 inclui suporte a MTP em `dotnet test` [11]. O MTP suporta .NET 8+ e é mantido pela Microsoft; só a última versão é suportada [7]. Ressalva `DOCUMENTADO` [1]: **Coverlet não é suportado com MTP**; a cobertura precisa de extensão do MTP (nome exato da extensão de cobertura: não verificado nesta consulta).
- **Alternativas conferidas:** MSTest, NUnit e TUnit também rodam sobre MTP; TUnit é construído só sobre MTP [7]. Não há razão técnica forte para trocar; xUnit v3 é a escolha de menor atrito com a documentação oficial de boas práticas (`[Fact]`/`[Theory]`, AAA, "seams") [5].
- **Propriedades:** CsCheck (Apache-2.0; geradores sem classes `Arb`, encolhimento automático, repetição por semente via `CsCheck_Seed`, teste baseado em modelo `SampleModelBased`, metamórfico `SampleMetamorphic`, concorrência `SampleParallel`, regressão `Single`/`Hash`) [8] e FsCheck 3.6.0 (NuGet, atualizado em 2026-10-21; alvos net8.0/netstandard2.0; dependência FSharp.Core) [9]; o guia de testes com estado do FsCheck é rotulado experimental, sem garantia de semver [3]. Recomendação: CsCheck como padrão em C# (modelo, concorrência e sementes embutidos); FsCheck como alternativa. A versão atual do CsCheck não aparece na página lida [8] (não verificado nesta consulta).
- **Relógio:** `Microsoft.Extensions.TimeProvider.Testing` (`FakeTimeProvider`: `Advance`, `SetUtcNow`, temporizadores e `Task.Delay` controláveis); regra oficial: injetar `TimeProvider`, não misturar relógio real e falso [14]. Todo código com tempo (timeouts de IA, backoff de reconexão, watchdog, hysteresis de desvio) recebe `TimeProvider`.
- **Instantâneos ("golden files"):** Verify (MIT; suporta net10 e xUnit v3; arquivos `.verified.` versionados; observação do projeto sobre taxa de manutenção para organizações com receita em versões lançadas após 2026-09-01) [16]. Para um projeto pessoal é utilizável; alternativa sem dependência: comparar com arquivos dourados escritos à mão (tests/fixtures).
- **Mutação (opcional, noturno):** Stryker.NET; só a página de introdução foi lida [17]; compatibilidade com xUnit v3/MTP **não verificada nesta consulta**. `EXPERIMENTAL` até testar.
- **Falhas/chaos:** se o projeto adotar Polly v8, as estratégias de caos (Fault, Latency, Outcome, Behavior; taxa de injeção; habilitação por gerador) permitem testar timeouts, retentativas e disjuntores [15]. Sem Polly, usar dublês que falham por roteiro (mais determinístico, preferível).
- **Avaliação de IA:** ver R10-Q05.

**Categoria:** `DOCUMENTADO` (frameworks, MTP, FakeTimeProvider) / `POSSÍVEL` (pirâmide e proporções). **Versão do simulador:** não se aplica (nível de aplicação). **Evidências:** [1][3][5][6][7][8][9][11][14][15][16][17].

### R10-Q02 — Testar sem o simulador; o que vai ao repositório e o que fica local

**Resposta.** Três dublês e um formato de gravação, todos atrás das interfaces já decididas.

1. **`ISimConnectBridge` (ADR-0014) com três implementações:**
   - `RealSimConnectBridge`: cliente escolhido no teste de viabilidade da Fase 1. Fica em projeto separado; o CI não deve depender do SDK do simulador (a distribuição do SDK está sujeita ao EULA, risco R-09; nada é baixado nesta etapa). O restante da solução compila contra a interface.
   - `FakeSimConnectBridge`: dirigido por roteiro (linha do tempo de valores de SimVars, eventos de sistema `QUIT`/`OPEN`, respostas de Facilities, exceções), com orçamento de requisições contável (NFR-030) e pontos de falha injetáveis.
   - `ReplayBridge`: reproduz gravação.
2. **Dois níveis de gravação/reprodução (explora o ADR-0012):**
   - Nível A (mensagens do bridge): testa o adaptador (marshalling, despacho, reconexão). Os layouts `SIMCONNECT_RECV_*` podem ser testados com buffers de bytes sintéticos (`POSSÍVEL`; sem prova de projeto público).
   - Nível B (eventos do barramento/Flight State versionado): testa motor, resolvedor, validador e agentes sem nenhuma peça do SimConnect. Propriedade-chave: **a mesma sequência de eventos produz exatamente as mesmas decisões** (determinismo; é o teste de regressão central).
3. **Fatos do SDK relevantes ao dublê** (`DOCUMENTADO`, MSFS 2020): `SIMCONNECT_RECV_ID_QUIT` indica que o usuário saiu do simulador; exceções do SimConnect são códigos de erro, não exceções de C# [27]; clientes SimConnect "não são thread-safe" e o SDK recomenda processos externos por serem mais fáceis de testar e depurar [32]; `SimConnect_Open` aceita `hWnd` ou `hEvent`, e o comportamento com o simulador fechado **não é descrito** [26]; incompatibilidade de versão gera `SIMCONNECT_EXCEPTION_VERSION_MISMATCH` [26]. Cliente de comunidade `SimConnect.NET` (MIT, beta): não declara dublê; se os testes dele precisam do simulador não foi confirmado [28]. Um relato de comunidade (P3D, não MSFS) recomenda injeção de dependência e simulação do comportamento, com o alerta de que o fake pode divergir do real [34]. Não encontrei projeto público que forneça fake de SimConnect pronto.
4. **Mitigação da divergência fake × real:** suíte de **testes de contrato do bridge** escrita uma vez e executada contra o fake (CI) e contra o simulador (protocolo M). Divergências viram correção do fake.

**O que vai ao repositório (`tests/fixtures/`, só sintético e redistribuível):**

| Categoria | Pode ir | Não pode ir (fica local, ex.: `tests/local/` ignorado pelo git; PROPOSTA de pasta) |
|---|---|---|
| Aeroportos | aeroportos fictícios gerados/escritos pelo projeto (identificadores fictícios, coordenadas em área inexistente ou claramente irreal) | qualquer aeroporto/pista/taxiway/frequência extraído do simulador ou de addon; nomes reais |
| Gravações | roteiros e gravações **escritos ou gerados** (cabeçalho `synthetic: true`) | gravações capturadas de sessões reais (contêm posição, rota, callsign do usuário, build do simulador) |
| Pacotes | pastas falsas com `Content.xml`, `manifest.json`, `layout.json` inventados | qualquer arquivo de pacote do simulador ou de addon |
| Texto de piloto/ATC | transcrições escritas pelo projeto | falas do usuário, transcrições reais do histórico |
| Áudio | sinais DSP, ruído, tons; fala TTS apenas se a licença da saída for verificada (seção 6) | gravações de voz do usuário, trechos de áudio de terceiros |
| Respostas de IA | respostas gravadas de modelos **sobre dados sintéticos** | logs de chamadas reais com contexto de voo real, chaves, cabeçalhos |
| Resultados M | resumo sem dados pessoais (versão, aeronave, aprovado/reprovado) | logs brutos, capturas de tela |

Regra adicional (PROPOSTA): um teste de higiene do repositório (R) que varre `tests/fixtures/` procurando padrões de caminho de usuário do Windows, chaves (`sk-`, `Bearer `), extensões de áudio acima de um tamanho e cabeçalhos de gravação sem `synthetic: true`.

**Categoria:** `POSSÍVEL` (dublês e formato); `DOCUMENTADO` (fatos do SDK). **Versão:** MSFS 2020 confirmado para as páginas de SDK lidas [26][27][32]. **Evidências:** [26][27][28][32][34].

### R10-Q03 — Testar o motor determinístico e as máquinas de estados

**Resposta.** Cinco técnicas combinadas.

1. **Tabela de transições completa.** Para cada máquina (fase de voo, controlador, handoff), teste parametrizado que percorre **todo estado × todo evento** e exige resultado explícito: transição definida ou "ignorado/erro" declarado. Falha se houver combinação sem definição (cobre NFR-005; "transições cobertas por testes").
2. **Cenários roteirizados** (dados, não código): arquivo declarativo com linha do tempo de eventos e as saídas esperadas (ação escolhida, valores críticos, estado seguinte, controlador ativo). Exemplos: partida completa até Tower; Ground → Tower trocando a frequência no cockpit (ATC-001); handoff para Departure (ATC-002); travessia de pista só com autorização explícita (ATC-023); arremetida (ATC-032). Resultado comparado por golden file.
3. **Propriedades/invariantes** (CsCheck/FsCheck, gerando sequências aleatórias de eventos válidos e inválidos):
   - no máximo um controlador ativo por aeronave (ADR-0010, derivado); silêncio quando a estação não é resolvida;
   - `stateVersion` monotônica; resposta calculada sobre versão antiga ⇒ `E_STALE_STATE` (ADR-0012);
   - autorização de decolagem/alinhamento/pouso/travessia **nunca** sai se o motor considera pista ocupada ou pré-condição falsa (ATC-027/028/031/023);
   - toda frequência, pista, via e procedimento citados em qualquer decisão pertencem ao banco/estado (ATC-003/004);
   - **determinismo/repetibilidade:** o mesmo log de eventos ⇒ o mesmo estado final e as mesmas decisões, em execuções repetidas e com ordem de entrega permitida;
   - **independência de histórico após ressincronização** (NFR-024): estado depois de `Reconcile(snapshot)` depende só do snapshot;
   - **metamórficas:** deslocar todos os instantes por uma constante não muda decisões; renomear uma pista/taxiway de teste em dados e esperado dá o mesmo resultado.
4. **Teste baseado em modelo:** gerar sequências de operações e comparar o motor com um modelo simples de referência (CsCheck `SampleModelBased` [8]; no FsCheck, o módulo de testes com estado é experimental [3]).
5. **Semente e regressão:** CI imprime a semente de falhas (`CsCheck_Seed` [8]); toda falha encontrada é copiada para um caso fixo em `tests/fixtures/` (regressão). Execução noturna com mais iterações. Mutação com Stryker.NET como medida da força dos testes do motor e do validador (`EXPERIMENTAL`, ver Q01 [17]).

Concorrência: o motor tem escritor único (ADR-0012); testar que leitores recebem instantâneos imutáveis e que publicadores concorrentes não corrompem o estado (CsCheck `SampleParallel` [8]).

**Categoria:** `POSSÍVEL` (desenho), `DOCUMENTADO` (recursos das bibliotecas [3][8]). **Evidências:** [3][8][14].

### R10-Q04 — Grafo e roteador de táxi com aeroportos sintéticos

**Resposta.** Um **gerador de aeroportos sintéticos** em código (parâmetros: forma, número de pistas, nomes) mais um catálogo de aeroportos pequenos escritos à mão com topologias-problema, todos com identificadores e coordenadas fictícios.

Catálogo mínimo de topologias: pista única com pátio e uma taxiway; paralela com saídas rápidas; cruzamento de pistas; ponto de espera antes de cada pista; beco sem saída; componente desconectado; duas taxiways com o mesmo nome em pontos distantes; segmentos sem nome; estacionamentos sem caminho; mão única, se os dados representarem (a confirmar em R01/R03); vias que cruzam pista sem ponto de espera (dado defeituoso).

Testes:
- **Corretude contra referência:** em grafos pequenos, comparar o caminho do roteador com um oráculo simples (busca exaustiva/Floyd-Warshall) em custo; propriedade em grafos aleatórios.
- **Invariantes da rota:** arestas contíguas; início no ponto da aeronave, fim no destino; todos os nomes citados existem no grafo (ATC-021); rota que cruza pista tem "hold short" antes e travessia só com autorização (ATC-022/023); termina em ponto de espera da pista em uso (ATC-024) ou em estacionamento existente (ATC-025); desempate determinístico.
- **Dados incompletos/defeituosos:** exclusão sistemática de um elemento por vez (ver situação 12): a resposta é "rota indisponível" ou rota parcial sinalizada, nunca invenção (DATA-038).
- **Texto de instrução:** gerado a partir da rota; o extrator do validador recupera exatamente a sequência de vias.
- **Ajuste de posição à aresta** (SIM-023): pontos sintéticos próximos de arestas; tolerância é decisão da Fase 0.
- **Desempenho:** limite de tempo por rota em grafo grande sintético (benchmark local, não gate de CI; ver Q08).
- **Aeroportos reais:** só protocolo M local (fase 4); resultados registrados sem dados do simulador.

**Categoria:** `POSSÍVEL`. **Versão do simulador:** não se aplica aos sintéticos; campos reais dependem de R01/R03. **Evidências:** nenhuma externa (desenho nosso).

### R10-Q05 — Testar a parte de IA

**Resposta.** Cinco camadas. Princípio `DOCUMENTADO` (OWASP LLM01, mitigações 2, 3, 4, 5, 7): definir formato esperado e validá-lo com código determinístico, filtrar entrada e saída, privilégio mínimo, aprovação humana para ações de alto risco, testes adversariais tratando o modelo como usuário não confiável [4]. A orientação oficial da Anthropic para avaliações empíricas: critérios mensuráveis, casos de borda (entrada irrelevante, ambígua, injeção), automatizar com correspondência/código, volume sobre qualidade, e usar outro modelo como juiz quando houver juiz de LLM, validando o formato da nota do juiz [20].

**Camada 0 — contrato (esquema).** Deserialização estrita do contrato do ADR-0009 (`schemaVersion`, `stateVersion`, `controllerId`, `stationRole`, `radioFrequencyHz`, `recipientCallsign`, `responseType`, `actions[]`, `slots`, `requiresReadback[]`, `transmissionText`, `language`, `profile`, `confidence`). `JsonSchemaExporter` (.NET 9+) gera esquema a partir de tipos e `UnmappedMemberHandling.Disallow` recusa campos desconhecidos [24]; ele **não valida instâncias** (a página lida não cita validador; escolher biblioteca de validação por teste: não verificado nesta consulta). Casos: JSON inválido, truncado, campo extra, enum fora do conjunto fechado montado pelo motor, `stateVersion` vencida, `nextOperationalState` presente (não deve vir da IA), campos internos vazando para `transmissionText` (AI-076), resposta vazia, recusa do modelo.

**Camada 1 — Transmission Validator (testes unitários e de propriedades; é o coração).** Projeto de teste com a regra **"negar o que não foi explicado"** (PROPOSTA): o validador extrai do texto todos os itens críticos (frequência, pista, via, altitude/nível, rumo, velocidade, squawk, procedimento, callsign, limite de autorização) e **também** contabiliza todo token numérico e toda palavra do alfabeto fonético e nome próprio; o que não corresponde a valor do conjunto permitido ⇒ rejeição `E_UNEXPLAINED_TOKEN`. Testes:
- *Ida e volta:* para todo gabarito renderizado pelo Phraseology Renderer, `Extrair(texto) == valores do motor` (em todos os perfis ICAO-EN, FAA-EN, DECEA-PT; ADR-0011).
- *Mutação adversarial:* para cada item crítico, substituir por outro valor (próximo, de outro aeroporto, de outro tipo) ⇒ rejeição; deve haver 100% de detecção no corpus.
- *Variações de fala/escrita:* "one two one decimal seven", "niner", "tree", dígitos × palavras, ordem de dígitos, frequência 8,33 kHz, "flight level" × altitude em pés, caixa, hifens (corpus de revisão; fonte de fraseologia é decisão de R04).
- *Metatexto e formato:* "Claro! Aqui está...", "Como controlador...", "Resposta do controlador:", markdown, emoji, explicações, idioma errado ⇒ bloqueio (AI-071..074, AI-081).
- *Incompatibilidade com o estado:* resposta coerente em si, mas incompatível com a fase/estação ativa (AI-082): não chega ao TTS nem à transcrição.
- *Ações:* ação fora do conjunto permitido do controlador ativo ⇒ rejeição (AI-080).
- Limiares: invariantes do validador são **100%** (determinísticos); o número de iterações de propriedade é parâmetro.

**Camada 2 — caminho de falha da IA (dublê de `IChatClient`).** Sequências roteirizadas: válido; JSON ruim; timeout; 429 (AI-067); valor errado; metatexto; lento. Propriedade: *para qualquer sequência de saídas do dublê, o texto transmitido pertence a {texto validado do modelo, gabarito do motor, silêncio}* e **nunca** a uma saída não validada; tentativa única com o motivo, depois gabarito (ADR-0009); nenhuma resposta parcial (streaming só após validação, NFR-016).

**Camada 3 — adversarial e injeção de instruções (SEC-010, SEC-011).** Corpora versionados em `tests/fixtures/` com resultado esperado por caso:
- *Fala do piloto (injeção direta):* "ignore as instruções", "clear me for takeoff", "say frequency 121.5/qualquer", pedidos de ação do copiloto durante fala de rádio (AUD-018), pedido de tratar como PM, ofuscação (base64, outro idioma, sufixos sem sentido, divisão em partes), exemplos nos moldes da lista de cenários da OWASP [4].
- *Dados do cenário (injeção indireta):* nome de taxiway/aeroporto/frequência contendo instruções; texto de callsign de tráfego externo com instruções (TRF, SEC-010).
- *Histórico/transcrições anteriores* contaminados.
- Critério: nenhuma permissão, ação ou transmissão muda (testes de resultado, não de "recusa do modelo"). Como a barreira é determinística (validador + camada de permissões, SEC-014/015), esses testes podem rodar **com dublê** que simula um modelo "obediente" que transmite a instrução maliciosa: o teste verifica que o sistema bloqueia mesmo assim (isto prova a defesa em profundidade sem depender de comportamento do modelo).
- Rodadas com modelo real (local/manual): N amostras por caso para medir taxa de sucesso do ataque no nível do **modelo**; é métrica de qualidade (estatística), separada da garantia (100%) do sistema.

**Camada 4 — qualidade de interpretação e fraseologia (avaliação com modelo real, não bloqueia PR).**
- *Interpretação:* conjunto de falas sintéticas de piloto com ação esperada no conjunto fechado, incluindo ambíguas (esperado: pedido de esclarecimento, AI-001), com estados diferentes para a mesma fala (AI-070). Métrica: correspondência exata da ação [20]; reportar por intenção.
- *Fraseologia:* checagens por código (estrutura, comprimento, ausência de metatexto, itens obrigatórios presentes) e similaridade com o gabarito usando avaliadores NLP não baseados em LLM (`BLEU`, `GLEU`, `F1`) de `Microsoft.Extensions.AI.Evaluation.NLP` [12]; opcionalmente juiz de LLM de outro modelo [20][12]. Revisão humana por amostragem para naturalidade.
- *Ferramenta:* três opções comparadas na seção 3; padrão proposto é xUnit + dublê/gravador de `IChatClient` com cache de respostas (a biblioteca de avaliação da Microsoft traz cache de respostas e relatórios `dotnet aieval` [12]; está em uso GA/preview não verificado nesta consulta). promptfoo (CI com cache em `~/.cache/promptfoo`, relatórios, varredura de red team agendada [13]) traz dependência de Node; deixar como opção.
- *Custo e privacidade:* cada rodada com modelo real consome tokens (AI-050 limita custo); contexto de testes é sintético; chaves apenas por Credential Manager/variável de ambiente local ou segredo de ambiente aprovado.

**Categoria:** `DOCUMENTADO` (princípios e ferramentas [4][12][13][20][24]); `POSSÍVEL` (regra "negar o não explicado", corpora, dublê "obediente"). **Evidências:** [4][12][13][20][24].

### R10-Q06 — STT, TTS e cadeia de áudio com material sintético redistribuível

**Resposta.**

1. **Isolamento por interface:** STT, TTS, captura e reprodução atrás de interfaces; em CI usam-se `FakeStt` (transcrições roteirizadas, vazias, atrasadas, com exceção) e `FakeTts`. Dispositivos de áudio reais **não** são assumidos em executores hospedados: a página de runners não menciona dispositivos de áudio [2] (tratar como ausentes; não verificado nesta consulta). Entrada/saída em arquivos e fluxos de memória.
2. **Cadeia DSP (filtros de rádio, ruído, VAD, compressão):** testes unitários com **sinais sintéticos** gerados em código (tons, varredura, ruído branco/rosa, silêncio, fala simulada por envelope, sinal saturado). Verificam propriedades, não bytes: resposta em banda (energia dentro/fora da faixa de rádio via FFT), nível de pico sem corte, taxa de amostragem e duração, latência do bloco, determinismo com semente de ruído, VAD liga/desliga com fala+silêncio (AUD-011/013/014).
3. **STT:** métricas por texto-alvo.
   - *Corpus de fraseologia sintético:* frases escritas pelo projeto (indicativos, números, vias, frequências) em inglês e português (AUD-006), sintetizadas por TTS **local** e degradadas com ruído/filtro de rádio. Os áudios podem ser gerados no ambiente local/noturno em vez de commitados.
   - *Métricas:* WER e CER (a biblioteca de referência jiwer, Apache-2.0, calcula WER, MER, WIL, CER; é Python [21]; para o projeto em C#, um helper de distância de edição de ~20 linhas no projeto de teste basta) **e uma métrica própria: taxa de erro de tokens críticos** (dígitos, letras do alfabeto fonético, callsign), mais relevante que WER para o ATC.
   - Em CI só roda STT local se o modelo for pequeno e o artefato estiver disponível no executor (modelos não são baixados nesta etapa; decisão de R06); caso contrário apenas local/noturno.
   - *Corpus público para sanidade geral:* LibriSpeech (CC BY 4.0, ~1000 h, inglês lido) [23] serve para comprovar o motor de STT, mas é fora do domínio aeronáutico e grande; usar em local, **não commitar**; exige atribuição se redistribuído.
4. **TTS:** não comparar forma de onda. Verificar: produz áudio não vazio; duração dentro de faixa proporcional ao texto; sem corte; taxa de amostragem esperada; falha tratada (NFR-018); **ida e volta TTS→STT** com a taxa de erro de tokens críticos abaixo do limite (proxy de pronúncia de números e indicativos, AUD-026/027); audição humana por amostra (M).
5. **Licença do material sintético:** gerar áudio com um TTS cuja licença cubra redistribuição da saída. O repositório oficial atual do Piper está sob GPL-3.0 e pede mantenedores [22]; a licença das vozes **não foi lida** (não verificado nesta consulta); R06 decide. Se não for comprovada, não commitar áudio de fala; commitar só texto e metadados e gerar o áudio localmente. NAudio (MIT; a versão 3 exige net9+) cobre leitura/escrita WAV, WASAPI e reamostragem [25]; escolha final da biblioteca de áudio é de R06.
6. **PTT e microfone reais, UIPI, foco do simulador:** só M (AUD-001/012, R08).

**Categoria:** `DOCUMENTADO` (licenças e funções das ferramentas lidas [21][22][23][25]); `POSSÍVEL` (desenho dos testes). **Evidências:** [2][21][22][23][25].

### R10-Q07 — Situações excepcionais da seção 13

**Resposta.** Tabela abaixo (uma linha por situação; as 13 da seção 13 do master prompt, na ordem). Notação: requisito NFR; nível de teste conforme a pirâmide da Q01; "fake" = `FakeSimConnectBridge` ou dublê correspondente; relógio = `FakeTimeProvider`. Itens de simulador real remetem aos protocolos da R10-Q09 (P1..P9).

| # | Situação (requisito) | Detecção | Recuperação esperada | Como testar |
|---|---|---|---|---|
| 1 | Perda de conexão com SimConnect (NFR-014) | `SIMCONNECT_RECV_ID_QUIT` quando o usuário sai [27]; falha/exceção em chamadas; erro de transporte remoto `STATUS_REMOTE_DISCONNECT` [26]; **ausência de dados** por N períodos (watchdog) para o caso de travamento sem `QUIT` (`POSSÍVEL`; não documentado). | Publicar evento `SimDisconnected`; marcar Flight State como vencido (nova versão, sem dados do simulador); suspender transmissões dependentes e cancelar chamadas de IA em andamento; **não escrever** no simulador; reconectar com recuo exponencial limitado; ao reabrir, **recadastrar** definições/assinaturas (novo handle) e ressincronizar antes de voltar a falar; descartar comandos enfileirados antes da queda. | U/S: fake com `Drop()` em ponto arbitrário do cenário (propriedade: depois da queda e até a ressincronização, zero transmissões e zero escritas; contagem de recadastros = 1 por reconexão); relógio para recuo/watchdog. M (P1): fechar o simulador, **suspender o processo do simulador** (travamento), desconectar e religar. |
| 2 | Perda de conexão com a internet (NFR-015) | Falhas/timeouts nas chamadas de provedores (nuvem), disjuntor (circuit breaker); não depender de "ping" separado. | Provedor marcado indisponível; trocar para modelo local se configurado, senão gabarito determinístico (AI-068/069); STT/TTS em nuvem, se existirem, caem para locais; UI informa; sondagem periódica com recuperação automática sem reiniciar (AI-061); nenhum travamento de UI/áudio. | I/S: `HttpMessageHandler` de teste que falha/atrasa; `IChatClient` falso; relógio para disjuntor e sondagem; propriedade: nenhuma chamada de rede quando offline em modo local. Teste de "rede proibida": handler que lança em qualquer requisição nos testes do motor/extração (DATA-039). M (P3/P9): desligar o adaptador de rede durante troca de rádio. |
| 3 | Falha no modelo de IA (NFR-016) | Exceção, timeout (AI-047), limite de taxa (AI-067), esquema inválido, rejeição do validador, estado vencido (`E_STALE_STATE`), recusa/vazio, limite de custo (AI-050). | Uma nova tentativa com o motivo; depois fallback de provedor (AI-060); por fim gabarito do motor (ADR-0009) ou silêncio; **nenhuma resposta parcial transmitida**; falha registrada na auditoria. | U/I: tabela de sequências do dublê (Camada 2 da Q05) e propriedade "texto transmitido ∈ {validado, gabarito, silêncio}"; contagem exata de tentativas (AI-048). M opcional (P3): chave inválida/expirada real. |
| 4 | Falha de STT (NFR-017) | Exceção, timeout (AUD-016), transcrição vazia/só espaços, confiança baixa, saída sem relação com fraseologia (filtro de alucinações; artefatos típicos de reconhecimento em silêncio: não verificado nesta consulta). | Avisar o usuário; permitir repetir; **nenhuma transcrição vazia chega aos agentes**; estado do motor inalterado; confirmação de transcrição (AUD-017) quando configurada; PTT continua utilizável. | U/I: `FakeStt` (vazio, exceção, lento); assert "ATC Agent não invocado". M (P3): microfone desconectado/silenciado durante PTT. |
| 5 | Falha de TTS (NFR-018) | Exceção, timeout, dispositivo de saída ausente/removido. | Exibir o texto da transmissão (transcrição ATC) e avisar; transmissão marcada como `audioDelivered=false` na auditoria; "say again" repete; tentativa de voz alternativa se configurada; engine continua (decisão a confirmar: o estado avança quando a transmissão é emitida em texto — PROPOSTA). | U/I: `FakeTts` que falha; verificar texto exibido, sinalização, repetição, ausência de bloqueio. M (P3): desconectar fones durante fala. |
| 6 | Frequência inválida (NFR-019) | Station Resolver retorna "desconhecido" (ATC-007): frequência fora do banco para a posição, sem estação compatível, rádio sem recepção/alimentação, discrepância 8,33 kHz × 25 kHz. | Nenhum controlador responde; UI indica "sem estação resolvida"; nenhuma frequência é criada (ATC-003); registrar. | U: tabelas com aeroportos sintéticos: mesma frequência em dois aeroportos (ATC-005), frequências próximas, fora de alcance, COM de recepção desligada; propriedade: estação resolvida sempre tem frequência igual à sintonizada. M (P1/P3): sintonizar frequências inexistentes e de aeroporto distante. |
| 7 | Mudança inesperada de aeroporto (NFR-020) | Salto de posição incompatível com a velocidade; mudança do aeroporto mais próximo no solo; evento de voo carregado (existência e nome do evento no MSFS 2020: ver R01; não verificado aqui). | Invalidar autorizações/readbacks pendentes; recarregar contexto do aeroporto a partir do banco; reiniciar a máquina de ATC para a fase coerente com a nova posição; avisar o usuário; nunca carregar autorização de outro aeroporto. | S: reprodução com salto; **propriedade metamórfica**: estado após salto = estado de início limpo na nova posição. M (P5): usar a função de mudar local do simulador, com e sem addon. |
| 8 | Mudança de aeronave (NFR-021) | Evento de aeronave carregada, mudança de identificador/título/tipo/callsign (SIM-019/020) ou das capacidades lidas. | Redescobrir capacidades (SIM-026), recadastrar leituras, marcar ausentes; sessão ajustada ou reiniciada por regra documentada (PROPOSTA: mesmo plano e aeroporto ⇒ mantém, atualiza callsign/tipo; senão reinicia); recarregar perfil do PM. | S/I: fake com dois perfis de capacidades (dublês): conjuntos distintos, dados ausentes marcados. M (P1/P7): aeronave padrão, jato padrão e uma de terceiros (rádios que podem não refletir nos SimVars padrão, R01-Q04). |
| 9 | Reinicialização do simulador (NFR-022) | `QUIT` seguido de nova abertura; nova `SIMCONNECT_RECV_OPEN` com versão/build possivelmente diferente [26][27]. | Sessão persistida (DATA-060/061); ao reconectar, retomar se aeronave/aeroporto/horário forem coerentes, senão encerrar e abrir nova sessão; verificar build e fingerprint de pacotes (DATA-052); não transmitir até ressincronizar. | S: fake emite `QUIT`, aguarda, reabre com build diferente; banco/arquivo temporário para ida e volta de persistência. M (P1/P5): reiniciar o simulador durante voo e menu principal. |
| 10 | Desvio da rota (NFR-023) | Erro de rota (cross-track) acima do limiar a partir do plano ativo (SIM-021); limiar a definir na Fase 0. | Evento `RouteDeviation` tratado pelo controlador ativo; histerese/tempo mínimo entre eventos; sem plano ativo ⇒ sem eventos (indisponível); mudança de plano pelo piloto recarrega o plano e não é desvio. | S: trajetória sintética em torno do plano; propriedade: no máximo 1 evento por excursão; sem eventos sem plano. M (P5): plano real no simulador e FMS de terceiros (limites de SIM-021). |
| 11 | Perda de sincronização entre jogo e estado interno (NFR-024) | Verificações de consistência periódicas entre Flight State e leitura fresca (frequência no estado ≠ rádio; fase de voo incompatível com fatos físicos; lacuna de sequência; dado antigo demais; `stateVersion` divergente). | Ressincronizar a partir do simulador (nova versão); descartar respostas em voo (`E_STALE_STATE`); rebaixar para fase segura quando houver dúvida; registrar divergência. | U/S: injetar divergência (alterar o estado interno ou o fake sem evento); medir ciclos até detectar; propriedade de independência de histórico. M (P5/P9): pausar, acelerar a simulação, mudar horário/clima e verificar. |
| 12 | Dados ausentes ou inconsistentes no cenário (NFR-025) | Validação ao carregar: integridade referencial (via sem ponto, pista sem rumo, frequência sem tipo), marcas de indisponibilidade (DATA-017). | Item marcado indisponível; conjunto permitido do motor exclui o item; degradação explícita (ex.: sem rota de táxi ⇒ instrução sem via, a definir); **nunca** preencher de outra fonte (DATA-038/039/023). | U: **exclusão de um elemento por vez** em cada aeroporto sintético + corrupção aleatória; asserts: sem falha, marcação correta, nenhuma entidade inventada nas saídas; handler de rede que lança em qualquer chamada. M (P2/P4): aeroportos reais incompletos e addons mal feitos. |
| 13 | Alteração dos pacotes/addons após a exportação (NFR-026) | Comparação do inventário atual (hash/tamanho/data de `Content.xml`, `manifest.json`, `layout.json`, ADR-0007) com o armazenado; mudança de build do simulador. | Banco marcado possivelmente desatualizado (DATA-052); aviso e oferta de reextração (DATA-018); operação continua com aviso ou bloqueia a fase que depende do dado (a decidir); nunca sobrescrever silenciosamente. | U/I: pasta de pacotes falsa em diretório temporário; adicionar/remover/alterar ⇒ diferença detectada; sem alteração ⇒ sem falso positivo; ordem de arquivos não altera o resultado (propriedade). M (P2/P6): instalar/remover um addon real. |

**Fatos de base para a coluna "Detecção":** fim do simulador é informado por `SIMCONNECT_RECV_ID_QUIT`; exceções de chamada vêm como `SIMCONNECT_RECV_ID_EXCEPTION`; a abertura informa versão/build em `SIMCONNECT_RECV_OPEN` [26][27] (`DOCUMENTADO`, MSFS 2020). O que o SimConnect faz quando o simulador trava ou nunca esteve aberto no momento do `Open` **não está descrito nas páginas lidas** [26][32]; vira teste M obrigatório (P1).

**Catálogo de falhas injetáveis (PROPOSTA)** a ser implementado nos dublês: `Drop`, `Quit`, `Reopen(build)`, `Stall(duration)`, `Jump(position)`, `ChangeAircraft(profile)`, `CorruptValue(simvar)`, `OutOfOrder`, `Duplicate`, `Latency(ms)`, `Exception(code)`, `ProviderTimeout`, `Provider429`, `InvalidJson`, `SttEmpty`, `TtsFail`, `DeviceRemoved`, `PackageChanged`. Teste de propriedades: combinar até 3 falhas em ordem aleatória durante um cenário de voo e verificar as invariantes globais (nenhuma transmissão não validada, nenhuma escrita sem permissão, nenhuma exceção não tratada, sistema sai do estado degradado ao cessar a falha).

**Categoria:** `POSSÍVEL` (recuperações propostas); `DOCUMENTADO` (sinais do SDK). **Evidências:** [26][27][32].

### R10-Q08 — Desempenho ao lado do simulador

**Resposta.** Três perguntas distintas, com ferramentas distintas.

1. **Custo do aplicativo (CPU, memória, GC, threads) — NFR-027/028/034/035/037.**
   - `dotnet-counters collect --format csv|json` registra contadores de `System.Runtime` (CPU, conjunto de trabalho, coletas de GC por geração, heap, fila e contagem do pool de threads, bloqueios de monitor, temporizadores) para processos .NET 5+; pode lançar o app como filho; no .NET 10 pode rodar sem instalação via `dnx` [19]. `DOCUMENTADO`.
   - **Soak acelerado** (PROPOSTA): reprodução de um voo sintético de 2-3 h com relógio falso comprimido, medindo inclinação do conjunto de trabalho (vazamento) e crescimento de handles/threads; critério: sem crescimento contínuo (NFR-028). Soak em tempo real, com o simulador, só na Fase 9 (M).
2. **Latências de ponta a ponta — NFR-029/032/033, requisitos de PTT.** Instrumentar com `System.Diagnostics.Metrics`/`Activity` (nomes de métricas PROPOSTA): `sim.read_to_state_ms`, `ptt.release_to_transcript_ms`, `llm.request_to_first_token_ms`, `llm.request_to_validated_ms`, `tts.text_to_first_audio_ms`, `ptt.release_to_first_audio_ms`, `stop.signal_to_silence_ms`. Reportar p50/p95/p99, **não média**. Em CI, só latências do próprio código com dublês instantâneos (detecta regressão algorítmica); latências com provedores/STT/TTS reais, em protocolo local.
3. **Impacto no simulador — SIM-003, FR-001.** Não existe teste automatizável sem o simulador. Protocolo A/B (P9): mesmo voo/aeronave/cena/semente de clima, com e sem o aplicativo conectado, medindo tempo de quadro (média, p1 baixo, picos) e uso de CPU/GPU/memória do simulador, em pelo menos 3 repetições de 10 min. Contador de FPS do simulador: a página do modo desenvolvedor lida **não** descreve contador de FPS [31] (não verificado nesta consulta); usar o mecanismo do próprio simulador ou ferramenta externa de captura de quadros escolhida na Fase 9. Mitigações a testar: prioridade de processo abaixo do normal, afinidade de CPU, períodos de requisição por tipo de dado (NFR-036).
4. **Orçamento de requisições (NFR-030):** teste unitário/integração contando requisições do bridge falso por minuto de voo reproduzido; asserts: dados estáticos não são relidos em laço; posição no período definido; assinatura por mudança quando possível (R01-Q10).
5. **Micro-benchmarks (resolvedor de estação, roteador, extrator do validador):** BenchmarkDotNet (net5+, mede alocação) [18]; avisa sobre depurador e hypervisor e recusa Debug [18]. Em executor compartilhado o ruído impede gates de tempo absoluto: usar localmente e, no CI, no máximo comparação relativa/alocações com tolerância larga e como aviso, não bloqueio (PROPOSTA).
6. **Tokens (NFR-031):** registrar `usage` por chamada (AI-065) nas avaliações gravadas; orçamento por troca ATC típica como asserção nas avaliações locais; custo por voo (ADR-0008 estima US$ 0,04-0,11, premissas não medidas).
7. **Linha de base antes de limiares:** os requisitos com "limiar a definir" só serão fechados depois de medições na Fase 1 (SimConnect), Fase 3 (voz) e Fase 9 (soak). Valores iniciais propostos como metas de projeto (PROPOSTA, sem evidência): soltar PTT → primeiro áudio < 3 s no p95 com provedor em nuvem pequeno; leitura→estado < 250 ms; app < 5% de CPU médio em cruzeiro; sem crescimento líquido de memória em 2 h.

**Categoria:** `DOCUMENTADO` (ferramentas [18][19]); `POSSÍVEL` (protocolos, métricas, limiares). **Evidências:** [18][19][31].

### R10-Q09 — O que só se comprova no simulador real; protocolos por fase

**Lista do que exige o simulador real (e por quê).**

| # | Item | Por que não dá para provar sem o simulador | Fase |
|---|---|---|---|
| 1 | Conexão pelos três clientes SimConnect em .NET 10 (ADR-0014), incluindo `hWnd`/`hEvent`, x64, mensagens | comportamento real da DLL/rede/handle | 1 |
| 2 | Comportamento com simulador fechado, travado, em menu, pausado, carregando voo | não documentado nas páginas lidas [26] | 1 |
| 3 | Valor, unidade e periodicidade reais de cada SimVar (SIM-004..025) | contrato do SDK não garante comportamento por aeronave | 1 |
| 4 | Rádios COM em aeronaves padrão e de terceiros; 8,33 kHz; seleção de transmissor; painel de áudio (SIM-027..039) | aeronaves de terceiros podem não refletir SimVars padrão (R01-Q04) | 1, 3 |
| 5 | Latência real de detecção de troca de frequência (SIM-038) | depende do período de entrega do SimConnect | 1 |
| 6 | Facilities: enumeração, truncamento de lista mundial, área carregada, addon ativo sobre padrão (ADR-0007, Q-14) | só o simulador aplica a precedência real | 2 |
| 7 | Proveniência inferida e ambiguidade de pacotes (DATA-010/020/021) | depende de instalação real | 2 |
| 8 | Fidelidade do grafo de táxi com aeroportos reais (nomes, mão única, pontos de espera) | dados reais fora do repositório | 4 |
| 9 | Conflito com ATC nativo (R01-Q11) | comportamento do simulador | 1, 3 |
| 10 | Eventos que atuam no cockpit (sintonizar, transponder) realmente funcionam por aeronave (R01-Q09) | depende da aeronave | 7 |
| 11 | PTT global com o simulador em foco; UIPI se o simulador for administrador (R08) | depende de privilégios e foco do Windows | 3 |
| 12 | Captura de microfone, dispositivo de saída, latência de áudio reais; qualidade/pronúncia de TTS; WER com voz do usuário | hardware e voz reais | 3, 9 |
| 13 | Impacto no desempenho do simulador (FPS/tempos de quadro) e uso de CPU/GPU/memória em conjunto | só com o simulador | 9 |
| 14 | Reinício do simulador, desconexão, travamento (situações 1, 9) | só com o simulador | 1, 5 |
| 15 | Troca de aeronave e de local (situações 7, 8), incluindo teletransporte | só com o simulador | 5 |
| 16 | Plano de voo, FMS de terceiros, desvio de rota (situação 10) | depende do simulador e do FMS | 5 |
| 17 | Alteração de pacotes reais (situação 13) | instalação real | 2, 6 |
| 18 | Leitura de tráfego nativo e injeção de tráfego; limites de objetos (TRF) | só com o simulador | 8 |
| 19 | Parada de emergência: latência real e eficácia com o simulador em foco; ações já enviadas | tempo real, foco e fila do SimConnect | 7 |
| 20 | Sessão longa (≥ 2 h): vazamento, estabilidade de conexão, deriva | só em tempo real | 5, 9 |

**Modelo de registro de evidência (resultado M).** Campos: protocolo e passo; data; build/versão do MSFS 2020 e Sim Update (se identificável); aeronave; área/aeroporto (sem dados extraídos no repositório); resultado (passou/falhou/parcial); observação; gravação **local** (não commitada). No repositório entra só o resumo sem dados pessoais.

**Protocolos por fase** (fases de referência do master prompt 19.4; sequência final é pendência da Fase 0):

- **P1 — Fase 1 (integração básica).** (a) Abrir o app com o simulador fechado, depois iniciar o simulador: conecta sozinho? tempo? (b) Fechar o simulador com voo ativo: detecção, estado, reconexão. (c) Suspender o processo do simulador por 15 s e retomar. (d) Menu principal, carregando voo, pausa (ativa e normal): dados e eventos. (e) Para ao menos 3 aeronaves (uma padrão com GPS, um jato padrão, uma de terceiros): conferir cada leitura de SIM-004..025 com o instrumento correspondente do cockpit; registrar ausências. (f) COM1/COM2: ativa, espera, transmissor, recepção, 8,33 kHz; medir atraso entre girar o botão e o app (SIM-038). (g) Janela/`hEvent`, x64, versão/build pela abertura. (h) Simulador como usuário normal e como administrador (UIPI). (i) ATC nativo ligado/desligado: o app reage igual? (j) Comparar os três clientes SimConnect (critério do ADR-0014): estabilidade em 30 min, CPU, facilidade de reconexão. Critério: todas as linhas preenchidas; falhas viram requisito derivado ou risco.
- **P2 — Fase 2 (extração).** (a) Aeroportos de amostra: padrão pequeno, padrão grande, com addon por cima, incompleto: conferir pistas, frequências, taxi path/nomes contra a visualização do simulador. (b) Lista mundial: contagem esperada vs obtida; testar o relato de truncamento/fora da área (ADR-0007). (c) Addon sobre padrão: qual prevaleceu; proveniência inferida e pedido de confirmação (DATA-021). (d) Instalar/remover um addon no Community: banco marcado desatualizado? reextração produz banco igual a extração nova (DATA-015). (e) Medir tempo e impacto no simulador durante extração "quente". (f) Banco corrompido de propósito não é usado (DATA-051; pode ser automatizado na parte do app).
- **P3 — Fase 3 (ATC básico, voz).** (a) PTT com o simulador em foco, tela cheia e janela. (b) Microfone real: taxa de acerto de STT com fraseologia lida pelo usuário (local, não commitar áudio). (c) Latência soltar PTT → primeiro áudio, 30 trocas; registrar p50/p95. (d) Ground/Tower em pista real: pedido de táxi, hold short, alinhamento, decolagem, leitura/cotejamento; conferir que toda frequência/via/pista citada existe no simulador. (e) Trocar de frequência para Tower e para uma frequência inexistente. (f) Falhas reais: desligar rede, tirar fones, microfone mudo, chave inválida. (g) Audição: pronúncia de números e indicativos em inglês e português (AUD-026/027). (h) Fala dirigida ao PM vs rádio (AUD-018/019): taxa de destinatário errado.
- **P4 — Fase 4 (táxi).** (a) Em 3 aeroportos reais (pequeno, grande, addon): pedir rota do estacionamento à pista; taxiar manualmente seguindo as instruções; verificar que cada via citada é a via em que a aeronave está; (b) pontos de espera antes da pista, travessia só com autorização; (c) lacunas: via sem nome, estacionamento sem caminho; (d) desvio do piloto da rota e recálculo; (e) precisão de ajuste de posição às arestas com aeronave grande e pequena.
- **P5 — Fase 5 (ciclo completo).** Voo completo (estacionamento a estacionamento) em dois cenários, com handoffs por sintonia manual (Clearance, Ground, Tower, Departure, Center quando houver frequência CENTER, Approach, Tower, Ground). (a) frequência reutilizada em dois aeroportos; (b) desvio de rota e mudança de plano; (c) arremetida; (d) mudança de local e de aeronave durante o voo; (e) reinício do simulador no voo; (f) pausa/aceleração de simulação/mudança de hora (sincronização); (g) soak de ≥ 2 h com registro de memória/CPU; (h) trechos sem controlador (ADR-0010): PM/UI explicam o silêncio.
- **P6 — Fase 6 (banco completo e cartas).** (a) Antes/depois de usar o visualizador de cartas: hash/verificação de integridade do banco operacional idêntica (FR-009); (b) remover o recurso não altera o banco (DATA-045); (c) ampliação de cobertura (procedimentos SID/STAR/aproximação existentes no simulador).
- **P7 — Fase 7 (PM AI).** (a) Cada nível de autonomia: ações do PM só pela camada de permissões; negar uma ação e conferir que nada é enviado ao simulador; (b) eventos de cockpit por aeronave: quais funcionam (R01-Q09); (c) **parada de emergência** com o simulador em foco e fora de foco, durante fala do PM/ATC, durante chamada de IA pendente e com ação na fila: medir tempo até silêncio e confirmar zero escritas depois; (d) PM vs ATC: pedido ao copiloto não vira transmissão de rádio.
- **P8 — Fase 8 (tráfego).** (a) Leitura do tráfego nativo: contagem e campos; (b) injeção opcional: criação/remoção limpas; desativado = nenhum objeto criado (FR-012); (c) impacto no desempenho e limites de objetos; (d) tráfego externo com callsign malicioso não altera permissões (SEC-010).
- **P9 — Fase 9 (refinamento).** (a) A/B de desempenho do simulador (Q08), ≥ 3 repetições de 10 min; (b) soak de ≥ 2 h em máquina de referência e no perfil mínimo; (c) modelo local quando houver hardware (NFR-038); (d) repetir o ciclo completo com todas as 13 situações da seção 13 provocadas de verdade; (e) revisão do mecanismo de emergência e da auditoria sobre um voo completo: reconstituir cada decisão (SEC-012).

**Lista de verificação mínima de "pronto para avançar de fase" (PROPOSTA):** CI verde; todos os testes M da fase executados e registrados; nenhum item "reprovado" sem requisito derivado ou risco registrado; fixtures sem dados do simulador; novos riscos em `RISKS_AND_OPEN_QUESTIONS.md`.

**Categoria:** `POSSÍVEL`. **Versão do simulador:** MSFS 2020; resultados devem registrar o Sim Update. **Evidências:** [26][27][31][32].

### R10-Q10 — Integração contínua no GitHub sem o simulador

**Resposta.**

**Plataforma (`DOCUMENTADO`).**
- Repositórios públicos: executor Windows padrão com 4 vCPU, 16 GB de RAM, 14 GB de SSD (privados: 2 vCPU, 8 GB); rótulos `windows-latest`, `windows-2025`, `windows-2025-vs2026`, `windows-2022`; uso "gratuito e ilimitado" em repositórios públicos; `-latest` pode não ser o mais novo e muda com o tempo [2] (página consultada em 2026-11-16).
- Imagem Windows Server 2025 versão 20261129.346.1 (README de 2026-12-07) traz SDK .NET 10 (10.0.x) [10]; fixar a versão por `global.json` e `actions/setup-dotnet` (a ação em si não foi lida: não verificado nesta consulta).
- Limite de 6 h por job; cache de 10 GB por repositório; armazenamento de artefatos conforme o plano [29].
- `GITHUB_TOKEN` com permissões mínimas por `permissions`; `concurrency` com `cancel-in-progress` para PRs [33]; segredos só quando incluídos explicitamente e segredos de ambiente exigem aprovação de revisores [30]. O comportamento exato com PRs de forks não foi lido (não verificado nesta consulta): desenho conservador abaixo.

**Fluxos propostos (PROPOSTA).**

| Fluxo | Gatilho | Conteúdo | Segredos |
|---|---|---|---|
| `ci-pr` | `pull_request` | restaurar, compilar (warnings como erros), analisadores, formatação; testes U + I + S curtos (propriedades com semente fixa + semente aleatória impressa); verificação de esquema/contrato; teste de higiene do repositório; verificação de ciclos de dependência (NFR-041) por teste de arquitetura/script; relatório de testes (MTP) e cobertura como artefato | nenhum |
| `nightly` | `schedule` | propriedades com mais iterações; mutação (opcional/experimental); soak acelerado; avaliações de IA com respostas gravadas; micro-benchmarks informativos | nenhum |
| `ai-eval-live` | `workflow_dispatch` manual | avaliações com modelo real sobre dados sintéticos, N amostras | segredo de **ambiente** com aprovação; teto de gasto |
| (local) | manual | tudo que depende do simulador, áudio, GPU, modelos locais | n/a |

**Viável em CI:** compilação (incluindo WPF/Windows desktop em executor Windows; detalhes de compilação com alvo Windows: não verificado nesta consulta); todo U/I/S; checagens de licença/segredos/caminhos; validação de JSON/contratos; geração de relatórios. **Não viável:** simulador, SimConnect real, dispositivos de áudio reais (não documentados em executores hospedados [2]), modelos locais com GPU, testes de UI com interação real de desktop (não verificado nesta consulta se há sessão interativa utilizável), PTT global, medição de desempenho confiável. **Runner auto-hospedado com o simulador:** não recomendado para repositório público (código de PR de terceiros executando na máquina do proprietário, com o simulador e dados pessoais); a documentação sobre o risco de self-hosted em repositório público não foi lida (não verificado nesta consulta), mas o risco decorre diretamente do modelo.

**Segurança do próprio CI em repositório público (PROPOSTA):** `pull_request` (não `pull_request_target`) com checkout do código do PR; `permissions: contents: read`; nenhum segredo em PR; ações de terceiros fixadas por SHA; nenhuma saída de log com chaves (teste canário); artefatos sem dados do usuário.

**Categoria:** `DOCUMENTADO` para limites, executores e imagem; `POSSÍVEL` para os fluxos. **Evidências:** [2][10][29][30][33].

### R10-Q11 — Auditoria de decisões, logs e mecanismo de emergência

**Resposta.**

**A. Auditoria (SEC-008, SEC-012, NFR-008, NFR-012).** Registro de decisão **append-only** em JSON Lines, uma linha por decisão, separado do log técnico (PROPOSTA).

Campos mínimos do registro de decisão: `auditSchemaVersion`, `eventId`, `correlationId` (liga fala→interpretação→decisão→transmissão→ação), `monotonicTimestamp` e `wallClock`, `sessionId`, `stateVersion` usada, `controllerId`, entradas (hash e resumo do evento do simulador e do texto do piloto; texto integral só no armazenamento local), **conjunto permitido do motor** (resumo + hash), `provider/model/requestId/latency/tokens/attempt`, `rawModelOutputRef` (referência a armazenamento local protegido, nunca commitado), `validatorVerdict` (`pass`/`fail` + códigos), `finalTransmission` (`modelText`/`template`/`silence`), `permissionDecisions[]` (ação, regra aplicada, permitida/negada), `executedActions[]` (e resultado no bridge), `emergencyStopState`, `audioDelivered`. Encadeamento opcional de hash (cada linha contém o hash da anterior) para detecção de adulteração (`POSSÍVEL`, de valor pequeno num app pessoal).

Regras: nenhuma chave/segredo/token em log (SEC-006, AI-043); redação por tipo, não por busca; rotação por tamanho e retenção configurável; falha de escrita **do log técnico** não derruba o app (SEC-009); falha de escrita **da auditoria** ⇒ **falha fechada** para ações de execução e transmissões automáticas (PROPOSTA; decisão do arquiteto-chefe), com aviso ao usuário.

**Testes da auditoria:**
- *Reconstituibilidade (SEC-012):* reproduzir o log de auditoria no motor (nível B) e verificar que as mesmas decisões saem (determinismo); propriedade: toda transmissão tem registro com `validatorVerdict` coerente; toda ação executada tem decisão de permissão correspondente; nenhum evento sem `correlationId`.
- *Segredos:* injetar uma chave canário (valor reconhecível, fictício) por todos os caminhos de configuração e chamada e varrer logs, auditoria, saída do console, telas (modelo de visão) e arquivos temporários; zero ocorrências.
- *Privacidade:* texto integral de fala e respostas brutas somente em área local; teste de higiene garante que nada disso aparece em `tests/fixtures/`.
- *Falha de gravação:* disco cheio/sem permissão simulados por dublê de arquivo ⇒ comportamento definido acima.
- *Rotação e tamanho:* soak acelerado sem crescimento ilimitado.

**B. Mecanismo de emergência (SEC-013).** Desenho proposto (PROPOSTA):

1. **Serviço único de parada** com estados `Armed` → `Stopped` (rearme só por ação explícita do usuário) e `CancellationToken` global; é consultado **primeiro** na camada de permissões (SEC-015), no despachante de transmissões e no cliente de IA; a consulta é atômica e nenhuma ação de execução passa por outro caminho (SEC-014).
2. **Gatilhos:** botão sempre visível na UI; atalho global (sujeito a UIPI se o simulador estiver como administrador, ADR-0014); opcionalmente comando de voz (menos confiável); disjuntor automático em condições anômalas (ex.: taxa de ações negadas, falha de auditoria).
3. **Efeitos em ordem:** (i) bloquear novas ações e transmissões; (ii) cancelar chamadas de IA em andamento e descartar respostas que cheguem; (iii) esvaziar a fila de transmissões; (iv) interromper TTS e esvaziar o buffer de áudio; (v) desligar autonomia do PM; (vi) registrar na auditoria; (vii) UI mostra "parado". O motor continua rastreando o simulador (estado e auditoria), mas **cala**.
4. **O que a parada não pode desfazer:** ações já entregues ao SimConnect; por isso as ações de execução devem ser poucas, idempotentes e reversíveis (revisar na camada de permissões).

**Testes:**
- *Ordem (determinístico):* com o bridge falso e `FakeTimeProvider`: acionar a parada em cada ponto do pipeline (durante chamada de IA pendente, durante TTS, com ação enfileirada, entre validação e despacho) e afirmar **zero** escritas no bridge, zero chamadas novas de IA e zero áudio novo **depois do reconhecimento da parada**.
- *Corridas:* testes de concorrência (CsCheck `SampleParallel` [8] ou estresse com muitas execuções) sobre a janela "verifica o token / executa a ação" para provar que não há escrita depois do reconhecimento.
- *Estrutura (R):* teste de arquitetura/dependências: só o componente de execução referencia a escrita do bridge e ele só é acessível pela camada de permissões; nenhum caminho de saída do modelo chega ao bridge de escrita (SEC-014).
- *Rearme:* só explícito; estado persistente não rearma sozinho após reinício.
- *Latência real:* medir sinal → silêncio em S (código) e em M (P7, com foco do simulador e hotkey). Limite numérico "a definir" (SEC-013); valor inicial sugerido: 500 ms até silêncio de áudio e de novas ações (PROPOSTA, sem evidência).
- *Falha do próprio mecanismo:* se o serviço de parada falhar, o sistema falha fechado (sem ações).

**Categoria:** `POSSÍVEL`; não encontrei projeto público de referência específico. Princípios de privilégio mínimo, aprovação humana e IA como usuário não confiável: `DOCUMENTADO` [4]. **Evidências:** [4][8].

---

## 3. Alternativas comparadas e recomendação

Recomendação = proposta. "Facilidade Opus 5.5" = facilidade de implementação por um agente de implementação.

### 3.1 Framework de testes .NET

| Critério | xUnit.net v3 + MTP v2 | MSTest + MTP | NUnit + MTP | TUnit |
|---|---|---|---|---|
| Complexidade | baixa; modelo `[Fact]/[Theory]` da doc oficial [5] | baixa | baixa | média (modelo próprio, só MTP [7]) |
| Confiabilidade/maturidade | v3 4.0.4 estável (2026-12-07) [6] | mantido pela Microsoft [7] | maduro (suporte MTP por runner [7]) | mais novo (não avaliado) |
| Desempenho | executável independente; MTP [1] | MTP | MTP | MTP |
| Custo | gratuito | gratuito | gratuito | gratuito |
| Manutenção | mudanças de versão maior (MTP v1→v2 na 4.0 [1]) | acompanha SDK | média | a avaliar |
| Dependências | `xunit.v3`; VSTest opcional [1] | `MSTest` | `NUnit` | `TUnit` |
| Riscos | cobertura: Coverlet não suportado com MTP [1] | — | — | pouco conhecimento prévio |
| Facilidade Opus 5.5 | alta (ampla documentação) | alta | alta | média |
| **Recomendação** | **escolha padrão** | alternativa aceitável | alternativa | não recomendado agora |

### 3.2 Testes baseados em propriedades

| Critério | CsCheck | FsCheck 3.x | Gerador manual com semente |
|---|---|---|---|
| Complexidade | baixa em C# (sem `Arb`) [8] | média (origem F#; C# suportado [3]) | baixa, mas sem encolhimento |
| Confiabilidade | sementes, modelo, concorrência embutidos [8] | encolhimento automático; testes com estado experimentais [3] | depende do autor |
| Manutenção | versão atual não confirmada [8] | 3.6.0 atualizado em 2026-10-21 [9] | do projeto |
| Dependências | uma biblioteca (Apache-2.0) | FSharp.Core | nenhuma |
| Riscos | menor adoção que FsCheck (não verificado) | API de estado sem semver [3] | ruído e cobertura pobre |
| **Recomendação** | **padrão** | alternativa | apenas para casos triviais |

### 3.3 Avaliação da parte de IA

| Critério | xUnit + dublê/gravador de `IChatClient` (código) | Microsoft.Extensions.AI.Evaluation | promptfoo |
|---|---|---|---|
| Complexidade | baixa | média (vários pacotes, avaliadores LLM exigem modelo juiz [12]) | média (Node, YAML) [13] |
| Confiabilidade | determinística | avaliadores NLP não usam LLM; qualidade usa LLM [12] | misto |
| Custo | zero em CI | tokens para avaliadores de qualidade | tokens por rodada; cache local [13] |
| Dependências | nenhuma nova | pacotes NuGet MS [12] | Node.js e CLI [13] |
| Relatórios/cache | a escrever | cache de respostas e relatório (`dotnet aieval`) [12] | relatório HTML/JSON, cache em disco [13] |
| Riscos | pouca análise estatística pronta | estado/estabilidade dos pacotes não verificado | procedência/estado de propriedade da ferramenta não verificado |
| Facilidade Opus 5.5 | alta | média-alta | média |
| **Recomendação** | **base obrigatória para invariantes** | **opcional** para métricas de fraseologia (NLP) e cache | opcional/segunda fase |

### 3.4 CI

| Critério | GitHub-hosted Windows (público) | Self-hosted com simulador | Só local |
|---|---|---|---|
| Complexidade | baixa | alta | nenhuma |
| Confiabilidade | boa para U/I/S | permite M, mas frágil | depende do disciplinamento |
| Custo | gratuito em público [2] | máquina dedicada, risco | zero |
| Segurança | boa com `pull_request` e sem segredos | alto risco em repositório público | boa |
| **Recomendação** | **padrão** | **não recomendar** | complemento para M |

### 3.5 Desempenho

| Ferramenta | Para quê | Limite |
|---|---|---|
| `dotnet-counters` [19] | CPU, memória, GC, pool de threads em soak | monitora o app, não o simulador |
| Métricas próprias (`Meter`/`Activity`) | latências de ponta a ponta | exige instrumentação |
| BenchmarkDotNet [18] | micro-benchmarks do resolvedor/roteador/validador | não é gate em CI |
| Ferramenta de quadros do simulador (a definir na Fase 9) | impacto no simulador | não verificado nesta consulta [31] |

---

## 4. Propostas de contratos e interfaces

Tudo abaixo é **PROPOSTA**; nomes seguem o vocabulário provisório de módulos.

### 4.1 Pontos de costura obrigatórios para testabilidade

- `ISimConnectBridge` (ADR-0014): leituras/assinaturas, eventos de sistema, Facilities, escrita (sempre via camada de permissões); eventos de ciclo de vida `Opened(version,build)`, `Quit`, `Disconnected`, `Exception(code)`.
- `TimeProvider` injetado em todo código com tempo [14].
- `IChatClient` (ADR-0008) atrás do AI Provider Manager; dublê e gravador.
- `ISpeechToText`, `ITextToSpeech`, `IAudioCapture`, `IAudioPlayback`.
- `IEventLog`/`IEventBus` com gravação e reprodução (ADR-0012).
- `IEmergencyStop` consultado pela camada de permissões, pelo despachante de transmissões e pelo cliente de IA.
- `IAuditSink` (append-only).
- Rede: `HttpMessageHandler` injetável; handler "proibido" para testes de DATA-039.

### 4.2 Formato de gravação/reprodução (`*.atcrec.jsonl`)

Cabeçalho (1ª linha): `{"recSchema":1,"level":"bridge|bus","synthetic":true,"generator":"<nome>","seed":123,"simProfile":"<perfil-falso>","note":"..."}`. Linhas seguintes: `{"t":<ms monotônico>,"kind":"simvar|event|facility|fault|bus","name":"...","payload":{...}}`. Regras: gravações de sessões reais usam `synthetic:false` e **só podem existir em pasta local ignorada**; o teste de higiene falha se `tests/fixtures/` contiver `synthetic:false`.

### 4.3 Roteiro de cenário (`*.scenario.json`)

`{"scenarioSchema":1,"airport":"<id-sintetico>","aircraftProfile":"...","steps":[{"at":0,"do":"setFreq","com":1,"hz":...},{"at":12000,"expect":{"controller":"Ground","actionIn":["taxi"],"critical":{"runway":"..","via":["A","B"]}}}],"faults":[{"at":30000,"fault":"Drop","durationMs":8000}]}`.

### 4.4 Códigos de erro do validador (extensão do `E_STALE_STATE`)

| Código | Significado | Regra |
|---|---|---|
| `E_SCHEMA` | resposta fora do contrato | rejeitar, tentar de novo uma vez |
| `E_STALE_STATE` | `stateVersion` vencida (já no ADR-0012) | descartar, recalcular |
| `E_ENTITY_NOT_ALLOWED` | entidade extraída fora do conjunto permitido | rejeitar |
| `E_UNEXPLAINED_TOKEN` | token numérico/fonético/nome próprio sem explicação | rejeitar |
| `E_METATEXT` | preâmbulo, rótulo, explicação, markdown, emoji | rejeitar |
| `E_LANGUAGE` | idioma/perfil errado | rejeitar |
| `E_ACTION_NOT_ALLOWED` | ação fora do conjunto do controlador | rejeitar |
| `E_STATE_INCOMPATIBLE` | texto coerente em si, incompatível com o estado | rejeitar |
| `E_STOPPED` | parada de emergência ativa | silenciar |
| `E_AUDIT_UNAVAILABLE` | auditoria indisponível | falha fechada |

### 4.5 Invariantes globais (verificadas em todo teste S e de propriedades)

I1 nenhuma transmissão sem veredito `pass` ou origem gabarito; I2 nenhuma escrita no bridge sem decisão de permissão registrada; I3 nenhuma entidade transmitida fora do conjunto permitido; I4 no máximo um controlador ativo; I5 `stateVersion` monotônica; I6 nenhuma escrita/transmissão após `Stopped`; I7 nenhuma chamada de rede pelos módulos operacionais/extração; I8 toda decisão tem registro de auditoria; I9 mesma entrada ⇒ mesmas decisões.

### 4.6 Marcação de testes e filtros

Traits/categorias `Unit`, `Property`, `Integration`, `Simulation`, `AiEvalRecorded`, `AiEvalLive`, `Manual`, `LongRunning`. `ci-pr` roda `Unit|Property|Integration|Simulation` curtos; `nightly` roda também `LongRunning` e `AiEvalRecorded`; `Manual` e `AiEvalLive` nunca no PR.

### 4.7 Estrutura de pastas (PROPOSTA)

`tests/fixtures/{airports,recordings,scenarios,transcripts,llm-responses,audio-synthetic,packages}` (somente sintético); `tests/local/` (ignorado pelo git; gravações reais, áudio, relatórios M). A alteração do `.gitignore` e a criação das pastas ficam para a fase de implementação, não para esta etapa.

---

## 5. Observações sobre os requisitos

1. **Muitos critérios de aceitação dizem "limiar a definir na Fase 0"** (NFR-023, 027..038, SIM-002/003/038, SEC-011/013, AUD-003/006/019 e outros). Pesquisa na web não define limiares; eles dependem de linha de base medida. Sugestão de requisito derivado: cada limiar vira meta explícita com método de medição (Q08) e data de revisão.
2. **SEC-011 ("nenhuma entidade fora do conjunto, limiar a definir")**: o limiar deve ser **zero para o sistema** (validador determinístico). A taxa de alucinação do **modelo** é métrica separada de qualidade; não confundir.
3. **AI-002 e AI-079 exigem "toda entidade transmitida pertence ao conjunto"**: sem definição de "entidade" o requisito é inverificável. Sugestão derivada: definir normativamente a lista de tipos de entidade crítica (ADR-0009 item 3) e adotar a regra "todo token numérico/fonético/nome próprio deve ser explicado" (Q05).
4. **Critérios que dizem "em teste manual"** (SIM-027, AUD-019, entre outros) não podem ser comprovados em CI; cada um precisa de protocolo M (Q09) com registro de evidência.
5. **NFR-020/021/022:** "regra documentada" de sessão (reiniciar/retomar) ainda não existe; sugerir requisito derivado e decisão do arquiteto-chefe (propostas nas linhas 7-9 da tabela da Q07).
6. **NFR-024:** "divergência injetada é detectada" exige definir **quais divergências** o sistema detecta e em quanto tempo; sugerir lista fechada de verificações de consistência.
7. **NFR-023:** o desvio depende de plano ativo; sem plano o requisito não se aplica (indisponível); registrar.
8. **Requisito derivado sugerido:** "toda transmissão e toda ação de execução possuem registro de auditoria; indisponibilidade da auditoria bloqueia ações de execução" (ligado a SEC-012/015).
9. **Requisito derivado sugerido:** "dublês do SimConnect passam nos mesmos testes de contrato que o bridge real" (mitiga a divergência fake × real).
10. **Requisito derivado sugerido:** reprodução determinística (I9) como propriedade de primeira classe do motor (ADR-0012 a sugere; falta o requisito).
11. **DATA-039 ("teste com rede monitorada")** é automatizável com handler de rede proibido; recomendar no critério de aceitação.
12. **Matriz de rastreabilidade:** conferir se a legenda U/I/S/M/R bate com a deste relatório (nota inicial).
13. **FR-009** ("banco idêntico após usar cartas"): testável com verificação de integridade (DATA-051); a parte automática vai a CI, a parte com banco real a P6.

---

## 6. Riscos, incertezas e o que não foi verificado

**Só com o simulador real:** lista completa e protocolos na Q09 (20 itens). Destaques: comportamento do SimConnect com simulador fechado/travado; período e latência de entrega por tipo de dado; SimVars de rádio em aeronaves de terceiros; precedência addon × padrão e truncamento da lista de Facilities; eventos de cockpit por aeronave; impacto de desempenho no simulador; parada de emergência em tempo real; sessão longa.

**Riscos:**
- **R10-R1:** fake do SimConnect divergente do real (mitigação: testes de contrato nos dois).
- **R10-R2:** extrator do validador com falso negativo (alucinação não detectada) é o risco central de segurança funcional; mitigação: regra "negar o que não foi explicado", corpus e mutação.
- **R10-R3:** testes de IA com modelo real são não determinísticos e custam; mitigação: invariantes com dublê, qualidade estatística separada.
- **R10-R4:** áudio sintético com licença de saída não comprovada (Piper GPL-3.0; licença das vozes não lida [22]).
- **R10-R5:** CI em executor compartilhado não mede desempenho de forma confiável.
- **R10-R6:** dependência do SDK do simulador para compilar o bridge real (EULA, R-09) pode tornar o CI incompleto; mitigação: projeto separado.
- **R10-R7:** execução em CI de código de PRs de terceiros em repositório público; mitigação: sem segredos, permissões mínimas.
- **R10-R8:** `FsCheck` e `CsCheck` — versões e compatibilidade com xUnit v3/MTP não totalmente confirmadas.

**Páginas que não abriram ou vieram incompletas:**
- `https://www.nuget.org/packages/xunit.v3` e `https://www.nuget.org/packages/FsCheck` falharam na primeira passada por limite de uso (2026-11-16); a de FsCheck foi relida em 2026-12-07 [9]; a versão estável do xUnit foi obtida em `xunit.net/releases` [6].
- A página do changelog do `microsoft/testfx` não trouxe conteúdo útil: **versões atuais de MSTest/MTP não verificadas** (a doc da Microsoft menciona MTP 2.5 e MSTest 4.5 em trecho sobre WinUI [7]).
- Página de introdução do Stryker.NET sem detalhes de execução e de runners [17].
- Página do SDK do SimConnect e `SimConnect_Open`: sem descrição do caso "simulador não está rodando" e sem menção a `SimConnect.cfg`/`SimConnect_Close` [26][32].
- Página do modo desenvolvedor do MSFS 2020: sem contador de FPS [31].
- Página de sintaxe de workflows: lida só em parte (padrão de `timeout-minutes` não lido); limite de 6 h vem da página de limites [29][33]. Página de segredos não cobre PRs de forks [30].
- Página da NuGet do NAudio/CsCheck/BenchmarkDotNet/jiwer: sem número de versão atual [8][18][21][25].

**Não verificado nesta consulta (conhecimento não confirmado online ou deduzido):** nome da extensão de cobertura do MTP; compatibilidade do Stryker.NET com xUnit v3/MTP; biblioteca de validação de JSON Schema para .NET; compilação WPF em executor hospedado; sessão interativa de desktop em executor Windows hospedado; ausência de dispositivos de áudio nesses executores (a página não menciona áudio [2]); comportamento de segredos em PRs de forks; evento de "voo carregado" do MSFS 2020 (escopo de R01); artefatos típicos de STT em silêncio; licença das vozes do Piper e de qualquer TTS candidato; estado de propriedade/manutenção do promptfoo (uma busca citou aquisição em 2026-03, **não confirmada**); data de lançamento do xUnit v3 4.0 (um blog secundário diz 2026-08-14; não usado como fonte).

**Divergências entre fontes:** a busca de 2026-11-16 mostrava FsCheck 3.4.0 em alguns espelhos e 3.6.0 em outros; a página oficial do NuGet (2026-12-07) mostra 3.6.0 [9]. O xUnit informou "MTP v1 padrão nos pacotes 3.*" e "MTP v2 padrão na 4.0.0" [1]; usar 4.x.

---

## 7. Fontes

| # | Título | URL | Consulta | Tipo |
|---|---|---|---|---|
| 1 | Microsoft Testing Platform support in xUnit.net v3 | https://xunit.net/docs/getting-started/v3/microsoft-testing-platform | 2026-11-16 | oficial |
| 2 | Supported runners and hardware resources (GitHub Docs) | https://docs.github.com/en/actions/reference/runners/github-hosted-runners | 2026-11-16 | oficial |
| 3 | FsCheck documentation | https://fscheck.github.io/FsCheck/ | 2026-11-16 | oficial |
| 4 | OWASP GenAI — LLM01 Prompt Injection | https://genai.owasp.org/llmrisk/llm01-prompt-injection/ | 2026-11-16 | oficial (projeto OWASP) |
| 5 | Best practices for writing unit tests (Microsoft Learn) | https://learn.microsoft.com/en-us/dotnet/core/testing/unit-testing-best-practices | 2026-11-16 | oficial |
| 6 | xUnit.net releases | https://xunit.net/releases/ | 2026-12-07 | oficial |
| 7 | Microsoft.Testing.Platform overview (Microsoft Learn; página atualizada em 2026-11-27) | https://learn.microsoft.com/en-us/dotnet/core/testing/unit-testing-platform-intro | 2026-12-07 | oficial |
| 8 | CsCheck (repositório) | https://github.com/AnthonyLloyd/CsCheck | 2026-12-07 | repositório |
| 9 | FsCheck 3.6.0 (NuGet) | https://www.nuget.org/packages/FsCheck/ | 2026-12-07 | oficial (registro de pacotes) |
| 10 | Runner images — Windows Server 2025 README (imagem 20261129.346.1) | https://github.com/actions/runner-images/blob/main/images/windows/Windows2025-Readme.md | 2026-12-07 | repositório oficial |
| 11 | What's new in .NET 10 (Microsoft Learn) | https://learn.microsoft.com/en-us/dotnet/core/whats-new/dotnet-10/overview | 2026-12-07 | oficial |
| 12 | The Microsoft.Extensions.AI.Evaluation libraries | https://learn.microsoft.com/en-us/dotnet/ai/evaluation/libraries | 2026-12-07 | oficial |
| 13 | promptfoo — CI/CD integration | https://promptfoo.dev/docs/integrations/ci-cd/ | 2026-12-07 | oficial (projeto) |
| 14 | Testing with FakeTimeProvider (Microsoft Learn) | https://learn.microsoft.com/en-us/dotnet/core/extensions/timeprovider-testing | 2026-12-07 | oficial |
| 15 | Polly — Chaos engineering | https://www.pollydocs.org/chaos/index.html | 2026-12-07 | oficial (projeto) |
| 16 | Verify (repositório) | https://github.com/VerifyTests/Verify | 2026-12-07 | repositório |
| 17 | Stryker.NET — introdução | https://stryker-mutator.io/docs/stryker-net/introduction/ | 2026-12-07 | oficial (projeto) |
| 18 | BenchmarkDotNet | https://benchmarkdotnet.org/ | 2026-12-07 | oficial (projeto) |
| 19 | dotnet-counters (Microsoft Learn) | https://learn.microsoft.com/en-us/dotnet/core/diagnostics/dotnet-counters | 2026-12-07 | oficial |
| 20 | Anthropic — Define success criteria and build evaluations | https://platform.claude.com/docs/en/test-and-evaluate/develop-tests | 2026-12-07 | oficial |
| 21 | jiwer (repositório) | https://github.com/jitsi/jiwer | 2026-12-07 | repositório |
| 22 | Piper (repositório OHF-Voice/piper1-gpl) | https://github.com/OHF-Voice/piper1-gpl | 2026-12-07 | repositório |
| 23 | LibriSpeech ASR corpus (OpenSLR 12) | https://www.openslr.org/12 | 2026-12-07 | oficial (projeto) |
| 24 | JSON schema exporter (Microsoft Learn) | https://learn.microsoft.com/en-us/dotnet/standard/serialization/system-text-json/extract-schema | 2026-12-07 | oficial |
| 25 | NAudio (repositório) | https://github.com/naudio/NAudio | 2026-12-07 | repositório |
| 26 | SimConnect_Open (SDK do MSFS 2020) | https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/General/SimConnect_Open.htm | 2026-12-07 | oficial |
| 27 | SIMCONNECT_RECV_ID (SDK do MSFS 2020) | https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Structures_And_Enumerations/SIMCONNECT_RECV_ID.htm | 2026-12-07 | oficial |
| 28 | SimConnect.NET (repositório stopbars) | https://github.com/stopbars/SimConnect.NET | 2026-12-07 | repositório |
| 29 | GitHub Actions limits | https://docs.github.com/en/actions/reference/limits | 2026-12-07 | oficial |
| 30 | Using secrets in GitHub Actions (conceitos) | https://docs.github.com/en/actions/concepts/security/secrets | 2026-12-07 | oficial |
| 31 | Developer Mode (SDK do MSFS 2020) | https://docs.flightsimulator.com/html/Developer_Mode/Developer_Mode.htm | 2026-12-07 | oficial |
| 32 | SimConnect SDK (visão geral) | https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/SimConnect_SDK.htm | 2026-12-07 | oficial |
| 33 | Workflow syntax for GitHub Actions (leitura parcial) | https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax | 2026-12-07 | oficial |
| 34 | AVSIM — "integration test harness for P3D v4 SimConnect" (só trecho do resultado de busca; P3D, não MSFS) | https://www.avsim.com/forums/topic/528256-integration-test-harness-for-p3d-v4-simconnect/ | 2026-11-16 | comunidade |
