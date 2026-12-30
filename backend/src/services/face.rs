//! Verifikasi wajah dari template yang dihitung klien.
//!
//! Dua mode template diterima:
//! - `landmark`: vektor datar titik landmark/kontur ML Kit ternormalisasi
//!   0..1 terhadap kotak wajah, `-1` = titik tidak terdeteksi (yang dipakai
//!   aplikasi Android). Kemiripan = `1 - RMSE` atas koordinat yang sama-sama
//!   terdeteksi; ambang bawaan 0,90 (`FACE_LANDMARK_THRESHOLD`).
//! - `embedding`: vektor embedding bebas (mis. FaceNet). Kemiripan =
//!   cosine similarity; ambang bawaan 0,60 (`FACE_MATCH_THRESHOLD`).
//!
//! Server tidak pernah menyimpan foto mentah untuk pendaftaran wajah:
//! yang disimpan hanya template + hash SHA-256 selfie pendaftaran.

use serde_json::Value;

pub const MIN_DIMENSION: usize = 8;
pub const MAX_DIMENSION: usize = 4096;

/// Ambil template dari body: `face_template`, `template`, atau `embedding`.
pub fn template_from_body(body: &Value) -> Option<Vec<f64>> {
    for key in ["face_template", "template", "embedding"] {
        if let Some(arr) = body[key].as_array() {
            let values: Option<Vec<f64>> = arr.iter().map(|v| v.as_f64()).collect();
            if let Some(values) = values {
                return Some(values);
            }
        }
    }
    None
}

pub fn validate(template: &[f64]) -> Result<(), &'static str> {
    if template.len() < MIN_DIMENSION || template.len() > MAX_DIMENSION {
        return Err("Template wajah tidak valid (jumlah titik di luar rentang).");
    }
    if template.iter().any(|v| !v.is_finite()) {
        return Err("Template wajah tidak valid (nilai bukan angka).");
    }
    let usable = template.iter().filter(|v| **v != -1.0).count();
    if usable < MIN_DIMENSION {
        return Err("Wajah tidak terbaca jelas. Ulangi pengambilan dengan cahaya cukup.");
    }
    if template.iter().all(|v| *v == 0.0) {
        return Err("Template wajah kosong.");
    }
    Ok(())
}

/// Mode ditentukan dari isi template: semua nilai di [-1, 1] dan ada
/// nilai dalam [0, 1] berarti landmark ternormalisasi.
pub fn mode_of(template: &[f64]) -> &'static str {
    let landmark = template
        .iter()
        .all(|v| *v == -1.0 || (0.0..=1.0).contains(v));
    if landmark { "landmark" } else { "embedding" }
}

pub fn threshold_for(mode: &str) -> f64 {
    let (key, default) = if mode == "landmark" {
        ("FACE_LANDMARK_THRESHOLD", 0.90)
    } else {
        ("FACE_MATCH_THRESHOLD", 0.60)
    };
    std::env::var(key)
        .ok()
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| (0.0..=1.0).contains(v))
        .unwrap_or(default)
}

/// Apakah verifikasi wajah wajib saat check-in (bawaan: wajib).
/// `FACE_REQUIRED=0` hanya untuk keadaan darurat yang disadari admin.
pub fn face_required() -> bool {
    std::env::var("FACE_REQUIRED")
        .map(|v| !matches!(v.trim(), "0" | "false" | "no"))
        .unwrap_or(true)
}

/// Skor kemiripan 0..1, atau None bila dimensi berbeda / titik bersama
/// terlalu sedikit untuk dibandingkan dengan adil.
pub fn similarity(enrolled: &[f64], candidate: &[f64], mode: &str) -> Option<f64> {
    if enrolled.len() != candidate.len() || enrolled.is_empty() {
        return None;
    }
    if mode == "landmark" {
        let mut sum_sq = 0.0;
        let mut n = 0usize;
        for (a, b) in enrolled.iter().zip(candidate.iter()) {
            if *a == -1.0 || *b == -1.0 {
                continue;
            }
            sum_sq += (a - b) * (a - b);
            n += 1;
        }
        if n < MIN_DIMENSION {
            return None;
        }
        let rmse = (sum_sq / n as f64).sqrt();
        Some((1.0 - rmse).clamp(0.0, 1.0))
    } else {
        let dot: f64 = enrolled.iter().zip(candidate.iter()).map(|(a, b)| a * b).sum();
        let norm_a: f64 = enrolled.iter().map(|a| a * a).sum::<f64>().sqrt();
        let norm_b: f64 = candidate.iter().map(|b| b * b).sum::<f64>().sqrt();
        if norm_a == 0.0 || norm_b == 0.0 {
            return None;
        }
        Some((dot / (norm_a * norm_b)).clamp(-1.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn landmark_same_face_scores_high() {
        let a = vec![0.30, 0.40, 0.70, 0.40, 0.50, 0.55, 0.40, 0.75, 0.60, 0.75, -1.0, -1.0];
        let b = vec![0.31, 0.41, 0.69, 0.40, 0.50, 0.56, 0.41, 0.74, 0.59, 0.76, -1.0, -1.0];
        let score = similarity(&a, &b, "landmark").unwrap();
        assert!(score > 0.98, "score={score}");
    }

    #[test]
    fn landmark_different_face_scores_lower() {
        let a = vec![0.30, 0.40, 0.70, 0.40, 0.50, 0.55, 0.40, 0.75, 0.60, 0.75, 0.20, 0.20];
        let b = vec![0.15, 0.25, 0.85, 0.25, 0.50, 0.70, 0.25, 0.90, 0.75, 0.90, 0.05, 0.05];
        let score = similarity(&a, &b, "landmark").unwrap();
        assert!(score < 0.90, "score={score}");
    }

    #[test]
    fn embedding_cosine() {
        let a = vec![1.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        assert_eq!(mode_of(&a), "embedding");
        assert!(similarity(&a, &a, "embedding").unwrap() > 0.999);
        let b = vec![0.0, 1.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0];
        assert!(similarity(&a, &b, "embedding").unwrap() < 0.01);
    }
}
