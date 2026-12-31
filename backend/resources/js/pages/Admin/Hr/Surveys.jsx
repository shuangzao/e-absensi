import { useEffect, useState } from 'react';
import HrResourcePage, { AttachmentBlock } from '../../../components/hr/HrResourcePage.jsx';
import { useCurrentUser } from '../../../layouts/AdminLayout.jsx';

const STATUSES = [['draft', 'Draf'], ['active', 'Aktif'], ['closed', 'Ditutup']];
const MANAGER_UP = ['owner', 'hr', 'manager'];

function questionCount(row) {
    if (Array.isArray(row.questions)) return row.questions.length;
    if (typeof row.questions_json === 'string') {
        try { return JSON.parse(row.questions_json).length; } catch { return '-'; }
    }
    return row.question_count ?? '-';
}

const QUESTION_TYPE_LABELS = {
    text: 'Teks bebas', choice: 'Pilihan tunggal',
    multiple_choice: 'Pilihan ganda', multiple: 'Pilihan ganda',
    scale: 'Skala', rating: 'Rating', yes_no: 'Ya/Tidak',
};

function answerText(value) {
    if (value === null || value === undefined || value === '') return '-';
    if (Array.isArray(value)) return value.map(answerText).join(', ');
    if (typeof value === 'boolean') return value ? 'Ya' : 'Tidak';
    if (typeof value === 'object') {
        return value.text ?? value.label ?? value.value ?? '-';
    }
    return String(value);
}

// Respons survei (owner/HR): jawaban per pertanyaan + lampiran
// respons. Anonim: server sudah mengosongkan identitas dan panel
// menampilkan "Anonim" — nama/ID pengisi tidak pernah dirender.
function SurveyResponses({ row }) {
    const { role } = useCurrentUser();
    const [state, setState] = useState({ status: 'loading', items: [], error: '' });
    const canView = role === 'owner' || role === 'hr';
    useEffect(() => {
        if (!canView || !row?.id) return undefined;
        let alive = true;
        fetch(`/api/surveys/${row.id}/responses`, {
            credentials: 'same-origin',
            headers: { Accept: 'application/json', 'X-Requested-With': 'XMLHttpRequest' },
        }).then(async (res) => {
            const body = await res.json().catch(() => null);
            if (!alive) return;
            if (!res.ok) {
                setState({ status: 'error', items: [],
                           error: body?.message ?? `Server menjawab ${res.status}.` });
                return;
            }
            setState({ status: 'ready',
                       items: body?.responses ?? body?.data ?? [], error: '' });
        }).catch(() => {
            if (alive) {
                setState({ status: 'error', items: [],
                           error: 'Tidak bisa menghubungi server.' });
            }
        });
        return () => { alive = false; };
    }, [canView, row?.id]);

    if (!canView) {
        return (
            <div className="hr-body">
                <strong>Respons</strong>
                <p>Rincian respons hanya bisa dibuka owner/HR.</p>
            </div>
        );
    }
    const questions = Array.isArray(row.questions) ? row.questions : [];
    return (
        <div className="hr-body">
            <strong>Respons ({state.items.length})</strong>
            {state.status === 'loading' ? <p>Memuat respons…</p> : null}
            {state.status === 'error' ? (
                <p role="alert">Respons gagal dimuat: {state.error}</p>
            ) : null}
            {state.status === 'ready' && state.items.length === 0 ? (
                <p>Belum ada respons masuk.</p>
            ) : null}
            <ol>
                {state.items.map((resp, i) => {
                    const answers = Array.isArray(resp.answers)
                        ? resp.answers
                        : (resp.answers && typeof resp.answers === 'object'
                            ? Object.values(resp.answers) : []);
                    const anonymous = resp.anonymous === true
                        || resp.is_anonymous === true || row.anonymous === true;
                    return (
                        <li key={resp.id ?? i}>
                            <strong>
                                {anonymous ? 'Anonim'
                                    : (resp.employee_name ?? 'Karyawan')}
                            </strong>
                            {resp.created_at ? (
                                <small> · {String(resp.created_at).slice(0, 16).replace('T', ' ')}</small>
                            ) : null}
                            <ul>
                                {answers.map((answer, ai) => (
                                    <li key={ai}>
                                        {questions[ai]?.text ?? questions[ai]?.question
                                            ?? `Pertanyaan ${ai + 1}`}:{' '}
                                        {answerText(
                                            answer && typeof answer === 'object'
                                                && !Array.isArray(answer)
                                                ? (answer.answer ?? answer.value ?? answer)
                                                : answer)}
                                    </li>
                                ))}
                            </ul>
                            <AttachmentBlock row={resp} />
                        </li>
                    );
                })}
            </ol>
        </div>
    );
}

