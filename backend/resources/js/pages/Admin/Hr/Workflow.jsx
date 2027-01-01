import { useCallback, useEffect, useRef, useState } from 'react';
import { RefreshCw, Zap } from 'lucide-react';
import { Badge } from '@astryxdesign/core/Badge';
import { Button } from '@astryxdesign/core/Button';
import { Card } from '@astryxdesign/core/Card';
import { DateTimeInput } from '@astryxdesign/core/DateTimeInput';
import { Dialog } from '@astryxdesign/core/Dialog';
import { Drawer } from '@astryxdesign/core/Drawer';
import { EmptyState } from '@astryxdesign/core/EmptyState';
import { NumberInput } from '@astryxdesign/core/NumberInput';
import { Pagination } from '@astryxdesign/core/Pagination';
import { Selector } from '@astryxdesign/core/Selector';
import { Skeleton } from '@astryxdesign/core/Skeleton';
import { Switch } from '@astryxdesign/core/Switch';
import { TextArea } from '@astryxdesign/core/TextArea';
import { TextInput } from '@astryxdesign/core/TextInput';
import AdminLayout, { canRole, rupiah, useCurrentUser } from '../../../layouts/AdminLayout.jsx';
import { PersonCell, personLabel } from '../../../components/hr/HrResourcePage.jsx';
import { apiFetch, serverMessage } from '../../../lib/api.js';

// Dashboard Workflow Persetujuan bertingkat. Kontrak API backend:
//   GET  /api/workflow/definitions
//        -> { definitions: [{ id, kind, kind_label, name, mode,
//             mode_label, is_active, steps: [...] }] }
//   PUT  /api/workflow/definitions/{kind}
//        { name, mode, is_active, steps: [{ approver_type,
//          approver_role, approver_user_id, condition_min_amount,
//          condition_min_days, sla_hours, escalate_to_role,
//          escalate_to_user_id }] }        (owner/HR saja)
//   GET  /api/workflow/instances?status=pending
//        -> { instances: [{ ..., tasks: [...] }] }
//   GET  /api/workflow/delegations -> { delegations: [...] }
//   POST /api/workflow/delegations
//        { delegator_id?, delegate_id, starts_at, ends_at, reason }
//   POST /api/workflow/delegations/{id}/delete
//   POST /api/workflow/escalate-due -> { escalated: n }
//   GET  /api/chat/contacts -> { contacts: [{ id, name, position,
//        division }] }                       (picker karyawan)
// Pola sama dengan HrResourcePage: semua kontrol Astryx
// (Selector search/clear/adaptive, TextInput, NumberInput,
// DateTimeInput, Switch, TextArea; tanpa input HTML mentah,
// tanpa ketik ID manual), Drawer/Dialog edit terpisah, toast,
// skeleton, empty state jujur (404/501 tidak diisi data contoh).
// Sheet/dialog TIDAK tutup sebelum server menjawab dan tetap
// terbuka saat gagal; error server ditampilkan apa adanya.
// Fetch lewat lib/api.js (CSRF segar + retry sekali). ID mentah
// (*_id) tidak pernah ditampilkan — yang tampil nama karyawan,
// jabatan, NIK, dan label peran. Daftar instance/delegasi
// disaring + dipaginasi di klien dari hasil endpoint (kontrak
// sumber belum menyediakan pagination server untuk keduanya).

const MODE_OPTIONS = [
    { value: 'sequential', label: 'Berurutan (satu per satu)',
      description: 'Langkah berikutnya mulai setelah langkah sebelumnya menyetujui' },
    { value: 'parallel_all', label: 'Paralel — semua harus menyetujui',
      description: 'Semua langkah berjalan bersamaan, semua wajib setuju' },
    { value: 'parallel_any', label: 'Paralel — salah satu cukup',
      description: 'Semua langkah berjalan bersamaan, satu persetujuan cukup' },
];

const APPROVER_TYPE_OPTIONS = [
    { value: 'supervisor', label: 'Atasan langsung pemohon' },
    { value: 'division_head', label: 'Kepala divisi pemohon' },
    { value: 'role', label: 'Peran tertentu' },
    { value: 'user', label: 'Karyawan tertentu' },
];

const ROLE_OPTIONS = [
    { value: 'supervisor', label: 'Atasan (Supervisor)' },
    { value: 'manager', label: 'Manajer' },
    { value: 'hr', label: 'HR' },
    { value: 'owner', label: 'Pemilik (Owner)' },
];

const MODE_LABELS = Object.fromEntries(MODE_OPTIONS.map((o) => [o.value, o.label]));
const TYPE_LABELS = Object.fromEntries(APPROVER_TYPE_OPTIONS.map((o) => [o.value, o.label]));
const ROLE_LABELS = Object.fromEntries(ROLE_OPTIONS.map((o) => [o.value, o.label]));

const STATUS_LABELS = {
    pending: 'Menunggu', waiting: 'Menunggu giliran',
    approved: 'Disetujui', rejected: 'Ditolak', skipped: 'Dilewati',
    escalated: 'Dieskalasi', cancelled: 'Dibatalkan',
    completed: 'Selesai', active: 'Berjalan',
};

const STATUS_VARIANT = {
    pending: 'warning', waiting: 'neutral', approved: 'success',
    rejected: 'error', skipped: 'neutral', escalated: 'error',
    cancelled: 'neutral', completed: 'success', active: 'info',
};

const api = apiFetch;

function fmtDateTime(value) {
    if (!value) return '-';
    return String(value).slice(0, 16).replace('T', ' ');
}

function isPast(value) {
    if (!value) return false;
    const t = Date.parse(String(value).replace(' ', 'T'));
    return !Number.isNaN(t) && t < Date.now();
}

function statusBadge(status) {
    if (!status) return null;
    return (
        <Badge variant={STATUS_VARIANT[status] ?? 'neutral'}
            label={STATUS_LABELS[status] ?? status} />
    );
}

// Nama penampil satu langkah definisi: karyawan tertentu > peran >
// jenis penyetuju. Tidak pernah ID mentah.
function stepApproverLabel(step) {
    if (step.approver_type === 'user') {
        return personLabel(step, 'approver') ?? 'Karyawan tertentu';
    }
    if (step.approver_type === 'role') {
        return step.approver_role_label
            ?? ROLE_LABELS[step.approver_role] ?? 'Peran tertentu';
    }
    return step.approver_type_label
        ?? TYPE_LABELS[step.approver_type] ?? 'Penyetuju';
}

