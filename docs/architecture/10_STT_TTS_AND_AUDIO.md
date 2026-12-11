# 10 — Voz: STT, TTS e efeitos de rádio

## 1. Cabeçalho

- **Estado:** v1 (Fase 0, consolidação C5, 2026-12-10), escrito pelo arquiteto-chefe. Sem código de aplicação. Contratos comuns de `02_SYSTEM_ARCHITECTURE.md` não são alterados; pendências na seção 8.
- **Módulos donos:** STT Engine, TTS Engine, Radio Audio Processor e PTT Input Service (02 §2, linhas 11 a 14).
- **Fontes:** `R06_AUDIO_STT_TTS.md` (principal: §2 Q01–Q10, §3, §4); `R08_WINDOWS_UI.md` §Q03 (Raw Input); ADR-0014 (WPF, janela própria), ADR-0016 (Whisper local em CPU, Piper em processo separado, destinatário por botão), ADR-0001 (dicas de vocabulário só do banco do simulador), ADR-0003, ADR-0012; docs 05 (turno, renderer), 06 (estação, rádio transmissor, alcance), 08 (agentes).
- **Convenções:** todos os parâmetros de áudio e latência são **metas ou valores iniciais propostos (R06), a calibrar**; nenhum foi medido. Categorias do R06 preservadas.
- **Requisitos cobertos (53; seção 9):** FR-010; NFR-017, NFR-018, NFR-032, NFR-033; DATA-058; AUD-001 a AUD-047.

## 2. Módulos donos

### 2.1 PTT Input Service

- **Responsabilidade.** Ler dois botões de PTT — **rádio** (ATC) e **interfone** (PM) — de teclado ou HID (joystick/HOTAS), com o simulador em foco, e publicar pressionar/soltar; detectar conflito de atribuição (AUD-001, AUD-012, AUD-018, AUD-019; ADR-0016).
- **Entradas.** Raw Input (`WM_INPUT`) com `RIDEV_INPUTSINK`, que entrega dados em segundo plano e distingue dispositivos (R06 §2 Q03; R08 §Q03; DOCUMENTADO); exige janela com laço de mensagens (pode ser oculta, ADR-0014). Configuração dos botões.
- **Saídas.** `PttEvent { target: RADIO|INTERCOM, state: DOWN|UP, source: KEYBOARD|HID, deviceId, timestampUtc }`.
- **Falhas.** Botão não detectado ou dispositivo desconectado → `AUD_PTT_DEVICE_LOST` e aviso. Se o MSFS rodar com privilégio mais alto que o aplicativo, o isolamento de privilégios do Windows impede a leitura (R08): aviso com instrução.
- **Notas.** `RegisterHotKey` não entrega o evento de soltar; não serve para "segurar para falar" (R06 §2 Q03). Se o simulador capturar o dispositivo em modo exclusivo, a leitura pode falhar: só se comprova no simulador (V10-01). Recomenda-se usar botões sem atribuição no MSFS.

### 2.2 STT Engine

- **Responsabilidade.** Captar o microfone, aparar silêncio, transcrever e entregar `TranscriptReady` com o destinatário decidido pelo botão (AUD-002, AUD-003, AUD-006 a AUD-011, AUD-013 a AUD-017).
- **Entradas.** `PttEvent`; áudio do dispositivo de entrada (WASAPI via NAudio); `SttContext` com dicas de vocabulário montado pelo Flight Session Manager **só com dados do banco do simulador e do Flight State** (indicativo, pistas, vias, estações, procedimentos; ADR-0001).
- **Saídas.** `TranscriptReady { text, normalizedText, confidence, target, radioIndex, durationMs, engineId, modelId }`.
- **Falhas.** Ver 3.4.

### 2.3 TTS Engine

- **Responsabilidade.** Sintetizar o texto **já validado** (doc 08) com a voz da estação ou do PM; manter a voz consistente por estação; fila de fala com prioridade e interrupção (AUD-005, AUD-020 a AUD-032).
- **Entradas.** `SpeechItem { text, voiceKey, channel: ATC|PM|ATIS, priority, interruptible }` vindo do Flight Session Manager.
- **Saídas.** Áudio para o Radio Audio Processor e para o dispositivo de saída; eventos `TtsStarted`, `TtsFinished`, `SpeechInterrupted`.
- **Falhas.** Ver 3.6.

