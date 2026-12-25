# 20 — Planta da v0.2: até onde dá sem o simulador

**Estado:** planejada em 2026-12-25. Começa quando a v0.1 estiver em revisão (Pull Request aberto). Ramo: `v0.2/sem-simulador`, a partir de `phase-1/rust-app`.

**Ponto de partida.** A executora tem o MSFS 2020, mas ainda não consegue testar dentro do jogo, e pediu para levar o projeto até o máximo possível sem isso. O doc 17 §4A recomendava parar e fazer o protocolo P1 no simulador antes das próximas fases. A ordem muda: constrói-se agora tudo o que o simulador de demonstração consegue provar, e o app aprende a **aproveitar ao máximo a primeira visita ao jogo**, por menor que ela seja.

## 1. Regras que valem para todos os pacotes

1. Nada aqui é "compatível com o MSFS" enquanto o roteiro `docs/validation/MSFS_LIVE_CHECKLIST.md` não for feito. O que depende do jogo nasce desligado no modo MSFS ou com o rótulo "não verificado".
2. Continuam valendo as regras da planta 19: a IA nunca inventa valor operacional; `Complete` exige prova positiva; a pista tem uma só autoridade (`runway_permit`); nenhuma escrita no simulador fora de `execute(&ApprovedCommand)`; tempo só de `World.now`.
3. Memória: `atc-ai` até 30 MB depois de 12 voos seguidos; `atc-voice` até 450 MB em uso e zero após 90 s de silêncio. Toda lista nova tem teto escrito no código.
4. Um voo da demonstração com a mesma semente dá sempre a mesma transcrição.
5. Dado real do MSFS nunca entra no repositório, nem em teste.
6. Código por agentes Opus 5.6 low; testes por agentes Sonnet 5.6 medium; o Extra só planeja e revisa.

## 2. Pacotes, na ordem de valor

### V1 — Gravador do simulador ("caixa-preta")

O pacote mais importante: uma visita de cinco minutos ao jogo passa a valer por semanas de teste aqui.

- **O que grava:** os pacotes **crus** que a `SimConnect.dll` devolve, antes de qualquer interpretação, com o instante de cada um, e os pedidos feitos (definições, eventos e parâmetros). As maiores dúvidas (unidade da frequência de COM, identificadores e tamanho das linhas do Facilities, orientação do mapa) estão nessa camada; gravar só `SimEvent` esconderia o erro.
- **Formato:** arquivo binário `*.atcrec`: cabeçalho com versão do formato e do app; depois quadros `tipo u8, t f64, tamanho u32, bytes`. Teto de 200 MB por gravação; um quadro cortado no fim não invalida os anteriores.
- **Privacidade:** desligado por padrão. Matrícula, companhia e número de voo são trocados por zeros **antes** de gravar. A tela avisa que a gravação contém a posição do voo e conteúdo do simulador: fica em `%LOCALAPPDATA%\ATC-AI\gravacoes` e a pessoa decide a quem entregar. `.gitignore` recebe `*.atcrec`.
- **Reprodução:** `--replay <arquivo> [--speed N]` alimenta o mesmo decodificador, sem a DLL. Comandos ao simulador, na reprodução, são só registrados.
- **Botão "Ajudar a testar no MSFS"** (Configurações → Simulador): faz o diagnóstico de `--msfs-report` e grava por 5 minutos, com contagem regressiva e quatro pedidos simples, um por vez ("troque a frequência do COM1 no painel", "solte o freio e ande um pouco"…). No fim, abre a pasta com os dois arquivos. É o que a executora fará no dia em que puder abrir o jogo.
- **Prova:** gravar uma sessão contra `tests/fake-simconnect` e reproduzi-la dá a mesma sequência de `SimEvent`; arquivo cortado, vazio ou corrompido nunca derruba o app; as três identificações não aparecem nos bytes do arquivo.

### V2 — Outros aviões na frequência

Hoje o piloto está sozinho no mundo. A frequência ocupada é o que mais faz o rádio parecer real.

