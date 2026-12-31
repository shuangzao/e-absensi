import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Badge } from '@astryxdesign/core/Badge';
import { Button } from '@astryxdesign/core/Button';
import { Card } from '@astryxdesign/core/Card';
import { Dialog } from '@astryxdesign/core/Dialog';
import { Drawer } from '@astryxdesign/core/Drawer';
import { EmptyState } from '@astryxdesign/core/EmptyState';
import { Pagination } from '@astryxdesign/core/Pagination';
import { Selector } from '@astryxdesign/core/Selector';
import { Skeleton } from '@astryxdesign/core/Skeleton';
import { Slider } from '@astryxdesign/core/Slider';
import { TextInput } from '@astryxdesign/core/TextInput';
import AdminLayout, { canRole, rupiah, useCurrentUser } from '../../layouts/AdminLayout.jsx';

// Mesin halaman HR admin. Kontrak API (handler backend v020.rs /
// v020_hr.rs, rute generik /api/hr/{resource}):
//   GET  /api/hr/{resource}?search=&status=&page=&per_page=
//        -> { data: [...], items: [...], meta: { total, page,
//             per_page, total_pages } }
//   POST /api/hr/{resource}                 buat (handler kanonik)
//   POST /api/hr/{resource}/{id}            ubah
//   POST /api/hr/{resource}/{id}/approve|reject  { note? }
//   POST /api/hr/{resource}/{id}/delete
//   POST /api/hr/{resource}/{id}/{action}   aksi khusus halaman
// Auth: cookie sesi admin panel (credentials: 'same-origin').
// Mutasi cookie mengirim token CSRF bila backend menyediakannya
// (meta[name=csrf-token] atau cookie XSRF-TOKEN) sebagai header
// X-CSRF-TOKEN + X-XSRF-TOKEN. Error server (message/errors) selalu
// ditampilkan apa adanya; sheet/dialog TIDAK tutup sebelum server
// menjawab dan tetap terbuka saat gagal agar bisa diperbaiki/retry.
// Tidak ada data mock: 404/501 -> empty state jujur.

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
// berkas privat, penanda internal, dan judul yang sudah jadi kolom/
// judul sheet. Selain daftar ini, semua *_id (nama pasangannya yang
// ditampilkan), *_json, dan *_path juga disembunyikan di
// isHiddenDetailKey — admin tidak pernah melihat ID mentah selain
// ID utama data.
const DETAIL_HIDE = new Set([
    'file_path', 'attachment_path', 'evidence_path', 'components_json',
    'questions_json', 'metadata', 'metadata_json', 'can_approve',
    'decision', 'decision_label', 'approved_by_label', 'paid_by_label',
    'title', 'components', 'questions', 'body',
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
    overtime: 'Lembur',
};

const DETAIL_LABELS = {
    created_at: 'Dibuat', updated_at: 'Diubah', deleted_at: 'Dihapus',
    actor_name: 'Pelaku', actor_position: 'Jabatan pelaku',
    user_name: 'Karyawan', employee_name: 'Karyawan',
    assignee_name: 'Penanggung jawab', division_name: 'Divisi',
    division: 'Divisi', supervisor_name: 'Atasan langsung',
    borrower_name: 'Dipinjam oleh', creator_name: 'Penulis',
    author_name: 'Penulis', created_by_name: 'Dibuat oleh',
    approved_by_name: 'Disetujui oleh', rejected_by_name: 'Ditolak oleh',
    paid_by_name: 'Dibayar oleh', entity_type: 'Jenis data',
    action: 'Aksi', status: 'Status', old_status: 'Status lama',
    new_status: 'Status baru', note: 'Catatan', notes: 'Catatan',
    description: 'Deskripsi', reason: 'Alasan', name: 'Nama',
    title: 'Judul', code: 'Kode', category: 'Kategori',
    condition: 'Kondisi', priority: 'Prioritas', period: 'Periode',
    amount: 'Nominal', gross_amount: 'Bruto',
    deduction_amount: 'Potongan', net_amount: 'Netto',
    pay_date: 'Tanggal bayar', published_at: 'Diterbitkan',
    issued_at: 'Diterbitkan', expires_at: 'Berakhir',
    starts_at: 'Mulai', ends_at: 'Berakhir',
    start_date: 'Tanggal mulai', end_date: 'Tanggal selesai',
    deadline: 'Tenggat', due_at: 'Tenggat',
    progress_percent: 'Progres', audience: 'Audiens',
    pinned: 'Disematkan', anonymous: 'Anonim',
    member_count: 'Jumlah anggota', response_count: 'Jumlah respons',
    filename: 'Nama berkas', attachment_name: 'Nama bukti',
    position: 'Jabatan', role: 'Peran', old_role: 'Peran lama',
    new_role: 'Peran baru', email: 'Email', phone: 'Telepon',
    address: 'Alamat', base_salary: 'Gaji pokok',
    office_name: 'Kantor', shift_name: 'Shift',
    location_note: 'Catatan lokasi', expense_date: 'Tanggal biaya',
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
              expired: 'Kedaluwarsa' })[value]
        ?? value ?? '-';
}

