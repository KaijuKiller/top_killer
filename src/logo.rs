//! ASCII logos for the About page, picked by the `ID` in /etc/os-release.
//!
//! In the art, `█` cells are drawn in the theme's `bright` colour and every
//! other character in `accent`.

pub struct Logo {
    pub lines: &'static [&'static str],
    /// Shown under the art, tracked out as the style guide asks for terminals.
    pub caption: Option<&'static str>,
}

/// Entropy_OS "Origin": the official mark (option A on the logo board).
const ORIGIN: &[&str] = &[
    r"          /\",
    r"         /  \",
    r"        /    \",
    r"       /  ██  \",
    r"       \  ██  /",
    r"        \    /",
    r"         \  /",
    r"          \/",
];

/// Fallback for any other distribution.
const GENERIC: &[&str] = &[
    r"      .--.",
    r"     |o_o |",
    r"     |:_/ |",
    r"    //   \ \",
    r"   (|     | )",
    r"  /'\_   _/`\",
    r"  \___)=(___/",
];

pub fn for_os(id: &str) -> Logo {
    match id {
        "entropy" | "entropy_os" | "entropyos" => Logo { lines: ORIGIN, caption: Some("E N T R O P Y _ O S") },
        _ => Logo { lines: GENERIC, caption: None },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entropy_gets_origin() {
        assert_eq!(for_os("entropy").lines, ORIGIN);
        assert!(for_os("arch").caption.is_none());
    }
}
