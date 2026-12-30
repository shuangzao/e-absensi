import AdminLayout, { StatusBadge, timeOf } from '../../layouts/AdminLayout.jsx';

export default function Dashboard({ stats, attendance }) {
    const cards = [
        [stats.total_employees, 'Semua pengguna'],
        [stats.present_today, 'Hadir hari ini'],
        [stats.late_today, 'Telat hari ini'],
        [stats.on_break_now, 'Sedang istirahat'],
        [stats.checked_out_today, 'Sudah pulang'],
        [stats.pending_leave + stats.pending_overtime + (stats.pending_shift_swap ?? 0) + (stats.pending_face_change ?? 0), 'Approval menunggu'],
        [stats.face_enrolled, 'Wajah terdaftar'],
        [stats.device_flagged, 'Perangkat ditandai'],
    ];
    return (
        <AdminLayout title="Dashboard" sub={`Tanggal ${stats.date} · bulan ${stats.month}`}>
            <div className="cards">
                {cards.map(([num, label]) => (
                    <div className="card" key={label}>
                        <div className="num">{num}</div>
                        <div className="label">{label}</div>
                    </div>
                ))}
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
