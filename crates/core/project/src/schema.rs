pub use zexium_foundation::schema::{SchemaContract, decode_schema, encode_schema};

impl SchemaContract for crate::export::ExportPreset {
    type Schema = zexium_schema::ExportPreset;

    fn to_schema(&self) -> Self::Schema {
        zexium_schema::ExportPreset::from(self)
    }

    fn from_schema(schema: &Self::Schema) -> Result<Self, String> {
        Self::try_from(schema.clone())
    }
}

#[cfg(test)]
mod tests {
    use crate::export::{EncoderBackend, ExportCodec, ExportPreset};
    use std::collections::HashMap;
    use zexium_ecs::resources::{AudioPluginSettingsResource, SceneMeta, SystemSettingsResource};
    use zexium_foundation::components::{AudioParams, TextContent};
    use zexium_foundation::document::{DocumentModel, ObjectDoc, ObjectPayload};
    use zexium_foundation::schema::SchemaContract;
    use zexium_foundation::transform::Transform;

    #[test]
    fn protobuf_schema_contract_roundtrips_persisted_models() {
        let doc = DocumentModel {
            project_name: "schema-first".to_string(),
            audio_sample_rate: 48000,
            audio_channels: 2,
            active_scene: 0,
            next_object_id: 3,
            scenes: vec![SceneMeta::new(0, "Scene 1")],
            objects: vec![ObjectDoc {
                id: 1,
                scene_id: 0,
                kind_stable_id: "zexium.object.text".to_string(),
                layer: 0,
                start_frame: 0,
                end_frame: 24,
                transform: Transform::default(),
                audio: AudioParams::default(),
                effects: Vec::new(),
                payload: ObjectPayload {
                    text: Some(TextContent::default()),
                    ..Default::default()
                },
                keyframes: HashMap::new(),
            }],
        };
        let doc_schema = SchemaContract::to_schema(&doc);
        let doc_roundtrip: DocumentModel = SchemaContract::from_schema(&doc_schema).unwrap();
        assert_eq!(doc.project_name, doc_roundtrip.project_name);
        assert_eq!(doc.objects.len(), doc_roundtrip.objects.len());

        let settings = SystemSettingsResource::new();
        let settings_schema = SchemaContract::to_schema(&settings);
        let settings_roundtrip: SystemSettingsResource =
            SchemaContract::from_schema(&settings_schema).unwrap();
        assert_eq!(settings.theme_id, settings_roundtrip.theme_id);

        let plugin_settings = AudioPluginSettingsResource {
            scan_paths: vec!["/opt/plugins".to_string()],
            disabled_plugin_ids: vec!["com.example.plugin".to_string()],
            cached_catalog: Vec::new(),
            auto_detect_system: true,
        };
        let plugin_settings_schema = SchemaContract::to_schema(&plugin_settings);
        let plugin_settings_roundtrip: AudioPluginSettingsResource =
            SchemaContract::from_schema(&plugin_settings_schema).unwrap();
        assert_eq!(
            plugin_settings.scan_paths,
            plugin_settings_roundtrip.scan_paths
        );
        assert_eq!(
            plugin_settings.disabled_plugin_ids,
            plugin_settings_roundtrip.disabled_plugin_ids
        );

        let preset = ExportPreset {
            name: "schema roundtrip".to_string(),
            codec: ExportCodec::H264,
            backend: EncoderBackend::GpuVideo,
            average_bitrate: 8_000_000,
            max_bitrate: 12_000_000,
            container_ext: "mp4".to_string(),
        };
        let preset_schema = SchemaContract::to_schema(&preset);
        let preset_roundtrip: ExportPreset = SchemaContract::from_schema(&preset_schema).unwrap();
        assert_eq!(preset.name, preset_roundtrip.name);
    }
}
