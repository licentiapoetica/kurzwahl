import QtQuick
import "LcdFont.js" as Font

// An 84×48 dot-matrix LCD. `ops` is a list of drawing instructions in dot
// coordinates:
//   { t: "text", text, x, y, scale, align: "left" | "center" | "right" }
//   { t: "rect", x, y, w, h, fill }
//   { t: "icon", name, x, y }
//   { t: "bars", x, y, filled, mirror }   // the stepped signal / battery column
Canvas {
    id: lcd
    property var ops: []
    property color ink: "#1f2a19"
    property color paper: "#a9bf8f"
    // false: dots stretch to fill the whole panel (taller dots, as on some phones).
    property bool squareDots: true
    readonly property int cols: 84
    readonly property int rows: 48

    onOpsChanged: requestPaint()
    onWidthChanged: requestPaint()
    onHeightChanged: requestPaint()

    onPaint: {
        const ctx = getContext("2d");
        ctx.reset();
        ctx.fillStyle = paper;
        ctx.fillRect(0, 0, width, height);

        const lit = new Uint8Array(cols * rows);
        const plot = (x, y) => {
            x = Math.round(x);
            y = Math.round(y);
            if (x >= 0 && y >= 0 && x < cols && y < rows)
                lit[y * cols + x] = 1;
        };
        for (const op of ops)
            render(op, plot);

        const fit = Math.min(width / cols, height / rows);
        const dx = squareDots ? fit : width / cols;
        const dy = squareDots ? fit : height / rows;
        const ox = (width - dx * cols) / 2;
        const oy = (height - dy * rows) / 2;
        // The faint gap between LCD dots.
        const sw = dx * 0.88;
        const sh = dy * 0.88;
        // Unlit dots show faintly, like on a real panel.
        ctx.fillStyle = Qt.rgba(ink.r, ink.g, ink.b, 0.045);
        for (let y = 0; y < rows; y++)
            for (let x = 0; x < cols; x++)
                if (!lit[y * cols + x])
                    ctx.fillRect(ox + x * dx, oy + y * dy, sw, sh);
        ctx.fillStyle = ink;
        for (let y = 0; y < rows; y++)
            for (let x = 0; x < cols; x++)
                if (lit[y * cols + x])
                    ctx.fillRect(ox + x * dx, oy + y * dy, sw, sh);
    }

    function render(op, plot) {
        switch (op.t) {
        case "text": {
            const scale = op.scale || 1;
            const w = Font.width(op.text, scale);
            const x = op.align === "center" ? Math.round(op.x - w / 2) : op.align === "right" ? op.x - w : op.x;
            Font.draw(op.text, x, op.y, scale, plot);
            break;
        }
        case "rect":
            for (let y = op.y; y < op.y + op.h; y++)
                for (let x = op.x; x < op.x + op.w; x++)
                    if (op.fill || y === op.y || y === op.y + op.h - 1 || x === op.x || x === op.x + op.w - 1)
                        plot(x, y);
            break;
        case "icon":
            Font.drawIcon(op.name, op.x, op.y, plot);
            break;
        case "bars":
            // Four bars, widest at the top; `filled` counts from the bottom.
            for (let i = 0; i < 4; i++) {
                const w = 2 + (3 - i);
                const y = op.y + i * 6;
                if (4 - i > op.filled)
                    continue;
                for (let yy = y; yy < y + 4; yy++)
                    for (let xx = 0; xx < w; xx++)
                        plot(op.mirror ? op.x - xx : op.x + xx, yy);
            }
            break;
        }
    }
}
