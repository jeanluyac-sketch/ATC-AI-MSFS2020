# STATUS — painel de estado do projeto

Última atualização: 2026-12-25. Branch de trabalho: `phase-1/rust-app` (local, **ainda não publicada**).

## Fase atual

**v0.1.0 em Rust: programada, em correção e conferência. Não lançada.** É uma "fatia vertical" (ADR-0023): atravessa as Fases 1 a 6 no mínimo necessário para um voo completo, em vez de completar uma fase por vez. O que cada fase já tem e o que falta está em [implementation/17_IMPLEMENTATION_ROADMAP.md](implementation/17_IMPLEMENTATION_ROADMAP.md) §4A.

A Fase 0 (pesquisa e desenho) está concluída e integrada em `main`.

### O que se pode afirmar hoje

| Afirmação | Situação |
|---|---|
| O voo de demonstração vai de portão a portão, nas três fraseologias | comprovado por testes automáticos |
| O mesmo voo por voz sintética, em **inglês** (`--voice-loop`) | comprovado em 2026-12-25 no commit `1a535ac`: 35 falas, 28 entendidas de primeira, 5 depois de repetir, 2 nunca por inteiro; o voo chegou ao destino |
| O mesmo voo por voz sintética, em **português** | **ainda não funciona**: no commit `7b42100`, 36 falas, 24 de primeira, 8 depois de repetir, 4 nunca. O voo parou na aproximação porque "Proa 140" foi ouvido como "Pro um quatro zero". A correção `c355c69` veio depois e falta repetir o teste |
| Funciona com o MSFS 2020 | **não verificado**; só com uma imitação da `SimConnect.dll` (R-11) |
| Entende uma pessoa falando | **não verificado** (R-15) |
| A IA responde bem | **não verificado**; nenhuma chamada real foi feita (R-16) |
| A fraseologia FAA e DECEA segue os manuais vigentes | **não verificado** (R-14) |

## Decisões para o proprietário

Nenhuma delas impede experimentar a demonstração.

| # | Decisão | Onde | Por que importa |
|---|---|---|---|
| 1 | Aceitar a troca de C#/.NET por **Rust** | ADR-0020 | Já foi feita, por pedido da executora de gastar pouca memória; o proprietário pode revogar no Pull Request |
| 2 | Aceitar a **licença gratuita da Slint** (a biblioteca da janela) | ADR-0024 | Exige mostrar o selo da Slint na tela "Sobre", o que já é feito |
| 3 | Aceitar o **reconhecedor de português não comercial** (CC BY-NC 4.0) | ADR-0021, R-12 | O modelo não pode ter uso comercial. O alternativo livre que foi medido acerta bem menos |
| 4 | Definir a **licença do projeto** | R-06, [LICENSE-STATUS.md](../LICENSE-STATUS.md) | Sem ela, ninguém além do proprietário pode reutilizar o código |
| 5 | Avaliar o **contrato do SDK da Microsoft**, cláusula 1.7 | R-09 | O texto menciona "AI or machine learning" de forma ambígua |
| 6 | Ler o contrato do próprio MSFS 2020 | R-10 | Só aparece na instalação |
| 7 | Confirmar a **IA por chave própria** | ADR-0008 | Contraria a primeira preferência do pedido original (assinatura Claude Pro). Na v0.1 a IA é opcional e vem desligada |
| 8 | Regras regionais como "regra do aplicativo" | ADR-0011 | Ex.: altitude de transição, que o simulador não informa. A v0.1 só usa a que o usuário digitar |
| 9 | Aceitar frequências de Center informadas pelo usuário | ADR-0010, item 4 | Sem isso, onde o simulador não tem Center, a rota fica em silêncio |
| 10 | Aceitar dados de navegação de terceiros instalados no simulador | Q-13 | A v0.1 não distingue a origem: usa o que o simulador entrega |
| 11 | Opção paga de tráfego (US$ 10/mês) | ADR-0019, item 5 | Só interessa à Fase 8 |
| 12 | Autorizar a publicação de uma versão para baixar | — | Hoje não há nenhuma. O pacote é gerado por `tools/package.ps1` |

## Checkpoint 2026-12-25 18:55

Pausado a pedido da executora, que também pediu para publicar a branch como está. O Pull Request vai como **rascunho**: a rodada de correções não terminou e a conferência geral não foi repetida.

