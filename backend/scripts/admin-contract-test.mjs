// Tes kontrak panel admin <-> handler backend (statis, tanpa server).
// Membaca sumber panel + handler Rust dan memastikan field/enum yang
// dikirim panel sama dengan yang dibaca backend. Jalankan:
//   node scripts/admin-contract-test.mjs
import { readFileSync, readdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const read = (p) => readFileSync(join(root, p), 'utf8');
let failures = 0;
function check(name, ok, detail = '') {
    console.log(`${ok ? 'OK  ' : 'GAGAL'} ${name}${detail ? ` — ${detail}` : ''}`);
    if (!ok) failures += 1;
}
const page = (n) => read(`resources/js/pages/Admin/Hr/${n}.jsx`);
const engine = read('resources/js/components/hr/HrResourcePage.jsx');
const apiLib = read('resources/js/lib/api.js');
const layout = read('resources/js/layouts/AdminLayout.jsx');
const v020 = read('src/http/v020.rs');
const v020hr = read('src/http/v020_hr.rs');

// 1. Dokumen: backend wajib attachment_base64 atau description.
check('backend dokumen wajib attachment/description',
    v020.includes('attachment_base64') && v020.includes('str_field(&body, "description")'));
check('panel dokumen kirim description + berkas, bukan notes',
    page('Documents').includes("name: 'description'")
    && page('Documents').includes("type: 'file'")
    && !page('Documents').includes("name: 'notes'")
    && engine.includes('attachment_base64'));

// 2. Status persetujuan satu bahasa: disetujui/ditolak.
check('backend status disetujui/ditolak',
    v020.includes('"disetujui"') && v020hr.includes('"disetujui"'));
for (const n of ['Reimbursements', 'Wfh']) {
    check(`panel ${n} enum disetujui/ditolak, tanpa approved/rejected`,
        page(n).includes("'disetujui'") && page(n).includes("'ditolak'")
        && !page(n).includes("'approved'") && !page(n).includes("'rejected'"));
}
check('tombol bayar reimbursement muncul saat disetujui, owner/hr saja',
    page('Reimbursements').includes("row.status === 'disetujui'")
    && page('Reimbursements').includes("roles: ['owner', 'hr']"));

// 3. Divisi: supervisor_id dari row, picker karyawan.
check('panel divisi supervisor_id picker (bukan head_id kosong)',
    page('Divisions').includes("name: 'supervisor_id'")
    && page('Divisions').includes("type: 'employee'")
    && !page('Divisions').includes("name: 'head_id'"));

// 4. Survei: parse questions array, bukan [object Object].
check('mesin form parse questions array/questions_json',
    engine.includes('questionsToText') && engine.includes('textToQuestions')
    && engine.includes('questions_json'));

// 5. Pengumuman: audiens semua/divisi/kantor, picker sesuai
// audiens, relasi lain null eksplisit (tidak bocor).
check('panel pengumuman audiens all/division/office + picker + null eksplisit',
    page('Announcements').includes("['office', 'Kantor']")
    && page('Announcements').includes("type: 'division'")
    && page('Announcements').includes("type: 'office'")
    && page('Announcements').includes("payload.audience === 'division'")
    && page('Announcements').includes("payload.audience === 'office'"));

// 6. Aset: pinjamkan memilih peminjam user_id.
check('backend borrow membaca user_id', v020hr.includes('body["user_id"]'));
check('panel loan memilih peminjam + due_at',
    page('Assets').includes('actionFields')
    && page('Assets').includes("name: 'user_id'")
    && page('Assets').includes("name: 'due_at'"));

// 7. Slip: edit kirim id, tanpa net_amount/payment_note, issue/pay owner/hr.
check('mesin form edit mengirim id payload',
    engine.includes('body.id = row.id'));
check('panel slip tanpa net_amount/payment_note, issue/pay owner/hr',
    !page('Payslips').includes("name: 'net_amount'")
    && !page('Payslips').includes('payment_note')
    && (page('Payslips').match(/roles: ADMIN/g) ?? []).length >= 2);
check('sheet tidak tutup saat gagal (serverError + tetap terbuka)',
    engine.includes('serverError') && engine.includes('if (result.ok) setSheet(null)'));

// 8. RBAC menu + role kanonik.
check('menu panel per role owner/hr/manager/supervisor',
    layout.includes('normalizeRole') && layout.includes('role_canonical')
    && layout.includes("['/admin/hr/payslips', 'Slip Gaji (Payroll)', ADMIN")
    && layout.includes("['/admin/hr/audit', 'Audit', ADMIN"));

// 9. CSRF mutasi cookie.
check('panel kirim X-XSRF-TOKEN segar terdekode dari cookie, tanpa meta stale',
    apiLib.includes('X-XSRF-TOKEN') && apiLib.includes('decodeURIComponent')
    && !apiLib.includes("'X-CSRF-TOKEN'"));

// 10. Label keputusan audit persetujuan.
check('label decision_label tampil di WFH/reimbursement/audit',
    ['Wfh', 'Reimbursements', 'Audit'].every((n) => page(n).includes('decision_label')));

// 11. Field edit WFH/reimbursement/dokumen sesuai handler kanonik.
check('panel WFH karyawan picker + rentang tanggal + reason/location/status/lampiran',
    page('Wfh').includes("name: 'user_id', label: 'Karyawan', type: 'employee'")
    && page('Wfh').includes("type: 'daterange'")
    && page('Wfh').includes("start: 'start_date', end: 'end_date'")
    && ['reason', 'location_note', 'status']
        .every((f) => page('Wfh').includes(`name: '${f}'`))
    && page('Wfh').includes("type: 'file'"));
check('panel edit reimbursement field title/category/amount/expense_date/description',
    ['title', 'category', 'amount', 'expense_date', 'description']
        .every((f) => page('Reimbursements').includes(`name: '${f}'`)));


// 12. Selector interaktif Astryx di semua halaman: tidak ada native
// <select> dan tidak ada ketik manual ID/periode/kategori.
function jsFiles(dir) {
    return readdirSync(join(root, dir), { withFileTypes: true })
        .flatMap((entry) => {
            const path = `${dir}/${entry.name}`;
            if (entry.isDirectory()) return jsFiles(path);
            return /\.jsx?$/.test(entry.name) ? [path] : [];
        });
}
const allJs = jsFiles('resources/js').map((f) => [f, read(f)]);
check('tidak ada native <select> di resources/js',
    allJs.every(([, src]) => !src.includes('<select')),
    allJs.filter(([, src]) => src.includes('<select')).map(([f]) => f).join(', '));
check('mesin HR memakai Selector Astryx adaptive + hasSearch picker',
    engine.includes("from '@astryxdesign/core/Selector'")
    && engine.includes('<Selector')
    && engine.includes('presentation="adaptive"')
    && engine.includes('hasSearch={pickerKind ? true')
    && engine.includes('Pilih ${noun}…')
    && engine.includes('emptySearchText')
    && engine.includes('isLoading={pickerKind ? picker.loading'));
check('picker label nama pendamping + description, kosong null eksplisit',
    engine.includes('item.label ?? item.name')
    && engine.includes('description')
    && engine.includes("f.type === 'select' && v === null")
    && engine.includes('legacyLabelKeys'));
check('detail menyembunyikan metadata_json/*_id/*_json/can_approve/decision',
    engine.includes("'metadata_json'") && engine.includes("'can_approve'")
    && engine.includes("'decision'")
    && engine.includes("key.endsWith('_id')")
    && engine.includes("key.endsWith('_json')")
    && engine.includes('detailEntries')
    && !engine.includes('JSON.stringify(v)'));
check('audit rincian perubahan manusiawi, bukan <pre> JSON / ID data mentah',
    page('Audit').includes('Rincian perubahan')
    && page('Audit').includes('detailEntries(meta)')
    && !page('Audit').includes('<pre')
    && !page('Audit').includes('JSON.stringify(meta')
    && !page('Audit').includes("key: 'entity_id'"));
const employees = read('resources/js/pages/Admin/Employees.jsx');
check('karyawan Selector Astryx hasSearch + division_id dari prop divisions',
    employees.includes("from '@astryxdesign/core/Selector'")
    && employees.includes('hasSearch: true')
    && employees.includes('divisions = []')
    && employees.includes("form.setData('division_id', v)")
    && employees.includes('division_id: data.division_id === null')
    && !employees.includes('division: employee.division'));
check('karyawan peran kanonik employee/supervisor/manager/hr/owner ternormalisasi',
    ['employee', 'supervisor', 'manager', 'hr', 'owner']
        .every((r) => employees.includes(`value: '${r}'`))
    && employees.includes('normalizeRole(employee.role)'));
check('slip periode dipilih Selector bulan/tahun, bukan ketik manual',
    page('Payslips').includes("type: 'period'")
    && !page('Payslips').includes('YYYY-MM')
    && engine.includes("f.type === 'period'")
    && engine.includes("'Januari'") && engine.includes("'Desember'"));
check('kategori aset select umum, nilai lama tetap jadi opsi',
    page('Assets').includes("name: 'category', label: 'Kategori', type: 'select'")
    && page('Assets').includes('CATEGORIES')
    && engine.includes("'Nilai saat ini'"));
check('progres tugas Slider Astryx, bukan input angka manual',
    page('Tasks').includes("name: 'progress_percent', label: 'Progres', type: 'slider'")
    && engine.includes("from '@astryxdesign/core/Slider'")
    && engine.includes('<Slider'));

// 13. Kontrak paralel v0.2.3: options terpusat + uploads + lampiran.
check('options GET /api/hr/options semua kunci picker/kategori/status/prioritas/audiens',
    engine.includes("api('/api/hr/options')")
    && ['employees', 'divisions', 'offices', 'assets', 'tasks']
        .every((k) => engine.includes(`key: '${k}'`))
    && engine.includes('optionsKey')
    && ['categories', 'statuses', 'priorities', 'audiences']
        .every((k) => allJs.some(([, src]) => src.includes(`optionsKey: '${k}'`))));
check('options gagal: fallback daftar lama + error/retry jujur, tanpa ketik ID',
    engine.includes('LEGACY_PICKERS')
    && engine.includes('/api/chat/contacts')
    && engine.includes('Coba lagi')
    && engine.includes('dimuat\n                        dari data lama')
    && !allJs.some(([, src]) => /placeholder="[^"]*(ID|id) karyawan/.test(src)));
