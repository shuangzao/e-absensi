import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

const STATUSES = [['draft', 'Draf'], ['published', 'Terbit'], ['archived', 'Arsip']];
// Audiens: semua karyawan / divisi tertentu / kantor tertentu.
// Picker divisi/kantor hanya tampil sesuai audiens; relasi lain
// dikirim null eksplisit agar tidak bocor ke audiens yang salah.
const AUDIENCES = [
    ['all', 'Semua'], ['division', 'Divisi'], ['office', 'Kantor'],
];
const PRIORITIES = [['low', 'Rendah'], ['normal', 'Normal'], ['high', 'Tinggi'], ['urgent', 'Mendesak']];
const MANAGER_UP = ['owner', 'hr', 'manager'];

export default function Announcements() {
    return (
        <HrResourcePage
            resource="announcements"
            title="Pengumuman"
            sub="Pengumuman perusahaan: audiens, jadwal terbit/kedaluwarsa, prioritas, sematan, dan lampiran."
            statuses={STATUSES}
            createRoles={MANAGER_UP}
            editRoles={MANAGER_UP}
            deleteRoles={MANAGER_UP}
            filters={[
                { param: 'division_id', label: 'Divisi audiens', type: 'division' },
                { param: 'office_id', label: 'Kantor audiens', type: 'office' },
            ]}
            columns={[
                { key: 'title', label: 'Judul' },
                { key: ['audience_name', 'audience'], label: 'Audiens',
                  render: (row, v) => row.audience_name
                      ?? (row.audience === 'division'
                          ? `Divisi ${row.division_name ?? ''}`.trim()
                          : row.audience === 'office'
                              ? `Kantor ${row.office_name ?? ''}`.trim()
                              : 'Semua karyawan') },
                { key: 'priority', label: 'Prioritas' },
                { key: 'pinned', label: 'Disematkan', type: 'bool' },
                { key: ['creator_name', 'author_name', 'created_by_name'], label: 'Penulis', type: 'person' },
                { key: ['publish_at', 'published_at'], label: 'Jadwal terbit',
                  type: 'datetime' },
                { key: 'expires_at', label: 'Berakhir', type: 'datetime' },
                { key: 'attachment', label: 'Lampiran', type: 'attachment' },
                { key: 'status', label: 'Status', type: 'status' },
            ]}
            fields={[
                { name: 'title', label: 'Judul', required: true },
                { name: 'body', label: 'Isi pengumuman', type: 'textarea', rows: 8, required: true },
                { name: 'audience', label: 'Audiens', type: 'select', segmented: true,
                  options: AUDIENCES, optionsKey: 'audiences', default: 'all' },
                { name: 'division_id', label: 'Divisi tujuan', type: 'division',
                  required: true,
                  showWhen: (values) => values.audience === 'division' },
                { name: 'office_id', label: 'Kantor tujuan', type: 'office',
                  required: true,
                  showWhen: (values) => values.audience === 'office' },
                { name: 'priority', label: 'Prioritas', type: 'select',
                  segmented: true, options: PRIORITIES,
                  optionsKey: 'priorities', default: 'normal' },
                { name: 'publish_at', label: 'Jadwal terbit (tanggal & jam)',
                  type: 'datetime-local', source: ['publish_at', 'published_at'],
                  hint: 'Kosongkan untuk terbit saat status diterbitkan.' },
                { name: 'expires_at', label: 'Kedaluwarsa pada (tanggal & jam)',
                  type: 'datetime-local',
                  validate: (v, values) => (v && values.publish_at
                      && v < values.publish_at
                      ? 'Kedaluwarsa tidak boleh sebelum jadwal terbit.' : null) },
                { name: 'pinned', label: 'Sematkan di atas', type: 'switch' },
                { name: 'status', label: 'Status', type: 'select', options: STATUSES,
                  optionsKey: 'statuses', optionsGroup: 'announcements',
                  default: 'draft' },
                { name: 'attachment', label: 'Lampiran pengumuman', type: 'file',
                  purpose: 'announcement' },
            ]}
            transformPayload={(payload) => ({
                ...payload,
                division_id: payload.audience === 'division'
                    ? payload.division_id : null,
                office_id: payload.audience === 'office'
                    ? payload.office_id : null,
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
