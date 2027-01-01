<#
  Setup E-ABSENSI untuk Windows — dipanggil installer NSIS sebagai Administrator.
  Memasang: backend+dashboard (service), Caddy reverse proxy satu port
  publik 443 + WSS (HTTPS otomatis Let's Encrypt bila Domain diisi),
  secret acak, admin awal, firewall 80/443, health check akhir.
  Redis (Memurai) dan ejabberd (WSL2) opsional — lihat README-WINDOWS.md.
  Idempoten: .env/data yang sudah ada tidak ditimpa.
#>
param(
  [string]$Domain = "",
  [string]$Email = "",
  [string]$AdminUsername = "admin",
  [string]$InstallDir = $PSScriptRoot,
  [switch]$InstallMemurai,
  [switch]$InstallEjabberdWsl
)
$ErrorActionPreference = "Stop"
function Log($m) { Write-Host "[e-absensi] $m" }
function New-Secret {
  $b = New-Object byte[] 32
  [Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($b)
  [Convert]::ToBase64String($b)
}
function Protect-File($path) {
  # Setara chmod 600: hanya SYSTEM + Administrators.
  icacls $path /inheritance:r /grant:r "SYSTEM:F" "Administrators:F" | Out-Null
}
$InstallDir = (Resolve-Path $InstallDir).Path
$dataDir = Join-Path $InstallDir "data"
New-Item -ItemType Directory -Force -Path $dataDir,
  (Join-Path $dataDir "uploads"), (Join-Path $dataDir "selfies"),
  (Join-Path $InstallDir "logs"), (Join-Path $InstallDir "caddy-data") | Out-Null

$envFile = Join-Path $InstallDir ".env"
$firstInstall = -not (Test-Path $envFile)
if ($firstInstall) {
  $adminPassword = New-Secret
  $jwtSecret = New-Secret
  $appUrl = if ($Domain) { "https://$Domain" } else { "http://localhost:8080" }
  $wsUrl  = if ($Domain) { "wss://$Domain/xmpp-websocket" } else { "ws://localhost:8080/xmpp-websocket" }
  $fwd = { param($p) $p -replace '\\','/' }
  @"
APP_NAME=E-ABSENSI
APP_ENV=production
APP_DEBUG=false
APP_KEY=base64:$(New-Secret)
APP_URL=$appUrl
SERVER_HOST=127.0.0.1
SERVER_PORT=18082
EABSENSI_DB=$(& $fwd (Join-Path $dataDir 'e-absensi.sqlite'))
EABSENSI_UPLOAD_DIR=$(& $fwd (Join-Path $dataDir 'uploads'))
EABSENSI_SELFIE_DIR=$(& $fwd (Join-Path $dataDir 'selfies'))
ADMIN_USERNAME=$AdminUsername
ADMIN_PASSWORD=$adminPassword
CACHE_STORE=failover
REDIS_URL=redis://127.0.0.1:6379
XMPP_DOMAIN=chat.e-absensi.local
XMPP_JWT_SECRET=$jwtSecret
XMPP_WEBSOCKET_URL=$wsUrl
SCHEDULER_SECRET=$(New-Secret)
"@ | Set-Content -Encoding ascii $envFile
  Protect-File $envFile
  $jwtSecret | Set-Content -Encoding ascii (Join-Path $InstallDir "xmpp-jwt.key")
  Protect-File (Join-Path $InstallDir "xmpp-jwt.key")
  $adminPassword | Set-Content -Encoding ascii (Join-Path $InstallDir "admin-password.txt")
  Protect-File (Join-Path $InstallDir "admin-password.txt")
  Log "Secret acak dibuat; kata sandi admin awal di admin-password.txt"
} else {
  Log ".env sudah ada - secret dan data dipertahankan."
}

# --- Caddyfile: satu port publik 443 (80 hanya redirect/ACME) ---
$caddyfile = Join-Path $InstallDir "Caddyfile"
if ($Domain) {
  $tlsLine = if ($Email) { "email $Email" } else { "" }
  @"
{
    $tlsLine
}
$Domain {
    encode zstd gzip
    request_body {
        max_size 30MB
    }
    handle /xmpp-websocket {
        rewrite * /websocket
        reverse_proxy 127.0.0.1:5280
    }
    handle /upload {
        reverse_proxy 127.0.0.1:5280
    }
    handle {
        reverse_proxy 127.0.0.1:18082
    }
}
"@ | Set-Content -Encoding ascii $caddyfile
} else {
  Log "Domain kosong: mode lokal HTTP :8080 (tanpa HTTPS). Isi Domain untuk 443."
  @"
:8080 {
    encode zstd gzip
    request_body {
        max_size 30MB
    }
    handle /xmpp-websocket {
        rewrite * /websocket
        reverse_proxy 127.0.0.1:5280
    }
    handle /upload {
        reverse_proxy 127.0.0.1:5280
    }
    handle {
        reverse_proxy 127.0.0.1:18082
    }
}
"@ | Set-Content -Encoding ascii $caddyfile
}

# --- Service Windows via WinSW (auto-start, restart on failure) ---
function Install-Service($name, $display, $exe, $args, $envMap) {
  $svcExe = Join-Path $InstallDir "$name-service.exe"
  Copy-Item (Join-Path $InstallDir "WinSW-x64.exe") $svcExe -Force
  $envXml = ""
  if ($envMap) {
    foreach ($k in $envMap.Keys) {
      $v = [Security.SecurityElement]::Escape($envMap[$k])
      $envXml += "  <env name=`"$k`" value=`"$v`"/>`n"
    }
  }
  @"
<service>
  <id>$name</id>
  <name>$display</name>
  <description>$display (E-ABSENSI)</description>
  <executable>$exe</executable>
  <arguments>$args</arguments>
  <workingdirectory>$InstallDir</workingdirectory>
$envXml  <logpath>$InstallDir\logs</logpath>
  <log mode="roll-by-size"><sizeThreshold>10240</sizeThreshold><keepFiles>5</keepFiles></log>
  <startmode>Automatic</startmode>
  <onfailure action="restart" delay="3 sec"/>
  <stoptimeout>15 sec</stoptimeout>
</service>
"@ | Set-Content -Encoding ascii (Join-Path $InstallDir "$name-service.xml")
  Protect-File (Join-Path $InstallDir "$name-service.xml")
  & $svcExe stop 2>$null | Out-Null
  & $svcExe uninstall 2>$null | Out-Null
  & $svcExe install
  if ($LASTEXITCODE -ne 0) { throw "Gagal memasang service $name" }
  & $svcExe start
  Log "Service $name terpasang dan dijalankan (auto-start)."
}

$envMap = [ordered]@{}
foreach ($line in Get-Content $envFile) {
  if ($line -match '^([^=#]+)=(.*)$') { $envMap[$Matches[1]] = $Matches[2] }
}
Install-Service "e-absensi-backend" "E-ABSENSI Backend" `
  (Join-Path $InstallDir "e-absensi-backend.exe") "" $envMap
$env:XDG_DATA_HOME = Join-Path $InstallDir "caddy-data"
Install-Service "e-absensi-caddy" "E-ABSENSI Reverse Proxy (Caddy)" `
  (Join-Path $InstallDir "caddy.exe") `
  "run --config `"$caddyfile`" --adapter caddyfile" `
  @{ XDG_DATA_HOME = (Join-Path $InstallDir "caddy-data") }

# --- Firewall: hanya 80/443 publik (8080 hanya mode lokal) ---
foreach ($rule in @(
  @{ Name = "E-ABSENSI HTTPS 443"; Port = 443 },
  @{ Name = "E-ABSENSI HTTP 80";   Port = 80 })) {
  if (-not (Get-NetFirewallRule -DisplayName $rule.Name -ErrorAction SilentlyContinue)) {
    New-NetFirewallRule -DisplayName $rule.Name -Direction Inbound `
      -Protocol TCP -LocalPort $rule.Port -Action Allow | Out-Null
  }
}
Log "Firewall: port 80/443 dibuka. Port internal 18082/5280/6379 hanya localhost."

# --- Redis opsional: Memurai Developer (dev/test, restart tiap 10 hari) ---
if ($InstallMemurai) {
  Log "Memasang Memurai Developer via winget (lisensi dev/test saja)..."
  winget install -e --id Memurai.MemuraiDeveloper --silent `
    --accept-package-agreements --accept-source-agreements
  Log "Memurai selesai (cek service 'Memurai'). Produksi: lisensi Enterprise."
} else {
  Log "Redis dilewati: cache failover ke memori. Lihat README untuk Memurai."
}

# --- ejabberd opsional via WSL2 (tidak ada installer Windows resmi modern) ---
if ($InstallEjabberdWsl) {
  & (Join-Path $InstallDir "ejabberd-wsl.ps1") -InstallDir $InstallDir -Domain $Domain
} else {
  Log "ejabberd dilewati: chat nonaktif sampai ejabberd-wsl.ps1 dijalankan."
}

# --- Health check akhir ---
Log "Menunggu backend sehat..."
$ok = $false
foreach ($i in 1..30) {
  try {
    $h = Invoke-RestMethod -Uri "http://127.0.0.1:18082/api/health" -TimeoutSec 5
    if ($h.status -eq "ok") { $ok = $true; break }
  } catch { Start-Sleep -Seconds 3 }
}
if ($ok) {
  $url = if ($Domain) { "https://$Domain/admin" } else { "http://localhost:8080/admin" }
  Log "SELESAI. Dashboard: $url"
  Log "Admin: $AdminUsername (kata sandi awal: admin-password.txt, ganti sesudah login)"
  Log "Catatan: APK mobile harus dibangun menunjuk URL server ini."
  exit 0
}
Log "Backend belum sehat. Cek log di $InstallDir\logs dan service e-absensi-backend."
exit 1
