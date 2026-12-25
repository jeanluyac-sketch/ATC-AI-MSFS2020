# Riscos e perguntas em aberto

Itens não verificados estão marcados como tal; nada aqui deve ser lido como fato técnico confirmado, salvo quando indicado. Atualizado em 2026-12-25.

## A. Repositório e processo

| ID | Item | Estado | Ação / dono |
|---|---|---|---|
| R-01 | **Repositório vazio, sem branch `main`.** Verificado em 2026-11-16 pela API pública: nenhum commit, nenhuma branch. Um Pull Request precisa de uma branch base; as regras proíbem push direto em `main`. | **Resolvido** (2026-11-16, pelo proprietário) | O proprietário criou o primeiro commit em `main` pela interface do GitHub (`89de267`, só `README.md`). A exceção de commit inicial feito pela executora não foi usada; o commit base preparado localmente foi descartado sem publicação e as branches de trabalho foram reaplicadas sobre `89de267` (2026-12-07). |
| R-02 | **A conta da executora não tinha permissão Write** (verificado de 2026-11-16 a 2026-12-10). | **Resolvido** | O proprietário convidou `Rebeca-Franklin` com papel Write; o convite foi aceito e a escrita comprovada pelo push e pelos PRs #1 e #2 (`docs/PROJECT_IDENTITY.md`). |
| R-03 | **Cópias dos prompts sem formatação Markdown.** Os dois documentos chegaram como texto colado; os marcadores de título e de lista parecem ter se perdido na colagem. O texto foi gravado exatamente como recebido. | Decidido em 2026-11-16 — manter como está | O proprietário atualizará os arquivos de `prompts/` mais tarde, se quiser. |
| R-04 | **E-mail do autor dos commits fica público.** | Mitigado em 2026-11-16 | O repositório local usa o e-mail `noreply` do GitHub da executora. Conferir o autor antes de cada push. |
| R-05 | **Plugin Ponytail não instalado.** A sessão de bootstrap não podia executar os comandos `/plugin`; foi usado o adaptador oficial `AGENTS.md`. O plugin executa hooks em Node.js (o Node não estava instalado) e tem opções de registro local e de webhook. | Decidido em 2026-11-16 — usar o adaptador `AGENTS.md` (commit `96608e0`) e seguir as regras do nível `full` | Instalar o plugin continua opcional: a executora digita os dois comandos `/plugin` na caixa de mensagem do Claude Code; revisar as opções do plugin (webhook vazio = nada sai da máquina, segundo a descrição do próprio plugin; não verificado em execução). O Node.js foi instalado em 2026-11-16. |
| R-06 | **Licença indefinida em repositório público.** | Aberto | Proprietário decide (ver `LICENSE-STATUS.md`). |
| R-07 | **"Uso estritamente pessoal e privado" × repositório público.** O master prompt (seções 2 e 8) baseia a análise do uso da assinatura Claude Pro no caráter privado do programa; o código-fonte, porém, ficará público. Publicar código não é o mesmo que distribuir um serviço, mas a pesquisa sobre termos do provedor deve considerar os dois fatos. | Aberto — o proprietário decidiu em 2026-11-16 seguir com o repositório público e manter o risco registrado | Avaliar tecnicamente na Fase 0, na frente "IA e provedores". |
| R-09 | **Cláusula 1.7 ("Competition") do EULA do SDK do MSFS cita "AI or machine learning".** Texto lido pelo arquiteto-chefe em 2026-12-07 em `https://docs.flightsimulator.com/html/Introduction/SDK_EULA.htm` (sem data de versão; rodapé ©2023): proíbe usar o Software (o SDK), "including any of its components", para desenvolver simulador concorrente "or for the purpose of competitive benchmarking, competitive analysis, AI or machine learning, or intelligence gathering". A finalidade declarada do SDK (cláusula 1.1) é desenvolver add-ons do MSFS. **Ambíguo:** a leitura mais direta mira treinar/desenvolver IA com o SDK ou seus dados; o texto não diz se um add-on que usa a biblioteca SimConnect e envia dados do voo a um modelo de linguagem está coberto. Não é parecer jurídico. | **Aberto — decisão do proprietário** | Mitigações de projeto já previstas: nada do simulador é usado para treinar modelos; a IA só formula fraseologia a partir do estado montado pelo motor; preferir provedores e configurações sem retenção para treino. Ação: o proprietário avalia o risco (eventualmente consultando a Microsoft no fórum oficial de desenvolvedores). Afeta R05 e R01. |
| R-10 | **Contrato de licença do jogo MSFS 2020 (varejo, Store/Steam) não localizado.** A frente R02 não o encontrou online; sem ele, a leitura de arquivos do jogo tem legalidade indeterminada. | Aberto | O proprietário lê o contrato exibido na própria instalação/loja. Até lá, só metadados JSON/XML são lidos; BGL não (ver R02). |
| R-08 | **Ambiente Cloud não acessa o MSFS local.** Testes reais de SimConnect, extração, áudio e cockpit exigem sessão local no computador com o simulador. | Conhecido (pre-flight, seção 4) | Planejar as fases separando o que é testável com mocks do que exige o simulador. |

