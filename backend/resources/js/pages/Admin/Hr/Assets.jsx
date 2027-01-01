import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

const STATUSES = [
    ['available', 'Tersedia'], ['borrowed', 'Dipinjam'],
    ['maintenance', 'Perawatan'], ['retired', 'Pensiun/rusak'],
];
const CONDITIONS = [
    ['baik', 'Baik'], ['rusak_ringan', 'Rusak ringan'],
    ['rusak_berat', 'Rusak berat'], ['hilang', 'Hilang'],
];
const MANAGER_UP = ['owner', 'hr', 'manager'];
// Kategori umum aset; nilai lama di luar daftar tetap ditambahkan
// mesin form sebagai opsi saat edit. Daftar terpusat categories
// (grup assets) dipakai bila server menyediakannya.
const CATEGORIES = [
    ['umum', 'Umum'], ['elektronik', 'Elektronik'],
    ['kendaraan', 'Kendaraan'], ['furnitur', 'Furnitur'],
    ['peralatan', 'Peralatan'], ['lainnya', 'Lainnya'],
];

// Daftar aset lama tidak menggabungkan peminjaman aktif; panel
// menggabungkannya dari GET /api/asset-loans agar kolom peminjam/
// jatuh tempo nyata (fallback data lama; nama pendamping baru
// borrower_name dari server tetap diutamakan bila ada).
async function enrichAssets(rows, api) {
    const { res, body } = await api('/api/asset-loans');
    if (!res.ok) return rows;
    const loans = body?.loans ?? body?.asset_loans ?? [];
    const active = new Map();
    const latest = new Map();
    loans.forEach((loan) => {
        if (!latest.has(loan.asset_id)) latest.set(loan.asset_id, loan);
        if (!loan.returned_at && loan.status !== 'returned') {
            active.set(loan.asset_id, loan);
        }
    });
    return rows.map((row) => {
        const loan = active.get(row.id) ?? latest.get(row.id);
        if (!loan) return row;
        const isActive = active.has(row.id);
        return {
            ...row,
            borrower_name: row.borrower_name
                ?? loan.borrower_name ?? loan.employee_name,
            active_loan_id: isActive
                ? (row.active_loan_id ?? loan.active_loan_id ?? loan.id)
                : row.active_loan_id,
            due_at: loan.due_at,
            borrowed_at: loan.borrowed_at,
            returned_at: loan.returned_at,
            overdue: loan.overdue,
            handover_url: loan.attachment_url,
            handover_name: loan.attachment_name,
            handover_mime: loan.attachment_mime,
            handover_size: loan.attachment_size,
            return_attachment_url: loan.return_attachment_url,
            return_attachment_name: loan.return_attachment_name,
            return_attachment_mime: loan.return_attachment_mime,
            return_attachment_size: loan.return_attachment_size,
        };
    });
}

