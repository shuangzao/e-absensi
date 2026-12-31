#!/usr/bin/env bash
# HTTPS Let's Encrypt untuk DOMAIN + CHAT_DOMAIN via certbot nginx plugin.
# TIDAK dijalankan installer/sandbox. Prasyarat: DNS A/AAAA kedua domain
# menunjuk server ini dan port 80 terbuka.
#   DOMAIN=absensi.example.com CHAT_DOMAIN=chat.example.com \
#   CERTBOT_EMAIL=admin@example.com bash deploy/certbot-https.sh
set -euo pipefail

DOMAIN="${DOMAIN:?DOMAIN wajib diisi}"
CHAT_DOMAIN="${CHAT_DOMAIN:-$DOMAIN}"
CERTBOT_EMAIL="${CERTBOT_EMAIL:?CERTBOT_EMAIL wajib diisi untuk pemberitahuan perpanjangan}"

[ "$(id -u)" -eq 0 ] || { echo "jalankan sebagai root (sudo)." >&2; exit 1; }
command -v certbot >/dev/null || { echo "certbot belum terpasang; jalankan install.sh dulu." >&2; exit 1; }

DOMAINS=(-d "$DOMAIN")
[ "$CHAT_DOMAIN" != "$DOMAIN" ] && DOMAINS+=(-d "$CHAT_DOMAIN")

certbot --nginx "${DOMAINS[@]}" \
    --email "$CERTBOT_EMAIL" --agree-tos --no-eff-email \
    --redirect --hsts

# ejabberd memakai sertifikat yang sama untuk STARTTLS 5222.
EJABBERD_YML="/etc/ejabberd/ejabberd.yml"
if [ -f "$EJABBERD_YML" ] && ! grep -q 'letsencrypt' "$EJABBERD_YML"; then
    cat >> "$EJABBERD_YML" <<YAML

## Ditambahkan certbot-https.sh
certfiles:
  - "/etc/letsencrypt/live/$DOMAIN/fullchain.pem"
  - "/etc/letsencrypt/live/$DOMAIN/privkey.pem"
YAML
    # ejabberd harus bisa membaca kunci; grup ssl-cert adalah pola Debian.
    chgrp ssl-cert "/etc/letsencrypt/live/$DOMAIN/privkey.pem" 2>/dev/null || true
    chmod 640 "/etc/letsencrypt/live/$DOMAIN/privkey.pem" 2>/dev/null || true
    usermod -a -G ssl-cert ejabberd 2>/dev/null || true
    systemctl restart ejabberd || true
    echo "[certbot] certfiles ejabberd ditambahkan; periksa ejabberdctl status."
fi

systemctl enable --now certbot.timer 2>/dev/null || true
certbot renew --dry-run
echo "[certbot] HTTPS aktif untuk $DOMAIN${CHAT_DOMAIN:+ dan $CHAT_DOMAIN}; perpanjangan otomatis via certbot.timer."
