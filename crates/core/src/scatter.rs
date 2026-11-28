//! Points scattered evenly but irregularly over a rectangle (blue noise), the way EasyGCode
//! places its coat hanger's spikes: Mitchell's best candidate, then an optional relaxation that
//! pushes points closer than the ideal spacing apart.

use crate::geom::P3;

/// The generator EasyGCode uses (mulberry32): the same seed always gives the same numbers.
struct Mulberry32(u32);

impl Mulberry32 {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6D2B_79F5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(1 | t);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

/// The most points one scatter may make.
pub const MAX_SCATTER: usize = 5000;

/// `count` points over x in −width/2..width/2 and y in 0..height (z = 0), each the best of 15
/// random candidates (the one farthest from the points so far). With `relax`, up to 30 rounds push
/// any two points closer than the ideal spacing for this many points apart, EasyGCode's way:
/// each round's pushes are added up and applied together.
pub fn scatter(
    width: f64,
    height: f64,
    count: usize,
    seed: f64,
    relax: bool,
) -> Result<Vec<P3>, String> {
    if !(width.is_finite() && width > 0.0 && height.is_finite() && height > 0.0) {
        return Err("`width` and `height` must be more than 0".into());
    }
    if count > MAX_SCATTER {
        return Err(format!("at most {MAX_SCATTER} points, got {count}"));
    }
    let seed = if seed.is_finite() {
        seed as i64 as u32
    } else {
        1
    };
    let mut rng = Mulberry32(if seed == 0 { 1 } else { seed });
    let mut pts: Vec<[f64; 2]> = Vec::with_capacity(count);
    for i in 0..count {
        let tries = if i == 0 { 1 } else { 15 };
        let mut best = [0.0; 2];
        let mut best_d = -1.0;
        for _ in 0..tries {
            let x = -width / 2.0 + rng.next() * width;
            let y = rng.next() * height;
            let d = pts
                .iter()
                .map(|q| (q[0] - x).hypot(q[1] - y))
                .fold(f64::INFINITY, f64::min);
            if d > best_d {
                (best, best_d) = ([x, y], d);
            }
        }
        pts.push(best);
    }
    if relax && count > 1 {
        // EasyGCode's relaxSpacing: each round adds up every pair's push first and moves the
        // points after (damped by a half), and stops once no two points are too close.
        let target = ((2.0 / 3f64.sqrt()) * (width * height / count as f64)).sqrt();
        for _ in 0..30 {
            let mut moves = vec![[0.0f64; 2]; count];
            let mut any_close = false;
            for a in 0..count {
                for b in a + 1..count {
                    let (dx, dy) = (pts[b][0] - pts[a][0], pts[b][1] - pts[a][1]);
                    let d = dx.hypot(dy);
                    if d < 1e-9 {
                        any_close = true;
                        moves[a][0] -= target * 0.5;
                        moves[b][0] += target * 0.5;
                    } else if d < target {
                        any_close = true;
                        let push = (target - d) * 0.5 * 0.5;
                        let (ux, uy) = (dx / d, dy / d);
                        moves[a][0] -= ux * push;
                        moves[a][1] -= uy * push;
                        moves[b][0] += ux * push;
                        moves[b][1] += uy * push;
                    }
                }
            }
            if !any_close {
                break;
            }
            for (p, m) in pts.iter_mut().zip(&moves) {
                p[0] = (p[0] + m[0]).clamp(-width / 2.0, width / 2.0);
                p[1] = (p[1] + m[1]).clamp(0.0, height);
            }
        }
    }
    Ok(pts.into_iter().map(|p| [p[0], p[1], 0.0]).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mulberry32_matches_javascript() {
        // From Node.js: mulberry32(1) gives these first three numbers.
        let mut r = Mulberry32(1);
        let got: Vec<f64> = (0..3).map(|_| r.next()).collect();
        assert_eq!(
            got,
            vec![0.6270739405881613, 0.002735721180215478, 0.5274470399599522]
        );
    }

    #[test]
    fn scattered_points_spread_out() {
        let a = scatter(100.0, 50.0, 60, 7.0, true).unwrap();
        assert_eq!(a.len(), 60);
        assert_eq!(a, scatter(100.0, 50.0, 60, 7.0, true).unwrap());
        assert!(
            a.iter()
                .all(|p| p[0].abs() <= 50.0 && (0.0..=50.0).contains(&p[1]))
        );
        let closest = (0..a.len())
            .flat_map(|i| (i + 1..a.len()).map(move |j| (i, j)))
            .map(|(i, j)| (a[i][0] - a[j][0]).hypot(a[i][1] - a[j][1]))
            .fold(f64::INFINITY, f64::min);
        assert!(closest > 3.0, "{closest}");
        assert_ne!(a, scatter(100.0, 50.0, 60, 8.0, true).unwrap());
        assert!(scatter(0.0, 1.0, 3, 1.0, false).is_err());
    }

    #[test]
    fn relaxed_points_are_easygcodes() {
        // EasyGCode's bestCandidate(12, -40, 40, 0, 30, 10) then relaxSpacing, in Node.js.
        let want = [
            [0.13948179825274548, 27.554920680677796],
            [-36.92079832777381, 2.2294792206957936],
            [26.47009474859671, 2.9104569734574373],
            [40.0, 29.56522307857232],
            [-36.07243578388749, 26.79149476326801],
            [-8.328823069157357, 6.405380892351569],
            [18.46133572434161, 26.29784142631707],
            [8.468421173613025, 14.857003026053016],
            [-22.363548657105937, 12.23346665911473],
            [-20.879070074336397, 27.357501483552912],
            [30.822550152369747, 17.46235146411182],
            [11.560253987854495, 0.0],
        ];
        let got = scatter(80.0, 30.0, 12, 10.0, true).unwrap();
        for (g, w) in got.iter().zip(want) {
            assert!(
                (g[0] - w[0]).abs() < 1e-9 && (g[1] - w[1]).abs() < 1e-9,
                "{g:?} {w:?}"
            );
        }
    }
}
