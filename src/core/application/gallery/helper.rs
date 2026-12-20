use std::path::PathBuf;

pub(crate) fn slug(value: &str) -> String {
    let mut slug = String::with_capacity(value.len());

    for ch in value.chars().flat_map(char::to_lowercase) {
        if ch.is_alphanumeric() {
            slug.push(ch);
        } else if !slug.is_empty() && !slug.ends_with('_') {
            slug.push('_');
        }
    }

    let slug = slug.trim_end_matches('_');
    if slug.is_empty() {
        "unnamed".to_string()
    } else {
        slug.to_string()
    }
}

/// Sorted by shot number, because the directory listing order is whatever the
/// filesystem hands back.
pub(crate) fn ordered_shots(shots: impl Iterator<Item = (u32, PathBuf)>) -> Vec<PathBuf> {
    let mut shots: Vec<(u32, PathBuf)> = shots.collect();
    shots.sort_by(|(left_number, left_path), (right_number, right_path)| {
        left_number
            .cmp(right_number)
            .then_with(|| left_path.cmp(right_path))
    });

    shots.into_iter().map(|(_, path)| path).collect()
}

/// The number between a shot's name and the `_00001_` counter ComfyUI appends on
/// save, so `<name>_<n>_00001_.png` reads back as `<n>`.
pub(crate) fn trailing_number(stem: &std::ffi::OsStr, head: &str) -> Option<u32> {
    let rest = stem.to_str()?.strip_prefix(head)?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();

    digits.parse().ok()
}
