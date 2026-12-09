# 00 — Documento mestre do projeto

**Estado: inicial.** Contém visão, escopo, princípios e o índice da documentação, todos derivados diretamente de `prompts/MASTER_PROMPT_ATC_MSFS2020_REVISADO.md`. Nenhuma decisão técnica foi tomada ainda; a pesquisa da Fase 0 não começou. Em caso de divergência entre este resumo e o master prompt, vale o master prompt.

## 1. Visão

Um aplicativo Windows que roda em paralelo ao Microsoft Flight Simulator 2020 e oferece uma simulação avançada de controle de tráfego aéreo, mais um copiloto virtual, como alternativa própria a produtos comerciais como SayIntentions.ai e BeyondATC (referências funcionais; nada proprietário deve ser copiado).

O projeto é declaradamente **ambicioso**: não é um chatbot de aviação, e o escopo não deve ser reduzido ao que é mais simples. Ambição, porém, não dispensa viabilidade: cada funcionalidade deve ser investigada, com dependências e limites documentados, e hipóteses não podem ser apresentadas como fatos.

## 2. Escopo funcional (resumo)

- Leitura contínua do estado da aeronave via SimConnect, com descoberta de capacidades por aeronave.
- Leitura dos rádios COM do cockpit e resolução de frequência → estação, com base nos dados do simulador e sem inventar estações.
- Controladores separados (Clearance Delivery, Ground, Tower, Departure, Center, Approach/Arrival, Ground pós-pouso), com máquina de estados e handoff que respeita a frequência efetivamente sintonizada.
- Fraseologia realista (ICAO, FAA, DECEA), em inglês e português brasileiro.
- Táxi: grafo das taxiways do cenário, roteamento, monitoramento de progresso, detecção de desvios, progressive taxi.
- Banco de dados local 100% derivado do conteúdo instalado e ativo do MSFS, com ferramenta de extração/inventário, rastreabilidade de origem e detecção de mudanças em pacotes e addons.
- Dois agentes de IA independentes: ATC AI e PM AI (copiloto), com estado de voo compartilhado e centralizado, sem conversa direta desnecessária entre modelos; níveis de autonomia do PM e camada de permissões.
- Provedores de IA intercambiáveis: assinatura já existente (quando oficialmente permitido), APIs e modelos locais; fallback, controle de custo e contingência determinística.
- Voz: STT com PTT/VAD e seleção confiável de destinatário (ATC × PM); TTS com voz consistente por estação; efeitos de rádio VHF.
- Saída da IA sob contrato estruturado; somente o texto de transmissão é falado e exibido; validação antes de transmitir.
- Tráfego: leitura do tráfego nativo e, opcionalmente, injeção de tráfego externo obtido por APIs oficiais.
- Interface Windows discreta para uso durante o voo.
- Cartas aeronáuticas externas: opcionais, separadas e desativáveis.

## 3. Fora do escopo

- Uso em aviação real (comunicação, controle ou navegação).
- Complementar ou corrigir dados do simulador com bases do mundo real.
- Scraping, engenharia reversa de autenticação, captura de cookies ou qualquer forma de contornar termos de uso.
- Nesta etapa: qualquer código de aplicação.

## 4. Princípios fundamentais

1. Fonte de verdade operacional: MSFS 2020 (ADR-0001).
2. Cartas externas opcionais e isoladas (ADR-0002).
3. Motor determinístico valida; IA interpreta e formula (ADR-0003).
4. Controladores separados e handoff por frequência (ADR-0004).
5. Arquitetura modular, contratos explícitos, sem dependências circulares.
6. Honestidade técnica: fontes, datas, distinção entre documentado, comprovado, possível, experimental, indisponível e dependente de assinatura; MSFS 2024 ≠ MSFS 2020.
7. Implementação pragmática (Ponytail `full`) sem redução do produto (ADR-0006).

## 5. Índice da documentação

Lista de referência do master prompt (seção 20); pode ser ampliada. Os arquivos serão criados quando houver conteúdo real — não existem arquivos vazios de espera.

