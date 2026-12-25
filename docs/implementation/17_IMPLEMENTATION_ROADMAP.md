# 17 — Roteiro de implementação

## 1. Cabeçalho

- **Estado:** v1 (Fase 0, 2026-12-10), escrito pelo arquiteto-chefe; a cobertura da v0.1 está na seção 4A (2026-12-25).
- **Base:** master prompt §19.4 (fases e gates de referência) e §19.5; documentos 01 a 16; ADR-0001 a ADR-0019; protocolos manuais P1–P9 do doc 16 §7; riscos e perguntas de `docs/RISKS_AND_OPEN_QUESTIONS.md`.
- **Regra geral:** cada fase entrega um **incremento compilável, testável e utilizável**; requisitos de fases futuras ficam neste roteiro, não no código (CLAUDE.md). Uma fase só começa quando o gate da anterior foi cumprido e registrado em `docs/STATUS.md`.

## 2. Mudanças em relação à sequência de referência (justificadas)

| Mudança | Justificativa |
|---|---|
| Fase 1 começa por um **teste de viabilidade no simulador real** (cliente SimConnect em .NET 10, Q-14, Q-15, rádios, ATC nativo) | ADR-0014 e ADR-0007 dependem dele; vários contratos só se fecham com o simulador (docs 03, 06, 07) |
| **Construção e validação do grafo de táxi** passam para a Fase 2 | é processamento de dados do aeroporto e a calibração é gravada pelo pipeline de extração (doc 07 P07-01, doc 13) |
| **Roteador e instrução falável mínimos** entram na Fase 3 | o Ground da Fase 3 precisa dar instrução de táxi com vias reais; sem roteador, só "taxi at your discretion" |
| Fase 4 fica com **monitor de progresso, desvios e progressive taxi** | depende de amostragem real a 4 Hz e de calibração validada no simulador |
| Parada de emergência e camada de permissões entram **na Fase 1** (mínimas) | a camada é o único caminho de escrita (02 §3); nenhuma escrita deve existir antes dela |

A numeração e o conteúdo principal das fases do master prompt foram mantidos.

## 3. Visão geral

| Fase | Nome | Entrega principal | Protocolo M | Modelo do agente líder |
|---|---|---|---|---|
| 0 | Descoberta, arquitetura e especificação | documentos 00–20 | — | (concluída nesta etapa) |
| 1 | Integração básica | esqueleto da solução, conexão SimConnect, estado da aeronave, rádios, UI compacta, CI | P1 | Opus 5.5 |
| 2 | Extração dos dados do simulador | extrator, `sim_ops.db`, diagnóstico de pacotes, grafo validado | P2 | Opus 5.5 |
| 3 | ATC básico | Ground e Tower com voz, resolvedor de estação, validador, provedor de IA, roteador mínimo | P3 | Opus 5.5 |
| 4 | Táxi inteligente | monitor de progresso, desvios, progressive taxi, pista em uso | P4 | Sonnet 5.5 (revisão Opus) |
| 5 | Ciclo completo de voo | Clearance, Departure, Center, Approach; handoffs; situações excepcionais | P5 | Opus 5.5 |
| 6 | Banco operacional completo e cartas opcionais | procedimentos e navegação completos; links de cartas | P6 | Sonnet 5.5 |
| 7 | PM AI | copiloto, autonomia, checklists, ações pelo Action Permission Layer | P7 | Opus 5.5 |
| 8 | Tráfego | leitura nativa; injeção opcional | P8 | Sonnet 5.5 (revisão Opus) |
| 9 | Refinamento | desempenho, vozes, filtros, diagnósticos, soak | P9 | Opus 5.5 |

## 4. Fases

Formato por fase (master prompt §19.4): objetivos, pré-requisitos, módulos, frentes/agentes, dependências, critérios de aceitação, testes, entregáveis, riscos, gate.

### Fase 1 — Integração básica

