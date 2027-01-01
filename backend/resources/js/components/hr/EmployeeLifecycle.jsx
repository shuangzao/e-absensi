import { useCallback, useEffect, useState } from 'react';
import { Badge } from '@astryxdesign/core/Badge';
import { Button } from '@astryxdesign/core/Button';
import { DateInput } from '@astryxdesign/core/DateInput';
import { Dialog } from '@astryxdesign/core/Dialog';
import { EmptyState } from '@astryxdesign/core/EmptyState';
import { NumberInput } from '@astryxdesign/core/NumberInput';
import { Selector } from '@astryxdesign/core/Selector';
import { Skeleton } from '@astryxdesign/core/Skeleton';
import { Switch } from '@astryxdesign/core/Switch';
import { TextArea } from '@astryxdesign/core/TextArea';
import { TextInput } from '@astryxdesign/core/TextInput';
import { apiGet, apiPost } from '../../lib/api.js';

// Employee Lifecycle satu karyawan, diadaptasi dari
// components/payroll/EmployeeLifecycle.jsx (commit b20bad3)
// TANPA UI payroll: tidak ada NPWP/PTKP/bank/BPJS/metode pajak/
// tunjangan — itu dicatat saja, dilarang ikut rilis v0.2.4.
// Yang dikelola di sini murni lifecycle kepegawaian: identitas
// dasar, hubungan/status kerja, kontrak, keluarga, pendidikan,
// dan riwayat peristiwa (onboarding s.d. pensiun/PHK).
//
// Kontrak API (dari dokumen/commit sumber):
//   GET  /api/admin/employees/{id}/lifecycle
//        -> { employee, family: [], education: [], events: [] }
//   POST /api/admin/employees/{id}/lifecycle   (field lifecycle)
//   POST /api/admin/employees/{id}/family
//   POST /api/admin/employees/{id}/family/{itemId}/delete
//   POST /api/admin/employees/{id}/education
//   POST /api/admin/employees/{id}/education/{itemId}/delete
//   POST /api/admin/employees/{id}/lifecycle/events
// Mutasi lewat lib/api.js (CSRF segar + retry sekali); form tidak
// direset/ditutup sebelum server menjawab sukses. Semua kontrol
// Astryx; pilihan lewat Selector searchable, tanpa ketik ID.

const GENDERS = [
    ['laki_laki', 'Laki-laki'],
    ['perempuan', 'Perempuan'],
];
const MARITAL_STATUSES = [
    ['belum_kawin', 'Belum kawin'],
    ['kawin', 'Kawin'],
    ['cerai_hidup', 'Cerai hidup'],
    ['cerai_mati', 'Cerai mati'],
];
const RELIGIONS = [
    ['islam', 'Islam'],
    ['kristen', 'Kristen'],
    ['katolik', 'Katolik'],
    ['hindu', 'Hindu'],
    ['buddha', 'Buddha'],
    ['konghucu', 'Konghucu'],
    ['lainnya', 'Lainnya'],
];
const EMPLOYMENT_TYPES = [
    ['pkwt', 'PKWT — kontrak waktu tertentu'],
    ['pkwtt', 'PKWTT — karyawan tetap'],
    ['harian_lepas', 'Harian lepas'],
    ['magang', 'Magang'],
];
const EMPLOYMENT_STATUSES = [
    ['probation', 'Masa percobaan (probation)'],
    ['aktif', 'Aktif'],
    ['nonaktif', 'Nonaktif'],
    ['resign', 'Resign'],
    ['pensiun', 'Pensiun'],
    ['phk', 'PHK'],
];
const FAMILY_RELATIONS = [
    ['pasangan', 'Pasangan (suami/istri)'],
    ['anak', 'Anak'],
    ['orang_tua', 'Orang tua'],
    ['saudara', 'Saudara kandung'],
    ['lainnya', 'Lainnya'],
];
const EDUCATION_LEVELS = [
    ['sd', 'SD'], ['smp', 'SMP'], ['sma', 'SMA'], ['smk', 'SMK'],
    ['d1', 'D1'], ['d2', 'D2'], ['d3', 'D3'], ['d4', 'D4'],
    ['s1', 'S1'], ['s2', 'S2'], ['s3', 'S3'], ['lainnya', 'Lainnya'],
];
const EVENT_TYPES = [
    ['onboarding', 'Onboarding / mulai bekerja'],
    ['probation_passed', 'Lulus probation'],
    ['promotion', 'Promosi'],
    ['mutation', 'Mutasi'],
    ['demotion', 'Demosi'],
    ['salary_change', 'Perubahan gaji'],
    ['contract_renewal', 'Perpanjang kontrak'],
    ['contract_end', 'Kontrak berakhir'],
    ['resignation', 'Resign'],
    ['retirement', 'Pensiun'],
    ['termination', 'PHK'],
    ['rehire', 'Rehire / dipekerjakan kembali'],
    ['warning', 'Peringatan'],
];

