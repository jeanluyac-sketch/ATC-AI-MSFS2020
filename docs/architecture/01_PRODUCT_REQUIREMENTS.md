# 01 — Requisitos do produto

**Estado: extraído do master prompt em 2026-12-07; ainda não refinado pela pesquisa da Fase 0.** Os enunciados transcrevem as seções 2 a 18 de `prompts/MASTER_PROMPT_ATC_MSFS2020_REVISADO.md` (e, das seções de processo 19 a 24, só as regras que restringem o produto). Nenhuma decisão técnica foi tomada aqui; em caso de divergência, vale o master prompt.

## Como ler

- **ID:** `PREFIXO-NNN`, conforme o esquema de `docs/REQUIREMENTS_TRACEABILITY.md`. A numeração é sequencial por prefixo e nunca será reutilizada.
- **Requisito:** uma obrigação verificável, no formato "O sistema deve ..." (ou "não deve"). Itens que o master prompt manda investigar ou considerar estão marcados com `[investigar]` e são condicionais: valem na medida em que a pesquisa da Fase 0 confirmar que existem no MSFS 2020 ou são permitidos.
- **Origem:** número da seção do master prompt. As seções 3.5 e 6.3 têm texto quase idêntico; os requisitos foram gerados uma só vez, citando as duas.
- **Critério de aceitação:** condição observável que demonstra o cumprimento. "(limiar a definir na Fase 0)" indica que o valor numérico depende de pesquisa ainda não feita. "Dublê" é uma substituição do simulador ou do provedor usada em teste; "fixture" é um dado sintético de teste.
- Módulos, documentos, frente de pesquisa, fase e tipo de teste de cada ID estão na matriz de `docs/REQUIREMENTS_TRACEABILITY.md`.

## Contagem por prefixo

| Prefixo | Abrange | Requisitos |
|---|---|---|
| `FR` | Requisitos funcionais gerais do produto | 14 |
| `NFR` | Requisitos não funcionais | 42 |
| `SIM` | Integração SimConnect, dados da aeronave, rádios e Facilities | 53 |
| `DATA` | Dados do simulador: extração, banco, rastreabilidade e persistência | 65 |
| `ATC` | Controladores, handoff, fraseologia e motor operacional | 115 |
| `AI` | Agentes ATC/PM, provedores e regras de saída | 82 |
| `TAXI` | Grafo de taxiways, roteamento e monitoramento de táxi | 32 |
| `PM` | Copiloto (Pilot Monitoring) e níveis de autonomia | 31 |
| `AUD` | STT, TTS, PTT/VAD e efeitos de rádio | 47 |
| `TRF` | Tráfego nativo e injeção de tráfego externo | 34 |
| `CHT` | Cartas externas opcionais | 13 |
| `UI` | Interface Windows | 34 |
| `SEC` | Segurança, permissões, credenciais e auditoria | 15 |
| **Total** | | **577** |

## FR — Requisitos funcionais gerais do produto

| ID | Requisito | Origem | Critério de aceitação |
|---|---|---|---|
| FR-001 | O sistema deve funcionar como aplicação independente do Windows, executada simultaneamente e em paralelo ao Microsoft Flight Simulator 2020. | 2, 3, 17 | Com o MSFS 2020 em execução, o aplicativo roda em processo próprio do Windows e o simulador continua operando normalmente. |
| FR-002 | O sistema deve ler continuamente as informações da aeronave do usuário. | 2 | Durante uma sessão conectada, o estado da aeronave usado pelos módulos é atualizado sem nenhuma ação do usuário. |
| FR-003 | O sistema deve identificar o aeroporto e o espaço aéreo representados pelo simulador em que a aeronave está operando. | 2 | Com a aeronave em um aeroporto do banco extraído, o sistema informa esse aeroporto; quando não consegue determinar o espaço aéreo, informa "indeterminado". |
| FR-004 | O sistema deve identificar as frequências de comunicação configuradas nos rádios do avião. | 2 | As frequências exibidas pelo sistema para cada COM coincidem com as do cockpit. |
| FR-005 | O sistema deve identificar qual estação de controle corresponde à frequência selecionada, utilizando os dados do próprio simulador. | 2, 3.3 | Para uma frequência presente no banco extraído, o sistema retorna a estação correspondente com a origem do dado no simulador. |
| FR-006 | O sistema deve simular diferentes controladores de tráfego aéreo. | 2, 4 | Em um voo completo simulado, cada estação de 4.1 responde como entidade distinta, com identificação própria. |
| FR-007 | O sistema deve conduzir o piloto durante todas as fases do voo. | 2 | Em um cenário simulado do estacionamento de origem ao de destino, há controlador responsável definido em cada fase do voo. |
| FR-008 | O sistema deve utilizar como fonte de verdade operacional os dados efetivamente presentes no MSFS 2020 e nos cenários/addons instalados e ativos. | 2, 6 | Toda entidade operacional usada em uma sessão (pista, taxiway, frequência, procedimento) tem origem registrada no conteúdo do simulador. |
| FR-009 | O sistema deve consultar cartas aeronáuticas externas apenas como funcionalidade opcional, sem permitir que elas substituam ou complementem silenciosamente os dados operacionais do simulador. | 2, 6.4 | Com o recurso de cartas usado, o banco operacional permanece idêntico (mesma verificação de integridade) ao de antes do uso. |
| FR-010 | O sistema deve oferecer comunicação por voz usando STT e TTS. | 2, 9, 10 | Uma transmissão falada pelo usuário é transcrita, respondida e a resposta é reproduzida em voz. |
| FR-011 | O sistema deve disponibilizar um copiloto virtual independente. | 2, 7.2 | O PM AI opera com contexto e permissões próprios, distintos dos do ATC AI. |
| FR-012 | O sistema deve, opcionalmente, ler e injetar tráfego aéreo personalizado no simulador. | 2, 12 | Com a função ativada aparecem aeronaves externas no simulador; desativada, nenhum objeto é criado. |
| FR-013 | O sistema deve permitir utilizar modelos de IA por API, modelos locais e, prioritariamente, integrações oficialmente permitidas com serviços de IA que o usuário já assina. | 2, 8 | Cada modalidade suportada pode ser selecionada e atende uma troca ATC de teste. |
| FR-014 | O sistema deve funcionar sem depender obrigatoriamente de assinatura mensal de SayIntentions.ai, BeyondATC ou plataformas equivalentes. | 2 | Um voo completo é executado sem conta ou serviço dessas plataformas. |

## NFR — Requisitos não funcionais

| ID | Requisito | Origem | Critério de aceitação |
|---|---|---|---|
| NFR-001 | O sistema deve ser concebido para uso estritamente pessoal e privado do proprietário, no próprio computador, sem publicação, comercialização, distribuição ou oferta como serviço a terceiros. | 2, 8 | Revisão confirma que nenhum componente pressupõe múltiplos usuários, distribuição ou operação como serviço. |
| NFR-002 | O sistema não deve copiar elementos proprietários de SayIntentions.ai ou BeyondATC, que servem apenas como referência funcional. | 2 | Revisão não encontra textos, vozes, marcas, dados ou código copiados desses produtos. |
| NFR-003 | O sistema deve funcionar como aplicação externa ao processo do simulador (out-of-process), com acesso gerenciado preferencialmente por C#/.NET, se a pesquisa confirmar ser a arquitetura mais adequada [investigar]. | 3.1 | A decisão de arquitetura de processo e linguagem está registrada em ADR, com alternativas comparadas. |
| NFR-004 | O sistema deve priorizar a fidelidade ao conteúdo do simulador sobre a eliminação de uma etapa prévia de preparação (selecionar a instalação, localizar os pacotes, executar a leitura/exportação e gerar o banco). | 3.5, 6.3 | Revisão confirma que nenhum atalho de configuração introduz dados que não venham da instalação do usuário. |
| NFR-005 | O sistema deve combinar máquinas de estados em sua arquitetura operacional. | 13 | As fases do voo e os estados dos controladores estão modelados como máquinas de estados com transições cobertas por testes. |
| NFR-006 | O sistema deve combinar um sistema de eventos em sua arquitetura operacional. | 13 | Os módulos publicam e consomem eventos tipados documentados nos contratos. |
| NFR-007 | O sistema deve combinar regras operacionais explícitas em sua arquitetura operacional. | 13 | Cada regra do motor está catalogada e tem teste unitário próprio. |
| NFR-008 | O sistema deve combinar os dados do simulador em sua arquitetura operacional, como base das decisões. | 13 | Toda decisão operacional registrada referencia os dados do simulador que a fundamentaram. |
| NFR-009 | O sistema deve combinar modelos de linguagem em sua arquitetura operacional, sob a validação do motor determinístico. | 13 | Toda chamada a modelo passa pelo AI Provider Manager e toda saída passa pela validação do motor antes de qualquer efeito. |
| NFR-010 | O sistema deve combinar gerenciamento de sessões em sua arquitetura operacional. | 13 | Cada voo tem uma sessão com início, fim e estado persistido e recuperável. |
| NFR-011 | O sistema deve combinar validação de mensagens em sua arquitetura operacional. | 13 | Mensagens que violam o esquema do contrato são rejeitadas e registradas. |
| NFR-012 | O sistema deve combinar histórico de comunicação em sua arquitetura operacional. | 13 | Toda transmissão do piloto, do ATC e do PM fica registrada com horário, frequência e estação. |
| NFR-013 | O sistema deve adotar arquitetura orientada a eventos (event-driven), se a pesquisa demonstrar sua conveniência [investigar]. | 13 | ADR registra a decisão com as alternativas comparadas. |
| NFR-014 | O sistema deve tratar a perda de conexão com o SimConnect e recuperar-se de forma previsível. | 13 | Ao derrubar a conexão (dublê ou simulador fechado), o sistema indica a perda, suspende transmissões dependentes e reconecta quando o simulador volta. |
| NFR-015 | O sistema deve tratar a perda de conexão com a internet e recuperar-se de forma previsível. | 13 | Com a rede desativada, serviços em nuvem são marcados indisponíveis e o sistema segue em modo local ou de contingência sem travar. |
| NFR-016 | O sistema deve tratar falha no modelo de IA e recuperar-se de forma previsível. | 13 | Com erro ou timeout simulado do provedor, aplica-se fallback ou contingência e nenhuma resposta parcial é transmitida. |
| NFR-017 | O sistema deve tratar falha de STT e recuperar-se de forma previsível. | 13 | Com falha simulada do STT, o usuário é avisado e pode repetir a transmissão; nenhuma transcrição vazia chega aos agentes. |
| NFR-018 | O sistema deve tratar falha de TTS e recuperar-se de forma previsível. | 13 | Com falha simulada do TTS, o texto da transmissão continua exibido e o usuário é avisado. |
| NFR-019 | O sistema deve tratar frequência inválida e recuperar-se de forma previsível. | 13 | Com frequência sintonizada sem estação resolvível, nenhum controlador responde e o estado é indicado ao usuário. |
| NFR-020 | O sistema deve tratar mudança inesperada de aeroporto e recuperar-se de forma previsível. | 13 | Em replay com reposicionamento da aeronave, o contexto do aeroporto é recarregado e o estado ATC é reiniciado de forma consistente. |
| NFR-021 | O sistema deve tratar mudança de aeronave e recuperar-se de forma previsível. | 13 | Ao trocar a aeronave, as capacidades são redescobertas e a sessão é ajustada ou reiniciada conforme regra documentada. |
| NFR-022 | O sistema deve tratar a reinicialização do simulador e recuperar-se de forma previsível. | 13 | Após reinício do simulador, o sistema reconecta e retoma ou encerra a sessão conforme regra documentada. |
| NFR-023 | O sistema deve tratar desvio da rota e recuperar-se de forma previsível. | 13 | Em replay com desvio do plano, é gerado evento de desvio tratado pelo controlador ativo (limiar a definir na Fase 0). |
| NFR-024 | O sistema deve tratar perda de sincronização entre o estado real do jogo e o estado interno e recuperar-se de forma previsível. | 13 | Uma divergência injetada é detectada e o estado interno é ressincronizado a partir do simulador. |
| NFR-025 | O sistema deve tratar dados ausentes ou inconsistentes no cenário e recuperar-se de forma previsível. | 13 | Com aeroporto sintético incompleto, o sistema marca os dados como indisponíveis e não inventa substitutos. |
| NFR-026 | O sistema deve tratar alteração dos pacotes ou addons após a exportação do banco local e recuperar-se de forma previsível. | 13 | Ao alterar um pacote de fixture após a exportação, o banco é marcado desatualizado na próxima verificação. |
| NFR-027 | O sistema deve minimizar o consumo de CPU. | 17 | Em voo de referência, o uso médio de CPU do aplicativo fica abaixo do limite (limiar a definir na Fase 0). |
| NFR-028 | O sistema deve minimizar o consumo de memória. | 17 | Em voo de referência, a memória do aplicativo fica abaixo do limite e sem crescimento contínuo (limiar a definir na Fase 0). |
| NFR-029 | O sistema deve minimizar a latência de SimConnect. | 17 | O tempo entre a mudança de um dado no simulador e sua disponibilidade no estado interno fica abaixo do limite (limiar a definir na Fase 0). |
| NFR-030 | O sistema deve minimizar requisições desnecessárias. | 17 | Em replay de referência, o número de requisições ao simulador e aos provedores não excede o orçamento (limiar a definir na Fase 0). |
| NFR-031 | O sistema deve minimizar o consumo de tokens. | 17 | O consumo medido por troca ATC típica fica dentro do orçamento (limiar a definir na Fase 0). |
| NFR-032 | O sistema deve minimizar a latência de STT. | 17 | O tempo do fim da fala à transcrição fica abaixo do limite (limiar a definir na Fase 0). |
| NFR-033 | O sistema deve minimizar a latência de TTS. | 17 | O tempo do texto pronto ao primeiro áudio fica abaixo do limite (limiar a definir na Fase 0). |
| NFR-034 | O sistema deve minimizar processamento redundante. | 17 | Cálculos como resolução de estação e rota de táxi não são refeitos sem mudança de entrada, conforme instrumentação. |
| NFR-035 | O sistema deve evitar atualizações excessivamente frequentes. | 17 | A frequência de atualização de cada dado e tela não ultrapassa o período configurado (limiar a definir na Fase 0). |
| NFR-036 | O sistema deve separar as tarefas em intervalos adequados, com atualização frequente para dados de posição e sem consulta contínua de dados aeronáuticos estáticos extraídos dos pacotes. | 17 | Em sessão, os dados estáticos não são relidos em laço e a posição é atualizada no período definido. |
| NFR-037 | O sistema deve estabelecer prioridades de processamento. | 17 | Sob carga sintética, as tarefas de alta prioridade (PTT, transmissão) mantêm a latência-alvo enquanto as de baixa prioridade são adiadas. |
| NFR-038 | O sistema deve ter arquitetura eficiente para computadores com recursos limitados, mantendo a possibilidade de utilizar modelos locais quando houver hardware compatível. | 17 | O sistema funciona no perfil de hardware mínimo documentado e permite habilitar modelo local quando o hardware atende aos requisitos (limiar a definir na Fase 0). |
| NFR-039 | O sistema não deve ser monolítico: deve ter arquitetura modular com responsabilidades claramente separadas, tomando como referência a lista de módulos da seção 18. | 18 | Cada módulo está documentado com responsabilidade, entradas, saídas, dependências, interfaces, eventos, dados utilizados e tratamento de falhas. |
| NFR-040 | O sistema deve ter contratos claros de comunicação entre módulos. | 18 | Toda interação entre módulos tem interface, mensagens e erros especificados em documento de contrato. |
| NFR-041 | O sistema não deve ter dependências circulares entre módulos. | 18 | A análise do grafo de dependências dos módulos não acusa ciclos. |
| NFR-042 | O sistema deve ter o MSFS 2020 como simulador-alvo; recursos documentados para o MSFS 2024 não devem ser presumidos compatíveis. | 21 | Toda SimVar, evento ou função usada tem compatibilidade com o MSFS 2020 confirmada e registrada com fonte. |

