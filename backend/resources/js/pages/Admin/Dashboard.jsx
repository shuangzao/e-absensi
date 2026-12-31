import { router } from '@inertiajs/react';
import { Badge } from '@astryxdesign/core/Badge';
import { Button } from '@astryxdesign/core/Button';
import { Card } from '@astryxdesign/core/Card';
import AdminLayout, { StatusBadge, timeOf } from '../../layouts/AdminLayout.jsx';

const HR_SHORTCUTS = [
    ['/admin/hr/divisions', 'Divisi', 'Struktur & kepala divisi'],
    ['/admin/hr/tasks', 'Tugas', 'Penugasan & progres'],
    ['/admin/hr/announcements', 'Pengumuman', 'Terbit & sematkan'],
    ['/admin/hr/documents', 'Dokumen', 'Verifikasi berkas karyawan'],
    ['/admin/hr/reimbursements', 'Reimbursement', 'Klaim & pembayaran'],
    ['/admin/hr/assets', 'Aset', 'Peminjaman inventaris'],
    ['/admin/hr/surveys', 'Survei', 'Pertanyaan & respons'],
    ['/admin/hr/payslips', 'Slip Gaji', 'Periode, terbit, bayar'],
    ['/admin/hr/wfh', 'WFH', 'Persetujuan kerja dari rumah'],
    ['/admin/hr/audit', 'Audit', 'Jejak siapa melakukan apa'],
];

export default function Dashboard({ stats, attendance }) {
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
    return (
        <AdminLayout title="Dashboard" sub={`Tanggal ${stats.date} · bulan ${stats.month}`}>
            <div className="cards">
                {cards.map(([num, label]) => (
                    <Card key={label} padding={4}>
                        <div className="num hr-stat-num">{num}</div>
                        <div className="label hr-stat-label">{label}</div>
                    </Card>
                ))}
            </div>

            <div className="panel">
                <h2>Modul HR</h2>
                <div className="hr-shortcuts">
                    {HR_SHORTCUTS.map(([href, label, desc]) => (
                        <Card key={href} padding={4}>
                            <strong>{label}</strong>
                            <p className="hr-shortcut-desc">{desc}</p>
                            <Button label="Buka" variant="secondary"
                                onClick={() => router.visit(href)} />
                        </Card>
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
                                    <td><strong>{row.employee_name}</strong><br />{row.position}</td>
                                    <td>{timeOf(row.check_in_at)}</td>
                                    <td>
                                        {row.break_start_at
                                            ? `${timeOf(row.break_start_at)} - ${timeOf(row.break_end_at)} (${row.break_minutes} mnt)`
                                            : '-'}
                                        <br /><StatusBadge status={row.break_status} />
                                    </td>
                                    <td>{timeOf(row.check_out_at)}</td>
                                    <td><StatusBadge status={row.status} /></td>
                                    <td>{row.face_verified ? 'Terverifikasi' : '-'}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                )}
            </div>
        </AdminLayout>
    );
}
