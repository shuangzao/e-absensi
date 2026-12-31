import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

const STATUSES = [
    ['pending', 'Menunggu verifikasi'], ['verified', 'Terverifikasi'],
    ['rejected', 'Ditolak'], ['expired', 'Kedaluwarsa'],
];
const CATEGORIES = [
    ['ktp', 'KTP'], ['kk', 'Kartu Keluarga'], ['ijazah', 'Ijazah'],
    ['kontrak', 'Kontrak kerja'], ['sertifikat', 'Sertifikat'],
    ['npwp', 'NPWP'], ['lainnya', 'Lainnya'],
];

export default function Documents() {
    return (
        <HrResourcePage
            resource="documents"
            title="Dokumen"
            sub="Dokumen karyawan: verifikasi berkas, masa berlaku, dan kelengkapan formal."
            statuses={STATUSES}
            approval
            bulkApproval
            columns={[
                { key: ['title', 'name', 'filename', 'attachment_name'], label: 'Dokumen' },
                { key: ['employee_name', 'user_name', 'owner_name'], label: 'Karyawan' },
                { key: 'category', label: 'Kategori',
                  render: (row, v) => CATEGORIES.find(([c]) => c === v)?.[1] ?? v ?? '-' },
                { key: 'formal_verified', label: 'Formal terverifikasi', type: 'bool' },
                { key: 'expires_at', label: 'Berlaku s.d.', type: 'date' },
                { key: 'created_at', label: 'Diunggah', type: 'datetime' },
                { key: 'status', label: 'Status', type: 'status' },
            ]}
            fields={[
                { name: 'title', label: 'Nama dokumen', required: true },
                { name: 'user_id', label: 'ID karyawan pemilik', type: 'number', min: 0, required: true },
                { name: 'category', label: 'Kategori', type: 'select', options: CATEGORIES, default: 'lainnya' },
                { name: 'expires_at', label: 'Berlaku sampai', type: 'date' },
                { name: 'notes', label: 'Catatan', type: 'textarea', rows: 3 },
                { name: 'status', label: 'Status', type: 'select', options: STATUSES, default: 'pending' },
            ]}
            detailExtra={(row) => {
                const url = row.file_url ?? (row.file_path ? `/files/${row.file_path}` : null);
                return url ? (
                    <p><a className="hr-link" href={url} target="_blank" rel="noreferrer">Buka berkas dokumen</a></p>
                ) : <p className="empty">Berkas belum terlampir pada data ini.</p>;
            }}
        />
    );
}