function labelOf(options, value) {
    return options.find(([v]) => v === value)?.[1] ?? value ?? '-';
}

function boolValue(value, fallback = false) {
    if (value === null || value === undefined) return fallback;
    return value === true || value === 1 || value === '1' || value === 'true';
}

const MONTHS = [
    'Januari', 'Februari', 'Maret', 'April', 'Mei', 'Juni', 'Juli',
    'Agustus', 'September', 'Oktober', 'November', 'Desember',
];

function dateLabel(value) {
    const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(String(value ?? ''));
    if (!m) return value ?? '-';
    return `${Number(m[3])} ${MONTHS[Number(m[2]) - 1] ?? m[2]} ${m[1]}`;
}

// Nilai lama/alias Inggris dinormalisasi ke pilihan selector agar
// form tidak menampilkan nilai mentah yang tidak dikenal.
function normalizeChoice(value, aliases) {
    if (value === null || value === undefined || value === '') return null;
    const key = String(value).trim().toLowerCase().replace(/[\s-]+/g, '_');
    return aliases[key] ?? String(value);
}

// --- Field Astryx bersama (pengganti payrollShared) ---
function SelectField({ label, value, onChange, options, error, required, hint }) {
    const opts = options.map((o) => ({
        value: String(o[0]), label: String(o[1] ?? o[0]),
    }));
    if (value !== null && value !== undefined && value !== ''
        && !opts.some((o) => o.value === String(value))) {
        opts.push({
            value: String(value), label: String(value),
            description: 'Nilai saat ini',
        });
    }
    return (
        <div className="field">
            <Selector
                label={label}
                isRequired={!!required}
                options={opts}
                value={value === '' || value === null || value === undefined
                    ? null : String(value)}
                hasClear
                hasSearch={opts.length > 8}
                searchPlaceholder="Cari…"
                placeholder={`Pilih ${label.toLowerCase()}…`}
                emptyText="Tidak ada pilihan"
                emptySearchText="Tidak ada hasil pencarian"
                presentation="adaptive"
                status={error ? { type: 'error', message: error } : undefined}
                width="100%"
                onChange={(v) => onChange(v)}
            />
            {hint ? <small className="hr-hint">{hint}</small> : null}
        </div>
    );
}

function TextField({
    label, value, onChange, error, required, hint, placeholder,
    inputMode, maxLength,
}) {
    return (
        <div className="field">
            <TextInput
                label={label}
                isRequired={!!required}
                hasClear
                value={value ?? ''}
                placeholder={placeholder ?? ''}
                inputMode={inputMode}
                maxLength={maxLength}
                description={hint}
                status={error ? { type: 'error', message: error } : undefined}
                width="100%"
                onChange={onChange}
            />
        </div>
    );
}

