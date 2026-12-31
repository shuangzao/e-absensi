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
| POST | `api/auth/register` | `{name, email, username, password, device_id, push_token}` → 202 `{status:"pending", message, user}`; akun menunggu persetujuan admin, belum ada token/belum bisa masuk. Admin menerima/menolak di panel Karyawan atau `api/admin/employees/{id}/approve-registration` / `reject-registration`; pendaftar menerima notifikasi `registration_approved`/`registration_rejected` |
| POST | `api/auth/login` | `{email, username, password, device_id}` → `{token, user}`; akun pending 403 `registration_pending`, ditolak 403 `registration_rejected`; perangkat asing ditandai (`user.device_flagged`) |
| POST | `api/auth/google` | `{id_token, device_id, push_token}` → `{token, user}` untuk akun approved; akun Google baru 202 pending menunggu admin; 503 selama `GOOGLE_WEB_CLIENT_ID` di server kosong |
| GET | `api/me` | `{user, office, shift, face_enrolled, date, is_holiday, holiday, is_weekend}`; `shift` = shift efektif hari ini (assignment tukar shift bila ada); `user` memuat jabatan `position`, `role` (`admin`/`atasan`/`karyawan`), `supervisor_id`, `supervisor`, `subordinate_count`, `is_supervisor`, `device_bound`, `device_flagged`, `face_enrolled`, `face_pin_set`, `pending_face_change` |
| GET | `api/dashboard` | `{user, today, shift, effective_shift_id, office, is_holiday, holiday, is_weekend, summary, unread_notifications, face_enrolled, on_break, break_status}`; `summary` juga memuat `pending_shift_swap`, `incoming_shift_swap`, `pending_face_change` |
| GET | `api/offices` | `{offices: [{id, name, address, lat, lng, radius}]}` |
| GET | `api/holidays?month=YYYY-MM` | `{month, holidays: [{id, date, name, description}]}` kalender hari libur |
| GET | `api/shifts` | `{shifts: [{id, name, start_time, end_time, late_tolerance_minutes, break_start_time, break_end_time, break_duration_minutes}]}` |
| POST | `api/face/enroll` | `{template, face_template, pin, detail:{landmarks, template_version, source}, selfie_base64, device_id, timestamp}`. Enroll **pertama** wajib `pin` 6 digit (disimpan hash) → 201 `{enrolled, pin_set, dimension, mode, threshold}`; tanpa PIN 422 `pin_required`. Enroll **ulang** = ganti wajah: wajib PIN benar (salah → 403 `pin_invalid`) dan menjadi pengajuan pending approval admin → 202 `{pending_face_change, face_change_request}`; template lama tetap aktif sampai admin menyetujui. Foto tidak disimpan, hanya template + hash selfie |
| GET | `api/face/status` | `{enrolled, enrolled_at, dimension, mode, template_version, threshold, pin_set, pending_face_change, face_change_request}` |
| POST | `api/attendance/check-in` | `{lat, lng, accuracy, is_mock, timestamp, selfie_base64, face_template, template, device_id, note, outside_reason}` — selfie + template wajah + device wajib; di luar jam kerja (terlalu awal >60 menit sebelum shift, hari libur, akhir pekan) alasan wajib di `outside_reason`/`note` |
| POST | `api/attendance/check-out` | sama seperti check-in; ditolak bila masih istirahat; pulang lewat jam pulang+grace 30 menit wajib alasan, dan menit luar jamnya menjadi lembur pending `source=outside_hours` (balasan memuat `overtime_outside_hours`) |
| POST | `api/attendance/sync` | Mode offline: `{events: [{client_event_id, kind, recorded_at, ...payload absensi}]}` — lihat seksi Sinkronisasi offline |
| POST | `api/attendance/break-start` | `{timestamp, device_id}` mulai istirahat |
| POST | `api/attendance/break-end` | `{timestamp, device_id}` selesai istirahat → `{break_minutes, attendance}` |
| GET | `api/attendance/history?month=YYYY-MM` | `{history: [{id, date, check_in, check_out, break_start, break_end, break_minutes, on_break, break_status, status, late_minutes, work_minutes, face_verified, face_score, shift_id, note, outside_reason, outside_kind, outside_minutes, is_outside_hours}]}` |
| POST | `api/leave` | `{type, start_date, end_date, reason}` |
| GET | `api/leave` | `{leaves: [{id, type, start_date, end_date, reason, status, reviewed_by, reviewed_at, review_note}]}` |
| POST | `api/overtime` | `{date, start_time, end_time, reason}` |
| GET | `api/overtime` | `{overtimes: [{id, date, start_time, end_time, hours, minutes, reason, status, amount, source, attendance_id, evidence, breakdown, reviewed_by, reviewed_at, review_note}]}`; `source` = `manual` atau `outside_hours` |
| POST | `api/shift-swaps` | `{target_user_id, date, reason}` ajukan tukar shift satu tanggal ke rekan → status `pending_target` |
| GET | `api/shift-swaps` | `{shift_swaps, assignments}` pengajuan keluar+masuk dan assignment shift hasil tukar yang disetujui |
| POST | `api/shift-swaps/{id}/respond` | `{accept: true/false}` atau `{action: accept/reject}` — hanya rekan tujuan; accept → `pending_approval` (atasan/admin), reject → `ditolak` |
| GET | `api/approvals` | Daftar pending yang berhak diputuskan aktor: `{approvals, leaves, overtimes, shift_swaps, face_changes, pending_count}`. Admin melihat semua; atasan hanya bawahan langsung (tanpa ganti wajah); bukan approver → 403 `approver_only` |
| POST | `api/approvals/{kind}/{id}/approve` | `{note?}`; `kind` = `leave`/`overtime`/`shift-swap`/`face-change`. Atasan hanya bawahan langsung, ganti wajah hanya admin, admin semua; bukan berhak → 403 |
| POST | `api/approvals/{kind}/{id}/reject` | sama, status `ditolak` |
| GET | `api/payroll?month=YYYY-MM` | `{payroll: {period, basic_salary, allowance, overtime_pay, deduction, total, status, pay_date}}` |
| GET | `api/reports/monthly?month=YYYY-MM` | `{month, present, late, leave, overtime_hours, total_work_hours, total_break_minutes, break_days, avg_break_minutes, days}` |
| GET | `api/reports/recap?month=YYYY-MM` | Rekap otomatis: `{month, user, recap: {work_days, elapsed_work_days, holidays, present_days, late_days, late_minutes, leave_approved_days, absent_days/alpa, work_hours, overtime_hours, overtime_amount, overtime_hours_pending, total_break_minutes, break_days, avg_break_minutes}}`. Hari kerja = Senin-Jumat minus hari libur; alpa hanya dari hari kerja yang sudah lewat |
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

