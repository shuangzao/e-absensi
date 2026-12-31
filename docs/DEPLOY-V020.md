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
  catatan, bulk approve/reject (Dokumen, Reimbursement, WFH),
  aksi khusus per halaman (terbitkan pengumuman, pinjam/kembalikan
  aset, aktifkan/tutup survei, terbitkan/bayar/PDF slip, tandai
  dibayar reimbursement, selesaikan tugas).
- Build: `cd backend && npm install && npm run build`
  (chunk per halaman; hasil di `backend/public/build`).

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

Perilaku UI bila API belum ada: 404/501 → empty state jujur
"API HR belum tersedia" (tanpa data mock); 401/403 → pesan akses;
error lain → pesan server + tombol coba lagi. Nama kolom UI toleran
terhadap variasi kunci (`employee_name`/`user_name`, `title`/`name`,
`file_path` → `/files/...`, `questions_json`, `components_json`,
`metadata_json`).

## 2. Bundle deploy (`deploy/`)

```
deploy/
  install.sh              installer idempotent Debian/Ubuntu (root)
  backup.sh               SQLite .backup + uploads/selfies + config + ejabberd
  healthcheck.sh          backend/nginx/ejabberd/disk + webhook opsional
  certbot-https.sh        HTTPS Let's Encrypt (manual, tidak otomatis)
  env.example             contoh /etc/e-absensi/e-absensi.env
  nginx/e-absensi.conf.template    satu pintu /api /admin /xmpp-websocket
  ejabberd/ejabberd.yml.template   JWT/MAM/MUC/upload/push
  systemd/                backend, queue, scheduler+timer, backup+timer, health+timer
  NOTICE-GPLv2.md         pemberitahuan lisensi ejabberd + source offer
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
   `/etc/e-absensi` (env tidak ditimpa bila sudah ada), kunci JWT XMPP
   sekali buat, render konfigurasi ejabberd + nginx, memasang unit
   systemd, mengaktifkan redis/nginx/ejabberd + timer scheduler/
   backup/health. Unit queue hanya diaktifkan bila subcommand
   `queue:work` terbukti ada di biner.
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
  `BACKUP_KEEP_DAYS` (bawaan 14) di `/var/backups/e-absensi`.
  Restore: hentikan backend, salin `e-absensi.sqlite`, ekstrak
  `uploads.tar.gz`/`selfies.tar.gz`, `ejabberdctl restore` bila ada,
  nyalakan lagi. Uji restore berkala di mesin terpisah.
- Healthcheck tiap 5 menit; kegagalan masuk journal
  (`journalctl -t e-absensi-health`) dan webhook bila
  `HEALTH_WEBHOOK_URL` diisi.
- Scheduler tiap menit (`schedule:run`), queue worker terpisah.
  **Verifikasi nama subcommand** pada biner terpasang
  (`./e-absensi-backend --help`) sebelum mengaktifkan; unit sudah
  diberi catatan yang sama.
- Rollback: simpan biner + `public/build` versi sebelumnya; tukar
  berkas, `systemctl restart e-absensi`. Migrasi database tidak
  di-rollback otomatis — backup dulu sebelum upgrade.

## 3. Catatan jujur

- Bundle ini belum dijalankan di server mana pun; `bash -n` lolos
  untuk semua script, tetapi apt/systemd/ejabberd nyata belum diuji.
- Opsi JWT ejabberd berbeda antar rilis; installer menjalankan
  `ejabberdctl check config` dan berhenti bila ditolak.
- Panel HR menunggu rute web + `/api/hr/*` dari backend; sampai itu
  ada, halaman menampilkan empty state API-belum-tersedia.
