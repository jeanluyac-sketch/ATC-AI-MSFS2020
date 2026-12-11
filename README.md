# ATC-AI-MSFS2020

> **Autorização do proprietário** (texto escrito por `jeanluyac-sketch` no commit `a647b50`, mantido literalmente):
>
> REBECA-FRANKLIN pode alterar tudo e tem permissão explicita para realizar tudo

Controlador de tráfego aéreo (ATC) virtual com IA e copiloto (Pilot Monitoring) para o **Microsoft Flight Simulator 2020**: um aplicativo Windows que roda em paralelo ao simulador, conectado via SimConnect, com comunicação por voz (STT/TTS), controladores por estação e frequência, táxi guiado pelo grafo do aeroporto e tráfego opcional.

> **Repositório público.** Não deve conter segredos, credenciais, dados pessoais, logs privados, arquivos locais do simulador, dados extraídos da instalação do MSFS, conteúdo de addons, cartas aeronáuticas protegidas ou qualquer material sem permissão de redistribuição. Tudo o que é commitado deve ser tratado como público e permanente.

> **Licença ainda não definida.** Público não significa open source. Veja [LICENSE-STATUS.md](LICENSE-STATUS.md).

> **Somente simulação.** Ferramenta de entretenimento para o MSFS. Não usar para comunicação, controle de tráfego ou navegação reais.

## Estado atual

Fase de **bootstrap do repositório / início da Fase 0 (descoberta, arquitetura e especificação)**. Ainda **não há código de aplicação**. O estado exato, incluindo o que está pendente, fica em [docs/STATUS.md](docs/STATUS.md).

## Princípios que não mudam

1. Os dados do próprio MSFS 2020 (cenário padrão, pacotes oficiais e addons instalados e ativos) são a **única fonte de verdade operacional**.
2. Dado ausente no simulador não é inventado nem preenchido por fonte externa. Cartas externas são um recurso opcional e separado.
3. Um **motor operacional determinístico** decide o que pode acontecer; a IA interpreta a comunicação e formula a fraseologia, e nunca inventa frequências, taxiways, pistas, procedimentos ou autorizações.
4. Arquitetura modular, com contratos explícitos entre módulos.

## Estrutura

| Caminho | Finalidade |
|---|---|
| `CLAUDE.md` | Instruções permanentes para qualquer agente Claude que trabalhe aqui |
| `AGENTS.md` | Regras da skill Ponytail (cópia literal do adaptador oficial; ver `THIRD_PARTY_NOTICES.md`) |
| `prompts/` | Especificação original do proprietário, na íntegra (master prompt e pre-flight) |
| `docs/00_MASTER_PROJECT.md` | Documento mestre: visão, escopo, índice da documentação e fases |
| `docs/STATUS.md` | Painel de estado do projeto |
| `docs/HANDOFF.md` | Como uma nova sessão/conta continua o trabalho |
| `docs/REQUIREMENTS_TRACEABILITY.md` | Identificadores de requisitos e matriz de rastreabilidade |
| `docs/ARCHITECTURAL_DECISIONS.md` | Registro de decisões (ADR) |
| `docs/RISKS_AND_OPEN_QUESTIONS.md` | Riscos, incertezas e perguntas em aberto |
| `docs/PROJECT_IDENTITY.md` | Identidade do repositório e das contas (sem credenciais) |
| `docs/research/`, `docs/architecture/`, `docs/implementation/`, `docs/testing/` | Documentos das frentes de trabalho (a produzir na Fase 0) |
| `src/`, `tests/`, `tools/` | Código, testes e ferramentas (vazios até a fase de implementação aprovada) |
| `local-data/` | Dados locais da instalação do usuário; ignorado pelo Git |

## Como um novo agente deve começar

1. Sincronize o repositório e confira `git status` e os commits recentes.
2. Leia, nesta ordem: `CLAUDE.md`, este `README.md`, `docs/STATUS.md`, `docs/HANDOFF.md`, `docs/00_MASTER_PROJECT.md`.
3. Leia a especificação em `prompts/MASTER_PROMPT_ATC_MSFS2020_REVISADO.md` e os documentos da tarefa em questão.
4. Trabalhe em uma branch própria; nunca faça push direto para `main`. Abra Pull Request para revisão do proprietário.
5. Ao terminar, atualize `docs/STATUS.md`, `docs/HANDOFF.md`, decisões, riscos e rastreabilidade.
