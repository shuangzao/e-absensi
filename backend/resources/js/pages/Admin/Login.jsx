import { useForm } from '@inertiajs/react';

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
                <form onSubmit={submit}>
                    {serverError ? <div className="error" role="alert">{serverError}</div> : null}
                    <div className="field">
                        <label htmlFor="username">Username</label>
                        <input
                            id="username"
                            autoComplete="username"
                            value={form.data.username}
                            onChange={(e) => form.setData('username', e.target.value)}
                            required
                        />
                    </div>
                    <div className="field">
                        <label htmlFor="password">Kata sandi</label>
                        <input
                            id="password"
                            type="password"
                            autoComplete="current-password"
                            value={form.data.password}
                            onChange={(e) => form.setData('password', e.target.value)}
                            required
                        />
                    </div>
                    <button type="submit" className="btn" disabled={form.processing}>
                        {form.processing ? 'Memeriksa...' : 'Masuk'}
                    </button>
                </form>
            </div>
        </div>
    );
}