check('upload POST /api/uploads multipart file+purpose, progres XHR, hasil url/name/mime/size',
    engine.includes("xhr.open('POST', '/api/uploads')")
    && engine.includes("form.append('file', file)")
    && engine.includes("form.append('purpose'")
    && engine.includes('xhr.upload.onprogress')
    && engine.includes('payload[`${prefix}_url`]')
    && engine.includes('payload[`${prefix}_name`]')
    && engine.includes('payload[`${prefix}_mime`]')
    && engine.includes('payload[`${prefix}_size`]'));
check('dropzone FileInput Astryx + pratinjau/hapus/ganti/coba lagi',
    engine.includes("from '@astryxdesign/core/FileInput'")
    && engine.includes('mode="dropzone"')
    && engine.includes('Hapus lampiran')
    && engine.includes('Coba unggah lagi')
    && engine.includes('URL.createObjectURL'));
check('lampiran list/detail nama/ukuran/tipe/unduh aman + pratinjau gambar',
    engine.includes('AttachmentBlock')
    && engine.includes('formatBytes')
    && engine.includes('rel="noreferrer"')
    && engine.includes("col.type === 'attachment'")
    && ['Tasks', 'Progress', 'Announcements', 'Documents', 'Reimbursements',
        'Assets', 'Surveys', 'Payslips', 'Wfh']
        .every((n) => page(n).includes("type: 'attachment'")));
