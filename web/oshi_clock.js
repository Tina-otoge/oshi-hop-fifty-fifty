(function () {
    "use strict";

    // Must stay in sync with src/web.rs: minutes east of UTC of the browser's
    // timezone at `unix_secs` (DST included), or NO_OFFSET when unavailable.
    var NO_OFFSET = -2147483648;

    function oshi_utc_offset_minutes(unix_secs) {
        try {
            var minutes = new Date(unix_secs * 1000).getTimezoneOffset();
            return isFinite(minutes) ? -minutes : NO_OFFSET;
        } catch (e) {
            return NO_OFFSET;
        }
    }

    function register_plugin(importObject) {
        importObject.env.oshi_utc_offset_minutes = oshi_utc_offset_minutes;
    }

    miniquad_add_plugin({
        name: "oshi_clock",
        version: 1,
        register_plugin: register_plugin
    });
})();
