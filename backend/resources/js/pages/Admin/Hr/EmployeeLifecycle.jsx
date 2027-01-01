import { useEffect, useMemo, useState } from 'react';
import { Button } from '@astryxdesign/core/Button';
import { Card } from '@astryxdesign/core/Card';
import { EmptyState } from '@astryxdesign/core/EmptyState';
import { Selector } from '@astryxdesign/core/Selector';
import { Skeleton } from '@astryxdesign/core/Skeleton';
import AdminLayout from '../../../layouts/AdminLayout.jsx';
import EmployeeLifecycle from '../../../components/hr/EmployeeLifecycle.jsx';
import { apiFetch } from '../../../lib/api.js';

// Halaman Lifecycle Karyawan: pilih karyawan lewat Selector
// searchable (nama + jabatan + divisi + NIK), lalu kelola
// identitas dasar, kepegawaian, keluarga, pendidikan, dan
// riwayat peristiwa. Tanpa UI payroll (PPh/BPJS/THR dicatat
// saja, tidak ikut rilis ini).
// Sumber picker: GET /api/hr/options (employees), fallback
// GET /api/chat/contacts. Preselect dari ?employee={id}
// (tautan dari halaman Karyawan).
export default function EmployeeLifecyclePage() {
    const [employees, setEmployees] = useState(null);
    const [loadError, setLoadError] = useState('');
    const [selectedId, setSelectedId] = useState(() => {
        const q = new URLSearchParams(window.location.search);
        return q.get('employee');
    });
    const [nonce, setNonce] = useState(0);

    useEffect(() => {
        let alive = true;
        (async () => {
            setLoadError('');
            try {
                const first = await apiFetch('/api/hr/options');
                let list = first.res.ok
                    ? (first.body?.data?.employees ?? first.body?.employees)
                    : null;
                if (!Array.isArray(list)) {
                    const second = await apiFetch('/api/chat/contacts');
                    list = second.res.ok
                        ? (second.body?.contacts ?? []) : null;
                    if (!Array.isArray(list)) {
                        throw new Error('Daftar karyawan tidak bisa dimuat dari server.');
                    }
                }
                if (alive) setEmployees(list);
            } catch (e) {
                if (alive) {
                    setEmployees([]);
                    setLoadError(e?.message
                        ?? 'Tidak bisa menghubungi server. Periksa koneksi lalu coba lagi.');
                }
            }
        })();
        return () => { alive = false; };
    }, [nonce]);

    const options = useMemo(() => (employees ?? []).map((e) => ({
        value: String(e.id),
        label: e.name ?? 'Karyawan',
        description: [e.position, e.division_name ?? e.division,
            e.employee_number ? `NIK ${e.employee_number}` : null]
            .filter(Boolean).join(' · ') || undefined,
    })), [employees]);

    const selected = (employees ?? [])
        .find((e) => String(e.id) === String(selectedId)) ?? null;

    return (
        <AdminLayout
            title="Lifecycle Karyawan"
            sub="Identitas dasar, hubungan/status kerja, kontrak, keluarga, pendidikan, dan riwayat peristiwa kepegawaian per karyawan."
        >
            <Card padding={4}>
                <div className="hr-toolbar">
                    <div className="hr-search">
                        <Selector
                            label="Karyawan"
                            options={options}
                            value={selectedId ? String(selectedId) : null}
                            hasClear
                            hasSearch
                            searchPlaceholder="Cari nama, jabatan, NIK…"
                            placeholder="Pilih karyawan…"
                            emptyText="Belum ada karyawan yang bisa dipilih"
                            emptySearchText="Tidak ada hasil pencarian"
                            presentation="adaptive"
                            isLoading={employees === null}
                            width="100%"
                            onChange={(v) => setSelectedId(v ?? null)}
                        />
                    </div>
                    {loadError ? (
                        <Button label="Coba lagi" variant="secondary"
                            onClick={() => {
                                setEmployees(null);
                                setNonce((n) => n + 1);
                            }} />
                    ) : null}
                </div>

                {employees === null ? (
                    <div className="hr-skeletons" aria-label="Memuat daftar karyawan">
                        {[0, 1, 2].map((i) => (
                            <Skeleton key={i} width="100%" height={44} index={i} />
                        ))}
                    </div>
                ) : loadError ? (
                    <EmptyState
                        title="Daftar karyawan gagal dimuat"
                        description={loadError}
                        actions={(
                            <Button label="Coba lagi" variant="secondary"
                                onClick={() => {
                                    setEmployees(null);
                                    setNonce((n) => n + 1);
                                }} />
                        )}
                    />
                ) : !selected ? (
                    <EmptyState
                        title="Pilih karyawan dulu"
                        description="Lifecycle ditampilkan per karyawan. Pilih nama dari daftar di atas — tidak perlu mengetik ID."
                    />
                ) : (
                    <>
                        <h2 style={{ margin: '4px 0 2px', fontSize: 18 }}>
                            {selected.name}
                        </h2>
                        <p className="lc-note" style={{ marginBottom: 14 }}>
                            {[selected.position,
                                selected.division_name ?? selected.division,
                                selected.employee_number
                                    ? `NIK ${selected.employee_number}` : null]
                                .filter(Boolean).join(' · ')}
                        </p>
                        <EmployeeLifecycle
                            key={selected.id}
                            employee={selected}
                        />
                    </>
                )}
            </Card>
        </AdminLayout>
    );
}