- **Demonstração:** de 2 a 6 aviões simulados (`Settings::demo_traffic`: nenhum, pouco, normal), com indicativos fictícios, que saem, chegam e taxiam. Eles **obedecem** ao motor.
- **Motor:** cada avião tem a sua ficha. `runway_permit` passa a ser consultado também para eles: nunca duas autorizações incompatíveis na mesma pista, seja qual for o avião.
- **Sequência e separação:** ordem de pouso ("número dois, atrás de…"), redução de velocidade, vetor de espera e órbita. Mínimos do app (`AppRule`): 3 NM ou 1.000 ft na área terminal, 5 NM ou 1.000 ft em rota, 2 minutos entre decolagens na mesma pista. Se a separação não puder ser garantida, o controlador desvia o avião simulado, nunca o piloto, salvo quando só o piloto puder resolver.
- **Rádio:** as falas do controlador para os outros e as respostas deles entram na conversa em cor discreta e são faladas com outras vozes. Enquanto alguém fala, a frequência está ocupada; se o piloto transmitir por cima, as duas falas se perdem e o controlador pede para repetir. Botão "Ouvir outros aviões": sim, baixo, não. A fala do piloto tem prioridade na fila de voz; fala de terceiros com mais de 6 s de atraso é descartada do som, mantida no texto.
- **MSFS:** fica **desligado**. O tráfego nativo não obedece ao app; dar ordem a quem não obedece seria mentira. Só continua o aviso de tráfego que já existe.
- **Prova:** 300 voos sorteados com tráfego sem nenhum par abaixo dos mínimos por causa de uma instrução do app, e nenhuma pista com duas autorizações incompatíveis; voo completo nas 6 sementes e nos 3 perfis; mesma semente, mesma transcrição.

### V3 — Radar completo

- `RawProcedure::legs` (padrão vazio): fixos, altitudes e velocidades de cada procedimento. Nos aeroportos fictícios são gerados; no MSFS são pedidos pelo Facilities, com o rótulo "não verificado".
- O controlador designa STAR, dá velocidade e a cancela, vetora em rota, desce por degraus que respeitem as restrições do procedimento, e manda esperar (`Hold`) com hora prevista de saída quando a sequência pedir.
- O motor acompanha o voo pela SID e pela STAR: fora do trajeto por mais de 1 minuto, avisa; restrição de altitude em risco, lembra.
- Sem trajetória nos dados, tudo funciona como na v0.1. Nunca se inventa um fixo.

### V4 — Táxi passo a passo

- Pedido "táxi progressivo" (já entendido hoje): uma instrução por cruzamento, dada pelo menos 60 m ou 8 s antes, o que vier primeiro ("na próxima, vire à esquerda na Bravo"); parada antes de cada pista continua exigindo autorização própria.
- No mapa, o próximo trecho fica destacado, e a seta da próxima curva aparece no cartão "o que fazer agora".
- A rota passa a comparar a largura da via com a categoria do avião, quando os dois são conhecidos.

### V5 — Copiloto que trabalha

- Leitura de trem, flapes, luzes, velocidade verdadeira e atitude (`AircraftState::systems`, tudo opcional).
- **Listas de verificação** genéricas por fase (antes da partida, táxi, decolagem, após decolagem, descida, aproximação, pouso, após pouso, corte), por tipo de motor. O item que o simulador consegue confirmar é marcado sozinho; os outros esperam a resposta do piloto, por voz, texto ou clique. A tela diz sempre: "lista genérica, não é a do seu avião".
- **Briefing** de saída e de chegada, montado só com valores já conhecidos do motor; item sem dado é omitido, nunca adivinhado.
- **Chamadas:** 80 nós, razão positiva, 10.000 pés, 1.000 pés para nivelar, trem e flapes esquecidos na final.
- Nível 3 no MSFS continua bloqueado até o roteiro real.

### V6 — Voo que não se perde e que ensina

- **Retomar:** o estado da sessão é gravado a cada mudança relevante, no máximo a cada 5 s; ao reabrir em até 30 minutos, com o avião a menos de 10 NM e no mesmo tipo de fase, o app oferece "continuar o voo". Nenhuma autorização de pista é restaurada: o piloto tem de pedir de novo.
- **Relatório do voo**, ao estacionar: tempo, frequências, cotejamentos certos de primeira, os que precisaram de correção com a frase certa ao lado, e no máximo três dicas. Tudo calculado aqui, sem IA. Só é salvo se `save_history` estiver ligado.
- **Diário:** tela que mostra a auditoria em linguagem simples (o que o app mandou o avião fazer, quando e quem aprovou).

### V7 — Voz sob medida

- **Teste do microfone** em Configurações: a pessoa lê três frases, vê o nível, o que foi entendido e um conselho ("fale mais perto"). O áudio não é gravado.
- Redução de ruído e ganho automático leves, sem rede neural, só se a taxa medida melhorar no corpus sintético com ruído.
- Escolha das vozes por papel, velocidade da fala e intensidade do efeito de rádio.
- Reconhecimento duvidoso num item crítico (pista, altitude, proa, frequência): o app mostra o que entendeu e dá 3 s para corrigir por texto antes de transmitir. Desligável.

### V8 — IA com controle

- Na tela: modelo, limite de chamadas por voo e quanto já foi usado neste voo (chamadas e tokens). Sem preço inventado: mostra tokens, não reais.
- Assinaturas e outros provedores continuam dependendo do proprietário (ADR-0008).

### V9 — Conferência automática no GitHub

