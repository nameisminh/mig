// mig relay: lets the phone reach the computer from any network.
//
// The computer (mig) keeps one WebSocket open to /h/<room>; the phone opens
// https://<this worker>/r/<room>/?k=<key>. Every phone request is passed down that WebSocket to
// mig, which answers it from its own phone server, so the key check and everything else stays
// on the computer. One Durable Object per room holds the connections.
//
// Frames between the worker and mig: [type u8][connection id u32, big endian][payload].

const OPEN = 1; // worker -> mig: an HTTP request head (raw HTTP/1.1 text)
const DATA = 2; // both ways: request body / response bytes
const WSOPEN = 4; // worker -> mig: a phone WebSocket opened (payload: path and query)
const WSMSG = 5; // both ways: one WebSocket text message
const CLOSE = 6; // both ways: that connection is over
const ACK = 7; // worker -> mig: one DATA frame went out to the phone (flow control)

const ROOM = /^\/(h|r)\/([0-9a-f]{24})(\/.*)?$/;
const CHUNK = 64 * 1024;

export default {
  async fetch(req, env) {
    const m = new URL(req.url).pathname.match(ROOM);
    if (!m) return new Response("mig relay\n", { headers: { "content-type": "text/plain" } });
    return env.ROOM.get(env.ROOM.idFromName(m[2])).fetch(req);
  },
};

function frame(type, cid, payload) {
  const body =
    payload == null ? new Uint8Array(0) : typeof payload === "string" ? new TextEncoder().encode(payload) : payload;
  const out = new Uint8Array(5 + body.length);
  out[0] = type;
  new DataView(out.buffer).setUint32(1, cid);
  out.set(body, 5);
  return out;
}

function headEnd(b) {
  for (let i = 3; i < b.length; i++) if (b[i] === 10 && b[i - 1] === 13 && b[i - 2] === 10 && b[i - 3] === 13) return i - 3;
  return -1;
}

const OFFLINE = `<!doctype html><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1">
<title>mig</title>
<body style="background:#000;color:#fff;font:16px system-ui;display:grid;place-items:center;height:90vh;text-align:center">
<div><div style="font-size:42px">💤</div><p><b>Máy tính đang offline</b><br>The computer is offline</p>
<p style="opacity:.55;font-size:14px">Bật mig trên máy tính · tự thử lại sau 5 giây</p></div>
<script>setTimeout(()=>location.reload(),5000)</script>`; // (a refresh by meta does nothing for an address with a # in it)

export class Room {
  constructor(ctx) {
    this.ctx = ctx;
    // HTTP requests waiting on mig: cid -> { buf, resolve, writer, chain, timer }
    this.http = new Map();
    // keepalives from both sides are answered without waking the object
    ctx.setWebSocketAutoResponse(new WebSocketRequestResponsePair("ping", "pong"));
  }

  host() {
    return this.ctx.getWebSockets("host")[0];
  }

  send(type, cid, payload) {
    const h = this.host();
    if (!h) return false;
    try {
      h.send(frame(type, cid, payload));
      return true;
    } catch {
      return false;
    }
  }

  newCid() {
    for (;;) {
      const c = crypto.getRandomValues(new Uint32Array(1))[0];
      if (c && !this.http.has(c) && !this.ctx.getWebSockets("p" + c).length) return c;
    }
  }

  phones() {
    return this.ctx.getWebSockets().filter((w) => !this.ctx.getTags(w).includes("host"));
  }

  async fetch(req) {
    const url = new URL(req.url);
    const [, kind, room, rest] = url.pathname.match(ROOM);
    const upgrade = (req.headers.get("upgrade") || "").toLowerCase() === "websocket";

    if (kind === "h") {
      // mig itself; the first secret seen owns the room
      if (!upgrade) return new Response("websocket only", { status: 426 });
      const s = url.searchParams.get("s") || "";
      if (!/^[0-9a-f]{24,64}$/.test(s)) return new Response("bad secret", { status: 403 });
      const saved = await this.ctx.storage.get("s");
      if (saved && saved !== s) return new Response("forbidden", { status: 403 });
      if (!saved) await this.ctx.storage.put("s", s);
      // a new connection from mig replaces the old one; phones reconnect through it
      for (const old of this.ctx.getWebSockets("host")) try { old.close(1012, "replaced"); } catch {}
      for (const p of this.phones()) try { p.close(1012, "computer reconnected"); } catch {}
      for (const cid of [...this.http.keys()]) this.fail(cid, 502);
      const [client, server] = Object.values(new WebSocketPair());
      this.ctx.acceptWebSocket(server, ["host"]);
      return new Response(null, { status: 101, webSocket: client });
    }

    if (rest === undefined) return Response.redirect(`${url.origin}/r/${room}/${url.search}`, 302);
    const path = rest + url.search;

    if (upgrade) {
      if (!this.host()) return new Response("offline", { status: 503 });
      const cid = this.newCid();
      const [client, server] = Object.values(new WebSocketPair());
      this.ctx.acceptWebSocket(server, ["p" + cid]);
      server.serializeAttachment({ cid });
      this.send(WSOPEN, cid, path);
      return new Response(null, { status: 101, webSocket: client });
    }

    if (!this.host()) {
      return new Response(OFFLINE, { status: 503, headers: { "content-type": "text/html; charset=utf-8", "cache-control": "no-store" } });
    }
    const cid = this.newCid();
    let body = null;
    let len = req.headers.get("content-length");
    if (req.body && len == null) {
      body = new Uint8Array(await req.arrayBuffer());
      len = body.length;
    }
    // Range: the phone's video player asks for parts of a file to jump around
    const range = req.headers.get("range");
    const head =
      `${req.method} ${path} HTTP/1.1\r\nHost: relay\r\nContent-Length: ${+len || 0}\r\n` +
      (range ? `Range: ${range}\r\n` : "") +
      "\r\n";
    const res = new Promise((resolve) =>
      this.http.set(cid, {
        buf: new Uint8Array(0),
        resolve,
        writer: null,
        chain: Promise.resolve(),
        method: req.method,
        // the computer may wait up to a minute for a yes on the island (/ask)
        timer: setTimeout(() => this.fail(cid, 504), 90_000),
      }),
    );
    this.send(OPEN, cid, head);
    const pump = (b) => {
      for (let i = 0; i < b.length; i += CHUNK) if (!this.send(DATA, cid, b.subarray(i, i + CHUNK))) return false;
      return true;
    };
    if (body) pump(body);
    else if (req.body) {
      const r = req.body.getReader();
      for (;;) {
        const { done, value } = await r.read();
        if (done || !this.http.has(cid) || !pump(value)) break;
      }
    }
    return res;
  }

