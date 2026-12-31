import { router, usePage } from '@inertiajs/react';
import {
    AppShell,
    Button,
    SideNav,
    SideNavHeading,
    SideNavItem,
    SideNavSection,
    TopNav,
} from '@astryxdesign/core';

// Navigasi panel admin (Astryx AppShell + SideNav; drawer mobile otomatis
// dari AppShell di bawah breakpoint md). Rute HR: /admin/hr/{slug} —
// halaman Inertia Admin/Hr/*, data dari /api/hr/{resource}.
const SECTIONS = [
    ['Utama', [
        ['/admin', 'Dashboard'],
        ['/admin/employees', 'Karyawan'],
        ['/admin/attendance', 'Absensi'],
        ['/admin/approvals', 'Approval'],
        ['/admin/reports', 'Laporan'],
    ]],
    ['HR', [
        ['/admin/hr/divisions', 'Divisi'],
        ['/admin/hr/tasks', 'Tugas'],
        ['/admin/hr/announcements', 'Pengumuman'],
        ['/admin/hr/documents', 'Dokumen'],
        ['/admin/hr/reimbursements', 'Reimbursement'],
        ['/admin/hr/assets', 'Aset'],
        ['/admin/hr/surveys', 'Survei'],
        ['/admin/hr/payslips', 'Slip Gaji'],
        ['/admin/hr/wfh', 'WFH'],
        ['/admin/hr/audit', 'Audit'],
    ]],
    ['Sistem', [
        ['/admin/offices', 'Kantor'],
        ['/admin/shifts', 'Shift & Istirahat'],
        ['/admin/holidays', 'Hari Libur'],
        ['/admin/settings', 'Pengaturan'],
    ]],
];

export default function AdminLayout({ title, sub, actions, children }) {
    const page = usePage();
    const user = page.props.auth?.user;
    const toast = page.flash?.toast;
    const url = page.url.split('?')[0];

    const sideNav = (
        <SideNav
            header={(
                <SideNavHeading
                    heading="E-Absensi"
                    subheading="Panel Admin HR"
                    headingHref="/admin"
                />
            )}
            footer={(
                <div className="hr-sidenav-foot">
                    <div className="who">
                        <strong>{user?.name ?? 'Admin'}</strong>
                        <span>{user?.username ?? ''}</span>
                    </div>
                    <Button
                        label="Keluar"
                        variant="ghost"
                        onClick={() => router.post('/admin/logout')}
                    />
                </div>
            )}
        >
            {SECTIONS.map(([section, items]) => (
                <SideNavSection key={section} title={section}>
                    {items.map(([href, label]) => (
                        <SideNavItem
                            key={href}
                            label={label}
                            href={href}
                            isSelected={url === href}
                            onClick={(e) => {
                                e.preventDefault();
                                router.visit(href);
                            }}
                        />
                    ))}
                </SideNavSection>
            ))}
        </SideNav>
    );

    return (
        <AppShell
            variant="section"
            sideNav={sideNav}
            topNav={(
                <TopNav
                    label="Panel Admin E-Absensi"
                    heading={<strong className="hr-topnav-title">{title}</strong>}
                    endContent={actions ?? null}
                />
            )}
            mobileNav={{ breakpoint: 'md' }}
        >
            <main className="main hr-main">
                <h1>{title}</h1>
                {sub ? <p className="sub">{sub}</p> : null}
                {typeof toast === 'string' && toast ? (
                    <div className="toast" role="status">{toast}</div>
                ) : null}
                {children}
            </main>
        </AppShell>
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
