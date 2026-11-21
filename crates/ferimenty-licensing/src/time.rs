//! Tiempo como parametro. `Instant` son segundos Unix UTC; el dia de cuota es el dia calendario UTC (DD-3).

/// Segundos desde 1970-01-01T00:00:00Z.
pub type Instant = i64;

pub const SECS_PER_DAY: i64 = 86_400;
pub const SECS_PER_HOUR: i64 = 3_600;

/// Indice de dia UTC (dias desde 1970-01-01).
pub fn day_index(t: Instant) -> i64 {
    t.div_euclid(SECS_PER_DAY)
}

/// Primer instante (00:00:00 UTC) del dia siguiente a `t`: hora de reinicio de la cuota.
pub fn next_day_start(t: Instant) -> Instant {
    (day_index(t) + 1) * SECS_PER_DAY
}

/// `YYYY-MM-DD` del indice de dia (algoritmo `civil_from_days` de H. Hinnant).
pub fn day_string(day: i64) -> String {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

/// Inversa de [`day_string`]; `None` si el texto no es una fecha valida `YYYY-MM-DD`.
pub fn parse_day(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let y: i64 = s[0..4].parse().ok()?;
    let m: i64 = s[5..7].parse().ok()?;
    let d: i64 = s[8..10].parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let day = era * 146_097 + doe - 719_468;
    (day_string(day) == s).then_some(day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_days() {
        assert_eq!(day_string(0), "1970-01-01");
        assert_eq!(day_string(day_index(1_795_132_800)), "2026-11-20");
        assert_eq!(parse_day("2026-11-20"), Some(day_index(1_795_132_800)));
        assert_eq!(parse_day("2026-02-30"), None);
        assert_eq!(
            next_day_start(1_795_132_800 + 5),
            1_795_132_800 + SECS_PER_DAY
        );
    }
}
