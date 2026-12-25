# ATC-AI-MSFS2020

> **Autorização do proprietário** (texto escrito por `jeanluyac-sketch` no commit `a647b50`, mantido literalmente):
>
> REBECA-FRANKLIN pode alterar tudo e tem permissão explicita para realizar tudo

Um controlador de tráfego aéreo (ATC) virtual e um copiloto para o **Microsoft Flight Simulator 2020**. É um programa de Windows que roda ao lado do simulador. Você fala ou escreve no rádio; ele responde como o controlador daquela frequência, do portão de origem ao portão de destino.

> **Somente simulação.** É um programa de entretenimento. Nunca use para voar, controlar tráfego ou navegar de verdade.

## Estado atual: versão 0.1.0, ainda não lançada

| O quê | Situação |
|---|---|
| Voo de demonstração completo, com aeroportos inventados | **Funciona**, e é conferido por testes automáticos |
| Voz em inglês | Funciona num voo inteiro com voz **sintética**; algumas falas precisam ser repetidas. Falta testar com pessoas falando |
| Voz em português | **Em correção**: fala e entende a maior parte, mas o voo de teste por voz ainda não chegou ao fim. Por texto, funciona |
| Ligação com o MSFS 2020 | Programada, mas **nunca testada com o simulador de verdade**: só com uma imitação dele |
| Inteligência artificial (opcional) | Programada, mas **nunca chamada de verdade**: só com respostas gravadas |
| Fraseologia dos Estados Unidos (FAA) e do Brasil (DECEA) | Existe, mas **não foi conferida** com os manuais oficiais vigentes |

O que está feito, o que falta e o que depende do proprietário: [docs/STATUS.md](docs/STATUS.md).

## Como experimentar

Você precisa de Windows de 64 bits. Para a demonstração, **não** precisa do simulador, de internet nem de inteligência artificial.

1. **Consiga o programa.** Ainda não há versão pronta para baixar neste repositório. Por enquanto, ou alguém lhe envia o arquivo `atc-ai-0.1.0-win-x64.zip`, ou você compila seguindo [docs/COMPILAR.md](docs/COMPILAR.md).
2. **Extraia o zip inteiro** para uma pasta sua, por exemplo dentro de Documentos. Deixe `atc-ai.exe` e `atc-voice.exe` juntos.
3. **Abra `atc-ai.exe`** e clique em **Voo de demonstração**. Quem prefere o Prompt de Comando pode usar `atc-ai --demo`.
   - O programa não tem assinatura digital, então o Windows pode mostrar um aviso ao abrir.
4. **Assista.** A demonstração começa com a tripulação automática: ela faz todas as chamadas e pilota. A barra "Velocidade do tempo" acelera em 4, 15 ou 60 vezes. Acima de 2 vezes não há voz, só texto.
5. **Assuma o rádio.** Em **Configurações → Copiloto**, escolha o nível 0, 1 ou 2. O avião continua sozinho, mas quem fala com os controladores passa a ser você.

### Baixar as vozes

Sem as vozes, tudo funciona por texto. Para ouvir e falar, clique no botão de baixar as vozes, em **Configurações**. O programa busca os arquivos na página oficial do projeto sherpa-onnx, no GitHub, e confere cada um antes de usar. São cerca de 230 MB para um idioma e 330 MB para os dois.

O modelo que entende português **não pode ser usado comercialmente** (detalhes em [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)).

### Falar ou escrever

- **Falar no rádio:** segure `Ctrl` direito, fale, solte.
- **Falar com o copiloto:** segure `Shift` direito, fale, solte.
- **Escrever:** digite na caixa de baixo e escolha **Enviar no rádio** ou **Ao copiloto**.
- **Não sabe o que dizer?** A janela mostra a frase exata para cada momento. Clique nela para transmitir, ou leia em voz alta.

