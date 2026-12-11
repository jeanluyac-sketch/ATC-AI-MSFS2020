# R05 — IA e provedores

Frente R05 (IA e provedores) · Opus 5.5 · consulta em 2026-12-07 (algumas leituras de apoio em 2026-11-16, marcadas na seção 7) · **estado: COMPLETO para R05-Q01 a Q18**, com lacunas registradas na seção 6 (latência medida, quantidades dos limites da assinatura, streaming/saída estruturada de OpenAI/Gemini não verificados nesta consulta, Antigravity CLI só por fontes comunitárias).

Convenções: categorias `DOCUMENTADO` / `COMPROVADO` / `POSSÍVEL` / `EXPERIMENTAL` / `INDISPONÍVEL` / `ASSINATURA`. Fontes em [n] (seção 7). Citações curtas em inglês, como nas fontes. Esta frente não trata de SDK/SimConnect; a indicação de versão do simulador vale "não se aplica" salvo onde dito. Nada aqui é decisão: as recomendações são **propostas** para o arquiteto-chefe.

Os quatro mecanismos da Anthropic são tratados separadamente em todo o documento:

| Mecanismo | O que é | Termos que regem | Autenticação documentada |
|---|---|---|---|
| **Assinatura Claude (Pro)** | Plano de consumidor (chat claude.ai + Claude Code) | Consumer Terms [5] | Login claude.ai (OAuth) |
| **Claude Code CLI** (`claude`, `claude -p`) | Binário oficial; modo não interativo = "Agent SDK via CLI" [2] | Consumer Terms para Free/Pro/Max/Ultra; Commercial Terms para API/Team/Enterprise [1] | OAuth da assinatura, `CLAUDE_CODE_OAUTH_TOKEN`, ou chave de API [4] |
| **Claude Agent SDK** (Python/TypeScript) | Biblioteca que executa o binário do Claude Code [3] | Commercial Terms [3] | Documentado: chave de API / nuvem [3][6]; login claude.ai para produtos de terceiros **não permitido** sem aprovação [3] |
| **Claude API** (Messages API, SDKs cliente, incl. C#) | API paga por token | Commercial Terms [12] | Chave de API do Claude Console |

## 1. Resumo executivo

1. **Tecnicamente, dá para chamar o Claude Code de um aplicativo Windows** como processo externo: `claude -p` com `--output-format json`, `--json-schema` (campo `structured_output`), `--resume <session_id>`, `--system-prompt`, `--tools ""`, `--model`, `--max-turns` [2][9]. `DOCUMENTADO`, confiança alta. A própria documentação recomenda esse caminho para linguagens fora de Python/TypeScript [3].
2. **Contratualmente, usar a assinatura Pro como backend do aplicativo é ambíguo — não há permissão explícita nem proibição explícita para o caso exato.** A página de legal/compliance diz que o OAuth da assinatura é "designed to support ordinary use of Claude Code and other native Anthropic applications" e que "Developers building products or services ... including those using the Agent SDK, should use API key authentication" [1]. Os Consumer Terms proíbem acesso "through automated or non-human means, whether through a bot, script, or otherwise", "Except when you are accessing our Services via an Anthropic API Key or where we otherwise explicitly permit it" [5]. A documentação permite scripts com a assinatura (`claude setup-token` "For CI pipelines, scripts...") [4], mas não diz que isso cobre um aplicativo próprio que use o Claude Code como motor de conversa. **Leitura conservadora: não depender da assinatura Pro como caminho principal.** `ASSINATURA`, confiança média.
3. **Agent SDK com login da assinatura: não documentado como permitido para aplicativos.** "Unless previously approved, Anthropic does not allow third party developers to offer claude.ai login or rate limits for their products, including agents built on the Claude Agent SDK" [3]; o quickstart manda usar chave de API [6]. Para uso estritamente próprio a frase é ambígua (o proprietário é "third party developer"? o app é "product"?). Leitura conservadora: Agent SDK = chave de API. `ASSINATURA`, confiança média-alta.
4. **Achado técnico que pesa contra a rota da assinatura:** o modo `--bare` — "recommended mode for scripted and SDK calls ... and will become the default for `-p` in a future release" — **não lê login da assinatura nem `CLAUDE_CODE_OAUTH_TOKEN`** [2][4]. Hoje a rota por assinatura depende de rodar `-p` sem `--bare` (carregando hooks, CLAUDE.md, MCP do diretório); uma mudança de padrão anunciada pode quebrá-la. `DOCUMENTADO`, confiança alta.
5. **Limites da assinatura não são quantificados publicamente.** Pro tem "five-hour session limit and a weekly limit", compartilhados entre chat e Claude Code [7]; os limites anunciados "assume ordinary, individual usage of Claude Code and the Agent SDK" [1]. Ao atingir o limite: breve "wrapping up", depois bloqueio até o reset, salvo usage credits cobrados "at standard API pricing rates" [7][8]. `DOCUMENTADO`, confiança alta.
6. **A alternativa oficial mais próxima é a Claude API com chave própria**, que tem SDK oficial em **C#** (pacote `Anthropic` 13.18.0, com integração `IChatClient`) [13], saída estruturada por decodificação restrita [14], cache de prompt e limites por cabeçalho/429 [15]. O Pro **não** inclui créditos de API; Max ($100/mês) e Ultra ($200/mês) incluem $100/$200 mensais de créditos que cobrem "Claude API ... the Claude Agent SDK" e **não** Claude Code [16][10]. `DOCUMENTADO`, confiança alta.
7. **Custo de API é baixo para o perfil do projeto.** Com Claude Haiku 5.5 ($0,10/MTok entrada, $0,50/MTok saída para prompts ≤100k) [11], uma troca ATC típica (premissas na R05-Q13) custa ~US$ 0,0003–0,0005 e um voo completo (~120 chamadas) ~US$ 0,04–0,06; com Sonnet 5.5 ~US$ 0,75; com roteamento 90% Haiku/10% Sonnet ~US$ 0,11. `DOCUMENTADO` (preços) + estimativa, confiança média.
8. **Outras assinaturas:** ChatGPT (Codex CLI `codex exec`, com `--json`, `--output-schema`, `resume`) e Gemini (Gemini CLI headless com login Google AI Pro) têm modo não interativo oficial, mas a OpenAI recomenda chave de API para automação [18][19] e o Gemini CLI declara violação "Directly accessing the services powering Gemini CLI ... using third-party software" [22]. Mesmo quadro de ambiguidade; nenhuma é melhor que a Anthropic. `ASSINATURA`, confiança média.
9. **Modelos locais (Ollama, LM Studio, llama.cpp) expõem API compatível com OpenAI e saída estruturada por JSON Schema/gramática** [26][27][28]. A convivência com o MSFS 2020 na mesma GPU **não foi verificada** e exige teste no simulador real. `DOCUMENTADO` (interfaces) / `POSSÍVEL` (convivência), confiança alta/baixa.
10. **Arquitetura proposta:** chamadas **sem estado** por turno, contexto montado a partir do Flight State compartilhado, prefixo estático por papel (ATC/PM) cacheado, saída JSON restrita a ações que o ATC Engine ofereceu, validação determinística antes do TTS, e contingência determinística (frases-modelo) quando nenhum provedor responde. `POSSÍVEL`, confiança média-alta.
11. **Recomendação (proposta):** provedor principal = **Claude API com chave própria** (Haiku 5.5 para rotina, Sonnet 5.5 sob demanda); fallback = **modelo local via servidor compatível com OpenAI** (Ollama ou LM Studio) + contingência determinística. Rota da assinatura Pro via `claude -p`: manter só como **adaptador experimental, desligado por padrão**, até haver confirmação escrita da Anthropic (o próprio documento indica "contact sales" para dúvidas de autenticação [1]). Confiança média.

## 2. Respostas às perguntas

### R05-Q01 — É possível utilizar minha assinatura Claude Pro em uma aplicação Windows própria, de uso pessoal e privado?

**Resposta direta:** tecnicamente sim, apenas por meio do **Claude Code CLI** (binário oficial, não modificado) autenticado com a assinatura; contratualmente **não há base textual que afirme que é permitido** para este uso, e há textos que apontam no sentido oposto. A leitura conservadora é tratar como **não autorizado até confirmação**.

- **Assinatura Pro / chat claude.ai:** não há API do chat; nenhum mecanismo oficial expõe o chat para outro programa. Qualquer acesso por cookies/sessão do navegador seria contorno de termos e está fora de cogitação. `INDISPONÍVEL`.
- **Claude Code CLI com a assinatura:** login claude.ai ou token de longa duração `claude setup-token` → `CLAUDE_CODE_OAUTH_TOKEN`: "This token authenticates with your Claude subscription and requires a Pro, Max, Ultra, Team, or Enterprise plan" [4]. Uso indicado: "For CI pipelines, scripts, or other environments where interactive browser login isn't available" [4]. `DOCUMENTADO` (técnica) / `ASSINATURA`.
- **Agent SDK com a assinatura:** "Anthropic does not allow third party developers to offer claude.ai login or rate limits for their products, including agents built on the Claude Agent SDK" [3]. `INDISPONÍVEL` para produtos; ambíguo para uso próprio.
- **Condição de uso:** "OAuth authentication is intended exclusively for purchasers of Claude Free, Pro, Max, Ultra, Team, and Enterprise subscription plans and is designed to support ordinary use of Claude Code and other native Anthropic applications" [1]. Um ATC por voz chamado a cada transmissão não é, evidentemente, "ordinary use of Claude Code" (ferramenta de programação); o texto não define "ordinary".

Categoria: `ASSINATURA` + ambiguidade contratual. Simulador: não se aplica. Evidências [1][3][4][5]. Confiança: média.

### R05-Q02 — É possível chamar o Claude Code CLI de maneira não interativa e receber respostas de forma programática?

**Sim.** "To run Claude Code in non-interactive mode, pass `-p` with your prompt" [2]; "Claude Code exits with code 0 on success and a non-zero code when the run fails" [2]. Saídas: `text`, `json` ("structured JSON with result, session ID, and metadata") e `stream-json` (NDJSON, com `--include-partial-messages` para tokens) [2]. Entrada por stdin (limite 10 MB) ou `--input-format stream-json` [2][9]. Eventos `system/api_retry` trazem categorias como `rate_limit`, `authentication_failed`, `billing_error` [2]. A documentação do Agent SDK diz: "To drive the same agent loop from a language other than Python or TypeScript, run the CLI as a subprocess with the `-p` flag and `--output-format json`" [3] — exatamente o caso de um app C#.

Ressalvas técnicas: é um **laço de agente de programação**, não uma API de completions: por padrão traz ferramentas (Bash, leitura/edição de arquivos), CLAUDE.md, hooks e MCP do diretório [2]. Para o ATC seria preciso `--system-prompt` (substitui o prompt padrão), `--tools ""` ("Use `""` to disable all") e `--max-turns 1` [9]. Sem `--bare`, "`claude -p` runs the hooks in a project's `.claude/settings.json` and connects the MCP servers in its `.mcp.json`, even in a folder you've never trusted" [2] — o app deve rodar o processo num diretório de trabalho isolado e controlado.

Categoria: `DOCUMENTADO`. Evidências [2][3][9]. Confiança: alta.

### R05-Q03 — Existe um modo oficialmente suportado de enviar uma mensagem, receber uma resposta e controlar o contexto?

**Sim, dentro do Claude Code/Agent SDK:**
- Resposta estruturada: `--output-format json --json-schema '<schema>'`; "the structured output in the `structured_output` field"; se a execução terminar sem saída válida, "the response has no `structured_output` field" — o chamador precisa checar [2].
- Contexto: `--continue` (mais recente), `--resume <session_id>`, `--session-id <uuid>` para fixar o ID, `--fork-session`, `--no-session-persistence` para não gravar [2][9]. No SDK: `resume`, `fork_session`, `ClaudeSDKClient`, `persistSession: false` [24].
- Controle de prompt: `--system-prompt` / `--append-system-prompt` [2][9].

**Fora do Claude Code**, a Claude API (Messages API) é o modo oficial "puro": o chamador envia todo o contexto a cada requisição e usa `output_config.format` com `json_schema` — "Structured outputs guarantee schema-compliant responses through constrained decoding" [14]. Diferença relevante: no `--json-schema` do CLI a validação é feita "after the agent completes its workflow" [9]; na API é decodificação restrita [14].

Categoria: `DOCUMENTADO`. Evidências [2][9][14][24]. Confiança: alta.

### R05-Q04 — Essa utilização é permitida para uma aplicação local pessoal que não será publicada, vendida ou distribuída?

**A documentação oficial é omissa para o caso exato; não é possível concluir "permitido".** Textos relevantes:

- A favor: o Claude Code CLI aceita login da assinatura e token para "scripts" [4]; a página legal diz que nada impede "an end user from signing in to the unmodified Claude Code binary with their own Claude subscription" [1]; os limites anunciados contemplam "individual usage of Claude Code and the Agent SDK" [1].
- Contra: Consumer Terms, seção 3: proibido acesso "through automated or non-human means, whether through a bot, script, or otherwise" salvo "via an Anthropic API Key or where we otherwise explicitly permit it" [5]; OAuth destinado a "ordinary use of Claude Code and other native Anthropic applications" [1]; "Developers building products or services that interact with Claude's capabilities ... should use API key authentication" [1].
- Ambiguidades: (a) se a documentação do `setup-token` para "scripts" é a permissão explícita a que os Termos se referem — os Termos não fazem referência cruzada; (b) se um app pessoal é "product or service"; (c) o que é "ordinary use".
- Consequência possível: "Anthropic reserves the right to take measures to enforce these restrictions and may do so without prior notice" [1]; suspensão "at any time without notice" [5] — que atingiria também o uso do chat pelo proprietário.

**Leitura conservadora (proposta):** o uso pessoal do `claude -p` para tarefas pontuais de script é o cenário que a documentação descreve; transformar o Claude Code no motor de conversa de outro aplicativo, chamado automaticamente a cada transmissão de rádio, **não** está descrito e fica fora do "ordinary use". Se o proprietário quiser essa rota, deve obter confirmação por escrito da Anthropic (a página oferece "contact sales" para "questions about permitted authentication methods for your use case" [1]).

Categoria: `ASSINATURA` (ambíguo). Evidências [1][4][5]. Confiança: média.

### R05-Q05 — Existem limitações contratuais para transformar o Claude Code em um backend de outro aplicativo, mesmo em uso privado?

**Sim, várias, e nenhuma exceção explícita para uso privado:**
1. Consumer Terms (Free/Pro/Max/Ultra [1]) — proibição de acesso automatizado salvo chave de API ou permissão explícita [5]; proibição de "share your Account login information ... or Account credentials" [5].
2. OAuth limitado a "ordinary use of Claude Code and other native Anthropic applications" [1].
3. Desenvolvedores de produtos/serviços (incluindo Agent SDK) → chave de API [1][3].
4. "Can customers offer Claude Code in their products?": exige Commercial Terms, binário não modificado e que "Each end user must authenticate with their own" credencial [1]. Isso trata de produtos oferecidos a terceiros, não do caso privado, mas mostra que "rodar o Claude Code dentro de um produto" é tratado como uso comercial.
5. Marca: não usar "Claude Code" no nome do produto [1][3].
6. Política de Uso (vigente desde 12-nov-2026): proíbe "Intentionally bypass or interfere with capabilities, restrictions, or guardrails established within our products" e "Resell, proxy, or otherwise provide access to Claude through unauthorized means" [17].

Categoria: `DOCUMENTADO` (as restrições) / ambíguo (aplicação ao caso). Evidências [1][3][5][17]. Confiança: média-alta.

### R05-Q06 — É possível manter uma sessão persistente?

**Sim.** Sessões são gravadas em disco ("Claude Code stores sessions under `~/.claude/projects/<encoded-cwd>/*.jsonl`") e retomadas por ID [24]; `--resume` encontra a sessão "in any project on this machine" [2]. Também é possível manter um processo vivo com `--input-format stream-json` e enviar várias mensagens [2][9]. Duas observações práticas: (a) cada turno reenvia o histórico inteiro ("Claude Code sends your full conversation with every request" — leitura de 2026-11-16 [25]), então sessões longas consomem mais limite; (b) há compactação automática ("auto" em `-p`) [2], que pode resumir instruções. A própria documentação sugere uma alternativa mais robusta: "Don't rely on session resume. Capture the results you need ... as application state and pass them into a fresh session's prompt" [24] — coincide com a proposta da R05-Q16.

Categoria: `DOCUMENTADO`. Evidências [2][9][24][25]. Confiança: alta.

### R05-Q07 — Como controlar limites, rate limits, consumo e interrupções?

- **Assinatura (via Claude Code):** limites de 5 horas e semanal, sem números publicados [7][10]. `/usage` mostra barras do plano, mas a nota diz que o custo de sessão "isn't relevant for billing purposes" para assinantes (leitura de 2026-11-16 [25]); não encontrei API documentada para consultar a cota restante de forma programática. Na saída `json` há `total_cost_usd`, que é "client-side estimates" [2]. Eventos `api_retry` com `error: rate_limit` e mensagens "You've hit your session limit"/"weekly limit" permitem detectar o bloqueio [2][25]. Freios locais: `--max-turns`, `--max-budget-usd` (estimativa) [9]. Interrupção: SIGINT ou `interrupt()` do SDK; SIGTERM sai com 143 sem registrar o turno [2].
- **Claude API:** limites por tier (RPM/ITPM/OTPM), token bucket, cabeçalhos `anthropic-ratelimit-*` e `retry-after`; tetos mensais de gasto (Start $500, Build $1.000, Scale $200.000) e limite próprio configurável; erros distinguíveis (`enforced_spend_limit_reached`, `ramp_limit_exceeded`); tokens lidos do cache não contam no ITPM [15]. Tier Start para Haiku 5.5: 4.000 RPM, 2.000.000 ITPM, 400.000 OTPM [15] — muito acima do necessário.
- **Locais:** sem limite externo; o limite é memória/GPU.

Categoria: `DOCUMENTADO`. Evidências [2][7][9][15][25]. Confiança: alta (API), média (assinatura, por falta de números).

### R05-Q08 — Quais alternativas oficiais existem dentro do ecossistema Anthropic?

1. **Claude API** (Messages API) com chave do Console; SDK oficial em C# (.NET Standard 2.0+, "IChatClient integration") [13]; saída estruturada, cache, streaming, ferramentas [11][14]. `DOCUMENTADO`, `ASSINATURA` (chave paga; sem free tier — "The Claude API has no free tier", compra mínima $5 [11]).
2. **Agent SDK com chave de API** (Python/TypeScript) — laço de agente desnecessário para este caso [3][6].
3. **Claude Code CLI com chave de API** (`ANTHROPIC_API_KEY`; em `-p` "the key is always used when present") [4]; compatível com `--bare` [2].
4. **Managed Agents** (hospedado; cobra tokens + $0,08/hora de sessão) [11] — não se encaixa em app local de baixa latência.
5. **Créditos de API dos planos Max/Ultra/Team** ($100/$200/até $500 por mês), que cobrem Claude API e Agent SDK, mas não Claude Code; "Free, Pro, and Enterprise plans aren't eligible" [16]. Para quem já pagaria Max, este é o caminho **oficial e explícito** de usar a assinatura para programas próprios.
6. Bedrock / Google Cloud / Microsoft Foundry (mesmos modelos, contratos de nuvem) [4][11].

Categoria: `DOCUMENTADO`. Evidências [3][4][11][13][16]. Confiança: alta.

### R05-Q09 — Quais são os riscos técnicos e contratuais de depender desse método (assinatura via Claude Code)?

Contratuais: ambiguidade descrita em Q04/Q05; aplicação "without prior notice" [1]; suspensão da conta inteira (chat incluído) [5]; termos e documentação mudam com frequência (a Política de Uso mudou em 12-nov-2026 [17]).

Técnicos:
- Mudança anunciada de padrão do `-p` para `--bare`, que não lê a assinatura [2][4].
- Processo por turno com laço de agente de programação: inicialização e prompt padrão pesados; o `--bare` existe justamente para "reduce startup time" (leitura de 2026-11-16 [2]); latência real **não medida** (seção 6).
- Pensamento: Opus 5.5 e Fable têm pensamento adaptativo "always on" na API [23]; no Claude Code, leitura de 2026-11-16: "You can't turn off thinking on Opus 5.5, Sonnet 5.5, Haiku 5.5" [25] — afeta latência de rádio; `--effort low` ajuda [9].
- Limite compartilhado com o uso pessoal do chat e do Claude Code de desenvolvimento [7]; sem números nem API de cota.
- Login expira; token do `setup-token` dura um ano; "Using Claude Code doesn't extend the login" [4].
- Versões do Claude Code mudam rapidamente (várias notas "requires v2.1.2xx") [2][4]; o app dependeria do formato de eventos do CLI.
- Segurança local: credenciais em `%USERPROFILE%\.claude\.credentials.json` [4]; transcrições de sessão em JSONL no perfil [24] (risco de vazamento se copiadas para o repositório).

Categoria: `DOCUMENTADO` (fatos) / `EXPERIMENTAL` (a rota como um todo). Evidências [1][2][4][5][7][9][17][23][24][25]. Confiança: alta.

### R05-Q10 — O que acontece quando a assinatura atinge seus limites de uso?

"Pro and Max plans have a five-hour session limit and a weekly limit" [7]. No limite, uma resposta em andamento pode terminar ("Usage limit reached · wrapping up"; pequena franquia que conta no limite semanal) [7]; depois as requisições param até o reset. Opções documentadas: "Enable usage credits" (cobrados "at standard API pricing rates", com teto mensal configurável, e que "apply to both Claude conversations and Claude Code terminal usage") [7][8]; mudar para conta Console e comprar créditos de API; fazer upgrade; ou esperar [7]. Para o aplicativo, isso significa **falha das chamadas no meio de um voo** → o AI Provider Manager tem de detectar e cair para outro provedor ou para a contingência determinística.

Categoria: `DOCUMENTADO`. Evidências [7][8][25]. Confiança: alta.

### R05-Q11 — O fato de o código-fonte ser público (sem distribuir serviço nem credenciais) muda alguma resposta anterior?

Não muda a conclusão; **reforça a leitura conservadora** e acrescenta obrigações:
- Publicar código não é oferecer serviço, mas um repositório público com um adaptador que dirige o Claude Code pela assinatura passa a ser algo que **terceiros podem executar** com as suas próprias assinaturas. Isso aproxima o projeto do caso "third-party developers ... offer claude.ai login ... for their products" [3] e de "Developers building products or services" [1]. A página legal tolera que um usuário final faça login no binário não modificado com a própria assinatura [1], mas esse trecho está no contexto de produtos sob Commercial Terms. Ambíguo; leitura conservadora: não publicar o adaptador de assinatura como funcionalidade padrão.
- Marca: não usar "Claude Code"/"Anthropic" no nome do projeto ou de funcionalidades [1][3].
- Credenciais: nunca versionar chave de API, `CLAUDE_CODE_OAUTH_TOKEN`, `.credentials.json`, `~/.codex/auth.json` ("treat `~/.codex/auth.json` like a password" [18]) nem transcrições JSONL [24]. A chave deve ficar fora do repositório (variável de ambiente ou cofre do Windows). Compartilhar credenciais é proibido pelos Termos [5][20].
- Gemini API gratuita: conteúdo pode ser lido por revisores humanos e usado para melhorar produtos; e "You may use only Paid Services when making API Clients available to users in the European Economic Area" (também UK e Suíça) [21] — relevante se o código público for usado por terceiros nessas regiões.
- Para a rota de API e a de modelos locais, o código público não muda nada: cada usuário usa a própria chave ou o próprio modelo.

Categoria: `DOCUMENTADO` (textos) / ambíguo (aplicação). Evidências [1][3][5][18][20][21][24]. Confiança: média.

### R05-Q12 — Outras assinaturas (ChatGPT, Gemini, outras): há forma oficial de uso programático local?

- **ChatGPT (Plus/Pro) → Codex CLI.** "Codex is included across ChatGPT plans, including Free and Go" [19b]. Modo não interativo oficial: `codex exec`; `--json` gera JSONL; `--output-schema` pede resposta conforme JSON Schema; `resume` retoma sessão [19]. Autenticação: "Sign in with ChatGPT for subscription access" ou API key [18]; porém "API keys are still the recommended default for automation" [18] e "API keys are the right default for automation" [19]. Termos de consumidor da OpenAI (vigentes desde 1-jan-2026) proíbem "Automatically or programmatically extract data or Output" [20]. Limites de 5 h e semanais, sem números [19b]. Mesma ambiguidade da Anthropic, com recomendação explícita de chave de API. `ASSINATURA`, confiança média.
- **Gemini (Google AI Pro/Ultra) → Gemini CLI.** Login Google recomendado; "If you are a Google AI Pro or Google AI Ultra subscriber, use the Google account associated with your subscription"; o modo headless usa a credencial em cache, senão exige chave Gemini API ou Vertex [22b]. Termos com assinatura: Google Terms of Service + Google One Additional Terms [22]. O documento declara que "Directly accessing the services powering Gemini CLI ... using third-party software, tools, or services ... is a violation" e pode levar a "suspension or termination" [22]. Invocar o binário oficial não é "acessar diretamente o serviço", mas o texto não esclarece o caso de um app que o dirija. Há um produto "Antigravity CLI" discutido em fóruns, **não verificado em fonte oficial** (seção 6). `ASSINATURA`, confiança média-baixa.
- **Gemini API (não é assinatura):** tem nível gratuito para Flash e Flash-Lite, com uso dos dados para melhoria de produtos e revisão humana [21][29]; exige 18+ [21]. `DOCUMENTADO`.
- **Outras (Mistral, xAI, etc.):** não pesquisadas nesta consulta.

Conclusão: nenhuma assinatura de consumidor tem permissão textual clara para servir de backend de outro aplicativo. `ASSINATURA`. Evidências [18][19][19b][20][21][22][22b][29]. Confiança: média.

### R05-Q13 — APIs: modelos, preços, saída estruturada, streaming, cache, latência; custo de troca e de voo

Preços na data da consulta (USD por 1M tokens):

| Provedor / modelo | Entrada | Entrada em cache | Saída | Saída estruturada | Fonte |
|---|---|---|---|---|---|
| Anthropic Claude Haiku 5.5 (prompt ≤100k) | 0,10 | 0,01 (escrita 5 min 0,125) | 0,50 | Sim, decodificação restrita | [11][14] |
| Anthropic Claude Sonnet 5.5 | 2,00 | 0,10 (escrita 2,50) | 10,00 | Sim | [11][14] |
| Anthropic Claude Opus 5.5 | 4,00 | 0,20 (escrita 5,00) | 20,00 | Sim | [11][14] |
| OpenAI gpt-6-luna | 0,10 | 0,01 | 0,50 | não verificado | [30] |
| OpenAI gpt-6.2-sol | 2,00 | 0,10 | 10,00 | não verificado | [30] |
| OpenAI gpt-5-nano | 0,05 | 0,005 | 0,40 | não verificado | [30] |
| Google gemini-3.5-flash-lite | 0,30 | 0,03 (+ armazenamento) | 2,50 | não verificado | [29] |
| Google gemini-3.8-flash | 0,75 até 31-dez-2026; 1,50 a partir de 2027 | 0,075 / 0,15 | 3,75 / 7,50 | não verificado | [29] |
| Google gemini-3.1-pro-preview | 2,00 (≤200k) | 0,20 | 12,00 | não verificado | [29] |
| DeepSeek deepseek-flash (pico / fora de pico) | 0,30 / 0,15 | 0,006 / 0,003 | 1,20 / 0,60 | "JSON Output" suportado | [31] |
| DeepSeek deepseek-v4-pro (pico / fora de pico) | 1,32 / 0,66 | 0,044 / 0,022 | 3,96 / 1,98 | "JSON Output" suportado | [31] |

Outros fatos: modelos Claude atuais têm contexto de 1M e "Comparative latency": Haiku 5.5 "Fastest", Sonnet 5.5 "Fast", Opus 5.5 "Moderate"; pensamento adaptativo, "always on" no Opus 5.5 [23]. Lote (Batch) dá 50% de desconto [11], inútil para rádio em tempo real. Streaming: documentado no Claude Code [2]; na API Anthropic, OpenAI, Gemini e DeepSeek **não reverificado nesta consulta**. Latência típica em milissegundos: **nenhuma fonte oficial lida publica números**; precisa de medição (seção 6). O tokenizer dos modelos Claude 4.7+ gera ~30% mais tokens para o mesmo texto [11] — já embutido nas premissas abaixo.

**Estimativa de custo (premissas explícitas, não medidas):** uma chamada = 1.500 tokens de prefixo estático (instruções do papel + regras de fraseologia, cacheado) + 1.500 tokens dinâmicos (estado do voo, ações permitidas, últimas transmissões) + 300 tokens de saída (JSON + pensamento curto). Voo completo = 60 chamadas ATC + 60 PM = 120 chamadas. Escrita de cache amortizada e ignorada.

| Modelo | Por chamada | Voo (120 chamadas) |
|---|---|---|
| Haiku 5.5 com cache | 1.500×0,10 + 1.500×0,01 + 300×0,50 → ≈ US$ 0,00032 | ≈ US$ 0,04 |
| Haiku 5.5 sem cache (3.000 tokens) | ≈ US$ 0,00045 | ≈ US$ 0,05 |
| Sonnet 5.5 com cache | ≈ US$ 0,0062 | ≈ US$ 0,74 |
| Opus 5.5 com cache | ≈ US$ 0,0123 | ≈ US$ 1,48 |
| Roteamento 90% Haiku / 10% Sonnet | — | ≈ US$ 0,11 |
| gemini-3.8-flash (preço 2026) | ≈ US$ 0,0024 | ≈ US$ 0,29 |
| deepseek-flash (pico) | ≈ US$ 0,0008 | ≈ US$ 0,10 |

Se o pensamento gerar 1.000 tokens de saída em vez de 300, o custo de saída ~triplica (Haiku: voo ≈ US$ 0,08). Mesmo no pior caso razoável, o custo de API por voo fica abaixo de US$ 2 com Opus e de US$ 0,15 com Haiku. Valor mínimo de prompt cacheável **não verificado** nesta consulta (por isso a linha "sem cache").

Categoria: `DOCUMENTADO` (preços) / estimativa. Evidências [11][14][23][29][30][31]. Confiança: alta (preços), média (estimativa).

### R05-Q14 — Modelos locais (Ollama, LM Studio, llama.cpp)

| Ferramenta | Interface | Saída estruturada | Observações oficiais |
|---|---|---|---|
| Ollama | API própria + compatível com OpenAI | `format` com JSON Schema; "Structured outputs work through the OpenAI-compatible API via `response_format`"; não suportado no Ollama cloud [26] | Contexto padrão 4096 tokens; modelo fica 5 min na memória (`keep_alive`, `0` descarrega); `ollama ps` mostra "100% GPU" / "CPU/GPU" [32] |
| LM Studio | Servidor compatível com OpenAI em `http://localhost:1234/v1`, CLI `lms` | `response_format` `json_schema`; GGUF via gramática do llama.cpp; "Not all models are capable of structured output, particularly LLMs below 7B parameters" [27] | Requisitos Windows: AVX2; "At least 16GB of RAM is recommended"; "at least 4GB of dedicated VRAM is recommended" [33] |
| llama.cpp (`llama-server`) | "OpenAI API compatible chat completions, responses, and embeddings routes" | `--json-schema`, `--grammar`, `json_schema` por requisição [28] | `-ngl` controla camadas na VRAM; `--fit` ajusta ao dispositivo com margem padrão de 1024 MiB [28] |

Modelos candidatos com suporte a ferramentas no catálogo do Ollama (tamanhos listados): qwen3 (4b, 8b, 14b), qwen3.5 (4b, 9b), gemma4 (e4b, 12b), llama3.1 (8b), granite4.1 (8b), phi4-mini (3.8b), mistral-small3.2 (24b) [34]. Qualidade em fraseologia aeronáutica e em português **não avaliada**.

Requisitos de VRAM por modelo: **nenhuma fonte oficial lida dá números por modelo**. Estimativa grosseira não verificada: um modelo de 7–9B quantizado em 4 bits ocupa algo como 5–7 GB com contexto pequeno; 12–14B, ~8–11 GB. O MSFS 2020 compete pela mesma GPU; Ollama alerta que novos modelos "must be able to completely fit in VRAM" para carga simultânea [32] e, se não couberem, vão parcialmente para CPU (mais lento). **Viabilidade ao lado do simulador só pode ser medida no computador real** (preferir modelo pequeno, contexto curto, ou CPU/segunda GPU).

Categoria: `DOCUMENTADO` (interfaces) / `POSSÍVEL` (uso no projeto). Simulador: depende de teste com MSFS 2020 em execução. Evidências [26][27][28][32][33][34]. Confiança: alta (interfaces), baixa (desempenho).

### R05-Q15 — Camada AI Provider Manager

- **Bibliotecas .NET existentes:** `Microsoft.Extensions.AI` define `IChatClient` e oferece middleware de "automatic function tool invocation, telemetry, and caching" [35]; o SDK oficial C# da Anthropic tem "IChatClient integration" [13]. Ollama, LM Studio, llama.cpp e (não verificado nesta consulta) DeepSeek falam o formato OpenAI, o que permite **um único cliente compatível com OpenAI** para todos os locais [26][27][28].
- **Proposta (mínima, alinhada ao Ponytail):** não criar abstração própria de transporte; usar `IChatClient` como contrato de baixo nível e escrever só uma **camada fina de política** (o AI Provider Manager) que: escolhe provedor/modelo por **tarefa** (`AtcPhraseology`, `PmChat`, `IntentParse`, `Briefing`); aplica timeout, tentativas, orçamento e limite de taxa; registra tokens/latência; e faz fallback. Um adaptador `ClaudeCodeCliChatClient` (processo externo) fica opcional, desligado por padrão.
- **Seleção barato × avançado:** Haiku 5.5 (ou local) para interpretação de transmissões e respostas de rotina; Sonnet 5.5 sob demanda para briefing, situações anormais ou quando a validação rejeitar duas vezes. ATC e PM **não precisam** de modelos diferentes; podem compartilhar modelo com prompts e contextos separados.
- **Fallback:** cadeia configurável (ex.: Claude API → local → contingência determinística), com disjuntor por provedor (abre após N falhas, reabre após tempo). Erros classificados por código (ver seção 4). O 429 de teto de gasto da Anthropic não tem `retry-after` e não deve ser re-tentado [15].
- **Cache:** do lado do provedor, prefixo estático por papel com `cache_control` [11]; do lado do app, cache só de respostas deterministas repetitivas (ex.: ATIS montado) — não cachear respostas de rádio dependentes de estado.
- **Orçamento:** teto de gasto no Console (organização/workspace) [15] + contador local por voo/mês a partir de `usage` das respostas.
- **Modo sem internet:** local ou contingência determinística; a interface indica o modo ativo.
- **Contingência determinística:** o ATC Engine já decide a ação; um gerador de frases-modelo (templates por tipo de ação e controlador) produz a transmissão sem IA. O PM degrada para avisos pré-definidos.

Categoria: `DOCUMENTADO` (bibliotecas) / `POSSÍVEL` (projeto). Evidências [11][13][15][26][27][28][35]. Confiança: média-alta.

### R05-Q16 — Arquitetura dos agentes ATC AI e PM AI

Proposta:
- **Chamadas sem estado por turno.** Cada chamada leva: prefixo estático do papel (cacheado) + bloco dinâmico gerado do Flight State compartilhado (posição, fase, frequência sintonizada, controlador ativo, autorizações, restrições, últimas N transmissões resumidas) + a transmissão a interpretar + a **lista fechada de ações permitidas** que o ATC Engine calculou. Nenhum histórico mantido pelo provedor; o histórico é estado do app. Isso evita deriva de sessão, compactação imprevisível e consumo crescente, e é o que a própria Anthropic sugere como mais robusto [24].
- **Separação de papéis:** dois "perfis de agente" (prompt, esquema de saída, ações permitidas, permissões) sobre o mesmo `IChatClient`. O ATC AI só vê o controlador ativo e suas ações; o PM AI vê o estado do cockpit e pode **propor** uma transmissão, que entra no mesmo pipeline de rádio como se fosse do piloto (respeitando a frequência sintonizada). Os modelos nunca conversam diretamente entre si; a comunicação é por eventos do Flight Session Manager.
- **Minimizar tokens/latência:** prefixo estático idêntico entre chamadas (cache); estado em formato compacto (chave=valor), sem dados irrelevantes à fase; saída JSON curta; esforço/pensamento baixo onde a API permitir (`--effort`/parâmetro `effort` [9][23]); Haiku 5.5 por padrão; streaming só se o TTS puder começar antes do JSON completo (exigiria separar o campo de transmissão — avaliar com R06).
- **Sessões persistentes** (Claude Code `--resume` ou SDK) só fariam sentido na rota experimental; não são necessárias.

Categoria: `POSSÍVEL`. Evidências [9][23][24]. Confiança: média-alta.

### R05-Q17 — Defesas contra injeção de instruções e alucinação

- **Dados não são instruções:** transcrição de voz, nomes de aeroportos/taxiways vindos do cenário e callsigns de tráfego externo entram em campos delimitados e rotulados como dados; o prompt instrui a ignorar ordens contidas neles. Sanitizar (comprimento máximo, caracteres permitidos) nomes vindos de addons antes de entrar no prompt.
- **Sem ferramentas para o modelo:** o modelo não executa nada; devolve JSON. No Claude Code, `--tools ""` [9]; na API, sem `tools`.
- **Saída restrita:** JSON Schema com `enum` para `action_code` e `controller_id` montados a partir do que o ATC Engine permitiu; decodificação restrita na API Anthropic [14] e nos locais por gramática/schema [26][27][28]. `additionalProperties: false`.
- **Validação determinística após a resposta:** ação ∈ permitidas; frequência, pista, taxiway, altitude e rotas citadas no texto ∈ valores fornecidos pelo motor (extração por regex/tokenização e comparação); callsign correto; sem texto fora da fraseologia (filtro de prefixos como "Claro", markdown, emojis). Falhou → não transmite; tenta 1 vez com o erro; falhou de novo → contingência determinística (master prompt, seção 11).
- **Readback** verificado pelo motor, não pela IA.
- **Registro** de entrada/saída/validação para diagnóstico (sem dados pessoais, fora do repositório).

Categoria: `POSSÍVEL`. Evidências [9][14][26][27][28]. Confiança: média-alta.

### R05-Q18 — Tabela comparativa final e recomendação

Ver seção 3.

## 3. Alternativas comparadas e recomendação

### 3.1 Decisão: mecanismo de acesso à IA

| Alternativa | Permissão (texto oficial) | Custo recorrente | Limites | Latência | Complexidade (Opus 5.5) | Manutenção | Riscos principais |
|---|---|---|---|---|---|---|---|
| **A. Claude Pro via `claude -p` (assinatura)** | Ambígua; leitura conservadora: fora do "ordinary use" [1][5] | Zero adicional (já pago) | 5 h + semanal, sem números, compartilhado com chat [7] | Processo por turno + laço de agente; não medida | Média (processo, parsing NDJSON, diretório isolado) | Alta (CLI muda muito; `--bare` virará padrão [2]) | Suspensão da conta [5]; quebra por mudança de padrão; bloqueio no meio do voo |
| **B. Agent SDK com login da assinatura** | Não permitido para produtos sem aprovação [3]; ambíguo para uso próprio | Zero adicional | Idem A | Idem A | Alta (Python/TS ao lado de C#) | Alta | Idem A + dependência de runtime extra |
| **C. Claude API com chave própria** | Permitido sob Commercial Terms [3][12] | ≈ US$ 0,04–0,11/voo (estimativa) | Tier Start: 4.000 RPM Haiku 5.5 [15] | Haiku "Fastest" [23]; sem número oficial | Baixa (SDK C# oficial + `IChatClient`) [13] | Baixa | Custo variável (controlável por teto [15]); dependência de internet |
| **D. Créditos de API do Max/Ultra** | Explicitamente permitido; cobre API e Agent SDK [16] | Plano Max US$ 100/mês (Pro não elegível) | Créditos expiram mensalmente [16] | Idem C | Idem C | Baixa | Só vale se o proprietário já quiser o Max |
| **E. Codex CLI com ChatGPT** | Ambígua; OpenAI recomenda chave para automação [18][19][20] | Zero adicional se já assina | 5 h + semanal, sem números [19b] | Processo por turno; não medida | Média | Alta | Mesmos de A |
| **F. Gemini CLI com Google AI Pro** | Ambígua; proíbe acesso por software de terceiros aos serviços [22] | Zero adicional se já assina | Não verificado | Não medida | Média | Alta | Mesmos de A |
| **G. OpenAI / Gemini / DeepSeek API** | Permitido sob termos de API | Semelhante a C (tabela R05-Q13) | Não verificado nesta consulta | Não medida | Baixa (compatível OpenAI) | Baixa | Gemini gratuito usa dados [21]; DeepSeek: termos não lidos nesta consulta |
| **H. Modelo local (Ollama/LM Studio/llama.cpp)** | Sem restrição de provedor (licença do modelo a verificar caso a caso) | Zero (energia/hardware) | Memória/GPU | Depende da GPU; disputa com MSFS | Baixa (compatível OpenAI) | Média (modelos, quantização) | Qualidade menor; impacto no FPS do simulador não medido |
| **I. Contingência determinística** | — | Zero | — | Mínima | Baixa | Baixa | Fala menos natural |

### 3.2 Recomendação para o uso pessoal descrito (proposta)

1. **Principal: C — Claude API com chave própria**, Haiku 5.5 por padrão e Sonnet 5.5 sob demanda, com teto de gasto configurado no Console. É a opção com permissão textual clara, menor complexidade em C#, saída estruturada garantida e custo estimado de centavos por voo. A assinatura Pro **não** é a primeira opção porque a documentação não a autoriza para este uso; conforme o master prompt (seção 8.1), "se não for permitido, não tente contornar": apresenta-se a alternativa mais próxima.
2. **Fallback: H — modelo local** via servidor compatível com OpenAI, seguido de **I — contingência determinística** (obrigatória de qualquer forma).
3. **Opcional:** se o proprietário migrar para Max/Ultra por outros motivos, **D** torna a opção C "coberta pela assinatura" de forma explícita [16].
4. **Rota A (Pro via `claude -p`):** só como adaptador `EXPERIMENTAL`, desligado por padrão, não exposto como recurso do código público, e somente depois de confirmação por escrito da Anthropic sobre o caso de uso. Mesmo assim, usar `--system-prompt`, `--tools ""`, `--max-turns 1`, `--no-session-persistence` e diretório de trabalho isolado.
5. ATC e PM no mesmo modelo, com perfis separados; modelos distintos só se a medição mostrar ganho.

### 3.3 Decisão: biblioteca da camada de provedores

| Alternativa | Complexidade | Dependências | Cobertura | Risco |
|---|---|---|---|---|
| `Microsoft.Extensions.AI` (`IChatClient`) + SDK Anthropic C# + cliente OpenAI-compatível | Baixa | 2–3 pacotes oficiais | Anthropic, locais, OpenAI-compat | Evolução da API das bibliotecas |
| Interface própria + HTTP puro | Média | Nenhuma | Total, mas tudo à mão | Mais código para testar |
| Frameworks de orquestração maiores | Alta | Muitas | Ampla | Excesso de abstração (contra Ponytail) |

Proposta: a primeira linha. Versões e compatibilidade com o .NET escolhido na R08 precisam ser confirmadas.

## 4. Propostas de contratos e interfaces

Tudo nesta seção é **PROPOSTA**.

### 4.1 Interface do AI Provider Manager (pseudocódigo)

```
interface IAiProviderManager {
  Task<AiResult> CompleteAsync(AiTask task, AiRequest request, CancellationToken ct);
  ProviderStatus GetStatus();            // provedor ativo, disjuntores, modo offline
  event EventHandler<AiCallRecord> CallCompleted;   // tokens, latência, custo estimado, erro
}

enum AiTask { AtcTransmission, PmConversation, IntentParse, Briefing }

record AiRequest(
  string RoleProfileId,          // "atc" | "pm"
  string StaticPrefixVersion,    // para cache e auditoria
  string DynamicContext,         // gerado do Flight State
  string InputText,              // transcrição ou pedido, marcado como dado
  JsonSchema OutputSchema,       // com enums das ações permitidas
  TimeSpan Timeout);

record AiResult(bool Ok, JsonElement? Output, AiErrorCode? Error,
                string ProviderId, string ModelId, int InputTokens,
                int CachedTokens, int OutputTokens, TimeSpan Latency);
```

### 4.2 Esquema de resposta do ATC (JSON Schema, resumido)

```json
{
  "type": "object",
  "additionalProperties": false,
  "required": ["controller_id", "frequency_khz", "recipient_callsign",
               "response_type", "action_code", "transmission_text"],
  "properties": {
    "controller_id":      {"type": "string", "enum": ["<preenchido pelo motor>"]},
    "frequency_khz":      {"type": "integer", "enum": ["<frequência ativa>"]},
    "recipient_callsign": {"type": "string", "enum": ["<callsign do usuário>"]},
    "response_type":      {"type": "string", "enum": ["instruction", "clearance", "information", "say_again", "unable"]},
    "action_code":        {"type": "string", "enum": ["<ações permitidas pelo ATC Engine>"]},
    "action_params_ref":  {"type": "string", "enum": ["<ids de parâmetros fornecidos pelo motor>"]},
    "transmission_text":  {"type": "string"},
    "confidence":         {"type": "string", "enum": ["high", "low"]}
  }
}
```

Somente `transmission_text` vai para TTS/transcrição (master prompt, seção 11). `next_state` **não** vem da IA: o ATC Engine o calcula a partir de `action_code`. Limitação conhecida: a saída estruturada da Anthropic não aceita `oneOf`, `not` nem esquemas recursivos [14].

### 4.3 Códigos de erro

`Timeout`, `RateLimited` (com `retry-after`), `SpendCapReached` (não re-tentar), `QuotaExhausted` (assinatura), `AuthFailed`, `ProviderUnavailable`, `InvalidOutput` (schema), `ValidationRejected` (regras do motor), `Refused`, `OfflineNoProvider`.

### 4.4 Regras de validação (pipeline)

1. JSON válido e conforme schema → senão `InvalidOutput`.
2. `action_code` ∈ ações permitidas; `controller_id` = controlador ativo na frequência sintonizada.
3. Todo número/identificador aeronáutico em `transmission_text` ∈ conjunto fornecido pelo motor.
4. Filtro de fraseologia: sem prefixos conversacionais, markdown, emojis, aspas, texto fora do padrão.
5. Falha → 1 nova tentativa com motivo; nova falha → template determinístico + registro.

### 4.5 Eventos

`AiCallStarted`, `AiCallCompleted(AiCallRecord)`, `AiProviderDegraded(providerId, reason)`, `AiFallbackActivated(from, to)`, `AiBudgetThresholdReached(percent)`, `AiOfflineModeChanged(bool)`.

### 4.6 Configuração (sem segredos no repositório)

Provedor e modelo por `AiTask`, temperatura, `max_output_tokens`, esforço, timeout, tentativas, ordem de fallback, teto de custo por voo/mês, URL do servidor local. Chaves: variável de ambiente ou Windows Credential Manager, nunca em arquivo versionado. Nome de módulo proposto adicional: nenhum; tudo cabe em **AI Provider Manager**, **ATC Agent**, **PM Agent** e **Configuration Manager**.

## 5. Observações sobre os requisitos

- **Master prompt 8 / 8.1 ("primeira opção é utilizar minha assinatura Claude Pro"):** a condição "desde que exista uma forma tecnicamente funcional e permitida" **não está satisfeita na documentação atual**: técnica existe; permissão não está escrita. Requisito parcialmente inviável até confirmação da Anthropic.
- **Master prompt 8 ("O projeto não será publicado ... ou distribuído"):** conflita com o repositório público (R-07). A análise considerou os dois fatos (R05-Q11).
- **Master prompt 8.5 ("Assinatura oficial, quando permitida"):** manter o slot na arquitetura é barato; o adaptador fica desligado por padrão.
- **Master prompt 8.3 (configurar "Temperatura"):** nos modelos Claude atuais o pensamento é adaptativo e controlado por esforço [23]; parâmetros de amostragem podem não se aplicar a todos os modelos (não verificado em detalhe). Sugere-se tratar parâmetros por capacidade do modelo (exibir só os suportados).
- **Master prompt 11:** viável com saída estruturada + validação; requisito derivado: "nenhuma transmissão sem passar pelo validador".
- **Requisitos derivados sugeridos:** (RD-1) o app funciona sem nenhum provedor (contingência determinística); (RD-2) teto de gasto obrigatório antes de habilitar provedor pago; (RD-3) credenciais nunca em arquivos do projeto; (RD-4) indicador visível do provedor/modo ativo; (RD-5) medição de latência ponta a ponta por provedor (Q-07) antes de fixar padrões.

## 6. Riscos, incertezas e o que não foi verificado

- **Contratual (Anthropic):** a interpretação de "ordinary use", "products or services" e "explicitly permit it" não pôde ser resolvida pelos textos; a única via para certeza é consulta direta à Anthropic. Termos de consumidor lidos: vigência 8-out-2025 [5]; Política de Uso: 12-nov-2026 [17].
- **Commercial Terms:** dizem "Services under these Terms are not for consumer use" [12]. Uma pessoa física que cria conta no Console aceita esses termos como "Customer"; não encontrei texto que impeça uso pessoal sob eles, mas também não há texto que o trate expressamente. Ambíguo; baixo risco prático.
- **Limites quantitativos** das assinaturas (Anthropic, OpenAI, Google): não publicados.
- **Latência:** nenhuma medição; nenhuma fonte oficial com números. Depende de teste local (relaciona-se com Q-07 e R06).
- **Convivência de modelo local com MSFS 2020 na GPU:** só verificável com o simulador em execução.
- **Não verificado nesta consulta:** streaming e saída estruturada das APIs OpenAI, Gemini e DeepSeek (exceto "JSON Output" do DeepSeek); compatibilidade OpenAI do DeepSeek; termos de uso do DeepSeek; valor mínimo de prompt cacheável; suporte a `temperature` nos modelos Claude 5.5; pacote .NET oficial da OpenAI; outros provedores (Mistral, xAI etc.).
- **Antigravity CLI (Google):** aparece só em fóruns comunitários (discuss.ai.google.dev) nas buscas; não li página oficial. Não usar como base.
- **Páginas que não abriram:** artigo de suporte "About Claude's Pro plan usage" (support.claude.com/en/articles/8324991…) retornou 404 em 2026-11-16 (as duas URLs tentadas); substituído pelo artigo 11145838 [7] e pela página de preços [10]. `developers.openai.com/codex/*` redirecionou (308) para `learn.chatgpt.com`, que foi lido [18][19]; `ai.google.dev/gemini-api/*` redirecionou (301) para `aistudio.google.com/docs/*`, lido [21][29]. A página de preços da OpenAI em openai.com não trazia preços por token; usada a de developers.openai.com [30].
- **Leituras de 2026-11-16 não reconfirmadas em 2026-12-07:** página de custos do Claude Code [25] (nota sobre `/usage`, "You can't turn off thinking...", "Claude Code sends your full conversation with every request"). O restante das fontes Anthropic citadas foi relido em 2026-12-07.
- **Divergência entre fontes:** a página de headless mudou entre 16-nov e 7-dez (ex.: nota do `--bare` passou a dizer "that don't need hooks"; a frase sobre reduzir tempo de inicialização foi lida em 16-nov). Indica alta taxa de mudança da documentação — reconferir antes de implementar.
- **Registro vindo da frente R02 (não pesquisado aqui):** o EULA do SDK do MSFS teria uma cláusula 1.7 sobre uso do SDK para "IA ou aprendizado de máquina". Se confirmada, pode afetar o envio de dados obtidos via SDK/SimConnect a provedores de IA (inclusive APIs externas) — o arquiteto-chefe vai conferir a cláusula separadamente; a recomendação desta frente deve ser revista à luz dessa leitura.
- **Licenças de pesos de modelos locais:** não verificadas modelo a modelo.

## 7. Fontes

Todas oficiais, salvo indicação. Data da consulta: 2026-12-07, salvo indicação.

1. Claude Code — Legal and compliance · https://code.claude.com/docs/en/legal-and-compliance · 2026-12-07 (também lida em 2026-11-16) · oficial
2. Claude Code — Run Claude Code programmatically (headless) · https://code.claude.com/docs/en/headless · 2026-12-07 (também 2026-11-16) · oficial
3. Claude Agent SDK — Overview · https://code.claude.com/docs/en/agent-sdk/overview · 2026-12-07 · oficial
4. Claude Code — Authentication · https://code.claude.com/docs/en/authentication · 2026-12-07 · oficial
5. Anthropic — Consumer Terms of Service (vigência 8-out-2025) · https://www.anthropic.com/legal/consumer-terms · 2026-12-07 · oficial
6. Claude Agent SDK — Quickstart · https://code.claude.com/docs/en/agent-sdk/quickstart · 2026-11-16 · oficial
7. Claude Help Center — Using Claude Code with your Pro or Max plan · https://support.claude.com/en/articles/11145838-using-claude-code-with-your-pro-or-max-plan · 2026-12-07 · oficial
8. Claude Help Center — Usage credits for paid Claude plans · https://support.claude.com/en/articles/12429409-extra-usage-for-paid-claude-plans · 2026-12-07 · oficial
9. Claude Code — CLI reference · https://code.claude.com/docs/en/cli-reference · 2026-12-07 · oficial
10. Claude — Pricing (planos) · https://claude.com/pricing · 2026-12-07 · oficial
11. Claude Platform — Pricing · https://platform.claude.com/docs/en/about-claude/pricing · 2026-12-07 · oficial
12. Anthropic — Commercial Terms of Service (vigência 17-jun-2025) · https://www.anthropic.com/legal/commercial-terms · 2026-12-07 · oficial
13. Claude Platform — SDKs, CLI, and libraries · https://platform.claude.com/docs/en/cli-sdks-libraries/overview · 2026-12-07 · oficial
14. Claude Platform — Structured outputs · https://platform.claude.com/docs/en/build-with-claude/structured-outputs · 2026-12-07 · oficial
15. Claude Platform — Rate limits · https://platform.claude.com/docs/en/api/rate-limits · 2026-12-07 · oficial
16. Claude Platform — API credits for Max, Ultra, and Team plans · https://platform.claude.com/docs/en/about-claude/api-credits-for-subscribers · 2026-12-07 · oficial
17. Anthropic — Usage Policy (vigência 12-nov-2026) · https://www.anthropic.com/legal/aup · 2026-11-16 (data de vigência lida nessa data) · oficial
18. OpenAI Codex — Authentication · https://learn.chatgpt.com/docs/auth (redirecionado de developers.openai.com/codex/auth) · 2026-12-07 · oficial
19. OpenAI Codex — Non-interactive mode · https://learn.chatgpt.com/docs/non-interactive-mode (redirecionado de developers.openai.com/codex/noninteractive) · 2026-12-07 · oficial
19b. OpenAI Help Center — Using Codex with your ChatGPT plan · https://help.openai.com/en/articles/11369540 · 2026-12-07 · oficial
20. OpenAI — Terms of Use (vigência 1-jan-2026) · https://openai.com/policies/row-terms-of-use/ · 2026-12-07 · oficial
21. Google — Gemini API Additional Terms of Service (vigência 23-mar-2026) · https://aistudio.google.com/docs/terms (redirecionado de ai.google.dev/gemini-api/terms) · 2026-12-07 · oficial
22. Gemini CLI — License, Terms of Service, and Privacy Notices · https://raw.githubusercontent.com/google-gemini/gemini-cli/main/docs/resources/tos-privacy.md · 2026-12-07 · repositório oficial
22b. Gemini CLI — Authentication setup · https://raw.githubusercontent.com/google-gemini/gemini-cli/main/docs/get-started/authentication.mdx · 2026-12-07 · repositório oficial
23. Claude Platform — Models overview · https://platform.claude.com/docs/en/about-claude/models/overview · 2026-12-07 · oficial
24. Claude Agent SDK — Work with sessions · https://code.claude.com/docs/en/agent-sdk/sessions · 2026-11-16 · oficial
25. Claude Code — Manage costs effectively · https://code.claude.com/docs/en/costs · 2026-11-16 (não reconfirmada) · oficial
26. Ollama — Structured outputs · https://docs.ollama.com/capabilities/structured-outputs · 2026-12-07 · oficial
27. LM Studio — Structured output (OpenAI compat) · https://lmstudio.ai/docs/developer/openai-compat/structured-output · 2026-12-07 · oficial
28. llama.cpp — server README · https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md · 2026-12-07 · repositório oficial
29. Google AI Studio — Gemini API pricing · https://aistudio.google.com/docs/pricing (redirecionado de ai.google.dev/gemini-api/docs/pricing) · 2026-12-07 · oficial
30. OpenAI API — Pricing · https://developers.openai.com/api/docs/pricing · 2026-12-07 · oficial
31. DeepSeek API — Models & Pricing · https://api-docs.deepseek.com/quick_start/pricing · 2026-12-07 · oficial
32. Ollama — FAQ · https://docs.ollama.com/faq · 2026-12-07 · oficial
33. LM Studio — System requirements · https://lmstudio.ai/docs/app/system-requirements · 2026-12-07 · oficial
34. Ollama — Model library · https://ollama.com/library · 2026-12-07 · oficial (catálogo)
35. Microsoft Learn — Microsoft.Extensions.AI libraries · https://learn.microsoft.com/en-us/dotnet/ai/microsoft-extensions-ai · 2026-12-07 · oficial
36. Google AI Developers Forum — tópicos sobre Antigravity CLI e assinatura (ex.: https://discuss.ai.google.dev/t/can-a-third-party-desktop-app-run-the-official-antigravity-cli-with-the-user-s-own-google-ai-pro-ultra-subscription/190447) · 2026-12-07 · comunidade (só visto em resultado de busca; não usado como base)
