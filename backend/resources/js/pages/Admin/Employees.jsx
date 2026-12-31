import { router, useForm } from '@inertiajs/react';
import { useState } from 'react';
import AdminLayout, { rupiah } from '../../layouts/AdminLayout.jsx';

function EditEmployee({ employee, employees, offices, shifts, onDone }) {
    const form = useForm({
        name: employee.name,
        position: employee.position,
        role: employee.role,
        office_id: employee.office_id ?? '',
        shift_id: employee.shift_id ?? '',
        supervisor_id: employee.supervisor_id ?? '',
        base_salary: employee.base_salary,
        division: employee.division ?? '',
        phone: employee.phone ?? '',
        address: employee.address ?? '',
    });
    const submit = (e) => {
        e.preventDefault();
        form.transform((data) => ({
            ...data,
            supervisor_id: data.supervisor_id === '' ? null : Number(data.supervisor_id),
        }));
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
                    <option value="atasan">Atasan</option>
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
                <label>Atasan langsung</label>
                <select value={form.data.supervisor_id}
                    onChange={(e) => form.setData('supervisor_id', e.target.value)}>
                    <option value="">Tanpa atasan</option>
                    {employees.filter((e) => e.id !== employee.id).map((e) => (
                        <option key={e.id} value={e.id}>
                            {e.name} ({e.position})
                        </option>
                    ))}
                </select>
            </div>
            <div className="field">
                <label>Divisi</label>
                <input value={form.data.division} onChange={(e) => form.setData('division', e.target.value)} />
            </div>
            <div className="field">
                <label>Telepon</label>
                <input value={form.data.phone} onChange={(e) => form.setData('phone', e.target.value)} />
            </div>
            <div className="field">
                <label>Alamat</label>
                <input value={form.data.address} onChange={(e) => form.setData('address', e.target.value)} />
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
    const pending = employees.filter((e) => e.account_status === 'pending');
    return (
        <AdminLayout title="Karyawan" sub="Semua pengguna (admin dan atasan juga absen): jabatan, peran, atasan langsung, gaji, perangkat, dan wajah.">
            {pending.length > 0 ? (
                <div className="panel">
                    <h2>Pendaftaran menunggu persetujuan ({pending.length})</h2>
                    <p>Akun berikut belum bisa masuk atau absen. Terima hanya bila benar karyawan perusahaan; setelah diterima karyawan menerima notifikasi untuk masuk, daftar wajah, lengkapi profil, lalu absen.</p>
                    <table>
                        <thead><tr><th>Pendaftar</th><th>Kantor / Shift</th><th>Aksi</th></tr></thead>
                        <tbody>
                            {pending.map((employee) => (
                                <tr key={employee.id}>
                                    <td><strong>{employee.name}</strong><br />{employee.email || employee.username} · {employee.position}</td>
                                    <td>{employee.office_name ?? '-'}<br />{employee.shift_name ?? '-'}</td>
                                    <td><div className="row-actions">
                                        <button type="button" className="btn small"
                                            onClick={() => router.post(`/admin/employees/${employee.id}/approve-registration`)}>
                                            Terima
                                        </button>
                                        <button type="button" className="btn danger small"
                                            onClick={() => router.post(`/admin/employees/${employee.id}/reject-registration`)}>
                                            Tolak
                                        </button>
                                    </div></td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            ) : null}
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
                                    {employee.employee_number ? <> · {employee.employee_number}</> : null}
                                    {employee.division ? <><br />Divisi: {employee.division}</> : null}
                                    {employee.phone ? <><br />{employee.phone}</> : null}
                                    {employee.role === 'admin' ? ' · Admin' : ''}
                                    {employee.account_status === 'pending'
                                        ? <><br /><span className="badge warn">Menunggu persetujuan admin</span></> : null}
                                    {employee.account_status === 'rejected'
                                        ? <><br /><span className="badge bad">Pendaftaran ditolak</span></> : null}
                                    {employee.role === 'atasan' ? ' · Atasan' : ''}
                                    {employee.supervisor
                                        ? <><br />Atasan: {employee.supervisor.name}</>
                                        : null}
                                    {employee.subordinate_count > 0
                                        ? <><br />{employee.subordinate_count} bawahan langsung</>
                                        : null}
                                </td>
                                <td>{employee.office_name ?? '-'}<br />{employee.shift_name ?? '-'}</td>
                                <td>{rupiah(employee.base_salary)}</td>
                                <td>
                                    {employee.device_bound ? 'Terikat' : 'Belum terikat'}
                                    {employee.device_flagged
                                        ? <><br /><span className="badge bad">Perangkat lain terdeteksi</span></>
                                        : null}
                                </td>
                                <td>
                                    {employee.face_enrolled ? 'Terdaftar' : 'Belum daftar'}
                                    {employee.face_enrolled
                                        ? <><br />{employee.face_pin_set ? 'PIN aktif' : 'PIN belum dibuat'}</>
                                        : null}
                                    {employee.pending_face_change
                                        ? <><br /><span className="badge warn">Ganti wajah menunggu</span></>
                                        : null}
                                </td>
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
                        employees={employees}
                        offices={offices}
                        shifts={shifts}
                        onDone={() => setEditing(null)}
                    />
                </div>
            ) : null}
        </AdminLayout>
    );
}
