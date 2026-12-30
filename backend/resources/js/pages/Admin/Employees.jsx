import { router, useForm } from '@inertiajs/react';
import { useState } from 'react';
import AdminLayout, { rupiah } from '../../layouts/AdminLayout.jsx';

function EditEmployee({ employee, offices, shifts, onDone }) {
    const form = useForm({
        name: employee.name,
        position: employee.position,
        role: employee.role,
        office_id: employee.office_id ?? '',
        shift_id: employee.shift_id ?? '',
        base_salary: employee.base_salary,
    });
    const submit = (e) => {
        e.preventDefault();
        form.post(`/admin/employees/${employee.id}`, { onSuccess: onDone });
    };
    return (
        <form className="grid" onSubmit={submit}>
            <div className="field">
                <label>Nama</label>
                <input value={form.data.name} onChange={(e) => form.setData('name', e.target.value)} required />
            </div>
            <div className="field">
                <label>Jabatan</label>
                <input value={form.data.position} onChange={(e) => form.setData('position', e.target.value)} />
            </div>
            <div className="field">
                <label>Peran</label>
                <select value={form.data.role} onChange={(e) => form.setData('role', e.target.value)}>
                    <option value="karyawan">Karyawan</option>
                    <option value="admin">Admin</option>
                </select>
            </div>
            <div className="field">
                <label>Kantor</label>
                <select value={form.data.office_id} onChange={(e) => form.setData('office_id', Number(e.target.value))}>
                    {offices.map((o) => <option key={o.id} value={o.id}>{o.name}</option>)}
                </select>
            </div>
            <div className="field">
                <label>Shift</label>
                <select value={form.data.shift_id} onChange={(e) => form.setData('shift_id', Number(e.target.value))}>
                    {shifts.map((s) => <option key={s.id} value={s.id}>{s.name} ({s.start_time}-{s.end_time})</option>)}
                </select>
            </div>
            <div className="field">
                <label>Gaji pokok (Rp)</label>
                <input type="number" min="0" value={form.data.base_salary}
                    onChange={(e) => form.setData('base_salary', Number(e.target.value))} />
            </div>
            <div className="row-actions">
                <button type="submit" className="btn small" disabled={form.processing}>Simpan</button>
                <button type="button" className="btn ghost small" onClick={onDone}>Batal</button>
            </div>
        </form>
    );
}

export default function Employees({ employees, offices, shifts }) {
    const [editing, setEditing] = useState(null);
    return (
        <AdminLayout title="Karyawan" sub="Data karyawan, ikatan perangkat, dan pendaftaran wajah.">
            <div className="panel">
                <table>
                    <thead>
                        <tr>
                            <th>Nama</th><th>Kantor / Shift</th><th>Gaji pokok</th>
                            <th>Perangkat</th><th>Wajah</th><th>Aksi</th>
                        </tr>
                    </thead>
                    <tbody>
                        {employees.map((employee) => (
                            <tr key={employee.id}>
                                <td>
                                    <strong>{employee.name}</strong><br />
                                    {employee.username} · {employee.position}
                                    {employee.role === 'admin' ? ' · Admin' : ''}
                                </td>
                                <td>{employee.office_name ?? '-'}<br />{employee.shift_name ?? '-'}</td>
                                <td>{rupiah(employee.base_salary)}</td>
                                <td>
                                    {employee.device_bound ? 'Terikat' : 'Belum terikat'}
                                    {employee.device_flagged
                                        ? <><br /><span className="badge bad">Perangkat lain terdeteksi</span></>
                                        : null}
                                </td>
                                <td>{employee.face_enrolled ? 'Terdaftar' : 'Belum daftar'}</td>
                                <td>
                                    <div className="row-actions">
                                        <button type="button" className="btn ghost small"
                                            onClick={() => setEditing(editing === employee.id ? null : employee.id)}>
                                            Ubah
                                        </button>
                                        <button type="button" className="btn ghost small"
                                            onClick={() => router.post(`/admin/employees/${employee.id}/reset-device`)}>
                                            Reset perangkat
                                        </button>
                                        <button type="button" className="btn danger small"
                                            onClick={() => router.post(`/admin/employees/${employee.id}/reset-face`)}>
                                            Reset wajah
                                        </button>
                                    </div>
                                </td>
                            </tr>
                        ))}
                    </tbody>
                </table>
            </div>
            {editing ? (
                <div className="panel">
                    <h2>Ubah karyawan</h2>
                    <EditEmployee
                        employee={employees.find((e) => e.id === editing)}
                        offices={offices}
                        shifts={shifts}
                        onDone={() => setEditing(null)}
                    />
                </div>
            ) : null}
        </AdminLayout>
    );
}