| Nº | Documento | Conteúdo | Local previsto | Estado |
|---|---|---|---|---|
| 00 | `00_MASTER_PROJECT.md` | Visão, escopo, decisões fundamentais, índice | `docs/` | Inicial |
| 01 | `01_PRODUCT_REQUIREMENTS.md` | Requisitos funcionais e não funcionais | `docs/architecture/` | v1 (577 requisitos extraídos) |
| 02 | `02_SYSTEM_ARCHITECTURE.md` | Arquitetura e componentes | `docs/architecture/` | v1 (contratos comuns) |
| 03 | `03_SIMCONNECT_INTEGRATION.md` | SimVars, eventos, Facilities, funções | `docs/architecture/` | Não iniciado |
| 04 | `04_SIMULATOR_DATA_EXTRACTION.md` | Inventário, extração e atualização dos dados do simulador | `docs/architecture/` | Não iniciado |
| 05 | `05_ATC_ENGINE.md` | Controladores e máquinas de estados | `docs/architecture/` | Não iniciado |
| 06 | `06_RADIO_AND_FREQUENCY_ROUTING.md` | Frequências, estações, handoffs | `docs/architecture/` | Não iniciado |
| 07 | `07_AIRPORT_AND_TAXIWAY_ENGINE.md` | Instalações, grafo e rotas de táxi | `docs/architecture/` | Não iniciado |
| 08 | `08_AI_AGENT_ARCHITECTURE.md` | ATC AI e PM AI | `docs/architecture/` | Não iniciado |
| 09 | `09_AI_PROVIDER_INTEGRATION.md` | Assinaturas, APIs, CLI, modelos locais | `docs/architecture/` | Não iniciado |
| 10 | `10_STT_TTS_AND_AUDIO.md` | Voz e efeitos de rádio | `docs/architecture/` | Não iniciado |
| 11 | `11_OPTIONAL_CHARTS.md` | Cartas externas opcionais | `docs/architecture/` | Não iniciado |
| 12 | `12_TRAFFIC_SYSTEM.md` | Tráfego nativo e injeção | `docs/architecture/` | Não iniciado |
| 13 | `13_DATABASE_AND_DATA_MODELS.md` | Banco, modelos e persistência | `docs/architecture/` | Não iniciado |
| 14 | `14_UI_UX.md` | Interface | `docs/architecture/` | Não iniciado |
| 15 | `15_SECURITY_AND_RELIABILITY.md` | Segurança, confiabilidade, anti-alucinação | `docs/architecture/` | Não iniciado |
| 16 | `16_TESTING_STRATEGY.md` | Estratégia de testes | `docs/testing/` | Não iniciado |
| 17 | `17_IMPLEMENTATION_ROADMAP.md` | Fases, gates e dependências | `docs/implementation/` | Não iniciado |
| 18 | `18_MULTI_AGENT_WORKPLAN.md` | Orquestração e prompts de delegação | `docs/implementation/` | Parcial (Fase 0; falta a seção 7) |
| 19 | Decisões arquiteturais | ADRs | `docs/ARCHITECTURAL_DECISIONS.md` | ADR-0001 a 0019 |
| 20 | Riscos e questões em aberto | Riscos, incertezas | `docs/RISKS_AND_OPEN_QUESTIONS.md` | Inicial |
| — | Rastreabilidade | IDs e matriz | `docs/REQUIREMENTS_TRACEABILITY.md` | Matriz preenchida (577 IDs) |
| — | Relatórios de pesquisa por frente | Fontes, evidências, datas | `docs/research/` | Concluídos (R01–R11) |

Os documentos 19 e 20 da lista do master prompt são os arquivos de governança já existentes em `docs/` (nomes fixados pelo pre-flight); não haverá duplicatas numeradas.

## 6. Fases

Sequência de referência do master prompt (seção 19.4). A sequência final e os gates de cada fase serão definidos em `17_IMPLEMENTATION_ROADMAP.md`.

| Fase | Nome | Resumo |
|---|---|---|
| 0 | Descoberta, arquitetura e especificação | Pesquisa, requisitos, arquitetura, decisões, contratos, plano multiagente |
| 1 | Integração básica | SimConnect, dados da aeronave, aeroporto, frequências, interface básica |
| 2 | Extração dos dados do simulador | Inventário de pacotes, extração, banco local, diagnóstico de addons |
| 3 | ATC básico | Ground e Tower, STT/TTS, reconhecimento de frequência, fraseologia |
| 4 | Táxi inteligente | Grafo e geração de rotas |
| 5 | Ciclo completo de voo | Todos os controladores e handoffs |
| 6 | Banco operacional completo e cartas opcionais | Ampliação da cobertura; avaliação do visualizador de cartas |
| 7 | PM AI | Copiloto, checklists, comunicação por voz |
| 8 | Tráfego | Tráfego nativo e injeção opcional |
| 9 | Refinamento | Otimização, vozes, filtros de rádio, diagnósticos, testes |

## 7. Frentes de pesquisa da Fase 0

Sugeridas pelo master prompt (seção 19.2); a divisão final e os prompts de delegação ficarão em `18_MULTI_AGENT_WORKPLAN.md`.

1. SimConnect e SDK
2. Extração de conteúdo do simulador
3. Aeroportos e táxi
4. Arquitetura ATC
5. IA e provedores
6. Áudio (STT, TTS, PTT, VAD, efeitos)
7. Tráfego
8. Windows/UI
9. Dados e persistência
10. Testes e confiabilidade

## 8. Próximos passos da Fase 0

1. Extrair os requisitos do master prompt, um a um, para `REQUIREMENTS_TRACEABILITY.md`.
2. Fixar premissas e contratos comuns que todas as frentes devem respeitar (ADRs 0001–0004, nomenclatura, formato dos relatórios de pesquisa).
3. Escrever `18_MULTI_AGENT_WORKPLAN.md` com um prompt de delegação por frente, no formato da seção 19.3 do master prompt.
4. Executar as frentes de pesquisa (em paralelo quando independentes), com relatórios em `docs/research/`.
5. Revisar criticamente, resolver contradições, registrar ADRs e consolidar os documentos 01–18.
