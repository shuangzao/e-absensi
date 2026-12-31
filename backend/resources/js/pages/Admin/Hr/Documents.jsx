import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

// Backend documents_create wajib attachment_base64 ATAU description
// (form lama mengirim "notes" sehingga selalu 422). Status/formal
// tidak ada di skema dokumen backend, jadi tidak ditampilkan/dikirim.
// Persetujuan dokumen juga tidak ada di backend (hr_decide menolak
// resource ini), jadi tidak ada tombol setujui/tolak palsu.
const CATEGORIES = [
    ['ktp', 'KTP'], ['kk', 'Kartu Keluarga'], ['ijazah', 'Ijazah'],
    ['kontrak', 'Kontrak kerja'], ['sertifikat', 'Sertifikat'],
    ['npwp', 'NPWP'], ['umum', 'Umum'], ['lainnya', 'Lainnya'],
];

export default function Documents() {
    return (
        <HrResourcePage
            resource="documents"
            title="Dokumen"
            sub="Dokumen karyawan: berkas privat, kategori, dan masa berlaku."
            createRoles={['owner', 'hr']}
            editRoles={['owner', 'hr']}
            deleteRoles={['owner', 'hr']}
            createLabel="+ Dokumen baru"
            columns={[
                { key: ['title', 'filename'], label: 'Dokumen' },
                { key: 'employee_name', label: 'Karyawan' },
                { key: 'category', label: 'Kategori',
                  render: (row, v) => CATEGORIES.find(([c]) => c === v)?.[1] ?? v ?? '-' },
                { key: 'filename', label: 'Nama berkas' },
                { key: 'expires_at', label: 'Berlaku s.d.', type: 'date' },
                { key: 'created_at', label: 'Diunggah', type: 'datetime' },
            ]}
            fields={[
                { name: 'title', label: 'Nama dokumen', required: true },
                { name: 'user_id', label: 'Karyawan pemilik', type: 'employee',
                  required: true, modes: ['create'], emptyLabel: '— pilih karyawan —' },
                { name: 'category', label: 'Kategori', type: 'select',
                  options: CATEGORIES, default: 'lainnya' },
                { name: 'attachment', label: 'Berkas dokumen (PDF/DOCX/JPG/PNG/WebP)',
                  type: 'file', modes: ['create'],
                  accept: '.pdf,.docx,.jpg,.jpeg,.png,.webp',
                  hint: 'Tanpa berkas, keterangan di bawah wajib diisi dan disimpan sebagai dokumen teks.' },
                { name: 'description', label: 'Keterangan', type: 'textarea', rows: 4,
                  requiredUnless: 'attachment',
                  hint: 'Wajib bila tidak ada berkas yang diunggah.' },
                { name: 'expires_at', label: 'Berlaku sampai', type: 'date' },
            ]}
            detailExtra={(row) => {
                const url = row.download_url ?? row.file_url
                    ?? (row.id ? `/api/documents/${row.id}/download` : null);
                return url ? (
                    <p><a className="hr-link" href={url} target="_blank" rel="noreferrer">Unduh berkas dokumen</a></p>
                ) : <p className="empty">Berkas belum terlampir pada data ini.</p>;
            }}
        />
    );
}
