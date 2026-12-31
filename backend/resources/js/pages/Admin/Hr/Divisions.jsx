import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

const STATUSES = [['active', 'Aktif'], ['inactive', 'Nonaktif']];

export default function Divisions() {
    return (
        <HrResourcePage
            resource="divisions"
            title="Divisi"
            sub="Struktur divisi perusahaan: kepala divisi, anggota, dan status aktif."
            statuses={STATUSES}
            columns={[
                { key: 'name', label: 'Nama divisi' },
                { key: ['code', 'slug'], label: 'Kode' },
                { key: ['head_name', 'leader_name', 'manager_name'], label: 'Kepala divisi' },
                { key: ['member_count', 'members_count'], label: 'Anggota' },
                { key: 'description', label: 'Deskripsi' },
                { key: 'status', label: 'Status', type: 'status' },
            ]}
            fields={[
                { name: 'name', label: 'Nama divisi', required: true, placeholder: 'mis. Operasional' },
                { name: 'code', label: 'Kode', placeholder: 'mis. OPS' },
                { name: 'head_id', label: 'ID karyawan kepala divisi', type: 'number', min: 0,
                  hint: 'Kosongkan bila belum ditentukan.' },
                { name: 'description', label: 'Deskripsi', type: 'textarea', rows: 3 },
                { name: 'status', label: 'Status', type: 'select', options: STATUSES, default: 'active' },
            ]}
        />
    );
}
