foreach(_name app_feature export_feature media_feature mods_feature packages_feature settings_feature settings_defaults system_settings_feature transport_feature)
    zexium_add_pure_test(NAME features_${_name} SOURCES test_${_name}.cpp LINKS zexium_Features zexium_TcaTesting)
endforeach()
