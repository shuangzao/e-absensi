# Kontrak API E-ABSENSI (yang dipakai aplikasi Android)

Base: `http://109.123.235.168:8082/` (port publik khusus, root path —
bukan subpath) · Auth: `Authorization: Bearer <token>` ·
Panel admin: `http://109.123.235.168:8082/admin`

Catatan port: 30044 tertutup panel VPSMurah per 2026-12-30 (timeout dari
luar walau listener siap); nginx di VPS sudah listen 30044 -> 8082,
jadi `http://109.123.235.168:30044/` hidup begitu panel menambahkan
forward TCP 30044 -> 30044. Subpath lama
`http://109.123.235.168:30043/absensi/...` membalas 308 ke port 8082.

| Method | Endpoint | Body / catatan |
| --- | --- | --- |
| GET | `api/health` | `{status, service, runtime, version}` |
| POST | `api/auth/register` | `{name, email, username, password, device_id}` → `{token, user}`; `device_id` langsung diikat ke akun |
| POST | `api/auth/login` | `{email, username, password, device_id}` → `{token, user}`; perangkat asing ditandai (`user.device_flagged`) |
| POST | `api/auth/google` | `{id_token, device_id}` → `{token, user}`; 503 selama `GOOGLE_WEB_CLIENT_ID` di server kosong |
| GET | `api/me` | `{user, office, shift, face_enrolled}`; `user` memuat `device_bound`, `device_flagged`, `face_enrolled` |
| GET | `api/dashboard` | `{user, today, shift, office, summary, unread_notifications, face_enrolled, on_break, break_status}` |
| GET | `api/offices` | `{offices: [{id, name, address, lat, lng, radius}]}` |
| GET | `api/shifts` | `{shifts: [{id, name, start_time, end_time, late_tolerance_minutes, break_start_time, break_end_time, break_duration_minutes}]}` |
| POST | `api/face/enroll` | `{template, face_template, detail:{landmarks, template_version, source}, selfie_base64, device_id, timestamp}` daftar/perbarui wajah → `{enrolled, dimension, mode, threshold}`; foto tidak disimpan, hanya template + hash selfie |
| GET | `api/face/status` | `{enrolled: bool, enrolled_at, dimension, mode, threshold}` |
| POST | `api/attendance/check-in` | `{lat, lng, accuracy, is_mock, timestamp, selfie_base64, face_template, template, device_id, note}` — selfie + template wajah + device wajib |
| POST | `api/attendance/check-out` | sama seperti check-in; ditolak bila masih istirahat |
| POST | `api/attendance/break-start` | `{timestamp, device_id}` mulai istirahat |
| POST | `api/attendance/break-end` | `{timestamp, device_id}` selesai istirahat → `{break_minutes, attendance}` |
| GET | `api/attendance/history?month=YYYY-MM` | `{history: [{id, date, check_in, check_out, break_start, break_end, break_minutes, on_break, break_status, status, late_minutes, work_minutes, face_verified, face_score}]}` |
| POST | `api/leave` | `{type, start_date, end_date, reason}` |
| GET | `api/leave` | `{leaves: [{id, type, start_date, end_date, reason, status, reviewed_by, reviewed_at, review_note}]}` |
| POST | `api/overtime` | `{date, start_time, end_time, reason}` |
| GET | `api/overtime` | `{overtimes: [{id, date, start_time, end_time, hours, reason, status, amount, reviewed_by, reviewed_at, review_note}]}` |
| GET | `api/payroll?month=YYYY-MM` | `{payroll: {period, basic_salary, allowance, overtime_pay, deduction, total, status, pay_date}}` |
| GET | `api/reports/monthly?month=YYYY-MM` | `{month, present, late, leave, overtime_hours, total_work_hours, total_break_minutes, break_days, avg_break_minutes, days}` |
| GET | `api/notifications` | `{notifications: [{id, title, body, created_at, read}]}` |
| POST | `api/notifications/read` | `{}` tandai semua dibaca |

Parser Android (`data/model/JsonParse.kt`) toleran terhadap alias kunci yang
wajar (mis. `checked_in_at`, pembungkus `data`, paginasi `data.data`), tetapi
bentuk di atas adalah kontrak utamanya. Pesan error dibaca dari field
`message` (atau `errors` validasi) dan ditampilkan apa adanya ke pengguna.
Error absensi juga membawa `code`/`reason` stabil (di bawah).

Dashboard `today` juga memuat `break_start`, `break_end`,
`break_minutes` (berjalan selama istirahat), `on_break`, dan
`break_status` (`belum_istirahat` | `sedang_istirahat` |
`selesai_istirahat`) untuk kartu istirahat + timer. `shift` memuat
jendela istirahat baku (`break_start_time`, `break_end_time`,
`break_duration_minutes`) yang diatur admin per shift.

