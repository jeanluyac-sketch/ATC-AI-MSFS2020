# R01 — SimConnect e SDK do MSFS 2020

Frente R01 · Sonnet 5.5 · consultas em 2026-11-16 e 2026-12-07 (cada fonte da seção 7 traz a própria data) · estado: **parcial**. Falta: valores numéricos das enumerações de Facilities (tipo de frequência, superfície, tipos de caminho de táxi); mapeamento SDK → Sim Update; leitura das discussões de devsupport (certificado TLS rejeitado pela ferramenta de busca); comparação página a página com a árvore 2024 dos SimVars/eventos de rádio. Ver seção 6.

Convenções: a árvore `docs.flightsimulator.com/html/...` é a documentação do MSFS 2020 (a página inicial do SDK diz "Microsoft Flight Simulator 2020"). A árvore `docs.flightsimulator.com/msfs2024/...` é a do MSFS 2024. `2020 confirmado` significa: consta da árvore 2020 do SDK. **Não** prova em qual Sim Update a função apareceu nem que funciona em toda aeronave. Os textos das páginas foram lidos por uma ferramenta que resume o conteúdo; tabelas e campos refletem esse resumo, e ausências ("não consta") valem só para o que foi lido.

## 1. Resumo executivo

1. **SimConnect é viável como canal principal para o MSFS 2020**, fora do processo do simulador. A documentação oficial 2020 recomenda cliente out-of-process (C, C++ ou .NET gerenciado) e módulo in-process só em C++/WASM. Categoria: DOCUMENTADO · 2020 confirmado · confiança alta. [1]
2. **A biblioteca gerenciada oficial é antiga.** A página oficial manda usar .NET Framework 4.7 e Visual Studio 2017+, abre a conexão com o handle de janela e a mensagem `WM_USER_SIMCONNECT` (0x0402), e não descreve handle de evento nem .NET 6+. O cliente nativo (`SimConnect_Open`) aceita `hEventHandle`; o SDK C/C++ manda compilar em x64. Compatibilidade da DLL gerenciada com .NET 6+ não está documentada. Categoria: DOCUMENTADO (limites) / POSSÍVEL (.NET 8 via wrapper) · confiança média. [1][2][21]
3. **Rádios COM: leitura boa, escrita limitada.** SimVars de frequência ativa/espera, identidade, tipo, distância, rumo, `COM RECEIVE`, `COM TRANSMIT`, `COM STATUS`, `COM SPACING MODE` existem na árvore 2020. Os eventos de escrita em BCD16 não carregam o terceiro decimal (8,33 kHz); relatos da comunidade mostram contornos instáveis. Aeronaves de terceiros podem não refletir o rádio nos SimVars padrão (relatos, não documentação oficial). Categoria: DOCUMENTADO (variáveis e eventos) / EXPERIMENTAL (8,33 kHz e terceiros) · confiança média. [8][9][40]
4. **O tipo de frequência do SimVar não cobre Center/ARTCC.** `COM ACTIVE FREQ TYPE` enumera ATIS, UNI, CTAF, GND, TWR, CLR, APPR, DEP, FSS, AWS. `COM ACTIVE DISTANCE/BEARING/LATLONALT` só valem para estação de aeroporto (valores sentinela caso contrário). Isso limita a resolução frequência → estação (R04). Categoria: DOCUMENTADO · 2020 confirmado · confiança alta. [8]
5. **Facilities cobre os dados de aeroporto de que o produto precisa.** Existem AIRPORT, RUNWAY, START, FREQUENCY, HELIPAD, APPROACH (e pernas), DEPARTURE, ARRIVAL, TAXI_POINT, TAXI_PARKING, TAXI_PATH, TAXI_NAME, JETWAY, VOR, NDB, WAYPOINT, ROUTE, PAVEMENT, APPROACHLIGHTS, VASI na documentação 2020. Campos como `TRANSITION_ALTITUDE`, `TRANSITION_LEVEL`, `IS_CLOSED`, `COUNTRY`, `CITY_STATE`, `HOLDING_PATTERN`, `VDGS` e `AIRLINE` constam só na página 2024 (não aparecem na 2020 lida). Categoria: DOCUMENTADO · confiança alta (2020) / média (comparação). [4][26][33]
6. **Enumeração mundial:** só aeroportos (~40.000) são listados no mundo todo (`RequestFacilitiesList`). VOR, NDB e waypoints vêm de um cache em raio em torno da aeronave (pode passar de 200 milhas para VOR/NDB). Enumerar todo o navdata exige mover a aeronave ou outra estratégia (R02). Se o cache reflete o cenário de addon ativo não está documentado: precisa de teste no simulador. Categoria: DOCUMENTADO (limite) / POSSÍVEL (addon) · confiança alta/baixa. [6][23][29]
7. **Limites de espaço aéreo não existem no SimConnect 2020.** A lista de tipos de facility (26 tipos) não tem fronteira, setor ou espaço aéreo, e a página 2024 também não. Fronteiras aparecem no carregador de facilities do JavaScript in-sim (Avionics Framework), segundo resumo de busca. Categoria: INDISPONÍVEL (SimConnect) / POSSÍVEL (JS in-sim, não testado) · confiança média. [26][33][40]
8. **L:vars: leitura direta por SimConnect é documentada; H events não.** `SimConnect_AddToDataDefinition` aceita `L:NOME` com unidade `number` e tipo FLOAT64. Para H events, calculadora RPN e variáveis de tipos extras, as soluções existentes são módulos WASM: MobiFlight WASM Module (MIT) e WASimCommander (GPL/LGPL, 2020 e 2024). Categoria: DOCUMENTADO (L:) / COMPROVADO (WASM) · confiança média-alta. [24][35][36]
9. **Plano de voo:** SimVars `GPS FLIGHT PLAN WP COUNT/INDEX`, `GPS WP NEXT/PREV ID` etc. dão o plano ativo do GPS. Origem e destino por identificador estão nas GPSVars (`C:fs9gps`, RPN), não em SimVar comum. Eventos de sistema `FlightPlanActivated/Deactivated` entregam o nome do arquivo. Em aeronaves com FMS próprio o plano pode não estar no GPS padrão (não verificado). Categoria: DOCUMENTADO / POSSÍVEL · confiança média. [8][10][15]
10. **ATC nativo não tem chave de desativação por API.** Nada nas páginas oficiais lidas. Opções do jogo (voz do ATC, comunicação por rádio da IA/copiloto, janela) existem, mas relatos dizem que não impedem o ATC nativo de alterar frequência COM e transponder. É risco de conflito real e exige teste no simulador. Categoria: INDISPONÍVEL (API) / EXPERIMENTAL (opções do jogo) · confiança média. [39][40]
11. **Versões:** o histórico do SDK 2020 chega a **0.24.5** (sem data na página). O simulador está em SU16 (1.39.9.0, ago/2025) com SU17 em beta (1.40.1.0, 26/10/2026; lançamento planejado para 17/11/2026, não confirmado). Notas do beta citam correção de travamento ao pedir NavData desconhecido e de falha em que o simulador parava de enviar mensagens. Categoria: DOCUMENTADO / baixa confiança no beta (só resumo de busca). [3][41]

## 2. Respostas às perguntas

### R01-Q01 — Versões, runtimes, alternativas

**Resposta.**
- **SDK 2020:** a página de notas de versão da árvore 2020 lista como mais recente a **0.24.5** (sem data) [3]. O número da versão do SimConnect em si só se obtém em execução, pela estrutura `SIMCONNECT_RECV_OPEN` (campos `dwSimConnectVersionMajor/Minor`, `dwSimConnectBuildMajor/Minor` e os equivalentes do aplicativo) [22]. Valores concretos não constam da página.
- **Simulador:** SU16 (1.39.9.0, 05/08/2025) segundo cobertura de imprensa; SU17 beta 1.40.1.0 em 26/10/2026 [41]. Estado de lançamento da SU17 em 07/12/2026: não confirmado.
- **Biblioteca gerenciada `Microsoft.FlightSimulator.SimConnect`:** referenciar a DLL da pasta gerenciada do SDK (a DLL está no GAC, mas o Visual Studio não referencia o GAC; o SDK traz uma cópia só para compilação). A página pede .NET Framework 4.7 e VS 2017 ou superior. Não menciona x64 nem .NET 6+ [2].
- **Laço de mensagens:** o exemplo gerenciado abre com o handle da janela (`Control.Handle`), `WM_USER_SIMCONNECT` (0x0402) e handle de evento nulo, e chama `ReceiveMessage()` ao receber a mensagem. A página gerenciada não descreve handle de evento [2]. O `SimConnect_Open` nativo tem `hEventHandle` ("um cliente pode responder a eventos do Windows em vez de polling e callbacks") e `hWnd` pode ser NULL [21].
- **x64:** a página do SDK manda definir a plataforma como `x64` para projetos C/C++ [1]. Relatos de comunidade ligam `BadImageFormatException` a incompatibilidade de bitness entre a DLL gerenciada e a nativa [40].
- **Thread-safety:** "SimConnect clients are not currently thread-safe" [1].
- **Restrições da camada gerenciada:** sem ponteiros crus; structs precisam de atributos de marshalling; sem strings de comprimento variável; sem parâmetros opcionais; `SIMCONNECT_DATA_REQUEST_FLAG_TAGGED` não suportado [2].
- **Alternativas:**
  - **Cliente nativo C++** (ou P/Invoke): acesso a todos os parâmetros (`hEventHandle`, opcionais). Mais trabalho de interop. DOCUMENTADO [1][21].
  - **Módulo WASM in-process:** C++ compilado para WebAssembly; acrescenta acesso a H events, calculadora RPN e L:vars extras; um erro pode derrubar o simulador (aviso do autor do WASimCommander) [1][35].
  - **SimConnect.NET** (`stopbars/SimConnect.NET`): wrapper C# assíncrono, MIT, beta, alvos .NET 8 e 9, requisito "MSFS 2020 ou posterior", versão 0.2.2 (23/07/2026), cerca de 10 mil downloads. O README avisa que a API pode mudar [37][38]. COMPROVADO como projeto existente; não há prova de uso prolongado com o MSFS 2020.
  - **WASimCommander** (GPL/LGPL; 2020 e 2024), **MobiFlight WASM** (MIT) [35][36].
