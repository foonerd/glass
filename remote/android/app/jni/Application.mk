APP_ABI := arm64-v8a armeabi-v7a x86_64
APP_PLATFORM := android-24
APP_STL := c++_shared
APP_MODULES := SDL2 glassdraw
# Laid out for memory pages of 16 KB as well as 4 KB: a device whose Android
# runs with 16 KB pages loads a library laid out for 4 KB only in a
# compatibility mode, with a warning, or not at all. The display, the C++
# runtime and the starter are laid out so already; this is for SDL.
APP_SUPPORT_FLEXIBLE_PAGE_SIZES := true
