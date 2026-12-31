# Deploy E-Absensi v0.2.0 — Admin HR (Astryx) + Infrastruktur

Dokumen ini untuk worker/operator. **Belum ada yang dideploy** dari
bundle ini; installer tidak dijalankan di sandbox/VPS oleh penulisnya.

## 1. Panel admin HR

- UI: **Astryx `@astryxdesign/core` 0.7.36** (MIT, dipin exact di
  `backend/package.json`, peer `@stylexjs/stylex` 0.19.0), React 19,
  Inertia. `AppShell` + `SideNav` (drawer mobile otomatis di bawah
  breakpoint `md`) + `TopNav`, tema `defineTheme({ name: 'e-absensi' })`
  mode terang, CSS `reset.css` lalu `astryx.css` lalu `app.css`.
- Halaman Inertia terpisah `Admin/Hr/{Divisions,Tasks,Announcements,
  Documents,Reimbursements,Assets,Surveys,Payslips,Wfh,Audit}` di rute
  **`/admin/hr/{divisions,tasks,announcements,documents,reimbursements,
  assets,surveys,payslips,wfh,audit}`** — backend wajib mendaftarkan
  rute web ini (render Inertia) dengan guard sesi admin yang sama.
- Mesin bersama `resources/js/components/hr/HrResourcePage.jsx`:
  pencarian (debounce), filter status, chip hitungan status,
  pagination + pilihan ukuran halaman, skeleton, toast, sheet
  (Drawer) buat/ubah/detail, dialog konfirmasi approval dengan
  catatan, bulk approve/reject (Reimbursement, WFH), aksi khusus
  per halaman (terbitkan pengumuman, pinjamkan aset dengan pilihan
  peminjam/kembalikan, aktifkan/tutup survei, terbitkan/bayar slip,
  tandai dibayar reimbursement, selesaikan tugas), picker karyawan/
  divisi dari data nyata, unggah berkas dokumen, validasi inline,
  label keputusan "Disetujui oleh Nama (Jabatan)", menu+aksi per
  role (owner/HR/manager/supervisor), token CSRF pada mutasi cookie
  bila backend menyediakannya, dan error server tampil di sheet
  tanpa menutup form.
- Build: `cd backend && npm install && npm run build`
  (chunk per halaman + vendor react/inertia terpisah; hasil di
  `backend/public/build`, aset `.gz`/`.br` pra-kompresi di samping
  berkas asli untuk gzip_static/brotli_static nginx).
  Tes kontrak panel: `npm run test:contract`.

### Kontrak API HR (backend worker)

Auth: cookie sesi admin panel yang sama (`credentials: same-origin`).

| Method | Path | Keterangan |
|---|---|---|
| GET | `/api/hr/{resource}?search=&status=&page=&per_page=` | `{data:[...], meta:{total,page,per_page,total_pages,status_counts?}}`; audit memakai `?action=` |
| POST | `/api/hr/{resource}` | buat |
| POST | `/api/hr/{resource}/{id}` | ubah (pola POST existing) |
| POST | `/api/hr/{resource}/{id}/approve` · `/reject` | body `{note?}` |
| POST | `/api/hr/{resource}/{id}/delete` | hapus |
| POST | `/api/hr/{resource}/{id}/{action}` | `complete`, `publish`, `pin`, `unpin`, `pay`, `loan`, `return`, `maintenance`, `activate`, `close`, `issue`, `pdf` |

Resource: `divisions tasks announcements documents reimbursements
assets surveys payslips wfh audit`.

Enum status panel sama persis dengan backend: persetujuan
`pending/disetujui/ditolak` (+`paid` reimbursement), slip
`draft/issued(=published)/paid`, pengumuman `draft/published/
archived` audiens hanya `all/division`, tugas `todo/in_progress/
submitted/done`. Dokumen dibuat dengan `attachment_*` atau
`description`; edit slip mengirim `id`; peminjaman aset mengirim
`user_id` peminjam terpilih.

Perilaku UI bila API belum ada: 404/501 → empty state jujur
"API HR belum tersedia" (tanpa data mock); 401/403 → pesan akses;
error lain → pesan server + tombol coba lagi.

Dependensi backend yang masih terbuka (panel sudah mengirim payload
benar): cabang `hr_update` untuk wfh/reimbursements/documents,
shared prop Inertia `auth.user` (role) + login panel manager/
supervisor, dan upsert slip yang menghormati `id` serta tidak
menelan error.

## 2. Bundle deploy (`deploy/`)

