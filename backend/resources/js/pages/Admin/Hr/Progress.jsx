import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

// Progress tugas (resource "progress"): laporan persen/hasil per
// tugas. Halaman Inertia Admin/Hr/Progress; slug menu
// /admin/hr/progress dipetakan backend. Persetujuan laporan oleh
// atasan/HR memakai approve/reject generik bila status pending.
const STATUSES = [
    ['submitted', 'Menunggu review'],
    ['disetujui', 'Disetujui'], ['ditolak', 'Ditolak'],
];
const APPROVER = ['owner', 'hr', 'manager', 'supervisor'];

export default function Progress() {
    return (
        <HrResourcePage
            resource="progress"
            title="Progress Tugas"
            sub="Laporan progress per tugas: pelapor, persen, hasil, tanggal, dan lampiran bukti."
            statuses={STATUSES}
            approval
            approvalStatuses={['submitted', 'pending']}
            approvalRoles={APPROVER}
            createRoles={APPROVER}
            editRoles={APPROVER}
            deleteRoles={['owner', 'hr']}
            filters={[
                { param: 'task_id', label: 'Tugas', type: 'task' },
                { param: 'user_id', label: 'Pelapor', type: 'employee' },
                { param: 'date_range', label: 'Tanggal laporan', type: 'daterange',
                  startParam: 'date_from', endParam: 'date_to' },
            ]}
            columns={[
                { key: ['task_title', 'title'], label: 'Tugas' },
                { key: ['reporter_name', 'employee_name', 'owner_name', 'user_name'],
                  label: 'Pelapor', type: 'person' },
                { key: 'progress_percent', label: 'Progres', type: 'percent' },
                { key: ['result', 'note', 'description'], label: 'Hasil' },
                { key: ['report_date', 'date', 'created_at'], label: 'Tanggal', type: 'date' },
                { key: 'attachment', label: 'Lampiran', type: 'attachment' },
                { key: 'decision_label', label: 'Keputusan' },
                { key: 'status', label: 'Status', type: 'status' },
            ]}
            fields={[
                { name: 'task_id', label: 'Tugas', type: 'task', required: true,
                  legacyLabelKeys: ['task_title'] },
                { name: 'user_id', label: 'Pelapor', type: 'employee',
                  source: ['user_id', 'reporter_id', 'employee_id'],
                  legacyLabelKeys: ['reporter_name', 'employee_name', 'user_name'],
                  hint: 'Kosongkan bila pelapor adalah akun yang sedang masuk.' },
                { name: 'progress_percent', label: 'Progres', type: 'slider',
                  min: 0, max: 100, step: 1, default: 0,
                  formatValue: (v) => `${v}%` },
                { name: 'note', label: 'Hasil / catatan progress', type: 'textarea',
                  rows: 4, required: true, source: ['note', 'result', 'description'] },
                { name: 'report_date', label: 'Tanggal laporan', type: 'date',
                  source: ['report_date', 'date'] },
                { name: 'status', label: 'Status', type: 'select', options: STATUSES,
                  optionsKey: 'statuses', optionsGroup: 'progress',
                  default: 'submitted' },
                { name: 'attachment', label: 'Lampiran bukti', type: 'file',
                  purpose: 'progress' },
            ]}
        />
    );
}