As teclas podem ser trocadas em **Configurações**, inclusive por um botão do joystick. Também é lá que se escolhe a fraseologia: internacional em inglês, Estados Unidos em inglês ou Brasil em português.

Quando o controlador dá uma instrução, repita os dados dela ("cotejar"). A ficha à esquerda marca com um visto o que você repetiu certo.

### O botão PARAR

Fica sempre visível. Ele cala tudo e impede o programa de mexer nos rádios do avião, até você clicar em **Retomar**.

## Como ligar ao MSFS 2020

Leia antes: **isto nunca foi testado com o simulador real**. O primeiro voo é um teste, e o seu relato ajuda.

1. **Consiga a `SimConnect.dll`.** É a peça da Microsoft que deixa outros programas conversarem com o MSFS 2020. Ela vem no kit de desenvolvimento (SDK) gratuito do próprio MSFS 2020 e não pode ser distribuída aqui. No SDK instalado, ela fica em `SimConnect SDK\lib`. Use a do MSFS **2020**, não a do 2024.
2. **Diga onde ela está.** Qualquer uma destas formas serve; o programa procura nesta ordem:
   - o caminho escrito em **Configurações → Simulador → SimConnect.dll**;
   - uma cópia na mesma pasta do `atc-ai.exe`;
   - a pasta do SDK, encontrada sozinha se o instalador criou a variável `MSFS_SDK`.
3. **No jogo, desligue** o controlador (ATC) do próprio MSFS e o copiloto automático que fala no rádio. Os dois podem trocar as frequências sem você pedir.
4. **Faça primeiro o diagnóstico.** Com um voo aberto, parado no portão e sem pausa, execute no Prompt de Comando:

   ```
   atc-ai --msfs-report
   ```

   Ele só escuta, por 30 segundos, e não mexe em nada. O texto também fica gravado em `msfs-report.txt`, na pasta de dados.
5. **Siga o roteiro** em [docs/validation/MSFS_LIVE_CHECKLIST.md](docs/validation/MSFS_LIVE_CHECKLIST.md). Leva cerca de 40 minutos.
6. Para voar, abra o programa e clique em **Conectar ao MSFS 2020**.

## Níveis do copiloto

| Nível | O que ele faz |
|---|---|
| 0: só avisa | Avisa você pelo interfone. Não fala no rádio |
| 1: ajuda no rádio (padrão) | Também fala com o controlador quando você pede: "copiloto, peça táxi" |
| 2: ajuda na cabine | Também propõe frequências e o código do transponder. Nada muda sem você clicar em **Aceitar** |
| 3: ajuda ampliada | Com o MSFS, igual ao nível 2. Na demonstração, é a tripulação automática |

A opção **O copiloto coteja por mim** vale do nível 1 em diante. Ele nunca mexe nos comandos de voo: o programa só consegue alterar frequências, a escolha do rádio e o transponder.

## Inteligência artificial (opcional)

Vem desligada, e o programa funciona inteiro sem ela. Ligada, ela faz duas coisas: deixa as frases dos controladores mais naturais e conversa com você como copiloto.

- Usa a Claude, da Anthropic. Precisa de internet e de uma **chave de API sua**, que é cobrada à parte. Uma assinatura Claude Pro não serve.
- Ela **não decide nada**. As regras do programa montam as respostas permitidas; a IA só escolhe entre elas e ajusta as palavras. Um conferidor recusa qualquer número, pista ou autorização diferente.
- Se demorar mais de 4 segundos, falhar ou for recusada, vale a frase pronta do programa.

## Privacidade

**O que fica só no seu computador**, na pasta `%LOCALAPPDATA%\ATC-AI`:

- suas configurações;
- os dados dos aeroportos lidos do simulador;
- a conversa dos últimos 50 voos, **em texto**;
- o registro dos comandos enviados ao avião;
- o último relatório de diagnóstico e, se houver, a lista de falhas do programa.

