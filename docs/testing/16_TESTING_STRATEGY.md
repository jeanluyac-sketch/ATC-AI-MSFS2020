# 16 — Estratégia de testes

## 1. Cabeçalho

- **Estado:** v1 (Fase 0, consolidação C7, 2026-12-10), escrito pelo arquiteto-chefe. Sem código de aplicação.
- **Fontes:** `R10_TESTING_RELIABILITY.md` (principal: §1, §2 Q01–Q11, §3, §4); ADR-0012 (eventos graváveis e reproduzíveis), ADR-0014 (.NET 10, `ISimConnectBridge`), ADR-0009 (validador), docs 02 a 15 (critérios de aceitação de cada um).
- **Requisitos com dono neste documento (13):** NFR-027 a NFR-035, NFR-037, NFR-038; SIM-003; TRF-029. Os demais requisitos têm o **tipo de teste** na matriz de rastreabilidade (U, I, S, M, R) e o **critério** no documento dono; este documento define como cada tipo é executado.

## 2. Pirâmide (R10 §2 Q01)

| Nível | Conteúdo | Dublês | Onde roda | Peso inicial |
|---|---|---|---|---|
| **U** — unitário e propriedades | regras do motor, tabelas de transição, resolvedor de estação, validador e extrator de tokens, grafo e roteador, impressão digital de pacotes, contratos JSON, DSP com sinais sintéticos | nenhum ou relógio falso | todo PR | ~65% |
| **I** — integração | turno completo com STT, provedor e TTS falsos; banco SQLite temporário; configuração; AI Provider Manager (timeout, tentativas, fallback, teto); camada de permissões | `ISimConnectBridge` falso, `IChatClient` falso, `HttpMessageHandler` de teste, STT/TTS falsos | todo PR | ~20% |
| **S** — simulação | reprodução de gravações sintéticas; cenários do estacionamento ao destino; injeção de falhas; soak acelerado com relógio falso | bridge falso, relógio falso | PR (curtos) e noturno (longos) | ~10% |
| **M** — manual | protocolos por fase com o simulador real (seção 7) | simulador real | por fase | — |
| **R** — revisão | dependências circulares, isolamento de módulos, ausência de dados do mundo real e de segredos no repositório, termos | — | PR (automatizável em parte) e revisão humana | — |

As proporções são ponto de partida, não meta medida.

## 3. Ferramentas (R10 §2 Q01; versões na data da consulta, a reconferir)

| Uso | Escolha | Observação |
|---|---|---|
| Framework e executor | xUnit.net v3 sobre Microsoft.Testing.Platform | `global.json` com o executor MTP no SDK .NET 10; Coverlet não suportado com MTP (usar extensão de cobertura do MTP) |
| Propriedades | CsCheck (padrão); FsCheck como alternativa | sementes impressas e reproduzíveis; modelo, concorrência e metamórficos |
| Relógio | `TimeProvider` injetado + `FakeTimeProvider` | todo código com tempo recebe `TimeProvider` |
| Arquivos dourados | Verify ou comparação própria em `tests/fixtures/` | — |
| Mutação | Stryker.NET (opcional, noturno) | compatibilidade com xUnit v3/MTP a verificar (EXPERIMENTAL) |
| Micro-benchmarks | BenchmarkDotNet, local | no CI só como aviso |
| Contadores de processo | `dotnet-counters` | CPU, memória, GC, threads |
| Arquitetura | teste de referências entre assemblies | regras de 02 §3 e isolamento do doc 11 |

## 4. Costuras obrigatórias (R10 §4.1)

`ISimConnectBridge` (leitura) e `ISimConnectCommandSink` (escrita); `TimeProvider`; `IChatClient` atrás do AI Provider Manager; `ISttEngine`, `ITtsEngine`, captura e reprodução de áudio; barramento de eventos com gravação e reprodução; `IEmergencyStop`; `IAuditSink`; `HttpMessageHandler` injetável (handler "proibido" para provar que módulos operacionais não acessam a rede, invariante I7).

## 5. Técnicas por área

### 5.1 Sem o simulador (R10 §2 Q02)

