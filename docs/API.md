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

## v0.2.0 — RBAC, divisi, chat, WFH, tugas, HR, slip gaji, operasi

Role kanonik: `owner`, `hr`, `manager`, `supervisor`, `employee`.
Role lama tetap dibaca (`admin`=owner, `atasan`=supervisor,
`karyawan`=employee); JSON pengguna memuat `role` tersimpan +
`role_canonical` + `permissions[]` + `division_id`/`division_name`.
API/panel admin menerima owner/HR (termasuk admin lama); backup +
queue hanya owner. Atasan memutuskan bawahan langsung **atau**
anggota divisi yang ia pimpin (`divisions.supervisor_id`); owner/HR
memutuskan semua. Setiap keputusan tercatat di `audit_logs` dan
respons memuat `decision_label` berbentuk
"Disetujui oleh Nama (Jabatan)".

### Chat ejabberd (XMPP over WebSocket)

| Method | Endpoint | Catatan |
| --- | --- | --- |
| GET | `api/chat/token` | JWT HS256 1 jam untuk ejabberd `mod_auth_jwt` (`jwt_jid_field: jid`): `{token, jid: "user-{id}@{XMPP_DOMAIN}", username, domain, websocket_url, muc_domain, expires_at}`. Secret env `XMPP_JWT_SECRET` (fallback `APP_KEY`, min 16 char); belum diisi → 503 `xmpp_not_configured`. Domain env `XMPP_DOMAIN` (bawaan `chat.e-absensi.local`), URL env `XMPP_WEBSOCKET_URL` (bawaan `wss://{domain}/ws`), MUC env `XMPP_MUC_DOMAIN` (bawaan `conference.{domain}`) |
| GET | `api/chat/contacts` | `{me:{id,jid}, contacts:[karyawan approved + jid, tanpa gaji/telepon], groups:[{id:"all", jid:"perusahaan@conference…"}, {id:division_id, jid:"division-{id}@conference…", member_count, is_member}]}` |

Server ejabberd-nya sendiri (termasuk room MUC + arsip MAM) dideploy
terpisah; backend hanya menerbitkan token + daftar kontak/grup.

### Divisi, WFH, tugas

| Method | Endpoint | Catatan |
| --- | --- | --- |
| GET | `api/divisions` | Daftar divisi + `supervisor_name`, `member_count` |
| POST | `api/divisions` | Owner/HR: `{name, code?, description?, supervisor_id?}` |
| POST | `api/divisions/{id}` | Owner/HR: ubah divisi/atasan divisi |
| POST | `api/divisions/{id}/delete` | Owner/HR; anggota dilepas (`division_id` null) |
| POST | `api/admin/employees/{id}/division` | Owner/HR: `{division_id}` atau `null`. `POST api/admin/employees/{id}` juga menerima `division_id` + role baru |
| POST | `api/wfh` | `{start_date, end_date?, reason, location_note?}` maks 31 hari, tumpang tindih pending/disetujui → 409 |
| GET | `api/wfh` | Pengajuan sendiri + `wfh_approved_today` |
| GET | `api/wfh/approvals` | Pending untuk approver (atasan: bawahan + anggota divisinya; owner/HR: semua) |
| POST | `api/wfh/{id}/approve` · `/reject` | `{note?}` → `disetujui`/`ditolak` + `decision_label` + audit + notifikasi. WFH disetujui hari itu: check-in/out melewati geofence kantor (mock/akurasi/timestamp/selfie/wajah/perangkat tetap wajib), absensi tercatat `work_mode:"wfh"`, `wfh_request_id`; dashboard memuat `wfh_approved_today`, `work_mode_today` |
| POST | `api/tasks` | Atasan+: `{title, description?, assignee_id?/division_id?, deadline?, priority: low/normal/high/urgent}`. Karyawan tujuan harus bawahan/anggota divisi aktor; tugas divisi oleh manager/HR/owner/atasan divisi |
| GET | `api/tasks?status=` | Tugas terlihat aktor (miliknya, divisinya, yang ia beri; owner/HR semua) |
| GET | `api/tasks/{id}` | Tugas + `progress_reports` |
| POST | `api/tasks/{id}/status` | `{status: in_progress/submitted/todo/cancelled, progress_percent?, attachment_*?}` bukti opsional; `done`/`revision` hanya lewat review |
| POST | `api/tasks/{id}/progress` | `{progress_percent, note, attachment_*?}` laporan progress; mencerminkan progress/status tugas (100% → `submitted`) |
| GET | `api/tasks/{id}/progress` | Daftar laporan progress |
| POST | `api/tasks/{id}/review` | Pemberi tugas/atasan: `{decision: approve/revision, rating? 1-5, note?}` → `done`/`revision` + audit |
| POST | `api/task-progress/{id}/review` | Nilai laporan progress: `{decision: approve/revision, rating?, note?}` |

