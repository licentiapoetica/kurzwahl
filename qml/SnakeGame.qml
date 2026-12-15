import QtQuick
import QtCore

// The retro skin's hidden game: dial *#76253*# (S-N-A-K-E on the keypad).
// A snake on the 84×48 LCD: 2 / 4 / 6 / 8 (or the arrow keys) steer, the Navi
// key pauses and restarts, C leaves. `ops()` returns LCD drawing instructions.
Item {
    id: game
    visible: false

    property bool active: false
    property bool paused: false
    property bool over: false
    // Set while a call is on screen, or the phone can't be seen: the game waits.
    property bool suspended: false
    property int score: 0
    readonly property int best: store.best

    // The field: 27×12 cells of 3×3 dots inside a frame below the score line.
    readonly property int cols: 27
    readonly property int rows: 12
    readonly property int fieldX: 1
    readonly property int fieldY: 10
    property var body: []      // cells, head first
    property var food: ({ x: 0, y: 0 })
    property int dir: 0        // 0 right, 1 down, 2 left, 3 up
    property var turns: []     // queued turns, so quick double taps aren't lost
    property int grow: 0

    readonly property var dx: [1, 0, -1, 0]
    readonly property var dy: [0, 1, 0, -1]

    Settings {
        id: store
        category: "RetroGame"
        property int best: 0
    }

    Timer {
        interval: Math.max(70, 170 - game.score * 3)
        repeat: true
        running: game.active && !game.paused && !game.over && !game.suspended
        onTriggered: game.step()
    }

    onSuspendedChanged: if (suspended && active && !over) paused = true

    function start() {
        const y = Math.floor(rows / 2);
        const b = [];
        for (let i = 0; i < 5; i++)
            b.push({ x: 9 - i, y: y });
        body = b;
        dir = 0;
        turns = [];
        grow = 0;
        score = 0;
        over = false;
        paused = false;
        placeFood();
        active = true;
    }

    function quit() {
        active = false;
        paused = false;
        over = false;
    }

    function occupied(x, y) {
        return body.some(c => c.x === x && c.y === y);
    }

    function placeFood() {
        const free = [];
        for (let y = 0; y < rows; y++)
            for (let x = 0; x < cols; x++)
                if (!occupied(x, y))
                    free.push({ x: x, y: y });
        if (free.length)
            food = free[Math.floor(Math.random() * free.length)];
    }

    function turn(d) {
        const last = turns.length ? turns[turns.length - 1] : dir;
        if (d === last || (d + 2) % 4 === last || turns.length >= 3)
            return;
        turns = turns.concat([d]);
    }

    // A keypad digit; true when the game used it.
    function key(k) {
        const d = { "6": 0, "8": 1, "4": 2, "2": 3 }[k];
        if (d === undefined || paused || over)
            return false;
        turn(d);
        return true;
    }

    function navi() {
        if (over)
            start();
        else
            paused = !paused;
    }

    function step() {
        if (turns.length) {
            dir = turns[0];
            turns = turns.slice(1);
        }
        const head = { x: body[0].x + dx[dir], y: body[0].y + dy[dir] };
        const eats = head.x === food.x && head.y === food.y;
        // The tail moves away this step unless the snake is growing.
        const rest = grow > 0 || eats ? body : body.slice(0, -1);
        if (head.x < 0 || head.y < 0 || head.x >= cols || head.y >= rows
                || rest.some(c => c.x === head.x && c.y === head.y)) {
            over = true;
            if (score > store.best)
                store.best = score;
            return;
        }
        let b = [head].concat(body);
        if (eats) {
            score += 1;
            grow += 2;
        }
        if (grow > 0 && !eats)
            grow -= 1;
        else if (!eats)
            b = b.slice(0, -1);
        body = b;
        if (eats)
            placeFood();
    }

    // ---- drawing ----------------------------------------------------------

    function text(t, y, x, align) {
        return { t: "text", text: t, x: x === undefined ? 42 : x, y: y, scale: 1, align: align || "center" };
    }

    function dot(x, y, w, h) {
        return { t: "rect", x: x, y: y, w: w, h: h, fill: true };
    }

    function ops() {
        if (over)
            return [text(qsTr("Game over"), 4), text(qsTr("Score %1").arg(score), 16),
                    text(qsTr("Best %1").arg(best), 26), text(qsTr("Again"), 41)];
        if (paused)
            return [text(qsTr("Paused"), 10), text(qsTr("Score %1").arg(score), 22), text(qsTr("Go on"), 41)];

        const o = [text(String(score), 0, 1, "left"),
                   text(qsTr("Best %1").arg(best), 0, 83, "right"),
                   { t: "rect", x: 0, y: fieldY - 1, w: 84, h: 39, fill: false }];
        // Each segment is 2×2 dots, joined to the next one by a bridge.
        for (let i = 0; i < body.length; i++) {
            const c = body[i];
            const px = fieldX + c.x * 3;
            const py = fieldY + c.y * 3;
            o.push(dot(px, py, 2, 2));
            const n = body[i + 1];
            if (!n)
                continue;
            if (n.y === c.y)
                o.push(dot(fieldX + Math.min(c.x, n.x) * 3 + 2, py, 1, 2));
            else
                o.push(dot(px, fieldY + Math.min(c.y, n.y) * 3 + 2, 2, 1));
        }
        // Food: a small diamond.
        const fx = fieldX + food.x * 3;
        const fy = fieldY + food.y * 3;
        o.push(dot(fx + 1, fy, 1, 1), dot(fx, fy + 1, 1, 1), dot(fx + 2, fy + 1, 1, 1), dot(fx + 1, fy + 2, 1, 1));
        return o;
    }
}
