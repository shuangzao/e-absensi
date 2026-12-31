import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

// Status backend: draft/published/paid. Daftar admin memetakan
// published -> "issued" (hr_list), jadi filter memakai issued dan
// labelnya "Terbit"; kiriman form issued diterima backend sebagai
// published. Netto dihitung server dari bruto - potongan, panel
// tidak mengirim net_amount. Edit mengirim id baris (path + payload)
// agar server memperbarui slip itu, bukan menebak user+periode.
const STATUSES = [['draft', 'Draf'], ['issued', 'Terbit'], ['paid', 'Sudah dibayar']];
const ADMIN = ['owner', 'hr'];
// Periode awal form buat = bulan berjalan; dipilih lewat Selector
// bulan/tahun (field type 'period'), bukan ketik manual.
const now = new Date();
const CURRENT_PERIOD = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}`;

export default function Payslips() {
    return (
        <HrResourcePage
            resource="payslips"
            title="Slip Gaji"
            sub="Slip gaji per periode: bruto, potongan, netto, dan tanggal bayar. Hanya owner/HR."
            statuses={STATUSES}
            createRoles={ADMIN}
            editRoles={ADMIN}
            deleteRoles={ADMIN}
            columns={[
                { key: 'employee_name', label: 'Karyawan',
                  render: (row, v) => [v, row.position].filter(Boolean).join(' · ') || '-' },
                { key: 'period', label: 'Periode', type: 'period' },
                { key: 'gross_amount', label: 'Bruto', type: 'money' },
                { key: 'deduction_amount', label: 'Potongan', type: 'money' },
                { key: 'net_amount', label: 'Netto', type: 'money' },
                { key: 'pay_date', label: 'Tanggal bayar', type: 'date' },
                { key: 'published_at', label: 'Diterbitkan', type: 'datetime' },
                { key: 'status', label: 'Status', type: 'status' },
            ]}
            fields={[
                { name: 'user_id', label: 'Karyawan', type: 'employee', required: true,
                  emptyLabel: '— pilih karyawan —' },
                { name: 'period', label: 'Periode', type: 'period', required: true,
                  default: CURRENT_PERIOD, pattern: /^\d{4}-(0[1-9]|1[0-2])$/,
                  patternMsg: 'Pilih bulan dan tahun periode terlebih dahulu.' },
                { name: 'gross_amount', label: 'Bruto (Rp)', type: 'money', min: 0, required: true,
                  validate: (v) => (v !== null && v <= 0 ? 'Bruto harus lebih dari 0.' : null) },
                { name: 'deduction_amount', label: 'Potongan (Rp)', type: 'money',
                  min: 0, default: 0,
                  hint: 'Netto dihitung server: bruto dikurangi potongan.',
                  validate: (v, values) => (v !== null && Number(values.gross_amount) >= 0
                      && v > Number(values.gross_amount)
                      ? 'Potongan tidak boleh melebihi bruto.' : null) },
                { name: 'pay_date', label: 'Tanggal bayar', type: 'date' },
                { name: 'status', label: 'Status', type: 'select', options: STATUSES, default: 'draft' },
            ]}
            extraActions={[
                { action: 'issue', label: 'Terbitkan', variant: 'primary', roles: ADMIN,
                  when: (row) => row.status === 'draft',
                  confirm: 'Slip terbit dan bisa dibuka karyawan yang bersangkutan dengan PIN + wajah.',
                  confirmTitle: 'Terbitkan slip gaji?', success: 'Slip terbit.' },
                { action: 'pay', label: 'Tandai dibayar', roles: ADMIN,
                  when: (row) => row.status === 'issued' || row.status === 'published',
                  confirm: 'Slip ditandai sudah dibayar. Pastikan transfer benar-benar sudah dilakukan.',
                  confirmTitle: 'Tandai sudah dibayar?', success: 'Slip ditandai dibayar.' },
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
