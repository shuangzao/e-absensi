# E-Absensi Backend (Laravel-Rust)

Backend absensi karyawan: API mobile JSON + panel admin Inertia React
dalam satu binary Laravel-Rust (bukan Laravel PHP, bukan Rust murni).
SQLite, selfie di disk, template wajah (landmark/embedding) tanpa
menyimpan foto pendaftaran.

Arsitektur DDD + Clean Architecture: `src/domain` (payroll, kalender,
otorisasi approval, kebijakan jam kerja — murni + unit test),
`src/application` (approval, rekap, tukar shift, lembur),
`src/infrastructure` (settings, notifikasi), `src/http` (handler
kecil terpisah per konteks: handlers/{auth,attendance,face,requests,
reports,...}, admin/{pages,actions,api}, approvals, holidays,
settings, shift_swaps, sync, reports), models Laravel-Rust
`#[model]`, migrations di `database/migrations`, dan skema runtime
idempoten cerminannya di `src/services/db.rs`.

Fitur: jabatan + atasan langsung (role admin/atasan/karyawan, atasan
approve bawahan langsung saja, ganti wajah admin saja, admin juga
absen dan terhitung di dashboard/rekap), PIN wajah 6 digit saat
enroll pertama + ganti wajah pending approval admin, kalender hari
libur (deskripsi + surat keterangan tautan/unggahan), tukar shift
(rekan → atasan/admin → assignment per tanggal), absen luar jam
kerja wajib alasan yang tidak final sampai disetujui atasan/admin
dan menit luar jamnya menjadi lembur pending berbukti, lampiran
izin/lembur (PDF/DOCX/gambar maks 5 MB), profil karyawan (nomor
pegawai otomatis `EMP-YYYY-NNNN`, avatar, telepon, alamat, divisi),
tarif lembur gaji/173 jam pertama 1,5x berikutnya 2x (settings
admin + snapshot breakdown), rekap otomatis, dan sinkronisasi
offline idempoten maks 7 hari. Kontrak lengkap: `../docs/API.md`;
uji alur: `scripts/flow-test.py`.

## Kontrak profil, lampiran, dan approval absensi

- JSON pengguna selalu memuat `employee_number` (otomatis
  `EMP-YYYY-NNNN`, unik, pengguna lama diisi saat boot),
  `avatar_url` (null bila belum ada), `phone`, `address`,
  `division`.
- `PATCH /api/me` hanya menerima `name`, `phone`, `address`;
  field lain (role/position/supervisor_id/employee_number/
  division/gaji/dll) ditolak 422 `field_not_editable`.
  `POST /api/me/avatar {image_base64, mime}` JPEG/PNG/WebP maks
  2 MB; berkas dilayani publik di `GET /files/avatars/...`
  (lampiran di `/files/attachments/...`, surat libur di
  `/files/letters/...`; direktori `EABSENSI_UPLOAD_DIR`).
- `POST /api/leave` dan `POST /api/overtime` menerima lampiran
  opsional `{attachment_name, attachment_mime, attachment_base64}`
  (PDF/DOCX/JPG/PNG/WebP maks 5 MB, magic bytes dicek); balikan
  dan daftar memuat `attachment_name` + `attachment_url` +
  `attachment_mime` (null bila tanpa lampiran).
- JSON hari libur memuat `description`, `letter_name`,
  `letter_url`. Admin create/update bisa mengisi `letter_name` +
  `letter_url` (http/https) atau `letter_base64` + `letter_mime`;
  `letter_url` kosong menghapus surat, kunci tidak dikirim =
  pertahankan.
- Absen masuk terlalu awal (>60 menit sebelum shift), jauh
  sesudah jam pulang+grace 30 menit, hari libur/weekend, atau
  pulang lewat jam pulang+grace: wajib `outside_reason`,
  `approval_status='pending'` (absen normal `'approved'`), tampil
  di dashboard `today` + riwayat, dan masuk antrean
  `GET /api/approvals` kind `attendance` untuk atasan bawahan
  langsung/admin. Putuskan lewat
  `POST /api/approvals/attendance/{id}/approve|reject`
  (hasil `approved`/`rejected`). Pending/ditolak tidak dihitung
  rekap/payroll; disetujui dihitung. Lembur luar jam terkait
  belum boleh diputuskan sebelum absensinya final, dan ikut
  ditolak bila absensinya ditolak.
