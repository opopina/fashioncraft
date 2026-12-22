//! Cross-platform clock and parallel execution helpers.
//!
//! Native targets use `std::time` and `rayon`. `wasm32` targets have no OS threads and
//! `std::time::Instant::now` / `std::time::SystemTime::now` panic at runtime on
//! `wasm32-unknown-unknown`, so `wasm32` falls back to sequential iteration and a
//! non-panicking clock (backed by optional host callbacks when driven from JavaScript).

use std::ops::Range;
use std::time::Duration;

#[cfg(target_arch = "wasm32")]
use std::sync::OnceLock;

#[cfg(target_arch = "wasm32")]
static MONOTONIC_MS: OnceLock<fn() -> f64> = OnceLock::new();

#[cfg(target_arch = "wasm32")]
static WALL_CLOCK_MS: OnceLock<fn() -> f64> = OnceLock::new();

/// Registers a monotonic millisecond clock source (for example `performance.now`) on `wasm32`.
///
/// Calling this more than once keeps the first registered callback.
#[cfg(target_arch = "wasm32")]
pub fn set_monotonic_ms(clock: fn() -> f64) {
    let _ = MONOTONIC_MS.set(clock);
}

/// Registers a Unix-epoch millisecond wall clock source (for example `Date.now`) on `wasm32`.
///
/// Calling this more than once keeps the first registered callback.
#[cfg(target_arch = "wasm32")]
pub fn set_wall_clock_ms(clock: fn() -> f64) {
    let _ = WALL_CLOCK_MS.set(clock);
}

/// Monotonic timestamp that never panics on `wasm32-unknown-unknown`.
#[derive(Clone, Copy, Debug)]
pub struct Instant {
    #[cfg(not(target_arch = "wasm32"))]
    inner: std::time::Instant,
    #[cfg(target_arch = "wasm32")]
    ms: f64,
}

impl Instant {
    #[inline]
    pub fn now() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            Self {
                inner: std::time::Instant::now(),
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let ms = MONOTONIC_MS
                .get()
                .or_else(|| WALL_CLOCK_MS.get())
                .map_or(0.0, |f| f());
            Self {
                ms: if ms.is_finite() { ms } else { 0.0 },
            }
        }
    }

    #[inline]
    pub fn elapsed(&self) -> Duration {
        Self::now().saturating_duration_since(*self)
    }

    #[inline]
    pub fn saturating_duration_since(&self, earlier: Self) -> Duration {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.inner.saturating_duration_since(earlier.inner)
        }
        #[cfg(target_arch = "wasm32")]
        {
            duration_from_millis(self.ms - earlier.ms)
        }
    }
}

#[cfg(any(target_arch = "wasm32", test))]
fn duration_from_millis(delta_ms: f64) -> Duration {
    if delta_ms > 0.0 {
        Duration::try_from_secs_f64(delta_ms * 1e-3).unwrap_or(Duration::MAX)
    } else {
        Duration::ZERO
    }
}

/// Current Unix timestamp in whole seconds (0 if unavailable on `wasm32`).
#[inline]
pub fn unix_timestamp_secs() -> i64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let ms = WALL_CLOCK_MS.get().map_or(0.0, |f| f());
        if ms.is_finite() {
            (ms / 1000.0).floor() as i64
        } else {
            0
        }
    }
}

/// Current Unix timestamp in nanoseconds (0 if unavailable on `wasm32`).
#[inline]
pub fn unix_timestamp_nanos() -> u128 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let ms = WALL_CLOCK_MS.get().map_or(0.0, |f| f());
        if ms.is_finite() && ms > 0.0 {
            (ms * 1_000_000.0) as u128
        } else {
            0
        }
    }
}

/// Number of worker threads available to parallel CPU kernels (`1` on `wasm32`).
#[inline]
pub fn current_num_threads() -> usize {
    #[cfg(not(target_arch = "wasm32"))]
    {
        rayon::current_num_threads()
    }
    #[cfg(target_arch = "wasm32")]
    {
        1
    }
}

/// Runs two closures in parallel on native targets and sequentially on `wasm32`.
#[inline]
pub fn join<A, B, RA, RB>(oper_a: A, oper_b: B) -> (RA, RB)
where
    A: FnOnce() -> RA + Send,
    B: FnOnce() -> RB + Send,
    RA: Send,
    RB: Send,
{
    #[cfg(not(target_arch = "wasm32"))]
    {
        rayon::join(oper_a, oper_b)
    }
    #[cfg(target_arch = "wasm32")]
    {
        (oper_a(), oper_b())
    }
}

