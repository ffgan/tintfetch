//! Tiny xorshift used where hyfetch calls `math/rand`.

use std::sync::Mutex;

pub(crate) fn rand_index(n: usize) -> usize {
    if n <= 1 {
        0
    } else {
        (next_u64() as usize) % n
    }
}

pub(crate) fn shuffle<T>(items: &mut [T]) {
    if items.len() <= 1 {
        return;
    }
    for i in (1..items.len()).rev() {
        let j = rand_index(i + 1);
        items.swap(i, j);
    }
}

fn next_u64() -> u64 {
    static STATE: Mutex<u64> = Mutex::new(0);
    let mut state = STATE.lock().unwrap_or_else(|err| err.into_inner());
    if *state == 0 {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0xA076_1D64_78BD_642F);
        *state = seed | 1;
    }
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}
