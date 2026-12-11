# R06 — Áudio: STT, TTS, PTT, VAD e efeitos de rádio VHF

Frente R06 · Sonnet 5.5 · datas de consulta: 2026-11-16 (primeira parte) e 2026-12-07 (retomada; a data de cada fonte está na seção 7) · estado: **completo com lacunas declaradas** (seção 6: preços de Azure e Google não lidos, relatório do Idiap ilegível, nenhuma medição própria de latência).

Convenções: "versão do simulador" é **não se aplica** para quase tudo aqui (áudio roda fora do processo do MSFS 2020). A única exceção é o PTT com o simulador em foco, que só se comprova com o MSFS 2020 em execução. Números marcados "meta" ou "proposta" são engenharia desta frente, não medição nem citação de fonte. Tudo que não foi aberto nesta consulta está marcado "não verificado nesta consulta".

---

## 1. Resumo executivo

1. **STT local padrão: whisper.cpp via Whisper.net (MIT), CPU por padrão, GPU opcional.** O modelo multilingual cobre inglês e português do Brasil; Whisper.net 1.9.1 (2026-06-01) tem runtimes CPU, CUDA 12/13, Vulkan, OpenVINO. Categoria: COMPROVADO (projetos públicos, pacote NuGet ativo). Confiança: média (falta medir qualidade e latência com fraseologia ATC).
2. **"Whisper + Piper" é hipótese parcialmente confirmada, com ressalvas.** Whisper segue viável. Piper mudou de repositório e de licença: o repositório original foi arquivado e o novo é **GPL-3.0**. Categoria: DOCUMENTADO. Confiança: alta.
3. **TTS local: Piper (processo separado) como padrão e Kokoro-82M como alternativa de qualidade.** As vozes pt_BR do Piper (faber, cadu, jeff) têm cadeia de licença CC0; a voz edresson é CC BY 4.0 (cadeia da base "ryan" não verificada). Kokoro é Apache-2.0, mas tem só 3 vozes pt-BR (pf_dora, pm_alex, pm_santa). Confiança: média.
4. **XTTS-v2 não é recomendado e Chatterbox está encerrado.** Os pesos do XTTS-v2 estão sob a Coqui Public Model License (CPML, texto completo não lido), a Coqui original está sem manutenção e o fork da Idiap tem código MPL-2.0. O Chatterbox declara no README que é "retired research and no longer maintained" desde agosto de 2026. Categoria: DOCUMENTADO. Confiança: alta quanto ao estado, baixa quanto ao alcance da CPML.
5. **Seleção de destinatário ATC × PM: dois botões de PTT físicos distintos como mecanismo primário.** A classificação por conteúdo fica como rede de segurança (ela nunca decide sozinha uma transmissão de rádio) e a palavra de ativação como opcional. Categoria: POSSÍVEL (desenho próprio, sem prova pública). Confiança: média-alta.
6. **PTT com o simulador em foco: Raw Input com `RIDEV_INPUTSINK` (teclado e HID de joystick/HOTAS) ou polling.** O Raw Input recebe eventos em segundo plano se registrado com essa flag. A página de `RegisterHotKey` só descreve a mensagem de pressionar; não documenta evento de soltar. XInput serve a gamepads no layout Xbox, não a HOTAS. Categoria: DOCUMENTADO. Se o MSFS 2020 em foco interfere, só o teste real diz.
7. **Cadeia de rádio VHF: passa-faixa ~300–3000 Hz, compressão forte, saturação suave, ruído proporcional à distância, squelch com cauda de ruído e cliques.** A faixa vem de fonte secundária (Wikipedia: 3 a 4 kHz de áudio na prática) e de um trecho de busca sobre o ITU (limite de 3000 Hz para equipamento antigo). Os valores iniciais dos filtros, do compressor e do ruído são **proposta de engenharia**, não norma. Categoria: POSSÍVEL. Confiança: média.
8. **O orçamento de latência não pode ser fechado com dados oficiais.** Nenhuma fonte lida traz latência de STT/TTS no hardware-alvo; a etapa de IA é variável a medir (premissa vinda da R05). O que se pode afirmar são metas e a lista do que medir. Categoria: POSSÍVEL. Confiança: baixa nos números, alta na estrutura.
9. **Nuvem é opcional e por chave/assinatura.** Azure Speech tem phrase list para vocabulário ATC e muitas vozes pt-BR; os preços do Azure não puderam ser lidos (a página mostra "$-"). Preços lidos: Deepgram Nova-3 e Aura, ElevenLabs, Whisper da OpenAI. Categoria: ASSINATURA. Confiança: média.
10. **Conflito com a premissa de repositório público e sem licença:** um motor GPL-3.0 (Piper) integrado ao app exige decisão do proprietário. Rodá-lo como processo separado reduz o acoplamento, mas isto é avaliação técnica, não parecer jurídico (seção 5).

---

## 2. Respostas às perguntas

### R06-Q01 — STT local e em nuvem

**Resposta direta.** Candidatos locais: (a) Whisper via whisper.cpp/Whisper.net, (b) faster-whisper, (c) sherpa-onnx com Whisper ou Parakeet TDT 0.6B v3 em ONNX, (d) Moonshine. Em nuvem: Azure Speech, OpenAI (modelos de transcrição), Deepgram, ElevenLabs Scribe. Tabela completa a seguir. Recomendação na seção 3.

**Tabela comparativa de STT**

| Motor | Licença (código / modelo) | Inglês · português do Brasil | Latência (dados disponíveis) | Integração .NET no Windows | CPU / GPU compartilhada com o simulador | Estado em 2026 | Categoria |
|---|---|---|---|---|---|---|---|
| **whisper.cpp** | MIT / pesos Whisper MIT | EN sim; pt sim (modelo multilingual, 99 idiomas). Variantes `.en` só inglês | Sem número oficial para o nosso hardware. Tabela de VRAM/velocidade do Whisper: tiny ~1 GB (~10x), small ~2 GB (~4x), medium ~5 GB (~2x), turbo ~6 GB (~8x), large ~10 GB (1x), medidos em A100 | Via Whisper.net (NuGet MIT, net8/9/10 e netstandard2.0), ou processo `whisper-server`/`whisper-cli` | CPU com AVX (há pacote NoAvx); GPU: CUDA, Vulkan (Windows x64), OpenVINO (Intel). Quantização inteira reduz memória | v1.9.5 em 2026-10-06 (ativo) | COMPROVADO |
| **Whisper.net** (binding) | MIT | idem | idem | Nativo .NET; 1.9.1 (2026-06-01), prévia 1.9.2 (2026-08-31); Windows 11 ou mais novo, VC++ Redistributable; CUDA 12 exige Toolkit ≥ 12.4.1; CUDA 13 ≥ 13.0.1; Vulkan ≥ 1.4.321.1 | idem; inclui VAD Silero na 1.9.1 | Ativo | COMPROVADO |
| **faster-whisper** (CTranslate2) | MIT / pesos MIT | idem | Benchmark do README (RTX 3070 Ti 8 GB): large-v2 fp16 1m03s e 4525 MB (openai fp16: 2m23s, 4708 MB); int8 59 s e 2926 MB. CPU i7-12700K, modelo small: int8 1m42s e 1477 MB de RAM (fp32 2m37s) | Python. Em .NET só como processo/serviço local (sidecar). Não há binding .NET oficial (não verificado nesta consulta) | GPU só NVIDIA (CUDA 12 + cuDNN 9); CPU int8 funciona | Última versão v1.2.1 em 2025-10-31 (sem versão nova em ~13 meses; atividade do repositório não verificada) | COMPROVADO |
| **sherpa-onnx** | Apache-2.0 | Roda Whisper, Parakeet, Moonshine, SenseVoice etc. | Sem números na página lida | NuGet `org.k2fsa.sherpa.onnx` 2.0.3 (2026-11-22), net6–net10 e netstandard2.0, runtime win-x64 como dependência | CPU (ONNX Runtime). GPU/DirectML: não confirmado na página lida | Ativo | COMPROVADO |
| **NVIDIA Parakeet TDT 0.6B v3** | Pesos CC-BY-4.0 (atribuição obrigatória) | 25 idiomas europeus, incluindo pt; treino com português europeu, benchmarks majoritariamente em português brasileiro. WER pt (greedy, sem LM): Fleurs 4,76 %, MLS 7,50 %, CoVoST 3,96 % | RTFx 3332,74 no Open ASR Leaderboard (hardware de servidor; não se transfere ao nosso caso) | Via sherpa-onnx (`sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8`, ~640 MB: encoder 622 MB) | Runtime NeMo exige GPU NVIDIA e prefere Linux; a rota ONNX roda em CPU. Whisper.net informa que prompts não são suportados no motor Parakeet | Lançado 2025-08-14 | COMPROVADO (via sherpa-onnx); POSSÍVEL para ATC |
| **Moonshine** | Código MIT; modelos MIT, exceto modelos legados não-streaming de idiomas não ingleses (Moonshine Community License, não comercial) | EN sim; **pt-BR não consta** na lista de STT (consta só em TTS) | Projetado para streaming de baixa latência; sem número | Sem .NET na página lida (via sherpa-onnx: possível) | Pequeno, orientado a borda | Não verificado quanto a versão | INDISPONÍVEL para pt-BR |
| **Whisper ajustado para ATC (jacktol/whisper-medium.en-fine-tuned-for-ATC)** | MIT | **Só inglês** | — | Mesma rota whisper.cpp/faster-whisper (existe variante faster-whisper) | medium ~5 GB de VRAM (tabela do Whisper) | Cartão marca como obsoleto em 2025-08-24 e aponta versão nova com WER de teste 6,5 % (não aberta) | COMPROVADO (em inglês) |
| **Azure Speech (nuvem)** | Serviço comercial | pt-BR com transcrição em tempo real e phrase list; en-US idem | Sem número oficial lido | Speech SDK para C#; `PhraseListGrammar` | Sem carga local | Ativo; 5 h/mês grátis (F0). Preço por hora **não lido** (a página mostrou "$-") | ASSINATURA |
| **OpenAI transcrição (nuvem)** | Serviço comercial | EN e pt (Whisper tem 98 idiomas segundo o guia) | Streaming (`stream=true`) no modelo atual; Whisper-1: US$ 0,006/min | HTTP | Sem carga local | A página do guia diz que `gpt-4o-transcribe`, `gpt-4o-mini-transcribe` e `whisper-1` estão obsoletos e serão desligados em 2027-02-26, e recomenda `gpt-transcribe` (parâmetros `prompt`, `keywords`, `languages`). Leitura via resumo automático da página; reconferir | ASSINATURA |
| **Deepgram Nova-3 (nuvem)** | Serviço comercial | Suporte a pt-BR **não verificado nesta consulta** | Streaming US$ 0,0048/min (monolíngue), 0,0058/min (multilíngue), marcado como promocional; crédito de US$ 200 | HTTP/WebSocket | Sem carga local | Ativo | ASSINATURA |
| **ElevenLabs Scribe (nuvem)** | Serviço comercial | pt não confirmado na página de preços | Tempo real US$ 0,22/h; lote US$ 0,20/h | HTTP | Sem carga local | Ativo | ASSINATURA |
| **Qwen3-ASR** | Apache-2.0 segundo um site secundário | 52 idiomas; pt **não confirmado** | — | Sem informação | — | Aparece em ranking de 2026 de fontes secundárias | POSSÍVEL (não verificado) |
| **Vosk, Windows Speech Recognition (System.Speech / Windows.Media.SpeechRecognition)** | — | — | — | — | — | **Não verificado nesta consulta**; não avaliados | — |