check('nama pendamping kontrak dibaca (assignee/division/owner/borrower/audience/task/asset)',
    ['assignee_name', 'division_name', 'owner_name', 'borrower_name',
     'audience_name', 'task_title', 'asset_name']
        .every((k) => engine.includes(k)
            || allJs.some(([, src]) => src.includes(k))));

// 14. Komponen interaktif Astryx lengkap, tanpa kontrol native.
check('tidak ada input/select/textarea native di resources/js',
    allJs.every(([, src]) => !/<(input|select|textarea)[\s>]/.test(src)),
    allJs.filter(([, src]) => /<(input|select|textarea)[\s>]/.test(src))
        .map(([f]) => f).join(', '));
check('picker tanggal/rentang/datetime/waktu Astryx adaptive-bottom-sheet',
    ['DateInput', 'DateRangeInput', 'DateTimeInput', 'TimeInput']
        .every((c) => engine.includes(`from '@astryxdesign/core/${c}'`))
    && engine.includes('presentation="adaptive-bottom-sheet"'));
check('switch/segmented/slider/number/text Astryx di mesin form',
    ['Switch', 'SegmentedControl', 'Slider', 'NumberInput', 'TextInput', 'TextArea']
        .every((c) => engine.includes(`from '@astryxdesign/core/${c}'`)));
