#!/usr/bin/env bash
# Installer otomatis E-ABSENSI (Nezha Workforce) — satu bundle,
# satu port publik 443. Debian 12/13 atau Ubuntu 22.04/24.04, root.
#
# Pakai:
#   sudo DOMAIN=absensi.perusahaan.co.id EMAIL=it@perusahaan.co.id \
#        ADMIN_USERNAME=admin ./install.sh
#
# Memasang: backend+dashboard (binary bundle), ejabberd (paket distro,
# Erlang ikut terpasang otomatis — client tidak install manual),
# Redis, SQLite+migrasi otomatis saat boot, akun admin awal (kata
# sandi dibuat acak dan ditampilkan sekali), systemd, nginx reverse
# proxy HTTPS/WSS port 443, sertifikat Let's Encrypt.
# Port internal (backend 18082, ejabberd 5280, Redis 6379) hanya
# localhost. Idempoten: menjalankan ulang tidak menimpa secret/data.
set -euo pipefail

DOMAIN="${DOMAIN:-}"
EMAIL="${EMAIL:-}"
ADMIN_USERNAME="${ADMIN_USERNAME:-admin}"
APP_DIR="${APP_DIR:-/opt/e-absensi}"
BUNDLE_DIR="$(cd "$(dirname "$0")/.." && pwd)"

[ "$(id -u)" = 0 ] || { echo "Jalankan sebagai root (sudo)."; exit 1; }
[ -n "$DOMAIN" ] || { echo "DOMAIN wajib, mis. DOMAIN=absensi.perusahaan.co.id"; exit 1; }
[ -n "$EMAIL" ] || { echo "EMAIL wajib untuk Let's Encrypt."; exit 1; }
[ -x "$BUNDLE_DIR/e-absensi-backend" ] || {
  echo "Binary e-absensi-backend tidak ada di bundle ($BUNDLE_DIR)."; exit 1; }

export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq nginx redis-server ejabberd certbot \
  python3-certbot-nginx sqlite3 curl ca-certificates openssl >/dev/null

id eabsensi >/dev/null 2>&1 || useradd --system --home "$APP_DIR" \
  --shell /usr/sbin/nologin eabsensi
mkdir -p "$APP_DIR/data" "$APP_DIR/public" "$APP_DIR/data/uploads" \
  "$APP_DIR/data/selfies"
install -m 0755 "$BUNDLE_DIR/e-absensi-backend" "$APP_DIR/e-absensi-backend"
[ -d "$BUNDLE_DIR/public/build" ] && cp -a "$BUNDLE_DIR/public/build" \
  "$APP_DIR/public/"

gen() { openssl rand -base64 32 | tr -d '\n'; }
if [ ! -f "$APP_DIR/.env" ]; then
  ADMIN_PASSWORD="$(openssl rand -base64 18 | tr -d '/+=' | head -c 20)"
  JWT_SECRET="$(gen)"
  cat > "$APP_DIR/.env" <<EOF
APP_NAME=E-ABSENSI
APP_ENV=production
APP_DEBUG=false
APP_KEY=base64:$(gen)
APP_URL=https://$DOMAIN
SERVER_HOST=127.0.0.1
SERVER_PORT=18082
EABSENSI_DB=$APP_DIR/data/e-absensi.sqlite
EABSENSI_UPLOAD_DIR=$APP_DIR/data/uploads
EABSENSI_SELFIE_DIR=$APP_DIR/data/selfies
ADMIN_USERNAME=$ADMIN_USERNAME
ADMIN_PASSWORD=$ADMIN_PASSWORD
CACHE_STORE=failover
REDIS_URL=redis://127.0.0.1:6379
XMPP_DOMAIN=chat.e-absensi.local
XMPP_JWT_SECRET=$JWT_SECRET
XMPP_WEBSOCKET_URL=wss://$DOMAIN/xmpp-websocket
SCHEDULER_SECRET=$(gen)
EOF
  chmod 600 "$APP_DIR/.env"
  echo "$JWT_SECRET" > /etc/ejabberd/xmpp-jwt.key
  echo "$ADMIN_PASSWORD" > "$APP_DIR/admin-password.txt"
  chmod 600 "$APP_DIR/admin-password.txt"
  FIRST_INSTALL=1
