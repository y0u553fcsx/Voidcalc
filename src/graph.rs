//! Function plotting.

use crate::art::{rect, Art, Rect, Rgb};
use crate::eval::Env;
use crate::expr::{parse, Ex, Row};
use crate::num::{Angle, Num};

pub const FUNCTIONS: usize = 3;

pub struct Graph {
    pub rows: [Row; FUNCTIONS],
    pub active: usize,
    /// Centre of the view and units per logical pixel.
    pub cx: f64,
    pub cy: f64,
    pub scale: f64,
    /// Pointer position over the plot.
    pub trace: Option<(f32, f32)>,
    samples: [(Row, Option<View>, Vec<f64>); FUNCTIONS],
}

#[derive(Clone, PartialEq)]
struct View(f64, f64, usize, Vec<f64>);

const HOME: f64 = 20.0 / 360.0;

pub fn colour(i: usize, dark: bool) -> Rgb {
    if dark {
        [[76, 194, 255], [255, 128, 128], [120, 220, 140]][i]
    } else {
        [[0, 103, 192], [200, 40, 50], [16, 124, 65]][i]
    }
}

impl Default for Graph {
    fn default() -> Self {
        Graph {
            rows: Default::default(),
            active: 0,
            cx: 0.0,
            cy: 0.0,
            scale: HOME,
            trace: None,
            samples: Default::default(),
        }
    }
}

impl Graph {
    pub fn home(&mut self) {
        (self.cx, self.cy, self.scale) = (0.0, 0.0, HOME);
    }
    /// Zoom by `k`, keeping the point `(dx, dy)` pixels from the centre in place.
    pub fn zoom(&mut self, k: f64, dx: f64, dy: f64) {
        let s = (self.scale * k).clamp(1e-9, 1e9);
        self.cx += dx * (self.scale - s);
        self.cy -= dy * (self.scale - s);
        self.scale = s;
    }
    pub fn pan(&mut self, dx: f64, dy: f64) {
        self.cx -= dx * self.scale;
        self.cy += dy * self.scale;
    }

    /// Evaluate function `i` at every half pixel, reusing the last result when nothing moved.
    fn sample(&mut self, i: usize, w: f32, env: &Env) {
        let n = (w * 2.0) as usize + 1;
        let vars: Vec<f64> = env.vars.iter().map(|v| v.re.v).collect();
        let view = View(self.cx, self.scale, n, vars);
        if self.samples[i].0 == self.rows[i] && self.samples[i].1.as_ref() == Some(&view) {
            return;
        }
        let mut ys = vec![];
        if let Some(ex) = function(&self.rows[i]) {
            let mut e = Env::new();
            e.vars = env.vars.clone();
            e.angle = Angle::Rad;
            let start = std::time::Instant::now();
            for j in 0..n {
                let x = self.cx + (j as f64 / 2.0 - w as f64 / 2.0) * self.scale;
                ys.push(e.at(&ex, 'X', Num::f(x)).map_or(f64::NAN, |v| v.v));
                // Integrals inside a function are slow: stop rather than freeze the window.
                if start.elapsed().as_millis() > 400 {
                    break;
                }
            }
        }
        self.samples[i] = (self.rows[i].clone(), Some(view), ys);
    }

