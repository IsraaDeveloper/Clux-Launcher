//! Support classification for catalog entries.
//!
//! The support focus is 1.20 through 26.4.x, including snapshots in that range
//! (year-week snapshots from 23w onwards and the newer `26.x-snapshot-N`
//! naming). Older releases remain available as "legacy" (Java 8 is bundled).

use clux_core::version::ManifestVersion;

/// Classifies a version id as `"supported"` or `"legacy"`.
pub fn support_for_id(version_id: &str) -> &'static str {
    let head: String = version_id
        .chars()
        .take_while(|ch| ch.is_ascii_digit() || *ch == '.')
        .collect();
    let numbers: Vec<u32> = head
        .split('.')
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse::<u32>().ok())
        .collect();

    match numbers.as_slice() {
        [1, minor, ..] => {
            if *minor >= 20 {
                "supported"
            } else {
                "legacy"
            }
        }
        // 23w.. / 24w.. / 25w.. year-week snapshots and 23.x+ / 26.x+ ids.
        [major, ..] => {
            if *major >= 23 {
                "supported"
            } else {
                "legacy"
            }
        }
        [] => "legacy",
    }
}

/// Support label for a manifest entry (`old_beta` / `old_alpha` are legacy).
pub fn support_for(entry: &ManifestVersion) -> &'static str {
    if entry.version_type.starts_with("old_") {
        "legacy"
    } else {
        support_for_id(&entry.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, kind: &str) -> ManifestVersion {
        ManifestVersion {
            id: id.to_string(),
            version_type: kind.to_string(),
            url: String::new(),
            time: None,
            release_time: None,
            sha1: None,
            compliance_level: None,
        }
    }

    #[test]
    fn releases_in_focus_range_are_supported() {
        for id in [
            "1.20", "1.20.1", "1.20.4", "1.20.5", "1.21.11", "26.1", "26.4.1",
        ] {
            assert_eq!(support_for(&entry(id, "release")), "supported", "{id}");
        }
        for id in ["1.19.4", "1.19", "1.16.5", "1.12.2", "1.7.10"] {
            assert_eq!(support_for(&entry(id, "release")), "legacy", "{id}");
        }
    }

    #[test]
    fn snapshots_are_classified_by_era() {
        for id in [
            "1.20-rc1",
            "1.20.5-pre1",
            "1.21.11-rc3",
            "23w12a",
            "24w14a",
            "25w46a",
            "26.4.1-rc-4",
            "26.4-snapshot-10",
        ] {
            assert_eq!(support_for(&entry(id, "snapshot")), "supported", "{id}");
        }
        for id in ["1.19.4-rc1", "22w42a", "20w06a", "1.18-pre1"] {
            assert_eq!(support_for(&entry(id, "snapshot")), "legacy", "{id}");
        }
        assert_eq!(support_for(&entry("b1.7.3", "old_beta")), "legacy");
        assert_eq!(support_for(&entry("a1.2.6", "old_alpha")), "legacy");
    }
}
