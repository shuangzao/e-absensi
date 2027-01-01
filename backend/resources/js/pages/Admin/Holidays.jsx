import { router, useForm } from '@inertiajs/react';
import { Button } from '@astryxdesign/core/Button';
import { DateInput } from '@astryxdesign/core/DateInput';
import { Dialog } from '@astryxdesign/core/Dialog';
import { Drawer } from '@astryxdesign/core/Drawer';
import { FileInput } from '@astryxdesign/core/FileInput';
import { ProgressBar } from '@astryxdesign/core/ProgressBar';
import { TextInput } from '@astryxdesign/core/TextInput';
import { useState } from 'react';
import AdminLayout from '../../layouts/AdminLayout.jsx';
import {
    AttachmentBlock, PeriodInput, formatBytes, uploadFile,
} from '../../components/hr/HrResourcePage.jsx';

// Hari libur: tanggal DateInput Astryx, surat keterangan diunggah
// dropzone ke /api/uploads (bukan ketik tautan manual); hasil
// unggah mengisi letter_url/letter_name. Bulan filter Selector
// bulan/tahun.
function HolidayForm({ holiday, onDone }) {
    const form = useForm({
        date: holiday?.date ?? '',
        name: holiday?.name ?? '',
        description: holiday?.description ?? '',
        letter_name: holiday?.letter_name ?? '',
        letter_url: holiday?.letter_url ?? '',
    });
    const [file, setFile] = useState(null);
    const [upload, setUpload] = useState({ status: 'empty', progress: 0, error: null });
    const startUpload = (picked) => {
        if (!picked) return;
        setFile(picked);
        setUpload({ status: 'uploading', progress: 0, error: null });
        uploadFile(picked, 'attachment', (progress) => {
            setUpload((u) => ({ ...u, progress }));
        }).then((result) => {
            form.setData((data) => ({
                ...data,
                letter_url: result.url,
                letter_name: result.name,
            }));
            setUpload({ status: 'done', progress: 100, error: null });
        }).catch((err) => {
            setUpload({ status: 'error', progress: 0,
                        error: err?.message ?? 'Unggah gagal.' });
        });
    };
    const submit = (e) => {
        e.preventDefault();
        if (upload.status === 'uploading' || upload.status === 'error') return;
        form.post(holiday ? `/admin/holidays/${holiday.id}` : '/admin/holidays',
            { onSuccess: onDone });
    };
    const status = (key) => (form.errors[key]
        ? { type: 'error', message: form.errors[key] } : undefined);
    return (
        <form className="grid" onSubmit={submit} noValidate>
            <div className="field">
                <DateInput label="Tanggal" isRequired hasClear
                    value={form.data.date || undefined}
                    placeholder="Pilih tanggal…"
                    presentation="adaptive-bottom-sheet"
                    status={status('date')} width="100%"
                    onChange={(v) => form.setData('date', v ?? '')} />
            </div>
            <div className="field">
                <TextInput label="Nama hari libur" isRequired hasClear
                    value={form.data.name} status={status('name')} width="100%"
                    placeholder="mis. Hari Raya Idul Fitri"
                    onChange={(v) => form.setData('name', v)} />
            </div>
            <div className="field">
                <TextInput label="Keterangan" hasClear
                    value={form.data.description} status={status('description')}
                    width="100%"
                    onChange={(v) => form.setData('description', v)} />
            </div>
            <div className="field">
                <span>Surat keterangan (unggah berkas)</span>
                {form.data.letter_url ? (
                    <span style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
                        <AttachmentBlock attachment={{
                            url: form.data.letter_url,
                            name: form.data.letter_name || 'Surat keterangan',
                            mime: null, size: null,
                        }} />
                        <span className="row-actions">
                            <Button label="Hapus surat" variant="destructive"
                                onClick={() => form.setData((data) => ({
                                    ...data, letter_url: '', letter_name: '',
                                }))} />
                        </span>
                    </span>
                ) : null}
                <FileInput
                    label="Surat keterangan"
                    isLabelHidden
                    mode="dropzone"
                    value={file}
                    accept=".pdf,.jpg,.jpeg,.png,.webp"
                    isLoading={upload.status === 'uploading'}
                    placeholder="Seret surat ke sini atau klik untuk memilih"
                    width="100%"
                    onChange={(picked) => {
                        const f = Array.isArray(picked) ? picked[0] : picked;
                        if (f) startUpload(f);
                        else setFile(null);
                    }}
                />
                {file ? (
                    <small className="hr-hint">
                        {file.name} · {formatBytes(file.size)}
                        {file.type ? ` · ${file.type}` : ''}
                    </small>
                ) : null}
                {upload.status === 'uploading' ? (
                    <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
                        <ProgressBar label="Mengunggah surat keterangan"
                            value={upload.progress} max={100} />
                        <span>Mengunggah {upload.progress}%</span>
                    </span>
                ) : null}
                {upload.status === 'done' ? (
                    <small className="hr-hint" role="status">
                        Surat terunggah dan siap disimpan.
                    </small>
                ) : null}
                {upload.status === 'error' ? (
                    <span className="hr-field-error" role="alert">
                        {upload.error}{' '}
                        <Button label="Coba unggah lagi" variant="ghost"
                            onClick={() => startUpload(file)} />
                    </span>
                ) : null}
            </div>
            {Object.keys(form.errors).length > 0 ? (
                <div className="error" role="alert">
                    {Object.values(form.errors).join(' ')}
                </div>
            ) : null}
            <div className="row-actions">
                <Button label={form.processing ? 'Menyimpan...'
                    : holiday ? 'Simpan' : 'Tambah hari libur'}
                    variant="primary" type="submit"
                    isLoading={form.processing || upload.status === 'uploading'}
                    isDisabled={upload.status === 'error'} />
                {onDone ? (
                    <Button label="Batal" variant="ghost" isDisabled={form.processing}
                        onClick={onDone} />
                ) : null}
            </div>
        </form>
    );
}

