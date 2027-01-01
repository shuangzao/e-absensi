#!/usr/bin/env python3
"""Uji integrasi workflow persetujuan bertingkat E-ABSENSI.

Pakai: workflow-test.py BASE_URL ADMIN_USERNAME ADMIN_PASSWORD [DB_PATH]
DB_PATH opsional (SQLite lokal) untuk memundurkan due_at saat uji
eskalasi SLA. Jalankan ke server uji dengan database segar:
definisi bawaan + pengguna uji dibuat di sana.
"""
import datetime as dt
import json
import sqlite3
import sys
import time
import urllib.error
import urllib.request

BASE = sys.argv[1].rstrip('/')
ADMIN_USER = sys.argv[2]
ADMIN_PASS = sys.argv[3]
DB_PATH = sys.argv[4] if len(sys.argv) > 4 else None
suffix = str(int(time.time()))[-6:]
results = []


def jcall(method, path, body=None, token=None):
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(BASE + path, data=data, method=method)
    req.add_header('Content-Type', 'application/json')
    if token:
        req.add_header('Authorization', f'Bearer {token}')
    try:
        with urllib.request.urlopen(req, timeout=60) as response:
            return response.status, json.loads(response.read().decode() or '{}')
    except urllib.error.HTTPError as error:
        raw = error.read().decode('utf-8', 'replace')
        try:
            return error.code, json.loads(raw)
        except Exception:
            return error.code, {'_raw': raw[:400]}


def check(name, cond, detail=''):
    results.append((name, bool(cond)))
    print(('PASS' if cond else 'FAIL'), name, '' if cond else detail)


status, body = jcall('POST', '/api/auth/login',
                     {'username': ADMIN_USER, 'password': ADMIN_PASS})
check('login admin/owner', status == 200 and body.get('token'), f'{status} {body}')
admin = body['token']


def make_user(label, prefix, role=None, position=None, supervisor_id=None):
    uname = f'wf{prefix}{suffix}'
    st, bd = jcall('POST', '/api/auth/register', {
        'name': label, 'username': uname, 'email': f'{uname}@example.com',
        'password': 'rahasia-uji-123', 'device_id': f'device-{prefix}-{suffix}'})
    uid = (bd.get('user') or {}).get('id') or bd.get('id')
    check(f'register {prefix} pending', st == 202 and uid, f'{st} {bd}')
    st, bd = jcall('POST', f'/api/admin/employees/{uid}/approve-registration',
                   {}, admin)
    check(f'approve registrasi {prefix}', st == 200, f'{st} {bd}')
    patch = {}
    if role:
        patch['role'] = role
    if position:
        patch['position'] = position
    if supervisor_id:
        patch['supervisor_id'] = supervisor_id
    if patch:
        st, bd = jcall('POST', f'/api/admin/employees/{uid}', patch, admin)
        check(f'atur {prefix} {patch}', st == 200, f'{st} {bd}')
    st, bd = jcall('POST', '/api/auth/login',
                   {'username': uname, 'password': 'rahasia-uji-123'})
    check(f'login {prefix}', st == 200 and bd.get('token'), f'{st} {bd}')
    return bd['token'], uid


atasan, atasan_id = make_user('Atasan Workflow', 'atasan', 'supervisor', 'Kepala Tim')
manajer, manajer_id = make_user('Manajer Workflow', 'manajer', 'manager', 'Manajer Operasional')
hr, hr_id = make_user('HR Workflow', 'hr', 'hr', 'Staf HR', supervisor_id=atasan_id)
bawahan, bawahan_id = make_user('Bawahan Workflow', 'bawahan', None, 'Staf Uji',
                                supervisor_id=atasan_id)
pengganti, pengganti_id = make_user('Pengganti Workflow', 'pengganti', None, 'Staf Pengganti')

# --- Definisi bawaan ---
status, body = jcall('GET', '/api/workflow/definitions', token=admin)
defs = {d['kind']: d for d in body.get('definitions', [])}
check('definisi 7 jenis ter-seed', status == 200 and len(defs) == 7,
      f'{status} {list(defs)}')
check('cuti bawaan atasan->manajer(>=3 hari)->HR',
      [s['approver_type'] for s in defs['leave']['steps']] == ['supervisor', 'role', 'role']
      and defs['leave']['steps'][1].get('condition_min_days') == 3
      and defs['leave']['steps'][2].get('approver_role') == 'hr',
      f"{defs.get('leave')}")
