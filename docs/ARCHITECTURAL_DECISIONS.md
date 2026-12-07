# Registro de decisões arquiteturais (ADR)

Estados: **proposta** / **aprovada** / **rejeitada**. Decisões ainda não analisadas ficam na lista de pendências ao final; não invente decisões.

As decisões abaixo marcadas como aprovadas foram impostas pelo proprietário nos documentos em `prompts/` — não são conclusões de análise técnica desta etapa.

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

## Decisões pendentes (ainda sem ADR)

Preferências citadas no master prompt são hipóteses a investigar, não decisões.

| Tema | Hipótese citada no master prompt | Onde será decidido |
|---|---|---|
| Linguagem e runtime | C#/.NET, aplicação out-of-process | Fase 0 — frente SimConnect / UI |
| Framework de interface | WPF, WinUI 3 ou outra | Fase 0 — frente Windows/UI |
| Banco de dados local | SQLite ou outra | Fase 0 — frente dados e persistência |
| Método de extração dos dados do simulador | SimConnect Facilities, leitura de pacotes, VFS, combinação | Fase 0 — frente extração |
| Uso da assinatura Claude Pro como backend de IA | Claude Code CLI headless / Agent SDK, se permitido | Fase 0 — frente IA e provedores |
| Abstração de provedores de IA | "AI Provider Manager" | Fase 0 — frente IA e provedores |
| STT | Whisper, faster-whisper ou alternativas | Fase 0 — frente áudio |
| TTS e efeitos de rádio | Piper, XTTS ou alternativas; cadeia DSP | Fase 0 — frente áudio |
| Separar Arrival de Approach | A investigar | Fase 0 — frente arquitetura ATC |
| Fonte de tráfego externo e mecanismo de injeção | OpenSky, ADS-B Exchange, adsb.fi, FR24; funções AI do SimConnect | Fase 0 — frente tráfego |
| Arquitetura orientada a eventos | A estudar | Fase 0 — arquitetura central |
| Licença do projeto | — | Proprietário (ver `LICENSE-STATUS.md`) |
| Sequência final das fases 1–9 | Sequência de referência do master prompt, seção 19.4 | Fase 0 — roadmap |
