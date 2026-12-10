foreach(_name effect_registry document_model settings_manager theme_controller media_decoder)
    zexium_add_test(NAME ${_name} SOURCES test_${_name}.cpp LINKS zexium_Core)
endforeach()
