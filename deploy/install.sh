#!/usr/bin/env bash
# Installer E-Absensi untuk Debian/Ubuntu (backend + ejabberd +
# nginx satu pintu + systemd). IDEMPOTENT: aman dijalankan ulang;
# env yang sudah ada tidak ditimpa (kunci yang kurang ditambahkan),
# konfigurasi lama dicadangkan bila berubah, secret tidak dirotasi.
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
ENV_FILE="$ETC_DIR/e-absensi.env"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export DOMAIN CHAT_DOMAIN BACKEND_PORT INSTALL_DIR

log() { printf '[install] %s\n' "$*"; }
die() { printf '[install] GAGAL: %s\n' "$*" >&2; exit 1; }

[ "$(id -u)" -eq 0 ] || die "jalankan sebagai root (sudo)."
command -v apt-get >/dev/null || die "installer ini untuk Debian/Ubuntu (apt-get tidak ditemukan)."
case "$DOMAIN" in (*[!a-zA-Z0-9.-]*|'') die "DOMAIN tidak valid: $DOMAIN";; esac
case "$CHAT_DOMAIN" in (*[!a-zA-Z0-9.-]*|'') die "CHAT_DOMAIN tidak valid: $CHAT_DOMAIN";; esac
case "$BACKEND_PORT" in (*[!0-9]*|'') die "BACKEND_PORT harus angka.";; esac

log "Paket sistem: nginx, ejabberd, certbot, sqlite3, redis, gettext..."
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq nginx ejabberd certbot python3-certbot-nginx \
    sqlite3 redis-server gettext-base curl ca-certificates openssl python3 >/dev/null
log "ejabberd terpasang: $(ejabberdctl --version 2>/dev/null || echo 'versi tidak terbaca')"

log "Pengguna & direktori..."
id -u eabsensi >/dev/null 2>&1 || useradd --system --home "$DATA_DIR" --shell /usr/sbin/nologin eabsensi
install -d -o eabsensi -g eabsensi -m 0750 "$INSTALL_DIR" "$DATA_DIR" "$DATA_DIR/uploads" "$DATA_DIR/selfies"
install -d -o root -g eabsensi -m 0750 "$ETC_DIR"
install -d -o eabsensi -g eabsensi -m 0750 /var/log/e-absensi /var/backups/e-absensi
install -d -o ejabberd -g ejabberd -m 0750 /var/lib/ejabberd/upload /etc/ejabberd/certs 2>/dev/null || true

log "Biner backend & build admin..."
if [ -n "$BACKEND_BIN" ]; then
    [ -f "$BACKEND_BIN" ] || die "BACKEND_BIN tidak ditemukan: $BACKEND_BIN"
    install -o eabsensi -g eabsensi -m 0755 "$BACKEND_BIN" "$INSTALL_DIR/e-absensi-backend"
elif [ ! -x "$INSTALL_DIR/e-absensi-backend" ]; then
    die "BACKEND_BIN belum diisi dan $INSTALL_DIR/e-absensi-backend belum ada."
fi
if [ -n "$ADMIN_BUILD_DIR" ]; then
    [ -d "$ADMIN_BUILD_DIR" ] || die "ADMIN_BUILD_DIR tidak ditemukan: $ADMIN_BUILD_DIR"
    [ -f "$ADMIN_BUILD_DIR/manifest.json" ] || die "manifest.json tidak ada di ADMIN_BUILD_DIR (build belum jadi?)."
    # Ganti utuh agar aset hash lama tidak menumpuk.
    rm -rf "$INSTALL_DIR/public/build"
    install -d -o eabsensi -g eabsensi "$INSTALL_DIR/public/build"
    cp -a "$ADMIN_BUILD_DIR"/. "$INSTALL_DIR/public/build"/
    # Pra-kompresi bila build belum menyediakannya (gzip_static nginx).
    find "$INSTALL_DIR/public/build/assets" -type f \
        \( -name '*.js' -o -name '*.css' \) -size +1k \
        -exec sh -c 'for f; do [ -f "$f.gz" ] || gzip -9 -kf "$f"; done' sh {} +
    chown -R eabsensi:eabsensi "$INSTALL_DIR/public"
