# 09 — Integração com provedores de IA

## 1. Cabeçalho

- **Estado:** v1 (Fase 0, consolidação C2, 2026-12-10), escrito pelo arquiteto-chefe. Documento técnico sem código de aplicação. Contratos comuns de `02_SYSTEM_ARCHITECTURE.md` não são alterados; pendências na seção 8.
- **Módulo dono:** AI Provider Manager (02 §2, linha 10).
- **Fontes:** `R05_AI_PROVIDERS.md` (principal: §1, §2 Q01–Q18, §3, §4, §6); ADR-0008 (**proposta — decisão do proprietário**: este documento funciona com qualquer provedor configurado), ADR-0003, ADR-0009, ADR-0012, ADR-0014, ADR-0018; R-07 e R-09 (`docs/RISKS_AND_OPEN_QUESTIONS.md`). Frases contratuais decisivas da Anthropic reconferidas pelo arquiteto-chefe em 2026-12-07 (ADR-0008).
- **Convenções:** preços e termos **na data da consulta do R05 (2026-12-07)**; mudam com frequência e devem ser reconferidos antes de implementar. Limiar sem fonte = "a definir após medição". Categorias do R05 preservadas.
- **Requisitos cobertos (57; seção 9):** FR-013; NFR-015, NFR-016, NFR-031; DATA-057; AI-004, AI-021 a AI-069; SEC-001, SEC-002.

### 1.1 Princípios

1. **A lógica de voo não depende de provedor** (AI-040, AI-059): ATC Engine, banco e estado funcionam sem nenhum modelo; a IA só interpreta e redige (ADR-0003).
2. **Nada que contorne termos** (SEC-001, SEC-002): sem engenharia reversa de autenticação, captura de cookies ou tokens de sessão, raspagem de interface web. Só mecanismos oficialmente documentados.
3. **Contingência determinística sempre presente** (AI-069): sem provedor, o turno usa gramática restrita e gabaritos (doc 08 §3.12).
4. **Credenciais fora do repositório** (R-07): chaves só no `ICredentialStore` (DPAPI/Credential Manager, doc 15), nunca em arquivo versionado, log ou contexto do modelo.

## 2. Módulo dono: AI Provider Manager

- **Responsabilidade.** Camada fina de **política** sobre clientes de modelo: escolher provedor e modelo por tarefa; aplicar timeout, tentativas, disjuntor, limite de taxa e orçamento; registrar tokens, custo estimado e latência; executar fallback até a contingência; informar o modo ativo (online, local, contingência) ao Flight State e à UI (R05 §2 Q15).
- **Entradas.** `AiRequest` dos agentes (doc 08); configuração por tarefa (Configuration Manager, `user_data.db`, DATA-057); credenciais pelo `ICredentialStore`; estado da rede.
- **Saídas.** `AiResult`; eventos de 3.6; seção `ai` do Flight State (02 §5).
- **Dependências (só via `Contracts`).** `IChatClient` (`Microsoft.Extensions.AI`) como contrato de transporte; `ICredentialStore`; `IConfigurationProvider`. Adaptadores concretos (3.3) ficam atrás de `IChatClient` e são montados no Composition Root.
- **Interfaces.** `IAiProviderManager` (3.2).
- **Eventos publicados.** `AiCallStarted`, `AiCallCompleted`, `AiProviderDegraded`, `AiProviderRecovered`, `AiFallbackActivated`, `AiBudgetThresholdReached`, `AiOfflineModeChanged`.
- **Eventos consumidos.** Parada de emergência (doc 15): cancela chamadas em curso e recusa novas.
- **Dados usados.** Configuração e contadores de consumo em `user_data.db`; nenhum dado do simulador além do que o agente pôs no `AiRequest`.
- **Tratamento de falhas.** Ver 3.4 (classificação de erros e fallback).

## 3. Contratos técnicos

### 3.1 Mecanismos de acesso (R05, tabela inicial)