## B. Riscos da v0.1 (2026-12-25)

Os números R-01 a R-10 estão na seção A.

| ID | Risco | Consequência | O que reduz | Próximo passo / dono |
|---|---|---|---|---|
| R-11 | **MSFS 2020 real não verificado.** A ligação só foi testada com uma `SimConnect.dll` falsa, feita a partir da documentação. Partes do formato dos dados de aeroporto estão marcadas no código como não confirmadas. | Pode não ligar, mostrar valores errados ou não montar o mapa do aeroporto | Tamanhos conferidos antes de ler; variável recusada não derruba as outras; `--msfs-report` só escuta | `atc-ai --msfs-report` e o roteiro `docs/validation/MSFS_LIVE_CHECKLIST.md`, num computador com o simulador |
| R-12 | **Reconhecedor de português com licença não comercial** (CC BY-NC 4.0). | Não pode haver uso comercial do modelo; limita a licença e a distribuição futuras | Não vai no pacote nem no repositório: o usuário baixa. O inglês não depende dele | **Proprietário** decide: aceitar, trocar pelo Whisper base (acerta menos, ADR-0021) ou lançar só com inglês |
| R-13 | **Canais de 8,33 kHz não conferidos** (ex.: 118.005) no simulador e em aviões de terceiros. | Frequência lida ou sintonizada errada; o controlador pode não responder | A frequência aceita várias unidades e os valores absurdos são descartados | Passo 4 do roteiro |
| R-14 | **Fraseologia FAA e DECEA não conferida** com os manuais vigentes (V05-04). | O usuário pode aprender uma frase errada | O programa é só para simulação; os testes fixam o texto atual | Conferir com as edições vigentes antes de lançar |
| R-15 | **Voz humana não testada.** Todas as medições usaram voz sintética. Com ela, o voo em português ainda não chega ao fim (ver `STATUS.md`). | Sotaque, ruído e microfone podem piorar muito o acerto | Número duvidoso nunca vale como cotejamento completo; tudo funciona por texto | Teste com pessoas, nos dois idiomas |
| R-16 | **IA real nunca chamada.** Só respostas gravadas. | Erro de formato, demora acima de 4 s ou custo inesperado | Vem desligada; prazo, pausa após 3 falhas e conferência de cada frase; há sempre a frase pronta | Teste com uma chave do usuário, com o consentimento dele |
| R-17 | **Executáveis comuns guardam o caminho da pasta do usuário.** Visto em `target/release/atc-ai.exe` em 2026-12-25. | Divulgar esses arquivos mostraria o nome de usuário do Windows | `tools/package.ps1` compila sem os caminhos e recusa o pacote se achar algum | Distribuir **só** o zip gerado pelo script |
| R-18 | **Programa sem assinatura digital.** | O Windows ou o antivírus pode alertar ou bloquear | O script mostra o SHA-256 do zip | Proprietário decide se vale pagar por um certificado |
| R-19 | **Licença de modelo OpenRAIL** (Supertonic 2) traz restrições de uso, ainda não lidas por inteiro. | Alguma restrição pode atingir o projeto | Baixado pelo usuário | Proprietário lê o texto na página do modelo |

## C. Perguntas técnicas da Fase 0

As respostas da pesquisa estão em `docs/research/` e nas ADRs. Continuam dependendo do simulador real: Q-01, Q-02, Q-14 e Q-15. Q-07 (demora da voz) e Q-08 (acerto) têm medição com voz sintética no ADR-0021. Q-11 foi decidida no ADR-0024. Q-13 aguarda o proprietário.

