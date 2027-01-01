# Installer E-ABSENSI (Nezha Workforce)

Dua jalur resmi, satu port publik **443** (80 hanya redirect/ACME).
Port internal backend 18082, ejabberd 5280, Redis 6379 tidak dibuka
ke publik.

## A. Server Debian/Ubuntu (tanpa Docker)

Bundle berisi `e-absensi-backend`, `public/build/`, dan folder ini.

```bash
sudo DOMAIN=absensi.perusahaan.co.id EMAIL=it@perusahaan.co.id \
     ADMIN_USERNAME=admin ./installer/install.sh
```

Memasang nginx, Redis, ejabberd (paket distro; Erlang ikut otomatis,
client tidak memasang manual), sertifikat Let's Encrypt, systemd
auto-start, database SQLite + migrasi otomatis, akun admin awal
dengan kata sandi acak di `/opt/e-absensi/admin-password.txt`
(hapus dan ganti sesudah login pertama). Secret dibuat acak,
`.env` mode 600, menjalankan ulang tidak menimpa secret/data.

Syarat: DNS A domain mengarah ke server, port 80/443 terbuka,
Debian 12/13 atau Ubuntu 22.04/24.04, RAM disarankan >= 2 GB.

## B. Docker Compose

```bash
cp .env.example .env        # isi DOMAIN + semua secret acak sendiri
openssl rand -base64 32 > docker/xmpp-jwt.key
# samakan isi docker/xmpp-jwt.key dengan XMPP_JWT_SECRET di .env
mkdir -p certs              # fullchain.pem + privkey.pem domain Anda
docker compose up -d --build
```

Healthcheck backend dan Redis aktif. Backup volume `eabsensi-data`
(database, upload, selfie) dan `ejabberd-data` secara berkala,
misalnya `docker run --rm -v e-absensi_eabsensi-data:/data -v "$PWD:/backup" debian tar czf /backup/eabsensi-data.tgz /data`.

## Catatan penting

- APK mobile saat ini dibangun menunjuk domain Nezha
  (`API_BASE` di `app/build.gradle.kts`). Untuk server client,
  APK harus dibangun ulang menunjuk `https://DOMAIN` client.
- Firebase FCM dan Google Sign-In butuh kredensial client sendiri
  (env `FIREBASE_*`, `GOOGLE_WEB_CLIENT_ID`); tanpa itu fitur
  tersebut nonaktif, sisanya jalan.
- Lisensi komponen pihak ketiga: ejabberd **GPLv2** (didistribusikan
  sebagai paket/image terpisah, bukan digabung ke binary E-ABSENSI;
  kewajiban GPL berlaku pada ejabberd itu sendiri), Redis BSD-3,
  nginx BSD-2, SQLite public domain. Periksa kewajiban lisensi
  sebelum menjual bundle ke client.
