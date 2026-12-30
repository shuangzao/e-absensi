# E-ABSENSI

Aplikasi absensi karyawan Android: absen masuk/pulang dengan GPS + selfie,
geofence kantor, riwayat, pengajuan izin/cuti dan lembur, laporan bulanan,
payroll, dan notifikasi.

## Stack

- **Android**: XML + Kotlin (dominan XML), Threads light plain
  (putih-hitam-abu, hairline, tipografi bold), full animation, sheet modal,
  toast custom, shared element transition, skeleton loading, caching.
  Hilt, ViewModel + StateFlow, Retrofit/OkHttp, DataStore.
  Package `app.nezha.absensi.mobile`, APK universal armeabi-v7a + arm64-v8a,
  R8 minify + shrink resources.
- **Auth guard**: splash gate memvalidasi token ke backend; bottom nav dan
  semua layar sembunyi sebelum auth. Login email + Google (Credential
  Manager; web client ID lewat secret CI `GOOGLE_WEB_CLIENT_ID`).
- **Anti fake GPS (klien)**: deteksi mock location + akurasi, dikirim sebagai
  `is_mock`/`accuracy` agar backend bisa menolak/menandai.
- **Updater**: cek `update/version.json`, popup sheet, unduh dengan progres,
  pasang lewat installer, file APK dihapus setelah versi baru terpasang.
- **Sentry**: project `absensi-android` (org nezha-valkyrie-soft).

## Struktur

- `app/` — Android, kode dipecah terkecil per fitur
  (`ui/home`, `ui/history`, `ui/request`, `ui/report`, `ui/notification`,
  `ui/profile`, `ui/auth`, `ui/common` sheet+toast, `core/` animasi/lokasi/
  kamera/updater, `data/`, `di/`)
- `backend/` — backend (worker terpisah, jangan diubah dari sini)
- `update/version.json` — penanda versi untuk updater dalam aplikasi
- `docs/API.md` — kontrak endpoint yang dipakai aplikasi

## API

Base: `http://109.123.235.168:30043/absensi/`

`POST api/auth/register|login|google`, `GET api/me`, `GET api/dashboard`,
`GET api/offices`, `GET api/shifts`,
`POST api/attendance/check-in|check-out`, `GET api/attendance/history`,
`POST|GET api/leave`, `POST|GET api/overtime`, `GET api/payroll`,
`GET api/reports/monthly`, `GET api/notifications`,
`POST api/notifications/read`

## Rilis

Push ke `main` menjalankan `.github/workflows/android.yml`:
build + lint + release `e-absensi-v0.1.0.apk` (tag `v0.1.0`).
Keystore permanen dari secret CI (`KEYSTORE_BASE64`, `KEYSTORE_PASSWORD`,
`KEY_ALIAS`, `KEY_PASSWORD`); naikkan `versionCode`/`versionName` di
`app/build.gradle.kts` + `update/version.json` + nama APK di workflow
setiap rilis agar updater memunculkan popup.
