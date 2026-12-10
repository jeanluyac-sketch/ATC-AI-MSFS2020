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
