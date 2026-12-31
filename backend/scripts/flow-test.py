#!/usr/bin/env python3
"""Uji alur lengkap e-absensi: register, PIN wajah + ganti wajah,
absensi luar jam, istirahat, atasan/approval, libur, tukar shift,
lembur breakdown, sinkronisasi offline, rekap, dan panel Inertia.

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
import calendar as _calendar
import re
import datetime as _dt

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


_jpeg_counter = [0]
def jpeg():
    # Selfie unik tiap panggilan: server menolak foto persis sama
    # dipakai ulang (anti replay), seperti kamera asli.
    _jpeg_counter[0] += 1
    return base64.b64encode(
        b'\xff\xd8\xff\xe0' + bytes([_jpeg_counter[0] % 251]) * 64
        + b'\xff\xd9').decode()
JPEG = jpeg()
TEMPLATE = [0.30, 0.40, 0.70, 0.40, 0.50, 0.55, 0.40, 0.75, 0.60, 0.75,
            0.20, 0.20, 0.80, 0.20, 0.50, 0.90, 0.35, 0.60, 0.65, 0.60]
OTHER = [0.10, 0.15, 0.90, 0.15, 0.50, 0.75, 0.20, 0.95, 0.80, 0.95,
         0.02, 0.02, 0.98, 0.02, 0.50, 0.99, 0.15, 0.45, 0.85, 0.45]
DEVICE = 'device-test-' + suffix
# Template absen sedikit berbeda dari enroll (kamera asli tidak
# pernah menghasilkan vektor persis sama; yang persis = replay).
CANDIDATE = [round(v + 0.001, 4) for v in TEMPLATE]
CANDIDATE2 = [round(v + 0.002, 4) for v in TEMPLATE]
LOC = {'lat': -6.8579, 'lng': 107.9203, 'accuracy': 10, 'is_mock': False,
       'liveness': 'blink', 'face_locked': True,
       'location_timestamp_ms': int(time.time() * 1000),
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
_emp = body.get('user', {}).get('employee_number') or ''
check('register employee_number EMP-YYYY-NNNN + field profil',
      bool(re.fullmatch(r'EMP-\d{4}-\d{4}', _emp))
      and body.get('user', {}).get('avatar_url') is None
      and 'phone' in body.get('user', {}) and 'address' in body.get('user', {})
      and 'division' in body.get('user', {}), f'{status} {body}')
status, _, body = jcall('GET', '/api/notifications', token=token)
check('notifikasi selamat datang type system',
      status == 200 and any(n.get('type') == 'system' for n in body.get('notifications', []))
      and all(n.get('type') in ('attendance', 'leave', 'overtime', 'shift_swap',
                                 'face', 'approval', 'system')
              for n in body.get('notifications', [])), f'{status} {body}')

checkin = {**LOC, 'selfie_base64': jpeg(), 'face_template': CANDIDATE, 'device_id': DEVICE,
           'outside_reason': 'Uji absen luar jam kerja', 'note': 'Uji absen luar jam kerja'}
status, _, body = jcall('POST', '/api/attendance/check-in', checkin, token)
check('check-in sebelum enroll ditolak face_not_enrolled',
      status == 422 and body.get('code') == 'face_not_enrolled', f'{status} {body}')

status, _, body = jcall('GET', '/api/face/status', token=token)
check('face status belum enroll',
      status == 200 and body.get('enrolled') is False, f'{status} {body}')

status, _, body = jcall('POST', '/api/face/enroll', {
    'template': TEMPLATE, 'face_template': TEMPLATE,
    'detail': {'template_version': 1, 'source': 'test'}, 'liveness': 'blink',
    'selfie_base64': jpeg(), 'device_id': DEVICE}, token)
check('enroll pertama tanpa PIN ditolak pin_required',
      status == 422 and body.get('code') == 'pin_required', f'{status} {body}')

status, _, body = jcall('POST', '/api/face/enroll', {
    'template': TEMPLATE, 'face_template': TEMPLATE, 'pin': '123456',
    'detail': {'template_version': 1, 'source': 'test'}, 'liveness': 'blink',
    'selfie_base64': jpeg(), 'device_id': DEVICE}, token)
check('face enroll dengan PIN 6 digit',
      status in (200, 201) and body.get('enrolled') is True and body.get('pin_set') is True,
      f'{status} {body}')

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
                        {**LOC, 'face_template': CANDIDATE, 'device_id': DEVICE,
                         'outside_reason': 'Uji'}, token)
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
_breakdown = body.get('overtime', {}).get('breakdown', {})
check('lembur 2 jam breakdown gaji/173 jam-1 1.5x jam-2 2x',
      body.get('overtime', {}).get('amount') == 101156
      and _breakdown.get('first_amount') == 43353
      and _breakdown.get('next_amount') == 57803
      and _breakdown.get('divisor') == 173,
      f'{status} {body}')

status, _, body = jcall('POST', f'/api/admin/leave/{leave_id}/approve', {}, token)
check('approval oleh karyawan ditolak 403', status == 403, f'{status} {body}')

status, _, body = jcall('POST', '/api/auth/login',
                        {'username': ADMIN_USER, 'password': ADMIN_PASS})
check('login admin API',
      status == 200 and body.get('user', {}).get('role') == 'admin', f'{status} {body}')
admin_token = body.get('token', '')

# ---------- Profil: PATCH /me terbatas + avatar ----------
status, _, body = jcall('PATCH', '/api/me', {
    'name': 'Pengguna Uji', 'phone': '+62 812-3456-7890',
    'address': 'Jl. Uji No. 1, Sumedang'}, token)
check('PATCH /me name/phone/address',
      status == 200 and body.get('user', {}).get('phone') == '+62 812-3456-7890'
      and body.get('user', {}).get('address') == 'Jl. Uji No. 1, Sumedang',
      f'{status} {body}')
for _field, _value in [('role', 'admin'), ('position', 'Direktur'),
                       ('supervisor_id', 1), ('employee_number', 'EMP-2000-9999'),
                       ('division', 'Keuangan'), ('base_salary', 99999999)]:
    status, _, body = jcall('PATCH', '/api/me', {_field: _value}, token)
    check(f'PATCH /me tolak field {_field} 422', status == 422, f'{status} {body}')
status, _, body = jcall('GET', '/api/me', token=token)
check('PATCH /me field terlarang tidak mengubah data',
      status == 200 and body.get('user', {}).get('role') == 'karyawan'
      and body.get('user', {}).get('employee_number') == _emp, f'{status} {body}')
status, _, body = jcall('POST', '/api/me/avatar',
                        {'image_base64': JPEG, 'mime': 'image/jpeg'}, token)
_avatar_url = body.get('avatar_url') or body.get('user', {}).get('avatar_url') or ''
check('POST /api/me/avatar jpeg',
      status == 200 and _avatar_url.startswith('/files/avatars/'), f'{status} {body}')
status, _hdrs, _raw = call('GET', _avatar_url)
check('avatar_url bisa diakses publik',
      status == 200 and {k.lower(): v for k, v in _hdrs.items()}.get('content-type', '').startswith('image/jpeg'),
      f'{status} {_hdrs}')
status, _, body = jcall('POST', '/api/me/avatar',
                        {'image_base64': JPEG, 'mime': 'image/png'}, token)
check('avatar mime tidak cocok ditolak 422', status == 422, f'{status} {body}')
status, _, body = jcall('POST', '/api/me/avatar',
                        {'image_base64': base64.b64encode(b'%PDF-1.7').decode(),
                         'mime': 'application/pdf'}, token)
check('avatar bukan gambar ditolak 422', status == 422, f'{status} {body}')

# ---------- Lampiran izin/lembur ----------
PDF = base64.b64encode(b'%PDF-1.7\n% surat uji\n').decode()
status, _, body = jcall('POST', '/api/leave', {
    'type': 'sakit', 'start_date': '2027-03-01', 'end_date': '2027-03-01',
    'reason': 'Sakit dengan surat dokter',
    'attachment_name': 'surat-dokter.pdf', 'attachment_mime': 'application/pdf',
    'attachment_base64': PDF}, token)
_att_url = body.get('leave', {}).get('attachment_url') or ''
check('izin dengan lampiran pdf',
      status == 201 and body.get('leave', {}).get('attachment_name') == 'surat-dokter.pdf'
      and _att_url.startswith('/files/attachments/'), f'{status} {body}')
status, _hdrs, _raw = call('GET', _att_url)
check('attachment_url izin bisa diakses',
      status == 200 and {k.lower(): v for k, v in _hdrs.items()}.get('content-type', '').startswith('application/pdf'),
      f'{status} {_hdrs}')
status, _, body = jcall('GET', '/api/leave', token=token)
check('list izin memuat attachment_name+attachment_url',
      status == 200 and any(l.get('attachment_url') == _att_url
                            for l in body.get('leaves', [])), f'{status} {body}')
status, _, body = jcall('POST', '/api/overtime', {
    'date': '2027-03-02', 'start_time': '17:00', 'end_time': '18:00',
    'reason': 'Lembur dengan bukti',
    'attachment_name': 'bukti.jpg', 'attachment_mime': 'image/jpeg',
    'attachment_base64': JPEG}, token)
check('lembur dengan lampiran gambar',
      status == 201 and body.get('overtime', {}).get('attachment_name') == 'bukti.jpg'
      and (body.get('overtime', {}).get('attachment_url') or '').startswith('/files/attachments/'),
      f'{status} {body}')
status, _, body = jcall('POST', '/api/leave', {
    'type': 'izin', 'start_date': '2027-03-03', 'end_date': '2027-03-03',
    'reason': 'Lampiran berbahaya',
    'attachment_name': 'jahat.exe', 'attachment_mime': 'application/octet-stream',
    'attachment_base64': base64.b64encode(b'MZ' + b'\x00' * 32).decode()}, token)
check('lampiran exe ditolak 422', status == 422, f'{status} {body}')
status, _, body = jcall('POST', '/api/leave', {
    'type': 'izin', 'start_date': '2027-03-04', 'end_date': '2027-03-04',
    'reason': 'Tanpa lampiran tetap jalan'}, token)
check('izin tanpa lampiran tetap jalan + attachment null',
      status == 201 and body.get('leave', {}).get('attachment_url') is None
      and body.get('leave', {}).get('attachment_name') is None, f'{status} {body}')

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

# ---------- Atasan, ganti wajah, libur, tukar shift, luar jam, sync ----------
WIB = _dt.timezone(_dt.timedelta(hours=7))
now_wib = _dt.datetime.now(WIB)
today_wib = now_wib.date()


def register_user(label, prefix):
    uname = f'{prefix}{suffix}'
    device = f'device-{prefix}-{suffix}'
    st, _, bd = jcall('POST', '/api/auth/register', {
        'name': label, 'username': uname, 'email': f'{uname}@example.com',
        'password': 'rahasia-uji-123', 'device_id': device})
    check(f'register {prefix}', st == 201 and bd.get('token'), f'{st} {bd}')
    return bd.get('token'), bd.get('user', {}).get('id'), device


def enroll_user(tok, device, pin='654321', template=None, version=1):
    return jcall('POST', '/api/face/enroll', {
        'template': template or TEMPLATE, 'pin': pin,
        'detail': {'template_version': version, 'source': 'test'}, 'liveness': 'blink',
        'selfie_base64': jpeg(), 'device_id': device}, tok)


_payload_counter = [0]
def attendance_payload(device, template=None, reason='Uji luar jam kerja'):
    _payload_counter[0] += 1
    cand = [round(v + 0.001 * _payload_counter[0], 4) for v in TEMPLATE]
    return {'lat': -6.8579, 'lng': 107.9203, 'accuracy': 10, 'is_mock': False,
            'liveness': 'blink',
            'location_timestamp_ms': int(time.time() * 1000),
            'timestamp': int(time.time() * 1000), 'selfie_base64': jpeg(),
            'face_template': template or cand, 'device_id': device,
            'outside_reason': reason, 'note': reason}


atasan_token, atasan_id, atasan_device = register_user('Atasan Uji', 'atasan')
bawahan_token, bawahan_id, bawahan_device = register_user('Bawahan Uji', 'bawahan')
orang_token, orang_id, orang_device = register_user('Orang Uji', 'orang')
for tok, dev, label in [(atasan_token, atasan_device, 'atasan'),
                        (bawahan_token, bawahan_device, 'bawahan'),
                        (orang_token, orang_device, 'orang')]:
    st, _, bd = enroll_user(tok, dev)
    check(f'enroll PIN {label}', st == 201 and bd.get('pin_set') is True, f'{st} {bd}')

status, _, body = jcall('POST', f'/api/admin/employees/{atasan_id}',
                        {'role': 'atasan', 'position': 'Kepala Tim'}, admin_token)
check('admin ubah role atasan + jabatan',
      status == 200 and body.get('user', {}).get('role') == 'atasan'
      and body.get('user', {}).get('position') == 'Kepala Tim', f'{status} {body}')
status, _, body = jcall('POST', f'/api/admin/employees/{bawahan_id}',
                        {'supervisor_id': atasan_id, 'position': 'Staf Uji',
                         'base_salary': 5000000, 'division': 'Operasional'}, admin_token)
check('admin tetapkan atasan bawahan + divisi',
      status == 200 and body.get('user', {}).get('supervisor', {}).get('id') == atasan_id
      and body.get('user', {}).get('division') == 'Operasional'
      and bool(re.fullmatch(r'EMP-\d{4}-\d{4}',
                            body.get('user', {}).get('employee_number') or '')),
      f'{status} {body}')
status, _, body = jcall('POST', f'/api/admin/employees/{atasan_id}',
                        {'supervisor_id': bawahan_id}, admin_token)
check('siklus atasan ditolak', status == 422, f'{status} {body}')
status, _, body = jcall('GET', '/api/me', token=atasan_token)
check('user_json atasan: subordinate_count + is_supervisor',
      status == 200 and body.get('user', {}).get('subordinate_count', 0) >= 1
      and body.get('user', {}).get('is_supervisor') is True, f'{status} {body}')

status, _, body = jcall('POST', '/api/leave', {
    'type': 'izin', 'start_date': '2027-02-01', 'end_date': '2027-02-01',
    'reason': 'Uji approval atasan'}, bawahan_token)
check('bawahan buat izin', status == 201, f'{status} {body}')
bawahan_leave_id = body.get('leave', {}).get('id')
status, _, body = jcall('GET', '/api/approvals', token=atasan_token)
check('atasan melihat approval bawahan',
      status == 200 and any(i.get('id') == bawahan_leave_id and i.get('kind') == 'leave'
                            for i in body.get('approvals', [])), f'{status} {body}')
status, _, body = jcall('GET', '/api/notifications', token=atasan_token)
check('atasan dapat notifikasi pengajuan masuk',
      status == 200 and any(n.get('type') == 'leave' for n in body.get('notifications', [])),
      f'{status} {body}')
status, _, body = jcall('POST', f'/api/approvals/leave/{bawahan_leave_id}/approve',
                        {'note': 'Disetujui atasan'}, atasan_token)
check('atasan approve izin bawahan langsung',
      status == 200 and body.get('status') == 'disetujui', f'{status} {body}')

status, _, body = jcall('POST', '/api/leave', {
    'type': 'izin', 'start_date': '2027-02-02', 'end_date': '2027-02-02',
    'reason': 'Bukan bawahan'}, orang_token)
orang_leave_id = body.get('leave', {}).get('id')
status, _, body = jcall('POST', f'/api/approvals/leave/{orang_leave_id}/approve',
                        {}, atasan_token)
check('atasan tolak approve bukan bawahan (403)', status == 403, f'{status} {body}')
status, _, body = jcall('POST', f'/api/approvals/leave/{orang_leave_id}/approve',
                        {}, admin_token)
check('admin approve semua', status == 200 and body.get('status') == 'disetujui',
      f'{status} {body}')

status, _, body = jcall('POST', '/api/overtime', {
    'date': '2027-02-01', 'start_time': '17:00', 'end_time': '19:00',
    'reason': 'Lembur bawahan'}, bawahan_token)
bawahan_overtime_id = body.get('overtime', {}).get('id')
check('lembur bawahan 2 jam amount breakdown',
      status == 201 and body.get('overtime', {}).get('amount') == 101156, f'{status} {body}')
status, _, body = jcall('POST', f'/api/approvals/overtime/{bawahan_overtime_id}/approve',
                        {}, atasan_token)
check('atasan approve lembur bawahan',
      status == 200 and body.get('status') == 'disetujui', f'{status} {body}')

# Ganti wajah: PIN salah ditolak, PIN benar pending admin, wajah lama aktif.
status, _, body = enroll_user(bawahan_token, bawahan_device, pin='000000',
                              template=OTHER, version=2)
check('ganti wajah PIN salah ditolak',
      status == 403 and body.get('code') == 'pin_invalid', f'{status} {body}')
status, _, body = enroll_user(bawahan_token, bawahan_device, pin='654321',
                              template=OTHER, version=2)
check('ganti wajah PIN benar jadi pending admin',
      status == 202 and body.get('pending_face_change') is True, f'{status} {body}')
face_change_id = body.get('face_change_request', {}).get('id')
status, _, body = jcall('GET', '/api/face/status', token=bawahan_token)
check('face status pending + wajah lama terdaftar',
      status == 200 and body.get('enrolled') is True
      and body.get('pending_face_change') is True
      and body.get('template_version') == 1, f'{status} {body}')
status, _, body = jcall('POST', f'/api/approvals/face-change/{face_change_id}/approve',
                        {}, atasan_token)
check('atasan tidak boleh approve ganti wajah', status == 403, f'{status} {body}')
status, _, body = jcall('POST', '/api/attendance/check-in',
                        attendance_payload(bawahan_device), bawahan_token)
check('wajah lama tetap bisa absen selama pending',
      status == 201, f'{status} {body}')
status, _, body = jcall('POST', '/api/attendance/check-out',
                        attendance_payload(bawahan_device), bawahan_token)
check('bawahan check-out', status == 200, f'{status} {body}')
status, _, body = jcall('POST', f'/api/approvals/face-change/{face_change_id}/approve',
                        {}, admin_token)
check('admin approve ganti wajah',
      status == 200 and body.get('status') == 'disetujui', f'{status} {body}')
status, _, body = jcall('GET', '/api/face/status', token=bawahan_token)
check('template baru aktif sesudah approve',
      status == 200 and body.get('template_version') == 2
      and body.get('pending_face_change') is False, f'{status} {body}')

# Reset wajah admin: template + PIN + pending hilang, enroll pertama lagi.
status, _, body = jcall('POST', f'/api/admin/employees/{orang_id}/reset-face', {}, admin_token)
check('admin reset wajah', status == 200, f'{status} {body}')
status, _, body = jcall('GET', '/api/face/status', token=orang_token)
check('sesudah reset wajah+PIN hilang',
      status == 200 and body.get('enrolled') is False and body.get('pin_set') is False,
      f'{status} {body}')
status, _, body = jcall('POST', '/api/face/enroll', {
    'template': TEMPLATE, 'selfie_base64': jpeg(), 'device_id': orang_device}, orang_token)
check('enroll ulang tanpa PIN ditolak lagi',
      status == 422 and body.get('code') == 'pin_required', f'{status} {body}')
status, _, body = enroll_user(orang_token, orang_device)
check('enroll ulang dengan PIN baru', status == 201, f'{status} {body}')

# Kalender libur CRUD + pengaruh ke rekap hari kerja.
future_holiday = today_wib + _dt.timedelta(days=30)
status, _, body = jcall('POST', '/api/admin/holidays',
                        {'date': future_holiday.isoformat(), 'name': 'Libur Uji',
                         'description': 'Libur untuk pengujian',
                         'letter_name': 'SK Libur Uji',
                         'letter_url': 'https://example.com/sk-libur-uji.pdf'},
                        admin_token)
check('admin buat hari libur + description + surat tautan',
      status == 201 and body.get('holiday', {}).get('description') == 'Libur untuk pengujian'
      and body.get('holiday', {}).get('letter_name') == 'SK Libur Uji'
      and body.get('holiday', {}).get('letter_url') == 'https://example.com/sk-libur-uji.pdf',
      f'{status} {body}')
future_holiday_id = body.get('holiday', {}).get('id')
status, _, body = jcall('GET', f"/api/holidays?month={future_holiday:%Y-%m}", token=token)
check('GET holidays per bulan',
      status == 200 and any(h.get('id') == future_holiday_id
                            for h in body.get('holidays', [])), f'{status} {body}')
status, _, body = jcall('POST', f'/api/admin/holidays/{future_holiday_id}',
                        {'date': future_holiday.isoformat(), 'name': 'Libur Uji Diubah'},
                        admin_token)
check('admin ubah hari libur (surat lama dipertahankan)',
      status == 200 and body.get('holiday', {}).get('name') == 'Libur Uji Diubah'
      and body.get('holiday', {}).get('letter_url') == 'https://example.com/sk-libur-uji.pdf',
      f'{status} {body}')
status, _, body = jcall('POST', f'/api/admin/holidays/{future_holiday_id}',
                        {'date': future_holiday.isoformat(), 'name': 'Libur Uji Diubah',
                         'letter_name': 'sk-libur.pdf', 'letter_mime': 'application/pdf',
                         'letter_base64': PDF}, admin_token)
_letter_url = body.get('holiday', {}).get('letter_url') or ''
check('admin unggah surat hari libur base64',
      status == 200 and _letter_url.startswith('/files/letters/')
      and body.get('holiday', {}).get('letter_name') == 'sk-libur.pdf',
      f'{status} {body}')
status, _hdrs, _raw = call('GET', _letter_url)
check('letter_url unggahan bisa diakses', status == 200, f'{status} {_hdrs}')

month_str = f'{today_wib:%Y-%m}'
month_weekday = next(
    (_dt.date(today_wib.year, today_wib.month, d)
     for d in range(1, _calendar.monthrange(today_wib.year, today_wib.month)[1] + 1)
     if _dt.date(today_wib.year, today_wib.month, d).weekday() < 5
     and _dt.date(today_wib.year, today_wib.month, d) != today_wib), None)
recap_holiday_id = None
if month_weekday:
    status, _, body = jcall('POST', '/api/admin/holidays',
                            {'date': month_weekday.isoformat(), 'name': 'Libur Rekap Uji'},
                            admin_token)
    recap_holiday_id = body.get('holiday', {}).get('id')
status, _, holidays_body = jcall('GET', f'/api/holidays?month={month_str}', token=token)
holiday_dates = {h.get('date') for h in holidays_body.get('holidays', [])}
expected_work_days = sum(
    1 for d in range(1, _calendar.monthrange(today_wib.year, today_wib.month)[1] + 1)
    if _dt.date(today_wib.year, today_wib.month, d).weekday() < 5
    and _dt.date(today_wib.year, today_wib.month, d).isoformat() not in holiday_dates)
status, _, body = jcall('GET', f'/api/reports/recap?month={month_str}', token=token)
check('rekap hari kerja Senin-Jumat minus libur',
      status == 200 and body.get('recap', {}).get('work_days') == expected_work_days,
      f'{status} {body} expected={expected_work_days}')
for holiday_id in [recap_holiday_id, future_holiday_id]:
    if holiday_id:
        jcall('POST', f'/api/admin/holidays/{holiday_id}/delete', {}, admin_token)
status, _, body = jcall('GET', f"/api/holidays?month={future_holiday:%Y-%m}", token=token)
check('hari libur terhapus',
      status == 200 and all(h.get('id') != future_holiday_id
                            for h in body.get('holidays', [])), f'{status} {body}')

# Settings tarif lembur.
status, _, body = jcall('GET', '/api/admin/settings', token=admin_token)
_overtime_settings = body.get('settings', {}).get('overtime', {})
check('settings lembur bawaan 173/1.5/2',
      status == 200 and _overtime_settings.get('divisor') == 173
      and _overtime_settings.get('first_multiplier') == 1.5
      and _overtime_settings.get('next_multiplier') == 2, f'{status} {body}')
status, _, body = jcall('POST', '/api/admin/settings',
                        {'divisor': 200, 'first_multiplier': 1.5, 'next_multiplier': 2},
                        admin_token)
check('admin ubah settings lembur', status == 200, f'{status} {body}')
status, _, body = jcall('POST', '/api/overtime', {
    'date': '2027-02-03', 'start_time': '17:00', 'end_time': '18:00',
    'reason': 'Uji settings'}, orang_token)
check('lembur memakai divisor settings baru',
      status == 201 and body.get('overtime', {}).get('amount') == 37500, f'{status} {body}')
status, _, body = jcall('POST', '/api/admin/settings',
                        {'divisor': 173, 'first_multiplier': 1.5, 'next_multiplier': 2},
                        admin_token)
check('settings lembur dikembalikan', status == 200, f'{status} {body}')
status, _, body = jcall('POST', '/api/admin/settings', {'divisor': 0}, admin_token)
check('settings divisor 0 ditolak', status == 422, f'{status} {body}')

# Tukar shift: rekan accept -> atasan approve -> assignment tanggal itu.
status, _, body = jcall('GET', '/api/shifts', token=admin_token)
shift_by_name = {s.get('name'): s.get('id') for s in body.get('shifts', [])}
jcall('POST', f'/api/admin/employees/{orang_id}',
      {'shift_id': shift_by_name.get('Siang')}, admin_token)
jcall('POST', f'/api/admin/employees/{bawahan_id}',
      {'shift_id': shift_by_name.get('Pagi')}, admin_token)
swap_date = (today_wib + _dt.timedelta(days=7)).isoformat()
status, _, body = jcall('POST', '/api/shift-swaps', {
    'target_user_id': orang_id, 'date': swap_date, 'reason': 'Uji tukar shift'},
    bawahan_token)
check('ajukan tukar shift ke rekan',
      status == 201 and body.get('shift_swap', {}).get('status') == 'pending_target',
      f'{status} {body}')
swap_id = body.get('shift_swap', {}).get('id')
status, _, body = jcall('POST', f'/api/shift-swaps/{swap_id}/respond',
                        {'accept': True}, bawahan_token)
check('pengaju tidak boleh menanggapi tukar sendiri', status == 403, f'{status} {body}')
status, _, body = jcall('POST', f'/api/shift-swaps/{swap_id}/respond',
                        {'accept': True}, orang_token)
check('rekan accept tukar shift -> pending atasan',
      status == 200 and body.get('shift_swap', {}).get('status') == 'pending_approval',
      f'{status} {body}')
status, _, body = jcall('GET', '/api/approvals', token=atasan_token)
check('atasan melihat tukar shift bawahan',
      status == 200 and any(i.get('id') == swap_id and i.get('kind') == 'shift-swap'
                            for i in body.get('approvals', [])), f'{status} {body}')
status, _, body = jcall('POST', f'/api/approvals/shift-swap/{swap_id}/approve',
                        {}, atasan_token)
check('atasan approve tukar shift',
      status == 200 and body.get('status') == 'disetujui', f'{status} {body}')
status, _, body = jcall('GET', '/api/shift-swaps', token=bawahan_token)
check('assignment shift tanggal tukar untuk pengaju',
      status == 200 and any(a.get('date') == swap_date
                            and a.get('shift_id') == shift_by_name.get('Siang')
                            for a in body.get('assignments', [])), f'{status} {body}')
swap_date2 = (today_wib + _dt.timedelta(days=8)).isoformat()
status, _, body = jcall('POST', '/api/shift-swaps', {
    'target_user_id': bawahan_id, 'date': swap_date2, 'reason': 'Uji tolak'},
    orang_token)
swap2_id = body.get('shift_swap', {}).get('id')
status, _, body = jcall('POST', f'/api/shift-swaps/{swap2_id}/respond',
                        {'action': 'reject'}, bawahan_token)
check('rekan reject tukar shift',
      status == 200 and body.get('shift_swap', {}).get('status') == 'ditolak',
      f'{status} {body}')

# Absen luar jam: pulang lewat jam pulang+grace wajib alasan + lembur bukti.
luar_token, luar_id, luar_device = register_user('Luar Uji', 'luar')
enroll_user(luar_token, luar_device)
now_minutes = now_wib.hour * 60 + now_wib.minute
if now_minutes >= 180:
    def hhmm(minutes):
        minutes %= 24 * 60
        return f'{minutes // 60:02d}:{minutes % 60:02d}'
    status, _, body = jcall('POST', '/api/admin/shifts', {
        'name': f'UjiLuar{suffix}', 'start_time': hhmm(now_minutes - 300),
        'end_time': hhmm(now_minutes - 120), 'late_tolerance_minutes': 15,
        'break_start_time': '12:00', 'break_end_time': '13:00',
        'break_duration_minutes': 60}, admin_token)
    luar_shift_id = body.get('shift', {}).get('id')
    jcall('POST', f'/api/admin/employees/{luar_id}',
          {'shift_id': luar_shift_id}, admin_token)
    status, _, body = jcall('POST', '/api/attendance/check-in',
                            attendance_payload(luar_device), luar_token)
    check('check-in pengguna luar jam', status == 201, f'{status} {body}')
    payload_no_reason = attendance_payload(luar_device)
    payload_no_reason.pop('outside_reason')
    payload_no_reason.pop('note')
    status, _, body = jcall('POST', '/api/attendance/check-out',
                            payload_no_reason, luar_token)
    check('check-out lewat jam pulang+grace tanpa alasan ditolak',
          status == 422 and body.get('code') == 'outside_reason_required',
          f'{status} {body}')
    status, _, body = jcall('POST', '/api/attendance/check-out',
                            attendance_payload(luar_device, reason='Pekerjaan mendesak'),
                            luar_token)
    check('check-out luar jam dengan alasan diterima + pending',
          status == 200
          and body.get('attendance', {}).get('outside_kind') in ('late_checkout', 'after_hours')
          and body.get('attendance', {}).get('approval_status') == 'pending',
          f'{status} {body}')
    # Lembur luar jam butuh menit kerja nyata di luar jam: buktikan
    # lewat sync kemarin (masuk sebelum jam pulang, pulang 2 jam
    # sesudahnya) pada shift yang sama.
    _yesterday = today_wib - _dt.timedelta(days=1)
    def _luar_event(kind, minutes, event_suffix):
        recorded = _dt.datetime(_yesterday.year, _yesterday.month, _yesterday.day,
                                tzinfo=WIB) + _dt.timedelta(minutes=minutes)
        return {'client_event_id': f'luar-{suffix}-{event_suffix}', 'kind': kind,
                'recorded_at': recorded.isoformat(),
                'lat': -6.8579, 'lng': 107.9203, 'accuracy': 10, 'is_mock': False,
                'timestamp': int(recorded.timestamp() * 1000),
                'selfie_base64': jpeg(), 'liveness': 'blink',
                'face_template': CANDIDATE if kind == 'check_in' else CANDIDATE2,
                'device_id': luar_device, 'outside_reason': 'Pekerjaan mendesak'}
    status, _, body = jcall('POST', '/api/attendance/sync', {'events': [
        _luar_event('check_in', now_minutes - 180, 'in'),
        _luar_event('check_out', now_minutes, 'out')]}, luar_token)
    _out_result = next((r for r in body.get('results', [])
                        if r.get('kind') == 'check_out'), {})
    outside_overtime = _out_result.get('overtime_outside_hours') or {}
    check('check-out luar jam membuat lembur pending berbukti',
          status == 200 and outside_overtime.get('source') == 'outside_hours'
          and outside_overtime.get('status') == 'pending'
          and outside_overtime.get('minutes', 0) >= 60
          and outside_overtime.get('evidence_selfie_hash')
          and outside_overtime.get('attendance_id'), f'{status} {body}')
    status, _, body = jcall('GET', '/api/overtime', token=luar_token)
    check('lembur luar jam tidak dobel',
          status == 200 and sum(1 for o in body.get('overtimes', [])
                                if o.get('source') == 'outside_hours') == 1,
          f'{status} {body}')
else:
    check('check-out luar jam (dilewati dini hari, diuji via sync)', True)

# Check-in terlalu awal wajib alasan (orang belum absen hari ini).
if now_minutes + 180 < 24 * 60:
    def hhmm2(minutes):
        minutes %= 24 * 60
        return f'{minutes // 60:02d}:{minutes % 60:02d}'
    status, _, body = jcall('POST', '/api/admin/shifts', {
        'name': f'UjiAwal{suffix}', 'start_time': hhmm2(now_minutes + 180),
        'end_time': hhmm2(now_minutes + 660), 'late_tolerance_minutes': 15,
        'break_start_time': '12:00', 'break_end_time': '13:00',
        'break_duration_minutes': 60}, admin_token)
    jcall('POST', f'/api/admin/employees/{orang_id}',
          {'shift_id': body.get('shift', {}).get('id')}, admin_token)
    payload_no_reason = attendance_payload(orang_device)
    payload_no_reason.pop('outside_reason')
    payload_no_reason.pop('note')
    status, _, body = jcall('POST', '/api/attendance/check-in',
                            payload_no_reason, orang_token)
    check('check-in terlalu awal tanpa alasan ditolak',
          status == 422 and body.get('code') == 'outside_reason_required',
          f'{status} {body}')
    status, _, body = jcall('POST', '/api/attendance/check-in',
                            attendance_payload(orang_device, reason='Persiapan acara'),
                            orang_token)
    check('check-in terlalu awal dengan alasan+selfie diterima',
          status == 201 and body.get('attendance', {}).get('is_outside_hours') is True,
          f'{status} {body}')
else:
    check('check-in terlalu awal (dilewati larut malam)', True)

# Sinkronisasi offline idempoten (kemarin, shift Pagi bawaan).
sync_token, sync_id, sync_device = register_user('Sync Uji', 'sync')
enroll_user(sync_token, sync_device)
yesterday = today_wib - _dt.timedelta(days=1)


def sync_event(kind, hour, minute, event_suffix):
    recorded = _dt.datetime(yesterday.year, yesterday.month, yesterday.day,
                            hour, minute, tzinfo=WIB)
    return {'client_event_id': f'uji-{suffix}-{event_suffix}', 'kind': kind,
            'recorded_at': recorded.isoformat(),
            'lat': -6.8579, 'lng': 107.9203, 'accuracy': 10, 'is_mock': False,
            'timestamp': int(recorded.timestamp() * 1000),
            'selfie_base64': jpeg(), 'liveness': 'blink',
                'face_template': CANDIDATE if kind == 'check_in' else CANDIDATE2,
            'device_id': sync_device, 'outside_reason': 'Sinkronisasi offline uji'}


sync_events = [sync_event('check_in', 8, 5, 'in'),
               sync_event('break_start', 12, 0, 'break-in'),
               sync_event('break_end', 12, 30, 'break-out'),
               sync_event('check_out', 17, 5, 'out')]
status, _, body = jcall('POST', '/api/attendance/sync',
                        {'events': sync_events}, sync_token)
check('offline sync semua event diterima',
      status == 200 and len(body.get('results', [])) == 4
      and all(r.get('status') == 'accepted' for r in body.get('results', [])),
      f'{status} {body}')
status, _, body = jcall('POST', '/api/attendance/sync',
                        {'events': sync_events}, sync_token)
check('offline sync ulang idempoten duplicate',
      status == 200 and all(r.get('duplicate') is True
                            for r in body.get('results', [])), f'{status} {body}')
status, _, body = jcall(
    'GET', f"/api/attendance/history?month={yesterday:%Y-%m}", token=sync_token)
_yesterday_rows = [h for h in body.get('history', [])
                   if h.get('date') == yesterday.isoformat()]
check('offline sync satu absensi, kerja bersih 510 menit',
      status == 200 and len(_yesterday_rows) == 1
      and _yesterday_rows[0].get('work_minutes') == 510
      and _yesterday_rows[0].get('break_minutes') == 30, f'{status} {body}')
old_recorded = _dt.datetime.now(WIB) - _dt.timedelta(days=8)
status, _, body = jcall('POST', '/api/attendance/sync', {'events': [{
    'client_event_id': f'uji-{suffix}-old', 'kind': 'check_in',
    'recorded_at': old_recorded.isoformat(), 'device_id': sync_device}]}, sync_token)
check('offline sync lebih dari 7 hari ditolak',
      status == 200 and body.get('results', [{}])[0].get('code') == 'recorded_at_too_old',
      f'{status} {body}')

# Absen luar jam tidak final: sync kemarin masuk 05:00 (terlalu awal
# untuk shift Pagi 08:00) pulang 17:00 -> pending + lembur pending.
def outside_sync_user(label, prefix):
    tok, uid, device = register_user(label, prefix)
    enroll_user(tok, device)
    yday = today_wib - _dt.timedelta(days=1)
    def ev(kind, hour, minute, ev_suffix):
        recorded = _dt.datetime(yday.year, yday.month, yday.day, hour, minute, tzinfo=WIB)
        return {'client_event_id': f'{prefix}-{suffix}-{ev_suffix}', 'kind': kind,
                'recorded_at': recorded.isoformat(),
                'lat': -6.8579, 'lng': 107.9203, 'accuracy': 10, 'is_mock': False,
                'timestamp': int(recorded.timestamp() * 1000),
                'selfie_base64': jpeg(), 'liveness': 'blink',
                'face_template': CANDIDATE if kind == 'check_in' else CANDIDATE2,
                'device_id': device, 'outside_reason': 'Persiapan acara pagi'}
    st, _, bd = jcall('POST', '/api/attendance/sync',
                      {'events': [ev('check_in', 5, 0, 'in'),
                                  ev('check_out', 17, 0, 'out')]}, tok)
    return tok, uid, st, bd, yday

tolak_token, tolak_id, st, bd, yday = outside_sync_user('Tolak Uji', 'tolak')
_out = next((r for r in bd.get('results', []) if r.get('kind') == 'check_out'), {})
check('absen luar jam approval_status pending + outside_reason',
      st == 200 and _out.get('attendance', {}).get('approval_status') == 'pending'
      and _out.get('attendance', {}).get('outside_reason') == 'Persiapan acara pagi'
      and (_out.get('overtime_outside_hours') or {}).get('status') == 'pending',
      f'{st} {bd}')
tolak_att_id = _out.get('attendance', {}).get('id')
tolak_ot_id = (_out.get('overtime_outside_hours') or {}).get('id')
status, _, body = jcall('GET', f"/api/attendance/history?month={yday:%Y-%m}", token=tolak_token)
check('history menampilkan absensi pending',
      status == 200 and any(h.get('id') == tolak_att_id
                            and h.get('approval_status') == 'pending'
                            for h in body.get('history', [])), f'{status} {body}')
status, _, body = jcall('GET', '/api/approvals', token=admin_token)
check('antrean approvals memuat kind attendance',
      status == 200 and any(i.get('id') == tolak_att_id and i.get('kind') == 'attendance'
                            for i in body.get('approvals', []))
      and any(i.get('id') == tolak_att_id for i in body.get('attendances', [])),
      f'{status} {body}')
status, _, body = jcall('POST', f'/api/approvals/overtime/{tolak_ot_id}/approve',
                        {}, admin_token)
check('lembur terkait absensi pending belum boleh diputuskan 409',
      status == 409 and body.get('code') == 'attendance_pending', f'{status} {body}')
status, _, body = jcall('POST', f'/api/approvals/attendance/{tolak_att_id}/reject',
                        {'note': 'Tidak terbukti'}, admin_token)
check('admin tolak absensi luar jam',
      status == 200 and body.get('status') == 'rejected'
      and body.get('item', {}).get('approval_status') == 'rejected', f'{status} {body}')
status, _, body = jcall('GET', '/api/overtime', token=tolak_token)
check('lembur absensi ditolak ikut ditolak',
      status == 200 and any(o.get('id') == tolak_ot_id and o.get('status') == 'ditolak'
                            for o in body.get('overtimes', [])), f'{status} {body}')
status, _, body = jcall('GET', f"/api/reports/recap?month={yday:%Y-%m}", token=tolak_token)
check('absensi ditolak tidak dihitung rekap',
      status == 200 and body.get('recap', {}).get('present_days') == 0
      and body.get('recap', {}).get('overtime_amount') == 0, f'{status} {body}')

setuju_token, setuju_id, st, bd, yday2 = outside_sync_user('Setuju Uji', 'setuju')
_out = next((r for r in bd.get('results', []) if r.get('kind') == 'check_out'), {})
setuju_att_id = _out.get('attendance', {}).get('id')
setuju_ot_id = (_out.get('overtime_outside_hours') or {}).get('id')
status, _, body = jcall('GET', f"/api/reports/recap?month={yday2:%Y-%m}", token=setuju_token)
check('absensi pending belum dihitung rekap',
      status == 200 and body.get('recap', {}).get('present_days') == 0, f'{status} {body}')
status, _, body = jcall('POST', f'/api/approvals/attendance/{setuju_att_id}/approve',
                        {'note': 'Terbukti'}, admin_token)
check('admin setujui absensi luar jam',
      status == 200 and body.get('status') == 'approved'
      and body.get('item', {}).get('approval_status') == 'approved', f'{status} {body}')
status, _, body = jcall('POST', f'/api/approvals/overtime/{setuju_ot_id}/approve',
                        {}, admin_token)
check('lembur bisa disetujui sesudah absensi final',
      status == 200 and body.get('status') == 'disetujui', f'{status} {body}')
status, _, body = jcall('GET', f"/api/reports/recap?month={yday2:%Y-%m}", token=setuju_token)
check('absensi+lembur disetujui dihitung rekap',
      status == 200 and body.get('recap', {}).get('present_days') == 1
      and body.get('recap', {}).get('overtime_amount', 0) > 0, f'{status} {body}')
status, _, body = jcall('GET', '/api/notifications', token=setuju_token)
check('notifikasi keputusan absensi type attendance',
      status == 200 and any(n.get('type') == 'attendance' for n in body.get('notifications', [])),
      f'{status} {body}')

# Rekap + dashboard admin menghitung semua pengguna.
status, _, body = jcall('GET', f'/api/admin/reports/recap?month={month_str}',
                        token=admin_token)
_row_ids = {r.get('user_id') for r in body.get('rows', [])}
check('rekap admin semua pengguna termasuk admin/atasan',
      status == 200 and user_id in _row_ids and atasan_id in _row_ids
      and any(r.get('role') == 'admin' for r in body.get('rows', [])), f'{status} {body}')
status, _, body = jcall('GET', '/api/admin/dashboard', token=admin_token)
_stats = body.get('stats', {})
check('dashboard admin hitung semua pengguna',
      status == 200 and _stats.get('total_users', 0) >= 7
      and _stats.get('present_today', 0) >= 3, f'{status} {body}')
status, _, body = jcall('GET', '/api/admin/approvals', token=admin_token)
check('approval admin memuat tukar shift + ganti wajah',
      status == 200 and 'shift_swaps' in body and 'face_changes' in body,
      f'{status} {body}')

jar = http.cookiejar.CookieJar()
opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(jar))
status, _, raw = call('GET', '/admin/login', opener=opener)
check('admin login page HTML Inertia',
      status == 200 and 'data-page' in raw and 'Admin' in raw and 'Login' in raw,
      f'{status} {raw[:200]}')
# Versi aset dari page object, seperti yang dikirim klien Inertia asli.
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
                   ('/admin/reports', 'Admin/Reports'),
                   ('/admin/holidays', 'Admin/Holidays'),
                   ('/admin/settings', 'Admin/Settings')]:
    status, _, body = jcall('GET', path, headers={'X-Inertia': 'true', 'X-Inertia-Version': inertia_version}, opener=opener)
    check(f'admin {path}', status == 200 and body.get('component') == comp,
          f'{status} {str(body)[:160]}')

status, _, body = jcall('POST', '/api/attendance/check-out',
                        {**checkin, 'timestamp': int(time.time() * 1000),
                         'outside_reason': 'Uji pulang luar jam kerja'}, token)
check('check-out diterima',
      status == 200 and body.get('attendance', {}).get('check_out_at'),
      f'{status} {body}')

# Absensi pengguna pertama mungkin pending (di luar jam saat uji
# berjalan): setujui dulu agar rekap menghitungnya.
status, _, body = jcall('GET', '/api/approvals', token=admin_token)
for _item in body.get('attendances', []):
    if _item.get('user_id') == user_id:
        jcall('POST', f"/api/approvals/attendance/{_item.get('id')}/approve",
              {'note': 'Disetujui uji'}, admin_token)
status, _, body = jcall('GET', '/api/reports/monthly', token=token)
check('laporan bulanan ada istirahat',
      status == 200 and 'total_break_minutes' in body, f'{status} {body}')

status, _, body = jcall('GET', '/api/reports/recap', token=token)
_recap = body.get('recap', {})
check('rekap otomatis pengguna',
      status == 200 and _recap.get('work_days', 0) > 0
      and _recap.get('present_days', 0) >= 1
      and 'absent_days' in _recap and 'leave_approved_days' in _recap
      and 'overtime_amount' in _recap and 'total_break_minutes' in _recap,
      f'{status} {body}')

status, _, body = jcall('POST', '/api/auth/google',
                        {'id_token': 'x', 'device_id': DEVICE})
check('google belum dikonfigurasi 503 (atau 401 bila env terisi)',
      status in (503, 401), f'{status} {body}')

print(json.dumps({'user_id': user_id, 'username': username,
                  'passed': sum(1 for _, ok in results if ok),
                  'failed': [name for name, ok in results if not ok]}))
sys.exit(0 if all(ok for _, ok in results) else 1)
