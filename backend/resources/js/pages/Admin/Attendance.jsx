import { router } from '@inertiajs/react';
import { durationMinutes } from '../../lib/format.js';
import { useState } from 'react';
import { DateInput } from '@astryxdesign/core/DateInput';
import AdminLayout, { StatusBadge, timeOf } from '../../layouts/AdminLayout.jsx';

export default function Attendance({ date, attendance }) {
    const [loading, setLoading] = useState(false);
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
                            if (v) {
                                router.get('/admin/attendance', { date: v }, {
                                    onStart: () => setLoading(true),
                                    onFinish: () => setLoading(false),
                                });
                            }
                        }}
                    />
                </div>
                {loading ? <p className="empty" role="status">Memuat absensi…</p> : null}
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
                                    <td data-label="Karyawan"><strong>{row.employee_name}</strong><br />{[row.position, row.employee_number ? `NIK ${row.employee_number}` : null, row.office_name].filter(Boolean).join(' · ') || '-'}</td>
                                    <td data-label="Masuk">{timeOf(row.check_in_at)}</td>
                                    <td data-label="Istirahat">
                                        {row.break_start_at
                                            ? `${timeOf(row.break_start_at)} - ${timeOf(row.break_end_at)} (${durationMinutes(row.break_minutes)})`
                                            : '-'}
                                        <br /><StatusBadge status={row.break_status} />
                                    </td>
                                    <td data-label="Pulang">{timeOf(row.check_out_at)}</td>
                                    <td data-label="Kerja bersih">{durationMinutes(row.work_minutes)}</td>
                                    <td data-label="Status">
                                        <StatusBadge status={row.status} />
                                        {row.late_minutes > 0 ? <><br />Telat {durationMinutes(row.late_minutes)}</> : null}
                                    </td>
                                    <td data-label="Wajah">{row.face_verified ? 'Terverifikasi' : '-'}</td>
                                    <td data-label="Jarak">{row.check_in_distance_m != null ? `${Math.round(row.check_in_distance_m)} m` : '-'}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                )}
            </div>
        </AdminLayout>
    );
}