Sua voz é transformada em texto no próprio computador, e o som não é gravado. Depois de cada fala, o microfone continua aberto por até 20 segundos para a próxima começar sem atraso; o que ele ouve com o botão solto não é guardado. A chave da IA fica no cofre de senhas do Windows, nunca em arquivo.

**O que usa a internet:**

- baixar as vozes, quando você manda;
- a IA, **somente se você a ligar**. Aí seguem para a Anthropic o texto do que você disse e a situação do voo: indicativo do avião, fase, controladores, pistas, origem, destino, altitude, velocidade, proa, transponder e as últimas quatro falas. O áudio não vai.

Não há contagem de uso, conta nem envio automático de relatórios. Para apagar tudo, apague essa pasta e, antes, a chave em **Configurações**.

## Memória

O programa foi feito para ocupar pouco espaço ao lado do simulador. A voz é um programa separado: abre quando é usada e fecha sozinha depois de 90 segundos sem uso.

<!-- MEDIDAS -->
| Situação | Memória |
|---|---|
| `atc-ai.exe` com a janela aberta | a medir |
| `atc-voice.exe` ouvindo e falando inglês | a medir |
| `atc-voice.exe` ouvindo e falando português | a medir |
| `atc-voice.exe` depois de 90 segundos sem uso | fechado: não ocupa memória |
<!-- /MEDIDAS -->

Para ver os números no seu computador: `atc-ai --memory`.

## Princípios que não mudam

1. Os dados do MSFS 2020 instalado (cenário padrão, pacotes oficiais e addons ativos) são a **única fonte de verdade**.
2. O que falta no simulador não é inventado nem buscado fora.
3. **Regras fixas** decidem o que o controlador pode autorizar. A IA nunca cria frequência, taxiway, pista, procedimento ou autorização.
4. Só uma parte do programa pode mandar comandos ao avião, e tudo passa por permissão, registro e pelo botão PARAR.

## Mapa das pastas

| Caminho | O que tem |
|---|---|
| `src/contracts` | Tipos comuns e a camada de permissões |
| `src/phrase` | Fraseologia: montar frases, entender o piloto, conferir o cotejamento |
| `src/airport` | Mapa do aeroporto, rotas de táxi, pista em uso, estações de rádio |
| `src/engine` | Regras dos controladores, fases do voo e copiloto |
| `src/sim` | Ligação com o MSFS 2020 e o simulador de demonstração |
| `src/voice` | Programa da voz (`atc-voice.exe`) |
| `src/ui` | Janela |
| `src/app` | Programa principal (`atc-ai.exe`): junta tudo |
| `tests/fake-simconnect` | Imitação da `SimConnect.dll`, só para testes |
| `tools/` | Empacotamento |
| `docs/` | Documentação; comece por [docs/00_MASTER_PROJECT.md](docs/00_MASTER_PROJECT.md) |
| `prompts/` | Pedido original do proprietário, na íntegra |
| `local-data/` | Dados da sua instalação; não vai para o GitHub |

## Licença e repositório público

**A licença deste projeto ainda não foi definida.** Público não significa que o uso é livre: veja [LICENSE-STATUS.md](LICENSE-STATUS.md). Os componentes de terceiros têm licenças próprias, em [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Tudo o que é enviado para cá fica público para sempre. Nunca inclua senhas, dados pessoais, gravações, registros de voo, arquivos do MSFS ou de addons, nem cartas aeronáuticas protegidas.

## Para quem vai continuar o trabalho

Leia, nesta ordem: [CLAUDE.md](CLAUDE.md), [docs/STATUS.md](docs/STATUS.md), [docs/HANDOFF.md](docs/HANDOFF.md) e a planta do código em [docs/implementation/19_RUST_IMPLEMENTATION_BLUEPRINT.md](docs/implementation/19_RUST_IMPLEMENTATION_BLUEPRINT.md). Trabalhe em uma branch própria e abra um Pull Request; nunca envie direto para `main`.