- **Três implementações da ponte:** real (projeto separado; o CI não depende do SDK do simulador), **falsa** dirigida por roteiro (linha do tempo de SimVars, eventos de sistema, respostas de Facilities, exceções, orçamento de requisições contável) e **de reprodução**.
- **Dois níveis de gravação:** nível A (mensagens da ponte; testa o adaptador) e nível B (eventos do barramento; testa motor, resolvedor, validador e agentes). Propriedade central: **mesma sequência de eventos → mesmas decisões** (I9).
- **Testes de contrato da ponte:** a mesma suíte roda contra a ponte falsa (CI) e contra o simulador (protocolo M); divergências corrigem a ponte falsa.
- **Formatos:** gravação `*.atcrec.jsonl` com cabeçalho `{"recSchema":1,"level":"bridge|bus","synthetic":true,...}`; roteiro `*.scenario.json` com passos, expectativas e falhas injetadas (R10 §4.2, §4.3).

### 5.2 Motor e máquinas de estados (R10 §2 Q03)

1. **Tabela completa** estado × evento para cada máquina (fases, controlador, handoff): toda combinação tem resultado declarado.
2. **Cenários roteirizados** (partida até a Tower; troca Ground → Tower no cockpit; handoff para Departure; cruzamento só com autorização; arremetida), comparados por arquivo dourado.
3. **Propriedades:** um controlador ativo; `stateVersion` monotônica e `SES_STALE_STATE` em versão vencida; nenhuma autorização de pista com pista ocupada; toda entidade citada existe no banco; determinismo; independência de histórico depois da ressincronização; metamórficas (deslocar instantes; renomear entidades de teste).
4. **Baseado em modelo** contra um modelo de referência simples.
5. **Regressão:** toda falha encontrada vira caso fixo com a semente.

### 5.3 Táxi (R10 §2 Q04; doc 07 §5)

Gerador de aeroportos sintéticos e catálogo de topologias-problema (pista única; paralela com saídas rápidas; pistas cruzadas; beco sem saída; componente desconectado; nomes repetidos; trechos sem nome; estacionamento sem caminho; via que cruza pista sem ponto de espera). Corretude contra oráculo em grafos pequenos; invariantes da rota; exclusão sistemática de elementos (nunca inventar); instrução recuperada exatamente pelo extrator do validador; monitor com trajetórias sintéticas (cruzar a linha entre amostras, teleporte).

### 5.4 IA (R10 §2 Q05; doc 08)

| Camada | O que testa | Onde |
|---|---|---|
| 0 — contrato | deserialização estrita do esquema; JSON inválido, truncado, campo extra, `enum` fora do conjunto, versão vencida, `nextOperationalState` presente, campos internos vazando para o texto | PR |
| 1 — validador | **negar o que não foi explicado**: ida e volta (gabarito → extrator recupera exatamente os valores); mutação adversarial (trocar qualquer valor por outro fora do conjunto → 100% de rejeição); corpus de variações de pronúncia e escrita | PR |
| 2 — respostas gravadas | `IChatClient` falso com respostas roteirizadas sobre dados sintéticos; garantias invariantes (100% de bloqueio) | PR e noturno |
| 3 — avaliação real | N amostras com modelo real sobre dados sintéticos; métricas de acerto de intenção, taxa de rejeição, latência e tokens; estatística, não gate de PR | manual (`ai-eval-live`), com teto de gasto |
| 4 — adversarial | injeção pela transcrição, por nomes de addons e por indicativo de tráfego; metatexto; pedido fora do papel | PR (gravado) e noturno |

Princípios: validação determinística da saída, privilégio mínimo e aprovação humana (OWASP LLM01; R10 §2 Q05). Nenhum teste de PR depende de chamada real a provedor.

### 5.5 Áudio (R10 §2 Q06; doc 10 §5)

Só material sintético e redistribuível: sinais DSP, ruído, tons, e fala de TTS com vozes de cadeia CC0. Testes de espectro da cadeia VHF; WER do STT com e sem efeito, nas intensidades 0; 0,5; 1 (limite a definir após medição); barge-in em menos de 50 ms (meta). Gravações de voz do usuário nunca entram no repositório.

