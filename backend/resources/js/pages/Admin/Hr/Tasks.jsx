import HrResourcePage, { PersonCell } from '../../../components/hr/HrResourcePage.jsx';

// Status tugas: todo/in_progress/submitted/done. Tenggat: deadline
// (alias due_at). Tugas ditujukan ke karyawan ATAU divisi lewat
// segmented target; relasi yang tidak dipilih dikirim null.
const STATUSES = [
    ['todo', 'Belum mulai'], ['in_progress', 'Berjalan'],
    ['submitted', 'Menunggu review'], ['done', 'Selesai'],
    ['revision', 'Perlu revisi'], ['cancelled', 'Dibatalkan'],
];
const PRIORITIES = [['low', 'Rendah'], ['normal', 'Normal'], ['high', 'Tinggi'], ['urgent', 'Mendesak']];
const APPROVER = ['owner', 'hr', 'manager', 'supervisor'];

export default function Tasks() {
    return (
        <HrResourcePage
            resource="tasks"
            title="Tugas"
            sub="Tugas per karyawan/divisi: penanggung jawab, prioritas, tenggat, progres, dan lampiran."
            statuses={STATUSES}
            createRoles={APPROVER}
            editRoles={APPROVER}
            deleteRoles={['owner', 'hr']}
            filters={[
                { param: 'assignee_id', label: 'Penanggung jawab', type: 'employee' },
                { param: 'division_id', label: 'Divisi', type: 'division' },
                { param: 'priority', label: 'Prioritas', type: 'select', options: PRIORITIES },
            ]}
            columns={[
                { key: 'title', label: 'Tugas' },
                { key: 'assignee_name', label: 'Penanggung jawab',
                  render: (row, v) => (v
                      ? <PersonCell row={row} prefix="assignee" fallbackName={v} />
                      : (row.division_name
                          ? `Divisi ${row.division_name}` : '-')) },
                { key: 'division_name', label: 'Divisi' },
                { key: 'priority', label: 'Prioritas',
                  render: (row, v) => row.priority_label
                      ?? PRIORITIES.find(([c]) => c === v)?.[1] ?? v ?? '-' },
                { key: ['deadline', 'due_at'], label: 'Tenggat', type: 'datetime' },
                { key: 'progress_percent', label: 'Progres', type: 'percent' },
                { key: 'attachment', label: 'Lampiran', type: 'attachment' },
                { key: 'decision_label', label: 'Keputusan' },
                { key: 'status', label: 'Status', type: 'status' },
            ]}
            fields={[
                { name: 'target_type', label: 'Ditujukan ke', type: 'select',
                  segmented: true,
                  options: [['employee', 'Karyawan'], ['division', 'Divisi']],
                  source: (row) => (row?.division_id && !row?.assignee_id
                      ? 'division' : 'employee'),
                  default: 'employee' },
                { name: 'assignee_id', label: 'Penanggung jawab', type: 'employee',
                  required: true,
                  showWhen: (values) => values.target_type !== 'division' },
                { name: 'division_id', label: 'Divisi tujuan', type: 'division',
                  required: true,
                  showWhen: (values) => values.target_type === 'division' },
                { name: 'title', label: 'Judul tugas', required: true },
                { name: 'description', label: 'Deskripsi', type: 'textarea', rows: 4 },
                { name: 'priority', label: 'Prioritas', type: 'select',
                  segmented: true, options: PRIORITIES,
                  optionsKey: 'priorities', default: 'normal' },
                { name: 'deadline', label: 'Tenggat (tanggal & jam)',
                  type: 'datetime-local', source: ['deadline', 'due_at'] },
                { name: 'progress_percent', label: 'Progres', type: 'slider',
                  min: 0, max: 100, step: 1, default: 0,
                  formatValue: (v) => `${v}%` },
                { name: 'status', label: 'Status', type: 'select', options: STATUSES,
                  optionsKey: 'statuses', optionsGroup: 'tasks', default: 'todo' },
                { name: 'attachment', label: 'Lampiran tugas', type: 'file',
                  purpose: 'task',
                  hint: 'Berkas pendukung tugas (dokumen/gambar).' },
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
