import { router, useForm } from '@inertiajs/react';
import { useState } from 'react';
import AdminLayout from '../../layouts/AdminLayout.jsx';

function OfficeForm({ office, onDone }) {
    const form = useForm({
        name: office?.name ?? '',
        address: office?.address ?? '',
        latitude: office?.latitude ?? '',
        longitude: office?.longitude ?? '',
        radius_m: office?.radius_m ?? 200,
    });
    const submit = (e) => {
        e.preventDefault();
        form.transform((data) => ({
            ...data,
            latitude: Number(data.latitude),
            longitude: Number(data.longitude),
            radius_m: Number(data.radius_m),
        }));
        form.post(office ? `/admin/offices/${office.id}` : '/admin/offices', { onSuccess: onDone });
    };
    const field = (label, key, props = {}) => (
        <div className="field">
            <label>{label}</label>
            <input value={form.data[key]} onChange={(e) => form.setData(key, e.target.value)} {...props} />
        </div>
    );
    return (
        <form className="grid" onSubmit={submit}>
            {field('Nama kantor', 'name', { required: true })}
            {field('Alamat', 'address')}
            {field('Latitude', 'latitude', { required: true, step: 'any', type: 'number' })}
            {field('Longitude', 'longitude', { required: true, step: 'any', type: 'number' })}
            {field('Radius geofence (meter)', 'radius_m', { required: true, min: 10, type: 'number' })}
            <div className="row-actions">
                <button type="submit" className="btn small" disabled={form.processing}>
                    {office ? 'Simpan' : 'Tambah kantor'}
                </button>
                {onDone ? (
                    <button type="button" className="btn ghost small" onClick={onDone}>Batal</button>
                ) : null}
            </div>
        </form>
    );
}

export default function Offices({ offices }) {
    const [editing, setEditing] = useState(null);
    return (
        <AdminLayout title="Kantor" sub="Lokasi dan radius geofence absensi.">
            <div className="panel">
                <table>
                    <thead>
                        <tr><th>Nama</th><th>Alamat</th><th>Koordinat</th><th>Radius</th><th>Aksi</th></tr>
                    </thead>
                    <tbody>
                        {offices.map((office) => (
                            <tr key={office.id}>
                                <td><strong>{office.name}</strong></td>
                                <td>{office.address}</td>
                                <td>{office.latitude}, {office.longitude}</td>
                                <td>{office.radius_m} m</td>
                                <td>
                                    <div className="row-actions">
                                        <button type="button" className="btn ghost small"
                                            onClick={() => setEditing(editing === office.id ? null : office.id)}>
                                            Ubah
                                        </button>
                                        <button type="button" className="btn danger small"
                                            onClick={() => router.post(`/admin/offices/${office.id}/delete`)}>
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
                <h2>{editing ? 'Ubah kantor' : 'Tambah kantor'}</h2>
                <OfficeForm
                    key={editing ?? 'new'}
                    office={offices.find((o) => o.id === editing) ?? null}
                    onDone={() => setEditing(null)}
                />
            </div>
        </AdminLayout>
    );
}
