import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

// Status backend: pending/disetujui/ditolak. Pengajuan dibuat
// karyawan dari aplikasi (atas nama sendiri); panel memutuskan.
const STATUSES = [
    ['pending', 'Menunggu'], ['disetujui', 'Disetujui'], ['ditolak', 'Ditolak'],
];
const APPROVER = ['owner', 'hr', 'manager', 'supervisor'];

export default function Wfh() {
    return (
        <HrResourcePage
            resource="wfh"
            title="WFH"
            sub="Pengajuan kerja dari rumah: tanggal, alasan, lokasi, dan persetujuan."
            statuses={STATUSES}
            approval
            bulkApproval
            approvalRoles={APPROVER}
            canCreate={false}
            editRoles={['owner', 'hr']}
            deleteRoles={['owner', 'hr']}
            columns={[
                { key: 'employee_name', label: 'Karyawan' },
                { key: 'start_date', label: 'Mulai', type: 'date' },
                { key: 'end_date', label: 'Sampai', type: 'date' },
                { key: 'reason', label: 'Alasan' },
                { key: 'location_note', label: 'Lokasi kerja' },
                { key: 'decision_label', label: 'Keputusan' },
                { key: 'status', label: 'Status', type: 'status' },
            ]}
            fields={[
                { name: 'start_date', label: 'Tanggal mulai', type: 'date', required: true,
                  validate: (v, values) => (v && values.end_date && v > values.end_date
                      ? 'Tanggal mulai tidak boleh sesudah tanggal selesai.' : null) },
                { name: 'end_date', label: 'Tanggal selesai', type: 'date' },
                { name: 'reason', label: 'Alasan', type: 'textarea', rows: 3, required: true },
                { name: 'location_note', label: 'Catatan lokasi kerja',
                  placeholder: 'mis. Rumah, Sumedang Selatan' },
            ]}
        />
    );
}
