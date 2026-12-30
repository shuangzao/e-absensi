#!/usr/bin/env python3
"""Uji alur lengkap e-absensi: register, wajah, absensi, istirahat,
approval admin, dan panel Inertia.

Pakai: flow-test.py BASE_URL ADMIN_USERNAME ADMIN_PASSWORD
Membuat satu pengguna uji (username uji<timestamp>); hapus sesudahnya
dari database bila dijalankan ke produksi.
"""
import base64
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


JPEG = base64.b64encode(b'\xff\xd8\xff\xe0' + b'\x00' * 64 + b'\xff\xd9').decode()
TEMPLATE = [0.30, 0.40, 0.70, 0.40, 0.50, 0.55, 0.40, 0.75, 0.60, 0.75,
            0.20, 0.20, 0.80, 0.20, 0.50, 0.90, 0.35, 0.60, 0.65, 0.60]
OTHER = [0.10, 0.15, 0.90, 0.15, 0.50, 0.75, 0.20, 0.95, 0.80, 0.95,
         0.02, 0.02, 0.98, 0.02, 0.50, 0.99, 0.15, 0.45, 0.85, 0.45]
DEVICE = 'device-test-' + suffix
LOC = {'lat': -6.8579, 'lng': 107.9203, 'accuracy': 10, 'is_mock': False,
       'timestamp': int(time.time() * 1000)}

status, _, body = jcall('GET', '/api/health')
check('health', status == 200 and body.get('status') == 'ok', f'{status} {body}')

username = f'uji{suffix}'
status, _, body = jcall('POST', '/api/auth/register', {
    'name': 'Pengguna Uji', 'username': username,
    'email': f'{username}@example.com', 'password': 'rahasia-uji-123',
    'device_id': DEVICE})
check('register', status == 201 and body.get('token'), f'{status} {body}')
token = body.get('token', '')
user_id = body.get('user', {}).get('id')

checkin = {**LOC, 'selfie_base64': JPEG, 'face_template': TEMPLATE, 'device_id': DEVICE}
status, _, body = jcall('POST', '/api/attendance/check-in', checkin, token)
check('check-in sebelum enroll ditolak face_not_enrolled',
      status == 422 and body.get('code') == 'face_not_enrolled', f'{status} {body}')

status, _, body = jcall('GET', '/api/face/status', token=token)
check('face status belum enroll',
      status == 200 and body.get('enrolled') is False, f'{status} {body}')

status, _, body = jcall('POST', '/api/face/enroll', {
    'template': TEMPLATE, 'face_template': TEMPLATE,
    'detail': {'template_version': 1, 'source': 'test'},
    'selfie_base64': JPEG, 'device_id': DEVICE}, token)
check('face enroll', status in (200, 201) and body.get('enrolled') is True, f'{status} {body}')

status, _, body = jcall('GET', '/api/face/status', token=token)
check('face status terdaftar',
      status == 200 and body.get('enrolled') is True, f'{status} {body}')

status, _, body = jcall('POST', '/api/attendance/check-in',
                        {**checkin, 'face_template': OTHER}, token)
check('check-in wajah lain ditolak face_mismatch',
      status == 422 and body.get('code') == 'face_mismatch', f'{status} {body}')

status, _, body = jcall('POST', '/api/attendance/check-in',
                        {**checkin, 'device_id': 'device-asing-123'}, token)
check('check-in device asing ditolak device_mismatch',
      status == 422 and body.get('code') == 'device_mismatch', f'{status} {body}')

status, _, body = jcall('POST', '/api/attendance/check-in',
                        {**LOC, 'face_template': TEMPLATE, 'device_id': DEVICE}, token)
check('check-in tanpa selfie ditolak selfie_required',
      status == 422 and body.get('code') == 'selfie_required', f'{status} {body}')

status, _, body = jcall('POST', '/api/attendance/check-in',
                        {**checkin, 'is_mock': True}, token)
check('check-in mock GPS ditolak',
      status == 422 and body.get('code') == 'mock_location', f'{status} {body}')

status, _, body = jcall('POST', '/api/attendance/check-in', checkin, token)
check('check-in sesudah enroll diterima',
      status == 201 and body.get('attendance', {}).get('face_verified') is True,
      f'{status} {body}')

status, _, body = jcall('POST', '/api/attendance/break-start',
                        {'timestamp': int(time.time() * 1000), 'device_id': DEVICE}, token)
check('break-start',
      status == 200 and body.get('attendance', {}).get('on_break') is True,
      f'{status} {body}')

status, _, body = jcall('POST', '/api/attendance/break-start', {'device_id': DEVICE}, token)
check('break-start dobel ditolak',
      status == 409 and body.get('code') == 'already_on_break', f'{status} {body}')

status, _, body = jcall('GET', '/api/dashboard', token=token)
check('dashboard on_break', status == 200 and body.get('on_break') is True
      and body.get('today', {}).get('break_status') == 'sedang_istirahat',
      f'{status} {body}')

status, _, body = jcall('POST', '/api/attendance/check-out', checkin, token)
check('check-out saat istirahat ditolak',
      status == 409 and body.get('code') == 'still_on_break', f'{status} {body}')