| Mecanismo | Termos | Autenticação documentada | Uso neste projeto |
|---|---|---|---|
| Assinatura Claude (Pro) via Claude Code CLI (`claude -p`) | Consumer Terms | OAuth da assinatura, `CLAUDE_CODE_OAUTH_TOKEN` | **Adaptador experimental, desligado por padrão** (ADR-0008, proposta); permissão para este uso não está escrita e há texto contrário (ADR-0008) |
| Claude Agent SDK com login da assinatura | Commercial Terms | documentado só com chave de API para produtos | não usado |
| Claude API com chave própria | Commercial Terms | chave do Claude Console | **principal proposto** (ADR-0008) |
| Créditos de API dos planos Max/Ultra | explicitamente cobrem API e Agent SDK | chave | equivalente ao anterior, se o proprietário tiver esses planos |
| OpenAI, Google Gemini, DeepSeek e outras APIs | termos de API de cada um | chave | adaptadores alternativos (AI-033 a AI-038) |
| CLIs de outras assinaturas (Codex, Gemini CLI) | ambíguos, como a rota Pro | conta | não usados (mesmo quadro de ambiguidade, R05 §2 Q12) |
| Modelo local (Ollama, LM Studio, llama.cpp) | licença de cada modelo | nenhuma | **fallback proposto** (AI-053 a AI-057) |
| Contingência determinística | — | — | sempre presente (AI-069) |

**Resposta às perguntas da seção 8.1 do master prompt:** R05 §2 Q01–Q10, resumidas no ADR-0008. A preferência do proprietário pela assinatura (AI-021 a AI-023) **não está satisfeita** pela documentação atual: tecnicamente funciona; a permissão não está escrita. Conforme o master prompt ("se não for permitido, não tente contornar"), o documento apresenta a alternativa mais próxima e mantém o slot da assinatura para quando houver confirmação.

### 3.2 `IAiProviderManager` (R05 §4.1)

```text
interface IAiProviderManager
    Task<AiResult> CompleteAsync(AiTask task, AiRequest request, CancellationToken ct)
    ProviderStatus GetStatus()                       # provedor ativo por tarefa, disjuntores, modo
    event EventHandler<AiCallRecord> CallCompleted   # tokens, latência, custo estimado, erro

enum AiTask { AtcTransmission, IntentParse, PmConversation, Briefing }
```

```json
{
  "AiRequest": {
    "roleProfileId": "atc|pm", "staticPrefixVersion": "atc-icao-en-v3",
    "staticPrefix": "…", "dynamicContext": "…", "inputText": "…",
    "outputSchema": { "$ref": "atc-agent-response/1 com enums do turno" },
    "timeoutMs": 4000, "maxOutputTokens": 400, "effort": "low"
  },
  "AiResult": {
    "ok": true, "output": { }, "errorCode": null,
    "providerId": "anthropic-api", "modelId": "claude-haiku-5-5",
    "inputTokens": 0, "cachedTokens": 0, "outputTokens": 0,
    "latencyMs": 0, "estimatedCostUsd": 0.0, "fallbackFrom": null
  }
}
```

- `timeoutMs` 4.000 é valor inicial proposto (R04 §2 situações), **a definir após medição** (Q-07).
- O manager **não** monta prompts: recebe prefixo e contexto prontos do agente (doc 08) e só aplica política.

### 3.3 Adaptadores (atrás de `IChatClient`)

| Adaptador | Base | Saída estruturada | Observações |
|---|---|---|---|
| `AnthropicApiClient` | SDK oficial C# `Anthropic` (13.18.0 na data do R05), integração `IChatClient` | decodificação restrita por JSON Schema (sem `oneOf`, `not` e esquemas recursivos) | cache de prefixo com `cache_control`; limites por cabeçalho e 429 com `retry-after`; 429 de teto de gasto **sem** `retry-after`, não retentar (R05 §2 Q15) |
| `OpenAiCompatibleClient` | cliente compatível com OpenAI | `response_format` com JSON Schema quando o servidor suportar | serve a Ollama (`format`/`response_format`), LM Studio (`http://localhost:1234/v1`), `llama-server` (`--json-schema`) e APIs compatíveis; streaming e saída estruturada de OpenAI/Gemini/DeepSeek **não reverificados** (R05 §6) |
| `ClaudeCodeCliClient` | processo externo `claude -p` | `--output-format json`, `--json-schema` (campo `structured_output`) | **experimental, desligado por padrão**; só depois de confirmação escrita da Anthropic; usar `--system-prompt`, `--tools ""`, `--max-turns 1`, `--no-session-persistence`, diretório de trabalho isolado; não depende de `--bare`, que não lê o login da assinatura e vai virar padrão do `-p` (R05 §1 item 4): risco de quebra |
| `TemplateFallback` | não chama modelo | — | sinaliza ao agente que use gramática restrita e gabarito (doc 08 §3.12) |