function stepConditionLabels(step) {
    const parts = [];
    if (step.condition_min_amount !== null && step.condition_min_amount !== undefined) {
        parts.push(`nominal ≥ ${rupiah(step.condition_min_amount)}`);
    }
    if (step.condition_min_days !== null && step.condition_min_days !== undefined) {
        parts.push(`durasi ≥ ${step.condition_min_days} hari`);
    }
    if (step.sla_hours !== null && step.sla_hours !== undefined) {
        parts.push(`SLA ${step.sla_hours} jam`);
    }
    const escalate = personLabel(step, 'escalate_to')
        ?? (step.escalate_to_role
            ? (ROLE_LABELS[step.escalate_to_role] ?? step.escalate_to_role)
            : null);
    if (escalate) parts.push(`eskalasi ke ${escalate}`);
    return parts;
}

// Selector Astryx seragam (search/clear/adaptive) untuk semua
// pilihan di halaman ini.
function WfSelector({ label, options, value, onChange, placeholder,
    searchPlaceholder, emptyText, isLoading = false, error = null,
    required = false }) {
    return (
        <div className="field">
            <Selector
                label={label}
                isRequired={required}
                options={options}
                value={value === '' || value === null || value === undefined
                    ? null : String(value)}
                hasClear
                hasSearch
                searchPlaceholder={searchPlaceholder ?? 'Cari…'}
                placeholder={placeholder ?? `Pilih ${label.toLowerCase()}…`}
                emptyText={emptyText ?? 'Tidak ada pilihan'}
                emptySearchText="Tidak ada hasil pencarian"
                presentation="adaptive"
                isLoading={isLoading}
                status={error ? { type: 'error', message: error } : undefined}
                width="100%"
                onChange={(v) => onChange(v ?? '')}
            />
            {error ? <small className="hr-field-error" role="alert">{error}</small> : null}
        </div>
    );
}

// Picker karyawan dari /api/chat/contacts. Nilai lama yang tidak ada
// di daftar kontak (mis. karyawan nonaktif) tetap ditambahkan
// sebagai opsi bernama agar tidak hilang saat edit — labelnya nama,
// bukan ID mentah.
function EmployeeSelector({ label, contacts, value, onChange,
    legacyName = null, error = null, required = false }) {
    const options = (contacts ?? []).map((c) => ({
        value: String(c.id),
        label: c.name,
        description: [c.position, c.division,
            c.employee_number ? `NIK ${c.employee_number}` : null]
            .filter(Boolean).join(' · ') || undefined,
    }));
    if (value && !options.some((o) => o.value === String(value))) {
        options.push({
            value: String(value),
            label: legacyName ?? 'Pilihan saat ini',
            description: 'Tidak ada di daftar karyawan aktif',
        });
    }
    return (
        <>
            <WfSelector
                label={label}
                options={options}
                value={value}
                onChange={onChange}
                placeholder="Pilih karyawan…"
                searchPlaceholder="Cari karyawan…"
                emptyText="Belum ada karyawan yang bisa dipilih"
                isLoading={contacts === null}
                error={error}
                required={required}
            />
            {contacts !== null && contacts.length === 0 ? (
                <small className="hr-field-error">
                    Daftar karyawan tidak bisa dimuat dari server; periksa
                    sesi/koneksi lalu buka ulang form ini.
                </small>
            ) : null}
        </>
    );
}

function NumberField({ label, value, onChange, placeholder, hint, error }) {
    return (
        <div className="field">
            <NumberInput
                label={label}
                value={value === '' || value === null || value === undefined
                    ? null : Number(value)}
                min={0}
                hasClear
                placeholder={placeholder ?? ''}
                description={hint}
                status={error ? { type: 'error', message: error } : undefined}
                width="100%"
                onChange={(v) => onChange(v === null || v === undefined ? '' : v)}
            />
        </div>
    );
}

// Keadaan satu bagian halaman: loading/ready/missing/forbidden/error.
function useSection(loader) {
    const [state, setState] = useState('loading');
    const [data, setData] = useState([]);
    const [errorMsg, setErrorMsg] = useState('');
    const seq = useRef(0);

    const load = useCallback(async () => {
        const mine = ++seq.current;
        setState((s) => (s === 'ready' ? s : 'loading'));
        try {
            const { res, body } = await loader();
            if (mine !== seq.current) return;
            if (res.status === 404 || res.status === 501) {
                setState('missing'); setData([]); return;
            }
            if (res.status === 401 || res.status === 403) {
                setState('forbidden'); return;
            }
            if (!res.ok) {
                setState('error');
                setErrorMsg(serverMessage(body, res.status));
                return;
            }
            setData(body);
            setState('ready');
        } catch {
            if (mine !== seq.current) return;
            setState('error');
            setErrorMsg('Tidak bisa menghubungi server. Periksa koneksi lalu coba lagi.');
        }
    }, [loader]);

    useEffect(() => { load(); }, [load]);
    return { state, data, errorMsg, load };
}

function SectionBody({ section, endpoint, emptyTitle, emptyDescription,
    emptyAction = null, children }) {
    if (section.state === 'loading') {
        return (
            <div className="hr-skeletons" aria-label="Memuat data">
                {[0, 1, 2].map((i) => (
                    <Skeleton key={i} width="100%" height={52} index={i} />
                ))}
            </div>
        );
    }
    if (section.state === 'missing') {
        return (
            <EmptyState
                title="API workflow belum tersedia"
                description={`Endpoint ${endpoint} belum ada di server (404/501), jadi belum ada data yang bisa ditampilkan. Tidak ada data contoh yang ditampilkan.`}
                actions={<Button label="Coba lagi" variant="secondary" onClick={section.load} />}
            />
        );
    }
    if (section.state === 'forbidden') {
        return (
            <EmptyState
                title="Tidak ada akses"
                description="Sesi admin tidak diterima endpoint workflow (401/403). Masuk ulang sebagai admin, atau peran akun ini belum diberi izin workflow."
                actions={<Button label="Ke halaman masuk" variant="secondary" href="/admin/login" />}
            />
        );
    }
    if (section.state === 'error') {
        return (
            <EmptyState
                title="Gagal memuat data"
                description={section.errorMsg}
                actions={<Button label="Coba lagi" variant="secondary" onClick={section.load} />}
            />
        );
    }
    if (!children) {
        return (
            <EmptyState title={emptyTitle} description={emptyDescription}
                actions={emptyAction} />
        );
    }
    return children;
}

