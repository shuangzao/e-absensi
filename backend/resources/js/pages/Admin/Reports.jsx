import { router } from '@inertiajs/react';
import { durationMinutes } from '../../lib/format.js';
import { useState } from 'react';
import AdminLayout, { rupiah } from '../../layouts/AdminLayout.jsx';
import { PeriodInput } from '../../components/hr/HrResourcePage.jsx';

// Laporan kehadiran bulanan (bukan progress tugas): periode dipilih
// Selector bulan/tahun, data dimuat ulang dari server per periode.
export default function Reports({ report }) {
    const [loading, setLoading] = useState(false);
    return (
        <AdminLayout title="Laporan Kehadiran" sub="Rekap otomatis semua pengguna (termasuk admin/atasan): hari kerja Senin-Jumat minus libur, hadir, telat, izin disetujui, alpa, lembur, dan istirahat.">
            <div className="panel">
                <div style={{ maxWidth: 420, marginBottom: 14 }}>
                    <PeriodInput
                        label="Periode laporan"
                        value={report.month}
                        onChange={(v) => {
                            if (v) {
                                router.get('/admin/reports', { month: v }, {
                                    onStart: () => setLoading(true),
                                    onFinish: () => setLoading(false),
                                });
                            }
                        }}
                    />
                </div>
                {loading ? <p className="empty" role="status">Memuat laporan…</p> : null}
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
                                    <td data-label="Karyawan">
                                        <strong>{row.name}</strong><br />
                                        {[row.position,
                                            row.employee_number
                                                ? `NIK ${row.employee_number}` : null]
                                            .filter(Boolean).join(' · ')}
                                        {row.supervisor ? <><br />Atasan: {[row.supervisor.name, row.supervisor.position, row.supervisor.employee_number ? `NIK ${row.supervisor.employee_number}` : null].filter(Boolean).join(' · ')}</> : null}
                                    </td>
                                    <td data-label="Hari kerja">{row.work_days} hari</td>
                                    <td data-label="Hadir">{row.present_days} hari</td>
                                    <td data-label="Telat">{row.late_days} hari ({durationMinutes(row.late_minutes)})</td>
                                    <td data-label="Izin disetujui">{row.leave_approved_days} hari</td>
                                    <td data-label="Alpa">{row.absent_days} hari</td>
                                    <td data-label="Kerja bersih">{row.work_hours} jam</td>
                                    <td data-label="Istirahat">{durationMinutes(row.total_break_minutes)} / {row.break_days} hari</td>
                                    <td data-label="Rata-rata istirahat">{durationMinutes(row.avg_break_minutes)}</td>
                                    <td data-label="Lembur">{row.overtime_hours_approved} jam</td>
                                    <td data-label="Upah lembur">{rupiah(row.overtime_pay_approved)}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                )}
            </div>
        </AdminLayout>
    );
}