Compatibilidade de `Microsoft.Extensions.AI` e do SDK `Anthropic` com .NET 10 (ADR-0014): **a confirmar por compilação** (R08 segunda passada: SDK declara .NET Standard 2.0).

### 3.4 Seleção, fallback e erros

**Seleção por tarefa** (AI-051, AI-052; R05 §2 Q15): cada `AiTask` tem cadeia ordenada de (provedor, modelo). Proposta inicial, com ADR-0008 aceito:

| Tarefa | 1º | 2º | Último |
|---|---|---|---|
| `AtcTransmission`, `IntentParse` | Claude API, Haiku 5.5 | modelo local configurado | contingência |
| `PmConversation` | Claude API, Haiku 5.5 | modelo local | contingência (mensagens fixas) |
| `Briefing`, situações anormais, ou depois de duas rejeições do validador | Claude API, Sonnet 5.5 | Haiku 5.5 | contingência |

Com ADR-0008 recusado, a cadeia é a que o proprietário configurar; nada no código presume um provedor. ATC e PM podem usar o mesmo modelo com perfis separados; modelos distintos só se a medição mostrar ganho (AI-004, AI-052).

**Classificação de erros** (R05 §4.3, convertida ao prefixo `AI_`):

| Código | Causa | Ação |
|---|---|---|
| `AI_TIMEOUT` | sem resposta no prazo | próximo da cadeia |
| `AI_RATE_LIMITED` | 429 com `retry-after` | espera até o prazo se couber no turno; senão próximo |
| `AI_SPEND_CAP_REACHED` | teto de gasto atingido | **não retentar**; próximo; alerta |
| `AI_QUOTA_EXHAUSTED` | limite da assinatura (rota experimental) | desliga o adaptador até o reset; próximo |
| `AI_AUTH_FAILED` | credencial inválida ou ausente | desliga o adaptador; aviso de configuração |
| `AI_PROVIDER_UNAVAILABLE` | erro de rede ou 5xx | disjuntor; próximo |
| `AI_INVALID_OUTPUT` | não segue o esquema | devolve ao agente (o validador decide) |
| `AI_REFUSED` | recusa do modelo | próximo |
| `AI_OFFLINE_NO_PROVIDER` | sem rede e sem modelo local | contingência |
| `AI_STOPPED` | parada de emergência | nenhuma chamada nova |

**Disjuntor** por provedor: abre depois de N falhas seguidas, reabre em meia-abertura depois de um intervalo (N e intervalo: **a definir após medição**; valores iniciais propostos 3 falhas e 60 s). **Tentativas automáticas** (AI-048): no máximo 1 por provedor dentro do mesmo turno, além da nova tentativa do validador (doc 08 §3.6).

### 3.5 Configuração (AI-041 a AI-050, DATA-057)

Por tarefa, em `user_data.db` (ADR-0018), sem segredos:

