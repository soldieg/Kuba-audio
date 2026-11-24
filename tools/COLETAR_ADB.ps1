param([switch]$Bugreport)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$dir = Join-Path $root 'diagnosticos_ADB'
New-Item -ItemType Directory -Force -Path $dir | Out-Null
$run = Join-Path $dir (Get-Date -Format 'yyyyMMdd_HHmmss')
New-Item -ItemType Directory -Force -Path $run | Out-Null
$adbCandidates = @(
    (Join-Path $root 'platform-tools\adb.exe'),
    (Join-Path $PSScriptRoot 'platform-tools\adb.exe'),
    (Join-Path $env:LOCALAPPDATA 'Android\Sdk\platform-tools\adb.exe')
)
$adb = $null
foreach ($candidate in $adbCandidates) { if (Test-Path -LiteralPath $candidate) { $adb = $candidate; break } }
if (-not $adb) { $command = Get-Command 'adb.exe' -ErrorAction SilentlyContinue; if ($command) { $adb = $command.Source } }
if (-not $adb) {
    Write-Host 'ADB nao encontrado. Download oficial: https://developer.android.com/tools/releases/platform-tools'
    $answer = Read-Host 'Baixar e extrair platform-tools do Google nesta pasta? (S/N)'
    if ($answer -ne 'S' -and $answer -ne 's') { exit 3 }
    $url = 'https://dl.google.com/android/repository/platform-tools-latest-windows.zip'
    $archive = Join-Path $run 'platform-tools-google.zip'
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    Invoke-WebRequest -Uri $url -OutFile $archive -UseBasicParsing
    Expand-Archive -LiteralPath $archive -DestinationPath $root -Force
    $adb = Join-Path $root 'platform-tools\adb.exe'
    if (-not (Test-Path -LiteralPath $adb)) { throw 'Pacote ADB Google nao contem platform-tools/adb.exe' }
    Remove-Item -LiteralPath $archive -Force
}
Write-Host ('ADB: ' + $adb)
& $adb start-server | Out-Null
$devicesRaw = @(& $adb devices)
$authorized = @($devicesRaw | ForEach-Object { if ($_ -match '^([^\s]+)\s+device\s*$') { $Matches[1] } })
if ($authorized.Count -ne 1) {
    Write-Host ('Dispositivos autorizados encontrados: ' + $authorized.Count)
    Write-Host ($devicesRaw -join "`n")
    throw 'Conecte apenas um celular e aceite o aviso de depuracao USB no Android.'
}
$serial = $authorized[0]
Write-Host ('Android ADB autorizado: ' + $serial)
& $adb -s $serial shell am start -n 'com.mali2.inspector/.MainActivity' | Out-Host
Write-Host ''
Write-Host 'No Cuba Audio: selecione Mali 2, ative o log tecnico SDK (opcional), conecte JieLi RCSP e tente consultar.'
Write-Host 'Nao abra SPP puro ao mesmo tempo. Nao ative OTA/flash.'
Read-Host 'Depois de concluir os testes, pressione Enter para recolher o log' | Out-Null
$package = 'com.mali2.inspector'
$pidText = @(& $adb -s $serial shell pidof -s $package) -join ''
$pidText = $pidText.Trim()
if ($pidText -notmatch '^\d+$') { throw 'App nao esta executando. Abra Cuba Audio no celular antes de coletar.' }
Write-Host ('Processo do Cuba Audio: ' + $pidText)
$rawLines = @(& $adb -s $serial logcat -d -v threadtime "--pid=$pidText")
$selected = @($rawLines | Where-Object { $_ -match 'CubaAudio|\bcuba[/_:]|\bJL_Log\b|\bJieLi\b|\bRCSP\b' })
$filtered = @($selected | ForEach-Object {
    $_ -replace '(?i)(?:[0-9a-f]{2}:){5}[0-9a-f]{2}', '[MAC-OCULTO]' `
       -replace '(?i)(pass(?:word)?|secret|token|authkey|linkkey)\s*[:=]\s*[^\s,;]+', '$1=[REDACTED]'
})
$logFile = Join-Path $run 'cuba_audio_logcat_filtrado.txt'
$filtered | Out-File -LiteralPath $logFile -Encoding UTF8
$btDump = @(& $adb -s $serial shell dumpsys bluetooth_manager 2>&1)
$btRelevant = @($btDump | Where-Object { $_ -match 'Mali|5C:89:9F:D4:8E:4E|A2DP|Headset|HFP|RFCOMM|SPP|bluetooth_state|Battery' })
$btRelevant | Out-File -LiteralPath (Join-Path $run 'bluetooth_dumpsys_trechos.txt') -Encoding UTF8
$build = [ordered]@{
    collectedUtc = (Get-Date).ToUniversalTime().ToString('o')
    androidVersion = ((@(& $adb -s $serial shell getprop ro.build.version.release) -join '').Trim())
    androidSdk = ((@(& $adb -s $serial shell getprop ro.build.version.sdk) -join '').Trim())
    phoneModel = ((@(& $adb -s $serial shell getprop ro.product.model) -join '').Trim())
    note = 'Estes dados sao DO CELULAR e nao do firmware Kuba Mali 2.'
    hciSnoopSetting = ((@(& $adb -s $serial shell settings get global bluetooth_btsnoop_log_mode) -join '').Trim())
    appPidAtCollection = $pidText
    filteredLogcatLines = $filtered.Count
    warning = 'Fragmentos de dumpsys podem incluir identificadores de outros dispositivos. Revise antes de compartilhar.'
}
$build | ConvertTo-Json -Depth 5 | Out-File -LiteralPath (Join-Path $run 'contexto_android.json') -Encoding UTF8
Write-Host ('Logcat filtrado: ' + $filtered.Count + ' linhas')
Write-Host ('Arquivos: ' + $run)
Write-Host 'IMPORTANTE: bugreport/HCI pode conter dados privados de aplicativos, conexoes e outros dispositivos.'
if (-not $Bugreport) {
    $choice = Read-Host 'Deseja capturar BUGREPORT completo para extrair HCI em etapa separada? (S/N)'
    $Bugreport = ($choice -eq 'S' -or $choice -eq 's')
}
if ($Bugreport) {
    Write-Host 'Antes: ative Bluetooth HCI snoop log nas Opcoes do desenvolvedor e refaca a conexao/gestos.'
    $confirm = Read-Host 'Confirmar coleta sensivel de bugreport local? (DIGITE SIM)'
    if ($confirm -eq 'SIM') {
        & $adb -s $serial bugreport (Join-Path $run 'android_bugreport.zip') | Out-Host
        Write-Host 'Nao envie o bugreport bruto; extraia somente o btsnoop e analise os metadados.'
    }
}
Write-Host 'Fim. Nenhum arquivo foi enviado para a Internet.'