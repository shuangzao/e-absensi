import { router, useForm } from '@inertiajs/react';
import { durationMinutes } from '../../lib/format.js';
import { Button } from '@astryxdesign/core/Button';
import { Dialog } from '@astryxdesign/core/Dialog';
import { Drawer } from '@astryxdesign/core/Drawer';
import { Slider } from '@astryxdesign/core/Slider';
import { TextInput } from '@astryxdesign/core/TextInput';
import { TimeInput } from '@astryxdesign/core/TimeInput';
import { useState } from 'react';
import AdminLayout from '../../layouts/AdminLayout.jsx';

// Shift: jam masuk/pulang & jendela istirahat lewat TimeInput
// Astryx, toleransi/durasi lewat Slider. Error server per field.
function ShiftForm({ shift, onDone }) {
    const form = useForm({
        name: shift?.name ?? '',
        start_time: shift?.start_time ?? '08:00',
        end_time: shift?.end_time ?? '17:00',
        late_tolerance_minutes: shift?.late_tolerance_minutes ?? 15,
        break_start_time: shift?.break_start_time ?? '12:00',
        break_end_time: shift?.break_end_time ?? '13:00',
        break_duration_minutes: shift?.break_duration_minutes ?? 60,
    });
    const submit = (e) => {
        e.preventDefault();
        form.transform((data) => ({
            ...data,
            late_tolerance_minutes: Number(data.late_tolerance_minutes),
            break_duration_minutes: Number(data.break_duration_minutes),
        }));
        form.post(shift ? `/admin/shifts/${shift.id}` : '/admin/shifts',
            { onSuccess: onDone });
    };
    const status = (key) => (form.errors[key]
        ? { type: 'error', message: form.errors[key] } : undefined);
    const timeField = (label, key) => (
        <div className="field">
            <TimeInput label={label} isRequired hasClear hourFormat="24h"
                value={form.data[key] ? String(form.data[key]).slice(0, 5) : undefined}
                placeholder="Pilih jam…" presentation="adaptive-bottom-sheet"
                status={status(key)} width="100%"
                onChange={(v) => form.setData(key, v ?? '')} />
        </div>
    );
    return (
        <form className="grid" onSubmit={submit} noValidate>
            <div className="field">
                <TextInput label="Nama shift" isRequired hasClear
                    value={form.data.name} status={status('name')} width="100%"
                    placeholder="mis. Shift Pagi"
                    onChange={(v) => form.setData('name', v)} />
            </div>
            {timeField('Jam masuk', 'start_time')}
            {timeField('Jam pulang', 'end_time')}
            <div className="field">
                <Slider label="Toleransi telat"
                    value={Number(form.data.late_tolerance_minutes) || 0}
                    min={0} max={120} step={1} valueDisplay="text"
                    formatValue={(v) => durationMinutes(v)} width="100%"
                    status={status('late_tolerance_minutes')}
                    onChange={(v) => form.setData('late_tolerance_minutes', v)} />
            </div>
            {timeField('Istirahat mulai', 'break_start_time')}
            {timeField('Istirahat selesai', 'break_end_time')}
            <div className="field">
                <Slider label="Durasi istirahat baku"
                    value={Number(form.data.break_duration_minutes) || 0}
                    min={0} max={240} step={5} valueDisplay="text"
                    formatValue={(v) => durationMinutes(v)} width="100%"
                    status={status('break_duration_minutes')}
                    onChange={(v) => form.setData('break_duration_minutes', v)} />
            </div>
            {Object.keys(form.errors).length > 0 ? (
                <div className="error" role="alert">
                    {Object.values(form.errors).join(' ')}
                </div>
            ) : null}
            <div className="row-actions hr-sheet-actions">
                <Button label={form.processing ? 'Menyimpan...'
                    : shift ? 'Simpan' : 'Tambah shift'}
                    variant="primary" type="submit" isLoading={form.processing} />
                {onDone ? (
                    <Button label="Batal" variant="ghost" isDisabled={form.processing}
                        onClick={onDone} />
                ) : null}
            </div>
        </form>
    );
}

