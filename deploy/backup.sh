#!/usr/bin/env bash
# Backup E-Absensi: SQLite (konsisten via .backup), unggahan, selfie,
# konfigurasi, dan dump ejabberd bila tersedia. Retensi BACKUP_KEEP_DAYS.
set -euo pipefail

BACKUP_DIR="${BACKUP_DIR:-/var/backups/e-absensi}"
BACKUP_KEEP_DAYS="${BACKUP_KEEP_DAYS:-14}"
DB_PATH="${EABSENSI_DB:-/var/lib/e-absensi/e-absensi.sqlite}"
DATA_DIR="${DATA_DIR:-/var/lib/e-absensi}"
ETC_DIR="${ETC_DIR:-/etc/e-absensi}"
STAMP="$(date +%Y%m%d-%H%M%S)"
DEST="$BACKUP_DIR/$STAMP"

mkdir -p "$DEST"
exec 9>"$BACKUP_DIR/.backup.lock"
flock -n 9 || { echo "[backup] backup lain sedang berjalan, lewati."; exit 0; }

if [ -f "$DB_PATH" ]; then
    sqlite3 "$DB_PATH" ".backup '$DEST/e-absensi.sqlite'"
    echo "[backup] SQLite: $DEST/e-absensi.sqlite"
else
    echo "[backup] PERINGATAN: database tidak ditemukan: $DB_PATH" >&2
fi

for dir in uploads selfies; do
    if [ -d "$DATA_DIR/$dir" ]; then
        tar -czf "$DEST/$dir.tar.gz" -C "$DATA_DIR" "$dir"
    fi
done

# Konfigurasi tanpa mencetak isinya ke log.
tar -czf "$DEST/config.tar.gz" -C "$(dirname "$ETC_DIR")" "$(basename "$ETC_DIR")" 2>/dev/null || true
chmod 600 "$DEST/config.tar.gz" 2>/dev/null || true

if command -v ejabberdctl >/dev/null && ejabberdctl status >/dev/null 2>&1; then
    ejabberdctl backup "$DEST/ejabberd.backup" \
        && echo "[backup] ejabberd: $DEST/ejabberd.backup" \
        || echo "[backup] PERINGATAN: dump ejabberd gagal." >&2
fi

# Retensi: hapus folder backup lebih tua dari BACKUP_KEEP_DAYS.
find "$BACKUP_DIR" -mindepth 1 -maxdepth 1 -type d -name '20*' \
    -mtime "+$BACKUP_KEEP_DAYS" -exec rm -rf {} +
echo "[backup] selesai: $DEST (retensi $BACKUP_KEEP_DAYS hari)"