check('sheet/dialog tidak tutup sebelum server jawab, error tampil',
    engine.includes('if (result.ok) setSheet(null)')
    && engine.includes('if (!open && !busy) setSheet(null)')
    && engine.includes('Form tetap terbuka'));
check('search/filter server + pagination + skeleton + toast + chip status',
    engine.includes("qs.set('search'")
    && engine.includes('filterValues')
    && engine.includes('<Pagination')
    && engine.includes('<Skeleton')
    && engine.includes('hr-toast'));

// 15. Kelengkapan field per halaman HR.
const fieldChecks = {
    Divisions: ['name', 'code', 'supervisor_id', 'description', 'status'],
    Tasks: ['target_type', 'assignee_id', 'division_id', 'title', 'description',
            'priority', 'deadline', 'progress_percent', 'status', 'attachment'],
    Progress: ['task_id', 'user_id', 'progress_percent', 'note', 'report_date',
               'status', 'attachment'],
    Announcements: ['title', 'body', 'audience', 'division_id', 'office_id',
                    'priority', 'publish_at', 'expires_at', 'pinned',
                    'status', 'attachment'],
    Documents: ['title', 'user_id', 'category', 'description', 'valid_from',
                'expires_at', 'visibility', 'division_id', 'attachment'],
    Reimbursements: ['user_id', 'title', 'category', 'expense_date', 'amount',
                     'description', 'payment_method', 'status', 'attachment'],
    Assets: ['name', 'code', 'category', 'serial_number', 'condition',
             'location', 'notes', 'status', 'attachment'],
    Surveys: ['title', 'description', 'questions', 'anonymous', 'starts_at',
              'ends_at', 'status', 'attachment'],
    Payslips: ['user_id', 'period', 'components', 'gross_amount',
               'deduction_amount', 'pay_date', 'status', 'attachment'],
    Wfh: ['user_id', 'date_range', 'reason', 'location_note', 'office_id',
          'status', 'attachment'],
};
for (const [name, fields] of Object.entries(fieldChecks)) {
    check(`field lengkap ${name}: ${fields.join('/')}`,
        fields.every((f) => page(name).includes(`name: '${f}'`)),
        fields.filter((f) => !page(name).includes(`name: '${f}'`)).join(', '));
}
check('tugas target karyawan/divisi segmented + showWhen picker',
    page('Tasks').includes("options: [['employee', 'Karyawan'], ['division', 'Divisi']]")
    && page('Tasks').includes('showWhen'));
check('aset pinjamkan/kembali: peminjam picker, tanggal, kondisi, lampiran serah terima',
    page('Assets').includes("name: 'borrowed_at'")
    && page('Assets').includes("name: 'due_at'")
    && page('Assets').includes("name: 'returned_at'")
    && (page('Assets').match(/purpose: 'asset-loan'/g) ?? []).length >= 2
    && page('Assets').includes("purpose: 'asset'")
    && page('Assets').includes('Kondisi saat dipinjamkan')
    && page('Assets').includes('Kondisi saat kembali'));
check('survei editor pertanyaan/opsi interaktif + switch anonim',
    engine.includes('QuestionsEditor')
    && engine.includes('Tambah pertanyaan')
    && engine.includes('Tambah opsi')
    && page('Surveys').includes("name: 'anonymous', label: 'Respons anonim', type: 'switch'"));
check('slip komponen editor + netto server (tanpa kirim net_amount)',
    engine.includes('ComponentsEditor')
    && page('Payslips').includes("type: 'components'")
    && !page('Payslips').includes("name: 'net_amount'"));
