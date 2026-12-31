import { router, usePage } from '@inertiajs/react';
import { AppShell } from '@astryxdesign/core/AppShell';
import { Button } from '@astryxdesign/core/Button';
import {
    SideNav,
    SideNavHeading,
    SideNavItem,
    SideNavSection,
} from '@astryxdesign/core/SideNav';
import { TopNav } from '@astryxdesign/core/TopNav';

// Navigasi panel admin (Astryx AppShell + SideNav; drawer mobile otomatis
// dari AppShell di bawah breakpoint md). Rute HR: /admin/hr/{slug} —
// halaman Inertia Admin/Hr/*, data dari /api/hr/{resource}.
//
// RBAC panel: menu disaring per role kanonik backend
// (owner/hr/manager/supervisor/employee, domain/rbac.rs). Sumber role:
// shared prop Inertia `auth.user.role_canonical` (fallback `role` lama:
// admin->owner, hrd->hr, manajer->manager, atasan->supervisor,
// karyawan->employee). Backend tetap penegak izin; penyembunyian menu
// di sini hanya agar UI tidak menawarkan aksi yang pasti ditolak.
//
// CATATAN backend: shared prop auth + login panel untuk
// manager/supervisor belum ada (login saat ini hanya owner/HR), jadi
// bila prop tidak dikirim panel menganggap sesi owner/HR sesuai
// gerbang login yang berlaku. Begitu backend mengirim prop auth,
// saringan ini langsung aktif tanpa perubahan panel.
export const ROLES = ['owner', 'hr', 'manager', 'supervisor', 'employee'];

export function normalizeRole(raw) {
    switch (String(raw ?? '').trim().toLowerCase()) {
        case 'owner': case 'admin': return 'owner';
        case 'hr': case 'hrd': case 'human_resources': return 'hr';
        case 'manager': case 'manajer': return 'manager';
        case 'supervisor': case 'atasan': return 'supervisor';
        case 'employee': case 'karyawan': return 'employee';
        default: return null;
    }
}

export function roleOf(user) {
    return normalizeRole(user?.role_canonical ?? user?.role);
}

export function useCurrentUser() {
    const page = usePage();
    const user = page.props.auth?.user ?? null;
    // Tanpa shared prop auth, gerbang login panel hanya meloloskan
    // owner/HR; anggap 'hr' (bukan owner) agar aksi khusus owner
    // tidak ditawarkan atas dasar tebakan.
    return { user, role: roleOf(user) ?? 'hr', roleKnown: roleOf(user) !== null };
}

export function canRole(role, allowed) {
    if (!allowed) return true;
    if (allowed === true) return true;
    if (allowed === false) return false;
    return Array.isArray(allowed) && allowed.includes(role);
}

export const ROLE_LABEL = {
    owner: 'Owner', hr: 'HR', manager: 'Manager',
    supervisor: 'Supervisor', employee: 'Karyawan',
};

const ADMIN = ['owner', 'hr'];
const MANAGER_UP = ['owner', 'hr', 'manager'];
const APPROVER = ['owner', 'hr', 'manager', 'supervisor'];

// [href, label, role yang boleh melihat menu]
const SECTIONS = [
    ['Utama', [
        ['/admin', 'Dashboard', APPROVER],
        ['/admin/employees', 'Karyawan', ADMIN],
        ['/admin/attendance', 'Absensi', ADMIN],
        ['/admin/approvals', 'Approval', APPROVER],
        ['/admin/reports', 'Laporan', ADMIN],
    ]],
    ['HR', [
        ['/admin/hr/divisions', 'Divisi', MANAGER_UP],
        ['/admin/hr/tasks', 'Tugas', APPROVER],
        ['/admin/hr/announcements', 'Pengumuman', MANAGER_UP],
        ['/admin/hr/documents', 'Dokumen', ADMIN],
        ['/admin/hr/reimbursements', 'Reimbursement', APPROVER],
        ['/admin/hr/assets', 'Aset', MANAGER_UP],
        ['/admin/hr/surveys', 'Survei', MANAGER_UP],
        ['/admin/hr/payslips', 'Slip Gaji', ADMIN],
        ['/admin/hr/wfh', 'WFH', APPROVER],
        ['/admin/hr/audit', 'Audit', ADMIN],
    ]],
    ['Sistem', [
        ['/admin/offices', 'Kantor', ADMIN],
        ['/admin/shifts', 'Shift & Istirahat', ADMIN],
        ['/admin/holidays', 'Hari Libur', ADMIN],
        ['/admin/settings', 'Pengaturan', ADMIN],
    ]],
];

export default function AdminLayout({ title, sub, actions, children }) {
    const page = usePage();
    const { user, role } = useCurrentUser();
    const toast = page.flash?.toast;
    const url = page.url.split('?')[0];
    const sections = SECTIONS
        .map(([section, items]) => [section, items.filter(([, , roles]) => canRole(role, roles))])
        .filter(([, items]) => items.length > 0);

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
                        <span>
                            {[user?.username, ROLE_LABEL[role]].filter(Boolean).join(' · ')}
                        </span>
                    </div>
                    <Button
                        label="Keluar"
                        variant="ghost"
                        onClick={() => router.post('/admin/logout')}
                    />
                </div>
            )}
        >
            {sections.map(([section, items]) => (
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
                {role === 'employee' ? (
                    <div className="toast" role="alert">
                        Panel admin hanya untuk owner/HR/manager/supervisor.
                        Karyawan memakai aplikasi E-Absensi.
                    </div>
                ) : children}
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
        paid: ['ok', 'Sudah dibayar'],
        published: ['ok', 'Terbit'],
        issued: ['ok', 'Terbit'],
        draft: ['', 'Draf'],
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
