import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

SpinBox {
    required property string key
    editable: true
    Layout.fillWidth: true
    function load(s) { value = s[key] || 0; }
    function store(s) { s[key] = value; }
}
