#!/usr/bin/env bash
# HTTPS Let's Encrypt untuk DOMAIN + CHAT_DOMAIN via certbot nginx plugin.
# TIDAK dijalankan installer/sandbox. Prasyarat: DNS A/AAAA kedua domain
# menunjuk server ini dan port 80 terbuka.
#   DOMAIN=absensi.example.com CHAT_DOMAIN=chat.example.com \
#   CERTBOT_EMAIL=admin@example.com bash deploy/certbot-https.sh
# Idempotent: sertifikat yang sudah ada diperbarui certbot, blok
# certfiles ejabberd hanya ditambahkan sekali, hook perpanjangan
# dipasang ulang dengan isi yang sama.
set -euo pipefail

DOMAIN="${DOMAIN:?DOMAIN wajib diisi}"
CHAT_DOMAIN="${CHAT_DOMAIN:-$DOMAIN}"
CERTBOT_EMAIL="${CERTBOT_EMAIL:?CERTBOT_EMAIL wajib diisi untuk pemberitahuan perpanjangan}"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

[ "$(id -u)" -eq 0 ] || { echo "jalankan sebagai root (sudo)." >&2; exit 1; }
command -v certbot >/dev/null || { echo "certbot belum terpasang; jalankan install.sh dulu." >&2; exit 1; }

DOMAINS=(-d "$DOMAIN")
[ "$CHAT_DOMAIN" != "$DOMAIN" ] && DOMAINS+=(-d "$CHAT_DOMAIN")

certbot --nginx "${DOMAINS[@]}" \
    --email "$CERTBOT_EMAIL" --agree-tos --no-eff-email \
    --redirect --hsts --keep-until-expiring

# Hook: salin sertifikat untuk ejabberd pada setiap perpanjangan.
install -d /etc/letsencrypt/renewal-hooks/deploy
install -m 0755 "$SCRIPT_DIR/certbot-deploy-hook.sh" \
    /etc/letsencrypt/renewal-hooks/deploy/e-absensi-ejabberd.sh
RENEWED_LINEAGE="/etc/letsencrypt/live/$DOMAIN" \
    /etc/letsencrypt/renewal-hooks/deploy/e-absensi-ejabberd.sh || true

# ejabberd memakai sertifikat yang sama untuk STARTTLS 5222.
EJABBERD_YML="/etc/ejabberd/ejabberd.yml"
if [ -f "$EJABBERD_YML" ] && ! grep -q '/etc/ejabberd/certs/fullchain.pem' "$EJABBERD_YML"; then
    cat >> "$EJABBERD_YML" <<'YAML'

## Ditambahkan certbot-https.sh (salinan diperbarui hook perpanjangan)
certfiles:
  - "/etc/ejabberd/certs/fullchain.pem"
  - "/etc/ejabberd/certs/privkey.pem"
YAML
    systemctl restart ejabberd || true
    echo "[certbot] certfiles ejabberd ditambahkan; periksa ejabberdctl status."
fi

systemctl enable --now certbot.timer 2>/dev/null || true
certbot renew --dry-run
echo "[certbot] HTTPS aktif untuk $DOMAIN dan $CHAT_DOMAIN; perpanjangan otomatis via certbot.timer + hook ejabberd."