| Parâmetro | Observação |
|---|---|
| Provedor e modelo (cadeia ordenada) | AI-041, AI-042, AI-058 |
| Chave de API | só o **nome** da credencial; o valor fica no `ICredentialStore` (AI-043) |
| Temperatura e demais parâmetros de inferência | exibidos **só se o modelo os suportar**: nos modelos Claude atuais o pensamento é adaptativo e controlado por esforço; parâmetros de amostragem podem não se aplicar (R05 §5) (AI-044, AI-046) |
| Esforço/pensamento | baixo por padrão nas tarefas de rádio (R05 §2 Q16) |
| Limite de resposta (`maxOutputTokens`) | AI-045 |
| Timeout e tentativas | AI-047, AI-048 |
| Contexto | **interpretação adotada para AI-049**: número de transmissões recentes e nível de detalhe do bloco dinâmico (doc 08 §3.2), não o histórico do provedor, porque as chamadas são sem estado |
| Teto de custo por voo e por mês; limiar de alerta | AI-050, AI-064 |
| URL do servidor local | AI-057 |

### 3.6 Custo, tokens, latência e limites

- **Registro por chamada** (`AiCallRecord`): provedor, modelo, tarefa, tokens de entrada, em cache e de saída, latência, custo estimado pela tabela de preços configurada (AI-065, AI-066, NFR-031).
- **Orçamento:** contador local por voo e por mês; ao atingir o limiar, `AiBudgetThresholdReached` e alerta; ao atingir o teto, o provedor pago sai da cadeia (cai para local ou contingência). Com a Claude API, configurar **também** o teto de gasto no Console (R05 §2 Q15) (AI-050, AI-064). Requisito derivado do R05: teto obrigatório antes de habilitar um provedor pago.
- **Limitação de requisições** (AI-062): no máximo uma chamada em curso por agente; fila curta por tarefa; respostas a transmissões antigas descartadas (doc 05 §10.3).
- **Rate limits** (AI-067): por `retry-after` e por cabeçalhos do provedor; sem cota pública nas assinaturas (R05 §2 Q07).
- **Cache** (AI-063): do lado do provedor, prefixo estático por papel com cache; do lado do aplicativo, só textos determinísticos repetidos (por exemplo, ATIS montado). Respostas de rádio dependentes de estado **não** são cacheadas.
- **Estimativa de custo** (R05 §2 Q13, premissas explícitas, não medidas; preços de 2026-12-07): com Haiku 5.5 ≈ US$ 0,04–0,05 por voo de 120 chamadas; roteamento 90% Haiku / 10% Sonnet ≈ US$ 0,11; Sonnet 5.5 ≈ US$ 0,74. Latência típica: **nenhuma fonte oficial publica números** — medir (V09-01, Q-07).

### 3.7 Modelos locais (AI-053 a AI-057)

| Servidor | Interface | Saída estruturada | Observação oficial (R05 §2 Q14) |
|---|---|---|---|
| Ollama | API própria e compatível com OpenAI | `format` com JSON Schema | contexto padrão 4.096 tokens; modelo fica 5 min em memória (`keep_alive`) |
| LM Studio | compatível com OpenAI em `localhost:1234/v1` | `response_format` `json_schema`; modelos abaixo de 7B podem não suportar | requisitos: AVX2; 16 GB de RAM e 4 GB de VRAM recomendados |
| llama.cpp (`llama-server`) | rotas compatíveis com OpenAI | `--json-schema`, `--grammar` | `-ngl` controla camadas na VRAM |

- **Convivência com o MSFS 2020 na mesma GPU: não verificada** (V09-02). Preferir modelo pequeno, contexto curto, CPU ou segunda GPU. Nenhuma fonte oficial dá VRAM por modelo; estimativa grosseira do R05 (7–9B em 4 bits ≈ 5–7 GB) é não verificada.
- Qualidade em fraseologia e em português dos modelos candidatos: **não avaliada**. Licença dos pesos verificada caso a caso antes do uso.

### 3.8 Modo sem internet e recuperação (AI-061, AI-068, NFR-015, NFR-016)

- Sem rede: cadeias pulam provedores de nuvem; modelo local, se houver; senão contingência. `AiOfflineModeChanged` e indicador na UI (requisito derivado do R05: indicador visível do modo ativo).
- Volta da rede: provedores reentram pelo disjuntor em meia-abertura; nenhuma transmissão antiga é reprocessada (doc 05 §14 item 2).

### 3.9 Eventos

