foreach(_name app_feature settings_feature settings_defaults system_settings_feature)
    zexium_add_pure_test(NAME features_${_name} SOURCES test_${_name}.cpp LINKS zexium_Features zexium_TcaTesting)
endforeach()
