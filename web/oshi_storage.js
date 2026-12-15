(function () {
    "use strict";

    // Must stay in sync with src/web.rs: -1 missing key, -2 storage unavailable,
    // otherwise the full UTF-8 byte length of the value (written only if it fits).
    function oshi_storage_get(key_ptr, key_len, out_ptr, out_cap) {
        try {
            var key = new TextDecoder().decode(new Uint8Array(wasm_memory.buffer, key_ptr, key_len));
            var value = localStorage.getItem(key);
            if (value === null) {
                return -1;
            }
            var bytes = new TextEncoder().encode(value);
            if (bytes.length <= out_cap) {
                // The view must be rebuilt after any call that may grow memory.
                new Uint8Array(wasm_memory.buffer, out_ptr, bytes.length).set(bytes);
            }
            return bytes.length;
        } catch (e) {
            return -2;
        }
    }

    function oshi_storage_set(key_ptr, key_len, val_ptr, val_len) {
        try {
            var key = new TextDecoder().decode(new Uint8Array(wasm_memory.buffer, key_ptr, key_len));
            var value = new TextDecoder().decode(new Uint8Array(wasm_memory.buffer, val_ptr, val_len));
            localStorage.setItem(key, value);
            return 1;
        } catch (e) {
            return 0;
        }
    }

    function register_plugin(importObject) {
        importObject.env.oshi_storage_get = oshi_storage_get;
        importObject.env.oshi_storage_set = oshi_storage_set;
    }

    miniquad_add_plugin({
        name: "oshi_storage",
        version: 1,
        register_plugin: register_plugin
    });
})();