- **Compatibilidade com o SDK 2024:** um resumo de busca cita a página SimConnect 2024 dizendo que módulos compilados com o SDK legado 2020 são detectados como módulos 2020 e funcionam como antes. A página 2024 deu 404 e não foi lida [40].

**Categoria:** DOCUMENTADO (DLL gerenciada, `SimConnect_Open`, `RECV_OPEN`) / COMPROVADO (SimConnect.NET existe) / POSSÍVEL (.NET 6+/8 com a DLL oficial, não documentado) · **Versão:** 2020 confirmado, exceto o compat. 2024 (versão não verificada) · **Evidências:** [1][2][3][21][22][35][36][37][38][40][41].

### R01-Q02 — Conexão persistente e eventos de sistema

**Resposta.**
- **Abrir:** `SimConnect_Open` retorna `S_OK`, `E_FAIL` ou `E_INVALIDARG` (índice de configuração ausente em `SimConnect.cfg`) [21]. Não há notificação documentada de "simulador abriu". Padrão proposto: tentativa periódica de abrir, com espera crescente, até receber `S_OK` e `SIMCONNECT_RECV_ID_OPEN` (POSSÍVEL; PROPOSTA, validar no simulador).
- **Fechamento:** a camada gerenciada expõe `SIMCONNECT_RECV_ID.QUIT` [2]. Conexão remota que cai retorna `STATUS_REMOTE_DISCONNECT` (0xC000013C) [21]. Tratar `QUIT` e erros de envio como "simulador fechou" e voltar ao laço de reabertura.
- **Versão/build:** `SIMCONNECT_RECV_OPEN` (nome do aplicativo, versão e build do aplicativo e do SimConnect) [22]. Exceção `SIMCONNECT_EXCEPTION_VERSION_MISMATCH` sinaliza DLL cliente mais nova que o servidor [21]. Como o campo se traduz em "Sim Update" não está documentado (não verificado nesta consulta).
- **Eventos de sistema (2020 confirmado, [10]):**

| Evento | Descrição | Uso proposto |
|---|---|---|
| `SimStart` / `SimStop` | Simulador rodando com o usuário no controle / não rodando (carregando, shell, diálogo). Pares extras podem ocorrer (reset de voo, tela inicial desativada) | Ligar/desligar monitoramento; tolerar pares extras |
| `Sim` | Início/fim da execução; devolve o estado atual em `dwData` (1/0) | Estado inicial ao assinar |
| `Pause`, `Paused`, `Unpaused`, `Pause_EX1` | `Pause_EX1` devolve 0 (sem pausa), 1 (pausa total), 4 (pausa ativa), 8 (pausa só da simulação, tráfego e multiplayer seguem) | Suspender timers do ATC |
| `AircraftLoaded` | Dispara quando muda o arquivo .AIR; nome em `SIMCONNECT_RECV_EVENT_FILENAME`. Notas 0.24.3: passou a disparar mais tarde | Reexecutar descoberta de capacidades |
| `FlightLoaded` | Voo carregado; dispara também quando o voo padrão carrega ao terminar uma missão | Reiniciar sessão de voo |
| `FlightSaved` | Voo salvo | Informativo |
| `FlightPlanActivated` / `FlightPlanDeactivated` | Plano ativado (nome do arquivo) / desativado | Reler plano |
| `Crashed` / `CrashReset` | Queda do usuário / fim da cena de queda | Encerrar/ressetar sessão ATC |
| `ObjectAdded` / `ObjectRemoved` | Objeto de IA adicionado/removido (documentado desde SDK 0.20.4) [3] | Monitor de tráfego (R07) |
| `PositionChanged` | Usuário mudou posição por diálogo | Invalidar rastreamento no solo |
| `View`, `Sound`, `WeatherModeChanged` | Visão, som mestre, modo de clima | Informativos |
| `1sec`, `4sec`, `6Hz`, `Frame`, `PauseFrame` | Temporizadores e quadros | Pulso de baixo custo para laços (ver Q10) |
| `CustomMissionActionExecuted` | Ação de missão | Não usado |

- **Ausência confirmada:** não há evento chamado `AircraftChanged` na lista; "aeronave carregada" é `AircraftLoaded` (mudança de .AIR). Aeronaves com o mesmo .AIR podem não disparar o evento (hipótese, não verificada). O nome `Crashed` consta, mas nenhum evento de "pouso" ou "decolagem" existe: esses estados são derivados de SimVars (`SIM ON GROUND` etc.).
- `SimConnect_RequestSystemState` consta da lista de funções [7], mas a página não foi lida (não verificado quais estados retorna).

**Categoria:** DOCUMENTADO · **Versão:** 2020 confirmado · **Evidências:** [2][3][7][10][21][22].

### R01-Q03 — SimVars da seção 3.2 (tabela)

Todas as linhas: versão `2020 confirmado` (árvore 2020), exceto onde indicado. "Somente leitura" significa que a página não marca a variável como gravável (a coluna "Settable" das páginas lidas está quase toda em branco; isso **não** prova que é somente leitura). Periodicidade = PROPOSTA a validar no simulador (ver Q10 para o racional). Unidades são as nativas da documentação; o SimConnect permite pedir outra unidade da mesma categoria [24].

| Dado (seção 3.2) | SimVar exato | Unidade nativa / tipo | Gravável? | Periodicidade proposta | Observação | Fonte |
|---|---|---|---|---|---|---|
| Latitude | `PLANE LATITUDE` | radianos | não marcado | 1 a 4 Hz | norte positivo; pedir em graus (conversão de unidade) | [12] |
| Longitude | `PLANE LONGITUDE` | radianos | não marcado | 1 a 4 Hz | leste positivo | [12] |
| Altitude indicada | `INDICATED ALTITUDE` | pés | não marcado | 1 Hz | página System Variables | [20] |
| Altitude verdadeira (MSL) | `PLANE ALTITUDE` | pés | não marcado | 1 Hz | descrição só diz "Altitude of aircraft"; "verdadeira" é interpretação | [12] |
| Altitude acima do solo | `PLANE ALT ABOVE GROUND` | pés | não marcado | 1 Hz (4 Hz em final/solo) | "Altitude above the surface"; o histórico cita também `AIRCRAFT AGL` (0.23.0), não localizado nas páginas lidas | [12][3] |
| IAS | `AIRSPEED INDICATED` | nós | não marcado | 1 Hz | | [12] |
| TAS | `AIRSPEED TRUE` | nós | não marcado | 1 Hz | | [12] |
| Ground speed | `GROUND VELOCITY` | nós | não marcado | 1 a 4 Hz (4 Hz no solo) | | [12] |
| Heading magnético | `PLANE HEADING DEGREES MAGNETIC` | radianos (apesar do nome) | não marcado | 1 Hz | | [12] |
| Heading verdadeiro | `PLANE HEADING DEGREES TRUE` | radianos | não marcado | 1 Hz | | [12] |
| Track | `GPS GROUND TRUE TRACK`, `GPS GROUND MAGNETIC TRACK` | radianos | não marcado | 1 Hz | página Radio Navigation | [8] |
| Razão de subida/descida | `VERTICAL SPEED` | pés por segundo | não marcado | 1 Hz | | [12] |
| Pitch | `PLANE PITCH DEGREES` | radianos | não marcado | 1 Hz (só se necessário) | | [12] |
| Roll | `PLANE BANK DEGREES` | radianos | não marcado | 1 Hz (só se necessário) | | [12] |
| Yaw | **não localizado** nas páginas lidas | n/d | n/d | n/d | usar heading e track; não afirmar que não existe. Não verificado nesta consulta | |
| Superfícies de controle | `AILERON POSITION`, `ELEVATOR POSITION`, `RUDDER POSITION` | "Position (-16K to 0)" conforme a página | não marcado | evento/baixa (só diagnóstico) | descrição "−16K = deflexão total" para uma faixa que parece assimétrica; confirmar no simulador | [18] |
| Flaps | `FLAPS HANDLE INDEX`, `FLAPS HANDLE PERCENT`, `FLAPS NUM HANDLE POSITIONS`, `TRAILING EDGE FLAPS LEFT PERCENT` | número / percent over 100 | não marcado | só mudança | | [18] |
| Spoilers | `SPOILERS HANDLE POSITION` | percent over 100 ou posição 0 a 16K | não marcado | só mudança | | [18] |
| Estado dos motores | `ENG COMBUSTION:index`, `GENERAL ENG COMBUSTION:index` (gravável pela descrição), `GENERAL ENG RPM:index`, `NUMBER OF ENGINES`, `ENGINE TYPE` | bool / RPM / número / enum (0 pistão, 1 jato, 2 nenhum, 3 turbina Bell, 4 não suportado, 5 turboélice) | `GENERAL ENG COMBUSTION` sim | só mudança (`ENG COMBUSTION`) | índice começa em 1; notas 0.24.3 mudaram a indexação em helicópteros multimotor | [17][3] |
| Trem de pouso | `GEAR POSITION:index`, `GEAR HANDLE POSITION`, `GEAR CENTER POSITION`, `GEAR IS ON GROUND:index`, `IS GEAR RETRACTABLE` | percent over 100 (leitura); enum no ajuste (0 desconhecido, 1 recolhido, 2 estendido) | `GEAR POSITION` sim | só mudança | | [16] |
| Freio de estacionamento | `BRAKE PARKING POSITION` | bool | não marcado | só mudança | | [16] |
| Solo ou voo | `SIM ON GROUND` | bool | não marcado | 1 a 4 Hz | em multiplayer só para aeronaves distantes | [14] |
| Altitude do terreno | `GROUND ALTITUDE` | metros | não marcado | 1 Hz | | [14] |
| Peso | `TOTAL WEIGHT`, `EMPTY WEIGHT`, `MAX GROSS WEIGHT` | libras | não marcado | só mudança (baixa) | | [19] |
| Identificação (modelo) | `TITLE` | string, até 128 caracteres | não marcado | uma vez e em `AircraftLoaded` | título do aircraft.cfg | [12] |
| Matrícula/callsign | `ATC ID` | string, até 10 | não marcado | uma vez | relato da comunidade: tráfego online usa ICAO da companhia + número de voo; outros, a matrícula [40] | [8] |
| Companhia / nº de voo | `ATC AIRLINE` (50), `ATC FLIGHT NUMBER` (6) | string | não marcado | uma vez | | [8] |
| Modelo/tipo ATC | `ATC MODEL` (10), `ATC TYPE` (30), `ATC HEAVY` | string / bool | não marcado | uma vez | `ATC HEAVY`: "reconhecida pelo ATC como pesada" | [8] |
| Plano de voo ativo | `GPS IS ACTIVE FLIGHT PLAN`, `GPS FLIGHT PLAN WP COUNT`, `GPS FLIGHT PLAN WP INDEX`, `GPS WP NEXT ID`, `GPS WP PREV ID`, `GPS WP NEXT LAT/LON`, `GPS ETE`, `GPS WP DISTANCE`, `GPS IS ACTIVE WAY POINT`, `GPS APPROACH AIRPORT ID`, `GPS FLIGHTPLAN TOTAL DISTANCE` | bool / número / string / graus / segundos / metros | não marcado | só mudança | origem/destino: ver Q05 | [8] |
| Vento ambiente | `AMBIENT WIND VELOCITY`, `AMBIENT WIND DIRECTION` | nós; graus (rel. ao norte verdadeiro) | não marcado | 0,2 Hz | para R04-Q12 | [14] |
| Pressão ao nível do mar | `SEA LEVEL PRESSURE` | milibares | não marcado | 0,2 Hz | calibração do altímetro (`KOHLSMAN SETTING`) **não** constou da página lida | [14] |
| Tipo de superfície sob a aeronave | `SURFACE TYPE` | enum | não marcado | só mudança, no solo | | [12] |
| Posição relativa às pistas | `ATC RUNWAY *` (ex.: `ATC RUNWAY SELECTED`, `ATC RUNWAY DISTANCE`, `ATC RUNWAY RELATIVE POSITION X/Y/Z`, `ATC TAXIPATH DISTANCE`) | n/d para a maioria | não marcado | n/d | dependem do ATC nativo: se `ATC RUNWAY SELECTED` for falso, as demais devolvem valores padrão. **Não usar como fonte**: calcular a partir de Facilities | [8] |

