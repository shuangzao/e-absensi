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
| POST | `api/hr/{resource}` | Buat, payload longgar form Android diterima (mis. tugas `due_date`, tanpa penerima = tugas diri sendiri; progress tanpa `task_id` dibuatkan tugas diri sendiri; survei tanpa `questions` = satu pertanyaan dari deskripsi; aset tanpa `code` dibuatkan kode; dokumen wajib berkas lampiran; `survey-responses` = jawab survei; `overtime-attendance` = pengajuan lembur manual; `payslips` owner/HR dari `gross_amount`/`deduction_amount` atau `components`) |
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

## v0.2.3 — Options HR, upload terproteksi, kontrak lampiran

Bagian ini adalah kontrak persis untuk mobile + dashboard agar tidak
mengetik ID manual dan tidak menampilkan metadata mentah/null. Semua
endpoint tetap memakai auth, CSRF cookie admin, CORS/CSP, throttle,
dan RBAC yang sama seperti v0.2.1. Pesan error bahasa Indonesia.
Item list/detail dibersihkan: kunci null/string kosong,
`metadata_json`/`questions_json`/`components_json`/`answers_json`/
`payload_json`, path internal (`attachment_path`, `evidence_path`,
`file_path`, path/hash selfie), `avatar_path`, dan `dedup_hash`
tidak dikirim. Nilai `false` dan `0` tetap dikirim. Nama manusiawi
pendamping ID dikirim bila relevan: `assignee_name`,
`division_name`, `owner_name`, `borrower_name`, `audience_name`,
`task_title`, `asset_name`, `status_label`, `priority_label`,
`category_label`, dan `role_label`.

### GET /api/hr/options

Wajib auth. Respons satu panggilan untuk semua pemilih:

```json
{
  "me": {"id": 1, "name": "Nama", "role": "manager", "role_label": "Manager"},
  "employees": [{"id": 2, "name": "Nama", "label": "Nama", "position": "Staf", "division_id": 3, "division_name": "Operasional", "role": "employee", "role_label": "Karyawan"}],
  "divisions": [{"id": 3, "name": "Operasional", "label": "Operasional", "code": "OPS", "head_id": 1, "head_name": "Nama", "supervisor_id": 1, "supervisor_name": "Nama", "member_count": 8}],
  "offices": [{"id": 1, "name": "Kantor Pusat", "label": "Kantor Pusat", "address": "..."}],
  "assets": [{"id": 4, "name": "Laptop", "label": "Laptop", "code": "AST-1", "category": "elektronik", "category_label": "Elektronik", "status": "available", "status_label": "Tersedia", "condition": "baik"}],
  "tasks": [{"id": 5, "title": "Tugas", "label": "Tugas", "status": "todo", "status_label": "Belum Dikerjakan"}],
  "categories": {"documents": [{"value": "kontrak_kerja", "label": "Kontrak Kerja"}], "reimbursements": [], "assets": []},
  "statuses": {"tasks": [], "progress": [], "announcements": [], "wfh": [], "reimbursements": [], "assets": [], "asset-loans": [], "surveys": [], "overtime-sessions": [], "overtime": [], "leave": [], "payslips": []},
  "priorities": [{"value": "low", "label": "Rendah"}, {"value": "normal", "label": "Normal"}, {"value": "high", "label": "Tinggi"}, {"value": "urgent", "label": "Mendesak"}],
  "audiences": [{"value": "division", "label": "Divisi"}, {"value": "office", "label": "Kantor"}],
  "asset_conditions": [{"value": "baik", "label": "Baik"}],
  "document_visibilities": [{"value": "private", "label": "Pribadi (pemilik + HR)"}, {"value": "company", "label": "Perusahaan (semua karyawan)"}],
  "survey_question_types": [{"value": "text", "label": "Teks Bebas"}],
  "upload": {"url": "/api/uploads", "method": "POST", "content_type": "multipart/form-data", "file_field": "file", "purpose_field": "purpose", "purposes": ["attachment", "task"], "max_bytes": 5242880, "accepted": ["pdf", "docx", "jpg", "png", "webp"], "chat_accepted": ["pdf", "docx", "jpg", "png", "webp", "mp3", "ogg", "wav", "m4a", "mp4"]}
}
```