- **Objetivos.** (1) Teste de viabilidade: os três clientes SimConnect em .NET 10 x64 (DLL gerenciada oficial, cliente nativo por P/Invoke com `hEventHandle`, SimConnect.NET), escolha por critérios (estabilidade em 30 min, CPU, reconexão) e emenda ao ADR-0014; respostas iniciais a Q-14 e Q-15; leitura de rádios (8,33 kHz, transmissor); ATC nativo. (2) Esqueleto: solução C#/.NET 10, assembly `Contracts`, Composition Root, barramento de eventos, Flight State e Flight Session Manager mínimos, Logging and Diagnostics, Configuration Manager com `ICredentialStore`. (3) SimConnect Bridge, Aircraft State Monitor, Radio Frequency Manager (estado de domínio dos rádios), Action Permission Layer e parada de emergência mínimos. (4) UI WPF: modo compacto e tela Voo/Comunicações. (5) CI `ci-pr`.
- **Pré-requisitos.** Fase 0 aprovada pelo proprietário (PR); decisões do proprietário sobre ADR-0008 e R-09 **não** bloqueiam a Fase 1.
- **Módulos.** 1, 2, 3 (parte), 23, 24 (mínimo), 25 (mínimo), 26, 27 do catálogo de 02 §2.
- **Dependências.** SDK do MSFS 2020 instalado **localmente** (nunca no repositório; R-09); sessão local com o simulador (R-08).
- **Aceitação.** Docs 03 §5 e 06 §5 (itens de estado do rádio); `AircraftState` e `RadioState` corretos contra o cockpit em 3 aeronaves; reconexão automática; UI mostra conexão, aeronave, aeroporto (pelo SimVar do simulador), COM ativo/espera; teste de dependências verde.
- **Testes.** U/I com ponte falsa; contrato da ponte contra a falsa e o simulador; P1.
- **Entregáveis.** Código das camadas acima; emenda ao ADR-0014; resultados do P1 (resumo) em `docs/testing/`; Q-14/Q-15 atualizadas.
- **Riscos.** DLL gerenciada incompatível com .NET 10; ATC nativo interferindo; aeronaves de terceiros.
- **Gate.** P1 completo; cliente SimConnect escolhido; CI verde.

### Fase 2 — Extração dos dados do simulador

- **Objetivos.** Simulator Content Extractor (inventário frio + extração quente, ADR-0007), Simulator Database Manager com os quatro arquivos (ADR-0018), impressão digital e banco desatualizado, diagnóstico e confirmação de proveniência, tela Dados do simulador; construção do grafo de táxi, calibração e relatório de qualidade gravados pelo pipeline (doc 07 §3.2–3.4).
- **Pré-requisitos.** Fase 1; respostas de Q-14 (lista mundial) e Q-15 (índices e eixos).
- **Módulos.** 15 (parte), 16 (grafo e validador), 17, 18, 25 (tela de dados).
- **Aceitação.** Docs 04 §5, 13 §5 e 07 §5 (modelo, grafo, hold short, validador); tempo de extração medido; banco nunca contém origem externa.
- **Testes.** U/I com pacotes falsos e respostas de Facilities roteirizadas; P2.
- **Riscos.** Lista mundial truncada; Facilities não refletir addon; tempo de extração alto.
- **Gate.** P2 completo; extração reproduzível; Q-14 e Q-15 respondidas.

### Fase 3 — ATC básico (Ground e Tower com voz)

- **Objetivos.** ATC Station Resolver e diretório de estações (doc 06); ATC Engine com fases da superfície e da zona de aeródromo, Ground e Tower, cotejamento e handoff Ground ↔ Tower (doc 05); Phraseology Renderer nos três perfis (gabaritos FAA e DECEA conferidos com as fontes primárias, V05-04); ATC Agent, Transmission Validator e contingência (doc 08); AI Provider Manager com o provedor decidido pelo proprietário (ADR-0008) e modelo local opcional (doc 09); PTT, STT, TTS e cadeia VHF (doc 10); roteador e instrução falável mínimos (doc 07 §3.5–3.6); ATIS da origem (doc 05 §12).
- **Pré-requisitos.** Fase 2; **decisões do proprietário**: ADR-0008 (provedor), ADR-0011 (regras regionais), R-09 (EULA do SDK).
- **Módulos.** 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 16 (roteador), 25 (comunicações).
- **Aceitação.** Docs 05 §17 (itens de Ground e Tower), 06 §5, 08 §5, 09 §5, 10 §5; latência medida (Q-07); nenhuma entidade transmitida fora do conjunto permitido em todo o corpus.
- **Testes.** U/I/S completos para os módulos novos; avaliações de IA gravadas; P3.
- **Riscos.** Latência; qualidade do STT em pt-BR; custo; termos do provedor.
- **Gate.** P3 completo; latência p95 registrada; validador com 100% de bloqueio no corpus adversarial.

