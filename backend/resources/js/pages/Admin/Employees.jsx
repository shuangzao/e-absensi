import { router, useForm } from '@inertiajs/react';
import { Selector } from '@astryxdesign/core/Selector';
import { useState } from 'react';
import AdminLayout, { normalizeRole, rupiah } from '../../layouts/AdminLayout.jsx';

// Peran kanonik (domain/rbac.rs) dengan label Indonesia; nilai lama
// admin/atasan/karyawan dinormalisasi normalizeRole saat form dibuka.
const ROLE_OPTIONS = [
    { value: 'employee', label: 'Karyawan' },
    { value: 'supervisor', label: 'Atasan (Supervisor)' },
    { value: 'manager', label: 'Manajer' },
    { value: 'hr', label: 'HR' },
    { value: 'owner', label: 'Pemilik (Owner)' },
];

function roleLabel(role) {
    const canonical = normalizeRole(role);
    return ROLE_OPTIONS.find((o) => o.value === canonical)?.label ?? role;
}

function idValue(value) {
    return value === null || value === undefined || value === ''
        ? null : String(value);
}

function EditEmployee({ employee, employees, offices, shifts, divisions, onDone }) {
    const initialRole = normalizeRole(employee.role) ?? employee.role ?? 'employee';
    const form = useForm({
        name: employee.name,
        position: employee.position,
        role: initialRole,
        office_id: idValue(employee.office_id),
        shift_id: idValue(employee.shift_id),
        supervisor_id: idValue(employee.supervisor_id),
        base_salary: employee.base_salary,
        division_id: idValue(employee.division_id),
        phone: employee.phone ?? '',
        address: employee.address ?? '',
    });
    const submit = (e) => {
        e.preventDefault();
        // ID relasi dikirim angka; yang dikosongkan (atasan/divisi)
        // dikirim null eksplisit, bukan dihilangkan.
        form.transform((data) => ({
            ...data,
            office_id: data.office_id === null ? null : Number(data.office_id),
            shift_id: data.shift_id === null ? null : Number(data.shift_id),
            supervisor_id: data.supervisor_id === null
                ? null : Number(data.supervisor_id),
            division_id: data.division_id === null
                ? null : Number(data.division_id),
        }));
        form.post(`/admin/employees/${employee.id}`, { onSuccess: onDone });
    };
    const roleOptions = ROLE_OPTIONS.some((o) => o.value === initialRole)
        ? ROLE_OPTIONS
        : [...ROLE_OPTIONS, { value: String(initialRole),
            label: String(initialRole), description: 'Nilai saat ini' }];
    const divisionOptions = (divisions ?? []).map((d) => ({
        value: String(d.id),
        label: d.name,
        description: d.code ? `Kode ${d.code}` : undefined,
    }));
    if (form.data.division_id !== null
        && !divisionOptions.some((o) => o.value === form.data.division_id)) {
        // Divisi saat ini belum ada di daftar prop: tampilkan namanya
        // (bukan ID mentah) agar pilihan tidak tampak hilang.
        divisionOptions.push({
            value: form.data.division_id,
            label: employee.division_name ?? employee.division ?? 'Divisi saat ini',
            description: 'Divisi saat ini',
        });
    }
    const errorStatus = (name) => (form.errors[name]
        ? { type: 'error', message: form.errors[name] } : undefined);
    const selectorProps = {
        hasSearch: true,
        presentation: 'adaptive',
        width: '100%',
        emptySearchText: 'Tidak ada hasil pencarian',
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
                <Selector
                    {...selectorProps}
                    label="Peran"
                    isRequired
                    options={roleOptions}
                    value={form.data.role}
                    searchPlaceholder="Cari peran…"
                    placeholder="Pilih peran…"
                    emptyText="Tidak ada pilihan peran"
                    status={errorStatus('role')}
                    onChange={(v) => form.setData('role', v)}
                />
            </div>
            <div className="field">
                <Selector
                    {...selectorProps}
                    label="Kantor"
                    isRequired
                    options={offices.map((o) => ({
                        value: String(o.id), label: o.name,
                        description: o.address || undefined,
                    }))}
                    value={form.data.office_id ?? undefined}
                    searchPlaceholder="Cari kantor…"
                    placeholder="Pilih kantor…"
                    emptyText="Belum ada kantor yang bisa dipilih"
                    status={errorStatus('office_id')}
                    onChange={(v) => form.setData('office_id', v)}
                />
            </div>
            <div className="field">
                <Selector
                    {...selectorProps}
                    label="Shift"
                    isRequired
                    options={shifts.map((shift) => ({
                        value: String(shift.id), label: shift.name,
                        description: shift.start_time && shift.end_time
                            ? `${shift.start_time}–${shift.end_time}` : undefined,
                    }))}
                    value={form.data.shift_id ?? undefined}
                    searchPlaceholder="Cari shift…"
                    placeholder="Pilih shift…"
                    emptyText="Belum ada shift yang bisa dipilih"
                    status={errorStatus('shift_id')}
                    onChange={(v) => form.setData('shift_id', v)}
                />
            </div>
            <div className="field">
                <Selector
                    {...selectorProps}
                    label="Atasan langsung"
                    description="Kosongkan bila tanpa atasan langsung."
                    options={employees
                        .filter((e) => e.id !== employee.id)
                        .map((e) => ({
                            value: String(e.id),
                            label: e.name,
                            description: [e.position, e.division_name ?? e.division]
                                .filter(Boolean).join(' · ') || undefined,
                        }))}
                    value={form.data.supervisor_id}
                    hasClear
                    searchPlaceholder="Cari karyawan…"
                    placeholder="Pilih atasan langsung…"
                    emptyText="Belum ada karyawan yang bisa dipilih"
                    status={errorStatus('supervisor_id')}
                    onChange={(v) => form.setData('supervisor_id', v)}
                />
            </div>
            <div className="field">
                <Selector
                    {...selectorProps}
                    label="Divisi"
                    description="Kosongkan bila karyawan belum masuk divisi mana pun."
                    options={divisionOptions}
                    value={form.data.division_id}
                    hasClear
                    searchPlaceholder="Cari divisi…"
                    placeholder="Pilih divisi…"
                    emptyText="Belum ada divisi yang bisa dipilih"
                    status={errorStatus('division_id')}
                    onChange={(v) => form.setData('division_id', v)}
                />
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

export default function Employees({ employees, offices, shifts, divisions = [] }) {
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
                                    {(employee.division_name ?? employee.division)
                                        ? <><br />Divisi: {employee.division_name ?? employee.division}</>
                                        : null}
                                    {employee.phone ? <><br />{employee.phone}</> : null}
                                    {normalizeRole(employee.role)
                                        && normalizeRole(employee.role) !== 'employee'
                                        ? ` · ${roleLabel(employee.role)}` : ''}
                                    {employee.account_status === 'pending'
                                        ? <><br /><span className="badge warn">Menunggu persetujuan admin</span></> : null}
                                    {employee.account_status === 'rejected'
                                        ? <><br /><span className="badge bad">Pendaftaran ditolak</span></> : null}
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
                        divisions={divisions}
                        onDone={() => setEditing(null)}
                    />
                </div>
            ) : null}
        </AdminLayout>
    );
}
