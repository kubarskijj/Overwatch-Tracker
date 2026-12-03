//! Which patch is live on a given day.

use super::Patch;

/// The patch live on `today` (`"YYYY-MM-DD"`): the latest one released on or before it.
/// Patches announced for a later date are ignored. ISO dates compare correctly as text.
pub fn current_patch<'a>(patches: &'a [Patch], today: &str) -> Option<&'a Patch> {
    patches
        .iter()
        .filter(|patch| patch.released_at.as_str() <= today)
        .max_by(|a, b| a.released_at.cmp(&b.released_at))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patch(version: &str, released_at: &str) -> Patch {
        Patch {
            version: version.into(),
            released_at: released_at.into(),
            notes: String::new(),
        }
    }

    fn current<'a>(patches: &'a [Patch], today: &str) -> Option<&'a str> {
        current_patch(patches, today).map(|patch| patch.version.as_str())
    }

    #[test]
    fn picks_the_latest_released_patch() {
        let patches = [
            patch("a", "2026-10-01"),
            patch("c", "2026-11-18"),
            patch("b", "2026-11-05"),
        ];
        assert_eq!(current(&patches, "2026-12-03"), Some("c"));
    }

    #[test]
    fn a_patch_is_live_on_its_release_day() {
        let patches = [patch("a", "2026-11-05"), patch("b", "2026-12-03")];
        assert_eq!(current(&patches, "2026-12-03"), Some("b"));
    }

    #[test]
    fn ignores_announced_future_patches() {
        let patches = [patch("a", "2026-11-05"), patch("b", "2026-12-10")];
        assert_eq!(current(&patches, "2026-12-03"), Some("a"));
    }

    #[test]
    fn none_before_the_first_patch() {
        assert_eq!(current(&[patch("a", "2026-12-10")], "2026-12-03"), None);
        assert_eq!(current(&[], "2026-12-03"), None);
    }
}
