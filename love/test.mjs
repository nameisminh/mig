// The love server's own rules. Start it on this computer (npx wrangler dev --port 8795), then: node test.mjs
import assert from "assert";
import { randomBytes } from "crypto";

const AT = "127.0.0.1:8795";
const id = (n = 12) => randomBytes(n).toString("hex");
const box = (n = 40) => randomBytes(n).toString("hex");

function open(path) {
  return new Promise((ok, no) => {
    const ws = new WebSocket(`ws://${AT}${path}`);
    const got = [], waits = [];
    ws.onmessage = (e) => (waits.length ? waits.shift()(JSON.parse(e.data)) : got.push(JSON.parse(e.data)));
    ws.next = () => (got.length ? Promise.resolve(got.shift()) : new Promise((r) => waits.push(r)));
    ws.none = async () => (await new Promise((r) => setTimeout(r, 150)), got.length === 0);
    ws.say = (o) => ws.send(typeof o === "string" ? o : JSON.stringify(o));
    ws.over = new Promise((r) => (ws.onclose = (e) => r(e.code)));
    ws.onopen = () => ok(ws);
    ws.onerror = () => no(new Error("refused"));
  });
}
async function ask(path, q) {
  const ws = await open(path);
  ws.say(q);
  const a = await ws.next();
  ws.close();
  return a;
}
const get = (path) => fetch(`http://${AT}${path}`);

async function accounts() {
  const at = `/a/${id()}`, auth = id(32), rec = id(32), key = box(), one = box(), two = box();
  assert.deepEqual(await ask(at, { auth }), { no: "name" });
  const whole = { auth, rec, key, make: 1, box: one };
  for (const bad of [{}, { auth: "x" }, { ...whole, box: undefined }, { ...whole, box: "zz" }, { ...whole, box: box(3000) }, { ...whole, rec: undefined }, { ...whole, key: "zz" }, { ...whole, key: box(200) }]) assert.deepEqual(await ask(at, bad), { no: "bad" });
  assert.deepEqual(await ask(at, whole), { box: one, v: 1 });
  assert.deepEqual(await ask(at, { ...whole, box: two }), { no: "taken" });
  assert.deepEqual(await ask(at, { auth }), { box: one, v: 1 });
  // kept anew only from the version it was read at
  assert.deepEqual(await ask(at, { auth, box: two, v: 1 }), { box: two, v: 2 });
  assert.deepEqual(await ask(at, { auth, box: one, v: 1 }), { no: "old", v: 2 });
  assert.deepEqual(await ask(at, { auth: id(32), box: one, v: 2 }), { no: "pass" });
  await Promise.all([recovery(), help()]);
  // a right one in between clears the count; ten wrong ones shut it, for the right one too
  for (let i = 0; i < 8; i++) assert.equal((await ask(at, { auth: id(32) })).no, "pass");
  assert.equal((await ask(at, { auth })).v, 2);
  for (let i = 0; i < 10; i++) assert.equal((await ask(at, { auth: id(32) })).no, "pass");
  assert.deepEqual(await ask(at, { auth }), { no: "wait" });
  assert.equal((await get(at)).status, 426);
}

async function recovery() {
  const at = `/a/${id()}`, auth = id(32), rec = id(32), key = box(), one = box(), two = box();
  await ask(at, { auth, rec, key, make: 1, box: one });
  // the recovery code opens it and gets the key; one is no good for the other
  assert.deepEqual(await ask(at, { rec }), { box: one, v: 1, key });
  for (const bad of [{ rec: auth }, { auth: rec }, { rec: id(32) }]) assert.deepEqual(await ask(at, bad), { no: "pass" });
  // a new password, the code kept: the old password is no good any more
  const set = { auth: id(32), rec, key: box() };
  for (const bad of [{ auth: set.auth }, { ...set, rec: "x" }, { ...set, key: undefined }]) assert.deepEqual(await ask(at, { rec, box: two, v: 1, set: bad }), { no: "bad" });
  assert.deepEqual(await ask(at, { rec, set }), { no: "bad" });
  assert.equal((await ask(at, { rec, box: two, v: 7, set })).no, "old");
  assert.deepEqual(await ask(at, { rec: id(32), box: two, v: 1, set }), { no: "pass" });
  assert.equal((await ask(at, { auth })).v, 1); // nothing of all that was kept
  assert.deepEqual(await ask(at, { rec, box: two, v: 1, set }), { box: two, v: 2 });
  assert.deepEqual(await ask(at, { auth }), { no: "pass" });
  assert.deepEqual(await ask(at, { rec }), { box: two, v: 2, key: set.key });
  // from a device signed in: another password, another code
  const next = { auth: id(32), rec: id(32), key: box() };
  assert.deepEqual(await ask(at, { auth: set.auth, box: one, v: 2, set: next }), { box: one, v: 3 });
  for (const old of [{ rec }, { auth: set.auth }]) assert.deepEqual(await ask(at, old), { no: "pass" });
  // what is kept later leaves the locks as they are
  assert.equal((await ask(at, { auth: next.auth, box: two, v: 3 })).v, 4);
  assert.deepEqual(await ask(at, { rec: next.rec }), { box: two, v: 4, key: next.key });
  // guessing codes counts as guessing passwords
  for (let i = 0; i < 10; i++) assert.equal((await ask(at, { rec: id(32) })).no, "pass");
  for (const right of [{ rec: next.rec }, { auth: next.auth }]) assert.deepEqual(await ask(at, right), { no: "wait" });
}