Lingkup `employees`: owner/HR semua karyawan approved; manager diri
sendiri + bawahan langsung + anggota divisi yang dipimpin + anggota
divisi sendiri; supervisor diri sendiri + bawahan langsung + anggota
divisi yang dipimpin; employee hanya diri sendiri. Tidak ada gaji,
PIN, template wajah, token, atau data sensitif. `divisions`,
`offices`, dan `assets` untuk semua karyawan masuk seperti list
kanoniknya; aset menyertakan status dan peminjam aktif bila ada.
`tasks` mengikuti visibilitas tugas aktor. `audiences`: owner/HR
`all|division|office`, manager `division|office`, supervisor/employee
kosong karena tidak membuat pengumuman. Kategori kanonik:
documents `umum|identitas|kontrak_kerja|sertifikat|kebijakan|surat|lainnya`;
reimbursements `umum|transportasi|makan|akomodasi|kesehatan|komunikasi|perlengkapan|lainnya`;
assets `umum|elektronik|kendaraan|furnitur|peralatan|lainnya`.
Kiriman kategori eksplisit dinormalisasi dari label/spasi/strip
(mis. `Kontrak Kerja` menjadi `kontrak_kerja`) dan ditolak 422 bila
tidak kanonik; data kategori lama tetap terbaca dan dipertahankan
bila update tidak mengirim kategori.

### POST /api/uploads dan unduh terproteksi

Utama: `multipart/form-data` dengan `file` + `purpose`. Fallback
klien lama: JSON `{purpose, attachment_base64, attachment_name,
attachment_mime}`. Purpose kanonik: `attachment|task|progress|announcement|
document|reimbursement|asset|asset-loan|survey|wfh|overtime|
overtime-session|payslip|leave|chat|shift-swap`. Alias lama Android
diterima dan disimpan kanonik: bentuk jamak resource
(`tasks|announcements|documents|reimbursements|assets|surveys|
payslips`), `asset-borrow|asset-return` -> `asset-loan`,
`overtime-attendance` -> `overtime-session`, `survey-responses` ->
`survey`. RBAC purpose: `payslip` owner/HR; `announcement`,
`survey`, `asset` manager/owner/HR; lainnya semua karyawan masuk. Maksimum 5 MB. Isi divalidasi magic
bytes; DOCX wajib berisi `word/document.xml`; MIME klaim wajib cocok
selain `application/octet-stream`. Menu HR menerima
`pdf|docx|jpg|png|webp`; chat tambahan `mp3|ogg|wav|m4a|mp4`.
Nama simpan acak di storage privat existing `private/uploads`, tidak
public enumerable.

Respons 201 memuat wrapper `data` dan field flat yang sama:

```json
{"message":"Berkas terunggah.","data":{"id":12,"url":"/api/uploads/12/download?expires=...&signature=...","name":"bukti.pdf","mime":"application/pdf","size":12345,"purpose":"reimbursement","expires_at":123,"expires_at_utc":"..."},"id":12,"url":"/api/uploads/12/download?expires=...&signature=...","name":"bukti.pdf","mime":"application/pdf","size":12345,"purpose":"reimbursement","expires_at":123,"expires_at_utc":"..."}
```

`GET /api/uploads/{id}/download` menerima URL bertanda tangan
HMAC-SHA256 yang belum kedaluwarsa, atau auth pemilik unggahan/
owner/HR. Tanpa tanda tangan tidak ada akses purpose bersama:
audiens pengumuman dan penerima chat hanya menerima URL bertanda
tangan dari respons resource/pesan yang memang berhak mereka lihat.
TTL URL respons upload dan presenter HR 7 hari; purpose chat 90 hari
karena URL tersimpan di riwayat pesan. Presenter list/detail
menerbitkan ulang URL bertanda tangan tiap respons. Bila secret
server tidak tersedia, URL polos tetap wajib auth pemilik/owner/HR.
Respons unduh `cache-control: private, no-store` dan `nosniff`.

Kompatibilitas lama: `attachment_base64` pada create/update resource
tetap diterima, tetapi berkas alur lama itu masih disimpan publik di
`/files/attachments/{filename}`; klien baru wajib memakai
`/api/uploads`. Avatar lama tetap publik agar tidak patah. Rujukan
`attachment_url` lama hanya diterima bila nama berkas milik aktor
(`user-{id}_...`) atau aktor owner/HR dan berkas ada. Dokumen yang
dibuat/diganti dari base64 baru disalin ke storage privat dokumen dan
salinan publik barunya dihapus; rujukan berkas lama yang sudah ada
tidak dihapus karena mungkin masih dirujuk data lama.

