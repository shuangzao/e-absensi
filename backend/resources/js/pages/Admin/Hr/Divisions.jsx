import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

const STATUSES = [['active', 'Aktif'], ['inactive', 'Nonaktif']];

export default function Divisions() {
    return (
        <HrResourcePage
            resource="divisions"
            title="Divisi"
            sub="Struktur divisi perusahaan: kepala divisi, anggota, deskripsi, dan status."
            statuses={STATUSES}
            createRoles={['owner', 'hr']}
            editRoles={['owner', 'hr']}
            deleteRoles={['owner', 'hr']}
            columns={[
                { key: 'name', label: 'Nama divisi' },
                { key: 'code', label: 'Kode' },
                { key: ['supervisor_name', 'head_name'], label: 'Kepala divisi',
                  render: (row, v) => (v
                      ? [v, row.supervisor_position].filter(Boolean).join(' · ')
                      : '-') },
                { key: 'member_count', label: 'Anggota' },
                { key: 'description', label: 'Deskripsi' },
                { key: 'status', label: 'Status', type: 'status' },
            ]}
            fields={[
                { name: 'name', label: 'Nama divisi', required: true, placeholder: 'mis. Operasional' },
                { name: 'code', label: 'Kode', placeholder: 'mis. OPS' },
                // Kepala divisi dipilih dari daftar karyawan (options),
                // tidak pernah ketik ID. Row lama supervisor_id/
                // supervisor_name; head_id/head_name juga dibaca.
                { name: 'supervisor_id', label: 'Kepala divisi', type: 'employee',
                  source: ['supervisor_id', 'head_id'],
                  legacyLabelKeys: ['supervisor_name', 'head_name'],
                  hint: 'Kosongkan hanya bila kepala divisi memang dilepas.' },
                { name: 'description', label: 'Deskripsi', type: 'textarea', rows: 3 },
                { name: 'status', label: 'Status', type: 'select', segmented: true,
                  options: STATUSES, optionsKey: 'statuses',
                  optionsGroup: 'divisions', default: 'active' },
            ]}
        />
    );
}