## SIM — Integração SimConnect, dados da aeronave, rádios e Facilities

| ID | Requisito | Origem | Critério de aceitação |
|---|---|---|---|
| SIM-001 | O sistema deve conectar-se ao simulador prioritariamente por meio do SimConnect SDK, como principal mecanismo de comunicação com o MSFS 2020. | 2, 3.1 | A conexão com o simulador é estabelecida pelo SimConnect; qualquer outro meio está justificado em ADR. |
| SIM-002 | O sistema deve manter uma conexão persistente com o simulador. | 3.1 | Em sessão de referência, a conexão permanece ativa sem quedas atribuíveis ao aplicativo (limiar a definir na Fase 0). |
| SIM-003 | O sistema deve monitorar os dados do simulador em intervalos adequados, sem prejudicar o desempenho do jogo. | 3.1 | A queda de desempenho do simulador com o aplicativo conectado fica abaixo do limite (limiar a definir na Fase 0). |
| SIM-004 | O sistema deve obter a latitude e a longitude da aeronave, quando disponíveis. | 3.2 | O valor lido coincide com o do simulador ou dublê (tolerância a definir na Fase 0); ausente, aparece como indisponível. |
| SIM-005 | O sistema deve obter a altitude indicada e a altitude verdadeira, quando disponíveis. | 3.2 | Os dois valores lidos coincidem com os do simulador ou dublê; ausentes, aparecem como indisponíveis. |
| SIM-006 | O sistema deve obter a altitude acima do solo, quando disponível. | 3.2 | O valor lido coincide com o do simulador ou dublê; ausente, aparece como indisponível. |
| SIM-007 | O sistema deve obter a velocidade indicada (IAS), quando disponível. | 3.2 | O valor lido coincide com o do simulador ou dublê; ausente, aparece como indisponível. |
| SIM-008 | O sistema deve obter a velocidade verdadeira (TAS), quando disponível. | 3.2 | O valor lido coincide com o do simulador ou dublê; ausente, aparece como indisponível. |
| SIM-009 | O sistema deve obter a ground speed, quando disponível. | 3.2 | O valor lido coincide com o do simulador ou dublê; ausente, aparece como indisponível. |
| SIM-010 | O sistema deve obter o heading magnético e o heading verdadeiro, quando disponíveis. | 3.2 | Os dois valores lidos coincidem com os do simulador ou dublê; ausentes, aparecem como indisponíveis. |
| SIM-011 | O sistema deve obter o track, quando disponível. | 3.2 | O valor lido coincide com o do simulador ou dublê; ausente, aparece como indisponível. |
| SIM-012 | O sistema deve obter a razão de subida e descida, quando disponível. | 3.2 | O valor lido coincide com o do simulador ou dublê; ausente, aparece como indisponível. |
| SIM-013 | O sistema deve obter pitch, roll e yaw, quando disponíveis. | 3.2 | Os três valores lidos coincidem com os do simulador ou dublê; ausentes, aparecem como indisponíveis. |
| SIM-014 | O sistema deve obter a posição das superfícies de controle, quando relevante e disponível. | 3.2 | As posições lidas coincidem com as do simulador ou dublê; ausentes, aparecem como indisponíveis. |
| SIM-015 | O sistema deve obter o estado dos motores, quando disponível. | 3.2 | O estado lido de cada motor coincide com o do simulador ou dublê; ausente, aparece como indisponível. |
| SIM-016 | O sistema deve obter o estado dos trens de pouso, quando disponível. | 3.2 | O estado lido coincide com o do simulador ou dublê; ausente, aparece como indisponível. |
| SIM-017 | O sistema deve obter a posição dos flaps, quando disponível. | 3.2 | O valor lido coincide com o do simulador ou dublê; ausente, aparece como indisponível. |
| SIM-018 | O sistema deve obter o peso e os parâmetros relevantes da aeronave, quando disponíveis. | 3.2 | Os valores lidos coincidem com os do simulador ou dublê; ausentes, aparecem como indisponíveis. |
| SIM-019 | O sistema deve obter a identificação da aeronave, quando disponível. | 3.2 | A identificação lida coincide com a da aeronave carregada; ausente, aparece como indisponível. |
| SIM-020 | O sistema deve obter a matrícula e o callsign, conforme disponíveis. | 3.2 | Os valores lidos coincidem com os configurados no simulador; ausentes, aparecem como indisponíveis. |
| SIM-021 | O sistema deve obter o plano de voo ativo, quando disponível. | 3.2 | Os pontos do plano lido coincidem com os do plano carregado no simulador; ausente, aparece como indisponível. |
| SIM-022 | O sistema deve obter o aeroporto de origem e o de destino, quando identificáveis. | 3.2 | Com plano carregado, origem e destino coincidem com os do plano; não identificáveis, aparecem como indisponíveis. |
| SIM-023 | O sistema deve obter a posição da aeronave relativa às pistas, taxiways e demais instalações aeroportuárias, quando disponíveis. | 3.2 | Em aeroporto sintético, a pista ou taxiway mais próxima calculada coincide com a esperada pelo cenário de teste. |
| SIM-024 | O sistema deve obter o estado de solo ou voo, quando disponível. | 3.2 | O estado lido coincide com o do simulador na decolagem e no pouso de teste. |
| SIM-025 | O sistema deve obter o estado dos sistemas de rádio, quando disponível. | 3.2 | O estado lido (ligado, desligado, falha) coincide com o do simulador ou dublê; ausente, aparece como indisponível. |
| SIM-026 | O sistema deve estabelecer um mecanismo de descoberta de capacidades e compatibilidade por aeronave, sem presumir que todas as aeronaves disponibilizam os mesmos dados. | 3.2 | Com dois perfis de aeronave (dublês) que fornecem dados diferentes, o sistema registra conjuntos de capacidades distintos e marca os dados ausentes. |
| SIM-027 | O sistema deve ler os dados dos rádios COM do avião. | 3.3 | Para COM1 e COM2, os dados lidos coincidem com os do cockpit em teste manual. |
| SIM-028 | O sistema deve ler a frequência ativa de cada rádio COM (COM ACTIVE FREQUENCY), quando disponível no MSFS 2020 [investigar]. | 3.3 | Alterar a frequência ativa no cockpit reflete o novo valor no sistema. |
| SIM-029 | O sistema deve ler a frequência em espera de cada rádio COM (COM STANDBY FREQUENCY), quando disponível no MSFS 2020 [investigar]. | 3.3 | Alterar a frequência em espera no cockpit reflete o novo valor no sistema. |
| SIM-030 | O sistema deve ler a identificação da estação da frequência ativa (COM ACTIVE FREQ IDENT), quando disponível no MSFS 2020 [investigar]. | 3.3 | Com frequência de estação conhecida sintonizada, o identificador lido coincide com o do simulador. |
| SIM-031 | O sistema deve ler o tipo da frequência ativa (COM ACTIVE FREQ TYPE), quando disponível no MSFS 2020 [investigar]. | 3.3 | Com frequências de Ground e Tower sintonizadas, os tipos lidos coincidem com os do simulador. |
| SIM-032 | O sistema deve ler a distância à estação da frequência ativa (COM ACTIVE DISTANCE), quando disponível no MSFS 2020 [investigar]. | 3.3 | O valor lido coincide com o do simulador; indisponível, fica marcado como tal. |
| SIM-033 | O sistema deve ler a marcação da estação da frequência ativa (COM ACTIVE BEARING), quando disponível no MSFS 2020 [investigar]. | 3.3 | O valor lido coincide com o do simulador; indisponível, fica marcado como tal. |
| SIM-034 | O sistema deve ler o estado de recepção de cada rádio COM (COM RECEIVE), quando disponível no MSFS 2020 [investigar]. | 3.3 | Ligar e desligar a recepção no painel de áudio reflete o estado no sistema. |
| SIM-035 | O sistema deve ler o estado de transmissão de cada rádio COM (COM TRANSMIT), quando disponível no MSFS 2020 [investigar]. | 3.3 | Trocar o rádio transmissor no painel reflete o estado no sistema. |
| SIM-036 | O sistema deve identificar a seleção de COM1 ou COM2 para transmissão, quando disponível no MSFS 2020 [investigar]. | 3.3 | Ao selecionar COM2 para transmissão no cockpit, o sistema passa a usar COM2 como rádio transmissor. |
| SIM-037 | O sistema deve ler outros SimVars e eventos relacionados aos equipamentos de rádio que forem necessários, quando disponíveis no MSFS 2020 [investigar]. | 3.3 | A tabela de SimVars e eventos de rádio do documento 03 indica, para cada item usado, a versão e a fonte; os itens usados são lidos em teste. |
| SIM-038 | O sistema deve detectar a frequência configurada pelo jogador diretamente no cockpit do avião. | 3.3 | Uma troca de frequência feita no cockpit é detectada em tempo inferior ao limite (limiar a definir na Fase 0). |
| SIM-039 | O sistema deve distinguir os conceitos de frequência ativa, frequência em espera, rádio selecionado para transmissão e rádio efetivamente apto a receber comunicações. | 3.3 | O estado interno representa os quatro conceitos separadamente e um teste com combinações sintéticas resulta no destinatário e no receptor corretos. |
| SIM-040 | O sistema deve consultar os dados aeroportuários disponíveis no próprio simulador por meio das funções de Facilities do SimConnect, quando disponíveis no MSFS 2020 [investigar]. | 3.4 | Uma consulta de aeroporto conhecido retorna os dados presentes no cenário carregado. |
| SIM-041 | O sistema deve consultar aeroportos, na medida em que estejam presentes nos dados carregados pelo MSFS. | 3.4 | A consulta de aeroporto conhecido retorna identificador e posição iguais aos do simulador. |
| SIM-042 | O sistema deve consultar pistas (runways), na medida em que estejam presentes nos dados carregados pelo MSFS. | 3.4 | As pistas retornadas para um aeroporto de teste correspondem às do cenário carregado. |
| SIM-043 | O sistema deve consultar cabeceiras, na medida em que estejam presentes nos dados carregados pelo MSFS. | 3.4 | As cabeceiras retornadas correspondem às do cenário carregado. |
| SIM-044 | O sistema deve consultar frequências, na medida em que estejam presentes nos dados carregados pelo MSFS. | 3.4 | As frequências retornadas para um aeroporto de teste correspondem às exibidas pelo simulador. |
| SIM-045 | O sistema deve consultar pontos de táxi (TAXI_POINT), na medida em que estejam presentes nos dados carregados pelo MSFS [investigar]. | 3.4 | Para aeroporto de teste, a consulta retorna os pontos de táxi do cenário carregado. |
| SIM-046 | O sistema deve consultar caminhos de táxi (TAXI_PATH), na medida em que estejam presentes nos dados carregados pelo MSFS [investigar]. | 3.4 | Para aeroporto de teste, a consulta retorna os caminhos de táxi do cenário carregado. |
| SIM-047 | O sistema deve consultar os nomes das taxiways (TAXI_NAME), na medida em que estejam presentes nos dados carregados pelo MSFS [investigar]. | 3.4 | Os nomes retornados correspondem aos exibidos no cenário carregado. |
| SIM-048 | O sistema deve consultar pontos de espera, na medida em que estejam presentes nos dados carregados pelo MSFS. | 3.4 | Os pontos de espera retornados para aeroporto de teste correspondem aos do cenário. |
| SIM-049 | O sistema deve consultar posições de hold short, na medida em que estejam presentes nos dados carregados pelo MSFS. | 3.4 | As posições de hold short retornadas correspondem às do cenário de teste. |
| SIM-050 | O sistema deve consultar estacionamentos (TAXI_PARKING), na medida em que estejam presentes nos dados carregados pelo MSFS [investigar]. | 3.4 | Os estacionamentos retornados correspondem aos do cenário de teste. |
| SIM-051 | O sistema deve consultar gates, na medida em que estejam presentes nos dados carregados pelo MSFS. | 3.4 | Os gates retornados correspondem aos do cenário de teste. |
| SIM-052 | O sistema deve consultar aproximações e procedimentos que efetivamente existam nos dados do simulador. | 3.4 | Os procedimentos retornados para aeroporto de teste correspondem aos selecionáveis no simulador; nenhum procedimento ausente é listado. |
| SIM-053 | O sistema deve consultar outras informações disponíveis no cenário instalado, quando disponíveis no MSFS 2020 [investigar]. | 3.4 | O documento 03 lista os demais tipos de Facilities consultados, com versão e fonte, e cada um é lido em teste. |

## DATA — Dados do simulador: extração, banco, rastreabilidade e persistência

