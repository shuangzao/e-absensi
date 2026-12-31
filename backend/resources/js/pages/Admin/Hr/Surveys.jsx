import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

const STATUSES = [['draft', 'Draf'], ['active', 'Aktif'], ['closed', 'Ditutup']];

function questionCount(row) {
    if (Array.isArray(row.questions)) return row.questions.length;
    if (typeof row.questions_json === 'string') {
        try { return JSON.parse(row.questions_json).length; } catch { return '-'; }
    }
    return row.question_count ?? '-';
}

export default function Surveys() {
    return (
        <HrResourcePage
            resource="surveys"
            title="Survei"
            sub="Survei karyawan: pertanyaan, anonimitas, masa aktif, dan jumlah respons."
            statuses={STATUSES}
            columns={[
                { key: 'title', label: 'Survei' },
                { key: 'anonymous', label: 'Anonim', type: 'bool' },
                { key: 'questions', label: 'Pertanyaan', render: (row) => questionCount(row) },
                { key: ['response_count', 'responses_count', 'answers_count'], label: 'Respons' },
                { key: ['starts_at', 'start_date'], label: 'Mulai', type: 'datetime' },
                { key: ['ends_at', 'end_date'], label: 'Berakhir', type: 'datetime' },
                { key: 'status', label: 'Status', type: 'status' },
            ]}
            fields={[
                { name: 'title', label: 'Judul survei', required: true },
                { name: 'description', label: 'Deskripsi', type: 'textarea', rows: 3 },
                { name: 'questions', label: 'Pertanyaan', type: 'questions', rows: 6, required: true,
                  hint: 'Satu pertanyaan per baris.' },
                { name: 'anonymous', label: 'Respons anonim', type: 'checkbox' },
                { name: 'starts_at', label: 'Mulai', type: 'datetime-local' },
                { name: 'ends_at', label: 'Berakhir', type: 'datetime-local' },
                { name: 'status', label: 'Status', type: 'select', options: STATUSES, default: 'draft' },
            ]}
            extraActions={[
                { action: 'activate', label: 'Aktifkan', variant: 'primary',
                  when: (row) => row.status === 'draft',
                  confirm: 'Survei aktif dan karyawan bisa mengisi.',
                  confirmTitle: 'Aktifkan survei?', success: 'Survei aktif.' },
                { action: 'close', label: 'Tutup', when: (row) => row.status === 'active',
                  confirm: 'Survei ditutup; respons yang masuk tetap tersimpan.',
                  confirmTitle: 'Tutup survei?', success: 'Survei ditutup.' },
            ]}
            detailExtra={(row) => {
                let qs = row.questions;
                if (!Array.isArray(qs) && typeof row.questions_json === 'string') {
                    try { qs = JSON.parse(row.questions_json); } catch { qs = null; }
                }
                if (!Array.isArray(qs) || !qs.length) return null;
                return (
                    <div className="hr-body">
                        <strong>Pertanyaan</strong>
                        <ol>{qs.map((q, i) => <li key={i}>{typeof q === 'string' ? q : q.text ?? JSON.stringify(q)}</li>)}</ol>
                    </div>
                );
            }}
        />
    );
}
