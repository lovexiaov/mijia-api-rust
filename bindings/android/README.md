# Android binding

Kotlin shell over the Rust core. The package ships:

```
jniLibs/<abi>/libmijiajni.so     # JNI shim (~6 KB), depends on libmijia.so
jniLibs/<abi>/libmijia.so        # Rust core (C ABI), shared by all consumers
kotlin/io/github/lovexiaov/mijia/MijiaClient.kt
include/mijia.h
```

**Copy the entire `jniLibs/` directory** so both `.so` files land in the same
ABI directory. `libmijiajni.so` is loaded by `System.loadLibrary("mijiajni")`
and resolves `libmijia.so` from its own directory via `RUNPATH=$ORIGIN`. If you
only copy `libmijiajni.so`, loading fails with `dlopen failed: library
"libmijia.so" not found`.

If you write your own JNI instead of the Kotlin shell, load `libmijia.so`
directly against `include/mijia.h` (5 C ABI functions); `libmijiajni.so` is
not needed.

`arm64-v8a`, `armeabi-v7a`, `x86`, `x86_64` are built against API 21. The
`arm64-v8a` library is linked with 16 KB page alignment for Android 15+.

## Setup

1. Copy the whole `jniLibs/` (both `libmijia.so` and `libmijiajni.so` per ABI)
   into `app/src/main/jniLibs/` (or point `sourceSets` at it).
2. Copy `kotlin/` into `app/src/main/java/` (or add it as a source directory).
3. Ship `auth.json` with the app — Android has no `$HOME`, so pass an explicit
   path:

```kotlin
import io.github.lovexiaov.mijia.MijiaClient

class MijiaRepository(context: Context) {
    private val authFile = File(context.filesDir, "auth.json")

    fun connect(): MijiaClient {
        if (!authFile.exists()) {
            authFile.writeBytes(context.assets.open("auth.json").readBytes())
        }
        return MijiaClient.open(authFile)
    }
}
```

## Usage

```kotlin
MijiaClient.open(authFile).use { mijia ->
    println("ABI v${MijiaClient.abiVersion()}")

    val devices = mijia.listDevices()
    for (i in 0 until devices.length()) {
        val d = devices.getJSONObject(i)
        println("${d.optString("name")} ${d.optString("model")}")
    }

    val temperature = mijia.getProp("温湿度计", "temperature")
    mijia.setProp("客厅灯", "on", true)
    val consumables = mijia.listConsumables()
}
```

`call(method, params)` is the generic entry point; `params` can be a `Map`,
a `List`, an `org.json` value, or a raw JSON string. Results are parsed with
`org.json`, so `JSONObject` / `JSONArray` come back without extra dependencies.

`auth.json` is a credential: keep it out of version control, or fetch it from
your backend instead of bundling it.

## Notes

- `MijiaClient` is thread-safe for `call`; don't call `close()` concurrently.
- Errors arrive as `MijiaException` with the Rust core's message.
- The JNI shim converts strings as standard UTF-8 (not Modified UTF-8), so
  device names with CJK text and emoji round-trip correctly.
- If you use R8/ProGuard, keep the JNI entry points and the exception class
  (both are resolved by name at runtime):
  ```
  -keep class io.github.lovexiaov.mijia.MijiaNative { *; }
  -keep class io.github.lovexiaov.mijia.MijiaException { *; }
  ```
