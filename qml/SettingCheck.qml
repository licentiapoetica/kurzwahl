import QtQuick
import QtQuick.Controls

CheckBox {
    required property string key
    function load(s) { checked = !!s[key]; }
    function store(s) { s[key] = checked; }
}