/// Maps a slice in parallel on native targets and sequentially on `wasm32`.
#[inline]
pub fn par_map_slice<T, R, F>(slice: &[T], f: F) -> Vec<R>
where
    T: Sync,
    R: Send,
    F: Fn(&T) -> R + Sync + Send,
{
    #[cfg(not(target_arch = "wasm32"))]
    {
        use rayon::prelude::*;
        slice.par_iter().map(f).collect()
    }
    #[cfg(target_arch = "wasm32")]
    {
        slice.iter().map(f).collect()
    }
}

/// Fallibly maps a slice in parallel on native targets and sequentially on `wasm32`.
#[inline]
pub fn par_try_map_slice<T, R, E, F>(slice: &[T], f: F) -> Result<Vec<R>, E>
where
    T: Sync,
    R: Send,
    E: Send,
    F: Fn(&T) -> Result<R, E> + Sync + Send,
{
    #[cfg(not(target_arch = "wasm32"))]
    {
        use rayon::prelude::*;
        slice.par_iter().map(f).collect()
    }
    #[cfg(target_arch = "wasm32")]
    {
        slice.iter().map(f).collect()
    }
}

/// Maps an enumerated slice in parallel on native targets and sequentially on `wasm32`.
#[inline]
pub fn par_enumerate_map_slice<T, R, F>(slice: &[T], f: F) -> Vec<R>
where
    T: Sync,
    R: Send,
    F: Fn((usize, &T)) -> R + Sync + Send,
{
    #[cfg(not(target_arch = "wasm32"))]
    {
        use rayon::prelude::*;
        slice.par_iter().enumerate().map(f).collect()
    }
    #[cfg(target_arch = "wasm32")]
    {
        slice.iter().enumerate().map(f).collect()
    }
}

/// Filter-maps an enumerated slice in parallel on native targets and sequentially on `wasm32`.
#[inline]
pub fn par_enumerate_filter_map_slice<T, R, F>(slice: &[T], f: F) -> Vec<R>
where
    T: Sync,
    R: Send,
    F: Fn((usize, &T)) -> Option<R> + Sync + Send,
{
    #[cfg(not(target_arch = "wasm32"))]
    {
        use rayon::prelude::*;
        slice.par_iter().enumerate().filter_map(f).collect()
    }
    #[cfg(target_arch = "wasm32")]
    {
        slice.iter().enumerate().filter_map(f).collect()
    }
}

/// Maps an integer range in parallel on native targets and sequentially on `wasm32`.
#[inline]
pub fn par_map_range<R, F>(range: Range<usize>, f: F) -> Vec<R>
where
    R: Send,
    F: Fn(usize) -> R + Sync + Send,
{
    #[cfg(not(target_arch = "wasm32"))]
    {
        use rayon::prelude::*;
        range.into_par_iter().map(f).collect()
    }
    #[cfg(target_arch = "wasm32")]
    {
        range.map(f).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instant_elapsed_is_non_negative() {
        let start = Instant::now();
        let elapsed = start.elapsed();
        assert!(elapsed >= Duration::ZERO);
    }

    #[test]
    fn host_clock_delta_saturates_and_preserves_normal_values() {
        assert_eq!(
            duration_from_millis(1250.5),
            Duration::from_micros(1_250_500)
        );
        assert_eq!(duration_from_millis(f64::MAX), Duration::MAX);
        assert_eq!(duration_from_millis(f64::INFINITY), Duration::MAX);
        for invalid in [0.0, -1.0, f64::NEG_INFINITY, f64::NAN] {
            assert_eq!(duration_from_millis(invalid), Duration::ZERO);
        }
    }

    #[test]
    fn parallel_helpers_match_sequential_order() {
        let input: Vec<usize> = (0..64).collect();
        assert_eq!(
            par_map_slice(&input, |&x| x * 3 + 1),
            input.iter().map(|&x| x * 3 + 1).collect::<Vec<_>>()
        );
        assert_eq!(
            par_try_map_slice(&input, |&x| -> Result<usize, usize> { Ok(x * 3 + 1) }),
            Ok(input.iter().map(|&x| x * 3 + 1).collect::<Vec<_>>())
        );
        assert_eq!(
            par_try_map_slice(&input, |&x| if x == 7 { Err("hit") } else { Ok(x) }),
            Err("hit")
        );
        assert_eq!(
            par_enumerate_map_slice(&input, |(i, &x)| i + x),
            input
                .iter()
                .enumerate()
                .map(|(i, &x)| i + x)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            par_enumerate_filter_map_slice(&input, |(i, &x)| (i % 2 == 0).then_some(x * 2)),
            input
                .iter()
                .enumerate()
                .filter_map(|(i, &x)| (i % 2 == 0).then_some(x * 2))
                .collect::<Vec<_>>()
        );
        assert_eq!(
            par_map_range(0..32, |i| i * i),
            (0..32).map(|i| i * i).collect::<Vec<_>>()
        );
        assert_eq!(join(|| 11 + 3, || 7 * 6), (14, 42));
        assert!(current_num_threads() >= 1);
    }
}