```
deploy/
  install.sh              installer idempotent Debian/Ubuntu (root)
  backup.sh               SQLite .backup+integrity + uploads/selfies + config + ejabberd + SHA256SUMS
  restore.sh              restore terverifikasi checksum (CONFIRM=1), jaring pengaman pre-restore
  healthcheck.sh          backend/nginx/ejabberd/5280-lokal/scheduler/backup/job-macet/disk + webhook
  scheduler-tick.sh       POST /api/internal/scheduler/tick (X-Scheduler-Secret)
  jobs-unstick.sh         lihat/lepaskan job running yatim (CONFIRM=1)
  certbot-https.sh        HTTPS Let's Encrypt (manual) + hook sertifikat ejabberd
  certbot-deploy-hook.sh  salin sertifikat perpanjangan ke /etc/ejabberd/certs
  env.example             contoh /etc/e-absensi/e-absensi.env (nama env yang dibaca backend)
  nginx/e-absensi.conf.template    satu pintu + gzip/CSP/cache aset/upload chat/rate-limit login
  ejabberd/ejabberd.yml.template   JWT (jid penuh, JWK)/MAM/MUC/upload/push, 5280 localhost
  systemd/                backend, scheduler+timer, backup+timer, health+timer (tanpa queue worker)
  NOTICE-GPLv2.md         pemberitahuan lisensi ejabberd + source offer 3 tahun
```

### Urutan deploy di server tujuan

1. DNS `DOMAIN` dan `CHAT_DOMAIN` menunjuk server; port 80 terbuka.
2. Build backend + admin di mesin build; salin biner dan
   `backend/public/build` ke server.
3. Jalankan installer (idempotent, aman diulang):
   ```bash
   DOMAIN=absensi.example.com CHAT_DOMAIN=chat.example.com \
   BACKEND_BIN=/path/e-absensi-backend \
   ADMIN_BUILD_DIR=/path/public/build \
     sudo bash deploy/install.sh
   ```
   Installer memasang nginx/ejabberd/certbot/sqlite3/redis, membuat
   user `eabsensi`, direktori `/opt/e-absensi`, `/var/lib/e-absensi`,
   `/etc/e-absensi` (env tidak ditimpa; kunci yang kurang —
   `XMPP_DOMAIN/MUC_DOMAIN/WEBSOCKET_URL/JWT_SECRET`,
   `SCHEDULER_SECRET` — ditambahkan dengan secret yang dibuat
   sekali), menurunkan berkas JWK ejabberd dari `XMPP_JWT_SECRET`
   yang sama persis dengan backend, render konfigurasi ejabberd +
   nginx (konfigurasi lama dicadangkan `.bak-*` bila berubah),
   memasang unit systemd, mengaktifkan redis/nginx/ejabberd + timer
   scheduler/backup/health, dan menghapus unit queue lama.
4. Isi `APP_KEY` dan `ADMIN_PASSWORD` di `/etc/e-absensi/e-absensi.env`
   (640, jangan commit), lalu `systemctl start e-absensi`.
5. HTTPS (manual, setelah DNS benar):
   ```bash
   DOMAIN=... CHAT_DOMAIN=... CERTBOT_EMAIL=... \
     sudo bash deploy/certbot-https.sh
   ```
6. Firewall: 80/443 tcp publik; 5222 tcp hanya bila XMPP native
   dipakai; TURN UDP lihat `docs/EJABBERD.md`. Backend 8082 dan
   ejabberd HTTP 5280 hanya localhost di belakang nginx.
7. Verifikasi: `curl -I https://DOMAIN/admin/login`,
   `ejabberdctl status`, `systemctl list-timers 'e-absensi*'`,
   `bash /opt/e-absensi/deploy/healthcheck.sh`.

### Operasional

- Backup harian 02.30 (`e-absensi-backup.timer`), retensi
  `BACKUP_KEEP_DAYS` (bawaan 14) di `/var/backups/e-absensi`,
  dengan `integrity_check` + `SHA256SUMS`. Restore:
  `bash deploy/restore.sh <folder-backup>` untuk memeriksa, lalu
  `CONFIRM=1 bash deploy/restore.sh <folder-backup>` untuk restore
  sungguhan (keadaan sekarang diamankan ke `pre-restore-*`, layanan
  dihentikan/dinyalakan, healthcheck di akhir). Uji restore berkala
  di mesin terpisah.
- Healthcheck tiap 5 menit; kegagalan masuk journal
  (`journalctl -t e-absensi-health`) dan webhook bila
  `HEALTH_WEBHOOK_URL` diisi.
- Scheduler timer tiap 5 menit memanggil endpoint tick backend
  (`POST /api/internal/scheduler/tick`, header `X-Scheduler-Secret`
  dari env); tick memproses job jatuh tempo + pemeliharaan, jadi
  tidak ada queue worker/subcommand terpisah. Job `running` yatim:
  healthcheck menandainya, lepaskan dengan
  `CONFIRM=1 bash deploy/jobs-unstick.sh`.
- Rollback: simpan biner + `public/build` versi sebelumnya; tukar
  berkas, `systemctl restart e-absensi`. Migrasi database tidak
  di-rollback otomatis — backup dulu sebelum upgrade.

## 3. Catatan jujur

- Bundle ini belum dijalankan di server mana pun; `bash -n`, render
  template, penurunan JWK, backup/restore periksa, tick ke server
  lokal, dan jobs-unstick teruji di sandbox, tetapi
  apt/systemd/ejabberd/nginx nyata belum diuji.
- Opsi JWT ejabberd berbeda antar rilis; installer menjalankan
  `ejabberdctl check config` dan berhenti bila ditolak.