let stepKeySeq = 0;
function stepToForm(step) {
    stepKeySeq += 1;
    return {
        key: `step-${stepKeySeq}`,
        approver_type: step?.approver_type ?? 'supervisor',
        approver_role: step?.approver_role ?? '',
        approver_user_id: step?.approver_user_id ? String(step.approver_user_id) : '',
        approver_name: step?.approver_name ?? null,
        condition_min_amount: step?.condition_min_amount ?? '',
        condition_min_days: step?.condition_min_days ?? '',
        sla_hours: step?.sla_hours ?? '',
        escalate_to_role: step?.escalate_to_role ?? '',
        escalate_to_user_id: step?.escalate_to_user_id
            ? String(step.escalate_to_user_id) : '',
        escalate_to_name: step?.escalate_to_name ?? null,
    };
}

function DefinitionForm({ definition, contacts, busy, serverError,
    onCancel, onSubmit }) {
    const [name, setName] = useState(definition.name ?? '');
    const [mode, setMode] = useState(definition.mode ?? 'sequential');
    const [isActive, setIsActive] = useState(
        definition.is_active === true || definition.is_active === 1);
    const [steps, setSteps] = useState(() => {
        const list = (definition.steps ?? [])
            .slice()
            .sort((a, b) => (a.position ?? 0) - (b.position ?? 0))
            .map(stepToForm);
        return list.length ? list : [stepToForm(null)];
    });
    const [errors, setErrors] = useState({});

    const patchStep = (key, patch) => setSteps((prev) => prev.map(
        (s) => (s.key === key ? { ...s, ...patch } : s)));
    const moveStep = (index, dir) => setSteps((prev) => {
        const next = prev.slice();
        const target = index + dir;
        if (target < 0 || target >= next.length) return prev;
        [next[index], next[target]] = [next[target], next[index]];
        return next;
    });
    const removeStep = (key) => setSteps(
        (prev) => prev.filter((s) => s.key !== key));
    const addStep = () => setSteps((prev) => [...prev, stepToForm(null)]);

    const submit = (e) => {
        e.preventDefault();
        if (busy) return;
        const errs = {};
        if (!name.trim()) errs.name = 'Nama workflow wajib diisi.';
        if (!mode) errs.mode = 'Mode persetujuan wajib dipilih.';
        if (steps.length === 0) errs.steps = 'Minimal satu langkah persetujuan.';
        steps.forEach((s, i) => {
            const at = (field) => `${s.key}:${field}`;
            if (s.approver_type === 'role' && !s.approver_role) {
                errs[at('approver_role')] = `Langkah ${i + 1}: peran penyetuju wajib dipilih.`;
            }
            if (s.approver_type === 'user' && !s.approver_user_id) {
                errs[at('approver_user_id')] = `Langkah ${i + 1}: karyawan penyetuju wajib dipilih.`;
            }
            [['condition_min_amount', 'Kondisi nominal minimal'],
             ['condition_min_days', 'Kondisi durasi minimal'],
             ['sla_hours', 'SLA']].forEach(([field, label]) => {
                const v = s[field];
                if (v !== '' && v !== null && v !== undefined
                    && (Number.isNaN(Number(v)) || Number(v) < 0)) {
                    errs[at(field)] = `Langkah ${i + 1}: ${label} harus angka 0 atau lebih.`;
                }
            });
            if (s.sla_hours !== '' && Number(s.sla_hours) === 0) {
                errs[at('sla_hours')] = `Langkah ${i + 1}: SLA harus lebih dari 0 jam, atau kosongkan.`;
            }
            if (s.escalate_to_role && s.escalate_to_user_id) {
                errs[at('escalate')] = `Langkah ${i + 1}: pilih salah satu tujuan eskalasi (peran atau karyawan), bukan keduanya.`;
            }
        });
        setErrors(errs);
        if (Object.keys(errs).length > 0) return;

        const numOrNull = (v) => (v === '' || v === null || v === undefined
            ? null : Number(v));
        onSubmit({
            name: name.trim(),
            mode,
            is_active: isActive,
            steps: steps.map((s) => ({
                approver_type: s.approver_type,
                approver_role: s.approver_type === 'role'
                    ? s.approver_role : null,
                approver_user_id: s.approver_type === 'user'
                    ? Number(s.approver_user_id) : null,
                condition_min_amount: numOrNull(s.condition_min_amount),
                condition_min_days: numOrNull(s.condition_min_days),
                sla_hours: numOrNull(s.sla_hours),
                escalate_to_role: s.escalate_to_role || null,
                escalate_to_user_id: s.escalate_to_user_id
                    ? Number(s.escalate_to_user_id) : null,
            })),
        });
    };

    return (
        <form className="hr-sheet" onSubmit={submit} noValidate>
            <h2>
                Ubah workflow — {definition.kind_label ?? definition.name ?? 'Persetujuan'}
            </h2>
            <p className="wf-form-note">
                Langkah berlaku untuk pengajuan baru. Langkah berkondisi
                hanya ikut bila nominal/durasi pengajuan mencapai batasnya.
            </p>
            <div className="field">
                <TextInput
                    label="Nama workflow"
                    isRequired
                    hasClear
                    value={name}
                    placeholder="mis. Persetujuan cuti bertingkat"
                    status={errors.name
                        ? { type: 'error', message: errors.name } : undefined}
                    width="100%"
                    onChange={setName}
                />
            </div>
            <WfSelector
                label="Mode persetujuan"
                options={MODE_OPTIONS}
                value={mode}
                onChange={setMode}
                placeholder="Pilih mode…"
                error={errors.mode}
                required
            />
            <Switch
                label="Workflow aktif"
                description="Dipakai untuk pengajuan baru."
                value={isActive}
                onChange={setIsActive}
            />

            <h3 className="wf-steps-title">Langkah persetujuan</h3>
            {errors.steps ? (
                <div className="error" role="alert">{errors.steps}</div>
            ) : null}
            {steps.map((s, i) => (
                <div key={s.key} className="wf-step-editor">
                    <div className="wf-step-head">
                        <strong>Langkah {i + 1}</strong>
                        <span className="row-actions">
                            <Button label="Naik" variant="ghost"
                                isDisabled={busy || i === 0}
                                onClick={() => moveStep(i, -1)} />
                            <Button label="Turun" variant="ghost"
                                isDisabled={busy || i === steps.length - 1}
                                onClick={() => moveStep(i, 1)} />
                            <Button label="Hapus langkah" variant="destructive"
                                isDisabled={busy || steps.length <= 1}
                                onClick={() => removeStep(s.key)} />
                        </span>
                    </div>
                    <WfSelector
                        label="Penyetuju"
                        options={APPROVER_TYPE_OPTIONS}
                        value={s.approver_type}
                        onChange={(v) => patchStep(s.key, {
                            approver_type: v || 'supervisor',
                        })}
                        placeholder="Pilih jenis penyetuju…"
                        required
                    />
                    {s.approver_type === 'role' ? (
                        <WfSelector
                            label="Peran penyetuju"
                            options={ROLE_OPTIONS}
                            value={s.approver_role}
                            onChange={(v) => patchStep(s.key, { approver_role: v })}
                            placeholder="Pilih peran…"
                            error={errors[`${s.key}:approver_role`]}
                            required
                        />
                    ) : null}
                    {s.approver_type === 'user' ? (
                        <EmployeeSelector
                            label="Karyawan penyetuju"
                            contacts={contacts}
                            value={s.approver_user_id}
                            legacyName={s.approver_name}
                            error={errors[`${s.key}:approver_user_id`]}
                            required
                            onChange={(v) => patchStep(s.key, {
                                approver_user_id: v, approver_name: null,
                            })}
                        />
                    ) : null}
                    <div className="wf-grid2">
                        <NumberField
                            label="Kondisi: nominal minimal (Rp)"
                            value={s.condition_min_amount}
                            placeholder="Kosong = selalu ikut"
                            hint="Langkah hanya ikut bila nominal pengajuan mencapai angka ini."
                            error={errors[`${s.key}:condition_min_amount`]}
                            onChange={(v) => patchStep(s.key,
                                { condition_min_amount: v })}
                        />
                        <NumberField
                            label="Kondisi: durasi minimal (hari)"
                            value={s.condition_min_days}
                            placeholder="Kosong = selalu ikut"
                            hint="Langkah hanya ikut bila durasi pengajuan mencapai angka ini."
                            error={errors[`${s.key}:condition_min_days`]}
                            onChange={(v) => patchStep(s.key,
                                { condition_min_days: v })}
                        />
                    </div>
                    <NumberField
                        label="SLA keputusan (jam)"
                        value={s.sla_hours}
                        placeholder="Kosong = tanpa tenggat"
                        hint="Lewat tenggat ini tugas bisa dieskalasi."
                        error={errors[`${s.key}:sla_hours`]}
                        onChange={(v) => patchStep(s.key, { sla_hours: v })}
                    />
                    <div className="wf-grid2">
                        <WfSelector
                            label="Eskalasi ke peran"
                            options={ROLE_OPTIONS}
                            value={s.escalate_to_role}
                            onChange={(v) => patchStep(s.key,
                                { escalate_to_role: v })}
                            placeholder="Tidak ada"
                        />
                        <EmployeeSelector
                            label="Eskalasi ke karyawan"
                            contacts={contacts}
                            value={s.escalate_to_user_id}
                            legacyName={s.escalate_to_name}
                            onChange={(v) => patchStep(s.key, {
                                escalate_to_user_id: v,
                                escalate_to_name: null,
                            })}
                        />
                    </div>
                    {errors[`${s.key}:escalate`] ? (
                        <small className="hr-field-error" role="alert">
                            {errors[`${s.key}:escalate`]}
                        </small>
                    ) : null}
                </div>
            ))}
            <div className="row-actions">
                <Button label="+ Tambah langkah" variant="secondary"
                    isDisabled={busy} onClick={addStep} />
            </div>

            {serverError ? (
                <div className="error" role="alert">
                    {serverError} Form tetap terbuka; perbaiki lalu kirim lagi.
                </div>
            ) : null}
            <div className="row-actions hr-sheet-actions">
                <Button label="Batal" variant="ghost" isDisabled={busy}
                    onClick={onCancel} />
                <Button label={busy ? 'Mengirim...' : 'Simpan workflow'}
                    variant="primary" type="submit" isLoading={busy} />
            </div>
        </form>
    );
}

