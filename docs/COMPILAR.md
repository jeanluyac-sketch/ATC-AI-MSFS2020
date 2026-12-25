# Como compilar no Windows, sem Visual Studio

"Compilar" é transformar o código em programa. Este guia usa só ferramentas gratuitas e não exige senha de administrador. Se você só quer experimentar, talvez baste pedir o zip pronto a quem já compilou.

Receita usada neste projeto em 2026-12-25, com Rust 1.101.0 e w64devkit 2.12.1, em Windows 11 de 64 bits. Reserve cerca de 10 GB livres no disco: testes e pacote compilam em pastas separadas, e só a pasta `target` passa de 4 GB.

## 1. Preparar (uma vez só)

1. **Git:** instale por https://git-scm.com.
2. **Rust, na variante GNU:** baixe o `rustup-init.exe` em https://rustup.rs e execute no PowerShell, na pasta do download:

   ```powershell
   .\rustup-init.exe --default-host x86_64-pc-windows-gnu --profile minimal -c clippy -c rustfmt
   ```

   A variante GNU é a que dispensa o Visual Studio. Se o Rust já estiver instalado com a outra variante, use `rustup default stable-x86_64-pc-windows-gnu` e depois `rustup component add clippy rustfmt`.
3. **Duas ferramentas do w64devkit:** baixe o w64devkit em https://github.com/skeeto/w64devkit/releases e extraia onde quiser. Crie outra pasta, por exemplo `C:\rust-binutils`, e copie para ela **somente** estes dois arquivos da pasta `bin` do w64devkit:
   - `as.exe`
   - `dlltool.exe`

> **Não coloque a pasta inteira do w64devkit no PATH.** O Rust traz o próprio ligador; com o do w64devkit na frente, a compilação termina no erro `cannot find -lgcc_eh`.

## 2. Abrir o terminal

Em cada janela nova do PowerShell:

```powershell
$env:PATH = "C:\rust-binutils;$env:PATH"
```

O PATH é a lista de pastas onde o Windows procura programas. Este comando vale só para aquela janela.

## 3. Baixar o código e compilar

```powershell
git clone https://github.com/jeanluyac-sketch/ATC-AI-MSFS2020
cd ATC-AI-MSFS2020
cargo build --release --locked -p atc-app -p atc-voice
.\target\release\atc-ai.exe --demo
```

Enquanto a v0.1 não estiver em `main`, troque antes de branch: `git switch phase-1/rust-app` (só funciona depois que ela for publicada).

A primeira compilação leva cerca de 10 minutos, quase tudo por causa da janela, e precisa de internet para baixar as bibliotecas. As seguintes são bem mais rápidas. Para deixar o computador mais livre, acrescente `-j 3`.

Os programas ficam em `target\release`: `atc-ai.exe` e `atc-voice.exe`. Mantenha os dois juntos.

## 4. Conferir

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo run --release -p atc-app -- --headless-demo
```

- `fmt` confere a formatação e `clippy` procura descuidos comuns.
- `test` não precisa do MSFS, de vozes nem de internet. A ligação com o simulador é testada com uma `SimConnect.dll` falsa.
- `--headless-demo` faz o voo inteiro sem janela, em segundos, e imprime a conversa. Opções: `--seed 3` (outro voo) e `--profile icao`, `faa` ou `br`.

O GitHub repete essa conferência sozinho em cada Pull Request para `main` e a cada novo envio para a branch dele (`.github/workflows/ci.yml`), sem vozes, som, janela nem MSFS. O resultado aparece no fim da página do Pull Request e na aba **Actions** do repositório. Lá o Rust é o mesmo 1.101.0, mas na variante MSVC.

### Testes que pedem as vozes

Ficam fora da rodada normal. Primeiro baixe as vozes para `local-data`, que não vai para o GitHub (cerca de 330 MB):

```powershell
cargo run --release -p atc-voice -- --dir local-data/voice --fetch all
```

Depois:

```powershell
$env:ATC_VOICE_DIR = (Resolve-Path local-data\voice).Path
cargo test --release -p atc-voice -- --ignored
cargo run --release -p atc-voice -- --dir local-data/voice --selftest
cargo build --release -p atc-app -p atc-voice
.\target\release\atc-ai.exe --headless-demo --voice-loop
```

- O segundo comando inclui um teste que consulta a internet.
- `--voice-loop` faz o voo inteiro com cada fala da tripulação passando pela voz sintética e voltando pelo reconhecimento. Demora bem mais. Acrescente `--profile br` para o português.

## 5. Gerar o pacote para distribuir

```powershell
powershell -ExecutionPolicy Bypass -File tools\package.ps1
```

O resultado é `dist\atc-ai-<versão>-win-x64.zip`. O script mostra o tamanho e o SHA-256, que serve para conferir se o arquivo chegou inteiro.

Ele compila de novo, em pasta própria, por um motivo de privacidade: numa compilação comum, os programas guardam o caminho das pastas do seu computador, com o seu nome de usuário. **Não distribua os executáveis de `target\release`.** O script tira esses caminhos, confere e recusa o pacote se algum sobrar. Também confere que não entram modelo de voz, arquivo da Microsoft nem dado local.

## Se der errado

| Mensagem | O que fazer |
|---|---|
| `cannot find -lgcc_eh` | O w64devkit inteiro está no PATH. Deixe só a pasta com os dois arquivos |
| `dlltool` não encontrado | Repita o passo 2 nesta janela |
| `cargo` não é reconhecido | Feche e abra o PowerShell depois de instalar o Rust |
| `ATC_VOICE_DIR` na mensagem de um teste | Faltou definir a variável dos testes com voz |
| `No space left on device` | O disco encheu. Apague a pasta `target`; ela é refeita na próxima compilação |
| `dlltool ... CreateProcess` | Falta o `as.exe` ao lado do `dlltool.exe`. Se ele estiver lá, tente de novo com `-j 3`: já ocorreu com o computador sobrecarregado |
| Acesso negado ao gravar `atc-ai.exe` | Feche o programa antes de compilar |