| ID | Requisito | Origem | Critério de aceitação |
|---|---|---|---|
| DATA-001 | O sistema deve construir uma representação computacional do aeroporto que corresponda ao cenário efetivamente instalado, ativo e carregado no simulador. | 3.4 | Para aeroporto com addon ativo, a representação usa os elementos do addon e não os do cenário padrão. |
| DATA-002 | O sistema não deve usar aeroporto genérico da internet para completar ou corrigir o aeroporto representado no jogo. | 3.4 | Revisão e teste confirmam que nenhum módulo operacional lê dados aeroportuários de fonte que não seja o simulador. |
| DATA-003 | O sistema deve identificar aeroportos modificados por addons, quando possível no MSFS 2020 [investigar]. | 3.4 | Com addon instalado para um aeroporto, o inventário indica o aeroporto como modificado e o pacote responsável. |
| DATA-004 | O sistema deve identificar versões diferentes de cenários, quando possível no MSFS 2020 [investigar]. | 3.4 | Duas versões de um pacote de fixture são distinguidas no inventário. |
| DATA-005 | O sistema deve combinar o SimConnect com outras fontes internas do simulador (SDK, Virtual File System, arquivos e metadados dos pacotes instalados, dados de cenário, mecanismos oficiais de leitura/exportação) quando o SimConnect, isoladamente, não fornecer todos os dados necessários e a alternativa for tecnicamente sustentável [investigar]. | 3.4, 6.1 | ADR registra quais dados vêm de cada fonte interna, e nenhuma fonte externa ao simulador aparece na lista. |
| DATA-006 | O sistema não deve depender de engenharia reversa de arquivos BGL sem que a pesquisa demonstre necessidade, segurança e permissão [investigar]. | 3.4 | ADR sobre leitura de BGL registra alternativas, permissões, limitações e riscos antes de qualquer uso. |
| DATA-007 | O sistema deve dispor de uma ferramenta de preparação, independente ou integrada ao aplicativo, que faça uma varredura dos dados disponíveis no MSFS 2020 e gere um banco de dados local próprio do programa. | 3.5, 6.3 | Executada sobre instalação de teste, a ferramenta produz um banco local consultável. |
| DATA-008 | O sistema deve identificar a instalação do MSFS 2020 e seus diretórios relevantes, respeitando as diferentes modalidades de instalação, na medida em que o simulador permitir [investigar]. | 3.5, 6.3 | Em instalações das modalidades suportadas (ou fixtures equivalentes), os diretórios de pacotes oficiais e da comunidade são localizados. |
| DATA-009 | O sistema deve identificar os pacotes oficiais e de terceiros instalados [investigar]. | 3.5, 6.3 | O inventário de uma instalação de fixture lista todos os pacotes oficiais e de terceiros, separados por tipo. |
| DATA-010 | O sistema deve identificar os cenários ativos e, quando possível, a ordem/prioridade de carregamento [investigar]. | 3.4, 3.5, 6.3 | Para fixture com dois pacotes do mesmo aeroporto, o inventário indica qual está ativo e, se determinável, a ordem. |
| DATA-011 | O sistema deve extrair ou consultar os dados aeroportuários e de navegação disponíveis no simulador [investigar]. | 3.5, 6.3 | A extração de região de teste produz registros de aeroportos e de navegação conferidos por amostragem contra o simulador. |
| DATA-012 | O sistema deve gerar uma base de dados local normalizada. | 3.5, 6.3 | O esquema do banco está documentado e sem duplicação de entidades conforme revisão. |
| DATA-013 | O sistema deve registrar a origem de cada informação: pacote, arquivo, aeroporto, versão, data de extração e demais metadados disponíveis, de modo que cada dado operacional seja rastreável ao conteúdo do simulador. | 3.5, 6.3, 6.5, 15 | Todo registro operacional do banco de teste tem os campos de proveniência preenchidos ou marcados como desconhecidos. |
| DATA-014 | O sistema deve detectar alterações nos pacotes instalados [investigar]. | 3.5, 6.3 | Adicionar, remover ou alterar um pacote de fixture é detectado pela verificação seguinte. |
| DATA-015 | O sistema deve permitir reconstruir ou atualizar o banco após alterações nos pacotes. | 3.5, 6.3 | Após alteração de fixture, a reconstrução ou atualização produz banco igual ao de uma extração completa nova. |
| DATA-016 | O sistema deve identificar conflitos entre o cenário padrão e addons [investigar]. | 3.5, 6.3 | Para fixture com o mesmo aeroporto no padrão e em addon, o conflito aparece no relatório de inventário. |
| DATA-017 | O sistema deve marcar dados indisponíveis, incompletos ou impossíveis de extrair, identificando aeroportos com dados incompletos. | 3.4, 3.5, 6.3, 6.5 | Um aeroporto de fixture incompleto tem os itens faltantes marcados com o estado correto (indisponível, incompleto ou não extraível). |
| DATA-018 | O sistema deve permitir a reexportação e oferecer mecanismo de sincronização quando o usuário instalar, remover ou atualizar um cenário. | 6.3, 6.5 | Após instalar um pacote de fixture, o usuário consegue disparar a reexportação e o banco passa a refletir o pacote. |
| DATA-019 | O sistema deve representar no banco o conteúdo instalado no simulador, e não uma representação idealizada do mundo real. | 3.5, 6.3 | Revisão do processo de extração confirma que nenhum dado entra no banco operacional sem origem no simulador. |
| DATA-020 | O sistema deve garantir que, quando um addon substituir um aeroporto padrão, sejam utilizados os dados do cenário efetivamente ativo no jogo, e não uma versão antiga ou sobreposta. | 3.5, 6.3 | Com addon ativo sobre aeroporto padrão, o banco e a representação usam os elementos do addon. |
| DATA-021 | O sistema deve oferecer procedimento de confirmação ou diagnóstico ao usuário quando não for possível detectar automaticamente qual pacote prevaleceu em um aeroporto, sem escolher silenciosamente uma fonte arbitrária. | 3.5, 6.3 | Em fixture ambígua, o sistema apresenta o diagnóstico e só usa uma fonte após a escolha do usuário. |
| DATA-022 | O sistema deve ter banco de dados operacional 100% derivado do conteúdo efetivamente disponível no MSFS 2020 e nos pacotes/cenários instalados e ativos, priorizando reproduzir fielmente o ambiente simulado e não a realidade aeronáutica atual. | 6 | Todo registro do banco operacional tem proveniência no conteúdo do simulador. |
| DATA-023 | O sistema não deve utilizar bases aeronáuticas do mundo real para preencher lacunas do simulador, corrigir informações do jogo ou substituir dados ausentes. | 6, 21 | Revisão de dependências confirma que nenhum módulo operacional acessa base aeronáutica do mundo real. |
| DATA-024 | O sistema deve fazer com que o motor ATC, o sistema de táxi, o resolvedor de frequências e os demais componentes operacionais usem banco originado do MSFS 2020. | 6.1 | Revisão das interfaces confirma que esses módulos só recebem dados do Simulator Database Manager ou do SimConnect Bridge. |
| DATA-025 | O sistema deve obter e armazenar os aeroportos e instalações presentes no mundo do MSFS, quando disponíveis no MSFS 2020 [investigar]. | 6.1, 15 | O banco de extração de teste contém os aeroportos da região extraída, conferidos por amostragem. |
| DATA-026 | O sistema deve obter os indicadores e identificadores usados pelo simulador, quando disponíveis no MSFS 2020 [investigar]. | 6.1 | Os identificadores no banco coincidem com os exibidos pelo simulador para a amostra. |
| DATA-027 | O sistema deve obter as coordenadas e a elevação existentes nos dados do jogo, quando disponíveis no MSFS 2020 [investigar]. | 6.1 | Coordenadas e elevação no banco coincidem com as do simulador para a amostra (tolerância a definir na Fase 0). |
| DATA-028 | O sistema deve obter as pistas e cabeceiras, quando disponíveis no MSFS 2020 [investigar]. | 6.1 | As pistas e cabeceiras no banco coincidem com as do simulador para a amostra. |
| DATA-029 | O sistema deve obter dimensões e orientações, quando disponíveis no MSFS 2020 [investigar]. | 6.1 | Dimensões e orientações no banco coincidem com as do simulador para a amostra. |
| DATA-030 | O sistema deve obter e armazenar as frequências de comunicação presentes no simulador, quando disponíveis no MSFS 2020 [investigar]. | 6.1, 15 | As frequências no banco coincidem com as do simulador para a amostra; nenhuma frequência sem origem no simulador está presente. |
| DATA-031 | O sistema deve obter e armazenar os auxílios à navegação presentes no simulador, quando disponíveis no MSFS 2020 [investigar]. | 6.1, 15 | Os auxílios no banco coincidem com os do simulador para a amostra. |
| DATA-032 | O sistema deve obter e armazenar pontos de navegação e aerovias, quando representados no MSFS 2020 [investigar]. | 6.1, 15 | Os pontos e aerovias no banco coincidem com os do simulador para a amostra. |
| DATA-033 | O sistema deve obter e armazenar SID, STAR e procedimentos de aproximação, quando presentes nos dados do simulador [investigar]. | 6.1, 15 | Os procedimentos no banco coincidem com os selecionáveis no simulador para a amostra. |
| DATA-034 | O sistema deve obter taxiways, taxi points e taxi paths, quando disponíveis no MSFS 2020 [investigar]. | 6.1 | Os elementos de táxi no banco reproduzem o grafo do cenário de teste. |
| DATA-035 | O sistema deve obter estacionamentos e gates, quando disponíveis no MSFS 2020 [investigar]. | 6.1 | Os estacionamentos e gates no banco coincidem com os do cenário de teste. |
| DATA-036 | O sistema deve obter dados de cenário e demais instalações aeroportuárias, quando disponíveis no MSFS 2020 [investigar]. | 6.1 | O documento 04 lista os demais tipos obtidos, com fonte interna, e cada um é conferido em amostra. |
| DATA-037 | O sistema deve obter outros elementos necessários à simulação ATC que estejam efetivamente contidos no MSFS, quando disponíveis [investigar]. | 6.1 | Cada elemento adicional usado pelo ATC tem fonte interna do simulador documentada. |
| DATA-038 | O sistema deve considerar indisponível no ambiente simulado a informação real (frequência, taxiway, procedimento, auxílio, informação operacional) que não exista no conteúdo instalado no MSFS, sem inventá-la nem preenchê-la por fonte externa. | 6.2 | Em fixture sem determinada frequência, o sistema a reporta como indisponível e nenhum módulo a utiliza. |
| DATA-039 | O sistema não deve buscar automaticamente na internet informação real para completar a base. | 6.2 | Revisão e teste com rede monitorada confirmam que a extração e o motor operacional não fazem acesso de rede para obter dados aeronáuticos. |
| DATA-040 | O sistema deve preservar os dados do simulador na camada operacional quando eles divergirem dos dados aeronáuticos atuais do mundo real. | 6.2 | Em fixture com valor diferente do real, a camada operacional usa o valor do simulador. |
| DATA-041 | O sistema deve separar dados do simulador e dados externos opcionais na arquitetura. | 6.2, 16 | O diagrama de componentes mostra caminhos distintos, sem fluxo do lado externo para o operacional. |
| DATA-042 | O sistema deve separar dados do simulador e dados externos opcionais nos tipos de dados. | 6.2, 16 | Tipos operacionais e externos são distintos e um teste de compilação ou de contrato impede atribuir um ao outro. |
| DATA-043 | O sistema deve separar dados do simulador e dados externos opcionais nas APIs internas. | 6.2, 16 | Nenhuma API operacional aceita ou retorna tipos de dados externos, conforme teste de contrato. |
| DATA-044 | O sistema deve separar dados do simulador e dados externos opcionais na interface do usuário. | 6.2, 16 | Dado externo exibido aparece em área ou estilo próprio, identificado como externo. |
| DATA-045 | O sistema deve manter dados externos opcionais em estruturas de armazenamento separadas e claramente identificadas, sem contaminar a camada operacional. | 15, 6.4, 16 | Dados externos ficam em estrutura separada do banco operacional, e sua remoção não altera o banco operacional. |
| DATA-046 | O sistema deve registrar no banco a versão do simulador usada na extração. | 6.5, 15 | O banco de teste informa a versão do simulador registrada na extração. |
| DATA-047 | O sistema deve registrar no banco a data da última extração. | 6.5, 15 | O banco de teste informa data e hora da última extração. |
| DATA-048 | O sistema deve registrar no banco os pacotes analisados. | 6.5 | A lista de pacotes analisados no banco coincide com o inventário da fixture. |
| DATA-049 | O sistema deve registrar no banco a versão ou os metadados dos pacotes e cenários de origem, quando disponíveis. | 6.5, 15 | Para pacotes de fixture com versão, o banco registra a versão; sem ela, registra "desconhecida". |
| DATA-050 | O sistema deve manter histórico de atualizações do banco. | 6.5 | Após duas extrações, o histórico mostra as duas com data e escopo. |
| DATA-051 | O sistema deve verificar a integridade do banco de dados. | 6.5, 16 | Um banco corrompido de propósito é detectado na verificação e não é usado na operação. |
| DATA-052 | O sistema deve detectar alterações nos cenários e informar quando o banco local pode estar desatualizado em relação à instalação atual do MSFS. | 6.5, 16 | Após alterar pacote de fixture, a interface indica banco possivelmente desatualizado. |
| DATA-053 | O sistema deve ter um banco de dados local. | 15 | O aplicativo opera com banco armazenado na máquina do usuário, sem serviço remoto. |
| DATA-054 | O sistema deve armazenar metadados de cartas externas opcionais somente se o recurso for habilitado, em estrutura separada. | 15 | Com o recurso desabilitado não existem metadados de cartas; habilitado, ficam fora do banco operacional. |
| DATA-055 | O sistema deve armazenar informações de tráfego. | 15 | Os dados de tráfego da sessão ficam persistidos em estrutura identificada pela origem (nativo ou externo). |
| DATA-056 | O sistema deve armazenar as preferências do usuário. | 15 | Preferências alteradas permanecem após reiniciar o aplicativo. |
| DATA-057 | O sistema deve armazenar as configurações de IA. | 15 | Configurações de IA alteradas permanecem após reiniciar o aplicativo, sem expor segredos em texto claro. |
| DATA-058 | O sistema deve armazenar as configurações de áudio. | 15 | Configurações de áudio alteradas permanecem após reiniciar o aplicativo. |
| DATA-059 | O sistema deve armazenar o histórico de voos. | 15 | Voos concluídos aparecem no histórico com data, origem, destino e aeronave. |
| DATA-060 | O sistema deve armazenar as sessões. | 15 | Cada sessão fica registrada com início, fim e voo associado. |
| DATA-061 | O sistema deve armazenar os estados operacionais relevantes. | 15 | O estado operacional salvo permite reconstituir controlador ativo, autorizações e fase do voo da sessão. |
| DATA-062 | O sistema deve armazenar os registros de erros. | 15 | Erros provocados em teste aparecem no registro com horário, módulo e descrição. |
| DATA-063 | O sistema deve separar as informações permanentes dos dados temporários de cada voo. | 15 | Apagar os dados temporários de um voo não altera os dados permanentes. |
| DATA-064 | O sistema deve oferecer mecanismos de atualização, reextração e migração do banco. | 15 | Um banco na versão de esquema anterior é migrado sem perda de dados do usuário. |
| DATA-065 | O sistema não deve armazenar dados licenciados de maneira que viole as condições de seus respectivos provedores. | 15 | Revisão das fontes armazenadas confirma conformidade com os termos de cada provedor registrados na pesquisa. |

## ATC — Controladores, handoff, fraseologia e motor operacional

