zexium_add_pure_test(NAME live_system_playback_clock SOURCES test_playback_clock.cpp LINKS zexium_LiveSystem)
foreach(_name qt_scheduler settings_storage environment)
    zexium_add_test(NAME live_${_name} SOURCES test_${_name}.cpp LINKS zexium_LiveQt)
endforeach()
