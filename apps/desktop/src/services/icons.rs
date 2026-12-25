//! The icons that are drawn.

use std::borrow::Cow;

use gpui_kit::assets::{Assets, icon_assets};
use gpui_kit::{AssetSource, Result, SharedString};

icon_assets!(
    OwnIcons,
    [
        ArrowDownUp,
        ChartNoAxesColumn,
        Check,
        CircleAlert,
        Ellipsis,
        ListFilter,
        Lock,
        Monitor,
        Moon,
        RefreshCw,
        Search,
        SearchX,
        Sun,
        TriangleAlert,
        Trophy,
        Unplug,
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