### Pengumuman, dokumen, reimbursement, aset, survei

| Method | Endpoint | Catatan |
| --- | --- | --- |
| GET | `api/announcements` | Untuk semua + divisi aktor, belum kedaluwarsa, pinned dulu. Pengelola melihat semua |
| POST | `api/announcements` | Manager/HR/owner: `{title, body, division_id?, pinned?, expires_at?}` + notifikasi penerima |
| POST | `api/announcements/{id}/delete` | Manager/HR/owner |
| GET | `api/documents` | Dokumen sendiri + `download_url` terproteksi |
| POST | `api/documents` | `{title, category?, user_id?, expires_at?, attachment_name/mime/base64}` PDF/DOCX/gambar maks 5 MB, disimpan **privat** (bukan `/files` publik). `user_id` lain hanya owner/HR |
| GET | `api/documents/{id}/download` | Bearer wajib; hanya pemilik atau owner/HR; `cache-control: private, no-store`; tercatat audit |
| POST | `api/documents/{id}/delete` | Pemilik atau owner/HR |
| GET | `api/admin/employees/{id}/documents` | Owner/HR |
| POST | `api/reimbursements` | `{title, category?, amount, expense_date, description?, attachment_*}` bukti struk didukung + ditandai `has_evidence`; tidak wajib karena form Android v0.2.0 belum punya pemilih berkas, atasan menilai flag itu saat persetujuan |
| GET | `api/reimbursements` | Pengajuan sendiri + status/`decision_label`/`paid_by_label` |
| GET | `api/reimbursements/approvals` | Pending + disetujui belum dibayar untuk approver |
| POST | `api/reimbursements/{id}/approve` · `/reject` | Atasan bawahan/divisi atau owner/HR |
| POST | `api/reimbursements/{id}/pay` | Owner/HR menandai `paid` sesudah disetujui |
| GET | `api/assets` | Daftar aset + status `available`/`borrowed` |
| POST | `api/assets` | Manager/HR/owner: `{code, name, category?, serial_number?, condition?, notes?}` |
| POST | `api/assets/{id}/borrow` | `{user_id?, due_at?, notes?}` pinjam untuk diri sendiri; ke orang lain hanya manager/HR/owner. Aset terpinjam → 409 |
| GET | `api/asset-loans` | Peminjaman sendiri; manager/HR/owner semua. `overdue:true` bila lewat `due_at` |
| POST | `api/asset-loans/{id}/return` | `{condition_in?}` peminjam atau manager/HR/owner |
| GET | `api/surveys` | Survei `active` (pengelola: semua status) + `questions`, `response_count` |
| POST | `api/surveys` | Manager/HR/owner: `{title, description?, questions:[{id?,text,type:text/choice/multiple_choice/scale/rating/yes_no,options?}], anonymous?, status?, starts_at?, ends_at?}` |
| POST | `api/surveys/{id}/status` | Manager/HR/owner: `draft`/`active`/`closed` |
| POST | `api/surveys/{id}/respond` | `{answers:{...}}`. Survei anonim: `user_id` **tidak disimpan**. Non-anonim: satu respons per karyawan (409 bila dobel) |
| GET | `api/surveys/{id}/responses` | Manager/HR/owner; respons anonim tanpa identitas |

