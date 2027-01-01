import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

// Status: pending/disetujui/ditolak/paid. Klaim karyawan dari
// aplikasi; owner/HR juga bisa membuat/mengubah atas nama karyawan
// (picker), atasan menyetujui, pembayaran hanya owner/HR.
const STATUSES = [
    ['pending', 'Menunggu'], ['disetujui', 'Disetujui'],
    ['ditolak', 'Ditolak'], ['paid', 'Sudah dibayar'],
];
const CATEGORIES = [
    ['umum', 'Umum'], ['transportasi', 'Transportasi'], ['makan', 'Makan'],
    ['akomodasi', 'Akomodasi'], ['kesehatan', 'Kesehatan'],
    ['komunikasi', 'Komunikasi'], ['perlengkapan', 'Perlengkapan'],
    ['lainnya', 'Lainnya'],
];
const PAYMENT_METHODS = [
    ['transfer', 'Transfer bank'], ['cash', 'Tunai'],
    ['ewallet', 'Dompet digital'],
];
const APPROVER = ['owner', 'hr', 'manager', 'supervisor'];

export default function Reimbursements() {
    return (
        <HrResourcePage
            resource="reimbursements"
            title="Reimbursement"
            sub="Klaim penggantian biaya: bukti, nominal, persetujuan, dan pembayaran."
            statuses={STATUSES}
            approval
            bulkApproval
            approvalRoles={APPROVER}
            createRoles={['owner', 'hr']}
            editRoles={['owner', 'hr']}
            deleteRoles={['owner', 'hr']}
            filters={[
                { param: 'user_id', label: 'Karyawan', type: 'employee' },
                { param: 'category', label: 'Kategori', type: 'select', options: CATEGORIES,
                  optionsKey: 'categories', optionsGroup: 'reimbursements' },
                { param: 'date_range', label: 'Tanggal biaya', type: 'daterange',
                  startParam: 'date_from', endParam: 'date_to' },
            ]}
            columns={[
                { key: 'title', label: 'Klaim' },
                { key: ['employee_name', 'owner_name'], label: 'Karyawan', type: 'person' },
                { key: 'category', label: 'Kategori',
                  render: (row, v) => row.category_label
                      ?? CATEGORIES.find(([c]) => c === v)?.[1] ?? v ?? '-' },
                { key: 'amount', label: 'Nominal', type: 'money' },
                { key: 'expense_date', label: 'Tanggal biaya', type: 'date' },
                { key: 'attachment', label: 'Bukti biaya', type: 'attachment' },
                { key: 'decision_label', label: 'Keputusan' },
                { key: ['payment_method_label', 'payment_method'],
                  label: 'Metode bayar',
                  render: (row, v) => row.payment_method_label
                      ?? PAYMENT_METHODS.find(([c]) => c === v)?.[1] ?? v ?? '-' },
                { key: 'paid_at', label: 'Dibayar', type: 'datetime' },
                { key: 'payer_name', label: 'Dibayar oleh', type: 'person' },
                { key: 'payment_proof', label: 'Bukti pembayaran',
                  type: 'attachment', attachmentPrefix: 'payment_proof' },
                { key: 'status', label: 'Status', type: 'status' },
            ]}
            fields={[
                { name: 'user_id', label: 'Karyawan', type: 'employee', required: true,
                  source: ['user_id', 'employee_id'],
                  legacyLabelKeys: ['employee_name', 'owner_name'] },
                { name: 'title', label: 'Judul klaim', required: true },
                { name: 'category', label: 'Kategori', type: 'select',
                  options: CATEGORIES, optionsKey: 'categories',
                  optionsGroup: 'reimbursements', default: 'lainnya' },
                { name: 'expense_date', label: 'Tanggal biaya', type: 'date', required: true },
                { name: 'amount', label: 'Nominal (Rp)', type: 'money', min: 1, required: true,
                  validate: (v) => (v !== null && (v <= 0 || v > 1000000000)
                      ? 'Nominal harus lebih dari 0 dan maks Rp1.000.000.000.' : null) },
                { name: 'description', label: 'Deskripsi', type: 'textarea', rows: 3 },
                { name: 'payment_method', label: 'Metode pembayaran',
                  type: 'select', segmented: true, options: PAYMENT_METHODS,
                  optionsKey: 'payment_methods', default: 'transfer' },
                { name: 'status', label: 'Status', type: 'select', options: STATUSES,
                  optionsKey: 'statuses', optionsGroup: 'reimbursements',
                  default: 'pending', modes: ['edit'],
                  hint: 'Keputusan persetujuan sebaiknya lewat tombol Setujui/Tolak agar tercatat.' },
                { name: 'attachment', label: 'Bukti biaya (struk/invoice)',
                  type: 'file', purpose: 'reimbursement',
                  accept: '.pdf,.jpg,.jpeg,.png,.webp' },
            ]}
            extraActions={[
                { action: 'pay', label: 'Tandai dibayar', variant: 'primary',
                  roles: ['owner', 'hr'],
                  when: (row) => row.status === 'disetujui',
                  confirm: 'Klaim ditandai sudah dibayar. Pastikan transfer benar-benar sudah dilakukan.',
                  confirmTitle: 'Tandai sudah dibayar?', success: 'Klaim ditandai dibayar.',
                  actionFields: [
                      { name: 'paid_at', label: 'Tanggal bayar', type: 'date',
                        source: ['paid_at'] },
                      { name: 'payment_method', label: 'Metode pembayaran',
                        type: 'select', segmented: true,
                        options: PAYMENT_METHODS,
                        optionsKey: 'payment_methods', default: 'transfer' },
                      { name: 'payment_proof',
                        label: 'Bukti pembayaran (opsional)',
                        type: 'file', purpose: 'reimbursement',
                        payloadPrefix: 'payment_proof', noPrefill: true,
                        accept: '.pdf,.jpg,.jpeg,.png,.webp',
                        hint: 'Terpisah dari bukti biaya; tidak menimpa struk/invoice.' },
                  ] },
            ]}
            summary={(rows) => {
                const pending = rows.filter((r) => r.status === 'pending');
                if (!pending.length) return null;
                const total = pending.reduce((s, r) => s + Number(r.amount ?? 0), 0);
                return (
                    <p className="hr-summary">
                        {pending.length} klaim menunggu di halaman ini, total{' '}
                        {new Intl.NumberFormat('id-ID', { style: 'currency', currency: 'IDR', maximumFractionDigits: 0 }).format(total)}.
                    </p>
                );
            }}
        />
    );
}
