#!/usr/bin/env bash
# Pemeriksaan kesehatan: backend HTTP, ejabberd, nginx, disk.
# Gagal -> exit 1 + webhook opsional (HEALTH_WEBHOOK_URL, POST JSON).
set -uo pipefail

BACKEND_PORT="${BACKEND_PORT:-8082}"
DOMAIN="${DOMAIN:-localhost}"
FAILURES=()

check_http() {
    local url="$1" name="$2" code
    code="$(curl -s -o /dev/null -w '%{http_code}' --max-time 10 "$url" || echo 000)"
    case "$code" in
        200|301|302|401|403) echo "[health] OK $name ($code) $url" ;;
        *) FAILURES+=("$name HTTP $code $url") ;;
    esac
}

check_http "http://127.0.0.1:$BACKEND_PORT/admin/login" "backend"
check_http "http://127.0.0.1/" "nginx"

for svc in e-absensi ejabberd nginx; do
    if systemctl is-active --quiet "$svc"; then
        echo "[health] OK systemd $svc"
    else
        FAILURES+=("systemd $svc tidak aktif")
    fi
done

if command -v ejabberdctl >/dev/null; then
    ejabberdctl status >/dev/null 2>&1 \
        && echo "[health] OK ejabberdctl status" \
        || FAILURES+=("ejabberdctl status gagal")
fi

DISK_USED="$(df -P /var/lib/e-absensi 2>/dev/null | awk 'NR==2 {gsub("%","",$5); print $5}')"
if [ -n "${DISK_USED:-}" ] && [ "$DISK_USED" -ge 90 ]; then
    FAILURES+=("disk /var/lib/e-absensi ${DISK_USED}% penuh")
else
    echo "[health] OK disk ${DISK_USED:-?}%"
fi

if [ "${#FAILURES[@]}" -gt 0 ]; then
    MSG="E-Absensi healthcheck GAGAL di $DOMAIN: ${FAILURES[*]}"
    echo "[health] $MSG" >&2
    logger -t e-absensi-health "$MSG" 2>/dev/null || true
    if [ -n "${HEALTH_WEBHOOK_URL:-}" ]; then
        curl -s --max-time 10 -X POST -H 'Content-Type: application/json' \
            --data "{\"text\": \"$MSG\"}" "$HEALTH_WEBHOOK_URL" >/dev/null || true
    fi
    exit 1
fi
echo "[health] semua sehat."
