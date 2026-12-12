foreach(_name
        effect_model document_model document_convert bake_controller selection_service project_service transport_service
        clip_by_upper_object composite_snapshot composite_plan effect_snapshot setting_convert legacy_settings_sync)
    zexium_add_test(NAME ${_name} SOURCES test_${_name}.cpp LINKS zexium_UI zexium_TcaTesting)
endforeach()

# 未登録（P2 以前から CTest 対象外）: test_text_rasterizer.cpp
# 無効化中（実行時クラッシュ、ファイル不在）: effect_interpolation、video_frame_store
