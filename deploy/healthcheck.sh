#!/usr/bin/env bash
# Pemeriksaan kesehatan: backend /api/health + login, nginx, ejabberd
# (termasuk 5280 hanya localhost), scheduler secret, backup terakhir,
# job macet, disk. Gagal -> exit 1 + webhook opsional.
set -uo pipefail

BACKEND_PORT="${BACKEND_PORT:-8082}"
DOMAIN="${DOMAIN:-localhost}"
BACKUP_DIR="${BACKUP_DIR:-/var/backups/e-absensi}"
DB_PATH="${EABSENSI_DB:-/var/lib/e-absensi/e-absensi.sqlite}"
FAILURES=()

check_http() {
    local url="$1" name="$2" code
    code="$(curl -s -o /dev/null -w '%{http_code}' --max-time 10 "$url" || echo 000)"
    case "$code" in
        200|301|302|401|403) echo "[health] OK $name ($code) $url" ;;
        *) FAILURES+=("$name HTTP $code $url") ;;
    esac
}

check_http "http://127.0.0.1:$BACKEND_PORT/api/health" "backend-health"
check_http "http://127.0.0.1:$BACKEND_PORT/admin/login" "backend-login"
check_http "http://127.0.0.1/" "nginx"

for svc in e-absensi ejabberd nginx; do
    if systemctl is-active --quiet "$svc" 2>/dev/null; then
        echo "[health] OK systemd $svc"
    else
        FAILURES+=("systemd $svc tidak aktif")
    fi
done
for timer in e-absensi-scheduler.timer e-absensi-backup.timer; do
    systemctl is-enabled --quiet "$timer" 2>/dev/null \
        && echo "[health] OK timer $timer" \
        || FAILURES+=("timer $timer tidak enabled")
done

if command -v ejabberdctl >/dev/null; then
    ejabberdctl status >/dev/null 2>&1 \
        && echo "[health] OK ejabberdctl status" \
        || FAILURES+=("ejabberdctl status gagal")
fi
# Listener HTTP ejabberd tidak boleh terbuka ke publik.
if command -v ss >/dev/null; then
    if ss -tlnH 'sport = :5280' 2>/dev/null | grep -qE '0\.0\.0\.0:5280|\[::\]:5280|\*:5280'; then
        FAILURES+=("ejabberd 5280 terbuka publik (harus 127.0.0.1)")
    else
        echo "[health] OK 5280 tidak publik"
    fi
fi

if [ -z "${SCHEDULER_SECRET:-}" ] || [ "${#SCHEDULER_SECRET}" -lt 16 ]; then
    FAILURES+=("SCHEDULER_SECRET belum terkonfigurasi; scheduler tick akan gagal")
else
    echo "[health] OK scheduler secret terkonfigurasi"
fi

# Backup terakhir tidak boleh lebih tua dari 36 jam.
latest="$(find "$BACKUP_DIR" -mindepth 1 -maxdepth 1 -type d -name '20*' \
    -printf '%T@ %p\n' 2>/dev/null | sort -rn | head -1 | cut -d' ' -f2-)"
if [ -n "${latest:-}" ]; then
    age_h=$(( ( $(date +%s) - $(stat -c %Y "$latest") ) / 3600 ))
    if [ "$age_h" -gt 36 ]; then
        FAILURES+=("backup terakhir ${age_h} jam lalu ($latest)")
    else
        echo "[health] OK backup terakhir ${age_h} jam lalu"
    fi
else
    FAILURES+=("belum ada backup di $BACKUP_DIR")
fi

# Job running yatim (lihat deploy/jobs-unstick.sh).
if [ -f "$DB_PATH" ] && command -v sqlite3 >/dev/null; then
    threshold="$(TZ=Asia/Jakarta date -d '-30 minutes' '+%Y-%m-%d %H:%M:%S')"
    stuck="$(sqlite3 -readonly "$DB_PATH" \
        "SELECT count(*) FROM jobs WHERE status='running' AND locked_at < '$threshold';" \
        2>/dev/null || echo '?')"
    if [ "$stuck" != "0" ]; then
        FAILURES+=("$stuck job macet running >30 menit (deploy/jobs-unstick.sh)")
    else
        echo "[health] OK tidak ada job macet"
    fi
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
        # JSON dibangun python3 agar tanda kutip di pesan aman.
        payload="$(MSG="$MSG" python3 -c 'import json,os; print(json.dumps({"text": os.environ["MSG"]}))')"
        curl -s --max-time 10 -X POST -H 'Content-Type: application/json' \
            --data "$payload" "$HEALTH_WEBHOOK_URL" >/dev/null || true
    fi
    exit 1
fi
echo "[health] semua sehat."
