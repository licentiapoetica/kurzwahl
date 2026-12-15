import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// `values` are stored, `model` holds the labels shown.
ComboBox {
    required property string key
    required property var values
    Layout.fillWidth: true
    function load(s) { currentIndex = Math.max(0, values.indexOf(s[key])); }
    function store(s) { s[key] = values[currentIndex]; }
}
