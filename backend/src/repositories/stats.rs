//! Repository hitungan ringkasan: dashboard mobile, dashboard
//! admin, dan statistik bulan payroll/laporan. Semua hitungan
//! lewat aggregate builder/ORM bawaan (count/sum), bukan SQL
//! mentah.

use laravel::db::{self, col};

use crate::models::{
    Attendance, FaceChangeRequest, FaceTemplate, LeaveRequest,
    Notification, Overtime, ShiftSwap, User,
};

async fn count<M>(query: db::Builder<M>) -> i64 {
    query.count().await.unwrap_or(0) as i64
}

/// Hitungan dashboard mobile + badge approval.
/// Urutan: present, late, unread, pending_leave,
/// pending_overtime, pending_shift_swap, incoming_shift_swap,
/// pending_face_change, pending_attendance, face_count,
/// pending_approvals.
#[allow(clippy::too_many_arguments)]
pub async fn dashboard_counts(
    user_id: i64,
    month_start: &str,
    month_end: &str,
    is_admin: bool,
) -> (i64, i64, i64, i64, i64, i64, i64, i64, i64, i64, i64) {
    let month_attendance = |extra: db::Condition| {
        Attendance::query().filter(
            Attendance::user_id.eq(user_id)
                & Attendance::date.ge(month_start)
                & Attendance::date.lt(month_end)
                & Attendance::approval_status.eq("approved")
                & extra,
        )
    };
    let present = count(month_attendance(
        Attendance::check_in_at.is_not_null(),
    ))
    .await;
    let late = count(month_attendance(Attendance::status.eq("telat"))).await;
    let unread = Notification::query()
        .filter(
            Notification::user_id.eq(user_id)
                & Notification::is_read.eq(false),
        )
        .count()
        .await
        .unwrap_or(0) as i64;
    let pending_leave = LeaveRequest::query()
        .filter(
            LeaveRequest::user_id.eq(user_id)
                & LeaveRequest::status.eq("pending"),
        )
        .count()
        .await
        .unwrap_or(0) as i64;
    let pending_overtime = Overtime::query()
        .filter(
            Overtime::user_id.eq(user_id)
                & Overtime::status.eq("pending"),
        )
        .count()
        .await
        .unwrap_or(0) as i64;
    let pending_shift_swap = ShiftSwap::query()
        .filter(
            ShiftSwap::requester_id.eq(user_id)
                & ShiftSwap::status
                    .is_in(["pending_target", "pending_approval"]),
        )
        .count()
        .await
        .unwrap_or(0) as i64;
    let incoming_shift_swap = ShiftSwap::query()
        .filter(
            ShiftSwap::target_user_id.eq(user_id)
                & ShiftSwap::status.eq("pending_target"),
        )
        .count()
        .await
        .unwrap_or(0) as i64;
    let pending_face_change = FaceChangeRequest::query()
        .filter(
            FaceChangeRequest::user_id.eq(user_id)
                & FaceChangeRequest::status.eq("pending"),
        )
        .count()
        .await
        .unwrap_or(0) as i64;
    let pending_attendance = Attendance::query()
        .filter(
            Attendance::user_id.eq(user_id)
                & Attendance::approval_status.eq("pending"),
        )
        .count()
        .await
        .unwrap_or(0) as i64;
    let face_count = FaceTemplate::query()
        .filter(FaceTemplate::user_id.eq(user_id))
        .count()
        .await
        .unwrap_or(0) as i64;
    let pending_approvals = if is_admin {
        let a = Attendance::query()
            .filter(Attendance::approval_status.eq("pending"))
            .count()
            .await
            .unwrap_or(0);
        let l = LeaveRequest::query()
            .filter(LeaveRequest::status.eq("pending"))
            .count()
            .await
            .unwrap_or(0);
        let o = Overtime::query()
            .filter(Overtime::status.eq("pending"))
            .count()
            .await
            .unwrap_or(0);
        let w = ShiftSwap::query()
            .filter(ShiftSwap::status.eq("pending_approval"))
            .count()
            .await
            .unwrap_or(0);
        let f = FaceChangeRequest::query()
            .filter(FaceChangeRequest::status.eq("pending"))
            .count()
            .await
            .unwrap_or(0);
        (a + l + o + w + f) as i64
    } else {
        // Atasan: pengajuan bawahan langsung saja (ganti wajah
        // hanya admin, tidak dihitung di sini).
        let subordinates = db::table("users")
            .select(["id"])
            .filter(col("supervisor_id").eq(user_id));
        let a = count(
            db::table("attendances")
                .filter(col("approval_status").eq("pending"))
                .filter(col("user_id").is_in(subordinates.clone())),
        )
        .await;
        let l = count(
            db::table("leave_requests")
                .filter(col("status").eq("pending"))
                .filter(col("user_id").is_in(subordinates.clone())),
        )
        .await;
        let o = count(
            db::table("overtimes")
                .filter(col("status").eq("pending"))
                .filter(col("user_id").is_in(subordinates.clone())),
        )
        .await;
        let w = count(
            db::table("shift_swaps")
                .filter(col("status").eq("pending_approval"))
                .filter(col("requester_id").is_in(subordinates)),
        )
        .await;
        a + l + o + w
    };
    (
        present,
        late,
        unread,
        pending_leave,
        pending_overtime,
        pending_shift_swap,
        incoming_shift_swap,
        pending_face_change,
        pending_attendance,
        face_count,
        pending_approvals,
    )
}