## Jabatan, atasan, dan approval

Role pengguna: `admin`, `atasan`, `karyawan`; jabatan bebas di
`position`; atasan langsung di `supervisor_id` (diatur admin).
Atasan menyetujui/menolak pengajuan **bawahan langsungnya saja**
(izin, lembur termasuk luar jam, tukar shift) lewat
`api/approvals`; admin memutuskan semua termasuk ganti wajah.
Admin dan atasan juga absen seperti karyawan, dan dihitung pada
dashboard serta laporan/rekap admin. Pengajuan baru memberi
notifikasi ke atasan langsung dan admin (ganti wajah: admin saja;
tukar shift: rekan dulu, lalu atasan/admin sesudah rekan menerima).

## Absen di luar jam kerja dan tarif lembur

- Check-in lebih dari 60 menit sebelum jam mulai shift, pada hari
  libur, atau akhir pekan = luar jam kerja: wajib alasan
  (`outside_reason`/`note`) + selfie + lokasi. Tanpa alasan → 422
  `outside_reason_required` (`outside_kind`: `early`/`holiday`/`weekend`).
- Check-out lewat jam pulang + grace 30 menit juga wajib alasan
  (`outside_kind: late_checkout`).
- Saat check-out, menit luar jam yang benar-benar dikerjakan
  dihitung (libur/weekend: seluruh kerja bersih; hari kerja: menit
  sebelum batas awal + menit sesudah batas pulang, dibatasi kerja
  bersih) dan dibuatkan lembur `pending` dengan
  `source=outside_hours`, bukti selfie hash/path + lat/lng pulang +
  `attendance_id`. Satu absensi hanya satu lembur luar jam.
- Tarif lembur: upah sejam = gaji pokok / pembagi (bawaan **173**);
  jam pertama **1,5x**, jam berikutnya **2x**. Contoh gaji
  Rp5.000.000, lembur 2 jam: jam pertama Rp43.353 + jam kedua
  Rp57.803 = **Rp101.156**. Pembagi/pengali bisa diubah admin
  (Settings); tiap pengajuan menyimpan snapshot `breakdown`
  (gaji, pembagi, pengali, jam pertama/berikutnya, nominalnya) dan
  payroll/rekap memakai `amount` tersimpan.

## Tukar shift

`POST api/shift-swaps {target_user_id, date, reason}` → rekan
`respond` accept/reject → atasan pengaju/admin approve lewat
`api/approvals/shift-swap/{id}/approve`. Persetujuan menulis
`shift_assignments` per tanggal untuk dua pihak (masing-masing
mendapat shift pihak lain); dashboard, `api/me`, dan check-in
memakai shift efektif tanggal itu. Status: `pending_target` →
`pending_approval` → `disetujui`/`ditolak`.

## Sinkronisasi offline

