// PortNet website — simulated TUI demo.
// All data below is fabricated example data for illustration only.
// This demo never inspects or manages the visitor's machine.

(function () {
  "use strict";

  var ROWS = [
    { pid: 795,  name: "redis-server",  lp: "127.0.0.1", lport: 6379,  ra: "-",        rp: "-",       proto: "TCP", state: "LISTEN",     user: "deploy" },
    { pid: 799,  name: "postgres",      lp: "127.0.0.1", lport: 5432,  ra: "-",        rp: "-",       proto: "TCP", state: "LISTEN",     user: "deploy" },
    { pid: 812,  name: "node",          lp: "0.0.0.0",   lport: 3000,  ra: "10.0.0.5", rp: "51234",   proto: "TCP", state: "ESTABLISHED", user: "dev" },
    { pid: 812,  name: "node",          lp: ":::",       lport: 3000,  ra: "-",        rp: "-",       proto: "TCP", state: "LISTEN",     user: "dev" },
    { pid: 654,  name: "nginx",         lp: "0.0.0.0",   lport: 443,   ra: "93.184.1.2", rp: "44300", proto: "TCP", state: "ESTABLISHED", user: "www-data" },
    { pid: 654,  name: "nginx",         lp: "0.0.0.0",   lport: 80,    ra: "-",        rp: "-",       proto: "TCP", state: "LISTEN",     user: "www-data" },
    { pid: 901,  name: "code",          lp: "127.0.0.1", lport: 4096,  ra: "-",        rp: "-",       proto: "TCP", state: "LISTEN",     user: "dev" },
    { pid: 0,    name: "(unknown)",     lp: "0.0.0.0",   lport: 68,    ra: "-",        rp: "-",       proto: "UDP", state: "-",          user: "-" },
    { pid: 530,  name: "rapportd",      lp: "0.0.0.0",   lport: 49152, ra: "-",        rp: "-",       proto: "TCP", state: "LISTEN",     user: "dev" },
    { pid: 401,  name: "mdnsresponder", lp: "0.0.0.0",   lport: 5353,  ra: "-",        rp: "-",       proto: "UDP", state: "-",          user: "dev" }
  ];

  var state = {
    view: "Sockets",       // Sockets | Connections | Processes
    sort: "lport",
    desc: false,
    filter: "",
    sel: 0
  };

  function esc(s) { return String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;"); }

  function rows() {
    var r = ROWS.slice();
    if (state.view === "Connections") r = r.filter(function (x) { return x.ra !== "-"; });
    if (state.view === "Processes") {
      var seen = {}, out = [];
      r.forEach(function (x) {
        if (x.pid && !seen[x.pid]) { seen[x.pid] = true; out.push(x); }
      });
      r = out;
    }
    if (state.filter) {
      var q = state.filter.toLowerCase();
      r = r.filter(function (x) {
        return (x.name + x.lp + x.lport + x.ra + x.rp + x.proto + x.state + x.user + x.pid)
          .toLowerCase().indexOf(q) !== -1;
      });
    }
    var key = state.sort;
    r.sort(function (a, b) {
      var va = a[key] !== undefined ? a[key] : "", vb = b[key] !== undefined ? b[key] : "";
      var c = (va < vb) ? -1 : (va > vb ? 1 : 0);
      return state.desc ? -c : c;
    });
    return r;
  }

  function header() {
    var tcp = ROWS.filter(function (x) { return x.proto === "TCP"; }).length;
    var udp = ROWS.filter(function (x) { return x.proto === "UDP"; }).length;
    var listen = ROWS.filter(function (x) { return x.state === "LISTEN"; }).length;
    var procs = {};
    ROWS.forEach(function (x) { if (x.pid) procs[x.pid] = 1; });
    return '<span class="cyan">▸ PortNet</span> <span class="dim"> live • refreshed just now</span>\n' +
      '<span class="cyan"> ' + ROWS.length + ' sockets</span>' +
      '  <span>' + tcp + ' tcp</span>' +
      '  <span>' + udp + ' udp</span>' +
      '  <span class="acc"> ' + listen + ' listen</span>' +
      '  <span class="acc"> ' + Object.keys(procs).length + ' procs</span>';
  }

  function tabs() {
    return ['Sockets', 'Connections', 'Processes'].map(function (v, i) {
      var label = ' ' + (i + 1) + ' ' + v + ' ';
      return v === state.view ? '<span class="hl">' + esc(label) + '</span>' : '<span class="dim">' + esc(label) + '</span>';
    }).join(' ');
  }

  function table() {
    var r = rows();
    var lines = [];
    lines.push('<span class="dim"> PID     PROCESS          L.PORT   L.ADDR        R.PORT   R.ADDR       PROTO  STATE        USER</span>');
    var max = 12;
    for (var i = 0; i < Math.min(r.length, max); i++) {
      var x = r[i];
      var pid = x.pid ? String(x.pid).padEnd(7) : '?'.padEnd(8);
      var line = pid +
        esc(x.name.padEnd(15)) +
        String(x.lport).padEnd(8) +
        esc(x.lp.padEnd(13)) +
        (x.rp === "-" ? "-".padEnd(8) : String(x.rp).padEnd(8)) +
        esc((x.ra === "-" ? "-" : x.ra).padEnd(13)) +
        (x.proto + "  ").padEnd(6) +
        (x.state + " ".repeat(13)).slice(0, 13).padEnd(13) +
        esc(x.user);
      if (i === state.sel) lines.push('<span class="hl">' + esc(line) + '</span>');
      else lines.push(esc(line));
    }
    if (r.length > max) lines.push('<span class="dim"> … ' + (r.length - max) + ' more rows (scroll in real TUI)</span>');
    return lines.join('\n');
  }

  function footer() {
    return '<span class="dim"> Enter:inspect  K:terminate  /:search  s:sort  d:dir  Tab:view  r:refresh  ?:help  q:quit </span>' +
      (state.filter ? '<span class="cyan">   filter: "' + esc(state.filter) + '"</span>' : '');
  }

  function inspector() {
    var r = rows();
    var x = r[state.sel];
    if (!x) return '';
    return '<span class="cyan">Process inspector — pid ' + x.pid + '</span>\n' +
      '<span class="dim">name:</span>     ' + esc(x.name) + '\n' +
      '<span class="dim">exe:</span>      /usr/bin/' + esc(x.name.split("-")[0]) + '\n' +
      '<span class="dim">user:</span>     ' + esc(x.user) + '\n' +
      '<span class="dim">sockets:</span>  ' + ROWS.filter(function (y) { return y.pid === x.pid; }).length +
      '  <span class="dim">(simulated)</span>\n\n' +
      '<span class="dim">Esc to close</span>';
  }

  function render() {
    var el = document.getElementById("demoScreen");
    if (!el) return;
    var dialog = document.getElementById("demoDialog") ? document.getElementById("demoDialog").checked : false;
    el.innerHTML = header() + '\n\n' + tabs() + '\n\n' + table() + '\n\n' + footer() +
      (dialog ? '\n\n' + inspector() : '');
  }

  function setView(v) { state.view = v; state.sel = 0; render(); markButtons(); }
  function markButtons() {
    document.querySelectorAll(".demo-side [data-view]").forEach(function (b) {
      b.classList.toggle("active", b.getAttribute("data-view") === state.view);
    });
  }

  document.addEventListener("keydown", function (e) {
    var el = document.getElementById("demoScreen");
    if (!el) return;
    var r = rows();
    if (e.key === "ArrowDown" || e.key === "j") { state.sel = Math.min(state.sel + 1, r.length - 1); e.preventDefault(); }
    else if (e.key === "ArrowUp" || e.key === "k") { state.sel = Math.max(state.sel - 1, 0); e.preventDefault(); }
    else if (e.key === "Tab") { var vs = ["Sockets", "Connections", "Processes"]; var i = vs.indexOf(state.view); setView(vs[(i + 1) % 3]); e.preventDefault(); }
    else if (e.key === "/") { state.filterMode = true; e.preventDefault(); }
    else if (e.key === "Enter") { var d = document.getElementById("demoDialog"); if (d) d.checked = !d.checked; render(); }
    else if (e.key === "s") { state.sort = state.sort === "lport" ? "pid" : "lport"; render(); }
    else if (e.key === "Escape") { state.filter = ""; var d2 = document.getElementById("demoDialog"); if (d2) d2.checked = false; render(); }
    render();
  });

  // Simple search box wired to "/" filter
  var search = document.getElementById("demoSearch");
  if (search) {
    search.addEventListener("input", function () { state.filter = search.value; state.sel = 0; render(); });
  }
  document.querySelectorAll(".demo-side [data-view]").forEach(function (b) {
    b.addEventListener("click", function () { setView(b.getAttribute("data-view")); });
  });
  var dlg = document.getElementById("demoDialog");
  if (dlg) dlg.addEventListener("change", render);

  window.addEventListener("DOMContentLoaded", function () { render(); markButtons(); });
})();
