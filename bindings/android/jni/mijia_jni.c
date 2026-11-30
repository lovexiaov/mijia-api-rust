/*
 * JNI shim: the only bridge between Kotlin and the Rust core.
 *
 * It is a thin wrapper over mijia.h. All protocol work stays in Rust; this file
 * only converts Kotlin strings to UTF-8 C strings, calls the C ABI, and turns
 * error strings into MijiaException.
 *
 * Strings are converted manually (instead of GetStringUTFChars/NewStringUTF)
 * because JNI uses Modified UTF-8, while the core uses standard UTF-8. Device
 * names regularly contain CJK text and sometimes emoji (4-byte UTF-8), which
 * Modified UTF-8 cannot represent as-is.
 */

#include <jni.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "mijia.h"

#define MIJIA_EXCEPTION "io/github/lovexiaov/mijia/MijiaException"

static jstring utf8_to_utf16(JNIEnv *env, const char *text);

/*
 * Throw MijiaException with a proper Java String.
 *
 * ThrowNew() takes Modified UTF-8, which cannot represent 4-byte UTF-8 (emoji,
 * rare CJK). Passing the core's standard UTF-8 directly truncates the message,
 * so build the String through utf8_to_utf16() instead.
 */
static void throw_error(JNIEnv *env, const char *message) {
    const char *text = message != NULL ? message : "mijia error";
    jstring jtext;
    jclass cls;
    jmethodID ctor;
    jthrowable exc;

    if ((*env)->ExceptionCheck(env)) {
        return;
    }

    jtext = utf8_to_utf16(env, text);
    if (jtext == NULL) {
        return;
    }

    cls = (*env)->FindClass(env, MIJIA_EXCEPTION);
    if (cls == NULL) {
        /* Class was renamed or stripped; fall back to a standard exception. */
        (*env)->ExceptionClear(env);
        cls = (*env)->FindClass(env, "java/lang/RuntimeException");
    }
    if (cls == NULL) {
        (*env)->DeleteLocalRef(env, jtext);
        return;
    }

    ctor = (*env)->GetMethodID(env, cls, "<init>", "(Ljava/lang/String;)V");
    if (ctor == NULL) {
        (*env)->ExceptionClear(env);
        (*env)->DeleteLocalRef(env, jtext);
        (*env)->DeleteLocalRef(env, cls);
        return;
    }

    exc = (jthrowable)(*env)->NewObject(env, cls, ctor, jtext);
    if (exc != NULL) {
        (*env)->Throw(env, exc);
        (*env)->DeleteLocalRef(env, exc);
    }
    (*env)->DeleteLocalRef(env, jtext);
    (*env)->DeleteLocalRef(env, cls);
}

/* UTF-16 -> standard UTF-8, always returns a NUL-terminated malloc'ed buffer. */
static char *utf16_to_utf8(JNIEnv *env, jstring value) {
    jsize length;
    const jchar *units;
    char *out;
    size_t capacity;
    size_t n = 0;
    jsize i;

    if (value == NULL) {
        return NULL;
    }

    length = (*env)->GetStringLength(env, value);
    units = (*env)->GetStringChars(env, value, NULL);
    if (units == NULL) {
        return NULL;
    }

    capacity = (size_t)length * 3 + 1;
    out = (char *)malloc(capacity);
    if (out == NULL) {
        (*env)->ReleaseStringChars(env, value, units);
        return NULL;
    }

    for (i = 0; i < length; i++) {
        uint32_t cp = units[i];

        if (cp >= 0xD800 && cp <= 0xDBFF && i + 1 < length) {
            uint32_t low = units[i + 1];
            if (low >= 0xDC00 && low <= 0xDFFF) {
                cp = 0x10000 + ((cp - 0xD800) << 10) + (low - 0xDC00);
                i++;
            } else {
                cp = 0xFFFD;
            }
        } else if (cp >= 0xD800 && cp <= 0xDFFF) {
            cp = 0xFFFD;
        }

        if (cp < 0x80) {
            out[n++] = (char)cp;
        } else if (cp < 0x800) {
            out[n++] = (char)(0xC0 | (cp >> 6));
            out[n++] = (char)(0x80 | (cp & 0x3F));
        } else if (cp < 0x10000) {
            out[n++] = (char)(0xE0 | (cp >> 12));
            out[n++] = (char)(0x80 | ((cp >> 6) & 0x3F));
            out[n++] = (char)(0x80 | (cp & 0x3F));
        } else {
            out[n++] = (char)(0xF0 | (cp >> 18));
            out[n++] = (char)(0x80 | ((cp >> 12) & 0x3F));
            out[n++] = (char)(0x80 | ((cp >> 6) & 0x3F));
            out[n++] = (char)(0x80 | (cp & 0x3F));
        }
    }

    out[n] = '\0';
    (*env)->ReleaseStringChars(env, value, units);
    return out;
}