export default function Shifts({ shifts }) {
    const [editing, setEditing] = useState(null);
    const [deleting, setDeleting] = useState(null);
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState('');
    const remove = () => {
        if (!deleting || busy) return;
        setBusy(true);
        setError('');
        router.post(`/admin/shifts/${deleting.id}/delete`, {}, {
            onSuccess: () => setDeleting(null),
            onError: (errors) => setError(
                Object.values(errors).join(' ') || 'Gagal menghapus shift.'),
            onFinish: () => setBusy(false),
        });
    };
    return (
        <AdminLayout title="Shift & Istirahat" sub="Jam kerja, toleransi telat, dan jendela jam istirahat per shift."
            actions={(
                <Button label="+ Shift baru" variant="primary"
                    onClick={() => setEditing('new')} />
            )}>
            <div className="panel">
                {shifts.length === 0 ? (
                    <p className="empty">Belum ada shift. Tambahkan shift pertama lewat tombol di atas.</p>
                ) : (
                    <table>
                        <thead>
                            <tr>
                                <th>Shift</th><th>Jam kerja</th><th>Toleransi</th>
                                <th>Jam istirahat</th><th>Durasi baku</th><th>Aksi</th>
                            </tr>
                        </thead>
                        <tbody>
                            {shifts.map((shift) => (
                                <tr key={shift.id}>
                                    <td data-label="Shift"><strong>{shift.name}</strong></td>
                                    <td data-label="Jam kerja">{shift.start_time} - {shift.end_time}</td>
                                    <td data-label="Toleransi">{durationMinutes(shift.late_tolerance_minutes)}</td>
                                    <td data-label="Jam istirahat">{shift.break_start_time} - {shift.break_end_time}</td>
                                    <td data-label="Durasi baku">{durationMinutes(shift.break_duration_minutes)}</td>
                                    <td>
                                        <div className="row-actions">
                                            <Button label="Ubah" variant="ghost"
                                                onClick={() => setEditing(shift.id)} />
                                            <Button label="Hapus" variant="destructive"
                                                onClick={() => { setError(''); setDeleting(shift); }} />
                                        </div>
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                )}
            </div>
            <Drawer
                isOpen={editing !== null}
                onOpenChange={(open) => { if (!open) setEditing(null); }}
                side="end"
                width="min(560px, 100vw)"
                padding={0}
                experimental={{ isFullWidthOnMobile: true }}
                label={editing === 'new' ? 'Tambah shift' : 'Ubah shift'}
            >
                {editing !== null ? (
                    <div className="hr-sheet">
                        <h2>{editing === 'new'
                            ? 'Tambah shift' : 'Ubah shift'}</h2>
                <ShiftForm
                    key={editing}
                    shift={shifts.find((s) => s.id === editing) ?? null}
                    onDone={() => setEditing(null)}
                />
                    </div>
                ) : null}
            </Drawer>
            <Dialog isOpen={deleting !== null}
                onOpenChange={(open) => { if (!open && !busy) setDeleting(null); }}
                purpose="form" width="min(440px, calc(100vw - 24px))">
                {deleting ? (
                    <div className="hr-confirm">
                        <h2>Hapus shift ini?</h2>
                        <p><strong>{deleting.name}</strong> dihapus. Karyawan pada
                            shift ini mungkin perlu dipindah dulu.</p>
                        {error ? <div className="error" role="alert">{error}</div> : null}
                        <div className="row-actions hr-confirm-actions">
                            <Button label="Batal" variant="ghost" isDisabled={busy}
                                onClick={() => setDeleting(null)} />
                            <Button label={busy ? 'Menghapus...' : 'Ya, hapus'}
                                variant="destructive" isLoading={busy} onClick={remove} />
                        </div>
                    </div>
                ) : null}
            </Dialog>
        </AdminLayout>
    );
}