**Desempenho em CPU e em GPU compartilhada com o simulador (leitura dos dados acima).**
- CPU: o benchmark do faster-whisper mostra que o modelo *small* em int8 usa ~1,5 GB de RAM numa CPU de mesa moderna. O whisper.cpp tem quantização inteira equivalente. Os tempos do README foram medidos com 13 minutos de áudio em lote, **não** com frases de 3 a 8 s; eles servem só para comparar configurações entre si.
- GPU: o MSFS 2020 usa a GPU intensamente. Whisper medium ou turbo ocupa 5 a 6 GB de VRAM (tabela do Whisper) e disputa memória de vídeo e tempo de quadro com o simulador. A inferência dura 0,3–2 s (estimativa **não verificada**) por transmissão, mas cria picos que podem causar engasgo no simulador. Proposta: padrão em CPU com *small* ou *base* quantizado, poucos threads e prioridade abaixo do normal; GPU como opção do usuário, com *small*/*turbo* quantizado e teste de quadros. Medição é obrigatória (seção 6).

**Qualidade em ATC.** Whisper sem ajuste teve WER de 94,59 % no conjunto de avaliação do cartão do modelo ajustado (inglês, ATCO2 + UWB-ATCC), contra 15,08 % após o ajuste (versão marcada obsoleta; a nova teria 6,5 %). A tese da TU Delft (resultado de busca, não aberta) relata 13,5 % no ATCO2 e 1,17 % no ATCOSIM com divisão aleatória. Essas bases são de ATC real, com ruído e sotaque, e **não** representam áudio do MSFS, nem português brasileiro. Nenhum modelo ajustado para ATC em português foi encontrado nesta consulta. Isso não prova que não existe.

Categoria: COMPROVADO (motores) / POSSÍVEL (desempenho ATC no nosso caso). Versão do simulador: não se aplica. Evidências: [1], [2], [3], [4], [5], [6], [7], [8], [9], [10], [11], [12], [13], [14], [15], [16], [17].

---

### R06-Q02 — Reconhecimento de fraseologia aeronáutica

**Resposta direta.** Combinar quatro camadas: (1) prompt/vocabulário contextual, (2) modelo de domínio quando existir, (3) pós-processamento determinístico de números e indicativos, (4) validação contra o conjunto permitido pelo motor.

1. **Prompt inicial e palavras-chave.**
   - faster-whisper: `transcribe()` aceita `initial_prompt`, `hotwords` (ignorado se `prefix` estiver definido), `prefix`, `vad_filter`, `condition_on_previous_text` (padrão `True`) e `hallucination_silence_threshold`. Verificado no código-fonte (2026-12-07). Sugestão: `condition_on_previous_text=False` para evitar propagar alucinação entre transmissões curtas (proposta).
   - whisper.cpp e Whisper.net: o suporte a prompt na API .NET **não está documentado na página do Whisper.net** lida; confirmar na API do pacote (não verificado).
   - API OpenAI: o guia atual diz que o `whisper-1` aceita prompt de até 224 tokens, e o modelo `gpt-transcribe` oferece `keywords` (termos literais) e `prompt`.
   - Azure: phrase list com peso de 0,0 a 2,0, até 200 frases por lista (acima disso a latência aumenta; limite rígido de 200 frases e 3200 caracteres na pós-refinação multilíngue). Funciona em tempo real e na transcrição rápida, sem treino.
   - Conteúdo do prompt (proposta): indicativo do usuário (por extenso e em letras), ICAO do aeroporto, nomes de pistas ("runway two seven left"), nomes de taxiways do banco do simulador, nomes das estações ("Santos Tower"), fixos e SIDs *do simulador* (ADR-0001). Gerado pelo ATC Engine, nunca pela IA.
2. **Modelo ajustado.** Existe Whisper medium.en ajustado para ATC (MIT) para inglês. Para português do Brasil, nada encontrado. Opção futura: ajuste próprio, fora do escopo atual.
3. **Pós-processamento (determinístico, proposta).** Normalizar "tree/fife/niner/decimal/point" → dígitos; "alpha bravo" → letras; frequência "one two one decimal niner" → 121.9; "flight level" → FL; aliases do indicativo; português ("decimal", "unidade" etc.). Comparar com o conjunto de entidades válidas (indicativo ativo, taxiways e pistas do aeroporto) por distância de edição fonética; correspondência fraca → pedir confirmação ou repetição (nunca adivinhar).
4. **Confiança.** Whisper não entrega probabilidade calibrada por palavra de forma simples; usar `avg_logprob`/`no_speech_prob` (campos conhecidos do Whisper; **não verificado nesta consulta**) mais a distância ao conjunto permitido, para decidir "executar / confirmar / pedir de novo".
5. **Alucinação em silêncio ou ruído.** O cartão do whisper-large-v3-turbo avisa que a predição "pode incluir textos que não foram falados". Mitigar com VAD antes do STT e descartar transcrições curtas incoerentes ou fora do vocabulário.

Idiap (relatório de 2025 sobre prompting de Whisper e detecção de indicativos em ATC): o PDF não pôde ser lido (conteúdo comprimido); só se sabe do resultado de busca que o trabalho existe. Não afirmar resultados dele.

Categoria: DOCUMENTADO (parâmetros de prompt/phrase list) / POSSÍVEL (pipeline completo). Evidências: [4], [8], [11], [13], [14], [15], [16], [18], [19].

---

### R06-Q03 — PTT, VAD e supressão de ruído

**PTT com o simulador em foco.**
- **Raw Input.** A documentação diz que, com `RIDEV_INPUTSINK`, o aplicativo recebe dados em segundo plano; que qualquer HID (inclusive joystick) é registrado por Usage Page/Usage; e que, ao contrário do hook, distingue dispositivos do mesmo tipo (permite dois botões em dispositivos diferentes). A mensagem é `WM_INPUT`; teclado e HID trazem estados de pressionar e soltar. Necessita uma janela (pode ser message-only) com laço de mensagens. DOCUMENTADO [20].
- **`RegisterHotKey`.** Gera `WM_HOTKEY` ao pressionar; a página não documenta evento de soltar. Serve só como atalho de "clicar para falar" e alternância, não para "segurar para falar". Concorda com a R08. DOCUMENTADO [21].
- **XInput.** Descreve controladores com layout fixo (dois sticks, dois gatilhos, direcional, oito botões), até quatro. Não é a API para HOTAS genéricos. DOCUMENTADO [22]. Para joysticks/HOTAS: Raw Input (HID), ou DirectInput/biblioteca de terceiros (não avaliados aqui; **não verificado nesta consulta**), ou polling.
- **Conflito com o MSFS.** Se o mesmo botão estiver mapeado no simulador, ele também reage. Recomendação: usar botões sem atribuição no MSFS (ou perfil de controle dedicado). Se o jogo captura o dispositivo em modo exclusivo, a leitura por Raw Input pode ser afetada: **só se comprova no simulador real**.
- **Modos de PTT** (proposta): segurar para falar (padrão), alternar, e ativação por voz (VAD) somente como opção para teste.
- **Tempo de cauda:** continuar capturando 150–300 ms após soltar o botão e começar ~100 ms antes de apertar, via buffer circular (meta, proposta).

**VAD.**
- Silero VAD: licença MIT, modelo JIT ~2 MB, chunk de 30 ms ou mais processa em menos de 1 ms em uma thread de CPU, taxas 8000 e 16000 Hz, há exemplo C# na árvore do repositório. ONNX em CPU. DOCUMENTADO [23]. Whisper.net 1.9.1 e faster-whisper (`vad_filter`) já o integram [4][8][14].
- Uso: (a) sob PTT, aparar silêncio no início e no fim; (b) sem PTT, detectar fala. Riscos: ruído do cockpit/hélice falso-positivo; cortar o fim de palavras ("two" final); frases de ATC têm pausas longas entre grupos de números (limiar de silêncio de fim de fala curto demais corta a transmissão). Proposta: limiar de silêncio 700–1000 ms sem PTT; com PTT, a soltura do botão encerra.

**Supressão de ruído.**
- RNNoise: licença BSD-3-Clause; opera em PCM 16-bit mono a 48 kHz; o repositório do GitHub é "cópia de conveniência" (código-fonte oficial em gitlab.xiph.org); o modelo foi alterado desde a v0.1.1 e há uma versão "little" menor. DOCUMENTADO [24]. Estado de manutenção, binding .NET e custo de CPU: **não verificados nesta consulta**.
- Aviso técnico (proposta, não verificado): supressores de ruído de conversa podem degradar o ASR; tratar como opção ligável e comparar WER com e sem.
- A API WASAPI tem a interface `IAcousticEchoCancellationControl` para capturas com cancelamento de eco, disponível só se o endpoint a suportar. DOCUMENTADO [25]. Usar fone de ouvido elimina o problema do eco do TTS.

Categoria: DOCUMENTADO (APIs) / POSSÍVEL (integração no jogo). Versão do simulador: 2020 não verificado (PTT em foco precisa de teste). Evidências: [4], [8], [20]–[25].

---

### R06-Q04 — Seleção do destinatário (ATC × PM)

Opções comparadas:

| Mecanismo | Confiabilidade | Latência/atrito | Falha típica | Custo de implementação | Veredito |
|---|---|---|---|---|---|
| **A. Dois botões de PTT** (um "Rádio/ATC", outro "Copiloto/PM") | Muito alta: decisão física, determinística, antes do STT | Nenhum | Apertar o botão errado (reversível: o erro é visível) | Baixo (dois registros Raw Input) | **Primário** |
| **B. Palavra de ativação** ("Copiloto, …") | Média: depende do STT acertar 1 palavra; confunde com indicativo/ nome de estação | Baixo | Falso positivo ao falar de "copiloto" no rádio; falha com ruído | Médio | Opcional, só em modo mãos livres |
| **C. Classificação por conteúdo** (IA/regras) | Média a baixa: "Cleared for takeoff" ao PM é ambíguo; injeção de instrução via fala | Adiciona etapa de IA | Mistura PM e rádio (exatamente o que o master prompt proíbe) | Médio-alto | Rede de segurança, não decisor |
| **D. Um PTT + modificador** (Shift+PTT = PM) | Alta | Baixo | Esquecer o modificador | Baixo | Alternativa de teclado quando só há um botão |
| **E. Contexto do cockpit** (transmissor COM selecionado, frequência sintonizada) | Alta para ATC; não cobre PM | Nenhum | Dado de rádio de aeronave de terceiros inconsistente (R01) | Médio | Complemento: valida se há estação na frequência |

**Recomendação (proposta).**
1. Padrão: **A** (dois PTT). O ID do botão determina o `target` (`ATC` ou `PM`) no objeto de evento; o STT só transcreve; o roteador de destinatário não recebe sugestão da IA.
2. **Rede de segurança (C) como verificação, não como roteamento:** se o destinatário é ATC e o texto parece comando ao copiloto ("flaps", "gear", "checklist" e similares sem indicativo da estação), ou o inverso, exibir/pronunciar pedido de confirmação ("Falou com o ATC; deseja enviar ao copiloto?") em vez de executar. A regra é determinística (listas de verbos por destinatário), sem LLM.
3. **B** como modo opcional de mãos livres, sempre com confirmação.
4. ADR-0003 e a regra de que a IA nunca envia comandos ao simulador valem igual: o PM só executa ações pela camada de permissões (R04/R05).
5. Para o ATC, o canal de transmissão deve corresponder ao COM selecionado no cockpit (ADR-0004), com `ATC Station Resolver` decidindo quem ouve.

Categoria: POSSÍVEL (não há projeto público demonstrando este desenho exato; PTT duplo é prática comum em simuladores, **não verificada nesta consulta**). Evidências: [20] para a base de Raw Input; o resto é desenho.

---

### R06-Q05 — Captura e reprodução de áudio em .NET no Windows

**Resposta direta.** Usar **NAudio** (MIT) sobre WASAPI.
- NAudio 3.3.0 (2026-10-19), alvo mínimo `net9.0` (compatível com .NET 10); o NAudio 3 abandonou .NET Framework e .NET Standard 2.0, quem precisar deles fica no 2.x. Backends: WASAPI (`WasapiPlayer`, `WasapiRecorder`, classes legadas `WasapiOut`/`WasapiLoopbackCapture`), ASIO, WinMM. O repositório descreve um framework `NAudio.Effects` com EQ/filtragem, compressor, limitador, saturação, lo-fi, modulação e reverb. Mantenedor: "projeto de horas vagas" (resposta pode demorar). DOCUMENTADO [26][27]. Se a API de `BiQuadFilter` (NAudio 2.x) sobrevive no 3.x: **não verificado nesta consulta**.
- WASAPI: entrega streams a um endpoint, a engine mistura streams de aplicativos no modo compartilhado, `AUDCLNT_E_DEVICE_INVALIDATED` aparece quando o dispositivo some (tratar para fone desconectado); `IAudioClient3` permite pedir periodicidade menor no modo compartilhado. DOCUMENTADO [25].
- Alternativas (miniaudio, OpenAL, CSCore): **não verificadas nesta consulta**.

**Desenho proposto.**
- **Dispositivos:** enumeração por `MMDeviceEnumerator` (por ID estável, não por nome); entrada e saída configuráveis separadamente; saída ATC e saída PM podem ser dispositivos distintos (ex.: ATC no fone, PM no mesmo ou em outro canal). Reabrir ao receber evento de mudança de dispositivo.
- **Taxa:** capturar em 16 kHz mono (para STT), processar rádio em 24 ou 48 kHz conforme o TTS; reamostrar na borda.
- **Mixagem e fila:** uma fila de falas com prioridade (emergência > ATC > PM > ATIS), um `MixingSampleProvider` por canal e ducking leve entre canais. Uma fala por estação de cada vez; o PM não fala por cima de transmissão em andamento, salvo emergência.
- **Interrupção (barge-in):** ao apertar PTT, parar imediatamente a reprodução do ATC e do PM (cortar com rampa de ~20 ms para evitar clique) e descartar o restante da fila marcada como "interrompível". Isto também resolve o eco: com PTT apertado o TTS está mudo.
- **Meio-duplex:** não transcrever enquanto o TTS toca, a menos que haja PTT apertado.
- **Threads:** captura e playback em threads dedicadas de tempo real; DSP e TTS em outra thread; STT em outro pool com prioridade baixa; filas limitadas (backpressure) para não acumular áudio velho.

Categoria: DOCUMENTADO/COMPROVADO. Evidências: [25], [26], [27].

---

### R06-Q06 — TTS local, aberto e comercial

**Estado do Piper (verificado).**
- `rhasspy/piper`: **arquivado pelo proprietário em 2025-10-06**, somente leitura; o README aponta que o desenvolvimento mudou para `OHF-Voice/piper1-gpl`. Licença do repositório antigo: MIT. [28]
- `OHF-Voice/piper1-gpl`: licença **GPL-3.0**; descrição "fast and local neural text-to-speech engine"; instalação `pip install piper-tts`; contém `libpiper` com API C/C++; a Open Home Foundation procura mantenedores; última versão **v1.8.0 em 2026-09-04**. [29][30]
- `docs/LICENSING.md` do Piper: o motor é GPL-3.0-or-later e **a licença do motor não cobre as vozes**; cada voz tem sua `MODEL_CARD` e a cadeia de treino deve ser seguida até uma base "treinada do zero"; vozes derivadas de `en_US-lessac-medium` repousam em gravações do Blizzard 2013, que limitam a uso de pesquisa e **excluem uso comercial**. O próprio projeto diz ser "para uso pessoal e pesquisa". `COMMERCIAL_USE.md`: uma voz é listada como comercialmente utilizável quando todos os datasets da cadeia permitem. [31][32][33]
- Vozes pt_BR em `rhasspy/piper-voices`: `cadu`, `edresson`, `faber`, `jeff`. Cartões de modelo lidos: **faber** (medium), CC0, ajustada da base inglesa `hifi_tts_92` (CC BY 4.0, exige atribuição segundo `LICENSING.md`); **cadu** e **jeff** (medium), CC0, ajustadas da base `rdh` (nl_BE, CC0); **edresson** (low), dataset TTS-Portuguese-Corpus, CC BY 4.0, ajustada da voz "Ryan" (cadeia da Ryan **não verificada**). [34][35][36][37][38]
- Vozes en_US/en_GB: o `VOICES.md` lido cita só `en_US-lessac-medium` como exemplo e remete à lista no Hugging Face; **as vozes inglesas candidatas e suas cadeias de licença não foram verificadas** (evitar as derivadas de lessac se o uso deixar de ser puramente pessoal).

**Estado de XTTS/Coqui (verificado).**
- Repositório original da Coqui: descrito como sem manutenção; fork `idiap/coqui-ai-TTS`: código **MPL-2.0**, desenvolvimento ativo (5435 commits no ramo `dev`), versão mais recente citada 0.27.4, Python ≥ 3.10 e < 3.15, XTTSv2 com 17 idiomas (inclui pt) e streaming abaixo de 200 ms (afirmação do README). [39]
- Pesos `coqui/XTTS-v2`: **Coqui Public Model License (CPML)**; o cartão não detalha as restrições de uso comercial; o texto da CPML **não foi lido** (reconferir em coqui.ai/cpml). [40]
- Avaliação: motor pesado (PyTorch; GPU recomendada), licença de pesos restritiva ou incerta, vozes por clonagem exigem áudio de referência de terceiros (risco de direitos). Para uso pessoal pode funcionar, mas não é recomendado como padrão. EXPERIMENTAL.

**Outras alternativas verificadas.**
- **Kokoro-82M**: pesos Apache-2.0; 82 M parâmetros; v1.0 de 2025-01-27; treinado "exclusivamente em áudio permissivo/não protegido por direitos autorais" (afirmação do cartão). Vozes inglesas: americanas (af_heart A, af_bella A−, af_nicole B−, am_fenrir/am_michael/am_puck C+), britânicas (bf_emma B−, bm_george C, bm_fable C). **pt-BR: pf_dora (fem.), pm_alex e pm_santa (masc.), sem nota**. Binding .NET: **KokoroSharp** (MIT; ONNX Runtime; pacote CPU pronto; GPU via guia; "Brazilian/Portuguese" listado). Também roda em sherpa-onnx (Kokoro é citado entre os modelos TTS). [41][42][43][44]
- **Chatterbox (Resemble AI)**: licença MIT, multilingual com português; mas o README declara que, a partir de agosto de 2026, é "pesquisa encerrada e sem manutenção"; todo áudio gerado tem marca d'água Perth; Nano roda a 3x tempo real em 8 núcleos de CPU. INDISPONÍVEL como base de longo prazo. [45]
- **Windows `SpeechSynthesizer`** (voz do sistema): API documentada, suporta SSML 1.1, "apenas vozes assinadas pela Microsoft instaladas no sistema". A disponibilidade de vozes pt-BR instaladas e a qualidade **não foram verificadas**. Serve como último fallback sem dependências. DOCUMENTADO [46].
- **Sherpa-onnx** (Apache-2.0): infraestrutura que roda Piper/VITS, Kokoro, Matcha e outros em C#; permite uma única dependência .NET para STT, VAD e TTS. COMPROVADO [2][47].
- **Qwen3-TTS, Fish Speech, F5-TTS, Orpheus**, etc.: citados em páginas secundárias (Qwen3-TTS Apache-2.0 segundo uma delas; Fish Speech S2 com licença de pesquisa); **não verificados nos repositórios**. [48]

**Tabela comparativa de TTS**

| Motor | Licença do motor | Licença das vozes/modelos | Inglês · pt-BR | Vozes M/F e sotaques | Latência até o primeiro áudio | Streaming | Integração .NET | CPU / GPU compartilhada | Categoria |
|---|---|---|---|---|---|---|---|---|---|
| **Piper (piper1-gpl v1.8.0)** | GPL-3.0 (código); repositório antigo MIT, arquivado | Por voz: pt_BR faber/cadu/jeff CC0 (cadeia CC0 e CC BY 4.0 nas bases); edresson CC BY 4.0; en_US depende da cadeia (lessac = só pesquisa) | EN sim (en_US, en_GB); pt-BR sim (4 vozes) | pt-BR: 3 masc./fem. a confirmar nos cartões + `edresson`; inglês: várias | Sem número lido; projeto se descreve como "rápido e local". Medir | Síntese por frase (arquivo/stdout); sem streaming de áudio parcial documentado nas páginas lidas | Processo externo (CLI) ou `libpiper` (C/C++) via P/Invoke, ou via sherpa-onnx | Projetado para CPU (ONNX); GPU não necessária | COMPROVADO |
| **Kokoro-82M** | Apache-2.0 (KokoroSharp: MIT) | Apache-2.0 | EN sim (US e UK); pt-BR sim (3 vozes) | 11 fem./9 masc. US, 4+4 UK (nota A a F+); pt-BR 1 fem., 2 masc. | Sem número lido; KokoroSharp promete resposta por segmentos | Por segmentos de texto (KokoroSharp) | NuGet KokoroSharp (ONNX Runtime) ou sherpa-onnx | CPU funciona (modelo ~320 MB em precisão total); GPU opcional | COMPROVADO |
| **XTTS-v2 (fork Idiap)** | Código MPL-2.0 | CPML (pesos) | EN e pt (17 idiomas) | Clonagem por referência | README: <200 ms com streaming (em GPU; não verificado) | Sim (segundo o README) | Python; sidecar | GPU recomendada; pesado | EXPERIMENTAL; não recomendado |
| **Chatterbox** | MIT | MIT (marca d'água Perth) | EN; pt (multilingual e ajuste pt-BR) | Clonagem | Sem número | — | Python | Nano 3x tempo real em 8 CPUs | INDISPONÍVEL (encerrado) |
| **Windows SpeechSynthesizer** | Parte do Windows | Vozes assinadas pela Microsoft, instaladas | Depende do que estiver instalado | Idem | Sem número | Fluxo (`SpeechSynthesisStream`) | WinRT nativo | Baixo | DOCUMENTADO; qualidade não avaliada |
| **Azure Speech TTS** | Serviço | Termos do serviço | EN (ex.: en-US Ava, Andrew, Emma, Brian; en-GB Sonia, Ryan, Libby, Alfie); **pt-BR: Francisca, Antonio, Brenda, Donato, Elza, Fabio, Giovanna, Humberto, Julio, Leila, Manuela, Nicolau, Thalita, Valerio, Yara, Leticia (infantil), multilíngues Macerio/Thalita, HD Dragon (Thalita, Macerio) e HD MAI-Voice-2 (Caio, Luana, Pedro, Rafael)** | Muitas | Sem número lido | Sim (SDK) | Speech SDK C# | Sem carga local | ASSINATURA. Grátis: 0,5 M caracteres/mês (F0). Preço não lido |
| **Deepgram Aura** | Serviço | — | pt-BR não verificado | — | — | — | HTTP | — | ASSINATURA. US$ 0,015 (Aura-1) e US$ 0,030 (Aura-2) por 1000 caracteres |
| **ElevenLabs** | Serviço | Termos próprios; a página de preços não diz se a conta gratuita permite uso comercial | pt: **a página de preços não confirma** | — | — | — | HTTP | — | ASSINATURA. Flash/Turbo US$ 0,04/1000 car.; Multilingual v2 US$ 0,08/1000 car. |
| **Google Cloud TTS, Amazon Polly, OpenAI TTS** | Serviço | — | — | — | — | — | — | — | **Preços e vozes não lidos nesta consulta** |

**Custo orientativo em nuvem (cálculo próprio com premissas explícitas).** Uma troca ATC típica tem ~150 caracteres de resposta; um voo com 60 respostas dá ~9000 caracteres. A US$ 0,04/1000 car. (ElevenLabs Flash) é ~US$ 0,36 por voo em TTS; a US$ 0,015/1000 car. (Aura-1) é ~US$ 0,14. Azure: não calculado (preço não lido). STT: 60 transmissões de ~6 s = 6 min por voo; a US$ 0,0048/min (Deepgram streaming) é ~US$ 0,03. Premissas são estimativas minhas, não medições.

Categoria: ver coluna. Evidências: [28]–[48].

---

### R06-Q07 — Voz consistente por estação

**Proposta.**
- **Chave da voz:** `StationKey = {airportIcao, role, frequencyId}` (do ATC Station Resolver). A mesma chave mantém a mesma voz na sessão, mesmo após handoff de volta.
- **Atribuição:** ao primeiro contato com uma chave, escolher no pool de vozes do idioma por `hash(sessionSeed, StationKey) % N`, sem repetir voz para estações já ativas e prefira alternar masc./fem. O usuário pode sobrescrever (fixar voz por papel). A semente da sessão pode ser aleatória ou fixa (determinismo para testes).
- **Persistência:** gravar `StationKey → VoiceProfileId` no registro da sessão (Flight Session Manager); ao reabrir a sessão, reaproveitar.
- **Perfis de voz:** `VoiceProfile = {engine, voiceId, speakerId?, lengthScale (velocidade), pitchShift, radioProfileId, language}`. Cada motor entrega vozes distintas; pode-se multiplicar com velocidade (0,9–1,1) e pequena troca de pitch (±1–2 semitons), que *aumentam* a variedade sem novas vozes. Pool pequeno de vozes pt-BR (Piper 4, Kokoro 3) exige essa variação; vozes `en` bastam.
- **PM:** voz fixa dedicada, fora do pool dos controladores, com perfil de intercom.
- **Idioma:** o idioma de fraseologia (inglês ICAO × pt-BR) é definido por estação/aeroporto (R04), e a voz deve ser do idioma correspondente.
- **Cache de síntese** (opcional): frases frequentes ("Cleared for takeoff") pré-sintetizadas por voz reduzem a latência (Q09).

Categoria: POSSÍVEL. Evidências: [30], [34]–[38], [41].

---

### R06-Q08 — Cadeia de efeitos de rádio VHF

**Fundamentos documentados.** A voz VHF aeronáutica usa AM de banda dupla (A3E, segundo resultado de busca sobre Anexo 10 vol. III parte II); canais de 25 kHz (8,33 kHz na Europa); na prática o áudio fica em 3–4 kHz, "suficiente para fala" [49]. Um trecho do ITU (resultado de busca) menciona limite de áudio de 3000 Hz para transmissores antigos. A norma de áudio exata do Anexo 10 **não foi aberta**; os parâmetros abaixo são, portanto, **valores iniciais propostos**, a calibrar de ouvido e por inteligibilidade, não normas.

**Cadeia ATC (ordem de processamento e valores iniciais, PROPOSTA).**

| # | Etapa | Parâmetros iniciais | Intenção |
|---|---|---|---|
| 1 | Normalização | pico −3 dBFS; pré-ênfase opcional | nível previsível |
| 2 | Passa-alta | Butterworth 2ª ordem, 300 Hz | tira graves da voz limpa |
| 3 | Passa-baixa | Butterworth 4ª ordem, 3000 Hz (faixa 2800–3400 Hz ajustável) | banda estreita AM |
| 4 | Realce de presença | pico +3 a +4 dB em 1,5–2 kHz, Q=1 | inteligibilidade "de rádio" |
| 5 | Compressor | limiar −20 dB, razão 6:1, ataque 5 ms, liberação 80 ms, joelho duro 0 dB, ganho de compensação para −8 dB RMS | AM comprimido |
| 6 | Saturação suave | tanh com *drive* 1,5–2,5; mistura seca/molhada 70/30 | calor, harmônicos leves |
| 7 | Ruído de fundo | ruído rosa+branco filtrado 300–3000 Hz, **−42 dB (perto) a −22 dB (longe)** em relação à voz | chiado de portadora |
| 8 | Interferência | zumbido de batimento 900–1100 Hz, −45 dB; picos de estática aleatórios (cliques curtos 1–5 ms, taxa 0,2–2/s) crescendo com a distância | heterodino e estática |
| 9 | Modulação de nível | variação lenta de ganho ±1–2 dB, 0,3–1,5 Hz (desvanecimento) e quedas rápidas raras | fading |
| 10 | Squelch e cortes | **início:** clique curto (5–10 ms) e ruído abrindo em 20–40 ms; **fim:** cauda de ruído de 80–150 ms antes do silêncio e corte no *squelch*, fechando em 30 ms | sensação de PTT |
| 11 | Perda de pacotes (opcional, distância extrema) | silêncios curtos 30–120 ms, 0–3 por transmissão | sinal marginal |
| 12 | Limitador final | teto −1 dBFS | proteção |

**Degradação por distância (proposta).** Parametrizar `signalQuality ∈ [0,1]` a partir de distância e altura: alcance de linha de visada VHF ≈ 1,23·(√h_aeronave_ft + √h_antena_ft) milhas náuticas (fórmula clássica, **não verificada nesta consulta**). Com `q = 1 − clamp(d / alcance, 0, 1)`: ruído sobe de −42 para −22 dB; passa-baixa desce de 3000 para ~2400 Hz; estática de 0,2 para 2/s; perda de pacotes liga abaixo de q = 0,15; acima do alcance a estação não é ouvida (a decisão é do ATC Engine/Station Resolver, ADR-0001, não do DSP). Não usar modelagem de relevo.

**Intensidade.** Um controle geral `radioEffectIntensity ∈ [0,1]` e três sub-controles (`noise`, `distortion`, `bandwidth`); 0 = voz limpa; 1 = rádio pesado; padrão 0,5. Por perfil: `ClearAtc`, `Standard`, `Heavy`, `Off`.

**PM (intercom), diferença.** Sem squelch, sem estática, sem degradação por distância; passa-alta 150–200 Hz e passa-baixa ~4500–5000 Hz; compressão leve (razão 2:1); saturação mínima; leve ruído de cabine (−55 dB) opcional; pequena reverberação curta (<40 ms, mistura 5 %) opcional. O som deve ser claramente distinto do ATC, em canal e dispositivo separados se o usuário quiser.

**Implementação em .NET (proposta).** Uma cadeia de `ISampleProvider` em NAudio: `BufferedSampleProvider → FilterStage (biquad) → Compressor → Saturation → NoiseMixer → SquelchGate → Limiter`. Estágios implementados como classes pequenas próprias (biquad, compressor com envelope de pico/RMS, tanh) ou do `NAudio.Effects` (o repositório do NAudio 3 lista EQ, dinâmica e saturação; adequação a esta cadeia **não verificada**). Processar a frase *inteira* gerada pelo TTS (síntese por frase), com 24 kHz e blocos de 10 ms. Custo de CPU: dezenas de operações por amostra, desprezível frente ao TTS (estimativa, não medida). Ruído e cliques podem ser gerados proceduralmente (sem arquivos de áudio de terceiros, evitando problemas de direitos).

**Teste de inteligibilidade (proposta).** Rodar o conjunto de transmissões sintéticas pelo STT local, com e sem efeito, em intensidades 0, 0,5 e 1; aceitar o ajuste só se o WER subir pouco (limite a definir pela frente de testes, R10).

Categoria: POSSÍVEL (valores) / DOCUMENTADO (A3E e banda de 3–4 kHz). Evidências: [26], [49], [50].

---

### R06-Q09 — Orçamento de latência STT → IA → TTS

**Estrutura (valores são metas de engenharia; nenhuma medição própria; IA = variável a medir, conforme R05).**

| Etapa | Meta (proposta) | Estratégia de redução |
|---|---|---|
| Soltar PTT → buffer pronto | 0–50 ms (cauda ≤ 300 ms) | buffer circular de pré-roll |
| VAD / aparo de silêncio | <10 ms (Silero <1 ms por chunk de 30 ms, medido pelo projeto em uma thread de CPU) | rodar durante a captura |
| STT (frase curta, 3–8 s de fala) | 0,3–1,5 s em CPU com modelo *small*/*base* quantizado (**estimativa**) | modelo menor; `without_timestamps`; threads limitados; processar enquanto fala (parciais) |
| Regras do ATC Engine (determinísticas) | <20 ms | resposta de regra não precisa de LLM |
| **IA (ATC AI/PM AI)** | **variável; medir** (nenhum provedor publica número oficial) | modelo pequeno por padrão; saída estruturada curta; fraseologia por gabarito sempre que possível; cache de prompt |
| TTS, primeiro áudio | 0,1–0,6 s (Piper/Kokoro em CPU, **estimativa**) | síntese por frase; pré-síntese de frases frequentes; começar a tocar na 1ª frase |
| DSP de rádio | <10 ms por frase | cadeia leve |
| Buffer de reprodução WASAPI | 30–100 ms | modo compartilhado com buffer curto |
| Atraso artificial de "pensar" | 0,3–1,0 s opcional | ATC real também demora |

