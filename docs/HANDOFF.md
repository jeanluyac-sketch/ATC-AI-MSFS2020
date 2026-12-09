# HANDOFF — como continuar este projeto

Escrito para uma sessão ou conta Claude que **não tem acesso** a nenhuma conversa anterior. Última atualização: 2026-11-16.

## Contexto essencial

- Produto: ATC virtual com IA e copiloto para o Microsoft Flight Simulator 2020 (aplicativo Windows, SimConnect, voz). Resumo em `docs/00_MASTER_PROJECT.md`; especificação integral em `prompts/MASTER_PROMPT_ATC_MSFS2020_REVISADO.md`.
- Papel atual do agente principal: arquiteto-chefe e orquestrador. A etapa em curso é de **documentação e pesquisa**, não de programação.
- Repositório único e público: `https://github.com/jeanluyac-sketch/ATC-AI-MSFS2020`, do proprietário `jeanluyac-sketch`. Quem publica é a **executora**, com a própria conta GitHub, como colaboradora com permissão Write. O proprietário não faz login no computador dela e ninguém compartilha senhas ou tokens.
- Dois ambientes possíveis: Claude Code Cloud (bom para pesquisa, documentação e código testável com mocks; **não** acessa o MSFS) e Claude Code local no computador com o simulador (necessário para SimConnect real, extração dos cenários, áudio e cockpit).

## Leitura obrigatória antes de começar

1. `CLAUDE.md`
2. `README.md`
3. `docs/STATUS.md`
4. Este arquivo
5. `docs/00_MASTER_PROJECT.md`
6. `prompts/MASTER_PROMPT_ATC_MSFS2020_REVISADO.md` e `prompts/00_PRE_FLIGHT_GITHUB_HANDOFF.md`
7. `docs/ARCHITECTURAL_DECISIONS.md` e `docs/RISKS_AND_OPEN_QUESTIONS.md`

## Estado exato do trabalho

- Os arquivos do bootstrap foram **commitados localmente, mas no momento em que este texto foi escrito ainda não tinham sido publicados**. Se você está lendo isto no GitHub, a publicação aconteceu depois: confira `docs/STATUS.md` e o histórico de commits para saber o que mudou.
- Git, GitHub CLI e Node.js foram instalados no computador da executora. Ela está autenticada no `gh` com a própria conta, `Rebeca-Franklin`.
- **Bloqueio:** essa conta só tem permissão de leitura no repositório (`permissions.push = false`) e não há convite pendente. O proprietário precisa conceder Write (passos em `docs/PROJECT_IDENTITY.md`). Nenhum push foi tentado.
- O repositório remoto estava vazio em 2026-11-16; no mesmo dia o proprietário criou a `main` com um commit só de `README.md` (`89de267`). As branches locais foram reaplicadas sobre esse commit em 2026-12-07.
- O proprietário autorizou, em 2026-11-16, o merge imediato do PR de bootstrap pela executora (ADR-0005, "Exceções autorizadas"). A outra exceção autorizada (commit inicial em `main`) não foi usada. Nunca push direto em `main`.
- **Fase 0 (branch local `phase-0/discovery`, atualizado em 2026-12-09):** pesquisa concluída (`docs/research/R01`–`R11`, todos revisados); 577 requisitos extraídos; ADR-0007 a ADR-0019 registrados; arquitetura v1 com contratos comuns (`docs/architecture/02_SYSTEM_ARCHITECTURE.md`). A consolidação dos documentos 03–16 está em curso pelos pacotes C1–C7 (`docs/implementation/18_MULTI_AGENT_WORKPLAN.md` §6A). Confira em `docs/architecture/`, `docs/testing/` e no `git log` quais já foram entregues; o que faltar, refaça com o pacote correspondente como prompt.
- Decisões que aguardam o proprietário: tabela em `docs/STATUS.md`.

## Arquivos criados

| Arquivo | Conteúdo |
|---|---|
| `README.md`, `CLAUDE.md` | Apresentação e instruções permanentes |
| `AGENTS.md`, `THIRD_PARTY_NOTICES.md` | Adaptador oficial da Ponytail (cópia literal) e atribuição/licença |
| `.gitignore`, `.gitattributes` | Proteção de segredos e dados do simulador; finais de linha |
| `CHANGELOG.md`, `LICENSE-STATUS.md` | Histórico; licença ainda indefinida |
| `prompts/*.md` | Master prompt e pre-flight, na íntegra |
| `docs/00_MASTER_PROJECT.md` | Visão, escopo, índice da documentação, fases, próximos passos |
| `docs/STATUS.md`, `docs/HANDOFF.md` | Estado e continuidade |
| `docs/PROJECT_IDENTITY.md` | Identidade do repositório; campos da executora pendentes |
| `docs/ARCHITECTURAL_DECISIONS.md` | ADR-0001 a 0006 e tabela de decisões pendentes |
| `docs/RISKS_AND_OPEN_QUESTIONS.md` | Riscos de processo (R-01 a R-08) e perguntas técnicas (Q-01 a Q-12) |
| `docs/REQUIREMENTS_TRACEABILITY.md` | Esquema de IDs e mapa por seção; matriz vazia |
| `docs/research/`, `docs/architecture/`, `docs/implementation/`, `docs/testing/`, `src/`, `tests/`, `tools/`, `local-data/` | Diretórios vazios (`.gitkeep`) |

## Decisões e justificativas

