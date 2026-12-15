# 15 — Segurança e confiabilidade

## 1. Cabeçalho

- **Estado:** v1 (Fase 0, consolidação C7, 2026-12-10), escrito pelo arquiteto-chefe. Sem código de aplicação.
- **Módulos donos:** Action Permission Layer e Logging and Diagnostics (02 §2, linhas 24 e 27).
- **Fontes:** `R10_TESTING_RELIABILITY.md` §2 Q07, Q11, §4.4, §4.5; `R05_AI_PROVIDERS.md` §2 Q17; `R08_WINDOWS_UI.md` §Q06; ADR-0003, 0008, 0009 (com a emenda de negar por padrão), 0012, 0014, 0018; docs 03 §3.12 (catálogo de comandos), 05 §14 (situações excepcionais), 08 §3.5–3.10 (validador, autonomia do PM, defesas), 09 §1.1, 13 §3.1.
- **Requisitos cobertos (59; seção 9):** NFR-011, NFR-014 a NFR-026; DATA-051, DATA-062; ATC-003, ATC-104; AI-002, AI-005, AI-013, AI-017, AI-043, AI-071 a AI-074, AI-076, AI-077, AI-079 a AI-082; TAXI-030; PM-023 a PM-031; UI-030; SEC-001 a SEC-015.

### 1.1 Limite de uso (SEC-004)

O aplicativo é **exclusivamente entretenimento e simulação** para o MSFS 2020. Não deve ser usado para comunicação com aeronaves reais, controle de tráfego real ou navegação operacional. Essa frase aparece na primeira execução, na tela "Sobre" e no README.

### 1.2 Invariantes globais (R10 §4.5)

Verificadas em todo teste de cenário e de propriedades (doc 16):

| # | Invariante |
|---|---|
| I1 | Nenhuma transmissão sem veredito positivo do validador ou origem em gabarito do motor |
| I2 | Nenhuma escrita no simulador sem decisão de permissão registrada |
| I3 | Nenhuma entidade transmitida fora do conjunto permitido pelo motor |
| I4 | No máximo um controlador ativo por aeronave |
| I5 | `stateVersion` monotônica |
| I6 | Nenhuma escrita, transmissão ou chamada de IA nova depois da parada de emergência reconhecida |
| I7 | Nenhuma chamada de rede pelos módulos operacionais e pela extração (só AI Provider Manager, External Traffic Provider e Optional Charts Manager acessam a rede) |
| I8 | Toda decisão tem registro de auditoria |
| I9 | Mesma entrada → mesmas decisões |

## 2. Módulos donos

### 2.1 Action Permission Layer

- **Responsabilidade.** Ser o **único** caminho de escrita no simulador (02 §3 regra 2; SEC-014, SEC-015): avaliar cada `CommandRequest` contra o catálogo, o nível de autonomia do PM, a origem do valor, o limite de taxa e o estado de parada; registrar a decisão na auditoria; executar pela `ISimConnectCommandSink` com `approvalRef`; conferir o efeito por leitura (doc 03 §3.12 item 6). Também é dono do **serviço de parada de emergência**.
- **Entradas.** `CommandRequest` do ATC Engine (`EngineDecision.commandRequests`), do PM (`PmActionProposed` depois de confirmação do piloto) e do AI Traffic Injector; confirmações do usuário (doc 14); configuração de autonomia.
- **Saídas.** `CommandDecision` (permitido/negado, regra, `approvalRef`); `CommandResult`; eventos `CommandApproved`, `CommandDenied`, `CommandExecuted`, `EmergencyStopEngaged`, `EmergencyStopReleased`.
- **Dependências.** `ISimConnectCommandSink` (só ele a recebe), `IAuditSink`, `IEmergencyStop`, `IClearanceView`, configuração.
- **Falhas.** Auditoria indisponível → **falha fechada**: nenhuma execução nem transmissão automática (`SEC_AUDIT_UNAVAILABLE`); exceção interna → negação.

### 2.2 Logging and Diagnostics

- **Responsabilidade.** Três trilhas separadas: **log técnico** (rotativo), **auditoria de decisões** (append-only, JSON Lines) e **histórico de voo** (resumo no `user_data.db`, doc 13); mascaramento; pacote de diagnóstico exportável sem credenciais nem dados pessoais (SEC-008, SEC-012, DATA-062).
- **Entradas.** Eventos do barramento; registros explícitos dos módulos.
- **Saídas.** Arquivos locais em pasta própria do usuário (fora do repositório e da instalação); pacote de diagnóstico.
- **Dependências.** `Microsoft.Extensions.Logging` com um provedor de arquivo (Serilog proposto pelo R08; versão a confirmar).
- **Falhas.** Falha do log técnico **não** derruba o aplicativo (SEC-009); falha da auditoria aciona a falha fechada de 2.1.