**Última conferência completa:** commit `1b39fcd` (472 testes, 18 de 18 voos por texto). O que veio depois só foi testado por partes, por quem escreveu.

| Parte | Pastas | Situação |
|---|---|---|
| Fraseologia | `src/phrase` | ação a mais ou a menos nunca é aceita (`4bb3bb9`) |
| Copiloto repete com pausas | `src/app` (`speakable.rs`, `talk.rs`) | código no lugar, **testes não rodados**; falta medir com `--voice-loop`, `icao --seed 2` e `br --seed 2` |
| Motor | `src/engine`, `src/contracts` | nada avança com cotejamento pendente; escada de confirmação (`7ae0d22`, `7082ca9`, `abe33ad`). Falta clippy e os testes do app contra este motor |
| Janela | `src/ui` | quarta rodada commitada (`88dfbc2`, `95fc1ed`). Falta a prova no app real, nas quatro escalas |
| Sessão | `src/app` | concluída (`6acc729`, `035a917`, `c571fb1`), 109 testes |

**Para retomar:** (1) terminar os três itens acima; (2) repetir a conferência geral num único commit (item 13); (3) pôr as medidas no README (item 12); (4) gerar o pacote; (5) tirar o Pull Request de rascunho; (6) começar a v0.2 (doc 20).

## Fila de tarefas (checkpoints)

Uma linha por entregável, feito e commitado antes de ser dado como concluído. Quem retomar começa pela primeira linha que não esteja "concluído".

| # | Entregável | Estado | Checkpoint |
|---|---|---|---|
| 1 | Decisões da v0.1 (ADR-0020 a 0024) e planta do código (doc 19) | concluído | `5598e21`, `1139b5b`, `66f32b8` |
| 2 | Contratos, permissões e aeroporto | concluído | `05139f0`, `31f6a97`, `b5d91de` |
| 3 | Fraseologia e entendimento | concluído | `8710550`, `cb6f43c`, `bc8fe7a` |
| 4 | Simulador de demonstração | concluído | `948d014`, `609fe10` |
| 5 | Ligação com o MSFS (imitação) e `--msfs-report` | concluído; **falta o simulador real** | `d626963`, `b34060a` |
| 6 | Motor dos controladores e copiloto | concluído | `b5d91fb`, `32387b7`, `1f4cf95` |
| 7 | Voz: programa separado, download e autoteste | concluído | `72ad6c8`, `4a7e5b1` |
| 8 | Janela | concluído | `45b5cec`, `99115fa` |
| 9 | Programa principal: som, botões de falar, IA, gravação, sessão | concluído | `9de6a90`, `bda90e2` |
| 10 | Voo completo por voz sintética | concluído em inglês internacional e português (um voo cada); repetir FAA na rodada final | `00d03c1`, `1a535ac`, `bc8fe7a` |
| 11 | Documentação e empacotamento | concluído | ver `git log -- README.md docs tools` |
| 12 | Medir memória e processador com o app completo; preencher o README | medido em `1b39fcd` (app até 14 MB, voz até 324 MB falando, zero depois de 90 s calada); falta pôr no README | — |
| 13 | Rodada final: testes, clippy, fmt, release e pacote sobre o mesmo commit | **em andamento**: 472 testes passam, 18 de 18 voos por texto; achou cotejamento errado aceito, laço sem saída no `icao --seed 2` e clippy vermelho (`2de1394`). Em correção; repetir depois | `2de1394` |
| 14 | Publicar a branch e abrir o Pull Request | branch publicada em 2026-12-25, Pull Request em rascunho; ver "Branches e Pull Requests" | — |
| 15 | Roteiro no MSFS 2020 real | **a fazer**; a executora tem o simulador, mas ainda não consegue testar dentro do jogo. Não esperar por isto | — |
| 16 | v0.2: contratos novos (doc 20, onda 0). A conferência automática foi antecipada e só será provada no primeiro Pull Request | contratos **a fazer**, depois do item 14 | `1125277` |
| 17 | v0.2: gravador do simulador, tráfego simulado, frases, som (onda 1) | **a fazer** | — |
| 18 | v0.2: motor com tráfego, radar completo e táxi passo a passo; copiloto (onda 2) | **a fazer** | — |
| 19 | v0.2: retomar voo, relatório do voo, janela (onda 3) | **a fazer** | — |
| 20 | v0.2: testes independentes, correções e Pull Request (onda 4) | **a fazer** | — |