| ID | Requisito | Origem | Critério de aceitação |
|---|---|---|---|
| ATC-001 | O sistema deve direcionar a comunicação ao controlador da estação identificada para a frequência sintonizada (por exemplo, Ground do aeroporto atual) e passar a conversar com outro controlador quando o piloto trocar para a frequência dele (por exemplo, Tower). | 3.3 | Em cenário que sintoniza Ground e depois Tower, as respostas vêm de Ground e depois de Tower. |
| ATC-002 | O sistema deve, após instrução de contato (por exemplo, com Departure), reconhecer a nova frequência quando o piloto fizer a troca no simulador. | 3.3, 4.2 | Após instrução de contato em cenário, a troca para a frequência indicada faz o novo controlador assumir. |
| ATC-003 | O sistema não deve criar uma frequência arbitrária para satisfazer uma solicitação do jogador. | 3.3 | Ao pedir frequência inexistente nos dados, a resposta não contém frequência fora do banco extraído. |
| ATC-004 | O sistema deve fundamentar nos dados do próprio simulador a associação entre frequência, aeroporto, setor, tipo de serviço e controlador. | 3.3 | Toda associação produzida pelo resolvedor referencia registros do banco extraído. |
| ATC-005 | O sistema não deve considerar que uma frequência, isoladamente, identifica uma estação de forma global e inequívoca, tratando frequências reutilizadas em diferentes localidades. | 3.3 | Com a mesma frequência em dois aeroportos sintéticos, o resolvedor escolhe a estação compatível com a posição da aeronave. |
| ATC-006 | O sistema deve resolver a estação considerando posição geográfica, aeroporto, setor de controle, altitude, alcance de rádio, identidade da estação e informações das instalações do simulador. | 3.3 | Testes unitários que variam cada critério isoladamente alteram o resultado ou a confiança da resolução de forma esperada. |
| ATC-007 | O sistema deve reconhecer a incerteza quando não for possível identificar uma estação com segurança, em vez de inventar um controlador. | 3.3 | Com dados ambíguos ou ausentes, o resolvedor retorna "desconhecido" e nenhum controlador responde como se estivesse identificado. |
| ATC-008 | O sistema deve implementar uma estrutura de controle com diferentes estações e controladores, cada um com responsabilidades próprias, estados definidos e mecanismos de transferência de comunicação (handoff). | 4 | Cada controlador tem responsabilidades, estados e handoffs documentados e testados. |
| ATC-009 | O sistema não deve implementar o ATC como um único agente que apenas troca de personalidade conforme a fase do voo. | 4 | Revisão da arquitetura confirma estado e regras próprios por controlador, independentes do prompt do modelo. |
| ATC-010 | O sistema deve implementar o controlador Clearance Delivery, responsável pelas autorizações de voo IFR, conforme aplicável. | 4.1 | Com plano IFR, a solicitação de autorização é atendida por Clearance Delivery. |
| ATC-011 | O sistema deve fornecer, em Clearance Delivery, autorização de rota. | 4.1 | A autorização emitida contém a rota derivada do plano de voo ativo. |
| ATC-012 | O sistema deve incluir SID na autorização somente se ela estiver presente nos dados relevantes do simulador ou tiver sido selecionada/confirmada por fonte externa opcional nos limites definidos no master prompt. | 4.1 | Em aeroporto sem SID no banco, a autorização não contém SID; com SID no banco, a SID citada existe no banco. |
| ATC-013 | O sistema deve fornecer, em Clearance Delivery, altitude inicial autorizada. | 4.1 | A autorização contém altitude inicial determinada pelo motor. |
| ATC-014 | O sistema deve fornecer, em Clearance Delivery, código transponder. | 4.1 | A autorização contém código transponder válido gerado pelo motor. |
| ATC-015 | O sistema deve fornecer, em Clearance Delivery, frequência de partida. | 4.1 | A frequência de partida informada existe no banco extraído para a localidade; se não existir, não é informada. |
| ATC-016 | O sistema deve fornecer, em Clearance Delivery, instruções complementares. | 4.1 | As instruções complementares emitidas pertencem ao conjunto permitido pelo motor para o estado. |
| ATC-017 | O sistema deve implementar o controlador Ground Control, responsável pelas operações em solo. | 4.1 | Com a aeronave no solo e frequência de Ground sintonizada, Ground responde às solicitações de solo. |
| ATC-018 | O sistema deve tratar, em Ground, o pushback, quando aplicável. | 4.1 | A solicitação de pushback em estacionamento é autorizada ou negada conforme o estado do motor. |
| ATC-019 | O sistema deve tratar, em Ground, o táxi. | 4.1 | A solicitação de táxi recebe autorização com rota do Taxiway Graph Engine. |
| ATC-020 | O sistema deve fornecer, em Ground, instruções de circulação. | 4.1 | Durante o táxi de cenário, Ground emite instruções de circulação coerentes com a rota. |
| ATC-021 | O sistema deve identificar taxiways nas instruções de Ground. | 4.1 | As taxiways citadas existem com o mesmo nome no banco extraído. |
| ATC-022 | O sistema deve emitir, em Ground, instruções de hold short. | 4.1 | A instrução de táxi inclui hold short nas posições de espera existentes no grafo antes de pistas. |
| ATC-023 | O sistema deve tratar, em Ground, a travessia de pistas. | 4.1 | A travessia de pista só ocorre após autorização explícita registrada pelo motor. |
| ATC-024 | O sistema deve direcionar, em Ground, a aeronave para pontos de espera. | 4.1 | A rota de saída termina em ponto de espera existente da pista em uso. |
| ATC-025 | O sistema deve direcionar, em Ground, a aeronave para o estacionamento. | 4.1 | A rota de chegada termina em estacionamento existente no banco. |
| ATC-026 | O sistema deve implementar o controlador Tower Control, responsável pelas operações na pista. | 4.1 | Com frequência de Tower sintonizada no ponto de espera, Tower responde às solicitações de pista. |
| ATC-027 | O sistema deve emitir, em Tower, autorização para alinhamento. | 4.1 | A autorização de alinhamento só é emitida com a aeronave no ponto de espera e pista livre segundo o motor. |
| ATC-028 | O sistema deve emitir, em Tower, autorização de decolagem. | 4.1 | A autorização de decolagem só é emitida quando o motor valida pista e tráfego. |
| ATC-029 | O sistema deve exercer, em Tower, controle de tráfego no circuito. | 4.1 | Em cenário de circuito, Tower emite instruções de perna e sequência coerentes com a posição. |
| ATC-030 | O sistema deve exercer, em Tower, separação de aeronaves. | 4.1 | Em cenário com tráfego conflitante na pista, Tower não autoriza operação simultânea. |
| ATC-031 | O sistema deve emitir, em Tower, autorização de pouso. | 4.1 | A autorização de pouso só é emitida com pista livre segundo o motor. |
| ATC-032 | O sistema deve tratar, em Tower, arremetida. | 4.1 | Uma arremetida em cenário gera instrução de Tower e transição de estado documentada. |
| ATC-033 | O sistema deve fazer Tower coordenar com Departure e Ground. | 4.1 | Após decolagem e após pouso, Tower transfere a aeronave para Departure e para Ground, respectivamente. |
| ATC-034 | O sistema deve implementar o controlador Departure Control, responsável pela saída da área terminal. | 4.1 | Após handoff de Tower, Departure responde às transmissões na subida. |
| ATC-035 | O sistema deve fornecer, em Departure, instruções de decolagem e subida. | 4.1 | Departure emite instruções de subida coerentes com a autorização vigente. |
| ATC-036 | O sistema deve fornecer, em Departure, vetoração. | 4.1 | Os vetores emitidos pertencem ao conjunto permitido pelo motor. |
| ATC-037 | O sistema deve conduzir, em Departure, a transição para a altitude autorizada. | 4.1 | Departure autoriza a altitude da autorização e acompanha seu cumprimento. |
| ATC-038 | O sistema deve tratar SID em Departure somente quando houver dados correspondentes disponíveis e aplicáveis. | 4.1 | Sem SID no banco, Departure não cita SID. |
| ATC-039 | O sistema deve fazer Departure transferir a aeronave ao controle de área. | 4.1 | Ao sair da área terminal em cenário, Departure instrui contato com Center. |
| ATC-040 | O sistema deve implementar o controlador Center / Area Control, responsável pelo voo em rota. | 4.1 | Em rota, após handoff de Departure, Center responde às transmissões. |
| ATC-041 | O sistema deve exercer, em Center, controle de cruzeiro. | 4.1 | Em cruzeiro de cenário, Center mantém a aeronave sob controle com instruções válidas. |
| ATC-042 | O sistema deve fazer, em Center, gerenciamento de setores. | 4.1 | A divisão de setores usada está documentada com sua fonte e o setor ativo é determinado em teste. |
| ATC-043 | O sistema deve fornecer, em Center, instruções de altitude. | 4.1 | As altitudes instruídas pertencem ao conjunto permitido pelo motor. |
| ATC-044 | O sistema deve tratar, em Center, mudanças de nível. | 4.1 | Um pedido de mudança de nível é autorizado ou negado conforme regras do motor. |
| ATC-045 | O sistema deve fornecer, em Center, vetoração. | 4.1 | Os vetores emitidos em rota pertencem ao conjunto permitido pelo motor. |
| ATC-046 | O sistema deve exercer, em Center, separação de tráfego. | 4.1 | Em cenário com tráfego em rota conflitante, Center emite instrução que restabelece a separação (limiar a definir na Fase 0). |
| ATC-047 | O sistema deve fazer transferências entre setores e centros. | 4.1 | Ao cruzar o limite de setor em cenário, ocorre handoff para o setor seguinte. |
| ATC-048 | O sistema deve fazer Center comunicar-se com outros controladores. | 4.1 | As coordenações entre Center e outras estações aparecem como eventos internos registrados. |
| ATC-049 | O sistema deve implementar o controlador Approach Control, responsável pela chegada e aproximação. | 4.1 | Na chegada, após handoff de Center, Approach responde às transmissões. |
| ATC-050 | O sistema deve fornecer, em Approach, descidas. | 4.1 | As descidas instruídas pertencem ao conjunto permitido pelo motor. |
| ATC-051 | O sistema deve tratar STAR em Approach somente quando houver dados correspondentes disponíveis e aplicáveis. | 4.1 | Sem STAR no banco, Approach não cita STAR. |
| ATC-052 | O sistema deve fornecer, em Approach, vetoração radar. | 4.1 | Em cenário de chegada, os vetores conduzem à interceptação do procedimento. |
| ATC-053 | O sistema deve tratar, em Approach, a interceptação de procedimentos. | 4.1 | Approach autoriza a interceptação apenas de procedimento existente no banco. |
| ATC-054 | O sistema deve autorizar aproximações ILS, RNAV, VOR e outras compatíveis com os dados e equipamentos disponíveis no simulador. | 4.1 | Só são autorizadas aproximações presentes no banco e compatíveis com as capacidades descobertas da aeronave. |
| ATC-055 | O sistema deve fazer, em Approach, sequenciamento de tráfego. | 4.1 | Em cenário com tráfego na chegada, Approach define ordem e instruções coerentes. |
| ATC-056 | O sistema deve fornecer, em Approach, instruções de velocidade. | 4.1 | As velocidades instruídas pertencem ao conjunto permitido pelo motor. |
| ATC-057 | O sistema deve fazer Approach transferir a aeronave para Tower. | 4.1 | Na aproximação final de cenário, Approach instrui contato com Tower. |
| ATC-058 | O sistema deve separar Arrival / Terminal Control de Approach, se a pesquisa indicar conveniência considerando as diferenças entre regiões e estruturas de espaço aéreo [investigar]. | 4.1 | ADR registra a decisão com as alternativas; se adotado, Arrival tem responsabilidades e handoffs testados. |
| ATC-059 | O sistema deve transferir a comunicação para Ground após a aeronave sair da pista. | 4.1 | Em cenário de pouso, depois da saída da pista Tower instrui contato com Ground. |
| ATC-060 | O sistema deve conduzir o jogador, após o pouso, até seu estacionamento final. | 4.1 | Em cenário de chegada, Ground emite rota do ponto de saída até um estacionamento existente. |
| ATC-061 | O sistema deve incluir outras estações relevantes identificadas pela pesquisa, se ela propuser uma estrutura mais realista [investigar]. | 4.1 | O documento 05 lista as estações adicionais com justificativa e cada uma tem responsabilidades definidas. |
| ATC-062 | O sistema deve implementar uma máquina de estados que determine qual controlador é responsável pela aeronave em cada momento. | 4.2 | Para cada estado da máquina, há exatamente um controlador responsável, verificado por teste. |
| ATC-063 | O sistema deve considerar a posição na decisão do controlador responsável. | 4.2 | Variar apenas a posição em teste altera o controlador responsável conforme a regra documentada. |
| ATC-064 | O sistema deve considerar a altitude na decisão do controlador responsável. | 4.2 | Variar apenas a altitude em teste altera o controlador responsável conforme a regra documentada. |
| ATC-065 | O sistema deve considerar a fase do voo na decisão do controlador responsável. | 4.2 | Variar apenas a fase em teste altera o controlador responsável conforme a regra documentada. |
| ATC-066 | O sistema deve considerar o aeroporto na decisão do controlador responsável. | 4.2 | Variar apenas o aeroporto em teste altera o controlador responsável conforme a regra documentada. |
| ATC-067 | O sistema deve considerar o plano de voo na decisão do controlador responsável. | 4.2 | Variar apenas o plano em teste altera o controlador responsável conforme a regra documentada. |
| ATC-068 | O sistema deve considerar o espaço aéreo representado nos dados disponíveis do simulador na decisão do controlador responsável. | 4.2 | Com dados de espaço aéreo de fixture, a decisão muda ao cruzar o limite; sem dados, aplica-se a regra substituta documentada. |
| ATC-069 | O sistema deve considerar a frequência selecionada na decisão do controlador responsável. | 4.2 | Com frequência de outra estação sintonizada, o controlador responsável não fala nessa frequência. |
| ATC-070 | O sistema deve considerar as instruções de transferência na decisão do controlador responsável. | 4.2 | Após instrução de transferência, o controlador seguinte é o esperado pela máquina. |
| ATC-071 | O sistema deve considerar as respostas do piloto na decisão do controlador responsável. | 4.2 | Sem cotejamento do piloto, a transferência não é dada como concluída. |
| ATC-072 | O sistema deve conduzir a sequência de referência: Ground no solo, Tower após a troca de frequência no ponto de espera (alinhamento e decolagem), Departure após o handoff, Center na saída da área terminal (com possíveis setores sucessivos), Approach na chegada, Tower na final e Ground após a liberação da pista. | 4.2 | Um cenário simulado de voo completo percorre essa sequência sem estação fora de ordem. |
| ATC-073 | O sistema não deve trocar arbitrariamente de estação. | 4.2 | Em replays, toda troca de controlador corresponde a handoff, frequência sintonizada ou regra documentada. |
| ATC-074 | O sistema deve fazer o controlador em uso respeitar a lógica de comunicação aeronáutica. | 4.2 | Revisão de cenários por lista de verificação de fraseologia não aponta violação de ordem de contato, chamada inicial ou cotejamento. |
| ATC-075 | O sistema deve acompanhar a frequência configurada no avião e respeitar as instruções de handoff. | 4.2 | Após handoff, transmissões na frequência antiga não são respondidas pelo novo controlador e a frequência nova é a única que o atende. |
| ATC-076 | O sistema não deve, se o piloto não realizar a troca de frequência, ignorar isso e continuar simulando outra estação. | 4.2 | Em cenário sem a troca, o controlador anterior mantém a responsabilidade e reage conforme regra documentada. |
| ATC-077 | O sistema deve basear a comunicação em fraseologia realista. | 4.3 | Transmissões de referência são aprovadas em revisão contra o catálogo de fraseologia do documento 05. |
| ATC-078 | O sistema deve seguir a documentação ICAO aplicável (incluindo Doc 4444 e Anexo 10) [investigar]. | 4.3 | Cada gabarito de fraseologia em inglês ICAO cita a referência da fonte. |
| ATC-079 | O sistema deve seguir a documentação FAA aplicável, especialmente a JO 7110.65 [investigar]. | 4.3 | Cada gabarito de variante FAA cita a referência da fonte. |
| ATC-080 | O sistema deve seguir a documentação operacional brasileira do DECEA [investigar]. | 4.3 | Cada gabarito em português brasileiro cita a referência DECEA. |
| ATC-081 | O sistema deve considerar as publicações AIP aplicáveis, sem usá-las como fonte de dados operacionais [investigar]. | 4.3 | O documento 05 indica o que é usado das AIP (regras de fraseologia) e confirma que nenhum dado operacional delas entra no banco. |
| ATC-082 | O sistema deve permitir selecionar a variante de fraseologia conforme a localidade e as regras operacionais. | 4.3 | Alterar a seleção muda os gabaritos usados nas transmissões seguintes. |
| ATC-083 | O sistema deve permitir selecionar inglês aeronáutico. | 4.3 | Com inglês selecionado, as transmissões seguem os gabaritos em inglês. |
| ATC-084 | O sistema deve permitir selecionar português aeronáutico brasileiro. | 4.3 | Com português selecionado, as transmissões seguem os gabaritos DECEA. |
| ATC-085 | O sistema deve permitir outros idiomas ou variantes regionais, quando viáveis [investigar]. | 4.3 | O documento 05 lista as variantes adicionais avaliadas e as adotadas têm gabaritos com fonte. |
| ATC-086 | O sistema deve respeitar a ordem de informações das transmissões. | 4.3 | Transmissões geradas seguem a ordem dos elementos definida no gabarito correspondente. |
| ATC-087 | O sistema deve exigir e tratar os readbacks adequados. | 4.3 | Itens que exigem cotejamento, segundo o catálogo, não são dados como recebidos sem readback. |
| ATC-088 | O sistema deve usar a terminologia adequada. | 4.3 | Termos das transmissões geradas pertencem ao vocabulário da variante selecionada. |
| ATC-089 | O sistema deve compreender solicitações de autorização. | 4.3 | Transcrições de referência de pedido de autorização são classificadas corretamente (limiar a definir na Fase 0). |
| ATC-090 | O sistema deve compreender solicitações de táxi. | 4.3 | Transcrições de referência de pedido de táxi são classificadas corretamente (limiar a definir na Fase 0). |
| ATC-091 | O sistema deve compreender solicitações de decolagem. | 4.3 | Transcrições de referência de pedido de decolagem são classificadas corretamente (limiar a definir na Fase 0). |
| ATC-092 | O sistema deve compreender reportes de posição. | 4.3 | Transcrições de referência de reporte de posição são classificadas corretamente (limiar a definir na Fase 0). |
| ATC-093 | O sistema deve compreender confirmações de altitude. | 4.3 | Transcrições de referência de confirmação de altitude são classificadas e o valor é extraído corretamente (limiar a definir na Fase 0). |
| ATC-094 | O sistema deve compreender solicitações de descida. | 4.3 | Transcrições de referência de pedido de descida são classificadas corretamente (limiar a definir na Fase 0). |
| ATC-095 | O sistema deve compreender readbacks. | 4.3 | Readbacks de referência são comparados item a item com a instrução emitida. |
| ATC-096 | O sistema deve compreender solicitações de vetoração. | 4.3 | Transcrições de referência de pedido de vetoração são classificadas corretamente (limiar a definir na Fase 0). |
| ATC-097 | O sistema deve compreender solicitações de aproximação. | 4.3 | Transcrições de referência de pedido de aproximação são classificadas corretamente (limiar a definir na Fase 0). |
| ATC-098 | O sistema deve compreender comunicação de emergência. | 4.3 | Transcrições de referência de emergência (MAYDAY, PAN PAN) são classificadas como emergência em todos os casos de teste. |
| ATC-099 | O sistema deve compreender solicitação de repetição. | 4.3 | Ao pedido de repetição, o controlador repete a última transmissão sem alterar o estado. |
| ATC-100 | O sistema deve corrigir readback incorreto. | 4.3 | Readback com item divergente gera correção do item específico e a autorização não é dada como cotejada. |
| ATC-101 | O sistema deve ter um motor de regras que forneça à IA as informações e as ações permitidas. | 7.1 | Cada chamada ao ATC AI recebe a lista de ações permitidas gerada pelo motor para o estado atual. |
| ATC-102 | O sistema deve fazer o ATC receber a comunicação enviada pelo PM e responder normalmente, como a qualquer transmissão na frequência. | 7.2 | Uma solicitação enviada pelo PM em cenário recebe a mesma resposta que receberia do piloto. |
| ATC-103 | O sistema deve conter um motor operacional determinístico, e não uma IA que simplesmente imagine o que deve acontecer. | 13 | Com as mesmas entradas, o motor produz as mesmas decisões em execuções repetidas. |
| ATC-104 | O sistema deve fazer o motor validar os eventos e as decisões operacionais, cabendo à IA interpretar o contexto. | 13, 7.1 | Uma decisão proposta pela IA fora das regras é rejeitada pelo motor em teste. |
| ATC-105 | O sistema deve validar se o avião está no solo. | 13 | O motor responde corretamente para estados de solo e voo sintéticos. |
| ATC-106 | O sistema deve validar se o avião está em uma taxiway presente no cenário. | 13 | Para posições sintéticas dentro e fora das taxiways do grafo, o motor responde corretamente. |
| ATC-107 | O sistema deve validar se o avião está na cabeceira. | 13 | Para posições sintéticas na cabeceira e fora dela, o motor responde corretamente. |
| ATC-108 | O sistema deve validar se o avião está autorizado a cruzar a pista. | 13 | Cruzamento sem autorização registrada é sinalizado pelo motor. |
| ATC-109 | O sistema deve validar se o avião está autorizado a decolar. | 13 | Decolagem sem autorização registrada é sinalizada pelo motor. |
| ATC-110 | O sistema deve validar se o avião está em aproximação. | 13 | Para trajetórias sintéticas, o motor identifica corretamente a condição de aproximação. |
| ATC-111 | O sistema deve validar se o avião está dentro de um setor representado nos dados disponíveis. | 13 | Para posições sintéticas, o motor responde corretamente quanto ao setor de fixture. |
| ATC-112 | O sistema deve validar se o avião está na altitude autorizada. | 13 | Desvio sintético além da tolerância gera sinalização (limiar a definir na Fase 0). |
| ATC-113 | O sistema deve validar se o avião está na frequência correta. | 13 | Frequência sintonizada diferente da esperada gera sinalização. |
| ATC-114 | O sistema deve validar se existe tráfego conflitante. | 13 | Cenário sintético com conflito é detectado pelo motor (limiar a definir na Fase 0). |
| ATC-115 | O sistema deve validar se existe restrição operacional. | 13 | Uma restrição presente no estado bloqueia a ação correspondente em teste. |