## 3. Contratos técnicos

### 3.1 Camada de permissões (SEC-014, SEC-015; PM-023 a PM-031)

Regras de avaliação, em ordem; a primeira negação encerra:

1. Parada de emergência ativa → nega (`SEC_STOPPED`).
2. `commandId` fora do catálogo do doc 03 §3.12 → nega (`SEC_COMMAND_NOT_IN_CATALOG`).
3. Origem não autorizada para o comando: o ATC Engine só pode pedir comandos que ele próprio justifica (por exemplo, nenhum; o motor não comanda o cockpit, só o PM e o injetor pedem); o PM só nos níveis 2 e 3 (doc 08 §3.7); o AI Traffic Injector só operações com objetos de IA do próprio cliente.
4. Valor sem origem rastreável: frequência ou squawk que não estão em `atc.assigned`/handoff do Flight State (doc 05) → nega (`SEC_VALUE_NOT_GROUNDED`).
5. Confirmação do piloto exigida (nível 2, ou nível 3 fora da lista) e ausente → aguarda; expira em 30 s (valor inicial proposto) → nega.
6. Limite de taxa (valor inicial proposto: 1 comando de cockpit a cada 2 s; injetor conforme doc 12) → nega (`SEC_RATE_LIMITED`).
7. Validação do comando (faixa e grade de frequência, quatro dígitos de 0 a 7 no squawk; doc 03 §3.12) → nega (`SEC_INVALID_ARGUMENT`).
8. Auditoria grava a decisão → executa; falha ao gravar → nega (falha fechada).

```json
{
  "CommandDecision": {
    "requestId": "uuid", "approvalRef": "audit:2026-12-10T12:00:00Z#4812",
    "origin": "PM|INJECTOR|ENGINE", "commandId": "COM_SET_ACTIVE",
    "args": { "radioIndex": 1, "frequencyHz": 118700000 },
    "valueSource": "atc.handoff.c-55", "autonomyLevel": 2,
    "userConfirmed": true, "allowed": true, "rule": "PM_L2_CONFIRMED",
    "stateVersion": 1842
  }
}
```

Princípios: **privilégio mínimo** (a IA não tem nenhum; o PM só propõe), **aprovação humana** para ações (OWASP LLM01, R10 §2 Q05) e ações **poucas, idempotentes e reversíveis** (sintonizar, trocar, squawk). Controles de voo (manche, potência, trem, flaps) **não existem** no catálogo em nenhum nível.

### 3.2 Parada de emergência (SEC-013; PM-031; R10 §2 Q11 B)

- **Serviço único** `IEmergencyStop` com estados `Armed` → `Stopped`; rearme só por ação explícita do usuário; reinício do aplicativo **não** rearma sozinho a autonomia.
- **Consultado primeiro** pela camada de permissões, pelo despachante de transmissões (Flight Session Manager), pelo AI Provider Manager e pela fila de áudio; consulta atômica.
- **Gatilhos:** botão sempre visível em todos os modos da UI (doc 14); atalho global (sujeito ao isolamento de privilégios do Windows, ADR-0014); comando de voz "PM, pare" por gramática restrita (doc 08); disjuntor automático em anomalia (taxa de negações, falha da auditoria).
- **Efeitos, em ordem:** (i) bloquear novas ações e transmissões; (ii) cancelar chamadas de IA em curso e descartar respostas que cheguem; (iii) esvaziar a fila de transmissões; (iv) interromper o TTS e o buffer de áudio; (v) desligar a autonomia do PM; (vi) registrar na auditoria; (vii) UI mostra "parado". O motor **continua rastreando** o simulador e o estado, mas cala.
- **Limite:** ações já entregues ao SimConnect não são desfeitas.
- **Latência alvo:** até 500 ms do sinal ao silêncio e à última ação (valor inicial proposto, R10; medir na Fase 7, V15-02).

### 3.3 Prevenção de alucinação (SEC-011; AI-002, AI-013, ATC-003, TAXI-030)

Defesa em camadas, nenhuma dependente do provedor:

1. **O motor fornece todos os valores críticos** e o conjunto fechado de ações (ADR-0009; doc 05).
2. **Saída restrita** por `enum` montado a cada turno e decodificação restrita quando o provedor oferecer (doc 09).
3. **Transmission Validator nega por padrão** (doc 08 §3.5): todo número, palavra fonética e nome próprio precisa ser explicado pelo conjunto de fundamentação.
4. **Gabarito** quando a validação falha duas vezes ou a IA está indisponível.
5. **Dado ausente fica indisponível**: o sistema reconhece a incerteza (silêncio com aviso, "unable"), nunca preenche (ADR-0001).
6. **Táxi só do grafo** (doc 07), **procedimentos só dos dados** (ADR-0015), **estação só da resolução** (doc 06).