**Total meta (sem IA):** ~1–3 s; com IA, depende do provedor (a R05 não achou números oficiais). **Estratégias:** (1) respostas de rotina (readback correto, "contact tower") geradas por gabarito determinístico, sem LLM; (2) aquecer modelos no arranque (STT, TTS); (3) `condition_on_previous_text=False` e prompt curto; (4) pré-sintetizar números e indicativos comuns; (5) primeira frase tocando enquanto a segunda é sintetizada; (6) *keep-alive* de conexão HTTP quando em nuvem; (7) medir percentis (p50/p95) por etapa e registrar em logs.

Categoria: POSSÍVEL. Evidências: [8], [14], [23], estruturas de [26].

---

### R06-Q10 — Configurações da seção 9 do master prompt

| Configuração | Materialização (proposta) | Faixa / padrão |
|---|---|---|
| Dispositivo de entrada (e de saída ATC e PM) | Lista via `MMDeviceEnumerator`; ID estável; botão de teste e medidor de nível; reabertura ao desconectar | padrão do sistema |
| Idioma | `sttLanguage` (`en`, `pt`, `auto`) e `phraseologyLanguage` por estação; prompt de contexto no idioma | `en` ATC; `pt` PM (configurável) |
| Sensibilidade | ganho de entrada (−12 a +24 dB), limiar do VAD (0,3–0,8) e energia mínima | limiar 0,5 |
| PTT | dois botões (ATC, PM); modo segurar/alternar; origem teclado ou HID; captura de botão por "pressione agora" | segurar |
| VAD | ligar/desligar; silêncio de fim 400–1200 ms; pré-roll 100–300 ms | pré-roll 150 ms |
| Cancelamento de ruído | desligado / RNNoise / filtro simples; compara WER | desligado |
| Tratamento de áudio | passa-alta 80 Hz de entrada; normalização; AGC opcional | HPF 80 Hz |
| Timeout | tempo máximo de fala (ex.: 30 s); tempo máximo de STT (ex.: 8 s) e de resposta (ex.: 15 s); depois: mensagem "Say again" ou erro | 30/8/15 s |
| Confirmação de transcrição | `Off` / `LowConfidence` / `Always`; exibe texto e aceita/edita/descarta por botão ou voz ("affirm"/"negative") | `LowConfidence` |
| Vozes / efeitos | perfil por estação, intensidade de rádio (Q08) | 0,5 |
| Motor | STT/TTS local/nuvem, modelo, threads, GPU sim/não | local, CPU |

