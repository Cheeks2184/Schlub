// @parcelway/docs-elements 5.2.0
const sheet = new CSSStyleSheet();
sheet.replaceSync(`:host{display:block}button{font:600 14px var(--pw-font);cursor:pointer;border-radius:6px}button:focus-visible{outline:3px solid #a9a3f5}`);
class PwElement extends HTMLElement {
  constructor() { super(); this.attachShadow({ mode: "open" }).adoptedStyleSheets = [sheet]; }
  connectedCallback() { if (!this._done) { this._done = true; this.render(); } }
  html(s) { this.shadowRoot.innerHTML = s; }
  $(s) { return this.shadowRoot.querySelector(s); }
}

customElements.define("pw-callout", class extends PwElement {
  render() {
    const warn = this.getAttribute("tone") === "warning";
    this.html(`<style>div{padding:14px 18px;border-radius:8px;margin:18px 0;font-size:15px;background:${warn ? "var(--pw-color-warning)" : "var(--pw-color-brand-subtle)"};border-left:4px solid ${warn ? "var(--pw-color-warning-border)" : "var(--pw-color-brand)"}}</style><div role="note"><slot></slot></div>`);
  }
});

customElements.define("pw-code", class extends PwElement {
  render() {
    this.html(`<style>.c{position:relative;background:var(--pw-color-surface-code);color:#e8e8f6;padding:18px 20px;overflow:auto}button{position:absolute;right:12px;top:12px;background:#2c2c4a;color:#fff;border:0;padding:6px 12px}</style><div class="c"><slot></slot><button type="button">Copy</button></div>`);
    const b = this.$("button");
    b.addEventListener("click", () => {
      navigator.clipboard?.writeText(this.textContent).catch(() => {});
      b.textContent = "Copied";
      setTimeout(() => (b.textContent = "Copy"), 4000);
    });
  }
});

customElements.define("pw-tabs", class extends PwElement {
  render() {
    const names = [...this.children].map((c) => c.slot);
    this.html(`<style>:host{border-radius:8px;overflow:hidden;margin:16px 0}[role=tablist]{background:#22223c;display:flex;padding:0 8px}[role=tab]{background:none;border:0;border-radius:0;color:#b6b6d4;padding:12px 14px}[role=tab][aria-selected=true]{color:#fff;box-shadow:inset 0 -2px #8f87ff}</style><div role="tablist" aria-label="${this.getAttribute("label")}">${names.map((n) => `<button role="tab" type="button">${n}</button>`).join("")}</div><div role="tabpanel"></div>`);
    const tabs = [...this.shadowRoot.querySelectorAll("[role=tab]")], panel = this.$("[role=tabpanel]");
    const show = (i) => { tabs.forEach((t, k) => { t.setAttribute("aria-selected", k === i); t.tabIndex = k === i ? 0 : -1; }); panel.innerHTML = `<slot name="${names[i]}"></slot>`; };
    tabs.forEach((t, i) => {
      t.addEventListener("click", () => show(i));
      t.addEventListener("keydown", (e) => { const d = { ArrowRight: 1, ArrowLeft: -1 }[e.key]; if (d) { const n = (i + d + tabs.length) % tabs.length; show(n); tabs[n].focus(); } });
    });
    show(0);
  }
});

customElements.define("pw-version", class extends PwElement {
  render() {
    this.html(`<style>label{font:600 13px var(--pw-font);color:var(--pw-color-text-muted)}select{width:100%;margin-top:4px;padding:8px;border:1px solid var(--pw-color-border);border-radius:6px;font:15px var(--pw-font);background:#fff}</style><label>API version<select><option value="new">2025-11 (latest)</option><option value="old">2024-02</option></select></label>`);
    this.$("select").addEventListener("change", (e) => { document.getElementById("old").hidden = e.target.value !== "old"; });
  }
});

const PAGES = [["Track a parcel", "tracking.html"], ["Tracking events", "webhooks-events.html#tracking"], ["Retries and ordering", "webhooks-retries.html"], ["Rotate a webhook secret", "webhooks-rotate.html"], ["Rate limits", "rate-limits.html"], ["Return labels", "labels-return.html"], ["Authentication", "authentication.html"]];
customElements.define("pw-search", class extends PwElement {
  render() {
    this.html(`<style>:host{position:relative}input{width:230px;padding:8px 12px;border:1px solid var(--pw-color-border);border-radius:6px;font:15px var(--pw-font)}ul{position:absolute;right:0;top:44px;width:320px;background:#fff;box-shadow:0 10px 30px #0003;border-radius:8px;list-style:none;margin:0;padding:6px}a{display:block;padding:9px 12px;color:inherit;text-decoration:none;font-size:15px}p{margin:0;padding:9px 12px;font-size:15px}</style><input type="search" placeholder="Search docs" aria-label="Search docs"><ul hidden></ul>`);
    const i = this.$("input"), u = this.$("ul"); let t;
    i.addEventListener("input", () => { clearTimeout(t); t = setTimeout(() => {
      const q = i.value.trim().toLowerCase(); u.hidden = q.length < 2; if (u.hidden) return;
      const r = PAGES.filter((p) => p[0].toLowerCase().includes(q));
      u.innerHTML = r.length ? r.map((p) => `<li><a href="${p[1]}">${p[0]}</a></li>`).join("") : "<li><p>No pages found</p></li>";
    }, 250); });
  }
});

customElements.define("pw-feedback", class extends PwElement {
  render() {
    this.html(`<style>div{border-top:1px solid var(--pw-color-border);margin-top:40px;padding-top:18px;display:flex;gap:10px;align-items:center;font:15px var(--pw-font)}button{border:1px solid var(--pw-color-border);background:#fff;padding:7px 18px}p{margin:0}</style><div><p>Was this page helpful?</p><button type="button" data-v="yes">Yes</button><button type="button" data-v="no">No</button></div>`);
    this.shadowRoot.addEventListener("click", (e) => {
      const v = e.target.dataset.v;
      if (!v) return;
      const d = this.$("div");
      setTimeout(() => { d.innerHTML = `<p role="status">${v === "yes" ? "Thanks, good to know." : 'Sorry about that. <a href="support.html">Tell us what is missing</a>'}</p>`; }, 300);
    });
  }
});
