# Notifikasi Push Firebase (FCM) — E-ABSENSI

Kode Android + backend sudah siap. Push baru benar-benar hidup setelah
project Firebase dibuat dan secret di bawah terisi. Tanpa secret,
aplikasi tetap jalan normal dan notifikasi in-app tetap ada; push
saja yang mati (tidak crash, tidak pura-pura terkirim).

## 1. Buat project Firebase

1. Buka https://console.firebase.google.com
2. "Add project" → pilih project Google Cloud yang sudah ada
   **e-absensi-519315** (project yang sama dengan Google Auth),
   atau buat project baru bernama `E-ABSENSI`.
3. Google Analytics boleh dimatikan.

## 2. Daftarkan aplikasi Android

1. Di project Firebase: "Add app" → Android.
2. Package name: `app.nezha.absensi.mobile`
3. App nickname: `E-ABSENSI`
4. SHA-1 (opsional untuk FCM, isi sekalian):
   `AF:4A:B8:48:71:15:B3:54:18:A5:42:0F:CF:58:36:DA:B2:C2:81:23`
5. Unduh `google-services.json`, lalu ambil 4 nilai ini:
   - `api_key[0].current_key`        -> secret CI `FIREBASE_API_KEY`
   - `client[0].client_info.mobilesdk_app_id` -> secret CI `FIREBASE_APP_ID`
   - `project_info.project_id`       -> secret CI `FIREBASE_PROJECT_ID`
   - `project_info.project_number`   -> secret CI `FIREBASE_SENDER_ID`

Nilai-nilai itu TIDAK disimpan di repo; CI menanamkannya sebagai
BuildConfig. `google-services.json` sendiri tidak perlu dicommit.

## 3. Service account untuk backend

1. Firebase Console → Project settings → Service accounts →
   "Generate new private key" (JSON).
2. Simpan file JSON itu di VPS, mis. `/opt/e-absensi/firebase-service-account.json`,
   mode `600`, pemilik user service backend.
3. Di env backend (`/opt/e-absensi/.env`) tambahkan:

```env
FIREBASE_PROJECT_ID=<project_id>
FIREBASE_SERVICE_ACCOUNT_PATH=/opt/e-absensi/firebase-service-account.json
```

Alternatif: `FIREBASE_SERVICE_ACCOUNT_JSON=<isi JSON satu baris>`.
Restart service backend setelahnya.

JANGAN pernah menaruh private key service account di repo, chat,
atau APK. Yang boleh di APK hanya 4 nilai langkah 2.

## 4. Cara kerja

- Android: `AbsensiMessagingService` menerima data-message FCM,
  menampilkan notifikasi channel `absensi_push` dengan ikon per type;
  klik membuka halaman relevan (tukar shift / persetujuan /
  notifikasi). Token didaftarkan ke `POST /api/push-token` setiap
  masuk aplikasi dan saat token berganti; dilepas saat logout.
- Backend: setiap notifikasi in-app (`db::notify` /
  `notify_approvers`) juga dikirim sebagai push FCM HTTP v1 ke semua
  token milik penerima, async (request tidak menunggu FCM).
  Token yang ditolak FCM sebagai tidak terdaftar dihapus otomatis.

## 5. Verifikasi setelah secret terisi

1. Build ulang lewat CI (push ke main) agar APK membawa konfigurasi.
2. Install, login, izinkan notifikasi.
3. Dari akun lain buat pengajuan/tukar shift ke akun tersebut, atau
   setujui pengajuannya: push harus muncul walau aplikasi tertutup,
   dan kliknya membuka halaman yang benar.
