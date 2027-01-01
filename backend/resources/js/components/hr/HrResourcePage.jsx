import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Badge } from '@astryxdesign/core/Badge';
import { Button } from '@astryxdesign/core/Button';
import { Card } from '@astryxdesign/core/Card';
import { CheckboxInput } from '@astryxdesign/core/CheckboxInput';
import { DateInput } from '@astryxdesign/core/DateInput';
import { DateRangeInput } from '@astryxdesign/core/DateRangeInput';
import { DateTimeInput } from '@astryxdesign/core/DateTimeInput';
import { Dialog } from '@astryxdesign/core/Dialog';
import { Drawer } from '@astryxdesign/core/Drawer';
import { EmptyState } from '@astryxdesign/core/EmptyState';
import { FileInput } from '@astryxdesign/core/FileInput';
import { NumberInput } from '@astryxdesign/core/NumberInput';
import { Pagination } from '@astryxdesign/core/Pagination';
import { ProgressBar } from '@astryxdesign/core/ProgressBar';
import { SegmentedControl } from '@astryxdesign/core/SegmentedControl';
import { SegmentedControlItem } from '@astryxdesign/core/SegmentedControl';
import { Selector } from '@astryxdesign/core/Selector';
import { Skeleton } from '@astryxdesign/core/Skeleton';
import { Slider } from '@astryxdesign/core/Slider';
import { Switch } from '@astryxdesign/core/Switch';
import { TextArea } from '@astryxdesign/core/TextArea';
import { TextInput } from '@astryxdesign/core/TextInput';
import { TimeInput } from '@astryxdesign/core/TimeInput';
import AdminLayout, { canRole, rupiah, useCurrentUser } from '../../layouts/AdminLayout.jsx';
import {
    apiFetch, csrfHeaders, isCsrfFailure, refreshCsrf, serverMessage,
} from '../../lib/api.js';

export { serverMessage };

// Mesin halaman HR admin (Astryx). Kontrak API:
//   GET  /api/hr/options -> { employees, divisions, offices, assets,
//        tasks, categories, statuses, priorities, audiences }
//        (sumber semua picker; gagal -> fallback daftar lama
//        karyawan/divisi/tugas/aset, lalu error + coba lagi jujur.
//        TIDAK PERNAH fallback ketik ID manual.)
//   POST /api/uploads (multipart file + purpose)
//        -> { url, name, mime, size }
//   GET  /api/hr/{resource}?search=&status=&page=&per_page=&filter…
//        -> { data, items, meta: { total, page, per_page,
//             total_pages, status_counts? } }
//   POST /api/hr/{resource}                 buat
//   POST /api/hr/{resource}/{id}            ubah
//   POST /api/hr/{resource}/{id}/approve|reject  { note? }
//   POST /api/hr/{resource}/{id}/delete
//   POST /api/hr/{resource}/{id}/{action}   aksi khusus halaman
// Lampiran resource: attachment_url/name/mime/size; nama pendamping
// assignee_name/division_name/owner_name/borrower_name/
// audience_name/task_title/asset_name (fallback nama lama tetap
// dibaca). Auth cookie sesi admin; mutasi lewat lib/api.js
// (X-XSRF-TOKEN segar dari cookie tiap permintaan, tanpa meta
// stale, ulang sekali sesudah refresh cookie bila CSRF gagal).
// Orang selalu tampil nama + jabatan + NIK/nomor karyawan dari
// field pendamping *_name/*_position/*_employee_number (atau
// *_nik); ID mentah tidak pernah ditampilkan.
// Sheet/dialog TIDAK tutup sebelum server menjawab dan tetap terbuka
// saat gagal. Tidak ada data mock: 404/501 -> empty state jujur.
// Semua kontrol interaktif Astryx: Selector searchable/clearable
// adaptive, DateInput/DateRangeInput/DateTimeInput/TimeInput,
// Slider, Switch, SegmentedControl, FileInput dropzone + progres
// unggah XHR, NumberInput, TextInput/TextArea. Tidak ada select
// native dan tidak ada ketik ID manual di form mana pun.

// Lebar viewport sempit (HP): segmented banyak opsi / label panjang
// kepotong ("Re… No… Ti… Me…" laporan Dadan 2027-01-01). Komposisi
// aplikasi saja: di layar sempit opsi dibungkus grid 2 kolom (baris
// SegmentedControl Astryx apa adanya, nilai yang sama), label utuh.
// Tanpa override CSS internal Astryx.
export function useNarrowViewport(maxWidth = 640) {
    const query = `(max-width: ${maxWidth}px)`;
    const [narrow, setNarrow] = useState(
        () => typeof window !== 'undefined'
            && window.matchMedia(query).matches);
    useEffect(() => {
        const mql = window.matchMedia(query);
        const onChange = (e) => setNarrow(e.matches);
        setNarrow(mql.matches);
        mql.addEventListener('change', onChange);
        return () => mql.removeEventListener('change', onChange);
    }, [query]);
    return narrow;
}

export function ResponsiveSegmented({ label, options, value, onChange }) {
    const narrow = useNarrowViewport(640);
    const longest = Math.max(0, ...options.map((o) => String(o.label).length));
    const total = options.reduce((n, o) => n + String(o.label).length, 0);
    // Ambang konservatif: 4+ opsi, label >11 karakter, atau total
    // label panjang tidak muat satu baris di drawer HP 390px ke bawah.
    const wrap = narrow && options.length > 2
        && (options.length >= 4 || longest > 11 || total > 30);
    if (!wrap) {
        return (
            <SegmentedControl label={label} layout="fill"
                value={value} onChange={onChange}>
                {options.map((o) => (
                    <SegmentedControlItem key={o.value} value={o.value}
                        label={o.label} />
                ))}
            </SegmentedControl>
        );
    }
    const rows = [];
    for (let i = 0; i < options.length; i += 2) {
        rows.push(options.slice(i, i + 2));
    }
    return (
        <div className="hr-segmented-grid" role="group" aria-label={label}>
            {rows.map((row, i) => (
                <SegmentedControl key={i} label={label} layout="fill"
                    value={value} onChange={onChange}>
                    {row.map((o) => (
                        <SegmentedControlItem key={o.value} value={o.value}
                            label={o.label} />
                    ))}
                </SegmentedControl>
            ))}
        </div>
    );
}

const STATUS_VARIANT = {
    pending: 'warning', draft: 'neutral', active: 'success',
    approved: 'success', disetujui: 'success', published: 'success',
    issued: 'info', verified: 'success', available: 'success',
    paid: 'success', borrowed: 'warning', maintenance: 'warning',
    in_progress: 'info', todo: 'neutral', done: 'success',
    submitted: 'warning', archived: 'neutral', inactive: 'neutral',
    rejected: 'error', ditolak: 'error', closed: 'neutral',
    cancelled: 'neutral', retired: 'neutral',
    overdue: 'error', expired: 'error',
};

// Kunci row yang tidak ditampilkan mentah di detail: JSON mentah,
// berkas privat, lampiran (dirender blok lampiran sendiri), penanda
// internal, judul yang sudah jadi kolom/judul sheet. Selain daftar
// ini semua *_id (nama pasangannya yang ditampilkan), *_json, dan
// *_path juga disembunyikan — admin tidak melihat ID mentah.
const DETAIL_HIDE = new Set([
    'file_path', 'attachment_path', 'evidence_path', 'components_json',
    'questions_json', 'metadata', 'metadata_json', 'can_approve',
    'decision', 'decision_label', 'approved_by_label', 'paid_by_label',
    'title', 'components', 'questions', 'body',
    'attachment_url', 'attachment_name', 'attachment_mime',
    'attachment_size', 'evidence_url', 'evidence_name', 'evidence_mime',
    'evidence_size', 'download_url', 'file_url', 'filename',
    'mime_type', 'file_size', 'has_evidence', 'target_type',
    // Lampiran kedua dirender blok sendiri, bukan kunci mentah.
    'payment_proof_url', 'payment_proof_name', 'payment_proof_mime',
    'payment_proof_size', 'has_payment_proof',
    'return_attachment_url', 'return_attachment_name',
    'return_attachment_mime', 'return_attachment_size',
    'has_return_attachment', 'has_attachment', 'file',
    'handover_url', 'handover_name', 'handover_mime', 'handover_size',
    // Label pendamping yang sudah diterjemahkan dari nilai enumnya.
    'status_label', 'category_label', 'visibility_label',
    'payment_method_label', 'priority_label', 'audience_label',
    'audience_type', 'is_anonymous', 'role_canonical',
]);

const ROLE_LABELS = {
    owner: 'Pemilik (Owner)', admin: 'Pemilik (Owner)', hr: 'HR',
    hrd: 'HR', manager: 'Manajer', manajer: 'Manajer',
    supervisor: 'Atasan (Supervisor)', atasan: 'Atasan (Supervisor)',
    employee: 'Karyawan', karyawan: 'Karyawan',
};

const ENTITY_LABELS = {
    task: 'Tugas', division: 'Divisi', announcement: 'Pengumuman',
    document: 'Dokumen', reimbursement: 'Reimbursement', asset: 'Aset',
    asset_loan: 'Peminjaman aset', survey: 'Survei',
    survey_response: 'Respons survei', payslip: 'Slip gaji',
    employee: 'Karyawan', user: 'Karyawan', wfh: 'WFH',
    approval: 'Persetujuan', attendance: 'Absensi', office: 'Kantor',
    shift: 'Shift', holiday: 'Hari libur', scheduler: 'Penjadwal',
    system: 'Sistem', role: 'Peran', leave: 'Cuti/izin',
    overtime: 'Lembur', progress: 'Progress tugas',
    task_progress: 'Progress tugas', payroll: 'Payroll',
};

const DETAIL_LABELS = {
    created_at: 'Dibuat', updated_at: 'Diubah', deleted_at: 'Dihapus',
    actor_name: 'Pelaku', actor_position: 'Jabatan pelaku',
    user_name: 'Karyawan', employee_name: 'Karyawan',
    owner_name: 'Pemilik', assignee_name: 'Penanggung jawab',
    division_name: 'Divisi', division: 'Divisi',
    supervisor_name: 'Atasan langsung', borrower_name: 'Dipinjam oleh',
    audience_name: 'Audiens', task_title: 'Tugas', asset_name: 'Aset',
    office_name: 'Kantor', shift_name: 'Shift',
    reporter_name: 'Pelapor', creator_name: 'Penulis',
    author_name: 'Penulis', created_by_name: 'Dibuat oleh',
    approved_by_name: 'Disetujui oleh', rejected_by_name: 'Ditolak oleh',
    reviewed_by_name: 'Direview oleh', decided_by_name: 'Diputuskan oleh',
    paid_by_name: 'Dibayar oleh', entity_type: 'Jenis data',
    requester_name: 'Pengaju', target_name: 'Rekan',
    delegator_name: 'Pemberi delegasi', delegate_name: 'Penerima delegasi',
    escalated_to_name: 'Dieskalasi ke', head_name: 'Kepala divisi',
    action: 'Aksi', status: 'Status', old_status: 'Status lama',
    new_status: 'Status baru', note: 'Catatan', notes: 'Catatan',
    result: 'Hasil', description: 'Deskripsi', reason: 'Alasan',
    name: 'Nama', title: 'Judul', code: 'Kode', category: 'Kategori',
    condition: 'Kondisi', priority: 'Prioritas', period: 'Periode',
    amount: 'Nominal', gross_amount: 'Bruto',
    deduction_amount: 'Potongan', net_amount: 'Netto (server)',
    pay_date: 'Tanggal bayar', published_at: 'Diterbitkan',
    publish_at: 'Jadwal terbit', payment_method: 'Metode pembayaran',
    payer_name: 'Dibayar oleh', overdue: 'Terlambat',
    condition_out: 'Kondisi saat dipinjamkan',
    condition_in: 'Kondisi saat kembali',
    issued_at: 'Diterbitkan', expires_at: 'Berakhir',
    valid_from: 'Berlaku mulai', valid_until: 'Berlaku sampai',
    starts_at: 'Mulai', ends_at: 'Berakhir',
    start_date: 'Tanggal mulai', end_date: 'Tanggal selesai',
    report_date: 'Tanggal laporan', date: 'Tanggal',
    deadline: 'Tenggat', due_at: 'Tenggat',
    progress_percent: 'Progres', audience: 'Audiens',
    pinned: 'Disematkan', anonymous: 'Anonim',
    visibility: 'Visibilitas', location: 'Lokasi',
    location_note: 'Catatan lokasi', expense_date: 'Tanggal biaya',
    member_count: 'Jumlah anggota', response_count: 'Jumlah respons',
    position: 'Jabatan', role: 'Peran', old_role: 'Peran lama',
    new_role: 'Peran baru', email: 'Email', phone: 'Telepon',
    address: 'Alamat', base_salary: 'Gaji pokok',
    paid_at: 'Dibayar pada', borrowed_at: 'Dipinjam pada',
    returned_at: 'Dikembalikan pada', completed_at: 'Selesai pada',
    decided_at: 'Diputuskan pada', approved_at: 'Disetujui pada',
    rejected_at: 'Ditolak pada', employee_number: 'Nomor karyawan',
    username: 'Nama pengguna', serial_number: 'Nomor seri',
    count: 'Jumlah', from: 'Dari', to: 'Menjadi',
    previous: 'Sebelumnya', current: 'Sekarang',
};

