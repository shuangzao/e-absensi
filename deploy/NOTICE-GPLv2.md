# Pemberitahuan lisensi ejabberd (GPLv2)

Chat E-Absensi v0.2.0 memakai **ejabberd** sebagai server XMPP terpisah.
ejabberd adalah perangkat lunak bebas berlisensi **GNU General Public
License versi 2 (GPLv2)** oleh ProcessOne dan para kontributornya.

- E-Absensi menjalankan ejabberd sebagai proses/layanan terpisah
  (komunikasi lewat jaringan/protokol XMPP dan berkas konfigurasi).
  Kode E-Absensi sendiri tidak menggabungkan kode sumber ejabberd.
- Konfigurasi template di `deploy/ejabberd/` adalah konfigurasi
  operasional, bukan turunan kode ejabberd.
- **Penawaran sumber (source offer):** bila Anda menerima distribusi
  yang menyertakan biner ejabberd, kode sumber lengkap versi yang sama
  tersedia dari proyek ejabberd di https://github.com/processone/ejabberd
  dan paket sumber Debian (`apt-get source ejabberd`). Distributor wajib
  menyertakan teks lisensi GPLv2 dan penawaran sumber ini sesuai GPLv2
  pasal 3 bila mendistribusikan ulang biner ejabberd.
- Teks lengkap GPLv2: https://www.gnu.org/licenses/old-licenses/gpl-2.0.html

Dokumen ini pemberitahuan kepatuhan, bukan nasihat hukum.