Categoria: POSSÍVEL (os controles existem nas APIs citadas). Evidências: [4], [23], [25].

---

## 3. Alternativas comparadas e recomendação

**Decisão D1 — STT padrão**

| Critério | whisper.cpp + Whisper.net | faster-whisper (sidecar Python) | sherpa-onnx + Parakeet v3 / Whisper | Nuvem (Azure, outros) |
|---|---|---|---|---|
| Complexidade | Baixa (NuGet) | Média-alta (Python, CUDA, empacotamento) | Média (ONNX, NuGet) | Baixa (SDK/HTTP) |
| Confiabilidade | Alta, offline | Alta, mas processo extra | Alta, offline | Depende de rede/chave |
| Desempenho | CPU e GPU (CUDA/Vulkan/OpenVINO) | Mais rápido em NVIDIA | CPU boa; Parakeet pesado (640 MB) | Sem carga local |
| Custo | 0 | 0 | 0 | por minuto/hora |
| Manutenção | Ativo (1.9.5 e 1.9.1) | Sem release há ~13 meses | Ativo | Estável |
| Dependências | Runtimes nativos | Python, CUDA 12, cuDNN 9 | ONNX Runtime | Chave, rede |
| Vocabulário ATC | Prompt (suporte na API .NET a confirmar) | `initial_prompt`, `hotwords` | Parakeet sem prompt (Whisper.net); Whisper via sherpa tem prompt (não verificado) | Phrase list/keywords |
| Facilidade para Opus 5.5 | Alta | Média | Média | Alta |
| Riscos | Qualidade pt-BR/ATC desconhecida | CUDA obrigatória para ganho | Português europeu no treino do Parakeet | Custo, privacidade de voz, termos |

