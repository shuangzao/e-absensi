import { router, usePage } from '@inertiajs/react';
import { useState } from 'react';
import {
    BarChart3, BellRing, Boxes, Building2, CalendarDays, ClipboardCheck,
    ClipboardList, FileText, GitBranch, History, House, LayoutDashboard,
    ListChecks, Network, ReceiptText, Settings, ShieldCheck, Timer,
    TrendingUp, UserRoundCog, Users, Wallet,
} from 'lucide-react';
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

// Ikon menu Lucide berwarna (satu warna per modul, bukan emoji,
// bukan SVG buatan sendiri). Kunci ikon per menu di SECTIONS.
const MENU_ICONS = {
    dashboard: [LayoutDashboard, '#2563eb'],
    approval: [ClipboardCheck, '#16a34a'],
    attendance: [Timer, '#0891b2'],
    report: [BarChart3, '#7c3aed'],
    users: [Users, '#db2777'],
    lifecycle: [UserRoundCog, '#9333ea'],
    division: [Network, '#4f46e5'],
    office: [Building2, '#b45309'],
    task: [ListChecks, '#0284c7'],
    progress: [TrendingUp, '#059669'],
    announcement: [BellRing, '#d97706'],
    survey: [ClipboardList, '#0d9488'],
    wallet: [Wallet, '#15803d'],
    receipt: [ReceiptText, '#65a30d'],
    asset: [Boxes, '#9333ea'],
    document: [FileText, '#475569'],
    home: [House, '#0891b2'],
    shift: [History, '#6366f1'],
    holiday: [CalendarDays, '#e11d48'],
    workflow: [GitBranch, '#7c3aed'],
    audit: [ShieldCheck, '#334155'],
    settings: [Settings, '#525252'],
};

export function MenuIcon({ name }) {
    const [Icon, color] = MENU_ICONS[name] ?? MENU_ICONS.dashboard;
    return <Icon size={18} strokeWidth={2} color={color} aria-hidden="true" />;
}

// Menu terdedup: satu pintu per fungsi, label jelas.
// - Payroll satu pintu di menu slip gaji, tidak ada menu payroll lain.
// - Lembur & absen lembur diputuskan di Approval Terpadu (satu
//   halaman seksi), bukan menu lembur terpisah.
// - Progress laporan = Progress Tugas (terpisah dari Tugas yang
//   berisi penugasan), Laporan = rekap kehadiran bulanan.
// - Approval HR (WFH/reimbursement/progress) tetap di halamannya
//   masing-masing karena konteks datanya; Approval Terpadu khusus
//   absensi/izin/lembur/tukar shift/ganti wajah.
// [href, label, role yang boleh melihat menu, ikon]
const SECTIONS = [
    ['Utama', [
        ['/admin', 'Dashboard', APPROVER, 'dashboard'],
        ['/admin/approvals', 'Approval Terpadu', APPROVER, 'approval'],
        ['/admin/hr/workflow', 'Workflow Persetujuan', APPROVER, 'workflow'],
    ]],
    ['Kehadiran', [
        ['/admin/attendance', 'Absensi Harian', ADMIN, 'attendance'],
        ['/admin/reports', 'Laporan Kehadiran', ADMIN, 'report'],
        ['/admin/hr/wfh', 'WFH', APPROVER, 'home'],
        ['/admin/shifts', 'Shift & Istirahat', ADMIN, 'shift'],
        ['/admin/holidays', 'Hari Libur', ADMIN, 'holiday'],
    ]],
    ['Karyawan & Organisasi', [
        ['/admin/employees', 'Karyawan', ADMIN, 'users'],
        ['/admin/hr/lifecycle', 'Lifecycle Karyawan', ADMIN, 'lifecycle'],
        ['/admin/hr/divisions', 'Divisi', MANAGER_UP, 'division'],
        ['/admin/offices', 'Kantor', ADMIN, 'office'],
    ]],
    ['Pekerjaan & Komunikasi', [
        ['/admin/hr/tasks', 'Tugas', APPROVER, 'task'],
        ['/admin/hr/progress', 'Progress Tugas', APPROVER, 'progress'],
        ['/admin/hr/announcements', 'Pengumuman', MANAGER_UP, 'announcement'],
        ['/admin/hr/surveys', 'Survei', MANAGER_UP, 'survey'],
    ]],
    ['Keuangan', [
        ['/admin/hr/payslips', 'Slip Gaji (Payroll)', ADMIN, 'wallet'],
        ['/admin/hr/reimbursements', 'Reimbursement', APPROVER, 'receipt'],
    ]],
    ['Aset & Dokumen', [
        ['/admin/hr/assets', 'Aset', MANAGER_UP, 'asset'],
        ['/admin/hr/documents', 'Dokumen', ADMIN, 'document'],
    ]],
    ['Sistem', [
        ['/admin/hr/audit', 'Audit', ADMIN, 'audit'],
        ['/admin/settings', 'Pengaturan Lembur', ADMIN, 'settings'],
    ]],
];

