import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

const STATUSES = [['draft', 'Draf'], ['published', 'Terbit'], ['archived', 'Arsip']];
// Backend hanya mendukung audiens all/division (announcements_create:
// audience diturunkan dari division_id). Opsi "kantor" lama dihapus:
// memilihnya dulu diam-diam menjadi "semua karyawan" (bocor).
const AUDIENCES = [['all', 'Semua karyawan'], ['division', 'Divisi tertentu']];
const MANAGER_UP = ['owner', 'hr', 'manager'];

export default function Announcements() {
    return (
        <HrResourcePage
            resource="announcements"
            title="Pengumuman"
            sub="Pengumuman perusahaan: draf, terbit, sematkan, dan target audiens."
            statuses={STATUSES}
            createRoles={MANAGER_UP}
            editRoles={MANAGER_UP}
            deleteRoles={MANAGER_UP}
            columns={[
                { key: 'title', label: 'Judul' },
                { key: 'audience', label: 'Audiens',
                  render: (row, v) => (v === 'division'
                      ? `Divisi ${row.division_name ?? row.division_id ?? ''}`.trim()
                      : AUDIENCES.find(([a]) => a === v)?.[1] ?? v ?? '-') },
                { key: 'pinned', label: 'Disematkan', type: 'bool' },
                { key: ['creator_name', 'author_name', 'created_by_name'], label: 'Penulis' },
                { key: 'published_at', label: 'Terbit', type: 'datetime' },
                { key: 'expires_at', label: 'Berakhir', type: 'datetime' },
                { key: 'status', label: 'Status', type: 'status' },
            ]}
            fields={[
                { name: 'title', label: 'Judul', required: true },
                { name: 'body', label: 'Isi pengumuman', type: 'textarea', rows: 8, required: true },
                { name: 'audience', label: 'Audiens', type: 'select', options: AUDIENCES, default: 'all' },
                { name: 'division_id', label: 'Divisi tujuan', type: 'division',
                  emptyLabel: '— pilih divisi —',
                  hint: 'Wajib bila audiens "Divisi tertentu"; kosongkan untuk semua karyawan.',
                  validate: (v, values) => (values.audience === 'division' && !v
                      ? 'Pilih divisi tujuan untuk audiens divisi.' : null) },
                { name: 'pinned', label: 'Sematkan di atas', type: 'checkbox' },
                { name: 'expires_at', label: 'Berakhir pada', type: 'datetime-local' },
                { name: 'status', label: 'Status', type: 'select', options: STATUSES, default: 'draft' },
            ]}
            transformPayload={(payload) => ({
                ...payload,
                // Audiens semua = division_id null eksplisit, bukan
                // sisa pilihan divisi sebelumnya.
                division_id: payload.audience === 'division' ? payload.division_id : null,
            })}
            extraActions={[
                { action: 'publish', label: 'Terbitkan', variant: 'primary', roles: MANAGER_UP,
                  when: (row) => row.status === 'draft',
                  confirm: 'Pengumuman terbit dan karyawan audiens menerima notifikasi.',
                  confirmTitle: 'Terbitkan pengumuman?', success: 'Pengumuman terbit.' },
                { action: 'pin', label: 'Sematkan', roles: MANAGER_UP,
                  when: (row) => !row.pinned, success: 'Disematkan.' },
                { action: 'unpin', label: 'Lepas sematan', roles: MANAGER_UP,
                  when: (row) => !!row.pinned, success: 'Sematan dilepas.' },
            ]}
            detailExtra={(row) => (row.body ? <div className="hr-body">{row.body}</div> : null)}
        />
    );
}
