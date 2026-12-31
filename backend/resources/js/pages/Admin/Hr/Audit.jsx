import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

const ACTIONS = [
    ['create', 'Buat'], ['update', 'Ubah'], ['delete', 'Hapus'],
    ['approve', 'Setujui'], ['reject', 'Tolak'], ['login', 'Masuk'],
    ['export', 'Ekspor'], ['pay', 'Bayar'],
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
                { key: 'action', label: 'Aksi',
                  render: (row, v) => ACTIONS.find(([a]) => a === v)?.[1] ?? v ?? '-' },
                { key: 'entity_type', label: 'Jenis data' },
                { key: 'entity_id', label: 'ID data' },
                { key: ['note', 'description'], label: 'Catatan' },
            ]}
            detailExtra={(row) => {
                let meta = row.metadata;
                if (!meta && typeof row.metadata_json === 'string') {
                    try { meta = JSON.parse(row.metadata_json); } catch { meta = row.metadata_json; }
                }
                if (!meta) return null;
                return (
                    <div className="hr-body">
                        <strong>Metadata</strong>
                        <pre className="hr-pre">{typeof meta === 'string' ? meta : JSON.stringify(meta, null, 2)}</pre>
                    </div>
                );
            }}
            summary={(rows) => (rows.length ? (
                <p className="hr-summary">
                    Menampilkan jejak audit halaman ini. Gunakan pencarian untuk nama pelaku,
                    jenis data, atau kata kunci; filter di atas menyaring jenis aksi.
                </p>
            ) : null)}
        />
    );
}
