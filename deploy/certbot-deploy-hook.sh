#!/usr/bin/env bash
# Hook perpanjangan certbot: salin sertifikat ke tempat yang bisa
# dibaca ejabberd (privkey Let's Encrypt tidak boleh dilonggarkan
# izinnya di tempat), lalu restart ejabberd. Dipasang certbot-https.sh
# ke /etc/letsencrypt/renewal-hooks/deploy/.
set -euo pipefail

LINEAGE="${RENEWED_LINEAGE:-}"
[ -n "$LINEAGE" ] && [ -f "$LINEAGE/fullchain.pem" ] || exit 0
install -d -o ejabberd -g ejabberd -m 0750 /etc/ejabberd/certs
install -o ejabberd -g ejabberd -m 0644 "$LINEAGE/fullchain.pem" /etc/ejabberd/certs/fullchain.pem
install -o ejabberd -g ejabberd -m 0640 "$LINEAGE/privkey.pem" /etc/ejabberd/certs/privkey.pem
systemctl restart ejabberd 2>/dev/null || true
