import { useForm } from '@inertiajs/react';
import AdminLayout from '../../layouts/AdminLayout.jsx';

export default function Settings({ settings }) {
    const overtime = settings?.overtime ?? {};
    const form = useForm({
        divisor: overtime.divisor ?? 173,
        first_multiplier: overtime.first_multiplier ?? 1.5,
        next_multiplier: overtime.next_multiplier ?? 2,
    });
    const submit = (e) => {
        e.preventDefault();
        form.transform((data) => ({
            divisor: Number(data.divisor),
            first_multiplier: Number(data.first_multiplier),
            next_multiplier: Number(data.next_multiplier),
        }));
        form.post('/admin/settings');
    };
    const field = (label, key, hint) => (
        <div className="field">
            <label>{label}</label>
            <input type="number" step="any" min="0" required value={form.data[key]}
                onChange={(e) => form.setData(key, e.target.value)} />
            {hint ? <small>{hint}</small> : null}
        </div>
    );
    return (
        <AdminLayout title="Pengaturan"
            sub="Tarif lembur: upah sejam = gaji pokok / pembagi; jam pertama dan jam berikutnya memakai pengali di bawah. Pengajuan lembur yang sudah dibuat menyimpan snapshot tarifnya, jadi perubahan di sini hanya berlaku untuk pengajuan baru.">
            <div className="panel">
                <h2>Tarif lembur</h2>
                <form className="grid" onSubmit={submit}>
                    {field('Pembagi gaji (divisor)', 'divisor', 'Bawaan 173.')}
                    {field('Pengali jam pertama', 'first_multiplier', 'Bawaan 1,5.')}
                    {field('Pengali jam berikutnya', 'next_multiplier', 'Bawaan 2.')}
                    <div className="row-actions">
                        <button type="submit" className="btn small" disabled={form.processing}>
                            Simpan pengaturan
                        </button>
                    </div>
                </form>
            </div>
        </AdminLayout>
    );
}
