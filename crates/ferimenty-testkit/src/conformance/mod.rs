//! Suites de conformidad por puerto, reutilizables por los adaptadores reales (docs/14 §5.1).
//!
//! Cada suite son funciones `async` que reciben `&dyn Puerto` y un macro que genera un módulo de
//! `#[test]` (uno por escenario). Uso en un adaptador:
//!
//! ```ignore
//! ferimenty_testkit::repository_suite!(sqlite, SqliteRepo::open_temp().await);
//! ferimenty_testkit::artifact_store_suite!(fs, FsStore::temp());
//! ```
//! El segundo argumento es una expresión que se evalúa dentro de un contexto `async`
//! (puede usar `.await`) y se crea de nuevo para cada escenario.

pub mod artifact_store;
pub mod assembler;
pub mod capturer;
pub mod llm_backend;
pub mod repository;
pub mod tts;

use std::future::Future;

/// Ejecuta un futuro en un runtime de un hilo (para los `#[test]` generados por los macros).
pub fn block_on<F: Future>(f: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
        .block_on(f)
}

#[doc(hidden)]
#[macro_export]
macro_rules! __conformance_tests {
    ($name:ident, $make:expr, $module:path, [$($f:ident),* $(,)?]) => {
        #[allow(unused_imports)]
        mod $name {
            use super::*;
            use $module as suite;
            $(
                #[test]
                fn $f() {
                    $crate::conformance::block_on(async {
                        let sut = $make;
                        suite::$f(&sut).await;
                    });
                }
            )*
        }
    };
}

/// `ProjectRepository` + `JobRepository` + `EventStore` implementados por el mismo valor.
#[macro_export]
macro_rules! repository_suite {
    ($name:ident, $make:expr) => {
        $crate::__conformance_tests!(
            $name,
            $make,
            $crate::conformance::repository,
            [
                create_get_roundtrip,
                get_missing_is_not_found,
                list_orders_by_updated_desc,
                save_bumps_version_and_persists,
                save_with_stale_version_conflicts,
                delete_removes_project,
                job_upsert_get_and_missing,
                job_list_by_project_filters_and_limits,
                job_mark_interrupted_on_boot,
                event_seq_monotonic_per_project,
                event_since_ordered_and_limited,
            ]
        );
    };
}

#[macro_export]
macro_rules! artifact_store_suite {
    ($name:ident, $make:expr) => {
        $crate::__conformance_tests!(
            $name,
            $make,
            $crate::conformance::artifact_store,
            [
                resolve_rejects_escapes,
                resolve_creates_parent_dirs,
                put_bytes_returns_sha256_and_writes,
                exists_and_remove_project,
                list_renders_mtime_desc,
            ]
        );
    };
}

#[macro_export]
macro_rules! llm_backend_suite {
    ($name:ident, $make:expr) => {
        $crate::__conformance_tests!(
            $name,
            $make,
            $crate::conformance::llm_backend,
            [
                every_role_returns_content,
                cancelled_token_returns_cancelled,
                describe_and_unload,
            ]
        );
    };
}

#[macro_export]
macro_rules! tts_suite {
    ($name:ident, $make:expr) => {
        $crate::__conformance_tests!(
            $name,
            $make,
            $crate::conformance::tts,
            [
                synthesize_writes_wav_matching_duration,
                empty_text_is_silence_of_1_5s,
                voices_and_version,
                cancelled_returns_cancelled,
            ]
        );
    };
}

#[macro_export]
macro_rules! aligner_suite {
    ($name:ident, $make:expr) => {
        $crate::__conformance_tests!(
            $name,
            $make,
            $crate::conformance::tts,
            [align_covers_all_words_monotonic, align_empty_text_is_empty,]
        );
    };
}

#[macro_export]
macro_rules! capturer_suite {
    ($name:ident, $make:expr) => {
        $crate::__conformance_tests!(
            $name,
            $make,
            $crate::conformance::capturer,
            [
                capture_writes_png_of_requested_size,
                cancelled_returns_cancelled,
            ]
        );
    };
}

#[macro_export]
macro_rules! motion_suite {
    ($name:ident, $make:expr) => {
        $crate::__conformance_tests!(
            $name,
            $make,
            $crate::conformance::capturer,
            [
                motion_writes_numbered_frames,
                motion_cancelled_returns_cancelled,
            ]
        );
    };
}

#[macro_export]
macro_rules! assembler_suite {
    ($name:ident, $make:expr) => {
        $crate::__conformance_tests!(
            $name,
            $make,
            $crate::conformance::assembler,
            [
                silence_writes_probeable_wav,
                assemble_writes_mp4_and_reports_duration,
                assemble_cancelled_returns_cancelled,
            ]
        );
    };
}