### Fase 4 — Táxi inteligente

- **Objetivos.** Monitor de progresso (hold short por interseção, desvio, parada, incursão, relocalização), progressive taxi, pista em uso, estacionamento e pushback derivados (doc 07 §3.7–3.10); correções de táxi do Ground (doc 05 §6.2).
- **Pré-requisitos.** Fase 3; taxa de 4 Hz confirmada (V-12 do doc 07).
- **Aceitação.** Doc 07 §5 (monitor, progressive, pista em uso); P4.
- **Riscos.** Falsos positivos; calibração errada em addons.
- **Gate.** P4 completo; limiares calibrados e registrados.

### Fase 5 — Ciclo completo de voo

- **Objetivos.** Clearance, Departure, Center (só com frequência CENTER nos dados), Approach e sub-posições; zonas lógicas do aplicativo (ADR-0010); delegações; temporizadores T1–T3; todas as 13 situações excepcionais (doc 05 §14); sessão e retomada.
- **Pré-requisitos.** Fase 4; decisão do proprietário sobre ADR-0010 item 4 (frequências de Center do usuário).
- **Aceitação.** Doc 05 §17 completo; P5 com voo completo e handoffs manuais.
- **Riscos.** Center esparso (silêncio em rota); dessincronização.
- **Gate.** P5 completo, incluindo soak de 2 h.

### Fase 6 — Banco operacional completo e cartas opcionais

- **Objetivos.** Procedimentos (SID, STAR, aproximações), auxílios e pontos de navegação completos no banco e no motor (ADR-0015); recurso de cartas só com links, desligado por padrão (ADR-0017, doc 11).
- **Aceitação.** Docs 11 §5 e 13 §5; P6 (hash do banco antes/depois das cartas).
- **Gate.** P6 completo.

### Fase 7 — PM AI

- **Objetivos.** PM Agent com níveis de autonomia 0–2 (nível 3 só se viável), checklists, briefing, comunicação com o ATC na frequência sintonizada, ações pelo Action Permission Layer com confirmação; parada de emergência completa (docs 08 §3.7–3.9, 15 §3.1–3.2).
- **Aceitação.** Docs 08 §5 (PM) e 15 §5; P7 (latência da parada).
- **Riscos.** Eventos de cockpit que não funcionam em aeronaves de terceiros.
- **Gate.** P7 completo; zero escritas sem decisão registrada.

### Fase 8 — Tráfego

- **Objetivos.** Traffic Monitor (nativo), External Traffic Provider (adsb.fi padrão), AI Traffic Injector opcional, deduplicação, limites e limpeza (doc 12); uso pelo ATC (pista ocupada, informação de tráfego, sequenciamento).
- **Pré-requisitos.** Fase 5; decisão do proprietário sobre a opção paga (ADR-0019 item 5) se quiser usá-la.
- **Aceitação.** Doc 12 §5; P8.
- **Gate.** P8 completo; impacto no simulador medido.

### Fase 9 — Refinamento

- **Objetivos.** Desempenho (A/B no simulador), vozes e filtros, diagnósticos, empacotamento e instalação, soak, documentação de uso; fechar os limiares "a definir".
- **Aceitação.** Doc 16 §5.8 com limiares fixados; P9.
- **Gate.** P9 completo; versão 1 utilizável pelo proprietário.

## 4A. O que a v0.1 já cobre (2026-12-25)

A v0.1 atravessa as Fases 1 a 7 no mínimo para um voo completo (ADR-0023). **Nenhum gate foi cumprido**: todos os protocolos P1 a P9 pedem o simulador real. Onde a seção 4 fala em C#/.NET, WPF, SQLite, Whisper ou Piper, valem os ADR-0020 a 0024. O detalhe por requisito está em [`../REQUIREMENTS_TRACEABILITY.md`](../REQUIREMENTS_TRACEABILITY.md).