function DelegationForm({ contacts, busy, serverError, onCancel, onSubmit }) {
    const [delegatorId, setDelegatorId] = useState('');
    const [delegateId, setDelegateId] = useState('');
    const [startsAt, setStartsAt] = useState('');
    const [endsAt, setEndsAt] = useState('');
    const [reason, setReason] = useState('');
    const [errors, setErrors] = useState({});

    const submit = (e) => {
        e.preventDefault();
        if (busy) return;
        const errs = {};
        if (!delegateId) errs.delegate = 'Karyawan pengganti wajib dipilih.';
        if (delegatorId && delegateId && delegatorId === delegateId) {
            errs.delegate = 'Pengganti tidak boleh orang yang sama dengan yang mendelegasikan.';
        }
        if (!startsAt) errs.starts = 'Waktu mulai wajib diisi.';
        if (!endsAt) errs.ends = 'Waktu berakhir wajib diisi.';
        if (startsAt && endsAt && endsAt <= startsAt) {
            errs.ends = 'Waktu berakhir harus sesudah waktu mulai.';
        }
        setErrors(errs);
        if (Object.keys(errs).length > 0) return;
        const payload = {
            delegate_id: Number(delegateId),
            starts_at: startsAt,
            ends_at: endsAt,
            reason: reason.trim(),
        };
        // delegator_id opsional: kosong berarti delegasi untuk diri
        // sendiri, jadi field-nya tidak dikirim sama sekali.
        if (delegatorId) payload.delegator_id = Number(delegatorId);
        onSubmit(payload);
    };

    return (
        <form className="hr-confirm" onSubmit={submit} noValidate>
            <h2>Buat delegasi persetujuan</h2>
            <p>
                Selama masa delegasi, tugas persetujuan yang mendelegasikan
                bisa diputuskan karyawan pengganti atas namanya.
            </p>
            <EmployeeSelector
                label="Yang mendelegasikan (kosong = diri sendiri)"
                contacts={contacts}
                value={delegatorId}
                onChange={setDelegatorId}
            />
            <EmployeeSelector
                label="Karyawan pengganti"
                contacts={contacts}
                value={delegateId}
                error={errors.delegate}
                required
                onChange={setDelegateId}
            />
            <div className="wf-grid2">
                <div className="field">
                    <DateTimeInput
                        label="Mulai"
                        isRequired
                        value={startsAt || undefined}
                        hasClear
                        hourFormat="24h"
                        placeholder="Pilih tanggal & jam…"
                        presentation="adaptive-bottom-sheet"
                        status={errors.starts
                            ? { type: 'error', message: errors.starts } : undefined}
                        width="100%"
                        onChange={(v) => setStartsAt(v ?? '')}
                    />
                </div>
                <div className="field">
                    <DateTimeInput
                        label="Berakhir"
                        isRequired
                        value={endsAt || undefined}
                        hasClear
                        hourFormat="24h"
                        placeholder="Pilih tanggal & jam…"
                        presentation="adaptive-bottom-sheet"
                        status={errors.ends
                            ? { type: 'error', message: errors.ends } : undefined}
                        width="100%"
                        onChange={(v) => setEndsAt(v ?? '')}
                    />
                </div>
            </div>
            <div className="field">
                <TextArea
                    label="Alasan"
                    rows={3}
                    value={reason}
                    placeholder="mis. Cuti tahunan, perjalanan dinas..."
                    width="100%"
                    onChange={setReason}
                />
            </div>
            {serverError ? (
                <div className="error" role="alert">
                    {serverError} Form tetap terbuka; perbaiki lalu kirim lagi.
                </div>
            ) : null}
            <div className="row-actions hr-confirm-actions">
                <Button label="Batal" variant="ghost" isDisabled={busy}
                    onClick={onCancel} />
                <Button label={busy ? 'Mengirim...' : 'Buat delegasi'}
                    variant="primary" type="submit" isLoading={busy} />
            </div>
        </form>
    );
}

