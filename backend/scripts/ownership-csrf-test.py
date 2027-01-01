#!/usr/bin/env python3
"""Uji ownership Layanan Karyawan + CSRF dashboard + lifecycle.

Pakai: ownership-csrf-test.py BASE_URL ADMIN_USERNAME ADMIN_PASSWORD

Membuat karyawan A (pemilik data), B (karyawan lain), dan atasan A.
B tidak boleh melihat/mengubah data A (WFH, reimbursement, izin,
lembur, dokumen, slip, lifecycle, daftar generik HR); pemilik,
atasan langsung, dan owner/HR tetap bisa. Bagian CSRF memakai sesi
cookie panel admin seperti browser: login, reload, halaman dibuka
sebelum login, token salah ditolak, aksi mutasi berhasil.
"""
import http.cookiejar
import json
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

BASE = sys.argv[1].rstrip('/')
ADMIN_USER = sys.argv[2]
ADMIN_PASS = sys.argv[3]
suffix = str(int(time.time()))[-6:]
results = []


def call(method, path, body=None, token=None, headers=None, opener=None):
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(BASE + path, data=data, method=method)
    req.add_header('Content-Type', 'application/json')
    if token:
        req.add_header('Authorization', f'Bearer {token}')
    for key, value in (headers or {}).items():
        req.add_header(key, value)
    open_fn = opener.open if opener else urllib.request.urlopen
    try:
        with open_fn(req, timeout=60) as response:
            return response.status, dict(response.headers), response.read().decode('utf-8', 'replace')
    except urllib.error.HTTPError as error:
        return error.code, dict(error.headers), error.read().decode('utf-8', 'replace')


def jcall(method, path, body=None, token=None, headers=None, opener=None):
    status, hdrs, raw = call(method, path, body, token, headers, opener)
    try:
        return status, hdrs, json.loads(raw)
    except Exception:
        return status, hdrs, {'_raw': raw[:400]}


def check(name, cond, detail=''):
    results.append((name, bool(cond)))
    print(('PASS' if cond else 'FAIL'), name, '' if cond else detail)


def ids_of(body):
    items = body.get('items') or body.get('data') or []
    return [i.get('id') for i in items if isinstance(i, dict)]


# ---------- Setup akun ----------
status, _, body = jcall('POST', '/api/auth/login',
                        {'username': ADMIN_USER, 'password': ADMIN_PASS})
check('login admin API', status == 200, f'{status} {body}')
admin = body.get('token')
check('health versi 0.2.6', jcall('GET', '/api/health')[2].get('version') == '0.2.6',
      str(jcall('GET', '/api/health')[2]))


def make_user(label, prefix):
    uname = f'{prefix}{suffix}'
    st, _, bd = jcall('POST', '/api/auth/register', {
        'name': label, 'username': uname, 'email': f'{uname}@example.com',
        'password': 'rahasia-uji-123', 'device_id': f'device-{prefix}-{suffix}'})
    uid = bd.get('user', {}).get('id')
    check(f'register {prefix} pending', st == 202 and uid, f'{st} {bd}')
    st, _, bd = jcall('POST', f'/api/admin/employees/{uid}/approve-registration', {}, admin)
    check(f'approve registrasi {prefix}', st == 200, f'{st} {bd}')
    st, _, bd = jcall('POST', '/api/auth/login',
                      {'username': uname, 'password': 'rahasia-uji-123'})
    check(f'login {prefix}', st == 200 and bd.get('token'), f'{st} {bd}')
    return bd.get('token'), uid


tok_a, id_a = make_user('Pemilik Uji', 'pemilik')
tok_b, id_b = make_user('Orang Lain Uji', 'oranglain')
tok_s, id_s = make_user('Atasan Uji', 'atasanuji')
tok_hr, id_hr = make_user('HR Uji', 'hruji')
jcall('POST', f'/api/admin/employees/{id_hr}', {'role': 'hr', 'position': 'HRD'}, admin)
st, _, bd = jcall('POST', '/api/auth/login',
                  {'username': f'hruji{suffix}', 'password': 'rahasia-uji-123'})
tok_hr = bd.get('token')
jcall('POST', f'/api/admin/employees/{id_s}', {'role': 'supervisor', 'position': 'Kepala Tim'}, admin)
jcall('POST', f'/api/admin/employees/{id_a}',
      {'supervisor_id': id_s, 'position': 'Staf Uji'}, admin)
st, _, bd = jcall('POST', '/api/auth/login',
                  {'username': f'atasanuji{suffix}', 'password': 'rahasia-uji-123'})
tok_s = bd.get('token')

