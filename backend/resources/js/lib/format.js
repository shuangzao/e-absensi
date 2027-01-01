// Durasi menit -> teks manusia: "37 menit", "5 jam 37 menit", "5 jam",
// total panjang "2 hari 3 jam 5 menit" (bagian nol dihilangkan).
export function durationMinutes(minutes) {
    const total = Number(minutes);
    if (!Number.isFinite(total) || total < 0) return '–';
    const whole = Math.round(total);
    if (whole < 60) return `${whole} menit`;
    const d = Math.floor(whole / 1440);
    const h = Math.floor((whole % 1440) / 60);
    const m = whole % 60;
    return [
        d > 0 ? `${d} hari` : null,
        h > 0 ? `${h} jam` : null,
        m > 0 ? `${m} menit` : null,
    ].filter(Boolean).join(' ');
}
