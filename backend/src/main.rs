use std::process::ExitCode;
fn main() -> ExitCode {
    // Migrasi + seed saat serve dijalankan hook booted di app.rs
    // (async, di dalam konteks aplikasi); perintah console
    // (migrate, db:seed, ...) berjalan tanpa layanan samping itu.
    app::configure().run()
}
