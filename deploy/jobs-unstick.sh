#!/usr/bin/env bash
# Lepaskan job macet: baris jobs status=running yang locked_at-nya
# lebih tua dari ambang (backend claim_due_jobs hanya mengambil
# pending, jadi running yatim tidak pernah diproses lagi).
# Pemakaian: CONFIRM=1 bash deploy/jobs-unstick.sh [menit=30]
# Tanpa CONFIRM hanya menampilkan job macet (tidak mengubah apa pun).
set -euo pipefail

DB_PATH="${EABSENSI_DB:-/var/lib/e-absensi/e-absensi.sqlite}"
MINUTES="${1:-30}"
case "$MINUTES" in (*[!0-9]*|'') echo "ambang menit harus angka" >&2; exit 2;; esac
[ -f "$DB_PATH" ] || { echo "database tidak ditemukan: $DB_PATH" >&2; exit 1; }

# locked_at backend adalah string WIB; ambang dihitung di WIB juga
# agar zona waktu server tidak menggeser keputusan.
THRESHOLD="$(TZ=Asia/Jakarta date -d "-${MINUTES} minutes" '+%Y-%m-%d %H:%M:%S')"
echo "[jobs] job running terkunci sebelum $THRESHOLD WIB:"
sqlite3 -readonly -header -column "$DB_PATH" \
    "SELECT id, type, attempts, locked_at FROM jobs
     WHERE status='running' AND locked_at < '$THRESHOLD';"

if [ "${CONFIRM:-}" != "1" ]; then
    echo "[jobs] mode lihat saja. Jalankan ulang dengan CONFIRM=1 untuk mengembalikan ke pending."
    exit 0
fi
sqlite3 "$DB_PATH" \
    "UPDATE jobs SET status='pending', locked_at=NULL,
            updated_at=strftime('%Y-%m-%d %H:%M:%S','now','+7 hours')
     WHERE status='running' AND locked_at < '$THRESHOLD';
     SELECT changes() || ' job dikembalikan ke pending';"
echo "[jobs] selesai; tick scheduler berikutnya akan memprosesnya."
