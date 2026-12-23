#requires -Version 7.2
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$RelayExe,
    [Parameter(Mandatory)][string]$IdentityRoot,
    [ValidateSet('auto', 'quic', 'tcp')][string]$Transport = 'auto',
    [switch]$DirectIP,
    [switch]$CheckOnly
)

$ErrorActionPreference = 'Stop'
$name = 'relay.hikyou.net'
$config = ssh -G hikyou-relay
if ($LASTEXITCODE -ne 0) { throw 'Cannot read the local SSH alias.' }
$target = ($config | Select-String '^hostname ' | Select-Object -First 1).Line.Split(' ')[1]
if ($target -notmatch '^\d+\.\d+\.\d+\.\d+$' -or
    ([ipaddress]$target).IPAddressToString -ne $target) {
    throw 'The SSH alias must specify the VPS IPv4 address.'
}
if (!$DirectIP) {
    $ips = [System.Net.Dns]::GetHostAddresses($name)
    if ($ips.Length -ne 1 -or $ips[0].IPAddressToString -ne $target) {
        throw 'Unexpected Relay DNS response. Check A, AAAA and proxy status.'
    }
}

function RequiredFile([string]$Path) {
    if (!(Test-Path -LiteralPath $Path -PathType Leaf)) {
        throw "Missing file: $(Split-Path $Path -Leaf)"
    }
    (Resolve-Path -LiteralPath $Path).Path
}

$start = [System.Diagnostics.ProcessStartInfo]::new((Get-Command bun.exe).Source)
$start.UseShellExecute = $false
$start.WorkingDirectory = Split-Path $PSScriptRoot -Parent
$start.Arguments = 'run tauri dev'
$start.Environment['HIKYOU_RELAY_BIN'] = RequiredFile $RelayExe
foreach ($role in 'host','guest') {
    $dir = Join-Path $IdentityRoot $role
    foreach ($file in 'ca.crt','host.crt','guest.crt',"$role.sealed") {
        $null = RequiredFile (Join-Path $dir $file)
    }
    $start.Environment["HIKYOU_RELAY_$($role.ToUpperInvariant())_CERTS"] = (Resolve-Path -LiteralPath $dir).Path
}
$endpoint = if ($DirectIP) { $target } else { $name }
$start.Environment['HIKYOU_RELAY_ADDR'] = "${endpoint}:18443"
$start.Environment['HIKYOU_RELAY_NAME'] = $name
$start.Environment['HIKYOU_RELAY_TRANSPORT'] = $Transport
if (Get-Process -Name hikyou-airplane -ErrorAction SilentlyContinue) {
    throw 'Exit the existing Airplane instance first.'
}
Write-Host "Relay dev: files and endpoint checked; transport=$Transport, direct IP=$DirectIP"
if ($CheckOnly) { return }
$dev = [System.Diagnostics.Process]::Start($start)
try {
    $dev.WaitForExit()
    if ($dev.ExitCode -ne 0) { throw "Tauri dev stopped with exit code $($dev.ExitCode)" }
} finally {
    $dev.Dispose()
}