`POST api/attendance/sync` dengan `events[]` (maks 100). Tiap event:
`client_event_id` unik per pengguna, `kind`
(`check_in`/`check_out`/`break_start`/`break_end`), `recorded_at`
(ISO 8601 dengan zona, tanpa zona dianggap WIB, atau epoch
detik/milidetik; maks **7 hari** ke belakang, tidak boleh masa
depan), dan payload yang sama seperti endpoint online
(`device_id`, `lat/lng`, `accuracy`, `is_mock`, `timestamp` lokasi,
`selfie_base64`, `face_template`, `note`/`outside_reason`; boleh
dibungkus `payload`). Validasi perangkat/wajah/selfie/geofence/
mock/akurasi tetap berlaku, dan timestamp lokasi dinilai terhadap
`recorded_at`. Event diterapkan kronologis; balasan
`{results: [{client_event_id, kind, status, duplicate, code,
message, attendance, overtime_outside_hours}], accepted}` dengan
status per event `accepted`/`rejected`/`duplicate`. Mengirim ulang
`client_event_id` yang sama mengembalikan hasil lama
(`duplicate: true`) tanpa menerapkan ulang.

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
| `outside_reason_required` | Absen luar jam kerja tanpa alasan (`outside_kind` ikut dikirim) |
| `pin_required` / `pin_invalid` | PIN wajah belum dibuat/tidak dikirim, atau PIN salah/bukan 6 digit |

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
| POST | `api/admin/employees/{id}` | `{name, position, role, office_id, shift_id, base_salary, supervisor_id}`; role `admin`/`atasan`/`karyawan`; `supervisor_id: null` = tanpa atasan; siklus atasan ditolak 422 |
| POST | `api/admin/employees/{id}/reset-device` | Lepas ikatan perangkat |
| POST | `api/admin/employees/{id}/reset-face` | Hapus template wajah + PIN + pengajuan ganti wajah pending (enroll berikutnya = enroll pertama) |
| GET | `api/admin/attendance?date=YYYY-MM-DD` | Absensi semua karyawan per tanggal |
| GET | `api/admin/approvals` | `{leaves, overtimes, shift_swaps, face_changes}` pending di atas; lembur luar jam memuat alasan + bukti |
| POST | `api/admin/leave/{id}/approve` | `{note?}` → status `disetujui` + notifikasi karyawan |
| POST | `api/admin/leave/{id}/reject` | `{note?}` → status `ditolak` |
| POST | `api/admin/overtime/{id}/approve` | sama untuk lembur |
| POST | `api/admin/overtime/{id}/reject` | sama untuk lembur |
| POST | `api/admin/shift-swap/{id}/approve` · `/reject` | Putuskan tukar shift yang sudah diterima rekan |
| POST | `api/admin/face-change/{id}/approve` · `/reject` | Approve mengganti template aktif (PIN tetap); reject mempertahankan wajah lama |
| GET | `api/admin/holidays?month=YYYY-MM` | Daftar hari libur (tanpa `month` = semua) |
| POST | `api/admin/holidays` | `{date, name, description}` tambah hari libur |
| POST | `api/admin/holidays/{id}` | Ubah hari libur |
| POST | `api/admin/holidays/{id}/delete` | Hapus hari libur |
| GET | `api/admin/settings` | `{settings: {overtime: {divisor, first_multiplier, next_multiplier}}}` |
| POST | `api/admin/settings` | `{divisor, first_multiplier, next_multiplier}` ubah tarif lembur (berlaku pengajuan baru) |
| POST | `api/admin/offices` | `{name, address, latitude, longitude, radius_m}` |
| POST | `api/admin/offices/{id}` | Perbarui kantor/geofence |
| POST | `api/admin/shifts` | `{name, start_time, end_time, late_tolerance_minutes, break_start_time, break_end_time, break_duration_minutes}` |
| POST | `api/admin/shifts/{id}` | Perbarui shift + jam istirahat |
| GET | `api/admin/reports/monthly?month=YYYY-MM` | `{month, rows}` rekap semua pengguna termasuk admin/atasan |
| GET | `api/admin/reports/recap?month=YYYY-MM` | Sama dengan laporan bulanan: baris rekap per pengguna (hari kerja, hadir, telat, izin disetujui, alpa, lembur jam+rupiah, istirahat) |

Panel web admin juga punya halaman **Hari Libur** (`/admin/holidays`)
dan **Pengaturan** (`/admin/settings`) untuk CRUD libur dan tarif
lembur; halaman Karyawan mengedit jabatan/role/atasan/gaji, dan
Approval menampilkan tukar shift, ganti wajah, serta lembur luar
jam dengan alasan/buktinya.

Approval hanya bisa sekali: pengajuan yang sudah diputuskan membalas
409 `already_reviewed`.

## Login Google

Butuh OAuth client **Web** (env server `GOOGLE_WEB_CLIENT_ID` =
audience ID token, secret CI Android nilai sama) dan OAuth client
**Android** di Google Cloud Console:

- Package: `app.nezha.absensi.mobile`
- SHA-1 rilis: `AF:4A:B8:48:71:15:B3:54:18:A5:42:0F:CF:58:36:DA:B2:C2:81:23`
