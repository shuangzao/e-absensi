import HrResourcePage from '../../../components/hr/HrResourcePage.jsx';

// Status: pending/disetujui/ditolak. Pengajuan karyawan dari
// aplikasi; owner/HR juga bisa membuat/mengubah atas nama karyawan
// (picker + rentang tanggal), atasan menyetujui/menolak.
const STATUSES = [
    ['pending', 'Menunggu'], ['disetujui', 'Disetujui'], ['ditolak', 'Ditolak'],
];
const APPROVER = ['owner', 'hr', 'manager', 'supervisor'];

export default function Wfh() {
    return (
        <HrResourcePage
            resource="wfh"
            title="WFH"
            sub="Pengajuan kerja dari rumah: karyawan, rentang tanggal, alasan, lokasi, lampiran, dan persetujuan."
            statuses={STATUSES}
            approval
            bulkApproval
            approvalRoles={APPROVER}
            createRoles={['owner', 'hr']}
            editRoles={['owner', 'hr']}
            deleteRoles={['owner', 'hr']}
            filters={[
                { param: 'user_id', label: 'Karyawan', type: 'employee' },
                { param: 'office_id', label: 'Kantor', type: 'office' },
                { param: 'date_range', label: 'Rentang tanggal', type: 'daterange',
                  startParam: 'date_from', endParam: 'date_to' },
            ]}
            columns={[
                { key: ['employee_name', 'owner_name'], label: 'Karyawan', type: 'person' },
                { key: 'start_date', label: 'Mulai', type: 'date' },
                { key: 'end_date', label: 'Sampai', type: 'date' },
                { key: 'reason', label: 'Alasan' },
                { key: ['location_note', 'location'], label: 'Lokasi kerja' },
                { key: 'office_name', label: 'Kantor' },
                { key: 'attachment', label: 'Lampiran', type: 'attachment' },
                { key: 'decision_label', label: 'Keputusan' },
                { key: 'status', label: 'Status', type: 'status' },
            ]}
            fields={[
                { name: 'user_id', label: 'Karyawan', type: 'employee', required: true,
                  source: ['user_id', 'employee_id'],
                  legacyLabelKeys: ['employee_name', 'owner_name'] },
                { name: 'date_range', label: 'Tanggal WFH (rentang)', type: 'daterange',
                  start: 'start_date', end: 'end_date', required: true,
                  hint: 'Satu hari: pilih tanggal yang sama untuk mulai dan selesai.' },
                { name: 'reason', label: 'Alasan', type: 'textarea', rows: 3, required: true },
                { name: 'location_note', label: 'Lokasi kerja',
                  source: ['location_note', 'location'],
                  placeholder: 'mis. Rumah, Sumedang Selatan' },
                { name: 'office_id', label: 'Kantor', type: 'office',
                  legacyLabelKeys: ['office_name'],
                  hint: 'Kantor asal karyawan; kosongkan bila tidak terkait kantor tertentu.' },
                { name: 'status', label: 'Status persetujuan', type: 'select',
                  options: STATUSES, optionsKey: 'statuses',
                  optionsGroup: 'wfh', default: 'pending', modes: ['edit'],
                  hint: 'Keputusan sebaiknya lewat tombol Setujui/Tolak agar tercatat. Transisi yang tidak sah ditolak server dan alasannya tampil di sini.' },
                { name: 'attachment', label: 'Lampiran pendukung', type: 'file',
                  purpose: 'wfh' },
            ]}
        />
    );
}
