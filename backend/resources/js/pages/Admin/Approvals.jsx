import { router } from '@inertiajs/react';
import AdminLayout, { StatusBadge, rupiah } from '../../layouts/AdminLayout.jsx';

function Actions({ kind, item }) {
    if (item.status !== 'pending') return <StatusBadge status={item.status} />;
    return (
        <div className="row-actions">
            <button type="button" className="btn small"
                onClick={() => router.post(`/admin/approvals/${kind}/${item.id}/approve`)}>
                Setujui
            </button>
            <button type="button" className="btn danger small"
                onClick={() => router.post(`/admin/approvals/${kind}/${item.id}/reject`)}>
                Tolak
            </button>
        </div>
    );
}

export default function Approvals({ leaves, overtimes }) {
    return (
        <AdminLayout title="Approval" sub="Setujui atau tolak pengajuan izin/cuti dan lembur.">
            <div className="panel">
                <h2>Izin / Sakit / Cuti</h2>
                {leaves.length === 0 ? <p className="empty">Belum ada pengajuan.</p> : (
                    <table>
                        <thead>
                            <tr><th>Karyawan</th><th>Jenis</th><th>Tanggal</th><th>Alasan</th><th>Status / Aksi</th></tr>
                        </thead>
                        <tbody>
                            {leaves.map((item) => (
                                <tr key={item.id}>
                                    <td><strong>{item.employee_name}</strong></td>
                                    <td style={{ textTransform: 'capitalize' }}>{item.type}</td>
                                    <td>{item.start_date} s.d. {item.end_date}</td>
                                    <td>{item.reason}</td>
                                    <td><Actions kind="leave" item={item} /></td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                )}
            </div>
            <div className="panel">
                <h2>Lembur</h2>
                {overtimes.length === 0 ? <p className="empty">Belum ada pengajuan lembur.</p> : (
                    <table>
                        <thead>
                            <tr><th>Karyawan</th><th>Tanggal</th><th>Jam</th><th>Upah</th><th>Alasan</th><th>Status / Aksi</th></tr>
                        </thead>
                        <tbody>
                            {overtimes.map((item) => (
                                <tr key={item.id}>
                                    <td><strong>{item.employee_name}</strong></td>
                                    <td>{item.date}</td>
                                    <td>{item.start_time}-{item.end_time} ({item.hours} jam)</td>
                                    <td>{rupiah(item.amount)}</td>
                                    <td>{item.reason}</td>
                                    <td><Actions kind="overtime" item={item} /></td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                )}
            </div>
        </AdminLayout>
    );
}
