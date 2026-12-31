import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
    Badge,
    Button,
    Card,
    Dialog,
    Drawer,
    EmptyState,
    Pagination,
    Skeleton,
    TextInput,
} from '@astryxdesign/core';
import AdminLayout, { rupiah } from '../../layouts/AdminLayout.jsx';

// Mesin halaman HR admin. Kontrak API (backend worker):
//   GET  /api/hr/{resource}?search=&status=&page=&per_page=
//        -> { data: [...], meta: { total, page, per_page, total_pages,
//             status_counts? } }   (array polos / {items} juga diterima)
//   POST /api/hr/{resource}                 buat
//   POST /api/hr/{resource}/{id}            ubah (pola POST existing)
//   POST /api/hr/{resource}/{id}/approve    { note? }
//   POST /api/hr/{resource}/{id}/reject     { note? }
//   POST /api/hr/{resource}/{id}/delete
//   POST /api/hr/{resource}/{id}/{action}   aksi khusus halaman
// Auth: cookie sesi admin yang sama dengan panel Inertia
// (credentials: 'same-origin'). API belum ada (404/501) -> empty state
// jujur, TIDAK ada data mock.

const STATUS_VARIANT = {
    pending: 'warning', draft: 'neutral', active: 'success',
    approved: 'success', disetujui: 'success', published: 'success',
    verified: 'success', available: 'success', paid: 'success',
    issued: 'info', borrowed: 'warning', maintenance: 'warning',
    in_progress: 'info', todo: 'neutral', done: 'success',
    rejected: 'error', ditolak: 'error', closed: 'neutral',
    overdue: 'error', expired: 'error',
};

export function statusLabel(statuses, value) {
    return statuses?.find(([v]) => v === value)?.[1] ?? value ?? '-';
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
    if (col.type === 'bool') return v ? 'Ya' : 'Tidak';
    if (col.type === 'date') return String(v).slice(0, 10);
    if (col.type === 'datetime') return String(v).slice(0, 16).replace('T', ' ');
    if (col.type === 'status') {
        return <Badge variant={STATUS_VARIANT[v] ?? 'neutral'} label={statusLabel(statuses, v)} />;
    }
    if (col.type === 'percent') return `${v}%`;
    return String(v);
}

async function api(path, options = {}) {
    const res = await fetch(path, {
        credentials: 'same-origin',
        headers: { Accept: 'application/json', 'Content-Type': 'application/json' },
        ...options,
    });
    let body = null;
    try { body = await res.json(); } catch { /* bukan JSON */ }
    return { res, body };
}

