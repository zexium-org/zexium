//! 固定長の配列から、実行時の番号で要素を取り出す。範囲外は最後の要素。

#[must_use]
pub fn of2<T>(items: [T; 2], index: usize) -> T {
    let [first, last] = items;
    if index == 0 { first } else { last }
}

#[must_use]
pub fn of3<T>(items: [T; 3], index: usize) -> T {
    let [first, second, last] = items;
    match index {
        0 => first,
        1 => second,
        _ => last,
    }
}

#[must_use]
pub fn of4<T>(items: [T; 4], index: usize) -> T {
    let [first, second, third, last] = items;
    match index {
        0 => first,
        1 => second,
        2 => third,
        _ => last,
    }
}
