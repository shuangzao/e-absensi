# Audit v0.2.8 — Android + Backend (2027-01-01)

Perintah Dadan: audit APK (memory leak, performa, state management,
lain-lain) dan backend sama menyeluruhnya sebelum rilis; perbaiki
temuan nyata, jangan rilis bila temuan serius belum beres.
Metode: baca kode statis (106 file Kotlin, 108 file Rust), Sentry
absensi-android, kontrak dashboard, cargo test, CI Android
(lint + unit test + assembleRelease). Heap dump/Profiler nyata di
Infinix SMART 9 belum bisa diukur dari sini — batas jujur.

Sentry sebelum perubahan: hanya 4 issue lama dikenal
(ABSENSI-ANDROID-5 widget ANR, -4 fragment lifecycle, -3 FCM
SERVICE_NOT_AVAILABLE, -1 fragment not attached), tidak ada baru.

## Android — diperbaiki di v0.2.8

1. **OOM foto profil (tinggi)**: `EditProfileSheet` decode foto
   galeri full-size tanpa sampling (50MP ≈ 200MB bitmap, HP
   32-bit). Sekarang bounds + `inSampleSize` ke ≤1024px, bitmap
   asli di-recycle sesudah scale.
2. **Token sesi plaintext (sedang)**: `SessionStore` menyimpan
   token apa adanya di DataStore. Sekarang AES-256-GCM kunci
   Android Keystore (pola sama CacheStore), migrasi lunak:
   nilai lama tanpa prefix `enc1:` tetap terbaca, terenkripsi
   pada save berikut; dekripsi gagal = login ulang jujur.
3. **Pesan chat tak terbatas (sedang)**: `ChatSession` singleton
   menumpuk semua pesan sesi tanpa batas + salin map/list tiap
   pesan. Dibatasi 300 pesan terakhir per percakapan.
4. **XMPP soket half-open (sedang)**: tanpa `pingInterval`,
   jaringan putus diam-diam membuat status CONNECTED palsu dan
   pesan hilang senyap. Ping 30 detik + connect timeout 15 detik;
   gagal = status FAILED jujur.
5. **I/O antrean offline di main thread (sedang-rendah)**:
   `pendingCount()`/`rejectedCount()` membaca+parse file JSON
   (payload bisa berisi selfie base64) tiap refresh. Sekarang
   cache memori write-through, file dibaca sekali.
6. **Loop jam 1 detik di background (rendah)**: clock Home
   jalan selama view ada walau aplikasi di background. Sekarang
   `repeatOnLifecycle(STARTED)`.

## Android — terverifikasi sehat (tidak diubah)

- Semua `_binding` di-null-kan di `onDestroyView`; shimmer/pulse
  infinite dibatalkan; MapView onResume/onPause/onDetach benar.
- State: StateFlow + `repeatOnLifecycle(STARTED)` dominan,
  savedInstanceState di sheet/form, granular state, offline
  queue idempoten (client_event_id UUID, duplikat dari server
  dihapus, ditolak ditandai + alasan, tidak hilang senyap).
- Manifest: cleartext mati, network security config,
  allowBackup=false, data extraction rules. Cache API
  terenkripsi Keystore + terikat user/role + TTL, nominal gaji
  tidak masuk cache. Lokasi: listener selalu dilepas
  (removeUpdates + timeout), tanpa wake lock, tanpa polling.
- R8 minify + shrink resources aktif, APK universal
  armeabi-v7a+arm64-v8a, animasi transform/alpha saja +
  reduced motion dihormati, widget ANR sudah goAsync+executor.
- Bitmap selfie/wajah/konfirmasi sudah bounds+sampling+JPEG.

## Android — dicatat (bukan penghambat rilis)

- Daftar banyak memakai addView manual (235 titik) vs
  RecyclerView (3 layar); data ter-paginasi/terbatas 100 dari
  server sehingga aman, migrasi RecyclerView bertahap.
- Cache memori CacheStore melewati cek TTL/scope saat hit
  (aman: clear saat login/logout, kunci ≤15 + hr_/holidays_).
- Heap/Profiler + frame timing nyata menunggu HP Dadan.

## Backend — diperbaiki di v0.2.8

1. **Slot antrean push bocor saat panic (sedang)**:
   counter `PENDING` diturunkan manual sesudah `process()`;
   panic = slot hilang permanen, antrean terasa penuh sampai
   restart. Sekarang guard `Drop`.
2. **RwLock poison (rendah)**: cache tarif lembur `unwrap()`
   pada lock; sekarang `unwrap_or_else(into_inner)`.

## Backend — terverifikasi sehat (tidak diubah)

- Production: RSS 43MB sesudah 28 menit, DB 696KB, WAL kecil,
  journal warning 24 jam kosong, health ok (Redis ping ok,
  queue 0). Tidak ada tanda leak/pertumbuhan.
- ORM/query builder bawaan Laravel-Rust saja, tanpa raw SQL di
  jalur aplikasi (DDL raw hanya indeks unik parsial di migrasi,
  terjustifikasi). Indeks menyeluruh: attendances
  user/date/approval, leave/overtime/notifications user+status,
  tokens, push_tokens, workflow, audit actor.
- Pagination ter-clamp (per_page ≤200), list ter-limit 100,
  name_map batch (tanpa N+1 di jalur panas), transaksi di
  approval/lembur/security, idempotensi sync event unik
  (user_id+client_event_id).
- Keamanan: throttle persisten login/register/Google/PIN
  wajah/PIN slip gaji, CSP+HSTS+referrer+permissions policy,
  CORS terbatas origin, trust proxy loopback saja, trusted
  hosts eksplisit, upload magic-byte + batas 2MB avatar/5MB
  lampiran + sanitasi nama, nginx body 25MB, gzip_static +
  cache immutable aset, no-store data sensitif, log tanpa
  secret (push log hanya user_id/status), token hash +
  cleanup kedaluwarsa, cache Redis failover fail-open TTL
  10 menit hanya data bersama non-sensitif.
- Antrean push terbatas + semaphore + timeout keras FCM/OAuth;
  SQLite WAL + busy_timeout; migrasi idempoten ter-guard.

## Backend — dicatat (bukan penghambat rilis)

- Retensi audit_logs/jobs jangka panjang belum ada kebijakan
  prune terjadwal (volume saat ini kecil).
- PPh 21/BPJS/THR, API integrasi keluar, MFA: catat saja
  sesuai perintah, tidak ikut rilis.