- Notifikasi selalu memuat `type` salah satu dari `attendance`,
  `leave`, `overtime`, `shift_swap`, `face`, `approval`,
  `system`.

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
dashboard, karyawan (ubah jabatan/role/atasan/kantor/shift/gaji,
reset perangkat, reset wajah+PIN), absensi per tanggal, approval
izin/lembur/tukar shift/ganti wajah (lembur luar jam dengan
alasan/bukti), kantor (geofence), shift + jam istirahat, laporan
rekap semua pengguna, hari libur, dan pengaturan tarif lembur.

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

Enroll wajah pertama wajib PIN 6 digit (hash); ganti wajah wajib PIN
benar dan menunggu approval admin dengan wajah lama tetap aktif.
Absen terlalu awal (>60 menit sebelum shift), jauh sesudah jam
pulang, hari libur/weekend, atau pulang lewat jam pulang+grace 30
menit wajib alasan dan tidak final (`approval_status='pending'`)
sampai atasan/admin menyetujui; menit luar jam menjadi lembur
pending `source=outside_hours` berbukti selfie + lokasi. Mode offline `POST /api/attendance/sync` idempoten per
`client_event_id`, recorded_at maks 7 hari, semua validasi tetap.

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

## Cache Redis (production)

Cache baca bersama memakai API bawaan Laravel-Rust
(`laravel::cache`, fitur Cargo `redis`; docs `cache.md` +
`redis.md` framework), bukan client buatan sendiri. Yang
di-cache hanya data bersama yang jarang berubah: daftar
kantor (`GET /api/offices`), daftar shift (`GET /api/shifts`),
daftar hari libur per bulan (`GET /api/holidays`,
`GET /api/admin/holidays?month=`), dan pengaturan tarif
lembur (`GET /api/admin/settings`) — TTL 10 menit, key
`eabsensi:v1:...` di atas `CACHE_PREFIX`. Data per-pengguna
(token, wajah, payroll pribadi) tidak pernah di-cache.
Admin mengubah kantor/shift/libur/settings (API maupun panel)
meng-invalidasi (`forget`) key terkait; libur yang berpindah
bulan meng-invalidasi bulan lama dan baru.

Env production (lihat `.env.example`):

```ini
CACHE_STORE=failover
REDIS_URL=redis://127.0.0.1:6379
REDIS_DB=0
REDIS_CACHE_DB=1
CACHE_PREFIX=eabsensi_cache_
```

- Tanpa `CACHE_STORE`, store bawaan `memory`: aplikasi tetap
  jalan tanpa Redis (dev/lokal).
- `failover` di sini didefinisikan ulang di
  `src/config/cache.rs` menjadi redis -> memory (bawaan
  framework database -> memory). Redis mati: operasi cache
  jatuh ke memory dan store yang gagal dilewati 10 detik;
  absensi tidak ikut jatuh. `CACHE_STORE=redis` juga didukung;
  handler cache tetap fail-open (hitung dari SQLite) bila
  store error, tetapi tanpa failover tiap request ter-cache
  menunggu timeout koneksi Redis selama Redis mati — karena
  itu production memakai `failover`. Catatan failover: nilai yang tertulis ke memory
  selama Redis mati bisa muncul lagi pada outage berikutnya
  sampai TTL habis (maks 10 menit untuk key di atas), dan
  `forget` selama outage tidak menghapus salinan lama di Redis
  — basi terburuk dibatasi TTL yang sama.
- Koneksi `cache` memakai database `REDIS_CACHE_DB` (1),
  terpisah dari `default`/`REDIS_DB` (0, lock), agar flush
  cache tidak menghapus data lain. Jangan menaruh database di
  `REDIS_URL` (mis. `/2`): `REDIS_DB`/`REDIS_CACHE_DB` akan
  diabaikan framework.
- Redis hanya bind localhost (`bind 127.0.0.1`,
  `protected-mode yes`), port 6379 jangan dibuka ke publik.
  Bila Redis tidak di localhost: wajib password
  (`REDIS_URL=redis://default:<password>@host:6379`, karakter
  `@ : / #` di-percent-encode) + jaringan privat/TLS
  (`rediss://`).
- `redis.conf` disarankan: `maxmemory 128mb`,
  `maxmemory-policy allkeys-lru`, `appendonly yes`,
  `appendfsync everysec`. Isi cache boleh hilang saat restart
  (diisi ulang dari SQLite); AOF menjaga data non-cache.
- Timeout: koneksi 1 detik (bawaan framework), respons
  2 detik (`src/config/redis.rs`).
- `GET /api/health` melaporkan `cache_store`, `cache_status`
  (`ok`/`degraded`), `redis_configured`,
  `redis_url_configured`, dan `redis_ping`
  (`ok`/`error`/`skipped`, ping koneksi `cache` timeout
  800 ms) tanpa membocorkan URL/kredensial. Health tetap
  HTTP 200 walau Redis mati.
