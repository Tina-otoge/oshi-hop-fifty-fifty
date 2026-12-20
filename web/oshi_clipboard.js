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

    // Settings > EXPORT SAVE: 1 when the write was started, 0 when unavailable.
    function oshi_clipboard_write_text(text_ptr, text_len) {
        try {
            if (!navigator.clipboard || !navigator.clipboard.writeText) {
                return 0;
            }
            var text = new TextDecoder().decode(new Uint8Array(wasm_memory.buffer, text_ptr, text_len));
            navigator.clipboard.writeText(text).then(
                function () {},
                function (err) { console.warn("clipboard write rejected:", err); }
            );
            return 1;
        } catch (e) {
            return 0;
        }
    }

    // Settings > IMPORT SAVE. readText is async: start it, then poll once per frame.
    var READ_IDLE = 0, READ_PENDING = 1, READ_DONE = 2, READ_FAILED = 3;
    var read_state = READ_IDLE;
    var read_text = "";

    function oshi_clipboard_read_start() {
        if (!navigator.clipboard || !navigator.clipboard.readText) {
            read_state = READ_FAILED;
            return;
        }
        read_state = READ_PENDING;
        try {
            navigator.clipboard.readText().then(
                function (text) { read_text = text; read_state = READ_DONE; },
                function (err) { console.warn("clipboard read rejected:", err); read_state = READ_FAILED; }
            );
        } catch (e) {
            read_state = READ_FAILED;
        }
    }

    // Must stay in sync with src/web.rs: -1 pending, -2 failed, -3 idle, otherwise the
    // full UTF-8 byte length of the text (written, and the read finished, only if it fits).
    function oshi_clipboard_read_poll(out_ptr, out_cap) {
        if (read_state === READ_PENDING) {
            return -1;
        }
        if (read_state === READ_FAILED) {
            read_state = READ_IDLE;
            return -2;
        }
        if (read_state !== READ_DONE) {
            return -3;
        }
        var bytes = new TextEncoder().encode(read_text);
        if (bytes.length <= out_cap) {
            new Uint8Array(wasm_memory.buffer, out_ptr, bytes.length).set(bytes);
            read_state = READ_IDLE;
            read_text = "";
        }
        return bytes.length;
    }

    function register_plugin(importObject) {
        importObject.env.oshi_clipboard_copy = oshi_clipboard_copy;
        importObject.env.oshi_clipboard_write_text = oshi_clipboard_write_text;
        importObject.env.oshi_clipboard_read_start = oshi_clipboard_read_start;
        importObject.env.oshi_clipboard_read_poll = oshi_clipboard_read_poll;
    }

    miniquad_add_plugin({
        name: "oshi_clipboard",
        version: 1,
        register_plugin: register_plugin
    });
})();