## Anti titip absen (diputuskan server, timestamp server WIB)

Check-in/check-out ditolak 422 dengan `code` berikut bila gagal:

| Code | Arti |
| --- | --- |
| `face_not_enrolled` | Wajah belum terdaftar; daftar dulu via `api/face/enroll` |
| `face_template_required` | Template wajah tidak terkirim |
| `face_template_invalid` | Template rusak / wajah tidak terbaca jelas |
| `face_mismatch` | Skor kemiripan di bawah ambang (`score`, `threshold` ikut dikirim) |
| `device_required` | `device_id` tidak terkirim |
| `device_mismatch` | Perangkat bukan perangkat terikat akun (akun ditandai; admin bisa reset) |
| `selfie_required` | Selfie tidak terkirim |
| `mock_location` | Mock GPS terdeteksi |
| `poor_accuracy` | Akurasi GPS > 100 m |
| `stale_location` | Timestamp lokasi basi / masa depan |
| `outside_geofence` | Di luar radius kantor (`distance_m`, `radius_m` ikut dikirim) |

Istirahat ditolak 409 dengan `code`: `not_checked_in`,
`already_on_break`, `break_already_taken` (satu kali per hari),
`not_on_break`, `already_checked_out`, dan check-out saat masih
istirahat: `still_on_break`. Jam kerja bersih (`work_minutes`) =
total di kantor dikurangi `break_minutes`.

Template wajah: vektor datar `[x1,y1,x2,y2,...]` titik landmark +
kontur ML Kit ternormalisasi terhadap kotak wajah (0..1, -1 = titik
tidak terdeteksi), urutan tetap. Server membandingkan template absen
dengan template terdaftar (kemiripan `1 - RMSE` atas titik yang
sama-sama terdeteksi, ambang bawaan 0,90) dan menolak bila tidak
cocok. Template embedding bebas juga diterima (cosine similarity,
ambang bawaan 0,60). `device_id` adalah SHA-256 ANDROID_ID (stabil
per perangkat, anti nitip); satu akun terikat satu perangkat.

Anti fake GPS: klien mengirim `is_mock` (mock location terdeteksi) dan
`accuracy` (meter). Backend yang memutuskan menolak/menandai; klien hanya
memperingatkan pengguna dan meneruskan flag.

## API admin (Bearer akun role `admin`)

Panel web `/admin` (Inertia React) memakai aksi yang sama; endpoint
JSON ini untuk klien lain. Bukan admin → 403 `admin_only`.

| Method | Endpoint | Catatan |
| --- | --- | --- |
| GET | `api/admin/dashboard` | `{stats}` ringkasan hari ini |
| GET | `api/admin/employees` | `{employees}` + status perangkat/wajah |
| POST | `api/admin/employees/{id}` | `{name, position, role, office_id, shift_id, base_salary}` |
| POST | `api/admin/employees/{id}/reset-device` | Lepas ikatan perangkat |
| POST | `api/admin/employees/{id}/reset-face` | Hapus wajah terdaftar |
| GET | `api/admin/attendance?date=YYYY-MM-DD` | Absensi semua karyawan per tanggal |
| GET | `api/admin/approvals` | `{leaves, overtimes}` pending di atas |
| POST | `api/admin/leave/{id}/approve` | `{note?}` → status `disetujui` + notifikasi karyawan |
| POST | `api/admin/leave/{id}/reject` | `{note?}` → status `ditolak` |
| POST | `api/admin/overtime/{id}/approve` | sama untuk lembur |
| POST | `api/admin/overtime/{id}/reject` | sama untuk lembur |
| POST | `api/admin/offices` | `{name, address, latitude, longitude, radius_m}` |
| POST | `api/admin/offices/{id}` | Perbarui kantor/geofence |
| POST | `api/admin/shifts` | `{name, start_time, end_time, late_tolerance_minutes, break_start_time, break_end_time, break_duration_minutes}` |
| POST | `api/admin/shifts/{id}` | Perbarui shift + jam istirahat |
| GET | `api/admin/reports/monthly?month=YYYY-MM` | `{month, rows}` per karyawan incl. istirahat |

Approval hanya bisa sekali: pengajuan yang sudah diputuskan membalas
409 `already_reviewed`.

## Login Google

Butuh OAuth client **Web** (env server `GOOGLE_WEB_CLIENT_ID` =
audience ID token, secret CI Android nilai sama) dan OAuth client
**Android** di Google Cloud Console:

- Package: `app.nezha.absensi.mobile`
- SHA-1 rilis: `AF:4A:B8:48:71:15:B3:54:18:A5:42:0F:CF:58:36:DA:B2:C2:81:23`