# ---------- Data milik A ----------
st, _, bd = jcall('POST', '/api/wfh', {
    'start_date': '2027-02-01', 'end_date': '2027-02-02',
    'reason': 'WFH rahasia pemilik', 'location_note': 'Rumah'}, tok_a)
check('A buat WFH', st == 201, f'{st} {bd}')
wfh_id = (bd.get('wfh') or bd.get('item') or {}).get('id')

st, _, bd = jcall('POST', '/api/reimbursements', {
    'title': 'Klaim rahasia pemilik', 'category': 'transportasi',
    'amount': 123000, 'expense_date': '2026-12-15',
    'description': 'uji', 'payment_method': 'transfer'}, tok_a)
check('A buat reimbursement', st == 201, f'{st} {bd}')
reimb_id = (bd.get('reimbursement') or bd.get('item') or {}).get('id')

st, _, bd = jcall('POST', '/api/leave', {
    'type': 'izin', 'start_date': '2027-03-01', 'end_date': '2027-03-01',
    'reason': 'Izin rahasia pemilik'}, tok_a)
check('A buat izin', st in (200, 201), f'{st} {bd}')
leave_id = (bd.get('leave') or bd.get('item') or {}).get('id')

import base64 as _b64
st, _, bd = jcall('POST', '/api/documents', {
    'title': 'Dokumen rahasia pemilik', 'category': 'identitas',
    'visibility': 'private',
    'attachment_base64': _b64.b64encode(b'%PDF-1.4 uji').decode(),
    'attachment_name': 'uji.pdf', 'attachment_mime': 'application/pdf'}, tok_a)
check('A buat dokumen privat', st == 201, f'{st} {bd}')
doc_id = (bd.get('document') or bd.get('item') or {}).get('id')

st, _, bd = jcall('POST', '/api/admin/payslips', {
    'user_id': id_a, 'period': '2026-12', 'gross_amount': 5000000,
    'deduction_amount': 0, 'status': 'published'}, admin)
check('admin buat slip A', st in (200, 201), f'{st} {bd}')
slip_id = (bd.get('payslip') or bd.get('item') or {}).get('id')

# ---------- B tidak boleh lihat/ubah data A ----------
for name, path in [
        ('WFH', f'/api/wfh/{wfh_id}'), ('WFH generik', f'/api/hr/wfh/{wfh_id}'),
        ('reimbursement', f'/api/reimbursements/{reimb_id}'),
        ('izin', f'/api/leave/{leave_id}'),
        ('dokumen', f'/api/documents/{doc_id}'),
        ('slip', f'/api/payslips/{slip_id}')]:
    st, _, bd = jcall('GET', path, token=tok_b)
    check(f'B ditolak detail {name} A', st in (403, 404), f'{st} {bd}')

for resource, target in [('wfh', wfh_id), ('reimbursements', reimb_id),
                         ('leave', leave_id), ('documents', doc_id),
                         ('payslips', slip_id)]:
    st, _, bd = jcall('GET', f'/api/hr/{resource}?per_page=100', token=tok_b)
    check(f'daftar {resource} B tanpa data A',
          st == 200 and target not in ids_of(bd), f'{st} {ids_of(bd)}')
    st, _, bd = jcall('GET', f'/api/hr/{resource}?user_id={id_a}&per_page=100', token=tok_b)
    check(f'filter user_id {resource} B tetap tanpa data A',
          st == 200 and target not in ids_of(bd), f'{st} {ids_of(bd)}')

st, _, bd = jcall('GET', '/api/wfh', token=tok_b)
check('daftar WFH kanonik B kosong dari data A',
      wfh_id not in [i.get('id') for i in bd.get('wfh_requests', [])], f'{st} {bd}')
st, _, bd = jcall('GET', '/api/reimbursements', token=tok_b)
check('daftar reimbursement kanonik B tanpa data A',
      reimb_id not in [i.get('id') for i in bd.get('reimbursements', bd.get('items', []))],
      f'{st} {bd}')
st, _, bd = jcall('GET', '/api/payslips', token=tok_b)
check('daftar slip B tanpa slip A',
      slip_id not in [i.get('id') for i in bd.get('payslips', [])], f'{st} {bd}')

# Mutasi B atas data A ditolak
st, _, bd = jcall('POST', f'/api/wfh/{wfh_id}', {'reason': 'diubah B'}, tok_b)
check('B ditolak ubah WFH A', st in (403, 404, 409, 422), f'{st} {bd}')
st, _, bd = jcall('POST', f'/api/wfh/{wfh_id}/approve', {}, tok_b)
check('B ditolak approve WFH A', st == 403, f'{st} {bd}')
st, _, bd = jcall('POST', f'/api/reimbursements/{reimb_id}/pay', {}, tok_b)
check('B ditolak bayar reimbursement A', st == 403, f'{st} {bd}')
st, _, bd = jcall('POST', f'/api/documents/{doc_id}/delete', {}, tok_b)
check('B ditolak hapus dokumen A', st == 403, f'{st} {bd}')
st, _, bd = jcall('POST', '/api/wfh', {
    'user_id': id_a, 'start_date': '2027-04-01', 'end_date': '2027-04-01',
    'reason': 'atas nama A'}, tok_b)