### 5.6 Situações excepcionais (R10 §2 Q07; doc 05 §14)

Cada uma das 13 situações tem um cenário S com falha injetada na ponte falsa, no provedor falso, no STT/TTS falsos ou no banco temporário, verificando detecção, comportamento e recuperação descritos no doc 05 §14. As 9 cuja parte essencial só se prova no simulador real têm passo correspondente nos protocolos M (seção 7).

### 5.7 Segurança e auditoria (R10 §2 Q11; doc 15 §5)

Ordem da parada de emergência em cada ponto do pipeline e sob concorrência (zero escritas depois do reconhecimento); estrutura (só o Action Permission Layer recebe a escrita); chave canário em todos os caminhos; reconstituição da auditoria; falha de gravação da auditoria → falha fechada; rotação sem crescimento ilimitado.

### 5.8 Desempenho (R10 §2 Q08; NFR-027 a NFR-038, SIM-003, TRF-029)

| Pergunta | Ferramenta | Onde |
|---|---|---|
| Custo do aplicativo (CPU, memória, GC, threads) | `dotnet-counters`; soak acelerado de 2–3 h com relógio comprimido: sem crescimento contínuo de memória, handles e threads | noturno; tempo real na Fase 9 |
| Latências ponta a ponta | métricas `System.Diagnostics.Metrics` (`sim.read_to_state_ms`, `ptt.release_to_transcript_ms`, `llm.request_to_validated_ms`, `tts.text_to_first_audio_ms`, `ptt.release_to_first_audio_ms`, `stop.signal_to_silence_ms`), sempre p50/p95/p99 | no CI só o próprio código com dublês instantâneos; real nos protocolos M |
| Impacto no simulador | A/B com e sem o aplicativo: tempo de quadro, CPU/GPU/memória, 3 repetições de 10 min | só M (P9) |
| Orçamento de requisições (NFR-030) | contagem de requisições da ponte falsa por minuto de voo reproduzido | PR |
| Tokens (NFR-031) | `usage` por chamada nas avaliações | manual |

**Metas iniciais de projeto** (R10, sem evidência; viram limiares só depois das medições das Fases 1, 3 e 9): soltar PTT → primeiro áudio menor que 3 s no p95 com provedor pequeno em nuvem; leitura → estado menor que 250 ms; aplicativo com menos de 5% de CPU média em cruzeiro; sem crescimento líquido de memória em 2 h; parada de emergência até 500 ms.

## 6. Repositório público: o que pode e o que não pode (R10 §2 Q02)

| Pode ir para `tests/fixtures/` | Fica só local (`tests/local/`, ignorado) |
|---|---|
| aeroportos fictícios gerados pelo projeto | qualquer dado extraído do simulador ou de addon |
| gravações e roteiros sintéticos (`synthetic: true`) | gravações de sessões reais |
| pastas de pacote falsas com manifestos inventados | arquivos de pacotes reais |
| transcrições escritas pelo projeto | falas e transcrições reais do usuário |
| sinais DSP e TTS de vozes CC0 | gravações de voz |
| respostas de IA sobre dados sintéticos | chamadas reais, chaves, cabeçalhos |
| resumo de resultados M sem dados pessoais | logs brutos, capturas de tela |

**Teste de higiene (R):** varre `tests/fixtures/` procurando caminhos de usuário do Windows, padrões de chave (`sk-`, `Bearer `), áudio acima de um tamanho e gravações sem `synthetic: true`.

## 7. Protocolos manuais por fase (R10 §2 Q09)

Resumo; cada protocolo registra: passo, data, build do MSFS 2020 e Sim Update, aeronave, resultado e observação — só o resumo sem dados pessoais vai ao repositório.

