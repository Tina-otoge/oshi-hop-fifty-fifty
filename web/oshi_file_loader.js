// Offline (file://) counterpart of mq_js_bundle.js's load(): the wasm arrives
// base64-encoded in oshi-hop-wasm.js because file:// pages cannot fetch.
//
// mq_js_bundle.js is a classic script that declares wasm_memory, wasm_exports,
// importObject and plugins with top-level `var`, so they are properties of the
// global object and a later classic script can read and assign them. `version`
// is a top-level `const`: a global lexical binding, readable but not assignable
// from here, which is all this needs.
(function () {
    "use strict";

    function decodeBase64(b64) {
        const binary = atob(b64);
        const bytes = new Uint8Array(binary.length);
        for (let i = 0; i < binary.length; i++) {
            bytes[i] = binary.charCodeAt(i);
        }
        return bytes;
    }

    async function load_inline() {
        try {
            const bytes = decodeBase64(window.OSHI_HOP_WASM_B64);
            register_plugins(plugins);
            const module = await WebAssembly.compile(bytes);
            add_missing_functions_stabs(module);
            const instance = await WebAssembly.instantiate(module, importObject);
            wasm_memory = instance.exports.memory;
            wasm_exports = instance.exports;
            const crateVersion = wasm_exports.crate_version();
            if (version !== crateVersion) {
                console.error("Version mismatch: gl.js version is: " + version + ", miniquad crate version is: " + crateVersion);
            }
            init_plugins(plugins);
            instance.exports.main();
        } catch (err) {
            console.error(err);
        }
    }

    window.load_inline = load_inline;
})();
