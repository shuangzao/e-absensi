import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

const STATUSES = [
    ['available', 'Tersedia'], ['borrowed', 'Dipinjam'],
    ['maintenance', 'Perawatan'], ['retired', 'Pensiun/rusak'],
];
const CONDITIONS = [['baik', 'Baik'], ['cukup', 'Cukup'], ['rusak', 'Rusak']];

export default function Assets() {
    return (
        <HrResourcePage
            resource="assets"
            title="Aset"
            sub="Inventaris perusahaan: peminjaman, pengembalian, kondisi, dan nomor seri."
            statuses={STATUSES}
            columns={[
                { key: 'name', label: 'Aset' },
                { key: 'code', label: 'Kode' },
                { key: 'serial_number', label: 'Nomor seri' },
                { key: 'category', label: 'Kategori' },
                { key: 'condition', label: 'Kondisi',
                  render: (row, v) => CONDITIONS.find(([c]) => c === v)?.[1] ?? v ?? '-' },
                { key: ['borrower_name', 'holder_name', 'user_name'], label: 'Dipinjam oleh' },
                { key: ['due_at', 'return_due_at'], label: 'Jatuh tempo kembali', type: 'date' },
                { key: 'status', label: 'Status', type: 'status' },
            ]}
            fields={[
                { name: 'name', label: 'Nama aset', required: true, placeholder: 'mis. Laptop Lenovo ThinkPad' },
                { name: 'code', label: 'Kode inventaris', placeholder: 'mis. AST-001' },
                { name: 'serial_number', label: 'Nomor seri' },
                { name: 'category', label: 'Kategori', placeholder: 'mis. Elektronik' },
                { name: 'condition', label: 'Kondisi', type: 'select', options: CONDITIONS, default: 'baik' },
                { name: 'notes', label: 'Catatan', type: 'textarea', rows: 3 },
                { name: 'status', label: 'Status', type: 'select', options: STATUSES, default: 'available' },
            ]}
            extraActions={[
                { action: 'loan', label: 'Pinjamkan', variant: 'primary',
                  when: (row) => row.status === 'available',
                  confirm: 'Isi catatan dengan ID/nama karyawan peminjam bila backend membutuhkannya, lalu konfirmasi.',
                  confirmTitle: 'Pinjamkan aset ini?', success: 'Aset dipinjamkan.' },
                { action: 'return', label: 'Kembalikan',
                  when: (row) => row.status === 'borrowed',
                  confirm: 'Aset ditandai kembali dan tersedia lagi. Periksa kondisi fisiknya.',
                  confirmTitle: 'Terima pengembalian aset?', success: 'Aset kembali.' },
                { action: 'maintenance', label: 'Ke perawatan',
                  when: (row) => row.status === 'available', success: 'Aset masuk perawatan.' },
            ]}
        />
    );
}
