cmake_minimum_required(VERSION 3.14)
project(mic_engine LANGUAGES CXX)

add_library(mic_engine SHARED
    mic_engine.cpp
    playback_engine.cpp
)

target_compile_definitions(mic_engine PRIVATE
    MIC_ENGINE_EXPORTS
    UNICODE
    _UNICODE
)

# C++17 for std::atomic, etc.
target_compile_features(mic_engine PUBLIC cxx_std_17)

# Suppress specific warnings for miniaudio
target_compile_options(mic_engine PRIVATE
    /W3
    /wd4244  # conversion warnings in miniaudio
    /wd4267  # size_t to int warnings in miniaudio
    /wd4996  # deprecated CRT warnings
    /EHsc
)

# WASAPI requires COM (ole32) and some Windows audio libs
target_link_libraries(mic_engine PRIVATE
    ole32.lib
    user32.lib
    advapi32.lib
)
