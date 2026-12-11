param(
    [Parameter(Mandatory = $true)][string]$Image,
    [Parameter(Mandatory = $true)][string]$OutputPath,
    [Parameter(Mandatory = $true)][string]$SourceRevision,
    [string]$QemuPath = 'C:\Program Files\qemu\qemu-system-x86_64.exe',
    [int]$WarmupSeconds = 10,
    [int]$IdleSeconds = 10,
    [int]$PointerEvents = 100,
    [int]$PointerIntervalMilliseconds = 100
)

$ErrorActionPreference = 'Stop'
$imagePath = (Resolve-Path -LiteralPath $Image).Path
$qemuExe = (Resolve-Path -LiteralPath $QemuPath).Path
$outputFull = [IO.Path]::GetFullPath($OutputPath)
$outputDir = [IO.Path]::GetDirectoryName($outputFull)
New-Item -ItemType Directory -Force -Path $outputDir | Out-Null
$serialPath = [IO.Path]::ChangeExtension($outputFull, '.serial.log')
$stderrPath = [IO.Path]::ChangeExtension($outputFull, '.qemu.stderr.log')
Remove-Item -LiteralPath $serialPath, $stderrPath -Force -ErrorAction SilentlyContinue

$listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
$listener.Start()
$qmpPort = ([Net.IPEndPoint]$listener.LocalEndpoint).Port
$listener.Stop()

$serialArg = 'file:' + ($serialPath -replace '\\', '/')
$driveArg = 'format=raw,file=' + ($imagePath -replace '\\', '/') + ',if=ide'
$qemuArgs = @(
    '-machine', 'pc-i440fx-8.2', '-accel', 'tcg,thread=single', '-cpu', 'qemu64',
    '-smp', '1,maxcpus=1', '-m', '256M', '-display', 'none', '-vga', 'std',
    '-monitor', 'none', '-qmp', "tcp:127.0.0.1:$qmpPort,server=on,wait=off",
    '-serial', $serialArg, '-nic', 'none', '-no-reboot', '-snapshot', '-drive', $driveArg
)
$process = $null
$client = $null
$reader = $null
$writer = $null
$nextId = 1

function Invoke-Qmp([string]$Command, [hashtable]$Arguments = @{}) {
    $script:nextId++
    $id = $script:nextId
    $script:writer.WriteLine((@{ execute = $Command; arguments = $Arguments; id = $id } | ConvertTo-Json -Compress -Depth 6))
    while ($true) {
        $response = $script:reader.ReadLine() | ConvertFrom-Json
        if ($response.id -eq $id) {
            if ($response.error) { throw ($response.error | ConvertTo-Json -Compress) }
            return $response
        }
    }
}

function Measure-Phase([string]$Phase) {
    $before = Get-Process -Id $script:process.Id
    $cpuStart = $before.CPU
    $workingSetStart = $before.WorkingSet64
    $timer = [Diagnostics.Stopwatch]::StartNew()
    if ($Phase -eq 'idle') {
        Start-Sleep -Seconds $IdleSeconds
    }
    else {
        for ($index = 0; $index -lt $PointerEvents; $index++) {
            $null = Invoke-Qmp 'human-monitor-command' @{ 'command-line' = 'mouse_move 1 0' }
            Start-Sleep -Milliseconds $PointerIntervalMilliseconds
        }
    }
    $timer.Stop()
    $after = Get-Process -Id $script:process.Id
    $cpuSeconds = $after.CPU - $cpuStart
    return [ordered]@{
        phase = $Phase
        wall_seconds = [math]::Round($timer.Elapsed.TotalSeconds, 3)
        process_cpu_seconds = [math]::Round($cpuSeconds, 3)
        one_core_percent = [math]::Round(($cpuSeconds / $timer.Elapsed.TotalSeconds) * 100, 2)
        working_set_start_bytes = $workingSetStart
        working_set_end_bytes = $after.WorkingSet64
    }
}

try {
    $process = Start-Process -FilePath $qemuExe -ArgumentList $qemuArgs -PassThru -WindowStyle Hidden -RedirectStandardError $stderrPath
    $deadline = (Get-Date).AddSeconds(45)
    while ((Get-Date) -lt $deadline) {
        if ($process.HasExited) { throw "QEMU exited before desktop ready: $(Get-Content -LiteralPath $stderrPath -Raw)" }
        if ((Test-Path -LiteralPath $serialPath) -and ((Get-Content -LiteralPath $serialPath -Raw) -match 'GUI\|DESKTOP\|READY\|PASS')) { break }
        Start-Sleep -Milliseconds 200
    }
    if (!(Test-Path -LiteralPath $serialPath) -or !((Get-Content -LiteralPath $serialPath -Raw) -match 'GUI\|DESKTOP\|READY\|PASS')) {
        throw 'Timed out waiting for GUI|DESKTOP|READY|PASS'
    }

    Start-Sleep -Seconds $WarmupSeconds
    $client = [Net.Sockets.TcpClient]::new()
    $client.Connect('127.0.0.1', $qmpPort)
    $reader = [IO.StreamReader]::new($client.GetStream())
    $writer = [IO.StreamWriter]::new($client.GetStream())
    $writer.AutoFlush = $true
    $null = $reader.ReadLine()
    $null = Invoke-Qmp 'qmp_capabilities'
    $idle = Measure-Phase 'idle'
    $active = Measure-Phase 'active'

    $serialText = Get-Content -LiteralPath $serialPath -Raw
    $idleMarker = [regex]::Matches($serialText, 'GUI\|RENDER\|IDLE_REPAINTS\|([0-9a-f]+)')
    $idleRepaints = if ($idleMarker.Count) { [Convert]::ToInt64($idleMarker[$idleMarker.Count - 1].Groups[1].Value, 16) } else { $null }
    $null = Invoke-Qmp 'quit'
    $client.Close()
    if (!$process.HasExited) {
        Wait-Process -Id $process.Id -Timeout 10 -ErrorAction SilentlyContinue
    }

    $result = [ordered]@{
        schema = 'protoos-polish04-qemu-host-resource-v1'
        tested_source_revision = $SourceRevision
        image_path = $imagePath
        image_sha256 = (Get-FileHash -LiteralPath $imagePath -Algorithm SHA256).Hash.ToLowerInvariant()
        qemu_version = (& $qemuExe --version | Select-Object -First 1).Trim()
        qemu_arguments = $qemuArgs
        guest_ram_mib = 256
        framebuffer = '1280x720 BGR888'
        warmup_seconds = $WarmupSeconds
        idle_repaint_count = $idleRepaints
        workload = @{ idle_seconds = $IdleSeconds; relative_pointer_events = $PointerEvents; event_interval_ms = $PointerIntervalMilliseconds }
        measurements = @($idle, $active)
        serial_path = [IO.Path]::GetFileName($serialPath)
    }
    $result | ConvertTo-Json -Depth 7 | Set-Content -LiteralPath $outputFull -Encoding utf8
    Get-Content -LiteralPath $outputFull -Raw
}
finally {
    if ($client) { $client.Dispose() }
    if ($process -and !$process.HasExited) { Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue }
}