    pub fn draw(&mut self, a: &mut Art, r: Rect, env: &Env) {
        let th = a.th;
        a.fill(r, 8.0, th.back, 1.0);
        a.frame(r.inset(0.5), 8.0, th.line, 1.0, 1.0);
        for i in 0..FUNCTIONS {
            self.sample(i, r.w, env);
        }
        let (mx, my) = r.mid();
        let (cx, cy, k) = (self.cx, self.cy, self.scale);
        let sx = |x: f64| mx + ((x - cx) / k) as f32;
        let sy = |y: f64| (my as f64 - (y - cy) / k).clamp(-1e5, 1e5) as f32;
        a.clipped(r, |a| {
            let step = nice(k * 48.0);
            let (x0, y0) = (sx(0.0), sy(0.0));
            let lines = |c: f64, half: f32| {
                let lo = ((c - half as f64 * k) / step).ceil() as i64;
                let hi = ((c + half as f64 * k) / step).floor() as i64;
                (lo..=hi.min(lo + 100)).map(move |i| i as f64 * step)
            };
            let label = |v: f64| {
                let s = crate::convert::show((v / step).round() * step, false);
                s.replace('-', "−")
            };
            for x in lines(cx, r.w / 2.0) {
                a.fill(rect(sx(x) - 0.4, r.y, 0.8, r.h), 0.0, th.line, 0.7);
            }
            for y in lines(cy, r.h / 2.0) {
                a.fill(rect(r.x, sy(y) - 0.4, r.w, 0.8), 0.0, th.line, 0.7);
            }
            a.fill(rect(x0 - 0.6, r.y, 1.2, r.h), 0.0, th.dim, 0.9);
            a.fill(rect(r.x, y0 - 0.6, r.w, 1.2), 0.0, th.dim, 0.9);
            // Labels follow the axes but stay inside the plot.
            let ly = y0.clamp(r.y, r.y + r.h - 15.0) + 11.5;
            for x in lines(cx, r.w / 2.0).filter(|x| x.abs() > step / 2.0) {
                let s = label(x);
                let w = a.t.width(false, &s, 9.5);
                let left = sx(x) - w / 2.0;
                // No half labels at the edges.
                if left > r.x + 2.0 && left + w < r.x + r.w - 2.0 {
                    a.text(false, &s, 9.5, left, ly, th.dim);
                }
            }
            for y in lines(cy, r.h / 2.0).filter(|y| y.abs() > step / 2.0) {
                let s = label(y);
                if sy(y) < r.y + 6.0 || sy(y) > r.y + r.h - 6.0 {
                    continue;
                }
                let w = a.t.width(false, &s, 9.5);
                let x = (x0 - w - 5.0).clamp(r.x + 3.0, r.x + r.w - w - 3.0);
                a.text(false, &s, 9.5, x, sy(y) + 3.4, th.dim);
            }
            for (i, (_, _, ys)) in self.samples.iter().enumerate() {
                let c = colour(i, th.dark);
                let mut run: Vec<(f32, f32)> = vec![];
                for (j, y) in ys.iter().enumerate() {
                    let p = (r.x + j as f32 / 2.0, sy(*y));
                    // Going from above the plot to below it in one step is a pole, not a line.
                    let pole = run.last().is_some_and(|q| {
                        (q.1 < r.y && p.1 > r.y + r.h) || (p.1 < r.y && q.1 > r.y + r.h)
                    });
                    if !y.is_finite() || pole {
                        a.line(&run, c, 1.0, 2.0);
                        run.clear();
                    }
                    if y.is_finite() {
                        run.push(p);
                    }
                }
                a.line(&run, c, 1.0, 2.0);
            }
            if let Some((px, _)) = self.trace.filter(|t| r.has(t.0, t.1)) {
                let ys = &self.samples[self.active].2;
                if let Some(y) = ys.get(((px - r.x) * 2.0) as usize).filter(|y| y.is_finite()) {
                    let x = cx + (px - mx) as f64 * k;
                    let c = colour(self.active, th.dark);
                    a.dot(px, sy(*y), 4.0, c);
                    let round = |v: f64| {
                        let d = (2.0 - (k * 10.0).log10()).clamp(0.0, 9.0) as usize;
                        format!("{v:.d$}").replace('-', "−")
                    };
                    let s = format!("({}, {})", round(x), round(*y));
                    let w = a.t.width(true, &s, 11.5) + 14.0;
                    let b = rect(r.x + 8.0, r.y + 8.0, w, 21.0);
                    a.fill(b, 5.0, th.panel, 0.95);
                    a.center(true, &s, 11.5, b, c);
                }
            }
        });
    }
}

/// The function to plot: an expression, or the right side of `Y = ...`.
fn function(row: &Row) -> Option<Ex> {
    let s = parse(row, None).ok()?;
    match (s.ex, s.rhs) {
        (Ex::Var('Y'), Some(r)) => Some(r),
        (e, None) => Some(e),
        _ => None,
    }
}

/// 1, 2 or 5 times a power of ten, at least `v`.
fn nice(v: f64) -> f64 {
    let p = 10f64.powf(v.log10().floor());
    [1.0, 2.0, 5.0, 10.0].into_iter().map(|m| m * p).find(|s| *s >= v).unwrap_or(10.0 * p)
}