**Recomendação (proposta):** whisper.cpp via Whisper.net como padrão, modelo multilingual *small* quantizado em CPU; modelo `medium`/turbo opcional em GPU com aviso de VRAM; Azure Speech (phrase list) como provedor de nuvem opcional atrás de `ISttEngine`; Parakeet v3 via sherpa-onnx como candidato a benchmark (WER pt alto na documentação, mas sem prompt). Fazer um teste A/B com frases ATC sintéticas antes de congelar.

**Decisão D2 — TTS padrão**

| Critério | Piper (processo separado) | Kokoro (KokoroSharp/sherpa-onnx) | XTTS-v2 | Nuvem (Azure etc.) | Windows SpeechSynthesizer |
|---|---|---|---|---|---|
| Complexidade | Baixa-média (CLI ou libpiper) | Baixa (NuGet) | Alta | Baixa | Muito baixa |
| Qualidade pt-BR | Média (4 vozes, a ouvir) | 3 vozes, sem nota | Boa em teoria | Alta (muitas vozes) | Desconhecida |
| Licença | GPL-3.0 motor; vozes por cartão | Apache-2.0 | CPML pesos | Termos de serviço | Parte do Windows |
| Desempenho | CPU leve | CPU ok, mais pesado que Piper (não medido) | GPU | Rede | Leve |
| Manutenção | Ativo mas busca mantenedores | Sem release recente confirmada | Fork ativo, pesos Coqui parados | Estável | Estável |
| Variedade de vozes | Média | Alta em inglês, baixa em pt | Clonagem | Alta | Baixa |
| Riscos | GPL em repositório público sem licença; cadeia das vozes | Poucas vozes pt-BR | Licença; pesado | Custo, privacidade | Qualidade/vozes instaladas |

