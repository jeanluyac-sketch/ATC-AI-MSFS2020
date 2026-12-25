# HANDOFF — como continuar este projeto

Escrito para uma sessão ou conta Claude que **não tem acesso** a nenhuma conversa anterior. Última atualização: 2026-12-25.

## Contexto essencial

- **Produto:** controlador de tráfego aéreo virtual e copiloto para o Microsoft Flight Simulator 2020. Programa de Windows, em Rust, com voz local.
- **Momento:** a v0.1 está programada e passa por correções. Funciona na demonstração; **nunca foi testada com o MSFS real**. O painel é [STATUS.md](STATUS.md).
- **Repositório único e público:** `https://github.com/jeanluyac-sketch/ATC-AI-MSFS2020`, de `jeanluyac-sketch`. Quem publica é a executora, com a própria conta (`Rebeca-Franklin`, permissão Write). Ninguém compartilha senhas.
- **Ambientes:** a sessão na nuvem serve para documentação; compilar e testar pede Windows; o teste com o simulador pede um computador com o MSFS 2020; a executora tem o simulador, mas ainda não consegue testar nele (ADR-0025).
- A dona do projeto é leiga em programação: documentos para ela em português simples; comentários de código em inglês.

## Leitura obrigatória antes de começar

1. [CLAUDE.md](../CLAUDE.md) e [AGENTS.md](../AGENTS.md)
2. [README.md](../README.md)
3. [STATUS.md](STATUS.md) e este arquivo
4. [implementation/19_RUST_IMPLEMENTATION_BLUEPRINT.md](implementation/19_RUST_IMPLEMENTATION_BLUEPRINT.md): planta do código, dona da forma
5. ADR-0020 a 0024 em [ARCHITECTURAL_DECISIONS.md](ARCHITECTURAL_DECISIONS.md)
6. [RISKS_AND_OPEN_QUESTIONS.md](RISKS_AND_OPEN_QUESTIONS.md)
7. O documento de comportamento da sua tarefa (03 a 15). Citam C#/.NET; vale o comportamento, não a forma.

Em dúvida sobre um requisito, prevalece `prompts/MASTER_PROMPT_ATC_MSFS2020_REVISADO.md`.

## Antes de trabalhar (toda sessão)

```
git fetch origin
git status
git log --oneline -15
```

- Use a branch indicada em `STATUS.md`. Mudança não commitada em `src/` pode ser de outro agente trabalhando agora: não desfaça nem inclua no seu commit.
- Prepare o terminal como em [COMPILAR.md](COMPILAR.md). O erro `-lgcc_eh` vem do w64devkit inteiro no PATH.

## Mapa rápido do código

| Quero mexer em | Vá para |
|---|---|
| O que o controlador diz | `src/phrase/src/render.rs` |
| Como o piloto é entendido | `src/phrase/src/parse.rs`, `scan.rs`, `tokens.rs`, `words.rs` |
| Quando uma autorização pode sair | `src/engine/src/permit.rs`, `surface.rs`, `radar.rs` |
| Copiloto | `src/engine/src/pm.rs` |
| Permissão para mexer no avião | `src/contracts/src/guard.rs` |
| Rotas de táxi e mapa | `src/airport/src/` |
| Leitura do MSFS | `src/sim/src/simconnect/` |
| Voo de demonstração | `src/sim/src/demo/`, `src/app/src/demo_bridge.rs` |
| Junção de tudo | `src/app/src/session/` |
| Janela | `src/ui/ui/*.slint` |
| Vozes: download e créditos | `src/voice/src/fetch.rs` |

## Decisões que surpreendem quem chega

- **Só `Guard` cria um comando para o simulador.** O tipo não tem construtor público; o compilador garante.
- **O motor nunca troca a frequência** e nunca responde em frequência sem estação: silêncio é o certo.
- **`contracts`, `phrase`, `airport` e `engine` não leem relógio, arquivo nem rede.** O tempo entra como parâmetro. O mesmo voo sai igual sempre.
- **Tolerância só em palavras, nunca em números** no cotejamento.
- **Na demonstração, o copiloto começa no nível 3**, que ali é a tripulação automática. Com o MSFS, o nível 3 funciona como o 2.
- **Acima de 2 vezes a velocidade não há voz.**
- **Dados do usuário** em `%LOCALAPPDATA%\ATC-AI`. As vozes ficam ao lado do programa ou, se ali não der para gravar, nessa pasta. A variável `ATC_VOICE_DIR` vale mais que as duas.
- **Distribua só o zip de `tools/package.ps1`** (R-17).

## Próxima tarefa concreta

Siga a fila de [STATUS.md](STATUS.md). Em resumo:

1. Terminar as correções em `src/engine` e `src/phrase`.
2. No mesmo commit: testes, clippy, fmt, voo por voz e pacote (comandos em [COMPILAR.md](COMPILAR.md)).
3. Medir a memória com a janela aberta e preencher o trecho entre `<!-- MEDIDAS -->` e `<!-- /MEDIDAS -->` do README.
4. Publicar `phase-1/rust-app` e abrir o Pull Request, com as "Decisões para o proprietário" no texto. O merge é dele.
5. Com um computador que tenha o MSFS 2020: `atc-ai --msfs-report` e o [roteiro](validation/MSFS_LIVE_CHECKLIST.md).

Não comece as Fases 6 a 9 sem aprovação do proprietário.

## Como o trabalho é dividido

Opus 5.6 Extra planeja e revisa; Opus 5.6 em esforço baixo programa e corrige; Sonnet 5.6 em esforço médio testa. Quem testa relata a falha e não corrige o produto. Checkpoints curtos e commitados, porque o limite de uso interrompe as sessões.

## Ponytail

- Revisão consultada: commit `96608e078b2d5ea607c5c3b8b5a54d1c1fba6846` de `DietrichGebert/ponytail`; plugin `5.3.3`.
- Como foi carregada: adaptador oficial `AGENTS.md`, cópia literal, importado por `CLAUDE.md`. O plugin **não** está instalado e `/ponytail full` **não** foi invocado. Foi decisão do proprietário (2026-11-16).
- Para instalar, se quiser, a própria usuária digita `/plugin marketplace add DietrichGebert/ponytail`, `/plugin install ponytail@ponytail` e `/ponytail full`. Consulte antes o `INSTALL.md` oficial e registre o resultado em `STATUS.md`.

## Ao terminar (toda sessão)

1. Revise o diff; procure segredos, dados pessoais e caminhos da sua máquina.
2. Faça o commit na branch de trabalho. Nunca push direto nem force push em `main`.
3. Atualize `STATUS.md`, este arquivo, riscos, rastreabilidade, ADRs e `CHANGELOG.md` quando couber.
4. Só diga que publicou depois de conferir no GitHub.