export default function Holidays({ month, holidays }) {
    const [editing, setEditing] = useState(null);
    const [deleting, setDeleting] = useState(null);
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState('');
    const remove = () => {
        if (!deleting || busy) return;
        setBusy(true);
        setError('');
        router.post(`/admin/holidays/${deleting.id}/delete`, {}, {
            onSuccess: () => setDeleting(null),
            onError: (errors) => setError(
                Object.values(errors).join(' ') || 'Gagal menghapus hari libur.'),
            onFinish: () => setBusy(false),
        });
    };
    return (
        <AdminLayout title="Hari Libur"
            sub="Kalender libur: absen pada hari libur adalah absen luar jam kerja dan hari libur tidak dihitung hari kerja pada rekap."
            actions={(
                <Button label="+ Hari libur baru" variant="primary"
                    onClick={() => setEditing('new')} />
            )}>
            <div className="panel">
                <div style={{ maxWidth: 420, marginBottom: 14 }}>
                    <PeriodInput
                        label="Bulan"
                        value={month}
                        onChange={(v) => {
                            if (v) router.get('/admin/holidays', { month: v });
                        }}
                    />
                </div>
                {holidays.length === 0 ? <p className="empty">Belum ada hari libur pada bulan ini.</p> : (
                    <table>
                        <thead>
                            <tr><th>Tanggal</th><th>Nama</th><th>Keterangan</th><th>Surat</th><th>Aksi</th></tr>
                        </thead>
                        <tbody>
                            {holidays.map((holiday) => (
                                <tr key={holiday.id}>
                                    <td data-label="Tanggal">{holiday.date}</td>
                                    <td data-label="Nama"><strong>{holiday.name}</strong></td>
                                    <td data-label="Keterangan">{holiday.description || '-'}</td>
                                    <td data-label="Surat">
                                        {holiday.letter_url ? (
                                            <AttachmentBlock compact attachment={{
                                                url: holiday.letter_url,
                                                name: holiday.letter_name ?? 'Surat keterangan',
                                                mime: holiday.letter_mime ?? null,
                                                size: holiday.letter_size ?? null,
                                            }} />
                                        ) : '-'}
                                    </td>
                                    <td>
                                        <div className="row-actions">
                                            <Button label="Ubah" variant="ghost"
                                                onClick={() => setEditing(holiday.id)} />
                                            <Button label="Hapus" variant="destructive"
                                                onClick={() => { setError(''); setDeleting(holiday); }} />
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
                label={editing === 'new' ? 'Tambah hari libur' : 'Ubah hari libur'}
            >
                {editing !== null ? (
                    <div className="hr-sheet">
                        <h2>{editing === 'new'
                            ? 'Tambah hari libur' : 'Ubah hari libur'}</h2>
                        <HolidayForm
                            key={editing}
                            holiday={holidays.find((h) => h.id === editing)}
                            onDone={() => setEditing(null)}
                        />
                    </div>
                ) : null}
            </Drawer>
            <Dialog isOpen={deleting !== null}
                onOpenChange={(open) => { if (!open && !busy) setDeleting(null); }}
                purpose="form" width="min(440px, 92vw)">
                {deleting ? (
                    <div className="hr-confirm">
                        <h2>Hapus hari libur ini?</h2>
                        <p><strong>{deleting.name}</strong> ({deleting.date}) dihapus
                            dari kalender libur.</p>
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