### Kontrak lampiran semua menu

Create/update resource relevan menerima salah satu dari
`attachment_url` hasil upload, `attachment_id`, atau
`attachment_base64` lama. Bila URL/ID unggahan dan base64 berkas
yang sama dikirim bersamaan (dashboard dokumen), unggahan
terproteksi yang dipakai dan base64 duplikat tidak disimpan.
Metadata saja (`attachment_name`/`attachment_mime`/`attachment_size`
tanpa berkas/URL) ditolak 422. URL eksternal, path traversal, dan
path server lain ditolak. Upload yang dirujuk wajib milik aktor
(atau aktor owner/HR) dan purpose-nya sama dengan resource atau
generik `attachment`; selain itu 403/422. Update: lampiran baru
mengganti, `attachment_url: null` atau `""` mengosongkan, kunci absen
mempertahankan lama. Khusus dokumen, berkas tidak bisa dikosongkan;
unggah pengganti.

List/detail/create/update mengembalikan bila ada lampiran:
`attachment_url`, `attachment_name`, `attachment_mime`,
`attachment_size`, `evidence_url` alias, dan `has_attachment`.
Berlaku untuk tasks, progress, announcements, documents,
reimbursements, assets, asset-loans, surveys, WFH, overtime manual,
overtime sessions, leave, dan payslips HR. Slip terkunci karyawan
tidak menampilkan lampiran/nominal/komponen; lampiran slip hanya
dipasang owner/HR dan tampil pada list admin serta respons unlock
sesudah PIN + wajah.

### Field per resource dan RBAC

Route generik `GET|POST /api/hr/{resource}`,
`GET|POST /api/hr/{resource}/{id}`, dan
`POST /api/hr/{resource}/{id}/approve|reject` memakai handler/data
yang sama dengan route kanonik. Detail/update kanonik tersedia untuk
announcements, documents, reimbursements, assets, asset-loans,
surveys, wfh, tasks, task-progress, overtime-sessions, divisions,
dan payslips sesuai route existing. Update mengembalikan
`{message, resource, item, data, <singular>}`.

- Tasks: `assignee_id`, `division_id`, `title`, `description`,
  `priority`, `due_at` (alias `deadline`/`due_date`, date/datetime),
  `status`, attachment. Employee hanya tugas pribadi sendiri;
  supervisor bawahan langsung/divisi dipimpin; manager anggota
  divisi; owner/HR luas. Status create `todo|in_progress` dengan progress slider dihormati.
  Selesai/revisi lewat review kecuali koreksi owner/HR.
- Progress: `task_id`, `percent`/`progress_percent` 0-100, `result`,
  `note`, `status`, `date`/`report_date`, attachment. Hanya assignee
  sendiri untuk tugas personal; tugas divisi tanpa assignee oleh
  anggota divisi atau owner/HR. Atasan tidak memalsukan progress
  bawahan. Progress generik tanpa `task_id` membuat tugas diri
  sendiri yang terhubung, bukan data terpisah.
- Announcements: `audience_type`/`audience`, `audience_id` atau
  `division_id`/`office_id`, `title`, `body`, `publish_at`/
  `published_at`, `expires_at`, `priority`, `status`, `pinned`,
  attachment. Manager hanya divisi/kantor sendiri atau divisi yang
  dipimpin; `all` owner/HR. Publish masa depan dan kedaluwarsa tidak
  tampil ke audiens; audiens divisi/kantor tidak bocor.
- Documents: `owner_id`/`user_id`/`employee_id`, `category`,
  `title`, `description`, `effective_at`, `expires_at`,
  `visibility=private|division|company`, attachment/file. Pemilik lain dan
  visibility company hanya owner/HR. Respons menyertakan
  `owner_name` dan `file {name,url,mime,size}`; unduh privat
  `/api/documents/{id}/download` untuk pemilik/owner/HR/divisi/company sesuai visibility.
