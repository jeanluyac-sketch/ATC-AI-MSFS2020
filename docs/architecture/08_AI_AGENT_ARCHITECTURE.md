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