const MONTHS = [
    'Januari', 'Februari', 'Maret', 'April', 'Mei', 'Juni', 'Juli',
    'Agustus', 'September', 'Oktober', 'November', 'Desember',
];

export function monthYearLabel(value) {
    const m = /^(\d{4})-(\d{2})$/.exec(String(value ?? ''));
    if (!m) return value ?? '-';
    return `${MONTHS[Number(m[2]) - 1] ?? m[2]} ${m[1]}`;
}

function humanizeKey(key) {
    const text = String(key ?? '').replace(/_/g, ' ').trim();
    return text ? text[0].toUpperCase() + text.slice(1) : '-';
}

export function entityTypeLabel(value) {
    return ENTITY_LABELS[value] ?? humanizeKey(value);
}

function actionLabel(value) {
    const verbs = {
        create: 'Dibuat', created: 'Dibuat', update: 'Diubah',
        updated: 'Diubah', delete: 'Dihapus', deleted: 'Dihapus',
        approve: 'Disetujui', approved: 'Disetujui',
        reject: 'Ditolak', rejected: 'Ditolak',
        publish: 'Diterbitkan', pin: 'Disematkan',
        loan: 'Dipinjamkan', return: 'Dikembalikan',
        complete: 'Diselesaikan', issue: 'Diterbitkan',
        pay: 'Dibayar', registration: 'Pendaftaran',
        upload: 'Diunggah',
    };
    return String(value).split('.')
        .map((part) => ENTITY_LABELS[part] ?? verbs[part] ?? humanizeKey(part))
        .join(' · ');
}

export function statusLabel(statuses, value) {
    return statuses?.find(([v]) => v === value)?.[1]
        ?? ({ disetujui: 'Disetujui', ditolak: 'Ditolak',
              paid: 'Sudah dibayar', published: 'Terbit', issued: 'Terbit',
              pending: 'Menunggu', draft: 'Draf', todo: 'Belum mulai',
              in_progress: 'Berjalan', submitted: 'Menunggu review',
              done: 'Selesai', available: 'Tersedia',
              borrowed: 'Dipinjam', maintenance: 'Perawatan',
              retired: 'Pensiun/rusak', active: 'Aktif',
              inactive: 'Nonaktif', archived: 'Arsip',
              verified: 'Terverifikasi', approved: 'Disetujui',
              rejected: 'Ditolak', cancelled: 'Dibatalkan',
              closed: 'Ditutup', overdue: 'Terlambat',
              revision: 'Perlu revisi', returned: 'Sudah dikembalikan',
              expired: 'Kedaluwarsa' })[value]
        ?? value ?? '-';
}

export function priorityLabel(value) {
    return { low: 'Rendah', normal: 'Normal', high: 'Tinggi',
             urgent: 'Mendesak' }[value] ?? humanizeKey(value);
}

function isHiddenDetailKey(key) {
    return DETAIL_HIDE.has(key)
        || key.endsWith('_id') || key.endsWith('_json')
        || key.endsWith('_path') || key.endsWith('_url')
        || /(password|token|secret|hash)/.test(key);
}

function isEmptyDetailValue(value) {
    return value === null || value === undefined || value === ''
        || value === false
        || (Array.isArray(value) && value.length === 0)
        || (typeof value === 'object' && !Array.isArray(value)
            && Object.keys(value).length === 0);
}

// Nilai detail manusiawi: boolean Ya/Tidak, uang Rupiah, tanggal
// ringkas, enum diterjemahkan, objek/array jadi daftar label:nilai
// (null/false/internal dilewati) — tidak pernah JSON mentah,
// null, atau [object Object].
function detailValue(key, value, statuses) {
    if (typeof value === 'boolean') return value ? 'Ya' : 'Tidak';
    if (Array.isArray(value)) {
        if (value.every((v) => v === null || typeof v !== 'object')) {
            return value.filter((v) => v !== null && v !== '').join(', ');
        }
        const items = value
            .map((item) => (item && typeof item === 'object'
                ? detailEntries(item, statuses) : []))
            .filter((entries) => entries.length > 0);
        if (!items.length) return '-';
        return (
            <ul className="hr-detail-nested">
                {items.map((entries, i) => (
                    <li key={i}>
                        {entries.map((e) => (
                            <div key={e.key}><strong>{e.label}:</strong> {e.value}</div>
                        ))}
                    </li>
                ))}
            </ul>
        );
    }
    if (value && typeof value === 'object') {
        const entries = detailEntries(value, statuses);
        if (!entries.length) return '-';
        return (
            <ul className="hr-detail-nested">
                {entries.map((e) => (
                    <li key={e.key}><strong>{e.label}:</strong> {e.value}</li>
                ))}
            </ul>
        );
    }
    if (typeof value === 'number') {
        if (key === 'progress_percent' || key.endsWith('_percent')) return `${value}%`;
        if (/(^|_)(amount|salary|price|total|cost)$/.test(key)) return rupiah(value);
        return new Intl.NumberFormat('id-ID').format(value);
    }
    const text = String(value);
    if (key === 'entity_type') return entityTypeLabel(text);
    if (key === 'action') return actionLabel(text);
    if (key === 'role' || key === 'old_role' || key === 'new_role') {
        return ROLE_LABELS[text] ?? humanizeKey(text);
    }
    if (key === 'status' || key === 'old_status' || key === 'new_status') {
        return statusLabel(statuses, text);
    }
    if (key === 'priority') return priorityLabel(text);
    if (key === 'condition' || key === 'condition_out'
        || key === 'condition_in') {
        return { baik: 'Baik', rusak_ringan: 'Rusak ringan',
                 rusak_berat: 'Rusak berat', hilang: 'Hilang',
                 cukup: 'Cukup', rusak: 'Rusak' }[text]
            ?? humanizeKey(text);
    }
    if (key === 'payment_method') {
        return { transfer: 'Transfer bank', bank_transfer: 'Transfer bank',
                 cash: 'Tunai', tunai: 'Tunai', ewallet: 'Dompet digital',
                 e_wallet: 'Dompet digital' }[text] ?? humanizeKey(text);
    }
    if (key === 'category') return humanizeKey(text);
    if (key === 'audience') {
        return { all: 'Semua karyawan', division: 'Divisi tertentu',
                 office: 'Kantor tertentu' }[text] ?? humanizeKey(text);
    }
    if (key === 'visibility') {
        return { private: 'Pribadi', division: 'Divisi',
                 company: 'Semua perusahaan', public: 'Publik' }[text]
            ?? humanizeKey(text);
    }
    if (key === 'period') return monthYearLabel(text);
    if (key.endsWith('_at') || key === 'deadline'
        || /^\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}/.test(text)) {
        return text.slice(0, 16).replace('T', ' ');
    }
    if (key.endsWith('_date') || key === 'pay_date') return text.slice(0, 10);
    return text;
}

// Entri detail dari objek row/metadata: kunci internal (*_id,
// *_json, metadata, can_approve, decision mentah, *_path, lampiran
// mentah) dan nilai null/kosong/false dilewati; label Bahasa
// Indonesia. Dipakai DetailView dan rincian perubahan audit.
// Prefix field orang: {prefix}_name + {prefix}_position +
// {prefix}_employee_number/*_nik selalu dirender satu kesatuan
// "Nama · Jabatan · NIK …", tidak pernah "Reviewed by 2"/ID mentah.
// Bila payload belum membawa jabatan/NIK, nama saja yang tampil
// (field pendamping yang dibutuhkan dicatat untuk backend).
export const PERSON_PREFIXES = {
    approved_by: 'Disetujui oleh', rejected_by: 'Ditolak oleh',
    reviewed_by: 'Direview oleh', decided_by: 'Diputuskan oleh',
    paid_by: 'Dibayar oleh', created_by: 'Dibuat oleh',
    updated_by: 'Diubah oleh', actor: 'Pelaku',
    assignee: 'Penanggung jawab', owner: 'Pemilik',
    borrower: 'Dipinjam oleh', reporter: 'Pelapor',
    supervisor: 'Atasan langsung', head: 'Kepala divisi',
    creator: 'Penulis', author: 'Penulis', payer: 'Dibayar oleh',
    user: 'Karyawan', employee: 'Karyawan', requester: 'Pengaju',
    target: 'Rekan', delegator: 'Pemberi delegasi',
    delegate: 'Penerima delegasi', escalated_to: 'Dieskalasi ke',
    on_behalf_of: 'Atas nama',
};

export function personParts(row, prefix) {
    if (!row || !prefix) return null;
    const name = row[`${prefix}_name`] ?? null;
    // Payload lama menaruh jabatan/NIK karyawan utama tanpa prefix
    // (position/employee_number) di row slip/dokumen/WFH.
    const generic = ['employee', 'user', 'owner'].includes(prefix);
    const position = row[`${prefix}_position`]
        ?? (generic ? row.position ?? null : null);
    const nik = row[`${prefix}_employee_number`] ?? row[`${prefix}_nik`]
        ?? row[`${prefix}_number`]
        ?? (generic ? row.employee_number ?? row.nik ?? null : null);
    if (!name && !position && !nik) return null;
    return { name, position, nik };
}

export function personLabel(row, prefix) {
    const parts = personParts(row, prefix);
    if (!parts) return null;
    return [parts.name, parts.position,
            parts.nik ? `NIK ${parts.nik}` : null]
        .filter(Boolean).join(' · ') || null;
}

// Sel orang untuk tabel: nama tegas, jabatan + NIK sebagai
// subteks. Nama belum dikirim server tetapi ID ada -> fallback
// rapi, bukan angka mentah.
export function PersonCell({ row, prefix, fallbackName = null }) {
    const parts = personParts(row, prefix);
    const name = parts?.name ?? fallbackName;
    if (!name) {
        return row?.[`${prefix}_id`] !== null
            && row?.[`${prefix}_id`] !== undefined
            ? <span className="hr-hint">Nama belum tersedia</span>
            : '-';
    }
    const sub = [parts?.position, parts?.nik ? `NIK ${parts.nik}` : null]
        .filter(Boolean).join(' · ');
    return (
        <span className="hr-person">
            <strong>{name}</strong>
            {sub ? <small>{sub}</small> : null}
        </span>
    );
}

// Label keputusan manusiawi dari row: field *_label server bila
// sudah bernama, sintesis nama+jabatan+NIK bila labelnya masih
// "Reviewed by 2", fallback rapi tanpa ID bila keduanya absen.
export function decisionLabel(row) {
    const synthesized = ['reviewed_by', 'approved_by', 'rejected_by',
        'decided_by']
        .map((prefix) => personLabel(row, prefix)
            && `${PERSON_PREFIXES[prefix]} ${personLabel(row, prefix)}`)
        .find(Boolean);
    const raw = row?.decision_label ?? row?.approved_by_label ?? null;
    if (raw && !/\bby\s+\d+\s*$/i.test(String(raw))) return raw;
    return synthesized ?? (raw ? 'Sudah diputuskan' : null);
}

export function detailEntries(obj, statuses) {
    if (!obj || typeof obj !== 'object' || Array.isArray(obj)) return [];
    const consumed = new Set();
    const personEntry = {};
    Object.keys(PERSON_PREFIXES).forEach((prefix) => {
        const label = personLabel(obj, prefix);
        if (!label) return;
        personEntry[`${prefix}_name`] = {
            key: `${prefix}_name`,
            label: PERSON_PREFIXES[prefix],
            value: label,
        };
        consumed.add(`${prefix}_position`);
        consumed.add(`${prefix}_employee_number`);
        consumed.add(`${prefix}_nik`);
        consumed.add(`${prefix}_number`);
    });
    return Object.entries(obj)
        .filter(([k, v]) => !consumed.has(k)
            && !isHiddenDetailKey(k) && !isEmptyDetailValue(v))
        .map(([k, v]) => personEntry[k] ?? ({
            key: k,
            label: DETAIL_LABELS[k]
                ?? humanizeKey(k.endsWith('_name') ? k.slice(0, -5) : k),
            value: detailValue(k, v, statuses),
        }));
}

// --- Lampiran (attachment_url/name/mime/size + fallback lama) ---
export function attachmentOf(row, prefix = 'attachment') {
    if (!row || typeof row !== 'object') return null;
    if (prefix !== 'attachment') {
        const url = row[`${prefix}_url`] ?? null;
        const name = row[`${prefix}_name`] ?? null;
        if (!url && !name) return null;
        return {
            url: url || null,
            name: name || 'Lampiran',
            mime: row[`${prefix}_mime`] ?? null,
            size: row[`${prefix}_size`] ?? null,
        };
    }
    const url = row.attachment_url ?? row.evidence_url
        ?? row.download_url ?? row.file_url ?? null;
    const name = row.attachment_name ?? row.evidence_name
        ?? row.filename ?? null;
    if (!url && !name) return null;
    return {
        url: url || null,
        name: name || 'Lampiran',
        mime: row.attachment_mime ?? row.evidence_mime
            ?? row.mime_type ?? null,
        size: row.attachment_size ?? row.evidence_size
            ?? row.file_size ?? null,
    };
}

