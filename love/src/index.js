// mig love: keeps two people's love pages together, on every phone, browser and computer of theirs.
//
// It holds three kinds of boxes, one Durable Object each, and reads none of what is in them: all
// is sealed on the devices (see src/together.rs and page.html), with keys that never come here.
//   /a/<id>  an account: what it remembers (who it is joined with), for whoever shows the proof of its
//            password or of its recovery code
//   /i/<id>  an invitation: opened by one account only, gone after a week
//   /l/<id>  a love room: the day and the days to remember (one text), the last kisses and words,
//            the last pictures (each asked for by its number: { get })
// Everything is asked over a WebSocket, as JSON. A phone that only looks for news (Love.kt) reads
// /l/<id> with a GET. This is a Worker of its own, not a part of relay/: the pages other people's
// computers serve through the relay must not share a browser's storage with this one.

import PAGE from "./page.html";

const PATH = /^\/([ail])\/([0-9a-f]{24})$/;
const KEEP = 200; // messages in a room
const PICS = 20; // ... pictures of them
const PIC = 1_800_100; // the most of one: 900 KB, sealed, in hex (a row holds 2 MB; src/pyart.rs)
const WEEK = 7 * 864e5;

const RULES =
  "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; connect-src 'self' ws: wss:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

export default {
  async fetch(req, env) {
    const path = new URL(req.url).pathname;
    const m = path.match(PATH);
    if (m) return env.BOX.get(env.BOX.idFromName(m[1] + m[2])).fetch(req);
    if (path !== "/") return new Response("not here\n", { status: 404 });
    // in Vietnamese in Vietnam, else in English (where Cloudflare does not say: as the browser asks)
    const land = req.cf?.country || (/^vi/i.test(req.headers.get("accept-language") || "") ? "VN" : "");
    return new Response(land === "VN" ? PAGE : PAGE.replace('<html lang="vi">', '<html lang="en">'), {
      headers: {
        "content-type": "text/html; charset=utf-8",
        "cache-control": "no-cache",
        "referrer-policy": "no-referrer",
        "x-content-type-options": "nosniff",
        "content-security-policy": RULES,
      },
    });
  },
};

const hex = (s, n) => typeof s === "string" && s.length === n && /^[0-9a-f]+$/.test(s);
const sealed = (s, most) => typeof s === "string" && s.length >= 56 && s.length <= most && /^[0-9a-f]+$/.test(s);
const sum = async (s) => [...new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(s)))].map((b) => b.toString(16).padStart(2, "0")).join("");
const say = (ws, o) => {
  try {
    ws.send(JSON.stringify(o));
  } catch {}
};

export class Box {
  constructor(ctx) {
    this.ctx = ctx;
    this.store = ctx.storage;
    this.sql = ctx.storage.sql;
    this.from = 0;
    this.count = 0;
    // keepalives are answered without waking the object
    ctx.setWebSocketAutoResponse(new WebSocketRequestResponsePair("ping", "pong"));
  }

  async fetch(req) {
    const url = new URL(req.url);
    const kind = url.pathname[1];
    const live = (req.headers.get("upgrade") || "").toLowerCase() === "websocket";
    if (kind !== "l") {
      if (!live) return new Response("websocket only", { status: 426 });
      return this.accept(kind);
    }
    // the first proof seen owns the room (it comes from the same code as the key)
    const t = url.searchParams.get("t");
    if (!hex(t, 24)) return new Response("no", { status: 403 });
    const own = await this.store.get("t");
    if (own && own !== t) return new Response("no", { status: 403 });
    if (!own) {
      if (!live) return new Response("no", { status: 404 });
      await this.store.put("t", t);
      this.sql.exec("CREATE TABLE IF NOT EXISTS m (n INTEGER PRIMARY KEY AUTOINCREMENT, i TEXT UNIQUE, m TEXT)");
    }
    // (here, not above: rooms from before there were pictures)
    this.sql.exec("CREATE TABLE IF NOT EXISTS p (n INTEGER PRIMARY KEY, p TEXT)");
    const hello = await this.hello(Math.max(0, parseInt(url.searchParams.get("after")) || 0));
    if (!live) return Response.json(hello, { headers: { "cache-control": "no-store" } });
    if (this.ctx.getWebSockets().length >= 20) return new Response("full", { status: 429 });
    return this.accept(kind, hello);
  }

  accept(kind, hello) {
    const [client, server] = Object.values(new WebSocketPair());
    this.ctx.acceptWebSocket(server, [kind]);
    if (hello) say(server, hello);
    return new Response(null, { status: 101, webSocket: client });
  }

  async webSocketMessage(ws, text) {
    const now = Date.now();
    if (now - this.from > 10_000) [this.from, this.count] = [now, 0];
    const kind = this.ctx.getTags(ws)[0];
    // (a picture counts as a dozen messages, or fifty)
    this.count += typeof text === "string" ? 1 + (text.length >> 15) : 0;
    if (typeof text !== "string" || text.length > (kind === "l" ? PIC + 5000 : 40_000) || this.count > 200) return ws.close(1008, "too much");
    let q;
    try {
      q = JSON.parse(text);
    } catch {}
    if (!q || typeof q !== "object") return;
    const answer = await (kind === "a" ? this.account(q) : kind === "i" ? this.invitation(q) : this.room(q));
    if (answer) say(ws, answer);
  }

  webSocketClose(ws) {
    try {
      ws.close(1000);
    } catch {}
  }

  // ---- an account: { auth } reads it, with { box, v } it is kept anew. { rec }, the recovery code's
  // proof, is as good, and gets "key" too: the box's key, sealed with that code. A new account
  // { make, box, auth, rec, key } brings its locks, a new password { box, v, set: { auth, rec, key } }
  //
  // { box, v, aid: { rec, key } } leaves a way back with the one it is joined with: that code's proof
  // reads only "aid" (what is sealed with it), and is good for one new password. { aid: null } ends it.
  // { auth, gone } deletes the account; its name is free again.