- Reimbursements: `title`, `category`, `expense_date`/`date` tidak
  masa depan, `amount` checked 1..1000000000, `description`,
  `status`, evidence attachment. Diri sendiri, atau owner/HR atas nama karyawan approved;
  update pemilik pending atau owner/HR sebelum dibayar.
- Assets: `code`, `name`/`title`, `category`, `serial_number`/`serial`,
  `condition=baik|rusak_ringan|rusak_berat|hilang`,
  `status=available|maintenance|retired` saat create, `notes`,
  attachment. Status `borrowed` hanya lewat loan. Create/update
  manager ke atas, delete owner/HR.
- Asset loans: generic create `POST /api/hr/asset-loans` menerima
  `asset_id` di body; kanonik `POST /api/assets/{id}/borrow`.
  Field `borrower_id`/`user_id`/`employee_id`, `borrowed_at`,
  `due_at`, `returned_at`, `condition`/`condition_out`/
  `condition_in`, `notes`, attachment. Karyawan pinjam sendiri;
  owner/HR meminjamkan ke karyawan terpilih; atasan hanya bawahan/
  anggota divisi yang berhak. Tanggal pinjam/kembali tidak masa
  depan dan urutan tanggal divalidasi. List peminjaman scoped.
- Surveys: `title`, `description`, `is_anonymous`/`anonymous`,
  `starts_at`/`start_at`/`start_date`, `ends_at`/`end_at`/`end_date`,
  `questions`, `status`, attachment. Pertanyaan 1-100, teks wajib,
  tipe `text|choice|multiple_choice|scale|rating|yes_no`; pilihan
  wajib `options` 1-20 string tidak kosong. Create/update owner/HR atau manager pembuat dalam scope.
  Non-admin hanya survei active dalam rentang tanggal.
- WFH: `start_date`, `end_date`, `reason`, `location_note`/`location`,
  `status`, attachment. Hanya diri sendiri; overlap pending/disetujui
  ditolak; update pemilik pending/atasan penilai/owner/HR dengan cek
  overlap selain baris sendiri.
- Overtime manual: `date`, `start_time`, `end_time`, `reason`,
  `status`, attachment. Hanya diri sendiri. Ini pengajuan resmi
  `overtimes`.
- Overtime sessions: start/finish `reason`, lokasi, selfie/wajah/
  device existing, attachment purpose `overtime-session`. Ini absen
  lembur terpisah; finish membuat baris `overtimes`
  `source=overtime_session` dan lampiran finish dipasang ke sesi
  serta baris resmi terkait. Finish idempotent lama tidak menerima
  lampiran baru tanpa verifikasi ulang.
- Leave: `type=izin|sakit|cuti`, `start_date`, `end_date`, `reason`,
  attachment. Diri sendiri, atau owner/HR atas nama karyawan approved; generic/canonical
  list/detail/update/decide `leave` memakai data yang sama, update
  pemilik pending atau owner/HR.
- Payslips: `user_id`/`employee_id`/`owner_id`, `period=YYYY-MM`,
  `components` atau bruto/potongan panel, `status=draft|published|paid`
  (`issued` alias published), `pay_date`, attachment HR. Total
  checked server. Upsert/update tanpa attachment mempertahankan
  lampiran lama; clear eksplisit mengosongkan.

### Penyelesaian field v0.2.3 (kontrak final handler)

Aturan umum: field klien yang dikenal tidak diabaikan diam-diam.
Alias bersamaan wajib bernilai sama atau ditolak 422; kunci absen
pada update mempertahankan nilai lama, `null`/kosong eksplisit
mengosongkan field yang memang boleh kosong. Status awal yang
melompati workflow ditolak; transisi status edit tidak sah
ditolak 409/422, bukan disimpan. Create atas nama karyawan lain
hanya owner/HR dan target wajib akun `approved`.

- Divisi: `status=active|inactive` create/update, partial update
  mempertahankan status; presenter `status` + `status_label`,
  options memuat status divisi.
- WFH: `office_id` kantor asal divalidasi kantor nyata dan
  disimpan (absen preserve, null kosongkan). Owner/HR boleh
  membuatkan untuk karyawan approved; overlap dan notifikasi
  penilai memakai karyawan target. Rentang create dan update sama
  maksimal 31 hari. Edit status hanya `pending->disetujui|ditolak`
  oleh penilai berhak; koreksi status akhir hanya owner/HR
  (`disetujui->pending|ditolak`, `ditolak->pending`). Ganti pemilik
  hanya owner/HR saat pending ke target approved.
