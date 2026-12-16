(function () {
    "use strict";

    // Must stay in sync with src/web.rs: 1 when the download was started, 0 on error.
    // Used by the result screen's SCREENSHOT button (src/shot.rs).
    function oshi_download(data_ptr, data_len, name_ptr, name_len) {
        try {
            // Copy out of wasm memory first: no call that may grow memory before this.
            var bytes = new Uint8Array(wasm_memory.buffer, data_ptr, data_len).slice();
            var name = new TextDecoder().decode(new Uint8Array(wasm_memory.buffer, name_ptr, name_len));
            var blob = new Blob([bytes], { type: "image/jpeg" });
            var url = URL.createObjectURL(blob);
            var a = document.createElement("a");
            a.href = url;
            a.download = name;
            document.body.appendChild(a);
            a.click();
            a.remove();
            setTimeout(function () { URL.revokeObjectURL(url); }, 1000);
            return 1;
        } catch (e) {
            return 0;
        }
    }

    function register_plugin(importObject) {
        importObject.env.oshi_download = oshi_download;
    }

    miniquad_add_plugin({
        name: "oshi_download",
        version: 1,
        register_plugin: register_plugin
    });
})();
