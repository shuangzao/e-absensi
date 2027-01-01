import { router, useForm } from '@inertiajs/react';
import { Button } from '@astryxdesign/core/Button';
import { Dialog } from '@astryxdesign/core/Dialog';
import { Drawer } from '@astryxdesign/core/Drawer';
import { Pagination } from '@astryxdesign/core/Pagination';
import { NumberInput } from '@astryxdesign/core/NumberInput';
import { Selector } from '@astryxdesign/core/Selector';
import { TextInput } from '@astryxdesign/core/TextInput';
import { useMemo, useState } from 'react';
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
                <TextInput label="Nama" isRequired hasClear value={form.data.name}
                    status={errorStatus('name')} width="100%"
                    onChange={(v) => form.setData('name', v)} />
            </div>
            <div className="field">
                <TextInput label="Jabatan" hasClear value={form.data.position ?? ''}
                    status={errorStatus('position')} width="100%"
                    onChange={(v) => form.setData('position', v)} />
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
                <TextInput label="Telepon" type="tel" hasClear value={form.data.phone}
                    status={errorStatus('phone')} width="100%"
                    onChange={(v) => form.setData('phone', v)} />
            </div>
            <div className="field">
                <TextInput label="Alamat" hasClear value={form.data.address}
                    status={errorStatus('address')} width="100%"
                    onChange={(v) => form.setData('address', v)} />
            </div>
            <div className="field">
                <NumberInput label="Gaji pokok (Rp)" hasClear min={0} step={100000}
                    value={form.data.base_salary === null
                        || form.data.base_salary === undefined
                        ? null : Number(form.data.base_salary)}
                    status={errorStatus('base_salary')} width="100%"
                    description={form.data.base_salary
                        ? rupiah(Number(form.data.base_salary)) : undefined}
                    onChange={(v) => form.setData('base_salary', v)} />
            </div>
            {Object.keys(form.errors).length > 0 ? (
                <div className="error" role="alert">
                    {Object.values(form.errors).join(' ')}
                    {' '}Form tetap terbuka; perbaiki lalu simpan lagi.
                </div>
            ) : null}
            <div className="row-actions hr-sheet-actions">
                <Button label={form.processing ? 'Menyimpan...' : 'Simpan'}
                    variant="primary" type="submit" isLoading={form.processing} />
                <Button label="Batal" variant="ghost" isDisabled={form.processing}
                    onClick={onDone} />
            </div>
        </form>
    );
}

