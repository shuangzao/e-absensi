use laravel::db::seeder;
use laravel::model::row;
use crate::models::{Office, Shift};

/// Seed kantor + shift bawaan + tarif lembur bawaan (idempoten).
/// Koordinat kantor pusat bawaan: Sumedang; admin dapat mengubahnya
/// di panel admin /admin (radius geofence dalam meter). Upsert
/// hanya memperbarui kolom nama (nilai sama) saat konflik agar
/// perubahan admin atas kantor/shift bawaan tidak tertimpa seed
/// berikutnya — sama seperti INSERT OR IGNORE sebelumnya.
#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    let offices = [row!(Office {
        name: "Kantor Pusat",
        address: "Sumedang, Jawa Barat",
        latitude: -6.8579,
        longitude: 107.9203,
        radius_m: 200,
    })];
    Office::upsert(offices, [Office::name], [Office::name]).await?;

    let shifts = [
        ("Pagi", "08:00", "17:00", 15, "12:00", "13:00", 60),
        ("Siang", "13:00", "21:00", 15, "17:30", "18:30", 60),
        ("Malam", "21:00", "05:00", 15, "00:00", "01:00", 60),
    ].map(|(name, start_time, end_time, late_tolerance_minutes,
            break_start_time, break_end_time, break_duration_minutes)| {
        row!(Shift { name, start_time, end_time, late_tolerance_minutes,
                     break_start_time, break_end_time, break_duration_minutes })
    });
    Shift::upsert(shifts, [Shift::name], [Shift::name]).await?;

    // Tarif lembur bawaan (tidak menimpa yang sudah diubah admin).
    crate::repositories::settings::seed_defaults().await;
    Ok(())
}