Estados do ATC nativo também são SimVars (`ATC CLEARED TAXI`, `ATC CLEARED TAKEOFF`, `ATC CLEARED LANDING`, `ATC AIRPORT IS TOWERED`, `ATC SUGGESTED MIN RWY TAKEOFF/LANDING`, `ATC ON PARKING SPOT`...) [8]. Eles refletem o ATC do simulador, não o deste aplicativo. Úteis para diagnóstico (detectar conflito, Q11). `ATC AIRPORT IS TOWERED` é um dado do simulador sobre o aeroporto atual e pode alimentar R04.

**Categoria:** DOCUMENTADO · **Versão:** 2020 confirmado (periodicidades: PROPOSTA) · **Evidências:** [3][8][12][14][16][17][18][19][20][24][40].

### R01-Q04 — Rádios COM (tabelas)

**Variáveis (árvore 2020, página Aircraft Radio Navigation Variables [8]):**

| Item (seção 3.3) | SimVar | Índices | Unidade/tipo | Gravável? | Versão | Observação |
|---|---|---|---|---|---|---|
| Frequência ativa | `COM ACTIVE FREQUENCY:index` | 1, 2, 3 | Frequency BCD16 | não marcado (escrever por evento) | 2020 confirmado | pode-se pedir outra unidade de frequência (Hz/MHz existem na página de unidades [32]); o efeito prático em 8,33 kHz precisa de teste |
| Frequência em espera | `COM STANDBY FREQUENCY:index` | 1, 2, 3 | Frequency BCD16 | não marcado | 2020 confirmado | |
| Frequências armazenadas | `COM1/2/3 STORED FREQUENCY` | por rádio | Frequency BCD16 | não marcado | 2020 confirmado | |
| Identidade da estação (ativa) | `COM ACTIVE FREQ IDENT:index` | 1, 2, 3 | string | não marcado | 2020 confirmado (documentado a partir do SDK 0.16.0 [3]) | "identidade da estação sintonizada" |
| Identidade (espera) | `COM STANDBY FREQ IDENT:index` | 1, 2, 3 | string | não marcado | 2020 confirmado | |
| Tipo (ativa) | `COM ACTIVE FREQ TYPE:index` | 1, 2, 3 | string/enum: ATIS, UNI, CTAF, GND, TWR, CLR, APPR, DEP, FSS, AWS | não marcado | 2020 confirmado (0.16.0) | **não há Center/ARTCC no enum lido**; a página lista `CLR` como "Clearance" |
| Tipo (espera) | `COM STANDBY FREQ TYPE:index` | 1, 2, 3 | idem | não marcado | 2020 confirmado | |
| Distância à estação | `COM ACTIVE DISTANCE:index` | 1, 2, 3 | metros | não marcado | 2020 confirmado | descrição: valor inválido (abaixo de −180) se a estação não for aeroporto |
| Proa até a estação | `COM ACTIVE BEARING:index` | 1, 2, 3 | graus | não marcado | 2020 confirmado (documentada na SDK 0.18.0 [3]) | negativa se não for aeroporto |
| Posição da estação | `COM ACTIVE LATLONALT:index` | 1, 2, 3 | `SIMCONNECT_DATA_LATLONALT` | não marcado | 2020 confirmado | se não for aeroporto: −15943°, 80°, −10000 |
| Rádio disponível | `COM AVAILABLE:index` | 1, 2, 3 | bool | não marcado | 2020 confirmado | |
| Recepção | `COM RECEIVE:index`, `COM RECEIVE EX1:index` | 1, 2, 3 | bool | não marcado | 2020 confirmado | recebendo no canal indicado |
| Recepção em todos | `COM RECEIVE ALL` | nenhum | bool | não marcado | 2020 confirmado | "toggles all COM radios to receive" |
| Transmissão (painel de áudio) | `COM TRANSMIT:index` | 1, 2, 3 | bool | não marcado | 2020 confirmado | descrição: "Audio panel com transmit state" |
| Transmissor selecionado (piloto) | `PILOT TRANSMITTER TYPE` | nenhum | enum: 0 COM1, 1 COM2, 2 COM3, 3 TEL, 4 NONE | não marcado | 2020 confirmado | |
| Piloto transmitindo | `PILOT TRANSMITTING` | nenhum | bool | não marcado | 2020 confirmado | |
| Copiloto | `COPILOT TRANSMITTER TYPE`, `COPILOT TRANSMITTING` | nenhum | enum / bool | não marcado | 2020 confirmado | |
| Estado do rádio | `COM STATUS:index` | 1, 2, 3 | enum: −1 inválido, 0 OK, 1 não existe, 2 sem energia, 3 falhou | não marcado | 2020 confirmado | |
| Teste | `COM TEST:index` | 1, 2, 3 | bool | não marcado | 2020 confirmado | |
| Espaçamento 25/8,33 kHz | `COM SPACING MODE:index` | 1, 2, 3 | enum: 0 = 25 kHz, 1 = 8,33 kHz | não marcado | 2020 confirmado | |
| Volume | `COM VOLUME` | nenhum | percent | não marcado | 2020 confirmado | sem índice na página |
| Transponder | `TRANSPONDER CODE:index`, `TRANSPONDER STATE`, `TRANSPONDER IDENT`, `TRANSPONDER AVAILABLE` | variado | BCD16 / enum 0 Off, 1 Standby, 2 Test, 3 On, 4 Alt, 5 Ground / bool | não marcado | 2020 confirmado | IDENT volta a falso após 18 s |

Observações:
- **Ativa × espera × transmissor × recepção:** o SimConnect distingue as quatro noções com `COM ACTIVE/STANDBY FREQUENCY`, `PILOT TRANSMITTER TYPE`/`COM TRANSMIT` e `COM RECEIVE`/`COM RECEIVE ALL`. A página não explica a relação exata entre `COM TRANSMIT` (painel de áudio) e `PILOT TRANSMITTER TYPE`; validar no simulador. Não existe SimVar chamado "audio panel" na página.
- **Unidade BCD16:** a página de unidades só define BCD16/BCD32 como "frequência em BCD de 16/32 bits" [32]. Quanto ao tratamento do terceiro decimal (8,33 kHz) na leitura, a documentação não esclarece: POSSÍVEL ler em Hz ou MHz e testar. Relatos de comunidade citam leituras em Hz funcionando e canais de 8,33 kHz tratados como número de canal (por exemplo, 120,805 sintoniza 120,800 em rádios reais), o que pode causar divergência [40].

**Eventos (árvore 2020, página Aircraft Radio Navigation Events [9]):** `COM_RADIO_SET` (BCD16), `COM_RADIO_SET_HZ` (Hz), `COM_STBY_RADIO_SET` (BCD16), `COM_STBY_RADIO_SET_HZ` (Hz; a página 2020 chega a descrever o parâmetro como "BCD16 ou BCD32 em Hz", ambíguo), `COM_RADIO_SWAP`/`COM1_RADIO_SWAP` e variantes COM2/COM3, `COM_STBY_RADIO_SWAP`, `COM_RADIO_FRACT_INC/DEC(_CARRY)` (passos de 25 kHz), `COM_RADIO_WHOLE_INC/DEC`, `COM1_RECEIVE_SELECT`, `COM_RECEIVE_ALL_SET/TOGGLE`, `COM1_TRANSMIT_SELECT`/`COM2_TRANSMIT_SELECT` (a página recomenda usar `PILOT_TRANSMITTER_SET`), `PILOT_TRANSMITTER_SET` (0 COM1, 1 COM2, 2 COM3, 4 nenhum), `COM1_VOLUME_SET/INC/DEC`, `COM_1_SPACING_MODE_SWITCH` (COM_2/COM_3; adicionados na SDK 0.17.0 [3]), `XPNDR_SET` (BCD16), `XPNDR_IDENT_ON/OFF/SET/TOGGLE`, dígitos `XPNDR_1000_INC` etc.

