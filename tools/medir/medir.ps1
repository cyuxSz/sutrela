# Lanza un ejecutable y muestrea cada 500 ms la memoria de TODO su árbol de procesos
# (para Tauri incluye los msedgewebview2.exe hijos). Escribe memoria-<nombre>.csv e inicio-<nombre>.txt.
param(
    [Parameter(Mandatory)] [string] $Exe,
    [Parameter(Mandatory)] [string] $Nombre,
    [Parameter(Mandatory)] [string] $Salida
)
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force $Salida | Out-Null
$env:SUTRELA_SALIDA = $Salida
Remove-Item -ErrorAction SilentlyContinue (Join-Path $Salida "fases-$Nombre.csv")
$csv = Join-Path $Salida "memoria-$Nombre.csv"
"t_ms,working_set_mb,privada_mb,procesos" | Set-Content -Encoding utf8 $csv

function Get-Arbol([int] $Raiz) {
    $todos = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId
    $hijos = @{}
    foreach ($p in $todos) {
        if (-not $hijos.ContainsKey([int]$p.ParentProcessId)) { $hijos[[int]$p.ParentProcessId] = @() }
        $hijos[[int]$p.ParentProcessId] += [int]$p.ProcessId
    }
    $ids = New-Object System.Collections.Generic.List[int]
    $cola = New-Object System.Collections.Generic.Queue[int]
    $cola.Enqueue($Raiz)
    while ($cola.Count -gt 0) {
        $id = $cola.Dequeue(); $ids.Add($id)
        if ($hijos.ContainsKey($id)) { foreach ($h in $hijos[$id]) { if ($h -ne $id) { $cola.Enqueue($h) } } }
    }
    return $ids
}

$inicio = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
$proc = Start-Process -FilePath $Exe -PassThru
"$inicio" | Set-Content -Encoding utf8 (Join-Path $Salida "inicio-$Nombre.txt")
while (-not $proc.HasExited) {
    $ids = Get-Arbol $proc.Id
    $ws = 0; $priv = 0; $n = 0
    foreach ($id in $ids) {
        try { $p = Get-Process -Id $id -ErrorAction Stop; $ws += $p.WorkingSet64; $priv += $p.PrivateMemorySize64; $n++ } catch {}
    }
    $t = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
    [string]::Format([cultureinfo]::InvariantCulture, "{0},{1:F1},{2:F1},{3}", $t, ($ws / 1MB), ($priv / 1MB), $n) | Add-Content -Encoding utf8 $csv
    Start-Sleep -Milliseconds 500
}