function isHiddenDetailKey(key) {
    return DETAIL_HIDE.has(key)
        || key.endsWith('_id') || key.endsWith('_json')
        || key.endsWith('_path')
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
// (null/false/internal dilewati) — tidak pernah JSON mentah.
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
    if (key === 'priority') {
        return { low: 'Rendah', normal: 'Normal', high: 'Tinggi', urgent: 'Mendesak' }[text]
            ?? humanizeKey(text);
    }
    if (key === 'condition') return humanizeKey(text);
    if (key === 'audience') {
        return { all: 'Semua karyawan', division: 'Divisi tertentu' }[text]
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
// *_json, metadata, can_approve, decision mentah, *_path) dan nilai
// null/kosong/false dilewati; label Bahasa Indonesia. Dipakai
// DetailView dan rincian perubahan audit.
export function detailEntries(obj, statuses) {
    if (!obj || typeof obj !== 'object' || Array.isArray(obj)) return [];
    return Object.entries(obj)
        .filter(([k, v]) => !isHiddenDetailKey(k) && !isEmptyDetailValue(v))
        .map(([k, v]) => ({
            key: k,
            label: DETAIL_LABELS[k]
                ?? humanizeKey(k.endsWith('_name') ? k.slice(0, -5) : k),
            value: detailValue(k, v, statuses),
        }));
}

function cellValue(row, col) {
    const keys = Array.isArray(col.key) ? col.key : [col.key];
    for (const k of keys) {
        if (row?.[k] !== undefined && row?.[k] !== null && row?.[k] !== '') return row[k];
    }
    return null;
}

function formatCell(row, col, statuses) {
    const v = cellValue(row, col);
    if (col.render) return col.render(row, v);
    if (v === null) return '-';
    if (col.type === 'money') return rupiah(v);
    if (col.type === 'bool') return v === true || v === 1 || v === '1' ? 'Ya' : 'Tidak';
    if (col.type === 'date') return String(v).slice(0, 10);
    if (col.type === 'datetime') return String(v).slice(0, 16).replace('T', ' ');
    if (col.type === 'status') {
        return <Badge variant={STATUS_VARIANT[v] ?? 'neutral'} label={statusLabel(statuses, v)} />;
    }
    if (col.type === 'percent') return `${v}%`;
    if (col.type === 'period') return monthYearLabel(v);
    const key = Array.isArray(col.key) ? col.key[0] : col.key;
    if (key === 'entity_type') return entityTypeLabel(v);
    if (key === 'action') return actionLabel(v);
    if (key === 'role' || key === 'old_role' || key === 'new_role') {
        return ROLE_LABELS[v] ?? humanizeKey(v);
    }
    if (typeof v === 'object') {
        const parts = detailEntries(v, statuses)
            .map((e) => (typeof e.value === 'string' ? `${e.label}: ${e.value}` : ''))
            .filter(Boolean);
        return parts.length ? parts.join('; ') : '-';
    }
    return String(v);
}

function csrfTokens() {
    // Backend memeriksa double-submit: header X-XSRF-TOKEN harus
    // persis nilai cookie XSRF-TOKEN, jadi kirim nilai cookie mentah
    // apa adanya (jangan di-decode). Meta csrf-token, bila ada,
    // dikirim terpisah sebagai X-CSRF-TOKEN.
    const meta = document.querySelector('meta[name="csrf-token"]')?.getAttribute('content');
    const match = document.cookie.match(/(?:^|;\s*)XSRF-TOKEN=([^;]+)/);
    return { meta: meta || null, cookie: match ? match[1] : null };
}

export function serverMessage(body, status) {
    if (body?.errors && typeof body.errors === 'object') {
        const parts = Object.values(body.errors).flat().filter(Boolean);
        if (parts.length) return parts.join(' ');
    }
    if (body?.message) return body.message;
    if (status === 419) return 'Token CSRF kedaluwarsa. Muat ulang halaman lalu coba lagi.';
    if (status === 401) return 'Sesi admin berakhir. Masuk ulang.';
    if (status === 403) return 'Peran akun ini tidak berhak melakukan aksi tersebut.';
    if (status === 429) return 'Terlalu banyak percobaan. Tunggu sebentar lalu coba lagi.';
    return `Server menjawab ${status}.`;
}

async function api(path, options = {}) {
    const method = options.method ?? 'GET';
    const headers = { Accept: 'application/json', 'X-Requested-With': 'XMLHttpRequest' };
    if (method !== 'GET') {
        headers['Content-Type'] = 'application/json';
        const { meta, cookie } = csrfTokens();
        if (cookie) headers['X-XSRF-TOKEN'] = cookie;
        if (meta) headers['X-CSRF-TOKEN'] = meta;
        else if (cookie) headers['X-CSRF-TOKEN'] = cookie;
    }
    const res = await fetch(path, {
        credentials: 'same-origin',
        ...options,
        method,
        headers: { ...headers, ...(options.headers ?? {}) },
    });
    let body = null;
    try { body = await res.json(); } catch { /* bukan JSON */ }
    return { res, body };
}

// --- Picker karyawan/divisi (data nyata, di-cache per sesi halaman) ---
const pickerCache = {};
async function loadPicker(kind) {
    if (pickerCache[kind]) return pickerCache[kind];
    let options = [];
    try {
        if (kind === 'employee') {
            // Kontak chat = karyawan approved (id/nama/jabatan/divisi),
            // diterima cookie admin oleh require_auth backend.
            const { res, body } = await api('/api/chat/contacts');
            if (res.ok) {
                options = (body?.contacts ?? []).map((c) => ({
                    value: String(c.id),
                    label: c.name,
                    description: [c.position, c.division].filter(Boolean).join(' · ')
                        || undefined,
                }));
            }
        } else if (kind === 'division') {
            const { res, body } = await api('/api/hr/divisions?per_page=200&page=1');
            if (res.ok) {
                options = (body?.data ?? body?.items ?? []).map((d) => ({
                    value: String(d.id),
                    label: d.name,
                    description: [
                        d.code ? `Kode ${d.code}` : null,
                        d.supervisor_name ? `Kepala: ${d.supervisor_name}` : null,
                    ].filter(Boolean).join(' · ') || undefined,
                }));
            }
        }
    } catch { /* picker kosong -> pesan jujur di form */ }
    pickerCache[kind] = options;
    return options;
}

function usePicker(kind) {
    const [options, setOptions] = useState(() => pickerCache[kind] ?? null);
    useEffect(() => {
        if (!kind) return undefined;
        let alive = true;
        loadPicker(kind).then((opts) => { if (alive) setOptions(opts); });
        return () => { alive = false; };
    }, [kind]);
    return options;
}

// Pertanyaan survei: row.questions array objek {text,type,options?}
// atau questions_json string. Form mengedit satu teks per baris;
// objek asli dipertahankan bila teksnya tidak berubah.
export function questionsToText(row) {
    let qs = row?.questions;
    if (!Array.isArray(qs) && typeof row?.questions_json === 'string') {
        try { qs = JSON.parse(row.questions_json); } catch { qs = null; }
    }
    if (!Array.isArray(qs)) return typeof qs === 'string' ? qs : '';
    return qs
        .map((q) => (typeof q === 'string' ? q : q?.text ?? q?.question ?? ''))
        .filter(Boolean)
        .join('\n');
}

export function textToQuestions(text, originalRow) {
    let originals = originalRow?.questions;
    if (!Array.isArray(originals) && typeof originalRow?.questions_json === 'string') {
        try { originals = JSON.parse(originalRow.questions_json); } catch { originals = []; }
    }
    const byText = new Map(
        (Array.isArray(originals) ? originals : [])
            .filter((q) => q && typeof q === 'object')
            .map((q) => [q.text ?? q.question, q]),
    );
    return String(text ?? '')
        .split('\n')
        .map((s) => s.trim())
        .filter(Boolean)
        .map((line) => byText.get(line) ?? { text: line, type: 'text' });
}

function fieldInitial(field, row) {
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
    if (field.type === 'questions') return questionsToText(row) || (value ?? '');
    if (field.type === 'checkbox') return value === true || value === 1 || value === '1';
    if (field.type === 'slider') {
        const n = Number(value ?? field.min ?? 0);
        return Math.min(field.max ?? 100,
            Math.max(field.min ?? 0, Number.isNaN(n) ? (field.min ?? 0) : n));
    }
    if (field.type === 'datetime-local' && value) return String(value).slice(0, 16).replace(' ', 'T');
    if (field.type === 'date' && value) return String(value).slice(0, 10);
    return value ?? '';
}

export default function HrResourcePage(config) {
    const {
        resource, title, sub, columns, fields = [], statuses = [],
        canCreate = true, canEdit = true, canDelete = true,
        createRoles, editRoles, deleteRoles, approvalRoles,
        approval = false, bulkApproval = false, extraActions = [],
        readOnly = false, detailExtra = null, summary = null,
        filterParam = 'status', filterLabel = 'Status',
        transformPayload = null, enrichRows = null, createLabel = null,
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
    }, [resource, page, perPage, search, status, filterParam, enrichRows]);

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
                { note, ...actionValues, ...(action.payload ? action.payload(row, actionValues) : {}) },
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

    const decidable = (row) => allowApproval && row.status === 'pending'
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
                            <button key={s} type="button" className="hr-chip"
                                onClick={() => { setStatus(status === s ? '' : s); setPage(1); }}>
                                <Badge variant={STATUS_VARIANT[s] ?? 'neutral'}
                                    label={`${statusLabel(statuses, s)}: ${n}`} />
                            </button>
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
                        description={search || status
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
                                        <th><input type="checkbox" checked={allChecked}
                                            onChange={toggleAll}
                                            aria-label="Pilih semua yang menunggu di halaman ini" /></th>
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
                                                <input type="checkbox"
                                                    checked={selected.has(row.id)}
                                                    onChange={() => toggleOne(row.id)}
                                                    aria-label={`Pilih data ${row.id}`} />
                                            ) : null}</td>
                                        ) : null}
                                        {columns.map((c) => (
                                            <td key={c.label}>{formatCell(row, c, statuses)}</td>
                                        ))}
                                        <td>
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
                                                        isLoading={busy}
                                                        onClick={async () => {
                                                            if (a.confirm || a.actionFields) {
                                                                setConfirmError('');
                                                                setConfirm({ kind: 'extra', row, action: a });
                                                                return;
                                                            }
                                                            const r = await act(
                                                                `/api/hr/${resource}/${row.id}/${a.action}`,
                                                                a.payload ? a.payload(row, {}) : {},
                                                                a.success ?? 'Berhasil.',
                                                            );
                                                            if (!r.ok) toast(r.message, 'bad');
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
                width="min(480px, 92vw)"
            >
                {confirm ? (
                    <ConfirmForm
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

function ConfirmForm({ confirm, title, note, setNote, busy, error, onCancel, onConfirm }) {
    const actionFields = confirm.action?.actionFields ?? [];
    const [values, setValues] = useState({});
    const [errors, setErrors] = useState({});

    const submit = (e) => {
        e.preventDefault();
        const errs = {};
        const payload = {};
        actionFields.forEach((f) => {
            let v = values[f.name] ?? '';
            if (f.type === 'employee' || f.type === 'division'
                || f.type === 'number' || f.type === 'slider') {
                v = v === '' || v === null || v === undefined ? null : Number(v);
            }
            if (f.type === 'select' && v === null) v = '';
            if (f.required && (v === '' || v === null)) errs[f.name] = `${f.label} wajib dipilih/diisi.`;
            if (v !== '' && v !== null && v !== undefined) payload[f.name] = v;
        });
        setErrors(errs);
        if (Object.keys(errs).length === 0) onConfirm(payload);
    };

    const destructive = confirm.kind.includes('reject') || confirm.kind === 'delete';
    return (
        <form className="hr-confirm" onSubmit={submit}>
            <h2>{confirmTitle(confirm, title)}</h2>
            <p>{confirmBody(confirm)}</p>
            {actionFields.map((f) => (
                <FieldInput key={f.name} field={f} value={values[f.name] ?? ''}
                    error={errors[f.name]}
                    onChange={(v) => setValues((prev) => ({ ...prev, [f.name]: v }))} />
            ))}
            {confirm.kind !== 'delete' && !confirm.action?.hideNote ? (
                <label className="field">
                    <span>Catatan (opsional, tercatat di audit)</span>
                    <textarea value={note} onChange={(e) => setNote(e.target.value)} rows={3}
                        placeholder="Alasan / catatan keputusan..." />
                </label>
            ) : null}
            {error ? <div className="error" role="alert">{error}</div> : null}
            <div className="row-actions hr-confirm-actions">
                <Button label="Batal" variant="ghost" isDisabled={busy} onClick={onCancel} />
                <Button
                    label={busy ? 'Memproses...' : destructive ? 'Ya, lanjutkan' : 'Ya, setujui'}
                    variant={destructive ? 'destructive' : 'primary'}
                    type="submit"
                    isLoading={busy}
                />
            </div>
        </form>
    );
}

function DetailView({ row, columns, statuses, extra, onClose }) {
    const known = new Set(columns.flatMap((c) => (Array.isArray(c.key) ? c.key : [c.key])));
    const decision = row?.decision_label ?? row?.approved_by_label ?? null;
    // Kolom yang sama dengan tabel, kecuali kunci internal/ID mentah
    // dan label keputusan yang sudah jadi banner di atas; nilai
    // kosong/null/false tidak ditampilkan di detail.
    const columnEntries = columns.flatMap((c) => {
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
    // *_name lain; *_id/metadata/*_json disaring detailEntries.
    const rest = detailEntries(restObj, statuses)
        .filter((e) => !(e.key.endsWith('_name')
            && columnValues.has(String(row?.[e.key]))));
    return (
        <div className="hr-sheet">
            <h2>Detail</h2>
            {decision ? <div className="hr-decision" role="status">{decision}</div> : null}
            {row?.paid_by_label && row.paid_by_label !== decision ? (
                <div className="hr-decision" role="status">{row.paid_by_label}</div>
            ) : null}
            <dl className="hr-detail">
                <div><dt>ID</dt><dd>{row?.id ?? '-'}</dd></div>
                {columnEntries.map((e) => (
                    <div key={e.key}><dt>{e.label}</dt><dd>{e.value}</dd></div>
                ))}
                {rest.map((e) => (
                    <div key={e.key}><dt>{e.label}</dt><dd>{e.value}</dd></div>
                ))}
            </dl>
            {extra ? extra(row) : null}
            <div className="row-actions">
                <Button label="Tutup" variant="secondary" onClick={onClose} />
            </div>
        </div>
    );
}

// Opsi field ([nilai,label] atau objek) -> opsi Selector Astryx.
// Nilai lama di luar daftar (mis. kategori aset bebas sebelum ada
// daftar kategori) tetap ditambahkan sebagai opsi agar tidak hilang
// saat edit; untuk picker ID labelnya generik, bukan ID mentah.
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
// tahun -2..+2 dari tahun nilai awal/tahun berjalan), bukan ketik
// manual. Belum lengkap = nilai kosong agar validasi wajib jalan.
function PeriodInput({ field: f, value, error, onChange }) {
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
            <span>{f.label}{f.required ? ' *' : ''}</span>
            <div className="hr-period-grid">
                <Selector
                    label="Bulan"
                    options={MONTHS.map((name, i) => ({
                        value: String(i + 1).padStart(2, '0'), label: name,
                    }))}
                    value={month || null}
                    hasClear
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
            {f.hint ? <small className="hr-hint">{f.hint}</small> : null}
            {error ? <small className="hr-field-error" role="alert">{error}</small> : null}
        </div>
    );
}

function FieldInput({ field: f, value, error, onChange }) {
    const pickerKind = f.type === 'employee' || f.type === 'division' ? f.type : null;
    const pickerOptions = usePicker(pickerKind);
    const id = `hr-${f.name}`;
    if (f.type === 'period') {
        return <PeriodInput field={f} value={value} error={error} onChange={onChange} />;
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
                    status={error ? { type: 'error', message: error } : undefined}
                    onChange={(v) => onChange(v)}
                />
                {f.hint ? <small className="hr-hint">{f.hint}</small> : null}
            </div>
        );
    }
    if (f.type === 'select' || pickerKind) {
        const options = toSelectorOptions(
            pickerKind ? (pickerOptions ?? []) : (f.options ?? []),
            value,
            pickerKind ? 'Pilihan saat ini' : null,
        );
        const pickerNoun = f.type === 'employee' ? 'karyawan' : 'divisi';
        return (
            <div className="field">
                <Selector
                    label={f.label}
                    isRequired={!!f.required}
                    options={options}
                    value={value === '' || value === null || value === undefined
                        ? null : String(value)}
                    hasClear
                    hasSearch={pickerKind ? true : options.length > 8}
                    searchPlaceholder={pickerKind
                        ? `Cari ${pickerNoun}…` : 'Cari…'}
                    placeholder={pickerKind
                        ? `Pilih ${pickerNoun}…`
                        : `Pilih ${f.label.toLowerCase()}…`}
                    emptyText={pickerKind
                        ? `Belum ada ${pickerNoun} yang bisa dipilih`
                        : 'Tidak ada pilihan'}
                    emptySearchText="Tidak ada hasil pencarian"
                    presentation="adaptive"
                    isLoading={pickerKind ? pickerOptions === null : false}
                    status={error ? { type: 'error', message: error } : undefined}
                    width="100%"
                    onChange={(v) => onChange(v)}
                />
                {f.hint ? <small className="hr-hint">{f.hint}</small> : null}
                {pickerKind && pickerOptions !== null && pickerOptions.length === 0 ? (
                    <small className="hr-field-error">
                        Daftar {pickerNoun} tidak bisa dimuat dari server;
                        periksa sesi/koneksi lalu buka ulang form ini.
                    </small>
                ) : null}
            </div>
        );
    }
    let control;
    if (f.type === 'textarea' || f.type === 'questions') {
        control = (
            <textarea id={id} rows={f.rows ?? 4} value={value ?? ''}
                placeholder={f.placeholder ?? (f.type === 'questions' ? 'Satu pertanyaan per baris' : '')}
                onChange={(e) => onChange(e.target.value)} />
        );
    } else if (f.type === 'checkbox') {
        control = (
            <input id={id} type="checkbox" checked={!!value}
                onChange={(e) => onChange(e.target.checked)} />
        );
    } else if (f.type === 'file') {
        control = (
            <input id={id} type="file" accept={f.accept}
                onChange={(e) => onChange(e.target.files?.[0] ?? null)} />
        );
    } else {
        control = (
            <input
                id={id}
                type={f.type === 'money' || f.type === 'number' ? 'number' : (f.type ?? 'text')}
                min={f.min} max={f.max} step={f.step}
                value={value ?? ''}
                placeholder={f.placeholder ?? ''}
                disabled={f.disabled}
                onChange={(e) => onChange(e.target.value)}
            />
        );
    }
    return (
        <div className="field">
            <label htmlFor={id}>{f.label}{f.required ? ' *' : ''}</label>
            {control}
            {f.hint ? <small className="hr-hint">{f.hint}</small> : null}
            {error ? <small className="hr-field-error" role="alert">{error}</small> : null}
        </div>
    );
}

function readFileAsBase64(file) {
    return new Promise((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(String(reader.result).split(',')[1] ?? '');
        reader.onerror = reject;
        reader.readAsDataURL(file);
    });
}

function ResourceForm({ fields, initial, mode, busy, serverError, submitLabel, onCancel, onSubmit }) {
    const [values, setValues] = useState(() => Object.fromEntries(
        fields.map((f) => [f.name, fieldInitial(f, initial)]),
    ));
    const [errors, setErrors] = useState({});
    const [preparing, setPreparing] = useState(false);

    const set = (name, value) => setValues((v) => ({ ...v, [name]: value }));

    const submit = async (e) => {
        e.preventDefault();
        if (busy || preparing) return;
        const errs = {};
        const payload = {};
        for (const f of fields) {
            let v = values[f.name];
            if (f.type === 'file') {
                if (v) {
                    setPreparing(true);
                    try {
                        payload.attachment_base64 = await readFileAsBase64(v);
                        payload.attachment_mime = v.type || 'application/octet-stream';
                        payload.attachment_name = v.name;
                    } catch {
                        errs[f.name] = 'Berkas tidak bisa dibaca. Pilih berkas lain.';
                    } finally {
                        setPreparing(false);
                    }
                }
                continue;
            }
            if (f.type === 'number' || f.type === 'money' || f.type === 'slider'
                || f.type === 'employee' || f.type === 'division') {
                v = v === '' || v === null || v === undefined ? null : Number(v);
                if (v !== null && Number.isNaN(v)) errs[f.name] = `${f.label} harus angka.`;
            }
            // Selector yang dikosongkan bernilai null; picker relasi
            // dikirim null eksplisit, select biasa tetap '' seperti
            // form lama agar kontrak backend tidak berubah.
            if (f.type === 'select' && v === null) v = '';
            if (f.type === 'questions') v = textToQuestions(v, initial);
            if (typeof v === 'string') v = v.trim();

            const required = f.required
                && !(f.requiredUnless && values[f.requiredUnless]);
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
            if (f.type === 'questions' && Array.isArray(v) && v.length > 50) {
                errs[f.name] = 'Maksimal 50 pertanyaan.';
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
        setErrors(errs);
        if (Object.keys(errs).length === 0) onSubmit(payload);
    };

    return (
        <form className="hr-sheet" onSubmit={submit} noValidate>
            <h2>{submitLabel}</h2>
            {fields.map((f) => (
                <FieldInput key={f.name} field={f} value={values[f.name]}
                    error={errors[f.name]}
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