- Um fluxo do GitHub Actions em `windows-latest`: formatação, clippy e testes sem voz, a cada Pull Request. Permissão só de leitura, nenhum segredo, só ações oficiais (`actions/*`), fixadas por hash. Não publica nada.

## 3. Contratos novos (um só commit, antes do resto)

```rust
// atc.rs
enum Action { ..., Hold { fix: String, turn: Side, inbound_mag: Option<u16>, alt_ft: i32, until_min: Option<u16> },
  CancelHold, ResumeSpeed, Sequence { number: u8, follow: Option<String> }, TaxiStep { turn: Option<Side>, via: Option<String>, then_hold: Option<String> } }
// Hold: Item::Altitude é obrigatório no cotejamento; o fixo não, mas se for dito errado é corrigido. Speed já existe.
enum Speaker { ..., Other { callsign: String } }
// sim.rs
struct Systems { gear_down: Option<bool>, flaps_pct: Option<u8>, lights: Option<u32>, tas_kt: Option<f64>, pitch_deg: Option<f64>, bank_deg: Option<f64> } // AircraftState::systems, #[serde(default)]
struct TrafficTarget { ..., callsign: Option<String> }                       // #[serde(default)]
// raw.rs
struct RawLeg { fix: Option<String>, pos: Option<LatLon>, alt_ft: Option<f64>, at_or: AltRule, speed_kt: Option<u16> }  // RawProcedure::legs, #[serde(default)]
// ui.rs: Checklist, FlightReport, MicTest, ResumeOffer, AiUsage; Settings: demo_traffic, others_volume, checklists, confirm_doubtful, ai_max_calls
```

O motor ganha `Output::Other { to: String, action: Option<Action>, rendered: Rendered, from_aircraft: bool }`; a sessão repassa ao simulador de demonstração por `DemoSim::obey_traffic(callsign, DemoOrder)`.

## 4. Ordem e donos

| Onda | Pacotes, ao mesmo tempo | Pastas |
|---|---|---|
| 0 | contratos (§3) e fluxo do GitHub (V9) | `src/contracts`; `.github/workflows` |
| 1 | V1 gravador; tráfego simulado (parte de V2); frases novas; V7 som | `src/sim/src/simconnect` e `tests/fake-simconnect`; `src/sim/src/demo`; `src/phrase`; `src/voice` e `src/app/src/audio` |
| 2 | motor: V2, depois V3, depois V4 (um só agente); V5 copiloto | `src/engine` menos `pm.rs`, `src/airport`; `src/engine/src/pm.rs` e módulos novos do copiloto |
| 3 | sessão: V6 e ligação de tudo; janela | `src/app`; `src/ui` |
| 4 | testes independentes, correções, documentos | tudo |

Cada pacote termina em commits pequenos e com `docs/STATUS.md` atualizado, para que uma interrupção não perca trabalho.

## 5. Critérios de aceite

| # | Critério | Prova |
|---|---|---|
| B1 | Gravar e reproduzir uma sessão falsa dá os mesmos `SimEvent`; as identificações não estão no arquivo | teste de integração |
| B2 | "Ajudar a testar no MSFS" vai até o fim contra a DLL falsa, com os dois arquivos na pasta | teste na janela real |
| B3 | 300 voos com tráfego sem perda de separação causada pelo app e sem pista com duas autorizações | teste de propriedades |
| B4 | Voo completo com tráfego nas 6 sementes e 3 perfis, repetível | teste de integração |
| B5 | Transmitir com a frequência ocupada nunca vira autorização | teste do motor |
| B6 | STAR, velocidade e espera aparecem num voo, com cotejamento e fraseologia nos 3 perfis | transcrição lida por um testador |
| B7 | Táxi passo a passo do portão à pista sem mapa, só pelas instruções | piloto automático que segue só a instrução |
| B8 | Listas e briefing nunca citam valor desconhecido | teste do validador |
| B9 | Fechar à força em cada fase e reabrir: oferece continuar, e nenhuma autorização de pista volta | teste de integração |
| B10 | Memória dentro da regra 3 em 12 voos com tráfego | `--soak 12` |
| B11 | Conferência automática verde no Pull Request | GitHub Actions |
| B12 | Tudo da v0.1 (A1 a A10) continua passando | suíte inteira |

## 6. Fica de fora, e por quê

| Item | Motivo |
|---|---|
| Tráfego real da internet e injeção de aviões no jogo | ADR-0019: decisão do proprietário e teste no simulador |
| Assinaturas de IA e outros provedores | ADR-0008: decisão do proprietário |
| Cartas aeronáuticas | direitos de uso; Fase 6 |
| Banco mundial e leitura de pacotes instalados | exige os arquivos do MSFS (Fase 2) |
| Nível 3 do copiloto no MSFS | só depois do roteiro real |
| Outros idiomas | sem voz livre avaliada |