### 2.4 Radio Audio Processor

- **Responsabilidade.** Aplicar a cadeia de efeitos VHF ao áudio do ATC e o perfil de interfone ao do PM, com intensidade configurável e degradação por qualidade de sinal (AUD-033 a AUD-047).
- **Entradas.** Áudio sintetizado; `RadioProfile`; `signalQuality` calculado a partir da distância e do alcance da estação (doc 06 §3.3).
- **Saídas.** Áudio processado para a fila de reprodução.
- **Falhas.** Estágio com erro → áudio limpo com aviso de diagnóstico; nunca silêncio por falha de efeito.

Todos dependem só de `Contracts`; nenhum chama IA nem o simulador; nenhum grava áudio do usuário em disco além do buffer temporário em memória (CLAUDE.md: gravações de voz não vão ao repositório; retenção no doc 15).

## 3. Contratos técnicos

### 3.1 Captura e PTT (R06 §2 Q03, Q05)

- **Dispositivos** por `MMDeviceEnumerator`, guardados por **ID estável**, não por nome; entrada, saída ATC e saída PM configuráveis separadamente; reabertura automática quando o dispositivo volta (`AUDCLNT_E_DEVICE_INVALIDATED` tratado).
- **Formato:** captura em 16 kHz mono para o STT; reamostragem na borda.
- **Buffer circular com pré-roll:** começa ~100–150 ms antes do PTT e continua 150–300 ms depois de soltar (valores iniciais propostos), para não cortar a primeira e a última palavra.
- **Modos de PTT:** segurar para falar (padrão), alternar; ativação por voz (VAD) só como opção.
- **Meio-duplex:** não transcrever enquanto o TTS toca, salvo com PTT apertado.

### 3.2 Destinatário (ADR-0016; R06 §2 Q04)

1. O **botão** decide: rádio → ATC (pipeline do doc 05 §10, no rádio transmissor do cockpit, doc 06 §3.1); interfone → PM (doc 08).
2. A IA nunca decide o destinatário.
3. **Rede de segurança determinística**, não roteador: se o texto no botão de rádio parece comando ao copiloto ("flaps", "gear", "checklist" sem indicativo de estação), ou o inverso, o sistema pede confirmação ("Falou no rádio; enviar ao copiloto?") em vez de executar. Listas de termos por destinatário, sem LLM.
4. Alternativas opcionais: um PTT + modificador (Shift+PTT = interfone) para quem tem um botão só; palavra de ativação só em modo mãos livres, sempre com confirmação.

### 3.3 VAD e ruído

- **Silero VAD** (MIT; <1 ms por bloco de 30 ms em uma thread de CPU, segundo o projeto; DOCUMENTADO) para aparar silêncio sob PTT e, no modo por voz, detectar fala; silêncio de fim de fala 700–1.000 ms no modo por voz (frases de ATC têm pausas entre grupos de números).
- **Supressão de ruído** (RNNoise, BSD-3-Clause) desligada por padrão: supressores de conversa podem piorar o STT; só ligar se a comparação de WER mostrar ganho (V10-03).
- **Eco:** fone de ouvido recomendado; com PTT apertado o TTS fica mudo (barge-in, 3.7).

### 3.4 STT (ADR-0016; R06 §2 Q01, Q02)

| Item | Decisão |
|---|---|
| Motor padrão | whisper.cpp via **Whisper.net** (MIT), modelo multilingual *small* quantizado, **em CPU** (a GPU é do simulador) |
| Opções | modelo `medium`/turbo em GPU com aviso de VRAM; provedor de nuvem (por exemplo Azure Speech com lista de frases) atrás de `ISttEngine`, opcional; Parakeet v3 via sherpa-onnx como candidato de benchmark |
| Idioma | `en`, `pt` ou `auto`, por estação/perfil (doc 05) |
| Vocabulário | dicas (prompt inicial) com indicativo, pistas, vias, estações e procedimentos **do banco do simulador**; suporte a prompt na API .NET do Whisper.net **a confirmar** (R06 §6) |
| Pós-processamento | normalização determinística de números, letras fonéticas e indicativos para a forma que o doc 05 §8 e o validador esperam |
| Confiança | baixa confiança → `SayAgain` pelo controlador ou confirmação na UI, conforme a configuração (AUD-017) |

