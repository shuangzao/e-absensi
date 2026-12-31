#!/usr/bin/env bash
# Installer E-Absensi v0.2.0 untuk Debian/Ubuntu (backend + ejabberd +
# nginx satu pintu + systemd). IDEMPOTENT: aman dijalankan ulang.
#
# Pemakaian (di server tujuan, sebagai root):
#   DOMAIN=absensi.example.com CHAT_DOMAIN=chat.example.com \
#   BACKEND_BIN=/path/e-absensi-backend ADMIN_BUILD_DIR=/path/public/build \
#     bash deploy/install.sh
#
# Tidak dijalankan otomatis oleh CI/sandbox. HTTPS terpisah:
#   bash deploy/certbot-https.sh
set -euo pipefail

DOMAIN="${DOMAIN:?DOMAIN wajib diisi, mis. absensi.example.com}"
CHAT_DOMAIN="${CHAT_DOMAIN:-$DOMAIN}"
BACKEND_PORT="${BACKEND_PORT:-8082}"
BACKEND_BIN="${BACKEND_BIN:-}"
ADMIN_BUILD_DIR="${ADMIN_BUILD_DIR:-}"
INSTALL_DIR="${INSTALL_DIR:-/opt/e-absensi}"
DATA_DIR="${DATA_DIR:-/var/lib/e-absensi}"
ETC_DIR="${ETC_DIR:-/etc/e-absensi}"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export DOMAIN CHAT_DOMAIN BACKEND_PORT

log() { printf '[install] %s\n' "$*"; }
die() { printf '[install] GAGAL: %s\n' "$*" >&2; exit 1; }

[ "$(id -u)" -eq 0 ] || die "jalankan sebagai root (sudo)."
command -v apt-get >/dev/null || die "installer ini untuk Debian/Ubuntu (apt-get tidak ditemukan)."

log "Paket sistem: nginx, ejabberd, certbot, sqlite3, redis, gettext..."
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq nginx ejabberd certbot python3-certbot-nginx \
    sqlite3 redis-server gettext-base curl ca-certificates openssl >/dev/null
log "ejabberd terpasang: $(ejabberdctl --version 2>/dev/null || echo 'versi tidak terbaca')"

log "Pengguna & direktori..."
id -u eabsensi >/dev/null 2>&1 || useradd --system --home "$DATA_DIR" --shell /usr/sbin/nologin eabsensi
install -d -o eabsensi -g eabsensi -m 0750 "$INSTALL_DIR" "$DATA_DIR" "$DATA_DIR/uploads" "$DATA_DIR/selfies"
install -d -o root -g eabsensi -m 0750 "$ETC_DIR"
install -d -o eabsensi -g eabsensi -m 0750 /var/log/e-absensi /var/backups/e-absensi

log "Biner backend & build admin..."
if [ -n "$BACKEND_BIN" ]; then
    [ -f "$BACKEND_BIN" ] || die "BACKEND_BIN tidak ditemukan: $BACKEND_BIN"
    install -o eabsensi -g eabsensi -m 0755 "$BACKEND_BIN" "$INSTALL_DIR/e-absensi-backend"
elif [ ! -x "$INSTALL_DIR/e-absensi-backend" ]; then
    die "BACKEND_BIN belum diisi dan $INSTALL_DIR/e-absensi-backend belum ada."
fi
if [ -n "$ADMIN_BUILD_DIR" ]; then
    [ -d "$ADMIN_BUILD_DIR" ] || die "ADMIN_BUILD_DIR tidak ditemukan: $ADMIN_BUILD_DIR"
    install -d -o eabsensi -g eabsensi "$INSTALL_DIR/public/build"
    cp -a "$ADMIN_BUILD_DIR"/. "$INSTALL_DIR/public/build"/
    chown -R eabsensi:eabsensi "$INSTALL_DIR/public"