status, _, body = jcall('POST', '/api/attendance/break-end', {'device_id': DEVICE}, token)
check('break-end', status == 200 and 'break_minutes' in body, f'{status} {body}')

status, _, body = jcall('POST', '/api/leave', {
    'type': 'izin', 'start_date': '2027-01-05', 'end_date': '2027-01-05',
    'reason': 'Uji approval'}, token)
check('buat izin', status == 201, f'{status} {body}')
leave_id = body.get('leave', {}).get('id')

status, _, body = jcall('POST', '/api/overtime', {
    'date': '2027-01-04', 'start_time': '17:00', 'end_time': '19:00',
    'reason': 'Uji approval lembur'}, token)
check('buat lembur', status == 201, f'{status} {body}')
overtime_id = body.get('overtime', {}).get('id')

status, _, body = jcall('POST', f'/api/admin/leave/{leave_id}/approve', {}, token)
check('approval oleh karyawan ditolak 403', status == 403, f'{status} {body}')

status, _, body = jcall('POST', '/api/auth/login',
                        {'username': ADMIN_USER, 'password': ADMIN_PASS})
check('login admin API',
      status == 200 and body.get('user', {}).get('role') == 'admin', f'{status} {body}')
admin_token = body.get('token', '')

status, _, body = jcall('POST', f'/api/admin/leave/{leave_id}/approve',
                        {'note': 'Disetujui uji'}, admin_token)
check('admin approve izin', status == 200 and body.get('status') == 'disetujui',
      f'{status} {body}')

status, _, body = jcall('POST', f'/api/admin/overtime/{overtime_id}/reject',
                        {'note': 'Ditolak uji'}, admin_token)
check('admin reject lembur', status == 200 and body.get('status') == 'ditolak',
      f'{status} {body}')

status, _, body = jcall('POST', f'/api/admin/leave/{leave_id}/approve', {}, admin_token)
check('approve ulang ditolak 409', status == 409, f'{status} {body}')

jar = http.cookiejar.CookieJar()
opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(jar))
status, _, raw = call('GET', '/admin/login', opener=opener)
check('admin login page HTML Inertia',
      status == 200 and 'data-page' in raw and 'Admin' in raw and 'Login' in raw,
      f'{status} {raw[:200]}')
# Versi aset dari page object, seperti yang dikirim klien Inertia asli.
import re
page_match = re.search(r'data-page="app" type="application/json">(.*?)</script>', raw, re.S)
inertia_version = ''
if page_match:
    inertia_version = json.loads(page_match.group(1)).get('version') or ''
xsrf = urllib.parse.unquote(next((c.value for c in jar if c.name == 'XSRF-TOKEN'), ''))
status, _, raw = call('POST', '/admin/login',
                      {'username': ADMIN_USER, 'password': ADMIN_PASS},
                      headers={'X-Inertia': 'true', 'X-XSRF-TOKEN': xsrf,
                               'X-Inertia-Version': inertia_version,
                               'X-Requested-With': 'XMLHttpRequest'},
                      opener=opener)
check('admin web login redirect dashboard',
      status == 200 and 'Admin/Dashboard' in raw, f'{status} {raw[:300]}')

status, hdrs, body = jcall('GET', '/admin/approvals',
                           headers={'X-Inertia': 'true', 'X-Inertia-Version': inertia_version}, opener=opener)
check('admin approvals Inertia JSON',
      status == 200 and body.get('component') == 'Admin/Approvals'
      and {k.lower(): v for k, v in hdrs.items()}.get('x-inertia') == 'true',
      f'{status} {str(body)[:200]} {hdrs.get("X-Inertia")}')

for path, comp in [('/admin/employees', 'Admin/Employees'),
                   ('/admin/attendance', 'Admin/Attendance'),
                   ('/admin/offices', 'Admin/Offices'),
                   ('/admin/shifts', 'Admin/Shifts'),
                   ('/admin/reports', 'Admin/Reports')]:
    status, _, body = jcall('GET', path, headers={'X-Inertia': 'true', 'X-Inertia-Version': inertia_version}, opener=opener)
    check(f'admin {path}', status == 200 and body.get('component') == comp,
          f'{status} {str(body)[:160]}')

status, _, body = jcall('POST', '/api/attendance/check-out',
                        {**checkin, 'timestamp': int(time.time() * 1000)}, token)
check('check-out diterima',
      status == 200 and body.get('attendance', {}).get('check_out_at'),
      f'{status} {body}')

status, _, body = jcall('GET', '/api/reports/monthly', token=token)
check('laporan bulanan ada istirahat',
      status == 200 and 'total_break_minutes' in body, f'{status} {body}')

status, _, body = jcall('POST', '/api/auth/google',
                        {'id_token': 'x', 'device_id': DEVICE})
check('google belum dikonfigurasi 503 (atau 401 bila env terisi)',
      status in (503, 401), f'{status} {body}')

print(json.dumps({'user_id': user_id, 'username': username,
                  'passed': sum(1 for _, ok in results if ok),
                  'failed': [name for name, ok in results if not ok]}))
sys.exit(0 if all(ok for _, ok in results) else 1)