check('audit filter aktor/aksi/objek/tanggal server',
    page('Audit').includes("param: 'actor_id', label: 'Aktor', type: 'employee'")
    && page('Audit').includes("param: 'entity_type'")
    && page('Audit').includes("type: 'daterange'")
    && page('Audit').includes('filterParam="action"'));
check('reimbursement approve/pay per role (pay owner/hr, approval approver)',
    page('Reimbursements').includes('approvalRoles={APPROVER}')
    && page('Reimbursements').includes("roles: ['owner', 'hr']"));
check('progress halaman resource progress + tugas picker + slider persen',
    page('Progress').includes('resource="progress"')
    && page('Progress').includes("name: 'task_id', label: 'Tugas', type: 'task'")
    && page('Progress').includes("type: 'slider'"));

// 16. Dedup menu + RBAC label jelas.
check('menu dedup: satu payroll, satu approval terpadu, progress terpisah, tanpa menu lembur ganda',
    (layout.match(/Slip Gaji \(Payroll\)/g) ?? []).length === 1
    && (layout.match(/Approval Terpadu/g) ?? []).length >= 1
    && layout.includes("'/admin/hr/progress', 'Progress Tugas'")
    && !layout.includes("'/admin/hr/payroll'")
    && !layout.includes("'Lembur',")
    && !layout.includes("'Absen Lembur',"));
check('menu per role: payslip/audit/dokumen admin, tugas/wfh approver, divisi manager-up',
    layout.includes("'/admin/hr/documents', 'Dokumen', ADMIN")
    && layout.includes("'/admin/hr/tasks', 'Tugas', APPROVER")
    && layout.includes("'/admin/hr/divisions', 'Divisi', MANAGER_UP")
    && layout.includes('MenuIcon'));
check('tidak ada emoji ikon di resources/js',
    allJs.every(([, src]) => !/[\u{1F300}-\u{1FAFF}\u{2600}-\u{27BF}]/u.test(src)));
check('detail tanpa ID utama mentah dan tanpa [object Object]',
    !engine.includes('<dt>ID</dt>')
    && engine.includes('detailEntries')
    && !engine.includes('String(value) ==='));
check('kantor/shift/libur/pengaturan input Astryx (slider/time/date/upload surat)',
    read('resources/js/pages/Admin/Offices.jsx').includes('@astryxdesign/core/Slider')
    && read('resources/js/pages/Admin/Shifts.jsx').includes('@astryxdesign/core/TimeInput')
    && read('resources/js/pages/Admin/Holidays.jsx').includes('uploadFile')
    && read('resources/js/pages/Admin/Holidays.jsx').includes('mode="dropzone"')
    && read('resources/js/pages/Admin/Settings.jsx').includes('@astryxdesign/core/NumberInput'));
check('approval terpadu segmented + konfirmasi + lampiran, tanpa hash mentah',
    read('resources/js/pages/Admin/Approvals.jsx').includes('ResponsiveSegmented')
    && read('resources/js/pages/Admin/Approvals.jsx').includes('AttachmentBlock')
    && !read('resources/js/pages/Admin/Approvals.jsx').includes('_hash'));


// 17. Kontrak v0.2.3 lengkap: purpose kanonik backend, payload
// prefix lampiran kedua, picker kantor/metode bayar/visibilitas.
const hrContract = read('src/domain/hr_contract.rs');
const canonicalPurposes = [...hrContract.matchAll(
    /UPLOAD_PURPOSES[^=]*= \[([\s\S]*?)\];/g)]
    .flatMap((m) => [...m[1].matchAll(/"([a-z-]+)"/g)].map((x) => x[1]));
check('canonical UPLOAD_PURPOSES terbaca dari hr_contract.rs',
    canonicalPurposes.length >= 11
    && ['announcement', 'asset', 'asset-loan', 'document', 'payslip',
        'progress', 'reimbursement', 'survey', 'task', 'wfh', 'attachment']
        .every((x) => canonicalPurposes.includes(x)),
    canonicalPurposes.join(','));