| ID | Pergunta | Frente |
|---|---|---|
| Q-01 | O SimConnect Facilities do MSFS 2020 entrega tudo o que é necessário (frequências, TAXI_POINT/TAXI_PATH/TAXI_NAME/TAXI_PARKING, hold short, procedimentos)? Em que versão do simulador/SDK cada item ficou disponível? | SimConnect e SDK |
| Q-02 | Quais SimVars de rádio (COM ACTIVE FREQ IDENT/TYPE, COM RECEIVE/TRANSMIT, etc.) funcionam de fato no MSFS 2020 e em aeronaves de terceiros? | SimConnect e SDK |
| Q-03 | Como identificar qual pacote prevalece quando um addon substitui um aeroporto padrão? Existe forma sustentável sem engenharia reversa de BGL? Quais são os riscos e permissões? | Extração de conteúdo |
| Q-04 | Como localizar a instalação e os pacotes nas diferentes modalidades (Microsoft Store, Steam, caminho personalizado)? | Extração de conteúdo |
| Q-05 | O MSFS 2020 expõe limites de setores/espaço aéreo suficientes para a lógica de Center/Approach? Se não, qual alternativa respeita o ADR-0001? | Arquitetura ATC |
| Q-06 | É permitido e tecnicamente adequado usar a assinatura Claude Pro (Claude Code CLI headless / Agent SDK) como backend de um aplicativo local próprio? Quais limites de uso, latência e riscos contratuais? Responder às dez perguntas da seção 8.1 do master prompt com a documentação oficial atual. | IA e provedores |
| Q-07 | A latência ponta a ponta (STT → IA → TTS) é aceitável para comunicação por rádio com cada opção de provedor? | IA / áudio |
| Q-08 | Quais motores de STT/TTS têm bom desempenho em fraseologia aeronáutica em inglês e português, rodando ao lado do simulador, e com licença compatível? | Áudio |
| Q-09 | Quais provedores de tráfego real têm API oficial e termos que permitem este uso? Qual função de AI Objects do SimConnect representa melhor aeronaves externas? Como evitar duplicar o tráfego nativo? | Tráfego |
| Q-10 | Quais fontes de cartas permitem exibição ou link em um aplicativo próprio (AISWEB, Navigraph, FAA) e em que condições? | Cartas opcionais |
| Q-11 | Qual framework de UI combina melhor com SimConnect gerenciado, atalhos globais/PTT e janela sempre visível? | Windows/UI |
| Q-12 | Quanta documentação do SDK vale só para o MSFS 2024? Toda referência deve ter a versão conferida. | Todas |
| Q-13 | Navdata de terceiros instalado como pacote do simulador (ex.: Navigraph) conta como "dado do simulador"? É conteúdo que o MSFS de fato carrega, mas é dado real de AIRAC. Proposta da R02: aceitar com rótulo `TERCEIROS_NO_SIMULADOR`. | Proprietário (ADR) |
| Q-15 | Grafo de táxi (R03): sinal e eixos de `BIAS_X`/`BIAS_Z`; se `START`/`END` de `TAXI_PATH` indexam um espaço único de pontos e estacionamentos ou arrays separados (no 2024 o `END` de caminhos `PARKING` aponta para estacionamento); semântica de `ORIENTATION` e de `WIDTH`/`WEIGHT` iguais a zero. Bloqueia o desenho final do grafo. | Teste no simulador real (Fase 1, junto do teste de viabilidade do ADR-0014) |
| Q-14 | `RequestFacilitiesList` devolve hoje a lista mundial completa (~40.000 aeroportos) ou ainda o bug de ~1.243 repetidos (relatos até mai/2023)? `RequestFacilityData` responde para aeroportos fora da área carregada? Os dados refletem o addon ativo, inclusive protegido? | Teste no simulador real (Fase 1/2) |

## D. Dependências externas

SDK do MSFS 2020 (SimConnect); API da Anthropic, opcional; Slint; sherpa-onnx, ONNX Runtime e os modelos de voz; bibliotecas Rust; skill Ponytail (MIT). Licenças em `THIRD_PARTY_NOTICES.md`. Fontes de tráfego e de cartas só entram nas Fases 6 e 8.
