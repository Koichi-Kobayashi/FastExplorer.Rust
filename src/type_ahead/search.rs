//! 通常版と GPUI 版で、表示順・折り返し・連打時の候補数を同じ方法で扱う。
use fast_explorer::entries::Entry;

pub(crate) fn find_match(
    entries: &[Entry],
    order: &[usize],
    prefix: &[u16],
    start: usize,
    skip: usize,
    cancelled: impl Fn() -> bool,
) -> Option<usize> {
    find_position(order.len(), start, skip, cancelled, |pos| {
        entries[order[pos]].starts_with_name(prefix)
    })
}

pub(crate) fn find_position(
    count: usize,
    start: usize,
    mut skip: usize,
    cancelled: impl Fn() -> bool,
    mut matches_at: impl FnMut(usize) -> bool,
) -> Option<usize> {
    // 通常は最初の一致で終了。連打が先行した場合だけ、指定回数分の候補を進める。
    let start = start.min(count);
    let positions = (start..count).chain(0..start);
    let mut matches = 0;
    for pos in positions.clone() {
        if cancelled() {
            return None;
        }
        if matches_at(pos) {
            if skip == 0 {
                return Some(pos);
            }
            matches += 1;
            skip -= 1;
        }
    }
    if matches == 0 {
        return None;
    }
    // 連打が候補数を超えても、再走査は1周以内に収める。
    positions
        .take_while(|_| !cancelled())
        .filter(|&pos| matches_at(pos))
        .nth(skip % matches)
}
