import { X } from 'lucide-react';
import { Drawer } from '@astryxdesign/core/Drawer';
import { useViewportAtMost } from '../../lib/viewport.js';

// Drawer aplikasi bersama untuk SEMUA halaman admin (form buat/ubah
// dan detail). Komponen Astryx dipakai apa adanya lewat prop resmi;
// wrapper ini hanya mengatur komposisi milik aplikasi:
// - Mobile/tablet kecil (<=760px): drawer full layar (lebar 100vw,
//   tinggi penuh dari Astryx 100dvh), tanpa strip latar di kanan/
//   kiri. Di atas 760px tetap drawer samping selebar desktopWidth.
// - Header sticky: judul + tombol tutup (ikon Lucide) selalu
//   terlihat saat isi digulir; safe-area atas dihormati.
// - Isi (.hr-sheet) scroll sendiri di area konten Astryx; kaki
//   Batal/Simpan (.hr-sheet-actions) sticky bawah + safe-area.
// Laporan Dadan 2027-01-01: "Di mobile drawer kaya gini semua full
// aja buat full" — hampir semua drawer mobile kena strip kanan.
export default function AppDrawer({
    isOpen, onOpenChange, label, desktopWidth = 560, children,
}) {
    const fullScreen = useViewportAtMost(760);
    return (
        <Drawer
            isOpen={isOpen}
            onOpenChange={onOpenChange}
            side="end"
            width={fullScreen ? '100vw' : `min(${desktopWidth}px, 100vw)`}
            padding={0}
            experimental={{ isFullWidthOnMobile: true }}
            label={label}
        >
            <div className="hr-drawer">
                <div className="hr-drawer-head">
                    <h2>{label}</h2>
                    <button
                        type="button"
                        className="hr-drawer-close"
                        aria-label="Tutup"
                        onClick={() => onOpenChange(false)}
                    >
                        <X size={20} strokeWidth={2} aria-hidden="true" />
                    </button>
                </div>
                {children}
            </div>
        </Drawer>
    );
}