export { SECTIONS as ADMIN_SECTIONS };

export default function AdminLayout({ title, sub, actions, children }) {
    const [loggingOut, setLoggingOut] = useState(false);
    const page = usePage();
    const { user, role } = useCurrentUser();
    const toast = page.flash?.toast;
    const url = page.url.split('?')[0];
    const sections = SECTIONS
        .map(([section, items]) => [section, items.filter(([, , roles]) => canRole(role, roles))])
        .filter(([, items]) => items.length > 0);
    // Breadcrumb dari seksi menu halaman aktif (komposisi aplikasi,
    // bukan modifikasi komponen Astryx).
    const activeSection = SECTIONS.find(([, items]) =>
        items.some(([href]) => href === url))?.[0] ?? 'Panel Admin';

    const sideNav = (
        <SideNav
            header={(
                <SideNavHeading
                    heading="E-Absensi"
                    subheading="Nezha Workforce · Panel Admin"
                    headingHref="/admin"
                />
            )}
            footer={(
                <div className="hr-sidenav-foot">
                    <div className="hr-user-chip">
                        <span className="hr-user-avatar" aria-hidden="true">
                            {(user?.name ?? 'Admin').trim().slice(0, 1).toUpperCase()}
                        </span>
                        <div className="who">
                            <strong>{user?.name ?? 'Admin'}</strong>
                            <span>
                                {[user?.username, ROLE_LABEL[role]].filter(Boolean).join(' · ')}
                            </span>
                        </div>
                    </div>
                    <Button
                        label={loggingOut ? 'Keluar...' : 'Keluar'}
                        variant="ghost"
                        isLoading={loggingOut}
                        onClick={() => {
                            if (loggingOut) return;
                            setLoggingOut(true);
                            router.post('/admin/logout', {}, {
                                onFinish: () => setLoggingOut(false),
                            });
                        }}
                    />
                </div>
            )}
        >
            {sections.map(([section, items]) => (
                <SideNavSection key={section} title={section}>
                    {items.map(([href, label, , icon]) => (
                        <SideNavItem
                            key={href}
                            label={label}
                            icon={<MenuIcon name={icon} />}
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
                /* Topbar hanya hamburger + judul ringkas. Aksi halaman
                   TIDAK di endContent TopNav: tombol panjang (mis.
                   "Jalankan eskalasi jatuh tempo") menimpa judul di HP
                   (laporan Dadan 2027-01-01). Aksi dirender di baris
                   judul halaman di bawah, membungkus rapi di mobile. */
                <TopNav
                    label="Panel Admin E-Absensi"
                    heading={<strong className="hr-topnav-title">{title}</strong>}
                />
            )}
            mobileNav={{ breakpoint: 'md' }}
        >
            <main className="main hr-main">
                <div className="hr-page-head">
                    <nav className="hr-breadcrumb" aria-label="Breadcrumb">
                        <span>E-Absensi</span>
                        <span className="sep" aria-hidden="true">/</span>
                        <span>{activeSection}</span>
                        <span className="sep" aria-hidden="true">/</span>
                        <span className="here" aria-current="page">{title}</span>
                    </nav>
                    <div className="hr-page-head-row">
                        <div className="hr-page-head-text">
                            <h1>{title}</h1>
                            {sub ? <p className="sub">{sub}</p> : null}
                        </div>
                        {actions ? (
                            <div className="hr-page-actions">{actions}</div>
                        ) : null}
                    </div>
                </div>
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
        todo: ['', 'Belum mulai'],
        in_progress: ['warn', 'Berjalan'],
        submitted: ['warn', 'Menunggu review'],
        done: ['ok', 'Selesai'],
        active: ['ok', 'Aktif'],
        closed: ['', 'Ditutup'],
        available: ['ok', 'Tersedia'],
        borrowed: ['warn', 'Dipinjam'],
        maintenance: ['warn', 'Perawatan'],
        retired: ['bad', 'Pensiun/rusak'],
        archived: ['', 'Arsip'],
        inactive: ['', 'Nonaktif'],
        cancelled: ['bad', 'Dibatalkan'],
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