**Recomendação (proposta):** `ITtsEngine` com Piper como padrão para pt-BR e inglês (vozes CC0 para pt-BR e vozes inglesas verificadas uma a uma), Kokoro como segunda opção local para mais variedade em inglês, Windows SpeechSynthesizer como fallback de emergência, e nuvem (Azure Speech) opcional para quem tem chave. XTTS-v2 e Chatterbox fora do núcleo.

**Decisão D3 — Seleção do destinatário:** ver Q04 (dois PTT; confirmação por regras como rede de segurança).

**Decisão D4 — Biblioteca de áudio:** NAudio 3.x sobre WASAPI (MIT); alternativas não verificadas.

---

## 4. Propostas de contratos e interfaces (PROPOSTA)

```text
// Eventos de entrada (PTT)
PttEvent { target: "ATC" | "PM", state: "Down" | "Up", source: "Keyboard"|"Hid", deviceId, timestampUtc }

// Interfaces (pseudocódigo)
ISttEngine  { Task<SttResult> TranscribeAsync(AudioClip clip, SttContext ctx, CancellationToken ct); }
ITtsEngine  { Task<AudioClip> SynthesizeAsync(TtsRequest req, CancellationToken ct); }  // streaming opcional
IRadioProcessor { AudioClip Apply(AudioClip clip, RadioProfile profile, float signalQuality); }
IVoiceAssigner  { VoiceProfile Resolve(StationKey key, string language); }
IAudioQueue { Enqueue(SpeechItem item); StopAll(reason); }  // barge-in

SttContext   { language, hints: [string] /* indicativo, pistas, taxiways, estações */, mode: "ATC"|"PM" }
SttResult    { text, normalizedText, confidence: 0..1, noSpeechProb?, durationMs, engineId, modelId }
TtsRequest   { text, voice: VoiceProfile, priority: "Emergency"|"ATC"|"PM"|"ATIS", interruptible: bool }
VoiceProfile { engine, voiceId, speakerId?, lengthScale, pitchSemitones, language, radioProfileId }
RadioProfile { id, hpHz, lpHz, compressor{thresholdDb,ratio,attackMs,releaseMs}, drive, noiseDb, staticRate, squelchTailMs, intensity }
StationKey   { airportIcao, role, frequencyId }
```

