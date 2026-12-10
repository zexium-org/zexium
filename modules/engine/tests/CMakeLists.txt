foreach(_name dense_component_map audio_plugin_chain)
    zexium_add_test(NAME ${_name} SOURCES test_${_name}.cpp LINKS zexium_Engine)
endforeach()