async function help() {
  const at = `/a/${id()}`, auth = id(32), rec = id(32), key = box(), one = box(), two = box(), aid = { rec: id(32), key: box() };
  await ask(at, { auth, rec, key, make: 1, box: one });
  assert.deepEqual(await ask(at, { rec: aid.rec }), { no: "pass" });
  for (const bad of [{ rec: aid.rec }, { rec: "x", key }, { rec: aid.rec, key: box(300) }, 7]) assert.deepEqual(await ask(at, { auth, box: one, v: 1, aid: bad }), { no: "bad" });
  assert.deepEqual(await ask(at, { auth, box: one, v: 1, aid }), { box: one, v: 2 });
  // the other one's code never shows the box or its key, and keeps nothing without a new password
  assert.deepEqual(await ask(at, { rec: aid.rec }), { aid: aid.key, v: 2 });
  assert.deepEqual(await ask(at, { rec: aid.rec, box: two, v: 2 }), { no: "bad" });
  assert.deepEqual(await ask(at, { auth: aid.rec }), { no: "pass" });
  const set = { auth: id(32), rec: id(32), key: box() };
  assert.deepEqual(await ask(at, { rec: aid.rec, box: two, v: 1, set }), { no: "old", v: 2 });
  // it stays when something else is kept, and is good once
  assert.equal((await ask(at, { auth, box: one, v: 2 })).v, 3);
  assert.deepEqual(await ask(at, { rec: aid.rec, box: two, v: 3, set }), { box: two, v: 4 });
  for (const old of [{ rec: aid.rec }, { rec }, { auth }]) assert.deepEqual(await ask(at, old), { no: "pass" });
  // parted, or another password: it is over
  for (const over of [{ aid: null }, { set: { ...set, key: box() } }]) {
    const { v } = await ask(at, { auth: set.auth });
    await ask(at, { auth: set.auth, box: two, v, aid });
    assert.equal((await ask(at, { rec: aid.rec })).aid, aid.key);
    await ask(at, { auth: set.auth, box: two, v: v + 1, ...over });
    assert.deepEqual(await ask(at, { rec: aid.rec }), { no: "pass" });
    assert.equal((await ask(at, { auth: set.auth })).v, v + 2);
  }
}

async function deleted() {
  const at = `/a/${id()}`, auth = id(32), rec = id(32), key = box(), one = box(), aid = { rec: id(32), key: box() };
  assert.deepEqual(await ask(at, { auth, gone: 1 }), { no: "name" });
  await ask(at, { auth, rec, key, make: 1, box: one });
  await ask(at, { auth, box: one, v: 1, aid });
  // neither a wrong password nor one of the codes does it
  assert.deepEqual(await ask(at, { auth: id(32), gone: 1 }), { no: "pass" });
  for (const code of [rec, aid.rec]) assert.deepEqual(await ask(at, { rec: code, gone: 1 }), { no: "bad" });
  assert.equal((await ask(at, { auth })).v, 2);
  assert.deepEqual(await ask(at, { auth, gone: 1 }), { gone: 1 });
  for (const old of [{ auth }, { rec }, { rec: aid.rec }, { auth, box: one, v: 2 }]) assert.deepEqual(await ask(at, old), { no: "name" });
  // the name is free: another one's now
  const next = { auth: id(32), rec: id(32), key: box() };
  assert.deepEqual(await ask(at, { ...next, make: 1, box: one }), { box: one, v: 1 });
  assert.deepEqual(await ask(at, { auth, gone: 1 }), { no: "pass" });
}

async function invitations() {
  const at = `/i/${id()}`, put = box(), me = id(), other = id();
  assert.deepEqual(await ask(at, { take: me }), { no: "gone" });
  assert.deepEqual(await ask(at, { put }), { ok: 1 });
  assert.deepEqual(await ask(at, { put: box() }), { no: "bad" });
  assert.deepEqual(await ask(at, { take: "nobody" }), { no: "gone" });
  assert.deepEqual(await ask(at, { take: me }), { m: put });
  assert.deepEqual(await ask(at, { take: other }), { no: "gone" });
  assert.deepEqual(await ask(at, { take: me }), { m: put }); // (the answer was lost: again)
}

