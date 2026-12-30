# Kontrak API E-ABSENSI (yang dipakai aplikasi Android)

Base: `http://109.123.235.168:30043/absensi/` · Auth: `Authorization: Bearer <token>`

| Method | Endpoint | Body / catatan |
| --- | --- | --- |
| POST | `api/auth/register` | `{name, email, username, password}` → `{token, user}` |
| POST | `api/auth/login` | `{email, username, password}` → `{token, user}` |
| POST | `api/auth/google` | `{id_token}` → `{token, user}` |
| GET | `api/me` | `{user}` |
| GET | `api/dashboard` | `{user, today, shift, office, summary, unread_notifications}` |
| GET | `api/offices` | `{offices: [{id, name, address, lat, lng, radius}]}` |
| GET | `api/shifts` | `{shifts: [{id, name, start_time, end_time}]}` |
| POST | `api/attendance/check-in` | `{lat, lng, accuracy, is_mock, timestamp, selfie_base64, note}` |
| POST | `api/attendance/check-out` | sama seperti check-in |
| GET | `api/attendance/history` | `{history: [{id, date, check_in, check_out, status, late_minutes, work_minutes}]}` |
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

Anti fake GPS: klien mengirim `is_mock` (mock location terdeteksi) dan
`accuracy` (meter). Backend yang memutuskan menolak/menandai; klien hanya
memperingatkan pengguna dan meneruskan flag.
