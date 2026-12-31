import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

// Status backend: pending/disetujui/ditolak/paid (bukan
// approved/rejected — itu sebabnya tombol bayar lama tak pernah
// muncul). Klaim dibuat karyawan dari aplikasi; panel memutuskan
// dan membayar. Pembayaran hanya owner/HR (reimbursements_pay).
const STATUSES = [
    ['pending', 'Menunggu'], ['disetujui', 'Disetujui'],
    ['ditolak', 'Ditolak'], ['paid', 'Sudah dibayar'],
];
const CATEGORIES = [
    ['transport', 'Transportasi'], ['makan', 'Makan'], ['penginapan', 'Penginapan'],
    ['kesehatan', 'Kesehatan'], ['peralatan', 'Peralatan'], ['umum', 'Umum'],
    ['lainnya', 'Lainnya'],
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
            canCreate={false}
            editRoles={['owner', 'hr']}
            deleteRoles={['owner', 'hr']}
            columns={[
                { key: 'title', label: 'Klaim' },
                { key: 'employee_name', label: 'Karyawan' },
                { key: 'category', label: 'Kategori',
                  render: (row, v) => CATEGORIES.find(([c]) => c === v)?.[1] ?? v ?? '-' },
                { key: 'amount', label: 'Nominal', type: 'money' },
                { key: 'expense_date', label: 'Tanggal biaya', type: 'date' },
                { key: 'attachment_name', label: 'Bukti',
                  render: (row, v) => (row.attachment_url && v
                      ? <a className="hr-link" href={row.attachment_url} target="_blank" rel="noreferrer">{v}</a>
                      : v ?? (row.has_evidence ? 'Ada' : '-')) },
                { key: 'decision_label', label: 'Keputusan' },
                { key: 'paid_at', label: 'Dibayar', type: 'datetime' },
                { key: 'status', label: 'Status', type: 'status' },
            ]}
            fields={[
                { name: 'title', label: 'Judul klaim', required: true },
                { name: 'category', label: 'Kategori', type: 'select',
                  options: CATEGORIES, default: 'lainnya' },
                { name: 'amount', label: 'Nominal (Rp)', type: 'money', min: 1, required: true,
                  validate: (v) => (v !== null && (v <= 0 || v > 1000000000)
                      ? 'Nominal harus lebih dari 0 dan maks Rp1.000.000.000.' : null) },
                { name: 'expense_date', label: 'Tanggal biaya', type: 'date', required: true },
                { name: 'description', label: 'Keterangan', type: 'textarea', rows: 3 },
            ]}
            extraActions={[
                { action: 'pay', label: 'Tandai dibayar', variant: 'primary',
                  roles: ['owner', 'hr'],
                  when: (row) => row.status === 'disetujui',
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