const dashboardPurposes = allJs.flatMap(([, src]) => [
    ...src.matchAll(/purpose: '([a-z-]+)'/g),
    ...src.matchAll(/uploadFile\([^,]+, '([a-z-]+)'/g),
    ...src.matchAll(/f\.purpose \?\? '([a-z-]+)'/g),
    ...src.matchAll(/purpose \|\| '([a-z-]+)'/g),
].map((m) => m[1]));
check('setiap upload purpose dashboard ada di canonical list backend',
    dashboardPurposes.length >= 11
    && dashboardPurposes.every((x) => canonicalPurposes.includes(x)),
    [...new Set(dashboardPurposes)].join(','));
check('WFH office picker create/edit/filter + karyawan create-on-behalf + status edit',
    page('Wfh').includes("name: 'office_id', label: 'Kantor', type: 'office'")
    && page('Wfh').includes("param: 'office_id', label: 'Kantor', type: 'office'")
    && page('Wfh').includes("key: 'office_name'")
    && page('Wfh').includes("createRoles={['owner', 'hr']}")
    && page('Wfh').includes("modes: ['edit']"));
check('reimbursement payment_method options payment_methods + fallback label manusia',
    page('Reimbursements').includes("optionsKey: 'payment_methods'")
    && page('Reimbursements').includes("['transfer', 'Transfer bank']")
    && page('Reimbursements').includes("['cash', 'Tunai']")
    && page('Reimbursements').includes("['ewallet', 'Dompet digital']")
    && page('Reimbursements').includes('payment_method_label')
    && page('Reimbursements').includes("key: 'payer_name'"));
check('pay reimbursement kirim paid_at + payment_method + payment_proof_* terpisah evidence',
    page('Reimbursements').includes("name: 'paid_at'")
    && page('Reimbursements').includes("name: 'payment_proof'")
    && page('Reimbursements').includes("payloadPrefix: 'payment_proof'")
    && page('Reimbursements').includes("attachmentPrefix: 'payment_proof'")
    && engine.includes('payment_proof')
    && !page('Reimbursements').includes("name: 'attachment', label: 'Bukti transfer"));
check('aset location + return returned_at/condition/note + return_attachment_* purpose asset-loan',
    page('Assets').includes("name: 'location'")
    && page('Assets').includes("key: 'location'")
    && page('Assets').includes("name: 'returned_at'")
    && page('Assets').includes("name: 'note', label: 'Catatan pengembalian'")
    && page('Assets').includes("name: 'return_attachment'")
    && page('Assets').includes("payloadPrefix: 'return_attachment'")
    && page('Assets').includes("attachmentPrefix: 'return_attachment'")
    && page('Assets').includes("attachmentPrefix: 'handover'")
    && page('Assets').includes('active_loan_id')
    && page('Assets').includes('borrower_name')
    && page('Assets').includes("key: 'due_at'"));
check('aset RBAC manager-up konsisten menu/aksi (layout + halaman)',
    layout.includes("'/admin/hr/assets', 'Aset', MANAGER_UP")
    && page('Assets').includes('createRoles={MANAGER_UP}')
    && page('Assets').includes('editRoles={MANAGER_UP}')
    && (page('Assets').match(/roles: MANAGER_UP/g) ?? []).length >= 3);
check('dokumen visibility Pribadi/Divisi/Perusahaan + division picker/name + valid_from + file wajib',
    page('Documents').includes("['private', 'Pribadi']")
    && page('Documents').includes("['division', 'Divisi']")
    && page('Documents').includes("['company', 'Perusahaan']")
    && page('Documents').includes("optionsKey: 'document_visibilities'")
    && page('Documents').includes("name: 'division_id'")
    && page('Documents').includes("values.visibility === 'division'")
    && page('Documents').includes("payload.visibility === 'division'")
    && page('Documents').includes("key: 'division_name'")
    && page('Documents').includes("name: 'valid_from'")
    && /name: 'attachment'[\s\S]{0,200}required: true/.test(page('Documents')));
check('divisi status Aktif/Nonaktif create/edit/filter/list',
    page('Divisions').includes("[['active', 'Aktif'], ['inactive', 'Nonaktif']]")
    && page('Divisions').includes("name: 'status'")
    && page('Divisions').includes("optionsGroup: 'divisions'")
    && page('Divisions').includes('statuses={STATUSES}')
    && page('Divisions').includes("key: 'status', label: 'Status', type: 'status'"));
check('tugas deadline datetime + status/progress; progress reporter/status + approval submitted',
    page('Tasks').includes("name: 'deadline'")
    && page('Tasks').includes("type: 'datetime-local'")
    && page('Tasks').includes("name: 'progress_percent'")
    && page('Tasks').includes("['revision', 'Perlu revisi']")
    && page('Progress').includes("name: 'user_id', label: 'Pelapor', type: 'employee'")
    && page('Progress').includes("name: 'status'")
    && page('Progress').includes("approvalStatuses={['submitted', 'pending']}")
    && engine.includes('approvalStatuses.includes(row.status)'));
check('pengumuman publish_at/expires_at datetime + audience picker divisi/kantor',
    page('Announcements').includes("name: 'publish_at'")
    && page('Announcements').includes("source: ['publish_at', 'published_at']")
    && page('Announcements').includes("name: 'expires_at'")
    && (page('Announcements').match(/type: 'datetime-local'/g) ?? []).length >= 2
    && page('Announcements').includes("optionsKey: 'audiences'"));
check('survei tipe kanonik multiple_choice/rating + options + respons lampiran anonim aman',
    engine.includes("['multiple_choice', 'Pilihan ganda']")
    && engine.includes("['rating', 'Rating']")
    && engine.includes("clean.type = 'multiple_choice'")
    && page('Surveys').includes("multiple_choice: 'Pilihan ganda'")
    && page('Surveys').includes("rating: 'Rating'")
    && page('Surveys').includes('/api/surveys/${row.id}/responses')
    && page('Surveys').includes('AttachmentBlock row={resp}')
    && page('Surveys').includes("'Anonim'")
    && !page('Surveys').includes('resp.user_id'));
check('detail/list tanpa raw ID/null/metadata/path/hash di halaman HR',
    ['Wfh', 'Reimbursements', 'Assets', 'Documents', 'Divisions', 'Tasks',
     'Progress', 'Announcements', 'Surveys', 'Payslips', 'Audit']
        .every((n) => !/key: '(id|entity_id|actor_id)'/.test(page(n))
            && !page(n).includes('_hash')
            && !page(n).includes('_path'))
    && engine.includes("key.endsWith('_url')")
    && engine.includes("'payment_proof_url'")
    && engine.includes("'return_attachment_url'"));
check('tidak ada ketik manual ID di halaman HR (picker visual semua relasi)',
    allJs.every(([, src]) => !/placeholder="[^"]*(ketik|masukkan)[^"]*\bID\b/i.test(src))
    && ['Wfh', 'Reimbursements', 'Assets', 'Documents', 'Tasks', 'Progress',
        'Announcements', 'Payslips']
        .every((n) => /type: '(employee|division|office|task)'/.test(page(n))));


check('input Astryx bawaan apa adanya: tanpa CSS custom .field input/label (dobel border)',
    !/\.field\s+(input|textarea|label)\b/.test(read('resources/css/app.css'))
    && allJs.every(([, src]) => !/<(input|textarea|select)\b/.test(src)));

check('tombol lampiran cukup "Buka Lampiran" tanpa nama/ukuran file',
    engine.includes('Buka Lampiran')
    && !engine.includes('{att.name}')
    && !engine.includes('{state.file.name}')
    && !read('resources/js/pages/Admin/Holidays.jsx').includes('{file.name}'));

check('durasi dashboard manusiawi, bukan menit/mnt mentah',
    read('resources/js/lib/format.js').includes('durationMinutes')
    && allJs.every(([, src]) => !/\}\s*mnt\b/.test(src)
        && !/\$\{[^}]*minutes\}\s*menit/.test(src)));

