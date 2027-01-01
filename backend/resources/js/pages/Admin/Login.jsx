import { useForm } from '@inertiajs/react';
import { Check } from 'lucide-react';
import { Button } from '@astryxdesign/core/Button';
import { TextInput } from '@astryxdesign/core/TextInput';

// Login panel admin: panel brand aplikasi di kiri, form di kanan.
// Input/tombol adalah komponen Astryx apa adanya.
export default function Login({ error }) {
    const form = useForm({ username: '', password: '' });

    const submit = (e) => {
        e.preventDefault();
        // Error server (termasuk 429 throttle login) ditampilkan apa
        // adanya lewat prop error / form.errors; tidak ditebak panel.
        form.post('/admin/login', { preserveScroll: true });
    };
    const serverError = error ?? form.errors?.username ?? form.errors?.password;

    return (
        <div className="login-wrap">
            <aside className="login-brand">
                <div className="login-brand-mark">
                    <span className="mark" aria-hidden="true">E</span>
                    <span>E-Absensi</span>
                </div>
                <div>
                    <h2>Kehadiran dan HR perusahaan, satu panel.</h2>
                    <p>
                        Absensi wajah dan GPS, persetujuan bertingkat,
                        shift, cuti, lembur, sampai slip gaji — dikelola
                        dari satu tempat.
                    </p>
                    <ul className="login-brand-points">
                        <li><span className="dot" aria-hidden="true"><Check size={13} strokeWidth={3} /></span> Verifikasi wajah anti-titip</li>
                        <li><span className="dot" aria-hidden="true"><Check size={13} strokeWidth={3} /></span> Workflow persetujuan bertingkat</li>
                        <li><span className="dot" aria-hidden="true"><Check size={13} strokeWidth={3} /></span> Audit trail setiap keputusan</li>
                    </ul>
                </div>
                <p className="login-brand-foot">Nezha Workforce · Panel Admin</p>
            </aside>
            <main className="login-side">
                <div className="login-card">
                    <h1>Masuk</h1>
                    <p className="sub">Masuk dengan akun administrator.</p>
                    <form onSubmit={submit} noValidate>
                        {serverError ? <div className="error" role="alert">{serverError}</div> : null}
                        <div className="field">
                            <TextInput label="Username" isRequired hasClear
                                autoComplete="username"
                                value={form.data.username} width="100%"
                                onChange={(v) => form.setData('username', v)} />
                        </div>
                        <div className="field">
                            <TextInput label="Kata sandi" type="password" isRequired
                                autoComplete="current-password"
                                value={form.data.password} width="100%"
                                onChange={(v) => form.setData('password', v)} />
                        </div>
                        <Button label={form.processing ? 'Memeriksa...' : 'Masuk'}
                            variant="primary" type="submit" isLoading={form.processing} />
                    </form>
                </div>
            </main>
        </div>
    );
}
