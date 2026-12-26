# Keep the native module private to the app. Do not add it to Plasma's
# permanently enabled scripts or to the global Qt plugin search path.
set(BRIDGE_DIR "${CMAKE_BINARY_DIR}/kwin/Pointer")
add_library(kotyapointer MODULE pointer.cpp)
target_link_libraries(kotyapointer PRIVATE KWin::kwin Qt6::Qml Qt6::DBus)
set_target_properties(kotyapointer PROPERTIES LIBRARY_OUTPUT_DIRECTORY "${BRIDGE_DIR}")
