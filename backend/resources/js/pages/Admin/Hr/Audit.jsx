import HrResourcePage, { detailEntries } from '../../../components/hr/HrResourcePage.jsx';

// Nilai aksi nyata dari audit() backend: "approval.wfh" dst. Filter
// backend mencocokkan awalan, jadi opsi grup di bawah menyaring semua
// aksi berawalan sama.
const ACTIONS = [
    ['approval', 'Persetujuan'], ['division', 'Divisi'],
    ['announcement', 'Pengumuman'], ['document', 'Dokumen'],
    ['reimbursement', 'Reimbursement'], ['asset', 'Aset'],
    ['survey', 'Survei'], ['payslip', 'Slip gaji'],
    ['task', 'Tugas'], ['employee', 'Karyawan'],
    ['scheduler', 'Scheduler'], ['system', 'Sistem'],
];

export default function Audit() {
    return (
        <HrResourcePage
            resource="audit"
            title="Audit"
            sub="Jejak audit hanya-baca: siapa melakukan apa, pada data mana, dan kapan."
            readOnly
            canCreate={false}
            canEdit={false}
            canDelete={false}
            statuses={ACTIONS}
            filterParam="action"
            filterLabel="Aksi"
            columns={[
                { key: 'created_at', label: 'Waktu', type: 'datetime' },
                { key: ['actor_name', 'user_name'], label: 'Pelaku' },
                { key: 'actor_position', label: 'Jabatan' },
                { key: 'action', label: 'Aksi' },
                { key: 'decision_label', label: 'Keputusan' },
                { key: 'entity_type', label: 'Jenis data' },
                { key: ['note', 'description'], label: 'Catatan' },
            ]}
            detailExtra={(row) => {
                // Metadata dirender manusiawi, bukan JSON mentah:
                // detailEntries melewati null/kosong/false, semua
                // *_id (nama pasangannya yang tampil, mis.
                // assignee_name/division_name dari backend), *_json,
                // dan menerjemahkan label + nilai peran/status.
                let meta = row.metadata;
                if (!meta && typeof row.metadata_json === 'string') {
                    try { meta = JSON.parse(row.metadata_json); } catch { meta = null; }
                }
                const entries = detailEntries(meta);
                if (!entries.length) return null;
                return (
                    <div className="hr-body">
                        <strong>Rincian perubahan</strong>
                        <dl className="hr-detail hr-detail-meta">
                            {entries.map((e) => (
                                <div key={e.key}><dt>{e.label}</dt><dd>{e.value}</dd></div>
                            ))}
                        </dl>
                    </div>
                );
            }}
        />
    );
}