**Relatos sobre aeronaves de terceiros (comunidade, não oficial):** resumos de busca de fóruns indicam que algumas aeronaves de terceiros não implementam 8,33 kHz corretamente ou usam codificação própria/LVar para a frequência, de modo que o SimVar padrão pode não refletir o rádio. Nenhum relato específico de PMDG, Fenix ou FlyByWire foi encontrado nesta consulta [40]. Categoria: EXPERIMENTAL. Mitigação: descoberta de capacidades (Q06) e validação por teste de leitura (sintonizar no cockpit e conferir o SimVar).

**Versão 2020 × 2024:** todas as linhas acima constam da árvore 2020. Não foi lida a página 2024 correspondente, então não foi possível apontar item "só 2024" para rádios: `versão não verificada` para qualquer diferença. A introdução do histórico indica que `COM ACTIVE FREQ IDENT/TYPE` e `COM ACTIVE BEARING` foram documentados na linha 0.16 a 0.18 do SDK 2020 [3].

**Categoria:** DOCUMENTADO (tabelas) / EXPERIMENTAL (terceiros, 8,33 kHz) · **Evidências:** [3][8][9][32][40].

### R01-Q05 — Plano de voo ativo, origem e destino

**Resposta.**
1. **SimVars GPS** (2020 confirmado): `GPS IS ACTIVE FLIGHT PLAN`, `GPS FLIGHT PLAN WP COUNT`, `GPS FLIGHT PLAN WP INDEX`, `GPS WP NEXT ID`, `GPS WP PREV ID`, `GPS WP NEXT LAT/LON`, `GPS ETE`, `GPS WP DISTANCE`, `GPS APPROACH AIRPORT ID`, `GPS FLIGHTPLAN TOTAL DISTANCE` [8]. Não foi localizado nesta página um SimVar de ICAO de origem ou de destino. O primeiro waypoint (`WP INDEX` 0) e o último podem ser lidos por varredura do índice com a técnica descrita em um fórum (ineficiente, relato de comunidade), mas SimVars comuns não têm "nome do índice arbitrário" sem alterar o estado do GPS [40].
2. **GPSVars (`C:fs9gps`)**: a página lista `FlightPlanDepartureAirportIdent`, `FlightPlanDestinationAirportident`, `FlightPlanWaypointsNumber`, `FlightPlanWaypointIndex`, `FlightPlanWaypointIdent`, `FlightPlanWaypointICAO`, coordenadas e distâncias, e `FlightPlanIsActiveFlightPlan`. Acesso por RPN (`C:fs9gps:Nome, Unidade`) ou pela API JavaScript. A página não menciona SimConnect [15]. Logo, para um cliente externo isso exige módulo WASM (POSSÍVEL; WASimCommander executa código de calculadora [35]).
3. **Arquivo do plano:** o evento `FlightPlanActivated` entrega o nome do arquivo em `SIMCONNECT_RECV_EVENT_FILENAME` [10]. A função `SimConnect_FlightPlanLoad` existe [7]. Ler o `.PLN` a partir desse nome é POSSÍVEL, mas formato e local do arquivo não foram verificados nesta consulta.
4. **Origem/destino alternativos:** quando não houver plano, usar o aeroporto mais próximo no solo (derivável de Facilities) e `ATC AIRPORT IS TOWERED`; o destino fica "não informado" (não inventar).
5. **FMS de terceiros:** não verificado. Aeronaves com FMS próprio podem não alimentar o plano GPS padrão. Resumo de busca sobre MSFS 2024 informa que as GPSVars legadas estão marcadas como descontinuadas no 2024 (ainda funcionam como no 2020) e que o 2024 recomenda a Avionics Framework (JS) ou a API de Facilities (WASM) [40]. Isso não afeta o 2020, mas indica manutenção congelada.

**Categoria:** DOCUMENTADO (SimVars e eventos) / POSSÍVEL (GPSVars por WASM; leitura do PLN) · **Versão:** 2020 confirmado (SimVars, eventos, GPSVars na árvore 2020); 2024 versão não verificada · **Evidências:** [7][8][10][15][35][40].

### R01-Q06 — Capacidades por aeronave, L:vars e H events

**Resposta.**
- **L:vars:** documentado que `SimConnect_AddToDataDefinition` aceita `"L:NOME"`, unidade `"number"` (outras unidades convertem), tipo FLOAT64. L:vars são "globais" sem prioridade; se dois clientes escrevem, vale o último. Só FLOAT64 [24]. DOCUMENTADO · 2020 confirmado. Nota de versão: a SDK 0.21.0 "melhorou AddDataToDefinition para strings localizadas e L vars" [3].
- **H events:** nenhuma página 2020 lida descreve acesso a H events via SimConnect. Existe pedido público de "ler/gravar L:vars e H-events por SimConnect" (título de discussão no devsupport; a página não pôde ser lida por erro de certificado) [40]. Mecanismos existentes: **MobiFlight WASM Module** (MIT; canais de client data Command/LVars/Response; roda eventos no contexto do sistema de gauges; página declara MSFS 2020) [36] e **WASimCommander** (GPL/LGPL; lê/grava L:vars, A:vars, aciona H events, executa código de calculadora; cliente C++ e .NET; 2020 e 2024; o módulo vai na pasta Community; aviso do autor: código errado pode derrubar o simulador) [35].
- **Dados de cliente (client data):** `SimConnect_CreateClientData`, `SetClientData`, `RequestClientData` constam da API 2020 [7] e são a base da ponte com módulos WASM.
- **Descoberta de capacidades (PROPOSTA):** sonda ao carregar a aeronave (`AircraftLoaded`): `TITLE`, `ATC TYPE/MODEL`, `NUMBER OF ENGINES`, `ENGINE TYPE`, `IS GEAR RETRACTABLE`, `FLAPS NUM HANDLE POSITIONS`, `COM AVAILABLE:1..3`, `COM STATUS`, `COM SPACING MODE`, `TRANSPONDER AVAILABLE`, e teste de coerência do rádio (valor do SimVar muda quando o usuário sintoniza). Cada capacidade recebe um estado `Supported`, `Unsupported`, `Unverified`. Comportamento do SimConnect diante de nome de SimVar desconhecido (exceção específica, valor zero) não foi verificado nesta consulta.
- **Risco:** WASM de terceiros acrescenta dependência e superfície de falha; a política do projeto proíbe comandos arbitrários da IA, então qualquer ponte WASM entra só para leitura e para eventos de uma lista permitida.

**Categoria:** DOCUMENTADO (L:vars) / COMPROVADO (WASM: MobiFlight, WASimCommander) / POSSÍVEL (sonda de capacidades) · **Versão:** 2020 confirmado (L:vars, client data, MobiFlight); WASimCommander cobre 2020 e 2024 · **Evidências:** [3][7][24][35][36][40].

### R01-Q07 — API de Facilities (tabelas)

**Funções e entrada no SDK 2020** (versão do SDK conforme notas de versão [3]; **mapeamento para Sim Update não verificado**):

| Função | Observação | Versão SDK 2020 (histórico) | Fonte |
|---|---|---|---|
| `SimConnect_RequestFacilitesList` (grafia da página, "Facilites") | lista aeroportos do mundo (~40.000) ou cache em raio para waypoint/NDB/VOR | existe antes da 0.6.1 (correção nessa versão) | [3][23] |
| `SimConnect_SubscribeToFacilities` / `UnsubscribeToFacilities` | primeira chamada envia a lista completa do cache; depois só acréscimos; remoções não são avisadas | entrada não localizada nas notas lidas (página existe) | [6] |
| `SimConnect_AddToFacilityDefinition` | define os campos; prefixos `OPEN `/`CLOSE ` | 0.19.3 (adicionada) | [3][4] |
| `SimConnect_RequestFacilityData` | por ICAO (+ região); recebe `RECV_FACILITY_DATA` e `..._END` | 0.19.3 | [3][5] |
| Pedido por ICAO sem região (VOR/NDB/waypoint) com `RECV_FACILITY_MINIMAL_LIST` | | 0.20.1 | [3][5] |
| `SimConnect_RequestFacilityData_EX1` | acrescenta `Type` ('V' 86, 'N' 78, 'W' 87) para desambiguar | 0.20.2 | [3][28] |
| Requisições `FIX_LLA`, `NEXT_LLA` etc. | | 0.20.2 | [3] |
| `SimConnect_AddFacilityDataDefinitionFilter`, `ClearAllFacilityDataDefinitionFilters` | filtros | 0.22.0 | [3][7] |
| `SimConnect_RequestJetwayData` | jetway | 0.21.0 / 0.22.0 | [3][7] |
| `SimConnect_RequestFacilitiesList_EX1`, `SubscribeToFacilities_EX1`, `UnsubscribeToFacilities_EX1` | restringem a lista de aeroportos à reality bubble; avisos de entrada/saída (`SubscribeToFacilities_EX1`) | sem versão na página (copyright 2023) | [29][30] |
| Regiões em listas de facilities | | 0.21.0 | [3] |
| `ICAO`/`REGION` separados nas requisições; dados de PAVEMENT, VASI, APPROACHLIGHTS | | 0.23.0 | [3] |
| `SimConnect_RequestAllFacilites` | lista todas as facilities de um tipo no mundo | **só 2024** (consta na árvore 2024 [34]; não está na referência 2020 lida [7]) | [7][34] |