check('reimbursement bawaan owner bersyarat nominal',
      defs['reimbursement']['steps'][-1].get('approver_role') == 'owner'
      and defs['reimbursement']['steps'][-1].get('condition_min_amount') == 5000000,
      f"{defs.get('reimbursement')}")
status, body = jcall('PUT', '/api/workflow/definitions/leave',
                     {'mode': 'sequential', 'is_active': True, 'steps': []}, bawahan)
check('karyawan tidak bisa ubah definisi', status == 403, f'{status} {body}')

# --- Cuti 1 hari: atasan -> HR (manajer ter-skip) ---
status, body = jcall('POST', '/api/leave', {
    'type': 'cuti', 'start_date': '2027-03-01', 'end_date': '2027-03-01',
    'reason': 'Uji workflow cuti 1 hari'}, bawahan)
leave1 = body.get('leave', {}).get('id')
wf = body.get('workflow') or {}
check('cuti 1 hari alur 2 tahap', status == 201 and wf.get('total_steps') == 2,
      f'{status} {body}')
status, body = jcall('POST', f'/api/approvals/leave/{leave1}/approve', {}, hr)
check('HR belum giliran ditolak workflow_waiting',
      status == 403 and body.get('code') == 'workflow_waiting', f'{status} {body}')
status, body = jcall('GET', '/api/approvals', token=hr)
check('antrean HR belum berisi cuti tahap atasan',
      not any(i.get('id') == leave1 for i in body.get('approvals', [])), f'{body}')
status, body = jcall('GET', '/api/workflow/my-tasks', token=atasan)
check('my-tasks atasan berisi cuti',
      any(t.get('subject_id') == leave1 for t in body.get('tasks', [])), f'{body}')
status, body = jcall('POST', f'/api/approvals/leave/{leave1}/approve',
                     {'note': 'Setuju tahap atasan'}, atasan)
check('atasan setuju -> lanjut tahap HR, belum final',
      status == 200 and body.get('status') == 'pending'
      and 'Tahap 2 dari 2' in (body.get('workflow') or {}).get('workflow_label', ''),
      f'{status} {body}')
status, body = jcall('GET', '/api/leave', token=bawahan)
mine = [i for i in body.get('leaves', []) if i.get('id') == leave1]
check('status cuti masih pending sesudah tahap 1',
      mine and mine[0].get('status') == 'pending', f'{body}')
status, body = jcall('POST', f'/api/approvals/leave/{leave1}/approve',
                     {'note': 'Setuju HR'}, hr)
check('HR setuju -> final disetujui',
      status == 200 and body.get('status') == 'disetujui', f'{status} {body}')
status, body = jcall('GET', f'/api/workflow/instance?kind=leave&subject_id={leave1}',
                     token=bawahan)
wf = body.get('workflow') or {}
check('timeline selesai nama+jabatan+NIK peninjau',
      wf.get('status') == 'approved' and len(wf.get('tasks', [])) == 2
      and all(t.get('decided_by_name') for t in wf['tasks'])
      and all(t.get('assignee_employee_number') or t.get('assignee_role_label')
              for t in wf['tasks']),
      f'{body}')

# --- Cuti 4 hari: atasan -> manajer -> HR ---
status, body = jcall('POST', '/api/leave', {
    'type': 'cuti', 'start_date': '2027-03-08', 'end_date': '2027-03-11',
    'reason': 'Uji workflow cuti 4 hari'}, bawahan)
leave4 = body.get('leave', {}).get('id')
check('cuti 4 hari alur 3 tahap',
      (body.get('workflow') or {}).get('total_steps') == 3, f'{body}')
jcall('POST', f'/api/approvals/leave/{leave4}/approve', {}, atasan)
status, body = jcall('POST', f'/api/approvals/leave/{leave4}/approve', {}, hr)
check('HR loncat manajer ditolak', status == 403, f'{status} {body}')
status, body = jcall('POST', f'/api/approvals/leave/{leave4}/approve', {}, manajer)
check('manajer setuju tahap 2', status == 200 and body.get('status') == 'pending',
      f'{status} {body}')
status, body = jcall('POST', f'/api/approvals/leave/{leave4}/approve', {}, hr)
check('HR final cuti 4 hari', status == 200 and body.get('status') == 'disetujui',
      f'{status} {body}')

