#requires -Version 7.0
param(
    [Parameter(Mandatory)][uri]$BaseUrl,
    [Parameter(Mandatory)][string]$Publisher,
    [Parameter(Mandatory)][string]$Output,
    [ValidatePattern('^[a-fA-F0-9]{40}$')][string]$Thumbprint
)
$ErrorActionPreference = 'Stop'
if ($BaseUrl.Scheme -ne 'https' -or $BaseUrl.UserInfo -or $BaseUrl.Query -or $BaseUrl.Fragment) { throw 'Use HTTPS sem credenciais ou parâmetros.' }
if (!$Thumbprint -and $BaseUrl.Host -notlike '*.invalid') { throw 'Informe o certificado de assinatura ou use um domínio .invalid para ensaio.' }
$sdk = Get-ChildItem "${env:ProgramFiles(x86)}/Windows Kits/10/bin/*/x64/makeappx.exe" | Sort-Object { [version]$_.Directory.Parent.Name } -Descending | Select-Object -First 1
if (!$sdk) { throw 'Instale o Windows SDK.' }
$manifest = Get-Content "$PSScriptRoot/Cargo.toml" -Raw
if ($manifest -notmatch '(?m)^version = "(\d+\.\d+\.\d+)(?:-beta\.(\d+))?"') { throw 'Versão incompatível.' }
$revision = if ($Matches[2]) { [int]$Matches[2] } else { 65535 }
$version = "$($Matches[1]).$revision"
$base = [Security.SecurityElement]::Escape($BaseUrl.AbsoluteUri.TrimEnd('/'))
$subject = [Security.SecurityElement]::Escape($Publisher)
$Output = (New-Item -ItemType Directory -Force -Path $Output).FullName
$stage = (New-Item -ItemType Directory -Path (Join-Path $env:TEMP ([guid]::NewGuid().ToString()))).FullName
$file = "KubaAudio-$version.msix"
Copy-Item -LiteralPath "$PSScriptRoot/target/release/KUBA_Audio_Nativo.exe" -Destination $stage
Copy-Item -LiteralPath "$PSScriptRoot/assets/kuba-k.png" -Destination "$stage/Logo.png"
@"
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
 xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
 xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities" IgnorableNamespaces="uap rescap">
 <Identity Name="SolDiego.KubaAudio" Publisher="$subject" Version="$version" ProcessorArchitecture="x64"/>
 <Properties><DisplayName>Kuba Audio</DisplayName><PublisherDisplayName>SolDiego</PublisherDisplayName><Logo>Logo.png</Logo></Properties>
 <Dependencies><TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.19041.0" MaxVersionTested="10.0.26100.0"/></Dependencies>
 <Resources><Resource Language="pt-BR"/><Resource Language="en-US"/></Resources>
 <Applications><Application Id="KubaAudio" Executable="KUBA_Audio_Nativo.exe" EntryPoint="Windows.FullTrustApplication">
 <uap:VisualElements DisplayName="Kuba Audio" Description="Kuba Mali 2" BackgroundColor="#100E0C" Square150x150Logo="Logo.png" Square44x44Logo="Logo.png"/>
 </Application></Applications>
 <Capabilities><rescap:Capability Name="runFullTrust"/><DeviceCapability Name="microphone"/><DeviceCapability Name="bluetooth"/></Capabilities>
</Package>
"@ | Set-Content -Encoding utf8NoBOM "$stage/AppxManifest.xml"
& $sdk.FullName pack /d $stage /p "$Output/$file" /o
if ($LASTEXITCODE) { throw 'MakeAppx falhou.' }
if ($Thumbprint) {
    $sign = Join-Path $sdk.DirectoryName 'signtool.exe'
    & $sign sign /sha1 $Thumbprint /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 "$Output/$file"
    if ($LASTEXITCODE) { throw 'Assinatura recusada.' }
    & $sign verify /pa "$Output/$file"
    if ($LASTEXITCODE) { throw 'Certificado inválido.' }
}
@"
<AppInstaller xmlns="http://schemas.microsoft.com/appx/appinstaller/2018" Version="$version" Uri="$base/KubaAudio.appinstaller">
 <MainPackage Name="SolDiego.KubaAudio" Publisher="$subject" Version="$version" ProcessorArchitecture="x64" Uri="$base/$file"/>
 <UpdateSettings><OnLaunch HoursBetweenUpdateChecks="6" ShowPrompt="false"/><AutomaticBackgroundTask/></UpdateSettings>
</AppInstaller>
"@ | Set-Content -Encoding utf8NoBOM "$Output/KubaAudio.appinstaller"
