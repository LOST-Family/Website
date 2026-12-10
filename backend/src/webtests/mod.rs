//! Tests der Website über die echte Routentabelle (`crate::routen`).
//!
//! Aufbau und Datenbank: siehe `umgebung.rs`. Ausführen (hier ist kein cargo
//! installiert, deshalb im Container; Postgres als Wegwerf-Container):
//!
//! ```text
//! WEBTESTS_DATABASE_URL=postgres://probe:…@127.0.0.1:55432/probe cargo test
//! ```

pub mod umgebung;

/// Eine frische Testdatenbank oder — ohne `WEBTESTS_DATABASE_URL` — den Test
/// mit Hinweis beenden.
macro_rules! db_oder_raus {
    () => {{
        fn f() {}
        let name = std::any::type_name_of_val(&f);
        match $crate::webtests::umgebung::frische_db(name).await {
            Some(p) => p,
            None => return,
        }
    }};
}

mod anmeldung;
mod fehlerpfade;
mod konten;
mod filter;
mod rechte;
mod schreibweg;