export default function Employees({ employees, offices, shifts, divisions = [] }) {
    const [editing, setEditing] = useState(null);
    const [search, setSearch] = useState('');
    const [roleFilter, setRoleFilter] = useState(null);
    const [divisionFilter, setDivisionFilter] = useState(null);
    const [confirm, setConfirm] = useState(null);
    const [page, setPage] = useState(1);
    const [perPage, setPerPage] = useState(20);
    const [busy, setBusy] = useState(false);
    const [confirmError, setConfirmError] = useState('');
    const pending = employees.filter((e) => e.account_status === 'pending');
    const visible = useMemo(() => employees.filter((e) => {
        const q = search.trim().toLowerCase();
        if (q && ![e.name, e.username, e.position, e.employee_number,
                   e.division_name ?? e.division]
            .filter(Boolean).join(' ').toLowerCase().includes(q)) return false;
        if (roleFilter && normalizeRole(e.role) !== roleFilter) return false;
        if (divisionFilter && String(e.division_id ?? '') !== divisionFilter) return false;
        return true;
    }), [employees, search, roleFilter, divisionFilter]);
    const totalPages = Math.max(1, Math.ceil(visible.length / perPage));
    const safePage = Math.min(page, totalPages);
    const pageRows = visible.slice(
        (safePage - 1) * perPage, safePage * perPage);
    const runConfirm = () => {
        if (!confirm || busy) return;
        setBusy(true);
        setConfirmError('');
        router.post(confirm.path, {}, {
            onSuccess: () => setConfirm(null),
            onError: (errors) => setConfirmError(
                Object.values(errors).join(' ') || 'Aksi gagal. Coba lagi.'),
            onFinish: () => setBusy(false),
        });
    };
    const ask = (path, title, body, destructive = false) => {
        setConfirmError('');
        setConfirm({ path, title, body, destructive });
    };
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
                                    <td data-label="Pendaftar"><strong>{employee.name}</strong><br />{employee.email || employee.username} · {employee.position}</td>
                                    <td data-label="Kantor / Shift">{employee.office_name ?? '-'}<br />{employee.shift_name ?? '-'}</td>
                                    <td data-label="Aksi"><div className="row-actions">
                                        <Button label="Terima" variant="primary"
                                            onClick={() => ask(
                                                `/admin/employees/${employee.id}/approve-registration`,
                                                'Terima pendaftaran ini?',
                                                `${employee.name} diterima dan menerima notifikasi untuk masuk, daftar wajah, lengkapi profil, lalu absen.`)} />
                                        <Button label="Tolak" variant="destructive"
                                            onClick={() => ask(
                                                `/admin/employees/${employee.id}/reject-registration`,
                                                'Tolak pendaftaran ini?',
                                                `${employee.name} tidak bisa masuk atau absen.`,
                                                true)} />
                                    </div></td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            ) : null}
            <div className="panel">
                <div className="hr-toolbar">
                    <div className="hr-search">
                        <TextInput label="Cari karyawan" isLabelHidden type="search"
                            hasClear placeholder="Cari nama, jabatan, nomor, divisi..."
                            value={search} onChange={(v) => { setSearch(v); setPage(1); }} />
                    </div>
                    <div className="hr-filter">
                        <Selector label="Peran" options={ROLE_OPTIONS}
                            value={roleFilter} hasClear hasSearch
                            searchPlaceholder="Cari peran…"
                            placeholder="Semua peran"
                            emptyText="Tidak ada pilihan peran"
                            emptySearchText="Tidak ada hasil pencarian"
                            presentation="adaptive" width="100%"
                            onChange={(v) => { setRoleFilter(v); setPage(1); }} />
                    </div>
                    <div className="hr-filter">
                        <Selector label="Divisi"
                            options={(divisions ?? []).map((d) => ({
                                value: String(d.id), label: d.name,
                                description: d.code ? `Kode ${d.code}` : undefined,
                            }))}
                            value={divisionFilter} hasClear hasSearch
                            searchPlaceholder="Cari divisi…"
                            placeholder="Semua divisi"
                            emptyText="Belum ada divisi"
                            emptySearchText="Tidak ada hasil pencarian"
                            presentation="adaptive" width="100%"
                            onChange={(v) => { setDivisionFilter(v); setPage(1); }} />
                    </div>
                    {(search || roleFilter || divisionFilter) ? (
                        <Button label="Bersihkan filter" variant="ghost"
                            onClick={() => {
                                setSearch(''); setRoleFilter(null);
                                setDivisionFilter(null); setPage(1);
                            }} />
                    ) : null}
                    <span className="hr-chip-note">
                        {visible.length} dari {employees.length} karyawan
                    </span>
                </div>
                {visible.length === 0 ? (
                    <p className="empty">Tidak ada karyawan yang cocok dengan pencarian/filter.</p>
                ) : (
                <table>
                    <thead>
                        <tr>
                            <th>Nama</th><th>Kantor / Shift</th><th>Gaji pokok</th>
                            <th>Perangkat</th><th>Wajah</th><th>Aksi</th>
                        </tr>
                    </thead>
                    <tbody>
                        {pageRows.map((employee) => (
                            <tr key={employee.id}>
                                <td data-label="Nama">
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
                                        ? <><br />Atasan: {[employee.supervisor.name,
                                            employee.supervisor.position,
                                            employee.supervisor.employee_number
                                                ? `NIK ${employee.supervisor.employee_number}` : null]
                                            .filter(Boolean).join(' · ')}</>
                                        : null}
                                    {employee.subordinate_count > 0
                                        ? <><br />{employee.subordinate_count} bawahan langsung</>
                                        : null}
                                </td>
                                <td data-label="Kantor / Shift">{employee.office_name ?? '-'}<br />{employee.shift_name ?? '-'}</td>
                                <td data-label="Gaji pokok">{rupiah(employee.base_salary)}</td>
                                <td data-label="Perangkat">
                                    {employee.device_bound ? 'Terikat' : 'Belum terikat'}
                                    {employee.device_flagged
                                        ? <><br /><span className="badge bad">Perangkat lain terdeteksi</span></>
                                        : null}
                                </td>
                                <td data-label="Wajah">
                                    {employee.face_enrolled ? 'Terdaftar' : 'Belum daftar'}
                                    {employee.face_enrolled
                                        ? <><br />{employee.face_pin_set ? 'PIN aktif' : 'PIN belum dibuat'}</>
                                        : null}
                                    {employee.pending_face_change
                                        ? <><br /><span className="badge warn">Ganti wajah menunggu</span></>
                                        : null}
                                </td>
                                <td data-label="Aksi">
                                    <div className="row-actions">
                                        <Button label="Ubah" variant="ghost"
                                            onClick={() => setEditing(employee.id)} />
                                        <Button label="Lifecycle" variant="ghost"
                                            onClick={() => router.visit(
                                                `/admin/hr/lifecycle?employee=${employee.id}`)} />
                                        <Button label="Reset perangkat" variant="ghost"
                                            onClick={() => ask(
                                                `/admin/employees/${employee.id}/reset-device`,
                                                'Reset perangkat karyawan?',
                                                `Ikatan perangkat ${employee.name} dilepas; absensi berikutnya mengikat perangkat baru.`)} />
                                        <Button label="Reset wajah" variant="destructive"
                                            onClick={() => ask(
                                                `/admin/employees/${employee.id}/reset-face`,
                                                'Reset wajah karyawan?',
                                                `Template wajah ${employee.name} dihapus dan harus didaftarkan ulang.`,
                                                true)} />
                                    </div>
                                </td>
                            </tr>
                        ))}
                    </tbody>
                </table>
                )}
                {visible.length > 0 ? (
                    <div className="hr-pagination">
                        <span>
                            {visible.length} karyawan · halaman {safePage}
                            {' '}dari {totalPages}
                        </span>
                        <Pagination
                            page={safePage}
                            onChange={setPage}
                            totalItems={visible.length}
                            pageSize={perPage}
                            pageSizeOptions={[10, 20, 50]}
                            onPageSizeChange={(n) => {
                                setPerPage(n); setPage(1);
                            }}
                            label="Halaman karyawan"
                        />
                    </div>
                ) : null}
            </div>
            <Drawer
                isOpen={editing !== null}
                onOpenChange={(open) => { if (!open) setEditing(null); }}
                side="end"
                width="min(620px, 100vw)"
                padding={0}
                experimental={{ isFullWidthOnMobile: true }}
                label="Ubah karyawan"
            >
                {editing ? (
                    <div className="hr-sheet">
                        <h2>
                            Ubah karyawan — {employees.find(
                                (e) => e.id === editing)?.name}
                        </h2>
                        <EditEmployee
                            key={editing}
                            employee={employees.find((e) => e.id === editing)}
                            employees={employees}
                            offices={offices}
                            shifts={shifts}
                            divisions={divisions}
                            onDone={() => setEditing(null)}
                        />
                    </div>
                ) : null}
            </Drawer>
            <Dialog isOpen={confirm !== null}
                onOpenChange={(open) => { if (!open && !busy) setConfirm(null); }}
                purpose="form" width="min(440px, calc(100vw - 24px))">
                {confirm ? (
                    <div className="hr-confirm">
                        <h2>{confirm.title}</h2>
                        <p>{confirm.body}</p>
                        {confirmError ? (
                            <div className="error" role="alert">{confirmError}</div>
                        ) : null}
                        <div className="row-actions hr-confirm-actions">
                            <Button label="Batal" variant="ghost" isDisabled={busy}
                                onClick={() => setConfirm(null)} />
                            <Button label={busy ? 'Memproses...' : 'Ya, lanjutkan'}
                                variant={confirm.destructive ? 'destructive' : 'primary'}
                                isLoading={busy} onClick={runConfirm} />
                        </div>
                    </div>
                ) : null}
            </Dialog>
        </AdminLayout>
    );
}