check('B ditolak buat WFH atas nama A', st == 403, f'{st} {bd}')
st, _, bd = jcall('GET', f'/api/admin/employees/{id_a}/documents', token=tok_b)
check('B ditolak dokumen admin A', st == 403, f'{st} {bd}')
st, _, bd = jcall('GET', f'/api/admin/employees/{id_a}/lifecycle', token=tok_b)
check('B ditolak lifecycle A', st == 403, f'{st} {bd}')
st, _, bd = jcall('GET', '/api/hr/audit', token=tok_b)
check('B ditolak audit', st == 403, f'{st} {bd}')

# Pemilik + atasan + HR tetap bisa
st, _, bd = jcall('GET', f'/api/wfh/{wfh_id}', token=tok_a)
check('A bisa lihat WFH sendiri', st == 200, f'{st} {bd}')
st, _, bd = jcall('GET', f'/api/wfh/{wfh_id}', token=tok_s)
check('atasan A bisa lihat WFH bawahan', st == 200, f'{st} {bd}')
st, _, bd = jcall('GET', f'/api/wfh/{wfh_id}', token=admin)
check('HR/owner bisa lihat WFH A', st == 200, f'{st} {bd}')
st, _, bd = jcall('GET', '/api/hr/wfh?per_page=100', token=admin)
check('daftar WFH HR memuat data A', wfh_id in ids_of(bd), f'{st} {ids_of(bd)}')

# Label nama+jabatan+NIK pada item WFH (reviewer/owner)
item = bd.get('items', [{}])[0] if bd.get('items') else {}
owner_keys = [k for k in item if 'owner' in k or 'employee' in k or 'reviewer' in k]
check('item WFH punya label pemilik (nama/jabatan/nomor)',
      any(item.get(k) for k in owner_keys), f'{owner_keys} {item}')

# ---------- Lifecycle ----------
st, _, bd = jcall('POST', f'/api/admin/employees/{id_a}/lifecycle', {
    'nik': '3200000000000001', 'join_date': '2026-01-05',
    'employment_status': 'aktif', 'employment_type': 'pkwtt'}, admin)
check('admin update lifecycle A', st == 200
      and bd.get('employee', {}).get('nik') == '3200000000000001', f'{st} {bd}')
st, _, bd = jcall('POST', f'/api/admin/employees/{id_a}/lifecycle/events', {
    'event_type': 'onboarding', 'effective_date': '2026-01-05',
    'note': 'Masuk kerja'}, admin)
check('admin catat peristiwa onboarding', st == 201
      and any(e.get('event_type') == 'onboarding' for e in bd.get('events', [])),
      f'{st} {bd}')
event = (bd.get('events') or [{}])[0]
check('peristiwa punya label pembuat nama/jabatan/nomor',
      bool(event.get('created_by_name')) and 'created_by_position' in event
      and 'created_by_employee_number' in event, f'{event}')
st, _, bd = jcall('GET', '/api/me/lifecycle', token=tok_a)
check('A lihat lifecycle sendiri', st == 200
      and bd.get('employee', {}).get('id') == id_a, f'{st} {bd}')
st, _, bd = jcall('POST', '/api/me/family', {
    'name': 'Keluarga Uji', 'relation': 'pasangan'}, tok_a)
check('A tambah keluarga sendiri', st == 201, f'{st} {bd}')
fam_id = (bd.get('family') or [{}])[0].get('id')
st, _, bd = jcall('POST', f'/api/me/family/{fam_id}/delete', {}, tok_b)
check('B ditolak hapus keluarga A', st == 404, f'{st} {bd}')
# Payroll tidak ikut: endpoint payroll baru tidak ada
st, _, bd = jcall('GET', '/api/admin/payroll/runs', token=admin)
check('endpoint payroll runs tidak dibangun (404)', st == 404, f'{st} {bd}')


# B juga ditolak permukaan admin/workflow lain
for name, path in [
        ('employees admin', '/api/admin/employees'),
        ('approvals admin', '/api/admin/approvals'),
        ('rekap admin', '/api/admin/reports/recap'),
        ('workflow instances', '/api/workflow/instances'),
        ('workflow definitions', '/api/workflow/definitions'),
        ('antrean approval', '/api/approvals'),
        ('antrean WFH', '/api/wfh/approvals')]:
    st, _, bd = jcall('GET', path, token=tok_b)
    check(f'B ditolak {name}', st == 403, f'{st} {bd}')
