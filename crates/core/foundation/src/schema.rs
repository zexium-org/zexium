use prost::Message;

pub trait SchemaContract: Sized {
    type Schema;

    fn to_schema(&self) -> Self::Schema;
    /// # Errors
    ///
    /// 値が範囲外か、必須の項目が無い場合。
    fn from_schema(schema: &Self::Schema) -> Result<Self, String>;
}

pub fn encode_schema<T: SchemaContract>(value: &T) -> Vec<u8>
where
    T::Schema: Message,
{
    value.to_schema().encode_to_vec()
}

/// # Errors
///
/// バイト列が保存形式として読めないか、値が範囲外の場合。
pub fn decode_schema<T: SchemaContract>(bytes: &[u8]) -> Result<T, String>
where
    T::Schema: Message + Default,
{
    let schema = T::Schema::decode(bytes).map_err(|e| e.to_string())?;
    T::from_schema(&schema)
}

impl SchemaContract for crate::document::DocumentModel {
    type Schema = zexium_schema::DocumentModel;

    fn to_schema(&self) -> Self::Schema {
        zexium_schema::DocumentModel::from(self)
    }

    fn from_schema(schema: &Self::Schema) -> Result<Self, String> {
        Self::try_from(schema)
    }
}

impl SchemaContract for crate::transform::Transform {
    type Schema = zexium_schema::Transform;

    fn to_schema(&self) -> Self::Schema {
        zexium_schema::Transform::from(self)
    }

    fn from_schema(schema: &Self::Schema) -> Result<Self, String> {
        Self::try_from(schema)
    }
}

impl SchemaContract for crate::components::GroupControl {
    type Schema = zexium_schema::GroupControl;

    fn to_schema(&self) -> Self::Schema {
        zexium_schema::GroupControl::from(self)
    }

    fn from_schema(schema: &Self::Schema) -> Result<Self, String> {
        Self::try_from(schema)
    }
}

impl SchemaContract for crate::components::ClipTarget {
    type Schema = zexium_schema::ClipTarget;

    fn to_schema(&self) -> Self::Schema {
        zexium_schema::ClipTarget::from(self)
    }

    fn from_schema(schema: &Self::Schema) -> Result<Self, String> {
        Self::try_from(schema)
    }
}

impl SchemaContract for crate::components::AudioParams {
    type Schema = zexium_schema::AudioParams;

    fn to_schema(&self) -> Self::Schema {
        zexium_schema::AudioParams::from(self)
    }

    fn from_schema(schema: &Self::Schema) -> Result<Self, String> {
        Self::try_from(schema)
    }
}

impl SchemaContract for crate::components::TextContent {
    type Schema = zexium_schema::TextContent;

    fn to_schema(&self) -> Self::Schema {
        zexium_schema::TextContent::from(self)
    }

    fn from_schema(schema: &Self::Schema) -> Result<Self, String> {
        Self::try_from(schema)
    }
}

impl SchemaContract for crate::types::Keyframe {
    type Schema = zexium_schema::Keyframe;

    fn to_schema(&self) -> Self::Schema {
        zexium_schema::Keyframe::from(self)
    }

    fn from_schema(schema: &Self::Schema) -> Result<Self, String> {
        Self::try_from(schema)
    }
}

impl SchemaContract for crate::types::Value {
    type Schema = zexium_schema::Value;

    fn to_schema(&self) -> Self::Schema {
        zexium_schema::Value::from(self)
    }

    fn from_schema(schema: &Self::Schema) -> Result<Self, String> {
        Self::try_from(schema)
    }
}

impl SchemaContract for crate::types::EffectParam {
    type Schema = zexium_schema::EffectParam;

    fn to_schema(&self) -> Self::Schema {
        zexium_schema::EffectParam::from(self)
    }

    fn from_schema(schema: &Self::Schema) -> Result<Self, String> {
        Self::try_from(schema)
    }
}

impl SchemaContract for crate::audio_plugins::PluginInstanceRef {
    type Schema = zexium_schema::PluginInstanceRef;

    fn to_schema(&self) -> Self::Schema {
        zexium_schema::PluginInstanceRef::from(self)
    }

    fn from_schema(schema: &Self::Schema) -> Result<Self, String> {
        Self::try_from(schema)
    }
}

impl SchemaContract for crate::scene::SceneMeta {
    type Schema = zexium_schema::SceneMeta;

    fn to_schema(&self) -> Self::Schema {
        zexium_schema::SceneMeta::from(self)
    }

    fn from_schema(schema: &Self::Schema) -> Result<Self, String> {
        Self::try_from(schema)
    }
}

impl SchemaContract for crate::document::ObjectDoc {
    type Schema = zexium_schema::ObjectDoc;

    fn to_schema(&self) -> Self::Schema {
        zexium_schema::ObjectDoc::from(self)
    }

    fn from_schema(schema: &Self::Schema) -> Result<Self, String> {
        Self::try_from(schema)
    }
}