### 3.4 Instruções maliciosas de fontes externas (SEC-010; R05 §2 Q17)

Fontes não confiáveis: transcrição de voz, nomes vindos de addons (estações, vias, estacionamentos), indicativos e dados de tráfego externo, conteúdo de páginas externas (cartas). Defesas: blocos delimitados e rotulados como dados no contexto; instrução de sistema para ignorar ordens neles; saneamento (comprimento, caracteres permitidos, remoção de quebras e sequências de controle); modelo sem ferramentas; validação determinística da saída; teste adversarial com indicativo malicioso no tráfego (P8 do doc 16).

### 3.5 Credenciais (SEC-006, SEC-007; AI-043, UI-030; R08 §Q06)

- **Armazenamento:** Windows Credential Manager ou DPAPI (`ProtectedData`, escopo do usuário atual), atrás de `ICredentialStore`. Nenhum protege contra outro processo do **mesmo** usuário (inferência do R08): limitação declarada.
- **Nunca** em arquivo versionado, configuração em texto, log, evento, auditoria, contexto de modelo, pacote de diagnóstico ou captura de tela da UI (chave mascarada).
- **Teste canário:** uma chave fictícia reconhecível passa por todos os caminhos de configuração e chamada; varredura de logs, auditoria, temporários e saída de console deve achar zero ocorrências (doc 16).
- O SDK da Anthropic tem log de depuração por variável de ambiente e rastreamento OpenTelemetry: **desligados** em uso normal (R08 segunda passada).

### 3.6 Logs e auditoria (SEC-008, SEC-012; R10 §2 Q11 A)

**Registro de decisão** (JSON Lines, append-only, uma linha por decisão): `auditSchemaVersion`, `eventId`, `correlationId` (fala → interpretação → decisão → transmissão → ação), `monotonicTimestamp`, `wallClock`, `sessionId`, `stateVersion`, `controllerId`, entradas (hash e resumo), conjunto permitido do motor (resumo e hash), provedor/modelo/latência/tokens/tentativa, referência à saída bruta do modelo (armazenamento local protegido), `validatorVerdict` com códigos, `finalTransmission` (`modelText`/`template`/`silence`), `permissionDecisions[]`, `executedActions[]`, estado da parada, `audioDelivered`.

Regras: redação por tipo (campos sensíveis nunca gravados), não por busca de texto; rotação por tamanho; retenção configurável (`retention_policy`, doc 13) com padrões iniciais propostos: auditoria e histórico 90 dias, log técnico 14 dias, transcrições integrais 7 dias; tudo local, nunca no repositório. **Reconstituibilidade:** reproduzir a auditoria no motor gera as mesmas decisões (I9).

### 3.7 Validação de informações (SEC-005; NFR-011)

Toda fronteira de confiança valida: amostras do simulador (faixas, sentinelas, pausa — doc 03); banco (tipo de arquivo, versão do SQLite, integridade — doc 13); respostas de IA (doc 08); trilhas externas (doc 12); configuração (faixas e tipos); entrada da UI.

### 3.8 Tratamento de exceções e confiabilidade (SEC-009; NFR-014 a NFR-026)

- Exceção em módulo de domínio ou adaptador não derruba o processo: o módulo vai a estado degradado, publica o erro e a UI avisa; o núcleo segue.
- Situações excepcionais da seção 13 do master prompt: comportamento detalhado no doc 05 §14 (detecção, resposta, recuperação). Este documento acrescenta a regra comum: **preferir silêncio com aviso a transmissão sem fundamento** e nunca reemitir autorização antiga ao recuperar.
- Disjuntores: provedores de IA (doc 09), provedores de tráfego (doc 12), reconexão do SimConnect com recuo (doc 03).
- Integridade do banco (DATA-051): doc 13 §3.5.

### 3.9 Termos e conformidade (SEC-001 a SEC-003)

Sem contornar termos, sem engenharia reversa de autenticação, sem raspagem (docs 09, 11, 12); riscos contratuais abertos registrados (R-07, R-09, R-10); nenhum conteúdo do simulador, de addons ou de terceiros no repositório (CLAUDE.md).

### 3.10 Contratos e códigos

```text
interface IActionPermissionLayer { Task<CommandDecision> Request(CommandRequest r, CancellationToken ct); }
interface IEmergencyStop { bool IsStopped { get; } CancellationToken Token { get; } void Engage(string reason); void Release(UserAck ack); }
interface IAuditSink { void Append(AuditRecord r); bool Healthy { get; } }
interface ICredentialStore { void Set(string name, SecureValue v); SecureValue? Get(string name); void Delete(string name); }
```

