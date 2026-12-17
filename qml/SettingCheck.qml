import QtQuick
import QtQuick.Controls

CheckBox {
    required property string key
    /// Checked means the setting is false (for "disable…" settings shown as "show…").
    property bool inverted: false
    function load(s) { checked = !!s[key] !== inverted; }
    function store(s) { s[key] = checked !== inverted; }
}