  // response bytes from mig: the head first, then the body streamed to the phone
  data(cid, bytes) {
    const h = this.http.get(cid);
    if (!h) return;
    let body = bytes;
    if (!h.writer) {
      const all = new Uint8Array(h.buf.length + bytes.length);
      all.set(h.buf);
      all.set(bytes, h.buf.length);
      const end = headEnd(all);
      if (end < 0) {
        h.buf = all;
        this.send(ACK, cid);
        if (all.length > 65536) this.fail(cid, 502);
        return;
      }
      const [first, ...lines] = new TextDecoder().decode(all.subarray(0, end)).split("\r\n");
      const status = +first.split(" ")[1] || 502;
      const headers = new Headers();
      for (const l of lines) {
        const j = l.indexOf(":");
        const k = l.slice(0, j).trim().toLowerCase();
        if (j > 0 && k !== "connection") headers.append(k, l.slice(j + 1).trim());
      }
      const n = +headers.get("content-length");
      const empty = status === 204 || status === 304 || h.method === "HEAD";
      // a fixed length keeps Content-Length, so the phone shows download progress
      const ts = !empty && headers.has("content-length") ? new FixedLengthStream(n) : new TransformStream();
      h.writer = ts.writable.getWriter();
      h.left = !empty && headers.has("content-length") ? n : null;
      clearTimeout(h.timer);
      h.resolve(new Response(empty ? null : ts.readable, { status, headers }));
      if (empty) h.writer.close().catch(() => {});
      body = all.slice(end + 4);
    }
    h.chain = h.chain
      .then(async () => {
        if (body.length) {
          await h.writer.ready;
          await h.writer.write(body);
          if (h.left != null) h.left -= body.length;
        }
      })
      .then(
        () => this.send(ACK, cid),
        () => this.fail(cid, 499),
      );
  }

  // mig finished the response
  end(cid) {
    const h = this.http.get(cid);
    if (!h) return;
    if (!h.writer) return this.fail(cid, 502);
    this.http.delete(cid);
    // a short answer (the computer cut it off) must not end as a whole one
    h.chain = h.chain.then(() => (h.left > 0 ? h.writer.abort() : h.writer.close())).catch(() => {});
  }

  fail(cid, status) {
    const h = this.http.get(cid);
    if (!h) return;
    this.http.delete(cid);
    clearTimeout(h.timer);
    if (!h.writer) h.resolve(new Response(status === 504 ? "timeout" : "computer offline", { status }));
    else h.writer.abort().catch(() => {});
    this.send(CLOSE, cid);
  }

  webSocketMessage(ws, msg) {
    if (this.ctx.getTags(ws).includes("host")) {
      if (typeof msg === "string") return;
      const b = new Uint8Array(msg);
      if (b.length < 5) return;
      const type = b[0];
      const cid = new DataView(b.buffer, b.byteOffset).getUint32(1);
      const body = b.subarray(5);
      if (type === DATA) this.data(cid, body);
      else if (type === WSMSG) {
        const text = new TextDecoder().decode(body);
        for (const p of this.ctx.getWebSockets("p" + cid)) try { p.send(text); } catch {}
      } else if (type === CLOSE) {
        this.end(cid);
        for (const p of this.ctx.getWebSockets("p" + cid)) try { p.close(1000, "closed"); } catch {}
      }
      return;
    }
    const cid = ws.deserializeAttachment()?.cid;
    if (!cid) return;
    if (!this.send(WSMSG, cid, typeof msg === "string" ? new TextEncoder().encode(msg) : new Uint8Array(msg))) {
      try { ws.close(1012, "computer offline"); } catch {}
    }
  }

  webSocketClose(ws) {
    if (this.ctx.getTags(ws).includes("host")) {
      if (this.ctx.getWebSockets("host").some((h) => h !== ws)) return; // already replaced
      for (const p of this.phones()) try { p.close(1012, "computer offline"); } catch {}
      for (const cid of [...this.http.keys()]) this.fail(cid, 502);
    } else {
      const cid = ws.deserializeAttachment()?.cid;
      if (cid) this.send(CLOSE, cid);
    }
    try { ws.close(1000, "bye"); } catch {}
  }

  webSocketError(ws) {
    this.webSocketClose(ws);
  }
}