# --- Reimbursement besar sampai Owner; kecil ditolak di HR ---
status, body = jcall('POST', '/api/reimbursements', {
    'title': 'Uji besar', 'amount': 6000000, 'expense_date': (dt.date.today() - dt.timedelta(days=1)).isoformat(),
    'category': 'operasional', 'description': 'Uji workflow'}, bawahan)
reimb_big = body.get('reimbursement', {}).get('id')
check('reimbursement 6jt alur 3 tahap',
      (body.get('workflow') or {}).get('total_steps') == 3, f'{body}')
jcall('POST', f'/api/reimbursements/{reimb_big}/approve', {}, atasan)
status, body = jcall('POST', f'/api/reimbursements/{reimb_big}/approve', {}, admin)
check('owner loncat HR ditolak', status == 403, f'{status} {body}')
jcall('POST', f'/api/reimbursements/{reimb_big}/approve', {}, hr)
status, body = jcall('POST', f'/api/reimbursements/{reimb_big}/approve', {}, admin)
check('owner final reimbursement besar',
      status == 200 and body.get('reimbursement', {}).get('status') == 'disetujui',
      f'{status} {body}')
status, body = jcall('POST', '/api/reimbursements', {
    'title': 'Uji kecil', 'amount': 100000, 'expense_date': (dt.date.today() - dt.timedelta(days=1)).isoformat(),
    'category': 'umum', 'description': 'Uji tolak'}, bawahan)
reimb_small = body.get('reimbursement', {}).get('id')
check('reimbursement kecil alur 2 tahap',
      (body.get('workflow') or {}).get('total_steps') == 2, f'{body}')
jcall('POST', f'/api/reimbursements/{reimb_small}/approve', {}, atasan)
status, body = jcall('POST', f'/api/reimbursements/{reimb_small}/reject',
                     {'note': 'Bukti kurang'}, hr)
check('tolak di HR final ditolak',
      status == 200 and body.get('reimbursement', {}).get('status') == 'ditolak',
      f'{status} {body}')

# --- Delegasi: atasan cuti, pengganti memutuskan WFH ---
today = dt.date.today()
status, body = jcall('POST', '/api/workflow/delegations', {
    'delegate_id': pengganti_id,
    'starts_at': today.isoformat(),
    'ends_at': (today + dt.timedelta(days=7)).isoformat(),
    'reason': 'Atasan cuti'}, atasan)
check('buat delegasi', status == 201, f'{status} {body}')
status, body = jcall('POST', '/api/wfh', {
    'start_date': '2027-03-15', 'end_date': '2027-03-15',
    'reason': 'Uji delegasi WFH', 'location_note': 'Rumah'}, bawahan)
wfh1 = body.get('wfh', {}).get('id')
check('WFH 1 hari alur 1 tahap', (body.get('workflow') or {}).get('total_steps') == 1,
      f'{body}')
status, body = jcall('GET', '/api/wfh/approvals', token=pengganti)
check('antrean delegasi berisi WFH',
      any(i.get('id') == wfh1 for i in body.get('approvals', [])), f'{body}')
status, body = jcall('POST', f'/api/wfh/{wfh1}/approve', {}, pengganti)
check('pengganti memutuskan WFH final',
      status == 200 and body.get('wfh', {}).get('status') == 'disetujui',
      f'{status} {body}')
status, body = jcall('GET', f'/api/workflow/instance?kind=wfh&subject_id={wfh1}',
                     token=atasan)
task = (body.get('workflow') or {}).get('tasks', [{}])[0]
check('audit delegasi atas nama atasan',
      'Atasan Workflow' in (task.get('on_behalf_of_name') or ''), f'{body}')

# --- Konfigurasi paralel semua (WFH) ---
status, body = jcall('PUT', '/api/workflow/definitions/wfh', {
    'name': 'WFH paralel', 'mode': 'parallel_all', 'is_active': True,
    'steps': [
        {'approver_type': 'supervisor', 'sla_hours': 24,
         'escalate_to_role': 'manager'},
        {'approver_type': 'role', 'approver_role': 'hr', 'sla_hours': 48,
         'escalate_to_role': 'owner'},
    ]}, admin)
check('simpan definisi paralel semua', status == 200, f'{status} {body}')
status, body = jcall('POST', '/api/wfh', {
    'start_date': '2027-03-16', 'end_date': '2027-03-16',
    'reason': 'Uji paralel WFH', 'location_note': 'Rumah'}, bawahan)
