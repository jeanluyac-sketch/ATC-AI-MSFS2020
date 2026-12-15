MASTER PROMPT — PROJETO DE UM CONTROLADOR DE TRÁFEGO AÉREO INTELIGENTE PARA MICROSOFT FLIGHT SIMULATOR 2020
1. SUA MISSÃO
Quero que você atue como um arquiteto-chefe de software, engenheiro de sistemas aeronáuticos, especialista em Microsoft Flight Simulator SDK/SimConnect, engenheiro de inteligência artificial e especialista em processamento de áudio e reconhecimento de voz.
Sua missão é elaborar a documentação técnica completa para a criação de um aplicativo Windows que funcione paralelamente ao Microsoft Flight Simulator 2020, oferecendo uma simulação avançada e realista de controle de tráfego aéreo (ATC), além de um copiloto virtual baseado em inteligência artificial.
Este projeto será desenvolvido posteriormente com auxílio de Claude Opus 5.5, preferencialmente, e/ou Claude Sonnet 5.5. Sua responsabilidade nesta etapa é atuar como arquiteto-chefe, descritor técnico e orquestrador do projeto: investigar, especificar, dividir o trabalho, coordenar agentes especializados, consolidar resultados e produzir uma documentação coerente que permita implementar o software em etapas.
Você NÃO deverá começar programando o aplicativo. Sua responsabilidade agora é projetar integralmente o sistema, investigar as tecnologias necessárias, tomar decisões arquiteturais fundamentadas e produzir a documentação e os planos de trabalho necessários para que os agentes de implementação possam construir o produto posteriormente.
PRINCÍPIO FUNDAMENTAL: AMBICIOSO
Quero um projeto AMBICIOSO.
Não quero uma implementação simplificada de um chatbot que responde a perguntas sobre aviação. Quero uma simulação completa de controle de tráfego aéreo, com diferentes estações, frequências, controladores, procedimentos, tráfego, operações aeroportuárias e comunicação aeronáutica realista.
Explore todas as possibilidades técnicas disponíveis, inclusive aquelas que exijam combinar diferentes tecnologias, bibliotecas, APIs, bancos de dados, modelos de IA e mecanismos de integração.
Não limite o projeto ao que seria mais simples de implementar.
Entretanto, ambição não significa ignorar limitações técnicas. Toda funcionalidade deverá ter sua viabilidade investigada, suas dependências identificadas e suas limitações documentadas. Quando algo não for possível diretamente, procure alternativas tecnicamente viáveis. Não apresente hipóteses como funcionalidades comprovadas.
---
2. VISÃO GERAL DO PRODUTO E CONTEXTO DE USO
O aplicativo será um controlador de tráfego aéreo virtual que funcionará em paralelo ao Microsoft Flight Simulator 2020.
A conexão com o simulador deverá acontecer prioritariamente por meio do Microsoft SimConnect SDK.
O programa será desenvolvido inicialmente para uso estritamente pessoal e privado. Não pretendo publicá-lo, comercializá-lo, distribuí-lo ou oferecê-lo como serviço a terceiros. O objetivo é utilizá-lo no meu próprio computador, durante minhas sessões no Microsoft Flight Simulator 2020.
Essa condição é relevante principalmente para a investigação das alternativas de uso de serviços de IA já assinados pelo usuário. Minha preferência é aproveitar a assinatura Claude Pro que já possuo, sem contratar separadamente uma chave de API ou pagar por consumo de API, sempre que existir um caminho tecnicamente funcional e permitido pelo provedor para esse uso pessoal.
O caráter pessoal do projeto deve ser considerado na análise de licenciamento, autenticação e arquitetura, mas não deve ser tratado como autorização automática para contornar termos de uso, mecanismos de autenticação ou restrições do provedor. Investigue as opções reais, inclusive as ferramentas oficiais de linha de comando e SDKs, e informe com clareza o que pode ou não ser feito.
O aplicativo deverá:
Ler continuamente as informações da aeronave do usuário.
Identificar o aeroporto e o espaço aéreo representados pelo simulador em que ela está operando.
Identificar as frequências de comunicação configuradas nos rádios do avião.
Identificar qual estação de controle corresponde à frequência selecionada, utilizando os dados do próprio simulador.
Simular diferentes controladores de tráfego aéreo.
Conduzir o piloto durante todas as fases do voo.
Utilizar como fonte de verdade operacional os dados efetivamente presentes no Microsoft Flight Simulator 2020 e nos cenários/addons instalados e ativos.
Consultar cartas aeronáuticas externas apenas como funcionalidade opcional, sem permitir que elas substituam ou complementem silenciosamente os dados operacionais do simulador.
Oferecer comunicação por voz usando STT e TTS.
Disponibilizar um copiloto virtual independente.
Opcionalmente, ler e injetar tráfego aéreo personalizado no simulador.
Permitir utilizar modelos de inteligência artificial por API, modelos locais e, prioritariamente, integrações oficialmente permitidas com serviços de IA que o usuário já assina.
O objetivo é criar uma alternativa própria a soluções comerciais como SayIntentions.ai e BeyondATC, sem depender obrigatoriamente de uma assinatura mensal dessas plataformas.
Referências:
SayIntentions.ai: https://sayintentions.ai/
BeyondATC: https://www.beyondatc.net/
Estude essas soluções como referências funcionais. Não copie seus elementos proprietários. Identifique o que fazem bem, suas funcionalidades e o que poderíamos implementar ou melhorar.
---
3. ARQUITETURA DE INTEGRAÇÃO COM O MICROSOFT FLIGHT SIMULATOR
Esta é uma das partes mais importantes do projeto.
O programa deverá funcionar como uma aplicação independente do Windows, executada simultaneamente ao simulador.
3.1. SimConnect
Utilize o SimConnect como principal mecanismo de comunicação com o Microsoft Flight Simulator 2020.
Investigue detalhadamente a documentação oficial:
https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/SimConnect_SDK.htm
Considere a utilização de uma aplicação externa (out-of-process), preferencialmente com acesso gerenciado por C#/.NET, caso essa seja a arquitetura mais adequada.
O programa deverá manter uma conexão persistente com o simulador e monitorar os dados em intervalos adequados, sem prejudicar o desempenho do jogo.
Investigue todas as Simulation Variables, Events, Facilities e funções do SimConnect necessárias.
3.2. Informações da aeronave
O sistema deverá conseguir obter, quando disponíveis:
Latitude e longitude.
Altitude indicada e altitude verdadeira.
Altitude acima do solo.
Velocidade indicada (IAS).
Velocidade verdadeira (TAS).
Ground Speed.
Heading magnético e verdadeiro.
Track.
Razão de subida e descida.
Pitch, roll e yaw.
Posição das superfícies de controle, quando relevante.
Estado de motores.
Estado dos trens de pouso.
Flaps.
Peso e parâmetros relevantes da aeronave, quando disponíveis.
Identificação da aeronave.
Matrícula e callsign, conforme disponíveis.
Plano de voo ativo.
Aeroporto de origem e destino, quando identificáveis.
Posição relativa às pistas, taxiways e demais instalações aeroportuárias.
Estado de solo ou voo.
Estado dos sistemas de rádio.
Não presuma que todas as aeronaves disponibilizam os mesmos dados. Estabeleça um mecanismo de descoberta de capacidades e compatibilidade.
3.3. Leitura dos rádios e frequências
Esta funcionalidade é absolutamente fundamental.
O software deverá ler os dados dos rádios COM do avião.
Investigue especialmente:
COM ACTIVE FREQUENCY.
COM STANDBY FREQUENCY.
COM ACTIVE FREQ IDENT.
COM ACTIVE FREQ TYPE.
COM ACTIVE DISTANCE.
COM ACTIVE BEARING.
COM RECEIVE.
COM TRANSMIT.
Seleção de COM1 ou COM2 para transmissão.
Outros SimVars e eventos relacionados aos equipamentos de rádio.
A documentação de referência:
https://docs.flightsimulator.com/html/Programming_Tools/SimVars/Aircraft_SimVars/Aircraft_RadioNavigation_Variables.htm
O funcionamento esperado é:
O jogador configura a frequência do rádio diretamente dentro do cockpit do avião.
O aplicativo detecta a frequência e identifica qual estação corresponde àquela comunicação.
Por exemplo:
O piloto seleciona a frequência de Ground.
O aplicativo identifica que a estação é Ground do aeroporto atual.
A comunicação passa a ser direcionada ao controlador Ground.
Ao trocar para Tower, o sistema passa a conversar com a Tower.
Ao receber instrução de contato com Departure, o aplicativo deverá reconhecer a nova frequência quando o piloto fizer a troca no simulador.
O aplicativo não deve criar uma frequência arbitrária para satisfazer uma solicitação do jogador.
A associação entre frequência, aeroporto, setor, tipo de serviço e controlador deverá ser fundamentada nos dados do próprio simulador.
Não considere que uma frequência, isoladamente, identifica uma estação de forma global e inequívoca. Existem frequências reutilizadas em diferentes localidades. Desenvolva um mecanismo de resolução que também considere posição geográfica, aeroporto, setor de controle, altitude, alcance de rádio, identidade da estação e informações das instalações do simulador.
Quando não for possível identificar uma estação com segurança, o sistema deverá reconhecer essa incerteza, em vez de inventar um controlador.
O aplicativo deverá distinguir os conceitos de frequência ativa, frequência em espera, rádio selecionado para transmissão e rádio efetivamente apto a receber comunicações.
Investigue quais desses estados são efetivamente disponibilizados pelo SimConnect e quais exigiriam alguma configuração adicional.
3.4. Leitura das instalações aeroportuárias
O sistema deverá consultar os dados aeroportuários disponíveis no próprio simulador.
Investigue detalhadamente as funções de Facilities do SimConnect.
Quero que o aplicativo consiga consultar, na medida em que estejam presentes nos dados carregados pelo MSFS:
Aeroportos.
Pistas.
Cabeceiras.
Frequências.
Pontos de táxi.
Caminhos de táxi.
Nomes das taxiways.
Pontos de espera.
Hold short.
Estacionamentos.
Gates.
Runways.
Aproximações e procedimentos que efetivamente existam nos dados do simulador.
Outras informações disponíveis no cenário instalado.
Investigue especialmente os elementos TAXI_POINT, TAXI_PATH, TAXI_NAME e TAXI_PARKING.
Documentação:
https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Facilities/SimConnect_AddToFacilityDefinition.htm
O objetivo é construir uma representação computacional do aeroporto que corresponda ao cenário efetivamente instalado, ativo e carregado no simulador.
A fonte de verdade deverá ser o Microsoft Flight Simulator 2020 e o conteúdo que ele efetivamente utiliza: cenário padrão, pacotes oficiais e addons instalados/ativos. Não quero que o sistema use um aeroporto genérico da internet para completar ou corrigir o aeroporto representado no jogo.
Investigue como identificar aeroportos modificados por addons, versões diferentes de cenários, prioridades de pacotes e aeroportos que tenham dados incompletos.
Se a consulta direta pelo SimConnect não fornecer todos os dados necessários, investigue alternativas envolvendo SDK, Virtual File System, arquivos e metadados dos pacotes instalados, dados de cenário e outras soluções tecnicamente sustentáveis.
Não presuma que seja necessário ou seguro fazer engenharia reversa de arquivos BGL. Explique as alternativas, permissões, limitações e riscos.
3.5. Exportação e inventário dos dados do simulador
Considere seriamente a criação de uma ferramenta de preparação, independente ou integrada ao aplicativo, que faça uma varredura dos dados disponíveis no MSFS 2020 e gere um banco de dados local próprio do programa.
Não há problema se o usuário precisar executar uma etapa extra antes de usar o ATC, como selecionar a instalação do simulador, localizar os pacotes, executar um processo de leitura/exportação e gerar um banco de dados. A fidelidade ao conteúdo do simulador é mais importante do que eliminar essa etapa.
Investigue um processo capaz de:
Identificar a instalação do MSFS 2020 e seus diretórios relevantes, respeitando as diferentes modalidades de instalação.
Identificar os pacotes oficiais e de terceiros instalados.
Identificar os cenários ativos e, quando possível, a ordem/prioridade de carregamento.
Extrair ou consultar os dados aeroportuários e de navegação disponíveis no simulador.
Gerar uma base de dados local normalizada.
Registrar a origem de cada informação: pacote, arquivo, aeroporto, versão, data de extração e demais metadados disponíveis.
Detectar alterações nos pacotes e permitir reconstruir ou atualizar o banco.
Identificar conflitos entre cenário padrão e addons.
Marcar dados indisponíveis, incompletos ou impossíveis de extrair.
O banco deverá representar o conteúdo instalado no simulador, e não uma representação idealizada do mundo real.
Estabeleça uma estratégia para garantir que, quando um addon substituir um aeroporto padrão, o aplicativo utilize os dados correspondentes ao cenário efetivamente ativo no jogo, e não uma versão antiga ou sobreposta.
Se não for possível detectar automaticamente qual pacote prevaleceu em determinado aeroporto, crie um procedimento de confirmação ou diagnóstico para o usuário. Não escolha silenciosamente uma fonte arbitrária.
---
4. SISTEMA ATC — CONTROLADOR DE TRÁFEGO AÉREO
Este será o núcleo do produto.
O sistema deverá implementar uma estrutura de controle de tráfego aéreo com diferentes estações e controladores, responsáveis por etapas específicas da operação.
Não quero um único agente que apenas troque de personalidade conforme a fase do voo.
Quero uma arquitetura de controladores com responsabilidades próprias, estados definidos e mecanismos de transferência de comunicação (handoff).
4.1. Estrutura dos controladores
Projete, no mínimo, os seguintes controladores:
Clearance Delivery
Responsável pelas autorizações de voo IFR, conforme aplicável:
Autorização de rota.
SID, somente se estiver presente nos dados relevantes do simulador ou tiver sido selecionada/confirmada por fonte externa opcional nos limites definidos neste documento.
Altitude inicial autorizada.
Código transponder.
Frequência de partida.
Instruções complementares.
Ground Control
Responsável pelas operações em solo:
Pushback, quando aplicável.
Táxi.
Instruções de circulação.
Identificação de taxiways.
Hold short.
Travessia de pistas.
Direcionamento para pontos de espera.
Direcionamento para estacionamento.
Tower Control
Responsável pelas operações na pista:
Autorização para alinhamento.
Autorização de decolagem.
Controle de tráfego no circuito.
Separação de aeronaves.
Autorização de pouso.
Arremetida.
Coordenação com Departure e Ground.
Departure Control
Responsável pela saída da área terminal:
Instruções de decolagem e subida.
Vetoração.
Transição para altitude autorizada.
SID, quando houver dados correspondentes disponíveis e aplicáveis.
Transferência ao controle de área.
Center / Area Control
Responsável pelo voo em rota:
Controle de cruzeiro.
Gerenciamento de setores.
Instruções de altitude.
Mudanças de nível.
Vetoração.
Separação de tráfego.
Transferências entre setores e centros.
Comunicação com outros controladores.
Approach Control
Responsável pela chegada e aproximação:
Descidas.
STAR, quando houver dados correspondentes disponíveis e aplicáveis.
Vetoração radar.
Interceptação de procedimentos.
Aproximação ILS, RNAV, VOR e outros procedimentos compatíveis com os dados e equipamentos disponíveis no simulador.
Sequenciamento de tráfego.
Instruções de velocidade.
Transferência para Tower.
Arrival / Terminal Control
Investigue se é conveniente separar Arrival de Approach, considerando as diferenças operacionais entre regiões e estruturas de espaço aéreo.
Ground após o pouso
Após a aeronave sair da pista, o sistema deverá transferir a comunicação para Ground e conduzir o jogador até seu estacionamento final.
A lista não é necessariamente exaustiva. Identifique outras estações relevantes e proponha a arquitetura mais realista.
4.2. Transferência entre controladores
O sistema deverá implementar uma máquina de estados que determine qual controlador é responsável pela aeronave em cada momento.
Essa decisão deverá considerar:
Posição.
Altitude.
Fase do voo.
Aeroporto.
Plano de voo.
Espaço aéreo representado nos dados disponíveis do simulador.
Frequência selecionada.
Instruções de transferência.
Respostas do piloto.
Exemplo:
O jogador está no solo e conversa com Ground.
Ground instrui a prosseguir até determinado ponto de espera.
Tower assume a comunicação após a troca de frequência.
Tower autoriza o alinhamento e a decolagem.
Departure assume após o handoff.
Center assume na saída da área terminal.
Durante o voo, diferentes setores de Center podem assumir.
Approach assume na chegada.
Tower assume na aproximação final.
Ground assume após a liberação da pista.
O sistema não deve trocar arbitrariamente de estação.
O controlador que está sendo utilizado deve respeitar a lógica de comunicação aeronáutica.
Quero que o aplicativo acompanhe a frequência configurada no avião e respeite as instruções de handoff.
Se o piloto não realizar a troca de frequência, o programa não deverá simplesmente ignorar isso e continuar simulando outra estação.
4.3. Fraseologia aeronáutica
A comunicação deverá ser baseada em fraseologia realista.
Investigue a documentação oficial aplicável:
ICAO.
ICAO Doc 4444.
ICAO Annex 10.
Documentação FAA, especialmente JO 7110.65.
Documentação operacional brasileira do DECEA.
Publicações AIP aplicáveis.
Implemente suporte regional e linguístico.
O sistema deverá permitir selecionar, conforme a localidade e as regras operacionais:
Inglês aeronáutico.
Português aeronáutico brasileiro.
Outros idiomas ou variantes regionais, quando viáveis.
Não quero respostas genéricas de chatbot.
Quero comunicações que respeitem a fraseologia, a ordem de informações, os readbacks e a terminologia adequada.
O controlador deverá compreender transmissões como:
Solicitações de autorização.
Solicitações de taxi.
Solicitações de decolagem.
Reportes de posição.
Confirmações de altitude.
Solicitações de descida.
Readbacks.
Solicitações de vetoração.
Solicitações de aproximação.
Comunicação de emergência.
Solicitação de repetição.
Correção de readback incorreto.
A IA deverá saber quando uma resposta é operacionalmente permitida e quando precisa solicitar esclarecimento.
Uma regra essencial: nunca inventar uma autorização aeronáutica, frequência, altitude, rota, pista ou procedimento que não esteja fundamentado nos dados do simulador, no estado atual da operação e nas regras determinísticas do aplicativo.
---
5. SISTEMA DE TÁXI E NAVEGAÇÃO NO SOLO
Quero atenção especial a esta funcionalidade.
O controlador deverá conhecer a estrutura do aeroporto que está sendo utilizado no MSFS.
A partir dos dados obtidos do próprio simulador, construa um modelo de grafo das vias de circulação.
Esse modelo deverá representar, quando constarem no cenário:
Nós de táxi.
Segmentos de taxiway.
Interseções.
Hold short.
Pistas.
Pontos de estacionamento.
Gates.
Entradas e saídas de pista.
Caminhos fechados ou restrições, quando representados.
Investigue algoritmos de roteamento, como Dijkstra e A*, para calcular trajetos adequados.
O aplicativo deverá conhecer a posição atual da aeronave e seu destino.
Exemplo:
O jogador está estacionado no Gate 12 e precisa realizar uma decolagem pela pista 10.
O controlador deverá calcular uma rota válida e transmitir algo como:
"Taxi to holding point runway one zero via taxiway Alpha, Bravo, hold short runway one zero."
O sistema deverá verificar o progresso do táxi em tempo real e orientar o jogador.
Se o piloto pegar uma taxiway errada, parar em local indevido ou ultrapassar um ponto de espera, o controlador deverá identificar a situação.
Também deverá ser capaz de fornecer progressive taxi, quando a funcionalidade for habilitada.
Investigue como lidar com:
Taxiways sem identificação.
Dados incompletos.
Interseções complexas.
Aeroportos com múltiplas pistas.
Aeronaves grandes.
Restrições de largura e peso, se os dados necessários estiverem disponíveis.
Vias fechadas, quando essa informação constar no cenário ou em estado operacional aplicável.
Cenários de terceiros.
Divergências entre o conteúdo do cenário e cartas externas.
A orientação deverá ser fundamentada no grafo extraído do simulador, não em interpretação livre de uma IA nem em um mapa genérico da internet.
Se uma taxiway, ponto de espera ou ligação não existir nos dados do simulador, o sistema não deverá inventá-la com base em uma carta real. Deverá indicar que a informação não está disponível e utilizar uma alternativa segura dentro dos dados existentes, ou declarar que não consegue calcular a rota.
---
6. BANCO DE DADOS DO SIMULADOR E CARTAS AERONÁUTICAS OPCIONAIS
Esta seção define uma das decisões centrais do projeto:
O banco de dados operacional do ATC deverá ser 100% derivado do conteúdo efetivamente disponível no Microsoft Flight Simulator 2020 e nos pacotes/cenários instalados e ativos.
Não quero que o ATC utilize bases aeronáuticas do mundo real para preencher lacunas do simulador, corrigir informações do jogo ou substituir dados ausentes.
A prioridade absoluta é reproduzir fielmente o ambiente que o usuário está simulando, e não representar necessariamente a realidade aeronáutica atual.
6.1. Fonte única de verdade operacional
O banco de dados utilizado pelo motor ATC, pelo sistema de táxi, pelo resolvedor de frequências e pelos demais componentes operacionais deverá ser originado do MSFS 2020.
Investigue como obter do simulador, direta ou indiretamente:
Aeroportos presentes no mundo do MSFS.
Indicadores e identificadores usados pelo simulador.
Coordenadas e elevação existentes nos dados do jogo.
Pistas e cabeceiras.
Dimensões e orientações, quando disponíveis.
Frequências de comunicação presentes no simulador.
Auxílios à navegação presentes no simulador.
Pontos de navegação e aerovias, quando representados.
SID, STAR e procedimentos de aproximação, quando presentes nos dados do simulador.
Taxiways, taxi points e taxi paths.
Estacionamentos e gates.
Dados de cenário e demais instalações aeroportuárias.
Outros elementos necessários à simulação ATC que estejam efetivamente contidos no MSFS.
Investigue todas as fontes internas do simulador que possam fornecer essas informações: SimConnect Facilities, SDK, Virtual File System, pacotes instalados, metadados, arquivos de cenário e mecanismos oficiais de leitura/exportação.
Não presuma que o SimConnect, isoladamente, disponibilize absolutamente todos os dados. Se for necessário combinar SimConnect com leitura dos pacotes instalados ou um processo de exportação, projete essa solução.
6.2. Regra de não complementação por dados do mundo real
Exemplo fundamental:
Se um aeroporto real possui uma frequência, taxiway, procedimento, auxílio à navegação ou informação operacional que não existe no conteúdo do aeroporto instalado no MSFS, o ATC deverá considerar essa informação indisponível no ambiente simulado.
Não deverá buscar automaticamente a informação real na internet para completar a base.
Da mesma forma, se o MSFS tiver dados diferentes dos dados aeronáuticos atuais do mundo real, a aplicação deverá preservar os dados do simulador na camada operacional.
A regra é:
Dado presente no simulador: pode ser utilizado pelo motor ATC.
Dado ausente no simulador: não deve ser inventado nem preenchido por fonte externa.
Dado divergente entre simulador e mundo real: prevalece o dado do simulador para a operação dentro do jogo.
Dado de carta externa: pode ser mostrado em um recurso opcional e separado, mas não deve alterar silenciosamente o banco operacional do ATC.
Essa separação deve existir também na arquitetura, nos tipos de dados, nas APIs internas e na interface.
6.3. Exportação e inventário do conteúdo do MSFS
Considere seriamente a criação de uma ferramenta de preparação, independente ou integrada ao aplicativo, que faça uma varredura dos dados disponíveis no MSFS 2020 e gere um banco de dados local próprio do programa.
Não há problema se o usuário precisar executar uma etapa extra antes de usar o ATC, como selecionar a instalação do simulador, localizar os pacotes, executar um processo de leitura/exportação e gerar um banco de dados. A fidelidade ao conteúdo do simulador é mais importante do que eliminar essa etapa.
Investigue um processo capaz de:
Identificar a instalação do MSFS 2020 e seus diretórios relevantes, respeitando as diferentes modalidades de instalação.
Identificar os pacotes oficiais e de terceiros instalados.
Identificar os cenários ativos e, quando possível, a ordem/prioridade de carregamento.
Extrair ou consultar os dados aeroportuários e de navegação disponíveis no simulador.
Gerar uma base de dados local normalizada.
Registrar a origem de cada informação: pacote, arquivo, aeroporto, versão, data de extração e demais metadados disponíveis.
Detectar alterações nos pacotes e permitir reconstruir ou atualizar o banco.
Identificar conflitos entre cenário padrão e addons.
Marcar dados indisponíveis, incompletos ou impossíveis de extrair.
Permitir reexportação quando o usuário instalar, remover ou atualizar um cenário.
O banco deverá representar o conteúdo instalado no simulador, e não uma representação idealizada do mundo real.
Estabeleça uma estratégia para garantir que, quando um addon substituir um aeroporto padrão, o aplicativo utilize os dados correspondentes ao cenário efetivamente ativo no jogo, e não uma versão antiga ou sobreposta.
Se não for possível detectar automaticamente qual pacote prevaleceu em determinado aeroporto, crie um procedimento de confirmação ou diagnóstico para o usuário. Não escolha silenciosamente uma fonte arbitrária.
6.4. Cartas aeronáuticas externas — recurso opcional e separado
A consulta de cartas aeronáuticas externas é uma funcionalidade opcional, não uma dependência obrigatória do ATC.
Na prática, o usuário poderá consultar cartas aeronáuticas em um tablet ou em outro dispositivo enquanto joga. Portanto, o aplicativo não precisa obrigatoriamente baixar, armazenar, interpretar ou exibir cartas para que o controlador funcione.
Investigue fontes gratuitas, oficiais e comerciais apenas para avaliar a possibilidade de oferecer, futuramente, uma visualização opcional de cartas ou links de consulta.
Considere especialmente:
DECEA / AISWEB
https://ais.decea.mil.br/
https://documenter.getpostman.com/view/7201070/SzKQyg3H
Navigraph
https://developers.navigraph.com/
Investigue APIs, autenticação, requisitos, licenciamento, disponibilidade de cartas e restrições de uso.
Considere também fontes FAA e outros serviços relevantes.
Entretanto, observe estas regras:
Cartas externas não são a fonte de verdade do ATC.
Dados de cartas externas não devem preencher lacunas do banco do simulador.
Cartas externas não devem substituir dados de pistas, frequências, taxiways ou procedimentos efetivamente utilizados pelo MSFS.
Se houver divergência, a camada operacional do simulador prevalece.
O recurso de cartas deve poder ser completamente desativado sem prejudicar o ATC.
Se a carta externa for exibida, deixe clara sua fonte, data/ciclo e natureza externa ao cenário do MSFS.
6.5. Integridade e rastreabilidade do banco do simulador
O banco deverá apresentar:
Versão do simulador usada na extração.
Data da última extração.
Pacotes analisados.
Versão ou metadados dos pacotes, quando disponíveis.
Fonte interna de cada registro.
Identificação de dados ausentes ou incompletos.
Histórico de atualizações.
Verificação de integridade.
Mecanismo de sincronização e reexportação.
O aplicativo deverá detectar alterações nos cenários e informar quando o banco local pode estar desatualizado em relação à instalação atual do MSFS.
---
7. INTELIGÊNCIA ARTIFICIAL — ARQUITETURA DOS AGENTES
O sistema terá dois agentes principais:
ATC AI.
PM AI — Pilot Monitoring.
Eles podem utilizar o mesmo modelo de linguagem ou modelos diferentes.
Entretanto, devem operar como agentes com funções, permissões, contextos e responsabilidades independentes.
Projete uma arquitetura de agentes que permita essa separação.
7.1. ATC AI
Responsável exclusivamente pelas atividades de controle de tráfego aéreo.
Terá acesso ao estado do voo, aos dados aeroportuários extraídos do simulador, às frequências, aos procedimentos disponíveis no cenário, ao estado operacional dos controladores e às informações de tráfego.
Suas respostas devem ser condicionadas ao controlador que está ativo.
Por exemplo, Ground não deve realizar atribuições de Approach.
Center não deve autorizar uma operação de táxi.
Tower não deve assumir indevidamente responsabilidades de Clearance.
O modelo deverá receber um contexto operacional atualizado, mas não deverá ser responsável por inventar ou calcular livremente os dados críticos.
O motor de regras deverá fornecer as informações e ações permitidas.
A IA será responsável pela interpretação da comunicação e pela formulação da resposta em fraseologia apropriada.
7.2. PM AI — Pilot Monitoring
O segundo agente será um copiloto virtual, exercendo a função de PM (Pilot Monitoring).
Sua responsabilidade será auxiliar o piloto na condução do voo.
Quero que ele seja capaz de:
Conversar com o piloto.
Monitorar os dados de voo.
Acompanhar a fase operacional.
Acompanhar as instruções ATC.
Auxiliar na preparação para decolagem.
Monitorar checklists.
Acompanhar configurações da aeronave.
Auxiliar na navegação.
Acompanhar descida e aproximação.
Auxiliar nos procedimentos de pouso.
Verificar readbacks.
Informar desvios.
Consultar os dados disponíveis do cenário.
Fornecer informações operacionais.
Realizar briefing de aproximação, com base nas informações disponíveis e claramente identificadas.
Avisar sobre alterações de frequência.
Auxiliar na comunicação com ATC.
Quero também a possibilidade de ele realizar comunicações com ATC em nome do piloto.
Exemplo:
O piloto diz ao copiloto:
"PM, solicite autorização para iniciar o táxi."
O copiloto interpreta a solicitação, verifica o estado operacional, utiliza o rádio apropriado e envia a transmissão ao controlador Ground.
O ATC recebe a comunicação e responde normalmente.
O PM recebe a resposta e informa o piloto, realizando os readbacks apropriados quando autorizado.
Esse mecanismo deve respeitar a frequência efetivamente selecionada.
O PM não pode conversar diretamente com um controlador de outro setor enquanto o avião está sintonizado em uma frequência diferente.
Projete diferentes níveis de autonomia:
Somente aconselhamento.
Assistência de comunicação.
Execução de tarefas autorizadas do cockpit.
Automação ampliada, caso tecnicamente viável.
O controle dos comandos do avião deve ser separado das funções de comunicação. Não conceda ao PM permissão irrestrita para comandar a aeronave.
Todas as ações delegadas devem possuir limites, registro e possibilidade de interrupção imediata pelo usuário.
7.3. Comunicação entre os agentes
Projete um mecanismo pelo qual ATC e PM compartilhem informações pertinentes ao mesmo voo.
Eles devem conhecer:
Posição.
Fase do voo.
Plano de voo.
Frequência.
Controlador ativo.
Autorizações.
Altitudes.
Restrições.
Procedimentos disponíveis no cenário.
Histórico recente de comunicações.
Entretanto, cada um deverá conservar seu papel e suas permissões.
Não quero que dois modelos conversem desnecessariamente entre si, consumindo tokens.
Utilize um estado centralizado e compartilhado do voo, com eventos e mensagens bem definidos.
A arquitetura deve permitir que ambos utilizem o mesmo modelo sem misturar suas instruções e personalidades.
---
8. UTILIZAÇÃO DE ASSINATURAS DE IA, APIs E MODELOS LOCAIS
Esta é uma das partes absolutamente prioritárias do projeto.
Quero que o programa aproveite, preferencialmente, os serviços de IA que o usuário já possui.
Minha primeira opção é utilizar minha assinatura Claude Pro existente, sem pagar uma chave de API separada, desde que exista uma forma tecnicamente funcional e permitida para uso pessoal neste aplicativo local.
O projeto não será publicado, vendido ou distribuído. Será utilizado somente pelo proprietário em seu próprio computador. Investigue se esse contexto permite ou não o uso pretendido segundo as condições atuais do provedor; não conclua que sim ou que não sem verificar a documentação atual.
Não quero soluções improvisadas que dependam de engenharia reversa de autenticação, captura de cookies, manipulação indevida de tokens de sessão ou métodos incompatíveis com as regras do provedor.
Investigue tecnicamente todas as alternativas, dando prioridade às que permitam aproveitar a assinatura já paga.
8.1. Integração com Claude Pro / Claude Code
Investigue detalhadamente:
Claude Pro.
Claude Code CLI.
Claude Agent SDK, se aplicável.
Modos não interativos/headless oficialmente suportados.
Sessões e gerenciamento de contexto.
Autenticação por assinatura versus autenticação por API.
Limites de uso e rate limits.
Condições de uso pessoal.
Restrições para integração com aplicativos locais de terceiros, ainda que de uso privado.
Possibilidade de invocar o Claude Code como processo externo a partir de um aplicativo Windows.
Possibilidade de enviar uma mensagem, receber uma resposta estruturada e manter o contexto de uma sessão.
Viabilidade de separar as sessões do ATC AI e do PM AI.
Custos adicionais eventualmente envolvidos.
Documentação de referência:
https://code.claude.com/docs/
https://code.claude.com/docs/en/legal-and-compliance
Responda especificamente:
É possível utilizar minha assinatura Claude Pro em uma aplicação Windows própria, de uso pessoal e privado?
É possível chamar o Claude Code CLI de maneira não interativa e receber respostas de forma programática?
Existe um modo oficialmente suportado de enviar uma mensagem, receber uma resposta e controlar o contexto?
Essa utilização é permitida para uma aplicação local pessoal que não será publicada, vendida ou distribuída?
Existem limitações contratuais para transformar o Claude Code em um backend de outro aplicativo, mesmo em uso privado?
É possível manter uma sessão persistente?
Como controlar limites, rate limits, consumo e interrupções?
Quais alternativas oficiais existem dentro do ecossistema Anthropic?
Quais são os riscos técnicos e contratuais de depender desse método?
O que acontece quando a assinatura atinge seus limites de uso?
Não confunda assinatura de chatbot, assinatura de ferramenta CLI, Agent SDK e acesso a API. São produtos e mecanismos diferentes e podem possuir condições de utilização diferentes.
Se o uso de Claude Code/Claude Pro for permitido e tecnicamente adequado, dê preferência a essa opção para reduzir custos recorrentes. Se não for permitido, não tente contornar a restrição: apresente a alternativa mais próxima e explique claramente o motivo.
8.2. Outras assinaturas existentes
Faça investigação equivalente para serviços como:
ChatGPT Plus / Pro e ferramentas oficiais relacionadas, quando aplicável.
Gemini e ferramentas oficiais relacionadas.
Outros provedores que disponibilizem assinaturas com formas oficiais de integração local.
Não presuma que uma assinatura de chatbot permita acesso programático ilimitado ou o uso como backend de outro software.
8.3. API convencional
O programa também deverá aceitar chaves de API dos provedores, como alternativa, não como requisito obrigatório se existir uma solução por assinatura permitida.
Considere:
Anthropic API.
OpenAI API.
Google Gemini API.
DeepSeek API.
Outros provedores relevantes.
Crie uma camada de abstração chamada, por exemplo, AI Provider Manager.
Ela deverá permitir selecionar o provedor e o modelo sem modificar a lógica operacional do ATC ou do PM.
O usuário deverá poder configurar:
Provedor.
Modelo.
API key.
Temperatura.
Limites de resposta.
Parâmetros de inferência.
Timeout.
Tentativas automáticas.
Contexto.
Limites de custo.
Quero poder utilizar um modelo barato para tarefas simples e outro mais avançado para tarefas complexas.
Por exemplo, um modelo econômico para conversas de rotina e interpretação de comandos, e um modelo superior para situações operacionais mais elaboradas.
Investigue também se é necessário utilizar diferentes modelos para ATC e PM.
8.4. Modelos locais
Considere suporte para:
Ollama.
LM Studio.
llama.cpp.
Outros servidores de inferência local.
O usuário deverá poder conectar um modelo local, caso tenha hardware compatível.
Investigue os requisitos de memória, CPU, GPU e VRAM.
8.5. Arquitetura unificada
Quero um sistema em que o usuário consiga alternar entre:
Assinatura oficial, quando permitida.
API.
Modelo local.
A troca deverá ser realizada nas configurações do programa.
A lógica de voo, o banco de dados, o estado do ATC e o PM não devem depender de um provedor específico.
Projete também:
Fallback automático.
Recuperação de falhas.
Limitação de requisições.
Cache.
Controle de custo.
Monitoramento de tokens, quando disponível.
Monitoramento de latência.
Tratamento de rate limits.
Modo sem internet.
Quando todos os modelos estiverem indisponíveis, o sistema deverá possuir mecanismos determinísticos de contingência para não deixar o aplicativo completamente inutilizável.
Produza uma tabela comparativa com as alternativas, custos, limitações, permissões e complexidade de implementação.
Destaque qual opção é a mais recomendada para o cenário específico de uso pessoal descrito neste documento.
---
9. RECONHECIMENTO DE VOZ — SPEECH TO TEXT
A comunicação com o ATC e com o PM será feita principalmente por voz.
O fluxo desejado é:
O usuário pressiona um botão PTT ou utiliza outro mecanismo de ativação.
O sistema captura o áudio do microfone.
O áudio passa pelo mecanismo de Speech-to-Text.
O sistema produz uma transcrição.
A transcrição é encaminhada ao agente correspondente.
O agente interpreta a comunicação considerando o estado atual da operação.
A resposta é encaminhada ao TTS.
O STT deverá reconhecer fraseologia aeronáutica.
Investigue soluções locais e em nuvem, incluindo Whisper, faster-whisper e alternativas atuais.
O sistema deverá permitir configurar:
Dispositivo de entrada.
Idioma.
Sensibilidade.
Push-to-talk.
Voice Activity Detection.
Cancelamento de ruído.
Tratamento de áudio.
Timeout.
Confirmação de transcrição.
Também deverá distinguir a comunicação direcionada ao ATC da comunicação direta com o PM.
Não quero que a IA confunda uma solicitação feita ao copiloto com uma transmissão de rádio.
Projete um mecanismo confiável para seleção do destinatário.
---
10. SÍNTESE DE VOZ — TEXT TO SPEECH
A resposta do controlador e do copiloto deverá ser convertida automaticamente em voz.
Investigue alternativas de TTS:
Locais.
Gratuitas.
Open source.
Comerciais.
APIs de provedores.
Considere Piper, XTTS e outras alternativas tecnicamente adequadas, verificando seu estado atual, compatibilidade e licenciamento.
O sistema deverá permitir:
Diferentes vozes.
Vozes masculinas e femininas.
Diferentes sotaques.
Inglês aeronáutico.
Português brasileiro.
Diferentes perfis de voz para os controladores.
10.1. Vozes individuais dos controladores
Quero que cada estação possa utilizar uma voz diferente.
Exemplo:
Ground possui uma voz.
Tower possui outra.
Departure possui outra.
Center possui outra.
Approach possui outra.
A seleção poderá ser aleatória no início de cada sessão ou configurável pelo usuário.
Entretanto, a voz de determinado controlador deverá permanecer consistente durante sua comunicação com o piloto, evitando que a mesma estação troque de voz a cada frase.
10.2. Efeitos de rádio
Esse detalhe é muito importante para a imersão.
Não quero uma voz de assistente virtual limpa, como se alguém estivesse falando diretamente no microfone.
Quero que o áudio reproduza a sensação de uma transmissão aeronáutica VHF.
Implemente uma cadeia de processamento de áudio que investigue:
Filtragem passa-faixa.
Limitação de frequência.
Compressão dinâmica.
Saturação.
Ruído de rádio.
Interferência.
Estática.
Squelch.
Cortes de transmissão.
Características de modulação de áudio.
Outros efeitos adequados.
O resultado deve lembrar uma transmissão real de rádio aeronáutico, mantendo boa inteligibilidade.
Crie configurações de intensidade dos efeitos.
O áudio de ATC deverá ser diferente do áudio normal do PM.
---
11. REGRAS DE SAÍDA DA IA E CONTROLE DAS RESPOSTAS
Estabeleça regras extremamente rigorosas para as respostas transmitidas pelo rádio.
O controlador ATC deverá responder exclusivamente com sua comunicação aeronáutica.
Exemplo de resposta desejada:
"November one two three alpha bravo, taxi to holding point runway two seven via alpha and bravo, hold short runway two seven."
Não quero:
"Claro! Aqui está sua autorização:"
Não quero:
"Como controlador de tráfego aéreo, informo que..."
Não quero:
"Resposta do controlador:"
Não quero explicações, comentários, marcações, emojis ou informações que não façam parte da transmissão.
O conteúdo apresentado ao usuário como comunicação ATC deverá corresponder exclusivamente à fraseologia transmitida.
Internamente, o sistema poderá utilizar estruturas JSON, metadados, códigos de ação e informações de controle, mas esses elementos não deverão aparecer na comunicação ou no TTS.
Projete um contrato de resposta estruturado, no qual os campos internos sejam separados do texto que efetivamente será transmitido.
Exemplo conceitual:
Identificação do controlador.
Frequência.
Texto de transmissão.
Tipo de resposta.
Ações internas solicitadas.
Próximo estado operacional.
Identificação do destinatário.
Somente o campo de transmissão deverá ser apresentado como fala e transcrição ATC.
Implemente validação de saída, verificação de permissões e filtros de fraseologia.
Se a IA gerar uma resposta incompatível com o estado operacional, a resposta não deverá ser transmitida automaticamente.
---
12. TRÁFEGO AÉREO — LEITURA E INJEÇÃO OPCIONAL
O programa deverá oferecer duas modalidades independentes.
Modo A — Tráfego original do simulador
O usuário mantém o tráfego aéreo nativo do Microsoft Flight Simulator.
O aplicativo deverá investigar os mecanismos do SimConnect que permitem observar e identificar outras aeronaves, quando disponíveis.
O ATC utilizará essas informações para compor o cenário de tráfego e realizar a simulação de controle.
Modo B — Tráfego personalizado
O usuário poderá optar por receber tráfego aéreo externo, obtido por fontes de dados disponíveis na internet.
Investigue possibilidades envolvendo:
Flightradar24.
OpenSky Network.
ADS-B Exchange.
ADS-B.fi.
Outros serviços e provedores de dados de tráfego aéreo.
Investigue APIs oficiais, disponibilidade, autenticação, termos de uso, limites de requisição, cobertura e preços.
Não utilize scraping de páginas, quebra de proteções ou mecanismos de acesso não autorizados.
Caso determinada fonte não disponibilize uma API apropriada ou não permita o uso pretendido, documente isso e proponha outra.
12.1. Funcionamento da injeção
O aplicativo deverá conseguir:
Consultar aeronaves próximas.
Identificar latitude e longitude.
Obter altitude.
Obter heading e velocidade.
Obter callsign e identificação, quando disponíveis.
Identificar a origem dos dados.
Atualizar as posições.
Converter os dados em objetos de aeronaves compatíveis com o MSFS.
Atualizar a movimentação dos objetos injetados.
Investigue as funções de AI Objects do SimConnect, especialmente:
SimConnect_AICreateNonATCAircraft.
SimConnect_AICreateEnrouteATCAircraft.
SimConnect_AICreateParkedATCAircraft.
SimConnect_AISetAircraftFlightPlan.
SimConnect_AIReleaseControl.
SimConnect_AIRemoveObject.
Documentação:
https://docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/SimConnect_API_Reference.htm
Determine qual mecanismo é mais apropriado para representar as aeronaves externas.
A aplicação deverá cuidar de:
Interpolação.
Atualização de posição.
Suavidade de movimento.
Sincronização temporal.
Identificação duplicada.
Aeronaves desaparecidas.
Aeronaves fora da área.
Mapeamento de modelos.
Limites de objetos simultâneos.
Consumo de recursos.
Limpeza de objetos.
Também deverá existir uma proteção para que o tráfego personalizado não seja duplicado com o tráfego nativo.
A injeção precisa ser completamente opcional.
O usuário poderá manter o tráfego nativo, utilizar somente o personalizado ou desativar a injeção.
O sistema deverá separar claramente o provedor de tráfego da lógica do controlador ATC.
---
13. SISTEMA DE CONTROLE OPERACIONAL E REALISMO
Não quero uma IA que simplesmente imagine o que deve acontecer.
O projeto deverá conter um motor operacional determinístico.
Esse motor deverá ser responsável por validar os eventos e as decisões operacionais.
Exemplos:
O avião está no solo?
Está em uma taxiway presente no cenário?
Está na cabeceira?
Está autorizado a cruzar a pista?
Está autorizado a decolar?
Está em aproximação?
Está dentro de um setor representado nos dados disponíveis?
Está na altitude autorizada?
Está na frequência correta?
Existe tráfego conflitante?
Existe restrição operacional?
A IA deverá interpretar o contexto, mas o motor deverá validar o que pode ou não acontecer.
Quero uma arquitetura que combine:
Máquinas de estados.
Sistema de eventos.
Regras operacionais.
Dados do simulador.
Modelos de linguagem.
Gerenciamento de sessões.
Validação de mensagens.
Histórico de comunicação.
Estude a possibilidade de utilizar uma event-driven architecture.
Descreva como o programa deve lidar com situações excepcionais:
Perda de conexão com SimConnect.
Perda de conexão com a internet.
Falha no modelo de IA.
Falha de STT.
Falha de TTS.
Frequência inválida.
Mudança inesperada de aeroporto.
Mudança de aeronave.
Reinicialização do simulador.
Desvio da rota.
Perda de sincronização entre estado real do jogo e estado interno.
Dados ausentes ou inconsistentes no cenário.
Alteração dos pacotes ou addons após a exportação do banco local.
O sistema deve recuperar-se de forma previsível.
---
14. INTERFACE DO USUÁRIO — WINDOWS
O produto deverá possuir uma interface gráfica para Windows.
Investigue qual tecnologia oferece a melhor combinação de desempenho, facilidade de implementação, compatibilidade com SimConnect e manutenção.
Considere C#/.NET, WPF, WinUI 3 e outras opções pertinentes.
A interface deverá permitir visualizar:
Conexão com o simulador.
Estado da aeronave.
Aeroporto atual.
Fase do voo.
Controlador ativo.
Frequência atual.
Frequência em espera.
Transcrições do ATC.
Transcrições do PM.
Estado do STT.
Estado do TTS.
Provedor e modelo de IA.
Tráfego detectado.
Tráfego injetado.
Informações de navegação obtidas do simulador.
Estado e versão do banco de dados extraído do MSFS.
Cartas externas, se o recurso opcional estiver habilitado.
Plano de voo.
Rota de táxi.
Considere também:
Janela sempre visível (always on top).
Segundo monitor.
Atalhos globais.
Push-to-talk.
Janela compacta.
Modo minimizado.
Painel de configurações.
Seleção de vozes.
Seleção de modelos.
Configuração de APIs.
Histórico de voo.
Ferramenta de exportação/atualização do banco do simulador.
Diagnóstico dos pacotes e cenários detectados.
Quero uma interface funcional e discreta, que possa ser utilizada enquanto o jogador está dentro do cockpit.
---
15. ESTRUTURA DO BANCO DE DADOS E PERSISTÊNCIA
Projete um banco de dados local.
Investigue SQLite ou outra tecnologia adequada.
O banco deverá armazenar:
Aeroportos e instalações extraídos do MSFS.
Frequências presentes no simulador.
Dados de navegação presentes no simulador.
Procedimentos presentes no simulador, quando disponíveis.
Metadados dos pacotes e cenários de origem.
Versão do simulador e data de extração.
Metadados de cartas externas opcionais, se o recurso for habilitado.
Informações de tráfego.
Preferências.
Configurações de IA.
Configurações de áudio.
Histórico de voos.
Sessões.
Estados operacionais relevantes.
Registros de erros.
Separe informações permanentes dos dados temporários de cada voo.
Projete os modelos de dados e relacionamentos necessários.
Cada dado operacional deverá possuir metadados suficientes para rastrear sua origem no conteúdo do simulador. Dados externos opcionais devem permanecer em estruturas separadas e claramente identificadas, sem contaminar a camada operacional.
Explique os mecanismos de atualização, reextração e migração do banco.
Não armazene dados licenciados de maneira que viole as condições de seus respectivos provedores.
---
16. SEGURANÇA, CONFIABILIDADE E LIMITAÇÕES
Como o programa simulará funções aeronáuticas, deverá ter regras rigorosas de confiabilidade.
Ele será exclusivamente uma ferramenta de entretenimento e simulação para o Microsoft Flight Simulator. Não deverá ser utilizado para comunicação com aeronaves reais, controle de tráfego aéreo real ou navegação operacional.
Quero que você descreva:
Limites de utilização.
Validação de informações.
Proteção de API keys.
Armazenamento seguro de credenciais.
Logs.
Tratamento de exceções.
Integridade do banco de dados.
Proteção contra instruções maliciosas recebidas por fontes externas.
Prevenção de alucinações.
Auditoria de decisões.
Mecanismo de emergência para interromper os agentes.
Separação entre dados do simulador e dados externos opcionais.
Verificação de integridade e atualidade do banco extraído dos pacotes instalados.
A IA jamais deverá ter autoridade para enviar comandos arbitrários ao simulador.
Defina uma camada de permissões entre a inteligência artificial e as funcionalidades de execução.
---
17. DESEMPENHO E OTIMIZAÇÃO
O aplicativo deverá trabalhar em paralelo com o Microsoft Flight Simulator 2020.
Portanto, desempenho é importante.
Investigue como minimizar:
Consumo de CPU.
Consumo de memória.
Latência de SimConnect.
Requisições desnecessárias.
Consumo de tokens.
Latência de STT.
Latência de TTS.
Processamento redundante.
Atualizações excessivamente frequentes.
O sistema deverá separar tarefas em intervalos adequados.
Por exemplo, os dados de posição podem exigir atualização frequente, enquanto dados aeronáuticos estáticos extraídos dos pacotes não precisam ser consultados continuamente.
Estabeleça prioridades de processamento.
Investigue uma arquitetura eficiente para computadores com recursos limitados, mantendo a possibilidade de utilizar modelos locais quando houver hardware compatível.
---
18. ARQUITETURA MODULAR
Não construa um programa monolítico e desorganizado.
Quero uma arquitetura modular, com responsabilidades claramente separadas.
Proponha módulos como:
SimConnect Bridge.
Aircraft State Monitor.
Radio Frequency Manager.
ATC Station Resolver.
ATC Engine.
ATC Agent.
PM Agent.
AI Provider Manager.
STT Engine.
TTS Engine.
Radio Audio Processor.
Airport Facilities Manager.
Simulator Content Extractor.
Taxiway Graph Engine.
Simulator Database Manager.
Optional Charts Manager.
Traffic Monitor.
External Traffic Provider.
AI Traffic Injector.
Flight Session Manager.
User Interface.
Configuration Manager.
Logging and Diagnostics.
Você poderá modificar, ampliar ou agrupar esses módulos conforme sua análise arquitetural.
Para cada módulo, descreva:
Responsabilidade.
Entradas.
Saídas.
Dependências.
Interfaces.
Eventos.
Dados utilizados.
Tratamento de falhas.
Quero contratos claros de comunicação entre módulos, evitando dependências circulares.
---
19. ESTRATÉGIA DE IMPLEMENTAÇÃO E ORQUESTRAÇÃO MULTIAGENTE
O projeto completo é amplo.
Não quero que você tente produzir toda a especificação detalhada em uma única resposta ou que trate o projeto como uma tarefa monolítica. Quero que você atue como arquiteto-chefe e orquestrador, dividindo o trabalho em etapas e delegando partes bem delimitadas a agentes especializados.
Você poderá utilizar um número adequado de agentes Claude Opus 5.5 e Claude Sonnet 5.5, conforme os recursos de orquestração disponíveis no ambiente.
Dê preferência ao Opus 5.5 para arquitetura central, decisões críticas, revisão técnica e integração final. Utilize Sonnet 5.5 quando for suficiente para pesquisas delimitadas, levantamentos de bibliotecas, documentação de módulos específicos, elaboração de testes ou outras tarefas bem definidas. Não use agentes adicionais sem necessidade: escolha a quantidade conforme a complexidade, dependências e recursos disponíveis.
Se o ambiente permitir execução paralela de agentes, utilize-a para frentes independentes. Se não permitir, organize a execução sequencialmente e produza prompts de delegação que possam ser usados em sessões separadas.
19.1. Papel do Fable como arquiteto-chefe
Você continuará sendo o responsável pelo projeto como um todo.
Suas responsabilidades serão:
Manter a visão global e os requisitos originais.
Dividir o projeto em fases, frentes de pesquisa e pacotes de trabalho.
Definir o escopo exato de cada agente.
Fornecer a cada agente o contexto e os documentos necessários.
Solicitar entregáveis objetivos e verificáveis.
Avaliar criticamente os resultados recebidos.
Identificar contradições entre agentes.
Resolver conflitos arquiteturais ou apresentar decisões para consolidação.
Integrar os resultados em uma documentação única e coerente.
Manter requisitos, interfaces, nomenclaturas e decisões consistentes entre os documentos.
Controlar dependências e impedir que agentes projetem módulos com contratos incompatíveis.
Revisar a documentação final como um todo.
Os agentes especializados não devem alterar unilateralmente a arquitetura global. Eles devem apresentar propostas e justificativas; você, como arquiteto-chefe, será responsável por consolidá-las.
19.2. Frentes de trabalho que podem ser delegadas
Considere dividir o trabalho, conforme necessário, em agentes especializados nas seguintes áreas:
Agente de SimConnect e SDK: leitura de variáveis, eventos, rádios, facilities e objetos de IA.
Agente de extração de conteúdo do simulador: descoberta de pacotes, cenários, arquivos e métodos para exportar os dados efetivamente utilizados pelo MSFS 2020.
Agente de aeroportos e táxi: modelagem de instalações, grafo de taxiways, roteamento e detecção de posição.
Agente de arquitetura ATC: controladores, frequências, handoffs, máquina de estados e fraseologia.
Agente de IA e provedores: Claude Pro/Claude Code, APIs, modelos locais, limites e arquitetura de agentes.
Agente de áudio: STT, TTS, PTT, VAD e efeitos de rádio.
Agente de tráfego: leitura do tráfego nativo, provedores externos e injeção de aeronaves.
Agente de Windows/UI: tecnologia de interface, integração com o sistema operacional e experiência durante o voo.
Agente de dados e persistência: banco local, esquema, atualização, rastreabilidade e migração.
Agente de testes e confiabilidade: testes unitários, integração, simulação, cenários de falha e critérios de aceitação.
Essas frentes são sugestões. Combine ou subdivida conforme necessário.
19.3. Regras para delegação
Cada tarefa delegada deverá conter:
Objetivo e escopo.
Contexto mínimo necessário.
Requisitos relacionados.
Questões específicas que o agente deve responder.
Fontes que deverá consultar.
Entregáveis esperados.
Formato dos documentos.
Interfaces que deverá respeitar.
O que está fora do escopo.
Critérios de aceitação.
Incertezas que deverá registrar.
Evite solicitações vagas como "pesquise SimConnect". Faça perguntas técnicas específicas e exija referências verificáveis.
Agentes que trabalhem em paralelo deverão receber contratos e premissas comuns para evitar divergências.
19.4. Fases e gates de implementação
Desenhe uma estratégia incremental que preserve a arquitetura final.
Como referência:
Fase 0 — Descoberta, arquitetura e especificação
Pesquisa técnica, definição de arquitetura, requisitos, decisões, divisão de agentes e contratos entre módulos.
Fase 1 — Integração básica
Conexão SimConnect, leitura dos dados da aeronave, identificação do aeroporto, leitura de frequências e interface básica.
Fase 2 — Extração dos dados do simulador
Inventário dos pacotes, extração/exportação dos dados aeroportuários e de navegação, banco local e diagnóstico de addons.
Fase 3 — ATC básico
Controladores Ground e Tower, comunicação por STT/TTS, reconhecimento de frequência e fraseologia.
Fase 4 — Táxi inteligente
Consulta das instalações extraídas, construção do grafo e geração de rotas.
Fase 5 — Ciclo completo de voo
Clearance, Departure, Center, Approach, Tower e Ground, com transferências entre controladores.
Fase 6 — Banco operacional completo e cartas opcionais
Ampliação da cobertura de dados presentes no simulador e, separadamente, avaliação do visualizador opcional de cartas externas.
Fase 7 — PM AI
Copiloto virtual, integração com ATC, checklists e comunicação por voz.
Fase 8 — Tráfego
Leitura do tráfego nativo e implementação opcional de injeção personalizada.
Fase 9 — Refinamento
Otimização, vozes, filtros de rádio, configurações, diagnósticos e testes extensivos.
Você pode alterar essa sequência, desde que justifique tecnicamente.
Para cada fase, estabeleça:
Objetivos.
Pré-requisitos.
Módulos envolvidos.
Agentes responsáveis ou frentes de trabalho.
Dependências.
Critérios de aceitação.
Testes.
Entregáveis.
Riscos.
Condições para avançar à fase seguinte.
Não permita que a complexidade das fases avançadas impeça a criação de uma primeira versão funcional. Ao mesmo tempo, não descarte requisitos avançados: documente-os e mantenha-os no roadmap.
19.5. Pacotes de trabalho para agentes de implementação
Além da documentação de arquitetura, produza um plano de execução para Claude Opus 5.5, preferencialmente com tarefas que possam ser entregues a agentes separados.
Para cada fase, forneça:
Um prompt mestre para o agente líder da fase.
Prompts específicos para agentes auxiliares, quando justificável.
Arquivos/documentos que cada agente deve ler.
Arquivos que cada agente poderá criar ou modificar.
Dependências que precisam estar concluídas.
Interfaces que não podem ser alteradas unilateralmente.
Testes que devem ser executados.
Evidências de conclusão esperadas.
Instruções para revisão e integração.
A implementação deverá ocorrer em incrementos pequenos, compiláveis e testáveis. Evite que vários agentes alterem simultaneamente os mesmos arquivos centrais sem coordenação.
---
20. DOCUMENTAÇÃO QUE VOCÊ DEVERÁ PRODUZIR
Não quero apenas um texto explicativo.
Quero documentação técnica que possa ser utilizada diretamente como material de referência pelo Claude Opus 5.5 durante a implementação.
Produza quantos documentos forem necessários.
Como estrutura inicial, considere:
00_MASTER_PROJECT.md
Visão geral, objetivos, escopo, decisões fundamentais e índice de toda a documentação.
01_PRODUCT_REQUIREMENTS.md
Requisitos funcionais e não funcionais.
02_SYSTEM_ARCHITECTURE.md
Arquitetura completa do sistema e seus componentes.
03_SIMCONNECT_INTEGRATION.md
Integração técnica detalhada com o MSFS 2020, incluindo SimVars, Events, Facilities e funções necessárias.
04_SIMULATOR_DATA_EXTRACTION.md
Inventário, extração, exportação e atualização dos dados efetivamente presentes no MSFS 2020 e nos pacotes/cenários instalados.
05_ATC_ENGINE.md
Lógica de controle de tráfego aéreo, controladores e máquinas de estados.
06_RADIO_AND_FREQUENCY_ROUTING.md
Frequências, identificação de estações, rádios, comunicação e handoffs.
07_AIRPORT_AND_TAXIWAY_ENGINE.md
Leitura de instalações, estruturação dos aeroportos e cálculo de rotas de táxi.
08_AI_AGENT_ARCHITECTURE.md
Arquitetura completa do ATC AI e PM AI.
09_AI_PROVIDER_INTEGRATION.md
Integração com assinaturas pessoais oficialmente permitidas, APIs, ferramentas CLI e modelos locais.
10_STT_TTS_AND_AUDIO.md
Reconhecimento de voz, síntese, processamento e efeitos de rádio.
11_OPTIONAL_CHARTS.md
Avaliação e especificação do recurso opcional de cartas externas, com separação explícita da base operacional do simulador.
12_TRAFFIC_SYSTEM.md
Leitura do tráfego nativo e injeção opcional de tráfego externo.
13_DATABASE_AND_DATA_MODELS.md
Banco de dados, estruturas, relacionamentos e persistência.
14_UI_UX.md
Interface e experiência de utilização.
15_SECURITY_AND_RELIABILITY.md
Segurança, confiabilidade, prevenção de alucinações e tratamento de falhas.
16_TESTING_STRATEGY.md
Testes unitários, integração, simulação e critérios de aceitação.
17_IMPLEMENTATION_ROADMAP.md
Plano de desenvolvimento progressivo, fases, gates e dependências.
18_MULTI_AGENT_WORKPLAN.md
Estratégia de orquestração, papéis dos agentes, prompts de delegação, entregáveis e regras de integração.
19_ARCHITECTURAL_DECISIONS.md
Registro das decisões arquiteturais, alternativas consideradas e justificativas.
20_RISKS_AND_OPEN_QUESTIONS.md
Limitações técnicas, riscos, incertezas e itens que exigem decisões posteriores.
Essa lista é uma referência. Amplie-a conforme necessário.
20.1. Diagramas
Sempre que ajudar na compreensão, produza diagramas Mermaid.
Quero:
Diagrama geral de arquitetura.
Diagrama de componentes.
Diagrama de extração/exportação dos dados do simulador.
Fluxograma de comunicação ATC.
Fluxograma de comunicação PM.
Diagrama de integração SimConnect.
Máquina de estados das fases do voo.
Máquina de estados dos controladores.
Fluxo STT → IA → TTS.
Fluxo de troca de frequência.
Fluxo de injeção de tráfego.
Fluxo de atualização e reextração do banco do MSFS.
Diagramas de sequência das principais operações.
20.2. Contratos técnicos
Para cada interação entre módulos, defina:
Interfaces.
Eventos.
Estruturas de mensagens.
DTOs.
Esquemas JSON.
Códigos de erro.
Estados.
Regras de validação.
Inclua pseudocódigos quando necessário.
Não escreva a implementação integral neste momento.
20.3. Rastreabilidade
Cada requisito deverá possuir um identificador único.
Exemplos:
FR-001: requisito funcional.
NFR-001: requisito não funcional.
SIM-001: requisito SimConnect.
DATA-001: requisito de dados do simulador.
ATC-001: requisito ATC.
AI-001: requisito de inteligência artificial.
Crie uma matriz que relacione requisitos, módulos, documentos, agentes responsáveis, fases de implementação, testes e critérios de aceitação.
Isso será importante para que o Opus 5.5 não deixe funcionalidades para trás.
---
21. PESQUISA TÉCNICA OBRIGATÓRIA
Antes de finalizar a documentação, realize pesquisas aprofundadas.
Não se limite ao conhecimento previamente disponível no modelo.
Consulte prioritariamente:
Documentação oficial Microsoft Flight Simulator SDK.
Documentação oficial SimConnect.
Documentação sobre instalações, pacotes e Virtual File System do MSFS 2020.
Documentação dos provedores de IA.
Documentação oficial das ferramentas CLI e SDKs de IA.
Documentação oficial das APIs de tráfego aéreo.
Documentação de ferramentas STT e TTS.
Repositórios técnicos e projetos open source relevantes.
Documentação de fontes de cartas externas, somente para a funcionalidade opcional.
Utilize GitHub quando for útil para identificar bibliotecas, projetos existentes e implementações de referência.
A pesquisa deve priorizar como extrair e reproduzir os dados do próprio simulador. Não transforme bases aeronáuticas do mundo real em fonte operacional alternativa para preencher lacunas do MSFS.
Diferencie rigorosamente:
Funcionalidade documentada.
Funcionalidade comprovada por implementação.
Funcionalidade possível mediante desenvolvimento adicional.
Funcionalidade experimental.
Funcionalidade não disponível.
Funcionalidade dependente de assinatura ou autorização.
Não apresente especulações como fatos.
Não utilize documentação do MSFS 2024 como se fosse automaticamente compatível com MSFS 2020.
Verifique as versões, dependências e compatibilidade.
Toda afirmação técnica relevante deverá apresentar fonte, link e, quando pertinente, data da consulta.
Para questões de licenciamento, autenticação e termos de uso, consulte a documentação oficial atualizada.
---
22. ANÁLISE CRÍTICA E TOMADA DE DECISÕES
Quero que você seja crítico durante o projeto.
Não concorde automaticamente com todas as minhas ideias.
Avalie se determinada funcionalidade é realmente a melhor solução técnica.
Se existir uma arquitetura superior, proponha-a.
Se alguma ideia for incompatível com as limitações do SimConnect ou com os termos de um provedor, explique detalhadamente.
Quando houver múltiplas soluções, compare:
Complexidade.
Confiabilidade.
Desempenho.
Custo.
Manutenção.
Dependências.
Riscos.
Facilidade de implementação pelo Opus 5.5.
Registre as decisões em documentos ADR.
Não esconda problemas técnicos para tornar o projeto aparentemente mais simples.
Prefiro uma especificação tecnicamente honesta a uma arquitetura aparentemente impressionante que não possa ser implementada.
Quando houver divergência entre agentes, apresente as alternativas, avalie as evidências e registre a decisão final e sua justificativa. Não misture propostas incompatíveis sem resolver o conflito.
---
23. RESULTADO FINAL ESPERADO
Ao terminar, quero possuir um conjunto de documentos técnicos que responda às seguintes perguntas:
Como construir o aplicativo?
Qual linguagem de programação utilizar?
Qual framework utilizar?
Como conectar ao MSFS 2020?
Como ler todos os dados relevantes da aeronave?
Como identificar frequências e controladores usando os dados do simulador?
Como extrair os dados dos aeroportos e cenários instalados?
Como gerar e manter um banco de dados fiel ao conteúdo do simulador?
Como calcular rotas de táxi com base exclusivamente nas taxiways do cenário?
Como estruturar o ATC?
Como fazer o handoff entre controladores?
Como implementar fraseologia realista?
Como integrar os dois agentes de IA?
Como utilizar minha assinatura Claude Pro, se houver uma forma oficial e permitida para uso pessoal?
Como utilizar APIs convencionais como alternativa?
Como utilizar modelos locais?
Como implementar STT?
Como implementar TTS?
Como criar os efeitos de rádio?
Como disponibilizar cartas externas como recurso opcional e separado?
Como ler o tráfego do simulador?
Como injetar tráfego externo?
Como construir a interface?
Como garantir que a IA não invente instruções ou dados ausentes no simulador?
Como testar o programa?
Como implementar cada funcionalidade progressivamente?
Como dividir o trabalho entre agentes Opus 5.5 e Sonnet 5.5?
Quais arquivos e módulos o projeto deverá possuir?
Quais são os critérios objetivos para considerar cada etapa concluída?
Como os resultados dos agentes serão revisados, integrados e mantidos consistentes?
A documentação deve ser suficientemente detalhada para que outro modelo de IA possa assumir o desenvolvimento sem precisar reinterpretar toda a ideia original.
---
24. INSTRUÇÃO FINAL AO ARQUITETO-CHEFE
Trate esta solicitação como o projeto de um produto de software completo, e não como um exercício de programação.
Não economize na profundidade da análise.
Não reduza o escopo prematuramente.
Não entregue apenas uma arquitetura conceitual.
Quero especificações técnicas, contratos de integração, máquinas de estados, diagramas, decisões de arquitetura, estruturas de dados, fontes de informação, requisitos, critérios de aceitação, plano de delegação multiagente e plano detalhado de implementação.
Se forem necessários vários documentos, produza vários documentos.
Organize tudo de maneira consistente, com referências cruzadas e uma documentação mestre que permita navegar pelo projeto.
Não comece a programar o aplicativo nesta etapa.
Não tente concluir todo o projeto em uma única resposta. Primeiro estabeleça a arquitetura e a divisão do trabalho. Em seguida, conduza as frentes de pesquisa e documentação por etapas, utilizando agentes quando isso trouxer benefício real.
Quando não conseguir determinar alguma coisa, documente a incerteza, investigue alternativas e apresente uma recomendação.
O destinatário final da documentação de implementação será Claude Opus 5.5, que deverá receber esse material para implementar o software em etapas, podendo também delegar módulos delimitados a outros agentes Opus 5.5 ou Sonnet 5.5.
Quero que o sistema de documentação permita compreender não apenas o que construir, mas exatamente como cada parte deverá funcionar, como os componentes se comunicam, quais dados consomem, quais decisões podem tomar, quais restrições precisam respeitar e como verificar se cada entrega está correta.
Pense grande. Investigue profundamente. Seja tecnicamente rigoroso. Seja AMBICIOSO.
O objetivo é construir um controlador de tráfego aéreo virtual completo, integrado ao Microsoft Flight Simulator 2020, com IA, copiloto, tráfego, dados aeroportuários extraídos do simulador, navegação, comunicação por voz e simulação operacional realista.
As cartas aeronáuticas externas são opcionais. A base operacional deve permanecer fiel ao conteúdo do simulador. O uso de IA deve priorizar a assinatura pessoal já existente quando houver uma forma oficialmente permitida, sem impedir alternativas por API ou modelos locais. O desenvolvimento deverá ser dividido e coordenado por agentes, sob sua arquitetura e revisão central.
Esse é o produto que estamos projetando.
