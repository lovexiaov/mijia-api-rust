package io.github.lovexiaov.mijia

import java.io.File

import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject
import org.json.JSONTokener

/** Error raised by the Rust core, carrying its message verbatim. */
class MijiaException : RuntimeException {
    /** Used by the JNI shim via `ThrowNew`, which requires a `(String)` constructor. */
    constructor(message: String) : super(message)

    constructor(message: String, cause: Throwable?) : super(message, cause)
}

/**
 * Thin Kotlin shell over the `mijia.h` C ABI.
 *
 * The protocol lives in Rust; this class only loads the native library,
 * serializes params to JSON and parses the JSON result. Calls are serialized by
 * the core's mutex, so one instance can be shared between threads. Do not call
 * [close] concurrently with [call].
 *
 * ```kotlin
 * val mijia = MijiaClient.open(context.filesDir.resolve("auth.json").path)
 * val devices = mijia.listDevices()
 * val temperature = mijia.getProp("温湿度计", "temperature")
 * mijia.setProp("客厅灯", "on", true)
 * mijia.close()
 * ```
 *
 * The native library is `libmijiajni.so`, built by `tools/package.sh` and placed
 * in `jniLibs/<abi>/`. It bundles the Rust core, so no second `.so` is needed.
 */
class MijiaClient private constructor(private var handle: Long) : AutoCloseable {

    companion object {
        init {
            System.loadLibrary("mijiajni")
        }

        /** ABI version of the linked core. */
        @JvmStatic
        fun abiVersion(): Int = MijiaNative.nativeAbiVersion()

        /**
         * Create a context.
         *
         * @param authPath path to `auth.json`. Android has no `$HOME`, so pass
         *   an explicit path such as `context.filesDir/auth.json`; `null` falls
         *   back to the core's default and is rarely useful on Android.
         */
        @JvmStatic
        @JvmOverloads
        fun open(authPath: String? = null): MijiaClient {
            val handle = MijiaNative.nativeCreate(authPath)
            if (handle == 0L) {
                throw MijiaException("mijia_new failed")
            }
            return MijiaClient(handle)
        }

        /** Convenience overload that uses the file's absolute path. */
        @JvmStatic
        fun open(authFile: File): MijiaClient = open(authFile.absolutePath)
    }

    /** Whether the context is still usable. */
    val isOpen: Boolean
        get() = handle != 0L

    /**
     * Invoke a core method.
     *
     * @param params a [Map], [Collection], [org.json.JSONObject]/[org.json.JSONArray],
     *   a raw JSON [String], or `null` for `{}`.
     * @return parsed JSON: [org.json.JSONObject], [org.json.JSONArray], String,
     *   Boolean, Number, or [org.json.JSONObject.NULL].
     */
    @JvmOverloads
    fun call(method: String, params: Any? = null): Any? {
        val ctx = handle
        check(ctx != 0L) { "MijiaClient is closed" }
        val raw = MijiaNative.nativeCall(ctx, method, encodeParams(params))
        return try {
            JSONTokener(raw).nextValue()
        } catch (e: JSONException) {
            throw MijiaException("invalid JSON from core: $raw", e)
        }
    }

    // ------------------------------------------------------------ convenience

    fun ping(): JSONObject = call("ping") as JSONObject

    fun buildInfo(): JSONObject = call("build_info") as JSONObject

    fun available(): Boolean = (call("available") as JSONObject).optBoolean("available")

    fun login(): Any? = call("login")

    fun loginBegin(): Any? = call("login_begin")

    @JvmOverloads
    fun loginPoll(timeoutSeconds: Int = 120): Any? =
        call("login_poll", mapOf("timeout" to timeoutSeconds))

    fun listHomes(): JSONArray = call("list_homes") as JSONArray

    fun listDevices(): JSONArray = call("list_devices") as JSONArray

    fun listScenes(): JSONArray = call("list_scenes") as JSONArray

    fun runScene(scene: String): JSONObject =
        call("run_scene", mapOf("scene" to scene)) as JSONObject

    @JvmOverloads
    fun listConsumables(homeId: String? = null): JSONArray {
        val params = if (homeId == null) emptyMap() else mapOf("home_id" to homeId)
        return call("list_consumables", params) as JSONArray
    }

    /** Statistics for one query object or a list of them. */
    fun statistics(query: Any): Any? = call("statistics", mapOf("params" to query))

    fun spec(specType: String): Any? = call("spec", mapOf("spec_type" to specType))

    fun deviceInfo(device: String): JSONObject =
        call("device_info", mapOf("device" to device)) as JSONObject

    fun getProp(device: String, prop: String): Any? =
        (call("get_prop", mapOf("device" to device, "prop" to prop)) as JSONObject).opt("value")

    fun setProp(device: String, prop: String, value: Any?): JSONObject =
        call("set_prop", mapOf("device" to device, "prop" to prop, "value" to value)) as JSONObject

    @JvmOverloads
    fun runAction(device: String, action: String, params: Map<String, Any?>? = null): JSONObject {
        val payload = mutableMapOf<String, Any?>("device" to device, "action" to action)
        if (params != null) {
            payload["params"] = params
        }
        return call("run_action", payload) as JSONObject
    }

    /** Release the native context. Safe to call more than once. */
    override fun close() {
        val ctx = handle
        if (ctx != 0L) {
            handle = 0L
            MijiaNative.nativeFree(ctx)
        }
    }

    private fun encodeParams(params: Any?): String = when (params) {
        null -> "{}"
        is String -> params
        is JSONObject, is JSONArray -> params.toString()
        else -> JSONObject.wrap(params)?.toString()
            ?: throw IllegalArgumentException("unsupported params type: ${params.javaClass.name}")
    }
}

/** JNI entry points. Kept in one object so the C symbol names stay stable. */
internal object MijiaNative {
    external fun nativeCreate(authPath: String?): Long

    external fun nativeCall(handle: Long, method: String, params: String): String

    external fun nativeFree(handle: Long)

    external fun nativeAbiVersion(): Int
}
