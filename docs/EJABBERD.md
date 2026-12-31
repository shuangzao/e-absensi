# ejabberd untuk Chat E-Absensi v0.2.0

Server XMPP terpisah untuk chat internal (1-1, grup divisi, riwayat,
unggahan, push). Template: `deploy/ejabberd/ejabberd.yml.template`,
dirender `deploy/install.sh`. **Belum terpasang di server mana pun**
oleh bundle ini.

## Lisensi

ejabberd berlisensi **GPLv2**; lihat `deploy/NOTICE-GPLv2.md`
(pemberitahuan + penawaran sumber). E-Absensi berbicara ke ejabberd
lewat protokol jaringan, tanpa menggabungkan kode sumbernya.

## Arsitektur satu pintu

```
Aplikasi Android ── WSS https://DOMAIN/xmpp-websocket ── nginx ── ejabberd :5280/websocket
Aplikasi Android ── XMPP STARTTLS CHAT_DOMAIN:5222 ───────────── ejabberd :5222 (opsional)
Backend E-Absensi ── menerbitkan JWT + menjembatani push FCM
```

- nginx mem-proxy `/xmpp-websocket` ke ejabberd HTTP localhost 5280
  (`ejabberd_http_ws`), timeout 3600 detik untuk koneksi panjang.
- `/.well-known/host-meta` mengiklankan endpoint WebSocket.
- Federasi S2S mati (`s2s_access: none`): chat internal saja.
- Registrasi publik mati (`mod_register access: none`).

## Autentikasi JWT

Backend menerbitkan token berumur pendek (disarankan ≤ 1 jam) untuk
karyawan yang sudah login di aplikasi; ejabberd memverifikasi tanda
tangan dengan kunci bersama `/etc/e-absensi/xmpp-jwt.key` (640,
dibuat installer sekali, tidak ditimpa saat install ulang).

Klaim yang diharapkan: `sub` = username XMPP (mis. `user-123`),
`iss` = `e-absensi`, `aud` = `CHAT_DOMAIN`, `exp` wajib.

**Peringatan versi:** nama opsi JWT berbeda antar rilis ejabberd
(template memakai `auth_method: jwt`, `jwt_key`, `jwt_jid_field`).
Installer menjalankan `ejabberdctl check config` dan berhenti bila
konfigurasi ditolak — sesuaikan dengan dokumentasi versi terpasang,
jangan menurunkan ke kata sandi internal lemah. Rotasi kunci berarti
token lama gugur; lakukan di jam sepi dan perbarui backend bersamaan.

## Modul yang diaktifkan

| Modul | Fungsi |
|---|---|
| `mod_mam` | Arsip pesan (riwayat antar perangkat), bawaan `always` |
| `mod_muc` + `mod_muc_admin` | Grup chat divisi/tim, riwayat 100 pesan |
| `mod_http_upload` | Unggahan berkas ≤ 25 MB ke `/var/lib/ejabberd/upload` |
| `mod_push` + `mod_push_keepalive` | Node push; **pengiriman FCM tetap tugas backend** |
| `mod_carboncopy`, `mod_stream_mgmt`, `mod_client_state` | Multi-perangkat & koneksi mobile |
| `mod_offline`, `mod_roster`, `mod_blocking`, `mod_privacy` | Dasar chat |
| `mod_bosh` | Fallback BOSH di `/bosh` (localhost) |

MAM bawaan memakai penyimpanan internal ejabberd (Mnesia). Untuk
skala besar pindahkan ke SQL (`db_type: sql`) dengan perencanaan
migrasi terpisah; backup bundle sudah menyertakan
`ejabberdctl backup`.

## TURN / STUN (panggilan suara-video)

Dua pilihan, pilih satu:

1. **TURN bawaan ejabberd** — aktifkan blok listener UDP 3478 yang
   dikomentari di template (`ejabberd_stun`, `use_turn: true`,
   relay 49152–65535), buka **UDP 3478 + rentang relay** di firewall
   dan panel VPS, sertifikat TLS untuk TURNS bila diperlukan.
2. **coturn eksternal** — jalankan coturn terpisah (UDP 3478, TLS
   5349, relay range yang sama), backend membagikan kredensial TURN
   berumur pendek (`TURN_URLS`/`TURN_SECRET` di env contoh).

Catatan: banyak panel VPS memblokir UDP masuk; uji dari jaringan
seluler nyata sebelum menjanjikan panggilan. Tanpa TURN, panggilan
hanya berhasil di jaringan yang ramah NAT (STUN saja).

## Operasional

- Status: `ejabberdctl status`, konfigurasi: `ejabberdctl check config`.
- Log: journal systemd unit `ejabberd` + `/var/log/ejabberd/`.
- Backup: `deploy/backup.sh` menyertakan dump ejabberd; restore
  dengan `ejabberdctl restore <berkas>` saat layanan berhenti.
- Healthcheck bundle memeriksa `ejabberdctl status` tiap 5 menit.
- Upgrade ejabberd: baca catatan rilis soal opsi JWT/modul, uji
  `check config` di staging, backup dulu.