### Slip gaji (PIN + wajah) dan absen lembur terpisah

| Method | Endpoint | Catatan |
| --- | --- | --- |
| GET | `api/payslips` | Slip sendiri **metadata saja** (`id, period, status, pay_date, locked:true`); nominal tidak keluar di sini |
| POST | `api/payslips/{id}/unlock` | `{pin, face_verified:true, liveness:"blink"}` atau `{pin, face_template:[...], liveness:"blink"}`. PIN wajah diverifikasi server. Template wajah bila dikirim dibandingkan server (`face_method:"server_template"`); flag saja dicatat jujur sebagai `client_liveness_flag`. Sukses → slip penuh + audit `payslip.unlock` |
| POST | `api/payslips/{id}/download` | Gerbang sama → PDF slip gaji dibuat server. **PDF tidak terenkripsi/tidak berpassword**; perlindungan = PIN+wajah+ audit `payslip.download` |
| GET | `api/admin/payslips?period=YYYY-MM` | Owner/HR: semua slip |
| POST | `api/admin/payslips` | Owner/HR: `{user_id, period, components:[{name,type:earning/deduction,amount}], status:draft/published/paid, pay_date?}` upsert per karyawan+periode, total dihitung server |
| POST | `api/overtime-sessions/start` | `{reason, lat, lng, is_mock:false, accuracy?, selfie_base64, face_template, device_id, liveness:"blink"}` mulai absen lembur (selfie+wajah+perangkat wajib, tanpa geofence) |
| POST | `api/overtime-sessions/finish` | Selesai: durasi server, membuat baris lembur resmi `source:"overtime_session"` pending dengan tarif gaji/173, sesi `pending` |
| GET | `api/overtime-sessions` | Sesi sendiri + `active` |
| GET | `api/overtime-sessions/approvals` | Pending untuk approver |
| POST | `api/overtime-sessions/{id}/approve` · `/reject` | Keputusan sesi disamakan ke baris lembur resmi agar payroll konsisten + audit |

### Wajah formal, sesi, audit, queue/scheduler, backup, HTTPS

- `POST api/face/enroll` kini wajib cek formal dari klien:
  `formal_checks:{formal_attire, plain_background, face_centered,
  good_lighting, no_hat?, no_sunglasses?, no_mask?}` (atau array
  nama cek yang lolos, atau flag level atas; alias Indonesia
  diterima). Tidak formal/tanpa flag → 422
  `formal_attire_required`. Ringkasan cek disimpan;
  `GET api/face/status` memuat `formal_verified`. Server menegakkan
  flag klien, bukan menilai foto sendiri.
- Session manager: `GET api/sessions` (daftar sesi, `session_id` =
  awalan hash, `current`, `last_seen_at`, `expires_at`),
  `POST api/sessions/rotate` (token baru, lama dicabut),
  `POST api/sessions/revoke-all {keep_current?}` (bawaan true),
  `POST api/sessions/{session_id}/revoke`, `POST api/auth/logout`.
  Token tercabut/kedaluwarsa ditolak guard; `last_seen_at`
  diperbarui maks 5 menit sekali. Ikatan perangkat tetap seperti
  sebelumnya (check-in perangkat asing ditolak).
- `GET api/admin/audit-logs?entity_type=&entity_id=&limit=` owner/HR:
  jejak `actor_name`, `actor_position`, `decision`, `note`,
  `decision_label`, waktu. Approval lama (izin/lembur/tukar
  shift/ganti wajah/absensi) dan semua keputusan v0.2.0 tercatat.
- Queue/scheduler: `GET api/admin/jobs`, `POST api/admin/jobs
  {type, payload?, delay_seconds?}` (owner; tipe
  `cleanup_expired_tokens`, `close_expired_surveys`,
  `overdue_report`, `backup_database`, `log_event`),
  `POST api/internal/scheduler/tick` dengan header
  `X-Scheduler-Secret` = env `SCHEDULER_SECRET` (min 16 char) atau
  token owner. Tick menjalankan pemeliharaan (hapus token
  kedaluwarsa, tutup survei lewat tanggal, hitung tugas/pinjaman
  terlambat) + memproses maks 20 job jatuh tempo. Pasang cron/
  systemd timer di VPS untuk memanggil tick berkala.