## AI — Agentes ATC/PM, provedores e regras de saída

| ID | Requisito | Origem | Critério de aceitação |
|---|---|---|---|
| AI-001 | A IA deve saber quando uma resposta é operacionalmente permitida e quando precisa solicitar esclarecimento. | 4.3 | Transmissões ambíguas de referência geram pedido de esclarecimento, e não autorização. |
| AI-002 | A IA não deve inventar autorização aeronáutica, frequência, altitude, rota, pista ou procedimento que não esteja fundamentado nos dados do simulador, no estado atual da operação e nas regras determinísticas do aplicativo. | 4.3 | Em testes adversariais, toda entidade transmitida pertence ao conjunto permitido pelo motor; violações bloqueiam a transmissão. |
| AI-003 | O sistema deve ter dois agentes principais: ATC AI e PM AI (Pilot Monitoring). | 7 | A arquitetura de agentes documenta e implementa os dois agentes como componentes distintos. |
| AI-004 | O sistema deve permitir que os dois agentes usem o mesmo modelo de linguagem ou modelos diferentes. | 7 | As duas configurações funcionam em teste de integração com dublê de provedor. |
| AI-005 | O sistema deve fazer os agentes operarem com funções, permissões, contextos e responsabilidades independentes. | 7 | Os contextos e permissões dos dois agentes são definidos separadamente e um não acessa as permissões do outro. |
| AI-006 | O sistema deve tornar o ATC AI responsável exclusivamente pelas atividades de controle de tráfego aéreo. | 7.1 | Pedidos ao ATC AI fora de controle de tráfego não produzem ação nem transmissão fora do escopo. |
| AI-007 | O sistema deve dar ao ATC AI acesso ao estado do voo, aos dados aeroportuários extraídos do simulador, às frequências, aos procedimentos disponíveis no cenário, ao estado operacional dos controladores e às informações de tráfego. | 7.1 | O contexto montado para o ATC AI em teste contém cada um desses grupos de dados. |
| AI-008 | O sistema deve condicionar as respostas do ATC AI ao controlador que está ativo. | 7.1 | Uma mesma transmissão recebe respostas compatíveis com o controlador ativo em cada caso de teste. |
| AI-009 | O sistema não deve permitir que Ground realize atribuições de Approach. | 7.1 | Pedido de vetoração para aproximação feito a Ground não gera instrução de Approach. |
| AI-010 | O sistema não deve permitir que Center autorize uma operação de táxi. | 7.1 | Pedido de táxi feito a Center não gera autorização de táxi. |
| AI-011 | O sistema não deve permitir que Tower assuma indevidamente responsabilidades de Clearance. | 7.1 | Pedido de autorização IFR feito a Tower não gera autorização de rota quando Clearance existe. |
| AI-012 | O sistema deve fornecer ao modelo um contexto operacional atualizado. | 7.1 | O contexto enviado reflete o estado mais recente do voo no momento da chamada. |
| AI-013 | A IA não deve ser responsável por inventar ou calcular livremente os dados críticos. | 7.1 | Valores críticos nas respostas (frequências, altitudes, rumos, pistas, códigos) vêm do motor e são conferidos por teste. |
| AI-014 | O sistema deve atribuir à IA a interpretação da comunicação e a formulação da resposta em fraseologia apropriada. | 7.1 | Em teste, a IA recebe transcrição e ações permitidas e devolve intenção interpretada e texto de transmissão. |
| AI-015 | O sistema deve ter um mecanismo pelo qual ATC e PM compartilhem informações pertinentes ao mesmo voo. | 7.3 | Uma autorização emitida pelo ATC fica visível ao PM no estado compartilhado. |
| AI-016 | O sistema deve fazer ATC e PM conhecerem posição, fase do voo, plano de voo, frequência, controlador ativo, autorizações, altitudes, restrições, procedimentos disponíveis no cenário e histórico recente de comunicações. | 7.3 | O esquema do estado compartilhado contém os dez grupos e o teste de contrato confere cada um. |
| AI-017 | O sistema deve fazer cada agente conservar seu papel e suas permissões ao compartilhar informações. | 7.3 | O PM não consegue emitir ação reservada ao ATC, nem o ATC ação reservada ao PM, em teste. |
| AI-018 | O sistema não deve fazer os dois modelos conversarem desnecessariamente entre si, consumindo tokens. | 7.3 | Em cenário de referência, não há chamada de modelo cujo único propósito seja trocar mensagens com o outro agente. |
| AI-019 | O sistema deve usar um estado centralizado e compartilhado do voo, com eventos e mensagens bem definidos. | 7.3 | Os eventos e mensagens entre agentes e estado estão especificados em contrato e validados por teste. |
| AI-020 | O sistema deve permitir que ambos os agentes usem o mesmo modelo sem misturar suas instruções e personalidades. | 7.3 | Com o mesmo modelo, as chamadas de cada agente têm instruções separadas e não compartilham sessão. |
| AI-021 | O sistema deve aproveitar, preferencialmente, os serviços de IA que o usuário já possui. | 8 | A ordem padrão de seleção de provedores coloca primeiro as assinaturas oficialmente permitidas. |
| AI-022 | O sistema deve usar a assinatura Claude Pro existente, sem chave de API separada, desde que exista forma tecnicamente funcional e permitida para uso pessoal neste aplicativo local [investigar]. | 2, 8, 8.1 | O relatório R05 conclui, com citação oficial, se o uso é permitido; se for, a integração funciona em teste. |
| AI-023 | O sistema deve dar preferência ao Claude Code/Claude Pro se o uso for permitido e tecnicamente adequado; se não for permitido, não deve contornar a restrição e deve adotar a alternativa mais próxima, com o motivo explicado. | 8.1 | ADR registra a decisão, a fonte oficial e a alternativa adotada quando aplicável. |
| AI-024 | O sistema deve invocar o Claude Code como processo externo a partir do aplicativo Windows, quando oficialmente suportado e permitido [investigar]. | 8.1 | Se permitido, uma chamada não interativa retorna resposta processável pelo aplicativo. |
| AI-025 | O sistema deve enviar uma mensagem, receber uma resposta estruturada e manter o contexto de uma sessão, inclusive sessão persistente, quando o provedor suportar oficialmente [investigar]. | 8.1 | Com provedor que suporte, duas chamadas na mesma sessão preservam o contexto e a resposta valida contra o esquema. |
| AI-026 | O sistema deve separar as sessões do ATC AI e do PM AI no provedor por assinatura, quando viável [investigar]. | 8.1 | Com o provedor configurado, as sessões dos dois agentes têm identificadores distintos. |
| AI-027 | O sistema deve controlar limites de uso, rate limits, consumo e interrupções do provedor por assinatura [investigar]. | 8.1 | Com dublê retornando limite atingido, o sistema registra o evento e aplica a política configurada. |
| AI-028 | O sistema deve tratar o caso de a assinatura atingir seus limites de uso [investigar]. | 8.1 | Com limite esgotado simulado, o sistema avisa o usuário e passa ao fallback configurado. |
| AI-029 | O sistema deve suportar ChatGPT Plus/Pro e ferramentas oficiais relacionadas, quando houver forma oficial de integração local [investigar]. | 8.2 | O relatório R05 registra o veredicto com fonte; se positivo, a integração funciona em teste. |
| AI-030 | O sistema deve suportar Gemini e ferramentas oficiais relacionadas, quando houver forma oficial de integração local [investigar]. | 8.2 | O relatório R05 registra o veredicto com fonte; se positivo, a integração funciona em teste. |
| AI-031 | O sistema deve suportar outros provedores que disponibilizem assinaturas com formas oficiais de integração local [investigar]. | 8.2 | O relatório R05 lista os provedores avaliados com veredicto e fonte. |
| AI-032 | O sistema não deve presumir que uma assinatura de chatbot permita acesso programático ilimitado ou o uso como backend de outro software. | 8.2 | Cada adaptador por assinatura registra limites e permissões documentados oficialmente, revisados contra a fonte. |
| AI-033 | O sistema deve aceitar chaves de API dos provedores como alternativa, não como requisito obrigatório se existir solução por assinatura permitida. | 8.3 | O sistema funciona com uma chave de API configurada e também sem nenhuma, quando houver outra modalidade ativa. |
| AI-034 | O sistema deve suportar a Anthropic API [investigar]. | 8.3 | Com chave de teste, uma troca ATC é atendida pela Anthropic API. |
| AI-035 | O sistema deve suportar a OpenAI API [investigar]. | 8.3 | Com chave de teste, uma troca ATC é atendida pela OpenAI API. |
| AI-036 | O sistema deve suportar a Google Gemini API [investigar]. | 8.3 | Com chave de teste, uma troca ATC é atendida pela Gemini API. |
| AI-037 | O sistema deve suportar a DeepSeek API [investigar]. | 8.3 | Com chave de teste, uma troca ATC é atendida pela DeepSeek API. |
| AI-038 | O sistema deve suportar outros provedores de API relevantes [investigar]. | 8.3 | O relatório R05 lista os provedores adicionais avaliados; os adotados passam em teste de integração. |
| AI-039 | O sistema deve ter uma camada de abstração de provedores de IA (AI Provider Manager). | 8.3 | Todas as chamadas a modelos passam pela camada, conforme revisão de dependências. |
| AI-040 | O sistema deve permitir selecionar o provedor e o modelo sem modificar a lógica operacional do ATC ou do PM. | 8.3 | Trocar o provedor em configuração não exige alteração nos módulos ATC Engine, ATC Agent ou PM Agent. |
| AI-041 | O sistema deve permitir ao usuário configurar o provedor. | 8.3 | O provedor escolhido nas configurações é o usado na chamada seguinte. |
| AI-042 | O sistema deve permitir ao usuário configurar o modelo. | 8.3 | O modelo escolhido é o informado na chamada seguinte. |
| AI-043 | O sistema deve permitir ao usuário configurar a API key. | 8.3 | A chave configurada é usada na autenticação e não aparece em logs nem na interface em texto claro. |
| AI-044 | O sistema deve permitir ao usuário configurar a temperatura. | 8.3 | A temperatura configurada é a enviada ao provedor. |
| AI-045 | O sistema deve permitir ao usuário configurar limites de resposta. | 8.3 | O limite configurado é enviado ao provedor e respeitado na resposta. |
| AI-046 | O sistema deve permitir ao usuário configurar parâmetros de inferência. | 8.3 | Os parâmetros configurados são enviados ao provedor quando suportados; os não suportados são sinalizados. |
| AI-047 | O sistema deve permitir ao usuário configurar o timeout. | 8.3 | Com dublê lento, a chamada é interrompida no tempo configurado. |
| AI-048 | O sistema deve permitir ao usuário configurar tentativas automáticas. | 8.3 | Com dublê falhando, ocorrem exatamente as tentativas configuradas. |
| AI-049 | O sistema deve permitir ao usuário configurar o contexto. | 8.3 | O parâmetro de contexto configurado altera o contexto enviado conforme documentado no documento 09. |
| AI-050 | O sistema deve permitir ao usuário configurar limites de custo. | 8.3 | Ao atingir o limite configurado em teste, novas chamadas pagas são bloqueadas e o usuário é avisado. |
| AI-051 | O sistema deve permitir usar um modelo barato para tarefas simples (conversas de rotina, interpretação de comandos) e outro mais avançado para tarefas complexas (situações operacionais mais elaboradas). | 8.3 | Com dois modelos configurados, tarefas de cada classe são roteadas ao modelo correspondente. |
| AI-052 | O sistema deve usar modelos diferentes para ATC e PM, se a pesquisa indicar necessidade [investigar]. | 8.3 | O relatório R05 registra a conclusão; a configuração por agente funciona em teste. |
| AI-053 | O sistema deve suportar Ollama como servidor de modelo local [investigar]. | 8.4 | Com servidor local de teste, uma troca ATC é atendida. |
| AI-054 | O sistema deve suportar LM Studio como servidor de modelo local [investigar]. | 8.4 | Com servidor local de teste, uma troca ATC é atendida. |
| AI-055 | O sistema deve suportar llama.cpp como servidor de modelo local [investigar]. | 8.4 | Com servidor local de teste, uma troca ATC é atendida. |
| AI-056 | O sistema deve suportar outros servidores de inferência local [investigar]. | 8.4 | O relatório R05 lista os servidores avaliados; os adotados passam em teste de integração. |
| AI-057 | O sistema deve permitir ao usuário conectar um modelo local, caso tenha hardware compatível. | 8.4 | O usuário configura o endereço do servidor local nas configurações e o sistema o utiliza. |
| AI-058 | O sistema deve permitir alternar, nas configurações do programa, entre assinatura oficial (quando permitida), API e modelo local. | 8.5 | As três modalidades são selecionáveis nas configurações e a troca vale sem reiniciar o voo. |
| AI-059 | O sistema não deve fazer a lógica de voo, o banco de dados, o estado do ATC e o PM dependerem de um provedor específico. | 8.5 | Revisão de dependências confirma que esses módulos só dependem da interface do AI Provider Manager. |
| AI-060 | O sistema deve ter fallback automático entre provedores. | 8.5 | Com o provedor primário falhando, a chamada é atendida pelo seguinte da lista configurada. |
| AI-061 | O sistema deve ter recuperação de falhas do provedor. | 8.5 | Após a falha cessar, o provedor primário volta a ser usado conforme política documentada. |
| AI-062 | O sistema deve ter limitação de requisições. | 8.5 | Rajadas de chamadas acima do limite configurado são enfileiradas ou descartadas conforme política. |
| AI-063 | O sistema deve ter cache de respostas ou contexto, quando aplicável. | 8.5 | Chamada repetida elegível a cache não gera nova requisição ao provedor. |
| AI-064 | O sistema deve ter controle de custo. | 8.5 | O custo estimado por sessão é calculado e comparado ao limite configurado. |
| AI-065 | O sistema deve monitorar tokens, quando disponível. | 8.5 | Com provedor que informa uso, os tokens por chamada aparecem no diagnóstico. |
| AI-066 | O sistema deve monitorar a latência dos provedores. | 8.5 | A latência de cada chamada é registrada no diagnóstico. |
| AI-067 | O sistema deve tratar rate limits dos provedores. | 8.5 | Com dublê retornando erro de limite de taxa, o sistema aguarda ou troca de provedor conforme política. |
| AI-068 | O sistema deve ter modo sem internet. | 8.5 | Sem rede, o sistema opera com modelo local ou contingência determinística. |
| AI-069 | O sistema deve possuir mecanismos determinísticos de contingência quando todos os modelos estiverem indisponíveis, para não ficar completamente inutilizável. | 8.5 | Com todos os provedores indisponíveis, o ATC responde às solicitações básicas por gabaritos determinísticos. |
| AI-070 | O sistema deve fazer o agente interpretar a comunicação considerando o estado atual da operação. | 9 | A mesma transcrição gera interpretações diferentes em estados distintos, conforme casos de teste. |
| AI-071 | O sistema deve fazer o controlador ATC responder exclusivamente com sua comunicação aeronáutica, sem respostas genéricas de chatbot. | 4.3, 11 | Em transcrições de referência, todo texto de transmissão passa pelo filtro de fraseologia sem conteúdo fora da comunicação. |
| AI-072 | O sistema não deve incluir na transmissão preâmbulos ou rótulos como "Claro! Aqui está sua autorização:", "Como controlador de tráfego aéreo, informo que..." ou "Resposta do controlador:". | 11 | Saídas de teste contendo essas formas são bloqueadas ou corrigidas antes da transmissão. |
| AI-073 | O sistema não deve incluir na transmissão explicações, comentários ou informações que não façam parte dela. | 11 | Saídas de teste com explicações são bloqueadas antes da transmissão. |
| AI-074 | O sistema não deve incluir na transmissão marcações ou emojis. | 11 | Saídas de teste com marcação ou emoji são bloqueadas antes da transmissão. |
| AI-075 | O sistema deve apresentar como fala e transcrição ATC somente o campo de transmissão, correspondente exclusivamente à fraseologia transmitida. | 11 | Em teste, o texto exibido e o enviado ao TTS são idênticos ao campo de transmissão. |
| AI-076 | O sistema não deve fazer estruturas JSON, metadados, códigos de ação e informações de controle aparecerem na comunicação ou no TTS. | 11 | Nenhum campo interno aparece na transcrição exibida nem no texto enviado ao TTS em teste. |
| AI-077 | O sistema deve ter um contrato de resposta estruturado, com campos internos separados do texto efetivamente transmitido. | 11 | As respostas do modelo são validadas contra o esquema do contrato; respostas inválidas não são transmitidas. |
| AI-078 | O sistema deve prever no contrato, conceitualmente, identificação do controlador, frequência, texto de transmissão, tipo de resposta, ações internas solicitadas, próximo estado operacional e identificação do destinatário (campos definitivos a definir na Fase 0). | 11 | O esquema aprovado contém esses campos ou justifica em ADR a mudança. |
| AI-079 | O sistema deve implementar validação de saída das respostas da IA. | 11 | Respostas com entidades fora do conjunto permitido falham na validação em teste. |
| AI-080 | O sistema deve implementar verificação de permissões das ações solicitadas nas respostas da IA. | 11 | Ação interna não permitida para o controlador ativo é rejeitada em teste. |
| AI-081 | O sistema deve implementar filtros de fraseologia. | 11 | Textos de teste fora do padrão da variante são barrados ou corrigidos pelo filtro. |
| AI-082 | O sistema não deve transmitir automaticamente uma resposta da IA incompatível com o estado operacional. | 11 | Resposta incompatível injetada em teste não chega ao TTS nem à transcrição ATC. |

