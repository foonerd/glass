# The app's starter, a program. ndk-build names a program without an
# extension; the app's build names it as a library is (app/build.gradle),
# so the package carries it and Android unpacks it beside libmain.so.
# Laid out for memory pages of 16 KB as well as 4 KB, as libmain.so is.
LOCAL_PATH := $(call my-dir)
include $(CLEAR_VARS)
LOCAL_MODULE := glassdraw
LOCAL_SRC_FILES := glassdraw.c
LOCAL_CFLAGS := -Wall -Wextra -Werror
LOCAL_LDFLAGS := -Wl,-z,max-page-size=16384
LOCAL_LDLIBS := -ldl
include $(BUILD_EXECUTABLE)
