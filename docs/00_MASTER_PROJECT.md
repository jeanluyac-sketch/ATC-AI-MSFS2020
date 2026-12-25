# 00 — Documento mestre do projeto

**Estado: v1 (fim da Fase 0, 2026-12-10).** Contém visão, escopo, princípios, o índice da documentação e o mapa de respostas às perguntas da seção 23 do master prompt. A especificação está completa nos documentos 01–20; decisões técnicas em `ARCHITECTURAL_DECISIONS.md` (ADR-0001 a 0019), algumas aguardando o proprietário. Em caso de divergência entre este resumo e o master prompt, vale o master prompt.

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
8. Uso pessoal do proprietário, só simulação (NFR-001; doc 15 §1.1); sem copiar nada de produtos de referência como SayIntentions.ai e BeyondATC, que servem só de referência funcional (NFR-002; R04 §2 Q11); o produto funciona sem assinatura de nenhum deles (FR-014).

## 5. Índice da documentação

Lista de referência do master prompt (seção 20); pode ser ampliada. Os arquivos serão criados quando houver conteúdo real — não existem arquivos vazios de espera.

| Nº | Documento | Conteúdo | Local previsto | Estado |
|---|---|---|---|---|
| 00 | `00_MASTER_PROJECT.md` | Visão, escopo, decisões fundamentais, índice | `docs/` | v1 |
| 01 | `01_PRODUCT_REQUIREMENTS.md` | Requisitos funcionais e não funcionais | `docs/architecture/` | v1 (577 requisitos extraídos) |
| 02 | `02_SYSTEM_ARCHITECTURE.md` | Arquitetura e componentes | `docs/architecture/` | v1 (contratos comuns) |
| 03 | `03_SIMCONNECT_INTEGRATION.md` | SimVars, eventos, Facilities, funções | `docs/architecture/` | v1 |
| 04 | `04_SIMULATOR_DATA_EXTRACTION.md` | Inventário, extração e atualização dos dados do simulador | `docs/architecture/` | v1 |
| 05 | `05_ATC_ENGINE.md` | Controladores e máquinas de estados | `docs/architecture/` | v1 |
| 06 | `06_RADIO_AND_FREQUENCY_ROUTING.md` | Frequências, estações, handoffs | `docs/architecture/` | v1 |
| 07 | `07_AIRPORT_AND_TAXIWAY_ENGINE.md` | Instalações, grafo e rotas de táxi | `docs/architecture/` | v1 |
| 08 | `08_AI_AGENT_ARCHITECTURE.md` | ATC AI e PM AI | `docs/architecture/` | v1 |
| 09 | `09_AI_PROVIDER_INTEGRATION.md` | Assinaturas, APIs, CLI, modelos locais | `docs/architecture/` | v1 |
| 10 | `10_STT_TTS_AND_AUDIO.md` | Voz e efeitos de rádio | `docs/architecture/` | v1 |
| 11 | `11_OPTIONAL_CHARTS.md` | Cartas externas opcionais | `docs/architecture/` | v1 |
| 12 | `12_TRAFFIC_SYSTEM.md` | Tráfego nativo e injeção | `docs/architecture/` | v1 |
| 13 | `13_DATABASE_AND_DATA_MODELS.md` | Banco, modelos e persistência | `docs/architecture/` | v1 |
| 14 | `14_UI_UX.md` | Interface | `docs/architecture/` | v1 |
| 15 | `15_SECURITY_AND_RELIABILITY.md` | Segurança, confiabilidade, anti-alucinação | `docs/architecture/` | v1 |
| 16 | `16_TESTING_STRATEGY.md` | Estratégia de testes | `docs/testing/` | v1 |
| 17 | `17_IMPLEMENTATION_ROADMAP.md` | Fases, gates e dependências | `docs/implementation/` | v1 |
| 18 | `18_MULTI_AGENT_WORKPLAN.md` | Orquestração e prompts de delegação | `docs/implementation/` | v1 |
| — | `19_RUST_IMPLEMENTATION_BLUEPRINT.md` | Planta do código da v0.1 | `docs/implementation/` | v0.1 |
| — | `20_V02_BLUEPRINT.md` | Planta da v0.2, sem o simulador | `docs/implementation/` | v0.2 |
| 19 | Decisões arquiteturais | ADRs | `docs/ARCHITECTURAL_DECISIONS.md` | ADR-0001 a 0024 |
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