export default function HrResourcePage(config) {
    const {
        resource, title, sub, columns, fields = [], statuses = [],
        canCreate = true, canEdit = true, canDelete = true,
        approval = false, bulkApproval = false, extraActions = [],
        readOnly = false, detailExtra = null, summary = null,
        filterParam = 'status', filterLabel = 'Status',
    } = config;

    const [rows, setRows] = useState([]);
    const [meta, setMeta] = useState({ total: 0, page: 1, per_page: 20, total_pages: 1 });
    const [state, setState] = useState('loading'); // loading|ready|missing|forbidden|error
    const [errorMsg, setErrorMsg] = useState('');
    const [search, setSearch] = useState('');
    const [status, setStatus] = useState('');
    const [page, setPage] = useState(1);
    const [perPage, setPerPage] = useState(20);
    const [selected, setSelected] = useState(() => new Set());
    const [toasts, setToasts] = useState([]);
    const [sheet, setSheet] = useState(null); // {mode:'create'|'edit'|'detail', row?}
    const [confirm, setConfirm] = useState(null); // {kind, row?, action?}
    const [note, setNote] = useState('');
    const [busy, setBusy] = useState(false);
    const seq = useRef(0);

    const toast = useCallback((text, kind = 'ok') => {
        const id = Date.now() + Math.random();
        setToasts((t) => [...t, { id, text, kind }]);
        setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), 4200);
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
                setErrorMsg(body?.message ?? `Server menjawab ${res.status}.`);
                return;
            }
            const data = Array.isArray(body) ? body : (body?.data ?? body?.items ?? []);
            const m = body?.meta ?? {};
            setRows(Array.isArray(data) ? data : []);
            setMeta({
                total: m.total ?? data.length,
                page: m.page ?? page,
                per_page: m.per_page ?? perPage,
                total_pages: m.total_pages ?? Math.max(1, Math.ceil((m.total ?? data.length) / perPage)),
                status_counts: m.status_counts ?? null,
            });
            setSelected(new Set());
            setState('ready');
        } catch {
            if (mine !== seq.current) return;
            setState('error');
            setErrorMsg('Tidak bisa menghubungi server. Periksa koneksi lalu coba lagi.');
        }
    }, [resource, page, perPage, search, status, filterParam]);

    useEffect(() => {
        const t = setTimeout(load, search ? 350 : 0);
        return () => clearTimeout(t);
    }, [load, search]);

    const act = async (path, payload, successText) => {
        setBusy(true);
        try {
            const { res, body } = await api(path, {
                method: 'POST',
                body: JSON.stringify(payload ?? {}),
            });
            if (res.status === 404 || res.status === 501) {
                toast('API HR belum tersedia di server; perubahan tidak tersimpan.', 'bad');
                return false;
            }
            if (!res.ok) {
                toast(body?.message ?? `Gagal (${res.status}).`, 'bad');
                return false;
            }
            toast(successText);
            await load();
            return true;
        } catch {
            toast('Tidak bisa menghubungi server.', 'bad');
            return false;
        } finally {
            setBusy(false);
        }
    };

    const runConfirm = async () => {
        if (!confirm) return;
        const { kind, row, action } = confirm;
        let ok = false;
        if (kind === 'bulk-approve' || kind === 'bulk-reject') {
            const verb = kind === 'bulk-approve' ? 'approve' : 'reject';
            let done = 0;
            for (const id of selected) {
                // eslint-disable-next-line no-await-in-loop
                if (await act(`/api/hr/${resource}/${id}/${verb}`, { note }, '')) done += 1;
            }
            toast(`${done} dari ${selected.size} data diproses.`, done ? 'ok' : 'bad');
            ok = true;
        } else if (kind === 'delete') {
            ok = await act(`/api/hr/${resource}/${row.id}/delete`, {}, 'Data dihapus.');
        } else if (kind === 'approve' || kind === 'reject') {
            ok = await act(
                `/api/hr/${resource}/${row.id}/${kind}`,
                { note },
                kind === 'approve' ? 'Disetujui.' : 'Ditolak.',
            );
        } else if (kind === 'extra') {
            ok = await act(
                `/api/hr/${resource}/${row.id}/${action.action}`,
                { note, ...(action.payload ? action.payload(row) : {}) },
                action.success ?? 'Berhasil.',
            );
        }
        if (ok) { setConfirm(null); setNote(''); }
    };

    const pageCounts = useMemo(() => {
        if (meta.status_counts) return Object.entries(meta.status_counts);
        const counts = {};
        rows.forEach((r) => { if (r.status) counts[r.status] = (counts[r.status] ?? 0) + 1; });
        return Object.entries(counts);
    }, [rows, meta.status_counts]);

    const allChecked = rows.length > 0 && rows.every((r) => selected.has(r.id));
    const toggleAll = () => setSelected(allChecked ? new Set() : new Set(rows.map((r) => r.id)));
    const toggleOne = (id) => setSelected((s) => {
        const next = new Set(s);
        if (next.has(id)) next.delete(id); else next.add(id);
        return next;
    });

    return (
        <AdminLayout
            title={title}
            sub={sub}
            actions={canCreate && !readOnly ? (
                <Button label={`+ ${title.replace(/s$/, '')} baru`} variant="primary"
                    onClick={() => setSheet({ mode: 'create' })} />
            ) : null}
        >
            <div className="hr-toast-stack" aria-live="polite">
                {toasts.filter((t) => t.text).map((t) => (
                    <div key={t.id} className={`hr-toast ${t.kind}`}>{t.text}</div>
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
                        <label className="hr-filter">
                            <span>{filterLabel}</span>
                            <select value={status} onChange={(e) => { setStatus(e.target.value); setPage(1); }}>
                                <option value="">Semua</option>
                                {statuses.map(([v, label]) => <option key={v} value={v}>{label}</option>)}
                            </select>
                        </label>
                    ) : null}
                    <Button label="Muat ulang" variant="ghost" onClick={load} isLoading={state === 'loading'} />
                    {bulkApproval && selected.size > 0 ? (
                        <span className="row-actions">
                            <Button label={`Setujui ${selected.size} terpilih`} variant="primary"
                                onClick={() => setConfirm({ kind: 'bulk-approve' })} />
                            <Button label="Tolak terpilih" variant="destructive"
                                onClick={() => setConfirm({ kind: 'bulk-reject' })} />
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
                        description={`Endpoint /api/hr/${resource} belum ada di server (404/501), jadi belum ada data yang bisa ditampilkan. Halaman ini siap dipakai begitu backend v0.2.0 mendaftarkan endpoint tersebut — tidak ada data contoh yang ditampilkan.`}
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
                        actions={canCreate && !readOnly ? (
                            <Button label="Buat data pertama" variant="primary"
                                onClick={() => setSheet({ mode: 'create' })} />
                        ) : null}
                    />
                ) : (
                    <div className="hr-table-wrap">
                        <table>
                            <thead>
                                <tr>
                                    {bulkApproval ? (
                                        <th><input type="checkbox" checked={allChecked} onChange={toggleAll}
                                            aria-label="Pilih semua di halaman ini" /></th>
                                    ) : null}
                                    {columns.map((c) => <th key={c.label}>{c.label}</th>)}
                                    <th>Aksi</th>
                                </tr>
                            </thead>
                            <tbody>
                                {rows.map((row) => (
                                    <tr key={row.id}>
                                        {bulkApproval ? (
                                            <td><input type="checkbox" checked={selected.has(row.id)}
                                                onChange={() => toggleOne(row.id)}
                                                aria-label={`Pilih data ${row.id}`} /></td>
                                        ) : null}
                                        {columns.map((c) => (
                                            <td key={c.label}>{formatCell(row, c, statuses)}</td>
                                        ))}
                                        <td>
                                            <div className="row-actions">
                                                <Button label="Detail" variant="ghost"
                                                    onClick={() => setSheet({ mode: 'detail', row })} />
                                                {canEdit && !readOnly ? (
                                                    <Button label="Ubah" variant="secondary"
                                                        onClick={() => setSheet({ mode: 'edit', row })} />
                                                ) : null}
                                                {approval && row.status === 'pending' ? (
                                                    <>
                                                        <Button label="Setujui" variant="primary"
                                                            onClick={() => setConfirm({ kind: 'approve', row })} />
                                                        <Button label="Tolak" variant="destructive"
                                                            onClick={() => setConfirm({ kind: 'reject', row })} />
                                                    </>
                                                ) : null}
                                                {extraActions
                                                    .filter((a) => !a.when || a.when(row))
                                                    .map((a) => (
                                                        <Button key={a.action} label={a.label}
                                                            variant={a.variant ?? 'secondary'}
                                                            onClick={() => (a.confirm
                                                                ? setConfirm({ kind: 'extra', row, action: a })
                                                                : act(`/api/hr/${resource}/${row.id}/${a.action}`,
                                                                    a.payload ? a.payload(row) : {},
                                                                    a.success ?? 'Berhasil.'))} />
                                                    ))}
                                                {canDelete && !readOnly ? (
                                                    <Button label="Hapus" variant="destructive"
                                                        onClick={() => setConfirm({ kind: 'delete', row })} />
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
                onOpenChange={(open) => { if (!open) setSheet(null); }}
                side="end"
                width="min(560px, 100vw)"
                label={sheet?.mode === 'detail' ? `Detail ${title}` : `${sheet?.mode === 'edit' ? 'Ubah' : 'Buat'} ${title}`}
            >
                {sheet?.mode === 'detail' ? (
                    <DetailView row={sheet.row} columns={columns} statuses={statuses}
                        extra={detailExtra} onClose={() => setSheet(null)} />
                ) : sheet ? (
                    <ResourceForm
                        key={`${sheet.mode}-${sheet.row?.id ?? 'new'}`}
                        fields={fields}
                        initial={sheet.row ?? {}}
                        busy={busy}
                        submitLabel={sheet.mode === 'edit' ? 'Simpan perubahan' : 'Buat data'}
                        onCancel={() => setSheet(null)}
                        onSubmit={async (payload) => {
                            const path = sheet.mode === 'edit'
                                ? `/api/hr/${resource}/${sheet.row.id}`
                                : `/api/hr/${resource}`;
                            if (await act(path, payload, sheet.mode === 'edit' ? 'Perubahan tersimpan.' : 'Data dibuat.')) {
                                setSheet(null);
                            }
                        }}
                    />
                ) : null}
            </Drawer>

            <Dialog
                isOpen={confirm !== null}
                onOpenChange={(open) => { if (!open) { setConfirm(null); setNote(''); } }}
                purpose="form"
                width="min(440px, 92vw)"
            >
                {confirm ? (
                    <div className="hr-confirm">
                        <h2>{confirmTitle(confirm, title)}</h2>
                        <p>{confirmBody(confirm)}</p>
                        {confirm.kind !== 'delete' ? (
                            <label className="field">
                                <span>Catatan (opsional, tercatat di audit)</span>
                                <textarea value={note} onChange={(e) => setNote(e.target.value)} rows={3}
                                    placeholder="Alasan / catatan keputusan..." />
                            </label>
                        ) : null}
                        <div className="row-actions hr-confirm-actions">
                            <Button label="Batal" variant="ghost" isDisabled={busy}
                                onClick={() => { setConfirm(null); setNote(''); }} />
                            <Button
                                label={confirm.kind.includes('reject') || confirm.kind === 'delete' ? 'Ya, lanjutkan' : 'Ya, setujui'}
                                variant={confirm.kind.includes('reject') || confirm.kind === 'delete' ? 'destructive' : 'primary'}
                                isLoading={busy}
                                onClick={runConfirm}
                            />
                        </div>
                    </div>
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

function DetailView({ row, columns, statuses, extra, onClose }) {
    const known = new Set(columns.flatMap((c) => (Array.isArray(c.key) ? c.key : [c.key])));
    const rest = Object.entries(row ?? {}).filter(([k]) => !known.has(k) && k !== 'id');
    return (
        <div className="hr-sheet">
            <h2>Detail</h2>
            <dl className="hr-detail">
                <div><dt>ID</dt><dd>{row?.id ?? '-'}</dd></div>
                {columns.map((c) => (
                    <div key={c.label}><dt>{c.label}</dt><dd>{formatCell(row, c, statuses)}</dd></div>
                ))}
                {rest.map(([k, v]) => (
                    <div key={k}>
                        <dt>{k}</dt>
                        <dd>{v === null || v === undefined ? '-' : typeof v === 'object' ? JSON.stringify(v) : String(v)}</dd>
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

function ResourceForm({ fields, initial, busy, submitLabel, onCancel, onSubmit }) {
    const [values, setValues] = useState(() => Object.fromEntries(
        fields.map((f) => [f.name, initial[f.name] ?? f.default ?? (f.type === 'checkbox' ? false : '')]),
    ));
    const [errors, setErrors] = useState({});

    const set = (name, value) => setValues((v) => ({ ...v, [name]: value }));

    const submit = (e) => {
        e.preventDefault();
        const errs = {};
        const payload = {};
        fields.forEach((f) => {
            let v = values[f.name];
            if (f.type === 'number' || f.type === 'money') v = v === '' ? null : Number(v);
            if (f.type === 'questions') {
                v = String(v ?? '').split('\n').map((s) => s.trim()).filter(Boolean)
                    .map((text) => ({ text, type: 'text' }));
            }
            if (f.required && (v === '' || v === null || (Array.isArray(v) && v.length === 0))) {
                errs[f.name] = `${f.label} wajib diisi.`;
            }
            if (v !== '' && v !== undefined) payload[f.name] = v;
        });
        setErrors(errs);
        if (Object.keys(errs).length === 0) onSubmit(payload);
    };

    return (
        <form className="hr-sheet" onSubmit={submit}>
            <h2>{submitLabel}</h2>
            {fields.map((f) => (
                <div className="field" key={f.name}>
                    <label htmlFor={`hr-${f.name}`}>
                        {f.label}{f.required ? ' *' : ''}
                    </label>
                    {f.type === 'textarea' || f.type === 'questions' ? (
                        <textarea id={`hr-${f.name}`} rows={f.rows ?? 4} value={values[f.name]}
                            placeholder={f.placeholder ?? (f.type === 'questions' ? 'Satu pertanyaan per baris' : '')}
                            onChange={(e) => set(f.name, e.target.value)} />
                    ) : f.type === 'select' ? (
                        <select id={`hr-${f.name}`} value={values[f.name]}
                            onChange={(e) => set(f.name, e.target.value)}>
                            <option value="">— pilih —</option>
                            {(f.options ?? []).map(([v, label]) => (
                                <option key={v} value={v}>{label}</option>
                            ))}
                        </select>
                    ) : f.type === 'checkbox' ? (
                        <input id={`hr-${f.name}`} type="checkbox" checked={!!values[f.name]}
                            onChange={(e) => set(f.name, e.target.checked)} />
                    ) : (
                        <input
                            id={`hr-${f.name}`}
                            type={f.type === 'money' || f.type === 'number' ? 'number' : (f.type ?? 'text')}
                            min={f.min} max={f.max} step={f.step}
                            value={values[f.name]}
                            placeholder={f.placeholder ?? ''}
                            onChange={(e) => set(f.name, e.target.value)}
                        />
                    )}
                    {f.hint ? <small className="hr-hint">{f.hint}</small> : null}
                    {errors[f.name] ? <small className="hr-field-error">{errors[f.name]}</small> : null}
                </div>
            ))}
            <div className="row-actions hr-sheet-actions">
                <Button label="Batal" variant="ghost" isDisabled={busy} onClick={onCancel} />
                <Button label={submitLabel} variant="primary" type="submit" isLoading={busy} />
            </div>
        </form>
    );
}