export default function Assets() {
    return (
        <HrResourcePage
            resource="assets"
            title="Aset"
            sub="Inventaris perusahaan: kategori, nomor seri, kondisi, lokasi, peminjaman, dan pengembalian."
            statuses={STATUSES}
            createRoles={MANAGER_UP}
            editRoles={MANAGER_UP}
            deleteRoles={['owner', 'hr']}
            enrichRows={enrichAssets}
            filters={[
                { param: 'category', label: 'Kategori', type: 'select', options: CATEGORIES,
                  optionsKey: 'categories', optionsGroup: 'assets' },
                { param: 'borrower_id', label: 'Peminjam', type: 'employee' },
            ]}
            columns={[
                { key: ['asset_name', 'name'], label: 'Aset' },
                { key: 'code', label: 'Kode' },
                { key: 'serial_number', label: 'Nomor seri' },
                { key: 'category', label: 'Kategori',
                  render: (row, v) => row.category_label
                      ?? CATEGORIES.find(([c]) => c === v)?.[1] ?? v ?? '-' },
                { key: 'condition', label: 'Kondisi',
                  render: (row, v) => CONDITIONS.find(([c]) => c === v)?.[1] ?? v ?? '-' },
                { key: 'location', label: 'Lokasi' },
                { key: 'borrower_name', label: 'Dipinjam oleh', type: 'person' },
                { key: 'due_at', label: 'Jatuh tempo kembali', type: 'date' },
                { key: 'handover', label: 'Bukti serah terima',
                  type: 'attachment', attachmentPrefix: 'handover' },
                { key: 'return_attachment', label: 'Bukti pengembalian',
                  type: 'attachment', attachmentPrefix: 'return_attachment' },
                { key: 'attachment', label: 'Foto/lampiran', type: 'attachment' },
                { key: 'status', label: 'Status', type: 'status' },
            ]}
            fields={[
                { name: 'name', label: 'Nama aset', required: true, placeholder: 'mis. Laptop Lenovo ThinkPad' },
                { name: 'code', label: 'Kode inventaris', placeholder: 'mis. AST-001',
                  hint: 'Kosongkan saat membuat: server membuat kode otomatis.' },
                { name: 'category', label: 'Kategori', type: 'select',
                  options: CATEGORIES, optionsKey: 'categories',
                  optionsGroup: 'assets' },
                { name: 'serial_number', label: 'Nomor seri' },
                { name: 'condition', label: 'Kondisi', type: 'select',
                  segmented: true, options: CONDITIONS,
                  optionsKey: 'asset_conditions', default: 'baik' },
                { name: 'location', label: 'Lokasi', placeholder: 'mis. Ruang IT lantai 2' },
                { name: 'notes', label: 'Catatan', type: 'textarea', rows: 3 },
                // Status awal selalu "available" di backend; status
                // hanya bisa diubah lewat edit/aksi peminjaman.
                { name: 'status', label: 'Status', type: 'select', options: STATUSES,
                  optionsKey: 'statuses', optionsGroup: 'assets',
                  default: 'available', modes: ['edit'] },
                { name: 'attachment', label: 'Foto / lampiran aset', type: 'file',
                  purpose: 'asset', accept: '.pdf,.jpg,.jpeg,.png,.webp' },
            ]}
            extraActions={[
                { action: 'loan', label: 'Pinjamkan', variant: 'primary', roles: MANAGER_UP,
                  when: (row) => row.status === 'available',
                  confirm: 'Pilih karyawan peminjam. Aset tercatat dipinjam karyawan tersebut, bukan admin.',
                  confirmTitle: 'Pinjamkan aset ini?', success: 'Aset dipinjamkan.',
                  hideNote: true,
                  actionFields: [
                      { name: 'user_id', label: 'Karyawan peminjam', type: 'employee',
                        required: true },
                      { name: 'borrowed_at', label: 'Tanggal pinjam', type: 'date' },
                      { name: 'due_at', label: 'Tanggal kembali (jatuh tempo)',
                        type: 'date', required: true,
                        validate: (v, values) => (v && values.borrowed_at
                            && v < values.borrowed_at
                            ? 'Tanggal kembali tidak boleh sebelum tanggal pinjam.'
                            : null) },
                      { name: 'condition', label: 'Kondisi saat dipinjamkan',
                        type: 'select', segmented: true, options: CONDITIONS,
                        optionsKey: 'asset_conditions', default: 'baik' },
                      { name: 'notes', label: 'Catatan peminjaman', type: 'textarea', rows: 2 },
                      { name: 'attachment', label: 'Lampiran serah terima',
                        type: 'file', purpose: 'asset-loan', noPrefill: true,
                        accept: '.pdf,.jpg,.jpeg,.png,.webp' },
                  ] },
                { action: 'return', label: 'Kembalikan', roles: MANAGER_UP,
                  when: (row) => row.status === 'borrowed',
                  confirm: 'Aset ditandai kembali dan tersedia lagi. Periksa kondisi fisiknya.',
                  confirmTitle: 'Terima pengembalian aset?', success: 'Aset kembali.',
                  actionFields: [
                      { name: 'returned_at', label: 'Tanggal kembali', type: 'date' },
                      { name: 'condition', label: 'Kondisi saat kembali',
                        type: 'select', segmented: true, options: CONDITIONS,
                        optionsKey: 'asset_conditions', default: 'baik' },
                      { name: 'note', label: 'Catatan pengembalian',
                        type: 'textarea', rows: 2 },
                      { name: 'return_attachment',
                        label: 'Bukti pengembalian (opsional)',
                        type: 'file', purpose: 'asset-loan',
                        payloadPrefix: 'return_attachment', noPrefill: true,
                        accept: '.pdf,.jpg,.jpeg,.png,.webp',
                        hint: 'Terpisah dari bukti serah terima peminjaman.' },
                  ] },
                { action: 'maintenance', label: 'Ke perawatan', roles: MANAGER_UP,
                  when: (row) => row.status === 'available', success: 'Aset masuk perawatan.' },
            ]}
        />
    );
}