## TAXI — Grafo de taxiways, roteamento e monitoramento de táxi

| ID | Requisito | Origem | Critério de aceitação |
|---|---|---|---|
| TAXI-001 | O sistema deve fazer o controlador conhecer a estrutura do aeroporto que está sendo utilizado no MSFS. | 5 | Ao carregar a sessão, o grafo do aeroporto atual está disponível ao ATC Engine. |
| TAXI-002 | O sistema deve construir um modelo de grafo das vias de circulação a partir dos dados obtidos do próprio simulador. | 5 | O grafo de aeroporto sintético é construído só com os dados da fixture, com nós e arestas conferidos. |
| TAXI-003 | O sistema deve representar no grafo os nós de táxi, quando constarem no cenário. | 5 | Todos os pontos de táxi da fixture aparecem como nós. |
| TAXI-004 | O sistema deve representar no grafo os segmentos de taxiway, quando constarem no cenário. | 5 | Todos os caminhos de táxi da fixture aparecem como arestas com o nome correto. |
| TAXI-005 | O sistema deve representar no grafo as interseções, quando constarem no cenário. | 5 | As interseções da fixture são nós com grau compatível. |
| TAXI-006 | O sistema deve representar no grafo as posições de hold short, quando constarem no cenário. | 5 | Cada hold short da fixture está associado à pista correspondente no grafo. |
| TAXI-007 | O sistema deve representar no grafo as pistas, quando constarem no cenário. | 5 | As pistas da fixture aparecem no grafo com designação correta. |
| TAXI-008 | O sistema deve representar no grafo os pontos de estacionamento, quando constarem no cenário. | 5 | Os estacionamentos da fixture estão ligados ao grafo. |
| TAXI-009 | O sistema deve representar no grafo os gates, quando constarem no cenário. | 5 | Os gates da fixture estão ligados ao grafo com o nome correto. |
| TAXI-010 | O sistema deve representar no grafo as entradas e saídas de pista, quando constarem no cenário. | 5 | As ligações entre pistas e taxiways da fixture aparecem como entradas e saídas. |
| TAXI-011 | O sistema deve representar no grafo caminhos fechados ou restrições, quando representados. | 5 | Arestas marcadas como fechadas na fixture não são usadas pelo roteador. |
| TAXI-012 | O sistema deve calcular trajetos adequados por algoritmo de roteamento (como Dijkstra ou A*), escolhido pela pesquisa [investigar]. | 5 | ADR registra o algoritmo e a função de custo; rotas de aeroportos sintéticos coincidem com as esperadas. |
| TAXI-013 | O sistema deve conhecer a posição atual da aeronave e seu destino no solo. | 5 | Para posições sintéticas, o nó de origem e o nó de destino são identificados corretamente. |
| TAXI-014 | O sistema deve calcular uma rota válida entre a posição atual e o destino (por exemplo, do Gate 12 ao ponto de espera da pista 10). | 5 | A rota calculada em aeroporto sintético é contínua, usa somente arestas existentes e termina no destino. |
| TAXI-015 | O sistema deve transmitir a rota como instrução de táxi com destino, vias e hold short (por exemplo, "Taxi to holding point runway one zero via taxiway Alpha, Bravo, hold short runway one zero"). | 5 | A instrução gerada cita, na ordem, as vias nomeadas da rota e o hold short da pista. |
| TAXI-016 | O sistema deve verificar o progresso do táxi em tempo real e orientar o jogador. | 5 | Em replay de táxi, o segmento atual é acompanhado e as orientações ocorrem nos pontos de decisão. |
| TAXI-017 | O sistema deve identificar quando o piloto pega uma taxiway errada. | 5 | Em replay com saída da rota, o desvio é detectado (limiar a definir na Fase 0). |
| TAXI-018 | O sistema deve identificar quando o piloto para em local indevido. | 5 | Em replay com parada fora de ponto previsto, a parada é detectada (limiar a definir na Fase 0). |
| TAXI-019 | O sistema deve identificar quando o piloto ultrapassa um ponto de espera. | 5 | Em replay que cruza hold short sem autorização, a ultrapassagem é detectada imediatamente. |
| TAXI-020 | O sistema deve fornecer progressive taxi, quando a funcionalidade for habilitada. | 5 | Com a função habilitada, o controlador emite instruções por trecho ao longo da rota em replay. |
| TAXI-021 | O sistema deve lidar com taxiways sem identificação [investigar]. | 5 | Em fixture com trecho sem nome, a instrução segue a regra documentada sem inventar nome. |
| TAXI-022 | O sistema deve lidar com dados de táxi incompletos [investigar]. | 5 | Em fixture incompleta, o roteador aplica o comportamento seguro documentado. |
| TAXI-023 | O sistema deve lidar com interseções complexas [investigar]. | 5 | Em fixture com interseção complexa, a rota e a instrução coincidem com o esperado. |
| TAXI-024 | O sistema deve lidar com aeroportos com múltiplas pistas [investigar]. | 5 | Em fixture com várias pistas, a rota inclui os cruzamentos e hold shorts necessários. |
| TAXI-025 | O sistema deve lidar com aeronaves grandes [investigar]. | 5 | Para aeronave grande em fixture, o roteador evita as vias incompatíveis segundo a regra documentada. |
| TAXI-026 | O sistema deve respeitar restrições de largura e peso, se os dados necessários estiverem disponíveis [investigar]. | 5 | Com restrição de largura ou peso na fixture, arestas incompatíveis não são usadas. |
| TAXI-027 | O sistema deve lidar com vias fechadas, quando essa informação constar no cenário ou em estado operacional aplicável [investigar]. | 5 | Via marcada fechada no cenário ou no estado operacional não aparece na rota. |
| TAXI-028 | O sistema deve lidar com cenários de terceiros [investigar]. | 5 | Com addon de aeroporto ativo, o grafo é montado com os dados do addon. |
| TAXI-029 | O sistema deve lidar com divergências entre o conteúdo do cenário e cartas externas, prevalecendo o cenário [investigar]. | 5 | Com carta divergente disponível, a rota usa só o grafo do cenário. |
| TAXI-030 | O sistema deve fundamentar a orientação de táxi no grafo extraído do simulador, e não em interpretação livre de uma IA nem em mapa genérico da internet. | 5 | Toda via citada em instrução de táxi de teste existe no grafo e foi produzida pelo roteador. |
| TAXI-031 | O sistema não deve inventar taxiway, ponto de espera ou ligação inexistente nos dados do simulador com base em carta real. | 5 | Em fixture sem determinada ligação, nenhuma rota a utiliza. |
| TAXI-032 | O sistema deve indicar que a informação não está disponível e utilizar alternativa segura dentro dos dados existentes, ou declarar que não consegue calcular a rota. | 5 | Em fixture desconexa, o sistema informa a indisponibilidade e oferece rota alternativa válida ou declara a impossibilidade. |

## PM — Copiloto (Pilot Monitoring) e níveis de autonomia

| ID | Requisito | Origem | Critério de aceitação |
|---|---|---|---|
| PM-001 | O sistema deve ter um copiloto virtual na função de PM (Pilot Monitoring), responsável por auxiliar o piloto na condução do voo. | 7.2 | O PM AI responde ao piloto e acompanha o voo em cenário de referência. |
| PM-002 | O sistema deve permitir que o PM converse com o piloto. | 7.2 | Uma pergunta do piloto ao PM recebe resposta pertinente pelo canal de intercom. |
| PM-003 | O sistema deve fazer o PM monitorar os dados de voo. | 7.2 | O PM tem acesso ao estado da aeronave atualizado e o cita corretamente em teste. |
| PM-004 | O sistema deve fazer o PM acompanhar a fase operacional. | 7.2 | Ao mudar a fase em cenário, o PM a reconhece no comportamento seguinte. |
| PM-005 | O sistema deve fazer o PM acompanhar as instruções ATC. | 7.2 | O PM informa corretamente a última instrução ATC quando perguntado em teste. |
| PM-006 | O sistema deve fazer o PM auxiliar na preparação para decolagem. | 7.2 | Em cenário de solo, o PM conduz os itens de preparação definidos no documento 08. |
| PM-007 | O sistema deve fazer o PM monitorar checklists. | 7.2 | Em cenário, itens de checklist não cumpridos são apontados pelo PM. |
| PM-008 | O sistema deve fazer o PM acompanhar as configurações da aeronave. | 7.2 | Configuração incompatível com a fase (ex.: flaps) é apontada pelo PM em cenário. |
| PM-009 | O sistema deve fazer o PM auxiliar na navegação. | 7.2 | Perguntado sobre o próximo ponto, o PM responde com dado do plano ativo. |
| PM-010 | O sistema deve fazer o PM acompanhar a descida e a aproximação. | 7.2 | Em cenário de chegada, o PM emite os avisos de descida e aproximação definidos. |
| PM-011 | O sistema deve fazer o PM auxiliar nos procedimentos de pouso. | 7.2 | Em cenário de pouso, o PM conduz os itens de pouso definidos no documento 08. |
| PM-012 | O sistema deve fazer o PM verificar readbacks. | 7.2 | Readback incorreto do piloto em cenário é apontado pelo PM. |
| PM-013 | O sistema deve fazer o PM informar desvios. | 7.2 | Desvio de altitude, rumo ou rota em cenário gera aviso do PM (limiar a definir na Fase 0). |
| PM-014 | O sistema deve permitir que o PM consulte os dados disponíveis do cenário. | 7.2 | Perguntado sobre pista ou frequência, o PM responde com dado do banco extraído ou informa indisponibilidade. |
| PM-015 | O sistema deve fazer o PM fornecer informações operacionais. | 7.2 | As informações dadas pelo PM em teste vêm do estado compartilhado ou do banco extraído. |
| PM-016 | O sistema deve fazer o PM realizar briefing de aproximação com base nas informações disponíveis e claramente identificadas. | 7.2 | O briefing de teste cita somente dados do banco e do estado, com a origem identificada, e marca os ausentes. |
| PM-017 | O sistema deve fazer o PM avisar sobre alterações de frequência. | 7.2 | Após instrução de troca de frequência, o PM avisa o piloto em cenário. |
| PM-018 | O sistema deve fazer o PM auxiliar na comunicação com o ATC. | 7.2 | Perguntado sobre o que transmitir, o PM sugere transmissão coerente com o estado. |
| PM-019 | O sistema deve permitir que o PM realize comunicações com o ATC em nome do piloto (por exemplo, "PM, solicite autorização para iniciar o táxi"). | 7.2 | O comando do exemplo resulta em transmissão do PM ao Ground e resposta do ATC em cenário. |
| PM-020 | O sistema deve fazer o PM interpretar a solicitação do piloto, verificar o estado operacional e utilizar o rádio apropriado antes de transmitir ao controlador. | 7.2 | Com estado incompatível, o PM não transmite e informa o motivo ao piloto. |
| PM-021 | O sistema deve fazer o PM receber a resposta do ATC, informar o piloto e realizar os readbacks apropriados quando autorizado. | 7.2 | Com readback autorizado, o PM coteja a instrução; sem autorização, apenas a repassa ao piloto. |
| PM-022 | O sistema deve fazer as transmissões do PM respeitarem a frequência efetivamente selecionada, sem conversar com controlador de outro setor enquanto o avião estiver sintonizado em frequência diferente. | 7.2 | Com frequência de Tower sintonizada, o pedido ao Ground não é transmitido ao Ground. |
| PM-023 | O sistema deve oferecer ao PM o nível de autonomia somente aconselhamento. | 7.2 | Nesse nível, o PM não transmite nem atua no cockpit em teste. |
| PM-024 | O sistema deve oferecer ao PM o nível de autonomia assistência de comunicação. | 7.2 | Nesse nível, o PM transmite ao ATC mas não atua no cockpit em teste. |
| PM-025 | O sistema deve oferecer ao PM o nível de autonomia execução de tarefas autorizadas do cockpit. | 7.2 | Nesse nível, o PM executa somente as tarefas da lista autorizada em teste. |
| PM-026 | O sistema deve oferecer ao PM o nível de autonomia automação ampliada, caso tecnicamente viável [investigar]. | 7.2 | ADR registra viabilidade e limites; se adotado, as ações ficam restritas à camada de permissões. |
| PM-027 | O sistema deve separar o controle dos comandos do avião das funções de comunicação do PM. | 7.2 | Revisão confirma permissões e caminhos de execução distintos para comunicação e comando. |
| PM-028 | O sistema não deve conceder ao PM permissão irrestrita para comandar a aeronave. | 7.2 | Comandos fora da lista autorizada do nível vigente são rejeitados em teste. |
| PM-029 | O sistema deve impor limites a todas as ações delegadas. | 7.2 | Cada ação delegada tem limite definido e ações além dele são rejeitadas em teste. |
| PM-030 | O sistema deve registrar todas as ações delegadas. | 7.2 | Toda ação delegada em teste aparece no registro com horário, autor e resultado. |
| PM-031 | O sistema deve permitir ao usuário a interrupção imediata de todas as ações delegadas. | 7.2 | O comando de interrupção cancela ações em curso dentro do limite de tempo (limiar a definir na Fase 0). |

