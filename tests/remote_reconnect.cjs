// Run with node tests/remote_reconnect.cjs. No live network or pairing key.
const vm = require("node:vm");
const assert = require("node:assert/strict");
const html = require("node:fs").readFileSync(require.resolve("../src/remote_page.html"), "utf8");
new vm.Script(html.split("<script>")[1].split("</script>")[0]);
const source = html.slice(html.indexOf("// Single live socket."), html.indexOf('document.querySelectorAll("[data-k]'));
let now = 100000, id = 0, tick;
const timers = new Map(), sockets = [], events = {}, st = {};
function advance(ms) {
    now += ms;
    for (const [key, {at, fn}] of timers) {
        if (at <= now) {
            timers.delete(key);
            fn();
        }
    }
}
class Socket {
    constructor() { sockets.push(this); this.readyState = 0; }
    open() { this.readyState = 1; this.onopen(); }
    close() { this.readyState = 3; }
    send(data) { if (JSON.parse(data).t === "ping") this.ping = JSON.parse(data).n; }
}
const addEventListener = (key, fn) => events[key] = fn;
vm.runInNewContext(source, {
    WebSocket: Socket, Date: {now: () => now}, NET: true, U: s => s,
    location: {host: "example.invalid"}, localStorage: {}, st,
    stt: {append() {}}, L: {off: "offline", net: "network"},
    document: {addEventListener, createElement: () => ({})}, window: {addEventListener},
    setInterval(fn) { tick = fn; },
    setTimeout(fn, ms) { timers.set(++id, {at: now + ms, fn}); return id; },
    clearTimeout(key) { timers.delete(key); },
});
assert.equal(sockets.length, 1);
const first = sockets[0];
first.open();
const stale = first.onclose;
first.onmessage({data: "pong"});
assert.notEqual(st.className, "st on");
advance(20000);
assert.equal(first.readyState, 3);
advance(800);
const second = sockets[1];
second.open();
advance(100);
second.onmessage({data: JSON.stringify({t: "pong", n: second.ping})});
stale();
assert.equal(st.className, "st on");
advance(21000);
tick();
assert.equal(second.readyState, 1);
advance(8000);
tick();
assert.equal(second.readyState, 3);
events.online();
events.visibilitychange();
advance(800);
assert.equal(sockets.length, 3);
advance(20000);
assert.equal(sockets[2].readyState, 3);
assert.equal(timers.size, 1);
console.log("OK: PC heartbeat, stale close, silent drop, resume, stalled handshake");