- Logging terstruktur satu baris JSON ke stdout
  (`{ts, level, service, event, fields}`) untuk audit/operasi;
  opsional berkas env `EABSENSI_LOG_FILE`.
- Backup: `POST api/admin/backup` (owner) menyalin SQLite
  (+ `-wal`/`-shm`) ke env `EABSENSI_BACKUP_DIR` (bawaan
  `data/backups`) dan membalas `{filename, size_bytes, sha256}`;
  `GET api/admin/backups` daftar backup. Database non-SQLite →
  501 jujur. Backup berkala: job `backup_database` + scheduler.
- `GET api/health` diperluas: `queue` counts, `xmpp_configured`,
  `xmpp_domain`, `forwarded_proto`, `https`. `GET
  api/admin/system/status` owner/HR merangkum hal yang sama +
  ukuran DB, direktori backup, konfigurasi log/scheduler,
  keterlambatan.
- HTTPS: backend **tidak** mengklaim HTTPS live. Pasang TLS di
  reverse proxy (nginx/Caddy) di depan port backend, teruskan
  `X-Forwarded-Proto: https`; backend membalas header
  `Strict-Transport-Security` hanya pada request yang benar-benar
  datang lewat HTTPS, plus `X-Content-Type-Options: nosniff`,
  `Referrer-Policy: no-referrer`, `X-Frame-Options: DENY` di
  respons JSON.

### Kontrak generik Android + panel admin HR

Android v0.2.0 dan panel admin Inertia memakai pola generik yang
memetakan ke handler/repo kanonik di atas (bukan data mock):

| Method | Endpoint | Catatan |
| --- | --- | --- |
| GET | `api/xmpp/token` · `api/xmpp/contacts` | Alias `api/chat/*`; contacts juga memuat `rooms` (= `groups`) |
| GET | `api/hr/{resource}?search=&status=&action=&page=&per_page=` | `{resource, items, data, meta:{total,page,per_page,total_pages}}`. Resource: `wfh`, `tasks`, `progress`, `announcements`, `documents`, `reimbursements`, `assets`, `surveys`, `overtime-attendance`, `divisions`, `payslips`, `audit` (owner/HR saja). Daftar = milik sendiri + antrean persetujuan atasan, flag `can_approve` per item; owner/HR melihat semua (payslips status `published` ditampilkan `issued` untuk panel, filter `status=issued` diterjemahkan ke `published`). Pagination sejati di SQL (visibilitas + `search`/`status`/`action` + COUNT + LIMIT/OFFSET di repository): `meta.total`/`total_pages` adalah total hasil filter yang sebenarnya, `per_page` 1-200 (bawaan 50), `page` mulai 1 |
| POST | `api/hr/{resource}` | Buat, payload longgar form Android diterima (mis. tugas `due_date`, tanpa penerima = tugas diri sendiri; progress tanpa `task_id` dibuatkan tugas diri sendiri; survei tanpa `questions` = satu pertanyaan dari deskripsi; aset tanpa `code` dibuatkan kode; dokumen tanpa lampiran disimpan sebagai berkas teks keterangan privat; `survey-responses` = jawab survei; `overtime-attendance` = pengajuan lembur manual; `payslips` owner/HR dari `gross_amount`/`deduction_amount` atau `components`) |
| POST | `api/hr/{resource}/{id}/approve` · `/reject` | `{note?}` keputusan atasan/owner/HR + audit + `decision_label` |
| POST | `api/hr/{resource}/{id}` | Ubah (panel admin): `divisions`, `announcements`, `assets`, `surveys`, `tasks`, `payslips` |
| POST | `api/hr/{resource}/{id}/{action}` | `delete` (owner/HR) + aksi khusus: pengumuman `publish`/`archive`/`pin`/`unpin`, aset `loan`/`return`/`maintenance`, survei `activate`/`close`, slip `issue`/`pay`/`pdf`, tugas `complete`, reimbursement `pay` |
| GET | `api/payslips/{id}/pdf?unlock_token=` | PDF sesudah unlock: `POST api/payslips/{id}/unlock` membalas `unlock_token` berumur 10 menit terikat token sesi pemilik + `pdf_url`. Token salah/kedaluwarsa → 403 `payslip_locked` |

