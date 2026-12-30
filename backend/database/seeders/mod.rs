use laravel::db::seeder;
use laravel::model::row;
use crate::models::{Office, Shift};

/// Seed kantor + shift bawaan (idempoten lewat upsert nama unik).
/// Koordinat kantor pusat bawaan: Sumedang; admin dapat mengubahnya
/// langsung di tabel offices (radius geofence dalam meter).
#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    let offices = [row!(Office {
        name: "Kantor Pusat",
        address: "Sumedang, Jawa Barat",
        latitude: -6.8579,
        longitude: 107.9203,
        radius_m: 200,
    })];
    Office::upsert(offices, [Office::name], [Office::address]).await?;

    let shifts = [
        ("Pagi", "08:00", "17:00", 15),
        ("Siang", "13:00", "21:00", 15),
        ("Malam", "21:00", "05:00", 15),
    ].map(|(name, start_time, end_time, late_tolerance_minutes)| {
        row!(Shift { name, start_time, end_time, late_tolerance_minutes })
    });
    Shift::upsert(shifts, [Shift::name], [Shift::start_time]).await?;
    Ok(())
}
