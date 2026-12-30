use laravel::prelude::*;
use crate::http::handlers;

pub fn routes(route: &mut Router) {
    route.get("/api/health", handlers::health);
    route.post("/api/auth/register", handlers::register);
    route.post("/api/auth/login", handlers::login);
    route.post("/api/auth/google", handlers::google_login);
    route.get("/api/me", handlers::me);
    route.get("/api/dashboard", handlers::dashboard);
    route.get("/api/offices", handlers::offices);
    route.get("/api/shifts", handlers::shifts);
    route.post("/api/attendance/check-in", handlers::check_in);
    route.post("/api/attendance/check-out", handlers::check_out);
    route.get("/api/attendance/history", handlers::attendance_history);
    route.post("/api/leave", handlers::create_leave);
    route.get("/api/leave", handlers::list_leave);
    route.post("/api/overtime", handlers::create_overtime);
    route.get("/api/overtime", handlers::list_overtime);
    route.get("/api/payroll", handlers::payroll);
    route.get("/api/reports/monthly", handlers::monthly_report);
    route.get("/api/notifications", handlers::notifications);
    route.post("/api/notifications/read", handlers::read_notifications);
}
