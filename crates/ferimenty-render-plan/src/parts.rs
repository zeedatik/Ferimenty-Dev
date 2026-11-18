//! Partes de video por duración acumulada (de `_agrupar_nodos_en_partes`).

/// Reparte clips contiguos en `n` partes de duración similar. Nunca devuelve partes vacías:
/// si hay menos clips que partes, hay tantas partes como clips.
pub fn split_parts(frames: &[u32], n: u32) -> Vec<Vec<usize>> {
    if frames.is_empty() {
        return vec![];
    }
    let n = (n.max(1) as usize).min(frames.len());
    let total: u64 = frames.iter().map(|&f| u64::from(f)).sum();
    let mut parts: Vec<Vec<usize>> = vec![vec![]];
    let mut cum = 0u64;
    for (i, &f) in frames.iter().enumerate() {
        let k = parts.len();
        let remaining_clips = frames.len() - i;
        let remaining_parts = n - k;
        // abrir parte nueva si ya alcanzamos el objetivo acumulado de las anteriores
        // o si hacen falta todos los clips restantes para llenar las partes que faltan
        let reached = cum * n as u64 >= total * k as u64;
        if !parts[k - 1].is_empty() && k < n && (reached || remaining_clips <= remaining_parts) {
            parts.push(vec![]);
        }
        parts.last_mut().expect("parte").push(i);
        cum += u64::from(f);
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_part() {
        assert_eq!(split_parts(&[30, 30, 30], 1), vec![vec![0, 1, 2]]);
    }

    #[test]
    fn balanced_by_duration() {
        // 100,100,100,100 en 2 -> 2+2
        assert_eq!(
            split_parts(&[100, 100, 100, 100], 2),
            vec![vec![0, 1], vec![2, 3]]
        );
        // un clip largo y varios cortos
        let p = split_parts(&[300, 50, 50, 50, 50, 50, 50], 2);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0], vec![0]);
    }

    #[test]
    fn never_empty_and_covers_all() {
        for n in 1..8 {
            let fr = [10, 200, 5, 5, 90, 7, 60];
            let p = split_parts(&fr, n);
            assert!(p.iter().all(|x| !x.is_empty()), "{n}: {p:?}");
            let flat: Vec<usize> = p.iter().flatten().copied().collect();
            assert_eq!(flat, (0..fr.len()).collect::<Vec<_>>());
            assert_eq!(p.len(), (n as usize).min(fr.len()));
        }
        assert!(split_parts(&[], 3).is_empty());
    }
}
