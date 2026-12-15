import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

TextField {
    required property string key
    Layout.fillWidth: true
    selectByMouse: true
    function load(s) { text = s[key] !== undefined ? String(s[key]) : ""; }
    function store(s) { s[key] = text.trim(); }
}
