//! The icons that are drawn.

use std::borrow::Cow;

use gpui_kit::assets::{Assets, icon_assets};
use gpui_kit::{AssetSource, Result, SharedString};

icon_assets!(
    OwnIcons,
    [
        AppWindow,
        ArrowLeft,
        ArrowRight,
        ChartNoAxesColumn,
        Check,
        Coffee,
        Folder,
        Gamepad2,
        Heart,
        Info,
        Pin,
        Puzzle,
        RefreshCw,
        RotateCcwClock,
        Search,
        SearchX,
        Settings,
        TriangleAlert,
        Trophy,
        Unplug,
        X,
    ]
);

/// The icons of the components, and those the views add to them. Only these are part of the
/// program, out of the thousands there are.
pub(crate) struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match OwnIcons.load(path)? {
            Some(icon) => Ok(Some(icon)),
            None => Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut icons = Assets.list(path)?;
        icons.extend(OwnIcons.list(path)?);

        Ok(icons)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_the_icons_of_the_components_and_those_of_its_own() {
        let icons = Icons.list("icons").unwrap();

        // One the views use, one only the components do, and one nobody does.
        for (icon, there) in [
            ("icons/coffee.svg", true),
            ("icons/chevron-down.svg", true),
            ("icons/banana.svg", false),
        ] {
            assert_eq!(Icons.load(icon).ok().flatten().is_some(), there, "{icon}");
            assert_eq!(icons.iter().any(|it| it == icon), there, "{icon}");
        }
    }
}
