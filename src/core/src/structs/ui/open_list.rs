// the list shown under the world map's tools card; only one at a time
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OpenList {
    #[default]
    None,
    Waypoints,
    Players,
}