- Tugas: `target_type=self|employee|subordinate|division` wajib
  konsisten dengan `assignee_id`/`division_id`. Deadline menerima
  `deadline|due_date|due_at` tanggal/datetime plus
  `deadline_time|due_time` `HH:MM`; datetime dashboard dipertahankan
  utuh, tanggal+jam Android digabung. Presenter selalu memuat
  `target_type`, `due_at`, `deadline_date`, `deadline_time`.
  Status awal hanya `todo|in_progress`; `progress_percent` slider
  dihormati: 0 mempertahankan status eksplisit, >0 menjadi
  `in_progress`, 100 menjadi `submitted`. Edit status/progress
  konsisten; `done|revision` hanya review dari `submitted` oleh
  pemberi/atasan/owner/HR.
- Progress: owner/HR boleh mencatat atas nama `reporter`
  (`user_id|reporter_id|employee_id`) yang merupakan assignee atau
  anggota divisi tugas; audit membedakan aktor dan pelapor.
  Status awal `in_progress|submitted` (`pending` alias submitted).
  Edit hanya `in_progress<->submitted` oleh pelapor/owner/HR dan
  `submitted->disetujui|ditolak` oleh owner/HR; pelapor/tugas tidak
  bisa diganti lewat edit. Route generik `POST /api/hr/progress`
  dengan `task_id` sama dengan `POST /api/tasks/{id}/progress`.
- Pengumuman: jadwal `publish_at|published_at|scheduled_at` dan
  `expires_at` menerima tanggal/datetime; urutan terbit/kedaluwarsa
  dibandingkan sebagai datetime (tanggal kedaluwarsa berlaku sampai
  akhir hari itu). Manager pembuat boleh publish/archive/pin/unpin
  pengumumannya sendiri dalam scope audiensnya; owner/HR semua.
  Publish yang jadwalnya sudah tiba menotifikasi audiens.
  Audiens `all` hanya owner/HR; `division`/`office` wajib relasi
  nyata dalam scope manager.
- Dokumen: berkas wajib saat create (tidak ada dokumen teks-saja).
  Masa berlaku `valid_from|effective_date|effective_at|issued_at`
  dan `expires_at|valid_until` granularitas tanggal. Visibilitas
  `private|division|company` (alias lama `hr->private`,
  `all->company`); error menyebut tiga nilai itu. Visibilitas
  `division` menyimpan snapshot `division_id`: pilihan eksplisit
  dashboard yang valid, atau divisi pemilik saat dibuat; snapshot
  tidak ikut berpindah saat pemilik pindah divisi, dan dikosongkan
  saat visibilitas bukan division. Baca/unduh: private pemilik +
  owner/HR; division pemilik + owner/HR + anggota divisi snapshot;
  company semua karyawan masuk. Company hanya diterbitkan owner/HR.
- Reimbursement: `payment_method=transfer|cash|ewallet|payroll`
  divalidasi dan disimpan create/update/pay; presenter
  `payment_method_label`, `paid_at`/`paid_date`, `is_paid`, pembayar,
  dan bukti pembayaran. Owner/HR boleh membuatkan untuk karyawan
  approved; status awal selalu `pending`. Edit status hanya transisi
  sah owner/HR; `paid` hanya lewat aksi pay. Aksi pay menerima
  `paid_at|pay_date` tanggal/datetime, `payment_method`, `note`, dan
  bukti pembayaran `payment_proof_*` (alias generik `attachment_*`)
  yang disimpan terpisah dan tidak menimpa bukti struk.
- Aset: `location` disimpan create/update. Create/edit/maintenance
  manager/owner/HR; hapus owner/HR. Kondisi menerima alias lama
  `cukup->rusak_ringan`, `rusak->rusak_berat`. Status `borrowed`
  tidak bisa diubah manual. Pinjam menerima
  `due_at|due_date|return_date` (rencana kembali) yang konsisten;
  manager hanya meminjamkan ke bawahan/anggota divisi berhak,
  karyawan hanya diri sendiri, target approved. Presenter aset dan
  peminjaman memuat `loan_id`/`active_loan_id` stabil,
  `borrowed_at`, `due_at`, foto serah terima `handover_*`, dan bukti
  kembali `return_attachment_*`. Pengembalian lewat
  `POST /api/asset-loans/{id}/return` maupun aksi dashboard
  `POST /api/hr/assets/{id}/return` memakai handler yang sama:
  `returned_at|return_date`, `condition_in|condition`, `note|notes`
  (ditambahkan ke catatan peminjaman), dan bukti kembali
  `return_attachment_*` (alias `attachment_*`) terpisah dari foto
  serah terima. Peminjam, manager atasannya, atau owner/HR boleh
  mengembalikan.
