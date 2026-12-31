#!/usr/bin/env bash
# Restore backup E-Absensi dari folder hasil deploy/backup.sh.
# Pemakaian (root, di server tujuan):
#   CONFIRM=1 bash deploy/restore.sh /var/backups/e-absensi/20261231-023000
# Tanpa CONFIRM=1 hanya memeriksa isi backup (checksum + integrity).
# Layanan backend/ejabberd dihentikan selama restore lalu dinyalakan
# lagi; backup keadaan sekarang dibuat dulu ke folder -pre-restore-*.
set -euo pipefail

SRC="${1:?folder backup wajib diisi, mis. /var/backups/e-absensi/20261231-023000}"
DB_PATH="${EABSENSI_DB:-/var/lib/e-absensi/e-absensi.sqlite}"
DATA_DIR="${DATA_DIR:-/var/lib/e-absensi}"
ETC_DIR="${ETC_DIR:-/etc/e-absensi}"
[ -d "$SRC" ] || { echo "[restore] folder tidak ditemukan: $SRC" >&2; exit 1; }

echo "[restore] memeriksa $SRC ..."
if [ -f "$SRC/SHA256SUMS" ]; then
    (cd "$SRC" && sha256sum -c SHA256SUMS)
else
    echo "[restore] PERINGATAN: SHA256SUMS tidak ada, checksum dilewati." >&2
fi
if [ -f "$SRC/e-absensi.sqlite" ]; then
    result="$(sqlite3 -readonly "$SRC/e-absensi.sqlite" 'PRAGMA integrity_check;')"
    [ "$result" = "ok" ] || { echo "[restore] GAGAL integrity_check: $result" >&2; exit 1; }
    echo "[restore] SQLite backup sehat."
fi
ls -la "$SRC"

if [ "${CONFIRM:-}" != "1" ]; then
    echo "[restore] mode periksa saja. Jalankan ulang dengan CONFIRM=1 untuk restore sungguhan."
    exit 0
fi
[ "$(id -u)" -eq 0 ] || { echo "[restore] jalankan sebagai root." >&2; exit 1; }

# Jaring pengaman: keadaan sekarang disimpan sebelum ditimpa.
SAFETY="$(dirname "$SRC")/pre-restore-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$SAFETY"; chmod 700 "$SAFETY"
[ -f "$DB_PATH" ] && sqlite3 "$DB_PATH" ".backup '$SAFETY/e-absensi.sqlite'" || true
echo "[restore] keadaan sekarang diamankan di $SAFETY"

systemctl stop e-absensi 2>/dev/null || true

if [ -f "$SRC/e-absensi.sqlite" ]; then
    install -d -o eabsensi -g eabsensi -m 0750 "$(dirname "$DB_PATH")"
    # WAL/journal lama harus pergi agar tidak menimpa database hasil restore.
    rm -f "$DB_PATH-wal" "$DB_PATH-shm" "$DB_PATH-journal"
    install -o eabsensi -g eabsensi -m 0640 "$SRC/e-absensi.sqlite" "$DB_PATH"
    echo "[restore] database dipulihkan."
fi
for dir in uploads selfies; do
    if [ -f "$SRC/$dir.tar.gz" ]; then
        tar -xzf "$SRC/$dir.tar.gz" -C "$DATA_DIR"
        chown -R eabsensi:eabsensi "$DATA_DIR/$dir"
        echo "[restore] $dir dipulihkan."
    fi
done
if [ -f "$SRC/config.tar.gz" ]; then
    tar -xzf "$SRC/config.tar.gz" -C "$(dirname "$ETC_DIR")"
    chown -R root:eabsensi "$ETC_DIR" 2>/dev/null || true
    chmod 640 "$ETC_DIR/e-absensi.env" 2>/dev/null || true
    echo "[restore] konfigurasi $ETC_DIR dipulihkan (periksa DOMAIN/secret mesin ini)."
fi
if [ -f "$SRC/ejabberd.backup" ] && command -v ejabberdctl >/dev/null; then
    systemctl stop ejabberd 2>/dev/null || true
    ejabberdctl restore "$SRC/ejabberd.backup" \
        && echo "[restore] ejabberd dipulihkan." \
        || echo "[restore] PERINGATAN: restore ejabberd gagal; periksa log ejabberd." >&2
    systemctl start ejabberd 2>/dev/null || true
fi

systemctl start e-absensi 2>/dev/null || true
sleep 2
bash "$(dirname "$0")/healthcheck.sh" || \
    echo "[restore] PERINGATAN: healthcheck belum hijau; periksa journalctl -u e-absensi." >&2
echo "[restore] selesai dari $SRC (jaring pengaman: $SAFETY)"
