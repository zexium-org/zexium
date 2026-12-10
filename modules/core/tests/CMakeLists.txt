foreach(_name strong_types identified_vector interpolation document)
    zexium_add_pure_test(NAME core_${_name} SOURCES test_${_name}.cpp LINKS zexium_Core)
endforeach()