function InstanceCard({ instance }) {
    const tasks = (instance.tasks ?? []).slice()
        .sort((a, b) => (a.position ?? 0) - (b.position ?? 0));
    const meta = [
        instance.workflow_label,
        instance.mode ? (MODE_LABELS[instance.mode] ?? instance.mode) : null,
        instance.total_steps
            ? `langkah ${instance.current_position ?? '-'} dari ${instance.total_steps}`
            : null,
        instance.amount !== null && instance.amount !== undefined
            ? `nominal ${rupiah(instance.amount)}` : null,
        instance.days !== null && instance.days !== undefined
            ? `durasi ${instance.days} hari` : null,
        instance.created_at ? `diajukan ${fmtDateTime(instance.created_at)}` : null,
    ].filter(Boolean);
    return (
        <div className="wf-instance">
            <div className="wf-instance-head">
                <div>
                    <strong>{instance.kind_label ?? 'Pengajuan'}</strong>
                    <div className="wf-meta">
                        Pemohon: {personLabel(instance, 'requester') ?? '-'}
                    </div>
                    {meta.length ? (
                        <div className="wf-meta">{meta.join(' · ')}</div>
                    ) : null}
                </div>
                {statusBadge(instance.status)}
            </div>
            {tasks.length ? (
                <ol className="wf-timeline">
                    {tasks.map((task) => {
                        const overdue = task.status === 'pending'
                            && isPast(task.due_at);
                        const who = [
                            task.assignee_position,
                            task.assignee_employee_number
                                ? `NIK ${task.assignee_employee_number}` : null,
                            task.assignee_role_label,
                        ].filter(Boolean).join(' · ');
                        return (
                            <li key={task.id ?? task.position}
                                className={`wf-task wf-task-${task.status ?? 'pending'}`}>
                                <span className="wf-task-dot" aria-hidden="true" />
                                <div className="wf-task-body">
                                    <div className="wf-task-head">
                                        <strong>
                                            Langkah {task.position}: {task.assignee_name ?? 'Penyetuju'}
                                        </strong>
                                        {statusBadge(task.status)}
                                        {overdue ? (
                                            <Badge variant="error" label="Lewat tenggat" />
                                        ) : null}
                                    </div>
                                    {who ? <div className="wf-meta">{who}</div> : null}
                                    {task.due_at ? (
                                        <div className={overdue ? 'wf-overdue' : 'wf-meta'}>
                                            Jatuh tempo: {fmtDateTime(task.due_at)}
                                        </div>
                                    ) : null}
                                    {task.decided_by_name || task.decided_at ? (
                                        <div className="wf-meta">
                                            Diputuskan
                                            {personLabel(task, 'decided_by')
                                                ? ` oleh ${personLabel(task, 'decided_by')}` : ''}
                                            {task.decided_at
                                                ? ` · ${fmtDateTime(task.decided_at)}` : ''}
                                        </div>
                                    ) : null}
                                    {task.on_behalf_of_name ? (
                                        <div className="wf-meta">
                                            Atas nama {personLabel(task, 'on_behalf_of')
                                                ?? task.on_behalf_of_name} (delegasi)
                                        </div>
                                    ) : null}
                                    {task.escalated_at || task.escalated_to_name ? (
                                        <div className="wf-meta">
                                            Dieskalasi
                                            {personLabel(task, 'escalated_to')
                                                ? ` ke ${personLabel(task, 'escalated_to')}` : ''}
                                            {task.escalated_at
                                                ? ` · ${fmtDateTime(task.escalated_at)}` : ''}
                                        </div>
                                    ) : null}
                                    {task.note ? (
                                        <div className="wf-note">Catatan: {task.note}</div>
                                    ) : null}
                                </div>
                            </li>
                        );
                    })}
                </ol>
            ) : (
                <p className="wf-meta">Belum ada langkah persetujuan tercatat.</p>
            )}
        </div>
    );
}