// Redesign total 2027-01-01: tema lewat token resmi defineTheme,
// layout aplikasi (breadcrumb/login brand/kartu statistik), CSS
// responsif, dan tetap tanpa override internal Astryx.
const appCss = read('resources/css/app.css');
const appJsx = read('resources/js/app.jsx');
check('tema Astryx lewat token defineTheme (aksen emerald + latar slate)',
    appJsx.includes('defineTheme')
    && appJsx.includes("'--color-accent'")
    && appJsx.includes("'--color-background-body'"));
check('layout redesign: breadcrumb + chip pengguna + brand Nezha Workforce',
    layout.includes('hr-breadcrumb')
    && layout.includes('hr-user-chip')
    && layout.includes('Nezha Workforce'));
check('login redesign panel brand + form Astryx',
    read('resources/js/pages/Admin/Login.jsx').includes('login-brand')
    && read('resources/js/pages/Admin/Login.jsx').includes('TextInput'));
check('CSS responsif HP/tablet + tabel kartu berlabel + reduced motion',
    appCss.includes('@media (max-width: 1024px)')
    && appCss.includes('@media (max-width: 760px)')
    && appCss.includes('attr(data-label)')
    && appCss.includes('prefers-reduced-motion'));
check('tanpa override internal Astryx di CSS aplikasi',
    !/astryx/i.test(appCss.replace(/\/\*[\s\S]*?\*\//g, ''))
    && !/\[data-astryx/.test(appCss));

// Mobile drawer/form/header 2027-01-01 (laporan Dadan): segmented
// membungkus grid 2 kolom, drawer lebar penuh HP, aksi halaman di
// baris judul (bukan TopNav), teks internal Astryx bahasa Indonesia
// lewat InternationalizationProvider resmi.
check('segmented responsif grid 2 kolom di layar sempit (label tidak kepotong)',
    engine.includes('ResponsiveSegmented')
    && engine.includes('useNarrowViewport')
    && engine.includes('hr-segmented-grid')
    && appCss.includes('.hr-segmented-grid'));
check('drawer lebar penuh mobile + padding sheet tunggal',
    allJs.filter(([, src]) => src.includes('<Drawer'))
        .every(([, src]) => src.includes('isFullWidthOnMobile')
            && src.includes('padding={0}')));
check('aksi halaman di baris judul, bukan endContent TopNav',
    layout.includes('hr-page-actions')
    && !layout.includes('endContent={actions'));
check('teks internal Astryx bahasa Indonesia via i18n overrides resmi',
    appJsx.includes('InternationalizationProvider')
    && appJsx.includes('locale="id-ID"')
    && appJsx.includes("'@astryx.field.required': 'Wajib diisi'")
    && appJsx.includes("'@astryx.timeInput.placeholder': 'Pilih jam'")
    && appJsx.includes("'@astryx.dateTimeInput.timePlaceholder': 'Pilih jam'"));

// Redesign total dev.meta.ai + drawer full + anti-lag 2027-01-01.
const appDrawer = read('resources/js/components/hr/AppDrawer.jsx');
check('drawer bersama full layar <=760px + header sticky judul/tutup',
    appDrawer.includes('useViewportAtMost(760)')
    && appDrawer.includes("fullScreen ? '100vw'")
    && appDrawer.includes('hr-drawer-head')
    && appDrawer.includes('aria-label="Tutup"')
    && allJs.filter(([, src]) => src.includes('<Drawer')).length === 1
    && appCss.includes('.hr-drawer-head')
    && appCss.includes('env(safe-area-inset-bottom'));
check('margin konten tidak bocor ke dialog (akar strip kanan drawer)',
    appCss.includes('.hr-main > *:not(dialog)')
    && !/\.hr-main > \* \{ margin-inline/.test(appCss));
check('dialog form lebar penuh mobile tanpa celah samping',
    !allJs.some(([, src]) => src.includes('calc(100vw - 24px)')));
check('bahasa desain Meta: aksen biru token resmi + kartu datar hairline',
    appJsx.includes("'--color-accent': ['#0064d1'")
    && appCss.includes('--blue-600: #0064d1')
    && appCss.includes('--border: #e4e6eb'));
check('anti-lag: prefetch menu saat idle + cache opsi picker',
    layout.includes('router.prefetch')
    && layout.includes('requestIdleCallback')
    && apiLib.includes('OPTIONS_TTL_MS')
    && apiLib.includes("path === '/api/hr/options'"));

console.log(failures ? `\n${failures} kontrak GAGAL` : '\nSemua kontrak panel lolos.');
process.exit(failures ? 1 : 0);
