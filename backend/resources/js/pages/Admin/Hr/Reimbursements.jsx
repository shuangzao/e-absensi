import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

const STATUSES = [
    ['pending', 'Menunggu'], ['approved', 'Disetujui'],
    ['rejected', 'Ditolak'], ['paid', 'Sudah dibayar'],
];
const CATEGORIES = [
    ['transport', 'Transportasi'], ['makan', 'Makan'], ['penginapan', 'Penginapan'],
    ['kesehatan', 'Kesehatan'], ['peralatan', 'Peralatan'], ['lainnya', 'Lainnya'],
];

export default function Reimbursements() {
    return (
        <HrResourcePage
            resource="reimbursements"
            title="Reimbursement"
            sub="Klaim penggantian biaya: bukti, nominal, persetujuan, dan pembayaran."
            statuses={STATUSES}
            approval
            bulkApproval
            columns={[
                { key: ['title', 'description', 'category'], label: 'Klaim' },
                { key: ['employee_name', 'user_name'], label: 'Karyawan' },
                { key: 'category', label: 'Kategori',
                  render: (row, v) => CATEGORIES.find(([c]) => c === v)?.[1] ?? v ?? '-' },
                { key: 'amount', label: 'Nominal', type: 'money' },
                { key: 'expense_date', label: 'Tanggal biaya', type: 'date' },
                { key: ['evidence_name', 'attachment_name'], label: 'Bukti' },
                { key: 'paid_at', label: 'Dibayar', type: 'datetime' },
                { key: 'status', label: 'Status', type: 'status' },
            ]}
            fields={[
                { name: 'title', label: 'Judul klaim', required: true },
                { name: 'user_id', label: 'ID karyawan', type: 'number', min: 0, required: true },
                { name: 'category', label: 'Kategori', type: 'select', options: CATEGORIES, default: 'lainnya' },
                { name: 'amount', label: 'Nominal (Rp)', type: 'money', min: 0, required: true },
                { name: 'expense_date', label: 'Tanggal biaya', type: 'date', required: true },
                { name: 'description', label: 'Keterangan', type: 'textarea', rows: 3 },
            ]}
            extraActions={[
                { action: 'pay', label: 'Tandai dibayar', variant: 'primary',
                  when: (row) => row.status === 'approved',
                  confirm: 'Klaim ditandai sudah dibayar. Pastikan transfer benar-benar sudah dilakukan.',
                  confirmTitle: 'Tandai sudah dibayar?', success: 'Klaim ditandai dibayar.' },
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
