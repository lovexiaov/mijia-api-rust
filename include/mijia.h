#ifndef MIJIA_H
#define MIJIA_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Opaque context. */
typedef struct MijiaCtx MijiaCtx;

/* ABI version, bump on breaking changes. */
uint32_t mijia_abi_version(void);

/*
 * Create a context.
 * auth_path: auth.json path (a directory is also accepted); NULL/empty uses
 *            ~/.config/mijia-api/auth.json.
 * err_out:   optional; receives a heap string on failure (free with mijia_free_string).
 */
MijiaCtx *mijia_new(const char *auth_path, char **err_out);

void mijia_free(MijiaCtx *ctx);

/*
 * Invoke a method with JSON params and get JSON back.
 * Returns NULL on error; err_out receives a heap string with the message.
 * The returned string must be released with mijia_free_string.
 */
char *mijia_call(MijiaCtx *ctx, const char *method, const char *params_json, char **err_out);

void mijia_free_string(char *text);

#ifdef __cplusplus
}
#endif

#endif /* MIJIA_H */
