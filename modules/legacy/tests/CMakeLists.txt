foreach(_name effect_registry settings_manager theme_controller media_decoder)
    zexium_add_test(NAME ${_name} SOURCES test_${_name}.cpp LINKS zexium_Legacy)
endforeach()
