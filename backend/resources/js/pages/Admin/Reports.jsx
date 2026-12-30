import { router } from '@inertiajs/react';
import AdminLayout, { rupiah } from '../../layouts/AdminLayout.jsx';

export default function Reports({ report }) {
    return (
        <AdminLayout title="Laporan Bulanan" sub="Kehadiran, istirahat, izin, dan lembur per karyawan.">
            <div className="panel">
                <div className="field" style={{ maxWidth: 220, marginBottom: 14 }}>
                    <label htmlFor="month">Bulan</label>
                    <input
                        id="month"
                        type="month"
                        value={report.month}
                        onChange={(e) => router.get('/admin/reports', { month: e.target.value })}
                    />
                </div>
                {report.rows.length === 0 ? (
                    <p className="empty">Belum ada karyawan.</p>
                ) : (
                    <table>
                        <thead>
                            <tr>
                                <th>Karyawan</th><th>Hadir</th><th>Telat</th><th>Kerja bersih</th>
                                <th>Istirahat</th><th>Rata-rata istirahat</th>
                                <th>Izin disetujui</th><th>Lembur</th><th>Upah lembur</th>
                            </tr>
                        </thead>
                        <tbody>
                            {report.rows.map((row) => (
                                <tr key={row.user_id}>
                                    <td><strong>{row.name}</strong><br />{row.position}</td>
                                    <td>{row.present_days} hari</td>
                                    <td>{row.late_days} hari ({row.late_minutes} mnt)</td>
                                    <td>{row.work_hours} jam</td>
                                    <td>{row.total_break_minutes} mnt / {row.break_days} hari</td>
                                    <td>{row.avg_break_minutes} mnt</td>
                                    <td>{row.leave_approved}</td>
                                    <td>{row.overtime_hours_approved} jam</td>
                                    <td>{rupiah(row.overtime_pay_approved)}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                )}
            </div>
        </AdminLayout>
    );
}
