param([string]$Controller)

function Write-Battery {
    $device = @(Get-PnpDevice -PresentOnly -InstanceId '*5C899FD48E4E*' -ErrorAction SilentlyContinue |
        Where-Object { $_.FriendlyName -eq 'Kuba Mali 2 Hands-Free AG' })
    if ($device.Count -eq 1) {
        $key = '{104EA319-6EE2-4701-BD47-8DDBF425BBE5}'
        $level = (Get-PnpDeviceProperty -InstanceId $device[0].InstanceId -KeyName "$key 2" -ErrorAction SilentlyContinue).Data
        if (($level -is [byte] -or $level -is [uint32] -or $level -is [int]) -and $level -ge 0 -and $level -le 100) {
            Write-Output "Bateria geral: ${level}% (ultimo valor registrado pelo Windows)"
            $timestamp = (Get-PnpDeviceProperty -InstanceId $device[0].InstanceId -KeyName "$key 7" -ErrorAction SilentlyContinue).Data
            if ($timestamp -is [datetime]) {
                Write-Output ('Horario do dado de bateria: ' + $timestamp.ToString('o'))
            }
            return
        }
    }
    Write-Output 'Bateria geral: indisponivel no Windows.'
}

Write-Battery
if ($Controller) {
    $connection = & $Controller conexao 2>$null
    if ($LASTEXITCODE -eq 0 -and $connection -in 'conectado', 'desconectado') {
        Write-Output "CONEXAO:$connection"
    } else {
        Write-Output 'CONEXAO:indisponivel'
    }
}
