import { router } from '@inertiajs/react';
import { durationMinutes } from '../../lib/format.js';
import { Button } from '@astryxdesign/core/Button';
import { Dialog } from '@astryxdesign/core/Dialog';
import { SegmentedControl } from '@astryxdesign/core/SegmentedControl';
import { SegmentedControlItem } from '@astryxdesign/core/SegmentedControl';
import { useState } from 'react';
import AdminLayout, { StatusBadge, rupiah } from '../../layouts/AdminLayout.jsx';
import { AttachmentBlock } from '../../components/hr/HrResourcePage.jsx';

// Approval Terpadu: satu halaman untuk absensi luar jam, izin/cuti,
// lembur (termasuk absen lembur luar jam — bukan menu terpisah),
// tukar shift, dan ganti wajah. Filter seksi segmented + hitungan
// menunggu; keputusan lewat dialog konfirmasi yang tidak tutup
// sebelum server menjawab. Hash/internal tidak ditampilkan.
const LEAVE_LABELS = {
    izin: 'Izin', sakit: 'Sakit', cuti: 'Cuti', leave: 'Cuti',
    sick: 'Sakit', permission: 'Izin',
};
const OUTSIDE_LABELS = {
    early: 'Masuk lebih awal', late: 'Pulang lebih lambat',
    overtime: 'Lembur', holiday: 'Hari libur', weekend: 'Akhir pekan',
};

// Nama + jabatan + NIK pemohon/pengaju/rekan; field pendamping
// yang belum dikirim server dilewati (fallback rapi, bukan ID).
function personSub(item, prefix = 'employee') {
    return [item[`${prefix}_position`],
        item[`${prefix}_employee_number`]
            ? `NIK ${item[`${prefix}_employee_number`]}` : null]
        .filter(Boolean).join(' · ');
}

function PersonName({ item, prefix = 'employee', name }) {
    const sub = personSub(item, prefix);
    return (
        <>
            <strong>{name ?? item[`${prefix}_name`] ?? '-'}</strong>
            {sub ? <><br /><small>{sub}</small></> : null}
        </>
    );
}