Falhas (NFR-017): erro do motor → `AUD_STT_FAILED` e entrada por texto/menu na UI (doc 14); transcrição vazia ou muito curta → `AUD_STT_EMPTY`, nenhuma chamada à IA; tempo de STT acima do limite → `AUD_STT_TIMEOUT` e "say again". Qualidade em fraseologia ATC em português: **desconhecida**; nenhum modelo de ATC em pt-BR foi encontrado (R06).

**Privacidade:** a transcrição é dado, nunca instrução ao sistema (doc 08 §3.10); áudio e transcrições não vão para o repositório nem para logs compartilháveis (doc 15).

### 3.5 TTS e vozes (ADR-0016; R06 §2 Q06, Q07)

| Motor | Papel | Licença e observações |
|---|---|---|
| **Piper** | padrão para inglês e pt-BR | motor GPL-3.0 (`OHF-Voice/piper1-gpl`; repositório original arquivado em 2025-10-06); **processo separado instalado pelo usuário**, sem embutir nem redistribuir motor ou vozes; vozes pt-BR com cadeia CC0 (faber, cadu, jeff); vozes inglesas verificadas uma a uma |
| Kokoro | segunda opção local, mais variedade em inglês | Apache-2.0; só 3 vozes pt-BR |
| Voz do Windows | contingência | parte do sistema; vozes pt-BR instaladas não verificadas |
| Nuvem (por exemplo Azure Speech) | opcional, com chave do usuário | preço não confirmado (R06 §6) |
| XTTS-v2, Chatterbox | fora do núcleo | licença dos pesos não lida; projeto sem manutenção / encerrado |

**Voz consistente por estação** (AUD-028 a AUD-032):

- Chave `StationKey = { airportIcao, role, frequencyId }` (doc 06 §3.3). A mesma chave mantém a mesma voz na sessão, inclusive depois de handoff de volta.
- Atribuição no primeiro contato: `hash(sessionSeed, StationKey) mod N` no pool de vozes do idioma, sem repetir voz de estação ativa e alternando masculina/feminina quando houver; o usuário pode fixar voz por papel (AUD-031). A semente da sessão é aleatória (AUD-030) ou fixa para testes.
- `VoiceProfile = { engine, voiceId, speakerId?, lengthScale (0,9–1,1), pitchSemitones (±1–2), language, radioProfileId }`: variação de velocidade e tom multiplica um pool pequeno, sobretudo em pt-BR.
- O mapa `StationKey → VoiceProfile` é gravado na sessão (doc 05 §2.4) e reaproveitado se ela for retomada.
- **PM**: voz fixa dedicada, fora do pool dos controladores, perfil de interfone.
- Sotaques (AUD-025) limitados às vozes disponíveis nos motores instalados.

Falhas (NFR-018): motor indisponível → próximo da cadeia (Piper → Kokoro → voz do Windows); nenhum disponível → `AUD_TTS_UNAVAILABLE`, transcrição na UI e som de aviso (doc 05 §14 item 5).

### 3.6 Cadeia de efeitos VHF (R06 §2 Q08)

Base documentada: voz VHF aeronáutica em AM com áudio útil de ~3–4 kHz. A norma de áudio do Anexo 10 **não foi lida**: todos os números abaixo são valores iniciais propostos, ajustáveis de ouvido e por inteligibilidade.

