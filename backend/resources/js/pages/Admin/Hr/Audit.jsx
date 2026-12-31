import HrResourcePage, { detailEntries } from '../../../components/hr/HrResourcePage.jsx';

// Filter aksi mencocokkan awalan di server. Filter tambahan:
// aktor (picker karyawan), jenis data, rentang tanggal — semua
// terkirim ke server. Detail manusiawi: nama pendamping tampil,
// *_id/metadata_json mentah tidak pernah tampil.
const ACTIONS = [
    ['approval', 'Persetujuan'], ['division', 'Divisi'],
    ['announcement', 'Pengumuman'], ['document', 'Dokumen'],
    ['reimbursement', 'Reimbursement'], ['asset', 'Aset'],
    ['survey', 'Survei'], ['payslip', 'Slip gaji'],
    ['task', 'Tugas'], ['progress', 'Progress tugas'],
    ['employee', 'Karyawan'], ['wfh', 'WFH'],
    ['scheduler', 'Scheduler'], ['system', 'Sistem'],
];
const ENTITIES = [
    ['task', 'Tugas'], ['progress', 'Progress tugas'],
    ['division', 'Divisi'], ['announcement', 'Pengumuman'],
    ['document', 'Dokumen'], ['reimbursement', 'Reimbursement'],
    ['asset', 'Aset'], ['survey', 'Survei'], ['payslip', 'Slip gaji'],
    ['employee', 'Karyawan'], ['wfh', 'WFH'], ['office', 'Kantor'],
    ['shift', 'Shift'], ['holiday', 'Hari libur'],
    ['leave', 'Cuti/izin'], ['overtime', 'Lembur'],
];

export default function Audit() {
    return (
        <HrResourcePage
            resource="audit"
            title="Audit"
            sub="Jejak audit hanya-baca: siapa melakukan apa, pada data mana, dan kapan. Saring per aktor, aksi, jenis data, dan tanggal."
            readOnly
            canCreate={false}
            canEdit={false}
            canDelete={false}
            statuses={ACTIONS}
            filterParam="action"
            filterLabel="Aksi"
            filters={[
                { param: 'actor_id', label: 'Aktor', type: 'employee' },
                { param: 'entity_type', label: 'Jenis data', type: 'select', options: ENTITIES },
                { param: 'date_range', label: 'Rentang tanggal', type: 'daterange',
                  startParam: 'date_from', endParam: 'date_to' },
            ]}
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
                // *_id (nama pasangannya yang tampil), *_json, dan
                // menerjemahkan label + nilai peran/status.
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