export function formatBytes(size) {
    if (size === null || size === undefined || size === '') return null;
    const n = Number(size);
    if (!Number.isFinite(n) || n < 0) return null;
    if (n < 1024) return `${n} B`;
    if (n < 1024 * 1024) return `${(n / 1024).toFixed(1).replace('.', ',')} KB`;
    return `${(n / (1024 * 1024)).toFixed(1).replace('.', ',')} MB`;
}

function isImageAttachment(att) {
    if (!att) return false;
    if (att.mime) return String(att.mime).startsWith('image/');
    return /\.(png|jpe?g|webp|gif|avif)(\?|$)/i.test(att.name ?? att.url ?? '');
}

// Blok lampiran: cukup tautan "Buka Lampiran" (perintah Dadan
// 2027-01-01) tanpa nama file dan tanpa ukuran/tipe, yang membuat
// tombol membungkus beberapa baris. Pratinjau gambar bila aman
// (hanya <img> dari URL server, tanpa skrip), tautan aman
// (rel noreferrer). Dipakai kolom list, detail, dan form.
export function AttachmentBlock({ row, attachment, compact = false }) {
    const att = attachment ?? attachmentOf(row);
    if (!att) return compact ? '-' : null;
    return (
        <span style={{ display: 'inline-flex', flexDirection: 'column', gap: 4 }}>
            {att.url ? (
                <a className="hr-link" href={att.url} target="_blank" rel="noreferrer">
                    Buka Lampiran
                </a>
            ) : <span>Ada lampiran</span>}
            {!compact && att.url && isImageAttachment(att) ? (
                <img src={att.url} alt="Pratinjau lampiran"
                    style={{ maxWidth: '100%', maxHeight: 240, borderRadius: 8,
                             objectFit: 'contain' }} />
            ) : null}
        </span>
    );
}

function cellValue(row, col) {
    const keys = Array.isArray(col.key) ? col.key : [col.key];
    for (const k of keys) {
        if (row?.[k] !== undefined && row?.[k] !== null && row?.[k] !== '') return row[k];
    }
    return null;
}

function formatCell(row, col, statuses) {
    if (col.type === 'attachment') {
        return (
            <AttachmentBlock
                attachment={attachmentOf(row, col.attachmentPrefix ?? 'attachment')}
                compact
            />
        );
    }
    const v = cellValue(row, col);
    if (col.type === 'person') {
        const keys = Array.isArray(col.key) ? col.key : [col.key];
        const nameKey = keys.find((k) => row?.[k]) ?? keys[0];
        const prefix = col.person
            ?? String(nameKey).replace(/_name$/, '');
        return <PersonCell row={row} prefix={prefix} fallbackName={v} />;
    }
    if (col.render) return col.render(row, v);
    if (v === null) return '-';
    if (col.type === 'money') return rupiah(v);
    if (col.type === 'bool') return v === true || v === 1 || v === '1' ? 'Ya' : 'Tidak';
    if (col.type === 'date') return String(v).slice(0, 10);
    if (col.type === 'datetime') return String(v).slice(0, 16).replace('T', ' ');
    if (col.type === 'status') {
        return <Badge variant={STATUS_VARIANT[v] ?? 'neutral'} label={statusLabel(statuses, v)} />;
    }
    if (col.type === 'percent') {
        const n = Math.min(100, Math.max(0, Number(v) || 0));
        return (
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8, minWidth: 110 }}>
                <ProgressBar label={col.label} value={n} max={100} />
                <span>{n}%</span>
            </span>
        );
    }
    if (col.type === 'period') return monthYearLabel(v);
    const key = Array.isArray(col.key) ? col.key[0] : col.key;
    if (['decision_label', 'approved_by_label', 'paid_by_label'].includes(key)) {
        // Label keputusan server yang masih "Reviewed by 2" tidak
        // ditampilkan mentah: sintesis nama+jabatan+NIK dari field
        // pendamping bila ada, selain itu fallback rapi tanpa ID.
        if (key === 'paid_by_label' && personLabel(row, 'paid_by')) {
            return `Dibayar oleh ${personLabel(row, 'paid_by')}`;
        }
        return decisionLabel(row) ?? String(v);
    }
    if (key === 'entity_type') return entityTypeLabel(v);
    if (key === 'action') return actionLabel(v);
    if (key === 'role' || key === 'old_role' || key === 'new_role') {
        return ROLE_LABELS[v] ?? humanizeKey(v);
    }
    if (key === 'priority') return priorityLabel(v);
    if (typeof v === 'object') {
        const parts = detailEntries(v, statuses)
            .map((e) => (typeof e.value === 'string' ? `${e.label}: ${e.value}` : ''))
            .filter(Boolean);
        return parts.length ? parts.join('; ') : '-';
    }
    return String(v);
}

// Semua fetch lewat lib/api.js (CSRF segar + retry sekali).
const api = apiFetch;

// --- Opsi terpusat GET /api/hr/options + fallback daftar lama ---
// Bentuk item diterima longgar: {id,name,…} / {value,label,…} /
// string. categories/statuses/priorities/audiences boleh daftar
// datar atau objek per grup ({documents:[…], assets:[…]}).
const PICKER_KINDS = {
    employee: { key: 'employees', noun: 'karyawan' },
    division: { key: 'divisions', noun: 'divisi' },
    office: { key: 'offices', noun: 'kantor' },
    asset: { key: 'assets', noun: 'aset' },
    task: { key: 'tasks', noun: 'tugas' },
};

function normalizeOption(item, kind) {
    if (item === null || item === undefined) return null;
    if (typeof item === 'string' || typeof item === 'number') {
        return { value: String(item), label: humanizeKey(item) };
    }
    if (Array.isArray(item)) {
        return { value: String(item[0]), label: String(item[1] ?? item[0]) };
    }
    const value = item.value ?? item.id ?? item.code;
    if (value === null || value === undefined) return null;
    const label = item.label ?? item.name ?? item.title
        ?? item.task_title ?? item.asset_name ?? String(value);
    let description = item.description ?? null;
    if (!description) {
        const parts = {
            employee: [item.position, item.division_name ?? item.division,
                       item.employee_number],
            division: [item.code ? `Kode ${item.code}` : null,
                       item.status_label
                           ?? (item.status === 'inactive' ? 'Nonaktif'
                               : item.status === 'active' ? 'Aktif' : null),
                       (item.supervisor_name ?? item.head_name)
                           ? `Kepala: ${item.supervisor_name ?? item.head_name}` : null],
            office: [item.address],
            asset: [item.code, item.location,
                    item.category_label ?? item.category,
                    item.borrower_name ? `Dipinjam ${item.borrower_name}` : null],
            task: [item.assignee_name, item.division_name,
                   item.status ? statusLabel(null, item.status) : null],
        }[kind] ?? [];
        description = parts.filter(Boolean).join(' · ') || null;
    }
    return {
        value: String(value),
        label: String(label),
        ...(description ? { description: String(description) } : {}),
    };
}

function normalizeOptionList(list, kind) {
    if (!Array.isArray(list)) return [];
    return list.map((item) => normalizeOption(item, kind)).filter(Boolean);
}

// Ambil daftar dari options[key]: datar, atau objek grup -> grup
// field.optionsGroup, lalu nama resource, lalu satu-satunya grup.
function optionsGroup(data, key, group) {
    const raw = data?.[key];
    if (Array.isArray(raw)) return raw;
    if (raw && typeof raw === 'object') {
        if (group && Array.isArray(raw[group])) return raw[group];
        const arrays = Object.values(raw).filter(Array.isArray);
        if (arrays.length === 1) return arrays[0];
        return [];
    }
    return [];
}

let optionsCache = null; // { data } sukses
let optionsPromise = null;

async function loadOptions(force = false) {
    if (optionsCache && !force) return optionsCache;
    if (optionsPromise && !force) return optionsPromise;
    optionsPromise = (async () => {
        const { res, body } = await api('/api/hr/options');
        if (!res.ok) {
            const err = new Error(serverMessage(body, res.status));
            err.status = res.status;
            throw err;
        }
        optionsCache = { data: body?.data ?? body ?? {} };
        return optionsCache;
    })();
    try {
        return await optionsPromise;
    } finally {
        optionsPromise = null;
    }
}

// Fallback data lama bila /api/hr/options belum tersedia/gagal:
// daftar nyata dari endpoint lama, bukan ketik ID. Kantor tidak
// punya endpoint daftar lama untuk panel -> error jujur + retry.
const LEGACY_PICKERS = {
    employee: async () => {
        const { res, body } = await api('/api/chat/contacts');
        if (!res.ok) throw new Error(serverMessage(body, res.status));
        return body?.contacts ?? [];
    },
    division: async () => {
        const { res, body } = await api('/api/hr/divisions?per_page=200&page=1');
        if (!res.ok) throw new Error(serverMessage(body, res.status));
        return body?.data ?? body?.items ?? [];
    },
    task: async () => {
        const { res, body } = await api('/api/hr/tasks?per_page=200&page=1');
        if (!res.ok) throw new Error(serverMessage(body, res.status));
        return body?.data ?? body?.items ?? [];
    },
    asset: async () => {
        const { res, body } = await api('/api/hr/assets?per_page=200&page=1');
        if (!res.ok) throw new Error(serverMessage(body, res.status));
        return body?.data ?? body?.items ?? [];
    },
};

const legacyCache = {};

// Hook picker: { options, loading, error, legacy, retry }.
// error non-null hanya bila options DAN fallback lama sama-sama
// gagal; UI menampilkan error + tombol coba lagi.
function usePicker(kind) {
    const [state, setState] = useState({ options: null, error: null, legacy: false });
    const [nonce, setNonce] = useState(0);
    useEffect(() => {
        if (!kind) return undefined;
        let alive = true;
        (async () => {
            try {
                const { data } = await loadOptions(nonce > 0);
                const list = data?.[PICKER_KINDS[kind].key];
                if (!Array.isArray(list)) throw new Error('Daftar opsi tidak lengkap dari server.');
                if (alive) {
                    setState({ options: normalizeOptionList(list, kind),
                               error: null, legacy: false });
                }
                return;
            } catch (optionsError) {
                const legacy = LEGACY_PICKERS[kind];
                if (legacy) {
                    try {
                        if (!legacyCache[kind] || nonce > 0) {
                            legacyCache[kind] = await legacy();
                        }
                        if (alive) {
                            setState({
                                options: normalizeOptionList(legacyCache[kind], kind),
                                error: null, legacy: true,
                            });
                        }
                        return;
                    } catch { /* jatuh ke error jujur di bawah */ }
                }
                if (alive) {
                    setState({ options: [], legacy: false,
                               error: optionsError?.message
                                   ?? 'Daftar pilihan tidak bisa dimuat.' });
                }
            }
        })();
        return () => { alive = false; };
    }, [kind, nonce]);
    return { ...state, loading: state.options === null,
             retry: () => setNonce((n) => n + 1) };
}

// Opsi select dari options terpusat (categories/statuses/
// priorities/audiences) dengan fallback daftar lokal halaman.
function useSelectOptions(field) {
    const [remote, setRemote] = useState(null);
    useEffect(() => {
        if (!field.optionsKey) return undefined;
        let alive = true;
        loadOptions()
            .then(({ data }) => {
                const list = optionsGroup(data, field.optionsKey, field.optionsGroup);
                const opts = normalizeOptionList(list, null);
                if (alive && opts.length) setRemote(opts);
            })
            .catch(() => { /* fallback lokal halaman tetap dipakai */ });
        return () => { alive = false; };
    }, [field.optionsKey, field.optionsGroup]);
    return remote ?? field.options ?? [];
}

// --- Unggah POST /api/uploads (multipart file + purpose) ---
// XHR agar progres unggah nyata tampil; CSRF segar dari lib/api.js
// sama seperti mutasi JSON, ulang sekali sesudah refresh cookie
// bila server menjawab kegagalan CSRF. Hasil { url, name, mime, size } (nested
// data/upload juga diterima). Gagal -> pesan server apa adanya.
export function uploadFile(file, purpose, onProgress, retried = false) {
    return new Promise((resolve, reject) => {
        const form = new FormData();
        form.append('file', file);
        form.append('purpose', purpose || 'attachment');
        const xhr = new XMLHttpRequest();
        xhr.open('POST', '/api/uploads');
        xhr.withCredentials = true;
        xhr.setRequestHeader('Accept', 'application/json');
        xhr.setRequestHeader('X-Requested-With', 'XMLHttpRequest');
        Object.entries(csrfHeaders())
            .forEach(([k, v]) => xhr.setRequestHeader(k, v));
        xhr.upload.onprogress = (e) => {
            if (e.lengthComputable && onProgress) {
                onProgress(Math.round((e.loaded / e.total) * 100));
            }
        };
        xhr.onload = () => {
            let body = null;
            try { body = JSON.parse(xhr.responseText); } catch { /* bukan JSON */ }
            if (xhr.status >= 200 && xhr.status < 300) {
                const result = body?.data ?? body?.upload ?? body ?? {};
                if (result.url) {
                    resolve({
                        url: result.url,
                        name: result.name ?? file.name,
                        mime: result.mime ?? result.mime_type ?? file.type ?? null,
                        size: result.size ?? file.size,
                    });
                    return;
                }
                reject(new Error('Server menerima berkas tetapi tidak mengembalikan URL lampiran.'));
                return;
            }
            if (!retried && isCsrfFailure(xhr.status, body)) {
                refreshCsrf().then(() => uploadFile(file, purpose, onProgress, true))
                    .then(resolve, reject);
                return;
            }
            reject(new Error(xhr.status === 404 || xhr.status === 501
                ? 'Endpoint unggah /api/uploads belum tersedia di server; lampiran belum tersimpan.'
                : serverMessage(body, xhr.status)));
        };
        xhr.onerror = () => reject(new Error(
            'Tidak bisa menghubungi server untuk mengunggah. Periksa koneksi lalu coba lagi.'));
        xhr.send(form);
    });
}

