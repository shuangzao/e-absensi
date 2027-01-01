import { Link } from '@inertiajs/react';

export default function Error({ status }) {
    return (
        <div className="login-wrap">
            <aside className="login-brand">
                <div className="login-brand-mark">
                    <span className="mark" aria-hidden="true">E</span>
                    <span>E-Absensi</span>
                </div>
                <div>
                    <h2>Halaman tidak ditemukan.</h2>
                    <p>Alamat yang dibuka tidak tersedia di panel admin.</p>
                </div>
                <p className="login-brand-foot">Nezha Workforce · Panel Admin</p>
            </aside>
            <main className="login-side">
                <div className="login-card">
                    <h1>{status ?? 404}</h1>
                    <p className="sub">Halaman tidak ditemukan atau terjadi kesalahan.</p>
                    <Link className="btn" href="/admin">Ke Dashboard</Link>
                </div>
            </main>
        </div>
    );
}
