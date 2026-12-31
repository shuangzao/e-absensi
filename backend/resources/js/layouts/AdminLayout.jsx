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

// Ikon menu: satu set SVG garis konsisten (stroke 1.8, ujung
// membulat), bukan emoji. Kunci ikon per menu di SECTIONS.
const ICON_PATHS = {
    dashboard: 'M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z',
    approval: 'M5 12l4 4L19 6',
    attendance: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 7v5l3 2',
    report: 'M5 20V10M12 20V4M19 20v-7',
    users: 'M16 19a4 4 0 0 0-8 0M12 11a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7zM19 19a3.5 3.5 0 0 0-2-3.2M17.5 4.6a3.5 3.5 0 0 1 0 6.3',
    division: 'M4 6a2 2 0 1 0 0.01 0M4 12a2 2 0 1 0 0.01 0M4 18a2 2 0 1 0 0.01 0M9 6h11M9 12h11M9 18h11',
    office: 'M4 21V5a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v16M16 9h3a1 1 0 0 1 1 1v11M2 21h20M8 7h2m-2 4h2m-2 4h2m4-8h0m0 4h0m0 4h0',
    task: 'M9 6h11M9 12h11M9 18h11M4 6l1 1 2-2M4 12l1 1 2-2M4 18l1 1 2-2',
    progress: 'M4 19a9 9 0 1 1 16 0M12 15l4-6M12 15h.01',
    announcement: 'M4 10v4h3l7 4V6l-7 4H4zM17 9a4 4 0 0 1 0 6',
    survey: 'M6 3h9l4 4v14H6zM9 12l2 2 4-4',
    wallet: 'M3 7a2 2 0 0 1 2-2h13a1 1 0 0 1 1 1v2M3 7v10a2 2 0 0 0 2 2h14a1 1 0 0 0 1-1v-7a1 1 0 0 0-1-1H5a2 2 0 0 1-2-3zM16.5 14.5h.01',
    receipt: 'M6 3h12v18l-2-1.5L14 21l-2-1.5L10 21l-2-1.5L6 21zM9 8h6M9 12h6',
    asset: 'M12 3l8 4v10l-8 4-8-4V7zM4 7l8 4 8-4M12 11v10',
    document: 'M7 3h7l4 4v14H7zM14 3v4h4M10 12h5M10 16h5',
    home: 'M4 11l8-7 8 7M6 9.5V20h12V9.5M10 20v-5h4v5',
    shift: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 8v4l3 3M5 3L3 5m18-2l2 2',
    holiday: 'M5 5h14a1 1 0 0 1 1 1v14H4V6a1 1 0 0 1 1-1zM4 10h16M8 3v4M16 3v4',
    audit: 'M12 3l7 3v5c0 5-3 8-7 10-4-2-7-5-7-10V6zM9 12l2 2 4-4',
    settings: 'M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM12 2v3m0 14v3M2 12h3m14 0h3M4.9 4.9l2.1 2.1m10 10 2.1 2.1m0-14.2L17 7M7 17l-2.1 2.1',
};

export function MenuIcon({ name }) {
    return (
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none"
            stroke="currentColor" strokeWidth="1.8" strokeLinecap="round"
            strokeLinejoin="round" aria-hidden="true">
            <path d={ICON_PATHS[name] ?? ICON_PATHS.dashboard} />
        </svg>
    );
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