**Tipos de facility** (`SIMCONNECT_FACILITY_DATA_TYPE`, 2020 confirmado [26]): AIRPORT, RUNWAY, START, FREQUENCY, HELIPAD, APPROACH, APPROACH_TRANSITION, APPROACH_LEG, FINAL_APPROACH_LEG, MISSED_APPROACH_LEG, DEPARTURE, ARRIVAL, RUNWAY_TRANSITION, ENROUTE_TRANSITION, TAXI_POINT, TAXI_PARKING, TAXI_PATH, TAXI_NAME, JETWAY, VOR, NDB, WAYPOINT, ROUTE, PAVEMENT, APPROACH_LIGHTS, VASI. Os valores numéricos não vêm na página (a ordem implica 0 a 25, ainda não confirmado). Tipos de lista (`SIMCONNECT_FACILITY_LIST_TYPE`): AIRPORT, WAYPOINT, NDB, VOR (+ COUNT) [27].

**Campos por tipo (2020 confirmado, página [4]; unidades conforme a página):**

| Tipo | Campos | Obs. |
|---|---|---|
| AIRPORT | LATITUDE, LONGITUDE (graus, FLOAT64); ALTITUDE (m); MAGVAR; NAME (CHAR[32]), NAME64; ICAO, REGION; TOWER_LATITUDE/LONGITUDE/ALTITUDE (unidade não informada); contagens N_RUNWAYS, N_STARTS, N_FREQUENCIES, N_HELIPADS, N_APPROACHES, N_DEPARTURES, N_ARRIVALS, N_TAXI_POINTS, N_TAXI_PARKINGS, N_TAXI_PATHS, N_TAXI_NAMES, N_JETWAYS | sem altitude de transição na página 2020 |
| RUNWAY | LATITUDE, LONGITUDE, ALTITUDE; HEADING; LENGTH, WIDTH (m); PATTERN_ALTITUDE; SLOPE, TRUE_SLOPE; SURFACE (enum); PRIMARY/SECONDARY_NUMBER, _DESIGNATOR (enum); PRIMARY/SECONDARY_ILS_ICAO, _ILS_REGION, _ILS_TYPE; filhos THRESHOLD, BLASTPAD, OVERRUN (PAVEMENT), APPROACH_LIGHTS, LEFT_VASI, RIGHT_VASI | |
| START | LATITUDE, LONGITUDE, ALTITUDE, HEADING, NUMBER, DESIGNATOR, TYPE | |
| FREQUENCY | TYPE (enum), FREQUENCY (INT32, **Hz**), NAME (CHAR[64]) | valores do enum TYPE não lidos |
| HELIPAD | posição, HEADING, LENGTH, WIDTH, SURFACE, TYPE | |
| APPROACH | TYPE, SUFFIX, RUNWAY_NUMBER/DESIGNATOR, FAF_*, MISSED_ALTITUDE (pés), HAS_LNAV/LNAVVNAV/LP/LPV, N_TRANSITIONS, N_FINAL_APPROACH_LEGS, N_MISSED_APPROACH_LEGS | |
| APPROACH_TRANSITION / APPROACH_LEG / FINAL_ / MISSED_ | IAF, DME_ARC, FIX_*, ORIGIN_*, THETA, RHO, COURSE, ALTITUDE1/2, SPEED_LIMIT, VERTICAL_ANGLE, IS_IAF/IF/FAF/MAP etc. | alguns cabeçalhos sem tabela própria na página |
| DEPARTURE / ARRIVAL | NAME (CHAR[8]), N_RUNWAY_TRANSITIONS, N_ENROUTE_TRANSITIONS, N_APPROACH_LEGS | procedimentos SID/STAR existem só se os dados do simulador os tiverem |
| TAXI_POINT | TYPE, ORIENTATION (enum), BIAS_X, BIAS_Z (m) | referencial de BIAS não explicitado na página (R03 confirma) |
| TAXI_PARKING | TYPE, TAXI_POINT_TYPE, NAME, SUFFIX, ORIENTATION (enum); NUMBER (UINT32); HEADING (graus verdadeiros); RADIUS, BIAS_X, BIAS_Z (m) | |
| TAXI_PATH | TYPE, RUNWAY_NUMBER, RUNWAY_DESIGNATOR, LEFT_EDGE, RIGHT_EDGE (enum); *_LIGHTED, CENTER_LINE(_LIGHTED) (flags); WIDTH, LEFT/RIGHT_HALF_WIDTH (m); WEIGHT (UINT32, **libras**); START, END (índices 0 a 3999); NAME_INDEX (UINT32) | |
| TAXI_NAME | NAME (CHAR[32]) | |
| JETWAY | PARKING_GATE, PARKING_SUFFIX, PARKING_SPOT (índice do ponto 0 a 3999) | |
| VOR | VOR_/DME_/GS_/TACAN_ LATITUDE/LONGITUDE/ALTITUDE; IS_NAV, IS_DME, IS_TACAN, HAS_GLIDE_SLOPE...; FREQUENCY (UINT32, unidade não informada); TYPE; NAV_RANGE (m); MAGVAR; LOCALIZER, LOCALIZER_WIDTH, GLIDE_SLOPE; NAME (CHAR[64]) | |
| NDB | LATITUDE, LONGITUDE, ALTITUDE; FREQUENCY (UINT32); TYPE; RANGE (m); MAGVAR; IS_TERMINAL_NDB; NAME | |
| WAYPOINT | LATITUDE, LONGITUDE, ALTITUDE; TYPE; MAGVAR; N_ROUTES; ICAO, REGION; IS_TERMINAL_WPT | |
| ROUTE | NAME, TYPE, NEXT_/PREV_ ICAO, REGION, TYPE, LATITUDE, LONGITUDE, ALTITUDE | a página rotula as coordenadas PREV como NEXT (erro editorial) |
| PAVEMENT, APPROACHLIGHTS, VASI | LENGTH/WIDTH/ENABLE; SYSTEM, STROBE_COUNT, flags, OFFSET, SPACING, SLOPE; TYPE, BIAS_X/Z, SPACING, ANGLE | acrescentados nas SDK 0.23.0 |

**Só 2024 (consta na árvore 2024 [33] e não na página 2020 lida):**

| Item | Onde | Observação |
|---|---|---|
| `TRANSITION_ALTITUDE`, `TRANSITION_LEVEL`, `IS_CLOSED`, `COUNTRY`, `CITY_STATE` | AIRPORT | impacto: sem altitude de transição no 2020 pelo SimConnect |
| `N_VDGS`, `N_HOLDING_PATTERNS`, estruturas `VDGS`, `HOLDING_PATTERN` (FIX_ICAO, INBOUND_HOLDING_COURSE, TURN_RIGHT, LEG_LENGTH, LEG_TIME, MIN/MAX_ALTITUDE, HOLD_SPEED, RNP, ARC_RADIUS) | AIRPORT | |
| `AIRLINE` (NAME) e `N_AIRLINES` | TAXI_PARKING | companhias por estacionamento: ajuda R03-Q07 só no 2024 |
| `EDGE_LIGHTS`, `CENTER_LIGHTS`, `PRIMARY/SECONDARY_CLOSED`, `_TAKEOFF`, `_LANDING` | RUNWAY | |
| `RADIUS`, `IS_ATC_REPORTING`, `IS_ESSENTIAL`, `IS_IDF`, `IS_STEPDOWN`, `REQUIRED_NAVIGATION_PERFORMANCE`, `APPROACH_SPEED_DESC` | MISSED_APPROACH_LEG (e correlatos) | |
| `SimConnect_RequestAllFacilites` | função | |

Ressalva: a comparação entre as páginas 2020 e 2024 foi feita por leitura resumida; "não consta" pode ser omissão do resumo. Recomenda-se conferência direta na fase de implementação.

**Enumeração.** Aeroportos: o mundo todo (~40.000 itens) por `RequestFacilitiesList`; waypoints, NDB e VOR: cache em raio, no mínimo a reality bubble e, para VOR/NDB, podendo passar de 200 milhas, com histerese [23][6]. Cada tipo exige uma chamada; listas grandes chegam em vários pacotes. Com a lista de aeroportos, cada aeroporto é detalhado com `RequestFacilityData` e a definição acima. Quanto tempo leva a extração mundial: não medido (R02/R09).

**Cenário de addon ativo.** A documentação 2020 lida não diz se os dados retornados incluem substituições por addons; descreve o resultado como o cache de facilities do simulador. POSSÍVEL (hipótese: refletem o que o simulador carregou); precisa de teste com um aeroporto de addon real. Nenhum resultado de busca confirmou ou negou [40].

**Categoria:** DOCUMENTADO · **Versão:** 2020 confirmado (funções, tipos, campos); `só 2024` conforme tabela; Sim Update de entrada: `versão não verificada` · **Evidências:** [3][4][5][6][7][23][26][27][28][29][30][33][34][40].

### R01-Q08 — Limites de espaço aéreo, setores e fronteiras

**Resposta.** Os 26 tipos de facility do SimConnect 2020 não incluem espaço aéreo, setor ou fronteira [26]. A página de definição de Facilities 2024 também não tem estrutura de fronteira [33]. Segundo documentação lida por resumo de busca, o carregador de facilities do JavaScript in-sim (Avionics Framework) acessa aeroportos, interseções, VOR, NDB e fronteiras de espaço aéreo, cada registro com nome, ID, caixa envolvente, tipo e forma vetorial; a discussão "Boundary Facilities from SimConnect?" existe no devsupport mas não pôde ser lida [40]. Um tópico de comunidade menciona geometrias de fronteira em blobs de um banco SQLite do simulador (caminho não oficial, não verificado; ver R02).
- **SimConnect externo:** INDISPONÍVEL. **Painel JS ou módulo in-sim:** POSSÍVEL, não testado, exige instalar um painel no simulador. **Banco interno:** EXPERIMENTAL e sujeito à análise de licença (R02).
- Sem setor, as regras determinísticas de R04-Q02 (distância, altitude, fase de voo) são o caminho dentro do ADR-0001.