st, _, bd = jcall('POST', '/api/workflow/delegations', {
    'delegate_id': id_a, 'starts_at': '2027-01-02',
    'ends_at': '2027-01-31', 'reason': 'uji'}, tok_b)
check('karyawan biasa ditolak membuat delegasi persetujuan',
      st == 403, f'{st} {bd}')
st, _, bd = jcall('GET', '/api/hr/options', token=tok_b)
check('options karyawan hanya dirinya di employees',
      [e.get('id') for e in bd.get('employees', [])] == [id_b], f'{st} {bd}')

# ---------- CSRF dashboard (sesi cookie seperti browser) ----------
jar = http.cookiejar.CookieJar()
opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(jar))


def cookie_value(name):
    for c in jar:
        if c.name == name:
            return c.value
    return None


# Halaman dibuka sebelum login (dapat cookie sesi + XSRF awal)
st, hdrs, raw = call('GET', '/admin/login', opener=opener)
check('GET /admin/login sebelum login', st == 200, f'{st}')
xsrf_before = cookie_value('XSRF-TOKEN')
check('cookie XSRF-TOKEN diterbitkan sebelum login', bool(xsrf_before), str([c.name for c in jar]))

# Login panel: Inertia mengirim X-XSRF-TOKEN dari cookie (mentah)
headers = {'X-XSRF-TOKEN': xsrf_before or '', 'X-Inertia': 'true',
           'Origin': BASE, 'Sec-Fetch-Site': 'same-origin'}
st, hdrs, raw = call('POST', '/admin/login',
                     {'username': ADMIN_USER, 'password': ADMIN_PASS},
                     headers=headers, opener=opener)
check('POST /admin/login dengan XSRF cookie', st in (200, 302, 303), f'{st} {raw[:200]}')
check('cookie sesi admin diterbitkan', bool(cookie_value('eabsensi_admin')),
      str([c.name for c in jar]))

# Reload halaman admin sesudah login
st, hdrs, raw = call('GET', '/admin/hr/reimbursements', opener=opener)
check('GET halaman HR sesudah login (reload)', st == 200, f'{st}')
xsrf_after = cookie_value('XSRF-TOKEN')

# Mutasi dashboard: tandai reimbursement A sudah dibayar.
# Alur persetujuan dulu via API admin agar status bisa dibayar.
# Setujui semua tahap workflow (definisi bisa bertingkat bila
# script lain pernah mengubahnya): atasan lalu owner/HR.
st = 0
for approver in (tok_s, tok_hr, admin, tok_s, tok_hr, admin):
    st, _, bd = jcall('POST', f'/api/reimbursements/{reimb_id}/approve', {}, approver)
    if st != 200:
        break
check('atasan/HR setujui reimbursement A (semua tahap workflow)',
      st in (200, 403, 409), f'{st} {bd}')
browser_headers = {'Origin': BASE, 'Referer': BASE + '/admin/hr/reimbursements',
                   'Sec-Fetch-Site': 'same-origin',
                   'X-XSRF-TOKEN': xsrf_after or ''}
st, _, bd = jcall('POST', f'/api/reimbursements/{reimb_id}/pay', {},
                  headers=browser_headers, opener=opener)
check('mutasi cookie + XSRF segar berhasil (Sudah dibayar)',
      st == 200, f'{st} {bd}')

# Token salah + tanpa bukti same-origin harus ditolak
bad = {'X-XSRF-TOKEN': 'token-salah', 'Sec-Fetch-Site': 'cross-site',
       'Origin': 'https://situs-lain.example'}
st, _, bd = jcall('POST', f'/api/reimbursements/{reimb_id}/pay', {},
                  headers=bad, opener=opener)
check('mutasi cookie token salah cross-site ditolak CSRF',
      st == 403 and bd.get('code') == 'csrf_mismatch', f'{st} {bd}')

# Tanpa header XSRF tapi same-origin (fetch browser modern) lolos
st, _, bd = jcall('POST', '/api/hr/announcements', {
    'title': 'Pengumuman uji CSRF', 'body': 'isi', 'audience': 'all',
    'status': 'draft'}, headers={'Origin': BASE, 'Sec-Fetch-Site': 'same-origin'},
    opener=opener)
check('mutasi cookie same-origin tanpa XSRF header lolos',
      st in (200, 201), f'{st} {bd}')

print(f"\n{sum(1 for _, ok in results if ok)}/{len(results)} PASS")
sys.exit(0 if all(ok for _, ok in results) else 1)
