#!/bin/sh
# Migrasi+seed admin berjalan otomatis saat boot backend.
set -eu
mkdir -p /opt/e-absensi/data/uploads /opt/e-absensi/data/selfies
exec /opt/e-absensi/e-absensi-backend