**Categoria:** INDISPONÍVEL (SimConnect) / POSSÍVEL (JS) / EXPERIMENTAL (SQLite) · **Versão:** 2020 confirmado (ausência no SimConnect); JS: `versão não verificada` · **Evidências:** [26][33][40].

### R01-Q09 — Atuar no cockpit por eventos

**Resposta.** Eventos de rádio documentados na árvore 2020 [9] e enviados com `SimConnect_TransmitClientEvent` (função documentada [7]; MSFS 2020 "não mascara nenhum evento" [7]):

| Ação | Evento | Parâmetro | Limitação conhecida |
|---|---|---|---|
| Sintonizar frequência ativa | `COM_RADIO_SET` (BCD16) / `COM_RADIO_SET_HZ` | BCD16 ou Hz | BCD16 perde o terceiro decimal; relatos de truncar 120,855 em 120,85 [40] |
| Sintonizar espera | `COM_STBY_RADIO_SET` / `COM_STBY_RADIO_SET_HZ` | BCD16 ou Hz | descrição 2020 do `_HZ` é ambígua (Hz × BCD); testar a codificação aceita na build |
| Trocar ativa/espera | `COM_RADIO_SWAP`, `COM1_RADIO_SWAP` (alias), `COM2_`/`COM3_`, `COM_STBY_RADIO_SWAP` | nenhum | |
| Selecionar transmissor | `PILOT_TRANSMITTER_SET` (0 COM1, 1 COM2, 2 COM3, 4 nenhum); `COM1/2_TRANSMIT_SELECT` | inteiro | a página recomenda o primeiro |
| Receber | `COM1_RECEIVE_SELECT`, `COM_RECEIVE_ALL_SET/TOGGLE` | bool | |
| Volume | `COM1_VOLUME_SET/INC/DEC` | 0 a 1; passo 0,02 | |
| Espaçamento | `COM_1_SPACING_MODE_SWITCH` | nenhum | alterna; o estado se confere em `COM SPACING MODE` |
| Transponder | `XPNDR_SET` (BCD16), `XPNDR_IDENT_ON/OFF/SET/TOGGLE`, passos por dígito | BCD16 / bool | IDENT desliga após 18 s |

Limitações gerais (relatos e documentação):
- Aeronaves de terceiros podem ignorar eventos padrão ou usar lógica própria (relato) [40].
- O ATC e o copiloto IA nativos podem alterar COM e transponder por conta própria (relatos de usuários) [39]. Isso desfaz ou contradiz comandos do aplicativo.
- Eventos de entrada (`SimConnect_SetInputEvent` etc., B-vars) constam da API 2020 desde a SDK 0.22.0 [3][7]; páginas não lidas. Podem permitir agir em controles de aeronaves modernas. POSSÍVEL, não verificado.
- Política do produto: a IA nunca envia comandos arbitrários. Proposta de lista permitida na seção 4.

**Categoria:** DOCUMENTADO (eventos) / EXPERIMENTAL (8,33 kHz, terceiros) · **Versão:** 2020 confirmado · **Evidências:** [3][7][9][39][40].

### R01-Q10 — Boas práticas e desempenho

**Resposta (oficial, 2020 confirmado):**
- `SIMCONNECT_PERIOD`: NEVER, ONCE, VISUAL_FRAME (após cada quadro renderizado), SIM_FRAME (cada quadro simulado), SECOND (uma vez por segundo) [31].
- A flag `SIMCONNECT_DATA_REQUEST_FLAG_CHANGED` envia só quando algum valor muda (todos os valores da definição são enviados se um muda) [25]; `fEpsilon` define a variação mínima na requisição por mudança [24].
- Os parâmetros `origin`, `interval`, `limit` ajustam a cadência sem o custo de trocar período ou definição ("higher performance cost") [25].
- Para pausar um pedido: intervalo muito alto; para alterar uma definição: período `NEVER`, alterar, reativar [25].
- Para temporização pura use eventos de sistema (`1sec`, `4sec`, `6Hz`), não `RequestDataOnSimObject` [25][10].
- Evitar strings de comprimento variável em definições; definição com no máximo 1000 entradas; IDs únicos entre pedidos, definições, eventos e grupos [25][24][1].
- Cliente não é thread-safe: serializar chamadas numa única thread de bridge [1].
- Fora de multiplayer, usar sempre `SIMCONNECT_OBJECT_ID_USER` para a aeronave do usuário [25].

**Comunidade (não oficial, 2024–2025, resumos de busca):** `SIM_FRAME` pode cair para cerca de 1 Hz em certas situações (tráfego ao vivo); `VISUAL_FRAME` acopla a taxa à taxa de quadros e tem custo; limitar pedidos e usar o menor período suficiente [40]. Sem números oficiais de custo.

**Proposta de orçamento (PROPOSTA, validar com medição, R10-Q08):**

| Grupo | Conteúdo | Cadência | Mecanismo |
|---|---|---|---|
| Posição/solo | lat, lon, altitude, GS, heading, `SIM ON GROUND` | 1 Hz no ar; 2 a 4 Hz no táxi | período SECOND com `interval` ou VISUAL_FRAME com `interval`; `CHANGED` + `fEpsilon` |
| Rádio | frequências ativa/espera, IDENT, TYPE, `COM RECEIVE`, `COM TRANSMIT`, transmissor | só mudança (CHANGED) | período SECOND + CHANGED |
| Configuração | flaps, trem, motores, freio, transponder | só mudança | SECOND + CHANGED |
| Estático | `TITLE`, `ATC *`, pesos, `ENGINE TYPE` | uma vez e em `AircraftLoaded` | ONCE |
| Meteorologia | vento, pressão | 0,2 Hz | SECOND com `interval` |
| Facilities | aeroportos e detalhes | sob demanda e em lote, fora de fases críticas; cache local | RequestFacilityData |

Uma única definição por grupo (struct), evitando uma definição por variável. Uso de memória e CPU do cliente: não medidos.

**Categoria:** DOCUMENTADO / PROPOSTA · **Evidências:** [1][10][24][25][31][40].

### R01-Q11 — ATC nativo × este aplicativo

**Resposta.**
- **API:** nenhuma página oficial lida descreve um comando SimConnect para silenciar ou desativar o ATC nativo. As SimVars `ATC *` apenas refletem o estado dele [8]. INDISPONÍVEL (não localizado) · 2020 confirmado (ausência nas páginas lidas).
- **Opções do jogo (relatos de usuários):** desligar "ATC voices" (só silencia a voz), desligar a comunicação por rádio da IA/copiloto (Assistance Options > Piloting, segundo um guia), fechar a janela do ATC. Um tópico oficial de pedido ao jogo (aberto por usuários de VATSIM/IVAO) afirma que o ATC nativo pode mudar COM e transponder sem aviso e que desligar a voz não impede isso; o tópico não traz resposta de funcionário da Asobo nas páginas lidas [39]. Um guia de terceiros recomenda, para MSFS 2020, desligar vozes do ATC, tráfego real ao vivo, multiplayer e a comunicação por rádio da IA [40]. Todas são medidas EXPERIMENTAIS e não verificadas por teste.
- **Efeito sobre SimVars:** o rádio continua exposto nos SimVars enquanto o ATC nativo existir; o ATC nativo pode gravar neles (relato). Não há evidência de que desligar a voz remova SimVars de rádio.
- **Estratégia (PROPOSTA):** (1) checklist de configuração no primeiro uso, com as opções acima; (2) detector de "mudança não comandada" (frequência/transponder mudou sem evento do usuário nem do aplicativo) que registra e avisa o usuário, sem reverter sozinho; (3) nunca usar `ATC *` como fonte do ATC deste aplicativo; (4) teste no simulador antes de afirmar qualquer comportamento.

**Categoria:** INDISPONÍVEL (API) / EXPERIMENTAL (opções) · **Versão:** 2020 confirmado (ausência); relatos sem versão · **Evidências:** [8][39][40].

## 3. Alternativas comparadas e recomendação

### 3.1 Acesso ao SimConnect a partir do aplicativo externo

| Critério | A. DLL gerenciada oficial | B. Cliente nativo (C++/P/Invoke) | C. SimConnect.NET (wrapper) |
|---|---|---|---|
| Complexidade | baixa; requer laço de mensagens de janela | alta (interop, marshalling manual) | baixa; async/await |
| Confiabilidade | oficial, mas página citando .NET Framework 4.7; compat. com .NET 6+ não documentada | máxima; todos os parâmetros | beta; API pode mudar; poucos usuários |
| Desempenho | bom | bom (aceita `hEventHandle`) | bom (não medido) |
| Custo | grátis (SDK) | grátis | MIT, grátis |
| Manutenção | congelada ao nível 2020/.NET Framework | cabe ao projeto | depende de projeto pequeno (10 mil downloads) |
| Dependências | SDK instalado; handle de janela | SDK (DLL nativa) | pacote NuGet + SDK |
| Riscos | atrito com .NET moderno; `BadImageFormat` (bitness) | custo de desenvolvimento | quebra entre versões; ausência de auditoria |
| Facilidade p/ Opus 5.5 | boa (muitos exemplos) | média | boa, mas API menos conhecida |

Recomendação (PROPOSTA): isolar tudo atrás da interface `ISimConnectBridge` (seção 4). Prototipar primeiro a opção C ou B em .NET 8 x64 e comparar com A num teste no simulador; decidir por ADR. Não presumir que a DLL oficial funcione em .NET 8 sem teste.

### 3.2 Acesso a L:vars, H events e RPN

