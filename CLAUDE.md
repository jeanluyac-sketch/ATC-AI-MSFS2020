# CLAUDE.md — instruções permanentes para agentes

Regras de engenharia da skill Ponytail (adaptador oficial, cópia literal): @AGENTS.md

## Produto

Aplicativo Windows que roda em paralelo ao **Microsoft Flight Simulator 2020** e simula controle de tráfego aéreo completo (Clearance, Ground, Tower, Departure, Center, Approach) e um copiloto virtual (PM AI), com voz (STT/TTS), leitura dos rádios do cockpit, táxi guiado pelo grafo do aeroporto e tráfego opcional. Conexão principal: SimConnect. Uso pessoal do proprietário; somente simulação.

Código em **Rust** (ADR-0020), workspace com crates em `src/`. Planta e regras de código: `docs/implementation/19_RUST_IMPLEMENTATION_BLUEPRINT.md`. Como compilar e testar: `docs/COMPILAR.md`. Os documentos 02 a 16 foram escritos para C#/.NET: valem para o **comportamento**; em linguagem, módulos e nomes, vale o 19.

Especificação completa: `prompts/MASTER_PROMPT_ATC_MSFS2020_REVISADO.md`. Não a resuma nem a reescreva; em caso de dúvida, ela prevalece sobre resumos.

## Antes de trabalhar

1. Sincronize o repositório; confira `git status` e os commits recentes. Não presuma que o que foi visto em outra sessão ainda é o estado atual.
2. Leia `docs/STATUS.md`, `docs/HANDOFF.md`, `docs/00_MASTER_PROJECT.md` e os documentos da tarefa.
3. Verifique a skill Ponytail (seção abaixo).

## Regras de produto (invioláveis)

- **Fonte de verdade operacional = dados do MSFS 2020** efetivamente instalados e ativos (cenário padrão, pacotes oficiais, addons). O ambiente simulado prevalece sobre o mundo real.
- **Não complementar com dados do mundo real.** Dado ausente no simulador fica marcado como indisponível; dado divergente: vale o do simulador.
- **Cartas e fontes externas são opcionais e separadas** — em tipos de dados, APIs internas, armazenamento e interface. Nunca alteram silenciosamente a base operacional.
- **A IA não inventa** frequências, taxiways, pistas, altitudes, rotas, procedimentos ou autorizações. Quando não dá para determinar algo com segurança, o sistema reconhece a incerteza.
- **Motor operacional determinístico** (máquinas de estados, eventos, regras) valida o que pode acontecer. A IA interpreta a transmissão e formula a fraseologia dentro das ações permitidas pelo motor.
- **A IA nunca envia comandos arbitrários ao simulador.** Toda execução passa por uma camada de permissões, com registro e interrupção imediata pelo usuário.
- **Arquitetura modular**, contratos explícitos, sem dependências circulares.
- Documentação do MSFS 2024 não vale automaticamente para o MSFS 2020: verifique versão e compatibilidade.

## Regras de processo

- **Não inicie funcionalidades fora da fase aprovada** (ver `docs/STATUS.md`). Requisitos de fases futuras ficam no roadmap, não no código.
- **Não invente decisões arquiteturais.** O que não foi decidido fica como pendente em `docs/ARCHITECTURAL_DECISIONS.md`.
- Mantenha atualizados: documentação, testes, `docs/REQUIREMENTS_TRACEABILITY.md`, ADRs e riscos.
- Revise as próprias alterações, execute os testes e registre limitações e o que não foi verificado. Nunca declare commit, push, PR ou verificação sem confirmação real.
- Afirmações técnicas relevantes levam fonte, link e data da consulta. Diferencie: documentado / comprovado por implementação / possível com desenvolvimento / experimental / indisponível / dependente de assinatura.

## Repositório público

- Proibido commitar: segredos, tokens, `.env`, dados pessoais, caminhos locais reveladores, logs privados, gravações de voz, screenshots de sessões, dados extraídos da instalação do MSFS, arquivos de addons, cartas protegidas, bases de terceiros.
- Exemplos de teste só sintéticos e redistribuíveis, em `tests/fixtures/`.
- Confira o diff contra segredos antes de cada commit/push. Se houver exposição: pare, avise o proprietário e trate a credencial como comprometida.
- Não adicione licença: ver `LICENSE-STATUS.md`.
- Distribua programas **só** pelo zip de `tools/package.ps1`: os executáveis de `target/` guardam o caminho da pasta do usuário.

## Git

- Repositório único: `https://github.com/jeanluyac-sketch/ATC-AI-MSFS2020` (proprietário `jeanluyac-sketch`). Sem forks ou cópias como destino oficial. Não altere visibilidade, colaboradores ou configurações.
- Nunca push direto nem force push em `main`. Trabalhe em branch nomeada pela fase/tarefa e abra Pull Request; o proprietário faz o merge.
- Commits pequenos e descritivos. Registre branch, hash e PR em `docs/STATUS.md`.
- Identidade e permissões: `docs/PROJECT_IDENTITY.md` (sem credenciais). Use e-mail `noreply` do GitHub como autor dos commits.

## Uso de agentes

- O agente principal (arquiteto-chefe) mantém a visão global, define o escopo de cada agente, revisa criticamente e integra.
- Cada delegação tem: objetivo e escopo, contexto mínimo, requisitos relacionados, perguntas específicas, fontes, entregáveis e formato, interfaces a respeitar, fora de escopo, critérios de aceitação e incertezas a registrar.
- Agentes especializados propõem; não alteram unilateralmente a arquitetura global nem contratos compartilhados. Dois agentes não editam os mesmos arquivos centrais ao mesmo tempo.
- Divisão por modelo, preferência registrada pela executora: **Opus 5.6 em esforço Extra** só planeja e revisa; **Opus 5.6 em esforço baixo** programa e corrige; **Sonnet 5.6 em esforço médio** testa e relata falhas, sem corrigir o código do produto. Sem agentes além do necessário.
- **Checkpoints curtos e commitados**: um entregável por vez, com commit ao terminar cada um. Depois de uma interrupção por limite de uso, retome da fila em `docs/STATUS.md` sem pedir confirmação.
- Vários agentes na mesma pasta: `git add` só dos seus caminhos e `git commit -- <caminhos>`; `cargo` com no máximo `-j 3`.

## Ponytail (skill de código do projeto)

- Skill preferida: **Ponytail**, somente do repositório oficial `DietrichGebert/ponytail`, no nível **`full`**. Não usar forks nem cópias de procedência desconhecida.
- Em cada novo ambiente Claude Code compatível: verifique se o plugin está instalado e sua origem; se não estiver, instale pelo método oficial atual (`/plugin marketplace add DietrichGebert/ponytail` e depois `/plugin install ponytail@ponytail`), invoque `/ponytail full` e confirme que está ativo.
- Se o ambiente não suportar o plugin, as regras valem pelo `AGENTS.md` deste repositório (adaptador oficial, instruction-only). Não afirme que o plugin está ativo se não estiver.
- Aplicação: menor implementação completa e correta; reutilizar o que existe; sem dependências, camadas ou abstrações desnecessárias. **Nunca** reduzir requisitos funcionais explícitos, validação em limites de confiança, segurança, tratamento de erros que evita perda de dados, testes de lógica não trivial ou compatibilidade com o MSFS 2020. Em conflito, preserve o requisito e simplifique a implementação.
- Registre em `docs/STATUS.md` e `docs/HANDOFF.md` a versão/revisão da Ponytail, como foi carregada e qualquer limitação do ambiente.
