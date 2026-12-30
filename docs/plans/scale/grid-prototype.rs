//! Throwaway test program: how fast could network t10 run on a time grid, with many cells and connections computed at once?
//!
//! See faster-runs.md. It has t10's cells, connections, learning rules and outside input, and one lesson that sets off the
//! seizure, but its own wiring and random numbers. Nothing of the engine is used, and nothing else can be run with it.
//!
//! ```text
//! rustc -O --edition 2024 -o grid-prototype grid-prototype.rs
//! ./grid-prototype THREADS MILLISECONDS LESSON_AT_MS      # e.g. 8 1000 20; without a lesson: 8 4000 99999
//! ```
use std::sync::RwLock;
use std::sync::atomic::{AtomicUsize, Ordering::*};
use std::time::Instant;
const H: f32 = 0.1; // ms
const NE: usize = 4000;
const N: usize = 5000;
const L: usize = 16;
const W: usize = 8; // steps per window (0.8 ms)
const THR: [f32; 8] = [-54.29, -52.48, -51.37, -50.44, -49.56, -48.63, -47.52, -45.71];
const TARGET: [f32; 8] = [12.41, 6.496, 4.362, 3.131, 2.286, 1.641, 1.102, 0.5769];
struct Rng(u64);
impl Rng {
    fn u(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64
    }
    fn n(&mut self) -> f64 {
        (-2.0 * (1.0 - self.u()).ln()).sqrt() * (std::f64::consts::TAU * self.u()).cos()
    }
}
#[inline(always)]
fn exp(x: f32) -> f32 {
    // e^x, x <= ~10, to about 2e-7
    let x = if x < -80.0 { -80.0 } else { x };
    let k = x * std::f32::consts::LOG2_E + 12582912.0;
    let n = k - 12582912.0;
    let r = x - n * 0.693_145_75 - n * 1.428_606_8e-6;
    let p =
        1.0 + r * (1.0 + r * (0.5 + r * (0.166_666_57 + r * (0.041_665_79 + r * (0.008_363_74 + r * 0.001_381_4)))));
    f32::from_bits(((k.to_bits() << 23).wrapping_add(127 << 23)) & 0x7f80_0000) * p
}
const KE: [f32; 4] = [1.0, 0.0, 0.0, 0.0];
const KI: [f32; 4] = [0.0, 0.0, 1.0, 0.0];
struct Lanes([u32; L]);
impl Lanes {
    #[inline(always)]
    fn next(&mut self) -> [f32; L] {
        let mut o = [0.0; L];
        for i in 0..L {
            let mut x = self.0[i];
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            self.0[i] = x;
            o[i] = (x >> 9) as i32 as f32 * (1.0 / 8388608.0);
        }
        o
    }
}
// connections, by receiver
#[derive(Clone, Copy, Default)]
#[repr(C)]
struct C1 {
    w: f32,
    last: u32,
    fac: f32,
    dep: f32,
    tr: f32,
    to: u16,
    kind: u16,
}
#[derive(Default)]
struct Conns {
    x: Vec<C1>,
}
struct Shard {
    lo: usize,
    hi: usize,
    c: Conns,
    first: Vec<u32>,
    out_first: Vec<u32>,
    out: Vec<(u32, u8)>,
    rng: u64,
}
type F = [f32; L];
#[inline(always)]
fn sel(c: bool, a: f32, b: f32) -> f32 {
    if c { a } else { b }
}
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn cells(
    rnd: &F,
    u: &mut F,
    nmda: &mut F,
    gaba: &mut F,
    ad: &mut F,
    refr: &mut F,
    je: &mut F,
    jn: &mut F,
    ji: &mut F,
    kk: &F,
    thr: &F,
    dm: &F,
    pq: [&F; 4],
    hit: &mut [u32; L],
    (dn, dg, da): (f32, f32, f32),
) {
    let mut g = [0f32; L];
    for l in 0..L {
        g[l] = 1.0 / (1.0 + exp(-0.062 * u[l]) * (1.0 / 3.57));
    }
    let mut own = [0f32; L];
    for p in pq {
        for l in 0..L {
            own[l] += sel(rnd[l] >= p[l], 1.0, 0.0);
        }
    }
    let mut v = [0f32; L];
    let mut before = [0f32; L];
    for l in 0..L {
        before[l] = -70.0 + (u[l] + 70.0) * dm[l] + H * (g[l] * nmda[l] + gaba[l] + ad[l]);
        let x = je[l] * (1.0 / 70.0);
        let x = sel(x < 1.0, x, 1.0);
        v[l] = before[l] - before[l] * x + 0.34 * own[l] + kk[l];
    }
    for l in 0..L {
        nmda[l] = nmda[l] * dn - before[l] * jn[l] * (11.3985 / 70.0 / 80.9628);
        gaba[l] = gaba[l] * dg + (-80.0 - before[l]) * ji[l] * (1.0 / 6.0);
        ad[l] *= da;
    }
    for l in 0..L {
        let free = refr[l] <= 0.0;
        let w = sel(free, v[l], -60.0);
        hit[l] = (free & (w >= thr[l])) as u32;
        u[l] = w;
        refr[l] -= 1.0;
    }
}
struct Batch {
    w: F,
    dt: F,
    f: F,
    d: F,
    tr: F,
    a1: F,
    sc: F,
    nr: F,
    al: F,
    ee: F,
    ie: F,
    v: F,
}
#[inline(never)]
fn conns(b: &mut Batch, rnd: &F) {
    let Batch {
        w,
        dt,
        f,
        d,
        tr,
        a1,
        sc,
        nr,
        al,
        ee,
        ie,
        v,
    } = b;
    for l in 0..L {
        f[l] *= exp(-dt[l] / 100.0);
    }
    for l in 0..L {
        let x = exp(-dt[l] * (1.0 / 200.0));
        d[l] *= x;
    }
    for l in 0..L {
        tr[l] *= exp(-dt[l] * (ee[l] * (1.0 / 14.8507) + ie[l] * (1.0 / 20.0)));
    }
    let mut rel = [0f32; L];
    for l in 0..L {
        let room = 10.0 - d[l];
        let room = sel(room > 0.0, room, 0.0);
        rel[l] = sel(rnd[l] < 1.0 - exp(-(0.0627734 + f[l]) * room), 1.0, 0.0);
    }
    for l in 0..L {
        let x = w[l] * (1.0 + ee[l] * dt[l] * (1.0 / 127274.0));
        f[l] += 0.007;
        d[l] += rel[l];
        tr[l] += rel[l];
        v[l] = rel[l] * x;
        let dw = rel[l] * (ie[l] * 0.0331 * (nr[l] - al[l]) - ee[l] * 0.0172128 * sc[l] * sc[l] * a1[l]);
        let hi = ee[l] * 3.9355 + (1.0 - ee[l]) * 30.0;
        let x = x + dw;
        let x = sel(x > 0.0, x, 0.0);
        w[l] = sel(x < hi, x, hi);
    }
}
fn main() {
    let arg = |i: usize, or: f32| std::env::args().nth(i).map_or(or, |x| x.parse().expect("a number"));
    let (shards, until, kick) = (arg(1, 4.0) as usize, arg(2, 1000.0), arg(3, 20.0));
    let mut r = Rng(7);
    let pos: Vec<[f64; 3]> = (0..N)
        .map(|_| [r.u() * 2000.0, r.u() * 2000.0, r.u() * 100.0])
        .collect();
    // incoming: (sender, kind, delay in steps). kinds: 0 ee, 1 ei, 2 ie, 3 ii
    let dist = |i: usize, j: usize| (0..3).map(|k| (pos[i][k] - pos[j][k]).powi(2)).sum::<f64>().sqrt();
    let mut inc: Vec<Vec<(usize, u8, u8, f32)>> = vec![];
    for j in 0..N {
        let mut v = vec![];
        for (from, near, far) in if j < NE {
            [(0..NE, 16, 70), (NE..N, 19, 24)]
        } else {
            [(0..NE, 1, 296), (NE..N, 19, 24)]
        } {
            let kind = match (from.start == 0, j < NE) {
                (true, true) => 0u8,
                (true, false) => 1,
                (false, true) => 2,
                _ => 3,
            };
            for (count, within) in [(near, 250.0), (far, 500.0)] {
                let mut c: Vec<usize> = from.clone().filter(|&i| i != j && dist(i, j) < within).collect();
                for _ in 0..count {
                    if c.is_empty() {
                        break;
                    }
                    let k = (r.u() * c.len() as f64) as usize;
                    let i = c.swap_remove(k);
                    let w = match kind {
                        0 => (1.0083 + 0.50415 * r.n()).clamp(0.0, 3.9355),
                        1 => (0.5656 + 0.2828 * r.n()).clamp(0.0, 2.828),
                        2 => 2.3924,
                        _ => 2.765,
                    };
                    v.push((i, kind, ((0.8 + dist(i, j) / 300.0) / H as f64).round() as u8, w as f32));
                }
            }
        }
        v.sort_by_key(|x| (x.1, x.0));
        inc.push(v);
    }
    // cells are dealt out to shards like cards; a shard's cells: excitatory ones first
    let mut sh = vec![];
    for s in 0..shards {
        let mut own: Vec<usize> = (0..NE).filter(|i| i % shards == s).collect();
        let ne = own.len();
        own.extend((NE..N).filter(|i| i % shards == s));
        let mut c = Conns::default();
        let mut first = vec![0u32];
        let mut outs: Vec<Vec<(u32, u8)>> = vec![vec![]; N];
        for (k, &j) in own.iter().enumerate() {
            for &(i, kind, d, w) in &inc[j] {
                outs[i].push((c.x.len() as u32, d));
                c.x.push(C1 {
                    w,
                    to: k as u16,
                    kind: kind as u16,
                    ..C1::default()
                });
            }
            first.push(c.x.len() as u32);
        }
        let mut of = vec![0u32];
        let mut out = vec![];
        for o in &outs {
            out.extend_from_slice(o);
            of.push(out.len() as u32);
        }
        sh.push((
            own,
            ne,
            Shard {
                lo: 0,
                hi: 0,
                c,
                first,
                out_first: of,
                out,
                rng: s as u64 + 99,
            },
        ));
    }
    let steps = (until / H) as usize;
    let kick_at = (kick / H) as usize;
    let bar = AtomicUsize::new(0);
    let turn = AtomicUsize::new(0);
    let wait = || {
        let t = turn.load(Acquire);
        if bar.fetch_add(1, AcqRel) + 1 == shards {
            bar.store(0, Relaxed);
            turn.fetch_add(1, AcqRel);
        } else {
            let mut n = 0;
            while turn.load(Acquire) == t {
                n += 1;
                if n < 2000 {
                    std::hint::spin_loop()
                } else {
                    std::thread::yield_now()
                }
            }
        }
    };
    let sent: Vec<[RwLock<Vec<(u16, u8)>>; 2]> = (0..shards)
        .map(|_| [RwLock::new(vec![]), RwLock::new(vec![])])
        .collect();
    let (pos, sent, wait) = (&pos, &sent, &wait);
    std::thread::scope(|sc| {
        for (s, (own, ne, sh)) in sh.into_iter().enumerate() {
            sc.spawn(move || {
        let (n, mut c) = (own.len(), sh.c); let _ = (sh.lo, sh.hi); let mut rg = Rng(sh.rng); let mut ln = Lanes(std::array::from_fn(|_| (rg.u() * 4e9) as u32 | 1));
        let nn = n.next_multiple_of(L);
        let (mut u, mut nmda, mut gaba, mut ad, mut refr) = (vec![-70f32; nn], vec![0f32; nn], vec![0f32; nn], vec![0f32; nn], vec![0f32; nn]);
        let (mut je, mut jn, mut ji) = (vec![0f32; nn], vec![0f32; nn], vec![0f32; nn]);
        let (mut o1, mut o2, mut rate, mut near) = (vec![0f32; nn], vec![0f32; nn], vec![0f32; nn], vec![0f32; nn]); // traces of the cell's own spikes
        let exc = |k: usize| k < ne;
        let pop = |k: usize| own.get(k).map_or(0, |&i| if i < NE { i / 500 } else { 0 });
        let thr: Vec<f32> = (0..nn).map(|k| if k >= n { 1e9 } else if exc(k) { THR[pop(k)] } else { -50.0 }).collect();
        let itarget: Vec<f32> = (0..nn).map(|k| 1.0 / TARGET[pop(k)]).collect();
        let alpha: Vec<f32> = (0..nn).map(|k| { let x = TARGET[pop(k)] * 0.02; 2.0 * x / (1.0 + x) }).collect();
        let dm: Vec<f32> = (0..nn).map(|k| (-H / if exc(k) { 20.0 } else { 10.0f32 }).exp()).collect();
        let p: Vec<[f32; 4]> = (0..nn).map(|k| { let m = if exc(k) { 0.227376f64 } else { 0.438062 }; let (mut t, mut q) = (0.0, (-m).exp()); std::array::from_fn(|i| { t += q; q *= m / (i + 1) as f64; t as f32 }) }).collect();
        let pp: [Vec<f32>; 4] = std::array::from_fn(|i| p.iter().map(|x| x[i]).collect());
        let mut cal: Vec<Vec<u32>> = vec![vec![]; 64];
        let (dn, dg, da) = ((-H / 80.9628f32).exp(), (-H / 6f32).exp(), (-H / 376.521f32).exp());
        let (d1, d2, dr, dx) = ((-H / 26.7854f32).exp(), (-H / 114f32).exp(), (-H / 1641.9f32).exp(), (-H / 20f32).exp());
        let t0 = Instant::now(); let (mut mark, mut spikes, mut signals, mut tm) = (t0, 0usize, 0usize, 0usize); let mut fired = vec![]; let mut kick_mv = vec![0f32; nn]; let mut until_k = vec![0usize; nn]; let mut cnt = vec![0u32; nn]; let mut tk = [0u64; 4];
        for t in 0..steps {
            if t % W == 0 { wait(); let w = t / W; // spikes of the window before
                if w > 0 { for x in sent { for &(i, st) in x[(w - 1) % 2].read().unwrap().iter() { let at = (w - 1) * W + st as usize; for &(k, d) in &sh.out[sh.out_first[i as usize] as usize..sh.out_first[i as usize + 1] as usize] { cal[(at + d as usize).max(t) % 64].push(k); } } } }
                wait(); sent[s][w % 2].write().unwrap().clear(); }
            let q0 = Instant::now();
            // the signals of this step
            let due = std::mem::take(&mut cal[t % 64]); signals += due.len(); let now = t as u32;
            for (nc, ch) in due.chunks(L).enumerate() { let m = ch.len(); #[cfg(target_arch = "x86_64")] for &k in due.iter().skip((nc + 2) * L).take(L) { unsafe { std::arch::x86_64::_mm_prefetch::<0>(c.x.as_ptr().add(k as usize).cast()) } } let rnd = ln.next();
                let z = [0f32; L]; let mut q = Batch { w: z, dt: z, f: z, d: z, tr: z, a1: z, sc: z, nr: z, al: z, ee: z, ie: z, v: z };
                for (l, &k) in ch.iter().enumerate() { let x = &c.x[k as usize]; let j = x.to as usize; q.w[l] = x.w; q.dt[l] = (now - x.last) as i32 as f32 * H; q.f[l] = x.fac; q.d[l] = x.dep; q.tr[l] = x.tr; q.a1[l] = o1[j]; q.sc[l] = rate[j] * (1.0 / 15.3366); q.nr[l] = near[j]; q.al[l] = alpha[j]; q.ee[l] = KE[x.kind as usize]; q.ie[l] = KI[x.kind as usize]; }
                conns(&mut q, &rnd); let Batch { w, f, d, tr, v, .. } = q;
                for (l, &k) in ch.iter().enumerate().take(m) { let x = &mut c.x[k as usize]; let j = x.to as usize; (x.w, x.last, x.fac, x.dep, x.tr) = (w[l], now, f[l], d[l], tr[l]);
                    match x.kind { 0 => { je[j] += v[l]; jn[j] += v[l] } 1 => je[j] += v[l], _ => ji[j] += (v[l] * 0.1).min(1.0) } }
            }
            let mut due = due; due.clear(); cal[t % 64] = due;
            if t >= kick_at && t < kick_at + 2000 { if (t - kick_at) % 260 == 0 && (t - kick_at) / 260 < 5 { let g = (t - kick_at) / 260; let x = 200.0 + 400.0 * g as f64; for (k, &i) in own.iter().enumerate() { if i < NE && (pos[i][0] - x).hypot(pos[i][1] - 1000.0) < 200.0 && rg.u() < 0.8 { until_k[k] = t + 441; } } }
                for k in 0..n { kick_mv[k] = if t < until_k[k] { 2.0 * ((rg.u() < 0.33) as u8 as f32 + (rg.u() < 0.07) as u8 as f32) } else { 0.0 }; } }
            let q1 = Instant::now();
            // all cells
            fired.clear();
            for b in (0..nn).step_by(L) { let rnd = ln.next(); let mut hit = [0u32; L];
                macro_rules! get { ($($x:ident),*) => { $(let mut $x: [f32; L] = $x[b..b + L].try_into().unwrap();)* } }
                let out = { get!(u, nmda, gaba, ad, refr, je, jn, ji, o1, o2, rate, near);
                let kk: &[f32; L] = kick_mv[b..b + L].try_into().unwrap(); let thr: &[f32; L] = thr[b..b + L].try_into().unwrap(); let dm: &[f32; L] = dm[b..b + L].try_into().unwrap();
                let pq: [&[f32; L]; 4] = std::array::from_fn(|i| pp[i][b..b + L].try_into().unwrap());
                cells(&rnd, &mut u, &mut nmda, &mut gaba, &mut ad, &mut refr, &mut je, &mut jn, &mut ji, kk, thr, dm, pq, &mut hit, (dn, dg, da));
                for l in 0..L { o1[l] *= d1; o2[l] *= d2; rate[l] *= dr; near[l] *= dx; }
                (u, nmda, gaba, ad, refr, o1, o2, rate, near) };
                u[b..b + L].copy_from_slice(&out.0); nmda[b..b + L].copy_from_slice(&out.1); gaba[b..b + L].copy_from_slice(&out.2); ad[b..b + L].copy_from_slice(&out.3); refr[b..b + L].copy_from_slice(&out.4);
                o1[b..b + L].copy_from_slice(&out.5); o2[b..b + L].copy_from_slice(&out.6); rate[b..b + L].copy_from_slice(&out.7); near[b..b + L].copy_from_slice(&out.8);
                je[b..b + L].fill(0.0); jn[b..b + L].fill(0.0); ji[b..b + L].fill(0.0);
                if hit != [0; L] { for l in 0..L { if hit[l] != 0 { fired.push(b + l) } } }
            }
            let q2 = Instant::now();
            // the cells that fired: their incoming connections
            for &k in &fired { cnt[k] += 1; let e = exc(k);
                if e { let (a, b) = (sh.first[k] as usize, sh.first[k + 1] as usize); let m = a + c.x[a..b].iter().take_while(|x| x.kind == 0).count();
                    let scale = exp(-1e3 * itarget[k] / 127274.0); let amp = 0.0205021 * o2[k];
                    for x in &mut c.x[a..m] { let dt = (now - x.last) as i32 as f32 * H; let y = x.tr * exp(-dt / 14.8507); x.fac *= exp(-dt / 100.0); x.dep *= exp(-dt / 200.0); x.tr = y; x.last = now;
                        let y = (x.w * (1.0 + dt * (1.0 / 127274.0)) + y * amp) * scale; let y = sel(y > 0.0, y, 0.0); x.w = sel(y < 3.9355, y, 3.9355); }
                    for x in &mut c.x[m..b] { let dt = (now - x.last) as i32 as f32 * H; let y = x.w + 0.0331 * x.tr * exp(-dt / 20.0); x.w = sel(y < 30.0, y, 30.0); x.tr = 0.0; }
                    ad[k] -= 13.1056 / 376.521; }
                u[k] = -60.0; refr[k] = if e { 20.0 } else { 10.0 }; o1[k] += 1.0; o2[k] += 1.0; rate[k] += 1e3 / 1641.9; near[k] = 1.0;
            }
            if !fired.is_empty() { spikes += fired.len(); let mut x = sent[s][t / W % 2].write().unwrap(); for &k in &fired { x.push((own[k] as u16, (t % W) as u8)); } }
            let q3 = Instant::now(); tk[0] += (q1 - q0).as_nanos() as u64; tk[1] += (q2 - q1).as_nanos() as u64; tk[2] += (q3 - q2).as_nanos() as u64;
            if s == 0 && (t + 1) % (steps / 10) == 0 { let now = Instant::now(); let dt = (now - mark).as_secs_f64(); let st = t + 1 - tm;
                println!("  to {:6.0} ms  {:7.3}x  {:6.1} Hz  {:8.1} M signals/s  signals {:4.1}%  cells {:4.1}%  own spikes {:4.1}%  {:.4} us/signal", (t + 1) as f32 * H, st as f64 * H as f64 / 1e3 / dt, spikes as f64 / n as f64 / (st as f64 * H as f64 / 1e3), signals as f64 * shards as f64 / (st as f64 * H as f64 / 1e3) / 1e6, 100.0 * tk[0] as f64 / 1e9 / dt, 100.0 * tk[1] as f64 / 1e9 / dt, 100.0 * tk[2] as f64 / 1e9 / dt, tk[0] as f64 / 1e3 / signals.max(1) as f64);
                (mark, spikes, signals, tm, tk) = (now, 0, 0, t + 1, [0; 4]); }
        }
        if s == 0 && std::env::var("P").is_ok() { let m = |kk: u8| { let x: Vec<f32> = c.x.iter().filter(|x| x.kind == kk as u16).map(|x| x.w).collect(); x.iter().sum::<f32>() / x.len() as f32 }; println!("mean weights ee {:.3} ei {:.3} ie {:.3} ii {:.3}; per population {:?}", m(0), m(1), m(2), m(3), (0..9).map(|g| { let v: Vec<f32> = (0..n).filter(|&k| if g < 8 { exc(k) && pop(k) == g } else { !exc(k) }).map(|k| cnt[k] as f32 * 1e3 / until).collect(); (v.iter().sum::<f32>() / v.len() as f32 * 10.0).round() / 10.0 }).collect::<Vec<_>>()); }
        if s == 0 { println!("{} shards, {} ms in {:.2} s", shards, until, t0.elapsed().as_secs_f64()); }
    });
        }
    });
}
