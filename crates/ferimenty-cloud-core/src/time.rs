//! Fechas: todo instante es UTC con reloj del servidor (CLOUD-C1 §3.1). Sin `chrono`.

use ferimenty_licensing::time::{SECS_PER_DAY, day_index, day_string};

pub type Instant = i64;

/// Dia civil (`aaaa-mm-dd`) desde un indice de dia Unix (algoritmo de Howard Hinnant).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// `YYYY-MM-DDTHH:MM:SSZ`.
pub fn rfc3339(t: Instant) -> String {
    let days = t.div_euclid(SECS_PER_DAY);
    let rem = t.rem_euclid(SECS_PER_DAY);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// Dia UTC `AAAA-MM-DD` del instante.
pub fn day_of(t: Instant) -> String {
    day_string(day_index(t))
}

/// Primer instante del dia UTC siguiente.
pub fn next_midnight(t: Instant) -> Instant {
    (day_index(t) + 1) * SECS_PER_DAY
}

/// Inicio del dia UTC.
pub fn midnight(t: Instant) -> Instant {
    day_index(t) * SECS_PER_DAY
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc3339_matches_vector_t0() {
        // T0 de los vectores de licencias: 2026-11-20T12:00:00Z
        assert_eq!(rfc3339(1_795_176_000), "2026-11-20T12:00:00Z");
        assert_eq!(rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(rfc3339(-1), "1969-12-31T23:59:59Z");
    }

    #[test]
    fn day_helpers_use_utc() {
        let t = 1_795_176_000;
        assert_eq!(day_of(t), "2026-11-20");
        assert_eq!(next_midnight(t), 1_795_219_200);
        assert_eq!(midnight(t), 1_795_132_800);
    }
}
