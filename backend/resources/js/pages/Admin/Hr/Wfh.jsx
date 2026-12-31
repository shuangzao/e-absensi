import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

const STATUSES = [
    ['pending', 'Menunggu'], ['approved', 'Disetujui'],
    ['rejected', 'Ditolak'], ['cancelled', 'Dibatalkan'],
];

export default function Wfh() {
    return (
        <HrResourcePage
            resource="wfh"
            title="WFH"
            sub="Pengajuan kerja dari rumah: tanggal, alasan, lokasi, dan persetujuan."
            statuses={STATUSES}
            approval
            bulkApproval
            columns={[
                { key: ['employee_name', 'user_name'], label: 'Karyawan' },
                { key: ['date', 'start_date'], label: 'Mulai', type: 'date' },
                { key: 'end_date', label: 'Sampai', type: 'date' },
                { key: 'reason', label: 'Alasan' },
                { key: 'location_note', label: 'Lokasi kerja' },
                { key: ['reviewer_name', 'approved_by_name'], label: 'Diputuskan oleh' },
                { key: 'status', label: 'Status', type: 'status' },
            ]}
            fields={[
                { name: 'user_id', label: 'ID karyawan', type: 'number', min: 0, required: true },
                { name: 'start_date', label: 'Tanggal mulai', type: 'date', required: true },
                { name: 'end_date', label: 'Tanggal selesai', type: 'date' },
                { name: 'reason', label: 'Alasan', type: 'textarea', rows: 3, required: true },
                { name: 'location_note', label: 'Catatan lokasi kerja',
                  placeholder: 'mis. Rumah, Sumedang Selatan' },
                { name: 'status', label: 'Status', type: 'select', options: STATUSES, default: 'pending' },
            ]}
        />
    );
}
