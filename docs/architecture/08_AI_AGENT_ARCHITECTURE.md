# 08 — Arquitetura dos agentes de IA

## 1. Cabeçalho

- **Estado:** v1 (Fase 0, consolidação — pacote C2), 2026-12-10.
- **Módulos donos (02 §2):** ATC Agent (#8), PM Agent (#9), Transmission Validator (#7). Prefixos de erro: `AGT_` (agentes) e `VAL_` (validador) — 02 §8.
- **Fontes:** R05 §2 Q15–Q17 e §4; R04 §2 Q06, Q07, Q10 e §4; R10 §1 item 2, §2 Q05, §4.4, §4.5 e §6; ADR-0003, ADR-0008 (**proposta — decisão do proprietário**: este documento funciona com qualquer provedor), ADR-0009 (com a emenda de negar por padrão), ADR-0012, ADR-0016; contratos comuns de 02 (seções 3, 4, 5, 7.2, 7.3, 8). Nomes trocados com o doc 05 (`TurnPlan`, `ActionSpec`, `ActionSelection`, `PilotTransmission`, `GroundingSet`, `RenderedTransmission`) e com o doc 03 (`CommandRequest`, 03 §3.8.5) são usados como estão nesses documentos.
- **Requisitos cobertos (documento dono, conforme `docs/REQUIREMENTS_TRACEABILITY.md`):** FR-011; NFR-009; ATC-009, ATC-089 a ATC-102; AI-001 a AI-020; AI-069 a AI-082; PM-001 a PM-031; AUD-004, AUD-018.
- **Também citados (dono principal em outro documento):** NFR-016 (falha do modelo; docs 09 e 15); SEC-010 e SEC-011 (injeção e alucinação; doc 15); AI-047, AI-048, AI-060, AI-067 (tempo limite, tentativas e fallback de provedor; doc 09).
- **Fora do escopo:** escolha de provedor, modelo, preço, cache e orçamento (doc 09); regras do motor, gabaritos e cotejamento (doc 05); STT, TTS e PTT (doc 10); política do Action Permission Layer e auditoria (doc 15); estratégia de testes (doc 16).

### 1.1 Princípios que este documento não pode quebrar

1. **A IA nunca fornece valor crítico** (frequência, pista, altitude/nível, rumo, velocidade, squawk, vias de táxi, procedimento, limite de autorização, QNH, letra do ATIS) nem o verbo de autorização: todos vêm do ATC Engine (ADR-0009 item 1; R04 §2 Q07).
2. **A IA nunca executa nada.** Os agentes devolvem JSON conforme contrato; o núcleo decide (02 §3 regra 5; ADR-0003). Nenhum agente recebe `ISimConnectBridge` para escrita nem `ISimConnectCommandSink` (02 §3 regra 2).
3. **Nenhuma transmissão sem veredito do Transmission Validator** ou origem gabarito do motor (R10 §4.5 invariante I1; R05 §5).
4. **Sem estado no provedor.** Toda chamada é independente; o histórico é estado do aplicativo (ADR-0012; R05 §2 Q16).
5. **Neutro quanto ao provedor.** Nada aqui depende de um provedor específico: a decodificação restrita por esquema, quando existir, é defesa adicional; a garantia é a validação determinística depois da resposta (R05 §2 Q17; ADR-0008 é proposta).

## 2. Módulos donos

Os três pertencem às camadas de Agentes (ATC Agent, PM Agent) e Núcleo (Transmission Validator) de 02 §3 e dependem só de `Contracts`.

### 2.1 ATC Agent

- **Responsabilidade.** Interpretar a transmissão do piloto (ou do PM) dirigida ao controlador ativo: intenção e slots ditos (ATC-089 a ATC-100); escolher **uma** ação do conjunto fechado que o motor ofereceu no `TurnPlan` (doc 05 §10.2); redigir a transmissão do controlador usando o texto de gabarito como referência (ADR-0009 item 2). Também redige transmissões espontâneas cuja ação o motor já escolheu (doc 05 §10.1).
- **Entradas.** `AgentContext` (3.2), transcrição marcada como dado, `TurnPlan`.
- **Saídas.** `AtcAgentResponse` (3.3).
- **Dependências.** `IChatClient` por meio do AI Provider Manager (doc 09, `AiTask.AtcTransmission` e `IntentParse`); nenhuma outra.
- **Interfaces.** `IAtcAgent` (3.13).
- **Eventos.** Não publica: o Flight Session Manager registra o turno. Não consome eventos.
- **Dados usados.** Só o que vem no `AgentContext` e no `TurnPlan`.
- **Tratamento de falhas.** Erro ou timeout do provedor → `AGT_PROVIDER_FAILED`; o Flight Session Manager cai para o gabarito (doc 05 §10.1 passo 5). Saída fora do esquema → `VAL_SCHEMA` (3.5).

### 2.2 PM Agent

- **Responsabilidade.** Copiloto (Pilot Monitoring): conversar com o piloto pelo interfone; monitorar dados de voo, fase, instruções do ATC, configurações e desvios; apoiar checklists, navegação, briefing de aproximação e comunicação com o ATC; propor ou fazer transmissões ao ATC em nome do piloto e propor ações de cockpit, sempre dentro do **nível de autonomia** (3.7) e da camada de permissões (PM-001 a PM-031).
- **Entradas.** `TranscriptReady` com destinatário = interfone (ADR-0016); eventos do Flight State relevantes ao monitoramento (3.9); `AgentContext` do papel PM; transmissões do ATC já validadas (texto).
- **Saídas.** `PmAgentResponse` (3.4): fala ao piloto pelo interfone, proposta de transmissão ao ATC, proposta de ação de cockpit, alerta.
- **Dependências.** `IChatClient` pelo AI Provider Manager (`AiTask.PmConversation`, `Briefing`); `IClearanceView` (doc 05 §15.8); `IRadioStateView` (doc 06). **Nunca** recebe `ISimConnectCommandSink` (02 §3 regra 2): ação de cockpit sai como `CommandRequest` proposto ao Action Permission Layer (doc 15).
- **Interfaces.** `IPmAgent` (3.13).
- **Eventos publicados** (via Flight Session Manager): `PmAdvisoryIssued`, `PmTransmissionProposed`, `PmActionProposed`.
- **Tratamento de falhas.** Sem IA: alertas por gabarito e mensagens fixas (3.12); propostas de transmissão ficam indisponíveis, exceto as de gabarito pedidas por comando direto (por exemplo, "PM, peça táxi" → intenção reconhecida por gramática restrita).

### 2.3 Transmission Validator

- **Responsabilidade.** Conferir toda resposta do ATC Agent (e toda proposta de transmissão do PM) **antes** do TTS: esquema, autoridade, ancoragem de valores, filtro de fraseologia, consistência temporal; negar por padrão (emenda ao ADR-0009). É determinístico e não usa IA (AI-079 a AI-082).
- **Entradas.** Resposta do agente; `TurnPlan` com `GroundingSet` (doc 05 §11.4); instantâneo do Flight State.
- **Saídas.** `ValidationResult` (`ok`, erros `VAL_`, texto aprovado ou indicação de gabarito).
- **Dependências.** Só `Contracts`.
- **Interfaces.** `ITransmissionValidator` (3.13).
- **Eventos publicados** (via Flight Session Manager): `TransmissionValidated`, `TransmissionRejected` (com motivo).
- **Tratamento de falhas.** Exceção interna → rejeição (`VAL_INTERNAL`) e gabarito: o validador falha **fechado**.

## 3. Contratos técnicos

### 3.1 Dois agentes sobre o mesmo cliente de modelo

O ATC AI e o PM AI são **perfis de agente** distintos sobre o mesmo `IChatClient`, podendo usar o mesmo modelo ou modelos diferentes (AI-003 a AI-005, AI-020; R05 §2 Q16):

| Item | ATC Agent | PM Agent |
|---|---|---|
| Prompt de sistema (prefixo estático, versionado e cacheável) | papel de controlador, regras de fraseologia do perfil, regras de saída da seção 11 do master prompt | papel de copiloto, regras de cabine, nível de autonomia |
| O que vê | só o controlador ativo e suas ações permitidas | estado do cockpit, fase, autorizações, rádios, alertas |
| Esquema de saída | `AtcAgentResponse` (3.3) | `PmAgentResponse` (3.4) |
| Permissões | nenhuma: escolhe ação de um `enum` | só propõe (transmissão ou ação), nunca executa |
| Tarefa no doc 09 | `AtcTransmission`, `IntentParse` | `PmConversation`, `Briefing` |

**Chamadas sem estado por turno** (R05 §2 Q16; ADR-0012): cada chamada leva o prefixo do papel, o bloco dinâmico derivado do Flight State e a entrada; nenhum histórico mantido no provedor. Os modelos nunca conversam entre si (AI-018).

### 3.2 Montagem do contexto (`AgentContext`)

Gerado pelo Flight Session Manager a partir do instantâneo, em formato compacto `chave=valor`, só com o que importa à fase (AI-007, AI-012, AI-016):

| Bloco | Conteúdo | ATC | PM |
|---|---|---|---|
| Identidade | indicativo do usuário, tipo de aeronave, regra de voo | sim | sim |
| Estação | controlador ativo, papel, nome falado, frequência, perfil, idioma | sim | sim (para falar com o ATC) |
| Situação | fase, aeroporto, elemento de superfície ou zona lógica, altitude e velocidade arredondadas | sim | sim |
| Autorizações | pendente e vigentes, valores atribuídos | sim | sim |
| Comunicação | últimas N transmissões resumidas (N inicial proposto: 6) | sim | sim |
| Ações | `TurnPlan.allowedActions` com slots e gabaritos | sim | — |
| Cockpit | configuração (trem, flaps, motores), rádios, transponder, alertas ativos, checklist corrente | — | sim |
| Dados indisponíveis | lista do que o simulador não forneceu (para a IA não supor) | sim | sim |

**Nunca entra no contexto:** chaves, credenciais, caminhos locais, dados pessoais, o Flight State inteiro, áudio, dados de cartas externas (ADR-0002), texto bruto de pacotes de addon não sanitizado (3.10).

Limite de tamanho do bloco dinâmico: **a definir após medição** (Q-07), com valor inicial de referência de ~1.500 tokens usado na estimativa de custo do R05 §2 Q13.

### 3.3 Resposta do ATC Agent (ADR-0009 item 4)

```json
{
  "$id": "atc-agent-response/1",
  "type": "object", "additionalProperties": false,
  "required": ["schemaVersion", "stateVersion", "controllerId", "stationRole", "radioFrequencyHz",
               "recipientCallsign", "responseType", "actions", "slots", "requiresReadback",
               "transmissionText", "language", "profile", "confidence"],
  "properties": {
    "schemaVersion":     { "const": "1.0" },
    "stateVersion":      { "type": "integer" },
    "controllerId":      { "enum": ["<controlador ativo>"] },
    "stationRole":       { "enum": ["<papel do controlador ativo>"] },
    "radioFrequencyHz":  { "enum": ["<frequência do rádio transmissor>"] },
    "recipientCallsign": { "enum": ["<indicativo do usuário>"] },
    "responseType":      { "enum": ["INSTRUCTION", "CLEARANCE", "INFORMATION", "READBACK_CORRECTION", "SAY_AGAIN",
                                    "ACKNOWLEDGE", "UNABLE", "REDIRECT", "BROADCAST", "NO_RESPONSE"] },
    "actions":           { "type": "array", "maxItems": 1,
                           "items": { "type": "object", "additionalProperties": false, "required": ["id"],
                                      "properties": { "id": { "enum": ["<ids de TurnPlan.allowedActions>"] } } } },
    "slots":             { "type": "object", "description": "cópia dos slots da ação escolhida; o validador compara com o motor" },
    "requiresReadback":  { "type": "array", "items": { "type": "string" } },
    "transmissionText":  { "type": "string", "maxLength": 400 },
    "language":          { "enum": ["en", "pt-BR"] },
    "profile":           { "enum": ["ICAO-EN", "FAA-EN", "DECEA-PT"] },
    "confidence":        { "enum": ["high", "low"] },
    "detectedIntent":    { "type": "string", "description": "intenção do piloto (doc 05 §8), informativa" }
  }
}
```

- Os `enum` marcados `<...>` são preenchidos pelo motor a cada turno; com decodificação restrita no provedor (quando houver, doc 09), a IA não consegue sequer escrever outro valor. Sem ela, o validador barra.
- `nextOperationalState` **não** existe no contrato: o motor calcula o estado a partir da ação (ADR-0009).
- **Só `transmissionText` vai para TTS e transcrição** (AI-075, AI-076); os demais campos ficam no log de auditoria (doc 15).
- `maxLength` 400 é valor inicial proposto, a calibrar.

### 3.4 Resposta do PM Agent

```json
{
  "$id": "pm-agent-response/1",
  "type": "object", "additionalProperties": false,
  "required": ["schemaVersion", "stateVersion", "kind", "intercomText"],
  "properties": {
    "schemaVersion": { "const": "1.0" },
    "stateVersion":  { "type": "integer" },
    "kind":          { "enum": ["ANSWER", "ADVISORY", "ALERT", "BRIEFING", "CHECKLIST_STEP",
                                "PROPOSE_TRANSMISSION", "PROPOSE_ACTION", "READBACK_REPORT"] },
    "intercomText":  { "type": "string", "maxLength": 600 },
    "proposedTransmission": { "type": ["object", "null"], "additionalProperties": false,
      "properties": { "intent": { "type": "string" }, "text": { "type": "string" },
                      "radioIndex": { "enum": ["<rádio transmissor atual>"] } } },
    "proposedAction": { "type": ["object", "null"], "additionalProperties": false,
      "properties": { "commandId": { "enum": ["<comandos permitidos ao nível de autonomia>"] },
                      "args": { "type": "object" }, "reason": { "type": "string" } } },
    "citedValues":   { "type": "array", "items": { "type": "string" },
                       "description": "valores operacionais citados em intercomText, para o validador" }
  }
}
```

- `intercomText` é fala no interfone (sem efeito VHF, doc 10). Valores operacionais citados ao piloto (frequência, altitude, pista) também passam pelo validador contra o Flight State (3.5): o PM não pode "lembrar" um valor que não existe.
- `proposedTransmission` entra no pipeline de rádio como transmissão do piloto (doc 05 §10.4), **no rádio transmissor atual** (PM-022).
- `proposedAction` só com `commandId` do catálogo do doc 03 §3.12 permitido no nível de autonomia (3.7) e sempre pelo Action Permission Layer.

### 3.5 Transmission Validator: negar por padrão

Cadeia (R04 §2 Q10; R05 §4.4; emenda do ADR-0009; R10 §1 item 2). A primeira falha encerra a validação com o código correspondente.

```text
function validate(resp, plan, snapshot) -> ValidationResult
    # 1. esquema
    if not schemaValid(resp): return reject(VAL_SCHEMA)
    # 2. autoridade
    if resp.controllerId != plan.controllerId:          return reject(VAL_NOT_ACTIVE_CONTROLLER)
    if resp.radioFrequencyHz != plan.radioFrequencyHz:  return reject(VAL_FREQ_MISMATCH)
    if resp.recipientCallsign != plan.recipientCallsign: return reject(VAL_CALLSIGN_MISMATCH)
    a = resp.actions[0] or NO_ACTION
    if a not in plan.allowedActions:                    return reject(VAL_ACTION_NOT_ALLOWED)
    if resp.slots != plan.allowedActions[a].slots:     return reject(VAL_SLOT_MISMATCH)
    # 3. ancoragem: negar por padrão
    tokens = tokenize(resp.transmissionText, resp.profile)       # números, palavras fonéticas, nomes próprios
    G = plan.allowedActions[a].groundingSet ∪ fixedVocabulary(resp.profile, a)
    for t in tokens.numbers ∪ tokens.phoneticWords ∪ tokens.properNames:
        if t not in G: return reject(VAL_UNGROUNDED_VALUE, t)
    for v in criticalValues(plan.allowedActions[a].slots):        # todo valor crítico precisa aparecer
        if not spoken(v, tokens): return reject(VAL_CRITICAL_VALUE_MISSING, v)
    if containsClearanceVerb(text) and a not in clearanceActions: return reject(VAL_UNAUTHORIZED_CLEARANCE)
    # 4. fraseologia
    if hasMetaText(text) or hasMarkdown(text) or hasEmoji(text): return reject(VAL_META_TEXT)
    if language(text) != resp.language:                return reject(VAL_LANGUAGE)
    if not startsWithCallsign(text) and resp.responseType != BROADCAST: return reject(VAL_FORMAT)
    if len(text) > limit:                                return reject(VAL_TOO_LONG)
    # 5. consistência temporal
    if snapshot.version - resp.stateVersion > tolerance or conflictingEventSince(resp.stateVersion):
        return reject(VAL_STALE_STATE)
    return accept(text)
```

- **`tokenize`** reconhece dígitos escritos por extenso no perfil ("one two zero", "um dois zero"), "niner", decimais, palavras do alfabeto fonético e nomes próprios (palavras capitalizadas e as listas de estações, vias e procedimentos do banco). É o ponto mais frágil (R10 §1 item 2) e tem corpus próprio de testes (doc 16).
- **`fixedVocabulary`**: palavras não críticas do gabarito daquele perfil e ação (por exemplo "taxi", "via", "hold short", "contact", "good day"). Saudações e variação não crítica são permitidas só dentro desse vocabulário (R04 §2 Q07).
- **Verbos de autorização** ("cleared", "autorizado") só nas ações que são autorizações (R04 §2 Q07).
- **Metatexto** proibido (AI-071 a AI-074): prefixos como "Claro", "Como controlador", "Resposta:", explicações, markdown, emojis, aspas.
- Propostas de transmissão do PM passam pela mesma cadeia como se fossem do piloto, exceto os passos de autoridade do controlador; `intercomText` passa pelo passo 3 contra o Flight State (só valores existentes podem ser citados) e pelo filtro de metatexto.

### 3.6 Nova tentativa e queda para gabarito

1. Rejeição → **uma** nova chamada ao agente com o motivo (`VAL_...` e o item) anexado ao bloco dinâmico.
2. Segunda rejeição, timeout ou provedor indisponível → **gabarito** da ação (doc 05 §11). Se o agente não escolheu ação válida, o motor usa `SayAgain` ou `Standby`.
3. Tudo é registrado com o motivo (doc 15). Nada rejeitado é falado ou exibido como transmissão (AI-082).

### 3.7 Níveis de autonomia do PM (PM-023 a PM-031)

Definidos pelo usuário (`session.pmAutonomy`, doc 05 §2.4); trocáveis a qualquer momento; o padrão é o nível 1.

| Nível | Nome | O PM pode | O PM não pode |
|---|---|---|---|
| 0 | Somente aconselhamento | conversar, monitorar, alertar, fazer briefing, lembrar trocas de frequência, conferir cotejamentos do piloto e relatar (PM-012) | transmitir ao ATC; propor comandos |
| 1 | Assistência de comunicação | o que o nível 0 faz + transmitir ao ATC quando o piloto pede ("PM, peça táxi") e cotejar as respostas quando o piloto autorizar o cotejamento automático (PM-021) | transmitir sem pedido; comandar o cockpit |
| 2 | Tarefas autorizadas do cockpit | o que o nível 1 faz + propor comandos do catálogo do doc 03 §3.12 (sintonizar frequência dada pelo ATC, trocar ativa/espera, ajustar squawk atribuído), executados só depois de **confirmação do piloto** a cada vez | comandos fora do catálogo; comandos sem valor vindo do motor |
| 3 | Automação ampliada | o que o nível 2 faz, com confirmação do piloto dispensada para uma **lista de comandos** que o usuário escolher previamente; **só se a Fase 7 mostrar viabilidade** (master prompt §7.2: "caso tecnicamente viável") | qualquer coisa fora da lista; controles de voo (manche, potência, trem, flaps) em qualquer nível |

Regras para todos os níveis:

- **Comunicação separada de comando** (PM-027): transmitir ao ATC e comandar o cockpit são permissões diferentes.
- **Sem permissão irrestrita** (PM-028): todo comando é um `CommandRequest` do catálogo, com valor vindo do motor (por exemplo, a frequência do handoff), aprovado pelo Action Permission Layer, com limite de taxa (doc 15).
- **Registro** (PM-030) de toda proposta, confirmação, execução e recusa na auditoria (doc 15).
- **Interrupção imediata** (PM-031): o comando "PM, pare" (gramática restrita, sem IA) e o botão de parada de emergência (doc 14) cancelam propostas pendentes e impedem novas até o usuário reativar.
- **"Readback quando autorizado"** (PM-021): a autorização é a configuração "PM coteja por mim" (nível 1 ou mais), mais a instrução pontual do piloto. O cotejamento do PM passa pela mesma avaliação determinística do motor (doc 05 §9.2).

### 3.8 PM comunicando com o ATC (PM-019 a PM-022)

1. O piloto pede pelo interfone ("PM, solicite autorização para iniciar o táxi").
2. O PM Agent reconhece a intenção e devolve `PROPOSE_TRANSMISSION` com a intenção e o texto.
3. **Verificação antes de transmitir** (PM-020): o Flight Session Manager confere nível de autonomia, rádio transmissor válido e estação resolvida na frequência sintonizada (doc 06); valida o texto (3.5).
4. A transmissão entra no pipeline de rádio como `PilotTransmission(source=PM)` (doc 05 §10.4), no **rádio e frequência sintonizados**: o PM nunca fala com estação de outra frequência (PM-022; master prompt §7.2).
5. A resposta do ATC é reproduzida no rádio; o PM resume ao piloto no interfone (PM-021) e, se autorizado, faz o cotejamento.

### 3.9 Comunicação entre os agentes (AI-015 a AI-019)

- Só por **estado compartilhado** (Flight State) e **eventos** (02 §4): o PM lê autorizações, rádios, fase e alertas; o ATC Agent nem vê o PM, salvo quando a transmissão vem com `source=PM`.
- Nenhuma chamada de modelo para modelo. O PM é acordado por eventos relevantes (por exemplo `HandoffIssued`, `TaxiOffRouteDetected`, `AltitudeAlert`, `UncommandedRadioChangeDetected`) e decide, por **regra determinística**, se precisa falar; só então chama o modelo para formular a frase (economia de tokens, AI-018). Alertas críticos (hold short, incursão) usam gabarito sem IA, para não depender de latência.

### 3.10 Defesas contra injeção de instruções e alucinação (R05 §2 Q17)

- **Dados não são instruções:** transcrição de voz, nomes vindos do cenário (estações, vias, estacionamentos de addons) e indicativos de tráfego externo entram em blocos delimitados e rotulados como dados; o prompt de sistema manda ignorar ordens contidas neles.
- **Sanitização** de texto vindo de addons e de tráfego externo antes de entrar no contexto: comprimento máximo, conjunto de caracteres permitido, remoção de quebras de linha e de sequências de controle.
- **Sem ferramentas:** o modelo não recebe ferramentas nem funções; só devolve JSON (R05 §2 Q17).
- **Saída restrita** por `enum` montado pelo motor (3.3) e decodificação restrita quando o provedor oferecer (doc 09).
- **Validação determinística** (3.5) como garantia final, independentemente do provedor.
- **Cotejamento** do piloto avaliado pelo motor, não pela IA (doc 05 §9).

### 3.11 Regras de saída (master prompt §11)

Exclusivamente fraseologia; sem preâmbulos, rótulos, explicações, comentários, marcações ou emojis; nada de JSON ou metadados na fala ou na transcrição (AI-071 a AI-078). O prompt de sistema traz essas regras, e o validador as verifica.

### 3.12 Sem IA: NLU por gramática restrita

Com o AI Provider Manager em contingência (doc 09), a interpretação usa gramática restrita por intenção (doc 05 §8): padrões determinísticos sobre a transcrição para as intenções mais comuns (pedidos de autorização, táxi, decolagem, pouso, cotejamentos, "say again", "PM, ..."). Fora da gramática → `SayAgain`. A fala sai sempre por gabarito. O sistema continua utilizável (AI-069).

### 3.13 Interfaces (PROPOSTA)

```text
interface IAtcAgent
    Task<AgentResult<AtcAgentResponse>> Respond(AgentContext ctx, PilotTransmission? t, TurnPlan plan, string? retryReason, CancellationToken ct)

interface IPmAgent
    Task<AgentResult<PmAgentResponse>> OnIntercom(AgentContext ctx, PilotTransmission t, CancellationToken ct)
    Task<AgentResult<PmAgentResponse>> OnEvent(AgentContext ctx, DomainEvent e, CancellationToken ct)   # só quando a regra de 3.9 decidir falar

interface ITransmissionValidator
    ValidationResult Validate(AtcAgentResponse r, TurnPlan plan, FlightStateSnapshot s)
    ValidationResult ValidatePm(PmAgentResponse r, FlightStateSnapshot s)

interface IRestrictedGrammarNlu                     # contingência (3.12)
    IntentResult Parse(string transcript, string profile)
```

`AgentResult` = { `ok`, `response`, `errorCode`, `providerId`, `modelId`, `latency`, `tokens` } (o registro de custo e latência é do doc 09).

### 3.14 Eventos

| Evento | Publicador lógico | Payload |
|---|---|---|
| `TransmissionValidated` | Transmission Validator | `turnId`, ação, `textSource` (`AI_VALIDATED`) |
| `TransmissionRejected` | Transmission Validator | `turnId`, código `VAL_`, item, tentativa |
| `PmAdvisoryIssued` | PM Agent | tipo (`ADVISORY`, `ALERT`, `BRIEFING`, `CHECKLIST_STEP`), texto |
| `PmTransmissionProposed` | PM Agent | intenção, texto, rádio |
| `PmActionProposed` | PM Agent | `commandId`, argumentos, motivo |

Despachados pelo Flight Session Manager com o `source` do módulo (02 §4), como os do motor (doc 05 P05-02).

### 3.15 Códigos de erro

| Código | Significado |
|---|---|
| `AGT_PROVIDER_FAILED` | erro ou timeout do provedor na chamada do agente |
| `AGT_NO_ACTION_CHOSEN` | o agente não escolheu ação válida |
| `AGT_AUTONOMY_DENIED` | proposta do PM acima do nível de autonomia |
| `AGT_STOPPED` | agentes interrompidos pelo usuário (PM-031) ou parada de emergência |
| `VAL_SCHEMA` | JSON inválido ou fora do esquema |
| `VAL_NOT_ACTIVE_CONTROLLER` | controlador diferente do ativo |
| `VAL_FREQ_MISMATCH` | frequência diferente da do rádio transmissor |
| `VAL_CALLSIGN_MISMATCH` | indicativo errado |
| `VAL_ACTION_NOT_ALLOWED` | ação fora do plano |
| `VAL_SLOT_MISMATCH` | slots diferentes dos do motor |
| `VAL_UNGROUNDED_VALUE` | número, palavra fonética ou nome próprio fora do conjunto de fundamentação |
| `VAL_CRITICAL_VALUE_MISSING` | valor crítico da ação ausente no texto |
| `VAL_UNAUTHORIZED_CLEARANCE` | verbo de autorização em ação que não é autorização |
| `VAL_META_TEXT` | metatexto, markdown ou emoji |
| `VAL_LANGUAGE` | idioma diferente do perfil |
| `VAL_FORMAT` | formato fora do padrão (sem indicativo no início etc.) |
| `VAL_TOO_LONG` | acima do tamanho máximo |
| `VAL_STALE_STATE` | resposta sobre estado vencido ou conflitante |
| `VAL_INTERNAL` | falha interna; rejeição por segurança |

## 4. Diagramas

### 4.1 Comunicação com o ATC (lado da IA)

```mermaid
flowchart TD
    A[TranscriptReady destinatário=rádio] --> B{Estação resolvida no rádio transmissor?}
    B -- não --> S[Silêncio no rádio; aviso do PM/UI]
    B -- sim --> C[ATC Engine: TurnPlan com ações, slots, gabaritos, GroundingSet]
    C --> D{Provedor de IA disponível?}
    D -- não --> N[NLU restrita + gabarito]
    D -- sim --> E[ATC Agent: escolhe ação e redige]
    E --> F{Transmission Validator}
    F -- ok --> G[ATC Engine aplica a ação]
    F -- rejeitado 1x --> E
    F -- rejeitado 2x --> T[Gabarito da ação]
    N --> G
    T --> G
    G --> H[TTS com voz da estação e efeito VHF]
```

### 4.2 Comunicação com o PM

```mermaid
flowchart TD
    A[TranscriptReady destinatário=interfone] --> B[PM Agent interpreta]
    B --> C{Tipo de resposta}
    C -- resposta, alerta, briefing --> D[Validador: só valores existentes] --> E[Interfone, sem efeito VHF]
    C -- propor transmissão --> F{Nível de autonomia ≥ 1 e estação resolvida na frequência sintonizada?}
    F -- não --> G[PM explica ao piloto por que não]
    F -- sim --> H[Pipeline de rádio como transmissão do piloto]
    C -- propor ação --> I{Nível ≥ 2 e comando no catálogo?}
    I -- não --> G
    I -- sim --> J[Confirmação do piloto, salvo lista do nível 3]
    J --> K[Action Permission Layer] --> L[Simulador; resultado conferido por leitura]
```

### 4.3 Fluxo STT → IA → TTS (lado da IA)

```mermaid
sequenceDiagram
    participant STT as STT Engine
    participant FSM as Flight Session Manager
    participant AIPM as AI Provider Manager
    participant AG as ATC Agent
    participant VAL as Validator
    participant TTS as TTS Engine
    STT->>FSM: TranscriptReady(texto, botão=rádio)
    FSM->>AG: AgentContext + TurnPlan
    AG->>AIPM: CompleteAsync(AtcTransmission, esquema com enums)
    AIPM-->>AG: JSON (ou erro / timeout)
    AG-->>FSM: AtcAgentResponse
    FSM->>VAL: Validate
    VAL-->>FSM: ok | rejeição
    FSM->>TTS: transmissionText (ou gabarito)
```

## 5. Critérios de aceitação

| Funcionalidade | Critério | IDs |
|---|---|---|
| Separação dos agentes | O ATC Agent nunca recebe dados de cockpit fora do contexto ATC; o PM nunca recebe `ISimConnectCommandSink` (teste de dependências) | AI-003 a AI-006, AI-017, AI-020, PM-027 |
| Papel do controlador | Para cada papel, respostas que escolham ação fora do plano são rejeitadas | AI-008 a AI-011, ATC-101 |
| Negar por padrão | Corpus adversarial: trocar qualquer valor crítico por outro fora do conjunto → 100% de rejeição; ida e volta gabarito → extrator recupera exatamente os valores | AI-002, AI-013, AI-079 a AI-082 |
| Saída limpa | Respostas com prefixos, markdown ou emojis são rejeitadas; só `transmissionText` chega ao TTS | AI-071 a AI-078 |
| Queda para gabarito | Com provedor de teste que sempre falha, todo turno termina em gabarito ou `SayAgain`, sem silêncio indevido | AI-069, NFR-009 |
| Intenções | Corpus sintético de transmissões (doc 16) classificado nas intenções do doc 05 §8 com taxa mínima **a definir após medição** | ATC-089 a ATC-100, AI-070 |
| PM e frequência | Proposta do PM com estação não resolvida na frequência sintonizada não é transmitida | PM-019 a PM-022, ATC-102 |
| Autonomia | Para cada nível, propostas acima do nível são recusadas com `AGT_AUTONOMY_DENIED` | PM-023 a PM-029 |
| Interrupção | Depois de "PM, pare" ou da parada de emergência, nenhuma proposta nova é processada | PM-031 |
| Registro | Toda proposta, confirmação e recusa aparece na auditoria | PM-030 |
| Destinatário | Rádio × interfone decidido só pelo botão de PTT | AUD-004, AUD-018 |

## 6. Itens a validar

| ID | Item | Fase |
|---|---|---|
| V08-01 | Latência real por provedor e modelo no ciclo do turno (Q-07) | 3 |
| V08-02 | Taxa de acerto de intenção e de extração de slots com transcrições reais de STT | 3 |
| V08-03 | Taxa de rejeição do validador com modelos reais (falsos negativos do `tokenize`) | 3 |
| V08-04 | Viabilidade do nível 3 de autonomia | 7 |

## 7. Riscos herdados

- **Ponto frágil do validador:** o extrator de tokens precisa cobrir variações de pronúncia e escrita (R10 §1 item 2).
- **Latência** do modelo no ciclo de cotejamento e de alertas (sem números oficiais, R05 §6); alertas críticos por gabarito.
- **Dependência de provedor** e de seus termos (ADR-0008, proposta; R-09 sobre o EULA do SDK).
- **Qualidade em pt-BR** de modelos pequenos e locais não avaliada (R05 §2 Q14).

## 8. Pendências para o arquiteto-chefe

| ID | Pendência | Resolução (2026-12-10) |
|---|---|---|
| P08-01 | Níveis de autonomia: confirmação do piloto obrigatória no nível 2, dispensável só para uma lista no nível 3 | Aceito |
| P08-02 | Alertas críticos do PM por gabarito, sem IA | Aceito |
| P08-03 | `intercomText` do PM também passa pelo validador contra o Flight State | Aceito |
| P08-04 | Limites de tamanho (400 e 600 caracteres) e N = 6 transmissões no contexto | Valores iniciais; calibrar na Fase 3 |

## 9. Cobertura dos requisitos

| IDs | Tema | Onde | Situação |
|---|---|---|---|
| FR-011, NFR-009 | Copiloto independente; modelos subordinados | 2.2, 3.1, 3.5 | coberto |
| ATC-009, ATC-089 a ATC-102 | Agente por controlador; compreensão das transmissões; ações do motor; resposta ao PM | 3.1 a 3.3, 3.8, 3.12 | coberto |
| AI-001 a AI-020 | Arquitetura dos agentes, contexto, papéis, compartilhamento | 3.1 a 3.3, 3.9 | coberto |
| AI-069 a AI-082 | Contingência, regras de saída, contrato, validação | 3.3, 3.5, 3.6, 3.11, 3.12 | coberto |
| PM-001 a PM-018 | Funções do copiloto | 2.2, 3.4, 3.9 | coberto; checklists dependem de conteúdo por aeronave (doc 14/17) |
| PM-019 a PM-022 | Comunicação em nome do piloto | 3.8 | coberto |
| PM-023 a PM-031 | Autonomia, separação, limites, registro, interrupção | 3.7 | coberto; nível 3 condicionado (V08-04) |
| AUD-004, AUD-018 | Encaminhamento ao agente; ATC × PM | 2.2, 4.1, 4.2 | coberto (botão de PTT, ADR-0016) |