| Critério | A. Só SimConnect puro | B. MobiFlight WASM Module | C. WASimCommander |
|---|---|---|---|
| Complexidade | baixa | média (client data, registro de cliente) | média (cliente .NET pronto) |
| Confiabilidade | alta para o que cobre | comprovada em hardware de cockpit | comprovada; cobre 2020 e 2024 |
| Desempenho | melhor | bom | bom |
| Custo | zero | zero | zero |
| Manutenção | nenhuma | externa (MIT) | externa; GPL/LGPL |
| Dependências | nenhuma | módulo na Community | módulo (GPLv3) + `Ijwhost.dll` no .NET |
| Riscos | não lê H events | WASM instável pode afetar o simulador | idem; licença GPL em repositório público exige análise (R-07) |
| Facilidade p/ Opus 5.5 | alta | média | média |

Recomendação (PROPOSTA): começar só com SimConnect puro (cobre L:vars por `L:`, SimVars e eventos). Tratar WASM como opcional, desligado por padrão e só para leitura/lista permitida, e só se a descoberta de capacidades mostrar aeronaves relevantes que dependem de L:vars/H events. Licença é questão para o arquiteto-chefe e R05/R08.

### 3.3 Plano de voo

| Opção | Complexidade | Confiabilidade | Observação |
|---|---|---|---|
| SimVars `GPS *` | baixa | média (depende do GPS padrão) | sem origem/destino por ICAO |
| GPSVars via WASM (`FlightPlan*`) | média | média | exige WASM |
| `FlightPlanActivated` + arquivo PLN | média | média | formato/local não verificados |
| Entrada manual do usuário | baixa | alta | fallback honesto, sem inventar |

Recomendação (PROPOSTA): SimVars GPS + arquivo PLN quando disponível + confirmação do usuário; "desconhecido" quando nenhum funcionar.

## 4. Propostas de contratos e interfaces

Tudo abaixo é **PROPOSTA**, ilustrativo, sem código de aplicação.

**Interface `ISimConnectBridge`:**
- `Connect()`, `Disconnect()`, evento `ConnectionStateChanged(state, reason)`.
- `Subscribe(group, handler)`, `Unsubscribe(group)`.
- `Execute(CommandRequest)` retorna `CommandResult` (aprovado ou recusado pela camada de permissões).
- `RequestFacilityData(icao, region, definitionName)`.
- `GetCapabilities()` retorna `AircraftCapabilities`.

**Estados de conexão:** `Disconnected`, `Connecting`, `Connected`, `SimLoading`, `SimRunning`, `Paused`, `Faulted`.

**Códigos de erro:** `SIM_NOT_RUNNING`, `OPEN_FAILED`, `VERSION_MISMATCH`, `CONNECTION_LOST`, `REQUEST_REJECTED`, `UNKNOWN_VARIABLE`, `COMMAND_NOT_ALLOWED`, `COMMAND_NO_EFFECT`, `FACILITY_NOT_FOUND`.

**DTO `AircraftState` (JSON):**
```json
{
  "timestampUtc": "...", "simPaused": false, "onGround": true,
  "lat": 0.0, "lon": 0.0, "altitudeMslFt": 0.0, "altitudeAglFt": 0.0,
  "iasKt": 0.0, "gsKt": 0.0, "headingMagDeg": 0.0, "headingTrueDeg": 0.0,
  "trackTrueDeg": 0.0, "verticalSpeedFpm": 0.0,
  "gearHandle": 1.0, "flapsIndex": 0, "parkingBrake": true,
  "enginesRunning": [true], "dataQuality": { "altitudeAglFt": "Supported" }
}
```
Os valores brutos em radianos e pés por segundo são convertidos na borda do módulo; o nome e a unidade nativos ficam em um mapa de variáveis versionado.

**DTO `RadioState` (por rádio COM 1..3):** `index`, `activeHz`, `standbyHz`, `spacingMode`, `identActive`, `typeActive`, `distanceMeters` (nulo se estação não é aeroporto), `bearingDeg` (nulo idem), `receiving`, `transmitSelected`, `status`, `volumePct`, `source` (`SimVar` | `Lvar` | `Inferred`), `confidence` (`High` | `Low`). Frequências inteiras em Hz, para evitar arredondamento de BCD.

**DTO `AircraftCapabilities`:** lista de pares (`capability`, `state`), com `state` em `Supported`, `Unsupported`, `Unverified`, mais `title`, `atcType`, `atcModel`, `engineType`, `numEngines`, `radioCount`, `transponderPresent`, `radioValidatedByUserAction` (bool).

**Lista permitida de comandos (PROPOSTA):** `COM_RADIO_SET_HZ`, `COM_STBY_RADIO_SET_HZ`, `COM_RADIO_SWAP`, `PILOT_TRANSMITTER_SET`, `XPNDR_SET`, `XPNDR_IDENT_ON`. Cada comando passa pela camada de permissões, com registro, intervalo mínimo entre comandos e parada imediata do usuário. Comando nunca vem de texto livre da IA; a IA seleciona uma ação do motor, que gera o `CommandRequest`.

**Regras de validação:** frequência COM entre 118,000 e 136,975 MHz e múltipla do passo do modo (25 kHz ou 8,33 kHz); código de transponder com quatro dígitos de 0 a 7; rejeitar leituras com sentinela (`COM ACTIVE DISTANCE` inválido) em vez de tratá-las como distância; descartar dados se `simPaused` ou fora de `SimRunning`.

**Esquema JSON de facility (resumo):** `{ "icao", "region", "type", "fields": {...}, "source": "SimConnect", "simBuild", "extractedAtUtc", "completeness": "Complete|Partial|Unavailable" }`; nomes de campo idênticos aos de `AddToFacilityDefinition` para rastreabilidade (R09 usa).

## 5. Observações sobre os requisitos

- **3.2, "posição relativa às pistas, taxiways":** não há SimVar confiável independente do ATC nativo; derivar de lat/lon + Facilities. Requisito derivado: módulo de geometria de superfície (R03).
- **3.2, "yaw":** SimVar de guinada não localizado nas páginas lidas; reformular como "heading, track e derrapagem se disponíveis".
- **3.2, "superfícies de controle":** unidade documentada atipica ("Position −16K a 0"); validar no simulador antes de usar.
- **3.3, "rádio efetivamente apto a receber":** `COM RECEIVE`, `COM RECEIVE ALL`, `COM STATUS`, `COM AVAILABLE` cobrem; relação com `COM TRANSMIT` a testar. Requisito derivado: validação de coerência do rádio por aeronave.
- **3.3, resolução frequência → estação:** `COM ACTIVE FREQ TYPE` não distingue Center/ARTCC; a distância/proa só valem para aeroportos; usar Facilities FREQUENCY (campo TYPE e NAME) como fonte principal. R04 precisa tratar "tipo desconhecido".
- **R04-Q08:** `TRANSITION_ALTITUDE` e `TRANSITION_LEVEL` constam só na página 2024; no 2020 a altitude de transição não vem do SimConnect: marcar como "indisponível no simulador" (ADR-0001).
- **R04-Q02:** sem setor/fronteira no SimConnect 2020. Regras próprias (distância, altitude, fase) são obrigatórias.
- **R03/R02:** `TAXI_PATH.WEIGHT` em libras; `START`/`TAXI_POINT` usam deslocamentos em metros; confirmar referenciais com R03. Nomes de campo com `N_*` dão o total esperado: útil para detectar leitura incompleta.
- **R07:** `ObjectAdded/ObjectRemoved` documentados; funções de AI Objects constam da API 2020 [7]. As notas 0.20.1 dizem que `SimConnect_AISetAircraftFlightPlan` e `SimConnect_AICreateEnrouteATCAircraft` "agora usam a pasta de trabalho", o que pode afetar a injeção; as variáveis `AI TRAFFIC *` são marcadas como legado [14].
- **Requisito derivado sugerido:** "Detecção de mudança não comandada de COM/transponder" (Q11).
- **Requisito derivado sugerido:** "Versão do SimConnect e do simulador registrada em cada extração e em cada sessão" (via `SIMCONNECT_RECV_OPEN`).
- **Prioridade de dados do simulador:** o ATC nativo e o copiloto IA são a principal fonte de ruído para o requisito "usuário configura o rádio no cockpit": o produto deve assumir que o usuário os desativou e verificar.

## 6. Riscos, incertezas e o que não foi verificado

**Depende do simulador real:**
- Valor real de `SIMCONNECT_RECV_OPEN` no MSFS 2020 atual e como se mapeia para o Sim Update.
- Comportamento dos SimVars de rádio por aeronave (padrão e terceiros), incluindo 8,33 kHz, `COM TRANSMIT` × `PILOT TRANSMITTER TYPE`, e se o ATC nativo sobrescreve COM/transponder.
- Se o cache de Facilities reflete addons de cenário; tempo e custo da enumeração mundial; ordem de grandeza do volume de pacotes.
- Unidade e referencial de `BIAS_X/BIAS_Z` e dos campos TOWER_*; valores das enumerações (FREQUENCY TYPE, SURFACE, TAXI_PATH TYPE).
- Funcionamento da DLL gerenciada oficial em .NET 8 x64 e do SimConnect.NET com a build atual.
- Efeito de desempenho dos períodos e de `CHANGED`; se `SIM_FRAME` cai para 1 Hz no 2020.
- Leitura do plano de voo em aeronaves com FMS próprio.

**Mudanças entre versões que não puderam ser datadas:** as notas de versão do SDK 2020 dão números de SDK (0.6.1 a 0.24.5) sem data e sem Sim Update. O mapeamento SDK → Sim Update não foi encontrado. A SU17 está em beta (1.40.1.0 em 26/10/2026; 1.40.2.0 depois); lançamento final não confirmado; as notas do beta foram lidas só por resumo de busca.