  async account(q) {
    const to = q.make ? q : q.set;
    if (!hex(q.auth ?? q.rec, 64) || (q.box !== undefined && !sealed(q.box, 4000))) return { no: "bad" };
    if (to && !(q.box && hex(to.auth, 64) && hex(to.rec, 64) && sealed(to.key, 300))) return { no: "bad" };
    if (q.aid && !(hex(q.aid.rec, 64) && sealed(q.aid.key, 400))) return { no: "bad" };
    // (before anything is read: other messages may come in while this is worked out)
    const hash = await sum(q.auth ?? q.rec);
    const locks = to && { hash: await sum(to.auth), rec: await sum(to.rec), key: to.key };
    const aid = q.aid && { rec: await sum(q.aid.rec), key: q.aid.key };
    const a = await this.store.get("a");
    if (q.make) {
      if (a) return { no: "taken" };
      await this.store.put("a", { ...locks, box: q.box, v: 1 });
      return { box: q.box, v: 1 };
    }
    if (!a) return { no: "name" };
    // ten wrong passwords in a row: from then on one try a minute
    const w = (await this.store.get("w")) || { n: 0, at: 0 };
    if (w.n >= 10 && Date.now() - w.at < 60_000) return { no: "wait" };
    const by = q.auth !== undefined ? a.hash === hash && "auth" : a.rec === hash ? "rec" : a.aid?.rec === hash && "aid";
    if (!by) {
      await this.store.put("w", { n: w.n + 1, at: Date.now() });
      return { no: "pass" };
    }
    if (w.n) await this.store.delete("w");
    // (only the password's own proof: it can not be undone)
    if (q.gone) {
      if (by !== "auth") return { no: "bad" };
      await this.store.deleteAll();
      return { gone: 1 };
    }
    if (q.box === undefined) return by === "aid" ? { aid: a.aid.key, v: a.v } : { box: a.box, v: a.v, ...(by === "rec" && { key: a.key }) };
    if (by === "aid" && !locks) return { no: "bad" };
    // (another device kept something meanwhile)
    if (q.v !== a.v) return { no: "old", v: a.v };
    // (a new password: every code from before is out, the other one's too)
    const next = { ...(locks || a), box: q.box, v: a.v + 1 };
    if (aid) next.aid = aid;
    else if (q.aid === null) delete next.aid;
    await this.store.put("a", next);
    return { box: q.box, v: next.v };
  }

  // ---- an invitation: { put } makes it, { take: account } opens it (that account may again)

  async invitation(q) {
    const b = await this.store.get("b");
    if (q.put) {
      if (b || !sealed(q.put, 1000)) return { no: "bad" };
      await this.store.put("b", { m: q.put });
      await this.store.setAlarm(Date.now() + WEEK);
      return { ok: 1 };
    }
    if (!b || !hex(q.take, 24) || (b.by && b.by !== q.take)) return { no: "gone" };
    if (!b.by) await this.store.put("b", { ...b, by: q.take });
    return { m: b.m };
  }

  async alarm() {
    await this.store.deleteAll();
  }

  // ---- a love room. (shortcut: rooms and accounts no one uses stay; clear by age once space is short)

  async hello(after) {
    if (await this.store.get("end")) return { end: 1 };
    const [d, v] = (await this.store.get("d")) || [null, 0];
    // (pics: this server takes pictures)
    return { d, v, pics: PICS, old: [...this.sql.exec("SELECT n, i, m FROM m WHERE n > ? ORDER BY n", after).raw()] };
  }

  all(o) {
    for (const ws of this.ctx.getWebSockets()) say(ws, o);
  }

  // { d, v }: the day and the days, changed from version v; { i, m }: a kiss, with p: its picture;
  // { get: n }: the picture of message n; { end }: parted
  async room(q) {
    if (await this.store.get("end")) return { end: 1 };
    if (q.end) {
      this.sql.exec("DELETE FROM m");
      this.sql.exec("DELETE FROM p");
      await this.store.delete("d");
      await this.store.put("end", 1);
      this.all({ end: 1 });
      return;
    }
    if (sealed(q.d, 32_000)) {
      const [d, v] = (await this.store.get("d")) || [null, 0];
      if (q.v !== v) return { d, v };
      await this.store.put("d", [q.d, v + 1]);
      this.all({ d: q.d, v: v + 1 });
      return;
    }
    if (Number.isSafeInteger(q.get)) return { n: q.get, p: [...this.sql.exec("SELECT p FROM p WHERE n = ?", q.get).raw()][0]?.[0] ?? null };
    if (sealed(q.m, 4000) && hex(q.i, 12) && (q.p === undefined || sealed(q.p, PIC))) {
      // (sent again because the answer was lost: once is enough)
      const had = [...this.sql.exec("SELECT n, i, m FROM m WHERE i = ?", q.i).raw()];
      if (had.length) return { old: had };
      const old = [...this.sql.exec("INSERT INTO m (i, m) VALUES (?, ?) RETURNING n, i, m", q.i, q.m).raw()];
      this.sql.exec("DELETE FROM m WHERE n <= ?", old[0][0] - KEEP);
      if (q.p) {
        this.sql.exec("INSERT INTO p (n, p) VALUES (?, ?)", old[0][0], q.p);
        this.sql.exec("DELETE FROM p WHERE n NOT IN (SELECT n FROM p ORDER BY n DESC LIMIT ?)", PICS);
      }
      this.all({ old });
    }
  }
}
