//! Repository data rekap bulanan: baris absensi final, rentang
//! izin disetujui, dan agregat lembur per status. Query gabungan
//! per tabel (bukan per pengguna) untuk rekap admin.

use laravel::db::{self, col};

/// (user_id, date, status, late_minutes, work_minutes,
/// break_minutes, break_end_at) absensi final satu bulan.
pub type AttendanceRow = (i64, String, String, i64, i64, i64, Option<String>);

fn attendance_query(start: &str, end: &str) -> db::Builder {
    db::table("attendances")
        .select([
            "user_id", "date", "status", "late_minutes",
            "work_minutes", "break_minutes", "break_end_at",
        ])
        .filter(
            col("date").ge(start)
                & col("date").lt(end)
                & col("check_in_at").is_not_null()
                & col("approval_status").eq("approved"),
        )
}

#[derive(db::FromRow)]
struct AttendanceDbRow {
    user_id: i64,
    date: String,
    status: String,
    late_minutes: i64,
    work_minutes: i64,
    break_minutes: i64,
    break_end_at: Option<String>,
}

impl From<AttendanceDbRow> for AttendanceRow {
    fn from(r: AttendanceDbRow) -> Self {
        (
            r.user_id,
            r.date,
            r.status,
            r.late_minutes,
            r.work_minutes,
            r.break_minutes,
            r.break_end_at,
        )
    }
}

pub async fn attendance_rows(
    start: &str,
    end: &str,
    user_id: Option<i64>,
) -> Vec<AttendanceRow> {
    let mut query = attendance_query(start, end);
    if let Some(user_id) = user_id {
        query = query.filter(col("user_id").eq(user_id));
    }
    query
        .get::<AttendanceDbRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(AttendanceRow::from)
        .collect()
}

/// (user_id, start_date, end_date) izin disetujui yang beririsan
/// dengan bulan.
pub async fn approved_leave_ranges(
    start: &str,
    end: &str,
    user_id: Option<i64>,
) -> Vec<(i64, String, String)> {
    #[derive(db::FromRow)]
    struct Row {
        user_id: i64,
        start_date: String,
        end_date: String,
    }
    let mut query = db::table("leave_requests")
        .select(["user_id", "start_date", "end_date"])
        .filter(
            col("status").eq("disetujui")
                & col("start_date").lt(end)
                & col("end_date").ge(start),
        );
    if let Some(user_id) = user_id {
        query = query.filter(col("user_id").eq(user_id));
    }
    query
        .get::<Row>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|r| (r.user_id, r.start_date, r.end_date))
        .collect()
}

/// (user_id, status, total jam, total rupiah) lembur satu bulan.
/// Lembur yang menempel pada absensi non-final tidak dihitung.
pub async fn overtime_sums(
    start: &str,
    end: &str,
    user_id: Option<i64>,
) -> Vec<(i64, String, f64, i64)> {
    #[derive(db::FromRow)]
    struct Row {
        user_id: i64,
        status: String,
        hours: Option<f64>,
        amount: Option<i64>,
    }
    let mut query = db::table("overtimes as o")
        .select((
            "o.user_id as user_id",
            "o.status as status",
            col("o.hours").sum().alias("hours"),
            col("o.amount").sum().alias("amount"),
        ))
        .left_join("attendances as a", col("a.id").eq(col("o.attendance_id")))
        .filter(
            col("o.date").ge(start)
                & col("o.date").lt(end)
                & (col("o.attendance_id").is_null()
                    | col("a.approval_status").eq("approved")),
        )
        .group_by(["o.user_id", "o.status"]);
    if let Some(user_id) = user_id {
        query = query.filter(col("o.user_id").eq(user_id));
    }
    query
        .get::<Row>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|r| {
            (
                r.user_id,
                r.status,
                r.hours.unwrap_or(0.0),
                r.amount.unwrap_or(0),
            )
        })
        .collect()
}
