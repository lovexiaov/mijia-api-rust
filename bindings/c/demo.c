#include <stdio.h>
#include <stdlib.h>

#include "mijia.h"

int main(int argc, char **argv) {
    if (argc < 4) {
        fprintf(stderr, "usage: %s <auth.json> <method> <params-json>\n", argv[0]);
        fprintf(stderr, "example: %s ../auth.json get_prop '{\"device\":\"温湿度计\",\"prop\":\"temperature\"}'\n", argv[0]);
        return 2;
    }

    char *err = NULL;
    MijiaCtx *ctx = mijia_new(argv[1], &err);
    if (!ctx) {
        fprintf(stderr, "init failed: %s\n", err ? err : "unknown");
        mijia_free_string(err);
        return 1;
    }

    char *result = mijia_call(ctx, argv[2], argv[3], &err);
    if (!result) {
        fprintf(stderr, "error: %s\n", err ? err : "unknown");
        mijia_free_string(err);
        mijia_free(ctx);
        return 1;
    }

    printf("%s\n", result);
    mijia_free_string(result);
    mijia_free(ctx);
    return 0;
}
