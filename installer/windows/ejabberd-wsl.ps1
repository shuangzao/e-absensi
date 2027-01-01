<#
  ejabberd untuk Windows lewat WSL2 (Ubuntu).
  ProcessOne tidak lagi menerbitkan installer Windows resmi (terakhir
  sekitar 2020; rekomendasi resmi mereka: Docker). Jalur yang
  terpelihara di Windows adalah ejabberd paket Ubuntu di dalam WSL2.
  Syarat: WSL2 + distro Ubuntu terpasang (wsl --install -d Ubuntu),
  lalu jalankan script ini sebagai Administrator.
  Port 5280 hanya localhost; publik lewat Caddy 443 /xmpp-websocket.
#>
param([string]$InstallDir = $PSScriptRoot, [string]$Domain = "")
$ErrorActionPreference = "Stop"
function Log($m) { Write-Host "[ejabberd-wsl] $m" }

$distros = (wsl.exe -l -q) -replace "`0","" | Where-Object { $_ -match "Ubuntu" }
if (-not $distros) {
  Log "WSL2 Ubuntu tidak ditemukan. Pasang dulu: wsl --install -d Ubuntu"
  Log "lalu restart dan jalankan ulang script ini. Chat tetap nonaktif."
  exit 2
}
$jwtKey = Join-Path $InstallDir "xmpp-jwt.key"
if (-not (Test-Path $jwtKey)) { Log "xmpp-jwt.key tidak ada; jalankan setup.ps1 dulu."; exit 1 }
$jwt = (Get-Content $jwtKey -Raw).Trim()
$putUrl = if ($Domain) { "https://$Domain/upload" } else { "http://localhost:8080/upload" }

$yml = @"
hosts:
  - "chat.e-absensi.local"
loglevel: info
listen:
  - ip: "127.0.0.1"
    port: 5280
    module: ejabberd_http
    tls: false
    request_handlers:
      "/websocket": ejabberd_http_ws
      "/upload": mod_http_upload
      "/bosh": mod_bosh
auth_method: jwt
jwt_key: /etc/ejabberd/xmpp-jwt.key
jwt_jid_field: "sub"
acl:
  admin:
    user:
      - "admin@chat.e-absensi.local"
access_rules:
  c2s:
    deny: blocked
    allow: all
  configure:
    allow: admin
  muc_create:
    allow: all
  pubsub_createnode:
    allow: all
shaper:
  normal: 100000
  fast: 1000000
shaper_rules:
  max_user_sessions: 10
  c2s_shaper:
    - none: admin
    - normal: all
modules:
  mod_adhoc: {}
  mod_admin_extra: {}
  mod_blocking: {}
  mod_bosh: {}
  mod_caps: {}
  mod_carboncopy: {}
  mod_client_state: {}
  mod_configure: {}
  mod_disco: {}
  mod_http_upload:
    put_url: "$putUrl"
    max_size: 26214400
  mod_last: {}
  mod_mam:
    default: always
  mod_muc:
    access:
      - allow
    access_admin:
      - allow: admin
    access_create: muc_create
    access_persistent: muc_create
    access_mam:
      - allow
    default_room_options:
      mam: true
  mod_offline:
    access_max_user_messages: max_user_offline_messages
  mod_ping: {}
  mod_privacy: {}
  mod_private: {}
  mod_pubsub: {}
  mod_roster: {}
  mod_shared_roster: {}
  mod_stream_mgmt: {}
  mod_vcard: {}
  mod_version: {}
"@
$tmpYml = Join-Path $env:TEMP "ejabberd-eabsensi.yml"
$yml | Set-Content -Encoding ascii $tmpYml
$wslYml = (wsl.exe wslpath -a ($tmpYml -replace '\\','/')).Trim()

Log "Memasang ejabberd di WSL2 Ubuntu (apt)..."
wsl.exe -u root -- bash -lc "export DEBIAN_FRONTEND=noninteractive; apt-get update -qq && apt-get install -y -qq ejabberd >/dev/null && cp '$wslYml' /etc/ejabberd/ejabberd.yml && printf '%s' '$jwt' > /etc/ejabberd/xmpp-jwt.key && chown root:ejabberd /etc/ejabberd/ejabberd.yml /etc/ejabberd/xmpp-jwt.key && chmod 640 /etc/ejabberd/ejabberd.yml /etc/ejabberd/xmpp-jwt.key && (service ejabberd restart || ejabberdctl restart || (ejabberdctl stop; sleep 2; ejabberdctl start))"
if ($LASTEXITCODE -ne 0) { Log "Gagal memasang ejabberd di WSL2."; exit 1 }
Log "ejabberd jalan di WSL2, websocket 127.0.0.1:5280."
Log "Catatan: WSL2 tidak auto-start sebelum login; aktifkan systemd di /etc/wsl.conf"
Log "dan buat Scheduled Task 'wsl -d Ubuntu -u root service ejabberd start' saat boot."
