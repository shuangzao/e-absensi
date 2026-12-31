import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

// Status tugas backend: todo/in_progress/submitted/done (review lama
// dipetakan server ke submitted). Tenggat: deadline (alias due_at).
const STATUSES = [
    ['todo', 'Belum mulai'], ['in_progress', 'Berjalan'],
    ['submitted', 'Menunggu review'], ['done', 'Selesai'],
];
const PRIORITIES = [['low', 'Rendah'], ['normal', 'Normal'], ['high', 'Tinggi'], ['urgent', 'Mendesak']];
const APPROVER = ['owner', 'hr', 'manager', 'supervisor'];

export default function Tasks() {
    return (
        <HrResourcePage
            resource="tasks"
            title="Tugas"
            sub="Tugas per karyawan/divisi: penanggung jawab, prioritas, tenggat, dan progres."
            statuses={STATUSES}
            createRoles={APPROVER}
            editRoles={APPROVER}
            deleteRoles={['owner', 'hr']}
            columns={[
                { key: 'title', label: 'Tugas' },
                { key: 'assignee_name', label: 'Penanggung jawab' },
                { key: 'division_name', label: 'Divisi' },
                { key: 'priority', label: 'Prioritas',
                  render: (row, v) => PRIORITIES.find(([p]) => p === v)?.[1] ?? v ?? '-' },
                { key: ['deadline', 'due_at'], label: 'Tenggat', type: 'datetime' },
                { key: 'progress_percent', label: 'Progres', type: 'percent' },
                { key: 'decision_label', label: 'Keputusan' },
                { key: 'status', label: 'Status', type: 'status' },
            ]}
            fields={[
                { name: 'title', label: 'Judul tugas', required: true },
                { name: 'description', label: 'Deskripsi', type: 'textarea', rows: 4 },
                { name: 'assignee_id', label: 'Penanggung jawab', type: 'employee',
                  emptyLabel: '— pilih karyawan —' },
                { name: 'division_id', label: 'Divisi', type: 'division',
                  emptyLabel: '— tanpa divisi —' },
                { name: 'priority', label: 'Prioritas', type: 'select',
                  options: PRIORITIES, default: 'normal' },
                { name: 'deadline', label: 'Tenggat', type: 'datetime-local',
                  source: ['deadline', 'due_at'] },
                { name: 'progress_percent', label: 'Progres', type: 'slider',
                  min: 0, max: 100, step: 1, default: 0, modes: ['edit'],
                  formatValue: (v) => `${v}%` },
                { name: 'status', label: 'Status', type: 'select', options: STATUSES,
                  default: 'todo', modes: ['edit'] },
            ]}
            extraActions={[
                { action: 'complete', label: 'Tandai selesai', variant: 'primary',
                  roles: APPROVER,
                  when: (row) => row.status !== 'done',
                  confirm: 'Tugas ditandai selesai 100% dan tercatat di audit.',
                  confirmTitle: 'Selesaikan tugas ini?', success: 'Tugas selesai.' },
            ]}
        />
    );
}