else
  echo ".env sudah ada — secret dan data dipertahankan."
  FIRST_INSTALL=0
fi
chown -R eabsensi:eabsensi "$APP_DIR"
chmod 600 "$APP_DIR/.env"

# ejabberd: JWT auth, websocket hanya localhost, tanpa port publik
# selain lewat nginx 443. Lisensi ejabberd: GPLv2 (lihat README).
cat > /etc/ejabberd/ejabberd.yml <<EOF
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
    put_url: "https://$DOMAIN/upload"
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
EOF
chown root:ejabberd /etc/ejabberd/ejabberd.yml /etc/ejabberd/xmpp-jwt.key \
  2>/dev/null || true
chmod 640 /etc/ejabberd/ejabberd.yml /etc/ejabberd/xmpp-jwt.key

# Redis hanya localhost (bawaan distro sudah bind 127.0.0.1).
systemctl enable --now redis-server ejabberd >/dev/null 2>&1 || true
systemctl restart ejabberd

cat > /etc/systemd/system/e-absensi.service <<EOF
[Unit]
Description=E-ABSENSI backend Laravel-Rust
After=network.target redis-server.service ejabberd.service
[Service]
WorkingDirectory=$APP_DIR
EnvironmentFile=$APP_DIR/.env
ExecStart=$APP_DIR/e-absensi-backend
User=eabsensi
Restart=always
RestartSec=3
NoNewPrivileges=true
PrivateTmp=true
[Install]
WantedBy=multi-user.target
EOF
systemctl daemon-reload
systemctl enable --now e-absensi >/dev/null 2>&1 || systemctl restart e-absensi

# nginx: satu-satunya port publik 443 (80 hanya redirect+ACME).
cat > /etc/nginx/sites-available/e-absensi <<EOF
server {
    listen 80;
    server_name $DOMAIN;
    location / { return 301 https://\$host\$request_uri; }
}
server {
    listen 443 ssl http2;
    server_name $DOMAIN;
    client_max_body_size 30m;
    location /xmpp-websocket {
        proxy_pass http://127.0.0.1:5280/websocket;
        proxy_http_version 1.1;
        proxy_set_header Upgrade \$http_upgrade;
        proxy_set_header Connection "upgrade";
        proxy_set_header Host \$host;
        proxy_read_timeout 3600s;
    }
    location /upload {
        proxy_pass http://127.0.0.1:5280/upload;
        proxy_set_header Host \$host;
    }
    location / {
        proxy_pass http://127.0.0.1:18082;
        proxy_set_header Host \$host;
        proxy_set_header X-Real-IP \$remote_addr;
        proxy_set_header X-Forwarded-For \$proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto https;
    }
}
EOF
ln -sf /etc/nginx/sites-available/e-absensi /etc/nginx/sites-enabled/e-absensi
rm -f /etc/nginx/sites-enabled/default
nginx -t
systemctl reload nginx || systemctl restart nginx

# Sertifikat (butuh DNS A $DOMAIN -> server ini, port 80/443 terbuka).
certbot --nginx -d "$DOMAIN" --non-interactive --agree-tos \
  -m "$EMAIL" --redirect || {
  echo "PERINGATAN: certbot gagal. Periksa DNS/port, lalu jalankan:"
  echo "  certbot --nginx -d $DOMAIN -m $EMAIL --agree-tos --redirect"; }

echo "Menunggu backend sehat..."
for i in $(seq 1 30); do
  if curl -fsS -m 5 http://127.0.0.1:18082/api/health >/dev/null 2>&1; then
    curl -s http://127.0.0.1:18082/api/health; echo
    echo "SELESAI. Dashboard: https://$DOMAIN/admin"
    echo "Admin: $ADMIN_USERNAME"
    [ "$FIRST_INSTALL" = 1 ] && \
      echo "Kata sandi admin awal ada di $APP_DIR/admin-password.txt (hapus sesudah login pertama & ganti)."
    echo "Catatan: APK mobile harus dibangun menunjuk https://$DOMAIN"
    echo "(API_BASE di app/build.gradle.kts) agar terhubung ke server ini."
    exit 0
  fi
  sleep 3
done
echo "Backend belum sehat. Cek: journalctl -u e-absensi -n 50"
exit 1