Catatan lain: pengumuman punya `status`
`draft`/`published`/`archived` (draf tidak terlihat karyawan dan
tidak dinotifikasi sampai diterbitkan); pendaftaran wajah juga
menerima flag tunggal Android `formal:true`/`formal_face:true`
(pose formal divalidasi klien) selain `formal_checks` rinci;
panel admin boleh memanggil API HR dengan cookie sesi admin
HttpOnly SameSite=Lax yang sama (hanya akun owner/HR/admin lama).

### Kontrak keamanan v0.2.1

- Slip gaji: daftar generik/`GET api/payslips` non-admin terkunci
  (`locked:true`, tanpa components/gross/deduction/net/file_path).
  `GET api/payroll` ringkasan terkunci tanpa nominal. JSON user
  non-admin tanpa `base_salary`; JSON lembur non-admin tanpa
  snapshot gaji/tarif jam.
- Unlock/download slip wajib `pin` 6 digit + template wajah
  (`face_template`/`template` array) yang cocok terdaftar +
  `liveness:"blink"`. Flag `face_verified` saja ditolak.
  PIN salah berulang: lockout persisten, respons 429
  `too_many_attempts` + `Retry-After`.
- `unlock_token` sekali pakai, umur 300 detik, terikat
  user+slip+sesi: `GET api/payslips/{id}/pdf?unlock_token=...`.
  Pemakaian kedua ditolak 403.
- Cookie panel `eabsensi_admin` HttpOnly SameSite=Lax, Secure
  hanya HTTPS. Mutasi berbasis cookie wajib header
  `X-XSRF-TOKEN` sama dengan cookie `XSRF-TOKEN`, atau request
  same-origin (Origin/Referer/Sec-Fetch-Site). Bearer bebas CSRF.
  Login panel: owner/HR penuh; manager/supervisor hanya halaman
  tugas/WFH/reimbursement/pengumuman lingkup bawahannya.
- Role owner/HR hanya diubah owner; HR tidak bisa menaikkan
  diri/sesama; semua perubahan role diaudit
  `employee.role_change`.
- RBAC generik: issue/pay slip, aset, survei, pengumuman
  kelola = owner/HR. Manager/supervisor hanya bawahan/divisi
  yang dipimpin. Edit slip menurut `id` (user/periode tidak bisa
  diganti lewat edit), error DB dipropagasi jujur.
- Pengumuman `audience: all|division|office` eksplisit;
  office/division hanya terlihat anggota audiens itu.
- Pinjam aset menerima `user_id`/`employee_id`/`borrower_id`;
  peminjam eksplisit dihormati; satu pinjaman aktif per aset
  (race ditolak konflik). Survei anonim tetap satu respons per
  pengguna (dedup hash). WFH overlap dicek atomik.
- Finish lembur idempotent: pengulangan mengembalikan sesi
  selesai (`idempotent:true`) tanpa baris lembur kedua.
- CORS hanya origin `CORS_ALLOWED_ORIGINS`/`APP_URL`/localhost
  dev; CSP + header keamanan global; HSTS hanya HTTPS nyata.
- Chat: JID `user-{id}@{XMPP_DOMAIN}`, JWT `sub`+`jid` JID
  penuh, secret `XMPP_JWT_SECRET` atau berkas JWK
  `XMPP_JWT_KEY_PATH`; alias lama `XMPP_HOST`/`XMPP_WS_URL`
  tetap dibaca.
- Hash password/PIN baru PBKDF2-HMAC-SHA256 600.000 iterasi;
  hash lama diverifikasi lalu di-upgrade transparan.
  Login/register/Google/PIN punya throttle+lockout persisten.