function DateField({ label, value, onChange, error, required, hint }) {
    return (
        <div className="field">
            <DateInput
                label={label}
                isRequired={!!required}
                value={value ? String(value).slice(0, 10) : undefined}
                hasClear
                placeholder="Pilih tanggal…"
                presentation="adaptive-bottom-sheet"
                description={hint}
                status={error ? { type: 'error', message: error } : undefined}
                width="100%"
                onChange={(v) => onChange(v ?? '')}
            />
        </div>
    );
}

function formFromEmployee(emp) {
    return {
        nik: emp?.nik ?? '',
        birth_place: emp?.birth_place ?? '',
        birth_date: emp?.birth_date ? String(emp.birth_date).slice(0, 10) : '',
        gender: normalizeChoice(emp?.gender, {
            male: 'laki_laki', m: 'laki_laki', laki_laki: 'laki_laki',
            female: 'perempuan', f: 'perempuan', perempuan: 'perempuan',
        }),
        marital_status: normalizeChoice(emp?.marital_status, {
            single: 'belum_kawin', lajang: 'belum_kawin',
            belum_kawin: 'belum_kawin',
            married: 'kawin', menikah: 'kawin', kawin: 'kawin',
            divorced: 'cerai_hidup', cerai_hidup: 'cerai_hidup',
            widowed: 'cerai_mati', cerai_mati: 'cerai_mati',
        }),
        religion: normalizeChoice(emp?.religion, {
            islam: 'islam', kristen: 'kristen', protestan: 'kristen',
            katolik: 'katolik', hindu: 'hindu', buddha: 'buddha',
            budha: 'buddha', konghucu: 'konghucu', lainnya: 'lainnya',
        }),
        join_date: emp?.join_date ? String(emp.join_date).slice(0, 10) : '',
        employment_type: emp?.employment_type ?? null,
        contract_start: emp?.contract_start
            ? String(emp.contract_start).slice(0, 10) : '',
        contract_end: emp?.contract_end
            ? String(emp.contract_end).slice(0, 10) : '',
        probation_end: emp?.probation_end
            ? String(emp.probation_end).slice(0, 10) : '',
        resign_date: emp?.resign_date
            ? String(emp.resign_date).slice(0, 10) : '',
        employment_status: emp?.employment_status ?? null,
    };
}