- Absen lembur terpisah: start menerima rencana
  `planned_date|date`, `planned_start_time|start_time`,
  `planned_end_time|end_time` (`HH:MM`, selesai setelah mulai), dan
  `location_note|location`; finish menerima field yang sama untuk
  memperbarui rencana (absen mempertahankan rencana start) plus
  `note` selesai yang ditambahkan ke alasan sesi. Rencana tidak
  mengganti timestamp server, GPS, selfie, wajah, atau device.
  Lampiran finish mengganti lampiran sesi hanya bila dikirim.
- Tukar shift: `reason` wajib 3-1000 karakter. Alias tujuan
  `target_user_id|coworker_id|target_id|colleague_id` dan tanggal
  `date|swap_date` wajib konsisten; rekan tujuan wajib approved.
  Lampiran opsional purpose `shift-swap` disimpan ke pengajuan;
  presenter `attachment_url/name/mime/size` + `has_attachment` hanya
  tampil pada baris yang berhak dilihat pengaju/rekan/approver.
- Survei: create/edit/activate/close manager pembuat atau owner/HR;
  hapus owner/HR; respons hanya pembuat manager/owner/HR.
  Pertanyaan dinormalisasi server: tipe
  `text|choice|multiple_choice|scale|rating|yes_no` (alias
  `multiple->multiple_choice`), `required` default true, pilihan
  2-20 opsi unik, rentang scale/rating default 1-5. Jawaban
  divalidasi terhadap pertanyaan tersimpan: key boleh `id`
  pertanyaan, index string, atau teks pertanyaan persis (klien
  Android, termasuk teks panjang); bentuk array
  `[{question_id|id|index|question|text, answer|value}]` diterima;
  `answer` ringkasan lama diterima untuk survei satu pertanyaan.
  Choice wajib salah satu opsi; multiple_choice array subset opsi
  (string tunggal lama diterima); scale/rating integer dalam
  rentang; yes_no bool atau `ya|tidak|yes|no|true|false`; teks
  maksimal 2000 karakter; kunci asing ditolak. Lampiran respons
  purpose `survey` disimpan; survei anonim tidak menyimpan
  `user_id` dan presenter respons tidak memuat identitas/lampiran
  pemilik.
- Slip gaji: aksi pay menyimpan `pay_date|paid_at` bila dikirim dan
  mempertahankan tanggal lama bila absen; hanya slip `published`
  yang bisa dibayar, pay ulang idempotent boleh memperbarui tanggal.
  Edit status hanya `draft->published->paid`. `components` bersama
  `gross_amount|deduction_amount` eksplisit wajib sama totalnya.
  Partial edit mempertahankan status/pay_date lama.
- Kategori lama dashboard/Android dinormalisasi ke kategori
  kanonik terdekat; kategori yang tidak dikenal ditolak 422.


### Dedup kontrak menu

- Payroll ringkasan dan payslips bukan data sama: payroll adalah
  ringkasan terkunci existing; payslips adalah slip per periode
  dengan komponen dan gerbang PIN + wajah. Jangan memakai field
  nominal payroll sebagai pengganti unlock slip.
- `overtime` adalah pengajuan lembur manual/baris resmi.
  `overtime-sessions` adalah absen lembur start/finish.
  `overtime-attendance` adalah alias lama: create lama memetakan ke
  pengajuan manual, list/detail/decide memetakan ke sesi. Klien baru
  wajib memakai nama jelas `overtime` atau `overtime-sessions`.
- Approval generik dan kanonik memakai handler yang sama untuk WFH,
  tasks/progress review, reimbursements, overtime manual, dan
  overtime sessions. Resource tanpa approval mengembalikan 422.
- Report/progress generik dan task-progress adalah data laporan yang
  sama; tanpa `task_id` server membuat tugas diri sendiri terhubung.

