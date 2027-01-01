# Installer E-ABSENSI untuk Windows

Satu file `e-absensi-installer-windows-vX.Y.Z.exe` (NSIS). Jalankan
sebagai Administrator di Windows 10/11 atau Windows Server 2016+
64-bit. Isi domain publik untuk HTTPS satu port **443** (80 hanya
redirect/ACME), atau kosongkan untuk mode lokal HTTP `:8080`.

## Yang dipasang

- **Backend + dashboard** `e-absensi-backend.exe` (cross-compile dari
  source yang sama dengan versi Linux), database SQLite + migrasi
  otomatis saat boot, akun admin awal kata sandi acak di
  `admin-password.txt` (hapus dan ganti sesudah login pertama).
- **Caddy** sebagai reverse proxy: HTTPS otomatis Let's Encrypt,
  WSS `/xmpp-websocket`, `/upload`, sisanya ke backend
  `127.0.0.1:18082`. Port internal tidak dibuka ke publik.
- **Service Windows auto-start** via WinSW: `e-absensi-backend`,
  `e-absensi-caddy` (restart otomatis bila gagal, log di `logs\`).
- Secret (APP_KEY, JWT chat, scheduler) dibuat acak; `.env`,
  `xmpp-jwt.key`, dan XML service hanya bisa dibaca
  SYSTEM/Administrators (setara chmod 600).
- Firewall Windows: hanya 80/443 dibuka. Health check akhir ke
  `http://127.0.0.1:18082/api/health`.
- Uninstaller bersih dari Control Panel; data ditanyakan dulu
  sebelum dihapus.

Syarat HTTPS: DNS A domain mengarah ke server ini, port 80/443
terbuka dari internet, email untuk Let's Encrypt.

## Batasan jujur komponen

- **ejabberd (chat):** ProcessOne tidak lagi menerbitkan installer
  Windows resmi (terakhir sekitar 2020; rekomendasi resmi mereka
  Docker). Karena itu chat dipasang lewat **WSL2 Ubuntu**
  (`ejabberd-wsl.ps1`, paket apt resmi Ubuntu, konfigurasi sama
  dengan versi Linux). Syarat: `wsl --install -d Ubuntu` dulu.
  Tanpa itu aplikasi tetap jalan, hanya chat yang nonaktif.
  WSL2 tidak auto-start sebelum login — aktifkan systemd di
  `/etc/wsl.conf` dan/atau Scheduled Task saat boot (lihat pesan
  script). Lisensi ejabberd: **GPLv2**, komponen terpisah.
- **Redis:** tidak ada Redis resmi native Windows. Opsi installer
  memasang **Memurai Developer** via winget dari sumber resmi —
  lisensinya **dev/test saja**, restart wajib tiap 10 hari, bukan
  untuk produksi. Untuk produksi beli lisensi Memurai Enterprise
  atau arahkan `REDIS_URL` ke Redis lain. Tanpa Redis pun aplikasi
  jalan: cache failover ke memori.
- **APK mobile** harus dibangun menunjuk URL server ini
  (`API_BASE` di `app/build.gradle.kts`).
- **Firebase FCM / Google Sign-In** butuh kredensial client sendiri
  di `.env`; tanpa itu fitur tersebut nonaktif, sisanya jalan.
- Installer **belum ditandatangani** (code signing): Windows
  SmartScreen akan menampilkan peringatan "unknown publisher".

## Lisensi komponen yang dibundle

- Caddy — Apache License 2.0 (`licenses\Caddy-LICENSE.txt`),
  binary resmi dari rilis GitHub caddyserver/caddy.
- WinSW — MIT (`licenses\WinSW-LICENSE.txt`), binary resmi dari
  rilis GitHub winsw/winsw.
- SQLite — public domain. Memurai/ejabberd tidak dibundle;
  diunduh dari sumber resmi saat instalasi bila opsi dipilih.

## Operasional

- Log: folder `logs\` di direktori instalasi.
- Backup berkala: folder `data\` (database, upload, selfie),
  `.env`, dan `caddy-data\` (sertifikat).
- Upgrade: jalankan installer versi baru; `.env` dan data tidak
  ditimpa.
- Build installer dari source: `installer/windows/build-windows.sh`
  (butuh Rust target `x86_64-pc-windows-gnu`, mingw-w64, NSIS).
