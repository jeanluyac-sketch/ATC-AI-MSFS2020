<#
Gera dist\atc-ai-<versão>-win-x64.zip.

  powershell -ExecutionPolicy Bypass -File tools\package.ps1
  powershell -ExecutionPolicy Bypass -File tools\package.ps1 -Binaries <pasta com os dois .exe>

Precisa das ferramentas de docs/COMPILAR.md no PATH, mesmo com -Binaries: as licenças vêm do cargo.
#>
param([string]$Binaries)

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$utf8 = New-Object Text.UTF8Encoding $false

function Invoke-Cargo {
    & cargo @args
    if ($LASTEXITCODE) { throw "cargo $($args[0]) falhou." }
}

$given = if ($Binaries) { (Resolve-Path $Binaries).Path }
Push-Location $root
try {
    [Console]::OutputEncoding = $utf8
    $target = 'x86_64-pc-windows-gnu'
    $meta = Invoke-Cargo metadata --locked --format-version 1 --filter-platform $target | ConvertFrom-Json
    $version = ($meta.packages | Where-Object name -eq 'atc-app').version

    if (-not $given) {
        # Panic messages carry source paths, which would tell the name of the Windows user.
        # Later rules win, so the widest folder comes first.
        $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
        $before = $env:CARGO_ENCODED_RUSTFLAGS
        $env:CARGO_ENCODED_RUSTFLAGS = @(
            "--remap-path-prefix=$env:USERPROFILE=perfil"
            "--remap-path-prefix=$cargoHome=cargo"
            "--remap-path-prefix=$root=atc-ai"
        ) -join [char]0x1f
        try {
            # Its own folder: other flags would make cargo rebuild everything in target\release.
            Invoke-Cargo build --release --locked -p atc-app -p atc-voice --target-dir target\package
        } finally { $env:CARGO_ENCODED_RUSTFLAGS = $before }
        $given = "$root\target\package\release"
        if (git status --porcelain -- src Cargo.toml Cargo.lock) {
            Write-Warning 'Há mudanças não commitadas em src: o pacote não corresponde a nenhum commit.'
        }
    }

    $name = "atc-ai-$version-win-x64"
    $stage = "$root\dist\$name"
    $zip = "$root\dist\$name.zip"
    # A failure must not leave an older package looking like the new one.
    foreach ($old in $stage, $zip) { if (Test-Path $old) { Remove-Item -Recurse -Force $old } }
    New-Item -ItemType Directory -Force $stage | Out-Null

    foreach ($exe in 'atc-ai.exe', 'atc-voice.exe') { Copy-Item "$given\$exe" $stage }
    Copy-Item THIRD_PARTY_NOTICES.md "$stage\AVISOS-DE-TERCEIROS.txt"
    Copy-Item docs\validation\MSFS_LIVE_CHECKLIST.md "$stage\ROTEIRO-MSFS.txt"
    $readme = [IO.File]::ReadAllText("$PSScriptRoot\LEIA-ME.txt").Replace('{VERSAO}', $version)
    [IO.File]::WriteAllText("$stage\LEIA-ME.txt", $readme, $utf8)

    # Licence texts of every crate linked into the programs, each different text once.
    $folders = @{}
    foreach ($p in $meta.packages) { $folders["$($p.name) v$($p.version)"] = $p }
    $linked = Invoke-Cargo tree --locked --target $target -e normal -p atc-app -p atc-voice --prefix none -f '{p}' |
        ForEach-Object { ($_ -split ' ')[0..1] -join ' ' } |
        Where-Object { $folders[$_].source } | Sort-Object -Unique
    $texts = [ordered]@{}
    $list = foreach ($id in $linked) {
        $p = $folders[$id]
        $dir = Split-Path $p.manifest_path -Parent
        $files = @(Get-ChildItem $dir -File | Where-Object Name -match '^(licen[cs]e|copying|copyright|notice|unlicense)')
        # Slint offers three licences; the project uses this one (ADR-0024).
        $files += @(Get-ChildItem "$dir\LICENSES\*Royalty-free*" -ErrorAction SilentlyContinue)
        foreach ($f in $files) {
            $t = [IO.File]::ReadAllText($f.FullName).Replace("`r`n", "`n").Trim()
            if (-not $texts.Contains($t)) { $texts[$t] = @() }
            $texts[$t] += $id
        }
        "$id - $($p.license)" + $(if (-not $files) { ' (o pacote não traz o texto; vale o padrão da licença)' })
    }
    $sb = New-Object Text.StringBuilder
    [void]$sb.AppendLine("Bibliotecas usadas nos programas e textos de suas licenças.`n").AppendLine($list -join "`n")
    foreach ($t in $texts.Keys) {
        [void]$sb.AppendLine("`n$('=' * 78)`n$(@($texts[$t] | Sort-Object -Unique) -join ', ')`n").AppendLine($t)
    }
    [IO.File]::WriteAllText("$stage\LICENCAS-DEPENDENCIAS.txt", $sb.ToString(), $utf8)

    # No path of a Windows user and no API key, in either text encoding.
    foreach ($f in Get-ChildItem $stage -File) {
        $bytes = [IO.File]::ReadAllBytes($f.FullName)
        $both = [Text.Encoding]::GetEncoding(28591).GetString($bytes).Replace("`0", '')
        if ($both -match '[\\/]Users[\\/]+\w' -or $both -match 'sk-ant-\w{8}' -or $both.Contains($root)) {
            throw "$($f.Name) contém um caminho pessoal ou uma chave. Nada foi empacotado. Compile por este script, sem -Binaries."
        }
    }

    Compress-Archive "$stage\*" $zip

    # What is really inside: only these files, so no voice model, Microsoft DLL or local data.
    $expected = 'atc-ai.exe', 'atc-voice.exe', 'AVISOS-DE-TERCEIROS.txt', 'LEIA-ME.txt', 'LICENCAS-DEPENDENCIAS.txt', 'ROTEIRO-MSFS.txt'
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $open = [IO.Compression.ZipFile]::OpenRead($zip)
    try { $inside = @($open.Entries.FullName) } finally { $open.Dispose() }
    if (Compare-Object $expected $inside) {
        Remove-Item -Force $zip
        throw "O zip não tem exatamente os arquivos esperados: $($inside -join ', ')"
    }
    Remove-Item -Recurse -Force $stage

    "Pacote:  dist\$name.zip" + $(if (-not $Binaries) { " (commit $(git rev-parse --short HEAD))" })
    "Tamanho: {0:N1} MB ({1} bytes)" -f ((Get-Item $zip).Length / 1MB), (Get-Item $zip).Length
    "SHA-256: $((Get-FileHash $zip -Algorithm SHA256).Hash)"
    "Dentro:  $($inside -join ', ')"
} finally { Pop-Location }
