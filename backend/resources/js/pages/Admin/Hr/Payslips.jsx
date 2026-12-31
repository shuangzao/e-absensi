import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

const STATUSES = [['draft', 'Draf'], ['issued', 'Terbit'], ['paid', 'Sudah dibayar']];

export default function Payslips() {
    return (
        <HrResourcePage
            resource="payslips"
            title="Slip Gaji"
            sub="Slip gaji per periode: bruto, potongan, netto, tanggal bayar, dan komponen."
            statuses={STATUSES}
            columns={[
                { key: ['employee_name', 'user_name'], label: 'Karyawan' },
                { key: 'period', label: 'Periode' },
                { key: 'gross_amount', label: 'Bruto', type: 'money' },
                { key: 'deduction_amount', label: 'Potongan', type: 'money' },
                { key: 'net_amount', label: 'Netto', type: 'money' },
                { key: 'pay_date', label: 'Tanggal bayar', type: 'date' },
                { key: 'paid_at', label: 'Dibayar', type: 'datetime' },
                { key: 'status', label: 'Status', type: 'status' },
            ]}
            fields={[
                { name: 'user_id', label: 'ID karyawan', type: 'number', min: 0, required: true },
                { name: 'period', label: 'Periode (YYYY-MM)', required: true, placeholder: '2026-12' },
                { name: 'gross_amount', label: 'Bruto (Rp)', type: 'money', min: 0, required: true },
                { name: 'deduction_amount', label: 'Potongan (Rp)', type: 'money', min: 0, default: 0 },
                { name: 'net_amount', label: 'Netto (Rp)', type: 'money', min: 0, required: true,
                  hint: 'Backend sebaiknya menghitung ulang netto dari komponen; nilai ini kiriman admin.' },
                { name: 'pay_date', label: 'Tanggal bayar', type: 'date' },
                { name: 'payment_note', label: 'Catatan pembayaran', type: 'textarea', rows: 2 },
                { name: 'status', label: 'Status', type: 'select', options: STATUSES, default: 'draft' },
            ]}
            extraActions={[
                { action: 'issue', label: 'Terbitkan', variant: 'primary',
                  when: (row) => row.status === 'draft',
                  confirm: 'Slip terbit dan bisa dilihat karyawan yang bersangkutan.',
                  confirmTitle: 'Terbitkan slip gaji?', success: 'Slip terbit.' },
                { action: 'pay', label: 'Tandai dibayar',
                  when: (row) => row.status === 'issued',
                  confirm: 'Slip ditandai sudah dibayar. Pastikan transfer benar-benar sudah dilakukan.',
                  confirmTitle: 'Tandai sudah dibayar?', success: 'Slip ditandai dibayar.' },
                { action: 'pdf', label: 'Buat PDF',
                  when: (row) => row.status !== 'draft', success: 'PDF slip dibuat.' },
            ]}
            detailExtra={(row) => {
                let comps = row.components;
                if (!Array.isArray(comps) && typeof row.components_json === 'string') {
                    try { comps = JSON.parse(row.components_json); } catch { comps = null; }
                }
                const url = row.pdf_url ?? (row.file_path ? `/files/${row.file_path}` : null);
                return (
                    <div className="hr-body">
                        {Array.isArray(comps) && comps.length ? (
                            <>
                                <strong>Komponen</strong>
                                <ul>
                                    {comps.map((c, i) => (
                                        <li key={i}>{c.name ?? c.label ?? 'Komponen'}: {c.amount ?? '-'}</li>
                                    ))}
                                </ul>
                            </>
                        ) : null}
                        {url ? <p><a className="hr-link" href={url} target="_blank" rel="noreferrer">Buka PDF slip gaji</a></p> : null}
                    </div>
                );
            }}
        />
    );
}