Códigos (`SEC_`): `SEC_STOPPED`, `SEC_COMMAND_NOT_IN_CATALOG`, `SEC_ORIGIN_NOT_ALLOWED`, `SEC_VALUE_NOT_GROUNDED`, `SEC_CONFIRMATION_TIMEOUT`, `SEC_RATE_LIMITED`, `SEC_INVALID_ARGUMENT`, `SEC_AUDIT_UNAVAILABLE`, `SEC_CREDENTIAL_MISSING`.

## 4. Diagrama

```mermaid
flowchart TD
    REQ[CommandRequest: PM, injetor] --> STOP{Parada ativa?}
    STOP -- sim --> DENY[Negado + auditoria]
    STOP -- não --> CAT{No catálogo e origem permitida?}
    CAT -- não --> DENY
    CAT -- sim --> VAL{Valor com origem no Flight State?}
    VAL -- não --> DENY
    VAL -- sim --> CONF{Confirmação exigida e dada?}
    CONF -- não --> DENY
    CONF -- sim --> RATE{Dentro do limite de taxa e argumentos válidos?}
    RATE -- não --> DENY
    RATE -- sim --> AUD{Auditoria gravou?}
    AUD -- não --> DENY
    AUD -- sim --> EXEC[ISimConnectCommandSink com approvalRef] --> CHECK[Conferência por leitura]
```

## 5. Critérios de aceitação

| Critério | IDs |
|---|---|
| Teste de dependência: só o Action Permission Layer recebe `ISimConnectCommandSink`; nenhum caminho da saída do modelo chega à escrita | SEC-014, SEC-015, AI-017 |
| Para cada regra de 3.1, um caso que nega e outro que permite | PM-023 a PM-029, SEC-015 |
| Parada acionada em cada ponto do pipeline (IA pendente, TTS tocando, ação na fila, entre validação e despacho): zero escritas, chamadas e áudio novos depois do reconhecimento, inclusive sob concorrência | SEC-013, PM-031 |
| Auditoria indisponível → nenhuma execução nem transmissão automática | SEC-012, PM-030 |
| Reprodução da auditoria reproduz as decisões | SEC-012 |
| Chave canário não aparece em nenhum artefato | SEC-006, SEC-007, AI-043 |
| Corpus adversarial (metatexto, valores trocados, injeção por indicativo) rejeitado 100% | SEC-010, SEC-011, AI-071 a AI-082 |
| Cada situação excepcional do doc 05 §14 tem cenário de injeção de falha | NFR-014 a NFR-026 |
| Exceção forçada em cada módulo não derruba o processo | SEC-009 |
| Aviso de uso só em simulação visível na primeira execução | SEC-004 |

## 6. Itens a validar

| ID | Item | Fase |
|---|---|---|
| V15-01 | Catálogo de comandos efetivo por aeronave (eventos que funcionam) | 7 |
| V15-02 | Latência real da parada com o simulador em foco e o atalho global | 7 |
| V15-03 | Atalho global com o simulador como administrador | 1 |

## 7. Riscos

Ações já entregues ao SimConnect não são desfeitas pela parada; credenciais protegidas só contra outros usuários do Windows; a auditoria com falha fechada pode bloquear o uso se o disco encher (mitigado por rotação e aviso).

## 8. Pendências para o arquiteto-chefe

| ID | Pendência | Resolução (2026-12-10) |
|---|---|---|
| P15-01 | Auditoria com falha fechada para ações e transmissões automáticas | Aceito (R10 propôs; decisão do arquiteto-chefe) |
| P15-02 | O ATC Engine não pede comandos de cockpit; só o PM (níveis 2 e 3) e o injetor | Aceito |
| P15-03 | Padrões de retenção de 3.6 | Valores iniciais; ajustáveis pelo usuário |

## 9. Cobertura dos requisitos

| IDs | Onde | Situação |
|---|---|---|
| SEC-001 a SEC-004 | 1.1, 3.9 | coberto |
| SEC-005, NFR-011 | 3.7 | coberto |
| SEC-006, SEC-007, AI-043, UI-030 | 3.5 | coberto |
| SEC-008, SEC-012, DATA-062 | 3.6 | coberto |
| SEC-009, NFR-014 a NFR-026 | 3.8 (com doc 05 §14) | coberto |
| SEC-010 | 3.4 | coberto |
| SEC-011, AI-002, AI-013, ATC-003, ATC-104, TAXI-030 | 3.3 | coberto |
| SEC-013 | 3.2 | coberto; latência a medir |
| SEC-014, SEC-015, AI-005, AI-017 | 2.1, 3.1 | coberto |
| PM-023 a PM-031 | 3.1, 3.2 (com doc 08 §3.7) | coberto |
| AI-071 a AI-074, AI-076, AI-077, AI-079 a AI-082 | 3.3 (com doc 08) | coberto |
| DATA-051 | 3.8 (com doc 13) | coberto |