function readFileAsBase64(file) {
    return new Promise((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(String(reader.result).split(',')[1] ?? '');
        reader.onerror = reject;
        reader.readAsDataURL(file);
    });
}

// Nilai awal field berkas dari row: lampiran lama ditampilkan apa
// adanya (nama/ukuran/tipe/pratinjau/unduh), bisa diganti/dihapus.
function fileInitial(row, field = {}) {
    if (field.noPrefill) {
        return { status: 'empty', existing: null, file: null, result: null,
                 progress: 0, error: null };
    }
    const att = attachmentOf(row, field.payloadPrefix ?? 'attachment');
    return att
        ? { status: 'existing', existing: att, file: null, result: null,
            progress: 0, error: null }
        : { status: 'empty', existing: null, file: null, result: null,
            progress: 0, error: null };
}

// Pertanyaan survei: row.questions array objek {text,type,options?}
// atau questions_json string. Editor interaktif mengedit array ini;
// field objek asli lain dipertahankan saat disimpan.
export function parseQuestions(row) {
    let qs = row?.questions;
    if (!Array.isArray(qs) && typeof row?.questions_json === 'string') {
        try { qs = JSON.parse(row.questions_json); } catch { qs = null; }
    }
    if (!Array.isArray(qs)) return [];
    return qs.map((q) => (typeof q === 'string'
        ? { text: q, type: 'text', options: [] }
        : {
            ...q,
            text: q?.text ?? q?.question ?? '',
            type: q?.type === 'multiple' ? 'multiple_choice'
                : (q?.type ?? 'text'),
            options: Array.isArray(q?.options) ? q.options.map(String) : [],
        }));
}

export function questionsToText(row) {
    return parseQuestions(row).map((q) => q.text).filter(Boolean).join('\n');
}

export function textToQuestions(text, originalRow) {
    const byText = new Map(parseQuestions(originalRow).map((q) => [q.text, q]));
    return String(text ?? '')
        .split('\n')
        .map((s) => s.trim())
        .filter(Boolean)
        .map((line) => byText.get(line) ?? { text: line, type: 'text', options: [] });
}

// Komponen slip gaji: row.components / components_json array
// {name|label, amount, type: earning|deduction}.
export function parseComponents(row) {
    let comps = row?.components;
    if (!Array.isArray(comps) && typeof row?.components_json === 'string') {
        try { comps = JSON.parse(row.components_json); } catch { comps = null; }
    }
    if (!Array.isArray(comps)) return [];
    return comps.map((c) => ({
        name: c?.name ?? c?.label ?? '',
        amount: c?.amount ?? '',
        type: c?.type === 'deduction' ? 'deduction' : 'earning',
    }));
}

function fieldInitial(field, row) {
    if (field.type === 'file') return fileInitial(row, field);
    if (field.type === 'questions') {
        const qs = parseQuestions(row);
        return qs.length ? qs : [{ text: '', type: 'text', options: [] }];
    }
    if (field.type === 'components') return parseComponents(row);
    if (field.type === 'daterange') {
        const start = row?.[field.start] ?? null;
        const end = row?.[field.end] ?? null;
        return start || end
            ? { start: String(start ?? end).slice(0, 10),
                end: String(end ?? start).slice(0, 10) }
            : null;
    }
    let value;
    if (typeof field.source === 'function') value = field.source(row);
    else {
        const keys = field.source
            ? (Array.isArray(field.source) ? field.source : [field.source])
            : [field.name];
        for (const k of keys) {
            if (row?.[k] !== undefined && row?.[k] !== null) { value = row[k]; break; }
        }
    }
    if (value === undefined) value = field.default;
    if (field.type === 'checkbox' || field.type === 'switch') {
        return value === true || value === 1 || value === '1';
    }
    if (field.type === 'slider') {
        const n = Number(value ?? field.min ?? 0);
        return Math.min(field.max ?? 100,
            Math.max(field.min ?? 0, Number.isNaN(n) ? (field.min ?? 0) : n));
    }
    if ((field.type === 'datetime-local' || field.type === 'datetime') && value) {
        return String(value).slice(0, 16).replace(' ', 'T');
    }
    if (field.type === 'date' && value) return String(value).slice(0, 10);
    if (field.type === 'time' && value) return String(value).slice(0, 5);
    return value ?? '';
}

// Opsi field ([nilai,label] atau objek) -> opsi Selector Astryx.
// Nilai lama di luar daftar tetap ditambahkan sebagai opsi agar
// tidak hilang saat edit; untuk picker ID labelnya generik/nama
// pendamping dari row, bukan ID mentah.
function toSelectorOptions(options, current, legacyLabel = null) {
    const opts = (options ?? []).map((o) => (Array.isArray(o)
        ? { value: String(o[0]), label: String(o[1] ?? o[0]) }
        : {
            value: String(o.value),
            label: String(o.label ?? o.value),
            ...(o.description ? { description: o.description } : {}),
        }));
    if (current !== null && current !== undefined && current !== ''
        && !opts.some((o) => o.value === String(current))) {
        opts.push(legacyLabel
            ? { value: String(current), label: legacyLabel,
                description: 'Tidak ada di daftar aktif' }
            : { value: String(current), label: String(current),
                description: 'Nilai saat ini' });
    }
    return opts;
}

// Periode YYYY-MM dipilih lewat dua Selector (bulan nama Indonesia +
// tahun), bukan ketik manual. Belum lengkap = nilai kosong agar
// validasi wajib jalan.
export function PeriodInput({ label, value, error, required, hint, onChange }) {
    const parsed = /^(\d{4})-(\d{2})$/.exec(String(value ?? ''));
    const [month, setMonth] = useState(parsed ? parsed[2] : '');
    const [year, setYear] = useState(parsed ? parsed[1] : '');
    const baseYear = parsed ? Number(parsed[1]) : new Date().getFullYear();
    const years = [-2, -1, 0, 1, 2].map((d) => String(baseYear + d));
    if (year && !years.includes(year)) years.push(year);
    years.sort();
    const emit = (m, y) => onChange(m && y ? `${y}-${m}` : '');
    return (
        <div className="field">
            <span>{label}{required ? ' *' : ''}</span>
            <div className="hr-period-grid">
                <Selector
                    label="Bulan"
                    options={MONTHS.map((name, i) => ({
                        value: String(i + 1).padStart(2, '0'), label: name,
                    }))}
                    value={month || null}
                    hasClear
                    hasSearch
                    searchPlaceholder="Cari bulan…"
                    placeholder="Pilih bulan…"
                    emptyText="Tidak ada pilihan bulan"
                    emptySearchText="Tidak ada hasil pencarian"
                    presentation="adaptive"
                    width="100%"
                    onChange={(v) => { setMonth(v ?? ''); emit(v ?? '', year); }}
                />
                <Selector
                    label="Tahun"
                    options={years.map((y) => ({ value: y, label: y }))}
                    value={year || null}
                    hasClear
                    placeholder="Pilih tahun…"
                    emptyText="Tidak ada pilihan tahun"
                    emptySearchText="Tidak ada hasil pencarian"
                    presentation="adaptive"
                    width="100%"
                    onChange={(v) => { setYear(v ?? ''); emit(month, v ?? ''); }}
                />
            </div>
            {hint ? <small className="hr-hint">{hint}</small> : null}
            {error ? <small className="hr-field-error" role="alert">{error}</small> : null}
        </div>
    );
}

