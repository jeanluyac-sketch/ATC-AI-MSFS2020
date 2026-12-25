# Changelog

Mudanças relevantes do projeto, da mais recente para a mais antiga. Datas em AAAA-MM-DD.

## [0.1.0] — ainda não lançada

Primeira versão que funciona: um voo inteiro, de portão a portão, na demonstração. **Nunca testada com o MSFS 2020 real.**

### Adicionado

- Controladores de ATIS, Clearance, Ground, Tower, Departure, Center e Approach, com transferência por frequência, conferência do cotejamento e proteção da pista ocupada.
- Fraseologia OACI e FAA em inglês e DECEA em português; as duas últimas ainda sem conferência com os manuais.
- Mapa do aeroporto, rotas de táxi só com vias existentes nos dados, avisos de desvio e de entrada indevida na pista.
- Copiloto em níveis de 0 a 3 (o 3 funciona como o 2 com o MSFS) e botão PARAR.
- Voz local em inglês e português, num programa separado que fecha sozinho quando não é usado; o reconhecimento em português ainda está em correção; download conferido por SHA-256.
- Botões de falar no teclado ou no joystick, e som de rádio ajustável.
- Janela com fichas, mapa, rádios, frases sugeridas e modo compacto.
- Simulador de demonstração com aeroportos fictícios; `--demo`, `--headless-demo` e `--memory`.
- Ligação com o MSFS 2020 por SimConnect, testada só com uma DLL falsa, e o diagnóstico `--msfs-report`.
- IA opcional (Claude, com a chave do usuário), desligada por padrão e ainda sem chamada real.
- `tools/package.ps1`: gera o zip de distribuição e recusa caminhos pessoais.
- Guia de compilação (`docs/COMPILAR.md`), avisos de terceiros completos e cobertura dos 577 requisitos.

### Alterado

- Plataforma: Rust em vez de C#/.NET (ADR-0020). Voz, gravação de dados e janela redefinidas (ADR-0021, 0022 e 0024). Entrega em fatia vertical (ADR-0023).

## Antes do código

### Adicionado — 2026-12-09 a 2026-12-10 — Fase 0 concluída em documentação

- Documentos técnicos 03 a 16 (`docs/architecture/`, `docs/testing/`), roteiro de implementação 17 e pacotes de implementação das Fases 1–9 (`18_MULTI_AGENT_WORKPLAN.md` §7).
- Documento mestre v1 com índice completo e mapa das 30 perguntas da seção 23 do master prompt.
- Revisão cruzada: cobertura dos 577 requisitos; emendas em 02 (interface de escrita separada, `stateVersion` nulo em eventos de observação, massas em libras, estados de lacuna, navdata de terceiros).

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