## O que falta para chamar a v0.1 de utilizável com o MSFS

1. `atc-ai --msfs-report` num voo real e correção do que ele mostrar.
2. O roteiro de [validation/MSFS_LIVE_CHECKLIST.md](validation/MSFS_LIVE_CHECKLIST.md).
3. Uma pessoa falando de verdade, nos dois idiomas.
4. Conferir FAA e DECEA com os manuais vigentes.

Fora da v0.1 por decisão (doc 19 §1): injeção de tráfego, cartas, extração do mundo inteiro, leitura de pacotes, painel dentro do simulador, sequenciamento por separação mínima e esperas em voo.

## Bloqueios

1. **Ainda não dá para testar dentro do MSFS 2020.** Não foi achado na máquina de desenvolvimento (ADR-0023); a executora tem o simulador, mas em 2026-12-25 não conseguia testar no jogo e pediu para levar o projeto até onde der sem ele (ADR-0025).
2. **Limite de uso da conta Claude**: interrompe os agentes. Por isso os checkpoints curtos. A branch foi publicada em 2026-12-25; faça push a cada checkpoint.

## Testes

Comandos em [COMPILAR.md](COMPILAR.md). Há testes por módulo, testes de aceitação escritos por outro agente, voo completo por sessão e testes com a imitação do SimConnect. Seis testes ficam fora da rodada padrão: cinco pedem as vozes instaladas e um pede internet.

**Pendente:** a rodada completa sobre um único commit (tarefa 13). A tentativa de 2026-12-25 parou por falta de espaço em disco, sem chegar a executar os testes. O pacote foi gerado com sucesso a partir do commit `7b42100` (7,3 MB).

A matriz requisito → módulo → teste está em [REQUIREMENTS_TRACEABILITY.md](REQUIREMENTS_TRACEABILITY.md).

## Branches e Pull Requests

- `main`: `6daeddf`, com os PRs [#1](https://github.com/jeanluyac-sketch/ATC-AI-MSFS2020/pull/1) (bootstrap) e [#2](https://github.com/jeanluyac-sketch/ATC-AI-MSFS2020/pull/2) (Fase 0) integrados pelo proprietário em 2026-12-15.
- `phase-1/rust-app`: publicada em 2026-12-25, com o Pull Request [#3](https://github.com/jeanluyac-sketch/ATC-AI-MSFS2020/pull/3) em rascunho para `main`.
- Nenhum push direto em `main`. O merge é do proprietário.

## Decisões aprovadas

- ADR-0001 a ADR-0006: proprietário.
- ADR-0007, 0009, 0012, 0013, 0015, 0017 e 0019 (itens 1 a 4): arquiteto-chefe, na Fase 0.
- ADR-0020 a ADR-0024: arquiteto-chefe, em 2026-12-24. Substituem o ADR-0014 e parte do 0016; suspendem o 0018. O proprietário pode revogar no Pull Request.
- Autorização de 2026-11-16 em nome do proprietário: prompts mantidos como gravados; repositório público com R-07 registrado; Ponytail pelo adaptador.

## Ponytail

| Item | Estado |
|---|---|
| Origem verificada | `https://github.com/DietrichGebert/ponytail`, licença MIT |
| Revisão consultada | commit `96608e078b2d5ea607c5c3b8b5a54d1c1fba6846` (2026-10-29); plugin versão `5.3.3` |
| Plugin instalado | **Não** |
| `/ponytail full` ativo | **Não** como comando; as regras valem por instrução (`AGENTS.md`, importado por `CLAUDE.md`) |
| Limitações | Sem `/ponytail-review`, `/ponytail-audit`, níveis persistentes nem hooks |

## Histórico da Fase 0

Onze relatórios de pesquisa (`research/`), 577 requisitos (`architecture/01_PRODUCT_REQUIREMENTS.md`), documentos 00 a 18 e ADR-0001 a 0019. Os diagramas Mermaid nunca foram conferidos desenhados, só como texto. As frases decisivas do contrato do SDK (R-09) e dos termos da Anthropic (ADR-0008) foram reconferidas nas fontes em 2026-12-07.