// Jejak keputusan untuk pengajuan yang sudah diputuskan:
// nama+jabatan+NIK pereview/penyetuju bila payload membawanya.
function decidedNote(item) {
    const prefix = ['reviewed_by', 'approved_by', 'decided_by', 'rejected_by']
        .find((pre) => item[`${pre}_name`]);
    if (!prefix) return null;
    const who = [item[`${prefix}_name`], item[`${prefix}_position`],
        item[`${prefix}_employee_number`]
            ? `NIK ${item[`${prefix}_employee_number`]}` : null]
        .filter(Boolean).join(' · ');
    const verb = prefix === 'rejected_by' ? 'Ditolak oleh'
        : prefix === 'reviewed_by' ? 'Direview oleh' : 'Diputuskan oleh';
    return `${verb} ${who}`;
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
                        Bukti selfie & lokasi tercatat
                        {item.minutes ? ` · ${durationMinutes(item.minutes)}` : ''}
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

export default function Approvals({
    attendances = [], leaves = [], overtimes = [],
    shift_swaps = [], face_changes = [],
}) {
    const [section, setSection] = useState('all');
    const [decision, setDecision] = useState(null);
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState('');

    const pendingCount = (items, key = 'status', pending = 'pending') => items
        .filter((i) => (i[key] ?? i.status) === pending).length;
    const sections = [
        ['all', 'Semua', pendingCount(attendances, 'approval_status')
            + pendingCount(leaves) + pendingCount(overtimes)
            + pendingCount(shift_swaps, 'status', 'pending_approval')
            + pendingCount(face_changes)],
        ['attendance', 'Absensi luar jam', pendingCount(attendances, 'approval_status')],
        ['leave', 'Izin/cuti', pendingCount(leaves)],
        ['overtime', 'Lembur', pendingCount(overtimes)],
        ['shift-swap', 'Tukar shift', pendingCount(shift_swaps, 'status', 'pending_approval')],
        ['face-change', 'Ganti wajah', pendingCount(face_changes)],
    ];
    const show = (key) => section === 'all' || section === key;

    const decide = () => {
        if (!decision || busy) return;
        setBusy(true);
        setError('');
        router.post(
            `/admin/approvals/${decision.kind}/${decision.item.id}/${decision.verb}`,
            {},
            {
                onSuccess: () => setDecision(null),
                onError: (errors) => setError(
                    Object.values(errors).join(' ')
                    || 'Keputusan gagal disimpan. Coba lagi.'),
                onFinish: () => setBusy(false),
            },
        );
    };

    const actions = (kind, item, label, pendingStatus = 'pending', statusValue) => {
        const status = statusValue ?? item.status;
        if (status !== pendingStatus) {
            const note = decidedNote(item);
            return (
                <>
                    <StatusBadge status={status} />
                    {note ? <><br /><small>{note}</small></> : null}
                </>
            );
        }
        return (
            <div className="row-actions">
                <Button label="Setujui" variant="primary"
                    onClick={() => {
                        setError('');
                        setDecision({ kind, item, verb: 'approve', label });
                    }} />
                <Button label="Tolak" variant="destructive"
                    onClick={() => {
                        setError('');
                        setDecision({ kind, item, verb: 'reject', label });
                    }} />
            </div>
        );
    };

    return (
        <AdminLayout title="Approval Terpadu"
            sub="Setujui atau tolak absensi luar jam, izin/cuti, lembur (termasuk luar jam kerja), tukar shift, dan ganti wajah. Atasan memutuskan bawahan langsungnya lewat aplikasi; ganti wajah hanya admin.">
            <div className="panel">
                <SegmentedControl label="Jenis approval" layout="fill"
                    value={section} onChange={setSection}>
                    {sections.map(([key, label, count]) => (
                        <SegmentedControlItem key={key} value={key}
                            label={count > 0 ? `${label} (${count})` : label} />
                    ))}
                </SegmentedControl>
            </div>

            {show('attendance') ? (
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
                                        <td data-label="Karyawan"><PersonName item={item} /></td>
                                        <td data-label="Tanggal">{item.date}</td>
                                        <td data-label="Masuk / Pulang">{item.check_in_at ?? '-'}<br />{item.check_out_at ?? 'belum pulang'}</td>
                                        <td data-label="Jenis">{OUTSIDE_LABELS[item.outside_kind] ?? item.outside_kind ?? '-'}
                                            {item.outside_minutes ? <><br /><small>{durationMinutes(item.outside_minutes)} luar jam</small></> : null}
                                        </td>
                                        <td data-label="Alasan">{item.outside_reason ?? '-'}</td>
                                        <td data-label="Status / Aksi">{actions('attendance', item,
                                            `absensi luar jam ${item.employee_name}`,
                                            'pending', item.approval_status)}</td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    )}
                </div>
            ) : null}

            {show('leave') ? (
                <div className="panel">
                    <h2>Izin / Sakit / Cuti</h2>
                    {leaves.length === 0 ? <p className="empty">Belum ada pengajuan.</p> : (
                        <table>
                            <thead>
                                <tr><th>Karyawan</th><th>Jenis</th><th>Tanggal</th><th>Alasan & lampiran</th><th>Status / Aksi</th></tr>
                            </thead>
                            <tbody>
                                {leaves.map((item) => (
                                    <tr key={item.id}>
                                        <td data-label="Karyawan"><PersonName item={item} /></td>
                                        <td data-label="Jenis">{LEAVE_LABELS[item.type] ?? item.type}</td>
                                        <td data-label="Tanggal">{item.start_date} s.d. {item.end_date}</td>
                                        <td data-label="Alasan & lampiran">{item.reason}
                                            {item.attachment_url ? (
                                                <><br /><AttachmentBlock row={item} compact /></>
                                            ) : null}
                                        </td>
                                        <td data-label="Status / Aksi">{actions('leave', item,
                                            `pengajuan ${LEAVE_LABELS[item.type] ?? item.type} ${item.employee_name}`)}</td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    )}
                </div>
            ) : null}

            {show('overtime') ? (
                <div className="panel">
                    <h2>Lembur (termasuk absen lembur luar jam)</h2>
                    {overtimes.length === 0 ? <p className="empty">Belum ada pengajuan lembur.</p> : (
                        <table>
                            <thead>
                                <tr><th>Karyawan</th><th>Tanggal</th><th>Jam</th><th>Upah</th><th>Alasan / Bukti</th><th>Status / Aksi</th></tr>
                            </thead>
                            <tbody>
                                {overtimes.map((item) => (
                                    <tr key={item.id}>
                                        <td data-label="Karyawan"><PersonName item={item} /></td>
                                        <td data-label="Tanggal">{item.date}</td>
                                        <td data-label="Jam">{item.start_time}-{item.end_time} ({item.hours} jam)</td>
                                        <td data-label="Upah">{rupiah(item.amount)}</td>
                                        <td data-label="Alasan / Bukti"><OvertimeDetail item={item} />
                                            {item.attachment_url ? (
                                                <><br /><AttachmentBlock row={item} compact /></>
                                            ) : null}
                                        </td>
                                        <td data-label="Status / Aksi">{actions('overtime', item,
                                            `lembur ${item.employee_name}`)}</td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    )}
                </div>
            ) : null}

            {show('shift-swap') ? (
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
                                        <td data-label="Pengaju"><PersonName item={item} prefix="requester" /></td>
                                        <td data-label="Rekan"><PersonName item={item} prefix="target" /></td>
                                        <td data-label="Tanggal">{item.date}</td>
                                        <td data-label="Shift">{item.requester_shift_name ?? '-'} ↔ {item.target_shift_name ?? '-'}</td>
                                        <td data-label="Alasan">{item.reason || '-'}</td>
                                        <td data-label="Status / Aksi">{actions('shift-swap', item,
                                            `tukar shift ${item.requester_name}`,
                                            'pending_approval')}</td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    )}
                </div>
            ) : null}

            {show('face-change') ? (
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
                                        <td data-label="Karyawan"><PersonName item={item} /></td>
                                        <td data-label="Diajukan">{item.created_at ?? '-'}</td>
                                        <td data-label="Template baru">
                                            Template wajah baru terdaftar
                                            <br /><small>Wajah lama tetap aktif sampai disetujui.</small>
                                        </td>
                                        <td data-label="Status / Aksi">{actions('face-change', item,
                                            `ganti wajah ${item.employee_name}`)}</td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    )}
                </div>
            ) : null}

            <Dialog isOpen={decision !== null}
                onOpenChange={(open) => { if (!open && !busy) setDecision(null); }}
                purpose="form" width="min(440px, 92vw)">
                {decision ? (
                    <div className="hr-confirm">
                        <h2>{decision.verb === 'approve'
                            ? 'Setujui pengajuan ini?' : 'Tolak pengajuan ini?'}</h2>
                        <p>Keputusan untuk <strong>{decision.label}</strong> tercatat
                            di log audit dan karyawan menerima notifikasi.</p>
                        {error ? <div className="error" role="alert">{error}</div> : null}
                        <div className="row-actions hr-confirm-actions">
                            <Button label="Batal" variant="ghost" isDisabled={busy}
                                onClick={() => setDecision(null)} />
                            <Button
                                label={busy ? 'Memproses...'
                                    : decision.verb === 'approve' ? 'Ya, setujui' : 'Ya, tolak'}
                                variant={decision.verb === 'approve' ? 'primary' : 'destructive'}
                                isLoading={busy}
                                onClick={decide} />
                        </div>
                    </div>
                ) : null}
            </Dialog>
        </AdminLayout>
    );
}