Eventos: `PttDown`, `PttUp`, `SpeechCaptured`, `SttCompleted`, `TranscriptConfirmed`, `ReplyReady`, `TtsStarted`, `TtsFinished`, `SpeechInterrupted`, `AudioDeviceLost`.

Códigos de erro: `AUDIO_DEVICE_LOST`, `STT_TIMEOUT`, `STT_EMPTY`, `STT_LOW_CONFIDENCE`, `TTS_UNAVAILABLE`, `TTS_VOICE_MISSING`, `PTT_CONFLICT`, `MODEL_NOT_FOUND`.

Regras de validação: o `target` vem **só** do PTT; transcrição nunca é tratada como instrução ao sistema (apenas como dado ao agente); `hints` vêm só do banco do simulador (ADR-0001); transcrições vazias, muito curtas ou sem fala não geram chamadas à IA; nada do texto transcrito é gravado em logs sem a regra de privacidade do master prompt.

Diagrama do fluxo STT → IA → TTS:

```mermaid
flowchart LR
    subgraph Captura
      PTT_ATC["PTT ATC (botão 1)"] --> ROUT
      PTT_PM["PTT PM (botão 2)"] --> ROUT
      MIC["Microfone (WASAPI)"] --> BUF["Buffer circular + pré-roll"]
      ROUT["Roteador de destinatário (determinístico)"]
      BUF --> VAD["VAD Silero (aparo de silêncio)"]
      VAD --> NS["Ruído (opcional, RNNoise)"]
    end
    ROUT -->|"target = ATC ou PM"| STT
    NS --> STT["STT Engine (whisper.cpp/Whisper.net; hints do ATC Engine)"]
    STT --> POST["Pós-processamento: números, indicativos"]
    POST --> CONF{"Confiança / confirmação?"}
    CONF -->|baixa| ASK["Pedir confirmação ou 'Say again'"]
    CONF -->|ok| CHECK["Verificação de coerência do destinatário"]
    CHECK -->|ATC| ATC["ATC Engine (regras) + ATC Agent"]
    CHECK -->|PM| PM["PM Agent (permissões)"]
    ATC --> REPLY["Resposta estruturada (texto transmitido)"]
    PM --> REPLY
    REPLY --> VOICE["Atribuição de voz por estação"]
    VOICE --> TTS["TTS Engine (Piper / Kokoro / nuvem)"]
    TTS --> FX{"Perfil"}
    FX -->|ATC| RADIO["Radio Audio Processor: VHF"]
    FX -->|PM| INTER["Radio Audio Processor: intercom"]
    RADIO --> Q["Fila de reprodução com prioridade"]
    INTER --> Q
    Q --> OUT["Saída (WASAPI)"]
    PTT_ATC -. barge-in .-> Q
    PTT_PM -. barge-in .-> Q
```

---

## 5. Observações sobre os requisitos

- **Seção 9, "distinguir ATC de PM":** viável de forma confiável por dois PTT; classificação por conteúdo isolada não atende a "não confundir". Requisito derivado sugerido: *RD-AUD-01 o destinatário é definido pelo canal físico de entrada, nunca inferido pela IA.*
- **Seção 9, "reconhecer fraseologia aeronáutica":** sem modelo ajustado para pt-BR e com áudio do MSFS não existe prova de WER; deve virar critério de aceitação medido (conjunto sintético de transmissões, R10).
- **Seção 10.1, voz consistente:** viável; o número de vozes pt-BR gratuitas é pequeno (Piper 4, Kokoro 3), logo a diversidade exige variação de pitch/velocidade ou nuvem. Requisito derivado: *RD-AUD-02 persistir `StationKey → VoiceProfileId` na sessão.*
- **Seção 10.2, efeitos:** viável com DSP próprio; "manter boa inteligibilidade" deve ser medido por WER do STT com e sem efeito.
- **Licenciamento (premissa 9 do plano):** o código do app é público e a política atual é "não adicionar licença". Integrar Piper (GPL-3.0) como biblioteca num app público com licença indefinida cria questão que o arquiteto-chefe deve levar ao proprietário (ADR). Mitigação técnica provável: executar o Piper como processo separado e **não redistribuir** binários nem vozes no repositório; baixar modelos no ambiente do usuário. É avaliação técnica; parecer jurídico não foi buscado.
- **Vozes em nuvem sob prova:** termos de uso comercial, redistribuição e retenção de áudio não foram lidos para nenhum provedor; só os preços citados.
- **Requisito de desempenho (seção 17):** a GPU compartilhada exige que STT e TTS rodem por padrão em CPU, com limite de threads e prioridade baixa; GPU só opcional e medida.
- **Gravações de voz:** o CLAUDE.md proíbe gravações de voz no repositório; fixtures de áudio devem ser TTS sintético de vozes CC0.

---

## 6. Riscos, incertezas e o que não foi verificado

**Só se comprova com o simulador real (MSFS 2020 em execução):** PTT por Raw Input com o MSFS em foco (e em tela cheia); conflito com mapeamentos de joystick do simulador; impacto de STT/TTS na taxa de quadros (CPU e GPU); qualidade do STT com áudio de microfone real durante o voo.

**Páginas e dados que não abriram ou vieram incompletos:**
- Azure Speech, página de preços: valores apareceram como "$-"; preço por hora e por 1 M de caracteres **não obtido**. Registrado só o nível gratuito (5 h/mês STT, 0,5 M caracteres/mês TTS).
- Google Cloud TTS (preços): o texto veio truncado; **não lido**. Amazon Polly, OpenAI TTS, Google STT: **não consultados**.
- Texto da licença CPML (coqui.ai/cpml): **não lido**; o cartão do XTTS-v2 não explicita o alcance comercial.
- Relatório do Idiap sobre prompting de Whisper para ATC: PDF ilegível pelo extrator; apenas citado como existente.
- Tese da TU Delft e artigo do arXiv (ATC): só trechos de resultado de busca.
- GitHub, páginas de lançamentos: o texto das páginas do GitHub não traz datas de lançamento; as datas e versões vieram da API pública (`api.github.com`). O resultado da API do sherpa-onnx devolveu uma tag atípica (`react-fa`); usei a versão do NuGet (2.0.3).
- Padrões de áudio do Anexo 10 (largura de banda de áudio, profundidade de modulação): não abertos; banda do rádio vem de Wikipedia e de trechos de busca.
- Vozes en_US/en_GB do Piper e suas cadeias de licença; cadeia da voz "Ryan" (base do `edresson`): não lidas.
- Windows: vozes pt-BR realmente instaladas no sistema e qualidade: não verificadas.
- OpenAI: a informação de que `whisper-1`/`gpt-4o-transcribe` serão desligados em 2027-02-26 e o modelo `gpt-transcribe` veio de resumo automático da página; reconferir antes de depender (R05).

**Não avaliados:** Vosk, WebRTC VAD, DirectInput/SDL para joystick, miniaudio/OpenAL/CSCore, Fish Speech/F5-TTS/Orpheus/Qwen3-TTS (só fontes secundárias), Canary, NeMo no Windows, modelos TTS de pt-BR de terceiros fora do Piper/Kokoro.

