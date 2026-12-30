import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io
import Quickshell.Wayland

ShellRoot {
    id: root
    property string phase: ""
    property real level: 0
    property bool heardAudio: false
    property bool micDelayed: false

    FileView {
        id: phaseFile
        path: Quickshell.env("BOLI_OVERLAY_PHASE")
        watchChanges: true
        preload: true
        printErrors: false
        onFileChanged: reload()
        onLoaded: root.phase = text().trim()
        onLoadFailed: Qt.quit()
    }

    FileView {
        id: meter
        path: root.phase === "starting" ? Quickshell.env("BOLI_OVERLAY_METER") : ""
        watchChanges: true
        preload: true
        printErrors: false
        onFileChanged: reload()
        onLoaded: {
            const key = "lavfi.astats.Overall.RMS_level=";
            const data = text();
            const start = data.lastIndexOf(key);
            const end = data.indexOf("\n", start);
            if (start < 0 || end < 0)
                return;
            const db = Number(data.slice(start + key.length, end));
            root.heardAudio = true;
            root.level = isFinite(db) ? Math.max(0, Math.min(1, (db + 55) / 45)) : 0;
            meterTimeout.restart();
        }
    }

    Timer {
        id: meterTimeout
        interval: 800
        onTriggered: root.level = 0
    }

    Timer {
        interval: 3000
        running: root.phase === "starting" && !root.heardAudio
        onTriggered: root.micDelayed = true
    }

    // A crashed controller must not leave the overlay on screen indefinitely.
    Timer {
        interval: 180000
        running: true
        onTriggered: Qt.quit()
    }

    PanelWindow {
        visible: root.phase !== ""
        screen: Hyprland.focusedMonitor?.screen ?? Quickshell.screens[0]
        anchors.bottom: true
        margins.bottom: 36
        implicitWidth: 238
        implicitHeight: 52
        color: "transparent"
        exclusionMode: ExclusionMode.Ignore
        mask: Region {}
        WlrLayershell.namespace: "boli-listening"
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.None

        Rectangle {
            anchors.fill: parent
            radius: height / 2
            color: "#191d23"
            border.color: "#49515e"
        }

        Row {
            anchors.centerIn: parent
            spacing: 12

            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                width: 8
                height: 8
                radius: 4
                color: root.phase === "transcribing" ? "#f4bf75"
                     : root.heardAudio ? "#8ce1b9" : "#a0aab7"
            }

            Text {
                anchors.verticalCenter: parent.verticalCenter
                width: 114
                color: "#f4f6f8"
                font.pixelSize: 14
                font.weight: Font.DemiBold
                text: root.phase === "transcribing" ? qsTr("Transcribing…")
                    : root.heardAudio ? qsTr("Listening")
                    : root.micDelayed ? qsTr("No mic signal") : qsTr("Opening mic…")
            }

            Row {
                anchors.verticalCenter: parent.verticalCenter
                spacing: 3

                Repeater {
                    model: 9
                    Rectangle {
                        required property int index
                        anchors.verticalCenter: parent.verticalCenter
                        width: 3
                        height: 6 + (4 - Math.abs(index - 4)) * 4
                        radius: 1.5
                        color: root.phase === "starting"
                            && root.level * 9 > Math.abs(index - 4) * 2
                            ? "#8ce1b9" : "#414956"
                    }
                }
            }
        }
    }
}