### Chat backend/XMPP

`GET /api/chat/token` dan alias `/api/xmpp/token` mengembalikan JWT,
JID, domain, websocket/MUC, `upload_url=/api/uploads`,
`upload_purpose=chat`, `upload_max_bytes`, dan
`dedup {stanza_id_required:true, origin_id_recommended:true}`.
Lampiran chat: upload purpose `chat`, lalu kirim URL bertanda tangan
hasilnya sebagai isi/attachment stanza. `GET /api/chat/contacts` dan
alias `/api/xmpp/contacts`: `contacts` tidak termasuk diri sendiri
(diri ada di `me`, kontak `is_self:false`), grup perusahaan untuk
semua, grup divisi hanya divisi sendiri/dipimpin kecuali owner/HR
semua divisi. Backend token/kontak tidak meng-echo pesan; dedup echo
aktual tetap wajib di klien XMPP dengan stanza id/origin-id unik dan
mengabaikan echo MAM/karbon ber-id sama. Bundle deploy ejabberd tidak
diubah di jalur backend ini.
### Workflow persetujuan bertingkat

- Jenis yang memakai alur: `leave`, `overtime`, `wfh`,
  `reimbursement`, `attendance` (absensi luar jam), `shift-swap`
  (mulai sesudah rekan menerima), `overtime-session`. Ganti wajah
  tetap satu tingkat owner/HR.
- Definisi per jenis dikonfigurasi owner/HR:
  `GET api/workflow/definitions`,
  `PUT|POST api/workflow/definitions/{kind}` dengan
  `{name, mode, is_active, steps:[...]}`. Mode `sequential`
  (berurutan), `parallel_all` (semua harus menyetujui),
  `parallel_any` (satu persetujuan cukup). Langkah:
  `approver_type` `supervisor|division_head|role|user`,
  `approver_role`, `approver_user_id`, syarat
  `condition_min_amount`/`condition_min_days`, `sla_hours`, dan
  eskalasi `escalate_to_role`/`escalate_to_user_id`. Maksimal 10
  langkah. Definisi bawaan di-seed sekali saat tabel kosong
  (cuti: atasan -> manajer bila >=3 hari -> HR; reimbursement:
  atasan -> HR -> owner bila >= Rp5 juta; WFH: atasan -> HR bila
  >=5 hari; lainnya atasan dengan eskalasi).
- Alur dimulai otomatis saat pengajuan dibuat; langkah yang
  syaratnya tidak terpenuhi atau peninjau-nya tidak ter-resolve
  (atasan kosong, peninjau = pemohon, tidak ada pemegang role
  selain pemohon, orang yang sama dua kali) dilewati. Bila tidak
  ada langkah tersisa / definisi nonaktif / pengajuan lama tanpa
  instance, keputusan memakai aturan satu tingkat lama.
- Keputusan tetap lewat endpoint persetujuan masing-masing jenis.
  Hanya peninjau giliran sekarang (atau delegasinya) yang boleh
  memutuskan; yang belum giliran menerima 403
  `workflow_waiting` dengan label tahap. Persetujuan tahap tengah
  mengembalikan `status:"pending"` + `workflow` (pengajuan belum
  final); tahap terakhir menerapkan keputusan final. Penolakan di
  tahap mana pun final ditolak. Pemohon tidak pernah memutuskan
  pengajuannya sendiri di alur.
- Item persetujuan/HR membawa `workflow` (timeline langkah:
  nama+jabatan+NIK peninjau, status, `due_at`, keputusan,
  `on_behalf_of_name`, eskalasi) dan `workflow_label` mis.
  "Tahap 1 dari 2 · Menunggu HR"; `can_approve` mengikuti giliran.
  Antrean persetujuan hanya menampilkan giliran aktor.
- `GET api/workflow/instances?status=pending`,
  `GET api/workflow/my-tasks`,
  `GET api/workflow/instance?kind=&subject_id=`.
- Delegasi: `GET|POST api/workflow/delegations`
  `{delegate_id, starts_at, ends_at, reason}` (tanggal WIB
  inklusif, maks 90 hari; owner/HR boleh `delegator_id` orang
  lain), `POST api/workflow/delegations/{id}/delete`. Penerima
  delegasi aktif boleh melihat antrean dan memutuskan atas nama
  pemberi; jejaknya tercatat `on_behalf_of_name`.
