# Roteiro para testar no MSFS 2020 de verdade

O aplicativo só foi testado com um simulador falso. Este roteiro leva cerca de 40 minutos e serve para descobrir o que não funciona no simulador real.

## Primeiro de tudo: o diagnóstico

Este passo leva 2 minutos, não mexe em nada no avião e responde sozinho à maior parte das dúvidas. Faça-o antes do resto e envie o resultado, mesmo que pareça tudo certo.

1. Abra o MSFS 2020 e entre num voo, parado num portão de um aeroporto grande. Não deixe em pausa nem no menu.
2. Na pasta do aplicativo, abra o Prompt de Comando e execute `atc-ai --msfs-report`.
3. Espere o texto terminar. Copie tudo, da linha "RELATÓRIO DE DIAGNÓSTICO" até o fim, e envie.
4. Escreva junto: o avião usado, o aeroporto e o que o painel mostra em COM1, COM2 e no transponder.

O relatório não mostra matrícula, número de voo, nome do aeroporto, caminhos de pastas nem a posição exata (só arredondada para 1 grau). Mesmo assim, leia antes de enviar.

O que olhar:

- **"Simulador: não respondeu"**: o MSFS não estava aberto ou a `SimConnect.dll` é a errada. Resolva isso antes de continuar.
- **"recusada"** numa variável: o simulador não conhece aquele nome. O aplicativo segue sem ela.
- **"sem valor"**: nada chegou, ou chegou um número impossível. Confira se o voo estava rodando.
- **"orientação: hipótese N aprovada"**: o mapa do aeroporto pode ser usado. Outra resposta: tente um segundo aeroporto e envie os dois relatórios.
- **AVISOS**: diz em português o que ficou faltando.

## Antes de começar o roteiro

1. Tenha o MSFS 2020 e o arquivo `SimConnect.dll` do kit de desenvolvimento (SDK) do próprio MSFS 2020.
2. No MSFS, desligue o controlador (ATC) do jogo e o copiloto que mexe nos rádios sozinho.
3. Abra o MSFS, escolha um aeroporto grande, **parado num portão com motores desligados**, rádio em qualquer frequência, e entre no voo.
4. Abra o aplicativo e clique em **Conectar ao MSFS 2020**. Se aparecer aviso sobre a `SimConnect.dll`, vá em **Configurações → Simulador → SimConnect.dll** e coloque o caminho do arquivo.

## Como anotar um problema

Anote: número do passo, o que você fez, o texto exato que apareceu na tela, o valor no painel do avião e o valor no aplicativo, a hora, o avião, o aeroporto e a versão do MSFS (aparece em Opções → Geral → Desenvolvedores, ou na tela inicial). Não envie para o projeto capturas de tela, arquivos do jogo nem caminhos de pastas com o seu nome.

## Depois: o que a documentação não garante

| # | O que fazer | O que deve aparecer | Se der errado, anote |
|---|---|---|---|
| 1 | Conectar (acima). | A ligação é feita em menos de 30 segundos; altitude, velocidade e proa aparecem. | A mensagem. Se disser que o simulador é o MSFS 2024, anote: isso seria um erro. |
| 2 | Espere o mapa do aeroporto. Compare com o do jogo. | Pistas, taxiways com as letras certas, posições de estacionamento e frequências. | Mapa vazio, incompleto, torto ou letras trocadas; qual aeroporto. |
| 3 | Preencha um plano de voo para um aeroporto distante. | A distância até o destino faz sentido. | A distância mostrada e a correta. |
| 4 | Compare COM1 e COM2 (ativa e espera) com o painel. Troque no painel para uma frequência de 8,33 kHz (ex.: 118.005) se o avião permitir. | Os mesmos números, em até 2 segundos. | Os dois valores. Zeros ou números estranhos são importantes. |
| 5 | No painel, ponha o transponder em 4271. | O aplicativo mostra 4271 como "No avião". | O que mostrou. |
| 6 | No aplicativo: **Trocar** em COM1; **Sintonizar** uma frequência; **Falar neste** em COM2; **Ajustar** o código do transponder quando o controlador pedir um. | O painel do avião muda igual. | Qual botão não mexeu no avião, ou mexeu no rádio errado. |
| 7 | Ligue os motores, solte o freio de estacionamento e comece a taxiar. | O avião se move no mapa, para o lado certo, sem pular. | Posição parada, errada ou aos saltos; o ícone apontando para o lado errado. |
| 8 | Aperte ESC (pausa), volte. Use também a pausa ativa. Depois vá ao menu principal e volte a um voo. | Em pausa ou menu o aplicativo não mexe nos rádios; ao voltar, segue normal. | Em qual das três situações falhou. |
| 9 | Sem fechar o aplicativo, troque de avião e reinicie o voo. | O aplicativo percebe o avião novo e continua. | O que continuou mostrando o avião antigo. |
| 10 | Carregue (ou crie no mapa do jogo) um plano de voo IFR antes de entrar no voo. | Origem, destino e altitude aparecem sozinhos. | Se não apareceram; o avião e como o plano foi criado. |
| 11 | Com tráfego de IA ligado no jogo, olhe o mapa. Depois desligue o tráfego. | Outros aviões aparecem e depois somem. | Aviões fantasmas ou que nunca aparecem. |
| 12 | Feche o MSFS normalmente. Abra de novo. | Aviso de ligação perdida; depois de entrar num voo, ligação recuperada sozinha. | Se continuou "ligado" ou não voltou. |
| 13 | Com o voo aberto, encerre o MSFS pelo Gerenciador de Tarefas. | Aviso de ligação perdida em até 1 minuto. | Quanto tempo levou, ou se nunca avisou. |

## Por fim: um voo curto completo

Do portão de origem ao portão de destino. Confira a cada fase se o mapa, a altitude, a velocidade e os rádios continuam certos e se a janela nunca trava (mais de um instante sem responder). Anote a fase em que algo aconteceu.

## Se nada aparecer

Se ligar mas não mostrar avião, rádios ou aeroporto, execute de novo `atc-ai --msfs-report`, com o voo aberto, e envie o texto inteiro. Anote também exatamente o que apareceu e o que faltou, o avião usado, a versão do MSFS e de onde veio a `SimConnect.dll` (SDK e versão).
