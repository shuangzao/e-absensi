import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

const STATUSES = [
    ['todo', 'Belum mulai'], ['in_progress', 'Berjalan'],
    ['review', 'Menunggu review'], ['done', 'Selesai'], ['overdue', 'Terlambat'],
];
const PRIORITIES = [['low', 'Rendah'], ['normal', 'Normal'], ['high', 'Tinggi'], ['urgent', 'Mendesak']];

export default function Tasks() {
    return (
        <HrResourcePage
            resource="tasks"
            title="Tugas"
            sub="Tugas per karyawan/divisi: penanggung jawab, prioritas, tenggat, dan progres."
            statuses={STATUSES}
            columns={[
                { key: 'title', label: 'Tugas' },
                { key: ['assignee_name', 'employee_name', 'user_name'], label: 'Penanggung jawab' },
                { key: ['division_name', 'division'], label: 'Divisi' },
                { key: 'priority', label: 'Prioritas',
                  render: (row, v) => PRIORITIES.find(([p]) => p === v)?.[1] ?? v ?? '-' },
                { key: ['due_at', 'deadline'], label: 'Tenggat', type: 'datetime' },
                { key: 'progress_percent', label: 'Progres', type: 'percent' },
                { key: 'status', label: 'Status', type: 'status' },
            ]}
            fields={[
                { name: 'title', label: 'Judul tugas', required: true },
                { name: 'description', label: 'Deskripsi', type: 'textarea', rows: 4 },
                { name: 'assignee_id', label: 'ID karyawan penanggung jawab', type: 'number', min: 0 },
                { name: 'division_id', label: 'ID divisi', type: 'number', min: 0 },
                { name: 'priority', label: 'Prioritas', type: 'select', options: PRIORITIES, default: 'normal' },
                { name: 'due_at', label: 'Tenggat', type: 'datetime-local' },
                { name: 'progress_percent', label: 'Progres (%)', type: 'number', min: 0, max: 100, default: 0 },
                { name: 'status', label: 'Status', type: 'select', options: STATUSES, default: 'todo' },
            ]}
            extraActions={[
                { action: 'complete', label: 'Tandai selesai', variant: 'primary',
                  when: (row) => row.status !== 'done',
                  confirm: 'Tugas ditandai selesai 100% dan tercatat di audit.',
                  confirmTitle: 'Selesaikan tugas ini?', success: 'Tugas selesai.' },
            ]}
        />
    );
}
