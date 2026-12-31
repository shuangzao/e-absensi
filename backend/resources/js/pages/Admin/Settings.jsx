import { useForm } from '@inertiajs/react';
import { Button } from '@astryxdesign/core/Button';
import { NumberInput } from '@astryxdesign/core/NumberInput';
import { Slider } from '@astryxdesign/core/Slider';
import AdminLayout from '../../layouts/AdminLayout.jsx';

// Pengaturan tarif lembur: pembagi gaji (slider + angka), pengali
// jam pertama/berikutnya (angka). Error server tampil per field;
// form tidak reset sebelum server menjawab (Inertia useForm).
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
    const status = (key) => (form.errors[key]
        ? { type: 'error', message: form.errors[key] } : undefined);
    return (
        <AdminLayout title="Pengaturan Lembur"
            sub="Tarif lembur: upah sejam = gaji pokok / pembagi; jam pertama dan jam berikutnya memakai pengali di bawah. Pengajuan lembur yang sudah dibuat menyimpan snapshot tarifnya, jadi perubahan di sini hanya berlaku untuk pengajuan baru.">
            <div className="panel">
                <h2>Tarif lembur</h2>
                <form className="grid" onSubmit={submit} noValidate>
                    <div className="field">
                        <Slider label="Pembagi gaji (divisor)"
                            value={Number(form.data.divisor) || 173}
                            min={1} max={300} step={1} valueDisplay="text"
                            formatValue={(v) => `gaji / ${v}`} width="100%"
                            status={status('divisor')}
                            onChange={(v) => form.setData('divisor', v)} />
                        <small className="hr-hint">Bawaan 173.</small>
                    </div>
                    <div className="field">
                        <NumberInput label="Pengali jam pertama" isRequired hasClear
                            value={form.data.first_multiplier} min={0} step={0.1}
                            status={status('first_multiplier')} width="100%"
                            description="Bawaan 1,5 kali upah sejam."
                            onChange={(v) => form.setData('first_multiplier', v)} />
                    </div>
                    <div className="field">
                        <NumberInput label="Pengali jam berikutnya" isRequired hasClear
                            value={form.data.next_multiplier} min={0} step={0.1}
                            status={status('next_multiplier')} width="100%"
                            description="Bawaan 2 kali upah sejam."
                            onChange={(v) => form.setData('next_multiplier', v)} />
                    </div>
                    {Object.keys(form.errors).length > 0 ? (
                        <div className="error" role="alert">
                            {Object.values(form.errors).join(' ')}
                        </div>
                    ) : null}
                    <div className="row-actions">
                        <Button label={form.processing ? 'Menyimpan...' : 'Simpan pengaturan'}
                            variant="primary" type="submit" isLoading={form.processing} />
                    </div>
                </form>
            </div>
        </AdminLayout>
    );
}
