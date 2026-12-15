//! ANC format 1. Frequencies depend on the unreported internal sample rate.
pub(super) struct Filter {
    pub id: u16,
    pub sections: usize,
    pub radius: f64,
    pub dc_db: Option<f64>,
}

pub(super) fn parse(data: &[u8]) -> Option<Vec<Filter>> {
    let word = |i| Some(u16::from_le_bytes(data.get(i..i + 2)?.try_into().ok()?));
    let count = usize::from(word(2)?);
    if word(0)? != 1 || count == 0 {
        return None;
    }
    let payload = data.get(4 + 6 * count..)?;
    let mut filters = Vec::with_capacity(count);
    let mut used = vec![false; payload.len()];
    for i in 0..count {
        let h = 4 + 6 * i;
        let id = word(h)?;
        let offset = usize::from(word(h + 2)?);
        let size = usize::from(word(h + 4)?);
        let region = used.get_mut(offset..offset + size)?;
        if size == 0 || size % 40 != 0 || region.contains(&true) {
            return None;
        }
        region.fill(true);
        let mut radius = 0.0_f64;
        let mut dc_db = Some(0.0);
        for bytes in payload[offset..offset + size].chunks_exact(40) {
            let mut values = [0.0; 5];
            for (v, b) in values.iter_mut().zip(bytes.chunks_exact(8)) {
                *v = f64::from_le_bytes(b.try_into().ok()?);
                if !v.is_finite() {
                    return None;
                }
            }
            let [b0, b1, b2, a1, a2] = values;
            let disc = a1 * a1 - 4.0 * a2;
            let pole = if disc < 0.0 {
                a2.sqrt()
            } else {
                (a1.abs() + disc.sqrt()) / 2.0
            };
            if !pole.is_finite() {
                return None;
            }
            radius = radius.max(pole);
            let dc = ((b0 + b1 + b2) / (1.0 + a1 + a2)).abs();
            dc_db = dc_db
                .map(|v| v + 20.0 * dc.log10())
                .filter(|v| v.is_finite());
        }
        filters.push(Filter {
            id,
            sections: size / 40,
            radius,
            dc_db,
        });
    }
    if used.contains(&false) {
        return None;
    }
    Some(filters)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut data = vec![1, 0, 1, 0, 3, 0, 0, 0, 40, 0];
        for v in [1.0_f64, 0.0, 0.0, -0.5, 0.0] {
            data.extend(v.to_le_bytes());
        }
        data
    }

    #[test]
    fn checks_response_without_assuming_sample_rate() {
        let filters = parse(&sample()).unwrap();
        assert_eq!((filters[0].id, filters[0].sections), (3, 1));
        assert!((filters[0].radius - 0.5).abs() < 1e-9);
        assert!((filters[0].dc_db.unwrap() - 6.0206).abs() < 0.0001);
    }

    #[test]
    fn rejects_bad_tables_and_nonfinite_values() {
        let data = sample();
        for end in 0..data.len() {
            assert!(parse(&data[..end]).is_none());
        }
        for (i, v) in [(0, 2), (2, 0), (6, 1), (8, 0), (8, 39)] {
            let mut b = data.clone();
            b[i] = v;
            assert!(parse(&b).is_none());
        }
        let mut bad = sample();
        bad[10..18].copy_from_slice(&f64::NAN.to_le_bytes());
        assert!(parse(&bad).is_none());
    }

    #[test]
    fn complex_poles_and_zero_dc_are_distinct() {
        let mut b = sample();
        b[18..26].copy_from_slice(&(-1.0_f64).to_le_bytes());
        b[42..50].copy_from_slice(&0.81_f64.to_le_bytes());
        let f = parse(&b).unwrap();
        assert!((f[0].radius - 0.9).abs() < 1e-9);
        assert!(f[0].dc_db.is_none());
    }
}
