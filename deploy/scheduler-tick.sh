#!/usr/bin/env bash
# Panggil scheduler tick backend. Dipicu e-absensi-scheduler.timer.
# Secret dibaca dari EnvironmentFile systemd (SCHEDULER_SECRET) dan
# tidak pernah dicetak ke log.
set -euo pipefail

BACKEND_PORT="${BACKEND_PORT:-8082}"
if [ -z "${SCHEDULER_SECRET:-}" ] || [ "${#SCHEDULER_SECRET}" -lt 16 ]; then
    echo "[scheduler] SCHEDULER_SECRET belum diisi (>=16 karakter) di env; tick dilewati." >&2
    exit 1
fi

# Header secret lewat berkas config curl sementara agar tidak muncul
# di daftar proses (ps) seperti argumen -H biasa.
umask 077
CFG="$(mktemp)"
trap 'rm -f "$CFG"' EXIT
printf 'header = "X-Scheduler-Secret: %s"\n' "$SCHEDULER_SECRET" > "$CFG"

code="$(curl -s -o /tmp/e-absensi-tick.out -w '%{http_code}' --max-time 120 \
    -K "$CFG" -X POST -H 'Content-Type: application/json' -d '{}' \
    "http://127.0.0.1:${BACKEND_PORT}/api/internal/scheduler/tick" || echo 000)"
if [ "$code" != "200" ]; then
    echo "[scheduler] tick gagal HTTP $code" >&2
    head -c 500 /tmp/e-absensi-tick.out >&2 || true
    echo >&2
    exit 1
fi
echo "[scheduler] tick OK: $(head -c 300 /tmp/e-absensi-tick.out)"
