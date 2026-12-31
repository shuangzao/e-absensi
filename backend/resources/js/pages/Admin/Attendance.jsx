import { router } from '@inertiajs/react';
import { DateInput } from '@astryxdesign/core/DateInput';
import AdminLayout, { StatusBadge, timeOf } from '../../layouts/AdminLayout.jsx';

export default function Attendance({ date, attendance }) {
    return (
        <AdminLayout title="Absensi Harian" sub="Kehadiran, istirahat, dan verifikasi wajah per tanggal.">
            <div className="panel">
                <div className="field" style={{ maxWidth: 280, marginBottom: 14 }}>
                    <DateInput
                        label="Tanggal"
                        value={date || undefined}
                        hasClear={false}
                        placeholder="Pilih tanggal…"
                        presentation="adaptive-bottom-sheet"
                        width="100%"
                        onChange={(v) => {
                            if (v) router.get('/admin/attendance', { date: v });
                        }}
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
                                    <td><strong>{row.employee_name}</strong><br />{row.office_name ?? '-'}</td>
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
                                    <td>{row.face_verified ? 'Terverifikasi' : '-'}</td>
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
