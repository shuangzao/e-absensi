# Checklist Backend v0.2.0

Status backend saja (Android + panel admin + deploy ejabberd worker
lain). Semua endpoint di bawah terdaftar di `backend/src/routes/api.rs`
dan memakai ORM/query builder bawaan Laravel-Rust; SQL mentah hanya
di migrasi `2026_12_31_000025_v020_hr_suite.rs` (backfill divisi +
indeks unik parsial, diberi komentar alasan).

## Selesai di backend

- [x] Chat ejabberd: `GET /api/chat/token` JWT HS256 (ring HMAC +
  base64url yang sudah ada), secret `XMPP_JWT_SECRET` fallback
  `APP_KEY`, JID `user-{id}@{XMPP_DOMAIN}`, info websocket/MUC;
  `GET /api/chat/contacts` karyawan approved + grup divisi/perusahaan.
- [x] WFH: pengajuan + approval atasan langsung/atasan divisi/
  owner/HR, status, anti tumpang tindih; absensi hari WFH disetujui
  melewati geofence dan tercatat `work_mode=wfh` (+ flag dashboard).
- [x] Divisi terstruktur (`divisions`, `users.division_id`, atasan
  per divisi, backfill dari teks `division` lama) + RBAC
  owner/hr/manager/supervisor/employee (role lama dipetakan),
  `role_canonical` + `permissions` di JSON pengguna.
- [x] Tugas atasan ke karyawan/divisi (deadline, prioritas, status,
  bukti lampiran), laporan progress karyawan, penilaian atasan
  (rating 1-5) untuk tugas dan laporan.
- [x] Pengumuman (semua/divisi, pinned, kedaluwarsa, notifikasi),
  dokumen karyawan privat (unduh token + pemilik/owner/HR, audit),
  reimbursement bukti struk didukung + `has_evidence` (tidak wajib:
  form Android belum punya pemilih berkas) + approval + status
  bayar, aset +
  peminjaman/pengembalian + tanda terlambat, survei + respons
  anonim sungguhan (user_id tidak disimpan).
- [x] Slip gaji per periode komponen JSON (total server), daftar
  metadata saja, unlock/download wajib PIN wajah + verifikasi
  wajah, PDF dibuat server, audit unlock/download.
- [x] Absen lembur terpisah start/finish selfie+lokasi+wajah+
  perangkat, baris lembur resmi tarif gaji/173, approval atasan
  disamakan ke baris lembur agar payroll konsisten.
- [x] Jejak audit `audit_logs` untuk approval lama dan semua
  keputusan/operasi v0.2.0; `decision_label`
  "Disetujui oleh Nama (Jabatan)".
- [x] Session manager: daftar sesi, rotasi token, revoke satu/
  semua, logout, token tercabut ditolak, `last_seen_at`, expiry
  30 hari dan ikatan perangkat existing dipertahankan.
- [x] Queue tabel `jobs` + scheduler tick internal
  (`X-Scheduler-Secret`/token owner) dengan pemeliharaan nyata
  (token kedaluwarsa, survei lewat tanggal, laporan terlambat),
  logging JSON terstruktur stdout (+ berkas opsional), backup
  SQLite owner (+ daftar + sha256), health/status diperluas,
  HSTS hanya bila `X-Forwarded-Proto: https`, header keamanan JSON.
- [x] Wajah formal: enrollment menolak flag tidak formal/tanpa
  flag (`formal_attire_required`), ringkasan cek disimpan,
  `formal_verified` di status wajah. Flag tunggal Android
  `formal`/`formal_face` diterima selain `formal_checks` rinci.
- [x] Kontrak generik Android + panel admin: alias
  `GET /api/xmpp/token|contacts`, `GET/POST /api/hr/{resource}`,
  `POST /api/hr/{resource}/{id}/approve|reject`,
  `POST /api/hr/{resource}/{id}` (ubah),
  `POST /api/hr/{resource}/{id}/{action}` (hapus + aksi khusus),
  `GET /api/payslips/{id}/pdf?unlock_token=` (token 10 menit
  terikat sesi sesudah unlock PIN+wajah). Panel admin memakai
  cookie sesi admin yang sama (owner/HR saja). Pengumuman
  draft/published/archived.

## Jujur belum / batasan

- [ ] Deploy ejabberd + room MUC + arsip chat: worker lain. Backend
  hanya token/kontak/grup; chat belum terbukti end-to-end.
- [ ] HTTPS live: belum. Backend siap di belakang reverse proxy TLS
  (HSTS kondisional), sertifikat/domain urusan deploy.
- [ ] PDF slip gaji tidak terenkripsi/tidak berpassword. Gerbangnya
  PIN + wajah + audit; enkripsi PDF butuh library tambahan.
- [ ] Verifikasi wajah slip gaji: template yang dikirim klien
  dibandingkan server; flag `face_verified`+liveness saja adalah
  klaim klien (dicatat `face_method` di audit), bukan bukti server.
- [ ] Cek pakaian formal ditegakkan dari flag klien (ML Kit di
  Android); server tidak menilai foto pakaian sendiri.
- [ ] Scheduler butuh pemanggil eksternal (cron/systemd timer di
  VPS memanggil tick); tidak ada daemon scheduler di dalam proses.
- [ ] Backup menyalin berkas SQLite + WAL/SHM; untuk konsistensi
  penuh saat beban tulis tinggi, jadwalkan saat sepi atau tambahkan
  checkpoint. Restore belum ada endpoint (manual dari berkas).
- [ ] Halaman panel admin HR + layar Android dibuat worker lain;
  backend menyediakan API generik + kanoniknya, belum terverifikasi
  visual di browser/HP dari backend saja.
- [ ] Belum terverifikasi di HP Android / VPS production dari
  backend saja; tes unit + integrasi lokal di bawah.

## Env baru

| Env | Wajib | Keterangan |
| --- | --- | --- |
| `XMPP_JWT_SECRET` | untuk chat | Secret JWT ejabberd (fallback `APP_KEY`), min 16 char, nilai sama di konfigurasi ejabberd |
| `XMPP_DOMAIN` | tidak | Bawaan `chat.e-absensi.local` |
| `XMPP_WEBSOCKET_URL` | tidak | Bawaan `wss://{XMPP_DOMAIN}/ws` |
| `XMPP_MUC_DOMAIN` | tidak | Bawaan `conference.{XMPP_DOMAIN}` |
| `SCHEDULER_SECRET` | untuk cron tick | Min 16 char, header `X-Scheduler-Secret` |
| `EABSENSI_LOG_FILE` | tidak | Berkas log JSON tambahan selain stdout |
| `EABSENSI_BACKUP_DIR` | tidak | Bawaan `data/backups` |

## Tes

`cargo test --lib` di `backend/`: **37 passed, 0 failed** (unit
RBAC/audit label/formal/WFH overlap/transisi tugas/total slip/JWT
XMPP/PDF + tes existing). Integrasi HTTP lokal dengan binary debug
+ SQLite sementara lulus dua skrip: alur kanonik (health, login,
chat token/kontak, divisi, register+approve, WFH+approve, tugas+
progress+review, pengumuman, survei anonim, reimbursement+pay,
aset pinjam/kembali, dokumen privat, slip gaji PIN+wajah+PDF,
rotasi sesi, audit, job+scheduler tick, backup sha256, status
sistem) dan kontrak generik (`api/xmpp/*`, `api/hr/*` buat/daftar/
approve, progress tanpa task, slip dari bruto/potongan, unlock
token + PDF GET + token salah 403, audit generik, draf pengumuman
tidak terlihat karyawan sampai publish).
