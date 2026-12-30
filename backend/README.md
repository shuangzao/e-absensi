# E-Absensi Backend (Laravel-Rust)

Backend absensi karyawan: API mobile JSON + panel admin Inertia React
dalam satu binary Laravel-Rust (bukan Laravel PHP, bukan Rust murni).
SQLite, selfie di disk, template wajah (landmark/embedding) tanpa
menyimpan foto pendaftaran.

## Port publik khusus

- **Publik: `http://109.123.235.168:8082/`** — binary bind langsung
  `0.0.0.0:8082` (systemd `e-absensi`, `WorkingDirectory=/opt/e-absensi`).
  API di `/api/...`, panel admin di `/admin`, health `/api/health`.
- Port 8082 terverifikasi ter-forward panel VPSMurah ke VPS ini
  (2026-12-30, token probe). Port **30044 tertutup panel** (timeout dari
  luar walau ada listener); nginx di VPS sudah listen 30044 -> 8082,
  jadi begitu panel menambahkan forward TCP 30044 -> 30044, alamat
  `http://109.123.235.168:30044/` langsung hidup tanpa perubahan kode.
- Subpath lama `http://109.123.235.168:30043/absensi/...` tidak lagi
  melayani API: nginx membalas 308 ke port 8082 (path sama tanpa
  `/absensi`).
- 8082 sebelumnya port internal AbsenKu (sudah dihentikan); bila
  AbsenKu dihidupkan lagi, salah satu harus pindah port. Site nginx
  `absenku-port` (8083 -> 8082) dinonaktifkan agar 8083 tidak ikut
  melayani e-absensi; backup-nya di
  `/etc/nginx/sites-available/absenku-port.bak-20261230` di VPS.

## Build & deploy

```bash
cd backend
npm install && npm run build     # panel admin -> public/build
cargo build --release            # binary target/release/e-absensi-backend
```

Deploy ke VPS: salin binary + `public/build/` + `resources/views/` ke
`/opt/e-absensi/` (binary di root, `public/build/...`,
`resources/views/app.html`), `.env` dari `.env.example`, lalu
`systemctl restart e-absensi`. Skema SQLite dimigrasi idempoten saat
boot (`src/services/db.rs`, cermin `database/migrations/`).

## Panel admin

`/admin` — Inertia React sungguhan (middleware `HandleInertiaRequests`
laravel-rust, halaman `resources/js/pages/Admin/*.jsx`): login,
dashboard, karyawan (ubah kantor/shift/gaji, reset perangkat, reset
wajah), absensi per tanggal, approval izin/lembur, kantor (geofence),
shift + jam istirahat, laporan bulanan.

Akun admin dari env `ADMIN_USERNAME`/`ADMIN_PASSWORD` (dibuat/di-upsert
saat boot; ganti password di env + restart = rotasi). Sesi web cookie
HttpOnly berisi token acak; yang disimpan di DB hanya hash-nya.

API admin JSON yang sama untuk klien lain: `/api/admin/*` dengan
Bearer token akun role `admin` (lihat `docs/API.md`).

## Anti titip absen

Check-in/check-out wajib berlapis, semua diputuskan server dengan
timestamp server (WIB):

1. Geofence kantor + tolak mock GPS + akurasi > 100 m + lokasi basi.
2. `device_id` wajib dan harus sama dengan perangkat terikat akun
   (ikat saat register/login/daftar wajah/check-in pertama; perangkat
   asing ditolak `device_mismatch` dan akun ditandai; admin bisa reset).
3. Wajah terdaftar (`POST /api/face/enroll`) dan template absen cocok
   di atas ambang (`face_not_enrolled` / `face_mismatch`).
4. Selfie wajib (`selfie_required`), disimpan dengan hash SHA-256.

Jam istirahat: `POST /api/attendance/break-start|break-end`, satu kali
per hari, hanya setelah check-in dan sebelum check-out; durasi masuk
dashboard, riwayat, dan laporan bulanan; jam kerja bersih dikurangi
istirahat. Jendela istirahat baku diatur per shift di panel admin.

## Login Google

`POST /api/auth/google {id_token, device_id}` memverifikasi ID token ke
Google dan mencocokkan audience dengan env `GOOGLE_WEB_CLIENT_ID`
(OAuth client tipe **Web** di Google Cloud Console). Selama env kosong
endpoint membalas 503 — tidak ada mock.

Untuk Credential Manager Android, Google Console juga butuh OAuth
client tipe **Android**:

- Package: `app.nezha.absensi.mobile`
- SHA-1 sertifikat rilis:
  `84:48:0C:AA:07:56:B3:4B:9A:43:F5:2D:D6:E1:37:00:14:D6:BC:59`
- SHA-256:
  `74:C1:80:BF:7A:FC:0B:C8:52:87:5C:FF:A9:1B:9B:8C:CE:5E:41:F3:A2:F6:59:F5:95:57:3D:3A:6E:FE:37:2E`

Setelah client Web dibuat, isi `GOOGLE_WEB_CLIENT_ID` di
`/opt/e-absensi/.env` (dan secret CI Android dengan nilai sama), lalu
restart service. Tidak perlu perubahan kode.
