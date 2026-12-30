import { router, useForm } from '@inertiajs/react';
import { useState } from 'react';
import AdminLayout from '../../layouts/AdminLayout.jsx';

function HolidayForm({ holiday, onDone }) {
    const form = useForm({
        date: holiday?.date ?? '',
        name: holiday?.name ?? '',
        description: holiday?.description ?? '',
        letter_name: holiday?.letter_name ?? '',
        letter_url: holiday?.letter_url ?? '',
    });
    const submit = (e) => {
        e.preventDefault();
        form.post(holiday ? `/admin/holidays/${holiday.id}` : '/admin/holidays',
            { onSuccess: onDone });
    };
    return (
        <form className="grid" onSubmit={submit}>
            <div className="field">
                <label>Tanggal</label>
                <input type="date" value={form.data.date} required
                    onChange={(e) => form.setData('date', e.target.value)} />
            </div>
            <div className="field">
                <label>Nama hari libur</label>
                <input value={form.data.name} required
                    onChange={(e) => form.setData('name', e.target.value)} />
            </div>
            <div className="field">
                <label>Keterangan</label>
                <input value={form.data.description}
                    onChange={(e) => form.setData('description', e.target.value)} />
            </div>
            <div className="field">
                <label>Nama surat keterangan</label>
                <input value={form.data.letter_name}
                    onChange={(e) => form.setData('letter_name', e.target.value)} />
            </div>
            <div className="field">
                <label>Tautan surat (kosongkan untuk menghapus)</label>
                <input value={form.data.letter_url}
                    onChange={(e) => form.setData('letter_url', e.target.value)} />
            </div>
            <div className="row-actions">
                <button type="submit" className="btn small" disabled={form.processing}>
                    {holiday ? 'Simpan' : 'Tambah hari libur'}
                </button>
                {onDone ? (
                    <button type="button" className="btn ghost small" onClick={onDone}>Batal</button>
                ) : null}
            </div>
        </form>
    );
}

export default function Holidays({ month, holidays }) {
    const [editing, setEditing] = useState(null);
    return (
        <AdminLayout title="Hari Libur"
            sub="Kalender libur: absen pada hari libur adalah absen luar jam kerja dan hari libur tidak dihitung hari kerja pada rekap.">
            <div className="panel">
                <div className="field" style={{ maxWidth: 220, marginBottom: 14 }}>
                    <label htmlFor="month">Bulan</label>
                    <input id="month" type="month" value={month}
                        onChange={(e) => router.get('/admin/holidays', { month: e.target.value })} />
                </div>
                {holidays.length === 0 ? <p className="empty">Belum ada hari libur pada bulan ini.</p> : (
                    <table>
                        <thead>
                            <tr><th>Tanggal</th><th>Nama</th><th>Keterangan</th><th>Aksi</th></tr>
                        </thead>
                        <tbody>
                            {holidays.map((holiday) => (
                                <tr key={holiday.id}>
                                    <td>{holiday.date}</td>
                                    <td><strong>{holiday.name}</strong></td>
                                    <td>{holiday.description || '-'}
                                        {holiday.letter_url ? <><br /><a href={holiday.letter_url} target="_blank" rel="noreferrer">{holiday.letter_name ?? 'Surat keterangan'}</a></> : null}
                                    </td>
                                    <td>
                                        <div className="row-actions">
                                            <button type="button" className="btn ghost small"
                                                onClick={() => setEditing(editing === holiday.id ? null : holiday.id)}>
                                                Ubah
                                            </button>
                                            <button type="button" className="btn danger small"
                                                onClick={() => router.post(`/admin/holidays/${holiday.id}/delete`)}>
                                                Hapus
                                            </button>
                                        </div>
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                )}
            </div>
            <div className="panel">
                <h2>{editing ? 'Ubah hari libur' : 'Tambah hari libur'}</h2>
                <HolidayForm
                    key={editing ?? 'new'}
                    holiday={holidays.find((h) => h.id === editing)}
                    onDone={() => setEditing(null)}
                />
            </div>
        </AdminLayout>
    );
}
