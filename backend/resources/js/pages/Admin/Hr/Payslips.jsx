import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

// Slip gaji (payroll) satu menu ini saja — tidak ada menu payroll
// terpisah. Status: draft/issued(Terbit)/paid. Netto dihitung
// server dari bruto - potongan; panel tidak mengirim net_amount.
// Edit mengirim id baris agar server memperbarui slip itu.
const STATUSES = [['draft', 'Draf'], ['issued', 'Terbit'], ['paid', 'Sudah dibayar']];
const ADMIN = ['owner', 'hr'];
const now = new Date();
const CURRENT_PERIOD = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}`;

export default function Payslips() {
    return (
        <HrResourcePage
            resource="payslips"
            title="Slip Gaji (Payroll)"
            sub="Payroll per periode: komponen, bruto, potongan, netto dari server, tanggal bayar, dan lampiran HR. Hanya owner/HR."
            statuses={STATUSES}
            createRoles={ADMIN}
            editRoles={ADMIN}
            deleteRoles={ADMIN}
            filters={[
                { param: 'user_id', label: 'Karyawan', type: 'employee' },
                { param: 'period', label: 'Periode', type: 'period' },
            ]}
            columns={[
                { key: ['employee_name', 'owner_name'], label: 'Karyawan',
                  render: (row, v) => [v, row.position].filter(Boolean).join(' · ') || '-' },
                { key: 'period', label: 'Periode', type: 'period' },
                { key: 'gross_amount', label: 'Bruto', type: 'money' },
                { key: 'deduction_amount', label: 'Potongan', type: 'money' },
                { key: 'net_amount', label: 'Netto (server)', type: 'money' },
                { key: 'pay_date', label: 'Tanggal bayar', type: 'date' },
                { key: 'attachment', label: 'Lampiran HR', type: 'attachment' },
                { key: 'status', label: 'Status', type: 'status' },
            ]}
            fields={[
                { name: 'user_id', label: 'Karyawan', type: 'employee', required: true,
                  source: ['user_id', 'employee_id'],
                  legacyLabelKeys: ['employee_name', 'owner_name'] },
                { name: 'period', label: 'Periode', type: 'period', required: true,
                  default: CURRENT_PERIOD, pattern: /^\d{4}-(0[1-9]|1[0-2])$/,
                  patternMsg: 'Pilih bulan dan tahun periode terlebih dahulu.' },
                { name: 'components', label: 'Komponen gaji', type: 'components',
                  hint: 'Rincian pendapatan/potongan. Bruto & potongan di bawah yang dipakai server.' },
                { name: 'gross_amount', label: 'Bruto (Rp)', type: 'money', min: 0, required: true,
                  validate: (v) => (v !== null && v <= 0 ? 'Bruto harus lebih dari 0.' : null) },
                { name: 'deduction_amount', label: 'Potongan (Rp)', type: 'money',
                  min: 0, default: 0,
                  hint: 'Netto dihitung server: bruto dikurangi potongan.',
                  validate: (v, values) => (v !== null && Number(values.gross_amount) >= 0
                      && v > Number(values.gross_amount)
                      ? 'Potongan tidak boleh melebihi bruto.' : null) },
                { name: 'pay_date', label: 'Tanggal bayar', type: 'date' },
                { name: 'status', label: 'Status', type: 'select', segmented: true,
                  options: [['draft', 'Draf'], ['published', 'Terbit'],
                            ['paid', 'Sudah dibayar']],
                  optionsKey: 'statuses', optionsGroup: 'payslips',
                  default: 'draft',
                  source: (row) => (row?.status === 'issued'
                      ? 'published' : row?.status) },
                { name: 'attachment', label: 'Lampiran HR (berkas slip)', type: 'file',
                  purpose: 'payslip',
                  accept: '.pdf,.jpg,.jpeg,.png,.webp' },
            ]}
            extraActions={[
                { action: 'issue', label: 'Terbitkan', variant: 'primary', roles: ADMIN,
                  when: (row) => row.status === 'draft',
                  confirm: 'Slip terbit dan bisa dibuka karyawan yang bersangkutan dengan PIN + wajah.',
                  confirmTitle: 'Terbitkan slip gaji?', success: 'Slip terbit.' },
                { action: 'pay', label: 'Tandai dibayar', roles: ADMIN,
                  when: (row) => row.status === 'issued' || row.status === 'published',
                  confirm: 'Slip ditandai sudah dibayar. Pastikan transfer benar-benar sudah dilakukan.',
                  confirmTitle: 'Tandai sudah dibayar?', success: 'Slip ditandai dibayar.',
                  actionFields: [
                      { name: 'pay_date', label: 'Tanggal bayar', type: 'date' },
                  ] },
            ]}
            detailExtra={(row) => {
                let comps = row.components;
                if (!Array.isArray(comps) && typeof row.components_json === 'string') {
                    try { comps = JSON.parse(row.components_json); } catch { comps = null; }
                }
                if (!Array.isArray(comps) || !comps.length) return null;
                return (
                    <div className="hr-body">
                        <strong>Komponen</strong>
                        <ul>
                            {comps.map((c, i) => (
                                <li key={i}>
                                    {c.name ?? c.label ?? 'Komponen'}:{' '}
                                    {new Intl.NumberFormat('id-ID', {
                                        style: 'currency', currency: 'IDR',
                                        maximumFractionDigits: 0,
                                    }).format(c.amount ?? 0)}
                                    {c.type === 'deduction' ? ' (potongan)' : ''}
                                </li>
                            ))}
                        </ul>
                    </div>
                );
            }}
        />
    );
}
