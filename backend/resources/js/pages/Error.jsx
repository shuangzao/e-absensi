import { Link } from '@inertiajs/react';

export default function Error({ status }) {
    return (
        <div className="login-wrap">
            <div className="login-card">
                <h1>{status ?? 404}</h1>
                <p className="sub">Halaman tidak ditemukan atau terjadi kesalahan.</p>
                <Link className="btn" href="/admin">Ke Dashboard</Link>
            </div>
        </div>
    );
}