export default function EmployeeLifecycle({ employee }) {
    const employeeId = employee?.id;
    const [state, setState] = useState('loading');
    const [errorMsg, setErrorMsg] = useState('');
    const [form, setForm] = useState(null);
    const [family, setFamily] = useState([]);
    const [education, setEducation] = useState([]);
    const [events, setEvents] = useState([]);
    const [saving, setSaving] = useState(false);
    const [formError, setFormError] = useState('');
    const [notice, setNotice] = useState('');
    const [confirmDelete, setConfirmDelete] = useState(null);
    const [deleteError, setDeleteError] = useState('');
    const [deleting, setDeleting] = useState(false);

    const load = useCallback(async (keepForm = false) => {
        if (!employeeId) return;
        if (!keepForm) setState('loading');
        const { ok, body, message } = await apiGet(
            `/api/admin/employees/${employeeId}/lifecycle`,
        );
        if (!ok) {
            setState('error');
            setErrorMsg(message);
            return;
        }
        const emp = body?.employee ?? body?.data ?? {};
        if (!keepForm) setForm(formFromEmployee(emp));
        setFamily(Array.isArray(body?.family) ? body.family : []);
        setEducation(Array.isArray(body?.education) ? body.education : []);
        setEvents(Array.isArray(body?.events) ? body.events : []);
        setState('ready');
    }, [employeeId]);

    useEffect(() => { load(); }, [load]);

    const set = (key, value) => setForm((f) => ({ ...f, [key]: value }));

    const save = async (e) => {
        e.preventDefault();
        if (saving || !form) return;
        const text = (v) => String(v ?? '').trim();
        const date = (v) => (v ? v : null);
        // Hanya field lifecycle yang dikirim; field payroll tidak
        // disentuh halaman ini sama sekali.
        const payload = {
            nik: text(form.nik),
            birth_place: text(form.birth_place),
            birth_date: date(form.birth_date),
            gender: form.gender,
            marital_status: form.marital_status,
            religion: form.religion,
            join_date: date(form.join_date),
            employment_type: form.employment_type,
            contract_start: date(form.contract_start),
            contract_end: date(form.contract_end),
            probation_end: date(form.probation_end),
            resign_date: date(form.resign_date),
            employment_status: form.employment_status,
        };
        setSaving(true);
        setFormError('');
        setNotice('');
        const result = await apiPost(
            `/api/admin/employees/${employeeId}/lifecycle`, payload,
        );
        setSaving(false);
        if (!result.ok) {
            setFormError(result.message);
            return;
        }
        setNotice(result.message || 'Data lifecycle tersimpan.');
        await load(true);
    };

    const runDelete = async () => {
        if (!confirmDelete || deleting) return;
        setDeleting(true);
        setDeleteError('');
        const { kind, item } = confirmDelete;
        const result = await apiPost(
            `/api/admin/employees/${employeeId}/${kind}/${item.id}/delete`, {},
        );
        setDeleting(false);
        if (!result.ok) {
            setDeleteError(result.message);
            return;
        }
        setConfirmDelete(null);
        setNotice(result.message
            || (kind === 'family'
                ? 'Data keluarga dihapus.' : 'Data pendidikan dihapus.'));
        await load(true);
    };

    if (!employeeId) return null;
    if (state === 'loading') {
        return (
            <div className="hr-skeletons" aria-label="Memuat data lifecycle">
                {[0, 1, 2].map((i) => (
                    <Skeleton key={i} width="100%" height={44} index={i} />
                ))}
            </div>
        );
    }
    if (state === 'error' || !form) {
        return (
            <EmptyState
                title="Data lifecycle belum bisa dimuat"
                description={errorMsg || 'Endpoint lifecycle belum tersedia di server.'}
                actions={(
                    <Button label="Coba lagi" variant="secondary"
                        onClick={() => load()} />
                )}
            />
        );
    }

    return (
        <div className="lc-sections">
            {notice ? <div className="hr-decision" role="status">{notice}</div> : null}

            <form className="lc-form" onSubmit={save} noValidate>
                <h3>Identitas dasar</h3>
                <div className="lc-form-grid">
                    <TextField label="NIK (KTP)" value={form.nik}
                        inputMode="numeric" maxLength={16}
                        placeholder="16 digit angka"
                        onChange={(v) => set('nik', v)} />
                    <TextField label="Tempat lahir" value={form.birth_place}
                        onChange={(v) => set('birth_place', v)} />
                    <DateField label="Tanggal lahir" value={form.birth_date}
                        onChange={(v) => set('birth_date', v)} />
                    <SelectField label="Jenis kelamin" value={form.gender}
                        onChange={(v) => set('gender', v)} options={GENDERS} />
                    <SelectField label="Status perkawinan"
                        value={form.marital_status}
                        onChange={(v) => set('marital_status', v)}
                        options={MARITAL_STATUSES} />
                    <SelectField label="Agama" value={form.religion}
                        onChange={(v) => set('religion', v)} options={RELIGIONS} />
                </div>

                <h3>Kepegawaian</h3>
                <div className="lc-form-grid">
                    <DateField label="Tanggal masuk" value={form.join_date}
                        onChange={(v) => set('join_date', v)}
                        hint="Dasar perhitungan masa kerja." />
                    <SelectField label="Jenis hubungan kerja"
                        value={form.employment_type}
                        onChange={(v) => set('employment_type', v)}
                        options={EMPLOYMENT_TYPES} />
                    <DateField label="Mulai kontrak" value={form.contract_start}
                        onChange={(v) => set('contract_start', v)} />
                    <DateField label="Akhir kontrak" value={form.contract_end}
                        onChange={(v) => set('contract_end', v)} />
                    <DateField label="Akhir masa probation"
                        value={form.probation_end}
                        onChange={(v) => set('probation_end', v)} />
                    <DateField label="Tanggal resign" value={form.resign_date}
                        onChange={(v) => set('resign_date', v)} />
                    <SelectField label="Status kepegawaian"
                        value={form.employment_status}
                        onChange={(v) => set('employment_status', v)}
                        options={EMPLOYMENT_STATUSES} />
                </div>

                {formError ? (
                    <div className="error" role="alert">
                        {formError} Form tetap terbuka; perbaiki lalu kirim lagi.
                    </div>
                ) : null}
                <div className="row-actions">
                    <Button
                        label={saving ? 'Menyimpan...' : 'Simpan data lifecycle'}
                        variant="primary" type="submit" isLoading={saving} />
                </div>
            </form>

            <FamilySection
                employeeId={employeeId}
                family={family}
                onChanged={async (message) => {
                    setNotice(message); await load(true);
                }}
                onDelete={(item) => {
                    setDeleteError('');
                    setConfirmDelete({ kind: 'family', item });
                }}
            />
            <EducationSection
                employeeId={employeeId}
                education={education}
                onChanged={async (message) => {
                    setNotice(message); await load(true);
                }}
                onDelete={(item) => {
                    setDeleteError('');
                    setConfirmDelete({ kind: 'education', item });
                }}
            />
            <EventsSection
                employeeId={employeeId}
                events={events}
                onChanged={async (message) => {
                    setNotice(message); await load(true);
                }}
            />

            <Dialog
                isOpen={confirmDelete !== null}
                onOpenChange={(open) => {
                    if (!open && !deleting) setConfirmDelete(null);
                }}
                purpose="form"
                width="min(440px, calc(100vw - 24px))"
            >
                {confirmDelete ? (
                    <div className="hr-confirm">
                        <h2>{confirmDelete.kind === 'family'
                            ? 'Hapus anggota keluarga ini?'
                            : 'Hapus riwayat pendidikan ini?'}</h2>
                        <p>
                            {confirmDelete.kind === 'family'
                                ? `${confirmDelete.item.name ?? 'Anggota keluarga'} dihapus dari data keluarga ${employee.name}.`
                                : `${labelOf(EDUCATION_LEVELS, confirmDelete.item.level ?? confirmDelete.item.education_level)} ${confirmDelete.item.institution ?? confirmDelete.item.school_name ?? ''} dihapus dari data pendidikan ${employee.name}.`}
                        </p>
                        {deleteError ? (
                            <div className="error" role="alert">{deleteError}</div>
                        ) : null}
                        <div className="row-actions hr-confirm-actions">
                            <Button label="Batal" variant="ghost"
                                isDisabled={deleting}
                                onClick={() => setConfirmDelete(null)} />
                            <Button
                                label={deleting ? 'Menghapus...' : 'Ya, hapus'}
                                variant="destructive" isLoading={deleting}
                                onClick={runDelete} />
                        </div>
                    </div>
                ) : null}
            </Dialog>
        </div>
    );
}