async function rooms() {
  const room = `/l/${id()}`, t = id(), at = `${room}?t=${t}`;
  assert.equal((await get(at)).status, 404); // looking makes no room
  assert.equal((await get(room)).status, 403);
  const a = await open(at), b = await open(at);
  assert.deepEqual(await a.next(), { d: null, v: 0, pics: 20, old: [] });
  await b.next();
  assert.equal((await get(`${room}?t=${id()}`)).status, 403);
  await assert.rejects(open(`${room}?t=${id()}`));
  // the day: from the version it was changed at, else what is there now, to the one who asked
  const d1 = box(), d2 = box();
  a.say({ d: d1, v: 0 });
  assert.deepEqual([await a.next(), await b.next()], [{ d: d1, v: 1 }, { d: d1, v: 1 }]);
  b.say({ d: d2, v: 0 });
  assert.deepEqual(await b.next(), { d: d1, v: 1 });
  assert(await a.none());
  // a kiss goes to all, once, however often it is sent
  const i = id(6), m = box();
  a.say({ i, m });
  assert.deepEqual([await a.next(), await b.next()], [{ old: [[1, i, m]] }, { old: [[1, i, m]] }]);
  a.say({ i, m: box() });
  assert.deepEqual(await a.next(), { old: [[1, i, m]] });
  // nonsense: no answer, no harm
  for (const x of ["ping me", "[]", "null", "3", { i: "x", m }, { i: id(6), m: "<b>" }, { d: "?", v: 1 }]) b.say(x);
  assert((await b.none()) && (await a.none()));
  // only what is new; only the last 200 are kept
  for (let n = 0; n < 230; n++) {
    a.say({ i: id(6), m });
    await a.next();
    if (n % 150 === 149) await new Promise((r) => setTimeout(r, 10_100));
  }
  assert.equal((await (await get(`${at}&after=229`)).json()).old.length, 2);
  const all = (await (await get(at)).json()).old;
  assert.deepEqual([all.length, all[0][0], all.at(-1)[0]], [200, 32, 231]);
  // parted: both are told, and whoever comes later
  b.say({ end: 1 });
  let last;
  do last = await b.next(); while (!last.end);
  assert.deepEqual(await a.next(), { end: 1 });
  assert.deepEqual(await (await get(at)).json(), { end: 1 });
  a.say({ i: id(6), m });
  assert.deepEqual(await a.next(), { end: 1 });
  // too much at once: shown the door
  const c = await open(at);
  for (let n = 0; n < 210; n++) c.say("{}");
  assert.equal(await c.over, 1008);
}

async function pictures() {
  const at = `/l/${id()}?t=${id()}`, a = await open(at), b = await open(at);
  await Promise.all([a.next(), b.next()]);
  // the picture itself goes only to who asks for it, in full
  const i = id(6), m = box(), p = box(900_000);
  a.say({ i, m, p });
  assert.deepEqual([await a.next(), await b.next()], [{ old: [[1, i, m]] }, { old: [[1, i, m]] }]);
  b.say({ get: 1 });
  assert.deepEqual(await b.next(), { n: 1, p });
  assert(await a.none());
  // sent again: the first one stays; not a picture: nothing is kept
  a.say({ i, m, p: box() });
  await a.next();
  for (const bad of [box(900_100), "zz", null, 7]) a.say({ i: id(6), m, p: bad });
  assert(await a.none());
  // a message without one has none; the last twenty are kept
  for (let n = 2; n < 24; n++) {
    a.say({ i: id(6), m, ...(n > 2 && { p: box(n + 28) }) });
    await a.next();
  }
  for (const [n, some] of [[1, false], [2, false], [3, false], [4, true], [23, true], [99, false]]) {
    a.say({ get: n });
    assert.equal(!!(await a.next()).p, some, n);
  }
  assert.equal((await (await get(at)).text()).includes(p.slice(0, 80)), false);
  // more than that is too big for anything
  const c = await open(`/l/${id()}?t=${id()}`);
  c.say("x".repeat(1_810_000));
  assert.equal(await c.over, 1008);
  a.say({ end: 1 });
  while (!(await a.next()).end);
  a.say({ get: 23 });
  assert.deepEqual(await a.next(), { end: 1 });
}

async function page() {
  const r = await get("/");
  assert(r.status === 200 && r.headers.get("content-security-policy").startsWith("default-src 'none'") && /<html lang="(vi|en)">[^]*mig love/.test(await r.text()));
  for (const p of ["/x", "/a/", "/r/" + id(), "/a/" + id() + "/"]) assert.equal((await get(p)).status, 404, p);
}

await Promise.all([accounts(), deleted(), invitations(), rooms(), pictures(), page()]);
console.log("the love server keeps its rules");
process.exit();
