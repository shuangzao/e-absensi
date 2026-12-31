import { router } from '@inertiajs/react';
import AdminLayout, { rupiah } from '../../layouts/AdminLayout.jsx';
import { PeriodInput } from '../../components/hr/HrResourcePage.jsx';

// Laporan kehadiran bulanan (bukan progress tugas): periode dipilih
// Selector bulan/tahun, data dimuat ulang dari server per periode.
export default function Reports({ report }) {
    return (
        <AdminLayout title="Laporan Kehadiran" sub="Rekap otomatis semua pengguna (termasuk admin/atasan): hari kerja Senin-Jumat minus libur, hadir, telat, izin disetujui, alpa, lembur, dan istirahat.">
            <div className="panel">
                <div style={{ maxWidth: 420, marginBottom: 14 }}>
                    <PeriodInput
                        label="Periode laporan"
                        value={report.month}
                        onChange={(v) => {
                            if (v) router.get('/admin/reports', { month: v });
                        }}
                    />
                </div>
                {report.rows.length === 0 ? (
                    <p className="empty">Belum ada karyawan.</p>
                ) : (
                    <table>
                        <thead>
                            <tr>
                                <th>Karyawan</th><th>Hari kerja</th><th>Hadir</th><th>Telat</th>
                                <th>Izin disetujui</th><th>Alpa</th><th>Kerja bersih</th>
                                <th>Istirahat</th><th>Rata-rata istirahat</th>
                                <th>Lembur</th><th>Upah lembur</th>
                            </tr>
                        </thead>
                        <tbody>
                            {report.rows.map((row) => (
                                <tr key={row.user_id}>
                                    <td>
                                        <strong>{row.name}</strong><br />{row.position}
                                        {row.supervisor ? <><br />Atasan: {row.supervisor.name}</> : null}
                                    </td>
                                    <td>{row.work_days} hari</td>
                                    <td>{row.present_days} hari</td>
                                    <td>{row.late_days} hari ({row.late_minutes} mnt)</td>
                                    <td>{row.leave_approved_days} hari</td>
                                    <td>{row.absent_days} hari</td>
                                    <td>{row.work_hours} jam</td>
                                    <td>{row.total_break_minutes} mnt / {row.break_days} hari</td>
                                    <td>{row.avg_break_minutes} mnt</td>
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