| Fase | Já existe na v0.1 | Fica para depois |
|---|---|---|
| 1 Integração básica | ligação SimConnect, leitura do avião e dos rádios, reconexão, permissões, PARAR, janela, diagnóstico `--msfs-report` | **teste no simulador real (P1)**; TAS, trem, flaps e atitude; CI |
| 2 Extração | leitura de cada aeroporto sob demanda, calibração, grafo de táxi, relatório de qualidade, gravação em JSON | base mundial, pacotes e addons, aviso de dados desatualizados, tela de dados; reavaliar SQLite; Q-14 e Q-15 |
| 3 ATC básico | Ground, Tower, ATIS, resolução de estação, cotejamento, três fraseologias, validador, voz local, efeitos de rádio, IA opcional | conferir FAA e DECEA; voz humana; chamada real à IA; medir a demora |
| 4 Táxi inteligente | rota, monitor, desvio, entrada indevida, pista em uso, estacionamento e pushback | táxi progressivo passo a passo; largura das vias; limiares calibrados no real |
| 5 Ciclo completo | Clearance, Departure, Center, Approach, transferências, arremetida, emergência, perda de contato | STAR, velocidade e vetores em rota; esperas; sub-posições de Approach; retomar a sessão ao reabrir; voo longo de 2 h |
| 6 Banco completo e cartas | nomes de SID e aproximações dos dados | trajetória dos procedimentos, auxílios e aerovias; cartas |
| 7 Copiloto | níveis 0 a 2, avisos, chamadas, cotejamento, propostas com confirmação | checklists, briefing, configuração do avião, nível 3 |
| 8 Tráfego | leitura do tráfego do simulador; pista ocupada e aviso de tráfego | tráfego externo, injeção, sequenciamento e separação |
| 9 Refinamento | empacotamento em zip; primeira medição da voz | medir o app completo; escolha de vozes; outros provedores de IA; assinatura digital |

**Ordem a partir daqui (ADR-0025):** (1) tudo o que o simulador de demonstração consegue provar, conforme o [doc 20](20_V02_BLUEPRINT.md); (2) protocolo P1 no simulador real, assim que alguém puder abri-lo, usando o gravador do doc 20; (3) correções que ele revelar; (4) as demais fases, com aprovação do proprietário.

## 5. Dependências entre fases

```mermaid
flowchart LR
    F0[0 Especificação] --> F1[1 Integração]
    F1 --> F2[2 Extração e grafo]
    F2 --> F3[3 ATC básico com voz]
    F3 --> F4[4 Táxi inteligente]
    F4 --> F5[5 Ciclo completo]
    F5 --> F6[6 Banco completo e cartas]
    F5 --> F7[7 PM AI]
    F5 --> F8[8 Tráfego]
    F6 --> F9[9 Refinamento]
    F7 --> F9
    F8 --> F9
    D1{{Decisões do proprietário: ADR-0008, ADR-0011, R-09}} --> F3
    D2{{ADR-0010 item 4}} --> F5
```

As Fases 6, 7 e 8 podem correr em paralelo depois da 5, em branches separadas e sem tocar os mesmos arquivos centrais (CLAUDE.md, uso de agentes).

## 6. Fora da versão 1 (roadmap futuro)

Mantidos como requisito, sem implementação na v1: outros idiomas e variantes de fraseologia (ATC-085); painel dentro do simulador (doc 14 P14-01); visualizador de cartas embutido (ADR-0017); ponte JS/WASM para fronteiras de espaço aéreo (ADR-0010 item 3); nível 3 de autonomia do PM se a Fase 7 não mostrar viabilidade; WASM para L:vars e H events (doc 03 §3.9.3); suporte ao MSFS 2024 (fora do escopo: o produto é MSFS 2020).

## 7. Quem decide o quê antes de cada fase

| Antes da fase | Decisão | Dono |
|---|---|---|
| 1 | aprovação da Fase 0 (PR); licença do repositório (R-06) | proprietário |
| 3 | provedor de IA (ADR-0008); regras regionais (ADR-0011); risco do EULA do SDK (R-09) | proprietário |
| 2 | navdata de terceiros no simulador (Q-13) | proprietário |
| 5 | frequências de Center do usuário (ADR-0010 item 4) | proprietário |
| 8 | opção paga de tráfego (ADR-0019 item 5) | proprietário |
| todas | merge dos PRs (ADR-0005) | proprietário |