- Eskalasi SLA: langkah pending melewati `due_at` diteruskan ke
  tujuan eskalasi langkahnya (sekali per tugas), dijalankan
  scheduler tick, saat daftar persetujuan dibaca, atau manual
  `POST api/workflow/escalate-due` (owner/HR).
- Audit: `workflow.started`, `workflow.step_approved`,
  `workflow.step_rejected`, `workflow.completed`,
  `workflow.escalated`, `workflow.definition_saved`,
  `workflow.delegation_created`, `workflow.delegation_revoked`.

### v0.2.4 — Lifecycle karyawan, ownership, CSRF, label orang

- Lifecycle (tanpa payroll PPh 21/BPJS/THR — dicatat saja):
  `GET|POST /api/admin/employees/{id}/lifecycle` (owner/HR),
  `POST /api/admin/employees/{id}/lifecycle/events`
  `{event_type, effective_date, from_value?, to_value?, note?}`
  (onboarding, probation_passed, promotion, mutation, demotion,
  salary_change, contract_renewal, contract_end, resignation,
  retirement, termination, rehire, warning; peristiwa keluar/
  masuk menyelaraskan `employment_status` + `resign_date`),
  `POST /api/admin/employees/{id}/family|education` dan
  `.../family/{fid}/delete`, `.../education/{eid}/delete`.
  Karyawan: `GET /api/me/lifecycle`, `POST /api/me/family`,
  `POST /api/me/family/{fid}/delete`, `POST /api/me/education`,
  `POST /api/me/education/{eid}/delete` — hanya data sendiri.
  Payload `{employee, family, education, events}`; employee
  memuat identitas (nik KTP, tempat/tanggal lahir, jenis
  kelamin, status perkawinan, agama), `join_date`,
  `employment_type` (pkwt/pkwtt/harian_lepas/magang),
  `contract_start/end`, `probation_end`, `resign_date`,
  `employment_status` (probation/aktif/nonaktif/resign/
  pensiun/phk). Tidak ada field pajak/BPJS/bank/PTKP dan tidak
  ada endpoint `/api/admin/payroll/*`.
- Ownership Layanan Karyawan ditegakkan di backend: karyawan
  biasa hanya melihat/mengubah datanya sendiri (WFH,
  reimbursement, izin, lembur, dokumen privat, slip, tugas,
  progress, pinjaman aset, lifecycle); supervisor bawahan
  langsung + divisi yang dipimpin, manager anggota divisinya,
  owner/HR semua. Detail/ubah/putuskan data orang lain 403/404,
  daftar (termasuk filter `user_id` orang lain) tidak memuat
  data orang lain. Membuat data atas nama orang lain hanya
  owner/HR. Delegasi workflow hanya dari peninjau
  (atasan/HR/owner).
- CSRF mutasi cookie dashboard: header `X-XSRF-TOKEN` cocok
  cookie `XSRF-TOKEN` sesudah normalisasi percent-encoding,
  atau `X-CSRF-TOKEN`/`X-XSRF-TOKEN` sama token sesi hasil
  dekripsi cookie, atau `Sec-Fetch-Site`
  same-origin/same-site/none, atau Origin/Referer se-host /
  se-domain terdaftar dengan Host, `X-Forwarded-Host`,
  `APP_URL`, atau `TRUSTED_HOSTS`. Token salah dari situs lain
  tetap 403 `csrf_mismatch`. Host produksi
  `neza-workforce.nurqalam.my.id` dan
  `api-neza-workforce.nurqalam.my.id` terpercaya bawaan;
  tambah host lain lewat env `TRUSTED_HOSTS` (pisah koma).
- Label orang: item HR membawa `{prefix}_name`,
  `{prefix}_position`, `{prefix}_employee_number`,
  `{prefix}_nik` (alias nomor induk karyawan, bukan NIK KTP),
  dan `{prefix}_label` ("Nama (Jabatan) · EMP-2027-0001")
  untuk owner/employee/user, assignee, assigned_by/assigner,
  reviewer, approver, decided_by, borrower, created_by/creator,
  paid_by/payer, reporter, actor, supervisor, head, handover,
  requester, target — bukan ID mentah saja.
- Health/system status melaporkan `version: "0.2.4"`.
