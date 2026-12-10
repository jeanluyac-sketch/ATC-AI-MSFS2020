# STATUS — painel de estado do projeto

Última atualização: 2026-12-09 (agente principal Claude Fable 5.2 até 2026-11-16; Claude Opus 5.5 desde 2026-12-07).

## Fase atual

**Fase 0 — Descoberta, arquitetura e especificação**, em andamento na branch local `phase-0/discovery`.

- Pesquisa: **concluída** — onze relatórios (`docs/research/R01`–`R11`), todos revisados pelo arquiteto-chefe.
- Requisitos: **extraídos** — 577 IDs em `docs/architecture/01_PRODUCT_REQUIREMENTS.md`, com matriz em `docs/REQUIREMENTS_TRACEABILITY.md` (IDs conferidos: mesmos 577, mesma ordem).
- Decisões: ADR-0007 a ADR-0019 registrados; seis itens aguardam o proprietário (abaixo).
- Arquitetura: `docs/architecture/02_SYSTEM_ARCHITECTURE.md` v1 fixa os contratos comuns.
- Consolidação dos documentos 03–16: **em andamento** (pacotes C1–C7 do plano, `docs/implementation/18_MULTI_AGENT_WORKPLAN.md` §6A).
- Faltam: documentos 03–17, seção 7 do plano (pacotes de implementação das Fases 1–9) e revisão cruzada final.

O bootstrap do repositório está pronto localmente, mas **nada foi publicado**: a conta da executora não tem permissão Write.

## Fila de tarefas (checkpoints)

Uma linha por entregável. Cada um é feito, revisado e commitado antes de o próximo ser considerado concluído. Quem retomar o trabalho (sessão nova ou retomada automática após limite de uso) começa pela primeira linha que não esteja "concluído"; antes de relançar um agente, confere se ele ainda está rodando e se o arquivo já existe.

| # | Entregável | Pacote | Estado |
|---|---|---|---|
| 1 | `docs/architecture/03_SIMCONNECT_INTEGRATION.md` | C3 | concluído (commit 624060e) |
| 2 | `docs/architecture/04_SIMULATOR_DATA_EXTRACTION.md` | C3 | concluído (commit 624060e) |
| 3 | `docs/architecture/05_ATC_ENGINE.md` | C1 | concluído (ver git log) |
| 4 | `docs/architecture/06_RADIO_AND_FREQUENCY_ROUTING.md` | C1 | concluído (ver git log) |
| 5 | `docs/architecture/07_AIRPORT_AND_TAXIWAY_ENGINE.md` | C4 | concluído (ver git log) |
| 6 | `docs/architecture/08_AI_AGENT_ARCHITECTURE.md` | C2 | concluído (ver git log) |
| 7 | `docs/architecture/09_AI_PROVIDER_INTEGRATION.md` | C2 | concluído (ver git log) |
| 8 | `docs/architecture/10_STT_TTS_AND_AUDIO.md` | C5 | concluído (ver git log) |
| 9 | `docs/architecture/11_OPTIONAL_CHARTS.md` | C5 | concluído (ver git log) |
| 10 | `docs/architecture/14_UI_UX.md` | C5 | concluído (ver git log) |
| 11 | `docs/architecture/12_TRAFFIC_SYSTEM.md` | C6 | concluído (ver git log) |
| 12 | `docs/architecture/13_DATABASE_AND_DATA_MODELS.md` | C6 | concluído (ver git log) |
| 13 | `docs/architecture/15_SECURITY_AND_RELIABILITY.md` | C7 | concluído (ver git log) |
| 14 | `docs/testing/16_TESTING_STRATEGY.md` | C7 | concluído (ver git log) |
| 15 | `docs/implementation/17_IMPLEMENTATION_ROADMAP.md` | arquiteto-chefe | concluído (ver git log) |
| 16 | `18_MULTI_AGENT_WORKPLAN.md` §7 (pacotes das Fases 1–9) | arquiteto-chefe | concluído (ver git log) |
| 17 | Revisão cruzada, índice do 00, perguntas da seção 23 | arquiteto-chefe | pendente |
| 18 | Publicação (bootstrap + Fase 0) | — | bloqueado (sem permissão Write) |

Regra para a consolidação (atualizada em 2026-12-10, 12h): agentes em segundo plano travam nesta máquina por falta de progresso do serviço (vigia de 10 min), inclusive agentes novos e ainda durante a leitura — seis travamentos seguidos em 2026-12-09/10. Até que isso mude, **o arquiteto-chefe escreve os documentos na conversa principal**, um por vez, por seções, com commit ao fim de cada documento. Agentes só para tarefas curtas (consultas pontuais a páginas).

## Objetivo da fase

Produzir a especificação completa que permita ao Claude Opus 5.5 implementar o produto por etapas: requisitos rastreáveis, arquitetura, contratos, máquinas de estados, diagramas, decisões, riscos, testes, roadmap e plano multiagente (master prompt, seções 19–24).

## Concluído

- Bootstrap: estrutura, governança, prompts na íntegra, Ponytail (adaptador), `.gitignore` de segredos e dados do simulador.
- Git, GitHub CLI e Node.js instalados; executora autenticada no `gh` como `Rebeca-Franklin` (distinta do proprietário).
- `main` remota criada pelo proprietário (`89de267`); branches locais reaplicadas sobre ela em 2026-12-07 (R-01 resolvido).
- Plano multiagente da Fase 0 com premissas comuns, formato de relatório e um pacote por frente.
- Relatórios R01–R11 revisados; frases decisivas reconferidas pelo arquiteto-chefe nas fontes originais em 2026-12-07: EULA do SDK do MSFS, cláusula 1.7 (R-09); termos da Anthropic usados no ADR-0008.
- Requisitos e matriz de rastreabilidade.
- Arquitetura v1 com catálogo de 27 módulos e documentos donos, camadas, envelope de eventos, Flight State, armazenamentos e prefixos de erro.