/// Statistik dashboard admin. Hadir hari ini menghitung pending
/// juga (orangnya ada, belum final) tetapi tidak yang ditolak;
/// hadir bulan ini hanya yang final.
pub struct AdminStats {
    pub total_users: i64,
    pub present_today: i64,
    pub late_today: i64,
    pub on_break_now: i64,
    pub checked_out_today: i64,
    pub pending_leave: i64,
    pub pending_overtime: i64,
    pub pending_shift_swap: i64,
    pub pending_face_change: i64,
    pub face_enrolled: i64,
    pub device_flagged: i64,
    pub present_month: i64,
    pub pending_attendance: i64,
    pub pending_attendance_today: i64,
}

pub async fn admin_stats(
    today: &str,
    month_start: &str,
    month_end: &str,
) -> AdminStats {
    let today_attendance = |extra: db::Condition| {
        Attendance::query().filter(
            Attendance::date.eq(today)
                & Attendance::approval_status.ne("rejected")
                & extra,
        )
    };
    AdminStats {
        total_users: User::query().count().await.unwrap_or(0) as i64,
        present_today: count(today_attendance(
            Attendance::check_in_at.is_not_null(),
        ))
        .await,
        late_today: count(today_attendance(Attendance::status.eq("telat"))).await,
        on_break_now: count(today_attendance(
            Attendance::break_start_at.is_not_null()
                & Attendance::break_end_at.is_null(),
        ))
        .await,
        checked_out_today: count(today_attendance(
            Attendance::check_out_at.is_not_null(),
        ))
        .await,
        pending_leave: LeaveRequest::query()
            .filter(LeaveRequest::status.eq("pending"))
            .count()
            .await
            .unwrap_or(0) as i64,
        pending_overtime: Overtime::query()
            .filter(Overtime::status.eq("pending"))
            .count()
            .await
            .unwrap_or(0) as i64,
        pending_shift_swap: ShiftSwap::query()
            .filter(ShiftSwap::status.eq("pending_approval"))
            .count()
            .await
            .unwrap_or(0) as i64,
        pending_face_change: FaceChangeRequest::query()
            .filter(FaceChangeRequest::status.eq("pending"))
            .count()
            .await
            .unwrap_or(0) as i64,
        face_enrolled: FaceTemplate::query().count().await.unwrap_or(0) as i64,
        device_flagged: User::query()
            .filter(User::device_flagged.eq(true))
            .count()
            .await
            .unwrap_or(0) as i64,
        present_month: Attendance::query()
            .filter(
                Attendance::date.ge(month_start)
                    & Attendance::date.lt(month_end)
                    & Attendance::check_in_at.is_not_null()
                    & Attendance::approval_status.eq("approved"),
            )
            .count()
            .await
            .unwrap_or(0) as i64,
        pending_attendance: Attendance::query()
            .filter(Attendance::approval_status.eq("pending"))
            .count()
            .await
            .unwrap_or(0) as i64,
        pending_attendance_today: Attendance::query()
            .filter(
                Attendance::date.eq(today)
                    & Attendance::approval_status.eq("pending"),
            )
            .count()
            .await
            .unwrap_or(0) as i64,
    }
}