export default function Surveys() {
    return (
        <HrResourcePage
            resource="surveys"
            title="Survei"
            sub="Survei karyawan: pertanyaan & opsi, anonimitas, masa aktif, lampiran, dan jumlah respons."
            statuses={STATUSES}
            createRoles={MANAGER_UP}
            editRoles={MANAGER_UP}
            deleteRoles={['owner', 'hr']}
            columns={[
                { key: 'title', label: 'Survei' },
                { key: 'anonymous', label: 'Anonim', type: 'bool' },
                { key: 'questions', label: 'Pertanyaan', render: (row) => questionCount(row) },
                { key: 'response_count', label: 'Respons' },
                { key: 'starts_at', label: 'Mulai', type: 'datetime' },
                { key: 'ends_at', label: 'Berakhir', type: 'datetime' },
                { key: 'attachment', label: 'Lampiran', type: 'attachment' },
                { key: 'status', label: 'Status', type: 'status' },
            ]}
            fields={[
                { name: 'title', label: 'Judul survei', required: true },
                { name: 'description', label: 'Deskripsi', type: 'textarea', rows: 3 },
                // Editor interaktif: pertanyaan, tipe jawaban, dan
                // opsi pilihan ganda diedit per kartu, bukan teks
                // mentah/JSON. Tipe kanonik: text/choice/
                // multiple_choice/scale/rating/yes_no.
                { name: 'questions', label: 'Pertanyaan & opsi', type: 'questions',
                  required: true,
                  hint: 'Maksimal 100 pertanyaan. Pilihan tunggal/ganda butuh opsi (1-20).' },
                { name: 'anonymous', label: 'Respons anonim', type: 'switch',
                  hint: 'Nama pengisi tidak ditampilkan pada respons.' },
                { name: 'starts_at', label: 'Mulai', type: 'datetime-local',
                  validate: (v, values) => (v && values.ends_at && v > values.ends_at
                      ? 'Tanggal mulai tidak boleh sesudah tanggal berakhir.' : null) },
                { name: 'ends_at', label: 'Selesai / berakhir', type: 'datetime-local' },
                { name: 'status', label: 'Status', type: 'select', segmented: true,
                  options: STATUSES, optionsKey: 'statuses',
                  optionsGroup: 'surveys', default: 'draft' },
                { name: 'attachment', label: 'Lampiran survei', type: 'file',
                  purpose: 'survey' },
            ]}
            extraActions={[
                { action: 'activate', label: 'Aktifkan', variant: 'primary', roles: MANAGER_UP,
                  when: (row) => row.status === 'draft',
                  confirm: 'Survei aktif dan karyawan bisa mengisi.',
                  confirmTitle: 'Aktifkan survei?', success: 'Survei aktif.' },
                { action: 'close', label: 'Tutup', roles: MANAGER_UP,
                  when: (row) => row.status === 'active',
                  confirm: 'Survei ditutup; respons yang masuk tetap tersimpan.',
                  confirmTitle: 'Tutup survei?', success: 'Survei ditutup.' },
            ]}
            detailExtra={(row) => {
                let qs = row.questions;
                if (!Array.isArray(qs) && typeof row.questions_json === 'string') {
                    try { qs = JSON.parse(row.questions_json); } catch { qs = null; }
                }
                return (
                    <>
                        {Array.isArray(qs) && qs.length ? (
                            <div className="hr-body">
                                <strong>Pertanyaan</strong>
                                <ol>{qs.map((q, i) => (
                                    <li key={i}>
                                        {typeof q === 'string' ? q : q.text ?? q.question ?? '-'}
                                        {q && typeof q === 'object' && q.type ? (
                                            <small> ({QUESTION_TYPE_LABELS[q.type] ?? q.type}
                                                {Array.isArray(q.options) && q.options.length
                                                    ? `: ${q.options.join(', ')}` : ''})</small>
                                        ) : null}
                                    </li>
                                ))}</ol>
                            </div>
                        ) : null}
                        <SurveyResponses row={row} />
                    </>
                );
            }}
        />
    );
}