fi
# Salin bundle deploy agar unit systemd bisa memanggil script-nya.
install -d "$INSTALL_DIR/deploy"
cp -a "$SCRIPT_DIR"/. "$INSTALL_DIR/deploy"/
chmod +x "$INSTALL_DIR/deploy"/*.sh

# --- Env: buat bila belum ada; tambahkan kunci yang kurang saja. ---
env_get() { # env_get KUNCI -> nilai atau kosong
    [ -f "$ENV_FILE" ] || return 0
    sed -n "s/^$1=//p" "$ENV_FILE" | tail -1
}
env_ensure() { # env_ensure KUNCI NILAI — tambah hanya bila belum ada/kosong
    local key="$1" value="$2" current
    current="$(env_get "$key")"
    if [ -z "$current" ]; then
        umask 077
        if [ -f "$ENV_FILE" ]; then
            grep -v "^$key=[[:space:]]*$" "$ENV_FILE" > "$ENV_FILE.tmp" || true
            mv "$ENV_FILE.tmp" "$ENV_FILE"
        fi
        printf '%s=%s\n' "$key" "$value" >> "$ENV_FILE"
        log "env: $key ditambahkan."
    fi
}
gen_secret() { openssl rand -hex 32; }

log "Berkas lingkungan (tidak menimpa nilai yang sudah ada)..."
if [ ! -f "$ENV_FILE" ]; then
    umask 077
    cat > "$ENV_FILE" <<ENV
DOMAIN=$DOMAIN
CHAT_DOMAIN=$CHAT_DOMAIN
BACKEND_PORT=$BACKEND_PORT
APP_ENV=production
APP_DEBUG=false
APP_URL=https://$DOMAIN
APP_KEY=
SERVER_HOST=127.0.0.1
SERVER_PORT=$BACKEND_PORT
DATABASE_URL=sqlite://$DATA_DIR/e-absensi.sqlite
EABSENSI_DB=$DATA_DIR/e-absensi.sqlite
EABSENSI_UPLOAD_DIR=$DATA_DIR/uploads
EABSENSI_SELFIE_DIR=$DATA_DIR/selfies
EABSENSI_BACKUP_DIR=/var/backups/e-absensi
ADMIN_USERNAME=admin
ADMIN_PASSWORD=<redacted>
CACHE_STORE=failover
REDIS_URL=redis://127.0.0.1:6379
HEALTH_WEBHOOK_URL=
BACKUP_DIR=/var/backups/e-absensi
BACKUP_KEEP_DAYS=14
ENV
    log "ISI APP_KEY + ADMIN_PASSWORD di $ENV_FILE sebelum start."
fi
# Nama env yang benar-benar dibaca backend (xmpp.rs/v020_ops.rs).
env_ensure XMPP_DOMAIN "$CHAT_DOMAIN"
env_ensure XMPP_MUC_DOMAIN "conference.$CHAT_DOMAIN"
env_ensure XMPP_WEBSOCKET_URL "wss://$DOMAIN/xmpp-websocket"
env_ensure XMPP_JWT_SECRET "$(gen_secret)"
env_ensure SCHEDULER_SECRET "$(gen_secret)"
chown root:eabsensi "$ENV_FILE"
chmod 640 "$ENV_FILE"

# --- JWK ejabberd dari XMPP_JWT_SECRET yang sama persis. ---
# Backend memakai string secret apa adanya sebagai kunci HMAC;
# ejabberd membaca berkas JWK dengan k = base64url(byte secret).
XMPP_JWT_JWK_PATH="$ETC_DIR/xmpp-jwt.jwk"
log "Kunci JWT XMPP (JWK diturunkan dari XMPP_JWT_SECRET env)..."
XMPP_JWT_SECRET_VALUE="$(env_get XMPP_JWT_SECRET)"
[ "${#XMPP_JWT_SECRET_VALUE}" -ge 16 ] || die "XMPP_JWT_SECRET di env kurang dari 16 karakter."
umask 077
XMPP_JWT_SECRET_VALUE="$XMPP_JWT_SECRET_VALUE" python3 - "$XMPP_JWT_JWK_PATH" <<'JWKPY'
import base64, json, os, sys
secret = os.environ["XMPP_JWT_SECRET_VALUE"].encode()
jwk = {"kty": "oct", "k": base64.urlsafe_b64encode(secret).rstrip(b"=").decode(),
       "alg": "HS256", "use": "sig"}
with open(sys.argv[1], "w") as fh:
    json.dump(jwk, fh)
JWKPY
chown root:ejabberd "$XMPP_JWT_JWK_PATH" 2>/dev/null || chown root:eabsensi "$XMPP_JWT_JWK_PATH"
chmod 640 "$XMPP_JWT_JWK_PATH"
unset XMPP_JWT_SECRET_VALUE

render() { # render TEMPLATE TUJUAN '$VAR ...' — cadangkan bila berubah
    local src="$1" dst="$2" vars="$3"
    local tmp; tmp="$(mktemp)"
    envsubst "$vars" < "$src" > "$tmp"
    if [ -f "$dst" ] && ! cmp -s "$tmp" "$dst"; then
        cp -a "$dst" "$dst.bak-$(date +%Y%m%d-%H%M%S)"
        log "konfigurasi lama dicadangkan: $dst.bak-*"
    fi
    install -m 0644 "$tmp" "$dst"
    rm -f "$tmp"
}

log "Konfigurasi ejabberd..."
export XMPP_JWT_JWK_PATH
render "$SCRIPT_DIR/ejabberd/ejabberd.yml.template" /etc/ejabberd/ejabberd.yml \
    '$DOMAIN $CHAT_DOMAIN $XMPP_JWT_JWK_PATH'
chown root:ejabberd /etc/ejabberd/ejabberd.yml 2>/dev/null || true
chmod 640 /etc/ejabberd/ejabberd.yml
if command -v ejabberdctl >/dev/null; then
    ejabberdctl check config /etc/ejabberd/ejabberd.yml \
        || die "konfigurasi ejabberd ditolak versi terpasang; sesuaikan template (docs/EJABBERD.md)."
fi

log "Konfigurasi nginx satu pintu..."
render "$SCRIPT_DIR/nginx/e-absensi.conf.template" \
    /etc/nginx/sites-available/e-absensi.conf \
    '$DOMAIN $CHAT_DOMAIN $BACKEND_PORT $INSTALL_DIR'
ln -sfn /etc/nginx/sites-available/e-absensi.conf /etc/nginx/sites-enabled/e-absensi.conf
nginx -t

log "Unit systemd..."
for unit in "$SCRIPT_DIR"/systemd/*; do
    install -m 0644 "$unit" "/etc/systemd/system/$(basename "$unit")"
done
# Unit queue lama dihapus: backend tidak punya subcommand queue:work;
# job diproses scheduler tick.
if [ -f /etc/systemd/system/e-absensi-queue.service ]; then
    systemctl disable --now e-absensi-queue.service 2>/dev/null || true
    rm -f /etc/systemd/system/e-absensi-queue.service
    log "unit e-absensi-queue lama dihapus (job lewat scheduler tick)."
fi
systemctl daemon-reload
systemctl enable --now redis-server nginx ejabberd
systemctl enable e-absensi.service e-absensi-scheduler.timer \
    e-absensi-backup.timer e-absensi-health.timer

# Pemberitahuan lisensi ejabberd ikut terpasang bersama bundle.
install -m 0644 "$SCRIPT_DIR/NOTICE-GPLv2.md" "$INSTALL_DIR/NOTICE-GPLv2.md"

log "Selesai. Langkah berikut:"
log "  1) Isi APP_KEY + ADMIN_PASSWORD: $ENV_FILE"
log "  2) systemctl start e-absensi e-absensi-scheduler.timer e-absensi-backup.timer e-absensi-health.timer"
log "  3) HTTPS: DOMAIN=$DOMAIN CHAT_DOMAIN=$CHAT_DOMAIN CERTBOT_EMAIL=... bash $INSTALL_DIR/deploy/certbot-https.sh"
log "  4) Firewall: 80/443 tcp; 5222 tcp bila XMPP native; TURN UDP 3478+49152-65535 bila diaktifkan (docs/EJABBERD.md)."
log "     Backend $BACKEND_PORT dan ejabberd 5280 hanya localhost di belakang nginx."
log "  5) Verifikasi: bash $INSTALL_DIR/deploy/healthcheck.sh"
