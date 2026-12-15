.pragma library

function duration(sec) {
    sec = Math.max(0, Math.floor(sec || 0));
    const h = Math.floor(sec / 3600);
    const m = Math.floor((sec % 3600) / 60);
    const s = sec % 60;
    const pad = n => (n < 10 ? "0" : "") + n;
    return h > 0 ? h + ":" + pad(m) + ":" + pad(s) : m + ":" + pad(s);
}

// Locale.ShortFormat; the Locale type itself is not visible in a .pragma library script.
const SHORT = 1;

function when(ts) {
    const d = new Date(ts * 1000);
    const now = new Date();
    const loc = Qt.locale();
    if (d.toDateString() === now.toDateString())
        return d.toLocaleTimeString(loc, SHORT);
    const yesterday = new Date(now.getTime() - 86400000);
    if (d.toDateString() === yesterday.toDateString())
        return qsTr("Yesterday") + " " + d.toLocaleTimeString(loc, SHORT);
    return d.toLocaleDateString(loc, SHORT) + " " + d.toLocaleTimeString(loc, SHORT);
}

function presenceColor(state) {
    switch (state) {
    case "online": return "#27ae60";
    case "away": return "#f39c12";
    case "busy": return "#da4453";
    case "onthephone": return "#da4453";
    case "ringing": return "#e67e22";
    case "offline": return "#7f8c8d";
    default: return "transparent";
    }
}

function presenceText(state) {
    switch (state) {
    case "online": return qsTr("Online");
    case "away": return qsTr("Away");
    case "busy": return qsTr("Busy");
    case "onthephone": return qsTr("On the phone");
    case "ringing": return qsTr("Ringing");
    case "offline": return qsTr("Offline");
    case "unknown": return qsTr("Unknown");
    default: return "";
    }
}

function statusColor(kind) {
    switch (kind) {
    case "online": return "#27ae60";
    case "local": return "#3daee9";
    case "connecting": return "#f39c12";
    case "error": return "#da4453";
    default: return "#7f8c8d";
    }
}

function initials(name) {
    const parts = (name || "").trim().split(/\s+/).filter(p => p.length);
    if (!parts.length)
        return "#";
    if (parts.length === 1)
        return parts[0].substring(0, 1).toUpperCase();
    return (parts[0][0] + parts[parts.length - 1][0]).toUpperCase();
}

function parse(json, fallback) {
    try {
        return JSON.parse(json);
    } catch (e) {
        return fallback;
    }
}

function matches(item, filter) {
    if (!filter)
        return true;
    const f = filter.toLowerCase();
    return (item.name || "").toLowerCase().indexOf(f) >= 0 || (item.number || "").toLowerCase().indexOf(f) >= 0;
}