| # | Etapa | Valores iniciais |
|---|---|---|
| 1 | Normalização | pico −3 dBFS |
| 2 | Passa-alta | Butterworth 2ª ordem, 300 Hz |
| 3 | Passa-baixa | Butterworth 4ª ordem, 3.000 Hz (2.800–3.400 ajustável) |
| 4 | Realce de presença | +3 a +4 dB em 1,5–2 kHz, Q = 1 |
| 5 | Compressor | limiar −20 dB, razão 6:1, ataque 5 ms, liberação 80 ms |
| 6 | Saturação suave | tanh, drive 1,5–2,5, mistura 70/30 |
| 7 | Ruído de fundo | ruído rosa e branco filtrado 300–3.000 Hz, de −42 dB (perto) a −22 dB (longe) |
| 8 | Interferência | batimento 900–1.100 Hz a −45 dB; estática em cliques de 1–5 ms, 0,2–2 por segundo |
| 9 | Desvanecimento | ±1–2 dB, 0,3–1,5 Hz |
| 10 | Squelch | clique de 5–10 ms e ruído abrindo em 20–40 ms no início; cauda de ruído de 80–150 ms no fim |
| 11 | Cortes (opcional) | silêncios de 30–120 ms, 0–3 por transmissão, só com sinal muito fraco |
| 12 | Limitador | teto −1 dBFS |

- **Qualidade de sinal:** `q = 1 − clamp(d / alcance, 0, 1)`, com o alcance da estação do doc 06 §3.3; ruído, passa-baixa, estática e cortes variam com `q`. **Quem decide se a estação é ouvida é o resolvedor e o motor, não o DSP** (ADR-0001).
- **Intensidade** (AUD-046): controle geral 0–1 (padrão 0,5) e subcontroles de ruído, distorção e banda; perfis `ClearAtc`, `Standard`, `Heavy`, `Off`.
- **PM — interfone** (AUD-047): sem squelch, estática nem degradação; banda 150–200 Hz a 4.500–5.000 Hz; compressão 2:1; ruído de cabine opcional a −55 dB. Claramente diferente do ATC; pode sair em dispositivo separado.
- Ruídos e cliques gerados por procedimento (sem arquivos de áudio de terceiros).
- **Inteligibilidade** (AUD-045): conjunto sintético passado pelo STT com intensidade 0; 0,5; 1 — o ajuste só é aceito se o WER subir pouco (limite a definir com o doc 16).

### 3.7 Fila de reprodução e interrupção

- Prioridade: emergência > ATC > PM > ATIS. Uma fala por estação de cada vez; o PM não fala por cima de transmissão em andamento, salvo emergência.
- **Barge-in:** ao apertar qualquer PTT, a reprodução para com rampa de ~20 ms e os itens marcados como interrompíveis são descartados (R06 §2 Q05).
- Volume do canal ATC segue `COM VOLUME` do cockpit quando disponível (doc 06 §3.1); escuta só se o rádio daquela frequência estiver apto a receber.
- Threads dedicadas para captura e reprodução; filas limitadas para não acumular áudio velho.

### 3.8 Orçamento de latência (R06 §2 Q09; NFR-032, NFR-033)

| Etapa | Meta (proposta, não medida) |
|---|---|
| Soltar PTT → buffer pronto | até 50 ms (cauda até 300 ms) |
| VAD | menos de 10 ms |
| STT de frase curta | 0,3–1,5 s em CPU (estimativa) |
| ATC Engine | menos de 20 ms |
| IA | **variável; medir** (nenhum provedor publica números) |
| TTS, primeiro áudio | 0,1–0,6 s (estimativa) |
| DSP | menos de 10 ms por frase |
| Buffer de saída | 30–100 ms |

Total sem IA ≈ 1–3 s. Reduções: aquecer STT e TTS no arranque; síntese por frase, tocando a primeira enquanto a segunda é sintetizada; pré-síntese de frases e números frequentes por voz; gabarito quando a IA não estiver disponível; medir p50/p95 por etapa nos logs (V10-02).

### 3.9 Configurações (AUD-009 a AUD-017, DATA-058; R06 §2 Q10)

