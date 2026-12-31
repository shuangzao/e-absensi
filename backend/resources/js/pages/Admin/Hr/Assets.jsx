import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

const STATUSES = [
    ['available', 'Tersedia'], ['borrowed', 'Dipinjam'],
    ['maintenance', 'Perawatan'], ['retired', 'Pensiun/rusak'],
];
const CONDITIONS = [['baik', 'Baik'], ['cukup', 'Cukup'], ['rusak', 'Rusak']];
const MANAGER_UP = ['owner', 'hr', 'manager'];
// Kategori umum aset; nilai lama di luar daftar (kategori bebas
// sebelumnya) tetap ditambahkan mesin form sebagai opsi saat edit.
const CATEGORIES = [
    ['Elektronik', 'Elektronik'], ['Peralatan IT', 'Peralatan IT'],
    ['Kendaraan', 'Kendaraan'], ['Perabotan', 'Perabotan'],
    ['Peralatan kantor', 'Peralatan kantor'],
    ['Mesin & peralatan', 'Mesin & peralatan'],
    ['Perlengkapan', 'Perlengkapan'], ['Lainnya', 'Lainnya'],
];

// assets_list backend tidak menggabungkan peminjaman aktif; panel
// menggabungkannya dari GET /api/asset-loans (manager/HR/owner melihat
// semua pinjaman) agar kolom peminjam/jatuh tempo nyata.
async function enrichAssets(rows, api) {
    const { res, body } = await api('/api/asset-loans');
    if (!res.ok) return rows;
    const active = new Map();
    (body?.loans ?? [])
        .filter((loan) => !loan.returned_at)
        .forEach((loan) => active.set(loan.asset_id, loan));
    return rows.map((row) => {
        const loan = active.get(row.id);
        return loan ? {
            ...row,
            borrower_name: loan.employee_name,
            borrower_id: loan.user_id,
            due_at: loan.due_at,
            borrowed_at: loan.borrowed_at,
        } : row;
    });
}

export default function Assets() {
    return (
        <HrResourcePage
            resource="assets"
            title="Aset"
            sub="Inventaris perusahaan: peminjaman, pengembalian, kondisi, dan nomor seri."
            statuses={STATUSES}
            createRoles={MANAGER_UP}
            editRoles={MANAGER_UP}
            deleteRoles={['owner', 'hr']}
            enrichRows={enrichAssets}
            columns={[
                { key: 'name', label: 'Aset' },
                { key: 'code', label: 'Kode' },
                { key: 'serial_number', label: 'Nomor seri' },
                { key: 'category', label: 'Kategori' },
                { key: 'condition', label: 'Kondisi',
                  render: (row, v) => CONDITIONS.find(([c]) => c === v)?.[1] ?? v ?? '-' },
                { key: 'borrower_name', label: 'Dipinjam oleh' },
                { key: 'due_at', label: 'Jatuh tempo kembali', type: 'date' },
                { key: 'status', label: 'Status', type: 'status' },
            ]}
            fields={[
                { name: 'name', label: 'Nama aset', required: true, placeholder: 'mis. Laptop Lenovo ThinkPad' },
                { name: 'code', label: 'Kode inventaris', placeholder: 'mis. AST-001',
                  hint: 'Kosongkan saat membuat: server membuat kode otomatis.' },
                { name: 'serial_number', label: 'Nomor seri' },
                { name: 'category', label: 'Kategori', type: 'select', options: CATEGORIES },
                { name: 'condition', label: 'Kondisi', type: 'select', options: CONDITIONS, default: 'baik' },
                { name: 'notes', label: 'Catatan', type: 'textarea', rows: 3 },
                // Status awal selalu "available" di backend; status
                // hanya bisa diubah lewat edit/aksi peminjaman.
                { name: 'status', label: 'Status', type: 'select', options: STATUSES,
                  default: 'available', modes: ['edit'] },
            ]}
            extraActions={[
                { action: 'loan', label: 'Pinjamkan', variant: 'primary', roles: MANAGER_UP,
                  when: (row) => row.status === 'available',
                  confirm: 'Pilih karyawan peminjam. Aset tercatat dipinjam karyawan tersebut, bukan admin.',
                  confirmTitle: 'Pinjamkan aset ini?', success: 'Aset dipinjamkan.',
                  hideNote: true,
                  actionFields: [
                      { name: 'user_id', label: 'Karyawan peminjam', type: 'employee',
                        required: true, emptyLabel: '— pilih peminjam —' },
                      { name: 'due_at', label: 'Jatuh tempo kembali', type: 'date' },
                      { name: 'notes', label: 'Catatan peminjaman', type: 'textarea', rows: 2 },
                  ] },
                { action: 'return', label: 'Kembalikan', roles: MANAGER_UP,
                  when: (row) => row.status === 'borrowed',
                  confirm: 'Aset ditandai kembali dan tersedia lagi. Periksa kondisi fisiknya.',
                  confirmTitle: 'Terima pengembalian aset?', success: 'Aset kembali.' },
                { action: 'maintenance', label: 'Ke perawatan', roles: MANAGER_UP,
                  when: (row) => row.status === 'available', success: 'Aset masuk perawatan.' },
            ]}
        />
    );
}