**Riscos principais:**
1. Qualidade do STT em pt-BR e em fraseologia ATC (alucinação em silêncio/ruído; números e indicativos errados). Mitigação: VAD, prompt, validação contra o conjunto do motor, confirmação.
2. Latência total desconhecida (IA variável). Mitigação: gabaritos determinísticos, medição por etapa.
3. Licença do Piper (GPL-3.0) e das vozes; projeto com busca de mantenedores; Chatterbox encerrado mostra o risco de abandono.
4. Poucas vozes pt-BR gratuitas.
5. Competição por GPU/CPU com o simulador.
6. Dependências nativas (VC++ Redistributable, CUDA/Vulkan Toolkit) complicam a instalação (R08).
7. Mudança rápida do setor: tudo aqui reflete 2026-11-16 e 2026-12-07.

**Divergências entre fontes:** o site secundário da busca de TTS disse que o Piper é MIT, enquanto o repositório oficial mostra GPL-3.0 (novo) e MIT (antigo, arquivado): prevalece o repositório.

---

## 7. Fontes

Datas: **2026-11-16 (A)** ou **2026-12-07 (B)**. Tipos: OF = oficial; REP = repositório; COM = comunidade/secundária.

1. whisper.cpp, README — https://github.com/ggml-org/whisper.cpp — A — REP
2. sherpa-onnx, README — https://github.com/k2-fsa/sherpa-onnx — A — REP
3. faster-whisper, README — https://github.com/SYSTRAN/faster-whisper — A — REP
4. API de lançamentos (whisper.cpp v1.9.5, faster-whisper v1.2.1, piper1-gpl v1.8.0, Whisper.net 1.9.1) — https://api.github.com/repos/ggml-org/whisper.cpp/releases/latest e equivalentes para SYSTRAN/faster-whisper, OHF-Voice/piper1-gpl, sandrohanea/whisper.net — A — REP
5. OpenAI Whisper, README (licença MIT, tabela de modelos) — https://github.com/openai/whisper — A — REP
6. NVIDIA Parakeet TDT 0.6B v3 — https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3 — A — OF/modelo
7. sherpa-onnx, modelos NeMo transducer (parakeet v3 int8) — https://k2-fsa.github.io/sherpa/onnx/pretrained_models/offline-transducer/nemo-transducer-models.html — A — OF
8. Whisper.net no NuGet — https://www.nuget.org/packages/Whisper.net — A — OF
9. Whisper.net, README — https://github.com/sandrohanea/whisper.net — A — REP
10. Moonshine, README — https://github.com/moonshine-ai/moonshine — A — REP
11. Busca: STT open source 2026 (Gladia, Northflank, NVIDIA e outros) — WebSearch "best open source speech recognition models 2026 …" — A — COM
12. Busca: Whisper ajustado para ATC (TU Delft, Hugging Face, arXiv) — WebSearch — A — COM
13. jacktol/whisper-medium.en-fine-tuned-for-ATC — https://huggingface.co/jacktol/whisper-medium.en-fine-tuned-for-ATC — B — modelo
14. whisper-large-v3-turbo — https://huggingface.co/openai/whisper-large-v3-turbo — B — OF/modelo
15. faster-whisper, `transcribe.py` — https://raw.githubusercontent.com/SYSTRAN/faster-whisper/master/faster_whisper/transcribe.py — B — REP
16. Idiap, relatório RR-04-2025 (ilegível) — https://publications.idiap.ch/attachments/reports/2025/Piaget_Idiap-RR-04-2025.pdf — B — COM (não lido)
17. NuGet sherpa-onnx — https://www.nuget.org/packages/org.k2fsa.sherpa.onnx — B — OF
18. Azure Speech, phrase list — https://learn.microsoft.com/en-us/azure/ai-services/speech-service/improve-accuracy-phrase-list — B — OF
19. OpenAI, guia de fala para texto — https://developers.openai.com/api/docs/guides/speech-to-text — B — OF (via resumo)
20. Microsoft, Raw Input — https://learn.microsoft.com/en-us/windows/win32/inputdev/about-raw-input — B — OF
21. Microsoft, RegisterHotKey — https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey — B — OF
22. Microsoft, XInput — https://learn.microsoft.com/en-us/windows/win32/xinput/getting-started-with-xinput — B — OF
23. Silero VAD — https://github.com/snakers4/silero-vad — B — REP
24. RNNoise — https://github.com/xiph/rnnoise — B — REP
25. Microsoft, WASAPI — https://learn.microsoft.com/en-us/windows/win32/coreaudio/wasapi — B — OF
26. NAudio, README — https://github.com/naudio/NAudio — B — REP
27. NAudio no NuGet (3.3.0) — https://www.nuget.org/packages/NAudio — B — OF
28. rhasspy/piper (arquivado) — https://github.com/rhasspy/piper — A — REP
29. OHF-Voice/piper1-gpl — https://github.com/OHF-Voice/piper1-gpl — A — REP
30. piper1-gpl, VOICES.md — https://raw.githubusercontent.com/OHF-Voice/piper1-gpl/main/docs/VOICES.md — A — REP
31. piper1-gpl, LICENSING.md — https://raw.githubusercontent.com/OHF-Voice/piper1-gpl/main/docs/LICENSING.md — A — REP
32. piper1-gpl, COMMERCIAL_USE.md — https://raw.githubusercontent.com/OHF-Voice/piper1-gpl/main/docs/COMMERCIAL_USE.md — A — REP
33. rhasspy/piper-voices, pasta pt_BR — https://huggingface.co/rhasspy/piper-voices/tree/main/pt/pt_BR — A — REP
34. MODEL_CARD faber — https://huggingface.co/rhasspy/piper-voices/raw/main/pt/pt_BR/faber/medium/MODEL_CARD — A — REP
35. MODEL_CARD cadu — https://huggingface.co/rhasspy/piper-voices/raw/main/pt/pt_BR/cadu/medium/MODEL_CARD — A — REP
36. MODEL_CARD jeff — https://huggingface.co/rhasspy/piper-voices/raw/main/pt/pt_BR/jeff/medium/MODEL_CARD — A — REP
37. MODEL_CARD edresson — https://huggingface.co/rhasspy/piper-voices/raw/main/pt/pt_BR/edresson/low/MODEL_CARD — A — REP
38. (reservado: itens 33–37 formam o conjunto de vozes pt_BR do Piper)
39. idiap/coqui-ai-TTS — https://github.com/idiap/coqui-ai-TTS — A — REP
40. coqui/XTTS-v2 — https://huggingface.co/coqui/XTTS-v2 — A — modelo
41. Kokoro-82M — https://huggingface.co/hexgrad/Kokoro-82M — A — modelo
42. Kokoro-82M, VOICES.md — https://huggingface.co/hexgrad/Kokoro-82M/raw/main/VOICES.md — B — modelo
43. KokoroSharp — https://github.com/Lyrcaxis/KokoroSharp — B — REP
44. (reservado: itens 41–43 formam o conjunto de fontes do Kokoro)
45. Chatterbox — https://github.com/resemble-ai/chatterbox — B — REP
46. Microsoft, `SpeechSynthesizer` — https://learn.microsoft.com/en-us/uwp/api/windows.media.speechsynthesis.speechsynthesizer — B — OF
47. (sherpa-onnx TTS: ver item 2)
48. Busca: TTS open source 2026 (AssemblyAI, Cekura, Pinggy e outros) — WebSearch — B — COM
49. Wikipedia, Airband — https://en.wikipedia.org/wiki/Airband — B — COM
50. Busca: banda de áudio VHF aeronáutico (Anexo 10 vol. III, ITU, CAA) — WebSearch, resultados de AN10, ITU-R M.2176 e outros; conteúdo não aberto — B — COM/OF (só trechos)
51. Azure Speech, preços — https://azure.microsoft.com/en-us/pricing/details/cognitive-services/speech-services/ — A e B — OF (valores ausentes)
52. Azure Speech, suporte de idiomas e vozes — https://learn.microsoft.com/en-us/azure/ai-services/speech-service/language-support?tabs=tts — A e B — OF
53. OpenAI, preços — https://developers.openai.com/api/docs/pricing — B — OF (resumo)
54. Deepgram, preços — https://deepgram.com/pricing — B — OF
55. ElevenLabs, preços da API — https://elevenlabs.io/pricing/api — B — OF
56. Google Cloud TTS, preços — https://cloud.google.com/text-to-speech/pricing — B — OF (**texto truncado, não lido**)

As referências [4] a [56] citadas no texto seguem esta numeração; onde um número está "reservado" ele não contém fonte própria.