| Configuração | Faixa / padrão (proposta) |
|---|---|
| Dispositivo de entrada; saídas ATC e PM | ID estável; padrão do sistema; botão de teste e medidor |
| Idioma do STT | `en`, `pt`, `auto`; por estação |
| Sensibilidade | ganho −12 a +24 dB; limiar do VAD 0,3–0,8 (0,5) |
| PTT | dois botões; segurar/alternar; teclado ou HID; captura por "pressione agora"; aviso de conflito |
| VAD | ligado/desligado; silêncio de fim 400–1.200 ms; pré-roll 100–300 ms (150) |
| Cancelamento de ruído | desligado / RNNoise / filtro simples (desligado) |
| Tratamento de entrada | passa-alta 80 Hz; normalização; AGC opcional |
| Tempos máximos | fala 30 s; STT 8 s; resposta 15 s → "say again" ou erro |
| Confirmação de transcrição | `Off` / `LowConfidence` (padrão) / `Always`; aceitar, editar ou descartar por botão ou voz |
| Vozes e efeitos | voz por papel; intensidade de rádio (0,5) |
| Motores | STT/TTS local ou nuvem; modelo; threads; GPU sim/não (padrão local, CPU) |

Guardadas em `user_data.db` (ADR-0018); nenhum segredo fora do `ICredentialStore`.

### 3.10 Interfaces e eventos (R06 §4, adaptados a 02)

```text
interface IPttInputService { event PttChanged(PttEvent); void Configure(PttBindings); }
interface ISttEngine       { Task<SttResult> TranscribeAsync(AudioClip clip, SttContext ctx, CancellationToken ct); }
interface ITtsEngine       { Task<AudioClip> SynthesizeAsync(TtsRequest req, CancellationToken ct); }
interface IRadioAudioProcessor { AudioClip Apply(AudioClip clip, RadioProfile profile, double signalQuality); }
interface IVoiceAssigner   { VoiceProfile Resolve(StationKey key, string language); }
interface IAudioQueue      { void Enqueue(SpeechItem item); void StopAll(string reason); }
```

| Evento | Publicador | Observação |
|---|---|---|
| `PttPressed` / `PttReleased` | PTT Input Service | observação: `stateVersion: null` |
| `SpeechCaptured` | STT Engine | duração; sem áudio no evento |
| `TranscriptReady` | STT Engine | consumido pelo Flight Session Manager (doc 05 §10.1) |
| `TranscriptConfirmed` | STT Engine | quando a confirmação está ativa |
| `TtsStarted` / `TtsFinished` / `SpeechInterrupted` | TTS Engine | — |
| `AudioDeviceLost` / `AudioDeviceRestored` | STT/TTS Engine | — |

Códigos (`AUD_`): `AUD_DEVICE_LOST`, `AUD_PTT_DEVICE_LOST`, `AUD_PTT_CONFLICT`, `AUD_STT_FAILED`, `AUD_STT_EMPTY`, `AUD_STT_TIMEOUT`, `AUD_STT_LOW_CONFIDENCE`, `AUD_TTS_UNAVAILABLE`, `AUD_TTS_VOICE_MISSING`, `AUD_MODEL_NOT_FOUND`.

## 4. Diagrama

```mermaid
flowchart LR
    PTTR[PTT rádio] --> ROUT[Destinatário pelo botão]
    PTTI[PTT interfone] --> ROUT
    MIC[Microfone WASAPI] --> BUF[Buffer circular com pré-roll] --> VAD[VAD Silero] --> STT[STT Whisper.net small CPU]
    ROUT --> STT
    STT --> CONF{Confiança}
    CONF -- baixa --> ASK[Confirmação ou say again]
    CONF -- ok --> CHK[Rede de segurança do destinatário]
    CHK -- rádio --> ATC[Turno ATC: doc 05 e 08]
    CHK -- interfone --> PM[PM Agent: doc 08]
    ATC --> VOICE[Voz da estação]
    PM --> VOICEPM[Voz fixa do PM]
    VOICE --> TTS[TTS Piper / Kokoro / Windows]
    VOICEPM --> TTS
    TTS --> FX{Perfil}
    FX -- ATC --> VHF[Cadeia VHF com qualidade de sinal]
    FX -- PM --> INT[Interfone]
    VHF --> Q[Fila com prioridade e barge-in] --> OUT[Saída]
    INT --> Q
    PTTR -. interrompe .-> Q
    PTTI -. interrompe .-> Q
```

## 5. Critérios de aceitação

