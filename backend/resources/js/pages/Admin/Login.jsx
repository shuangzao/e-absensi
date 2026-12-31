import { useForm } from '@inertiajs/react';
import { Button } from '@astryxdesign/core/Button';
import { TextInput } from '@astryxdesign/core/TextInput';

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
            <div className="login-card">
                <h1>E-Absensi Admin</h1>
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
        </div>
    );
}
