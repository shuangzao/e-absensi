import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

export default function Divisions() {
    return (
        <HrResourcePage
            resource="divisions"
            title="Divisi"
            sub="Struktur divisi perusahaan: kepala divisi, anggota, dan deskripsi."
            createRoles={['owner', 'hr']}
            editRoles={['owner', 'hr']}
            deleteRoles={['owner', 'hr']}
            columns={[
                { key: 'name', label: 'Nama divisi' },
                { key: 'code', label: 'Kode' },
                { key: 'supervisor_name', label: 'Kepala divisi',
                  render: (row, v) => (v
                      ? [v, row.supervisor_position].filter(Boolean).join(' · ')
                      : '-') },
                { key: 'member_count', label: 'Anggota' },
                { key: 'description', label: 'Deskripsi' },
            ]}
            fields={[
                { name: 'name', label: 'Nama divisi', required: true, placeholder: 'mis. Operasional' },
                { name: 'code', label: 'Kode', placeholder: 'mis. OPS' },
                // Row backend: supervisor_id/supervisor_name. Form lama
                // memakai head_id kosong sehingga kepala divisi tampak
                // hilang saat edit; sekarang picker terisi dari row dan
                // dikirim eksplisit (null hanya bila sengaja dikosongkan).
                { name: 'supervisor_id', label: 'Kepala divisi', type: 'employee',
                  emptyLabel: '— belum ditentukan —',
                  hint: 'Kosongkan hanya bila kepala divisi memang dilepas.' },
                { name: 'description', label: 'Deskripsi', type: 'textarea', rows: 3 },
            ]}
        />
    );
}
