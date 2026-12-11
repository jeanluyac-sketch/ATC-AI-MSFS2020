# Identidade do projeto no GitHub

Sem tokens, cookies, senhas, códigos 2FA ou dados de sessão. Campos não verificados ficam como **PENDENTE**; não preencher por suposição.

## Repositório

| Campo | Valor | Como foi verificado | Data |
|---|---|---|---|
| Nome | `jeanluyac-sketch/ATC-AI-MSFS2020` | API pública do GitHub (`/repos/...`), sem autenticação | 2026-11-16 |
| URL remota (`origin`) | `https://github.com/jeanluyac-sketch/ATC-AI-MSFS2020` | Definida pelo proprietário; repositório responde nessa URL | 2026-11-16 |
| Proprietário | `jeanluyac-sketch` | API pública | 2026-11-16 |
| Visibilidade | Pública (`"private": false`) | API pública | 2026-11-16 |
| Estado na primeira verificação | Vazio: nenhum commit, nenhuma branch (a branch padrão configurada é `main`, mas ainda não existia) | API pública (`/branches` retornou lista vazia) | 2026-11-16 |
| Estado atual da `main` | Um commit do proprietário, `89de267` ("Initial commit", só `README.md` com o título), criado em 2026-11-16 22:44 UTC pela interface do GitHub. Sem issues e sem PRs | `gh api .../commits`, `/git/trees/main`, `/issues`, `/pulls` | 2026-12-07 |
| Licença | Nenhuma (ver `LICENSE-STATUS.md`) | API pública | 2026-11-16 |

## Executora (conta que publica)

| Campo | Valor | Observação |
|---|---|---|
| Login GitHub da executora | `Rebeca-Franklin` | `gh api user --jq .login`, em 2026-11-16 |
| Distinta da conta proprietária | Sim | O login é diferente de `jeanluyac-sketch` |
| Convite de colaboradora aceito | **Sim**, papel Write, enviado por `jeanluyac-sketch` | Convite visto em 2026-12-11 (UTC) e aceito pela própria conta por `gh api -X PATCH user/repository_invitations/<id>`, a pedido da usuária |
| Permissão no repositório (esperado: Write) | **Write** (`push: true`, `triage: true`, `admin: false`) | `gh api repos/jeanluyac-sketch/ATC-AI-MSFS2020 --jq .permissions`, depois do aceite. Antes: somente leitura em 2026-11-16, 2026-12-07, 2026-12-09 e 2026-12-10 |
| Capacidade real de escrita (criar branch/push) | **Comprovada** | Push de `setup/repository-bootstrap` e `phase-0/discovery` e abertura dos PRs #1 e #2, conferidos na API do GitHub |
| Método de autenticação | `gh` CLI 2.104.0, OAuth pelo navegador (fluxo de dispositivo), protocolo HTTPS; credencial guardada no cofre do sistema, fora do projeto | `gh auth status`, em 2026-11-16 |
| Autor dos commits | Nome `Rebeca-Franklin`; e-mail `noreply` do GitHub (`<ID>+<login>@users.noreply.github.com`) | Configuração local do repositório (`git config user.name` / `user.email`) |

### O que o proprietário precisa fazer

Em `https://github.com/jeanluyac-sketch/ATC-AI-MSFS2020/settings/access`: **Add people** → `Rebeca-Franklin` → permissão **Write**. A executora aceita o convite na própria conta (por e-mail ou em `https://github.com/jeanluyac-sketch/ATC-AI-MSFS2020/invitations`). Depois, repetir a verificação abaixo: `permissions.push` deve passar a `true`.

## Como concluir a verificação

Com Git e GitHub CLI instalados e a executora autenticada na **própria** conta (`gh auth login`, fluxo OAuth pelo navegador):

```
gh auth status
gh api user --jq .login
gh api repos/jeanluyac-sketch/ATC-AI-MSFS2020 --jq "{private: .private, permissions: .permissions}"
git remote -v
```

O login retornado deve ser o da executora, diferente de `jeanluyac-sketch`, e `permissions.push` deve ser `true`. Atualize as tabelas acima com o login, o tipo de permissão, o método e a data. Se `push` for `false`: pare e peça ao proprietário que adicione o login da executora em Settings → Collaborators com permissão Write; a executora aceita o convite na própria conta.
