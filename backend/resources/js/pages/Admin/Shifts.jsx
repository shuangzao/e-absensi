import { router, useForm } from '@inertiajs/react';
import { useState } from 'react';
import AdminLayout from '../../layouts/AdminLayout.jsx';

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
        form.post(shift ? `/admin/shifts/${shift.id}` : '/admin/shifts', { onSuccess: onDone });
    };
    const field = (label, key, props = {}) => (
        <div className="field">
            <label>{label}</label>
            <input value={form.data[key]} onChange={(e) => form.setData(key, e.target.value)} {...props} />
        </div>
    );
    return (
        <form className="grid" onSubmit={submit}>
            {field('Nama shift', 'name', { required: true })}
            {field('Jam masuk', 'start_time', { required: true, type: 'time' })}
            {field('Jam pulang', 'end_time', { required: true, type: 'time' })}
            {field('Toleransi telat (menit)', 'late_tolerance_minutes', { min: 0, type: 'number' })}
            {field('Istirahat mulai', 'break_start_time', { required: true, type: 'time' })}
            {field('Istirahat selesai', 'break_end_time', { required: true, type: 'time' })}
            {field('Durasi istirahat baku (menit)', 'break_duration_minutes', { min: 0, type: 'number' })}
            <div className="row-actions">
                <button type="submit" className="btn small" disabled={form.processing}>
                    {shift ? 'Simpan' : 'Tambah shift'}
                </button>
                {onDone ? (
                    <button type="button" className="btn ghost small" onClick={onDone}>Batal</button>
                ) : null}
            </div>
        </form>
    );
}

export default function Shifts({ shifts }) {
    const [editing, setEditing] = useState(null);
    return (
        <AdminLayout title="Shift & Istirahat" sub="Jam kerja, toleransi telat, dan jendela jam istirahat per shift.">
            <div className="panel">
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
                                <td><strong>{shift.name}</strong></td>
                                <td>{shift.start_time} - {shift.end_time}</td>
                                <td>{shift.late_tolerance_minutes} mnt</td>
                                <td>{shift.break_start_time} - {shift.break_end_time}</td>
                                <td>{shift.break_duration_minutes} mnt</td>
                                <td>
                                    <div className="row-actions">
                                        <button type="button" className="btn ghost small"
                                            onClick={() => setEditing(editing === shift.id ? null : shift.id)}>
                                            Ubah
                                        </button>
                                        <button type="button" className="btn danger small"
                                            onClick={() => router.post(`/admin/shifts/${shift.id}/delete`)}>
                                            Hapus
                                        </button>
                                    </div>
                                </td>
                            </tr>
                        ))}
                    </tbody>
                </table>
            </div>
            <div className="panel">
                <h2>{editing ? 'Ubah shift' : 'Tambah shift'}</h2>
                <ShiftForm
                    key={editing ?? 'new'}
                    shift={shifts.find((s) => s.id === editing) ?? null}
                    onDone={() => setEditing(null)}
                />
            </div>
        </AdminLayout>
    );
}
