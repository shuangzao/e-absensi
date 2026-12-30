import { router } from '@inertiajs/react';
import AdminLayout, { StatusBadge, timeOf } from '../../layouts/AdminLayout.jsx';

export default function Attendance({ date, attendance }) {
    return (
        <AdminLayout title="Absensi" sub="Kehadiran, istirahat, dan verifikasi wajah per tanggal.">
            <div className="panel">
                <div className="field" style={{ maxWidth: 220, marginBottom: 14 }}>
                    <label htmlFor="date">Tanggal</label>
                    <input
                        id="date"
                        type="date"
                        value={date}
                        onChange={(e) => router.get('/admin/attendance', { date: e.target.value })}
                    />
                </div>
                {attendance.length === 0 ? (
                    <p className="empty">Tidak ada absensi pada tanggal ini.</p>
                ) : (
                    <table>
                        <thead>
                            <tr>
                                <th>Karyawan</th><th>Masuk</th><th>Istirahat</th><th>Pulang</th>
                                <th>Kerja bersih</th><th>Status</th><th>Wajah</th><th>Jarak</th>
                            </tr>
                        </thead>
                        <tbody>
                            {attendance.map((row) => (
                                <tr key={row.id}>
                                    <td><strong>{row.employee_name}</strong><br />{row.office_name}</td>
                                    <td>{timeOf(row.check_in_at)}</td>
                                    <td>
                                        {row.break_start_at
                                            ? `${timeOf(row.break_start_at)} - ${timeOf(row.break_end_at)} (${row.break_minutes} mnt)`
                                            : '-'}
                                        <br /><StatusBadge status={row.break_status} />
                                    </td>
                                    <td>{timeOf(row.check_out_at)}</td>
                                    <td>{row.work_minutes} mnt</td>
                                    <td>
                                        <StatusBadge status={row.status} />
                                        {row.late_minutes > 0 ? <><br />Telat {row.late_minutes} mnt</> : null}
                                    </td>
                                    <td>{row.face_verified ? `Cocok (${row.face_score ?? '-'})` : '-'}</td>
                                    <td>{row.check_in_distance_m != null ? `${Math.round(row.check_in_distance_m)} m` : '-'}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                )}
            </div>
        </AdminLayout>
    );
}