/* Standard UTF-8 -> UTF-16, invalid bytes become U+FFFD. */
static jstring utf8_to_utf16(JNIEnv *env, const char *text) {
    size_t length;
    jchar *units;
    size_t i = 0;
    size_t n = 0;
    jstring result;

    if (text == NULL) {
        return NULL;
    }

    length = strlen(text);
    units = (jchar *)malloc((length + 1) * sizeof(jchar));
    if (units == NULL) {
        return NULL;
    }

    while (i < length) {
        unsigned char c = (unsigned char)text[i];
        uint32_t cp;
        int extra;

        if (c < 0x80) {
            cp = c;
            extra = 0;
        } else if ((c & 0xE0) == 0xC0) {
            cp = c & 0x1F;
            extra = 1;
        } else if ((c & 0xF0) == 0xE0) {
            cp = c & 0x0F;
            extra = 2;
        } else if ((c & 0xF8) == 0xF0) {
            cp = c & 0x07;
            extra = 3;
        } else {
            cp = 0xFFFD;
            extra = -1;
        }

        if (extra > 0) {
            int ok = 1;
            int k;

            if (i + (size_t)extra >= length) {
                ok = 0;
            }
            for (k = 1; ok && k <= extra; k++) {
                unsigned char cont = (unsigned char)text[i + (size_t)k];
                if ((cont & 0xC0) != 0x80) {
                    ok = 0;
                } else {
                    cp = (cp << 6) | (cont & 0x3F);
                }
            }
            if (!ok) {
                cp = 0xFFFD;
                extra = -1;
            }
        }

        i += (extra >= 0) ? (size_t)extra + 1 : 1;

        if (cp > 0x10FFFF || (cp >= 0xD800 && cp <= 0xDFFF)) {
            cp = 0xFFFD;
        }

        if (cp >= 0x10000) {
            cp -= 0x10000;
            units[n++] = (jchar)(0xD800 + (cp >> 10));
            units[n++] = (jchar)(0xDC00 + (cp & 0x3FF));
        } else {
            units[n++] = (jchar)cp;
        }
    }

    result = (*env)->NewString(env, units, (jsize)n);
    free(units);
    return result;
}

JNIEXPORT jlong JNICALL
Java_io_github_lovexiaov_mijia_MijiaNative_nativeCreate(
    JNIEnv *env, jobject self, jstring auth_path) {
    char *path;
    char *error = NULL;
    MijiaCtx *ctx;

    (void)self;
    path = utf16_to_utf8(env, auth_path);
    ctx = mijia_new(path, &error);
    free(path);

    if (ctx == NULL) {
        throw_error(env, error != NULL ? error : "mijia_new failed");
        if (error != NULL) {
            mijia_free_string(error);
        }
        return 0;
    }
    return (jlong)(intptr_t)ctx;
}

JNIEXPORT jstring JNICALL
Java_io_github_lovexiaov_mijia_MijiaNative_nativeCall(
    JNIEnv *env, jobject self, jlong handle, jstring method, jstring params) {
    MijiaCtx *ctx = (MijiaCtx *)(intptr_t)handle;
    char *c_method;
    char *c_params;
    char *error = NULL;
    char *out;
    jstring result;

    (void)self;
    if (ctx == NULL) {
        throw_error(env, "MijiaClient is closed");
        return NULL;
    }

    c_method = utf16_to_utf8(env, method);
    c_params = utf16_to_utf8(env, params);
    if (c_method == NULL || c_params == NULL) {
        free(c_method);
        free(c_params);
        throw_error(env, "out of memory");
        return NULL;
    }

    out = mijia_call(ctx, c_method, c_params, &error);
    free(c_method);
    free(c_params);

    if (out == NULL) {
        throw_error(env, error != NULL ? error : "mijia_call failed");
        if (error != NULL) {
            mijia_free_string(error);
        }
        return NULL;
    }

    result = utf8_to_utf16(env, out);
    mijia_free_string(out);
    if (result == NULL) {
        throw_error(env, "out of memory");
    }
    return result;
}

JNIEXPORT void JNICALL
Java_io_github_lovexiaov_mijia_MijiaNative_nativeFree(
    JNIEnv *env, jobject self, jlong handle) {
    (void)env;
    (void)self;
    mijia_free((MijiaCtx *)(intptr_t)handle);
}

JNIEXPORT jint JNICALL
Java_io_github_lovexiaov_mijia_MijiaNative_nativeAbiVersion(
    JNIEnv *env, jobject self) {
    (void)env;
    (void)self;
    return (jint)mijia_abi_version();
}