export default function HrResourcePage(config) {
    const {
        resource, title, sub, columns, fields = [], statuses = [],
        canCreate = true, canEdit = true, canDelete = true,
        createRoles, editRoles, deleteRoles, approvalRoles,
        approval = false, bulkApproval = false, extraActions = [],
        readOnly = false, detailExtra = null, summary = null,
        filterParam = 'status', filterLabel = 'Status', filters = [],
        transformPayload = null, enrichRows = null, createLabel = null,
        approvalStatuses = ['pending'],
    } = config;
    const { role } = useCurrentUser();

    const allowCreate = !readOnly && canCreate !== false && canRole(role, createRoles);
    const allowEdit = !readOnly && canEdit !== false && canRole(role, editRoles);
    const allowDelete = !readOnly && canDelete !== false && canRole(role, deleteRoles);
    const allowApproval = approval && canRole(role, approvalRoles
        ?? ['owner', 'hr', 'manager', 'supervisor']);

    const [rows, setRows] = useState([]);
    const [meta, setMeta] = useState({ total: 0, page: 1, per_page: 20, total_pages: 1 });
    const [state, setState] = useState('loading');
    const [errorMsg, setErrorMsg] = useState('');
    const [search, setSearch] = useState('');
    const [status, setStatus] = useState('');
    const [filterValues, setFilterValues] = useState({});
    const [page, setPage] = useState(1);
    const [perPage, setPerPage] = useState(20);
    const [selected, setSelected] = useState(() => new Set());
    const [toasts, setToasts] = useState([]);
    const [sheet, setSheet] = useState(null);
    const [sheetError, setSheetError] = useState('');
    const [confirm, setConfirm] = useState(null);
    const [confirmError, setConfirmError] = useState('');
    const [note, setNote] = useState('');
    const [busy, setBusy] = useState(false);
    const [busyAction, setBusyAction] = useState(null);
    const seq = useRef(0);

    const toast = useCallback((text, kind = 'ok') => {
        const id = Date.now() + Math.random();
        setToasts((t) => [...t, { id, text, kind }]);
        setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), 5200);
    }, []);

    const load = useCallback(async () => {
        const mine = ++seq.current;
        setState((s) => (s === 'ready' ? s : 'loading'));
        const qs = new URLSearchParams({ page: String(page), per_page: String(perPage) });
        if (search.trim()) qs.set('search', search.trim());
        if (status) qs.set(filterParam, status);
        filters.forEach((f) => {
            const v = filterValues[f.param];
            if (f.type === 'daterange') {
                if (v?.start) qs.set(f.startParam ?? 'date_from', v.start);
                if (v?.end) qs.set(f.endParam ?? 'date_to', v.end);
            } else if (v !== null && v !== undefined && v !== '') {
                qs.set(f.param, String(v));
            }
        });
        try {
            const { res, body } = await api(`/api/hr/${resource}?${qs}`);
            if (mine !== seq.current) return;
            if (res.status === 404 || res.status === 501) { setState('missing'); setRows([]); return; }
            if (res.status === 401 || res.status === 403) { setState('forbidden'); return; }
            if (!res.ok) {
                setState('error');
                setErrorMsg(serverMessage(body, res.status));
                return;
            }
            const data = Array.isArray(body) ? body : (body?.data ?? body?.items ?? []);
            let list = Array.isArray(data) ? data : [];
            if (enrichRows) {
                try { list = await enrichRows(list, api); } catch { /* tampil apa adanya */ }
            }
            if (mine !== seq.current) return;
            const m = body?.meta ?? {};
            setRows(list);
            setMeta({
                total: m.total ?? list.length,
                page: m.page ?? page,
                per_page: m.per_page ?? perPage,
                total_pages: m.total_pages
                    ?? Math.max(1, Math.ceil((m.total ?? list.length) / perPage)),
                status_counts: m.status_counts ?? null,
            });
            setSelected(new Set());
            setState('ready');
        } catch {
            if (mine !== seq.current) return;
            setState('error');
            setErrorMsg('Tidak bisa menghubungi server. Periksa koneksi lalu coba lagi.');
        }
        // filters/filterValues dibaca lewat closure; filterValues
        // masuk dependensi agar perubahan filter memuat ulang server.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [resource, page, perPage, search, status, filterParam,
        JSON.stringify(filterValues), enrichRows]);

    useEffect(() => {
        const t = setTimeout(load, search ? 350 : 0);
        return () => clearTimeout(t);
    }, [load, search]);

    // Gabungkan baris hasil mutasi bila server mengembalikan objeknya;
    // selain itu muat ulang halaman saat ini tanpa skeleton (granular:
    // search/filter/halaman tidak direset).
    const refreshAfter = useCallback(async (body) => {
        const candidate = body && typeof body === 'object'
            ? Object.values(body).find((v) => v && typeof v === 'object'
                && !Array.isArray(v) && v.id !== undefined)
            : null;
        if (candidate && rows.some((r) => r.id === candidate.id)) {
            setRows((prev) => prev.map((r) => (r.id === candidate.id
                ? { ...r, ...candidate } : r)));
            return;
        }
        await load();
    }, [load, rows]);

    // Jalankan mutasi; kembalikan {ok, body, message}. Tidak menutup
    // sheet/dialog apa pun — pemanggil yang memutuskan sesudah sukses.
    const act = async (path, payload, successText) => {
        setBusy(true);
        try {
            const { res, body } = await api(path, {
                method: 'POST',
                body: JSON.stringify(payload ?? {}),
            });
            if (!res.ok) {
                const message = res.status === 404 || res.status === 501
                    ? 'Endpoint ini belum tersedia di server; perubahan tidak tersimpan.'
                    : serverMessage(body, res.status);
                return { ok: false, body, message };
            }
            if (successText) toast(body?.message ?? successText);
            await refreshAfter(body);
            return { ok: true, body, message: body?.message ?? successText ?? '' };
        } catch {
            return { ok: false, body: null, message: 'Tidak bisa menghubungi server. Coba lagi.' };
        } finally {
            setBusy(false);
        }
    };

    const runConfirm = async (actionValues = {}) => {
        if (!confirm || busy) return;
        const { kind, row, action } = confirm;
        setConfirmError('');
        let result;
        if (kind === 'bulk-approve' || kind === 'bulk-reject') {
            const verb = kind === 'bulk-approve' ? 'approve' : 'reject';
            let done = 0;
            let lastError = '';
            for (const id of selected) {
                // eslint-disable-next-line no-await-in-loop
                const r = await act(`/api/hr/${resource}/${id}/${verb}`, { note }, '');
                if (r.ok) done += 1; else lastError = r.message;
            }
            if (done === selected.size) {
                toast(`${done} data diproses.`);
                setConfirm(null); setNote('');
            } else {
                setConfirmError(`${done} dari ${selected.size} berhasil. ${lastError}`);
                await load();
            }
            return;
        }
        if (kind === 'delete') {
            result = await act(`/api/hr/${resource}/${row.id}/delete`, {}, 'Data dihapus.');
        } else if (kind === 'approve' || kind === 'reject') {
            result = await act(
                `/api/hr/${resource}/${row.id}/${kind}`,
                { note },
                kind === 'approve' ? 'Disetujui.' : 'Ditolak.',
            );
        } else if (kind === 'extra') {
            result = await act(
                `/api/hr/${resource}/${row.id}/${action.action}`,
                { note, ...actionValues,
                  ...(action.payload ? action.payload(row, actionValues) : {}) },
                action.success ?? 'Berhasil.',
            );
        }
        if (result?.ok) { setConfirm(null); setNote(''); }
        else if (result) setConfirmError(result.message);
    };

    const submitSheet = async (payload) => {
        if (busy) return;
        setSheetError('');
        const mode = sheet.mode;
        const row = sheet.row ?? {};
        let body = { ...payload };
        // Edit selalu mengirim id baris yang diubah (path + payload),
        // agar server tidak menebak dari kunci lain (mis. slip gaji
        // upsert user+periode).
        if (mode === 'edit' && row.id !== undefined) body.id = row.id;
        if (transformPayload) body = transformPayload(body, { mode, row });
        const path = mode === 'edit'
            ? `/api/hr/${resource}/${row.id}`
            : `/api/hr/${resource}`;
        const result = await act(
            path,
            body,
            mode === 'edit' ? 'Perubahan tersimpan.' : 'Data dibuat.',
        );
        if (result.ok) setSheet(null);
        else setSheetError(result.message);
    };

    const pageCounts = useMemo(() => {
        if (meta.status_counts) return Object.entries(meta.status_counts);
        const counts = {};
        rows.forEach((r) => { if (r.status) counts[r.status] = (counts[r.status] ?? 0) + 1; });
        return Object.entries(counts);
    }, [rows, meta.status_counts]);

    const decidable = (row) => allowApproval
        && approvalStatuses.includes(row.status)
        && row.can_approve !== false;
    const selectable = rows.filter(decidable);
    const allChecked = selectable.length > 0
        && selectable.every((r) => selected.has(r.id));
    const toggleAll = () => setSelected(
        allChecked ? new Set() : new Set(selectable.map((r) => r.id)),
    );
    const toggleOne = (id) => setSelected((s) => {
        const next = new Set(s);
        if (next.has(id)) next.delete(id); else next.add(id);
        return next;
    });

    const visibleActions = (row) => extraActions.filter(
        (a) => canRole(role, a.roles) && (!a.when || a.when(row)),
    );
    const hasActiveFilter = Boolean(search || status
        || Object.values(filterValues).some((v) => v && (typeof v !== 'object' || v.start || v.end)));

    return (
        <AdminLayout
            title={title}
            sub={sub}
            actions={allowCreate ? (
                <Button label={createLabel ?? `+ ${title} baru`} variant="primary"
                    onClick={() => { setSheetError(''); setSheet({ mode: 'create' }); }} />
            ) : null}
        >
            <div className="hr-toast-stack" aria-live="polite">
                {toasts.filter((t) => t.text).map((t) => (
                    <div key={t.id} className={`hr-toast ${t.kind}`} role="status">{t.text}</div>
                ))}
            </div>

            {summary ? summary(rows, meta) : null}

            <Card padding={4}>
                <div className="hr-toolbar">
                    <div className="hr-search">
                        <TextInput
                            label="Cari" isLabelHidden type="search" hasClear
                            placeholder={`Cari ${title.toLowerCase()}...`}
                            value={search}
                            onChange={(v) => { setSearch(v); setPage(1); }}
                        />
                    </div>
                    {statuses.length > 0 ? (
                        <div className="hr-filter">
                            <Selector
                                label={filterLabel}
                                options={statuses.map(([v, label]) => ({
                                    value: String(v), label,
                                }))}
                                value={status || null}
                                hasClear
                                hasSearch={statuses.length > 8}
                                searchPlaceholder={`Cari ${filterLabel.toLowerCase()}…`}
                                placeholder="Semua"
                                emptyText="Tidak ada pilihan"
                                emptySearchText="Tidak ada hasil pencarian"
                                presentation="adaptive"
                                width="100%"
                                onChange={(v) => { setStatus(v ?? ''); setPage(1); }}
                            />
                        </div>
                    ) : null}
                    {filters.map((f) => (
                        <div key={f.param} className="hr-filter">
                            <FilterInput
                                filter={f}
                                value={filterValues[f.param] ?? null}
                                onChange={(v) => {
                                    setFilterValues((prev) => ({ ...prev, [f.param]: v }));
                                    setPage(1);
                                }}
                            />
                        </div>
                    ))}
                    {hasActiveFilter ? (
                        <Button label="Bersihkan filter" variant="ghost"
                            onClick={() => {
                                setSearch(''); setStatus('');
                                setFilterValues({}); setPage(1);
                            }} />
                    ) : null}
                    <Button label="Muat ulang" variant="ghost" onClick={load}
                        isLoading={state === 'loading'} />
                    {bulkApproval && allowApproval && selected.size > 0 ? (
                        <span className="row-actions">
                            <Button label={`Setujui ${selected.size} terpilih`} variant="primary"
                                onClick={() => { setConfirmError(''); setConfirm({ kind: 'bulk-approve' }); }} />
                            <Button label="Tolak terpilih" variant="destructive"
                                onClick={() => { setConfirmError(''); setConfirm({ kind: 'bulk-reject' }); }} />
                        </span>
                    ) : null}
                </div>

                {pageCounts.length > 0 && state === 'ready' ? (
                    <div className="hr-chips">
                        {pageCounts.map(([s, n]) => (
                            <Button key={s}
                                label={`${statusLabel(statuses, s)}: ${n}`}
                                variant={status === s ? 'primary' : 'ghost'}
                                onClick={() => {
                                    setStatus(status === s ? '' : s);
                                    setPage(1);
                                }} />
                        ))}
                        <span className="hr-chip-note">
                            {meta.status_counts ? 'total semua data' : 'hitungan halaman ini'}
                        </span>
                    </div>
                ) : null}

                {state === 'loading' ? (
                    <div className="hr-skeletons" aria-label="Memuat data">
                        {[0, 1, 2, 3, 4, 5].map((i) => (
                            <Skeleton key={i} width="100%" height={44} index={i} />
                        ))}
                    </div>
                ) : state === 'missing' ? (
                    <EmptyState
                        title="API HR belum tersedia"
                        description={`Endpoint /api/hr/${resource} belum ada di server (404/501), jadi belum ada data yang bisa ditampilkan. Tidak ada data contoh yang ditampilkan.`}
                        actions={<Button label="Coba lagi" variant="secondary" onClick={load} />}
                    />
                ) : state === 'forbidden' ? (
                    <EmptyState
                        title="Tidak ada akses"
                        description="Sesi admin tidak diterima endpoint HR (401/403). Masuk ulang sebagai admin, atau peran akun ini belum diberi izin HR."
                        actions={<Button label="Ke halaman masuk" variant="secondary" href="/admin/login" />}
                    />
                ) : state === 'error' ? (
                    <EmptyState
                        title="Gagal memuat data"
                        description={errorMsg}
                        actions={<Button label="Coba lagi" variant="secondary" onClick={load} />}
                    />
                ) : rows.length === 0 ? (
                    <EmptyState
                        title="Belum ada data"
                        description={hasActiveFilter
                            ? 'Tidak ada data yang cocok dengan pencarian/filter saat ini.'
                            : `Belum ada data ${title.toLowerCase()} yang tercatat.`}
                        actions={allowCreate ? (
                            <Button label="Buat data pertama" variant="primary"
                                onClick={() => { setSheetError(''); setSheet({ mode: 'create' }); }} />
                        ) : null}
                    />
                ) : (
                    <div className="hr-table-wrap">
                        <table>
                            <thead>
                                <tr>
                                    {bulkApproval && allowApproval ? (
                                        <th><CheckboxInput
                                            label="Pilih semua yang menunggu di halaman ini"
                                            isLabelHidden value={allChecked}
                                            onChange={toggleAll} /></th>
                                    ) : null}
                                    {columns.map((c) => <th key={c.label}>{c.label}</th>)}
                                    <th>Aksi</th>
                                </tr>
                            </thead>
                            <tbody>
                                {rows.map((row) => (
                                    <tr key={row.id}>
                                        {bulkApproval && allowApproval ? (
                                            <td>{decidable(row) ? (
                                                <CheckboxInput
                                                    label={`Pilih ${row.title ?? row.name ?? title}`}
                                                    isLabelHidden
                                                    value={selected.has(row.id)}
                                                    onChange={() => toggleOne(row.id)} />
                                            ) : null}</td>
                                        ) : null}
                                        {columns.map((c) => (
                                            <td key={c.label} data-label={c.label}>
                                                {formatCell(row, c, statuses)}
                                            </td>
                                        ))}
                                        <td data-label="Aksi">
                                            <div className="row-actions">
                                                <Button label="Detail" variant="ghost"
                                                    onClick={() => setSheet({ mode: 'detail', row })} />
                                                {allowEdit ? (
                                                    <Button label="Ubah" variant="secondary"
                                                        onClick={() => {
                                                            setSheetError('');
                                                            setSheet({ mode: 'edit', row });
                                                        }} />
                                                ) : null}
                                                {decidable(row) ? (
                                                    <>
                                                        <Button label="Setujui" variant="primary"
                                                            onClick={() => {
                                                                setConfirmError('');
                                                                setConfirm({ kind: 'approve', row });
                                                            }} />
                                                        <Button label="Tolak" variant="destructive"
                                                            onClick={() => {
                                                                setConfirmError('');
                                                                setConfirm({ kind: 'reject', row });
                                                            }} />
                                                    </>
                                                ) : null}
                                                {visibleActions(row).map((a) => (
                                                    <Button key={a.action} label={a.label}
                                                        variant={a.variant ?? 'secondary'}
                                                        isLoading={busyAction === `${row.id}:${a.action}`}
                                                        isDisabled={busy}
                                                        onClick={async () => {
                                                            if (a.confirm || a.actionFields) {
                                                                setConfirmError('');
                                                                setConfirm({ kind: 'extra', row, action: a });
                                                                return;
                                                            }
                                                            setBusyAction(`${row.id}:${a.action}`);
                                                            try {
                                                                const r = await act(
                                                                    `/api/hr/${resource}/${row.id}/${a.action}`,
                                                                    a.payload ? a.payload(row, {}) : {},
                                                                    a.success ?? 'Berhasil.',
                                                                );
                                                                if (!r.ok) toast(r.message, 'bad');
                                                            } finally {
                                                                setBusyAction(null);
                                                            }
                                                        }} />
                                                ))}
                                                {allowDelete ? (
                                                    <Button label="Hapus" variant="destructive"
                                                        onClick={() => {
                                                            setConfirmError('');
                                                            setConfirm({ kind: 'delete', row });
                                                        }} />
                                                ) : null}
                                            </div>
                                        </td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                )}

                {state === 'ready' && meta.total > 0 ? (
                    <div className="hr-pagination">
                        <span>{meta.total} data · halaman {meta.page} dari {meta.total_pages}</span>
                        <Pagination
                            page={page}
                            onChange={setPage}
                            totalItems={meta.total}
                            pageSize={perPage}
                            pageSizeOptions={[10, 20, 50]}
                            onPageSizeChange={(n) => { setPerPage(n); setPage(1); }}
                            label={`Halaman ${title}`}
                        />
                    </div>
                ) : null}
            </Card>

            <Drawer
                isOpen={sheet !== null}
                onOpenChange={(open) => { if (!open && !busy) setSheet(null); }}
                side="end"
                width="min(560px, 100vw)"
                padding={0}
                experimental={{ isFullWidthOnMobile: true }}
                label={sheet?.mode === 'detail'
                    ? `Detail ${title}`
                    : `${sheet?.mode === 'edit' ? 'Ubah' : 'Buat'} ${title}`}
            >
                {sheet?.mode === 'detail' ? (
                    <DetailView row={sheet.row} columns={columns} statuses={statuses}
                        extra={detailExtra} onClose={() => setSheet(null)} />
                ) : sheet ? (
                    <ResourceForm
                        key={`${sheet.mode}-${sheet.row?.id ?? 'new'}`}
                        fields={fields.filter((f) => !f.modes || f.modes.includes(sheet.mode))}
                        initial={sheet.row ?? {}}
                        mode={sheet.mode}
                        busy={busy}
                        serverError={sheetError}
                        heading={`${sheet.mode === 'edit' ? 'Ubah' : 'Buat'} ${title}`}
                        submitLabel={sheet.mode === 'edit' ? 'Simpan perubahan' : 'Buat data'}
                        onCancel={() => { if (!busy) setSheet(null); }}
                        onSubmit={submitSheet}
                    />
                ) : null}
            </Drawer>

            <Dialog
                isOpen={confirm !== null}
                onOpenChange={(open) => {
                    if (!open && !busy) { setConfirm(null); setNote(''); setConfirmError(''); }
                }}
                purpose="form"
                width="min(480px, calc(100vw - 24px))"
            >
                {confirm ? (
                    <ConfirmForm
                        key={`${confirm.kind}-${confirm.row?.id ?? 'bulk'}-${confirm.action?.action ?? ''}`}
                        confirm={confirm}
                        title={title}
                        note={note}
                        setNote={setNote}
                        busy={busy}
                        error={confirmError}
                        onCancel={() => { setConfirm(null); setNote(''); setConfirmError(''); }}
                        onConfirm={runConfirm}
                    />
                ) : null}
            </Dialog>
        </AdminLayout>
    );
}

// Filter server tambahan di toolbar: picker relasi (options),
// select enum, tanggal, atau rentang tanggal — semua Astryx,
// semua terkirim sebagai query param ke server (bukan saring lokal).
function FilterInput({ filter: f, value, onChange }) {
    const pickerKind = PICKER_KINDS[f.type] ? f.type : null;
    const picker = usePicker(pickerKind);
    const selectOptions = useSelectOptions(f);
    if (f.type === 'daterange') {
        return (
            <DateRangeInput
                label={f.label}
                value={value?.start && value?.end
                    ? { start: value.start, end: value.end }
                    : null}
                hasClear
                placeholder="Semua tanggal"
                presentation="adaptive-bottom-sheet"
                width="100%"
                onChange={(v) => onChange(v
                    ? { start: v.start ?? null, end: v.end ?? null } : null)}
            />
        );
    }
    if (f.type === 'period') {
        return (
            <PeriodInput
                label={f.label}
                value={value ?? ''}
                onChange={(v) => onChange(v || null)}
            />
        );
    }
    if (f.type === 'date') {
        return (
            <DateInput
                label={f.label}
                value={value ?? undefined}
                hasClear
                placeholder="Semua tanggal"
                presentation="adaptive-bottom-sheet"
                width="100%"
                onChange={(v) => onChange(v ?? null)}
            />
        );
    }
    const noun = pickerKind ? PICKER_KINDS[pickerKind].noun : null;
    return (
        <Selector
            label={f.label}
            options={toSelectorOptions(
                pickerKind ? (picker.options ?? []) : selectOptions, value)}
            value={value === null || value === undefined || value === ''
                ? null : String(value)}
            hasClear
            hasSearch
            searchPlaceholder={noun ? `Cari ${noun}…` : `Cari ${f.label.toLowerCase()}…`}
            placeholder="Semua"
            emptyText={picker.error ?? 'Tidak ada pilihan'}
            emptySearchText="Tidak ada hasil pencarian"
            presentation="adaptive"
            isLoading={pickerKind ? picker.loading : false}
            width="100%"
            onChange={(v) => onChange(v)}
        />
    );
}

function confirmTitle(confirm, title) {
    if (confirm.kind === 'delete') return `Hapus data ${title}?`;
    if (confirm.kind === 'approve') return 'Setujui pengajuan ini?';
    if (confirm.kind === 'reject') return 'Tolak pengajuan ini?';
    if (confirm.kind === 'bulk-approve') return 'Setujui semua terpilih?';
    if (confirm.kind === 'bulk-reject') return 'Tolak semua terpilih?';
    return confirm.action?.confirmTitle ?? 'Lanjutkan aksi ini?';
}

function confirmBody(confirm) {
    if (confirm.kind === 'delete') return 'Data dihapus permanen dari server. Tindakan ini tercatat di log audit.';
    if (confirm.kind.startsWith('bulk')) return 'Keputusan berlaku untuk semua data terpilih di halaman ini dan tercatat di log audit.';
    if (confirm.kind === 'extra') return confirm.action?.confirm ?? '';
    return 'Keputusan tercatat di log audit dan karyawan menerima notifikasi.';
}

// Konversi nilai form -> payload server. Dipakai ResourceForm dan
// ConfirmForm (actionFields) agar perilakunya identik: picker ID
// angka/null eksplisit, select kosong '', daterange terurai,
// pertanyaan/komponen dibersihkan, lampiran attachment_* (atau
// null eksplisit bila dihapus). Mengembalikan {payload, errors};
// async hanya untuk legacyBase64 dokumen lama.
async function buildPayload(fields, values, initial) {
    const errs = {};
    const payload = {};
    for (const f of fields) {
        if (f.showWhen && !f.showWhen(values)) {
            // Field tersembunyi (mis. divisi saat audiens semua):
            // relasi dikosongkan eksplisit agar sisa pilihan lama
            // tidak ikut terkirim.
            if (PICKER_KINDS[f.type]) payload[f.name] = null;
            continue;
        }
        let v = values[f.name];
        if (f.type === 'file') {
            // payloadPrefix memisahkan lampiran kedua dari bukti
            // utama: payment_proof_* (bukti bayar reimbursement)
            // dan return_attachment_* (bukti pengembalian aset)
            // tidak pernah menimpa attachment_*.
            const prefix = f.payloadPrefix ?? 'attachment';
            const state = v ?? { status: 'empty' };
            if (state.status === 'uploading') {
                errs[f.name] = 'Lampiran masih diunggah; tunggu sampai selesai.';
            } else if (state.status === 'error') {
                errs[f.name] = 'Lampiran gagal diunggah. Coba lagi atau hapus berkasnya.';
            } else if (state.status === 'done' && state.result) {
                payload[`${prefix}_url`] = state.result.url;
                payload[`${prefix}_name`] = state.result.name;
                payload[`${prefix}_mime`] = state.result.mime;
                payload[`${prefix}_size`] = state.result.size;
                if (prefix === 'attachment' && f.legacyBase64 && state.file) {
                    try {
                        payload.attachment_base64 = await readFileAsBase64(state.file);
                    } catch {
                        errs[f.name] = 'Berkas tidak bisa dibaca. Pilih berkas lain.';
                    }
                }
            } else if (state.status === 'existing' && state.existing?.url) {
                payload[`${prefix}_url`] = state.existing.url;
                payload[`${prefix}_name`] = state.existing.name;
                payload[`${prefix}_mime`] = state.existing.mime;
                payload[`${prefix}_size`] = state.existing.size;
            } else if (state.status === 'removed') {
                payload[`${prefix}_url`] = null;
                payload[`${prefix}_name`] = null;
                payload[`${prefix}_mime`] = null;
                payload[`${prefix}_size`] = null;
            }
            if (f.required && !payload[`${prefix}_url`] && !errs[f.name]) {
                errs[f.name] = `${f.label} wajib diunggah.`;
            }
            continue;
        }
        if (f.type === 'daterange') {
            const start = v?.start ?? null;
            const end = v?.end ?? null;
            if (f.required && !start) errs[f.name] = `${f.label} wajib dipilih.`;
            if (start && end && start > end) {
                errs[f.name] = 'Tanggal mulai tidak boleh sesudah tanggal selesai.';
            }
            payload[f.start] = start;
            payload[f.end] = end ?? start;
            continue;
        }
        if (f.type === 'questions') {
            v = (Array.isArray(v) ? v : [])
                .map((q) => {
                    const clean = { ...q, text: String(q.text ?? '').trim() };
                    if (clean.type === 'multiple') clean.type = 'multiple_choice';
                    if (clean.type === 'choice' || clean.type === 'multiple_choice') {
                        clean.options = (q.options ?? [])
                            .map((o) => String(o).trim()).filter(Boolean);
                    } else {
                        delete clean.options;
                    }
                    return clean;
                })
                .filter((q) => q.text);
            if (v.length > 100) errs[f.name] = 'Maksimal 100 pertanyaan.';
            const badChoice = v.find((q) => (q.type === 'choice'
                || q.type === 'multiple_choice')
                && (!q.options || q.options.length < 1
                    || q.options.length > 20));
            if (badChoice) {
                errs[f.name] = `Pertanyaan "${badChoice.text}" butuh 1-20 opsi.`;
            }
        }
        if (f.type === 'components') {
            v = (Array.isArray(v) ? v : [])
                .map((c) => ({
                    name: String(c.name ?? '').trim(),
                    amount: Number(c.amount) || 0,
                    type: c.type === 'deduction' ? 'deduction' : 'earning',
                }))
                .filter((c) => c.name);
        }
        if (f.type === 'number' || f.type === 'money' || f.type === 'slider'
            || PICKER_KINDS[f.type]) {
            v = v === '' || v === null || v === undefined ? null : Number(v);
            if (v !== null && Number.isNaN(v)) errs[f.name] = `${f.label} harus angka.`;
        }
        // Selector yang dikosongkan bernilai null; picker relasi
        // dikirim null eksplisit, select biasa tetap '' seperti
        // form lama agar kontrak backend tidak berubah.
        if (f.type === 'select' && v === null) v = '';
        if (typeof v === 'string') v = v.trim();

        const required = f.required
            && !(f.requiredUnless && fileHasValue(values[f.requiredUnless]));
        if (required && (v === '' || v === null || v === undefined
            || (Array.isArray(v) && v.length === 0))) {
            errs[f.name] = `${f.label} wajib diisi.`;
        }
        if (f.pattern && v && !f.pattern.test(String(v))) {
            errs[f.name] = f.patternMsg ?? `${f.label} formatnya tidak valid.`;
        }
        if (typeof v === 'number') {
            if (f.min !== undefined && v < f.min) errs[f.name] = `${f.label} minimal ${f.min}.`;
            if (f.max !== undefined && v > f.max) errs[f.name] = `${f.label} maksimal ${f.max}.`;
        }
        if (f.validate) {
            const message = f.validate(v, values);
            if (message) errs[f.name] = message;
        }
        // Payload edit lengkap: field relasi yang dikosongkan
        // dikirim null eksplisit (bukan dihilangkan) agar server
        // membedakan "kosongkan" dari "tidak diubah"; field teks
        // kosong dikirim ''.
        if (v !== undefined) payload[f.name] = v;
    }
    return { payload, errors: errs };
}

function fileHasValue(state) {
    return Boolean(state && (state.status === 'done' || state.status === 'existing'
        || state.status === 'uploading' || state.file));
}

function ConfirmForm({ confirm, title, note, setNote, busy, error, onCancel, onConfirm }) {
    const actionFields = confirm.action?.actionFields ?? [];
    const [values, setValues] = useState(() => Object.fromEntries(
        actionFields.map((f) => [f.name, fieldInitial(f, confirm.row ?? {})]),
    ));
    const [errors, setErrors] = useState({});
    const [preparing, setPreparing] = useState(false);

    const submit = async (e) => {
        e.preventDefault();
        if (busy || preparing) return;
        setPreparing(true);
        try {
            const { payload, errors: errs } = await buildPayload(
                actionFields, values, confirm.row ?? {});
            setErrors(errs);
            if (Object.keys(errs).length === 0) onConfirm(payload);
        } finally {
            setPreparing(false);
        }
    };

    const destructive = confirm.kind.includes('reject') || confirm.kind === 'delete';
    const rowName = confirm.row?.title ?? confirm.row?.name
        ?? confirm.row?.employee_name ?? null;
    return (
        <form className="hr-confirm" onSubmit={submit} noValidate>
            <h2>{confirmTitle(confirm, title)}</h2>
            {rowName ? <p><strong>{rowName}</strong></p> : null}
            <p>{confirmBody(confirm)}</p>
            {actionFields
                .filter((f) => !f.showWhen || f.showWhen(values))
                .map((f) => (
                    <FieldInput key={f.name} field={f} value={values[f.name]}
                        error={errors[f.name]} initial={confirm.row ?? {}}
                        onChange={(v) => setValues((prev) => ({
                            ...prev,
                            [f.name]: typeof v === 'function' ? v(prev[f.name]) : v,
                        }))} />
                ))}
            {confirm.kind !== 'delete' && !confirm.action?.hideNote ? (
                <TextArea
                    label="Catatan (opsional, tercatat di audit)"
                    value={note}
                    rows={3}
                    placeholder="Alasan / catatan keputusan..."
                    width="100%"
                    onChange={(v) => setNote(v)}
                />
            ) : null}
            {error ? <div className="error" role="alert">{error}</div> : null}
            <div className="row-actions hr-confirm-actions">
                <Button label="Batal" variant="ghost" isDisabled={busy || preparing}
                    onClick={onCancel} />
                <Button
                    label={busy || preparing ? 'Memproses...'
                        : destructive ? 'Ya, lanjutkan' : 'Ya, setujui'}
                    variant={destructive ? 'destructive' : 'primary'}
                    type="submit"
                    isLoading={busy || preparing}
                />
            </div>
        </form>
    );
}

function DetailView({ row, columns, statuses, extra, onClose }) {
    const known = new Set(columns.flatMap((c) => (Array.isArray(c.key) ? c.key : [c.key])));
    const decision = decisionLabel(row);
    // Kolom yang sama dengan tabel, kecuali kunci internal/ID mentah
    // dan label keputusan yang sudah jadi banner di atas; nilai
    // kosong/null/false tidak ditampilkan di detail.
    const columnEntries = columns.flatMap((c) => {
        if (c.type === 'attachment') return [];
        const keys = Array.isArray(c.key) ? c.key : [c.key];
        if (keys.every((k) => k === 'id' || isHiddenDetailKey(k))) return [];
        if (keys.some((k) => ['decision_label', 'approved_by_label',
            'paid_by_label'].includes(k))) return [];
        if (isEmptyDetailValue(cellValue(row, c))) return [];
        return [{ key: c.label, label: c.label, value: formatCell(row, c, statuses) }];
    });
    const columnValues = new Set(
        columns.map((c) => cellValue(row, c))
            .filter((v) => v !== null && typeof v !== 'object')
            .map(String),
    );
    const restObj = Object.fromEntries(
        Object.entries(row ?? {}).filter(([k]) => !known.has(k) && k !== 'id'),
    );
    // Nama yang sudah tampil sebagai kolom tidak diulang dari kunci
    // *_name lain; *_id/metadata/*_json/lampiran mentah disaring
    // detailEntries, lampiran tampil sebagai blok sendiri di bawah.
    const rest = detailEntries(restObj, statuses)
        .filter((e) => !(e.key.endsWith('_name')
            && columnValues.has(String(row?.[e.key]))));
    const attachment = attachmentOf(row);
    const extraAttachments = [
        ['payment_proof', 'Bukti pembayaran'],
        ['return_attachment', 'Bukti pengembalian'],
        ['handover', 'Bukti serah terima'],
    ].map(([prefix, label]) => ({ label, att: attachmentOf(row, prefix) }))
        .filter((x) => x.att);
    return (
        <div className="hr-sheet">
            <h2>{row?.title ?? row?.name ?? 'Detail'}</h2>
            {decision ? <div className="hr-decision" role="status">{decision}</div> : null}
            {(row?.paid_by_label
                ?? (personLabel(row, 'paid_by')
                    ? `Dibayar oleh ${personLabel(row, 'paid_by')}` : null))
                && (row?.paid_by_label
                    ?? `Dibayar oleh ${personLabel(row, 'paid_by')}`) !== decision ? (
                <div className="hr-decision" role="status">
                    {row?.paid_by_label
                        ?? `Dibayar oleh ${personLabel(row, 'paid_by')}`}
                </div>
            ) : null}
            <dl className="hr-detail">
                {columnEntries.map((e) => (
                    <div key={e.key}><dt>{e.label}</dt><dd>{e.value}</dd></div>
                ))}
                {rest.map((e) => (
                    <div key={e.key}><dt>{e.label}</dt><dd>{e.value}</dd></div>
                ))}
                {attachment ? (
                    <div>
                        <dt>Lampiran</dt>
                        <dd><AttachmentBlock attachment={attachment} /></dd>
                    </div>
                ) : null}
                {extraAttachments.map((x) => (
                    <div key={x.label}>
                        <dt>{x.label}</dt>
                        <dd><AttachmentBlock attachment={x.att} /></dd>
                    </div>
                ))}
            </dl>
            {extra ? extra(row) : null}
            <div className="row-actions">
                <Button label="Tutup" variant="secondary" onClick={onClose} />
            </div>
        </div>
    );
}

// --- Field interaktif Astryx (satu-satunya jalur input form) ---
function FieldInput({ field: f, value, error, initial, onChange }) {
    const pickerKind = PICKER_KINDS[f.type] ? f.type : null;
    const picker = usePicker(pickerKind);
    const selectOptions = useSelectOptions(f);
    const status = error ? { type: 'error', message: error } : undefined;

    if (f.type === 'period') {
        return (
            <PeriodInput label={f.label} value={value} error={error}
                required={f.required} hint={f.hint} onChange={onChange} />
        );
    }
    if (f.type === 'file') {
        return <UploadField field={f} value={value} error={error} onChange={onChange} />;
    }
    if (f.type === 'questions') {
        return (
            <QuestionsEditor field={f} value={value} error={error}
                onChange={onChange} />
        );
    }
    if (f.type === 'components') {
        return (
            <ComponentsEditor field={f} value={value} error={error}
                onChange={onChange} />
        );
    }
    if (f.type === 'slider') {
        const min = f.min ?? 0;
        const max = f.max ?? 100;
        const numeric = Math.min(max, Math.max(min, Number(value) || 0));
        return (
            <div className="field">
                <Slider
                    label={f.label}
                    value={numeric}
                    min={min}
                    max={max}
                    step={f.step ?? 1}
                    formatValue={f.formatValue}
                    valueDisplay="text"
                    width="100%"
                    status={status}
                    onChange={(v) => onChange(v)}
                />
                {f.hint ? <small className="hr-hint">{f.hint}</small> : null}
            </div>
        );
    }
    if (f.type === 'switch' || f.type === 'checkbox') {
        return (
            <div className="field">
                <Switch
                    label={f.label}
                    description={f.hint}
                    value={Boolean(value)}
                    width="100%"
                    onChange={(checked) => onChange(checked)}
                />
                {error ? <small className="hr-field-error" role="alert">{error}</small> : null}
            </div>
        );
    }
    if (f.type === 'date') {
        return (
            <div className="field">
                <DateInput
                    label={f.label}
                    description={f.hint}
                    isRequired={!!f.required}
                    value={value ? String(value).slice(0, 10) : undefined}
                    hasClear
                    placeholder="Pilih tanggal…"
                    presentation="adaptive-bottom-sheet"
                    status={status}
                    width="100%"
                    onChange={(v) => onChange(v ?? '')}
                />
            </div>
        );
    }
    if (f.type === 'datetime-local' || f.type === 'datetime') {
        return (
            <div className="field">
                <DateTimeInput
                    label={f.label}
                    description={f.hint}
                    isRequired={!!f.required}
                    value={value ? String(value).slice(0, 16) : undefined}
                    hasClear
                    hourFormat="24h"
                    placeholder="Pilih tanggal & jam…"
                    presentation="adaptive-bottom-sheet"
                    status={status}
                    width="100%"
                    onChange={(v) => onChange(v ?? '')}
                />
            </div>
        );
    }
    if (f.type === 'time') {
        return (
            <div className="field">
                <TimeInput
                    label={f.label}
                    description={f.hint}
                    isRequired={!!f.required}
                    value={value ? String(value).slice(0, 5) : undefined}
                    hasClear
                    hourFormat="24h"
                    placeholder="Pilih jam…"
                    presentation="adaptive-bottom-sheet"
                    status={status}
                    width="100%"
                    onChange={(v) => onChange(v ?? '')}
                />
            </div>
        );
    }
    if (f.type === 'daterange') {
        return (
            <div className="field">
                <DateRangeInput
                    label={f.label}
                    description={f.hint}
                    isRequired={!!f.required}
                    value={value?.start && value?.end
                        ? { start: value.start, end: value.end }
                        : null}
                    hasClear
                    placeholder="Pilih rentang tanggal…"
                    presentation="adaptive-bottom-sheet"
                    status={status}
                    width="100%"
                    onChange={(v) => onChange(v
                        ? { start: v.start ?? null, end: v.end ?? null }
                        : null)}
                />
            </div>
        );
    }
    if (f.type === 'select' && f.segmented) {
        const options = toSelectorOptions(selectOptions, value);
        return (
            <div className="field">
                <span>{f.label}{f.required ? ' *' : ''}</span>
                <ResponsiveSegmented
                    label={f.label}
                    options={options}
                    value={value === null || value === undefined || value === ''
                        ? (options[0]?.value ?? '') : String(value)}
                    onChange={(v) => onChange(v)}
                />
                {f.hint ? <small className="hr-hint">{f.hint}</small> : null}
                {error ? <small className="hr-field-error" role="alert">{error}</small> : null}
            </div>
        );
    }
    if (f.type === 'select' || pickerKind) {
        // Label nilai lama picker dari nama pendamping row
        // (assignee_name/division_name/owner_name/dst.), bukan ID.
        const legacyName = pickerKind && initial
            ? (f.legacyLabelKeys ?? []).map((k) => initial[k]).find(Boolean)
                ?? initial[`${pickerKind}_name`]
                ?? (pickerKind === 'employee'
                    ? initial.employee_name ?? initial.owner_name
                        ?? initial.borrower_name ?? initial.supervisor_name
                    : null)
                ?? (pickerKind === 'task' ? initial.task_title : null)
                ?? (pickerKind === 'asset' ? initial.asset_name : null)
                ?? (pickerKind === 'division' ? initial.division_name : null)
                ?? (pickerKind === 'office' ? initial.office_name : null)
            : null;
        const options = toSelectorOptions(
            pickerKind ? (picker.options ?? []) : selectOptions,
            value,
            pickerKind ? (legacyName ?? 'Pilihan saat ini') : null,
        );
        const noun = pickerKind ? PICKER_KINDS[pickerKind].noun : null;
        return (
            <div className="field">
                <Selector
                    label={f.label}
                    description={f.hint}
                    isRequired={!!f.required}
                    options={options}
                    value={value === '' || value === null || value === undefined
                        ? null : String(value)}
                    hasClear
                    hasSearch={pickerKind ? true : options.length > 8}
                    searchPlaceholder={pickerKind
                        ? `Cari ${noun}…` : 'Cari…'}
                    placeholder={pickerKind
                        ? `Pilih ${noun}…`
                        : `Pilih ${f.label.toLowerCase()}…`}
                    emptyText={pickerKind
                        ? `Belum ada ${noun} yang bisa dipilih`
                        : 'Tidak ada pilihan'}
                    emptySearchText="Tidak ada hasil pencarian"
                    presentation="adaptive"
                    isLoading={pickerKind ? picker.loading : false}
                    status={status}
                    width="100%"
                    onChange={(v) => onChange(v)}
                />
                {pickerKind && picker.legacy ? (
                    <small className="hr-hint">
                        Opsi terpusat belum tersedia; daftar {noun} dimuat
                        dari data lama.
                    </small>
                ) : null}
                {pickerKind && picker.error ? (
                    <span className="hr-field-error" role="alert">
                        Daftar {noun} gagal dimuat: {picker.error}{' '}
                        <Button label="Coba lagi" variant="ghost"
                            onClick={picker.retry} />
                    </span>
                ) : null}
            </div>
        );
    }
    if (f.type === 'textarea') {
        return (
            <div className="field">
                <TextArea
                    label={f.label}
                    description={f.hint}
                    isRequired={!!f.required}
                    value={value ?? ''}
                    rows={f.rows ?? 4}
                    placeholder={f.placeholder ?? ''}
                    status={status}
                    width="100%"
                    onChange={(v) => onChange(v)}
                />
            </div>
        );
    }
    if (f.type === 'number' || f.type === 'money') {
        return (
            <div className="field">
                <NumberInput
                    label={f.label}
                    description={f.hint}
                    isRequired={!!f.required}
                    value={value === '' || value === null || value === undefined
                        ? null : Number(value)}
                    hasClear
                    min={f.min}
                    max={f.max}
                    step={f.step ?? (f.type === 'money' ? 1000 : 1)}
                    placeholder={f.placeholder ?? ''}
                    status={status}
                    width="100%"
                    onChange={(v) => onChange(v)}
                />
                {f.type === 'money' && value !== null && value !== undefined
                    && value !== '' && Number.isFinite(Number(value)) ? (
                    <small className="hr-hint">{rupiah(Number(value))}</small>
                ) : null}
            </div>
        );
    }
    return (
        <div className="field">
            <TextInput
                label={f.label}
                description={f.hint}
                isRequired={!!f.required}
                type={f.type === 'email' || f.type === 'tel' ? f.type : 'text'}
                hasClear
                value={value ?? ''}
                placeholder={f.placeholder ?? ''}
                isDisabled={f.disabled}
                status={status}
                width="100%"
                onChange={(v) => onChange(v)}
            />
        </div>
    );
}

// Dropzone unggah: pilih/seret berkas -> langsung POST /api/uploads
// dengan progres; pratinjau gambar lokal; hapus/ganti; gagal ->
// error server + coba lagi (berkas tidak hilang diam-diam).
// Lampiran lama tampil dengan nama/ukuran/tipe/unduh dan bisa
// diganti atau dihapus eksplisit.
function UploadField({ field: f, value, error, onChange }) {
    const state = value ?? { status: 'empty' };
    const [previewUrl, setPreviewUrl] = useState(null);
    useEffect(() => {
        if (!state.file || !String(state.file.type).startsWith('image/')) {
            setPreviewUrl(null);
            return undefined;
        }
        const url = URL.createObjectURL(state.file);
        setPreviewUrl(url);
        return () => URL.revokeObjectURL(url);
    }, [state.file]);

    const startUpload = useCallback((file) => {
        if (!file) return;
        onChange({ status: 'uploading', file, result: null,
                   existing: state.existing ?? null, progress: 0, error: null });
        uploadFile(file, f.purpose ?? 'attachment', (progress) => {
            onChange((prev) => (prev?.file === file
                ? { ...prev, progress } : prev));
        }).then((result) => {
            onChange({ status: 'done', file, result,
                       existing: state.existing ?? null,
                       progress: 100, error: null });
        }).catch((err) => {
            onChange({ status: 'error', file, result: null,
                       existing: state.existing ?? null, progress: 0,
                       error: err?.message ?? 'Unggah gagal.' });
        });
        // state.existing dibaca saat mulai; onChange stabil dari form.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [f.purpose]);

    const current = state.status === 'done' ? state.result
        : state.status === 'existing' ? state.existing : null;
    return (
        <div className="field">
            <span>{f.label}{f.required ? ' *' : ''}</span>
            {current && state.status !== 'uploading' ? (
                <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
                    <AttachmentBlock attachment={current} />
                    <span className="row-actions">
                        <Button label="Hapus lampiran" variant="destructive"
                            onClick={() => onChange({
                                status: state.status === 'existing'
                                    ? 'removed' : 'empty',
                                file: null, result: null,
                                existing: state.existing ?? null,
                                progress: 0, error: null,
                            })} />
                    </span>
                    <small className="hr-hint">
                        Pilih berkas baru di bawah untuk mengganti lampiran ini.
                    </small>
                </div>
            ) : null}
            {state.status === 'removed' ? (
                <small className="hr-hint">
                    Lampiran lama akan dihapus saat disimpan.{' '}
                    <Button label="Batalkan hapus" variant="ghost"
                        onClick={() => onChange({
                            ...state, status: 'existing',
                        })} />
                </small>
            ) : null}
            <FileInput
                label={f.label}
                isLabelHidden
                mode="dropzone"
                value={state.file ?? null}
                accept={f.accept}
                maxSize={f.maxSizeMB ? f.maxSizeMB * 1024 * 1024 : undefined}
                isLoading={state.status === 'uploading'}
                placeholder={f.placeholder
                    ?? 'Seret berkas ke sini atau klik untuk memilih'}
                status={error ? { type: 'error', message: error } : undefined}
                width="100%"
                onChange={(file) => {
                    const picked = Array.isArray(file) ? file[0] : file;
                    if (picked) startUpload(picked);
                    else if (state.status !== 'existing') {
                        onChange({ status: state.existing ? 'existing' : 'empty',
                                   file: null, result: null,
                                   existing: state.existing ?? null,
                                   progress: 0, error: null });
                    }
                }}
            />
            {state.file ? (
                <small className="hr-hint">Lampiran terpilih</small>
            ) : null}
            {previewUrl ? (
                <img src={previewUrl} alt="Pratinjau lampiran"
                    style={{ maxWidth: '100%', maxHeight: 240, borderRadius: 8,
                             objectFit: 'contain' }} />
            ) : null}
            {state.status === 'uploading' ? (
                <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
                    <ProgressBar label={`Mengunggah ${f.label}`}
                        value={state.progress ?? 0} max={100} />
                    <span>Mengunggah {state.progress ?? 0}%</span>
                </span>
            ) : null}
            {state.status === 'done' ? (
                <small className="hr-hint" role="status">
                    Lampiran terunggah dan siap disimpan.
                </small>
            ) : null}
            {state.status === 'error' ? (
                <span className="hr-field-error" role="alert">
                    {state.error}{' '}
                    <Button label="Coba unggah lagi" variant="ghost"
                        onClick={() => startUpload(state.file)} />
                    <Button label="Hapus berkas" variant="ghost"
                        onClick={() => onChange({
                            status: state.existing ? 'existing' : 'empty',
                            file: null, result: null,
                            existing: state.existing ?? null,
                            progress: 0, error: null,
                        })} />
                </span>
            ) : null}
            {f.hint ? <small className="hr-hint">{f.hint}</small> : null}
        </div>
    );
}

const QUESTION_TYPES = [
    ['text', 'Teks bebas'], ['choice', 'Pilihan tunggal'],
    ['multiple_choice', 'Pilihan ganda'], ['scale', 'Skala'],
    ['rating', 'Rating'], ['yes_no', 'Ya / Tidak'],
];

// Editor pertanyaan survei interaktif: tambah/hapus/geser
// pertanyaan, tipe per pertanyaan, opsi untuk pilihan ganda.
function QuestionsEditor({ field: f, value, error, onChange }) {
    const questions = Array.isArray(value) && value.length
        ? value : [{ text: '', type: 'text', options: [] }];
    const update = (i, patch) => onChange(
        questions.map((q, j) => (j === i ? { ...q, ...patch } : q)));
    const move = (i, dir) => {
        const j = i + dir;
        if (j < 0 || j >= questions.length) return;
        const next = [...questions];
        [next[i], next[j]] = [next[j], next[i]];
        onChange(next);
    };
    return (
        <div className="field">
            <span>{f.label}{f.required ? ' *' : ''}</span>
            {questions.map((q, i) => (
                <div key={i} style={{ border: '1px solid #e5e5e5', borderRadius: 12,
                                       padding: 12, marginBottom: 10,
                                       display: 'flex', flexDirection: 'column', gap: 8 }}>
                    <TextInput
                        label={`Pertanyaan ${i + 1}`}
                        hasClear
                        value={q.text ?? ''}
                        placeholder="Tulis pertanyaan…"
                        width="100%"
                        onChange={(v) => update(i, { text: v })}
                    />
                    <Selector
                        label="Tipe jawaban"
                        options={toSelectorOptions(QUESTION_TYPES, q.type)}
                        value={q.type ?? 'text'}
                        hasSearch={false}
                        placeholder="Pilih tipe…"
                        emptyText="Tidak ada pilihan"
                        emptySearchText="Tidak ada hasil pencarian"
                        presentation="adaptive"
                        width="100%"
                        onChange={(v) => update(i, {
                            type: v ?? 'text',
                            options: (v === 'choice' || v === 'multiple_choice')
                                ? (q.options?.length ? q.options : ['', ''])
                                : q.options ?? [],
                        })}
                    />
                    {(q.type === 'choice' || q.type === 'multiple_choice') ? (
                        <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                            {(q.options ?? []).map((opt, oi) => (
                                <span key={oi} style={{ display: 'flex', gap: 6,
                                                        alignItems: 'center' }}>
                                    <span style={{ flex: 1 }}>
                                        <TextInput
                                            label={`Opsi ${oi + 1}`}
                                            isLabelHidden
                                            hasClear
                                            value={opt}
                                            placeholder={`Opsi ${oi + 1}`}
                                            width="100%"
                                            onChange={(v) => update(i, {
                                                options: q.options.map(
                                                    (o, j) => (j === oi ? v : o)),
                                            })}
                                        />
                                    </span>
                                    <Button label="Hapus opsi" variant="ghost"
                                        isDisabled={(q.options ?? []).length <= 2}
                                        onClick={() => update(i, {
                                            options: q.options.filter(
                                                (_, j) => j !== oi),
                                        })} />
                                </span>
                            ))}
                            <Button label="+ Tambah opsi" variant="secondary"
                                onClick={() => update(i, {
                                    options: [...(q.options ?? []), ''],
                                })} />
                        </div>
                    ) : null}
                    <span className="row-actions">
                        <Button label="Naik" variant="ghost" isDisabled={i === 0}
                            onClick={() => move(i, -1)} />
                        <Button label="Turun" variant="ghost"
                            isDisabled={i === questions.length - 1}
                            onClick={() => move(i, 1)} />
                        <Button label="Hapus pertanyaan" variant="destructive"
                            isDisabled={questions.length <= 1}
                            onClick={() => onChange(
                                questions.filter((_, j) => j !== i))} />
                    </span>
                </div>
            ))}
            <Button label="+ Tambah pertanyaan" variant="secondary"
                isDisabled={questions.length >= 100}
                onClick={() => onChange([...questions,
                    { text: '', type: 'text', options: [] }])} />
            {f.hint ? <small className="hr-hint">{f.hint}</small> : null}
            {error ? <small className="hr-field-error" role="alert">{error}</small> : null}
        </div>
    );
}

// Editor komponen slip gaji: nama, nominal, jenis
// (pendapatan/potongan) per baris; total tampil sebagai pratinjau,
// netto resmi tetap dihitung server.
function ComponentsEditor({ field: f, value, error, onChange }) {
    const components = Array.isArray(value) ? value : [];
    const update = (i, patch) => onChange(
        components.map((c, j) => (j === i ? { ...c, ...patch } : c)));
    const earning = components.filter((c) => c.type !== 'deduction')
        .reduce((s, c) => s + (Number(c.amount) || 0), 0);
    const deduction = components.filter((c) => c.type === 'deduction')
        .reduce((s, c) => s + (Number(c.amount) || 0), 0);
    return (
        <div className="field">
            <span>{f.label}</span>
            {components.length === 0 ? (
                <small className="hr-hint">
                    Belum ada komponen. Tambahkan rincian pendapatan/potongan
                    bila perlu; bruto dan potongan di bawah tetap yang
                    dipakai server.
                </small>
            ) : null}
            {components.map((c, i) => (
                <div key={i} style={{ border: '1px solid #e5e5e5', borderRadius: 12,
                                       padding: 12, marginBottom: 10,
                                       display: 'flex', flexDirection: 'column', gap: 8 }}>
                    <TextInput
                        label="Nama komponen"
                        hasClear
                        value={c.name ?? ''}
                        placeholder="mis. Tunjangan transport"
                        width="100%"
                        onChange={(v) => update(i, { name: v })}
                    />
                    <ResponsiveSegmented
                        label="Jenis komponen"
                        options={[
                            { value: 'earning', label: 'Pendapatan' },
                            { value: 'deduction', label: 'Potongan' },
                        ]}
                        value={c.type === 'deduction' ? 'deduction' : 'earning'}
                        onChange={(v) => update(i, { type: v })}
                    />
                    <NumberInput
                        label="Nominal (Rp)"
                        value={c.amount === '' || c.amount === null
                            || c.amount === undefined ? null : Number(c.amount)}
                        hasClear
                        min={0}
                        step={1000}
                        width="100%"
                        onChange={(v) => update(i, { amount: v ?? '' })}
                    />
                    <span className="row-actions">
                        <Button label="Hapus komponen" variant="destructive"
                            onClick={() => onChange(
                                components.filter((_, j) => j !== i))} />
                    </span>
                </div>
            ))}
            <Button label="+ Tambah komponen" variant="secondary"
                onClick={() => onChange([...components,
                    { name: '', amount: '', type: 'earning' }])} />
            {components.length ? (
                <small className="hr-hint">
                    Pratinjau komponen: pendapatan {rupiah(earning)},
                    potongan {rupiah(deduction)},
                    selisih {rupiah(earning - deduction)}.
                    Netto resmi dihitung server dari bruto − potongan.
                </small>
            ) : null}
            {f.hint ? <small className="hr-hint">{f.hint}</small> : null}
            {error ? <small className="hr-field-error" role="alert">{error}</small> : null}
        </div>
    );
}

function ResourceForm({ fields, initial, mode, busy, serverError, heading, submitLabel, onCancel, onSubmit }) {
    const [values, setValues] = useState(() => Object.fromEntries(
        fields.map((f) => [f.name, fieldInitial(f, initial)]),
    ));
    const [errors, setErrors] = useState({});
    const [preparing, setPreparing] = useState(false);

    // onChange menerima nilai langsung atau updater (progres unggah).
    const set = useCallback((name, value) => {
        setValues((v) => ({
            ...v,
            [name]: typeof value === 'function' ? value(v[name]) : value,
        }));
    }, []);

    const submit = async (e) => {
        e.preventDefault();
        if (busy || preparing) return;
        setPreparing(true);
        try {
            const { payload, errors: errs } = await buildPayload(fields, values, initial);
            setErrors(errs);
            if (Object.keys(errs).length === 0) onSubmit(payload);
        } finally {
            setPreparing(false);
        }
    };

    return (
        <form className="hr-sheet" onSubmit={submit} noValidate>
            <h2>{heading ?? submitLabel}</h2>
            {fields
                .filter((f) => !f.showWhen || f.showWhen(values))
                .map((f) => (
                    <FieldInput key={f.name} field={f} value={values[f.name]}
                        error={errors[f.name]} initial={initial}
                        onChange={(v) => set(f.name, v)} />
                ))}
            {serverError ? (
                <div className="error" role="alert">
                    {serverError} Form tetap terbuka; perbaiki lalu kirim lagi.
                </div>
            ) : null}
            <div className="row-actions hr-sheet-actions">
                <Button label="Batal" variant="ghost" isDisabled={busy || preparing}
                    onClick={onCancel} />
                <Button label={busy || preparing ? 'Mengirim...' : submitLabel}
                    variant="primary" type="submit" isLoading={busy || preparing} />
            </div>
        </form>
    );
}
