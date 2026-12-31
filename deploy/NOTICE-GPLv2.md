# Pemberitahuan lisensi ejabberd (GPLv2)

Chat E-Absensi memakai **ejabberd** sebagai server XMPP terpisah.
ejabberd adalah perangkat lunak bebas berlisensi **GNU General Public
License versi 2 (GPLv2)** oleh ProcessOne dan para kontributornya.

- E-Absensi menjalankan ejabberd sebagai proses/layanan terpisah
  (komunikasi lewat jaringan/protokol XMPP dan berkas konfigurasi).
  Kode E-Absensi sendiri tidak menggabungkan kode sumber ejabberd.
- Konfigurasi template di `deploy/ejabberd/` adalah konfigurasi
  operasional, bukan turunan kode ejabberd.
- Teks lengkap GPLv2: https://www.gnu.org/licenses/old-licenses/gpl-2.0.html
  Pada Debian/Ubuntu teks lisensi paket terpasang ada di
  `/usr/share/doc/ejabberd/copyright`.

## Penawaran sumber (source offer, GPLv2 pasal 3)

Bila Anda menerima distribusi yang menyertakan biner ejabberd dari
kami, Anda berhak atas kode sumber lengkap ejabberd versi yang sama
persis dengan biner tersebut, termasuk skrip build-nya, tanpa biaya
selain ongkos distribusi fisik bila ada. Penawaran tertulis ini
berlaku **tiga tahun** sejak distribusi biner yang menyertainya.

Kode sumber tersedia dari:

- Proyek ejabberd: https://github.com/processone/ejabberd
  (tag rilis yang sama dengan versi terpasang, `ejabberdctl --version`)
- Paket sumber Debian/Ubuntu: `apt-get source ejabberd`
  (versi yang sama dengan paket biner yang terpasang)

Bila kedua jalur di atas tidak bisa Anda akses, hubungi distributor
yang memberi Anda biner ini untuk meminta salinan kode sumbernya.

Distributor yang mendistribusikan ulang biner ejabberd wajib
menyertakan teks lisensi GPLv2 dan penawaran sumber ini (atau
memenuhi GPLv2 pasal 3 dengan cara lain yang sah). Installer bundle
ini menyalin dokumen ini ke `/opt/e-absensi/NOTICE-GPLv2.md` agar
pemberitahuan ikut terpasang bersama layanannya.

Dokumen ini pemberitahuan kepatuhan, bukan nasihat hukum.
