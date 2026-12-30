import { router } from '@inertiajs/react';
import AdminLayout, { StatusBadge, rupiah } from '../../layouts/AdminLayout.jsx';

function Actions({ kind, item, pendingStatus = 'pending', statusValue }) {
    const status = statusValue ?? item.status;
    if (status !== pendingStatus) return <StatusBadge status={status} />;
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

function OvertimeDetail({ item }) {
    const b = item.breakdown ?? {};
    return (
        <>
            {item.source === 'outside_hours'
                ? <><span className="badge warn">Luar jam kerja</span><br /></>
                : null}
            {item.reason}
            {item.source === 'outside_hours' ? (
                <>
                    <br />
                    <small>
                        Bukti: selfie {item.evidence_selfie_hash
                            ? `${String(item.evidence_selfie_hash).slice(0, 12)}…`
                            : '-'}
                        {item.evidence_lat != null
                            ? ` · lokasi ${Number(item.evidence_lat).toFixed(5)}, ${Number(item.evidence_lng).toFixed(5)}`
                            : ''}
                        {item.minutes ? ` · ${item.minutes} menit` : ''}
                    </small>
                </>
            ) : null}
            {b.first_amount != null ? (
                <>
                    <br />
                    <small>
                        Jam pertama {b.first_hours} jam = {rupiah(b.first_amount)}
                        {b.next_hours > 0
                            ? ` · berikutnya ${b.next_hours} jam = ${rupiah(b.next_amount)}`
                            : ''}
                        {` (gaji ${rupiah(b.base_salary)} / ${b.divisor})`}
                    </small>
                </>
            ) : null}
        </>
    );
}

export default function Approvals({ attendances = [], leaves, overtimes, shift_swaps = [], face_changes = [] }) {
    return (
        <AdminLayout title="Approval"
            sub="Setujui atau tolak absensi luar jam, izin/cuti, lembur (termasuk luar jam kerja), tukar shift, dan ganti wajah. Atasan memutuskan bawahan langsungnya lewat aplikasi; ganti wajah hanya admin.">
            <div className="panel">
                <h2>Absensi Luar Jam Kerja</h2>
                {attendances.length === 0 ? <p className="empty">Belum ada absensi luar jam.</p> : (
                    <table>
                        <thead>
                            <tr><th>Karyawan</th><th>Tanggal</th><th>Masuk / Pulang</th><th>Jenis</th><th>Alasan</th><th>Status / Aksi</th></tr>
                        </thead>
                        <tbody>
                            {attendances.map((item) => (
                                <tr key={item.id}>
                                    <td><strong>{item.employee_name}</strong>
                                        {item.employee_number ? <><br /><small>{item.employee_number}</small></> : null}
                                    </td>
                                    <td>{item.date}</td>
                                    <td>{item.check_in_at ?? '-'}<br />{item.check_out_at ?? 'belum pulang'}</td>
                                    <td>{item.outside_kind ?? '-'}
                                        {item.outside_minutes ? <><br /><small>{item.outside_minutes} menit luar jam</small></> : null}
                                    </td>
                                    <td>{item.outside_reason ?? '-'}</td>
                                    <td><Actions kind="attendance" item={item}
                                        statusValue={item.approval_status} /></td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                )}
            </div>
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
                                    <td>{item.reason}
                                        {item.attachment_url ? <><br /><a href={item.attachment_url} target="_blank" rel="noreferrer">{item.attachment_name ?? 'Lampiran'}</a></> : null}
                                    </td>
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
                            <tr><th>Karyawan</th><th>Tanggal</th><th>Jam</th><th>Upah</th><th>Alasan / Bukti</th><th>Status / Aksi</th></tr>
                        </thead>
                        <tbody>
                            {overtimes.map((item) => (
                                <tr key={item.id}>
                                    <td><strong>{item.employee_name}</strong></td>
                                    <td>{item.date}</td>
                                    <td>{item.start_time}-{item.end_time} ({item.hours} jam)</td>
                                    <td>{rupiah(item.amount)}</td>
                                    <td><OvertimeDetail item={item} />
                                        {item.attachment_url ? <><br /><a href={item.attachment_url} target="_blank" rel="noreferrer">{item.attachment_name ?? 'Lampiran'}</a></> : null}
                                    </td>
                                    <td><Actions kind="overtime" item={item} /></td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                )}
            </div>
            <div className="panel">
                <h2>Tukar Shift</h2>
                {shift_swaps.length === 0 ? <p className="empty">Belum ada pengajuan tukar shift.</p> : (
                    <table>
                        <thead>
                            <tr><th>Pengaju</th><th>Rekan</th><th>Tanggal</th><th>Shift</th><th>Alasan</th><th>Status / Aksi</th></tr>
                        </thead>
                        <tbody>
                            {shift_swaps.map((item) => (
                                <tr key={item.id}>
                                    <td><strong>{item.requester_name}</strong></td>
                                    <td>{item.target_name}</td>
                                    <td>{item.date}</td>
                                    <td>{item.requester_shift_name ?? '-'} ↔ {item.target_shift_name ?? '-'}</td>
                                    <td>{item.reason || '-'}</td>
                                    <td><Actions kind="shift-swap" item={item} pendingStatus="pending_approval" /></td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                )}
            </div>
            <div className="panel">
                <h2>Ganti Wajah</h2>
                {face_changes.length === 0 ? <p className="empty">Belum ada pengajuan ganti wajah.</p> : (
                    <table>
                        <thead>
                            <tr><th>Karyawan</th><th>Diajukan</th><th>Template baru</th><th>Status / Aksi</th></tr>
                        </thead>
                        <tbody>
                            {face_changes.map((item) => (
                                <tr key={item.id}>
                                    <td><strong>{item.employee_name}</strong></td>
                                    <td>{item.created_at ?? '-'}</td>
                                    <td>
                                        {item.mode} · {item.dimension} titik · versi {item.template_version}
                                        {item.selfie_hash
                                            ? <><br /><small>Hash selfie {String(item.selfie_hash).slice(0, 12)}…</small></>
                                            : null}
                                        <br /><small>Wajah lama tetap aktif sampai disetujui.</small>
                                    </td>
                                    <td><Actions kind="face-change" item={item} /></td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                )}
            </div>
        </AdminLayout>
    );
}
