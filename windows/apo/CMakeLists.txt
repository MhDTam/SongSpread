cmake_minimum_required(VERSION 3.14)
project(songspread_apo LANGUAGES CXX)

add_library(songspread_apo SHARED
    DllMain.cpp
    SongSpreadAPO.cpp
    songspread_apo.def
)

# Export our COM definitions
target_compile_definitions(songspread_apo PRIVATE
    UNICODE
    _UNICODE
)

target_compile_features(songspread_apo PUBLIC cxx_std_17)

# FORCE Static C++ Runtime. audiodg.exe runs in System32 and cannot find external vcruntime140.dll from our app dir!
set_property(TARGET songspread_apo PROPERTY MSVC_RUNTIME_LIBRARY "MultiThreaded$<$<CONFIG:Debug>:Debug>")

# We require audioengineapi.h, uuid.lib, ole32.lib etc
target_link_libraries(songspread_apo PRIVATE
    ole32.lib
    oleaut32.lib
    uuid.lib
    user32.lib
    advapi32.lib
)

# Also build the Registrator CLI Utility
add_executable(apo_registrator ApoRegistrator.cpp)
target_link_libraries(apo_registrator PRIVATE
    ole32.lib
    oleaut32.lib
    user32.lib
    advapi32.lib
)
target_compile_features(apo_registrator PUBLIC cxx_std_17)