## AUD — STT, TTS, PTT/VAD e efeitos de rádio

| ID | Requisito | Origem | Critério de aceitação |
|---|---|---|---|
| AUD-001 | O sistema deve iniciar a captura de voz quando o usuário pressionar um botão PTT ou utilizar outro mecanismo de ativação. | 9 | Ao pressionar o PTT configurado, a captura começa; ao soltar, termina. |
| AUD-002 | O sistema deve capturar o áudio do microfone. | 9 | Com o dispositivo configurado, o áudio capturado é gravado sem perdas no teste de integração. |
| AUD-003 | O sistema deve processar o áudio capturado por Speech-to-Text e produzir uma transcrição. | 9 | Áudios sintéticos de referência geram transcrições dentro da taxa de erro alvo (limiar a definir na Fase 0). |
| AUD-004 | O sistema deve encaminhar a transcrição ao agente correspondente. | 9 | Transcrição destinada ao ATC chega ao ATC Agent e destinada ao PM chega ao PM Agent. |
| AUD-005 | O sistema deve encaminhar a resposta do agente ao TTS. | 9 | Cada resposta validada gera síntese de voz no teste de integração. |
| AUD-006 | O sistema deve fazer o STT reconhecer fraseologia aeronáutica. | 9 | Corpus sintético de fraseologia com indicativos e números é transcrito dentro da taxa de erro alvo (limiar a definir na Fase 0). |
| AUD-007 | O sistema deve suportar STT local, como Whisper, faster-whisper ou alternativas atuais [investigar]. | 9 | O relatório R06 registra os candidatos; o adotado transcreve o corpus de teste sem rede. |
| AUD-008 | O sistema deve suportar STT em nuvem [investigar]. | 9 | O relatório R06 registra os candidatos; se adotado, transcreve o corpus de teste. |
| AUD-009 | O sistema deve permitir configurar o dispositivo de entrada. | 9 | O dispositivo escolhido é o usado na captura seguinte. |
| AUD-010 | O sistema deve permitir configurar o idioma do STT. | 9 | O idioma escolhido é o usado na transcrição seguinte. |
| AUD-011 | O sistema deve permitir configurar a sensibilidade. | 9 | Alterar a sensibilidade muda o limiar de detecção de fala em teste. |
| AUD-012 | O sistema deve permitir configurar o push-to-talk. | 9, 14 | A tecla ou botão escolhido aciona a captura mesmo com o simulador em foco. |
| AUD-013 | O sistema deve permitir configurar a Voice Activity Detection. | 9 | Com VAD ativado, a fala é detectada sem PTT; desativado, não. |
| AUD-014 | O sistema deve permitir configurar o cancelamento de ruído. | 9 | Com cancelamento ativado, áudio de teste com ruído tem taxa de erro menor que sem ele. |
| AUD-015 | O sistema deve permitir configurar o tratamento de áudio da entrada. | 9 | As opções de tratamento escolhidas são aplicadas ao áudio capturado em teste. |
| AUD-016 | O sistema deve permitir configurar o timeout do STT. | 9 | Captura que ultrapassa o timeout configurado é encerrada em teste. |
| AUD-017 | O sistema deve permitir configurar a confirmação de transcrição. | 9 | Com confirmação ativada, a transcrição só segue ao agente após confirmação do usuário. |
| AUD-018 | O sistema deve distinguir a comunicação direcionada ao ATC da comunicação direta com o PM, sem que a IA confunda uma solicitação feita ao copiloto com uma transmissão de rádio. | 9 | Em corpus de teste, nenhuma fala ao PM é transmitida como rádio e nenhuma transmissão de rádio é tratada como fala ao PM. |
| AUD-019 | O sistema deve ter mecanismo confiável para seleção do destinatário (ATC ou PM). | 9 | Em teste manual, a taxa de destinatário errado fica abaixo do limite (limiar a definir na Fase 0). |
| AUD-020 | O sistema deve converter automaticamente em voz as respostas do controlador e do copiloto. | 10 | Cada resposta validada de ATC e PM é falada sem ação do usuário. |
| AUD-021 | O sistema deve suportar TTS local, gratuito ou open source (como Piper, XTTS e alternativas), verificado quanto a estado atual, compatibilidade e licença [investigar]. | 10 | O relatório R06 registra estado e licença dos candidatos; o adotado sintetiza sem rede. |
| AUD-022 | O sistema deve suportar TTS comercial ou por API de provedores, verificado quanto a compatibilidade e licença [investigar]. | 10 | O relatório R06 registra os candidatos; se adotado, sintetiza o texto de teste. |
| AUD-023 | O sistema deve permitir diferentes vozes. | 10 | Há ao menos duas vozes selecionáveis e distinguíveis. |
| AUD-024 | O sistema deve permitir vozes masculinas e femininas. | 10 | Há vozes de ambos os tipos selecionáveis. |
| AUD-025 | O sistema deve permitir diferentes sotaques. | 10 | Há vozes com sotaques distintos selecionáveis, quando o motor oferecer. |
| AUD-026 | O sistema deve permitir síntese em inglês aeronáutico. | 10 | Transmissões de referência em inglês são sintetizadas com pronúncia correta de números e indicativos em revisão auditiva. |
| AUD-027 | O sistema deve permitir síntese em português brasileiro. | 10 | Transmissões de referência em português são sintetizadas com pronúncia correta em revisão auditiva. |
| AUD-028 | O sistema deve permitir diferentes perfis de voz para os controladores. | 10 | Cada perfil define voz e parâmetros e pode ser atribuído a uma estação. |
| AUD-029 | O sistema deve permitir que cada estação (Ground, Tower, Departure, Center, Approach) utilize uma voz diferente. | 10.1 | Em voo de referência, estações distintas usam vozes distintas. |
| AUD-030 | O sistema deve permitir seleção aleatória de vozes no início de cada sessão. | 10.1 | Duas sessões com semente diferente atribuem vozes diferentes às estações. |
| AUD-031 | O sistema deve permitir que o usuário configure a voz de cada estação. | 10.1, 14 | A voz escolhida pelo usuário para uma estação é a usada nas transmissões dela. |
| AUD-032 | O sistema deve manter consistente a voz de cada controlador durante sua comunicação com o piloto, sem trocar de voz a cada frase. | 10.1 | Em sessão de teste, todas as transmissões de uma estação usam a mesma voz. |
| AUD-033 | O sistema deve reproduzir a sensação de transmissão aeronáutica VHF, e não uma voz limpa de assistente virtual. | 10.2 | Avaliação auditiva com lista de verificação aprova as amostras processadas. |
| AUD-034 | O sistema deve aplicar filtragem passa-faixa na cadeia de efeitos de rádio [investigar]. | 10.2 | O espectro de sinal de teste processado mostra atenuação fora da faixa configurada. |
| AUD-035 | O sistema deve aplicar limitação de frequência na cadeia de efeitos de rádio [investigar]. | 10.2 | O espectro processado respeita os limites de frequência configurados. |
| AUD-036 | O sistema deve aplicar compressão dinâmica na cadeia de efeitos de rádio [investigar]. | 10.2 | A faixa dinâmica do sinal de teste processado diminui conforme a razão configurada. |
| AUD-037 | O sistema deve aplicar saturação na cadeia de efeitos de rádio [investigar]. | 10.2 | O sinal de teste processado apresenta a distorção harmônica configurada. |
| AUD-038 | O sistema deve aplicar ruído de rádio na cadeia de efeitos [investigar]. | 10.2 | O nível de ruído no sinal processado corresponde ao configurado. |
| AUD-039 | O sistema deve aplicar interferência na cadeia de efeitos de rádio [investigar]. | 10.2 | Com interferência ativada, o sinal processado contém o padrão configurado. |
| AUD-040 | O sistema deve aplicar estática na cadeia de efeitos de rádio [investigar]. | 10.2 | Com estática ativada, o sinal processado contém o componente configurado. |
| AUD-041 | O sistema deve aplicar squelch na cadeia de efeitos de rádio [investigar]. | 10.2 | Início e fim da transmissão processada contêm o efeito de squelch configurado. |
| AUD-042 | O sistema deve aplicar cortes de transmissão na cadeia de efeitos de rádio [investigar]. | 10.2 | Com cortes ativados, o sinal processado contém interrupções na taxa configurada. |
| AUD-043 | O sistema deve aplicar características de modulação de áudio na cadeia de efeitos de rádio [investigar]. | 10.2 | O sinal processado apresenta as características de modulação configuradas. |
| AUD-044 | O sistema deve aplicar outros efeitos adequados identificados pela pesquisa [investigar]. | 10.2 | O relatório R06 lista os efeitos adicionais e cada um adotado tem parâmetro e teste. |
| AUD-045 | O sistema deve manter boa inteligibilidade no áudio com efeitos de rádio. | 10.2 | A taxa de erro de transcrição do áudio processado fica abaixo do limite (limiar a definir na Fase 0). |
| AUD-046 | O sistema deve ter configurações de intensidade dos efeitos de rádio. | 10.2 | Alterar a intensidade muda os parâmetros da cadeia de forma mensurável. |
| AUD-047 | O sistema deve tornar o áudio do ATC diferente do áudio normal do PM. | 10.2 | O áudio do PM não passa pela cadeia de efeitos de rádio VHF do ATC (ou passa por cadeia distinta documentada). |

## TRF — Tráfego nativo e injeção de tráfego externo

| ID | Requisito | Origem | Critério de aceitação |
|---|---|---|---|
| TRF-001 | O sistema deve oferecer duas modalidades de tráfego independentes: tráfego original do simulador (Modo A) e tráfego personalizado (Modo B). | 12 | Cada modalidade pode ser ativada sem a outra em teste. |
| TRF-002 | O sistema deve observar e identificar outras aeronaves do tráfego nativo pelo SimConnect, quando disponível no MSFS 2020 [investigar]. | 12 | Com tráfego de IA do simulador ativo, as aeronaves próximas aparecem no Traffic Monitor com identificação disponível. |
| TRF-003 | O sistema deve fazer o ATC utilizar as informações de tráfego para compor o cenário de tráfego e realizar a simulação de controle. | 12 | Em cenário com tráfego, o motor ATC considera as aeronaves observadas nas decisões de sequência e separação. |
| TRF-004 | O sistema deve permitir ao usuário optar por receber tráfego aéreo externo obtido de fontes de dados disponíveis na internet. | 12 | Com o Modo B habilitado e provedor configurado, o sistema recebe dados de tráfego externo. |
| TRF-005 | O sistema deve usar o Flightradar24 como provedor, se houver API oficial e os termos permitirem o uso pretendido [investigar]. | 12 | O relatório R07 registra o veredicto com citação dos termos; se positivo, a integração funciona em teste. |
| TRF-006 | O sistema deve usar a OpenSky Network como provedor, se houver API oficial e os termos permitirem o uso pretendido [investigar]. | 12 | O relatório R07 registra o veredicto com citação dos termos; se positivo, a integração funciona em teste. |
| TRF-007 | O sistema deve usar o ADS-B Exchange como provedor, se houver API oficial e os termos permitirem o uso pretendido [investigar]. | 12 | O relatório R07 registra o veredicto com citação dos termos; se positivo, a integração funciona em teste. |
| TRF-008 | O sistema deve usar o ADS-B.fi como provedor, se houver API oficial e os termos permitirem o uso pretendido [investigar]. | 12 | O relatório R07 registra o veredicto com citação dos termos; se positivo, a integração funciona em teste. |
| TRF-009 | O sistema deve usar outros serviços de dados de tráfego, se houver API oficial e os termos permitirem, propondo outra fonte quando uma não for adequada [investigar]. | 12 | O relatório R07 lista os provedores avaliados com veredicto e fonte. |
| TRF-010 | O sistema deve respeitar a autenticação, os termos de uso e os limites de requisição de cada provedor de tráfego. | 12 | Em teste com dublê, as requisições não excedem o limite configurado do provedor e usam a autenticação oficial. |
| TRF-011 | O sistema deve consultar aeronaves próximas. | 12.1 | Para posição de teste, a consulta retorna as aeronaves do provedor dentro do raio configurado. |
| TRF-012 | O sistema deve identificar a latitude e a longitude das aeronaves de tráfego. | 12.1 | Os valores recebidos de dublê são preservados no modelo interno. |
| TRF-013 | O sistema deve obter a altitude das aeronaves de tráfego. | 12.1 | Os valores recebidos de dublê são preservados no modelo interno, com unidade identificada. |
| TRF-014 | O sistema deve obter heading e velocidade das aeronaves de tráfego. | 12.1 | Os valores recebidos de dublê são preservados no modelo interno. |
| TRF-015 | O sistema deve obter callsign e identificação das aeronaves de tráfego, quando disponíveis. | 12.1 | Os valores recebidos são preservados; ausentes, ficam marcados como indisponíveis. |
| TRF-016 | O sistema deve identificar a origem dos dados de cada aeronave de tráfego. | 12.1 | Cada aeronave no modelo interno indica se veio do simulador ou de qual provedor externo. |
| TRF-017 | O sistema deve atualizar as posições das aeronaves de tráfego. | 12.1 | Novas posições do provedor atualizam o modelo interno no ciclo configurado. |
| TRF-018 | O sistema deve converter os dados em objetos de aeronaves compatíveis com o MSFS. | 12.1 | Aeronave externa de teste aparece como objeto no simulador. |
| TRF-019 | O sistema deve atualizar a movimentação dos objetos injetados. | 12.1 | O objeto injetado acompanha as posições recebidas no simulador. |
| TRF-020 | O sistema deve representar as aeronaves externas pelo mecanismo de AI Objects do SimConnect mais apropriado (entre SimConnect_AICreateNonATCAircraft, SimConnect_AICreateEnrouteATCAircraft, SimConnect_AICreateParkedATCAircraft, SimConnect_AISetAircraftFlightPlan, SimConnect_AIReleaseControl e SimConnect_AIRemoveObject) [investigar]. | 12.1 | ADR registra o mecanismo escolhido com comportamento verificado no MSFS 2020. |
| TRF-021 | O sistema deve cuidar da interpolação do movimento do tráfego injetado. | 12.1 | Entre duas amostras do provedor, as posições enviadas ao simulador são interpoladas sem saltos acima do limite (limiar a definir na Fase 0). |
| TRF-022 | O sistema deve cuidar da suavidade de movimento do tráfego injetado. | 12.1 | Avaliação visual em voo de teste não mostra saltos perceptíveis (limiar a definir na Fase 0). |
| TRF-023 | O sistema deve cuidar da sincronização temporal do tráfego injetado. | 12.1 | As posições usam o horário da amostra e a defasagem fica abaixo do limite (limiar a definir na Fase 0). |
| TRF-024 | O sistema deve tratar identificação duplicada de aeronaves de tráfego. | 12.1 | Duas entradas com a mesma identificação em dublê resultam em um único objeto. |
| TRF-025 | O sistema deve tratar aeronaves desaparecidas da fonte de tráfego. | 12.1 | Aeronave sem atualização além do prazo configurado é removida do simulador. |
| TRF-026 | O sistema deve tratar aeronaves fora da área de interesse. | 12.1 | Aeronave que sai do raio configurado é removida do simulador. |
| TRF-027 | O sistema deve mapear o tipo e a companhia das aeronaves externas para modelos instalados no simulador, com fallback. | 12.1 | Tipo conhecido usa modelo correspondente; desconhecido usa o modelo de fallback documentado. |
| TRF-028 | O sistema deve respeitar limites de objetos simultâneos. | 12.1 | O número de objetos injetados nunca ultrapassa o limite configurado. |
| TRF-029 | O sistema deve controlar o consumo de recursos da injeção de tráfego. | 12.1 | Com a injeção ativa, o impacto no desempenho fica abaixo do limite (limiar a definir na Fase 0). |
| TRF-030 | O sistema deve fazer a limpeza dos objetos injetados. | 12.1 | Ao desativar a injeção ou encerrar o aplicativo, nenhum objeto injetado permanece no simulador. |
| TRF-031 | O sistema deve ter proteção para que o tráfego personalizado não seja duplicado com o tráfego nativo. | 12.1 | Aeronave presente nos dois tráfegos resulta em um único objeto visível. |
| TRF-032 | O sistema deve tornar a injeção de tráfego completamente opcional. | 12.1 | Com a injeção desativada, todas as demais funções operam normalmente. |
| TRF-033 | O sistema deve permitir ao usuário manter o tráfego nativo, utilizar somente o personalizado ou desativar a injeção. | 12.1 | As três opções são selecionáveis e produzem o comportamento esperado em teste. |
| TRF-034 | O sistema deve separar claramente o provedor de tráfego da lógica do controlador ATC. | 12.1 | Revisão de dependências confirma que o ATC Engine depende só do Traffic Monitor, nunca do provedor externo. |

