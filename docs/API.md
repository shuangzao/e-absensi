# Kontrak API E-ABSENSI (yang dipakai aplikasi Android)

Base: `http://109.123.235.168:30044/` · Auth: `Authorization: Bearer <token>`

| Method | Endpoint | Body / catatan |
| --- | --- | --- |
| POST | `api/auth/register` | `{name, email, username, password, device_id}` → `{token, user}` |
| POST | `api/auth/login` | `{email, username, password, device_id}` → `{token, user}` |
| POST | `api/auth/google` | `{id_token, device_id}` → `{token, user}` |
| GET | `api/me` | `{user}` |
| GET | `api/dashboard` | `{user, today, shift, office, summary, unread_notifications}` |
| GET | `api/offices` | `{offices: [{id, name, address, lat, lng, radius}]}` |
| GET | `api/shifts` | `{shifts: [{id, name, start_time, end_time}]}` |
| POST | `api/attendance/check-in` | `{lat, lng, accuracy, is_mock, timestamp, selfie_base64, face_template, template, device_id, note}` — selfie + template wajah wajib; wajah tidak cocok ditolak dengan `message` jelas |
| POST | `api/attendance/check-out` | sama seperti check-in |
| POST | `api/attendance/break-start` | `{timestamp, device_id}` mulai istirahat |
| POST | `api/attendance/break-end` | `{timestamp, device_id}` selesai istirahat |
| GET | `api/attendance/history` | `{history: [{id, date, check_in, check_out, break_start, break_end, break_minutes, status, late_minutes, work_minutes}]}` |
| GET | `api/face/status` | `{enrolled: bool, enrolled_at}` status pendaftaran wajah |
| POST | `api/face/enroll` | `{template, face_template, detail:{landmarks, template_version, source}, selfie_base64, device_id, timestamp}` daftar wajah |
| POST | `api/leave` | `{type, start_date, end_date, reason}` |
| GET | `api/leave` | `{leaves: [{id, type, start_date, end_date, reason, status}]}` |
| POST | `api/overtime` | `{date, start_time, end_time, reason}` |
| GET | `api/overtime` | `{overtimes: [{id, date, start_time, end_time, hours, reason, status}]}` |
| GET | `api/payroll` | `{payroll: {period, basic_salary, allowance, overtime_pay, deduction, total, status, pay_date}}` |
| GET | `api/reports/monthly` | `{month, present, late, absent, leave, overtime_hours, total_work_hours}` |
| GET | `api/notifications` | `{notifications: [{id, title, body, created_at, read}]}` |
| POST | `api/notifications/read` | `{}` tandai semua dibaca |

Parser Android (`data/model/JsonParse.kt`) toleran terhadap alias kunci yang
wajar (mis. `checked_in_at`, pembungkus `data`, paginasi `data.data`), tetapi
bentuk di atas adalah kontrak utamanya. Pesan error dibaca dari field
`message` (atau `errors` validasi) dan ditampilkan apa adanya ke pengguna.

Dashboard `today` juga memuat `break_start`, `break_end`,
`break_minutes`, dan `on_break` untuk kartu istirahat + timer.

Template wajah: vektor datar `[x1,y1,x2,y2,...]` titik landmark +
kontur ML Kit ternormalisasi terhadap kotak wajah (0..1, -1 = titik
tidak terdeteksi), urutan tetap. Server membandingkan template absen
dengan template terdaftar dan menolak bila tidak cocok. `device_id`
adalah SHA-256 ANDROID_ID (stabil per perangkat, anti nitip).

Anti fake GPS: klien mengirim `is_mock` (mock location terdeteksi) dan
`accuracy` (meter). Backend yang memutuskan menolak/menandai; klien hanya
memperingatkan pengguna dan meneruskan flag.
