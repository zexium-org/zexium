foreach(_name dependencies effect store reducers presents exhaustivity)
    zexium_add_pure_test(NAME tca_${_name} SOURCES test_${_name}.cpp LINKS zexium_TcaTesting)
endforeach()