function FamilySection({ employeeId, family, onChanged, onDelete }) {
    const [name, setName] = useState('');
    const [relation, setRelation] = useState(null);
    const [birthDate, setBirthDate] = useState('');
    const [occupation, setOccupation] = useState('');
    const [isDependent, setIsDependent] = useState(false);
    const [errors, setErrors] = useState({});
    const [serverError, setServerError] = useState('');
    const [busy, setBusy] = useState(false);

    const submit = async (e) => {
        e.preventDefault();
        if (busy) return;
        const errs = {};
        if (!name.trim()) errs.name = 'Nama anggota keluarga wajib diisi.';
        if (!relation) errs.relation = 'Hubungan keluarga wajib dipilih.';
        setErrors(errs);
        if (Object.keys(errs).length) return;
        setBusy(true);
        setServerError('');
        const result = await apiPost(
            `/api/admin/employees/${employeeId}/family`, {
                name: name.trim(),
                relation,
                birth_date: birthDate || null,
                occupation: occupation.trim(),
                is_dependent: isDependent,
            },
        );
        setBusy(false);
        if (!result.ok) {
            setServerError(result.message);
            return;
        }
        setName(''); setRelation(null); setBirthDate('');
        setOccupation(''); setIsDependent(false);
        await onChanged(result.message || 'Anggota keluarga ditambahkan.');
    };

    return (
        <section className="lc-subsection">
            <h3>Data keluarga</h3>
            {family.length === 0 ? (
                <p className="lc-note">Belum ada data keluarga tercatat.</p>
            ) : (
                <div className="hr-table-wrap">
                    <table>
                        <thead>
                            <tr>
                                <th>Nama</th><th>Hubungan</th>
                                <th>Tanggal lahir</th><th>Pekerjaan</th>
                                <th>Tanggungan</th><th>Aksi</th>
                            </tr>
                        </thead>
                        <tbody>
                            {family.map((item) => (
                                <tr key={item.id}>
                                    <td data-label="Nama">
                                        <strong>{item.name ?? '-'}</strong>
                                    </td>
                                    <td data-label="Hubungan">
                                        {labelOf(FAMILY_RELATIONS,
                                            item.relation ?? item.relationship)}
                                    </td>
                                    <td data-label="Tanggal lahir">
                                        {item.birth_date
                                            ? dateLabel(item.birth_date) : '-'}
                                    </td>
                                    <td data-label="Pekerjaan">
                                        {item.occupation ?? item.job ?? '-'}
                                    </td>
                                    <td data-label="Tanggungan">
                                        <Badge
                                            variant={boolValue(item.is_dependent ?? item.dependent) ? 'info' : 'neutral'}
                                            label={boolValue(item.is_dependent ?? item.dependent) ? 'Tanggungan' : 'Bukan tanggungan'}
                                        />
                                    </td>
                                    <td data-label="Aksi">
                                        <Button label="Hapus" variant="destructive"
                                            onClick={() => onDelete(item)} />
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            )}
            <form className="lc-form" onSubmit={submit} noValidate>
                <div className="lc-form-grid">
                    <TextField label="Nama anggota keluarga" required
                        value={name} onChange={setName} error={errors.name} />
                    <SelectField label="Hubungan" required value={relation}
                        onChange={setRelation} options={FAMILY_RELATIONS}
                        error={errors.relation} />
                    <DateField label="Tanggal lahir" value={birthDate}
                        onChange={setBirthDate} />
                    <TextField label="Pekerjaan" value={occupation}
                        onChange={setOccupation} />
                </div>
                <Switch label="Tanggungan karyawan"
                    description="Anggota keluarga yang ditanggung karyawan ini."
                    value={isDependent} onChange={setIsDependent} />
                {serverError ? (
                    <div className="error" role="alert">{serverError}</div>
                ) : null}
                <div className="row-actions">
                    <Button
                        label={busy ? 'Menambahkan...' : '+ Tambah keluarga'}
                        variant="secondary" type="submit" isLoading={busy} />
                </div>
            </form>
        </section>
    );
}

function EducationSection({ employeeId, education, onChanged, onDelete }) {
    const [level, setLevel] = useState(null);
    const [institution, setInstitution] = useState('');
    const [major, setMajor] = useState('');
    const [graduationYear, setGraduationYear] = useState(null);
    const [errors, setErrors] = useState({});
    const [serverError, setServerError] = useState('');
    const [busy, setBusy] = useState(false);

    const submit = async (e) => {
        e.preventDefault();
        if (busy) return;
        const errs = {};
        if (!level) errs.level = 'Jenjang pendidikan wajib dipilih.';
        if (!institution.trim()) errs.institution = 'Nama institusi wajib diisi.';
        const year = graduationYear === null || graduationYear === ''
            ? null : Number(graduationYear);
        if (year !== null
            && (Number.isNaN(year) || year < 1950
                || year > new Date().getFullYear() + 1)) {
            errs.graduationYear = 'Tahun lulus tidak wajar.';
        }
        setErrors(errs);
        if (Object.keys(errs).length) return;
        setBusy(true);
        setServerError('');
        const result = await apiPost(
            `/api/admin/employees/${employeeId}/education`, {
                level,
                institution: institution.trim(),
                major: major.trim(),
                graduation_year: year,
            },
        );
        setBusy(false);
        if (!result.ok) {
            setServerError(result.message);
            return;
        }
        setLevel(null); setInstitution(''); setMajor('');
        setGraduationYear(null);
        await onChanged(result.message || 'Riwayat pendidikan ditambahkan.');
    };

    return (
        <section className="lc-subsection">
            <h3>Pendidikan</h3>
            {education.length === 0 ? (
                <p className="lc-note">Belum ada riwayat pendidikan tercatat.</p>
            ) : (
                <div className="hr-table-wrap">
                    <table>
                        <thead>
                            <tr>
                                <th>Jenjang</th><th>Institusi</th>
                                <th>Jurusan</th><th>Tahun lulus</th><th>Aksi</th>
                            </tr>
                        </thead>
                        <tbody>
                            {education.map((item) => (
                                <tr key={item.id}>
                                    <td data-label="Jenjang">
                                        <strong>
                                            {labelOf(EDUCATION_LEVELS,
                                                item.level ?? item.education_level)}
                                        </strong>
                                    </td>
                                    <td data-label="Institusi">
                                        {item.institution ?? item.school_name ?? '-'}
                                    </td>
                                    <td data-label="Jurusan">
                                        {item.major ?? item.field ?? '-'}
                                    </td>
                                    <td data-label="Tahun lulus">
                                        {item.graduation_year ?? item.year ?? '-'}
                                    </td>
                                    <td data-label="Aksi">
                                        <Button label="Hapus" variant="destructive"
                                            onClick={() => onDelete(item)} />
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            )}
            <form className="lc-form" onSubmit={submit} noValidate>
                <div className="lc-form-grid">
                    <SelectField label="Jenjang" required value={level}
                        onChange={setLevel} options={EDUCATION_LEVELS}
                        error={errors.level} />
                    <TextField label="Institusi" required value={institution}
                        onChange={setInstitution} error={errors.institution}
                        placeholder="Nama sekolah / kampus" />
                    <TextField label="Jurusan" value={major} onChange={setMajor} />
                    <div className="field">
                        <NumberInput
                            label="Tahun lulus"
                            value={graduationYear}
                            min={1950}
                            max={new Date().getFullYear() + 1}
                            hasClear
                            placeholder={String(new Date().getFullYear())}
                            status={errors.graduationYear
                                ? { type: 'error', message: errors.graduationYear }
                                : undefined}
                            width="100%"
                            onChange={setGraduationYear}
                        />
                    </div>
                </div>
                {serverError ? (
                    <div className="error" role="alert">{serverError}</div>
                ) : null}
                <div className="row-actions">
                    <Button
                        label={busy ? 'Menambahkan...' : '+ Tambah pendidikan'}
                        variant="secondary" type="submit" isLoading={busy} />
                </div>
            </form>
        </section>
    );
}

function EventsSection({ employeeId, events, onChanged }) {
    const [eventType, setEventType] = useState(null);
    const [effectiveDate, setEffectiveDate] = useState('');
    const [fromValue, setFromValue] = useState('');
    const [toValue, setToValue] = useState('');
    const [note, setNote] = useState('');
    const [errors, setErrors] = useState({});
    const [serverError, setServerError] = useState('');
    const [busy, setBusy] = useState(false);

    const sorted = [...events].sort((a, b) => String(b.effective_date ?? '')
        .localeCompare(String(a.effective_date ?? '')));

    const submit = async (e) => {
        e.preventDefault();
        if (busy) return;
        const errs = {};
        if (!eventType) errs.eventType = 'Jenis peristiwa wajib dipilih.';
        if (!effectiveDate) errs.effectiveDate = 'Tanggal efektif wajib diisi.';
        setErrors(errs);
        if (Object.keys(errs).length) return;
        setBusy(true);
        setServerError('');
        const payload = {
            event_type: eventType,
            effective_date: effectiveDate,
        };
        if (fromValue.trim()) payload.from_value = fromValue.trim();
        if (toValue.trim()) payload.to_value = toValue.trim();
        if (note.trim()) payload.note = note.trim();
        const result = await apiPost(
            `/api/admin/employees/${employeeId}/lifecycle/events`, payload,
        );
        setBusy(false);
        if (!result.ok) {
            setServerError(result.message);
            return;
        }
        setEventType(null); setEffectiveDate('');
        setFromValue(''); setToValue(''); setNote('');
        await onChanged(result.message || 'Peristiwa lifecycle ditambahkan.');
    };

    return (
        <section className="lc-subsection">
            <h3>Riwayat lifecycle</h3>
            {sorted.length === 0 ? (
                <p className="lc-note">
                    Belum ada peristiwa tercatat. Tambahkan onboarding,
                    promosi, mutasi, dan peristiwa kepegawaian lainnya.
                </p>
            ) : (
                <ol className="lc-timeline">
                    {sorted.map((event) => (
                        <li key={event.id ?? `${event.event_type}-${event.effective_date}`}>
                            <div className="lc-timeline-dot" aria-hidden="true" />
                            <div>
                                <strong>{labelOf(EVENT_TYPES, event.event_type)}</strong>
                                <span className="lc-timeline-date">
                                    {event.effective_date
                                        ? dateLabel(event.effective_date) : ''}
                                </span>
                                {(event.from_value || event.to_value) ? (
                                    <div>
                                        {event.from_value ? `${event.from_value} ` : ''}
                                        {event.from_value && event.to_value ? '→ ' : ''}
                                        {event.to_value ?? ''}
                                    </div>
                                ) : null}
                                {event.note ? (
                                    <div className="lc-note">{event.note}</div>
                                ) : null}
                                {event.created_by_name ? (
                                    <div className="lc-note">
                                        Dicatat oleh {event.created_by_name}
                                        {event.created_by_position
                                            ? ` · ${event.created_by_position}` : ''}
                                        {event.created_by_employee_number
                                            ? ` · NIK ${event.created_by_employee_number}` : ''}
                                    </div>
                                ) : null}
                            </div>
                        </li>
                    ))}
                </ol>
            )}
            <form className="lc-form" onSubmit={submit} noValidate>
                <div className="lc-form-grid">
                    <SelectField label="Jenis peristiwa" required
                        value={eventType} onChange={setEventType}
                        options={EVENT_TYPES} error={errors.eventType} />
                    <DateField label="Tanggal efektif" required
                        value={effectiveDate} onChange={setEffectiveDate}
                        error={errors.effectiveDate} />
                    <TextField label="Dari" value={fromValue}
                        onChange={setFromValue}
                        placeholder="mis. Staf / Divisi lama" />
                    <TextField label="Menjadi" value={toValue}
                        onChange={setToValue}
                        placeholder="mis. Supervisor / Divisi baru" />
                </div>
                <div className="field">
                    <TextArea
                        label="Catatan"
                        rows={3}
                        value={note}
                        placeholder="Keterangan peristiwa (opsional)..."
                        width="100%"
                        onChange={setNote}
                    />
                </div>
                {serverError ? (
                    <div className="error" role="alert">{serverError}</div>
                ) : null}
                <div className="row-actions">
                    <Button
                        label={busy ? 'Menambahkan...' : '+ Tambah peristiwa'}
                        variant="secondary" type="submit" isLoading={busy} />
                </div>
            </form>
        </section>
    );
}