fi
# Salin bundle deploy agar unit systemd bisa memanggil backup/healthcheck.
install -d "$INSTALL_DIR/deploy"
cp -a "$SCRIPT_DIR"/. "$INSTALL_DIR/deploy"/
chmod +x "$INSTALL_DIR/deploy"/*.sh

log "Berkas lingkungan (tidak menimpa yang sudah ada)..."
if [ ! -f "$ETC_DIR/e-absensi.env" ]; then
    umask 077
    cat > "$ETC_DIR/e-absensi.env" <<ENV
DOMAIN=$DOMAIN
CHAT_DOMAIN=$CHAT_DOMAIN
BACKEND_PORT=$BACKEND_PORT
APP_ENV=production
APP_DEBUG=false
APP_URL=https://$DOMAIN
APP_KEY=
SERVER_HOST=127.0.0.1
SERVER_PORT=$BACKEND_PORT
EABSENSI_DB=$DATA_DIR/e-absensi.sqlite
EABSENSI_UPLOAD_DIR=$DATA_DIR/uploads
EABSENSI_SELFIE_DIR=$DATA_DIR/selfies
ADMIN_USERNAME=admin
ADMIN_PASSWORD=
XMPP_HOST=$CHAT_DOMAIN
XMPP_WS_URL=wss://$DOMAIN/xmpp-websocket
XMPP_JWT_KEY_PATH=$ETC_DIR/xmpp-jwt.key
XMPP_JWT_ISSUER=e-absensi
HEALTH_WEBHOOK_URL=
BACKUP_DIR=/var/backups/e-absensi
BACKUP_KEEP_DAYS=14
ENV
    chown root:eabsensi "$ETC_DIR/e-absensi.env"
    chmod 640 "$ETC_DIR/e-absensi.env"
    log "ISI APP_KEY + ADMIN_PASSWORD di $ETC_DIR/e-absensi.env sebelum start."
else
    log "$ETC_DIR/e-absensi.env sudah ada, dibiarkan."
fi

log "Kunci JWT XMPP (dibuat sekali, tidak ditimpa)..."
if [ ! -f "$ETC_DIR/xmpp-jwt.key" ]; then
    umask 077
    openssl rand -base64 48 > "$ETC_DIR/xmpp-jwt.key"
    chown root:ejabberd "$ETC_DIR/xmpp-jwt.key" 2>/dev/null || chown root:eabsensi "$ETC_DIR/xmpp-jwt.key"
    chmod 640 "$ETC_DIR/xmpp-jwt.key"
fi

log "Konfigurasi ejabberd..."
XMPP_JWT_KEY_PATH="$ETC_DIR/xmpp-jwt.key" XMPP_JWT_ISSUER="e-absensi" \
    envsubst '$DOMAIN $CHAT_DOMAIN $XMPP_JWT_KEY_PATH $XMPP_JWT_ISSUER' \
    < "$SCRIPT_DIR/ejabberd/ejabberd.yml.template" > /etc/ejabberd/ejabberd.yml
chown root:ejabberd /etc/ejabberd/ejabberd.yml 2>/dev/null || true
chmod 640 /etc/ejabberd/ejabberd.yml
install -d -o ejabberd -g ejabberd -m 0750 /var/lib/ejabberd/upload 2>/dev/null || true
if command -v ejabberdctl >/dev/null; then
    ejabberdctl check config /etc/ejabberd/ejabberd.yml \
        || die "konfigurasi ejabberd ditolak versi terpasang; sesuaikan template (docs/EJABBERD.md)."
fi

log "Konfigurasi nginx satu pintu..."
envsubst '$DOMAIN $CHAT_DOMAIN $BACKEND_PORT' \
    < "$SCRIPT_DIR/nginx/e-absensi.conf.template" \
    > /etc/nginx/sites-available/e-absensi.conf
ln -sfn /etc/nginx/sites-available/e-absensi.conf /etc/nginx/sites-enabled/e-absensi.conf
nginx -t

log "Unit systemd..."
for unit in "$SCRIPT_DIR"/systemd/*; do
    install -m 0644 "$unit" "/etc/systemd/system/$(basename "$unit")"
done
systemctl daemon-reload
systemctl enable --now redis-server nginx ejabberd
systemctl enable e-absensi.service e-absensi-scheduler.timer \
    e-absensi-backup.timer e-absensi-health.timer
# Queue worker hanya bila subcommand terbukti ada di biner.
if "$INSTALL_DIR/e-absensi-backend" --help 2>/dev/null | grep -q 'queue:work'; then
    systemctl enable e-absensi-queue.service
    log "Queue worker diaktifkan (subcommand queue:work ditemukan)."
else
    log "PERINGATAN: subcommand queue:work tidak terdeteksi; unit queue TIDAK diaktifkan."
fi

log "Selesai. Langkah berikut:"
log "  1) Isi APP_KEY + ADMIN_PASSWORD: $ETC_DIR/e-absensi.env"
log "  2) systemctl start e-absensi e-absensi-scheduler.timer e-absensi-backup.timer e-absensi-health.timer"
log "  3) HTTPS: DOMAIN=$DOMAIN CHAT_DOMAIN=$CHAT_DOMAIN bash $INSTALL_DIR/deploy/certbot-https.sh"
log "  4) Firewall: 80/443 tcp; 5222 tcp bila XMPP native; TURN UDP lihat docs/EJABBERD.md."