- **Sem arquivos vazios de espera** para os documentos 01–18: o índice em `00_MASTER_PROJECT.md` lista todos com o estado "não iniciado". Cria-se o arquivo quando houver conteúdo.
- **Documentos 19 e 20 do master prompt** são `docs/ARCHITECTURAL_DECISIONS.md` e `docs/RISKS_AND_OPEN_QUESTIONS.md` (nomes fixados pelo pre-flight); sem duplicatas numeradas.
- **Prompts gravados como recebidos**: chegaram como texto colado, aparentemente sem os marcadores Markdown de título e lista. Não foram reformatados, para não reescrever o texto do proprietário (R-03).
- **`AGENTS.md` na raiz, sem alterações**: é onde o adaptador oficial deve ficar, e mantê-lo literal permite conferir o SHA-256.
- **`.gitignore` ignora `*.pdf` e áudio** por padrão (cartas e gravações de voz); exceção para `tests/fixtures/`.

## Ponytail

- Revisão consultada: commit `96608e078b2d5ea607c5c3b8b5a54d1c1fba6846` de `DietrichGebert/ponytail`; plugin `5.3.3`.
- Como foi carregada: adaptador oficial `AGENTS.md`, copiado literalmente e importado por `CLAUDE.md`.
- Ativa na sessão de bootstrap: **somente como regras de instrução**. O plugin **não** foi instalado e `/ponytail full` **não** foi invocado.
- Limitação do ambiente: a sessão (aplicativo Claude Desktop, aba Code, em pasta sem projeto) não permitia ao agente executar os comandos `/plugin`.
- Decisão do proprietário (2026-11-16): usar o adaptador `AGENTS.md` e seguir as regras do nível `full`. Instalar o plugin é opcional.
- Para instalar, se quiser: a própria usuária digita na caixa de mensagem do Claude Code, um comando por vez, `/plugin marketplace add DietrichGebert/ponytail` e `/plugin install ponytail@ponytail`; depois `/ponytail full`. Consulte antes o `INSTALL.md` atual do repositório oficial, pois o método pode mudar. Registre o resultado em `docs/STATUS.md`.

## Pendências e riscos

Ver `docs/RISKS_AND_OPEN_QUESTIONS.md`. O que bloqueia: R-02 (conta da executora sem permissão Write).

## Próxima tarefa concreta

### A. Se os arquivos ainda não estiverem no GitHub

1. Conferir a permissão: `gh api repos/jeanluyac-sketch/ATC-AI-MSFS2020 --jq .permissions`. Se `push` não for `true`, **parar**: o proprietário ainda precisa conceder Write a `Rebeca-Franklin` (`docs/PROJECT_IDENTITY.md`).
2. Na pasta do projeto (o repositório local já existe; `setup/repository-bootstrap` parte do commit `89de267` da `main` remota):
   ```
   git fetch origin
   git remote -v
   git log --format="%h %an <%ae> %s" origin/main..setup/repository-bootstrap
   git push -u origin setup/repository-bootstrap
   gh pr create --base main --head setup/repository-bootstrap
   gh pr merge --merge
   ```
   Conferir antes que `origin` é exatamente o repositório oficial, que a `main` remota ainda é `89de267` (se mudou, reaplicar a branch sobre ela) e que o autor dos commits usa o e-mail `noreply`. Nunca push direto em `main`.
3. Conferir no GitHub que as branches, os commits e o merge aparecem. Atualizar `docs/STATUS.md` com hashes e link do PR (em nova branch + PR).
4. Criar uma issue por fase (0 a 9), com base na tabela de fases de `docs/00_MASTER_PROJECT.md`.

Se a pasta local não existir mais (sessão nova, outro computador), não há o que recuperar: o repositório remoto só tem o `README.md` do proprietário e o bootstrap precisa ser refeito a partir dos dois prompts.

Depois do bootstrap, publique `phase-0/discovery` em PR próprio para revisão do proprietário (`gh pr create --base main --head phase-0/discovery`); não faça o merge dele sem autorização expressa.

### B. Continuar a Fase 0

1. Terminar os pacotes de consolidação que faltarem (C1–C7, `18_MULTI_AGENT_WORKPLAN.md` §6A). Cada documento entregue é revisado contra 02 e os ADRs antes do commit; pendências apontadas pelo agente viram ADR, emenda ou risco.
2. Escrever `docs/implementation/17_IMPLEMENTATION_ROADMAP.md` (fases, gates, dependências, testes, critérios de avanço — master prompt 19.4) e a seção 7 do plano (pacotes por fase — 19.5).
3. Revisão cruzada: nomes de módulos, eventos, códigos de erro e IDs de requisito coerentes entre os documentos; atualizar o índice de `docs/00_MASTER_PROJECT.md`; conferir as perguntas da seção 23 do master prompt uma a uma.

## Antes de trabalhar (toda sessão)

```
git fetch origin
git status
git log --oneline -15
```

Use a branch indicada em `docs/STATUS.md`, ou crie uma nova a partir de `main` atualizada. Não presuma que arquivos vistos em outra sessão são os mais recentes.

## Ao terminar (toda sessão)

1. Revisar o diff; conferir segredos e dados privados.
2. Commit em branch própria; push; Pull Request para `main`. Nunca push direto nem force push em `main`.
3. Atualizar `docs/STATUS.md` (fase, concluído, pendente, bloqueios, testes, branch, hash, PR) e este arquivo (estado exato, arquivos alterados, decisões, próxima tarefa).
4. Atualizar ADRs, riscos, rastreabilidade e `CHANGELOG.md` quando couber.
5. Conferir no GitHub que o que você diz ter publicado realmente está lá.