| Funcionalidade | Critério | IDs |
|---|---|---|
| PTT | Pressionar e soltar de teclado e de HID geram eventos com o alvo correto, com outra janela em foco | AUD-001, AUD-012, AUD-019 |
| Destinatário | O destinatário vem só do botão; frase de copiloto no botão de rádio gera pedido de confirmação | AUD-004, AUD-018, AUD-019 |
| STT | Corpus sintético (TTS de vozes CC0) transcrito; WER medido em inglês e pt-BR, com e sem efeito; limite **a definir após medição** | AUD-003, AUD-006, AUD-007, NFR-032 |
| Dicas | Nenhuma dica de vocabulário fora do banco do simulador e do Flight State | AUD-006 (ADR-0001) |
| Falhas | Falha de STT abre a entrada por texto; falha de TTS mostra a transcrição; nenhum turno trava | NFR-017, NFR-018 |
| Vozes | Mesma `StationKey` → mesma voz na sessão; estações ativas com vozes distintas; PM com voz própria | AUD-020 a AUD-032 |
| Efeitos | Cada estágio da cadeia é ativado e medido por teste de espectro (por exemplo, energia acima de 3,4 kHz atenuada); intensidade 0 dá voz limpa | AUD-033 a AUD-046 |
| ATC × PM | Perfis de áudio distintos e saídas configuráveis separadamente | AUD-047 |
| Interrupção | Apertar PTT corta a reprodução em menos de 50 ms (meta) | AUD-001 |
| Configurações | Cada item de 3.9 persiste e altera o comportamento | AUD-009 a AUD-017, DATA-058 |

## 6. Itens a validar no simulador real

| ID | Item | Fase |
|---|---|---|
| V10-01 | Raw Input com o MSFS 2020 em foco, em janela e em tela cheia; HOTAS; dispositivo em modo exclusivo | 1 |
| V10-02 | Latência por etapa e total (p50/p95), com e sem IA (Q-07) | 3 |
| V10-03 | WER real com áudio do cockpit e microfones comuns; efeito do RNNoise | 3 |
| V10-04 | Uso de CPU do STT e do TTS ao lado do simulador e impacto nos quadros por segundo | 3 |
| V10-05 | Suporte a prompt de vocabulário no Whisper.net | 3 |

## 7. Riscos herdados

- Qualidade do STT em fraseologia pt-BR desconhecida; nenhum modelo de ATC em português encontrado (R06).
- Piper em GPL-3.0 com projeto buscando mantenedores; licença do repositório indefinida (R-06): processo separado instalado pelo usuário.
- Latência total depende da IA, sem números oficiais.
- Conflito de botões com o simulador e captura exclusiva de dispositivos.

## 8. Pendências para o arquiteto-chefe

| ID | Pendência | Resolução (2026-12-10) |
|---|---|---|
| P10-01 | Eventos `PttPressed`/`PttReleased` em vez de um `PttChanged` genérico (nome em particípio, 02 §4) | Aceito |
| P10-02 | Limite de WER aceitável para STT e para o efeito de rádio | Doc 16 define o método; valor depois da medição (V10-03) |
| P10-03 | Vozes do Windows em pt-BR | Conferir na Fase 3 |

## 9. Cobertura dos requisitos

| IDs | Tema | Onde | Situação |
|---|---|---|---|
| FR-010 | Comunicação por voz | 2, 4 | coberto |
| NFR-017, NFR-018 | Falhas de STT e TTS | 3.4, 3.5 | coberto |
| NFR-032, NFR-033 | Latência | 3.8 | metas; medição na Fase 3 |
| DATA-058 | Configurações de áudio | 3.9 | coberto (esquema no doc 13) |
| AUD-001 a AUD-005 | PTT, captura, STT, encaminhamento, TTS | 2, 3.1, 3.2 | coberto |
| AUD-006 a AUD-008 | STT de fraseologia, local, nuvem | 3.4 | coberto; qualidade pt-BR a medir |
| AUD-009 a AUD-017 | Configurações de entrada | 3.9 | coberto |
| AUD-018, AUD-019 | ATC × PM; destinatário confiável | 3.2 | coberto (botão físico) |
| AUD-020 a AUD-032 | Vozes, idiomas, perfis, consistência | 3.5 | coberto; sotaques limitados às vozes instaladas |
| AUD-033 a AUD-047 | Efeitos de rádio, intensidade, ATC × PM | 3.6 | coberto; parâmetros a calibrar |