| Evento | Payload |
|---|---|
| `AiCallStarted` | tarefa, provedor, modelo, `correlationId` do turno |
| `AiCallCompleted` | `AiCallRecord` |
| `AiProviderDegraded` / `AiProviderRecovered` | provedor, motivo (código `AI_`) |
| `AiFallbackActivated` | de, para, tarefa |
| `AiBudgetThresholdReached` | percentual, escopo (voo, mês) |
| `AiOfflineModeChanged` | `online`, `local`, `contingency` |

Nenhum evento carrega prompt, transcrição, chave ou resposta integral; o conteúdo vai, mascarado, só à auditoria local (doc 15).

### 3.10 Comparação e recomendação (R05 §3.1)

| Alternativa | Permissão (texto oficial) | Custo recorrente | Limites | Complexidade | Riscos principais |
|---|---|---|---|---|---|
| Claude Pro via `claude -p` | ambígua; leitura conservadora: fora do "ordinary use" | zero adicional | 5 h + semanal, sem números, compartilhado com o chat | média | suspensão da conta; quebra por mudança do CLI; bloqueio no meio do voo |
| Agent SDK com login da assinatura | não permitido para produtos sem aprovação; ambíguo para uso próprio | zero adicional | idem | alta | idem + runtime extra |
| **Claude API com chave própria** | permitido | ≈ US$ 0,04–0,11/voo (estimativa) | por tier e cabeçalhos | baixa (SDK C#) | custo variável (controlado por teto); internet |
| Créditos Max/Ultra | permitido explicitamente | plano Max US$ 100/mês | créditos mensais | baixa | só se o proprietário já quiser o plano |
| Outras APIs | permitido sob termos de API | semelhante | não verificados | baixa | termos do DeepSeek não lidos |
| **Modelo local** | sem restrição de provedor (licença do modelo) | zero | GPU/memória | baixa | qualidade menor; impacto no simulador não medido |
| Contingência | — | zero | — | baixa | fala menos natural |

**Recomendação (proposta do R05, ADR-0008, decisão do proprietário):** Claude API com chave própria como principal (Haiku 5.5, Sonnet 5.5 sob demanda, teto de gasto); modelo local como fallback; contingência sempre; assinatura Pro só como adaptador experimental depois de confirmação escrita da Anthropic.

## 4. Diagrama: cadeia de fallback

```mermaid
flowchart LR
    A[CompleteAsync tarefa] --> B{Parada de emergência?}
    B -- sim --> X[AI_STOPPED]
    B -- não --> C{Orçamento esgotado?}
    C -- sim --> L
    C -- não --> D{Rede disponível e disjuntor fechado?}
    D -- não --> L{Modelo local configurado e disponível?}
    D -- sim --> E[Provedor 1 da cadeia]
    E -- ok --> R[AiResult]
    E -- erro --> F{Erro retentável no turno?}
    F -- sim --> E
    F -- não --> G[Provedor seguinte da cadeia]
    G -- ok --> R
    G -- esgotou --> L
    L -- sim --> H[Modelo local] --> R
    L -- não --> T[AI_OFFLINE_NO_PROVIDER: contingência determinística]
```

## 5. Critérios de aceitação

| Funcionalidade | Critério | IDs |
|---|---|---|
| Independência de provedor | Com qualquer provedor desligado, voo de fixture completo (gabaritos) | AI-040, AI-059, AI-069 |
| Fallback | Dublê de provedor com timeout, 429, 5xx e teto: a cadeia segue a tabela de 3.4 | AI-060, AI-061, AI-067, NFR-016 |
| Teto de gasto | Provedor pago sai da cadeia ao atingir o teto; não há retentativa de `AI_SPEND_CAP_REACHED` | AI-050, AI-064 |
| Registro | Toda chamada gera `AiCallRecord` com tokens, latência e custo estimado | AI-065, AI-066, NFR-031 |
| Sem segredos | Nenhuma chave em arquivo versionado, log, evento ou contexto (teste de varredura) | AI-043, SEC-001 |
| Configuração | Cada parâmetro de 3.5 altera a chamada como documentado; parâmetros não suportados pelo modelo não são exibidos | AI-041 a AI-049 |
| Modo sem internet | Sem rede e sem modelo local, `AiOfflineModeChanged(contingency)` e turnos por gabarito | AI-068, NFR-015 |
| Adaptador experimental | Desligado por padrão; ligar exige ação explícita do usuário e mostra aviso de termos | AI-022 a AI-028, SEC-001, SEC-002 |

## 6. Itens a validar

| ID | Item | Fase |
|---|---|---|
| V09-01 | Latência real por provedor e modelo, ponta a ponta no turno (Q-07) | 3 |
| V09-02 | Modelo local ao lado do MSFS 2020: VRAM, quadros por segundo, latência | 3, 9 |
| V09-03 | Compatibilidade de `Microsoft.Extensions.AI` e do SDK `Anthropic` com .NET 10 | 1 |
| V09-04 | Termos de uso da Anthropic e do SDK do MSFS (R-09) reconferidos antes de habilitar qualquer provedor | antes da Fase 3 |

## 7. Riscos herdados

- **Contratual (Anthropic):** "ordinary use", "products or services" e "explicitly permit it" não resolvidos pelos textos (R05 §6); só consulta direta resolve.
- **R-09:** a cláusula 1.7 do EULA do SDK do MSFS cita "AI or machine learning"; enviar dados obtidos via SimConnect a um modelo pode estar coberto (ambíguo; decisão do proprietário).
- **Documentação muda rápido:** a página de modo não interativo mudou entre 16-nov e 7-dez (R05 §6).
- **Latência e qualidade** não medidas; convivência de modelo local com o simulador não medida.

## 8. Pendências para o arquiteto-chefe

| ID | Pendência | Resolução (2026-12-10) |
|---|---|---|
| P09-01 | Interpretação de "Configurar contexto" (AI-049) como tamanho e detalhe do bloco dinâmico | Aceita; registrar no doc 01 na revisão cruzada |
| P09-02 | Tabela de preços configurável (não fixa no código) | Aceito |
| P09-03 | AI-022/AI-023 (Claude Pro como primeira opção) ficam **parciais** até decisão do proprietário sobre o ADR-0008 | Registrado na tabela de decisões do `STATUS.md` |

## 9. Cobertura dos requisitos

| IDs | Tema | Onde | Situação |
|---|---|---|---|
| FR-013, AI-058, AI-059 | Modalidades e troca nas configurações | 3.1, 3.4, 3.5 | coberto |
| AI-021 a AI-028 | Assinatura existente; Claude Pro; Claude Code como processo; sessões; limites; esgotamento | 3.1, 3.3 | **parcial**: tecnicamente descrito; permissão não escrita (ADR-0008, decisão do proprietário) |
| AI-029 a AI-032 | Outras assinaturas; sem presumir acesso ilimitado | 3.1 | coberto (não usadas, R05 §2 Q12) |
| AI-033 a AI-038 | APIs | 3.3 | coberto; detalhes de OpenAI/Gemini/DeepSeek não reverificados |
| AI-039 a AI-052 | Manager, configuração, modelo barato × avançado | 2, 3.2, 3.4, 3.5 | coberto |
| AI-053 a AI-057 | Modelos locais | 3.7 | coberto; convivência com o simulador a medir |
| AI-060 a AI-068 | Fallback, recuperação, limites, cache, custo, tokens, latência, rate limit, sem internet | 3.4, 3.6, 3.8 | coberto |
| AI-069 | Contingência determinística | 1.1, 4 | coberto (com doc 08) |
| AI-004 | Mesmo modelo ou diferentes | 3.4 | coberto |
| NFR-015, NFR-016, NFR-031 | Internet, falha do modelo, tokens | 3.6, 3.8 | coberto |
| DATA-057 | Configurações de IA | 3.5 | coberto (esquema no doc 13) |
| SEC-001, SEC-002 | Sem contornar termos nem autenticação | 1.1, 3.3 | coberto |
