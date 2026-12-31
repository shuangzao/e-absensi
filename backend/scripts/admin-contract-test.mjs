// Tes kontrak panel admin <-> handler backend (statis, tanpa server).
// Membaca sumber panel + handler Rust dan memastikan field/enum yang
// dikirim panel sama dengan yang dibaca backend. Jalankan:
//   node scripts/admin-contract-test.mjs
import { readFileSync } from 'node:fs';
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

// 5. Pengumuman: tidak ada audiens office, divisi wajib picker.
check('panel pengumuman tanpa office, division_id null untuk all',
    !page('Announcements').includes("'office'")
    && page('Announcements').includes('division_id: payload.audience')
    && page('Announcements').includes("type: 'division'"));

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
    && layout.includes("['/admin/hr/payslips', 'Slip Gaji', ADMIN]")
    && layout.includes("['/admin/hr/audit', 'Audit', ADMIN]"));

// 9. CSRF mutasi cookie.
check('panel kirim X-CSRF-TOKEN/X-XSRF-TOKEN bila tersedia',
    engine.includes('X-CSRF-TOKEN') && engine.includes('X-XSRF-TOKEN')
    && engine.includes('csrf-token'));

// 10. Label keputusan audit persetujuan.
check('label decision_label tampil di WFH/reimbursement/audit',
    ['Wfh', 'Reimbursements', 'Audit'].every((n) => page(n).includes('decision_label')));

// 11. Field edit WFH/reimbursement/dokumen sesuai handler kanonik.
check('panel edit WFH field start/end/reason/location_note',
    ['start_date', 'end_date', 'reason', 'location_note']
        .every((f) => page('Wfh').includes(`name: '${f}'`)));
check('panel edit reimbursement field title/category/amount/expense_date/description',
    ['title', 'category', 'amount', 'expense_date', 'description']
        .every((f) => page('Reimbursements').includes(`name: '${f}'`)));

console.log(failures ? `\n${failures} kontrak GAGAL` : '\nSemua kontrak panel lolos.');
process.exit(failures ? 1 : 0);
