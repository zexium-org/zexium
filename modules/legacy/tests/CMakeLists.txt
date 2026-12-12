foreach(_name effect_registry settings_manager media_decoder)
    zexium_add_test(NAME ${_name} SOURCES test_${_name}.cpp LINKS zexium_Legacy)
endforeach()
