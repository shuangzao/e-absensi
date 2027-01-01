import { router } from '@inertiajs/react';
import { durationMinutes } from '../../lib/format.js';
import { Badge } from '@astryxdesign/core/Badge';
import { Button } from '@astryxdesign/core/Button';
import AdminLayout, {
    MenuIcon, StatusBadge, canRole, timeOf, useCurrentUser,
} from '../../layouts/AdminLayout.jsx';

// Pintasan modul mengikuti menu terdedup + RBAC yang sama dengan
// sidenav: peran yang tidak berhak tidak ditawari pintasannya.
const ADMIN = ['owner', 'hr'];
const MANAGER_UP = ['owner', 'hr', 'manager'];
const APPROVER = ['owner', 'hr', 'manager', 'supervisor'];
const HR_SHORTCUTS = [
    ['/admin/approvals', 'Approval Terpadu', 'Izin, lembur, tukar shift, ganti wajah', APPROVER, 'approval'],
    ['/admin/hr/tasks', 'Tugas', 'Penugasan & tenggat', APPROVER, 'task'],
    ['/admin/hr/progress', 'Progress Tugas', 'Laporan persen & hasil', APPROVER, 'progress'],
    ['/admin/hr/divisions', 'Divisi', 'Struktur & kepala divisi', MANAGER_UP, 'division'],
    ['/admin/hr/announcements', 'Pengumuman', 'Audiens, jadwal, sematan', MANAGER_UP, 'announcement'],
    ['/admin/hr/documents', 'Dokumen', 'Berkas & masa berlaku karyawan', ADMIN, 'document'],
    ['/admin/hr/reimbursements', 'Reimbursement', 'Klaim, bukti & pembayaran', APPROVER, 'receipt'],
    ['/admin/hr/assets', 'Aset', 'Peminjaman inventaris', MANAGER_UP, 'asset'],
    ['/admin/hr/surveys', 'Survei', 'Pertanyaan, opsi & respons', MANAGER_UP, 'survey'],
    ['/admin/hr/payslips', 'Slip Gaji (Payroll)', 'Komponen, periode, terbit, bayar', ADMIN, 'wallet'],
    ['/admin/hr/wfh', 'WFH', 'Persetujuan kerja dari rumah', APPROVER, 'home'],
    ['/admin/hr/workflow', 'Workflow Persetujuan', 'Rantai, SLA, delegasi', APPROVER, 'workflow'],
    ['/admin/hr/lifecycle', 'Lifecycle Karyawan', 'Kontrak, keluarga, riwayat', ADMIN, 'lifecycle'],
    ['/admin/hr/audit', 'Audit', 'Jejak siapa melakukan apa', ADMIN, 'audit'],
];

export default function Dashboard({ stats, attendance }) {
    const { role } = useCurrentUser();
    const pendingApprovals = stats.pending_leave + stats.pending_overtime
        + (stats.pending_shift_swap ?? 0) + (stats.pending_face_change ?? 0);
    const cards = [
        [stats.total_employees, 'Semua pengguna'],
        [stats.present_today, 'Hadir hari ini'],
        [stats.late_today, 'Telat hari ini'],
        [stats.on_break_now, 'Sedang istirahat'],
        [stats.checked_out_today, 'Sudah pulang'],
        [pendingApprovals, 'Approval menunggu'],
        [stats.face_enrolled, 'Wajah terdaftar'],
        [stats.device_flagged, 'Perangkat ditandai'],
    ];
    const shortcuts = HR_SHORTCUTS.filter(([, , , roles]) => canRole(role, roles));
    return (
        <AdminLayout title="Dashboard" sub={`Tanggal ${stats.date} · bulan ${stats.month}`}>
            <div className="cards">
                {cards.map(([num, label]) => (
                    <div key={label} className="stat-card">
                        <div className="num hr-stat-num">{num}</div>
                        <div className="label hr-stat-label">{label}</div>
                    </div>
                ))}
            </div>

            <div className="panel">
                <h2>Modul HR</h2>
                <div className="hr-shortcuts">
                    {shortcuts.map(([href, label, desc, , icon]) => (
                        <div key={href} className="shortcut-card">
                            <div className="shortcut-head">
                                <span className="shortcut-icon">
                                    <MenuIcon name={icon} />
                                </span>
                                <strong>{label}</strong>
                            </div>
                            <p className="hr-shortcut-desc">{desc}</p>
                            <div>
                                <Button label="Buka" variant="secondary"
                                    onClick={() => router.visit(href)} />
                            </div>
                        </div>
                    ))}
                </div>
                {pendingApprovals > 0 ? (
                    <p className="hr-summary">
                        <Badge variant="warning" label={`${pendingApprovals} approval menunggu`} />{' '}
                        <a className="hr-link" href="/admin/approvals">Tinjau sekarang</a>
                    </p>
                ) : null}
            </div>

            <div className="panel">
                <h2>Absensi hari ini</h2>
                {attendance.length === 0 ? (
                    <p className="empty">Belum ada absensi hari ini.</p>
                ) : (
                    <table>
                        <thead>
                            <tr>
                                <th>Karyawan</th><th>Masuk</th><th>Istirahat</th>
                                <th>Pulang</th><th>Status</th><th>Wajah</th>
                            </tr>
                        </thead>
                        <tbody>
                            {attendance.map((row) => (
                                <tr key={row.id}>
                                    <td data-label="Karyawan"><strong>{row.employee_name}</strong><br />{[row.position, row.employee_number ? `NIK ${row.employee_number}` : null].filter(Boolean).join(' · ')}</td>
                                    <td data-label="Masuk">{timeOf(row.check_in_at)}</td>
                                    <td>
                                        {row.break_start_at
                                            ? `${timeOf(row.break_start_at)} - ${timeOf(row.break_end_at)} (${durationMinutes(row.break_minutes)})`
                                            : '-'}
                                        <br /><StatusBadge status={row.break_status} />
                                    </td>
                                    <td data-label="Pulang">{timeOf(row.check_out_at)}</td>
                                    <td data-label="Status"><StatusBadge status={row.status} /></td>
                                    <td data-label="Wajah">{row.face_verified ? 'Terverifikasi' : '-'}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                )}
            </div>
        </AdminLayout>
    );
}
