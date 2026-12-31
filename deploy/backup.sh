#!/usr/bin/env bash
# Backup E-Absensi: SQLite konsisten (.backup + integrity_check),
# unggahan, selfie, konfigurasi, dump ejabberd, checksum SHA256.
# Retensi BACKUP_KEEP_DAYS. Restore: deploy/restore.sh.
set -euo pipefail

BACKUP_DIR="${BACKUP_DIR:-/var/backups/e-absensi}"
BACKUP_KEEP_DAYS="${BACKUP_KEEP_DAYS:-14}"
DB_PATH="${EABSENSI_DB:-/var/lib/e-absensi/e-absensi.sqlite}"
DATA_DIR="${DATA_DIR:-/var/lib/e-absensi}"
ETC_DIR="${ETC_DIR:-/etc/e-absensi}"
mkdir -p "$BACKUP_DIR"
exec 9>"$BACKUP_DIR/.backup.lock"
flock -n 9 || { echo "[backup] backup lain sedang berjalan, lewati."; exit 0; }

STAMP="$(date +%Y%m%d-%H%M%S)"
DEST="$BACKUP_DIR/$STAMP"
# Tabrakan detik yang sama (jalan manual + timer): beri akhiran.
[ -e "$DEST" ] && DEST="$DEST-$$"
mkdir -p "$DEST"
chmod 700 "$DEST"

if [ -f "$DB_PATH" ]; then
    sqlite3 "$DB_PATH" ".backup '$DEST/e-absensi.sqlite'"
    # Backup yang korup tidak berguna; verifikasi sebelum dinyatakan jadi.
    result="$(sqlite3 -readonly "$DEST/e-absensi.sqlite" 'PRAGMA integrity_check;')"
    [ "$result" = "ok" ] || { echo "[backup] GAGAL integrity_check: $result" >&2; exit 1; }
    echo "[backup] SQLite OK: $DEST/e-absensi.sqlite"
else
    echo "[backup] PERINGATAN: database tidak ditemukan: $DB_PATH" >&2
fi

for dir in uploads selfies; do
    if [ -d "$DATA_DIR/$dir" ]; then
        tar -czf "$DEST/$dir.tar.gz" -C "$DATA_DIR" "$dir"
    fi
done

# Konfigurasi (berisi rahasia) tanpa mencetak isinya ke log.
if [ -d "$ETC_DIR" ]; then
    tar -czf "$DEST/config.tar.gz" -C "$(dirname "$ETC_DIR")" "$(basename "$ETC_DIR")"
    chmod 600 "$DEST/config.tar.gz"
fi
# Konfigurasi ejabberd + nginx terpasang, untuk restore mesin baru.
server_files=()
for f in /etc/ejabberd/ejabberd.yml /etc/nginx/sites-available/e-absensi.conf; do
    [ -f "$f" ] && server_files+=("$f")
done
if [ "${#server_files[@]}" -gt 0 ]; then
    tar -czf "$DEST/server-config.tar.gz" "${server_files[@]}" 2>/dev/null || true
fi

if command -v ejabberdctl >/dev/null && ejabberdctl status >/dev/null 2>&1; then
    ejabberdctl backup "$DEST/ejabberd.backup" \
        && echo "[backup] ejabberd: $DEST/ejabberd.backup" \
        || echo "[backup] PERINGATAN: dump ejabberd gagal." >&2
fi

(cd "$DEST" && find . -maxdepth 1 -type f ! -name SHA256SUMS -print0 \
    | sort -z | xargs -0 sha256sum > SHA256SUMS)
chmod 600 "$DEST/SHA256SUMS" 2>/dev/null || true

# Retensi: hapus folder backup lebih tua dari BACKUP_KEEP_DAYS.
find "$BACKUP_DIR" -mindepth 1 -maxdepth 1 -type d -name '20*' \
    -mtime "+$BACKUP_KEEP_DAYS" -exec rm -rf {} +
echo "[backup] selesai: $DEST (retensi $BACKUP_KEEP_DAYS hari)"