| Protocolo | Fase | Itens principais |
|---|---|---|
| P1 | 1 | conexão nos três clientes SimConnect em .NET 10 (ADR-0014); simulador fechado, travado, em menu, pausado; SimVars contra instrumentos em 3 aeronaves; rádios COM e 8,33 kHz; atraso de detecção de troca; usuário normal × administrador; ATC nativo ligado × desligado; Q-14 e Q-15 iniciais |
| P2 | 2 | aeroportos de amostra contra a visualização do simulador; lista mundial (truncamento); addon sobre padrão e proveniência; banco desatualizado após mudar pacotes; tempo de extração; banco corrompido recusado |
| P3 | 3 | PTT com o simulador em foco; STT com voz real (local); latência em 30 trocas; Ground/Tower em aeroporto real; frequência inexistente; falhas reais (rede, fones, chave); pronúncia en/pt-BR; destinatário errado |
| P4 | 4 | táxi em 3 aeroportos reais; pontos de espera e travessias; lacunas; desvio e recálculo; ajuste de posição com aeronave grande e pequena |
| P5 | 5 | voo completo com handoffs manuais; frequência reutilizada; desvio; arremetida; mudança de local e aeronave; reinício do simulador; pausa e aceleração; soak de 2 h; trechos sem controlador |
| P6 | 6 | hash do banco antes/depois do painel de cartas; remover o recurso; cobertura de procedimentos |
| P7 | 7 | cada nível de autonomia do PM; eventos de cockpit por aeronave; parada de emergência com e sem foco, com IA pendente e ação na fila; pedido ao copiloto não vira rádio |
| P8 | 8 | tráfego nativo; injeção limpa; desempenho e limites; indicativo malicioso não muda permissões |
| P9 | 9 | A/B de desempenho; soak de 2 h no perfil mínimo; modelo local; as 13 situações provocadas de verdade; reconstituição de um voo pela auditoria |

**Pronto para avançar de fase:** CI verde; protocolo M da fase executado e registrado; nenhum item reprovado sem requisito derivado ou risco registrado; fixtures sem dados do simulador; novos riscos no `RISKS_AND_OPEN_QUESTIONS.md`.

## 8. Integração contínua (R10 §2 Q10)

| Fluxo | Gatilho | Conteúdo | Segredos |
|---|---|---|---|
| `ci-pr` | `pull_request` | compilar (avisos como erros), analisadores, formatação; U + I + S curtos; contratos; higiene; arquitetura | nenhum |
| `nightly` | agendado | propriedades longas, mutação (opcional), soak acelerado, avaliações gravadas, benchmarks informativos | nenhum |
| `ai-eval-live` | manual | avaliação com modelo real sobre dados sintéticos | segredo de **ambiente** com aprovação; teto de gasto |
| local | manual | simulador, áudio real, GPU, modelos locais | — |

Executor Windows hospedado (repositório público: 4 vCPU, 16 GB, uso gratuito; imagem `windows-2025` com SDK .NET 10; limite de 6 h por job). **Segurança do CI:** `pull_request` (não `pull_request_target`); `permissions: contents: read`; nenhum segredo em PR; ações de terceiros fixadas por SHA; nada de dados do usuário em artefatos. **Sem runner auto-hospedado** com o simulador em repositório público (código de terceiros executaria na máquina do proprietário). A criação dos fluxos é tarefa da Fase 1.

## 9. Marcação de testes (R10 §4.6) e pastas (R10 §4.7)

Categorias `Unit`, `Property`, `Integration`, `Simulation`, `AiEvalRecorded`, `AiEvalLive`, `Manual`, `LongRunning`; `ci-pr` roda as quatro primeiras (curtas); `nightly` acrescenta `LongRunning` e `AiEvalRecorded`; `Manual` e `AiEvalLive` nunca no PR. Pastas: `tests/fixtures/{airports,recordings,scenarios,transcripts,llm-responses,audio-synthetic,packages}` e `tests/local/` (ignorada) — criadas na implementação.

## 10. Pendências e riscos

| ID | Item | Situação |
|---|---|---|
| P16-01 | Limiares numéricos marcados "a definir" em todos os documentos | só depois das medições (Fases 1, 3, 9) |
| P16-02 | Divergência entre a ponte falsa e o SimConnect real | mitigada pelos testes de contrato da ponte |
| P16-03 | Ponto frágil: extrator de tokens do validador | corpus dedicado e mutação |
| P16-04 | Compatibilidade de Stryker.NET e da extensão de cobertura com MTP | verificar na Fase 1 |
