//! オブジェクト同士の参照。値は相手のオブジェクト id。

use super::ClipMode;
use shipyard::Component;

/// 親の移動・回転・拡大を引き継ぐ。
#[derive(Clone, Copy, Debug, Component)]
pub struct ParentRef(pub usize);

/// `source` の絵を型にして切り抜く。型は画面に出さない。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Component)]
pub struct TrackMatte {
    pub source: usize,
    pub mode: ClipMode,
}

impl From<TrackMatte> for zexium_schema::TrackMatte {
    fn from(value: TrackMatte) -> Self {
        let mut schema = Self {
            source: value.source as u64,
            ..Self::default()
        };
        schema.set_mode(value.mode.into());
        schema
    }
}

impl TryFrom<&zexium_schema::TrackMatte> for TrackMatte {
    type Error = String;

    fn try_from(value: &zexium_schema::TrackMatte) -> Result<Self, Self::Error> {
        Ok(Self {
            source: usize::try_from(value.source).map_err(|e| e.to_string())?,
            mode: value.mode().into(),
        })
    }
}
