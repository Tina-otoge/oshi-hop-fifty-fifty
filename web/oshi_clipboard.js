(function () {
    "use strict";

    // Must stay in sync with src/web.rs: 1 when the write was started, 0 on error.
    // Used by the result screen's COPY button (src/shot.rs); `data` is a PNG because
    // ClipboardItem only accepts image/png across browsers.
    function oshi_clipboard_copy(data_ptr, data_len) {
        try {
            if (!navigator.clipboard || typeof ClipboardItem === "undefined") {
                return 0;
            }
            // Copy out of wasm memory first: no call that may grow memory before this.
            var bytes = new Uint8Array(wasm_memory.buffer, data_ptr, data_len).slice();
            var item = new ClipboardItem({ "image/png": new Blob([bytes], { type: "image/png" }) });
            navigator.clipboard.write([item]).then(
                function () {},
                function (err) { console.error("clipboard write rejected:", err); }
            );
            return 1;
        } catch (e) {
            return 0;
        }
    }

    function register_plugin(importObject) {
        importObject.env.oshi_clipboard_copy = oshi_clipboard_copy;
    }

    miniquad_add_plugin({
        name: "oshi_clipboard",
        version: 1,
        register_plugin: register_plugin
    });
})();
