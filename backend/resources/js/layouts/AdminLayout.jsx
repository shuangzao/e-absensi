import { Link, router, usePage } from '@inertiajs/react';

const NAV = [
    ['/admin', 'Dashboard'],
    ['/admin/employees', 'Karyawan'],
    ['/admin/attendance', 'Absensi'],
    ['/admin/approvals', 'Approval'],
    ['/admin/offices', 'Kantor'],
    ['/admin/shifts', 'Shift & Istirahat'],
    ['/admin/reports', 'Laporan'],
    ['/admin/holidays', 'Hari Libur'],
    ['/admin/settings', 'Pengaturan'],
];

export default function AdminLayout({ title, sub, children }) {
    const page = usePage();
    const user = page.props.auth?.user;
    const toast = page.flash?.toast;
    const url = page.url.split('?')[0];

    return (
        <div className="shell">
            <aside className="sidebar">
                <div className="brand">
                    E-Absensi
                    <small>Panel Admin</small>
                </div>
                {NAV.map(([href, label]) => (
                    <Link
                        key={href}
                        href={href}
                        className={`nav-link${url === href ? ' active' : ''}`}
                    >
                        {label}
                    </Link>
                ))}
                <div className="sidebar-foot">
                    <div className="who">
                        <strong>{user?.name ?? 'Admin'}</strong>
                        {user?.username}
                    </div>
                    <button
                        type="button"
                        className="btn ghost small"
                        onClick={() => router.post('/admin/logout')}
                    >
                        Keluar
                    </button>
                </div>
            </aside>
            <main className="main">
                <h1>{title}</h1>
                {sub ? <p className="sub">{sub}</p> : null}
                {typeof toast === 'string' && toast ? (
                    <div className="toast" role="status">{toast}</div>
                ) : null}
                {children}
            </main>
        </div>
    );
}

export function StatusBadge({ status }) {
    const map = {
        hadir: ['ok', 'Hadir'],
        telat: ['warn', 'Telat'],
        pending: ['warn', 'Menunggu'],
        pending_target: ['warn', 'Menunggu rekan'],
        pending_approval: ['warn', 'Menunggu atasan/admin'],
        disetujui: ['ok', 'Disetujui'],
        approved: ['ok', 'Disetujui'],
        rejected: ['bad', 'Ditolak'],
        ditolak: ['bad', 'Ditolak'],
        sedang_istirahat: ['warn', 'Sedang istirahat'],
        selesai_istirahat: ['ok', 'Selesai istirahat'],
        belum_istirahat: ['', 'Belum istirahat'],
    };
    const [cls, label] = map[status] ?? ['', status ?? '-'];
    return <span className={`badge ${cls}`}>{label}</span>;
}

export function timeOf(value) {
    if (!value) return '-';
    const part = String(value).slice(11, 16);
    return part || String(value);
}

export function rupiah(value) {
    return new Intl.NumberFormat('id-ID', {
        style: 'currency',
        currency: 'IDR',
        maximumFractionDigits: 0,
    }).format(value ?? 0);
}
