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
  (`ejabberd_http_ws`), timeout 3600 detik untuk koneksi panjang,
  dan `/upload` ke `mod_http_upload` di listener yang sama.
  Listener 5280 diikat eksplisit `ip: 127.0.0.1`.
- `/.well-known/host-meta` mengiklankan endpoint WebSocket.
- Federasi S2S mati (`s2s_access: none`): chat internal saja.
- Registrasi publik mati (`mod_register access: none`).

## Autentikasi JWT

Backend menerbitkan token 1 jam untuk karyawan yang sudah login
(`src/services/xmpp.rs`); secret dari env `XMPP_JWT_SECRET`
(fallback `APP_KEY`), domain dari `XMPP_DOMAIN`, URL WebSocket dari
`XMPP_WEBSOCKET_URL`, grup dari `XMPP_MUC_DOMAIN`
(bawaan `conference.<XMPP_DOMAIN>`).

Klaim token: `iss` = `e-absensi`, `aud` = `XMPP_DOMAIN`,
`sub` = `jid` = `user-<id>@<XMPP_DOMAIN>` (JID penuh di keduanya),
`exp` wajib. Konfigurasi ejabberd boleh `jwt_jid_field: "jid"`
(template bundle) atau `"sub"` (server live saat ini) — keduanya
JID penuh yang sama. Terverifikasi 31 Des 2026 di VPS: token asli
`GET /api/chat/token` -> WebSocket `/xmpp-websocket` (nginx ->
127.0.0.1:5280) -> SASL PLAIN `<success/>` -> bind
`user-<id>@chat.e-absensi.local`; token dengan secret salah ditolak
`not-authorized`. Domain live masih `chat.e-absensi.local` (belum
domain publik/TLS), URL WebSocket live `ws://` lewat IP:8082. `jwt_key` menunjuk berkas **JWK JSON**
`/etc/e-absensi/xmpp-jwt.jwk` (640 root:ejabberd) yang diturunkan
installer dari secret yang sama persis:
`{"kty":"oct","k":"<base64url byte UTF-8 secret>","alg":"HS256","use":"sig"}`.
Mengubah `XMPP_JWT_SECRET` wajib menjalankan ulang installer agar
JWK ikut berubah; token lama gugur.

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
| `mod_offline` | Kompatibilitas klien; dengan auth JWT akun tidak ada di DB ejabberd sehingga offline tidak bekerja — riwayat mengandalkan MAM |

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
   5349, relay range yang sama). Catatan jujur: backend saat ini
   belum membaca/membagikan kredensial TURN ke aplikasi, jadi jalur
   ini butuh pekerjaan backend dulu sebelum panggilan bisa dijanjikan.

Catatan: banyak panel VPS memblokir UDP masuk; uji dari jaringan
seluler nyata sebelum menjanjikan panggilan. Tanpa TURN, panggilan
hanya berhasil di jaringan yang ramah NAT (STUN saja).

## Operasional

- Status: `ejabberdctl status`, konfigurasi: `ejabberdctl check config`.
- Log: journal systemd unit `ejabberd` + `/var/log/ejabberd/`.
- Backup: `deploy/backup.sh` menyertakan dump ejabberd; restore
  lewat `deploy/restore.sh` (menangani ejabberd juga).
- Healthcheck bundle memeriksa `ejabberdctl status` tiap 5 menit.
- Upgrade ejabberd: baca catatan rilis soal opsi JWT/modul, uji
  `check config` di staging, backup dulu.