/// Statistik bulan satu pengguna untuk payroll/laporan. Absensi
/// pending/ditolak dan lembur terkait absensi non-final tidak
/// dihitung.
pub struct MonthStats {
    pub present_days: i64,
    pub late_days: i64,
    pub late_minutes: i64,
    pub work_minutes: i64,
    pub leave_days: i64,
    pub overtime_hours_approved: f64,
    pub overtime_amount_approved: i64,
    pub overtime_hours_pending: f64,
    pub overtime_amount_pending: i64,
    pub break_minutes: i64,
    pub break_days: i64,
}

pub async fn month_stats(user_id: i64, start: &str, end: &str) -> MonthStats {
    let final_attendance = || {
        Attendance::query().filter(
            Attendance::user_id.eq(user_id)
                & Attendance::date.ge(start)
                & Attendance::date.lt(end)
                & Attendance::approval_status.eq("approved"),
        )
    };
    let present_days = final_attendance()
        .filter(Attendance::check_in_at.is_not_null())
        .count()
        .await
        .unwrap_or(0) as i64;
    let late_days = final_attendance()
        .filter(Attendance::status.eq("telat"))
        .count()
        .await
        .unwrap_or(0) as i64;
    let late_minutes = final_attendance()
        .sum(Attendance::late_minutes)
        .await
        .ok()
        .flatten()
        .unwrap_or(0);
    let work_minutes = final_attendance()
        .sum(Attendance::work_minutes)
        .await
        .ok()
        .flatten()
        .unwrap_or(0);
    let break_minutes = final_attendance()
        .sum(Attendance::break_minutes)
        .await
        .ok()
        .flatten()
        .unwrap_or(0);
    let break_days = final_attendance()
        .filter(Attendance::break_end_at.is_not_null())
        .count()
        .await
        .unwrap_or(0) as i64;
    let leave_days = LeaveRequest::query()
        .filter(
            LeaveRequest::user_id.eq(user_id)
                & LeaveRequest::start_date.ge(start)
                & LeaveRequest::start_date.lt(end)
                & LeaveRequest::status.eq("disetujui"),
        )
        .count()
        .await
        .unwrap_or(0) as i64;
    let (mut overtime_hours_approved, mut overtime_amount_approved) = (0.0f64, 0i64);
    let (mut overtime_hours_pending, mut overtime_amount_pending) = (0.0f64, 0i64);
    for (_, status, hours, amount) in
        super::recap::overtime_sums(start, end, Some(user_id)).await
    {
        match status.as_str() {
            "disetujui" => {
                overtime_hours_approved = hours;
                overtime_amount_approved = amount;
            }
            "pending" => {
                overtime_hours_pending = hours;
                overtime_amount_pending = amount;
            }
            _ => {}
        }
    }
    MonthStats {
        present_days,
        late_days,
        late_minutes,
        work_minutes,
        leave_days,
        overtime_hours_approved,
        overtime_amount_approved,
        overtime_hours_pending,
        overtime_amount_pending,
        break_minutes,
        break_days,
    }
}

/// Jumlah pengajuan izin pengguna yang mulai pada bulan itu
/// (semua status), untuk laporan bulanan.
pub async fn leave_count_in_month(user_id: i64, start: &str, end: &str) -> i64 {
    LeaveRequest::query()
        .filter(
            LeaveRequest::user_id.eq(user_id)
                & LeaveRequest::start_date.ge(start)
                & LeaveRequest::start_date.lt(end),
        )
        .count()
        .await
        .unwrap_or(0) as i64
}
