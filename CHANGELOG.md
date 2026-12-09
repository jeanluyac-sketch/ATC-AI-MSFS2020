# Changelog

Mudanças relevantes do projeto, da mais recente para a mais antiga. Datas em AAAA-MM-DD.

## [Não lançado]

### Adicionado — 2026-12-07 a 2026-12-09 — Fase 0 (documentação)

- Plano multiagente da Fase 0 (`docs/implementation/18_MULTI_AGENT_WORKPLAN.md`), com premissas comuns, formato de relatório, pacotes de pesquisa R01–R11 e pacotes de consolidação C1–C7.
- Relatórios de pesquisa R01–R11 em `docs/research/`.
- Catálogo de 577 requisitos (`docs/architecture/01_PRODUCT_REQUIREMENTS.md`) e matriz de rastreabilidade.
- Arquitetura do sistema v1 (`docs/architecture/02_SYSTEM_ARCHITECTURE.md`).
- ADR-0007 a ADR-0019; riscos R-09 e R-10; perguntas Q-13 a Q-15.

### Alterado — 2026-12-07

- Branches de trabalho reaplicadas sobre o primeiro commit de `main` criado pelo proprietário (`89de267`); o commit base local, nunca publicado, foi descartado.

### Adicionado — 2026-11-16 — bootstrap do repositório

- Estrutura inicial de diretórios (`prompts/`, `docs/`, `src/`, `tests/`, `tools/`, `local-data/`).
- Arquivos de governança: `README.md`, `CLAUDE.md`, `.gitignore`, `.gitattributes`, `LICENSE-STATUS.md`, `THIRD_PARTY_NOTICES.md`.
- Documentos de continuidade: `docs/STATUS.md`, `docs/HANDOFF.md`, `docs/PROJECT_IDENTITY.md`, `docs/ARCHITECTURAL_DECISIONS.md`, `docs/RISKS_AND_OPEN_QUESTIONS.md`, `docs/REQUIREMENTS_TRACEABILITY.md`, `docs/00_MASTER_PROJECT.md`.
- Cópias integrais do master prompt e do pre-flight em `prompts/`.
- `AGENTS.md`: adaptador oficial da skill Ponytail (cópia literal, commit `96608e0`).