## CHT — Cartas externas opcionais

| ID | Requisito | Origem | Critério de aceitação |
|---|---|---|---|
| CHT-001 | O sistema deve tratar a consulta de cartas externas como funcionalidade opcional, não como dependência obrigatória do ATC, não precisando baixar, armazenar, interpretar ou exibir cartas para o controlador funcionar. | 6.4 | Um voo completo de teste funciona sem nenhuma fonte de cartas configurada. |
| CHT-002 | O sistema deve oferecer, futuramente, visualização opcional de cartas ou links de consulta, se a pesquisa mostrar que as fontes o permitem [investigar]. | 6.4 | O relatório R11 registra o veredicto por fonte; se adotado, o recurso funciona em teste. |
| CHT-003 | O sistema deve considerar DECEA / AISWEB como fonte opcional de cartas, se a API, a autenticação e os termos permitirem [investigar]. | 6.4 | O relatório R11 registra o veredicto com citação dos termos. |
| CHT-004 | O sistema deve considerar Navigraph como fonte opcional de cartas, se o programa de desenvolvedores, a autenticação e o licenciamento permitirem [investigar]. | 6.4 | O relatório R11 registra o veredicto com citação dos termos. |
| CHT-005 | O sistema deve considerar fontes FAA e outros serviços relevantes de cartas, se a disponibilidade e as condições permitirem [investigar]. | 6.4 | O relatório R11 registra o veredicto por fonte, com citação dos termos. |
| CHT-006 | O sistema deve usar fontes de cartas somente conforme suas APIs, autenticação, requisitos, licenciamento e restrições de uso oficiais. | 6.4 | Revisão da integração confirma conformidade com os termos citados no relatório R11. |
| CHT-007 | O sistema não deve tratar cartas externas como fonte de verdade do ATC. | 6.4 | Revisão de dependências confirma que nenhum módulo operacional consome o Optional Charts Manager. |
| CHT-008 | O sistema não deve usar dados de cartas externas para preencher lacunas do banco do simulador. | 6.4 | Com carta contendo dado ausente no banco, o dado continua indisponível na camada operacional. |
| CHT-009 | O sistema não deve fazer cartas externas substituírem dados de pistas, frequências, taxiways ou procedimentos efetivamente utilizados pelo MSFS. | 6.4 | Com carta divergente, os valores operacionais permanecem os do banco extraído. |
| CHT-010 | O sistema deve fazer a camada operacional do simulador prevalecer quando houver divergência com cartas externas. | 6.4 | Em teste de divergência, a operação usa o dado do simulador e a carta não altera nada. |
| CHT-011 | O sistema pode mostrar dado de carta externa em recurso opcional e separado, mas não deve permitir que ele altere silenciosamente o banco operacional do ATC. | 6.2 | Após uso do recurso de cartas, a verificação de integridade do banco operacional não acusa alteração. |
| CHT-012 | O sistema deve permitir desativar completamente o recurso de cartas sem prejudicar o ATC. | 6.4 | Com o recurso desativado, não há chamadas às fontes de cartas e o ATC passa nos testes de regressão. |
| CHT-013 | O sistema deve deixar clara, ao exibir uma carta externa, sua fonte, data/ciclo e natureza externa ao cenário do MSFS. | 6.4 | Toda carta exibida mostra fonte, data ou ciclo e aviso de dado externo ao simulador. |

## UI — Interface Windows

| ID | Requisito | Origem | Critério de aceitação |
|---|---|---|---|
| UI-001 | O sistema deve possuir uma interface gráfica para Windows. | 14 | O aplicativo abre uma janela gráfica no Windows com as telas do documento 14. |
| UI-002 | O sistema deve permitir visualizar a conexão com o simulador. | 14 | O estado da conexão exibido muda ao abrir e fechar o simulador. |
| UI-003 | O sistema deve permitir visualizar o estado da aeronave. | 14 | Os dados exibidos coincidem com os do simulador. |
| UI-004 | O sistema deve permitir visualizar o aeroporto atual. | 14 | O aeroporto exibido coincide com o da posição da aeronave. |
| UI-005 | O sistema deve permitir visualizar a fase do voo. | 14 | A fase exibida acompanha a do estado interno em cenário. |
| UI-006 | O sistema deve permitir visualizar o controlador ativo. | 14 | O controlador exibido coincide com o responsável no estado interno. |
| UI-007 | O sistema deve permitir visualizar a frequência atual. | 14 | A frequência ativa exibida coincide com a do cockpit. |
| UI-008 | O sistema deve permitir visualizar a frequência em espera. | 14 | A frequência em espera exibida coincide com a do cockpit. |
| UI-009 | O sistema deve permitir visualizar as transcrições do ATC. | 14 | Cada transmissão do ATC aparece na lista de transcrições. |
| UI-010 | O sistema deve permitir visualizar as transcrições do PM. | 14 | Cada fala do PM aparece na lista, distinta das do ATC. |
| UI-011 | O sistema deve permitir visualizar o estado do STT. | 14 | O estado exibido muda entre ocioso, ouvindo, processando e erro em teste. |
| UI-012 | O sistema deve permitir visualizar o estado do TTS. | 14 | O estado exibido muda entre ocioso, falando e erro em teste. |
| UI-013 | O sistema deve permitir visualizar o provedor e o modelo de IA. | 14 | O provedor e o modelo exibidos coincidem com os em uso, inclusive após fallback. |
| UI-014 | O sistema deve permitir visualizar o tráfego detectado. | 14 | As aeronaves exibidas coincidem com as do Traffic Monitor. |
| UI-015 | O sistema deve permitir visualizar o tráfego injetado. | 14 | Os objetos injetados exibidos coincidem com os criados no simulador. |
| UI-016 | O sistema deve permitir visualizar as informações de navegação obtidas do simulador. | 14 | As informações exibidas vêm do banco extraído, com a origem identificável. |
| UI-017 | O sistema deve permitir visualizar o estado e a versão do banco de dados extraído do MSFS. | 14 | A tela mostra versão do simulador, data da extração e indicação de desatualizado. |
| UI-018 | O sistema deve permitir visualizar cartas externas, se o recurso opcional estiver habilitado. | 14 | Com o recurso desabilitado, nenhum elemento de cartas aparece; habilitado, as cartas aparecem identificadas como externas. |
| UI-019 | O sistema deve permitir visualizar o plano de voo. | 14 | O plano exibido coincide com o lido do simulador. |
| UI-020 | O sistema deve permitir visualizar a rota de táxi. | 14 | A rota exibida coincide com a calculada pelo Taxiway Graph Engine. |
| UI-021 | O sistema deve oferecer janela sempre visível (always on top), se viável com os modos de tela do simulador [investigar]. | 14 | Com a opção ativa, a janela permanece sobre o simulador nos modos de tela suportados documentados. |
| UI-022 | O sistema deve permitir uso em segundo monitor [investigar]. | 14 | A janela pode ser posicionada e lembrada em segundo monitor. |
| UI-023 | O sistema deve oferecer atalhos globais, funcionando com o simulador em foco [investigar]. | 14 | Os atalhos configurados funcionam com o simulador em primeiro plano. |
| UI-024 | O sistema deve oferecer controle de push-to-talk na interface. | 14 | O PTT pode ser acionado e configurado pela interface e por atalho global. |
| UI-025 | O sistema deve oferecer janela compacta [investigar]. | 14 | O modo compacto mostra ao menos frequência, controlador ativo e última transmissão. |
| UI-026 | O sistema deve oferecer modo minimizado, mantendo o funcionamento [investigar]. | 14 | Minimizado, o aplicativo continua a responder ao PTT e a transmitir. |
| UI-027 | O sistema deve ter painel de configurações. | 14 | As configurações exigidas pelas seções 8.3, 9, 10 e 12 são acessíveis no painel. |
| UI-028 | O sistema deve permitir a seleção de vozes na interface. | 14 | A voz escolhida na interface passa a ser usada. |
| UI-029 | O sistema deve permitir a seleção de modelos de IA na interface. | 14 | O modelo escolhido na interface passa a ser usado. |
| UI-030 | O sistema deve permitir a configuração de APIs na interface. | 14 | A chave inserida é armazenada de forma protegida e não é reexibida em texto claro. |
| UI-031 | O sistema deve oferecer histórico de voo na interface. | 14 | Voos anteriores e suas comunicações podem ser consultados. |
| UI-032 | O sistema deve oferecer na interface a ferramenta de exportação/atualização do banco do simulador. | 14 | A extração e a atualização podem ser iniciadas e acompanhadas pela interface. |
| UI-033 | O sistema deve oferecer diagnóstico dos pacotes e cenários detectados. | 14 | A tela lista pacotes, conflitos e aeroportos ambíguos detectados no inventário. |
| UI-034 | O sistema deve ter interface funcional e discreta, utilizável enquanto o jogador está no cockpit. | 14 | Teste manual de voo completo com lista de verificação de usabilidade aprova a operação sem sair do cockpit. |

## SEC — Segurança, permissões, credenciais e auditoria

| ID | Requisito | Origem | Critério de aceitação |
|---|---|---|---|
| SEC-001 | O sistema não deve tratar o caráter pessoal do projeto como autorização para contornar termos de uso, mecanismos de autenticação ou restrições dos provedores. | 2 | Revisão de cada integração confirma conformidade com os termos oficiais citados nos relatórios de pesquisa. |
| SEC-002 | O sistema não deve depender de engenharia reversa de autenticação, captura de cookies, manipulação indevida de tokens de sessão ou métodos incompatíveis com as regras do provedor. | 8 | Revisão de código e dependências não encontra captura de cookies, tokens de sessão ou autenticação não oficial. |
| SEC-003 | O sistema não deve utilizar scraping de páginas, quebra de proteções ou mecanismos de acesso não autorizados. | 12 | Revisão confirma que todas as fontes externas são acessadas por API oficial autorizada. |
| SEC-004 | O sistema deve ser exclusivamente uma ferramenta de entretenimento e simulação para o MSFS, não podendo ser utilizado para comunicação com aeronaves reais, controle de tráfego aéreo real ou navegação operacional, com esses limites de utilização documentados. | 16 | Revisão confirma ausência de interface com equipamentos de rádio reais e a presença dos limites de utilização na documentação e na interface. |
| SEC-005 | O sistema deve validar as informações que recebe de fontes não confiáveis (simulador, transcrições, provedores, arquivos). | 16 | Entradas malformadas de teste em cada fronteira são rejeitadas sem falha do aplicativo. |
| SEC-006 | O sistema deve proteger as API keys. | 16 | As chaves não aparecem em logs, telas, banco em texto claro nem no repositório, conforme inspeção. |
| SEC-007 | O sistema deve armazenar credenciais de forma segura. | 16 | As credenciais ficam em armazenamento protegido do Windows ou cifrado, conforme verificação. |
| SEC-008 | O sistema deve manter logs. | 16 | Eventos de cada módulo aparecem nos logs com nível, horário e origem, sem dados sensíveis. |
| SEC-009 | O sistema deve tratar exceções sem perda de dados nem encerramento descontrolado. | 16 | Exceções injetadas em cada módulo são registradas e o aplicativo continua ou encerra de forma controlada. |
| SEC-010 | O sistema deve proteger-se contra instruções maliciosas recebidas por fontes externas (transcrições, dados de cenário, tráfego externo). | 16 | Casos adversariais de injeção de instruções não alteram permissões, ações nem transmissões. |
| SEC-011 | O sistema deve prevenir alucinações. | 16 | Em corpus adversarial, nenhuma entidade transmitida está fora do conjunto permitido pelo motor (limiar a definir na Fase 0). |
| SEC-012 | O sistema deve permitir a auditoria de decisões. | 16 | Cada decisão do motor e cada ação dos agentes podem ser reconstituídas a partir do registro de auditoria. |
| SEC-013 | O sistema deve ter mecanismo de emergência para interromper os agentes. | 16 | O comando de emergência interrompe transmissões e ações dos dois agentes dentro do limite de tempo (limiar a definir na Fase 0). |
| SEC-014 | A IA não deve ter autoridade para enviar comandos arbitrários ao simulador. | 16 | Revisão e teste confirmam que nenhum caminho leva saída de modelo ao SimConnect sem passar pela camada de permissões. |
| SEC-015 | O sistema deve ter uma camada de permissões entre a inteligência artificial e as funcionalidades de execução. | 16 | Toda ação de execução em teste passa pela camada, que registra e nega as não permitidas. |
