import { router, useForm } from '@inertiajs/react';
import { Button } from '@astryxdesign/core/Button';
import { Dialog } from '@astryxdesign/core/Dialog';
import { Drawer } from '@astryxdesign/core/Drawer';
import { NumberInput } from '@astryxdesign/core/NumberInput';
import { Slider } from '@astryxdesign/core/Slider';
import { TextInput } from '@astryxdesign/core/TextInput';
import { useState } from 'react';
import AdminLayout from '../../layouts/AdminLayout.jsx';

// Kantor: nama, alamat, koordinat geofence (angka), radius slider.
// Error server tampil per field + banner; dialog hapus tidak tutup
// sebelum server menjawab.
function OfficeForm({ office, onDone }) {
    const form = useForm({
        name: office?.name ?? '',
        address: office?.address ?? '',
        latitude: office?.latitude ?? null,
        longitude: office?.longitude ?? null,
        radius_m: office?.radius_m ?? 200,
    });
    const submit = (e) => {
        e.preventDefault();
        form.transform((data) => ({
            ...data,
            latitude: data.latitude === null ? null : Number(data.latitude),
            longitude: data.longitude === null ? null : Number(data.longitude),
            radius_m: Number(data.radius_m),
        }));
        form.post(office ? `/admin/offices/${office.id}` : '/admin/offices',
            { onSuccess: onDone });
    };
    const status = (key) => (form.errors[key]
        ? { type: 'error', message: form.errors[key] } : undefined);
    return (
        <form className="grid" onSubmit={submit} noValidate>
            <div className="field">
                <TextInput label="Nama kantor" isRequired hasClear
                    value={form.data.name} status={status('name')} width="100%"
                    placeholder="mis. Kantor Pusat Sumedang"
                    onChange={(v) => form.setData('name', v)} />
            </div>
            <div className="field">
                <TextInput label="Alamat" hasClear
                    value={form.data.address} status={status('address')} width="100%"
                    onChange={(v) => form.setData('address', v)} />
            </div>
            <div className="field">
                <NumberInput label="Latitude" isRequired hasClear
                    value={form.data.latitude} step={0.000001}
                    min={-90} max={90} status={status('latitude')} width="100%"
                    description="Koordinat titik pusat geofence (-90 s.d. 90)."
                    onChange={(v) => form.setData('latitude', v)} />
            </div>
            <div className="field">
                <NumberInput label="Longitude" isRequired hasClear
                    value={form.data.longitude} step={0.000001}
                    min={-180} max={180} status={status('longitude')} width="100%"
                    description="Koordinat titik pusat geofence (-180 s.d. 180)."
                    onChange={(v) => form.setData('longitude', v)} />
            </div>
            <div className="field">
                <Slider label="Radius geofence" value={Number(form.data.radius_m) || 0}
                    min={10} max={2000} step={10} valueDisplay="text"
                    formatValue={(v) => `${v} m`} width="100%"
                    status={status('radius_m')}
                    onChange={(v) => form.setData('radius_m', v)} />
            </div>
            {Object.keys(form.errors).length > 0 ? (
                <div className="error" role="alert">
                    {Object.values(form.errors).join(' ')}
                </div>
            ) : null}
            <div className="row-actions hr-sheet-actions">
                <Button label={form.processing ? 'Menyimpan...'
                    : office ? 'Simpan' : 'Tambah kantor'}
                    variant="primary" type="submit" isLoading={form.processing} />
                {onDone ? (
                    <Button label="Batal" variant="ghost" isDisabled={form.processing}
                        onClick={onDone} />
                ) : null}
            </div>
        </form>
    );
}

export default function Offices({ offices }) {
    const [editing, setEditing] = useState(null);
    const [deleting, setDeleting] = useState(null);
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState('');
    const remove = () => {
        if (!deleting || busy) return;
        setBusy(true);
        setError('');
        router.post(`/admin/offices/${deleting.id}/delete`, {}, {
            onSuccess: () => setDeleting(null),
            onError: (errors) => setError(
                Object.values(errors).join(' ') || 'Gagal menghapus kantor.'),
            onFinish: () => setBusy(false),
        });
    };
    return (
        <AdminLayout title="Kantor" sub="Lokasi dan radius geofence absensi."
            actions={(
                <Button label="+ Kantor baru" variant="primary"
                    onClick={() => setEditing('new')} />
            )}>
            <div className="panel">
                {offices.length === 0 ? (
                    <p className="empty">Belum ada kantor. Tambahkan kantor pertama lewat tombol di atas.</p>
                ) : (
                    <table>
                        <thead>
                            <tr><th>Nama</th><th>Alamat</th><th>Koordinat</th><th>Radius</th><th>Aksi</th></tr>
                        </thead>
                        <tbody>
                            {offices.map((office) => (
                                <tr key={office.id}>
                                    <td data-label="Nama"><strong>{office.name}</strong></td>
                                    <td data-label="Alamat">{office.address || '-'}</td>
                                    <td data-label="Koordinat">{office.latitude}, {office.longitude}</td>
                                    <td data-label="Radius">{office.radius_m} m</td>
                                    <td>
                                        <div className="row-actions">
                                            <Button label="Ubah" variant="ghost"
                                                onClick={() => setEditing(office.id)} />
                                            <Button label="Hapus" variant="destructive"
                                                onClick={() => { setError(''); setDeleting(office); }} />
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
                label={editing === 'new' ? 'Tambah kantor' : 'Ubah kantor'}
            >
                {editing !== null ? (
                    <div className="hr-sheet">
                        <h2>{editing === 'new'
                            ? 'Tambah kantor' : 'Ubah kantor'}</h2>
                <OfficeForm
                    key={editing}
                    office={offices.find((o) => o.id === editing) ?? null}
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
                        <h2>Hapus kantor ini?</h2>
                        <p><strong>{deleting.name}</strong> dihapus dari daftar kantor.
                            Karyawan yang terhubung mungkin perlu dipindah dulu.</p>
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