> **Depois da Fase 0 (2026-12-25):** os PRs #1 e #2 foram integrados e a v0.1 foi programada em Rust. O estado atual está em `docs/STATUS.md`. Nas seções 8 e 9 abaixo, as respostas 2, 3, 4, 8, 17 e 18 foram substituídas pelos ADR-0020 a 0024.

## 8. Situação da Fase 0 (2026-12-10)

Concluída em documentação: requisitos (577 IDs), onze relatórios de pesquisa revisados, ADR-0007 a ADR-0019, documentos 02–18. Pendentes antes da Fase 1: revisão e merge pelo proprietário; decisões do proprietário listadas em `docs/STATUS.md`; publicação (a conta da executora ainda não tem permissão Write). A Fase 1 começa pelo teste de viabilidade no simulador real (`17_IMPLEMENTATION_ROADMAP.md`).

## 9. Respostas às perguntas da seção 23 do master prompt

| # | Pergunta | Onde está a resposta |
|---|---|---|
| 1 | Como construir o aplicativo? | 02 (arquitetura), 17 (fases), 18 §7 (pacotes) |
| 2 | Qual linguagem de programação? | ADR-0014: C# em .NET 10 LTS, x64 |
| 3 | Qual framework? | ADR-0014: WPF com MVVM e `Microsoft.Extensions.Hosting`; 14 |
| 4 | Como conectar ao MSFS 2020? | 03; ADR-0014 (cliente escolhido por teste na Fase 1) |
| 5 | Como ler os dados da aeronave? | 03 §3.5 a §3.9 |
| 6 | Como identificar frequências e controladores pelos dados do simulador? | 06 §3.3 a §3.5; 05 §4 |
| 7 | Como extrair os dados dos aeroportos e cenários instalados? | 04; ADR-0007 |
| 8 | Como manter um banco fiel ao simulador? | 04 §3; 13; ADR-0018 |
| 9 | Como calcular rotas de táxi só com as taxiways do cenário? | 07 §3.3 a §3.6 |
| 10 | Como estruturar o ATC? | 05 §3 a §7; ADR-0003, 0004, 0013 |
| 11 | Como fazer o handoff entre controladores? | 05 §5; 06 §3.6 |
| 12 | Como implementar fraseologia realista? | 05 §11; ADR-0009; ADR-0011 (proposta) |
| 13 | Como integrar os dois agentes de IA? | 08 §3.1, §3.8, §3.9 |
| 14 | Como usar a assinatura Claude Pro, se houver forma oficial e permitida? | 09 §3.1, §3.3; ADR-0008 (proposta: hoje a permissão não está escrita; adaptador experimental desligado) |
| 15 | Como usar APIs convencionais? | 09 §3.3, §3.4 |
| 16 | Como usar modelos locais? | 09 §3.7 |
| 17 | Como implementar STT? | 10 §3.1 a §3.4; ADR-0016 |
| 18 | Como implementar TTS? | 10 §3.5; ADR-0016 |
| 19 | Como criar os efeitos de rádio? | 10 §3.6 |
| 20 | Como oferecer cartas externas como recurso opcional e separado? | 11; ADR-0017 |
| 21 | Como ler o tráfego do simulador? | 12 §2.1 |
| 22 | Como injetar tráfego externo? | 12 §3.2 a §3.5; ADR-0019 |
| 23 | Como construir a interface? | 14 |
| 24 | Como garantir que a IA não invente instruções ou dados? | 15 §3.3; 08 §3.5; ADR-0009 |
| 25 | Como testar o programa? | 16 |
| 26 | Como implementar cada funcionalidade progressivamente? | 17 |
| 27 | Como dividir o trabalho entre Opus 5.5 e Sonnet 5.5? | 18 §7 |
| 28 | Quais arquivos e módulos o projeto deve ter? | 02 §2 (catálogo), 16 §9 (pastas de teste), 18 §7.3 |
| 29 | Quais os critérios objetivos para considerar cada etapa concluída? | 17 (gates), seção 5 de cada documento, 16 §7 |
| 30 | Como revisar, integrar e manter os resultados dos agentes consistentes? | 18 §6, §6A, §7.4 |