## Não concluído

- Documentos 03–17 (pacotes C1–C7 e roadmap).
- Pacotes de trabalho de implementação das Fases 1–9 (`18_MULTI_AGENT_WORKPLAN.md` §7).
- Push, Pull Requests, merge do bootstrap e issues das fases (bloqueado).
- Plugin Ponytail: não instalado; vale o adaptador `AGENTS.md` (decisão do proprietário).

## Bloqueios

1. **A conta `Rebeca-Franklin` não tem permissão de escrita** (`permissions.push = false`, verificado com `gh` em 2026-11-16, 2026-12-07 e 2026-12-09) e não há convite pendente. O proprietário precisa adicioná-la como colaboradora com permissão Write; a executora aceita o convite. Passos em `docs/PROJECT_IDENTITY.md`.
2. **Limite de uso da conta Claude.** Em 2026-11-16 e 2026-12-07 o limite de 5 horas interrompeu os agentes no meio do trabalho. Desde então eles rodam em lotes de até quatro. Se a sessão local for perdida antes da publicação, tudo isto se perde (só existe nesta máquina).

## Decisões que aguardam o proprietário

| Item | Onde | Resumo |
|---|---|---|
| Provedor de IA | ADR-0008 | Claude API com chave própria como principal; assinatura Pro só como adaptador experimental desligado até confirmação escrita da Anthropic (contraria a primeira preferência do master prompt) |
| Regras regionais | ADR-0011 | Altitude de transição, separação e SSR como "regra do aplicativo" editável, separada dos dados do simulador |
| Center sem frequência | ADR-0010, item 4 | Aceitar ou não frequências de Center declaradas pelo usuário, isoladas |
| Tráfego pago | ADR-0019, item 5 | ADS-B Exchange (US$ 10/mês) como opção |
| Navdata de terceiros no simulador | Q-13 | Aceitar com rótulo `TERCEIROS_NO_SIMULADOR` ou excluir |
| EULA do SDK, cláusula 1.7 | R-09 | Avaliar o risco da menção a "AI or machine learning" |
| Licença do repositório | R-06 | Inclui a interação com componentes GPL (Piper, navdatareader, WASimCommander) |
| Contrato do jogo MSFS 2020 | R-10 | Ler o texto exibido na instalação |
| PRs da Fase 0 | ADR-0005 | Quem faz o merge (a autorização recebida cobre só o PR de bootstrap) |

## Decisões aprovadas

- ADR-0001 a ADR-0006 (proprietário).
- ADR-0007, 0009, 0012–0019 aprovados pelo arquiteto-chefe na Fase 0 (revogáveis pelo proprietário no PR); vários com "validar no simulador".
- Autorização de 2026-11-16 em nome do proprietário: merge imediato do PR de bootstrap pela executora; prompts mantidos como gravados; repositório público com R-07 registrado; Ponytail pelo adaptador. A exceção de commit inicial em `main` não foi usada.

## Ponytail

| Item | Estado |
|---|---|
| Origem verificada | `https://github.com/DietrichGebert/ponytail`, licença MIT |
| Revisão consultada | commit `96608e078b2d5ea607c5c3b8b5a54d1c1fba6846` (2026-10-29); plugin versão `5.3.3` |
| Plugin instalado | **Não** |
| `/ponytail full` ativo | **Não** como comando; as regras equivalentes estão ativas por instrução (`AGENTS.md`, importado por `CLAUDE.md`) |
| Limitações | Sem `/ponytail-review`, `/ponytail-audit`, níveis persistentes nem hooks |

## Testes executados

Não há código. Verificações: integridade dos prompts; busca por segredos e dados pessoais em todos os arquivos antes de cada commit; SHA-256 do `AGENTS.md`; identidade e permissões com `gh`; igualdade dos 577 IDs entre catálogo e matriz.

## Itens que só o simulador real resolve (Fase 1)

Teste de viabilidade do cliente SimConnect em .NET 10 (ADR-0014); lista mundial de aeroportos e Facilities de addons (Q-14); semântica do grafo de táxi (Q-15); rádios em 8,33 kHz e em aeronaves de terceiros; ATC nativo alterando rádio/transponder; latência ponta a ponta (Q-07); convivência de STT/modelo local com o simulador na GPU; injeção de tráfego.

## Branch e commit

- `main`: igual a `origin/main` (`89de267`, commit do proprietário).
- `setup/repository-bootstrap` (local, sobre `89de267`): bootstrap. **Não publicada.**
- `phase-0/discovery` (local, sobre `setup/repository-bootstrap`): Fase 0. **Não publicada.** Hash: ver `git log -1 phase-0/discovery`.
- Pull Requests: **nenhum**.

## Próxima tarefa recomendada

1. Proprietário concede Write a `Rebeca-Franklin`; publicar `setup/repository-bootstrap` (PR + merge autorizado) e depois `phase-0/discovery` (PR para revisão do proprietário).
2. Concluir os documentos 03–17 e a seção 7 do plano; revisão cruzada.
3. Proprietário decide os itens da tabela acima.
4. Fase 1 começa pelo teste de viabilidade no simulador real (sessão local, não Cloud — R-08).