wfh2 = body.get('wfh', {}).get('id')
status, body = jcall('POST', f'/api/wfh/{wfh2}/approve', {}, hr)
check('paralel: HR duluan boleh, belum final',
      status == 200 and body.get('wfh', {}).get('status') == 'pending',
      f'{status} {body}')
status, body = jcall('POST', f'/api/wfh/{wfh2}/approve', {}, atasan)
check('paralel: atasan melengkapi -> final',
      status == 200 and body.get('wfh', {}).get('status') == 'disetujui',
      f'{status} {body}')

# --- Konfigurasi paralel satu (lembur) ---
status, body = jcall('PUT', '/api/workflow/definitions/overtime', {
    'name': 'Lembur paralel satu', 'mode': 'parallel_any', 'is_active': True,
    'steps': [
        {'approver_type': 'supervisor', 'sla_hours': 24},
        {'approver_type': 'role', 'approver_role': 'hr', 'sla_hours': 24},
    ]}, admin)
check('simpan definisi paralel satu', status == 200, f'{status} {body}')
status, body = jcall('POST', '/api/overtime', {
    'date': '2027-03-01', 'start_time': '18:00', 'end_time': '20:00',
    'reason': 'Uji paralel satu lembur'}, bawahan)
overtime1 = body.get('overtime', {}).get('id')
status, body = jcall('POST', f'/api/approvals/overtime/{overtime1}/approve', {}, hr)
check('paralel satu: HR saja final',
      status == 200 and body.get('status') == 'disetujui', f'{status} {body}')
status, body = jcall(
    'GET', f'/api/workflow/instance?kind=overtime&subject_id={overtime1}', token=atasan)
tasks = (body.get('workflow') or {}).get('tasks', [])
check('paralel satu: langkah lain skipped',
      any(t.get('status') == 'skipped' for t in tasks), f'{body}')

# --- Eskalasi SLA (butuh DB lokal untuk memundurkan due_at) ---
status, body = jcall('PUT', '/api/workflow/definitions/leave', {
    'name': 'Cuti eskalasi uji', 'mode': 'sequential', 'is_active': True,
    'steps': [
        {'approver_type': 'supervisor', 'sla_hours': 1,
         'escalate_to_role': 'hr'},
    ]}, admin)
check('simpan definisi eskalasi', status == 200, f'{status} {body}')
status, body = jcall('POST', '/api/leave', {
    'type': 'izin', 'start_date': '2027-03-22', 'end_date': '2027-03-22',
    'reason': 'Uji eskalasi SLA'}, bawahan)
leave_esc = body.get('leave', {}).get('id')
if DB_PATH:
    conn = sqlite3.connect(DB_PATH)
    conn.execute(
        "UPDATE workflow_tasks SET due_at='2020-01-01 00:00:00' "
        "WHERE instance_id IN (SELECT id FROM workflow_instances "
        "WHERE kind='leave' AND subject_id=?)", (leave_esc,))
    conn.commit()
    conn.close()
    status, body = jcall('POST', '/api/workflow/escalate-due', {}, admin)
    check('eskalasi jatuh tempo jalan',
          status == 200 and body.get('escalated', 0) >= 1, f'{status} {body}')
    status, body = jcall('POST', f'/api/approvals/leave/{leave_esc}/approve', {}, hr)
    check('HR hasil eskalasi bisa final',
          status == 200 and body.get('status') == 'disetujui', f'{status} {body}')
    status, body = jcall(
        'GET', f'/api/workflow/instance?kind=leave&subject_id={leave_esc}', token=admin)
    task = (body.get('workflow') or {}).get('tasks', [{}])[0]
    check('timeline mencatat eskalasi',
          bool(task.get('escalated_at')), f'{body}')
else:
    print('SKIP eskalasi SLA (DB_PATH tidak diberikan)')

# --- Audit workflow tercatat ---
status, body = jcall('GET', '/api/admin/audit-logs', token=admin)
actions = {row.get('action') for row in
           (body.get('audit_logs') or body.get('items') or body.get('data') or [])}
check('audit workflow tercatat',
      {'workflow.started', 'workflow.step_approved', 'workflow.completed',
       'workflow.delegation_created'} <= actions,
      f'{status} {sorted(a for a in actions if a)}')

failed = [name for name, ok in results if not ok]
print(f'\n{len(results) - len(failed)}/{len(results)} lolos')
if failed:
    print('GAGAL:', failed)
    sys.exit(1)