export default function Workflow() {
    const { role } = useCurrentUser();
    const canEditDefinition = canRole(role, ['owner', 'hr']);

    const definitions = useSection(useCallback(
        () => api('/api/workflow/definitions'), []));
    const [instanceStatus, setInstanceStatus] = useState('pending');
    const instances = useSection(useCallback(
        () => api(instanceStatus
            ? `/api/workflow/instances?status=${encodeURIComponent(instanceStatus)}`
            : '/api/workflow/instances'),
        [instanceStatus]));
    const delegations = useSection(useCallback(
        () => api('/api/workflow/delegations'), []));

    const [contacts, setContacts] = useState(null);
    useEffect(() => {
        let alive = true;
        api('/api/chat/contacts')
            .then(({ res, body }) => {
                if (alive) setContacts(res.ok ? (body?.contacts ?? []) : []);
            })
            .catch(() => { if (alive) setContacts([]); });
        return () => { alive = false; };
    }, []);

    const [toasts, setToasts] = useState([]);
    const toast = useCallback((text, kind = 'ok') => {
        const id = Date.now() + Math.random();
        setToasts((t) => [...t, { id, text, kind }]);
        setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), 5200);
    }, []);

    const [busy, setBusy] = useState(false);
    const [editing, setEditing] = useState(null);
    const [editError, setEditError] = useState('');
    const [creatingDelegation, setCreatingDelegation] = useState(false);
    const [delegationError, setDelegationError] = useState('');
    const [deletingDelegation, setDeletingDelegation] = useState(null);
    const [deleteError, setDeleteError] = useState('');
    const [escalating, setEscalating] = useState(false);

    // Mutasi generik: tidak menutup sheet/dialog apa pun — pemanggil
    // yang memutuskan sesudah server menjawab sukses.
    const mutate = async (path, method, payload) => {
        setBusy(true);
        try {
            const { res, body } = await api(path, {
                method,
                body: JSON.stringify(payload ?? {}),
            });
            if (!res.ok) {
                return {
                    ok: false,
                    body,
                    message: res.status === 404 || res.status === 501
                        ? 'Endpoint ini belum tersedia di server; perubahan tidak tersimpan.'
                        : serverMessage(body, res.status),
                };
            }
            return { ok: true, body, message: body?.message ?? '' };
        } catch {
            return { ok: false, body: null, message: 'Tidak bisa menghubungi server. Coba lagi.' };
        } finally {
            setBusy(false);
        }
    };

    const submitDefinition = async (payload) => {
        if (busy || !editing) return;
        setEditError('');
        const result = await mutate(
            `/api/workflow/definitions/${encodeURIComponent(editing.kind)}`,
            'PUT',
            payload,
        );
        if (result.ok) {
            toast(result.message || 'Workflow tersimpan.');
            setEditing(null);
            definitions.load();
        } else {
            setEditError(result.message);
        }
    };

    const submitDelegation = async (payload) => {
        if (busy) return;
        setDelegationError('');
        const result = await mutate('/api/workflow/delegations', 'POST', payload);
        if (result.ok) {
            toast(result.message || 'Delegasi dibuat.');
            setCreatingDelegation(false);
            delegations.load();
        } else {
            setDelegationError(result.message);
        }
    };

    const confirmDeleteDelegation = async () => {
        if (busy || !deletingDelegation) return;
        setDeleteError('');
        const result = await mutate(
            `/api/workflow/delegations/${deletingDelegation.id}/delete`,
            'POST',
            {},
        );
        if (result.ok) {
            toast(result.message || 'Delegasi dihapus.');
            setDeletingDelegation(null);
            delegations.load();
        } else {
            setDeleteError(result.message);
        }
    };

    const runEscalation = async () => {
        if (escalating) return;
        setEscalating(true);
        try {
            const { res, body } = await api('/api/workflow/escalate-due', {
                method: 'POST',
                body: JSON.stringify({}),
            });
            if (!res.ok) {
                toast(res.status === 404 || res.status === 501
                    ? 'Endpoint eskalasi belum tersedia di server.'
                    : serverMessage(body, res.status), 'bad');
                return;
            }
            const n = body?.escalated ?? 0;
            toast(body?.message ?? (n > 0
                ? `${n} tugas jatuh tempo dieskalasi.`
                : 'Tidak ada tugas jatuh tempo yang perlu dieskalasi.'));
            instances.load();
        } catch {
            toast('Tidak bisa menghubungi server. Coba lagi.', 'bad');
        } finally {
            setEscalating(false);
        }
    };

    const definitionList = definitions.data?.definitions ?? [];
    const instanceList = instances.data?.instances ?? [];
    const delegationList = delegations.data?.delegations ?? [];

    // Saring + paginasi klien (kontrak endpoint sumber belum
    // menyediakan pagination server): pencarian nama pemohon/
    // jenis, halaman 10 data agar daftar panjang tetap ringan.
    const [instanceSearch, setInstanceSearch] = useState('');
    const [instancePage, setInstancePage] = useState(1);
    const [delegationPage, setDelegationPage] = useState(1);
    const filteredInstances = instanceList.filter((i) => {
        const q = instanceSearch.trim().toLowerCase();
        if (!q) return true;
        return [i.kind_label, i.requester_name, i.requester_position,
            i.requester_employee_number, i.workflow_label]
            .filter(Boolean).join(' ').toLowerCase().includes(q);
    });
    const INSTANCE_PER_PAGE = 10;
    const instancePages = Math.max(1,
        Math.ceil(filteredInstances.length / INSTANCE_PER_PAGE));
    const safeInstancePage = Math.min(instancePage, instancePages);
    const visibleInstances = filteredInstances.slice(
        (safeInstancePage - 1) * INSTANCE_PER_PAGE,
        safeInstancePage * INSTANCE_PER_PAGE);
    const DELEGATION_PER_PAGE = 10;
    const delegationPages = Math.max(1,
        Math.ceil(delegationList.length / DELEGATION_PER_PAGE));
    const safeDelegationPage = Math.min(delegationPage, delegationPages);
    const visibleDelegations = delegationList.slice(
        (safeDelegationPage - 1) * DELEGATION_PER_PAGE,
        safeDelegationPage * DELEGATION_PER_PAGE);

    return (
        <AdminLayout
            title="Workflow Persetujuan"
            sub="Alur persetujuan bertingkat per jenis pengajuan: langkah, kondisi, SLA, eskalasi, dan delegasi."
            actions={(
                <span className="row-actions">
                    <Button label="Muat ulang" variant="ghost"
                        icon={<RefreshCw size={16} aria-hidden="true" />}
                        onClick={() => {
                            definitions.load();
                            instances.load();
                            delegations.load();
                        }} />
                    <Button label="Jalankan eskalasi"
                        tooltip="Jalankan eskalasi jatuh tempo"
                        icon={<Zap size={16} aria-hidden="true" />}
                        variant="primary" isLoading={escalating}
                        onClick={runEscalation} />
                </span>
            )}
        >
            <div className="hr-toast-stack" aria-live="polite">
                {toasts.filter((t) => t.text).map((t) => (
                    <div key={t.id} className={`hr-toast ${t.kind}`} role="status">
                        {t.text}
                    </div>
                ))}
            </div>

            <div className="wf-sections">
                <Card padding={4}>
                    <div className="wf-section-head">
                        <div>
                            <h2>Definisi workflow per jenis pengajuan</h2>
                            <p className="wf-meta">
                                Rantai penyetuju yang berlaku untuk pengajuan baru.
                                {canEditDefinition
                                    ? ' Owner/HR dapat mengubah langkahnya.'
                                    : ' Hanya owner/HR yang dapat mengubah langkahnya.'}
                            </p>
                        </div>
                    </div>
                    <SectionBody
                        section={definitions}
                        endpoint="/api/workflow/definitions"
                        emptyTitle="Belum ada definisi workflow"
                        emptyDescription="Server belum mengembalikan definisi workflow untuk jenis pengajuan apa pun."
                    >
                        {definitionList.length ? (
                            <div className="wf-def-list">
                                {definitionList.map((def) => {
                                    const steps = (def.steps ?? []).slice()
                                        .sort((a, b) => (a.position ?? 0) - (b.position ?? 0));
                                    const active = def.is_active === true
                                        || def.is_active === 1;
                                    return (
                                        <div key={def.id ?? def.kind} className="wf-def">
                                            <div className="wf-def-head">
                                                <div>
                                                    <strong>
                                                        {def.kind_label ?? def.name ?? 'Pengajuan'}
                                                    </strong>
                                                    {def.name && def.name !== def.kind_label ? (
                                                        <div className="wf-meta">{def.name}</div>
                                                    ) : null}
                                                    <div className="wf-meta">
                                                        {def.mode_label
                                                            ?? MODE_LABELS[def.mode]
                                                            ?? def.mode ?? '-'}
                                                        {' · '}{steps.length} langkah
                                                    </div>
                                                </div>
                                                <span className="row-actions">
                                                    <Badge
                                                        variant={active ? 'success' : 'neutral'}
                                                        label={active ? 'Aktif' : 'Nonaktif'}
                                                    />
                                                    {canEditDefinition ? (
                                                        <Button label="Ubah langkah"
                                                            variant="secondary"
                                                            onClick={() => {
                                                                setEditError('');
                                                                setEditing(def);
                                                            }} />
                                                    ) : null}
                                                </span>
                                            </div>
                                            {steps.length ? (
                                                <div className="wf-chain">
                                                    {steps.map((step, i) => {
                                                        const conditions = stepConditionLabels(step);
                                                        return (
                                                            <span key={step.id ?? i}
                                                                className="wf-chain-item">
                                                                {i > 0 ? (
                                                                    <span className="wf-arrow"
                                                                        aria-hidden="true">→</span>
                                                                ) : null}
                                                                <span className="wf-step-chip">
                                                                    <strong>
                                                                        {i + 1}. {stepApproverLabel(step)}
                                                                    </strong>
                                                                    {conditions.length ? (
                                                                        <small>{conditions.join(' · ')}</small>
                                                                    ) : null}
                                                                </span>
                                                            </span>
                                                        );
                                                    })}
                                                </div>
                                            ) : (
                                                <p className="wf-meta">
                                                    Belum ada langkah; pengajuan jenis ini
                                                    belum punya rantai persetujuan.
                                                </p>
                                            )}
                                        </div>
                                    );
                                })}
                            </div>
                        ) : null}
                    </SectionBody>
                </Card>

                <Card padding={4}>
                    <div className="wf-section-head">
                        <div>
                            <h2>Pengajuan dalam workflow</h2>
                            <p className="wf-meta">
                                Posisi tiap pengajuan dalam rantainya, termasuk
                                tenggat, delegasi, dan eskalasi.
                            </p>
                        </div>
                        <Button label="Jalankan eskalasi"
                            tooltip="Jalankan eskalasi jatuh tempo"
                            icon={<Zap size={16} aria-hidden="true" />}
                            variant="secondary" isLoading={escalating}
                            onClick={runEscalation} />
                    </div>
                    <div className="hr-toolbar">
                        <div className="hr-search">
                            <TextInput
                                label="Cari pengajuan" isLabelHidden type="search"
                                hasClear
                                placeholder="Cari pemohon / jenis pengajuan..."
                                value={instanceSearch}
                                onChange={(v) => {
                                    setInstanceSearch(v); setInstancePage(1);
                                }}
                            />
                        </div>
                        <div className="hr-filter">
                            <Selector
                                label="Status pengajuan"
                                options={[
                                    { value: 'pending', label: 'Menunggu' },
                                    { value: 'approved', label: 'Disetujui' },
                                    { value: 'rejected', label: 'Ditolak' },
                                    { value: 'completed', label: 'Selesai' },
                                ]}
                                value={instanceStatus || null}
                                hasClear
                                placeholder="Semua status"
                                emptyText="Tidak ada pilihan status"
                                emptySearchText="Tidak ada hasil pencarian"
                                presentation="adaptive"
                                width="100%"
                                onChange={(v) => {
                                    setInstanceStatus(v ?? '');
                                    setInstancePage(1);
                                }}
                            />
                        </div>
                    </div>
                    <SectionBody
                        section={instances}
                        endpoint="/api/workflow/instances"
                        emptyTitle="Tidak ada pengajuan"
                        emptyDescription="Tidak ada pengajuan workflow pada status/pencarian ini."
                    >
                        {filteredInstances.length ? (
                            <>
                                <div className="wf-instance-list">
                                    {visibleInstances.map((instance) => (
                                        <InstanceCard key={instance.id}
                                            instance={instance} />
                                    ))}
                                </div>
                                <div className="hr-pagination">
                                    <span>
                                        {filteredInstances.length} pengajuan ·
                                        halaman {safeInstancePage} dari {instancePages}
                                    </span>
                                    <Pagination
                                        page={safeInstancePage}
                                        onChange={setInstancePage}
                                        totalItems={filteredInstances.length}
                                        pageSize={INSTANCE_PER_PAGE}
                                        label="Halaman pengajuan workflow"
                                    />
                                </div>
                            </>
                        ) : null}
                    </SectionBody>
                </Card>

                <Card padding={4}>
                    <div className="wf-section-head">
                        <div>
                            <h2>Delegasi persetujuan</h2>
                            <p className="wf-meta">
                                Pengganti sementara yang dapat memutuskan tugas
                                persetujuan atas nama karyawan lain.
                            </p>
                        </div>
                        <Button label="+ Buat delegasi" variant="primary"
                            onClick={() => {
                                setDelegationError('');
                                setCreatingDelegation(true);
                            }} />
                    </div>
                    <SectionBody
                        section={delegations}
                        endpoint="/api/workflow/delegations"
                        emptyTitle="Belum ada delegasi"
                        emptyDescription="Belum ada delegasi persetujuan yang tercatat."
                        emptyAction={(
                            <Button label="Buat delegasi pertama" variant="primary"
                                onClick={() => {
                                    setDelegationError('');
                                    setCreatingDelegation(true);
                                }} />
                        )}
                    >
                        {delegationList.length ? (
                            <div className="hr-table-wrap">
                                <table>
                                    <thead>
                                        <tr>
                                            <th>Yang mendelegasikan</th>
                                            <th>Pengganti</th>
                                            <th>Masa berlaku</th>
                                            <th>Alasan</th>
                                            <th>Status</th>
                                            <th>Aksi</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {visibleDelegations.map((d) => {
                                            const active = d.is_active === true
                                                || d.is_active === 1;
                                            return (
                                                <tr key={d.id}>
                                                    <td data-label="Yang mendelegasikan">
                                                        <PersonCell row={d} prefix="delegator" />
                                                    </td>
                                                    <td data-label="Pengganti">
                                                        <PersonCell row={d} prefix="delegate" />
                                                    </td>
                                                    <td data-label="Masa berlaku">
                                                        {fmtDateTime(d.starts_at)}
                                                        {' – '}
                                                        {fmtDateTime(d.ends_at)}
                                                    </td>
                                                    <td data-label="Alasan">{d.reason || '-'}</td>
                                                    <td data-label="Status">
                                                        <Badge
                                                            variant={active ? 'success' : 'neutral'}
                                                            label={active ? 'Aktif' : 'Tidak aktif'}
                                                        />
                                                    </td>
                                                    <td data-label="Aksi">
                                                        <Button label="Hapus"
                                                            variant="destructive"
                                                            onClick={() => {
                                                                setDeleteError('');
                                                                setDeletingDelegation(d);
                                                            }} />
                                                    </td>
                                                </tr>
                                            );
                                        })}
                                    </tbody>
                                </table>
                                <div className="hr-pagination">
                                    <span>
                                        {delegationList.length} delegasi ·
                                        halaman {safeDelegationPage} dari {delegationPages}
                                    </span>
                                    <Pagination
                                        page={safeDelegationPage}
                                        onChange={setDelegationPage}
                                        totalItems={delegationList.length}
                                        pageSize={DELEGATION_PER_PAGE}
                                        label="Halaman delegasi"
                                    />
                                </div>
                            </div>
                        ) : null}
                    </SectionBody>
                </Card>
            </div>

            <Drawer
                isOpen={editing !== null}
                onOpenChange={(open) => { if (!open && !busy) setEditing(null); }}
                side="end"
                width="min(620px, 100vw)"
                padding={0}
                experimental={{ isFullWidthOnMobile: true }}
                label="Ubah workflow persetujuan"
            >
                {editing ? (
                    <DefinitionForm
                        key={editing.kind}
                        definition={editing}
                        contacts={contacts}
                        busy={busy}
                        serverError={editError}
                        onCancel={() => { if (!busy) setEditing(null); }}
                        onSubmit={submitDefinition}
                    />
                ) : null}
            </Drawer>

            <Dialog
                isOpen={creatingDelegation}
                onOpenChange={(open) => {
                    if (!open && !busy) {
                        setCreatingDelegation(false);
                        setDelegationError('');
                    }
                }}
                purpose="form"
                width="min(520px, calc(100vw - 24px))"
            >
                {creatingDelegation ? (
                    <DelegationForm
                        contacts={contacts}
                        busy={busy}
                        serverError={delegationError}
                        onCancel={() => {
                            if (!busy) {
                                setCreatingDelegation(false);
                                setDelegationError('');
                            }
                        }}
                        onSubmit={submitDelegation}
                    />
                ) : null}
            </Dialog>

            <Dialog
                isOpen={deletingDelegation !== null}
                onOpenChange={(open) => {
                    if (!open && !busy) {
                        setDeletingDelegation(null);
                        setDeleteError('');
                    }
                }}
                purpose="form"
                width="min(480px, calc(100vw - 24px))"
            >
                {deletingDelegation ? (
                    <div className="hr-confirm">
                        <h2>Hapus delegasi ini?</h2>
                        <p>
                            Delegasi dari {personLabel(deletingDelegation, 'delegator') ?? '-'}
                            {' '}ke {personLabel(deletingDelegation, 'delegate') ?? '-'}
                            {' '}({fmtDateTime(deletingDelegation.starts_at)}
                            {' – '}{fmtDateTime(deletingDelegation.ends_at)})
                            dihapus permanen dari server. Tindakan ini tercatat
                            di log audit.
                        </p>
                        {deleteError ? (
                            <div className="error" role="alert">{deleteError}</div>
                        ) : null}
                        <div className="row-actions hr-confirm-actions">
                            <Button label="Batal" variant="ghost"
                                isDisabled={busy}
                                onClick={() => {
                                    setDeletingDelegation(null);
                                    setDeleteError('');
                                }} />
                            <Button
                                label={busy ? 'Memproses...' : 'Ya, hapus'}
                                variant="destructive" isLoading={busy}
                                onClick={confirmDeleteDelegation} />
                        </div>
                    </div>
                ) : null}
            </Dialog>
        </AdminLayout>
    );
}
