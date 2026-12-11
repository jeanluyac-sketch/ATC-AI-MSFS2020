# STATUS — painel de estado do projeto

Última atualização: 2026-12-07 (sessão de bootstrap; agente principal Claude Fable 5.2 até 2026-11-16, Claude Opus 5.5 desde 2026-12-07).

## Fase atual

**Bootstrap do repositório (pre-flight)** — arquivos preparados e commitados **localmente**; **publicação bloqueada**: a conta da executora ainda não tem permissão Write no repositório. A Fase 0 (descoberta, arquitetura e especificação) ainda não começou além do documento mestre inicial.

## Objetivo da fase

Preparar estrutura, governança, instruções permanentes e mecanismos de handoff no repositório `jeanluyac-sketch/ATC-AI-MSFS2020`, publicar em uma branch e integrar por Pull Request.

## Concluído

- Repositório identificado e conferido: existe, é público e pertence a `jeanluyac-sketch`. Estava vazio em 2026-11-16; no mesmo dia o proprietário criou o primeiro commit de `main` (`89de267`, só `README.md`), o que resolveu R-01.
- Branches locais reaplicadas sobre `89de267` em 2026-12-07; o commit base vazio preparado localmente foi descartado sem nunca ter sido publicado. O `README.md` de uma linha do proprietário é substituído pelo do bootstrap, que mantém o mesmo título.
- Git 2.56.0, GitHub CLI 2.104.0 e Node.js 26.13.1 instalados no computador da executora (winget).
- Executora autenticada no `gh` com a própria conta, `Rebeca-Franklin` (OAuth pelo navegador). Identidade verificada: não é a conta do proprietário.
- Estrutura de diretórios e arquivos de governança e continuidade criados (lista em `docs/HANDOFF.md`).
- Master prompt e pre-flight gravados na íntegra em `prompts/`, exatamente como recebidos, e conferidos: seções 1–24 do master prompt e 1–14 do pre-flight presentes, do título à última frase.
- Regras de proteção de segredos e dados do simulador em `.gitignore`.
- Skill Ponytail: origem oficial verificada; adaptador oficial `AGENTS.md` incluído (ver "Ponytail" abaixo).
- Revisão do conteúdo contra segredos e dados pessoais: nada encontrado.
- Repositório Git local criado, com `origin` apontando para o repositório oficial e autor dos commits com e-mail `noreply`.

## Não concluído

- **Push, Pull Request, merge e issues das fases** — nada foi publicado no GitHub. Depende do bloqueio abaixo.
- Extração de requisitos e pesquisa da Fase 0 — não iniciadas.
- Instalação do plugin Ponytail — não realizada; por decisão do proprietário, vale o adaptador `AGENTS.md`.

## Bloqueios

1. **A conta `Rebeca-Franklin` não tem permissão de escrita** (`permissions.push = false`, verificado com `gh` em 2026-11-16 e de novo em 2026-12-07) e não há convite pendente para ela. O proprietário precisa adicioná-la como colaboradora com permissão Write; a executora aceita o convite. Passos em `docs/PROJECT_IDENTITY.md`. Nenhum push foi tentado.

## Decisões aprovadas

- ADR-0001 a ADR-0006 (definidas pelo proprietário nos documentos de `prompts/`). Ver `docs/ARCHITECTURAL_DECISIONS.md`.
- Autorização de 2026-11-16, em nome do proprietário, recebida no chat da sessão da executora:
  - um único commit inicial em `main` para servir de base ao PR; depois, nenhum push direto em `main` (exceção não usada: o proprietário criou a `main` antes);
  - merge imediato do PR de bootstrap pela executora;
  - manter os arquivos de `prompts/` como foram gravados;
  - seguir com o repositório público e manter o risco R-07 para avaliação na Fase 0;
  - Ponytail pelo adaptador oficial `AGENTS.md` (commit `96608e0`), regras do nível `full`;
  - depois do merge: criar as issues das fases e executar a Fase 0, em branches e Pull Requests.
- A mensagem de autorização chegou cortada no fim ("abrindo branches/"). Interpretação adotada: uma branch e um Pull Request por entregável da Fase 0. Não ficou dito se a executora pode fazer o merge desses PRs; até o proprietário esclarecer, eles ficam abertos para revisão dele.

## Decisões pendentes

Todas as técnicas (linguagem, UI, banco, extração, provedor de IA, STT/TTS, tráfego, sequência de fases) e a licença. Ver a tabela de pendências em `docs/ARCHITECTURAL_DECISIONS.md`.

## Ponytail

| Item | Estado |
|---|---|
| Origem verificada | `https://github.com/DietrichGebert/ponytail`, licença MIT |
| Revisão consultada | commit `96608e078b2d5ea607c5c3b8b5a54d1c1fba6846` (2026-10-29); plugin versão `5.3.3` |
| Plugin instalado | **Não.** A sessão não podia executar os comandos `/plugin` |
| `/ponytail full` ativo | **Não** como comando; as regras equivalentes estão ativas por instrução |
| Método usado | Adaptador oficial *instruction-only*: `AGENTS.md` copiado literalmente para a raiz (SHA-256 em `THIRD_PARTY_NOTICES.md`) e importado por `CLAUDE.md`. Segundo o `SKILL.md` oficial, essas regras correspondem ao nível `full`. Método confirmado pelo proprietário em 2026-11-16 |
| Limitações | Sem comandos `/ponytail-review` e `/ponytail-audit`, sem níveis persistentes, sem hooks |

## Testes executados

Não há código. Verificações feitas: integridade das cópias dos prompts (presença de todas as seções e das frases inicial e final); busca por segredos e dados pessoais; SHA-256 do `AGENTS.md` igual ao do arquivo baixado do commit oficial; identidade e permissões da conta com `gh`.

## Branch e commit

- `main`: igual a `origin/main` (`89de267`, commit do proprietário).
- `setup/repository-bootstrap` (local, sobre `89de267`): commits do bootstrap. **Não publicada.**
- Pull Request: **nenhum ainda**.
- Os hashes serão registrados aqui depois do push, conferidos no GitHub.

## Próxima tarefa recomendada

1. Proprietário concede permissão Write a `Rebeca-Franklin`; a executora aceita o convite; repetir a verificação de `docs/PROJECT_IDENTITY.md`.
2. Publicar: push de `setup/repository-bootstrap`, `gh pr create --base main`, `gh pr merge` (merge pela executora autorizado só para este PR). Nenhum push direto em `main`. Conferir no GitHub e registrar hashes e link do PR aqui.
3. Criar as issues das fases 0 a 9.
4. Fase 0 conforme `docs/00_MASTER_PROJECT.md`, seção 8, com uma branch e um PR por entregável.
