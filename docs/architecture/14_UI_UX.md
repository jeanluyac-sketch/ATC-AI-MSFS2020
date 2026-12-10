# 14 — Interface do usuário

## 1. Cabeçalho

- **Estado:** v1 (Fase 0, consolidação C5, 2026-12-10), escrito pelo arquiteto-chefe. Sem código de aplicação.
- **Módulo dono:** User Interface (02 §2, linha 25).
- **Fontes:** `R08_WINDOWS_UI.md` (principal: §2 Q01–Q09, §3.1 a §3.3, §4, segunda passada de 2026-12-07); ADR-0014 (C#, .NET 10 LTS, WPF, MVVM, processo único), ADR-0016 (dois PTT), ADR-0017 (cartas só links), ADR-0018; docs 05, 06, 09, 10, 11, 12, 13, 15.
- **Requisitos cobertos (50; seção 9):** UI-001 a UI-034; DATA-021, DATA-044, DATA-052; ATC-082; AI-041 a AI-043, AI-058, AI-075; AUD-009, AUD-012, AUD-017, AUD-031, AUD-046; TRF-033; CHT-013.

### 1.1 Regras

1. **A UI não chama módulos de domínio** (02 §3 regra 6): lê instantâneos (`UiSnapshot`, no máximo 10 Hz) e envia comandos (`IUiCommands`). Nenhum módulo depende da UI.
2. **Só o texto validado** aparece como transcrição de ATC ou PM (AI-075); nada de JSON, códigos internos ou metadados na área de transcrição.
3. **Rótulo de origem visível** em todo dado operacional que não seja do simulador: `APP_RULE` (zonas, delegações, regras regionais), `USER`, `EXTERNAL` (tráfego externo, cartas) — 02 §9; DATA-044.
4. **Discreta e utilizável no cockpit** (UI-034): modo compacto, modo minimizado e PTT por botão físico; nada exige o mouse durante o voo.

## 2. Módulo dono: User Interface

- **Responsabilidade.** Janelas WPF (MVVM, `Microsoft.Extensions.Hosting`), modos de exibição, telas e configurações; exibir estado e alertas; coletar escolhas do usuário (desambiguação de estação, confirmação de transcrição e de proveniência, confirmação de comandos do PM, checklist do ATC nativo); hospedar a janela que recebe mensagens do SimConnect e do Raw Input (ADR-0014) — essa janela pode ser oculta e é independente das janelas visíveis.
- **Entradas.** `UiSnapshot` (derivado do Flight State pelo Flight Session Manager); eventos de alerta; listas de opções (dispositivos, vozes, modelos) pelas interfaces de leitura de cada módulo.
- **Saídas.** Comandos de `IUiCommands`; configurações pelo Configuration Manager; credenciais pelo `ICredentialStore` (o valor digitado vai direto ao cofre, nunca a um ViewModel persistido).
- **Dependências.** Só `Contracts`.
- **Falhas.** Exceção na UI não derruba o núcleo; o núcleo segue sem UI e a janela é reaberta. Snapshot vencido é exibido com indicação de "dados parados".

## 3. Contratos técnicos

### 3.1 Modos de exibição (R08 §3.2)

| Modo | Conteúdo | Uso |
|---|---|---|
| Completo | janela com abas (3.2) | preparação, configuração, diagnóstico |
| Compacto | faixa fina: conexão, controlador ativo, COM ativo/espera com estação, última transmissão, PTT, parada de emergência, alertas | durante o voo (UI-025) |
| Minimizado | ícone na bandeja com estado e menu rápido | voo sem janela (UI-026) |
| Segundo monitor | layout completo ou só transcrições (UI-022) | quem tem dois monitores |
| Painel no simulador | opcional, **fase posterior**, somente leitura (estado, última transmissão, parada de emergência); comunicação por servidor local em loopback com token (R08 §2 Q04; COMPROVADO só por projetos de comunidade) | VR e tela cheia exclusiva |

**Sempre visível** (UI-021): opção `Topmost`; funciona com o simulador em janela ou janela sem bordas; em tela cheia exclusiva não é garantido (R08 §2 Q02; V14-01). Por isso o produto funciona por voz e PTT sem depender de janela visível (requisito derivado do R08).

### 3.2 Telas (R08 §3.2)

1. **Voo** — conexão, aeronave, aeroporto, fase.
2. **Comunicações** — estação e frequências por rádio, transcrições ATC e PM separadas, estado de STT/TTS, PTT.
3. **Navegação** — plano de voo, rota de táxi, informações de navegação do simulador.
4. **Tráfego** — detectado e injetado, separados, com origem.
5. **Dados do simulador** — estado e versão do banco, extração/atualização, diagnóstico de pacotes e proveniência.
6. **Cartas externas** — só se habilitada (ADR-0017), com selo fixo (doc 11 §3.5).
7. **Histórico** — sessões, transmissões, decisões auditadas.
8. **Configurações** — voz, PTT e áudio, IA e provedores, perfil regional e idioma, janela, tráfego, autonomia do PM.
9. **Diagnóstico e logs** — saúde dos módulos, latências, exportar pacote de diagnóstico sem credenciais.

Itens transversais: **botão de parada de emergência** dos agentes sempre visível em todos os modos (doc 15); indicador da camada de permissões e do nível de autonomia do PM; indicador do modo de IA (online, local, contingência; doc 09).

### 3.3 Mapa dos itens da seção 14 do master prompt (R08 §3.3)

| Item | Tela / modo | IDs |
|---|---|---|
| Conexão com o simulador | Voo; ícone no compacto | UI-002 |
| Estado da aeronave | Voo (cartão "Aeronave") | UI-003 |
| Aeroporto atual | Voo; compacto | UI-004 |
| Fase do voo | cabeçalho; compacto | UI-005 |
| Controlador ativo | Comunicações; compacto | UI-006 |
| Frequência atual e em espera | Comunicações; compacto, com estação resolvida e estado `RESOLVED`/`AMBIGUOUS`/`UNKNOWN` | UI-007, UI-008 |
| Transcrições ATC e PM | Comunicações, fluxos separados; última linha no compacto | UI-009, UI-010, AI-075 |
| Estado de STT e TTS | barra de status | UI-011, UI-012 |
| Provedor e modelo de IA | barra de status; Configurações | UI-013 |
| Tráfego detectado e injetado | Tráfego (listas separadas, origem visível) | UI-014, UI-015, TRF-033 |
| Navegação do simulador | Navegação, com origem "simulador" | UI-016 |
| Estado e versão do banco | Dados do simulador; alerta no compacto se desatualizado | UI-017, DATA-052 |
| Cartas externas | aba isolada | UI-018, CHT-013 |
| Plano de voo | Navegação (origem: simulador, arquivo, usuário) | UI-019 |
| Rota de táxi | Navegação: vias, próximo ponto de espera, progresso; próxima instrução no compacto | UI-020 |
| Sempre visível, segundo monitor | Configurações > Janela | UI-021, UI-022 |
| Atalhos globais e PTT | Configurações > Atalhos, com detecção de conflito; botão PTT no compacto | UI-023, UI-024, AUD-012 |
| Janela compacta, modo minimizado | modos de 3.1 | UI-025, UI-026 |
| Painel de configurações | tela 8 | UI-027 |
| Seleção de vozes | Configurações > Voz (voz por papel, intensidade de rádio) | UI-028, AUD-031, AUD-046 |
| Seleção de modelos e configuração de APIs | Configurações > IA e Provedores (chave mascarada, teste de conexão, teto de gasto) | UI-029, UI-030, AI-041 a AI-043, AI-058 |
| Histórico de voo | tela 7 | UI-031 |
| Exportação/atualização do banco | Dados do simulador > Extrair/Atualizar (progresso, cancelar, relatório) | UI-032 |
| Diagnóstico de pacotes e cenários | Dados do simulador > Diagnóstico; confirmação de proveniência pelo usuário (doc 04) | UI-033, DATA-021 |

### 3.4 Interações que só a UI faz

| Interação | Origem | Destino |
|---|---|---|
| Escolher a estação numa frequência ambígua | `FrequencyAmbiguous` (doc 06) | `IAtcStationResolver.ApplyUserChoice` |
| Confirmar ou editar transcrição | modo `LowConfidence`/`Always` (doc 10) | `TranscriptConfirmed` |
| Entrada por texto quando o STT falha | `AUD_STT_FAILED` | `PilotTransmission` por texto (doc 05 §14 item 4) |
| Confirmar comando proposto pelo PM | `PmActionProposed` (doc 08 §3.7) | Action Permission Layer |
| Confirmar proveniência de aeroporto | diagnóstico (doc 04) | `ConfirmProvenance` |
| Checklist do ATC nativo | primeira utilização e `UncommandedRadioChangeDetected` (doc 06 §3.8) | configuração |
| Perfil regional e idioma | Configurações | `session.profile` (ATC-082) |
| Modo de tráfego (nativo, personalizado, ambos, desligado) | Configurações | doc 12 (TRF-033) |
| Parada de emergência | botão, atalho | doc 15 |

### 3.5 Contratos (R08 §4)

```text
interface IUiStateStream  { event SnapshotPublished(UiSnapshot s); }         # ≤ 10 Hz, imutável
interface IUiCommands {
    void StartPtt(target); void StopPtt(target);              # espelho do botão físico na tela
    void EmergencyStop(); void ResumeAgents();
    void SetProviderKey(name);                                # o valor vai direto ao ICredentialStore
    void RefreshSimDatabase(); void ExportDiagnostics();
    void ChooseStation(radioIndex, stationId); void ConfirmTranscript(id, text?);
    void ApprovePmAction(proposalId, approve: bool);
}
interface IHotkeyService { void Register(id, gesture); event Pressed(id); event Released(id); }   # Raw Input (doc 10)
```

`UiSnapshot` = projeção do Flight State: `connection`, `aircraft` (resumo), `airport`, `phase`, `radios[]` com `StationResolution`, `atc` (controlador ativo), `comms` (últimas transmissões validadas), `stt`, `tts`, `ai` (provedor, modelo, modo, orçamento), `traffic` (contagens e listas), `navigation`, `database` (versão, atualidade), `flightPlan`, `taxi` (rota e progresso), `alerts`, `pm` (nível de autonomia, propostas pendentes).

Códigos (`UI_`): `UI_SIM_DISCONNECTED`, `UI_HOTKEY_CONFLICT`, `UI_CRED_MISSING`, `UI_DB_STALE`, `UI_SNAPSHOT_STALE`.

### 3.6 Acessibilidade e conforto

Contraste alto no modo compacto; tamanho de fonte configurável; todas as ações também por teclado; cores nunca como único indicador (alertas com ícone e texto); sons de alerta distintos da fraseologia.

## 4. Diagrama

```mermaid
flowchart LR
    FSM[Flight Session Manager] -- UiSnapshot ≤10 Hz --> VM[ViewModels]
    VM --> W1[Janela completa]
    VM --> W2[Faixa compacta]
    VM --> W3[Ícone na bandeja]
    W1 -- IUiCommands --> CMD[Comandos]
    W2 -- IUiCommands --> CMD
    CMD --> FSM
    CMD --> CRED[(ICredentialStore)]
    HID[Teclado / HOTAS] -- Raw Input --> HW[Janela oculta de mensagens] --> PTT[PTT Input Service]
    HW --> SC[SimConnect Bridge]
```

## 5. Critérios de aceitação

| Critério | IDs |
|---|---|
| Cada item de 3.3 aparece na tela indicada com dados de um Flight State de fixture | UI-002 a UI-020 |
| Transcrições mostram só texto validado; nenhum campo interno aparece | AI-075, UI-009, UI-010 |
| Todo dado `APP_RULE`, `USER` ou `EXTERNAL` exibido tem o rótulo | DATA-044 |
| Modo compacto e minimizado operáveis sem mouse; PTT físico funciona com a janela sem foco | UI-024 a UI-026, UI-034 |
| Chave de API digitada não aparece em arquivo, log ou snapshot | AI-043, UI-030 |
| Banco desatualizado gera alerta visível no compacto | DATA-052, UI-017 |
| Parada de emergência acessível em todos os modos | (doc 15) |
| Teste de dependência: nenhum módulo referencia a UI | 02 §3 |

## 6. Itens a validar

| ID | Item | Fase |
|---|---|---|
| V14-01 | `Topmost` em cada modo de tela do MSFS 2020; segundo monitor; VR | 1 |
| V14-02 | Painel dentro do simulador (barra de ferramentas) depois de Sim Updates | 9 |
| V14-03 | Uso real no cockpit: legibilidade e distração do modo compacto | 3 |

## 7. Riscos

Tela cheia exclusiva e VR escondem janelas externas (mitigado por voz e PTT); painel no simulador sem documentação oficial (R08 §2 Q04); ícone de bandeja e instaladores não verificados em fonte oficial (R08 segunda passada).

## 8. Pendências para o arquiteto-chefe

| ID | Pendência | Resolução (2026-12-10) |
|---|---|---|
| P14-01 | Painel dentro do simulador fica para fase posterior | Aceito (roadmap, doc 17) |
| P14-02 | Empacotamento e instalação (MSIX × instalador próprio) e início com o simulador por `exe.xml` só com consentimento | Decidir na Fase 9; `exe.xml` modifica configuração do usuário |

## 9. Cobertura dos requisitos

| IDs | Onde | Situação |
|---|---|---|
| UI-001 | 2 (WPF, ADR-0014) | coberto |
| UI-002 a UI-020 | 3.3 | coberto |
| UI-021 a UI-026 | 3.1, 3.3 | coberto; `Topmost` em tela cheia exclusiva a validar |
| UI-027 a UI-033 | 3.2, 3.3 | coberto |
| UI-034 | 1.1, 3.1, 3.6 | coberto |
| DATA-021, DATA-044, DATA-052 | 3.3, 3.4 | coberto |
| ATC-082, AI-041 a AI-043, AI-058, AI-075 | 3.3, 3.4 | coberto |
| AUD-009, AUD-012, AUD-017, AUD-031, AUD-046 | 3.3, 3.4 | coberto |
| TRF-033, CHT-013 | 3.3, 3.4 | coberto |
