import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

// Dokumen karyawan: pemilik picker, kategori select, masa berlaku,
// visibilitas, unggah berkas (dropzone -> /api/uploads, hasil
// attachment_url/name/mime/size; attachment_base64 tetap dikirim
// sebagai fallback handler dokumen lama). Persetujuan dokumen
// tidak ada di backend, jadi tidak ada tombol setujui palsu.
const CATEGORIES = [
    ['umum', 'Umum'], ['identitas', 'Identitas'],
    ['kontrak_kerja', 'Kontrak kerja'], ['sertifikat', 'Sertifikat'],
    ['kebijakan', 'Kebijakan perusahaan'], ['surat', 'Surat'],
    ['lainnya', 'Lainnya'],
];
const VISIBILITIES = [
    ['private', 'Pribadi'], ['division', 'Divisi'], ['company', 'Perusahaan'],
];

export default function Documents() {
    return (
        <HrResourcePage
            resource="documents"
            title="Dokumen"
            sub="Dokumen karyawan: pemilik, kategori, masa berlaku, visibilitas, dan berkas privat."
            createRoles={['owner', 'hr']}
            editRoles={['owner', 'hr']}
            deleteRoles={['owner', 'hr']}
            createLabel="+ Dokumen baru"
            filters={[
                { param: 'user_id', label: 'Pemilik', type: 'employee' },
                { param: 'category', label: 'Kategori', type: 'select', options: CATEGORIES,
                  optionsKey: 'categories', optionsGroup: 'documents' },
            ]}
            columns={[
                { key: ['title', 'filename'], label: 'Dokumen' },
                { key: ['owner_name', 'employee_name'], label: 'Pemilik', type: 'person' },
                { key: 'category', label: 'Kategori',
                  render: (row, v) => row.category_label
                      ?? CATEGORIES.find(([c]) => c === v)?.[1] ?? v ?? '-' },
                { key: 'visibility', label: 'Visibilitas',
                  render: (row, v) => row.visibility_label
                      ?? VISIBILITIES.find(([x]) => x === v)?.[1] ?? v ?? '-' },
                { key: 'division_name', label: 'Divisi' },
                { key: 'attachment', label: 'Berkas', type: 'attachment' },
                { key: ['valid_from', 'issued_at'], label: 'Berlaku mulai', type: 'date' },
                { key: ['valid_until', 'expires_at'], label: 'Berlaku s.d.', type: 'date' },
                { key: 'created_at', label: 'Diunggah', type: 'datetime' },
            ]}
            fields={[
                { name: 'title', label: 'Nama dokumen', required: true },
                { name: 'user_id', label: 'Karyawan pemilik', type: 'employee',
                  required: true, source: ['user_id', 'owner_id'],
                  legacyLabelKeys: ['owner_name', 'employee_name'] },
                { name: 'category', label: 'Kategori', type: 'select',
                  options: CATEGORIES, optionsKey: 'categories',
                  optionsGroup: 'documents', default: 'lainnya' },
                { name: 'description', label: 'Deskripsi / keterangan',
                  type: 'textarea', rows: 4 },
                { name: 'valid_from', label: 'Berlaku mulai', type: 'date',
                  source: ['valid_from', 'issued_at'] },
                { name: 'expires_at', label: 'Berlaku sampai / kedaluwarsa',
                  type: 'date', source: ['expires_at', 'valid_until'],
                  validate: (v, values) => (v && values.valid_from
                      && v < values.valid_from
                      ? 'Tanggal kedaluwarsa tidak boleh sebelum berlaku mulai.'
                      : null) },
                { name: 'visibility', label: 'Visibilitas', type: 'select',
                  segmented: true, options: VISIBILITIES,
                  optionsKey: 'document_visibilities', default: 'private',
                  hint: 'Pribadi: hanya pemilik & HR. Divisi: anggota divisi terpilih. Perusahaan: semua karyawan.' },
                { name: 'division_id', label: 'Divisi yang bisa melihat',
                  type: 'division', required: true,
                  legacyLabelKeys: ['division_name'],
                  showWhen: (values) => values.visibility === 'division' },
                { name: 'attachment', label: 'Berkas dokumen (PDF/DOCX/JPG/PNG/WebP)',
                  type: 'file', purpose: 'document', legacyBase64: true,
                  required: true,
                  accept: '.pdf,.docx,.jpg,.jpeg,.png,.webp',
                  hint: 'Seret berkas atau klik untuk memilih; progres unggah tampil di sini.' },
            ]}
            transformPayload={(payload) => ({
                ...payload,
                division_id: payload.visibility === 'division'
                    ? payload.division_id : null,
            })}
        />
    );
}
