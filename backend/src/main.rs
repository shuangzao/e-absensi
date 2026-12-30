use std::process::ExitCode;
fn main() -> ExitCode {
    // Console commands (migrate, db:seed, ...) run without the HTTP
    // side services; only serving boots schema init + seed defaults.
    if std::env::args().len() <= 1 {
        app::services::db::init();
    }
    app::configure().run()
}