**Páginas e fontes inacessíveis ou parciais (nada foi preenchido de memória):**
- `.../SimConnect/API_Reference/SimConnect_API_Reference.htm`, `.../API_Reference/Facilities/Facilities.htm`, `.../Facilities/SimConnect_RequestFacilitiesList.htm` (grafia correta da página é "Facilites"), `.../SimVars/Aircraft_SimVars/Aircraft_GPS_Variables.htm`: 404 em 2026-11-16 e/ou 2026-12-07 (alternativas encontradas e lidas: `SimConnect_API_Reference.htm` e `SimConnect_RequestFacilitesList.htm`).
- Discussões de `devsupport.flightsimulator.com` (pedido de L:var/H-event por SimConnect, plano de voo, DLL 2020/2024, `Open` retornando E_FAIL, fronteiras): "unable to verify the first certificate"; conteúdo só por títulos de resultados de busca.
- Fórum oficial: tópico de notas da SU17 beta: 404 em 2026-11-16; página da SDK SimConnect 2024: 404 em 2026-12-07; página 2024 de Facilities em caminho antigo: 404; guia de terceiros de configuração (SayIntentions): 404 no endereço sem sufixo, lido só por resumo de busca; a página de definição de Facilities 2024 em formato HTML trouxe só a navegação, mas a versão `index.md` foi lida.
- Páginas 2020 resumidas pela ferramenta: SimVars como `Aircraft_Misc_Variables` (14 mil caracteres) não continham `ATC *`, que estão na página Radio Navigation; não foi possível confirmar a ausência de `PLANE YAW`, `AIRCRAFT AGL` e `KOHLSMAN SETTING` em todas as páginas.
- Páginas não lidas: SIMCONNECT_RECV_FACILITY_DATA, listas e filtros, eventos de entrada, `SimConnect_RequestSystemState`, tratamento de exceções (`SIMCONNECT_EXCEPTION_*`), páginas 2024 de rádio.
- Notas de versão do SDK 2020: lido o trecho 0.24.5 a 0.1.9; a nota 0.18.0 foi lida só parcialmente. A busca por "L vars (AddToDataDefinition)" nas notas não achou data de introdução.
- Todas as seções com "relato de comunidade" ou "resumo de busca" são evidência fraca. Prioridade para teste no simulador.

**Riscos:** (R1) DLL gerenciada oficial sem suporte documentado a .NET moderno; (R2) ATC nativo reescrevendo rádio/transponder; (R3) Facilities não refletir addon; (R4) 8,33 kHz e aeronaves de terceiros; (R5) WASM de terceiros com licença GPL e risco de falha no simulador, em repositório público; (R6) SU17 pode mudar comportamento (corrige "simulador parava de enviar mensagens", relato de beta); (R7) divergências editoriais na documentação (campos sem unidade, rótulos NEXT/PREV trocados, `RequestFacilitiesList` com grafia diferente).

**Divergências entre fontes:** (a) a página `Aircraft_Misc_Variables` não lista `ATC *`, que estão na página Radio Navigation; (b) o histórico do SDK cita `AIRCRAFT AGL`, que não foi localizado nas páginas lidas; (c) `COM_STBY_RADIO_SET_HZ`: a página 2020 descreve o parâmetro como "BCD16 ou BCD32 em Hz", enquanto a página 2024 (lida por resumo de busca) fala em Hz; (d) a referência 2020 do `RequestFacilitiesList_EX1` remete à função não-EX1 para a lista mundial, de modo confuso.

## 7. Fontes

Tipo: oficial = documentação do fabricante; repositório = GitHub/NuGet; comunidade = fóruns, imprensa ou resumos de busca.

1. SimConnect SDK (MSFS 2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/SimConnect_SDK.htm — 2026-11-16 — oficial
2. Programming SimConnect Clients using Managed Code (MSFS 2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/Programming_SimConnect_Clients_using_Managed_Code.htm — 2026-11-16 — oficial
3. Release Notes do SDK MSFS 2020 (0.24.5 a 0.1.9; trecho inicial em 2026-11-16, restante em 2026-12-07) — https://docs.flightsimulator.com/html/Introduction/Release_Notes.htm — oficial
4. SimConnect_AddToFacilityDefinition (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Facilities/SimConnect_AddToFacilityDefinition.htm — 2026-11-16 — oficial
5. SimConnect_RequestFacilityData (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Facilities/SimConnect_RequestFacilityData.htm — 2026-11-16 — oficial
6. SimConnect_SubscribeToFacilities (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Facilities/SimConnect_SubscribeToFacilities.htm — 2026-11-16 — oficial
7. SimConnect API Reference (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/SimConnect_API_Reference.htm — 2026-12-07 — oficial
8. Aircraft Radio Navigation Variables (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimVars/Aircraft_SimVars/Aircraft_RadioNavigation_Variables.htm — 2026-12-07 — oficial
9. Aircraft Radio Navigation Events (2020) — https://docs.flightsimulator.com/html/Programming_Tools/Event_IDs/Aircraft_Radio_Navigation_Events.htm — 2026-12-07 — oficial
10. SimConnect_SubscribeToSystemEvent (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Events_And_Data/SimConnect_SubscribeToSystemEvent.htm — 2026-12-07 — oficial
11. Simulation Variables (índice, 2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimVars/Simulation_Variables.htm — 2026-12-07 — oficial
12. Aircraft Misc Variables (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimVars/Aircraft_SimVars/Aircraft_Misc_Variables.htm — 2026-12-07 — oficial
13. Services Variables (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimVars/Services_Variables.htm — 2026-12-07 — oficial
14. Miscellaneous Variables (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimVars/Miscellaneous_Variables.htm — 2026-12-07 — oficial
15. GPS Variables (2020) — https://docs.flightsimulator.com/html/Programming_Tools/GPSVars/GPS_Variables.htm — 2026-12-07 — oficial
16. Aircraft Brake Landing Gear Variables (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimVars/Aircraft_SimVars/Aircraft_Brake_Landing_Gear_Variables.htm — 2026-12-07 — oficial
17. Aircraft Engine Variables (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimVars/Aircraft_SimVars/Aircraft_Engine_Variables.htm — 2026-12-07 — oficial
18. Aircraft Control Variables (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimVars/Aircraft_SimVars/Aircraft_Control_Variables.htm — 2026-12-07 — oficial
19. Aircraft Flight Model Variables (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimVars/Aircraft_SimVars/Aircraft_FlightModel_Variables.htm — 2026-12-07 — oficial
20. Aircraft System Variables (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimVars/Aircraft_SimVars/Aircraft_System_Variables.htm — 2026-12-07 — oficial
21. SimConnect_Open (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/General/SimConnect_Open.htm — 2026-12-07 — oficial
22. SIMCONNECT_RECV_OPEN (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Structures_And_Enumerations/SIMCONNECT_RECV_OPEN.htm — 2026-12-07 — oficial
23. SimConnect_RequestFacilitesList (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Facilities/SimConnect_RequestFacilitesList.htm — 2026-12-07 — oficial
24. SimConnect_AddToDataDefinition (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Events_And_Data/SimConnect_AddToDataDefinition.htm — 2026-12-07 — oficial
25. SimConnect_RequestDataOnSimObject (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Events_And_Data/SimConnect_RequestDataOnSimObject.htm — 2026-12-07 — oficial
26. SIMCONNECT_FACILITY_DATA_TYPE (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Structures_And_Enumerations/SIMCONNECT_FACILITY_DATA_TYPE.htm — 2026-12-07 — oficial
27. SIMCONNECT_FACILITY_LIST_TYPE (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Structures_And_Enumerations/SIMCONNECT_FACILITY_LIST_TYPE.htm — 2026-12-07 — oficial
28. SimConnect_RequestFacilityData_EX1 (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Facilities/SimConnect_RequestFacilityData_EX1.htm — 2026-12-07 — oficial
29. SimConnect_SubscribeToFacilities_EX1 (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Facilities/SimConnect_SubscribeToFacilities_EX1.htm — 2026-12-07 — oficial
30. SimConnect_RequestFacilitiesList_EX1 (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Facilities/SimConnect_RequestFacilitiesList_EX1.htm — 2026-12-07 — oficial
31. SIMCONNECT_PERIOD (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Structures_And_Enumerations/SIMCONNECT_PERIOD.htm — 2026-12-07 — oficial
32. Simulation Variable Units (2020) — https://docs.flightsimulator.com/html/Programming_Tools/SimVars/Simulation_Variable_Units.htm — 2026-12-07 — oficial
33. SimConnect_AddToFacilityDefinition (MSFS 2024, versão `index.md`) — https://docs.flightsimulator.com/msfs2024/retail/programming-apis/simconnect/api-reference/facilities/simconnect_addtofacilitydefinition/index.md — 2026-12-07 — oficial (árvore 2024)
34. SimConnect_RequestAllFacilites (MSFS 2024) — https://docs.flightsimulator.com/msfs2024/retail/programming-apis/simconnect/api-reference/facilities/simconnect_requestallfacilities/index.md — 2026-12-07 — oficial (árvore 2024)
35. WASimCommander (mpaperno) — https://github.com/mpaperno/WASimCommander — 2026-12-07 — repositório
36. MobiFlight WASM Module — https://github.com/MobiFlight/MobiFlight-WASM-Module — 2026-12-07 — repositório
37. SimConnect.NET no NuGet — https://www.nuget.org/packages/SimConnect.NET — 2026-12-07 — repositório
38. SimConnect.NET (stopbars) — https://github.com/stopbars/SimConnect.NET — 2026-12-07 — repositório
39. "Ability to turn off in-game ATC by user" — https://forums.flightsimulator.com/t/ability-to-turn-off-in-game-atc-by-user/304407 — 2026-12-07 — comunidade (fórum oficial)
40. Resultados de busca (apenas resumos; páginas citadas não abertas, exceto quando acima): discussões do fórum e do devsupport (L:vars/H-events, plano de voo, DLL 2020/2024, fronteiras, rádios, desempenho), AVSIM, guia SayIntentions, MobiFlight wiki — pesquisas feitas em 2026-11-16 e 2026-12-07 — comunidade
41. "Release Notes — MSFS (2020) SU17 Beta 1.40.1.0" (e 1.40.2.0), fórum oficial — https://forums.flightsimulator.com/t/release-notes-msfs-2020-su17-beta-1-40-1-0-october-26-2026/779573 — conteúdo só via resumo de busca (página 404 na leitura direta em 2026-11-16) — comunidade (fórum oficial)
