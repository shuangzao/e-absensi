import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

const STATUSES = [['draft', 'Draf'], ['published', 'Terbit'], ['archived', 'Arsip']];
const AUDIENCES = [['all', 'Semua karyawan'], ['division', 'Divisi tertentu'], ['office', 'Kantor tertentu']];

export default function Announcements() {
    return (
        <HrResourcePage
            resource="announcements"
            title="Pengumuman"
            sub="Pengumuman perusahaan: draf, terbit, sematkan, dan target audiens."
            statuses={STATUSES}
            columns={[
                { key: 'title', label: 'Judul' },
                { key: 'audience', label: 'Audiens',
                  render: (row, v) => AUDIENCES.find(([a]) => a === v)?.[1] ?? v ?? '-' },
                { key: 'pinned', label: 'Disematkan', type: 'bool' },
                { key: ['author_name', 'created_by_name'], label: 'Penulis' },
                { key: 'published_at', label: 'Terbit', type: 'datetime' },
                { key: 'expires_at', label: 'Berakhir', type: 'datetime' },
                { key: 'status', label: 'Status', type: 'status' },
            ]}
            fields={[
                { name: 'title', label: 'Judul', required: true },
                { name: 'body', label: 'Isi pengumuman', type: 'textarea', rows: 8, required: true },
                { name: 'audience', label: 'Audiens', type: 'select', options: AUDIENCES, default: 'all' },
                { name: 'division_id', label: 'ID divisi (bila audiens divisi)', type: 'number', min: 0 },
                { name: 'office_id', label: 'ID kantor (bila audiens kantor)', type: 'number', min: 0 },
                { name: 'pinned', label: 'Sematkan di atas', type: 'checkbox' },
                { name: 'expires_at', label: 'Berakhir pada', type: 'datetime-local' },
                { name: 'status', label: 'Status', type: 'select', options: STATUSES, default: 'draft' },
            ]}
            extraActions={[
                { action: 'publish', label: 'Terbitkan', variant: 'primary',
                  when: (row) => row.status === 'draft',
                  confirm: 'Pengumuman terbit dan karyawan audiens menerima notifikasi.',
                  confirmTitle: 'Terbitkan pengumuman?', success: 'Pengumuman terbit.' },
                { action: 'pin', label: 'Sematkan', when: (row) => !row.pinned, success: 'Disematkan.' },
                { action: 'unpin', label: 'Lepas sematan', when: (row) => !!row.pinned, success: 'Sematan dilepas.' },
            ]}
            detailExtra={(row) => (row.body ? <div className="hr-body">{row.body}</div> : null)}
        />
    );
}
