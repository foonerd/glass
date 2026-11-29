/*
 * The app's starter. An Android app is no program that can be started a
 * second time, and a remote draws the previews of a folder's themes by
 * starting the display again without a window. Android lets an app run a
 * program only from the folder its libraries are unpacked to, and unpacks
 * there only what is named as a library is: this program is built as
 * libglassdraw.so and packed beside libmain.so.
 *
 * It decides nothing: it loads the app's own library, the display, and
 * hands its arguments to the display's entry for such a run, glass_draw.
 * The app that starts it names the folder of the libraries to the loader
 * (LD_LIBRARY_PATH). What it prints goes where the app pointed its output.
 */
#include <dlfcn.h>
#include <stdio.h>

typedef int (*entry)(int, char **);

int main(int argc, char **argv) {
    void *display = dlopen("libmain.so", RTLD_NOW);
    if (display == NULL) {
        fprintf(stderr, "glass: the app's library does not load: %s\n", dlerror());
        return 4;
    }
    entry draw = (entry)dlsym(display, "glass_draw");
    if (draw == NULL) {
        fprintf(stderr, "glass: the app's library has no entry for a drawing: %s\n", dlerror());
        return 4;
    }
    return draw(argc, argv);
}
